//! Recovery & Escalation: quyết định deterministic sau mỗi lần verify thất bại.
//! Tier là mức năng lực trừu tượng, độc lập provider; adapter tự ánh xạ sang model cụ thể.

use serde::{Deserialize, Serialize};

use crate::engine::exec::{focus_lines, missing_build_tool};
use crate::engine::verify::{Evidence, LAUNCH_FAILED, NEEDS_CONSENT};

pub const TIERS: [&str; 3] = ["economy", "standard", "premium"];
/// Số lần được thử lại sau lần fail đầu tiên ở mỗi tier.
pub const MAX_RETRIES_PER_TIER: u32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FailureKind {
    ToolMissing,
    /// Lệnh chạy nhưng công cụ bên trong không khởi chạy được.
    LaunchFailed,
    /// Lệnh test sẽ ghi vào file của project: chưa chạy, chờ người dùng cho phép.
    NeedsConsent,
    Rejected,
    Timeout,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Action {
    /// Thử lại cùng tier với context thu hẹp vào lỗi (`focus`).
    Retry { focus: String },
    /// Nâng tier model.
    Escalate { to: String, reason: String },
    /// Cần người quyết định (không retry vô ích).
    AskHuman { reason: String },
}

pub fn tier_index(t: &str) -> usize {
    TIERS.iter().position(|x| *x == t).unwrap_or(0)
}

pub fn next_tier(t: &str) -> Option<&'static str> {
    TIERS.get(tier_index(t) + 1).copied()
}

pub fn tier_for_complexity(c: u8) -> &'static str {
    match c {
        0..=3 => "economy",
        4..=7 => "standard",
        _ => "premium",
    }
}

pub fn classify_failure(e: &Evidence) -> FailureKind {
    if e.excerpt.starts_with(LAUNCH_FAILED) {
        return FailureKind::LaunchFailed;
    }
    if e.excerpt.starts_with(NEEDS_CONSENT) {
        return FailureKind::NeedsConsent;
    }
    // Đã có mã thoát: phần trích là output của test, có thể tình cờ chứa các cụm từ dưới đây.
    if e.exit_code.is_some() && !e.excerpt.starts_with("timeout sau") {
        return FailureKind::Failed;
    }
    let x = e.excerpt.to_lowercase();
    if x.contains("bị từ chối") {
        FailureKind::Rejected
    } else if x.contains("không chạy được")
        || x.contains("chưa có trên path")
        || x.contains("không phát hiện test runner")
    {
        FailureKind::ToolMissing
    } else if x.contains("timeout sau") {
        FailureKind::Timeout
    } else {
        FailureKind::Failed
    }
}

/// Chữ ký lỗi ổn định (bỏ số/dòng) để phát hiện lặp lại cùng một lỗi. So cả phần trích: dòng lỗi cuối
/// thường giống nhau ở mọi lỗi (`error: test failed, to rerun pass...`, `could not compile...`).
///
/// `measured`: lời báo lỗi chứa số đo của chính bài làm ("2,2% ảnh khác nhau", "366.000 tam giác"). Số
/// đổi nghĩa là bài đã đổi, nên phải giữ số; vẫn bị chặn bởi giới hạn số lần thử.
pub fn signature(e: &Evidence, measured: bool) -> String {
    if measured {
        return e.excerpt.clone();
    }
    e.excerpt
        .lines()
        .map(str::trim)
        .filter(|l| {
            !["Compiling ", "Finished ", "Blocking ", "Running "]
                .iter()
                .any(|p| l.starts_with(p))
        })
        .flat_map(str::chars)
        .filter(|c| !c.is_ascii_digit())
        .take(1000)
        .collect()
}

