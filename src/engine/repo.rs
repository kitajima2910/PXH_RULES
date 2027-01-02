//! Hỏi Git xem file nào bị bỏ qua (thường là kết quả build) và file test nào đang được sửa.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::SystemTime;

use crate::engine::fingerprint::is_generated;

/// Đường dẫn (phân cách bằng `/`, tính từ `root`) mà lệnh git in ra. None khi không phải git repo.
fn git_paths(root: &Path, args: &[&str]) -> Option<Vec<String>> {
    let out = Command::new("git")
        .args(args)
        .current_dir(root)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    Some(
        out.stdout
            .split(|b| *b == 0)
            .filter(|s| !s.is_empty())
            .map(|s| String::from_utf8_lossy(s).to_string())
            .collect(),
    )
}

/// Mọi file được Git theo dõi. None khi không phải git repo.
pub fn tracked_files(root: &Path) -> Option<Vec<String>> {
    git_paths(root, &["ls-files", "-z"])
}

/// Kích thước và giờ sửa của các file được Git theo dõi, để biết một lệnh có ghi vào chúng không.
pub struct Stamps(Vec<(String, Option<(u64, SystemTime)>)>);

impl Stamps {
    pub fn take(root: &Path) -> Self {
        let files = tracked_files(root).unwrap_or_default();
        Self(
            files
                .into_iter()
                .map(|f| {
                    let s = stamp(root, &f);
                    (f, s)
                })
                .collect(),
        )
    }

    /// Cảnh báo nếu có file bị ghi lại hoặc xóa từ lúc `take`.
    pub fn warning(&self, root: &Path) -> Option<String> {
        let changed: Vec<&str> = self
            .0
            .iter()
            .filter(|(f, s)| stamp(root, f) != *s)
            .map(|(f, _)| f.as_str())
            .collect();
        let shown = changed.get(..changed.len().min(3))?.join("`, `");
        (!changed.is_empty()).then(|| {
            format!(
                "CẢNH BÁO: trong lúc chạy lệnh này, {} file được Git theo dõi đã bị ghi lại hoặc xóa (`{shown}`{}). Xem `git status` và `git diff`; báo người dùng nếu đó không phải thay đổi của task",
                changed.len(),
                if changed.len() > 3 { ", ..." } else { "" }
            )
        })
    }
}

fn stamp(root: &Path, file: &str) -> Option<(u64, SystemTime)> {
    let m = fs::metadata(root.join(file)).ok()?;
    Some((m.len(), m.modified().ok()?))
}

/// File dữ liệu test được Git lưu bằng LF nhưng đang là CRLF trên đĩa (`core.autocrlf` trên Windows):
/// test so từng byte hoặc từng dòng có thể hỏng dù code đúng. File code đổi xuống dòng thì vô hại, trừ
/// test PHP trong `failures` có chuỗi nhiều dòng: PHP giữ nguyên CRLF trong chuỗi.
pub fn crlf_test_data(
    root: &Path,
    is_test: impl Fn(&str) -> bool,
    failures: &[String],
) -> Vec<String> {
    const CODE: &[&str] = &[
        "rs", "js", "jsx", "mjs", "cjs", "ts", "tsx", "py", "go", "java", "kt", "kts", "scala",
        "groovy", "gradle", "c", "h", "cpp", "hpp", "cs", "rb", "swift", "vue", "svelte", "md",
    ];
    git_paths(root, &["ls-files", "-z", "--eol"])
        .unwrap_or_default()
        .iter()
        .filter_map(|l| l.split_once('\t'))
        .filter(|(eol, path)| {
            let mut eol = eol.split_whitespace();
            let name = path.rsplit('/').next().unwrap_or(path);
            let ext = name.rsplit_once('.');
            eol.next() == Some("i/lf")
                && eol.next() == Some("w/crlf")
                && is_test(&path.to_lowercase())
                // `tsconfig.spec.json` là cấu hình, không phải dữ liệu.
                && !name.starts_with("tsconfig")
                && ext.is_none_or(|(stem, e)| match e.to_lowercase().as_str() {
                    "php" => {
                        failures.iter().any(|f| names_class(f, stem))
                            && fs::read_to_string(root.join(path))
                                .is_ok_and(|s| php_multiline_string(&s))
                    }
                    e => !CODE.contains(&e),
                })
        })
        .map(|(_, path)| path.to_string())
        .collect()
}

