use std::fs;
use std::path::Path;

use serde_json::Value;

use crate::config::ResolvedConfig;
use crate::services::engineering::{audit_project_docs, detect_test_runners, inspect_project_docs};
use crate::services::runner_select;
use crate::services::tools::CapabilityStatus;

#[derive(Debug, Clone)]
pub struct ProjectContext {
    pub project_type: String,
    pub tech_stack: Vec<String>,
    pub detected_agents: Vec<String>,
}

fn exists_any(root: &Path, rels: &[&str]) -> bool {
    rels.iter().any(|r| root.join(r).exists())
}

const GRADLE_FILES: &[&str] = &[
    "build.gradle",
    "build.gradle.kts",
    "settings.gradle",
    "settings.gradle.kts",
];

/// Gradle cũng dùng cho Java/Kotlin thường: chỉ là Android khi có manifest hoặc plugin `com.android`.
/// Xem project và các module con tối đa `depth` cấp.
fn uses_android(dir: &Path, depth: usize) -> bool {
    let mentions = |f: &str| {
        fs::read_to_string(dir.join(f))
            .is_ok_and(|c| c.contains("com.android.") || c.contains("libs.plugins.android"))
    };
    exists_any(
        dir,
        &["AndroidManifest.xml", "src/main/AndroidManifest.xml"],
    ) || GRADLE_FILES.iter().any(|f| mentions(f))
        || mentions("gradle/libs.versions.toml")
        || depth > 0
            && fs::read_dir(dir).is_ok_and(|entries| {
                entries.flatten().any(|e| {
                    let name = e.file_name().to_string_lossy().to_string();
                    let skip = name.starts_with('.')
                        || ["build", "src", "node_modules", "target"].contains(&name.as_str());
                    !skip
                        && e.file_type().is_ok_and(|t| t.is_dir())
                        && uses_android(&e.path(), depth - 1)
                })
            })
}

fn php_requires(project_root: &Path, package: &str) -> bool {
    fs::read_to_string(project_root.join("composer.json"))
        .ok()
        .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
        .is_some_and(|pkg| pkg["require"].get(package).is_some())
}