/// `attempts_at_tier`: số lần đã thử ở tier hiện tại (gồm lần vừa fail).
/// `prev_signature`: chữ ký lỗi của lần fail trước (nếu có).
pub fn decide(
    kind: FailureKind,
    tier: &str,
    attempts_at_tier: u32,
    sig: &str,
    prev_signature: Option<&str>,
    excerpt: &str,
) -> Action {
    match kind {
        FailureKind::ToolMissing => {
            return Action::AskHuman { reason: "thiếu công cụ/runner; retry hoặc đổi model không giải quyết được - cài tool hoặc dùng fallback".into() }
        }
        FailureKind::LaunchFailed => {
            let cause = excerpt.lines().next().unwrap_or(LAUNCH_FAILED);
            let cause = cause.trim_end_matches([',', '.']);
            let install = if missing_build_tool(excerpt).is_some() {
                "bộ công cụ biên dịch C/C++: MinGW-w64 đầy đủ nếu Rust dùng toolchain `-gnu` hoặc với Go, Visual Studio Build Tools nếu dùng `-msvc`, `build-essential` trên Linux"
            } else {
                "vd. `npm install`"
            };
            return Action::AskHuman { reason: format!("{cause}. Đây là lỗi môi trường, không phải lỗi code: đừng sửa code hay đổi model. Người dùng chọn: cài phần còn thiếu ({install}), hoặc cho phép thay check bằng lệnh chạy được trên máy này (`pxh engine rm-check <task> <số>`, `pxh engine add-check <task> cmd ...`)") }
        }
        FailureKind::NeedsConsent => {
            return Action::AskHuman {
                reason: excerpt.lines().next().unwrap_or(NEEDS_CONSENT).into(),
            }
        }
        FailureKind::Rejected => {
            return Action::AskHuman { reason: "check bị chính sách bảo mật từ chối; cần người duyệt lại check".into() }
        }
        _ => {}
    }
    let repeated = prev_signature.is_some_and(|p| !p.is_empty() && p == sig);
    let exhausted = attempts_at_tier > MAX_RETRIES_PER_TIER;
    if kind == FailureKind::Timeout {
        // Phần output in dở khi hết giờ không phải là lỗi: nói rõ là hết giờ, không trích nó như lỗi.
        let limit = excerpt.lines().next().unwrap_or("hết giờ");
        let narrow = "thay check bằng lệnh chỉ chạy test liên quan (`pxh engine rm-check <task> <số>`, `pxh engine add-check <task> cmd ...`)";
        return if repeated || exhausted {
            Action::AskHuman {
                reason: format!("lệnh lại hết giờ ({limit}), chưa có kết quả test nào để kết luận; đổi model không giúp được. Người dùng chọn: cho phép {narrow}, hoặc tự chạy cả bộ test bên ngoài"),
            }
        } else {
            Action::Retry {
                focus: format!("HẾT GIỜ ({limit}): lệnh bị dừng giữa chừng, chưa biết test pass hay fail. Kiểm tra xem thay đổi có gây lặp vô hạn hay treo không; nếu không thì bộ test chỉ là quá lâu: hỏi người dùng để được {narrow}"),
            }
        };
    }
    if repeated || exhausted {
        let why = if repeated {
            "lỗi lặp lại giống hệt lần trước"
        } else {
            "hết số lần retry ở tier hiện tại"
        };
        return match next_tier(tier) {
            Some(to) => Action::Escalate {
                to: to.into(),
                reason: why.into(),
            },
            None => Action::AskHuman {
                reason: format!("{why} và đã ở tier cao nhất ({tier})"),
            },
        };
    }
    Action::Retry {
        focus: focus_lines(excerpt, 600),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(msg: &str) -> Evidence {
        Evidence {
            check: "c".into(),
            passed: false,
            exit_code: Some(1),
            duration_ms: 1,
            excerpt: msg.into(),
            at: 0,
            failures: vec![],
            lines: vec![],
            note: None,
        }
    }

    #[test]
    fn tool_missing_asks_human_not_retry() {
        let a = decide(FailureKind::ToolMissing, "economy", 1, "", None, "");
        assert!(matches!(a, Action::AskHuman { .. }));
    }

    #[test]
    fn first_failure_retries_with_focus() {
        let a = decide(FailureKind::Failed, "economy", 1, "x", None, "error: boom");
        assert_eq!(
            a,
            Action::Retry {
                focus: "error: boom".into()
            }
        );
    }

    #[test]
    fn timeout_is_named_and_never_escalates() {
        let out = format!("timeout sau 300s\n{}", "INFO: no files (s).\n".repeat(80));
        let run = |prev| decide(FailureKind::Timeout, "economy", 1, "t", prev, &out);
        assert!(matches!(run(None), Action::Retry { focus }
            if focus.contains("HẾT GIỜ (timeout sau 300s)") && !focus.contains("INFO")));
        assert!(matches!(run(Some("t")), Action::AskHuman { .. }));
    }

    #[test]
    fn repeated_signature_escalates() {
        let a = decide(
            FailureKind::Failed,
            "economy",
            1,
            "error: x",
            Some("error: x"),
            "e",
        );
        assert!(matches!(a, Action::Escalate { ref to, .. } if to == "standard"));
    }

    #[test]
    fn exhausted_at_top_tier_asks_human() {
        let a = decide(FailureKind::Failed, "premium", 3, "a", Some("b"), "e");
        assert!(matches!(a, Action::AskHuman { .. }));
    }

    #[test]
    fn two_retries_are_allowed_per_tier() {
        let at = |n| decide(FailureKind::Failed, "economy", n, "a", Some("b"), "e");
        assert!(matches!(at(1), Action::Retry { .. }));
        assert!(matches!(at(2), Action::Retry { .. }));
        assert!(matches!(at(3), Action::Escalate { .. }));
    }

    #[test]
    fn signature_ignores_numbers() {
        assert_eq!(
            signature(&ev("error at line 12"), false),
            signature(&ev("error at line 99"), false)
        );
        // Số đo thì khác: 0,7% lên 2,2% là có tiến bộ, đo ra y như cũ mới là lặp lại.
        let s = |n: &str| signature(&ev(&format!("chỉ {n}% ảnh khác nhau")), true);
        assert_ne!(s("0.7"), s("2.2"));
        assert_eq!(s("0.7"), s("0.7"));
    }

    #[test]
    fn classify_kinds() {
        assert_eq!(
            classify_failure(&ev("timeout sau 300s")),
            FailureKind::Timeout
        );
        assert_eq!(
            classify_failure(&Evidence {
                exit_code: None,
                ..ev("cargo chưa có trên PATH")
            }),
            FailureKind::ToolMissing
        );
        assert_eq!(classify_failure(&ev("test failed")), FailureKind::Failed);
        // Output của test tình cờ chứa cụm từ của engine.
        assert_eq!(
            classify_failure(&ev("AssertionError: 'truy cập bị từ chối'")),
            FailureKind::Failed
        );
    }

    #[test]
    fn launch_failure_asks_human_with_a_way_out() {
        let e = ev(&format!("{LAUNCH_FAILED}: 'TZ' is not recognized"));
        let kind = classify_failure(&e);
        let Action::AskHuman { reason } = decide(kind, "economy", 1, "", None, &e.excerpt) else {
            panic!("phải hỏi người dùng");
        };
        assert!(reason.contains("'TZ'") && reason.contains("rm-check"));
    }

    #[test]
    fn missing_compiler_asks_to_install_it() {
        let l = "error: linker `link.exe` not found";
        let e = ev(&format!("{LAUNCH_FAILED}: {l}\n   Compiling a\n{l}"));
        let a = decide(classify_failure(&e), "economy", 1, "", None, &e.excerpt);
        assert!(matches!(a, Action::AskHuman { reason }
            if reason.contains("Build Tools") && !reason.contains("npm install")));
    }

    #[test]
    fn cargo_failures_with_the_same_last_line_are_different() {
        let s = |t: &str| {
            signature(&ev(&format!(
                "   Compiling a v0.1.0\ntest {t} ... FAILED\nerror: test failed, to rerun pass `--lib`"
            )), false)
        };
        assert_ne!(s("a"), s("b"));
        assert_eq!(
            s("a"),
            signature(
                &ev("test a ... FAILED\nerror: test failed, to rerun pass `--lib`"),
                false
            )
        );
    }

    #[test]
    fn js_signature_tells_different_failures_apart() {
        let s = |t: &str, v: &str| {
            signature(&ev(&format!(
                "Tests: 1 failed, 1 total\n● {t}\n    expect(received).toBe(expected)\n    Received: {v}"
            )), false)
        };
        assert_eq!(s("a", "x"), s("a", "x"));
        assert_ne!(s("a", "x"), s("b", "x"));
        assert_ne!(s("a", "x"), s("a", "y"));
    }

    #[test]
    fn complexity_maps_to_tier() {
        assert_eq!(tier_for_complexity(1), "economy");
        assert_eq!(tier_for_complexity(5), "standard");
        assert_eq!(tier_for_complexity(9), "premium");
    }
}
