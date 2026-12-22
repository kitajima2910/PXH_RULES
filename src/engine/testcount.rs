//! Đếm số test thực sự đã chạy từ dòng tổng kết của test runner. Nhiều runner thoát mã 0 cả khi không
//! chạy test nào (bộ lọc gõ sai tên, mọi test bị skip, project chưa có test): đó không phải là pass.

use crate::engine::jvm;
use crate::engine::php_focus;

pub const NO_TESTS_HINT: &str = "không có test nào được chạy. Kiểm tra lại tên/bộ lọc test và các test bị skip; nếu project chưa có test thì viết test cho thay đổi này";

/// Output có dòng tổng kết của test runner nhưng cộng lại không có test nào được chạy.
/// Output không có dòng tổng kết nào nhận ra được thì trả về `false` (không đoán).
pub fn ran_no_tests(output: &str, args: &[String]) -> bool {
    let mut seen = false;
    let mut total = 0i64;
    for n in output.lines().filter_map(executed) {
        seen = true;
        total += n;
    }
    // `node --test` báo chính file là một test khi bộ lọc tên không khớp test nào trong file đó.
    if args.iter().any(|a| a.starts_with("--test-name-pattern")) {
        total -= output.lines().filter(|l| is_node_file_entry(l)).count() as i64;
    }
    // Maven build xong mà không nhắc gì tới test: project chưa có test nào.
    if !seen && output.contains("BUILD SUCCESS") && jvm::compiles_only(args).is_none() {
        return true;
    }
    seen && total <= 0
}

/// Dòng tổng kết: số test đã chạy mà dòng này đóng góp. `None` nếu không phải dòng tổng kết.
pub fn executed(line: &str) -> Option<i64> {
    let l = line.trim();
    if let Some(n) = jvm::executed(l) {
        return Some(n);
    }
    if let Some(n) = php_focus::executed(l) {
        return Some(n);
    }
    // cargo
    if let Some(r) = l.strip_prefix("test result: ") {
        return Some(sum(r, &["passed", "failed", "measured"]));
    }
    // unittest
    if let Some(r) = l.strip_prefix("Ran ") {
        let mut w = r.split_whitespace();
        let n = w.next()?.parse().ok()?;
        return w.next()?.starts_with("test").then_some(n);
    }
    // node --test (TAP và spec): `tests` tính cả test bị skip/todo.
    if let Some(r) = l.strip_prefix("# ").or_else(|| l.strip_prefix("ℹ ")) {
        let (key, n) = r.split_once(' ')?;
        let n: i64 = n.trim().parse().ok()?;
        return match key {
            "tests" => Some(n),
            "skipped" | "todo" => Some(-n),
            _ => None,
        };
    }
    // go test: mỗi package một dòng.
    if line.starts_with("ok  \t") {
        return Some(!l.ends_with("[no tests to run]") as i64);
    }
    if line.starts_with("?   \t") && l.ends_with("[no test files]") {
        return Some(0);
    }
    // jest, vitest
    if let Some(r) = l
        .strip_prefix("Tests:")
        .or_else(|| l.strip_prefix("Tests  "))
    {
        return counts(r).next().map(|_| sum(r, &["passed", "failed"]));
    }
    if l.starts_with("No tests found") || l.starts_with("No test files found") {
        return Some(0);
    }
    // mocha
    let first = counts(l).next();
    if let Some((n, "passing" | "failing")) = first {
        return l.starts_with(|c: char| c.is_ascii_digit()).then_some(n);
    }
    // pytest: `==== 1 passed, 2 skipped in 0.01s ====`
    let p = l.trim_matches(|c| c == '=' || c == ' ');
    let (head, time) = p.rsplit_once(" in ")?;
    if !time.starts_with(|c: char| c.is_ascii_digit()) || !time.contains('s') {
        return None;
    }
    if head == "no tests ran" {
        return Some(0);
    }
    const PYTEST: &[&str] = &[
        "passed",
        "failed",
        "xfailed",
        "xpassed",
        "error",
        "errors",
        "skipped",
        "deselected",
        "warning",
        "warnings",
    ];
    head.split(", ")
        .all(|c| counts(c).next().is_some_and(|(_, k)| PYTEST.contains(&k)))
        .then(|| sum(head, &PYTEST[..6]))
}

/// Số test fail mà dòng tổng kết của Jest, Vitest hoặc Mocha (`N failing`) báo.
pub fn failed(line: &str) -> i64 {
    let l = line.trim();
    if l.starts_with("Tests:") || l.starts_with("Tests  ") {
        return sum(l, &["failed"]);
    }
    match counts(l).next() {
        Some((n, "failing")) if l.starts_with(|c: char| c.is_ascii_digit()) => n,
        _ => 0,
    }
}

