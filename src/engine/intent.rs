//! Phân loại intent có chấm điểm (deterministic, không gọi model).

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct Classification {
    pub intent: &'static str,
    pub level: &'static str,
    pub read_only: bool,
    /// 0.0..=1.0: độ chắc chắn của intent (khoảng cách giữa điểm cao nhất và nhì).
    pub confidence: f32,
    pub domains: Vec<&'static str>,
    /// 0..=10: dùng cho quyết định decomposition và escalation.
    pub complexity: u8,
}

const INTENTS: &[(&str, &[&str])] = &[
    (
        "Debug",
        &[
            "debug",
            "fix",
            "bug",
            "error",
            "lỗi",
            "sửa",
            "crash",
            "console",
            "fail",
            "exception",
            "regression",
        ],
    ),
    (
        "Review",
        &["review", "audit", "kiểm tra", "đánh giá", "check"],
    ),
    (
        "Plan",
        &[
            "plan",
            "kế hoạch",
            "thiết kế",
            "architecture",
            "kiến trúc",
            "roadmap",
        ],
    ),
    (
        "Build",
        &[
            "build",
            "create",
            "implement",
            "add",
            "tạo",
            "xây dựng",
            "viết",
            "nâng cấp",
            "upgrade",
            "refactor",
            "evolve",
            "introduce",
        ],
    ),
    (
        "Analyze",
        &["analyze", "analyse", "phân tích", "inspect", "khảo sát"],
    ),
];

const DOMAINS: &[(&str, &[&str])] = &[
    (
        "ui_ux",
        &[
            "ui/ux",
            "ui",
            "ux",
            "giao diện",
            "front-end",
            "frontend",
            "stitch",
            "css",
            "layout",
        ],
    ),
    ("browser_qa", &["playwright", "browser", "screenshot"]),
    ("backend", &["backend", "api", "server"]),
    ("database", &["database", "sql", "migration", "schema"]),
    (
        "security",
        &["security", "auth", "bảo mật", "secret", "credential"],
    ),
    ("android", &["android", "gradle", "compose"]),
    ("game_3d", &["game", "three.js", "threejs", "3d", "blender"]),
];

fn tokenize(lower: &str) -> Vec<String> {
    lower
        .split(|c: char| !(c.is_alphanumeric() || c == '.'))
        .map(|w| w.trim_matches('.').to_string())
        .filter(|w| !w.is_empty())
        .collect()
}

/// Từ khóa ASCII khớp theo token (hoặc tiền tố khi dài ≥5, vd. "implementing");
/// cụm từ / ký tự không-ASCII khớp theo substring. Tránh "add" khớp "address".
fn hits(lower: &str, tokens: &[String], kw: &str) -> bool {
    let plain = kw.chars().all(|c| c.is_ascii_alphanumeric());
    if !plain {
        return lower.contains(kw);
    }
    tokens
        .iter()
        .any(|t| t == kw || (kw.len() >= 5 && t.starts_with(kw)))
}

fn score_table(
    lower: &str,
    tokens: &[String],
    table: &[(&'static str, &[&str])],
) -> Vec<(&'static str, usize)> {
    table
        .iter()
        .map(|(name, kws)| (*name, kws.iter().filter(|k| hits(lower, tokens, k)).count()))
        .collect()
}

fn complexity(lower: &str, tokens: &[String], domain_count: usize) -> u8 {
    let mut c = 1usize;
    c += tokens.len() / 25; // độ dài
    c += lower.matches(" và ").count()
        + lower.matches(" and ").count()
        + lower.matches(',').count() / 2;
    c += lower
        .lines()
        .filter(|l| {
            let t = l.trim_start();
            t.starts_with("- ")
                || t.starts_with("* ")
                || t.chars().next().is_some_and(|ch| ch.is_ascii_digit())
        })
        .count();
    c += domain_count.saturating_sub(1) * 2;
    c.min(10) as u8
}

pub fn classify(prompt: &str, project_type: &str) -> Classification {
    let lower = prompt.trim().to_lowercase();
    let tokens = tokenize(&lower);

    let scores = score_table(&lower, &tokens, INTENTS);
    // Thứ tự trong INTENTS là thứ tự ưu tiên khi hòa điểm (max_by_key lấy phần tử cuối nên duyệt ngược).
    let best = scores
        .iter()
        .rev()
        .max_by_key(|(_, s)| *s)
        .copied()
        .unwrap_or(("Ask", 0));
    let second = scores
        .iter()
        .filter(|(n, _)| *n != best.0)
        .map(|(_, s)| *s)
        .max()
        .unwrap_or(0);

    let (intent, confidence) = if lower.is_empty() {
        ("Analyze", 0.5)
    } else if best.1 == 0 {
        ("Ask", 0.6)
    } else {
        (
            best.0,
            (0.5 + 0.5 * (best.1 - second) as f32 / best.1 as f32).min(1.0),
        )
    };

    let domains: Vec<&'static str> = score_table(&lower, &tokens, DOMAINS)
        .into_iter()
        .filter(|(_, s)| *s > 0)
        .map(|(n, _)| n)
        .collect();
    let complexity = complexity(&lower, &tokens, domains.len());

    let is_specialized = project_type == "android" || project_type == "game" || !domains.is_empty();
    let level = if is_specialized {
        "specialized"
    } else if intent == "Ask" {
        "quick"
    } else if intent == "Plan" || (intent == "Build" && (lower.len() > 80 || complexity >= 5)) {
        "full"
    } else {
        "standard"
    };

    let read_only = matches!(intent, "Ask" | "Analyze" | "Plan" | "Review");
    Classification {
        intent,
        level,
        read_only,
        confidence,
        domains,
        complexity,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_does_not_match_address() {
        assert_eq!(classify("what is the address field", "tools").intent, "Ask");
    }

    #[test]
    fn debug_vietnamese() {
        let c = classify("sửa lỗi crash khi mở file", "tools");
        assert_eq!(c.intent, "Debug");
        assert!(!c.read_only);
    }

    #[test]
    fn read_only_for_review_and_plan() {
        assert!(classify("review the diff", "tools").read_only);
        assert_eq!(classify("lập kế hoạch", "tools").level, "full");
    }

    #[test]
    fn domain_forces_specialized() {
        let c = classify("build backend auth security", "app");
        assert_eq!(c.level, "specialized");
        assert!(c.domains.contains(&"security"));
        assert!(c.domains.contains(&"backend"));
    }

    #[test]
    fn complexity_grows_with_scope() {
        let small = classify("fix typo", "tools").complexity;
        let big = classify(
            "implement a parser and a cache, then add tests\n- one\n- two\n- three",
            "tools",
        )
        .complexity;
        assert!(big > small);
    }
}
