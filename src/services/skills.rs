use std::collections::HashSet;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::assets::{SHARED_SPECIALIST_SKILLS, SKILLS_REGISTRY_JSON};
use crate::error::{PxhError, Result};
use crate::services::{clean, web_design};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredSkill {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub license: String,
    pub scope: String,
    pub source: String,
    pub trusted: bool,
    pub dependencies: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillAuditReport {
    pub safe_to_recommend: bool,
    pub warnings: Vec<String>,
    pub id: String,
    pub name: String,
    pub source: String,
    pub license: String,
    pub dependencies: Vec<String>,
}

fn parse_frontmatter(content: &str) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    let mut lines = content.lines();
    if lines.next().map(str::trim) != Some("---") {
        return pairs;
    }
    for line in lines {
        let trimmed = line.trim();
        if trimmed == "---" {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            let key = k.trim().to_string();
            let val = v.trim().trim_matches(|c| c == '"' || c == '\'').to_string();
            pairs.push((key, val));
        }
    }
    pairs
}

fn scan_skill_dir(base_dir: &Path, scope: &str, source_label: &str) -> Vec<DiscoveredSkill> {
    let mut found = Vec::new();
    let Ok(entries) = fs::read_dir(base_dir) else {
        return found;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(dir_name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };

        let manifest_path = path.join("skill.json");
        let skill_md_path = path.join("SKILL.md");
        if !manifest_path.exists() && !skill_md_path.exists() {
            continue;
        }

        let mut skill = DiscoveredSkill {
            id: dir_name.to_string(),
            name: dir_name.to_string(),
            version: "0.0.0".to_string(),
            description: String::new(),
            license: "unknown".to_string(),
            scope: scope.to_string(),
            source: source_label.to_string(),
            trusted: true,
            dependencies: Vec::new(),
        };

        if manifest_path.exists() {
            if let Ok(raw) = fs::read_to_string(&manifest_path) {
                if let Ok(val) = serde_json::from_str::<Value>(&raw) {
                    if let Some(s) = val.get("id").and_then(|v| v.as_str()) {
                        skill.id = s.to_string();
                    }
                    if let Some(s) = val.get("name").and_then(|v| v.as_str()) {
                        skill.name = s.to_string();
                    }
                    if let Some(s) = val.get("version").and_then(|v| v.as_str()) {
                        skill.version = s.to_string();
                    }
                    if let Some(s) = val.get("description").and_then(|v| v.as_str()) {
                        skill.description = s.to_string();
                    }
                    if let Some(s) = val.get("license").and_then(|v| v.as_str()) {
                        skill.license = s.to_string();
                    }
                    if let Some(arr) = val.get("dependencies").and_then(|v| v.as_array()) {
                        skill.dependencies = arr
                            .iter()
                            .filter_map(|x| x.as_str().map(ToString::to_string))
                            .collect();
                    }
                }
            }
        }

        if skill_md_path.exists() {
            if let Ok(md) = fs::read_to_string(&skill_md_path) {
                for (k, v) in parse_frontmatter(&md) {
                    if k == "name" && skill.name == dir_name {
                        skill.name = v;
                    } else if k == "description" && skill.description.is_empty() {
                        skill.description = v;
                    } else if k == "license" && skill.license == "unknown" {
                        skill.license = v;
                    }
                }
            }
        }

        found.push(skill);
    }

    found
}

pub(crate) const AGENT_DIRS: &[&str] = &[
    ".agents",
    ".claude",
    ".cursor",
    ".codex",
    ".opencode",
    ".gemini",
];

/// Nội dung `SKILL.md`: bản của project trước, rồi bản nhúng trong `pxh` (luôn khớp phiên bản đang
/// chạy), rồi thư mục global và thư mục của các agent.
pub fn read_skill(project_root: &Path, global_dir: &Path, id: &str) -> Result<String> {
    let valid = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    if id.is_empty() || !id.chars().all(valid) {
        return Err(PxhError::Validation(format!(
            "Tên skill không hợp lệ: \"{id}\""
        )));
    }
    if let Some(dir) = web_design::is_tool(id)
        .then(|| web_design::installed(project_root, clean::home().as_deref(), id))
        .flatten()
    {
        return Ok(format!(
            "Thư mục của skill này: {}\nMọi đường dẫn `references/`, `scripts/`, `data/` trong bài tính từ thư mục đó.\n\n{}",
            dir.display(),
            fs::read_to_string(dir.join("SKILL.md"))?
        ));
    }
    let read = |base: std::path::PathBuf| fs::read_to_string(base.join(id).join("SKILL.md")).ok();
    let embedded = || {
        SHARED_SPECIALIST_SKILLS
            .iter()
            .find(|(n, _)| *n == id)
            .map(|(_, content)| content.to_string())
    };
    read(project_root.join(".pxh").join("skills"))
        .or_else(embedded)
        .or_else(|| read(global_dir.join("skills")))
        .or_else(|| {
            AGENT_DIRS
                .iter()
                .find_map(|d| read(project_root.join(d).join("skills")))
        })
        .ok_or_else(|| {
            PxhError::Validation(format!(
                "Không có nội dung cho skill \"{id}\". Xem danh sách: `pxh skills`"
            ))
        })
}