/// `App\CartTest::testTotal` nêu lớp `CartTest`, không nêu `Cart`.
fn names_class(failure: &str, class: &str) -> bool {
    failure
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .any(|w| w == class)
}

/// Mã PHP có chuỗi trải qua nhiều dòng (nháy đơn, nháy kép, heredoc).
fn php_multiline_string(code: &str) -> bool {
    let mut quote = None;
    let mut rest = code;
    while let Some(c) = rest.chars().next() {
        let mut skip = c.len_utf8();
        match quote {
            Some(_) if c == '\n' => return true,
            Some(_) if c == '\\' => {
                skip += rest[1..].chars().next().map_or(0, char::len_utf8);
            }
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if rest.starts_with("<<<") => return true,
            None if rest.starts_with("//") || c == '#' => {
                skip = rest.find('\n').unwrap_or(rest.len())
            }
            None if rest.starts_with("/*") => skip = rest.find("*/").map_or(rest.len(), |i| i + 2),
            None if c == '\'' || c == '"' => quote = Some(c),
            None => {}
        }
        rest = &rest[skip..];
    }
    false
}

/// File và thư mục bị `.gitignore` loại. File đã được Git theo dõi không bao giờ nằm trong đây.
#[derive(Default)]
pub struct Ignored(BTreeSet<String>);

impl Ignored {
    pub fn load(root: &Path) -> Self {
        let args = [
            "ls-files",
            "-z",
            "-o",
            "-i",
            "--exclude-standard",
            "--directory",
        ];
        let paths = git_paths(root, &args).unwrap_or_default();
        // Chính project nằm trong thư mục bị ignore của một repo khác: không có gì để lọc.
        if paths.iter().any(|p| p == "./") {
            return Self::default();
        }
        Self(
            paths
                .iter()
                .map(|p| p.trim_end_matches('/').to_string())
                .collect(),
        )
    }

    /// `rel` hoặc một thư mục cha của nó bị ignore.
    pub fn contains(&self, rel: &str) -> bool {
        !self.0.is_empty()
            && (self.0.contains(rel)
                || rel
                    .match_indices('/')
                    .any(|(i, _)| self.0.contains(&rel[..i])))
    }
}

/// File mới, đang sửa hoặc đã `git add` so với commit gần nhất. None khi không phải git repo.
pub fn changed_files(root: &Path) -> Option<Vec<String>> {
    let mut files = git_paths(root, &["ls-files", "-z", "-o", "--exclude-standard"])?;
    // Không dùng `ls-files -m`: file được ghi lại với nội dung cũ (formatter) cũng bị coi là đã sửa.
    let diff = ["diff", "--name-only", "--relative", "-z"];
    for args in [&diff[..], &[&diff[..], &["--cached"]].concat()] {
        files.extend(git_paths(root, args).unwrap_or_default());
    }
    files.retain(|f| !f.starts_with(".pxh/") && !is_generated(f));
    Some(files)
}

/// File khóa phiên bản thư viện: công cụ build tự sinh ra khi chạy test, không phải do người sửa.
fn is_lockfile(lc: &str) -> bool {
    matches!(
        lc.rsplit('/').next().unwrap_or(lc),
        "cargo.lock"
            | "package-lock.json"
            | "yarn.lock"
            | "pnpm-lock.yaml"
            | "bun.lock"
            | "bun.lockb"
            | "poetry.lock"
            | "uv.lock"
            | "composer.lock"
            | "go.sum"
    )
}

/// `SKILL.md` không phải tài liệu: đó là nội dung sản phẩm mà agent đọc rồi làm theo.
fn is_text_doc(lc: &str) -> bool {
    lc.rsplit('/').next() != Some("skill.md")
        && [".md", ".rst", ".adoc"].iter().any(|e| lc.ends_with(e))
}

