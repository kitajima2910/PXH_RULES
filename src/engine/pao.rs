//! `laravel/pao` (có sẵn trong bộ khung Laravel) thay output của PHPUnit/Pest bằng một dòng JSON khi
//! chạy trong AI agent. Đổi về dạng văn bản của PHPUnit để phần còn lại của engine đọc như thường.

use serde_json::Value;

/// Mở đầu của output đã bị thay.
pub const PREFIX: &[u8] = b"{\"tool\":";

/// Thay dòng JSON bằng văn bản tương đương; None nếu output không phải của `pao` hoặc JSON không nói
/// về test (`pao` cũng rút gọn PHPStan, Rector).
pub fn expand(output: &str) -> Option<String> {
    if !output.contains("{\"tool\":") {
        return None;
    }
    let mut found = false;
    let lines: Vec<String> = output
        .lines()
        .map(|l| match report(l.trim()) {
            Some(text) => {
                found = true;
                text
            }
            None => l.to_string(),
        })
        .collect();
    found.then(|| lines.join("\n"))
}

fn report(line: &str) -> Option<String> {
    if !line.starts_with("{\"tool\":") {
        return None;
    }
    let v: Value = serde_json::from_str(line).ok()?;
    let tests = v["tests"].as_i64()?;
    let count = |key: &str| v[key].as_i64().unwrap_or(0);
    let mut out = String::new();
    for (key, kind) in [("error_details", "error"), ("failures", "failure")] {
        let Some(list) = v[key].as_array().filter(|l| !l.is_empty()) else {
            continue;
        };
        out.push_str(&format!("There were {} {kind}s:\n\n", list.len()));
        for (i, d) in list.iter().enumerate() {
            let name = test_name(d["test"].as_str().unwrap_or("?::?"));
            let message = d["message"].as_str().unwrap_or_default();
            out.push_str(&format!("{}) {name}\n{message}\n\n", i + 1));
            for place in places(d) {
                out.push_str(&place);
                out.push('\n');
            }
            out.push('\n');
        }
        out.push_str("--\n\n");
    }
    for raw in v["raw"].as_array().into_iter().flatten() {
        if let Some(l) = raw.as_str() {
            out.push_str(l);
            out.push('\n');
        }
    }
    let mut summary = format!("Tests: {tests}, Assertions: {}", count("assertions"));
    for (key, label) in [
        ("errors", "Errors"),
        ("failed", "Failures"),
        ("skipped", "Skipped"),
        ("incomplete", "Incomplete"),
        ("warnings", "Warnings"),
        ("deprecations", "Deprecations"),
    ] {
        if count(key) > 0 {
            summary.push_str(&format!(", {label}: {}", count(key)));
        }
    }
    out.push_str(&summary);
    out.push('.');
    Some(out)
}

fn places(detail: &Value) -> Vec<String> {
    let trace: Vec<String> = detail["trace"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| t.as_str().map(String::from))
        .collect();
    if !trace.is_empty() {
        return trace;
    }
    match (detail["file"].as_str(), detail["line"].as_i64()) {
        (Some(f), Some(n)) => vec![format!("{f}:{n}")],
        _ => vec![],
    }
}

/// `P\Tests\CartTest::__pest_evaluable_it_adds_prices` → `Tests\CartTest::it adds prices`
fn test_name(raw: &str) -> String {
    let Some((class, name)) = raw.split_once("::__pest_evaluable_") else {
        return raw.to_string();
    };
    let class = class.strip_prefix("P\\").unwrap_or(class);
    let (name, data) = match name.split_once(" with data set ") {
        Some((n, d)) => (n, format!(" with data set {d}")),
        None => (name, String::new()),
    };
    // Pest đổi `_` thành `__` rồi khoảng trắng thành `_`.
    let name = name
        .split("__")
        .map(|p| p.replace('_', " "))
        .collect::<Vec<_>>()
        .join("_");
    format!("{class}::{name}{data}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::baseline::failing_names;
    use crate::engine::exec::focus_lines;
    use crate::engine::testcount::ran_no_tests;

    // Output thật của pao 1.1 với Pest, đã rút ngắn đường dẫn.
    const FAIL: &str = r#"{"tool":"pest","result":"failed","tests":6,"passed":1,"assertions":4,"duration_ms":36,"failed":2,"failures":[{"test":"P\\Tests\\CartTest::__pest_evaluable_adds_prices","file":"\\p\\tests\\CartTest.php","line":3,"message":"Failed asserting that 5 is identical to 3.","trace":["C:\\p\\tests\\CartTest.php:3"]},{"test":"P\\Tests\\CartTest::__pest_evaluable_it_handles_sets with data set \"([1], 1)\"","file":"\\p\\tests\\CartTest.php","line":4,"message":"Failed asserting that 3 is identical to 1."}],"errors":1,"error_details":[{"test":"Tests\\DbTest::testRow","file":"\\p\\vendor\\x\\Connection.php","line":595,"message":"no such table","trace":["C:\\p\\vendor\\x\\Connection.php:595","C:\\p\\src\\Db.php:18"]}],"skipped":1}"#;

    #[test]
    fn failures_read_like_phpunit() {
        let text = expand(FAIL).unwrap();
        let names = [
            "Tests\\CartTest::adds prices",
            "Tests\\CartTest::it handles sets with data set \"([1], 1)\"",
            "Tests\\DbTest::testRow",
        ];
        assert_eq!(failing_names(&text), names, "{text}");
        let once = focus_lines(&format!("{text}{}", "\n.".repeat(900)), 700);
        for want in [
            "Tests: 6, Assertions: 4, Errors: 1, Failures: 2, Skipped: 1.",
            "Failed asserting that 5 is identical to 3.",
            "C:\\p\\src\\Db.php:18",
            "\\p\\tests\\CartTest.php:4",
        ] {
            assert!(once.contains(want), "{want}\n{once}");
        }
        assert!(!once.contains("vendor"), "{once}");
        assert_eq!(
            test_name("P\\T::__pest_evaluable_it_keeps_a__b"),
            "T::it keeps a_b"
        );
    }

    #[test]
    fn skipped_or_missing_tests_are_not_a_pass() {
        for (json, none) in [
            (
                r#"{"tool":"pest","result":"passed","tests":2,"passed":0,"assertions":0,"duration_ms":14,"skipped":2}"#,
                true,
            ),
            (
                r#"{"tool":"pest","result":"failed","tests":0,"passed":0,"assertions":0,"duration_ms":3,"raw":["No tests found."]}"#,
                true,
            ),
            (
                r#"{"tool":"phpunit","result":"passed","tests":3,"passed":2,"assertions":2,"duration_ms":14,"skipped":1}"#,
                false,
            ),
        ] {
            assert_eq!(ran_no_tests(&expand(json).unwrap(), &[]), none, "{json}");
        }
    }

    #[test]
    fn other_output_is_left_alone() {
        assert!(expand("OK (1 test, 1 assertion)").is_none());
        assert!(expand(r#"{"tool":"phpstan","result":"failed","errors":3}"#).is_none());
        assert!(expand(r#"{"tool":"pest","tests":5,"#).is_none());
    }
}
