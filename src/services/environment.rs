//! Môi trường project cần: đọc `package.json`, `composer.json`, `pyproject.toml`..., đối chiếu với máy
//! rồi nêu thứ đã có, thứ còn thiếu và lệnh cài. Chỉ đọc, không bao giờ tự cài.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::time::Duration;

use serde_json::Value;

use crate::engine::exec::{resolve_program, run_with_timeout};
use crate::services::engineering::detect_test_runner;
use crate::services::runner_select::js_install_hint;

const PROBE: Duration = Duration::from_secs(10);

#[derive(Debug, Default)]
pub struct Environment {
    pub ready: Vec<String>,
    pub missing: Vec<Missing>,
    /// Lệnh chạy sau khi cài để biết môi trường dùng được.
    pub confirm: Option<String>,
}

#[derive(Debug, PartialEq)]
pub struct Missing {
    pub what: String,
    pub fix: String,
}

impl Environment {
    fn need(&mut self, what: impl Into<String>, fix: impl Into<String>) {
        self.missing.push(Missing {
            what: what.into(),
            fix: fix.into(),
        });
    }

    /// Công cụ `name`: có đủ phiên bản tối thiểu hay không. true = chạy được.
    fn tool(
        &mut self,
        root: &Path,
        name: &str,
        program: &str,
        spec: Option<&str>,
        get: &str,
    ) -> bool {
        let Some(have) = version_of(root, program) else {
            self.need(name, format!("cài từ {get}"));
            return false;
        };
        let label = format!("{name} {}", show(have));
        match spec.and_then(|s| minimum(s).map(|m| (s, m))) {
            Some((s, min)) if have < min => {
                self.need(
                    format!("{name} bản {s} (đang có {})", show(have)),
                    format!("cài bản mới từ {get}"),
                );
            }
            _ => self.ready.push(label),
        }
        true
    }
}

type Version = (u32, u32, u32);

fn show(v: Version) -> String {
    format!("{}.{}.{}", v.0, v.1, v.2)
}

/// Số phiên bản đầu tiên trong `s` ("v22.1.0", "PHP 8.3.1 (cli)", "go version go1.22").
fn first_version(s: &str) -> Option<Version> {
    let start = s.find(|c: char| c.is_ascii_digit())?;
    let text: String = s[start..]
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    let mut n = text.split('.').map(|p| p.parse().unwrap_or(0));
    Some((n.next()?, n.next().unwrap_or(0), n.next().unwrap_or(0)))
}

/// Phiên bản thấp nhất mà ràng buộc chấp nhận (`^18 || >=20.1`, `>=3.10,<4`, `~8.2`). None = không có
/// cận dưới, hoặc không hiểu ràng buộc.
fn minimum(spec: &str) -> Option<Version> {
    spec.split("||")
        .map(|alt| {
            alt.split([',', ' '])
                .map(str::trim)
                .filter(|c| !c.is_empty() && !c.starts_with(['<', '!']))
                .find_map(first_version)
        })
        .collect::<Option<Vec<_>>>()?
        .into_iter()
        .min()
}

/// None khi không chạy được (gồm cả `python` giả của Microsoft Store).
fn version_of(root: &Path, program: &str) -> Option<Version> {
    let arg = match program {
        "go" => "version",
        _ => "--version",
    };
    let r = run_with_timeout(program, &[arg.to_string()], root, PROBE);
    r.success.then(|| first_version(&r.output)).flatten()
}

fn json(path: &Path) -> Option<Value> {
    serde_json::from_str(
        fs::read_to_string(path)
            .ok()?
            .trim_start_matches('\u{feff}'),
    )
    .ok()
}

fn keys(v: &Value) -> Vec<String> {
    v.as_object()
        .map(|m| m.keys().cloned().collect())
        .unwrap_or_default()
}

fn shown(names: &[String]) -> String {
    let head = names[..names.len().min(6)].join(", ");
    if names.len() > 6 {
        format!("{head} và {} thư viện khác", names.len() - 6)
    } else {
        head
    }
}

