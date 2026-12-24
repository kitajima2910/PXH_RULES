use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::assets::DOC_TEMPLATES;
use crate::engine::exec::{launch_failure, project_command, strip_ansi, venv_tool};
use crate::engine::jvm::{is_wrapper, no_background, wrapper_file};
use crate::engine::pao;
use crate::engine::repo::Stamps;
use crate::engine::testcount::{ran_no_tests, NO_TESTS_HINT};
use crate::engine::verify::safe_join;
use crate::error::{PxhError, Result};
use crate::services::npm_scripts::{self, Choice};
use crate::services::runner_select;

#[derive(Debug, Clone)]
pub struct ProjectDocStatus {
    pub name: String,
    pub exists: bool,
    pub path: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct DocSyncAudit {
    pub scanned_files: Vec<String>,
    pub issues: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct TestRunnerInfo {
    pub name: String,
    pub command: String,
    pub args: Vec<String>,
    /// Các lần chạy bổ sung với cùng `command`; mọi lần chạy đều phải pass.
    pub extra_runs: Vec<Vec<String>>,
    pub available: bool,
    /// Lý do chọn runner này khi cần giải thích cho người dùng.
    pub note: Option<String>,
    /// Không được tự chạy: lý do và cách để người dùng cho phép.
    pub ask: Option<String>,
}

impl TestRunnerInfo {
    /// Thông báo khi binary của runner chưa cài.
    /// Có công cụ nhưng thư viện test của project chưa được cài.
    pub fn needs_install(&self) -> bool {
        self.note.as_deref() == Some(PHP_NO_VENDOR)
    }

    pub fn missing_reason(&self) -> String {
        match &self.note {
            Some(n) if self.needs_install() => format!("không chạy được test: {n}"),
            Some(n) => format!("{} chưa có trên PATH ({n})", self.command),
            None => format!("{} chưa có trên PATH", self.command),
        }
    }

    /// Đối số của mọi lần chạy cần thiết để phủ hết test.
    pub fn runs(&self) -> impl Iterator<Item = &Vec<String>> {
        std::iter::once(&self.args).chain(&self.extra_runs)
    }

    pub fn command_line(&self) -> String {
        self.runs()
            .map(|a| format!("{} {}", self.command, a.join(" ")))
            .collect::<Vec<_>>()
            .join(" && ")
    }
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

/// Bộ test chính của project.
pub fn detect_test_runner(project_root: &Path) -> Option<TestRunnerInfo> {
    detect_test_runners(project_root).into_iter().next()
}

/// Mọi bộ test của project, bộ chính đứng đầu.
pub fn detect_test_runners(project_root: &Path) -> Vec<TestRunnerInfo> {
    let python = [
        "pyproject.toml",
        "setup.py",
        "setup.cfg",
        "pytest.ini",
        "tox.ini",
    ]
    .iter()
    .any(|f| project_root.join(f).exists());
    let marked = if python {
        detect_python(project_root)
    } else {
        None
    };
    let found: Vec<TestRunnerInfo> = [
        detect_cargo(project_root),
        detect_npm(project_root),
        marked,
        detect_jvm(project_root),
        detect_go(project_root),
        detect_php(project_root),
    ]
    .into_iter()
    .flatten()
    .collect();
    if found.is_empty() {
        // Project khác thường kèm vài script Python: chỉ xét khi không có file cấu hình nào.
        return detect_python(project_root).into_iter().collect();
    }
    found
}

fn detect_cargo(project_root: &Path) -> Option<TestRunnerInfo> {
    if project_root.join("Cargo.toml").exists() {
        return Some(TestRunnerInfo {
            name: "Cargo Test".to_string(),
            command: "cargo".to_string(),
            // Mặc định cargo dừng ở file test hỏng đầu tiên: sẽ không biết các lỗi có sẵn ở file sau.
            args: vec!["test".to_string(), "--no-fail-fast".to_string()],
            extra_runs: vec![],
            note: None,
            available: has_binary("cargo"),
            ask: None,
        });
    }
    None
}

fn detect_npm(project_root: &Path) -> Option<TestRunnerInfo> {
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
                    let mut info = TestRunnerInfo {
                        name: "npm test".to_string(),
                        command: "npm".to_string(),
                        args: vec!["test".to_string()],
                        extra_runs: vec![],
                        note: None,
                        available: has_binary("npm"),
                        ask: None,
                    };
                    match npm_scripts::choose(project_root, &val) {
                        Choice::AsIs => {}
                        Choice::Ask(why) => info.ask = Some(why),
                        Choice::Only { scripts, skipped } => {
                            let mut runs = scripts.iter().map(|s| vec!["run".into(), s.clone()]);
                            info.args = runs.next().unwrap_or_default();
                            info.extra_runs = runs.collect();
                            info.name = format!("npm run {}", scripts.join(", "));
                            info.note = Some(format!(
                                "chỉ chạy `{}`, bỏ qua các bước ghi file của `npm test`: `{}`",
                                info.command_line(),
                                skipped.join("`, `")
                            ));
                        }
                    }
                    return Some(info);
                }
            }
        }
    }
    None
}