pub fn detect_project_context(project_root: &Path) -> ProjectContext {
    let mut tech_stack = Vec::new();
    let mut project_type = "app".to_string();

    let gradle = exists_any(project_root, GRADLE_FILES);
    let manifests = ["app/src/main/AndroidManifest.xml", "AndroidManifest.xml"];
    if exists_any(project_root, &manifests) || gradle && uses_android(project_root, 2) {
        project_type = "android".to_string();
        tech_stack.push("Android / Gradle".to_string());
    } else if gradle {
        tech_stack.push("JVM / Gradle".to_string());
    }
    if project_root.join("pom.xml").exists() {
        tech_stack.push("JVM / Maven".to_string());
    }

    if project_root.join("project.godot").exists() {
        project_type = "game".to_string();
        tech_stack.push("Godot Engine".to_string());
    } else if project_root
        .join("ProjectSettings")
        .join("ProjectVersion.txt")
        .exists()
    {
        project_type = "game".to_string();
        tech_stack.push("Unity".to_string());
    } else if let Ok(entries) = fs::read_dir(project_root) {
        if entries
            .flatten()
            .any(|e| e.path().extension().and_then(|s| s.to_str()) == Some("uproject"))
        {
            project_type = "game".to_string();
            tech_stack.push("Unreal Engine".to_string());
        }
    }

    if project_root.join("Cargo.toml").exists() {
        tech_stack.push("Rust".to_string());
        if project_type == "app" {
            project_type = "tools".to_string();
        }
    }

    let pkg_path = project_root.join("package.json");
    if pkg_path.exists() {
        tech_stack.push("Node.js".to_string());
        if let Ok(raw) = fs::read_to_string(pkg_path) {
            if let Ok(pkg) = serde_json::from_str::<Value>(&raw) {
                let has_dep = |name: &str| {
                    pkg.get("dependencies")
                        .and_then(|d| d.as_object())
                        .is_some_and(|m| m.contains_key(name))
                        || pkg
                            .get("devDependencies")
                            .and_then(|d| d.as_object())
                            .is_some_and(|m| m.contains_key(name))
                };

                let web = ["next", "react", "vue", "svelte"]
                    .iter()
                    .any(|f| has_dep(f))
                    || php_requires(project_root, "laravel/framework")
                    || php_requires(project_root, "symfony/framework-bundle");
                // Ứng dụng web dùng `three` để vẽ hiệu ứng thì không phải game.
                if has_dep("phaser") || !web && (has_dep("three") || has_dep("pixi.js")) {
                    if project_type == "app" {
                        project_type = "game".to_string();
                    }
                    tech_stack.push("Web Game / 3D".to_string());
                } else if ["next", "react", "vue", "svelte", "vite"]
                    .iter()
                    .any(|f| has_dep(f))
                {
                    if project_type == "app" {
                        project_type = "website".to_string();
                    }
                    for fw in ["next", "react", "vue", "svelte", "vite"] {
                        if has_dep(fw) {
                            tech_stack.push(fw.to_string());
                        }
                    }
                } else if pkg.get("bin").is_some() && project_type == "app" {
                    project_type = "tools".to_string();
                    tech_stack.push("CLI Tool".to_string());
                }
            }
        }
    }

    if project_type == "app" && project_root.join("index.html").exists() {
        project_type = "website".to_string();
        tech_stack.push("HTML/CSS/JS".to_string());
    }

    if exists_any(project_root, &["pyproject.toml", "requirements.txt"]) {
        tech_stack.push("Python".to_string());
        if project_type == "app" {
            project_type = "tools".to_string();
        }
    }

    if project_root.join("composer.json").exists() {
        tech_stack.push("PHP".to_string());
        for (dep, name) in [
            ("laravel/framework", "Laravel"),
            ("symfony/framework-bundle", "Symfony"),
        ] {
            if php_requires(project_root, dep) {
                tech_stack.push(name.to_string());
                if project_type == "app" {
                    project_type = "website".to_string();
                }
            }
        }
    }

    if project_root.join("go.mod").exists() {
        tech_stack.push("Go".to_string());
    }

    if tech_stack.is_empty() {
        tech_stack.push("Generic / Docs".to_string());
    }

    let mut detected_agents = Vec::new();
    if exists_any(project_root, &["CLAUDE.md", ".claude"]) {
        detected_agents.push("claude-code".to_string());
    }
    if exists_any(project_root, &[".codex"]) {
        detected_agents.push("codex".to_string());
    }
    if exists_any(project_root, &["GEMINI.md", ".gemini"]) {
        detected_agents.push("gemini-cli".to_string());
    }
    if exists_any(project_root, &[".opencode"]) {
        detected_agents.push("opencode".to_string());
    }
    if exists_any(project_root, &[".cursor"]) {
        detected_agents.push("cursor".to_string());
    }
    if exists_any(project_root, &[".agents", "GEMINI.md", "AGENTS.md"]) {
        detected_agents.push("antigravity".to_string());
    }
    if exists_any(project_root, &[".windsurfrules", ".windsurf"]) {
        detected_agents.push("windsurf".to_string());
    }

    ProjectContext {
        project_type,
        tech_stack,
        detected_agents,
    }
}

pub fn classify_intent_and_workflow(
    prompt: &str,
    project_type: &str,
) -> (&'static str, &'static str, bool) {
    let c = crate::engine::intent::classify(prompt, project_type);
    (c.intent, c.level, c.read_only)
}