pub fn discover_skills(project_root: &Path, global_dir: &Path) -> Result<Vec<DiscoveredSkill>> {
    let mut seen = HashSet::new();
    let mut results = Vec::new();

    let mut push_unique = |items: Vec<DiscoveredSkill>| {
        for item in items {
            if seen.insert(item.id.clone()) {
                results.push(item);
            }
        }
    };

    // 1. Project-local
    push_unique(scan_skill_dir(
        &project_root.join(".pxh").join("skills"),
        "project-local",
        "project",
    ));

    // 2. Global
    push_unique(scan_skill_dir(
        &global_dir.join("skills"),
        "global",
        "global",
    ));

    // 3. Agent-supported
    for agent_dir in AGENT_DIRS {
        push_unique(scan_skill_dir(
            &project_root.join(agent_dir).join("skills"),
            "agent-supported",
            agent_dir,
        ));
    }

    // 4. Curated / External registry (metadata only, never auto-executed)
    let reg_path = global_dir.join("registry").join("skills.json");
    let reg_raw = if reg_path.exists() {
        fs::read_to_string(reg_path)?
    } else {
        SKILLS_REGISTRY_JSON.to_string()
    };

    if let Ok(reg_val) = serde_json::from_str::<Value>(&reg_raw) {
        let trusted_sources: HashSet<String> = reg_val
            .get("trustedSources")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|x| x.as_str().map(ToString::to_string))
                    .collect()
            })
            .unwrap_or_default();

        if let Some(skills_arr) = reg_val.get("skills").and_then(|v| v.as_array()) {
            for s in skills_arr {
                let id = s
                    .get("id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                if id.is_empty() || !seen.insert(id.clone()) {
                    continue;
                }
                let source = s
                    .get("source")
                    .and_then(|v| v.as_str())
                    .unwrap_or("unknown")
                    .to_string();
                let explicit_trusted = s.get("trusted").and_then(|v| v.as_bool()).unwrap_or(false);
                let trusted = explicit_trusted
                    && (source == "official-pxh" || trusted_sources.contains(&source));

                results.push(DiscoveredSkill {
                    id,
                    name: s
                        .get("name")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    version: s
                        .get("version")
                        .and_then(|v| v.as_str())
                        .unwrap_or("0.0.0")
                        .to_string(),
                    description: s
                        .get("description")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    license: s
                        .get("license")
                        .and_then(|v| v.as_str())
                        .unwrap_or("unknown")
                        .to_string(),
                    scope: "external-registry".to_string(),
                    source,
                    trusted,
                    dependencies: s
                        .get("dependencies")
                        .and_then(|v| v.as_array())
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|x| x.as_str().map(ToString::to_string))
                                .collect()
                        })
                        .unwrap_or_default(),
                });
            }
        }
    }

    Ok(results)
}

pub fn audit_external_candidate(candidate: &Value) -> SkillAuditReport {
    let mut warnings = Vec::new();
    let id = candidate
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or("unknown")
        .to_string();
    let name = candidate
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let description = candidate
        .get("description")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let source = candidate
        .get("source")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let license = candidate
        .get("license")
        .and_then(|v| v.as_str())
        .unwrap_or("unknown")
        .to_string();
    let dependencies: Vec<String> = candidate
        .get("dependencies")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str().map(ToString::to_string))
                .collect()
        })
        .unwrap_or_default();

    if !source.starts_with("https://github.com/kitajima2910/") {
        warnings.push(format!(
            "Nguồn ngoài danh sách tin cậy mặc định: \"{}\". Cần kiểm tra thủ công.",
            if source.is_empty() {
                "unknown"
            } else {
                &source
            }
        ));
    }
    if license == "unknown" || license.is_empty() {
        warnings.push("Thiếu thông tin license.".to_string());
    }
    if candidate.get("compatibility").is_none() {
        warnings.push("Thiếu thông tin compatibility.".to_string());
    }
    if !dependencies.is_empty() {
        warnings.push(format!(
            "Skill yêu cầu dependencies: {}.",
            dependencies.join(", ")
        ));
    }

    let safe_to_recommend =
        !name.is_empty() && !description.is_empty() && license != "unknown" && !license.is_empty();

    SkillAuditReport {
        safe_to_recommend,
        warnings,
        id,
        name,
        source,
        license,
        dependencies,
    }
}