/// Commit hiện tại. None khi không phải git repo hoặc chưa có commit nào.
pub fn head(root: &Path) -> Option<String> {
    git_paths(root, &["rev-parse", "HEAD"])?
        .first()
        .map(|s| s.trim().to_string())
}

/// Các loại file đã đổi so với commit `start`, gồm cả phần đã commit.
#[derive(Debug, Default, PartialEq)]
pub struct ChangedKinds {
    pub code: bool,
    pub tests: bool,
    pub docs: bool,
    pub locks: bool,
}

/// None khi không biết được: không phải git repo, hoặc commit `start` không còn.
pub fn changed_since(
    root: &Path,
    start: &str,
    is_test: impl Fn(&str) -> bool,
) -> Option<ChangedKinds> {
    let mut files = changed_files(root)?;
    files.extend(git_paths(
        root,
        &["diff", "--name-only", "--relative", "-z", start, "HEAD"],
    )?);
    let mut kinds = ChangedKinds::default();
    for f in files.iter().map(|f| f.to_lowercase()) {
        if is_test(&f) {
            kinds.tests = true;
        } else if is_text_doc(&f) {
            kinds.docs = true;
        } else if is_lockfile(&f) {
            kinds.locks = true;
        } else {
            kinds.code = true;
        }
    }
    Some(kinds)
}

/// Mới chỉ có file test (và tài liệu) thay đổi: test đã viết nhưng code chưa sửa.
pub fn only_tests_changed(root: &Path, is_test: impl Fn(&str) -> bool) -> bool {
    let files = changed_files(root).unwrap_or_default();
    let lc: Vec<String> = files.iter().map(|f| f.to_lowercase()).collect();
    lc.iter().any(|f| is_test(f))
        && lc
            .iter()
            .all(|f| is_test(f) || is_text_doc(f) || is_lockfile(f))
}

/// Có file test nào mới hoặc đang được sửa so với commit gần nhất. None khi không phải git repo.
pub fn tests_changed(root: &Path, is_test: impl Fn(&str) -> bool) -> Option<bool> {
    Some(changed_files(root)?.iter().any(|f| {
        is_test(&f.to_lowercase())
            // Rust đặt unit test ngay trong file nguồn.
            || (f.ends_with(".rs")
                && fs::read_to_string(root.join(f)).is_ok_and(|c| c.contains("#[test]")))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skill_file_is_product_content_not_a_doc() {
        for f in [
            "core/skills/free-3d-assets/skill.md",
            ".agents/skills/a/skill.md",
            "skill.md",
        ] {
            assert!(!is_text_doc(f), "{f}");
        }
        // Tài liệu thật, kể cả file tên gần giống hoặc nằm trong thư mục skills.
        for f in [
            "readme.md",
            "docs/skill-guide.md",
            "docs/my-skill.md",
            "core/skills/readme.md",
            "skill.rst",
        ] {
            assert!(is_text_doc(f), "{f}");
        }
    }

    #[test]
    fn ignored_covers_children_only() {
        let i = Ignored(["es", "index.js"].map(String::from).into());
        assert!(i.contains("es") && i.contains("es/lib/a.js") && i.contains("index.js"));
        assert!(!i.contains("src/index.js") && !i.contains("est/a.js"));
        assert!(!Ignored::default().contains("es"));
    }

    #[test]
    fn php_strings_that_keep_line_endings() {
        for code in [
            "<?php\n$a = <<<EOF\nx\nEOF;",
            "<?php // it's\n$a = 'x\ny';",
            "<?php $a = \"\\\"é\n\";",
        ] {
            assert!(php_multiline_string(code), "{code}");
        }
        for code in [
            "<?php\n// don't\n# it's\n/* a 'b\n c */\n$a = 'x\\'y';\n$b = \"\\n\";\n",
            "<?php\n#[Test]\nfunction a() { return ''; }",
        ] {
            assert!(!php_multiline_string(code), "{code}");
        }
        assert!(names_class("League\\Csv\\CartTest::testX", "CartTest"));
        assert!(!names_class("CartTest::testX", "Cart"));
    }
}
