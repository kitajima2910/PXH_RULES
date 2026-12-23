//! Rút gọn output fail của PHPUnit và Pest: dòng tổng kết, rồi từng test với thông báo lỗi và vị trí
//! trong mã của project. Rút gọn lần hai trên kết quả của lần một vẫn cho cùng danh sách test.

use crate::engine::js_focus::{render, start, Block, MAX_BLOCK_LINES};

/// `Tests: 5, Assertions: 7, Failures: 1.` (PHPUnit) hoặc `Tests:  1 failed, 4 passed (5 assertions)`
/// (Pest).
pub fn is_summary(l: &str) -> bool {
    let t = l.trim();
    t.starts_with("Tests:") && (t.contains("Assertions: ") || t.contains(" assertion"))
}

/// Số test PHPUnit đã chạy mà dòng này báo, không tính test bị bỏ qua hoặc chưa viết xong.
pub fn executed(l: &str) -> Option<i64> {
    let t = l.trim();
    if t == "No tests executed!" {
        return Some(0);
    }
    let first_number = |s: &str| {
        s.trim_start()
            .split(|c: char| !c.is_ascii_digit())
            .next()
            .and_then(|n| n.parse::<i64>().ok())
    };
    if let Some(r) = t.strip_prefix("OK (").filter(|r| r.contains(" assertion")) {
        return first_number(r);
    }
    if !t.starts_with("Tests: ") || !t.contains("Assertions: ") {
        return None;
    }
    let count = |key: &str| {
        t.split_once(key)
            .and_then(|(_, r)| first_number(r))
            .unwrap_or(0)
    };
    Some(count("Tests: ") - count("Skipped: ") - count("Incomplete: "))
}

pub fn php_focus(clean: &str, max: usize) -> Option<String> {
    let summary = clean.lines().rfind(|l| is_summary(l))?.trim();
    let blocks = blocks(clean);
    (!blocks.is_empty()).then(|| render(Some(summary), &blocks, max))
}

/// Tên các test fail; rỗng nếu không phải output của PHPUnit/Pest.
pub fn failing(clean: &str) -> Vec<String> {
    if !clean.lines().any(is_summary) {
        return vec![];
    }
    blocks(clean).into_iter().map(|b| b.head).collect()
}

/// `3) App\CartTest::testTotal` trong danh sách lỗi của PHPUnit.
pub fn is_numbered_test(l: &str) -> bool {
    l.split_once(") ").is_some_and(|(n, name)| {
        !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()) && name.contains("::")
    })
}

/// Tiêu đề một mục của PHPUnit; `true` nếu mục đó liệt kê test fail (không phải cảnh báo, test bỏ qua).
fn section(l: &str) -> Option<bool> {
    let there = l.starts_with("There was ") || l.starts_with("There were ");
    let triggered = l.starts_with(|c: char| c.is_ascii_digit()) && l.contains(" triggered ");
    ((there || triggered) && l.ends_with(':'))
        .then(|| there && [" failure", " error"].iter().any(|k| l.contains(k)))
}

fn is_end(l: &str) -> bool {
    matches!(l, "--" | "FAILURES!" | "ERRORS!") || is_summary(l) || section(l).is_some()
}

