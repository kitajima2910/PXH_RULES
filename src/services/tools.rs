use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::Deserialize;
use serde_json::Value;

use crate::assets::TOOLS_REGISTRY_JSON;
use crate::error::Result;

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
    pub fallback: String,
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

fn is_npm_package_available(pkg_name: &str, project_root: &Path) -> bool {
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

    let mut nm_path = project_root.join("node_modules");
    for part in pkg_name.split('/') {
        nm_path = nm_path.join(part);
    }
    nm_path.exists()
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

        for provider in &cap_def.providers {
            let available = match provider.provider_type.as_str() {
                "cli" => provider.command.as_deref().is_some_and(is_cli_available),
                "npm" => provider
                    .package
                    .as_deref()
                    .is_some_and(|p| is_npm_package_available(p, project_root)),
                "mcp" => provider.mcp_name.as_deref().is_some_and(|name| {
                    let needle = name.to_lowercase();
                    mcp_texts.iter().any(|t| t.contains(&needle))
                }),
                _ => false,
            };

            if available && active_provider.is_none() {
                active_provider = Some(provider.id.clone());
            }
        }

        results.push(CapabilityStatus {
            id: cap_id,
            description: cap_def.description,
            available: active_provider.is_some(),
            active_provider,
            fallback: cap_def.fallback,
        });
    }

    Ok(results)
}
