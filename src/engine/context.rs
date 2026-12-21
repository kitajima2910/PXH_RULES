//! Context Compiler: chọn đúng rules, skills và source files cho TARGET.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use serde::Serialize;

use crate::assets::{CORE_RULES, PXH_HMC_MD};
use crate::engine::intent::Classification;
use crate::services::skills::DiscoveredSkill;

pub const DEFAULT_TOKEN_BUDGET: usize = 6000;
const MAX_FILES_SCANNED: usize = 4000;
const MAX_FILE_BYTES: u64 = 200 * 1024;
const MAX_SELECTED_FILES: usize = 8;

const SKIP_DIRS: &[&str] = &[
    "target",
    "node_modules",
    "dist",
    "build",
    "vendor",
    "out",
    "__pycache__",
];
const TEXT_EXT: &[&str] = &[
    "rs", "toml", "json", "md", "js", "jsx", "ts", "tsx", "py", "go", "java", "kt", "kts", "xml",
    "html", "css", "scss", "yml", "yaml", "sh", "ps1", "gradle", "c", "h", "cpp", "cs", "rb",
    "php", "sql", "txt",
];
const STOPWORDS: &[&str] = &[
    "the", "and", "for", "with", "that", "this", "from", "into", "các", "của", "và", "cho", "một",
    "những", "trong", "khi", "được", "không", "file", "code", "project", "task", "all", "use",
    // từ chỉ hành động/chung chung: không giúp định vị file
    "build", "tạo", "sửa", "thêm", "viết", "src", "test", "tests", "need", "should", "lỗi",
];

/// Động từ/từ chung chung: bỏ qua trong văn xuôi, nhưng vẫn là tín hiệu mạnh khi xuất hiện
/// như một định danh trong code (vd. `fn add`, `add(`, `add_item`).
const SOFT_TERMS: &[&str] = &[
    "add",
    "fix",
    "implement",
    "create",
    "build",
    "make",
    "update",
    "bug",
];

#[derive(Debug, Clone, Serialize)]
pub struct ContextItem {
    pub kind: &'static str, // rule | skill | source
    pub name: String,
    pub est_tokens: usize,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CompiledContext {
    pub budget_tokens: usize,
    pub selected_tokens: usize,
    /// Token của toàn bộ corpus ứng viên (rules + skills + source đã quét) nếu nạp hết.
    pub full_corpus_tokens: usize,
    /// 1 - selected/full (0..1): phần context được loại bỏ.
    pub reduction: f32,
    pub terms: Vec<String>,
    /// Từ mềm chỉ được tính khi xuất hiện như định danh trong code.
    pub soft_terms: Vec<String>,
    pub items: Vec<ContextItem>,
    pub dropped_for_budget: Vec<String>,
}

pub fn est_tokens(bytes: usize) -> usize {
    bytes.div_ceil(4)
}

/// Từ mềm có trong prompt (xem `SOFT_TERMS`).
pub fn extract_soft_terms(prompt: &str) -> Vec<String> {
    let lower = prompt.to_lowercase();
    let words: BTreeSet<&str> = lower
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .collect();
    SOFT_TERMS
        .iter()
        .filter(|t| words.contains(*t))
        .map(|t| t.to_string())
        .collect()
}

/// `t` xuất hiện như định danh trong code (không tính văn xuôi).
fn is_identifier_use(lc_content: &str, t: &str) -> bool {
    [
        format!("{t}("),
        format!("fn {t}"),
        format!("def {t}"),
        format!("function {t}"),
        format!("{t}_"),
        format!("_{t}"),
    ]
    .iter()
    .any(|p| lc_content.contains(p.as_str()))
}

pub fn extract_terms(prompt: &str) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for w in prompt
        .to_lowercase()
        .split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '-'))
    {
        let w = w.trim_matches(|c| c == '-' || c == '_');
        if w.chars().count() >= 3
            && !STOPWORDS.contains(&w)
            && !SOFT_TERMS.contains(&w)
            && seen.insert(w.to_string())
        {
            out.push(w.to_string());
        }
    }
    out
}