fn node(root: &Path, env: &mut Environment) {
    let Some(pkg) = json(&root.join("package.json")) else {
        return;
    };
    let nvmrc = fs::read_to_string(root.join(".nvmrc")).unwrap_or_default();
    let works = env.tool(
        root,
        "Node.js",
        "node",
        pkg["engines"]["node"]
            .as_str()
            .or(Some(nvmrc.trim()).filter(|v| !v.is_empty())),
        "https://nodejs.org (bản LTS)",
    );
    let lock = |f: &str| root.join(f).exists();
    let manager = if lock("pnpm-lock.yaml") {
        "pnpm"
    } else if lock("yarn.lock") {
        "yarn"
    } else if lock("bun.lock") || lock("bun.lockb") {
        "bun"
    } else {
        "npm"
    };
    if works && manager != "npm" && version_of(root, manager).is_none() {
        env.need(manager, format!("`npm install -g {manager}`"));
    }
    if let Some(cmd) = js_install_hint(root) {
        env.need("thư viện Node (chưa có `node_modules`)", format!("`{cmd}`"));
    } else if !lock(".pnp.cjs") {
        // Đã cài nhưng thiếu vài gói: thường là `package.json` vừa được thêm thư viện.
        let base = std::path::absolute(root).unwrap_or_else(|_| root.to_path_buf());
        let absent: Vec<String> = ["dependencies", "devDependencies"]
            .iter()
            .flat_map(|k| keys(&pkg[*k]))
            .filter(|d| {
                !base
                    .ancestors()
                    .any(|a| a.join("node_modules").join(d).exists())
            })
            .collect();
        if absent.is_empty() {
            env.ready.push("thư viện Node".into());
        } else {
            env.need(
                format!("thư viện Node: {}", shown(&absent)),
                format!("`{manager} install`"),
            );
        }
    }
    let script = |n: &str| pkg["scripts"][n].is_string();
    if env.confirm.is_none() {
        env.confirm = if script("test") {
            Some("npm test".into())
        } else {
            script("build").then(|| "npm run build".into())
        };
    }
}

fn php(root: &Path, env: &mut Environment) {
    let Some(composer) = json(&root.join("composer.json")) else {
        return;
    };
    let require = &composer["require"];
    let works = env.tool(
        root,
        "PHP",
        "php",
        require["php"].as_str(),
        "https://www.php.net/downloads",
    );
    let wanted: Vec<String> = keys(require)
        .into_iter()
        .filter_map(|k| k.strip_prefix("ext-").map(str::to_lowercase))
        .collect();
    if works && !wanted.is_empty() {
        let r = run_with_timeout("php", &["-m".to_string()], root, PROBE);
        let have: BTreeSet<String> = r.output.lines().map(|l| l.trim().to_lowercase()).collect();
        let absent: Vec<String> = wanted
            .into_iter()
            .filter(|e| r.success && !have.contains(e) && !have.contains(&format!("zend {e}")))
            .collect();
        if !absent.is_empty() {
            env.need(
                format!("extension PHP: {}", shown(&absent)),
                "bật trong `php.ini`",
            );
        }
    }
    let packages = ["require", "require-dev"]
        .iter()
        .flat_map(|k| keys(&composer[*k]))
        .any(|k| k.contains('/'));
    if packages && !root.join("vendor/autoload.php").exists() {
        if resolve_program("composer").components().count() < 2
            && version_of(root, "composer").is_none()
        {
            env.need("Composer", "cài từ https://getcomposer.org/download");
        }
        env.need("thư viện PHP (chưa có `vendor`)", "`composer install`");
    } else if packages {
        env.ready.push("thư viện PHP".into());
    }
}

/// Tên gói đứng đầu một dòng yêu cầu (`Django[argon2]>=5`). None với tùy chọn, URL và gói có điều kiện.
fn requirement(line: &str) -> Option<String> {
    let line = line.split('#').next().unwrap_or_default().trim();
    if line.is_empty() || line.starts_with('-') || line.contains([';', '/', '\\']) {
        return None;
    }
    let name: String = line
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        .collect();
    (!name.is_empty()).then_some(name)
}

