use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::assets::SECURITY_POLICY_JSON;
use crate::error::{PxhError, Result};

pub const PXH_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalConfig {
    pub schema_version: String,
    pub version: String,
    pub language: String,
    #[serde(default = "default_workflow_level")]
    pub default_workflow_level: String,
    #[serde(default)]
    pub trusted_skill_sources: Vec<String>,
    #[serde(default)]
    pub preferred_agents: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectConfig {
    pub schema_version: String,
    pub project_name: String,
    #[serde(default = "default_auto")]
    pub project_type: String,
    #[serde(default = "default_vi")]
    pub language: String,
    #[serde(default = "default_auto")]
    pub workflow_level: String,
    #[serde(default)]
    pub agents: Vec<String>,
    #[serde(default)]
    pub legacy_detected: bool,
    #[serde(default)]
    pub security: Option<Value>,
}

#[derive(Debug, Clone)]
pub struct ResolvedConfig {
    pub version: String,
    pub project_root: PathBuf,
    pub global_dir: PathBuf,
    pub project_pxh_dir: PathBuf,
    pub global_installed: bool,
    pub project_initialized: bool,
    pub legacy_detected: bool,
    pub merged: Value,
    pub security_locked: bool,
    pub security_violations: Vec<String>,
    pub validation_errors: Vec<String>,
}

fn default_workflow_level() -> String {
    "standard".to_string()
}

fn default_auto() -> String {
    "auto".to_string()
}

fn default_vi() -> String {
    "vi".to_string()
}

/// Resolve Global PXH directory:
/// - PXH_HOME env override (useful for tests)
/// - Windows: %USERPROFILE%\.pxh
/// - Linux/macOS: $HOME/.pxh
pub fn get_global_dir() -> Result<PathBuf> {
    if let Ok(custom) = std::env::var("PXH_HOME") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            return Ok(PathBuf::from(trimmed));
        }
    }

    #[cfg(windows)]
    let home = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME"));
    #[cfg(not(windows))]
    let home = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE"));

    match home {
        Ok(h) if !h.trim().is_empty() => Ok(PathBuf::from(h).join(".pxh")),
        _ => Err(PxhError::Config(
            "Cannot determine home directory from USERPROFILE or HOME".to_string(),
        )),
    }
}

pub fn deep_merge(base: Value, override_val: Value) -> Value {
    match (base, override_val) {
        (Value::Object(mut base_map), Value::Object(override_map)) => {
            for (k, v) in override_map {
                if v.is_null() {
                    continue;
                }
                if let Some(existing) = base_map.remove(&k) {
                    base_map.insert(k, deep_merge(existing, v));
                } else {
                    base_map.insert(k, v);
                }
            }
            Value::Object(base_map)
        }
        (base_val, Value::Null) => base_val,
        (_, override_val) => override_val,
    }
}

fn read_json_file(path: &Path) -> Result<Option<Value>> {
    if !path.exists() {
        return Ok(None);
    }
    let content = fs::read_to_string(path)?;
    let parsed: Value = serde_json::from_str(&content)?;
    Ok(Some(parsed))
}

pub fn load_security_policy(global_dir: &Path) -> Result<Value> {
    let installed_policy = global_dir.join("core").join("security-policy.json");
    if installed_policy.exists() {
        let content = fs::read_to_string(installed_policy)?;
        return Ok(serde_json::from_str(&content)?);
    }
    Ok(serde_json::from_str(SECURITY_POLICY_JSON)?)
}

pub fn enforce_security_policy(
    mut global_policy: Value,
    project_config: Option<&Value>,
) -> (Value, Vec<String>) {
    let mut violations = Vec::new();

    if let Some(Value::Object(proj_map)) = project_config {
        if let Some(Value::Object(sec_map)) = proj_map.get("security") {
            if sec_map.get("locked") == Some(&Value::Bool(false))
                || sec_map.get("allowProjectOverride") == Some(&Value::Bool(true))
            {
                violations.push(
                    "Project-local config attempted to unlock Global Security Policy (ignored)."
                        .to_string(),
                );
            }

            if let Some(Value::Object(proj_policies)) = sec_map.get("policies") {
                let mandatory_keys: Vec<String> = global_policy
                    .get("policies")
                    .and_then(|v| v.as_object())
                    .map(|m| m.keys().cloned().collect())
                    .unwrap_or_default();

                for (key, val) in proj_policies {
                    let is_mandatory = mandatory_keys.contains(key);
                    let attempted_disable = val == &Value::Bool(false)
                        || val
                            .as_object()
                            .and_then(|o| o.get("enabled"))
                            .is_some_and(|e| e == &Value::Bool(false));

                    if is_mandatory && attempted_disable {
                        violations.push(format!(
                            "Project-local config attempted to disable mandatory global security policy \"{key}\" (blocked)."
                        ));
                    }
                }
            }
        }
    }

    if let Some(obj) = global_policy.as_object_mut() {
        obj.insert("locked".to_string(), Value::Bool(true));
        obj.insert("allowProjectOverride".to_string(), Value::Bool(false));
    }

    (global_policy, violations)
}

