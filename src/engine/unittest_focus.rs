//! Rút gọn output fail của `unittest`: tổng số lỗi, rồi từng test với vị trí trong mã của project và
//! thông báo lỗi ở cuối traceback. Rút gọn lần hai trên kết quả của lần một vẫn giữ các phần đó.

use crate::engine::js_focus::{render, start, Block, MAX_BLOCK_LINES};

/// `FAILED (failures=1, errors=2)`
pub fn is_summary(l: &str) -> bool {
    l.starts_with("FAILED (") && (l.contains("failures=") || l.contains("errors="))
}

pub fn unittest_focus(clean: &str, max: usize) -> Option<String> {
    let summary = clean.lines().rfind(|l| is_summary(l))?;
    let blocks = blocks(clean);
    (!blocks.is_empty()).then(|| render(Some(summary), &blocks, max))
}

fn is_rule(l: &str) -> bool {
    l.len() >= 20 && l.chars().all(|c| c == '=' || c == '-')
}

fn blocks(clean: &str) -> Vec<Block> {
    let lines: Vec<&str> = clean.lines().collect();
    let mut out: Vec<Block> = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let head = lines[i];
        i += 1;
        if !head.starts_with("ERROR: ") && !head.starts_with("FAIL: ") {
            continue;
        }
        // Dòng mô tả của test nằm trước dòng ngăn cách, không phải thông báo lỗi.
        if lines.get(i).is_some_and(|l| !is_rule(l)) && lines.get(i + 1).is_some_and(|l| is_rule(l))
        {
            i += 1;
        }
        i += usize::from(lines.get(i).is_some_and(|l| is_rule(l)));
        let end = lines[i..]
            .iter()
            .position(|l| {
                is_rule(l) || is_summary(l) || l.starts_with("ERROR: ") || l.starts_with("FAIL: ")
            })
            .map_or(lines.len(), |n| i + n);
        let body = body(&lines[i..end]);
        // `subTest` cho mỗi bộ tham số một khối; cùng test và cùng thông báo thì một khối là đủ.
        let same = out
            .iter()
            .any(|b| test_id(&b.head) == test_id(head) && b.body.first() == body.first());
        if !same && start(&mut out, head.to_string()) {
            if let Some(b) = out.last_mut() {
                b.body = body;
            }
        }
        i = end;
    }
    out
}

/// `ERROR: test_x (tests.T.test_x)`, bỏ phần tham số của `subTest` phía sau.
fn test_id(head: &str) -> &str {
    head.find(')').map_or(head, |i| &head[..=i])
}

fn body(lines: &[&str]) -> Vec<String> {
    // Ngoại lệ lồng nhau: traceback cuối cùng là lỗi thật sự thoát ra ngoài.
    let Some(from) = lines.iter().rposition(|l| l.starts_with("Traceback (")) else {
        // Đã rút gọn ở lần trước.
        return lines
            .iter()
            .filter(|l| !l.trim().is_empty())
            .take(MAX_BLOCK_LINES)
            .map(|l| l.to_string())
            .collect();
    };
    let trace = &lines[from + 1..];
    let message_at = trace
        .iter()
        .position(|l| !l.is_empty() && !l.starts_with(' '))
        .unwrap_or(trace.len());
    let frames: Vec<(String, bool)> = trace[..message_at]
        .iter()
        .enumerate()
        .filter_map(|(k, l)| frame(l, trace.get(k + 1).copied().unwrap_or_default()))
        .collect();
    // Dòng cuối trong mã của project; lỗi nằm hẳn trong thư viện thì lấy dòng cuối cùng.
    let place = frames
        .iter()
        .rfind(|(_, library)| !library)
        .or(frames.last())
        .map(|(f, _)| f.clone());
    let message = trace[message_at..]
        .iter()
        .filter(|l| !l.trim().is_empty())
        .take(MAX_BLOCK_LINES - 1)
        .map(|l| format!("  {l}"));
    // Thông báo lỗi đứng trước để không bao giờ bị cắt vì hết chỗ.
    message.chain(place).collect()
}

