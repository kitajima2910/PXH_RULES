//! Đọc `scripts` của package.json để không tự chạy `npm test` khi nó ghi đè file nguồn hoặc build lại:
//! chỉ chạy các script test bên trong, hoặc để người dùng quyết định.

use std::fs;
use std::path::Path;

use serde_json::{Map, Value};

use crate::engine::context::is_test_path;
use crate::engine::repo::{tracked_files, Ignored};

#[derive(Debug, PartialEq)]
pub enum Choice {
    /// `npm test` không có bước ghi file nào được nhận ra.
    AsIs,
    /// Chỉ chạy các script này; `skipped` là các bước ghi file bị bỏ qua.
    Only {
        scripts: Vec<String>,
        skipped: Vec<String>,
    },
    /// Không tách được phần chạy test: cần người dùng quyết định.
    Ask(String),
}

/// Một lệnh thật sự được chạy, cùng chuỗi script dẫn tới nó.
struct Leaf {
    path: Vec<String>,
    tokens: Vec<String>,
}

struct Scripts<'a>(&'a Map<String, Value>);

const RUNNERS: &[&str] = &[
    "jest", "vitest", "mocha", "ava", "tap", "tape", "jasmine", "uvu", "borp", "qunit",
];
const BUILD_DIRS: &[&str] = &["dist", "build", "out"];
const MAYBE_BUILD_DIRS: &[&str] = &["lib", "es", "esm", "cjs", "umd"];
const MAX_SCANNED_TESTS: usize = 400;

pub fn choose(root: &Path, pkg: &Value) -> Choice {
    let Some(map) = pkg.get("scripts").and_then(Value::as_object) else {
        return Choice::AsIs;
    };
    let s = Scripts(map);
    let leaves = s.leaves("test");
    let writes: Vec<&Leaf> = leaves.iter().filter(|l| l.writes()).collect();
    if writes.is_empty() {
        return Choice::AsIs;
    }
    let mut skipped: Vec<String> = writes.iter().map(|l| l.label()).collect();
    skipped.dedup();
    let mut scripts = Vec::new();
    s.collect("test", &mut vec![], &mut scripts);
    if scripts.is_empty() {
        scripts.extend(s.best_alternative());
    }
    let steps = skipped.join("`, `");
    let consent = "Hỏi người dùng; nếu đồng ý chạy cả bộ thì thay check bằng `pxh engine rm-check <task> <số>` rồi `pxh engine add-check <task> cmd npm test`";
    if scripts.is_empty() {
        return Choice::Ask(format!(
            "`npm test` có bước ghi file (`{steps}`) và không có script nào chỉ chạy test. {consent}"
        ));
    }
    if writes.iter().any(|l| l.builds()) && tests_use_build(root, pkg) {
        return Choice::Ask(format!(
            "`npm test` có bước ghi file (`{steps}`), và test dùng bản đã build nên không thể chỉ chạy `{}`: kết quả sẽ là của bản build cũ. {consent}",
            scripts.join("`, `")
        ));
    }
    Choice::Only { scripts, skipped }
}

/// Các script chỉ chạy test, để gợi ý khi `npm test` không khởi chạy được trên máy này.
pub fn alternatives(root: &Path) -> Vec<String> {
    let pkg = fs::read_to_string(root.join("package.json"))
        .ok()
        .and_then(|raw| serde_json::from_str::<Value>(&raw).ok());
    let Some(map) = pkg
        .as_ref()
        .and_then(|p| p.get("scripts"))
        .and_then(Value::as_object)
    else {
        return vec![];
    };
    let s = Scripts(map);
    map.keys()
        .filter(|k| *k != "test" && s.only_tests(k))
        .take(3)
        .cloned()
        .collect()
}