/// Maven/Gradle: dùng wrapper của project nếu có (đúng phiên bản), không thì bản cài trên máy.
/// Cả hai mặc định dừng ở module hỏng đầu tiên nên phải yêu cầu chạy tiếp.
fn detect_jvm(root: &Path) -> Option<TestRunnerInfo> {
    const MAVEN: &[&str] = &["pom.xml"];
    const GRADLE: &[&str] = &[
        "settings.gradle",
        "settings.gradle.kts",
        "build.gradle",
        "build.gradle.kts",
    ];
    let runner = |files: &[&str], name: &str, wrapper: &str, tool: &str, args: &[&str]| {
        if !files.iter().any(|f| root.join(f).exists()) {
            return None;
        }
        let wrapped = root.join(wrapper_file(wrapper)).exists();
        Some(TestRunnerInfo {
            name: name.to_string(),
            command: if wrapped { wrapper } else { tool }.to_string(),
            args: args.iter().map(|a| a.to_string()).collect(),
            extra_runs: vec![],
            note: None,
            available: wrapped || has_binary(tool),
            ask: None,
        })
    };
    let maven = ["-B", "--fail-at-end", "test"];
    let gradle = ["test", "--continue", "--console=plain"];
    let mut found: Vec<TestRunnerInfo> = [
        runner(MAVEN, "Maven", "mvnw", "mvn", &maven),
        runner(GRADLE, "Gradle", "gradlew", "gradle", &gradle),
    ]
    .into_iter()
    .flatten()
    .collect();
    // Project có cả hai: ưu tiên cái kèm wrapper, rồi cái chạy được trên máy này.
    found.sort_by_key(|r| (!is_wrapper(&r.command), !r.available));
    found.into_iter().next()
}

const PHP_NO_VENDOR: &str =
    "chưa có PHPUnit/Pest trong thư mục vendor; người dùng cần cài thư viện (`composer install`)";

/// PHPUnit hoặc Pest cài qua Composer. Gọi thẳng file trong `vendor/bin` thay vì script `test` của
/// `composer.json`, vì script thường kèm cả bước sửa định dạng và phân tích tĩnh.
fn detect_php(root: &Path) -> Option<TestRunnerInfo> {
    let raw = fs::read_to_string(root.join("composer.json")).ok()?;
    let pkg: serde_json::Value = serde_json::from_str(&raw).ok()?;
    let needs = |name: &str| {
        ["require", "require-dev"]
            .iter()
            .any(|k| pkg[*k].get(name).is_some())
    };
    let bin = pkg["config"]["bin-dir"]
        .as_str()
        .map(|d| d.trim_end_matches('/').to_string())
        .filter(|d| safe_join(root, d).is_some())
        .unwrap_or_else(|| "vendor/bin".to_string());
    let has = |tool: &str| root.join(&bin).join(tool).is_file();
    let configured = ["phpunit.xml", "phpunit.xml.dist", "phpunit.dist.xml"]
        .iter()
        .any(|f| root.join(f).exists());
    // Pest chạy được cả test kiểu PHPUnit; chiều ngược lại thì không.
    let tool = if needs("pestphp/pest") {
        "pest"
    } else if needs("phpunit/phpunit") || configured {
        "phpunit"
    } else {
        return None;
    };
    let php = has_binary("php");
    Some(TestRunnerInfo {
        name: if tool == "pest" { "Pest" } else { "PHPUnit" }.to_string(),
        command: "php".to_string(),
        args: [&format!("{bin}/{tool}"), "--no-coverage", "--colors=never"]
            .iter()
            .map(|a| a.to_string())
            .collect(),
        extra_runs: vec![],
        note: (php && !has(tool)).then(|| PHP_NO_VENDOR.to_string()),
        available: php && has(tool),
        ask: None,
    })
}

