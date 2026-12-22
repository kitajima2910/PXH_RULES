//! Rút gọn output fail của Jest, Vitest, Mocha: giữ tên test, thông báo lỗi, giá trị mong đợi/nhận
//! được và vị trí; bỏ log của thư viện, khung mã nguồn và stack trace.
//! Rút gọn lần hai trên kết quả của lần một vẫn cho cùng danh sách test.

use crate::engine::exec::strip_ansi;
use crate::engine::jvm;
use crate::engine::php_focus;
use crate::engine::testcount::failed;

pub(crate) const MAX_BLOCK_LINES: usize = 14;
const MAX_LINE_CHARS: usize = 200;

pub(crate) struct Block {
    pub head: String,
    pub body: Vec<String>,
}

/// None nếu output không phải của Jest/Vitest/Mocha hoặc không có test nào fail.
pub fn js_focus(s: &str, max: usize) -> Option<String> {
    let clean = strip_ansi(s);
    let blocks = blocks(&clean);
    // Dòng tổng kết đứng đầu để luôn biết còn bao nhiêu test fail ngoài phần trích.
    let summary = clean.lines().rfind(|l| failed(l) > 0);
    (!blocks.is_empty()).then(|| render(summary, &blocks, max))
}

/// Dòng tổng kết rồi từng khối, chia đều cho tối đa 3 khối đầu.
pub(crate) fn render(summary: Option<&str>, blocks: &[Block], max: usize) -> String {
    let mut out = String::new();
    let mut used = 0;
    let mut push = |l: &str, limit: usize| {
        let l: String = l.trim_end().chars().take(MAX_LINE_CHARS).collect();
        let n = l.chars().count() + 1;
        if used + n > limit {
            return false;
        }
        used += n;
        out.push_str(&l);
        out.push('\n');
        true
    };
    if let Some(l) = summary {
        push(l, max);
    }
    // Chia đều cho tối đa 3 test đầu, để một diff dài không che mất test khác.
    let share = max / blocks.len().min(3);
    for (k, b) in blocks.iter().enumerate() {
        if !push(&b.head, max) {
            break;
        }
        let limit = (share * (k + 1)).min(max);
        for (j, l) in b.body.iter().enumerate() {
            // Dòng đầu là thông báo lỗi: tên test dài đến đâu cũng phải còn nó.
            if !push(l, if j == 0 { max } else { limit }) {
                break;
            }
        }
    }
    out.trim_end().to_string()
}

/// Tên các test fail, dùng để làm tiêu đề và nhận ra lỗi lặp lại.
pub fn failing_tests(s: &str) -> Vec<String> {
    let clean = strip_ansi(s);
    let names: Vec<String> = blocks(&clean)
        .into_iter()
        .map(|b| b.head.trim().to_string())
        .collect();
    if names.is_empty() {
        let php = php_focus::failing(&clean);
        return if php.is_empty() {
            jvm::failing(&clean)
        } else {
            php
        };
    }
    names
}

fn blocks(clean: &str) -> Vec<Block> {
    let lines: Vec<&str> = clean.lines().collect();
    // `1) tên` chỉ là danh sách lỗi của Mocha khi nằm sau dòng `N failing`.
    let mocha_from = lines
        .iter()
        .position(|l| l.trim().split_once(" failing").is_some() && failed(l) > 0)
        .unwrap_or(lines.len());
    let mut out: Vec<Block> = Vec::new();
    let mut open = false;
    let mut i = 0;
    while i < lines.len() {
        let l = lines[i];
        let t = l.trim();
        i += 1;
        if let Some(name) = t.strip_prefix("● ") {
            // `● Console` là log của code, không phải test fail.
            open = !matches!(name, "Console" | "Cannot log after tests are done.");
            if open {
                open = start(&mut out, t.to_string());
            }
            continue;
        }
        if t.starts_with("FAIL ") && (t.contains(" > ") || t.contains(" [ ")) {
            open = start(&mut out, t.to_string());
            continue;
        }
        // Dạng đã rút gọn của lỗi ngoài test, xem `unhandled`.
        if t.starts_with(UNHANDLED) {
            open = start(&mut out, t.to_string());
            continue;
        }
        if let Some(head) = unhandled(t, &lines[i..]) {
            i += lines[i..]
                .iter()
                .take_while(|l| l.trim().is_empty())
                .count()
                + 1;
            open = start(&mut out, head);
            continue;
        }
        if i > mocha_from && is_numbered(t) {
            let mut head = t.to_string();
            // Tên `describe`/`it` nằm trên nhiều dòng, dòng cuối kết thúc bằng `:`.
            while !head.ends_with(':') && i < lines.len() && !lines[i].trim().is_empty() {
                head.push_str(" › ");
                head.push_str(lines[i].trim());
                i += 1;
            }
            open = start(&mut out, head);
            continue;
        }
        if !open || t.is_empty() {
            continue;
        }
        // Jest: nội dung của test fail thụt vào ít nhất 4 cột; ít hơn là đã sang phần khác.
        let jest = out.last().is_some_and(|b| b.head.starts_with('●'));
        if (jest && l.len() - l.trim_start().len() < 4) || t.starts_with("⎯⎯") {
            open = false;
            continue;
        }
        let Some(b) = out.last_mut() else { continue };
        if is_code_frame(t) || b.body.len() >= MAX_BLOCK_LINES {
            continue;
        }
        let is_frame = |t: &str| t.starts_with("at ") || t.starts_with("❯ ");
        if is_frame(t) {
            let external = t.contains("node_modules") || t.contains("node:");
            if external || b.body.iter().any(|x| is_frame(x.trim())) {
                continue;
            }
        }
        b.body.push(l.to_string());
    }
    out
}