pub fn render_dashboard(
    resolved: &ResolvedConfig,
    ctx: &ProjectContext,
    capabilities: &[CapabilityStatus],
    skills_count: usize,
    intent: &str,
    workflow_level: &str,
    read_only: bool,
) -> String {
    let docs = inspect_project_docs(&resolved.project_root);
    let doc_audit = audit_project_docs(&resolved.project_root);
    let docs_summary: Vec<String> = docs
        .iter()
        .map(|d| format!("{}:{}", d.name, if d.exists { "yes" } else { "no" }))
        .collect();
    let runners = detect_test_runners(&resolved.project_root);
    let install = runner_select::js_install_hint(&resolved.project_root);
    let states: Vec<String> = runners
        .iter()
        .map(|r| {
            format!(
                "{} ({})",
                r.name,
                if r.ask.is_some() {
                    "ghi file khi chạy, cần người dùng cho phép"
                } else if let Some(cmd) = install.filter(|_| r.command == "npm" && r.available) {
                    return format!("{} (chưa có node_modules, cần `{cmd}`)", r.name);
                } else if r.available {
                    "ready"
                } else if r.needs_install() {
                    "chưa cài thư viện, cần `composer install`"
                } else {
                    "missing binary"
                }
            )
        })
        .collect();
    let test_runner = if states.is_empty() {
        "none detected".to_string()
    } else {
        states.join(" + ")
    };

    let mut lines = Vec::new();
    lines.push("==================================================".to_string());
    lines.push(format!(
        "PXH-HMC Universal AI Engineering System v{}",
        resolved.version
    ));
    lines.push("==================================================".to_string());
    lines.push(format!(
        "Project Root   : {}",
        resolved.project_root.display()
    ));
    lines.push(format!(
        "Project Type   : {} ({})",
        ctx.project_type,
        ctx.tech_stack.join(", ")
    ));
    lines.push(format!(
        "Global Config  : {} ({})",
        if resolved.global_installed {
            "Installed"
        } else {
            "Not installed"
        },
        resolved.global_dir.display()
    ));
    lines.push(format!(
        "Project Config : {}",
        if resolved.project_initialized {
            ".pxh/config.json"
        } else if resolved.legacy_detected {
            "Legacy PXH_HMC.md detected (chưa có .pxh/)"
        } else {
            "Not initialized"
        }
    ));
    lines.push(format!(
        "Security Lock  : {}",
        if resolved.security_locked {
            "ACTIVE (Global Enforced)"
        } else {
            "ERROR"
        }
    ));
    lines.push(format!(
        "Detected Agents: {}",
        if ctx.detected_agents.is_empty() {
            "none".to_string()
        } else {
            ctx.detected_agents.join(", ")
        }
    ));
    lines.push(format!(
        "Intent / Level : {} / {} ({})",
        intent,
        workflow_level,
        if read_only {
            "Read-Only"
        } else {
            "Write-Allowed"
        }
    ));
    lines.push("Workflow       : Understand -> Specify -> Plan -> Test Strategy -> Implement -> Verify -> Review -> Report".to_string());
    lines.push(format!("Project Docs   : {}", docs_summary.join(" | ")));
    lines.push(format!(
        "Doc Sync Audit : {}",
        if doc_audit.scanned_files.is_empty() {
            "KHÔNG CÓ GÌ ĐỂ KIỂM (0 markdown file)".to_string()
        } else if doc_audit.issues.is_empty() {
            format!(
                "OK ({} markdown file(s) scanned)",
                doc_audit.scanned_files.len()
            )
        } else {
            format!(
                "{} issue(s) -> {}",
                doc_audit.issues.len(),
                doc_audit.issues.join("; ")
            )
        }
    ));
    lines.push(format!("Test Runner    : {test_runner}"));
    lines.push(format!("Skills Found   : {skills_count}"));
    lines.push("--------------------------------------------------".to_string());
    lines.push("Capabilities (Probed Real-Time):".to_string());

    for cap in capabilities {
        let status = match &cap.active_provider {
            Some(p) => format!("AVAILABLE ({p}) [evidence: {}]", cap.evidence),
            None => format!("UNAVAILABLE -> fallback: {}", cap.fallback),
        };
        lines.push(format!("  - {:<12}: {}", cap.id, status));
    }

    lines.push("--------------------------------------------------".to_string());
    lines.push("Available Commands:".to_string());
    lines.push(
        "  pxh install | init | sync | update | doctor | skills | tools | validate | hmc"
            .to_string(),
    );
    lines.push("  pxh spec | roadmap | tasks | review | test".to_string());
    lines.push("==================================================".to_string());
    lines.join("\n")
}
