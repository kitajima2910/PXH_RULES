//! Recovery & Escalation: quyết định deterministic sau mỗi lần verify thất bại.
//! Tier là mức năng lực trừu tượng, độc lập provider; adapter tự ánh xạ sang model cụ thể.

use serde::{Deserialize, Serialize};

use crate::engine::exec::focus_lines;
use crate::engine::verify::Evidence;

pub const TIERS: [&str; 3] = ["economy", "standard", "premium"];
pub const MAX_RETRIES_PER_TIER: u32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FailureKind {
    ToolMissing,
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

/// Chữ ký lỗi ổn định (bỏ số/dòng) để phát hiện lặp lại cùng một lỗi.
pub fn signature(e: &Evidence) -> String {
    let line = e
        .excerpt
        .lines()
        .rev()
        .find(|l| {
            let l = l.to_lowercase();
            l.contains("error")
                || l.contains("failed")
                || l.contains("panicked")
                || l.contains("assert")
        })
        .or_else(|| e.excerpt.lines().last())
        .unwrap_or("");
    let s: String = line.chars().filter(|c| !c.is_ascii_digit()).collect();
    s.trim().chars().take(120).collect()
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
        FailureKind::Rejected => {
            return Action::AskHuman { reason: "check bị chính sách bảo mật từ chối; cần người duyệt lại check".into() }
        }
        _ => {}
    }
    let repeated = prev_signature.is_some_and(|p| !p.is_empty() && p == sig);
    let exhausted = attempts_at_tier >= MAX_RETRIES_PER_TIER;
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
        let a = decide(FailureKind::Failed, "premium", 2, "a", Some("b"), "e");
        assert!(matches!(a, Action::AskHuman { .. }));
    }

    #[test]
    fn signature_ignores_numbers() {
        assert_eq!(
            signature(&ev("error at line 12")),
            signature(&ev("error at line 99"))
        );
    }

    #[test]
    fn classify_kinds() {
        assert_eq!(
            classify_failure(&ev("timeout sau 300s")),
            FailureKind::Timeout
        );
        assert_eq!(
            classify_failure(&ev("cargo chưa có trên PATH")),
            FailureKind::ToolMissing
        );
        assert_eq!(classify_failure(&ev("test failed")), FailureKind::Failed);
    }

    #[test]
    fn complexity_maps_to_tier() {
        assert_eq!(tier_for_complexity(1), "economy");
        assert_eq!(tier_for_complexity(5), "standard");
        assert_eq!(tier_for_complexity(9), "premium");
    }
}