fn detect_go(root: &Path) -> Option<TestRunnerInfo> {
    root.join("go.mod").exists().then(|| TestRunnerInfo {
        name: "go test".to_string(),
        command: "go".to_string(),
        args: vec!["test".to_string(), "./...".to_string()],
        extra_runs: vec![],
        note: None,
        available: has_binary("go"),
        ask: None,
    })
}

const MAX_PY_DEPTH: usize = 12;

/// Mọi file test Python trong project (`test*.py`, `*_test.py`), theo đường dẫn tương đối dùng `/`.
/// Quét đệ quy như pytest; bỏ qua thư mục ẩn, dependency và virtualenv.
fn python_test_files(root: &Path) -> Vec<String> {
    fn walk(dir: &Path, prefix: &str, depth: usize, out: &mut Vec<String>) {
        let Ok(rd) = fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                let skip = name.starts_with('.')
                    || name == "site-packages"
                    || crate::engine::context::SKIP_DIRS.contains(&name.as_str())
                    || e.path().join("pyvenv.cfg").exists();
                if !skip && depth < MAX_PY_DEPTH {
                    walk(&e.path(), &format!("{prefix}{name}/"), depth + 1, out);
                }
            } else {
                let n = name.to_lowercase();
                if n.ends_with(".py") && (n.starts_with("test") || n.ends_with("_test.py")) {
                    out.push(format!("{prefix}{name}"));
                }
            }
        }
    }
    let mut out = Vec::new();
    walk(root, "", 0, &mut out);
    out.sort();
    out
}

/// File có test mà unittest sẽ bỏ qua lặng lẽ: import pytest, hàm `test*` ở cấp module, hoặc class
/// `Test*` không kế thừa gì. File không đọc được cũng tính, vì không chứng minh được điều ngược lại.
fn has_pytest_style_tests(path: &Path) -> bool {
    let Ok(content) = fs::read_to_string(path) else {
        return true;
    };
    content.lines().any(|l| {
        let bare_class = l.strip_prefix("class Test").is_some_and(|r| {
            let r: String = r.chars().filter(|c| !c.is_whitespace()).collect();
            let tail = r.trim_start_matches(|c: char| c.is_alphanumeric() || c == '_');
            tail.starts_with(':') || tail.starts_with("():") || tail.starts_with("(object):")
        });
        let t = l.trim_start();
        bare_class
            || l.starts_with("def test")
            || l.starts_with("async def test")
            || t.starts_with("import pytest")
            || t.starts_with("from pytest")
    })
}

fn pytest_configured(root: &Path) -> bool {
    let has = |file: &str, needle: &str| {
        fs::read_to_string(root.join(file)).is_ok_and(|c| c.contains(needle))
    };
    root.join("pytest.ini").exists()
        || root.join("conftest.py").exists()
        || has("pyproject.toml", "pytest")
        || has("setup.cfg", "[tool:pytest]")
        || has("tox.ini", "[pytest]")
}

/// Chọn runner cho Python. unittest chỉ được dùng khi nó chạy được mọi file test; nếu không thì yêu
/// cầu pytest, kể cả khi pytest chưa cài: thà báo thiếu công cụ còn hơn báo pass giả.
fn detect_python(root: &Path) -> Option<TestRunnerInfo> {
    let files = python_test_files(root);
    let installed = |tool: &str| venv_tool(root, tool).is_some() || has_binary(tool);
    // Nêu tên file test thật (`test_*.py`) trước file chỉ tình cờ bắt đầu bằng "test" (`testapp.py`).
    let is_named_test = |f: &&String| {
        let base = f.rsplit('/').next().unwrap_or(f).to_lowercase();
        base.starts_with("test_") || base.ends_with("_test.py")
    };
    let (named, other): (Vec<&String>, Vec<&String>) = files.iter().partition(is_named_test);
    let pytest_only = named
        .into_iter()
        .chain(other)
        .find(|f| has_pytest_style_tests(&root.join(f)));
    // Tương thích ngược: có pyproject.toml thì ưu tiên pytest nếu đã cài hoặc chưa thấy file test nào.
    let prefer =
        || root.join("pyproject.toml").exists() && (files.is_empty() || installed("pytest"));
    if pytest_only.is_some() || pytest_configured(root) || prefer() {
        let available = installed("pytest");
        return Some(TestRunnerInfo {
            name: "pytest".to_string(),
            command: "pytest".to_string(),
            args: Vec::new(),
            extra_runs: vec![],
            available,
            // Chỉ cần giải thích khi thiếu pytest: vì sao không chạy tạm bằng unittest.
            note: pytest_only.filter(|_| !available).map(|f| {
                format!("{f} có test kiểu pytest, unittest sẽ bỏ qua nên không được dùng thay thế")
            }),
            ask: None,
        });
    }
    let mut runs = unittest_runs(root, &files).into_iter();
    let args = runs.next()?;
    let command = ["python", "python3"]
        .into_iter()
        .find(|c| installed(c))
        .unwrap_or("python");
    Some(TestRunnerInfo {
        name: "python unittest".to_string(),
        command: command.to_string(),
        args,
        extra_runs: runs.collect(),
        available: installed(command),
        note: None,
        ask: None,
    })
}

