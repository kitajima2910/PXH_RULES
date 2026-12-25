//! So kết quả test với lần chạy trước khi sửa code: lỗi có sẵn không được đổ cho thay đổi mới.

use std::collections::{BTreeMap, BTreeSet};
use std::hash::{Hash, Hasher};

use crate::engine::exec::headline;
use crate::engine::js_focus::failing_tests;
use crate::engine::recovery::{classify_failure, Action, FailureKind};
use crate::engine::testcount::NO_TESTS_HINT;
use crate::engine::verify::Evidence;

const MAX_NAMES: usize = 500;
const MAX_LINES: usize = 500;

/// Tên các test fail trong output của các test runner phổ biến.
pub fn failing_names(output: &str) -> Vec<String> {
    let mut names: BTreeSet<String> = failing_tests(output)
        .iter()
        .map(|n| {
            // Lỗi ngoài test của Vitest và lỗi biên dịch có số dòng, đổi theo mỗi lần sửa file.
            if n.starts_with('⎯') || n.starts_with("✗ Compile") {
                return n.chars().filter(|c| !c.is_ascii_digit()).collect();
            }
            // Số thứ tự của Mocha (`1) `) đổi theo số lỗi.
            n.trim_start_matches(|c: char| c.is_ascii_digit())
                .trim_start_matches(") ")
                .to_string()
        })
        .collect();
    // Cargo và Go in mỗi lỗi đúng một lần: tên lặp lại là test khác, ở file hay package khác.
    let mut count: BTreeMap<String, usize> = BTreeMap::new();
    let mut apart = |n: String| {
        let k = count.entry(n.clone()).or_default();
        *k += 1;
        if *k > 1 {
            format!("{n} #{k}")
        } else {
            n
        }
    };
    let without_time = |s: &str| s.rsplit_once(" (").map_or(s, |(n, _)| n).to_string();
    for l in output.lines().map(str::trim) {
        let name = if let Some(n) = l
            .strip_prefix("test ")
            .and_then(|r| r.strip_suffix(" ... FAILED"))
        {
            apart(n.to_string())
        } else if let Some(n) = l
            .strip_prefix("FAIL: ")
            .or_else(|| l.strip_prefix("ERROR: "))
        {
            n.to_string()
        } else if let Some(n) = l
            .strip_prefix("FAILED ")
            .or_else(|| l.strip_prefix("ERROR "))
            .filter(|n| n.contains(".py"))
        {
            n.split(" - ").next().unwrap_or(n).to_string()
        } else if let Some(n) = l.strip_prefix("--- FAIL: ") {
            apart(without_time(n))
        } else if l.starts_with("not ok ") && !l.contains("# TODO") && !l.contains("# SKIP") {
            l.split_once(" - ").map_or(l, |(_, n)| n).to_string()
        } else if let Some(n) = l.strip_prefix("✖ ").filter(|n| !n.contains(" problem")) {
            without_time(n)
        } else {
            continue;
        };
        names.insert(name);
    }
    names.into_iter().take(MAX_NAMES).collect()
}

/// Dấu vân tay từng dòng output, bỏ các con số (thời lượng, số dòng...).
pub fn line_hashes(output: &str) -> Vec<u64> {
    let lines: BTreeSet<u64> = output
        .lines()
        .map(|l| {
            l.chars()
                .filter(|c| !c.is_ascii_digit())
                .collect::<String>()
        })
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            l.trim().hash(&mut h);
            h.finish()
        })
        .collect();
    lines.into_iter().take(MAX_LINES).collect()
}

pub fn is_real_failure(e: &Evidence) -> bool {
    !e.passed && classify_failure(e) == FailureKind::Failed && !e.excerpt.contains(NO_TESTS_HINT)
}

/// Các test fail trong `now` mà lúc trước khi sửa không fail.
fn new_failures<'a>(now: &'a Evidence, before: &Evidence) -> Vec<&'a str> {
    now.failures
        .iter()
        .filter(|n| !before.failures.contains(n))
        .map(String::as_str)
        .collect()
}

