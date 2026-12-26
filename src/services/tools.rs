use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use serde::Deserialize;
use serde_json::Value;

use crate::assets::TOOLS_REGISTRY_JSON;
use crate::engine::exec::run_with_timeout;
use crate::error::Result;
use crate::services::engineering::detect_test_runners;

#[derive(Debug, Clone, Deserialize)]
pub struct ToolsRegistry {
    #[serde(rename = "schemaVersion")]
    pub schema_version: String,
    pub capabilities: BTreeMap<String, CapabilityDef>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CapabilityDef {
    pub description: String,
    #[serde(default)]
    pub providers: Vec<ProviderDef>,
    pub fallback: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProviderDef {
    pub id: String,
    #[serde(rename = "type")]
    pub provider_type: String,
    pub command: Option<String>,
    pub package: Option<String>,
    #[serde(rename = "mcpName")]
    pub mcp_name: Option<String>,
}

#[derive(Debug, Clone)]
pub struct CapabilityStatus {
    pub id: String,
    pub description: String,
    pub available: bool,
    pub active_provider: Option<String>,
    /// Mức bằng chứng của provider đang active:
    /// `executed` (chạy được `--version`), `resolved` (có trên PATH), `installed` (có trong node_modules),
    /// `declared` (chỉ được khai báo trong package.json/MCP config, chưa chứng minh dùng được), `none`.
    pub evidence: &'static str,
    /// Đường dẫn đầy đủ khi chương trình không có trên PATH mà nằm ở thư mục cài mặc định.
    pub location: Option<PathBuf>,
    pub fallback: String,
}

impl CapabilityStatus {
    /// true khi có bằng chứng thực tế, không chỉ là khai báo.
    pub fn verified(&self) -> bool {
        self.available && self.evidence != "declared"
    }

    /// Cách gọi chương trình khi nó không có trên PATH, để in sau tên provider.
    pub fn at(&self) -> String {
        self.location
            .as_ref()
            .map(|p| format!(" (không có trên PATH, gọi bằng \"{}\")", p.display()))
            .unwrap_or_default()
    }

    /// Việc 3D cần Blender mà máy chưa có: nói cho người dùng cách cài thay vì lặng lẽ làm kém đi.
    pub fn install_hint(&self) -> Option<&'static str> {
        let missing = self.id == "game_3d"
            && !(self.active_provider.as_deref() == Some("blender") && self.verified());
        missing.then_some("chưa thấy Blender. Cần dựng, giảm lưới, nướng bóng hay xuất mp3 thì NÓI NGƯỜI DÙNG cài từ https://www.blender.org/download/ (miễn phí, bản LTS); không tự cài. Cài xong chạy `pxh tools` để xác nhận")
    }
}

fn evidence_rank(e: &str) -> u8 {
    match e {
        "executed" => 4,
        "installed" => 3,
        "resolved" => 2,
        "declared" => 1,
        _ => 0,
    }
}

pub fn load_tools_registry(global_dir: &Path) -> Result<ToolsRegistry> {
    let installed = global_dir.join("registry").join("tools.json");
    let raw = if installed.exists() {
        fs::read_to_string(installed)?
    } else {
        TOOLS_REGISTRY_JSON.to_string()
    };
    Ok(serde_json::from_str(&raw)?)
}

/// `executed` > `resolved` > none. Chạy `--version` có timeout để loại shim hỏng. Kèm đường dẫn đầy đủ
/// khi chương trình chỉ có ở thư mục cài mặc định.
fn cli_evidence(cmd: &str) -> (&'static str, Option<PathBuf>) {
    let location = if is_cli_available(cmd) {
        None
    } else if let (true, Some(p)) = (cmd == "blender", find_blender()) {
        Some(p)
    } else {
        return ("none", None);
    };
    let program = location
        .as_ref()
        .map_or_else(|| cmd.to_string(), |p| p.display().to_string());
    let r = run_with_timeout(
        &program,
        &["--version".to_string()],
        Path::new("."),
        Duration::from_secs(5),
    );
    let evidence = if r.success { "executed" } else { "resolved" };
    (evidence, location)
}

/// Lệnh gọi Blender trên máy này.
pub fn blender_program() -> Option<String> {
    if is_cli_available("blender") {
        return Some("blender".into());
    }
    find_blender().map(|p| p.display().to_string())
}

/// Bộ cài Blender trên Windows không thêm nó vào PATH.
fn find_blender() -> Option<PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    let mut roots: Vec<PathBuf> = ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"]
        .iter()
        .filter_map(std::env::var_os)
        .map(PathBuf::from)
        .collect();
    roots.extend(std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("Programs")));
    roots.iter().find_map(|r| {
        newest_blender(&r.join("Blender Foundation")).or_else(|| {
            let steam = r.join("Steam/steamapps/common/Blender/blender.exe");
            steam.is_file().then_some(steam)
        })
    })
}

/// Bản mới nhất trong các thư mục `Blender <phiên bản>`.
fn newest_blender(folder: &Path) -> Option<PathBuf> {
    fs::read_dir(folder)
        .ok()?
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            let version: Vec<u32> = name
                .strip_prefix("Blender")?
                .trim()
                .split('.')
                .map(|n| n.parse().unwrap_or(0))
                .collect();
            let exe = e.path().join("blender.exe");
            exe.is_file().then_some((version, exe))
        })
        .max()
        .map(|(_, exe)| exe)
}