/// `src/Cart.php:12`
fn is_place(l: &str) -> bool {
    l.rsplit_once(".php:")
        .is_some_and(|(_, n)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
}

fn is_library(l: &str) -> bool {
    let l = l.replace('\\', "/");
    l.contains("vendor/") || l.contains("phar://")
}

/// Bỏ giá trị tham số của data provider, có thể rất dài; giữ tên hoặc số thứ tự của bộ dữ liệu.
fn without_data(head: &str) -> &str {
    if let Some((h, _)) = head.split_once(" with data (") {
        return h;
    }
    match head.split_once(" with data set ") {
        Some((h, r)) => r
            .split_once(" (")
            .map_or(head, |(set, _)| &head[..h.len() + 15 + set.len()]),
        None => head,
    }
}

/// Vị trí ném lỗi rồi vị trí trong test, bỏ thư viện.
fn places(all: &[String]) -> Vec<String> {
    let own: Vec<&String> = all.iter().filter(|l| !is_library(l)).collect();
    let mut out: Vec<String> = match (own.first(), own.last()) {
        (Some(a), Some(b)) => vec![a.to_string(), b.to_string()],
        _ => all.iter().take(1).cloned().collect(),
    };
    out.dedup();
    out
}

/// Vị trí đứng ngay sau thông báo lỗi, để phần so sánh giá trị dài không đẩy nó ra khỏi phần trích.
fn insert_places(body: &mut Vec<String>, at: &[String]) {
    let i = body.len().min(1);
    body.splice(i..i, places(at));
}

fn blocks(clean: &str) -> Vec<Block> {
    let lines: Vec<&str> = clean.lines().map(str::trim_end).collect();
    let mut out: Vec<Block> = Vec::new();
    // Phần trích hoặc output bị cắt giữa có thể không còn tiêu đề mục.
    let mut failing = true;
    let mut i = 0;
    while i < lines.len() {
        let l = lines[i];
        i += 1;
        if let Some(f) = section(l) {
            failing = f;
            continue;
        }
        if let Some((head, class)) = pest_head(l) {
            let end = lines[i..]
                .iter()
                .position(|l| pest_head(l).is_some() || l.trim().starts_with("──") || is_summary(l))
                .map_or(lines.len(), |n| i + n);
            let body = pest_body(&lines[i..end], class);
            push(&mut out, head, body);
            i = end;
            continue;
        }
        if !failing || !is_numbered_test(l) {
            continue;
        }
        let end = lines[i..]
            .iter()
            .position(|l| is_numbered_test(l) || is_end(l))
            .map_or(lines.len(), |n| i + n);
        let part = || lines[i..end].iter().filter(|l| !l.trim().is_empty());
        let at: Vec<String> = part()
            .filter(|l| is_place(l))
            .map(|l| l.to_string())
            .collect();
        let mut body: Vec<String> = part()
            .filter(|l| !is_place(l))
            .take(MAX_BLOCK_LINES - 2)
            .map(|l| l.to_string())
            .collect();
        insert_places(&mut body, &at);
        push(&mut out, without_data(l).to_string(), body);
        i = end;
    }
    out
}

fn push(out: &mut Vec<Block>, head: String, body: Vec<String>) {
    if start(out, head) {
        if let Some(b) = out.last_mut() {
            b.body = body;
        }
    }
}

/// `   FAILED  Tests\CartTest > adds prices            RuntimeException   `; tên dài thì chỉ còn hai
/// khoảng trắng trước tên lớp.
fn pest_head(l: &str) -> Option<(String, Option<&str>)> {
    let r = l.trim().strip_prefix("FAILED  ")?;
    if !r.contains(" > ") {
        return None;
    }
    let (name, class) = match r.split_once("  ") {
        Some((n, c)) => (n, Some(c.trim())),
        None => (r, None),
    };
    Some((format!("FAILED  {}", name.trim()), class))
}

fn pest_body(lines: &[&str], class: Option<&str>) -> Vec<String> {
    let mut at: Vec<String> = Vec::new();
    let mut body: Vec<String> = Vec::new();
    for t in lines.iter().map(|l| l.trim()).filter(|l| !l.is_empty()) {
        // `at src/Cart.php:4` hoặc `2   tests/CartTest.php:5`
        let numbered = t.trim_start_matches(|c: char| c.is_ascii_digit());
        if is_place(t) && (t.starts_with("at ") || numbered.len() < t.len()) {
            let place = t.strip_prefix("at ").unwrap_or(numbered).trim();
            at.push(format!("  at {place}"));
        } else if at.is_empty() && !t.contains('▕') && body.len() < MAX_BLOCK_LINES - 2 {
            let prefix = class
                .filter(|_| body.is_empty())
                .map_or(String::new(), |c| format!("{c}: "));
            body.push(format!("  {prefix}{t}"));
        }
    }
    insert_places(&mut body, &at);
    body
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::baseline::failing_names;
    use crate::engine::exec::{focus_lines, headline, launch_failure};
    use crate::engine::testcount::ran_no_tests;

    fn phpunit() -> String {
        let vendor = "vendor\\phpunit\\phpunit\\src\\Framework\\TestCase.php:99\n".repeat(20);
        format!(
            "PHPUnit 13.4.7 by Sebastian Bergmann and contributors.\n\n{}\nThere was 1 error:\n\n1) App\\RowTest::selects@offset then name with data ([0, 'name'], [7, 'Ada'])\nApp\\QueryException: The column `name` does not exist.\n\n{vendor}src\\QueryException.php:29\nsrc\\Row.php:107\nsrc\\RowTest.php:32\n\n--\n\nThere were 2 failures:\n\n1) App\\WriterTest::testA with data set #0 (1, 2)\nFailed asserting that two strings are equal.\n--- Expected\n+++ Actual\n@@ @@\n-'a'\n+'b'\n\nsrc\\WriterTest.php:5\n\n2) App\\WriterTest::testB\nFailed asserting that false is true.\n\nsrc\\WriterTest.php:9\n\n--\n\n1 test triggered 1 deprecation:\n\n1) App\\OldTest::testOld\nold\n\nsrc\\OldTest.php:1\n\nERRORS!\nTests: 40, Assertions: 60, Errors: 1, Failures: 2, Skipped: 3.\n",
            ".".repeat(1600)
        )
    }

    #[test]
    fn phpunit_keeps_message_and_project_places() {
        let raw = phpunit();
        let once = focus_lines(&raw, 1500);
        assert!(once.starts_with("Tests: 40, Assertions: 60"), "{once}");
        for want in [
            "The column `name` does not exist",
            "src\\QueryException.php:29",
            "src\\RowTest.php:32",
            "+'b'",
            // Vị trí đứng trước phần so sánh giá trị, vốn có thể rất dài.
            "src\\WriterTest.php:5\n--- Expected",
            "src\\WriterTest.php:9",
        ] {
            assert!(once.contains(want), "{want}\n{once}");
        }
        assert!(
            !once.contains("vendor") && !once.contains("OldTest"),
            "{once}"
        );
        assert_eq!(headline(&once), "1) App\\RowTest::selects@offset then name");
        let names = [
            "App\\RowTest::selects@offset then name",
            "App\\WriterTest::testA with data set #0",
            "App\\WriterTest::testB",
        ];
        assert_eq!(failing_names(&raw), names);
        assert_eq!(failing_names(&focus_lines(&once, 1500)), names);
    }

    #[test]
    fn pest_keeps_message_class_and_places() {
        let raw = format!(
            "{}\n   FAIL  Tests\\CartTest\n  ⨯ adds prices   0.03s\n  ────────\n   FAILED  Tests\\CartTest > adds prices          \n  Failed asserting that 4 is identical to 3.\n\n  at tests\\CartTest.php:3\n      1▕ <?php\n  ➜   3▕ test('adds')\n\n  1   tests\\CartTest.php:3\n\n  ────────\n   FAILED  Tests\\CartTest > `empty` → it is fine      RuntimeException   \n  no items\n\n  at src\\Cart.php:4\n  ➜   4▕  boom\n\n  1   src\\Cart.php:4\n  2   tests\\CartTest.php:5\n\n  Tests:    2 failed, 1 skipped, 1 passed (4 assertions)\n  Duration: 0.27s\n",
            "x\n".repeat(900)
        );
        let once = focus_lines(&raw, 1500);
        assert!(once.contains("  Failed asserting that 4 is identical to 3."));
        assert!(
            once.contains(
                "  RuntimeException: no items\n  at src\\Cart.php:4\n  at tests\\CartTest.php:5"
            ),
            "{once}"
        );
        assert!(!once.contains('▕'));
        assert_eq!(headline(&once), "FAILED  Tests\\CartTest > adds prices");
        assert_eq!(failing_names(&raw).len(), 2);
        assert_eq!(php_focus(&once, 1500).as_deref(), Some(once.as_str()));
    }

    #[test]
    fn long_pest_name_is_separate_from_the_exception_class() {
        let head = pest_head(
            "   FAILED  Tests\\A > it shows an error when it cannot be c…  AssertionFailedError   ",
        );
        assert_eq!(
            head,
            Some((
                "FAILED  Tests\\A > it shows an error when it cannot be c…".into(),
                Some("AssertionFailedError")
            ))
        );
    }

    #[test]
    fn counts_and_launch_errors() {
        for out in [
            "No tests executed!",
            "OK, but some tests were skipped!\nTests: 2, Assertions: 0, Skipped: 2.",
            "  Tests:    1 skipped (0 assertions)",
        ] {
            assert!(ran_no_tests(out, &[]), "{out}");
        }
        for out in [
            "OK (5 tests, 5 assertions)",
            "Tests: 1654, Assertions: 3707, Failures: 5, Skipped: 3.",
            "  Tests:    1 skipped, 2 passed (3 assertions)",
        ] {
            assert!(!ran_no_tests(out, &[]), "{out}");
        }
        assert!(launch_failure("Could not open input file: vendor/bin/phpunit").is_some());
        assert!(launch_failure(
            "PHP Fatal error:  Uncaught Error: Failed opening required 'x/vendor/autoload.php'"
        )
        .is_some());
        assert!(launch_failure(&phpunit()).is_none());
    }
}