/// Mọi lỗi trong `now` đều đã có trước khi sửa code. Khi không chắc thì trả về `false`.
pub fn is_preexisting(now: &Evidence, before: &Evidence) -> bool {
    if !is_real_failure(now) || !is_real_failure(before) {
        return false;
    }
    match (now.failures.is_empty(), before.failures.is_empty()) {
        (false, false) => {
            now.failures.len() < MAX_NAMES
                && before.failures.len() < MAX_NAMES
                && new_failures(now, before).is_empty()
        }
        // Không nêu tên test (lint, định dạng, biên dịch...): chỉ nhận khi không có dòng
        // output nào mới. Ít dòng hơn vẫn là lỗi cũ (vd. sửa xong một file trong danh sách).
        (true, true) => {
            !now.lines.is_empty()
                && before.lines.len() < MAX_LINES
                && now.lines.iter().all(|l| before.lines.contains(l))
        }
        _ => false,
    }
}

/// Phần project chứa thư mục test của `path`: `adapters/bun/test/a.txt` -> `adapters/bun/`. Dữ liệu nằm
/// cạnh code (`src/jwk/keys.test.json`) thì là chính thư mục đó.
fn tested_part(path: &str) -> &str {
    let mut at = 0;
    for dir in path.split_inclusive('/') {
        if matches!(
            dir.to_lowercase().as_str(),
            "test/" | "tests/" | "__tests__/" | "spec/" | "specs/"
        ) {
            return &path[..at];
        }
        at += dir.len();
    }
    path.rfind('/').map_or("", |i| &path[..=i])
}

/// Gợi ý khi test đã hỏng từ trước và dữ liệu test bị đổi xuống dòng thành CRLF. Chỉ là khả năng, nên
/// bỏ qua khi tên các test hỏng cho biết chúng nằm ở phần khác của project.
pub fn crlf_hint(files: &[String], failures: &[String]) -> Option<String> {
    let failing: Vec<String> = failures
        .iter()
        .flat_map(|f| f.split_whitespace())
        .map(|w| w.replace('\\', "/"))
        .filter(|w| w.contains('/') && w.contains('.'))
        .collect();
    let files: Vec<&String> = files
        .iter()
        .filter(|f| failing.is_empty() || failing.iter().any(|t| t.starts_with(tested_part(f))))
        .collect();
    let first = files.first()?;
    Some(format!(
        "Có thể do môi trường: {} file test (vd. `{first}`) đang là CRLF trong khi Git lưu LF. Nếu test hỏng đọc hoặc nằm trong các file này thì đừng sửa code; hỏi người dùng có cho lấy lại file bằng LF không (`git config core.autocrlf false`, `git config core.eol lf`, rồi xóa và `git checkout` lại đúng các file đó nếu chưa ai sửa nội dung của chúng)",
        files.len()
    ))
}

/// Điều chỉnh hành động recovery theo kết quả trước khi sửa. `debug`: task sửa lỗi mà chưa có bằng
/// chứng đã sửa xong, khi đó test fail có sẵn có thể chính là lỗi được giao nên không dừng, chỉ ghi chú.
pub fn adjust(action: Action, now: &Evidence, before: Option<&Evidence>, debug: bool) -> Action {
    let Some(before) = before else { return action };
    if is_preexisting(now, before) {
        if !(debug && !now.failures.is_empty()) {
            return Action::AskHuman { reason: format!(
                "bộ test đã hỏng y như vậy TRƯỚC khi sửa code ({}), nên không phải do thay đổi này. Đừng sửa phần ngoài phạm vi, đừng đổi model. Người dùng chọn: xử lý lỗi có sẵn thành việc riêng, hoặc cho phép thay check bằng lệnh chỉ chạy phần liên quan (`pxh engine rm-check <task> <số>`, `pxh engine add-check <task> cmd ...`)",
                headline(&now.excerpt)
            )};
        }
        if let Action::Retry { focus } = action {
            return Action::Retry { focus: format!(
                "{focus}\nLưu ý: các test này đã hỏng từ trước khi sửa code. Nếu đây là lỗi được giao thì sửa tiếp; nếu không liên quan thì DỪNG và hỏi người dùng."
            )};
        }
        return action;
    }
    let new = new_failures(now, before);
    if let (Action::Retry { focus }, false, false) =
        (&action, new.is_empty(), before.failures.is_empty())
    {
        let old = now.failures.len() - new.len();
        let shown: Vec<&str> = new.iter().take(5).copied().collect();
        return Action::Retry {
            focus: format!(
                "Mới hỏng sau khi sửa ({}): {}{}. {old} test khác đã hỏng từ trước, không phải do thay đổi này.\n{focus}",
                new.len(),
                shown.join("; "),
                if new.len() > 5 { "; ..." } else { "" }
            ),
        };
    }
    action
}