fn rules_for(intent: &str, project_type: &str, domains: &[&str]) -> Vec<(&'static str, String)> {
    let mut v = vec![("core/rules/core.md", "luôn nạp".to_string())];
    let has = |d: &str| domains.contains(&d);
    if has("security") || (project_type == "app" && has("backend")) {
        v.push(("core/rules/security.md", "domain security/backend".into()));
    }
    if has("ui_ux") || has("browser_qa") {
        v.push(("core/rules/ui-ux.md", "domain UI/UX".into()));
    }
    if matches!(intent, "Build" | "Debug") {
        v.push((
            "core/rules/testing.md",
            format!("intent {intent} cần test strategy"),
        ));
    }
    if intent == "Review" {
        v.push(("core/rules/review.md", "intent Review".into()));
    }
    if project_type == "android" || has("android") {
        v.push(("core/rules/android.md", "domain android".into()));
    }
    if project_type == "game" || has("game_3d") {
        v.push(("core/rules/game.md", "domain game".into()));
    }
    v
}

struct Candidate {
    rel: String,
    bytes: usize,
    score: usize,
    matched: Vec<String>,
}

fn walk(dir: &Path, root: &Path, out: &mut Vec<(String, std::path::PathBuf, u64)>) {
    if out.len() >= MAX_FILES_SCANNED {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let path = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_dir() {
            if name.starts_with('.') || SKIP_DIRS.contains(&name.as_str()) {
                continue;
            }
            walk(&path, root, out);
        } else if ft.is_file() {
            let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
            if !TEXT_EXT.contains(&ext) || name == "Cargo.lock" || name == "package-lock.json" {
                continue;
            }
            let len = e.metadata().map(|m| m.len()).unwrap_or(0);
            if len == 0 || len > MAX_FILE_BYTES {
                continue;
            }
            if let Ok(rel) = path.strip_prefix(root) {
                out.push((rel.to_string_lossy().replace('\\', "/"), path.clone(), len));
            }
        }
    }
}

/// `name` (đã lowercase) xuất hiện nguyên văn trong prompt như một tên file/đường dẫn, không phải
/// phần cuối của tên khác (vd. `durations.py` không khớp trong `test_durations.py`).
fn mentions_file(prompt_lc: &str, name: &str) -> bool {
    if name.is_empty() {
        return false;
    }
    let is_name_char = |c: char| c.is_alphanumeric() || matches!(c, '_' | '-' | '.');
    prompt_lc.match_indices(name).any(|(i, m)| {
        let before = prompt_lc[..i].chars().next_back();
        let after = prompt_lc[i + m.len()..].chars().next();
        !before.is_some_and(is_name_char) && !after.is_some_and(|c| c.is_alphanumeric() || c == '_')
    })
}

fn score_sources(
    project_root: &Path,
    terms: &[String],
    soft: &[String],
    prompt: &str,
) -> (Vec<Candidate>, usize) {
    let prompt_lc = prompt.to_lowercase();
    let mut files = Vec::new();
    walk(project_root, project_root, &mut files);
    let mut total_bytes = 0usize;
    let mut cands = Vec::new();
    for (rel, path, len) in files {
        total_bytes += len as usize;
        let Ok(content) = fs::read_to_string(&path) else {
            continue;
        };
        let lc_content = content.to_lowercase();
        let lc_rel = rel.to_lowercase();
        let mut score = 0usize;
        let mut matched = Vec::new();
        for t in terms {
            let mut s = 0;
            if lc_rel.contains(t.as_str()) {
                s += 3;
            }
            let n = lc_content.matches(t.as_str()).count();
            if n > 0 {
                s += 1 + (n.min(10) / 5);
            }
            if s > 0 {
                score += s;
                matched.push(t.clone());
            }
        }
        for t in soft {
            if is_identifier_use(&lc_content, t) {
                score += 3;
                matched.push(t.clone());
            }
        }
        // File được gọi đích danh trong prompt (tên file hoặc đường dẫn) luôn được chọn.
        let base = lc_rel.rsplit('/').next().unwrap_or(&lc_rel);
        let named = mentions_file(&prompt_lc, &lc_rel) || mentions_file(&prompt_lc, base);
        if named {
            score += 10;
            matched.push("tên file trong prompt".to_string());
        }
        // Yêu cầu khớp ≥2 term khi prompt có nhiều term để giảm nhiễu.
        let need = if terms.len() >= 4 { 2 } else { 1 };
        if score > 0 && (named || matched.len() >= need) {
            cands.push(Candidate {
                rel,
                bytes: len as usize,
                score,
                matched,
            });
        }
    }
    cands.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then(a.bytes.cmp(&b.bytes))
            .then(a.rel.cmp(&b.rel))
    });
    (cands, total_bytes)
}