/// Các lần chạy unittest để phủ hết `files`. unittest chỉ đi vào thư mục con là package
/// (`__init__.py`), nên mỗi thư mục không phải package cần một lần chạy riêng. unittest cũng mặc định
/// bỏ qua `*_test.py`, nên khi có kiểu tên đó phải truyền mẫu khớp cả hai.
fn unittest_runs(root: &Path, files: &[String]) -> Vec<Vec<String>> {
    let mut starts: std::collections::BTreeMap<&str, bool> = Default::default();
    for f in files {
        let mut dir = f.rsplit_once('/').map_or("", |(d, _)| d);
        while !dir.is_empty() && root.join(dir).join("__init__.py").exists() {
            dir = dir.rsplit_once('/').map_or("", |(d, _)| d);
        }
        *starts.entry(dir).or_default() |= f.to_lowercase().ends_with("_test.py");
    }
    starts
        .into_iter()
        .map(|(dir, suffix)| {
            let mut args = vec!["-m", "unittest"];
            if suffix || !dir.is_empty() {
                args.extend(["discover", "-s", if dir.is_empty() { "." } else { dir }]);
            }
            if suffix {
                args.extend(["-p", "*test*.py"]);
            }
            args.into_iter().map(String::from).collect()
        })
        .collect()
}

pub fn run_detected_tests(project_root: &Path) -> Result<(String, bool)> {
    let selection = runner_select::select(project_root, detect_test_runners(project_root));
    if selection.runners.is_empty() {
        return Ok((
            "Verification Status: Not Verified\nReason: No test runner detected in project."
                .to_string(),
            true,
        ));
    }
    let mut ok = true;
    let mut reports: Vec<String> = selection
        .note
        .iter()
        .map(|n| format!("Note: {n}"))
        .collect();
    for runner in &selection.runners {
        let (report, passed) = run_one(project_root, runner)?;
        ok &= passed;
        reports.push(report);
    }
    Ok((reports.join("\n\n"), ok))
}