impl Scripts<'_> {
    fn get(&self, name: &str) -> Option<&str> {
        self.0.get(name).and_then(Value::as_str)
    }

    fn leaves(&self, name: &str) -> Vec<Leaf> {
        let mut out = Vec::new();
        self.walk(name, &[], &mut vec![], &mut out);
        out
    }

    fn walk(&self, name: &str, extra: &[String], path: &mut Vec<String>, out: &mut Vec<Leaf>) {
        // npm tự chạy `pre<tên>` và `post<tên>`.
        for n in [format!("pre{name}"), name.into(), format!("post{name}")] {
            let Some(body) = self.get(&n).filter(|_| !path.contains(&n)) else {
                continue;
            };
            path.push(n.clone());
            for mut tokens in commands(body) {
                if n == name {
                    tokens.extend(extra.iter().cloned());
                }
                let (refs, args) = self.refs(&tokens);
                if refs.is_empty() {
                    out.push(Leaf {
                        path: path.clone(),
                        tokens,
                    });
                }
                for r in refs {
                    self.walk(&r, &args, path, out);
                }
            }
            path.pop();
        }
    }

    /// Các script mà một lệnh gọi tới, và đối số truyền thêm sau `--`.
    fn refs(&self, tokens: &[String]) -> (Vec<String>, Vec<String>) {
        let none = (vec![], vec![]);
        let mut t = tokens;
        while t
            .first()
            .is_some_and(|x| x == "cross-env" || x == "npx" || is_assignment(x))
        {
            t = &t[1..];
        }
        let Some((program, rest)) = t.split_first() else {
            return none;
        };
        let (rest, extra) = match rest.iter().position(|a| a == "--") {
            Some(i) => (&rest[..i], rest[i + 1..].to_vec()),
            None => (rest, vec![]),
        };
        let mut words = rest.iter().filter(|a| !a.starts_with('-'));
        let patterns: Vec<&String> = match program.as_str() {
            "run-s" | "run-p" | "npm-run-all" | "npm-run-all2" => words.collect(),
            "npm" | "yarn" | "pnpm" | "bun" => {
                // `pnpm -r run test` chạy script của package khác.
                if rest
                    .first()
                    .is_some_and(|a| a.starts_with("-r") || a == "--filter")
                {
                    return none;
                }
                match words.next() {
                    Some(w) if w == "run" || w == "run-script" => {
                        words.next().into_iter().collect()
                    }
                    Some(w) if program != "npm" || w == "test" => vec![w],
                    _ => vec![],
                }
            }
            _ => return none,
        };
        let found = patterns
            .iter()
            .flat_map(|p| self.0.keys().filter(move |k| matches_pattern(p, k)))
            .cloned()
            .collect();
        (found, extra)
    }

    fn only_tests(&self, name: &str) -> bool {
        let leaves = self.leaves(name);
        let watch = |t: &String| t == "watch" || t.starts_with("--watch");
        leaves.iter().any(Leaf::runs_tests)
            && !leaves
                .iter()
                .any(|l| l.writes() || l.tokens.iter().any(watch))
    }

    /// Các script con chỉ chạy test, theo thứ tự `name` gọi chúng.
    fn collect(&self, name: &str, path: &mut Vec<String>, out: &mut Vec<String>) {
        let Some(body) = self.get(name).filter(|_| !path.iter().any(|p| p == name)) else {
            return;
        };
        path.push(name.to_string());
        for tokens in commands(body) {
            for r in self.refs(&tokens).0 {
                if self.only_tests(&r) {
                    if !out.contains(&r) {
                        out.push(r);
                    }
                } else {
                    self.collect(&r, path, out);
                }
            }
        }
        path.pop();
    }

    fn best_alternative(&self) -> Option<String> {
        const FIRST: &[&str] = &["test", "tests", "unit", "jest", "vitest", "mocha"];
        const PARTIAL: &[&str] = &[
            "watch", "update", "debug", "only", "ui", "e2e", "cov", "coverage", "browser", "bench",
        ];
        let fits: Vec<&String> = self
            .0
            .keys()
            .filter(|k| {
                let mut parts = k.split([':', '-', '.']);
                *k != "test"
                    && parts.clone().next().is_some_and(|p| FIRST.contains(&p))
                    && !parts.any(|p| PARTIAL.contains(&p))
                    && self.only_tests(k)
            })
            .collect();
        fits.iter()
            .find(|k| k.contains("unit"))
            .or(fits.first())
            .map(|k| k.to_string())
    }
}