pub fn compile(
    prompt: &str,
    project_root: &Path,
    project_type: &str,
    class: &Classification,
    skills: &[DiscoveredSkill],
    budget_tokens: usize,
) -> CompiledContext {
    let terms = extract_terms(prompt);
    let soft = extract_soft_terms(prompt);
    let mut items = Vec::new();
    let mut dropped = Vec::new();
    let mut used = 0usize;

    // PXH_HMC.md luôn là baseline (single source of truth).
    let hmc_tokens = est_tokens(PXH_HMC_MD.len());
    items.push(ContextItem {
        kind: "rule",
        name: "PXH_HMC.md".into(),
        est_tokens: hmc_tokens,
        reason: "nguồn quy tắc trung tâm".into(),
    });
    used += hmc_tokens;

    let mut full = hmc_tokens;
    for (_, content) in CORE_RULES {
        full += est_tokens(content.len());
    }

    for (name, reason) in rules_for(class.intent, project_type, &class.domains) {
        if let Some((_, content)) = CORE_RULES.iter().find(|(n, _)| *n == name) {
            let t = est_tokens(content.len());
            if used + t <= budget_tokens {
                used += t;
                items.push(ContextItem {
                    kind: "rule",
                    name: name.into(),
                    est_tokens: t,
                    reason,
                });
            } else {
                dropped.push(name.to_string());
            }
        }
    }

    // Skills: chỉ chọn khi mô tả/tên khớp term hoặc domain; tối đa 3.
    let mut skill_scores: Vec<(usize, &DiscoveredSkill)> = skills
        .iter()
        .filter(|s| s.trusted)
        .map(|s| {
            let hay = format!("{} {} {}", s.id, s.name, s.description).to_lowercase();
            let mut sc = terms.iter().filter(|t| hay.contains(t.as_str())).count();
            for d in &class.domains {
                if hay.contains(&d.replace('_', "")) || hay.contains(&d.replace('_', " ")) {
                    sc += 1;
                }
            }
            (sc, s)
        })
        .collect();
    for (_, s) in &skill_scores {
        full += est_tokens(s.description.len() + s.name.len() + 400);
    }
    skill_scores.retain(|(sc, _)| *sc > 0);
    skill_scores.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.id.cmp(&b.1.id)));
    for (sc, s) in skill_scores.into_iter().take(3) {
        let t = est_tokens(s.description.len() + s.name.len() + 400);
        if used + t <= budget_tokens {
            used += t;
            items.push(ContextItem {
                kind: "skill",
                name: s.id.clone(),
                est_tokens: t,
                reason: format!("khớp {sc} tín hiệu"),
            });
        } else {
            dropped.push(format!("skill:{}", s.id));
        }
    }

    // Source files.
    let (cands, corpus_bytes) = score_sources(project_root, &terms, &soft, prompt);
    full += est_tokens(corpus_bytes);
    let mut picked = 0;
    for c in cands {
        if picked >= MAX_SELECTED_FILES {
            dropped.push(c.rel);
            continue;
        }
        let t = est_tokens(c.bytes);
        if used + t <= budget_tokens {
            used += t;
            picked += 1;
            items.push(ContextItem {
                kind: "source",
                name: c.rel,
                est_tokens: t,
                reason: format!("khớp: {}", c.matched.join(", ")),
            });
        } else {
            dropped.push(c.rel);
        }
    }

    let reduction = if full == 0 {
        0.0
    } else {
        1.0 - (used as f32 / full as f32).min(1.0)
    };
    CompiledContext {
        budget_tokens,
        selected_tokens: used,
        full_corpus_tokens: full,
        reduction,
        terms,
        soft_terms: soft,
        items,
        dropped_for_budget: dropped,
    }
}