fn run_one(project_root: &Path, runner: &TestRunnerInfo) -> Result<(String, bool)> {
    if runner.needs_install() {
        return Ok((
            format!(
                "Verification Status: Not Verified
Reason: {}",
                runner.missing_reason()
            ),
            false,
        ));
    }
    if !runner.available {
        return Ok((
            format!(
                "Verification Status: Not Verified\nReason: Detected {} ({}) but binary is not available on PATH.{}",
                runner.name,
                runner.command,
                runner.note.as_ref().map(|n| format!("\nNote: {n}")).unwrap_or_default()
            ),
            false,
        ));
    }

    if let Some(why) = &runner.ask {
        return Ok((
            format!("Verification Status: Not Verified\nReason: {why}"),
            false,
        ));
    }

    let stamps = Stamps::take(project_root);
    // Chạy hết mọi lần, kể cả khi một lần fail, để báo cáo đủ lỗi.
    let mut ok = true;
    let mut no_tests = false;
    let mut not_launched = None;
    let mut text = Vec::new();
    for args in runner.runs() {
        let output = project_command(project_root, &runner.command)
            .args(args)
            .args(no_background(&runner.command))
            .current_dir(project_root)
            .output()?;
        ok &= output.status.success();
        let stdout = strip_ansi(&String::from_utf8_lossy(&output.stdout));
        let stdout = pao::expand(&stdout).unwrap_or(stdout);
        let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
        no_tests |= ran_no_tests(&format!("{stdout}\n{stderr}"), args);
        if !output.status.success() && not_launched.is_none() {
            let all = format!("{stdout}\n{stderr}");
            not_launched = if all.trim().is_empty() {
                let code = output.status.code();
                let code = code.map_or("không rõ".to_string(), |c| c.to_string());
                Some(format!("lệnh thoát với mã {code} mà không in gì ra"))
            } else {
                launch_failure(&all).map(|l| l.trim_end_matches([',', '.']).to_string())
            };
        }
        for part in [stdout, stderr] {
            if !part.trim().is_empty() {
                text.push(part.trim().to_string());
            }
        }
    }
    let status = if let Some(why) = not_launched {
        let install = runner_select::js_install_hint(project_root)
            .filter(|_| runner.command == "npm")
            .map(|cmd| format!(" (chưa có node_modules, cần `{cmd}`)"))
            .unwrap_or_default();
        format!("Not Verified (Tests Could Not Start)\nReason: {why}{install}. Đây là lỗi môi trường, không phải lỗi code")
    } else if !ok {
        "Not Verified (Tests Failed)".to_string()
    } else if no_tests {
        format!("Not Verified (No Tests Ran)\nReason: {NO_TESTS_HINT}")
    } else {
        "Verified".to_string()
    };
    let ok = ok && !no_tests;
    if text.is_empty() {
        text.push("(lệnh không in gì ra)".to_string());
    }
    let notes: String = [runner.note.clone(), stamps.warning(project_root)]
        .into_iter()
        .flatten()
        .map(|n| format!("Note: {n}\n"))
        .collect();
    let report = format!(
        "Runner: {} ({})\nVerification Status: {}\n{notes}--- Output ---\n{}",
        runner.name,
        runner.command_line(),
        status,
        text.join("\n")
    );

    Ok((report, ok))
}