const UNHANDLED: &str = "⎯ Unhandled ";

/// Vitest: lỗi kiểu TypeScript, promise bị từ chối... làm cả lần chạy FAIL dù mọi test đều pass.
/// `rest` là các dòng sau tiêu đề mục. Trả về `⎯ Unhandled <loại> (<file:dòng>): <thông báo>`.
fn unhandled(title: &str, rest: &[&str]) -> Option<String> {
    let kind = title
        .strip_prefix("⎯⎯")?
        .trim_matches(|c: char| c == '⎯' || c == ' ');
    // `Unhandled Errors` là tiêu đề của cả phần, các lỗi nằm trong mục con.
    if !kind.starts_with("Unhandled ") || kind == "Unhandled Errors" {
        return None;
    }
    let section = || {
        rest.iter()
            .map(|l| l.trim())
            .take_while(|l| !l.starts_with("⎯⎯"))
    };
    let message = section().find(|l| !l.is_empty())?;
    let place = section()
        .find_map(|l| l.strip_prefix("❯ "))
        .and_then(|l| l.split_whitespace().last())
        .map(|p| format!(" ({p})"))
        .unwrap_or_default();
    Some(format!("⎯ {kind}{place}: {message}"))
}

/// Mở khối mới; Jest in lại mọi lỗi ở cuối (`Summary of all failing tests`) nên bỏ khối trùng tên.
pub(crate) fn start(out: &mut Vec<Block>, head: String) -> bool {
    if out.iter().any(|b| b.head == head) {
        return false;
    }
    out.push(Block { head, body: vec![] });
    true
}