/// Một dòng cho `plan`/`status`. `passing`: bộ test hiện đã pass, nên lỗi cũ không còn là cảnh báo.
pub fn describe(e: &Evidence, passing: bool) -> String {
    let mut s = outcome(e, passing);
    if let Some(n) = &e.note {
        s.push_str(&format!("\nLưu ý về lần chạy đó: {n}."));
    }
    s
}

fn outcome(e: &Evidence, passing: bool) -> String {
    let secs = e.duration_ms as f32 / 1000.0;
    if passing && is_real_failure(e) {
        return "Test trước khi sửa: có lỗi; hiện bộ test đã PASS".into();
    }
    if e.passed {
        return format!("Test trước khi sửa: PASS ({secs:.1}s)");
    }
    match classify_failure(e) {
        FailureKind::LaunchFailed => format!(
            "Test trước khi sửa: {} -> lỗi môi trường, hỏi người dùng trước khi làm bước Verify",
            e.excerpt.lines().next().unwrap_or_default()
        ),
        FailureKind::Failed if e.excerpt.contains(NO_TESTS_HINT) => {
            "Test trước khi sửa: chưa có test nào chạy được; cần viết test cho thay đổi này".into()
        }
        FailureKind::Failed => {
            let what = if e.failures.is_empty() {
                headline(&e.excerpt)
            } else {
                let shown: Vec<&str> = e.failures.iter().take(5).map(String::as_str).collect();
                format!(
                    "{} test: {}{}",
                    e.failures.len(),
                    shown.join("; "),
                    if e.failures.len() > 5 { "; ..." } else { "" }
                )
            };
            format!("CẢNH BÁO: bộ test ĐÃ FAIL trước khi sửa ({what}). Chỉ sửa nếu đây là lỗi được giao")
        }
        FailureKind::Timeout => format!(
            "CẢNH BÁO: test trước khi sửa HẾT GIỜ ({}), nên chưa biết test nào đã hỏng sẵn. Nếu do lần đầu phải tải thư viện hoặc biên dịch: TRƯỚC khi sửa code, chạy `pxh test --run` một lần cho xong rồi chạy lại `pxh engine plan`. Nếu bộ test vốn chậm hơn mức này: khi Verify fail thì phải tự đối chiếu với code chưa sửa",
            e.excerpt.lines().next().unwrap_or_default()
        ),
        _ => format!(
            "Test trước khi sửa: không có kết quả ({})",
            e.excerpt.lines().next().unwrap_or_default()
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(output: &str) -> Evidence {
        Evidence {
            check: "test_runner".into(),
            passed: false,
            exit_code: Some(1),
            duration_ms: 1,
            excerpt: output.into(),
            at: 0,
            failures: failing_names(output),
            lines: line_hashes(output),
            note: None,
        }
    }

    fn retry() -> Action {
        Action::Retry { focus: "f".into() }
    }

    #[test]
    fn crlf_hint_only_for_the_same_part_of_the_project() {
        let v = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let data = v(&["adapters/bun/test/.static/plain.txt"]);
        let hint = |failures: &[&str]| crlf_hint(&data, &v(failures)).is_some();
        assert!(!hint(&["|main| build/jsx-types.test.ts > types > jsx"]));
        assert!(hint(&["adapters/bun/test/index.test.ts > static"]));
        assert!(hint(&["adapters\\bun\\src\\static.test.ts > static"]));
        // Tên test không nêu file: vẫn là một khả năng.
        assert!(hint(&["TestStatic"]) && hint(&[]));
        // Thư mục test ở gốc dùng chung cho cả project.
        let shared = v(&["tests/data/a.txt"]);
        assert!(crlf_hint(&shared, &v(&["src/a.test.ts > x"])).is_some());
        assert!(crlf_hint(&[], &[]).is_none());
        let beside = v(&["src/jwk/keys.test.json"]);
        assert!(crlf_hint(&beside, &v(&["src/jwk/index.test.ts > x"])).is_some());
        assert!(crlf_hint(&beside, &v(&["build/a.test.ts > x"])).is_none());
    }

    #[test]
    fn names_from_each_runner() {
        for (out, want) in [
            ("test a::b ... FAILED\ntest c ... ok", "a::b"),
            ("FAIL: test_x (m.T.test_x)", "test_x (m.T.test_x)"),
            (
                "FAILED tests/t.py::test_x - assert 1 == 2",
                "tests/t.py::test_x",
            ),
            ("--- FAIL: TestX (0.01s)", "TestX"),
            ("not ok 12 - trims\nnot ok 13 - later # TODO", "trims"),
            ("✖ trims (1.2ms)\n✖ 104 problems (104 errors)", "trims"),
            ("● math › subs\n    TypeError: x", "● math › subs"),
            (
                "  2 failing\n\n  2) math\n       subs:\n     TypeError: x",
                "math › subs:",
            ),
        ] {
            assert_eq!(failing_names(out), [want], "{out}");
        }
        assert!(failing_names("ERROR in ./src/a.ts\nError: x").is_empty());
    }

    #[test]
    fn same_lint_failure_asks_human_but_a_new_one_does_not() {
        let before = ev("Checking formatting...\n[warn] src/a.ts\n[warn] src/c.ts\nfailed in 12ms");
        let same = ev("[warn] src/a.ts\nChecking formatting...\nfailed in 9ms");
        let more = ev("Checking formatting...\n[warn] src/a.ts\n[warn] src/b.ts\nfailed in 9ms");
        for debug in [true, false] {
            let a = adjust(retry(), &same, Some(&before), debug);
            assert!(matches!(a, Action::AskHuman { .. }));
            assert_eq!(adjust(retry(), &more, Some(&before), debug), retry());
        }
        assert_eq!(adjust(retry(), &same, None, false), retry());
    }

    #[test]
    fn failing_test_may_be_the_bug_to_fix() {
        let before = ev("test old ... FAILED\ntest a ... ok");
        let now = ev("test old ... FAILED\ntest a ... ok\ntest b ... ok");
        assert!(matches!(
            adjust(retry(), &now, Some(&before), false),
            Action::AskHuman { .. }
        ));
        let Action::Retry { focus } = adjust(retry(), &now, Some(&before), true) else {
            panic!("task sửa lỗi phải được sửa tiếp");
        };
        assert!(focus.contains("đã hỏng từ trước"));
    }

    #[test]
    fn new_failures_are_listed_apart_from_old_ones() {
        let before = ev("test old ... FAILED");
        let now = ev("test old ... FAILED\ntest a ... FAILED");
        let Action::Retry { focus } = adjust(retry(), &now, Some(&before), false) else {
            panic!("lỗi mới phải được sửa");
        };
        assert!(
            focus.starts_with("Mới hỏng sau khi sửa (1): a. 1 test khác"),
            "{focus}"
        );
        assert!(headline(&focus).starts_with("Mới hỏng sau khi sửa (1): a"));
    }

    #[test]
    fn same_test_name_in_another_file_is_a_new_failure() {
        let before = ev("test old ... FAILED");
        let now = ev("test old ... FAILED\ntest old ... FAILED");
        assert_eq!(now.failures.len(), 2);
        assert!(!is_preexisting(&now, &before) && is_preexisting(&before, &now));
    }

    #[test]
    fn baseline_timeout_says_what_to_do() {
        let mut e = ev("timeout sau 90s\n> Task :compileJava");
        e.exit_code = None;
        let s = describe(&e, false);
        assert!(
            s.contains("HẾT GIỜ (timeout sau 90s)") && s.contains("pxh test --run"),
            "{s}"
        );
    }

    #[test]
    fn missing_tests_or_launch_failure_are_not_preexisting_failures() {
        let none = ev(&format!("error: {NO_TESTS_HINT}\nrunning 0 tests"));
        assert!(!is_preexisting(&none, &none));
        let mut passed = ev("test a ... ok");
        passed.passed = true;
        assert!(!is_preexisting(&ev("test a ... FAILED"), &passed));
    }
}