pub fn build_review_report(project_root: &Path, detected_agents: &[String]) -> String {
    let reviewer_mode = if detected_agents.len() > 1 {
        format!(
            "Structured Self-Review (agent configs found: {}; not proof of an independent reviewer)",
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

fn collect_markdown_files(dir: &Path, prefix: &str, out: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() && path.extension().and_then(|s| s.to_str()) == Some("md") {
            if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
                let rel = if prefix.is_empty() {
                    name.to_string()
                } else {
                    format!("{prefix}/{name}")
                };
                out.push((rel, path));
            }
        }
    }
}

fn extract_local_links(content: &str) -> Vec<String> {
    let mut links = Vec::new();
    let mut rest = content;
    while let Some(open_idx) = rest.find("](") {
        let after = &rest[open_idx + 2..];
        if let Some(close_idx) = after.find(')') {
            let target = after[..close_idx].trim();
            if !target.is_empty()
                && !target.starts_with("http://")
                && !target.starts_with("https://")
                && !target.starts_with('#')
                && !target.starts_with("mailto:")
                && !target.starts_with("file://")
                && !target.contains(' ')
            {
                let clean = target.split('#').next().unwrap_or(target).trim();
                if !clean.is_empty() {
                    links.push(clean.to_string());
                }
            }
            rest = &after[close_idx + 1..];
        } else {
            break;
        }
    }
    links
}

/// Link bắt đầu bằng `/` tính từ gốc: gốc repo (GitHub) hoặc gốc trang tài liệu (`docs/`). Không có
/// đuôi file (`/using_pro`) thì đó là đường dẫn trang web, không kiểm tra được nên không báo hỏng.
fn link_ok(project_root: &Path, parent: &Path, link: &str) -> bool {
    let Some(rooted) = link.strip_prefix('/') else {
        // Trang tài liệu (VitePress, Docusaurus...) viết `./usage/ffmpeg` cho `usage/ffmpeg.md`. File ở
        // gốc project thì đọc trên GitHub, nơi link như vậy hỏng thật.
        let page = link.split('?').next().unwrap_or(link).trim_end_matches('/');
        return link_exists(parent, link)
            || parent != project_root && link_exists(parent, &format!("{page}.md"))
            || is_github_page(project_root, parent, link);
    };
    let path = rooted.split('?').next().unwrap_or(rooted);
    Path::new(path).extension().is_none()
        || link_exists(project_root, rooted)
        || link_exists(&project_root.join("docs"), rooted)
}

/// Trang của repo trên GitHub, không phải file: `../../security/policy` trong README ở gốc được mở từ
/// `/<owner>/<repo>/blob/<branch>/` nên trỏ tới `/<owner>/<repo>/security/policy`.
fn is_github_page(project_root: &Path, parent: &Path, link: &str) -> bool {
    const PAGES: &[&str] = &[
        "actions",
        "blob",
        "commits",
        "compare",
        "contributors",
        "discussions",
        "fork",
        "graphs",
        "issues",
        "labels",
        "milestones",
        "network",
        "packages",
        "projects",
        "pull",
        "pulls",
        "raw",
        "releases",
        "security",
        "stargazers",
        "tags",
        "tree",
        "wiki",
    ];
    let Ok(inside) = parent.strip_prefix(project_root) else {
        return false;
    };
    let mut rest = link.strip_prefix("./").unwrap_or(link);
    let mut ups = 0;
    while let Some(r) = rest.strip_prefix("../") {
        rest = r;
        ups += 1;
    }
    let page = rest.split(['/', '?']).next().unwrap_or(rest);
    ups == inside.components().count() + 2 && PAGES.contains(&page)
}

/// Link trong Markdown có thể được mã hóa phần trăm (`%E6%9C%AF.md`, `my%20file.md`) và có `?query`.
fn link_exists(parent: &Path, link: &str) -> bool {
    let plain = link.trim_start_matches('<').trim_end_matches('>');
    let no_query = plain.split('?').next().unwrap_or(plain);
    [link, plain, no_query].iter().any(|l| {
        parent.join(l).exists() || percent_decode(l).is_some_and(|d| parent.join(d).exists())
    })
}

fn percent_decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let hex = std::str::from_utf8(b.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn read_cargo_version(project_root: &Path) -> Option<String> {
    let raw = fs::read_to_string(project_root.join("Cargo.toml")).ok()?;
    for line in raw.lines() {
        let trimmed = line.trim();
        if let Some(val) = trimmed.strip_prefix("version") {
            let val = val.trim().strip_prefix('=')?.trim();
            let ver = val.trim_matches('"').trim_matches('\'');
            if !ver.is_empty() {
                return Some(ver.to_string());
            }
        }
    }
    None
}

/// File ghi lịch sử thay đổi của project, ở gốc hoặc trong thư mục tài liệu.
pub fn find_changelog(project_root: &Path) -> Option<String> {
    const NAMES: &[&str] = &[
        "changelog",
        "changes",
        "history",
        "news",
        "releases",
        "release-notes",
        "release_notes",
        "versions",
        "whatsnew",
    ];
    for dir in ["", "docs", "doc"] {
        let Ok(entries) = fs::read_dir(project_root.join(dir)) else {
            continue;
        };
        let mut names: Vec<String> = entries
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|n| {
                let lower = n.to_lowercase();
                let (stem, ext) = lower.rsplit_once('.').unwrap_or((&lower, ""));
                NAMES.contains(&stem) && ["", "md", "rst", "txt", "adoc"].contains(&ext)
            })
            .collect();
        names.sort();
        if let Some(n) = names.into_iter().next() {
            return Some(if dir.is_empty() {
                n
            } else {
                format!("{dir}/{n}")
            });
        }
    }
    None
}

pub fn audit_project_docs(project_root: &Path) -> DocSyncAudit {
    let mut md_files = Vec::new();
    collect_markdown_files(project_root, "", &mut md_files);
    collect_markdown_files(&project_root.join("docs"), "docs", &mut md_files);
    md_files.sort_by(|a, b| a.0.cmp(&b.0));

    let mut issues = Vec::new();
    let scanned_files: Vec<String> = md_files.iter().map(|(rel, _)| rel.clone()).collect();

    for (rel, path) in &md_files {
        let Ok(content) = fs::read_to_string(path) else {
            continue;
        };
        let parent = path.parent().unwrap_or(project_root);
        for link in extract_local_links(&content) {
            if !link_ok(project_root, parent, &link) {
                issues.push(format!("{rel}: broken local link ({link})"));
            }
        }
    }

    if let Some(cargo_ver) = read_cargo_version(project_root) {
        let readme_path = project_root.join("README.md");
        if let Ok(readme) = fs::read_to_string(readme_path) {
            if readme.contains("pxh-v") && !readme.contains(&format!("v{cargo_ver}")) {
                issues.push(format!(
                    "README.md: release reference does not match Cargo.toml v{cargo_ver}"
                ));
            }
        }
    }

    DocSyncAudit {
        scanned_files,
        issues,
    }
}
