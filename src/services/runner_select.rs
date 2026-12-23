//! Dự án có nhiều bộ test (Laravel + Vue, Django + React...): chọn bộ test theo loại file đang sửa.
//! Chạy nhầm bộ thì hoặc bị chặn vô ích, hoặc tệ hơn là "pass" mà không kiểm tra gì về thay đổi.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use crate::engine::repo::changed_files;
use crate::services::engineering::TestRunnerInfo;

/// Phần code mà một file thuộc về; None nếu file không nói lên điều đó (tài liệu, JSON, CSS...).
fn side_of(path: &str) -> Option<&'static str> {
    let name = path.rsplit('/').next().unwrap_or(path).to_lowercase();
    match name.as_str() {
        "package.json" | "package-lock.json" | "pnpm-lock.yaml" | "yarn.lock" => return Some("js"),
        "composer.json" | "composer.lock" => return Some("php"),
        "cargo.toml" | "cargo.lock" => return Some("rust"),
        "go.mod" | "go.sum" => return Some("go"),
        "pyproject.toml" | "requirements.txt" | "setup.py" | "setup.cfg" => return Some("python"),
        "pom.xml" => return Some("jvm"),
        _ => {}
    }
    match name.rsplit_once('.')?.1 {
        "js" | "jsx" | "mjs" | "cjs" | "ts" | "tsx" | "mts" | "cts" | "vue" | "svelte"
        | "astro" => Some("js"),
        "php" => Some("php"),
        "rs" => Some("rust"),
        "go" => Some("go"),
        "py" | "pyi" => Some("python"),
        "java" | "kt" | "kts" | "groovy" | "gradle" | "scala" => Some("jvm"),
        _ => None,
    }
}

fn side_of_runner(command: &str) -> &'static str {
    match command {
        "npm" => "js",
        "php" => "php",
        "cargo" => "rust",
        "go" => "go",
        c if c.starts_with("py") => "python",
        _ => "jvm",
    }
}

pub struct Selection {
    pub runners: Vec<TestRunnerInfo>,
    /// Vì sao không chạy hết mọi bộ test.
    pub note: Option<String>,
    /// false: không rõ thay đổi thuộc phần nào nên chạy mọi bộ chạy được.
    pub certain: bool,
}

fn names(runners: &[TestRunnerInfo]) -> String {
    let n: Vec<&str> = runners.iter().map(|r| r.name.as_str()).collect();
    n.join(", ")
}

/// Bộ test cần chạy cho các file đang thay đổi so với commit gần nhất.
pub fn select(root: &Path, all: Vec<TestRunnerInfo>) -> Selection {
    if all.len() < 2 {
        return Selection {
            runners: all,
            note: None,
            certain: true,
        };
    }
    let sides: BTreeSet<&str> = changed_files(root)
        .unwrap_or_default()
        .iter()
        .filter_map(|f| side_of(f))
        .collect();
    choose(all, &sides)
}

fn choose(all: Vec<TestRunnerInfo>, sides: &BTreeSet<&str>) -> Selection {
    let (needed, other): (Vec<_>, Vec<_>) = all
        .iter()
        .cloned()
        .partition(|r| sides.contains(side_of_runner(&r.command)));
    if !needed.is_empty() {
        let note = (!other.is_empty()).then(|| {
            format!(
                "dự án có nhiều bộ test; chỉ chạy {} theo loại file đang sửa, không chạy {}",
                names(&needed),
                names(&other)
            )
        });
        return Selection {
            runners: needed,
            note,
            certain: true,
        };
    }
    let (ready, not): (Vec<_>, Vec<_>) = all
        .iter()
        .cloned()
        .partition(|r| r.available && r.ask.is_none());
    if ready.is_empty() {
        return Selection {
            runners: all.into_iter().take(1).collect(),
            note: None,
            certain: true,
        };
    }
    let note = (!not.is_empty()).then(|| format!("chưa chạy được bộ test {}", names(&not)));
    Selection {
        runners: ready,
        note,
        certain: false,
    }
}

/// Lệnh cài thư viện khi `package.json` có khai báo mà chưa có `node_modules`.
pub fn js_install_hint(root: &Path) -> Option<&'static str> {
    let raw = fs::read_to_string(root.join("package.json")).ok()?;
    let pkg: serde_json::Value = serde_json::from_str(&raw).ok()?;
    let has_deps = ["dependencies", "devDependencies"]
        .iter()
        .any(|k| pkg[*k].as_object().is_some_and(|m| !m.is_empty()));
    let root = std::path::absolute(root).ok()?;
    let installed = root.join(".pnp.cjs").exists()
        || root
            .ancestors()
            .any(|d| d.join("node_modules").join(".bin").exists());
    if !has_deps || installed || root.join("node_modules").exists() {
        return None;
    }
    let lock = |f: &str| root.join(f).exists();
    Some(if lock("pnpm-lock.yaml") {
        "pnpm install"
    } else if lock("yarn.lock") {
        "yarn install"
    } else if lock("bun.lock") || lock("bun.lockb") {
        "bun install"
    } else {
        "npm install"
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn runner(command: &str, available: bool) -> TestRunnerInfo {
        TestRunnerInfo {
            name: command.into(),
            command: command.into(),
            args: vec![],
            extra_runs: vec![],
            available,
            note: None,
            ask: None,
        }
    }

    fn pick(files: &[&str], php_ready: bool) -> (Vec<String>, bool, bool) {
        let all = vec![runner("npm", true), runner("php", php_ready)];
        let sides = files.iter().filter_map(|f| side_of(f)).collect();
        let s = choose(all, &sides);
        (
            s.runners.into_iter().map(|r| r.name).collect(),
            s.certain,
            s.note.is_some(),
        )
    }

    #[test]
    fn suite_follows_the_edited_files() {
        let v = |n: &[&str]| n.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            pick(&["app/User.php", "README.md"], true),
            (v(&["php"]), true, true)
        );
        assert_eq!(
            pick(&["resources/js/App.vue"], true),
            (v(&["npm"]), true, true)
        );
        assert_eq!(
            pick(&["a.php", "b.ts"], true),
            (v(&["npm", "php"]), true, false)
        );
        // Không rõ: chạy mọi bộ chạy được.
        assert_eq!(
            pick(&["data.json"], true),
            (v(&["npm", "php"]), false, false)
        );
        assert_eq!(pick(&[], false), (v(&["npm"]), false, true));
        // Sửa PHP mà chưa cài PHPUnit: phải báo thiếu, không được thay bằng npm.
        assert_eq!(pick(&["a.php"], false), (v(&["php"]), true, true));
    }
}