pub fn render(ctx: &CompiledContext) -> String {
    let mut l = vec![format!(
        "Context Compiler: {} item(s), ~{} / {} token budget (full corpus ~{} token, giảm {:.0}%)",
        ctx.items.len(),
        ctx.selected_tokens,
        ctx.budget_tokens,
        ctx.full_corpus_tokens,
        ctx.reduction * 100.0
    )];
    l.push(format!(
        "Terms: {}",
        if ctx.terms.is_empty() {
            "none".into()
        } else {
            ctx.terms.join(", ")
        }
    ));
    if !ctx.soft_terms.is_empty() {
        l.push(format!(
            "Soft terms (chỉ tính khi là định danh trong code): {}",
            ctx.soft_terms.join(", ")
        ));
    }
    for i in &ctx.items {
        l.push(format!(
            "  [{:<6}] {} (~{} tok) - {}",
            i.kind, i.name, i.est_tokens, i.reason
        ));
    }
    if !ctx.dropped_for_budget.is_empty() {
        l.push(format!(
            "Bỏ qua do budget/giới hạn: {}",
            ctx.dropped_for_budget.join(", ")
        ));
    }
    l.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terms_dedupe_and_filter() {
        let t = extract_terms("Fix the parser parser và cache src");
        assert_eq!(t, vec!["parser", "cache"]);
    }

    #[test]
    fn soft_terms_kept_separately() {
        assert_eq!(extract_soft_terms("sửa hàm add và fix"), vec!["add", "fix"]);
        assert!(extract_terms("sửa hàm add").iter().all(|t| t != "add"));
    }

    #[test]
    fn soft_term_only_counts_as_identifier() {
        assert!(is_identifier_use("pub fn add(a: i32)", "add"));
        assert!(is_identifier_use("let x = add_item(1);", "add"));
        assert!(!is_identifier_use("we should add more docs here", "add"));
    }

    #[test]
    fn identifier_file_outranks_prose_for_soft_term() {
        let root = std::env::temp_dir().join(format!("pxh-soft-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join("math.rs"),
            "pub fn add(a: i32, b: i32) -> i32 { a - b }\n",
        )
        .unwrap();
        fs::write(
            root.join("notes.md"),
            "we should add more docs and add examples later\n",
        )
        .unwrap();
        let (c, _) = score_sources(&root, &[], &["add".to_string()], "");
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].rel, "math.rs");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn mentions_file_respects_boundaries() {
        let p = "thêm hàm vào durations.py và sửa test_durations.py";
        assert!(mentions_file(p, "durations.py"));
        assert!(!mentions_file("sửa test_durations.py", "durations.py"));
        assert!(mentions_file("xem src/pricing.rs đi", "src/pricing.rs"));
        assert!(mentions_file("xem src/pricing.rs đi", "pricing.rs"));
        assert!(!mentions_file("xem pricing.rsx", "pricing.rs"));
        assert!(!mentions_file("", "a.rs"));
    }

    #[test]
    fn file_named_in_prompt_is_selected_even_with_one_term() {
        let root = std::env::temp_dir().join(format!("pxh-named-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join("durations.py"),
            "def format_seconds(t):\n    return t\n",
        )
        .unwrap();
        fs::write(root.join("other.py"), "print('x')\n").unwrap();
        // Prompt dài (≥4 term) mà file chỉ khớp 1 term qua tên: trước đây bị loại.
        let prompt = "thêm hàm parse_duration trong durations.py đổi chuỗi ra giây";
        let terms = extract_terms(prompt);
        assert!(terms.len() >= 4);
        let (c, _) = score_sources(&root, &terms, &[], prompt);
        assert!(
            c.iter().any(|x| x.rel == "durations.py"),
            "{:?}",
            c.iter().map(|x| &x.rel).collect::<Vec<_>>()
        );
        assert!(!c.iter().any(|x| x.rel == "other.py"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn est_tokens_rounds_up() {
        assert_eq!(est_tokens(1), 1);
        assert_eq!(est_tokens(8), 2);
    }

    #[test]
    fn rules_follow_intent() {
        let r = rules_for("Review", "tools", &[]);
        assert!(r.iter().any(|(n, _)| n.ends_with("review.md")));
        assert!(!r.iter().any(|(n, _)| n.ends_with("testing.md")));
    }
}