/// Các cặp `<số> <nhãn>` trong dòng.
fn counts(s: &str) -> impl Iterator<Item = (i64, &str)> {
    s.split_whitespace()
        .zip(s.split_whitespace().skip(1))
        .filter_map(|(n, k)| Some((n.parse().ok()?, k.trim_end_matches([',', ';']))))
}

fn sum(s: &str, labels: &[&str]) -> i64 {
    counts(s)
        .filter(|(_, k)| labels.contains(k))
        .map(|(n, _)| n)
        .sum()
}

/// `ok 1 - C:\\x\\a.test.js` hoặc `✔ /x/a.test.js (78ms)`.
fn is_node_file_entry(line: &str) -> bool {
    let name = if let Some(r) = line.strip_prefix("ok ") {
        r.split_once(" - ").map_or("", |(_, n)| n)
    } else if let Some(r) = line.strip_prefix("✔ ") {
        r.rsplit_once(" (").map_or(r, |(n, _)| n)
    } else {
        return false;
    };
    let name = name.trim();
    // node in đường dẫn hoặc chỉ tên file; tên test thường có khoảng trắng (`parses a.js`).
    (name.contains(['/', '\\']) || !name.contains(' '))
        && [".js", ".mjs", ".cjs", ".ts", ".mts", ".cts"]
            .iter()
            .any(|e| name.ends_with(e))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn none(out: &str) -> bool {
        ran_no_tests(out, &[])
    }

    #[test]
    fn zero_tests_is_detected_for_each_runner() {
        for out in [
            "running 0 tests\n\ntest result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 92 filtered out; finished in 0.00s",
            "test result: ok. 0 passed; 0 failed; 3 ignored; 0 measured; 0 filtered out",
            "Ran 0 tests in 0.000s\n\nOK",
            "1..0\n# tests 0\n# suites 0\n# pass 0\n# skipped 0",
            "# tests 1\n# pass 0\n# fail 0\n# skipped 1\n# todo 0",
            "ℹ tests 0\nℹ pass 0",
            "ok  \tdemo/a\t0.012s [no tests to run]\n?   \tdemo/b\t[no test files]",
            "Test Suites: 1 skipped, 0 of 1 total\nTests:       1 skipped, 1 total",
            "No tests found, exiting with code 0",
            " Test Files  1 skipped (1)\n      Tests  1 skipped (1)",
            "\n  0 passing (1ms)\n",
            "s      [100%]\r\n1 skipped in 0.01s\r\n",
            "==== no tests ran in 0.04s ====",
        ] {
            assert!(none(out), "{out}");
        }
    }

    #[test]
    fn some_tests_or_unknown_output_is_not_flagged() {
        for out in [
            // Bộ lọc chỉ khớp ở một trong nhiều target.
            "test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured\ntest result: ok. 1 passed; 0 failed; 0 ignored; 0 measured",
            "Ran 1 test in 0.000s\n\nOK",
            "# tests 3\n# pass 2\n# skipped 1\n# todo 0",
            "ok  \tdemo/a\t0.012s\n?   \tdemo/b\t[no test files]",
            "ok  \tdemo/a\t(cached)",
            "Tests:       1 skipped, 4 passed, 5 total",
            "      Tests  2 passed | 1 skipped (3)",
            "  12 passing (30ms)\n  1 pending",
            "==== 2 passed, 1 skipped, 3 warnings in 0.01s ====",
            "3 passed in 61.20s (0:01:01)",
            // Không phải test runner, hoặc chỉ biên dịch.
            "Finished `test` profile [unoptimized] target(s) in 1.69s",
            "0 files changed in 3s",
            "",
        ] {
            assert!(!none(out), "{out}");
        }
    }

    #[test]
    fn node_name_pattern_does_not_count_the_file_itself() {
        let args = ["--test".to_string(), "--test-name-pattern=zzz".to_string()];
        let file = "ok 1 - C:\\\\x\\\\a.test.js\n# tests 1\n# pass 1\n# skipped 0";
        assert!(ran_no_tests(file, &args));
        assert!(ran_no_tests("✔ /x/a.test.js (78.7ms)\nℹ tests 1", &args));
        assert!(ran_no_tests("ok 1 - a.test.js\n# tests 1", &args));
        assert!(!ran_no_tests("ok 1 - parses a.js\n# tests 1", &args));
        // Không lọc: file script tự assert là một test hợp lệ.
        assert!(!ran_no_tests(file, &args[..1]));
        assert!(!ran_no_tests("ok 1 - parses a/b\n# tests 1", &args));
    }
}