/// `requires-python` và `dependencies` trong mục `[project]` của pyproject.toml.
fn pyproject(text: &str) -> (Option<String>, Vec<String>) {
    let mut section = "";
    let mut python = None;
    let mut deps = Vec::new();
    let mut in_deps = false;
    for line in text.lines() {
        let l = line.trim();
        if !in_deps && l.starts_with('[') {
            section = l;
            continue;
        }
        if section != "[project]" {
            continue;
        }
        let mut items = l;
        if !in_deps {
            let Some((key, value)) = l.split_once('=') else {
                continue;
            };
            match key.trim() {
                "requires-python" => {
                    python = Some(value.trim().trim_matches(['"', '\'']).to_string());
                    continue;
                }
                "dependencies" => {
                    in_deps = true;
                    items = value.trim();
                }
                _ => continue,
            }
        }
        // Mỗi chuỗi trong ngoặc là một gói; `]` ngoài chuỗi kết thúc danh sách.
        let mut quote = None;
        let mut word = String::new();
        for c in items.chars() {
            match quote {
                Some(q) if c == q => {
                    deps.extend(requirement(&word));
                    word.clear();
                    quote = None;
                }
                Some(_) => word.push(c),
                None if c == '"' || c == '\'' => quote = Some(c),
                None if c == '#' => break,
                None if c == ']' => in_deps = false,
                None => {}
            }
        }
    }
    (python, deps)
}

fn python(root: &Path, env: &mut Environment) {
    let project = fs::read_to_string(root.join("pyproject.toml")).ok();
    let list = fs::read_to_string(root.join("requirements.txt")).ok();
    if project.is_none() && list.is_none() {
        return;
    }
    let (spec, mut deps) = project.as_deref().map(pyproject).unwrap_or_default();
    deps.extend(
        list.as_deref()
            .unwrap_or_default()
            .lines()
            .filter_map(requirement),
    );
    let program = if cfg!(windows) || version_of(root, "python").is_some() {
        "python"
    } else {
        "python3"
    };
    if !env.tool(
        root,
        "Python",
        program,
        spec.as_deref(),
        "https://www.python.org/downloads",
    ) || deps.is_empty()
    {
        return;
    }
    // Hỏi chính Python của project xem gói nào chưa cài.
    const ASK: &str = "import sys\nfrom importlib.metadata import distribution as d\nfor n in sys.argv[1:]:\n    try: d(n)\n    except Exception: print('thieu:'+n)";
    let mut args = vec!["-c".to_string(), ASK.to_string()];
    args.extend(deps);
    let r = run_with_timeout(program, &args, root, PROBE);
    if !r.success {
        return;
    }
    let absent: Vec<String> = r
        .output
        .lines()
        .filter_map(|l| l.trim().strip_prefix("thieu:"))
        .map(String::from)
        .collect();
    if absent.is_empty() {
        env.ready.push("thư viện Python".into());
        return;
    }
    let has = |f: &str| root.join(f).exists();
    let pip = if cfg!(windows) {
        ".venv\\Scripts\\python -m pip"
    } else {
        ".venv/bin/python -m pip"
    };
    let source = if has("requirements.txt") {
        "-r requirements.txt"
    } else {
        "-e ."
    };
    env.need(
        format!("thư viện Python: {}", shown(&absent)),
        if has("uv.lock") {
            "`uv sync`".into()
        } else if has("poetry.lock") {
            "`poetry install`".into()
        } else if has(".venv") {
            format!("`{pip} install {source}`")
        } else {
            format!("`{program} -m venv .venv` rồi `{pip} install {source}`")
        },
    );
}

/// Đọc cấu hình của project và hỏi máy. Chỉ xét công nghệ mà project có dùng.
pub fn probe(root: &Path) -> Environment {
    let mut env = Environment::default();
    node(root, &mut env);
    php(root, &mut env);
    python(root, &mut env);
    let has = |f: &str| root.join(f).exists();
    if has("Cargo.toml") {
        env.tool(root, "Rust (cargo)", "cargo", None, "https://rustup.rs");
    }
    if has("go.mod") {
        env.tool(root, "Go", "go", None, "https://go.dev/dl");
    }
    for example in [".env.example", ".env.sample"] {
        if has(example) && !has(".env") {
            env.need(
                "file `.env`",
                format!("sao từ `{example}`, người dùng tự điền giá trị bí mật"),
            );
            break;
        }
    }
    if env.confirm.is_none() {
        env.confirm = detect_test_runner(root).map(|r| r.command_line());
    }
    env
}

const ASK_FIRST: &str = "HỎI người dùng trước khi cài";

fn confirm_text(env: &Environment) -> String {
    env.confirm
        .as_ref()
        .map(|c| format!("; cài xong chạy `{c}` để xác nhận"))
        .unwrap_or_default()
}

/// Một dòng cho `engine plan`; None khi không thiếu gì.
pub fn missing_line(root: &Path) -> Option<String> {
    let env = probe(root);
    if env.missing.is_empty() {
        return None;
    }
    let list: Vec<String> = env
        .missing
        .iter()
        .map(|m| format!("{} -> {}", m.what, m.fix))
        .collect();
    Some(format!(
        "Môi trường còn thiếu: {}. {ASK_FIRST}{}",
        list.join("; "),
        confirm_text(&env)
    ))
}