fn is_cli_available(cmd: &str) -> bool {
    #[cfg(windows)]
    let checker = "where";
    #[cfg(not(windows))]
    let checker = "which";

    Command::new(checker)
        .arg(cmd)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn npm_evidence(pkg_name: &str, project_root: &Path) -> &'static str {
    let mut nm_path = project_root.join("node_modules");
    for part in pkg_name.split('/') {
        nm_path = nm_path.join(part);
    }
    if nm_path.exists() {
        "installed"
    } else if is_npm_package_declared(pkg_name, project_root) {
        "declared"
    } else {
        "none"
    }
}

fn is_npm_package_declared(pkg_name: &str, project_root: &Path) -> bool {
    let pkg_json = project_root.join("package.json");
    if pkg_json.exists() {
        if let Ok(content) = fs::read_to_string(&pkg_json) {
            if let Ok(val) = serde_json::from_str::<Value>(&content) {
                let in_deps = val
                    .get("dependencies")
                    .and_then(|d| d.as_object())
                    .is_some_and(|m| m.contains_key(pkg_name));
                let in_dev = val
                    .get("devDependencies")
                    .and_then(|d| d.as_object())
                    .is_some_and(|m| m.contains_key(pkg_name));
                if in_deps || in_dev {
                    return true;
                }
            }
        }
    }

    false
}

fn collect_mcp_texts(project_root: &Path) -> Vec<String> {
    let home = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .ok()
        .map(PathBuf::from);

    let mut candidates = vec![
        project_root.join(".mcp.json"),
        project_root.join(".cursor").join("mcp.json"),
        project_root.join(".gemini").join("settings.json"),
    ];

    if let Some(h) = home {
        candidates.push(
            h.join(".gemini")
                .join("antigravity")
                .join("mcp_config.json"),
        );
        candidates.push(h.join(".claude.json"));
    }

    let mut texts = Vec::new();
    for path in candidates {
        if path.exists() {
            if let Ok(content) = fs::read_to_string(path) {
                texts.push(content.to_lowercase());
            }
        }
    }
    texts
}

pub fn probe_capabilities(project_root: &Path, global_dir: &Path) -> Result<Vec<CapabilityStatus>> {
    let registry = load_tools_registry(global_dir)?;
    let mcp_texts = collect_mcp_texts(project_root);
    let mut results = Vec::new();

    for (cap_id, cap_def) in registry.capabilities {
        let mut active_provider = None;
        let mut best = "none";
        let mut location = None;

        for provider in &cap_def.providers {
            let mut at = None;
            let evidence = match provider.provider_type.as_str() {
                "cli" => {
                    let (e, path) = provider
                        .command
                        .as_deref()
                        .map_or(("none", None), cli_evidence);
                    at = path;
                    e
                }
                "npm" => provider
                    .package
                    .as_deref()
                    .map_or("none", |p| npm_evidence(p, project_root)),
                "mcp" => {
                    let mentioned = provider.mcp_name.as_deref().is_some_and(|name| {
                        let needle = name.to_lowercase();
                        mcp_texts.iter().any(|t| t.contains(&needle))
                    });
                    if mentioned {
                        "declared"
                    } else {
                        "none"
                    }
                }
                _ => "none",
            };

            // Provider có bằng chứng mạnh hơn thắng; hòa thì giữ thứ tự registry.
            if evidence_rank(evidence) > evidence_rank(best) {
                best = evidence;
                location = at;
                active_provider = Some(provider.id.clone());
            }
        }

        // Có `node` trên máy không có nghĩa là project Java này test được.
        if cap_id == "testing" {
            let runner = detect_test_runners(project_root)
                .into_iter()
                .find(|r| r.available && r.ask.is_none());
            best = if runner.is_some() { "resolved" } else { "none" };
            active_provider = runner.map(|r| r.name);
        }

        results.push(CapabilityStatus {
            id: cap_id,
            description: cap_def.description,
            available: active_provider.is_some(),
            active_provider,
            evidence: best,
            location,
            fallback: cap_def.fallback,
        });
    }

    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::testdir::TempDir;

    #[test]
    fn tells_the_user_to_install_blender_only_when_missing() {
        let cap = |id: &str, provider: Option<&str>, evidence: &'static str| CapabilityStatus {
            id: id.into(),
            description: String::new(),
            available: provider.is_some(),
            active_provider: provider.map(String::from),
            evidence,
            location: None,
            fallback: String::new(),
        };
        let hint = |id, p, e| cap(id, p, e).install_hint().is_some();
        assert!(!hint("game_3d", Some("blender"), "executed"));
        assert!(hint("game_3d", Some("blender"), "declared"));
        assert!(hint("game_3d", Some("threejs"), "installed"));
        assert!(hint("game_3d", None, "none"));
        assert!(!hint("api", None, "none"));
    }

    #[test]
    fn picks_the_newest_installed_blender() {
        let d = TempDir::new("blender");
        assert!(newest_blender(&d.join("khong-co")).is_none());
        for v in ["Blender 4.5", "Blender 5.2", "Blender 5.10", "Blender 6.0"] {
            fs::create_dir_all(d.join(v)).unwrap();
            // Gỡ cài đặt có thể để lại thư mục rỗng.
            if v != "Blender 6.0" {
                fs::write(d.join(v).join("blender.exe"), "").unwrap();
            }
        }
        assert_eq!(
            newest_blender(&d).unwrap(),
            d.join("Blender 5.10").join("blender.exe")
        );
    }
}