pub fn validate_global_config(val: &Value) -> Vec<String> {
    let mut errors = Vec::new();
    let Some(obj) = val.as_object() else {
        errors.push("global config must be a JSON object".to_string());
        return errors;
    };
    for req in ["schemaVersion", "version", "language"] {
        if !obj.contains_key(req) {
            errors.push(format!("global config missing required field \"{req}\""));
        }
    }
    if let Some(lang) = obj.get("language").and_then(|v| v.as_str()) {
        if lang != "vi" && lang != "en" {
            errors.push(format!("global config invalid language \"{lang}\""));
        }
    }
    errors
}

pub fn validate_project_config(val: &Value) -> Vec<String> {
    let mut errors = Vec::new();
    let Some(obj) = val.as_object() else {
        errors.push("project config must be a JSON object".to_string());
        return errors;
    };
    for req in ["schemaVersion", "projectName"] {
        match obj.get(req).and_then(|v| v.as_str()) {
            Some(s) if !s.trim().is_empty() => {}
            _ => errors.push(format!(
                "project config missing or empty required field \"{req}\""
            )),
        }
    }
    if let Some(ptype) = obj.get("projectType").and_then(|v| v.as_str()) {
        if !["auto", "website", "game", "tools", "app", "android"].contains(&ptype) {
            errors.push(format!("project config invalid projectType \"{ptype}\""));
        }
    }
    errors
}

pub fn resolve_config(
    project_root: &Path,
    global_dir_override: Option<&Path>,
) -> Result<ResolvedConfig> {
    let global_dir = match global_dir_override {
        Some(dir) => dir.to_path_buf(),
        None => get_global_dir()?,
    };
    let project_pxh_dir = project_root.join(".pxh");

    let defaults = serde_json::json!({
        "schemaVersion": "1.0.0",
        "version": PXH_VERSION,
        "language": "vi",
        "defaultWorkflowLevel": "standard",
        "trustedSkillSources": ["local", "global", "official-pxh"],
        "preferredAgents": ["antigravity", "claude-code"]
    });

    let global_cfg_path = global_dir.join("config.json");
    let global_override_path = global_dir.join("overrides").join("config.json");
    let project_cfg_path = project_pxh_dir.join("config.json");
    let legacy_doc_path = project_root.join("PXH_HMC.md");

    let mut validation_errors = Vec::new();

    let global_cfg = match read_json_file(&global_cfg_path) {
        Ok(Some(v)) => {
            validation_errors.extend(validate_global_config(&v));
            Some(v)
        }
        Ok(None) => None,
        Err(e) => {
            validation_errors.push(format!("global config invalid JSON: {e}"));
            None
        }
    };

    let global_overrides = match read_json_file(&global_override_path) {
        Ok(v) => v,
        Err(e) => {
            validation_errors.push(format!("global overrides invalid JSON: {e}"));
            None
        }
    };

    let project_cfg = match read_json_file(&project_cfg_path) {
        Ok(Some(v)) => {
            validation_errors.extend(validate_project_config(&v));
            Some(v)
        }
        Ok(None) => None,
        Err(e) => {
            validation_errors.push(format!("project config invalid JSON: {e}"));
            None
        }
    };

    let mut merged = defaults;
    if let Some(g) = global_cfg {
        merged = deep_merge(merged, g);
    }
    if let Some(o) = global_overrides {
        merged = deep_merge(merged, o);
    }
    if let Some(ref p) = project_cfg {
        merged = deep_merge(merged, p.clone());
    }

    let global_security = load_security_policy(&global_dir)?;
    let (enforced_security, security_violations) =
        enforce_security_policy(global_security, project_cfg.as_ref());

    if let Value::Object(ref mut map) = merged {
        map.insert("security".to_string(), enforced_security);
    } else {
        let mut map = Map::new();
        map.insert("security".to_string(), enforced_security);
        merged = Value::Object(map);
    }

    let legacy_detected = !project_cfg_path.exists() && legacy_doc_path.exists();

    Ok(ResolvedConfig {
        version: PXH_VERSION.to_string(),
        project_root: project_root.to_path_buf(),
        global_installed: global_dir.exists(),
        global_dir,
        project_pxh_dir,
        project_initialized: project_cfg_path.exists(),
        legacy_detected,
        merged,
        security_locked: true,
        security_violations,
        validation_errors,
    })
}