impl Leaf {
    fn runs_tests(&self) -> bool {
        let program = |t: &String| {
            let name = t.rsplit('/').next().unwrap_or(t);
            name.split('.').next().unwrap_or(name).to_string()
        };
        self.tokens
            .iter()
            .any(|t| RUNNERS.contains(&program(t).as_str()))
            || self.tokens.iter().any(|t| t == "node") && self.tokens.iter().any(|t| t == "--test")
    }

    fn builds(&self) -> bool {
        self.path.iter().any(|n| {
            n.split([':', '-', '.'])
                .any(|p| p == "build" || p == "clean")
        })
    }

    fn writes(&self) -> bool {
        let has = |names: &[&str]| self.tokens.iter().any(|t| names.contains(&t.as_str()));
        self.builds()
            || has(&[
                "--write",
                "--fix",
                "--updateSnapshot",
                "rm",
                "rimraf",
                "del-cli",
            ])
            || has(&["prettier"]) && has(&["-w"])
            || has(&["jest", "vitest"]) && has(&["-u", "--update"])
    }

    /// Tên script để nêu cho người dùng; lệnh nằm ngay trong `test` thì nêu chính lệnh đó.
    fn label(&self) -> String {
        match self.path.get(1) {
            Some(n) => n.clone(),
            None if self.path[0] != "test" => self.path[0].clone(),
            None => self.tokens.join(" ").chars().take(60).collect(),
        }
    }
}