/// Phần "Môi trường project" của `pxh doctor`.
pub fn render(root: &Path) -> Vec<String> {
    let env = probe(root);
    if env.ready.is_empty() && env.missing.is_empty() {
        return vec![
            "- Môi trường project: không thấy package.json, composer.json, pyproject.toml, requirements.txt, Cargo.toml hoặc go.mod"
                .into(),
        ];
    }
    let mut l = vec![format!(
        "- Môi trường project: {}",
        if env.missing.is_empty() {
            "đủ".to_string()
        } else {
            format!("thiếu {} thứ", env.missing.len())
        }
    )];
    if !env.ready.is_empty() {
        l.push(format!("    có   : {}", env.ready.join(", ")));
    }
    for m in &env.missing {
        l.push(format!("    thiếu: {} -> {}", m.what, m.fix));
    }
    if !env.missing.is_empty() {
        l.push(format!("    {ASK_FIRST}{}", confirm_text(&env)));
    }
    l
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::testdir::TempDir;

    #[test]
    fn lowest_accepted_version() {
        for (spec, want) in [
            (">=18", Some((18, 0, 0))),
            ("^18.12 || >=20.1.0", Some((18, 12, 0))),
            ("20 || 18", Some((18, 0, 0))),
            (">=3.10,<4", Some((3, 10, 0))),
            ("~8.2.5", Some((8, 2, 5))),
            ("v22.x", Some((22, 0, 0))),
            ("<20", None),
            ("*", None),
            ("lts/*", None),
        ] {
            assert_eq!(minimum(spec), want, "{spec}");
        }
        assert_eq!(first_version("go version go1.22 windows"), Some((1, 22, 0)));
        assert_eq!(first_version("PHP 8.3.1 (cli)"), Some((8, 3, 1)));
    }

    #[test]
    fn reads_python_requirements() {
        let (py, deps) = pyproject(
            "[build-system]\ndependencies = [\"khong\"]\n[project]\nname = \"a\"\nrequires-python = \">=3.10\"\ndependencies = [\n  \"Django[argon2]>=5\", # ghi chú\n  'pywin32; sys_platform == \"win32\"',\n  \"httpx\",\n]\n[project.optional-dependencies]\ndev = [\"pytest\"]\n",
        );
        assert_eq!(py.as_deref(), Some(">=3.10"));
        assert_eq!(deps, ["Django", "httpx"]);
        assert_eq!(
            pyproject("[project]\ndependencies = [\"a==1\", \"b\"]").1,
            ["a", "b"]
        );
        assert_eq!(requirement("-r base.txt"), None);
        assert_eq!(
            requirement("requests==2.1  # x").as_deref(),
            Some("requests")
        );
    }

    #[test]
    fn names_missing_libraries_and_the_command() {
        let d = TempDir::new("env");
        assert!(missing_line(&d).is_none());
        fs::write(d.join(".env.example"), "KEY=").unwrap();
        let line = missing_line(&d).unwrap();
        assert!(line.contains(".env.example") && line.contains("HỎI người dùng"));
        fs::write(d.join(".env"), "KEY=bi-mat").unwrap();
        assert!(missing_line(&d).is_none());

        if version_of(&d, "node").is_none() {
            return;
        }
        let pkg = |s: &str| fs::write(d.join("package.json"), s).unwrap();
        pkg(r#"{"scripts":{"build":"x"},"dependencies":{"three":"1","vite":"1"}}"#);
        let line = missing_line(&d).unwrap();
        assert!(
            line.contains("`npm install`") && line.contains("`npm run build`"),
            "{line}"
        );
        fs::create_dir_all(d.join("node_modules/three")).unwrap();
        let line = missing_line(&d).unwrap();
        assert!(line.contains(": vite ->"), "{line}");
        fs::create_dir_all(d.join("node_modules/vite")).unwrap();
        assert!(missing_line(&d).is_none());
        fs::write(d.join(".nvmrc"), "v998\n").unwrap();
        assert!(missing_line(&d).unwrap().contains("bản v998 (đang có"));
        pkg(r#"{"engines":{"node":">=999"}}"#);
        assert!(missing_line(&d).unwrap().contains("bản >=999 (đang có"));
    }
}
