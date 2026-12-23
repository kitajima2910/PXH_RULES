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
    pub fallback: String,
}

impl CapabilityStatus {
    /// true khi có bằng chứng thực tế, không chỉ là khai báo.
    pub fn verified(&self) -> bool {
        self.available && self.evidence != "declared"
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

/// `executed` > `resolved` > none. Chạy `--version` có timeout để loại shim hỏng.
fn cli_evidence(cmd: &str) -> &'static str {
    if !is_cli_available(cmd) {
        return "none";
    }
    let r = run_with_timeout(
        cmd,
        &["--version".to_string()],
        Path::new("."),
        Duration::from_secs(5),
    );
    if r.success {
        "executed"
    } else {
        "resolved"
    }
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

        for provider in &cap_def.providers {
            let evidence = match provider.provider_type.as_str() {
                "cli" => provider.command.as_deref().map_or("none", cli_evidence),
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
            fallback: cap_def.fallback,
        });
    }

    Ok(results)
}