fn is_assignment(t: &str) -> bool {
    t.split_once('=').is_some_and(|(n, _)| {
        !n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

/// `test:*` của npm-run-all không vượt qua dấu `:`; `test:**` thì có.
fn matches_pattern(pattern: &str, name: &str) -> bool {
    match pattern.split_once('*') {
        None => pattern == name,
        Some((head, tail)) => name
            .strip_prefix(head)
            .is_some_and(|r| tail.starts_with('*') || !r.contains(':')),
    }
}

/// Tách một script thành từng lệnh, mỗi lệnh là danh sách từ; tôn trọng dấu nháy.
fn commands(body: &str) -> Vec<Vec<String>> {
    let mut out = vec![vec![]];
    let mut word = String::new();
    let mut quote = None;
    let mut chars = body.chars();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (_, '\\') => word.extend(chars.next()),
            (Some(q), _) if c == q => quote = None,
            (Some(_), _) => word.push(c),
            (None, '"' | '\'') => quote = Some(c),
            (None, _) if c.is_whitespace() || matches!(c, '&' | '|' | ';' | '(' | ')') => {
                let last = out.last_mut().expect("luôn có một lệnh");
                if !word.is_empty() {
                    last.push(std::mem::take(&mut word));
                }
                if !c.is_whitespace() && !last.is_empty() {
                    out.push(vec![]);
                }
            }
            (None, _) => word.push(c),
        }
    }
    if !word.is_empty() {
        out.last_mut().expect("luôn có một lệnh").push(word);
    }
    out.retain(|t| !t.is_empty());
    out
}

/// Test có dùng kết quả build không: import từ thư mục build, hoặc import chính package mà không có cấu
/// hình trỏ về mã nguồn. Không đọc được danh sách file thì coi là có, để không báo kết quả của bản cũ.
fn tests_use_build(root: &Path, pkg: &Value) -> bool {
    let Some(files) = tracked_files(root) else {
        return true;
    };
    let ignored = Ignored::load(root);
    let mapped = files
        .iter()
        .filter(|f| !f.contains('/'))
        .filter(|f| {
            *f == "package.json"
                || ["jest.", "vite", "tsconfig"]
                    .iter()
                    .any(|p| f.starts_with(p))
        })
        .filter_map(|f| fs::read_to_string(root.join(f)).ok())
        .any(|c| {
            [
                "moduleNameMapper",
                "\"resolver\"",
                "resolver:",
                "alias",
                "\"paths\"",
            ]
            .iter()
            .any(|k| c.contains(k))
        });
    let own = pkg.get("name").and_then(Value::as_str).filter(|_| !mapped);
    let is_script = |f: &str| {
        f.rsplit_once('.').is_some_and(|(_, e)| {
            ["js", "mjs", "cjs", "jsx", "ts", "mts", "cts", "tsx"].contains(&e)
        })
    };
    files
        .iter()
        .filter(|f| is_script(f) && is_test_path(&f.to_lowercase()))
        .take(MAX_SCANNED_TESTS)
        .any(|f| {
            let text = fs::read_to_string(root.join(f)).unwrap_or_default();
            text.lines()
                .filter(|l| l.contains("from ") || l.contains("require(") || l.contains("import"))
                .flat_map(|l| l.split(['"', '\'', '`']).skip(1).step_by(2))
                .any(|spec| {
                    if own.is_some_and(|n| spec == n || spec.starts_with(&format!("{n}/"))) {
                        return true;
                    }
                    let Some(path) = resolve(f, spec) else {
                        return false;
                    };
                    let top = path.split('/').next().unwrap_or_default();
                    BUILD_DIRS.contains(&top)
                        || MAYBE_BUILD_DIRS.contains(&top)
                            && (ignored.contains(&path) || !root.join(top).exists())
                })
        })
}

/// Đường dẫn tính từ gốc project của `spec` (dạng `./x`, `../x`) trong file `from`.
fn resolve(from: &str, spec: &str) -> Option<String> {
    if !spec.starts_with("./") && !spec.starts_with("../") {
        return None;
    }
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for p in spec.split('/') {
        match p {
            "." | "" => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(p),
        }
    }
    Some(parts.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn pick(scripts: Value) -> Choice {
        choose(Path::new("khong-co-that"), &json!({ "scripts": scripts }))
    }

    fn only(scripts: &[&str], skipped: &[&str]) -> Choice {
        let own = |v: &[&str]| v.iter().map(|s| s.to_string()).collect();
        Choice::Only {
            scripts: own(scripts),
            skipped: own(skipped),
        }
    }

    #[test]
    fn plain_test_scripts_are_kept() {
        for s in [
            json!({ "test": "jest" }),
            json!({ "test": "npm run lint && vitest run", "lint": "eslint . && prettier --check ." }),
            json!({ "test": "node --test && npm run check:type:ts", "check:type:ts": "tsc --noEmit" }),
            json!({ "test": "pnpm -r run test" }),
            json!({ "test": "npm test" }),
            json!({ "test": "echo \"rimraf && --write\"" }),
        ] {
            assert_eq!(pick(s.clone()), Choice::AsIs, "{s}");
        }
    }

    #[test]
    fn steps_that_rewrite_files_are_left_out() {
        assert_eq!(
            pick(json!({
                "test": "run-s format lint test:*",
                "format": "npm run lint:format -- --write",
                "lint": "run-s lint:*",
                "lint:format": "prettier --check \"{src,test}/**/*.js\"",
                "test:unit": "jest",
                "test:types": "tstyche",
            })),
            only(&["test:unit"], &["format"])
        );
        assert_eq!(
            pick(
                json!({ "pretest": "eslint --fix .", "test": "npm run test:ci", "test:ci": "nyc mocha" })
            ),
            only(&["test:ci"], &["pretest"])
        );
        assert_eq!(
            pick(
                json!({ "test": "prettier -w . && jest", "test:unit": "jest", "test:watch": "jest --watch" })
            ),
            only(&["test:unit"], &["prettier -w ."])
        );
    }

    #[test]
    fn asks_when_tests_cannot_be_separated() {
        let Choice::Ask(why) =
            pick(json!({ "test": "npm run build && jest", "build": "rollup -c" }))
        else {
            panic!("phải hỏi");
        };
        assert!(
            why.contains("`build`") && why.contains("cmd npm test"),
            "{why}"
        );
        // Không biết test có dùng bản build không thì cũng hỏi.
        assert!(matches!(
            pick(
                json!({ "test": "npm run build && npm run unit", "build": "rollup -c", "unit": "jest" })
            ),
            Choice::Ask(_)
        ));
    }

    #[test]
    fn relative_imports_are_resolved_from_the_test_file() {
        assert_eq!(
            resolve("test/unit/a.js", "../../lib/m.js").unwrap(),
            "lib/m.js"
        );
        assert_eq!(resolve("test/a.js", "./b").unwrap(), "test/b");
        assert!(resolve("a.js", "../x").is_none() && resolve("a.js", "node:fs").is_none());
    }
}
