use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::assets::DOC_TEMPLATES;
use crate::error::{PxhError, Result};

#[derive(Debug, Clone)]
pub struct ProjectDocStatus {
    pub name: String,
    pub exists: bool,
    pub path: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct TestRunnerInfo {
    pub name: String,
    pub command: String,
    pub args: Vec<String>,
    pub available: bool,
}

pub fn inspect_project_docs(project_root: &Path) -> Vec<ProjectDocStatus> {
    let doc_names = ["SPEC.md", "ROADMAP.md", "TASKS.md", "DECISIONS.md"];
    doc_names
        .iter()
        .map(|name| {
            let root_path = project_root.join(name);
            let docs_path = project_root.join("docs").join(name);
            if root_path.exists() {
                ProjectDocStatus {
                    name: (*name).to_string(),
                    exists: true,
                    path: Some(root_path),
                }
            } else if docs_path.exists() {
                ProjectDocStatus {
                    name: (*name).to_string(),
                    exists: true,
                    path: Some(docs_path),
                }
            } else {
                ProjectDocStatus {
                    name: (*name).to_string(),
                    exists: false,
                    path: None,
                }
            }
        })
        .collect()
}

pub fn init_project_doc(project_root: &Path, doc_name: &str) -> Result<String> {
    let statuses = inspect_project_docs(project_root);
    if let Some(existing) = statuses.iter().find(|s| s.name == doc_name && s.exists) {
        let loc = existing
            .path
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| doc_name.to_string());
        return Ok(format!(
            "{doc_name} already exists at {loc} (preserved, not overwritten)."
        ));
    }

    let (_, template) = DOC_TEMPLATES
        .iter()
        .find(|(name, _)| *name == doc_name)
        .ok_or_else(|| PxhError::Config(format!("Unknown doc template: {doc_name}")))?;

    let dest = project_root.join(doc_name);
    fs::write(&dest, template)?;
    Ok(format!("Created {doc_name} at {}", dest.display()))
}

fn has_binary(cmd: &str) -> bool {
    #[cfg(windows)]
    let checker = "where";
    #[cfg(not(windows))]
    let checker = "which";

    Command::new(checker)
        .arg(cmd)
        .output()
        .is_ok_and(|o| o.status.success())
}

pub fn detect_test_runner(project_root: &Path) -> Option<TestRunnerInfo> {
    if project_root.join("Cargo.toml").exists() {
        return Some(TestRunnerInfo {
            name: "Cargo Test".to_string(),
            command: "cargo".to_string(),
            args: vec!["test".to_string()],
            available: has_binary("cargo"),
        });
    }

    let pkg_path = project_root.join("package.json");
    if pkg_path.exists() {
        if let Ok(raw) = fs::read_to_string(&pkg_path) {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
                let has_test_script = val
                    .get("scripts")
                    .and_then(|s| s.get("test"))
                    .and_then(|t| t.as_str())
                    .is_some_and(|s| !s.contains("no test specified"));
                if has_test_script {
                    return Some(TestRunnerInfo {
                        name: "npm test".to_string(),
                        command: "npm".to_string(),
                        args: vec!["test".to_string()],
                        available: has_binary("npm"),
                    });
                }
            }
        }
    }

    if project_root.join("pyproject.toml").exists() || project_root.join("pytest.ini").exists() {
        return Some(TestRunnerInfo {
            name: "pytest".to_string(),
            command: "pytest".to_string(),
            args: Vec::new(),
            available: has_binary("pytest"),
        });
    }

    None
}

pub fn run_detected_tests(project_root: &Path) -> Result<(String, bool)> {
    let Some(runner) = detect_test_runner(project_root) else {
        return Ok((
            "Verification Status: Not Verified\nReason: No test runner detected in project."
                .to_string(),
            true,
        ));
    };

    if !runner.available {
        return Ok((
            format!(
                "Verification Status: Not Verified\nReason: Detected {} ({}) but binary is not available on PATH.",
                runner.name, runner.command
            ),
            false,
        ));
    }

    let output = Command::new(&runner.command)
        .args(&runner.args)
        .current_dir(project_root)
        .output()?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let status = if output.status.success() {
        "Verified"
    } else {
        "Not Verified (Tests Failed)"
    };

    let report = format!(
        "Runner: {} ({} {})\nVerification Status: {}\n--- Output ---\n{}{}",
        runner.name,
        runner.command,
        runner.args.join(" "),
        status,
        stdout.trim(),
        if stderr.trim().is_empty() {
            String::new()
        } else {
            format!("\n{}", stderr.trim())
        }
    );

    Ok((report, output.status.success()))
}

pub fn build_review_report(project_root: &Path, detected_agents: &[String]) -> String {
    let reviewer_mode = if detected_agents.len() > 1 {
        format!(
            "Independent Reviewer Capable (Detected agents: {})",
            detected_agents.join(", ")
        )
    } else {
        "Structured Self-Review (Single-agent environment fallback)".to_string()
    };

    let git_summary = if project_root.join(".git").exists() && has_binary("git") {
        let diff_out = Command::new("git")
            .args(["status", "--short"])
            .current_dir(project_root)
            .output();
        match diff_out {
            Ok(out) if out.status.success() => {
                let txt = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if txt.is_empty() {
                    "Working tree clean (no uncommitted changes).".to_string()
                } else {
                    txt
                }
            }
            _ => "Unable to inspect git status.".to_string(),
        }
    } else {
        "Not a git repository or git unavailable.".to_string()
    };

    [
        "==================================================".to_string(),
        "PXH-HMC Independent Review Checklist".to_string(),
        "==================================================".to_string(),
        format!("Reviewer Mode  : {reviewer_mode}"),
        "Dimensions     : Correctness | Security | Performance | Maintainability | Regression"
            .to_string(),
        "Severity Gate  : Critical / High findings must be resolved or explained before PASS"
            .to_string(),
        "Human Approval : Required before merge, release, production deploy, or destructive ops"
            .to_string(),
        "--------------------------------------------------".to_string(),
        "Git Working Tree (Probed Real-Time):".to_string(),
        git_summary,
        "==================================================".to_string(),
    ]
    .join("\n")
}