/// `File "x/y.py", line 3, in f` và dòng code bên dưới; `true` nếu thuộc thư viện của Python.
fn frame(l: &str, code: &str) -> Option<(String, bool)> {
    let (path, rest) = l.trim().strip_prefix("File \"")?.split_once("\", line ")?;
    let (line, name) = rest.split_once(", in ").unwrap_or((rest, "?"));
    let path = path.replace('\\', "/");
    let lower = path.to_lowercase();
    let library = lower.contains("site-packages/")
        || lower.contains("/unittest/")
        || lower.contains("/lib/python")
        || lower.contains("/python3") && lower.contains("/lib/")
        || path.starts_with('<');
    let tail: Vec<&str> = path.rsplit('/').take(3).collect();
    let short = tail.into_iter().rev().collect::<Vec<_>>().join("/");
    Some((
        format!("  at {short}:{line} in {name}: {}", code.trim()),
        library,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::exec::{focus_lines, headline};

    fn sample() -> String {
        let rule = "=".repeat(70);
        let dash = "-".repeat(70);
        let case = |n: usize| {
            format!(
                "{rule}\nERROR: test_neg (tests.T.test_neg) (start=-{n})\nMô tả của test.\n{dash}\nTraceback (most recent call last):\n  File \"C:\\p\\q\\r\\tests\\t.py\", line 40, in test_neg\n    actual = list(\n        f(\n            wrapper(iterable), 'A', start, stop\n        )\n    )\n  File \"C:\\p\\q\\r\\lib\\recipes.py\", line 894, in f\n    it = islice(iterable, start, stop)\nValueError: Indices for islice() must be None\n\n"
            )
        };
        let fail = format!("{rule}\nFAIL: test_eq (tests.T.test_eq)\n{dash}\nTraceback (most recent call last):\n  File \"/p/tests/t.py\", line 7, in test_eq\n    self.assertEqual(1, 2)\n    ~~~~^^^^\n  File \"/usr/lib/python3.12/unittest/case.py\", line 9, in fail\n    raise self.failureException(msg)\nAssertionError: 1 != 2\n\n");
        let cases: String = (1..40).map(case).collect();
        format!(
            "..EE\n{fail}{cases}{dash}\nRan 5 tests in 0.1s\n\nFAILED (failures=1, errors=39)\n"
        )
    }

    #[test]
    fn message_place_and_total_survive() {
        let once = focus_lines(&sample(), 1500);
        let twice = focus_lines(&once, 500);
        for f in [&once, &twice] {
            assert!(f.starts_with("FAILED (failures=1, errors=39)"), "{f}");
            assert!(
                f.contains("AssertionError: 1 != 2") && f.contains("p/tests/t.py:7 in test_eq"),
                "{f}"
            );
            assert!(
                f.contains("ValueError: Indices for islice() must be None"),
                "{f}"
            );
            assert!(
                !f.contains("Mô tả") && !f.contains("unittest/case.py"),
                "{f}"
            );
        }
        assert!(
            once.contains("r/lib/recipes.py:894 in f: it = islice("),
            "{once}"
        );
        assert_eq!(once.matches("ERROR: ").count(), 1, "{once}");
        // Hẹp đến mấy thì test đầu tiên vẫn còn thông báo lỗi.
        assert!(focus_lines(&once, 180).contains("AssertionError: 1 != 2"));
        assert_eq!(headline(&once), "FAIL: test_eq (tests.T.test_eq)");
    }

    #[test]
    fn other_output_is_left_alone() {
        assert!(unittest_focus("ERROR: cannot open file\nbuild stopped", 500).is_none());
        assert!(unittest_focus("test a::b ... FAILED", 500).is_none());
    }
}