fn is_numbered(t: &str) -> bool {
    t.split_once(") ")
        .is_some_and(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
}

/// Dòng trích mã nguồn: `> 12 | code`, `12| code`, `   |   ^`.
fn is_code_frame(t: &str) -> bool {
    let t = t.strip_prefix('>').unwrap_or(t).trim_start();
    t.trim_start_matches(|c: char| c.is_ascii_digit())
        .trim_start()
        .starts_with('|')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::exec::{focus_lines, headline};

    const NOISE: &str = "  console.warn node_modules\\moment\\moment.js:287\n    Deprecation warning: not recognized\n    Error: \n        at configFromString (C:\\x\\node_modules\\moment\\moment.js:2550:19)\n";

    fn jest() -> String {
        format!(
            "{}FAIL test\\a.test.js\n  ● Console\n\n    Error: noise from lib\n\n  ● Update locale › Merges nested\n\n    expect(received).toBe(expected)\n\n    Expected value to be:\n      \"after\"\n    Received:\n      undefined\n\n    \u{1b}[31m>\u{1b}[39m\u{1b}[90m 87 |\u{1b}[39m   expect(x)\n      at Object.<anonymous> (test/a.test.js:87:49)\n      at run (node_modules/jest/x.js:1:1)\n\n  ● Update locale › Still replaces\n\n    TypeError: boom\n\n{}\nTest Suites: 1 failed, 1 total\nTests:       2 failed, 5 passed, 7 total\n",
            NOISE.repeat(5),
            NOISE.repeat(5)
        )
    }

    #[test]
    fn jest_keeps_failing_tests_and_drops_library_noise() {
        let first = focus_lines(&jest(), 1500);
        let second = focus_lines(&first, 330);
        for f in [&first, &second] {
            for want in [
                "Tests:       2 failed",
                "● Update locale › Merges nested",
                "\"after\"",
                "● Update locale › Still replaces",
                "TypeError: boom",
            ] {
                assert!(f.contains(want), "thiếu {want}:\n{f}");
            }
            for noise in ["moment", "noise from lib", "87 |", "node_modules"] {
                assert!(!f.contains(noise), "thừa {noise}:\n{f}");
            }
        }
        assert!(first.contains("test/a.test.js:87:49"));
        assert_eq!(headline(&first), "● Update locale › Merges nested");
    }

    #[test]
    fn vitest_and_mocha_failures_are_named() {
        let vitest = format!(
            "{}⎯⎯ Failed Tests 2 ⎯⎯\n\n FAIL  f.test.mjs > math > subs\nAssertionError: expected 1 to be 2\n\n- Expected\n+ Received\n\n ❯ f.test.mjs:3:137\n      3| code\n       |   ^\n⎯⎯⎯⎯[1/2]⎯\n\n FAIL  f.test.mjs > math > throws\nTypeError: null\n⎯⎯⎯⎯[2/2]⎯\n\n      Tests  2 failed | 2 passed (4)\n",
            NOISE.repeat(8)
        );
        let f = focus_lines(&vitest, 1000);
        assert_eq!(headline(&f), "FAIL  f.test.mjs > math > subs");
        assert!(f.contains("f.test.mjs:3:137") && f.contains("TypeError: null"));
        assert!(!f.contains("moment") && !f.contains("code"), "{f}");

        let mocha = format!(
            "  math\n    1) subs\n{}\n  1 passing (8ms)\n  2 failing\n\n  1) math\n       subs:\n\n      AssertionError: not equal\n\n1 !== 2\n\n      at Context.<anonymous> (t/f.js:2:130)\n      at next (file:///x/node_modules/mocha/lib/runner.js:1:1)\n\n  2) math\n       throws:\n     TypeError: null\n",
            NOISE.repeat(8)
        );
        let f = focus_lines(&mocha, 1000);
        assert_eq!(headline(&f), "1) math › subs:");
        assert!(f.contains("1 !== 2") && f.contains("t/f.js:2:130"), "{f}");
        assert!(f.contains("2) math › throws:\n     TypeError: null"), "{f}");
        assert!(!f.contains("moment") && !f.contains("runner.js"), "{f}");
        assert_eq!(failing_tests(&focus_lines(&f, 150)).len(), 2);
    }

    #[test]
    fn vitest_type_errors_are_named_with_their_place() {
        let one = |n: u32| {
            format!("⎯⎯⎯ Unhandled Source Error ⎯⎯⎯\nTypeCheckError: Type 'A' is not assignable to type 'B'.\n  Source provides no match\n ❯ src/clone.ts:{n}:5\n     25|     issues: x\n       |     ^\n\n")
        };
        let out = format!(
            "{}⎯⎯⎯⎯ Unhandled Errors ⎯⎯⎯⎯\n\nVitest caught 2 unhandled errors during the test run.\n\n{}{}⎯⎯⎯⎯⎯\n\n Test Files  5 passed (5)\n      Tests  46 passed (46)\nType Errors  no errors\n     Errors  2 errors\n",
            NOISE.repeat(8), one(25), one(40)
        );
        let f = focus_lines(&out, 1000);
        assert_eq!(headline(&f), "⎯ Unhandled Source Error (src/clone.ts:25:5): TypeCheckError: Type 'A' is not assignable to type 'B'.");
        assert!(
            f.contains("clone.ts:40:5") && !f.contains("no errors"),
            "{f}"
        );
        let again = focus_lines(&f, 300);
        assert_eq!(headline(&again), headline(&f));
        assert_eq!(failing_tests(&f).len(), 2);
    }

    #[test]
    fn other_output_is_not_js() {
        assert!(js_focus("FAIL: test_cut (t.T)\nerror: x", 100).is_none());
        assert!(js_focus("1) step one\n2) step two\nerror: x", 100).is_none());
        assert!(js_focus("● Console\n    Error: x", 100).is_none());
    }
}
