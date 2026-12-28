//! Context Compiler: chọn đúng rules, skills và source files cho TARGET.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use serde::Serialize;

use crate::assets::{CORE_RULES, PXH_HMC_MD, SHARED_SPECIALIST_SKILLS, WORKFLOWS};
use crate::engine::intent::Classification;
use crate::engine::repo::Ignored;
use crate::engine::symbols::{self, Symbols};
use crate::engine::words::count_terms;
use crate::services::skill_pick;
use crate::services::skills::DiscoveredSkill;
use crate::services::web_design;

pub const DEFAULT_TOKEN_BUDGET: usize = 6000;
const MAX_FILES_SCANNED: usize = 4000;
const MAX_FILE_BYTES: u64 = 200 * 1024;
const MAX_SELECTED_FILES: usize = 8;
/// Số file mã nguồn quá lớn được nêu tên.
const MAX_LARGE_LISTED: usize = 3;
/// File dữ liệu/tài liệu lớn không đáng nhắc, trừ khi prompt nêu tên.
const DATA_EXT: &[&str] = &[
    "json", "md", "txt", "xml", "html", "css", "scss", "yml", "yaml", "toml", "sql",
];

pub(crate) const SKIP_DIRS: &[&str] = &[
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
    "php", "sql", "txt", "mjs", "cjs", "mts", "cts", "vue", "svelte", "astro", "less", "scala",
    "groovy", "swift", "m", "mm", "cc", "cxx", "hpp", "hh", "dart", "lua", "ex", "exs", "erl",
    "hs", "clj", "fs", "vb", "r", "jl", "pl", "pm", "zig", "gd", "bat", "tf",
    // grammar, định nghĩa giao thức, shader: thường là nguồn sinh ra code nên phải sửa ở đây
    "g4", "pest", "lalrpop", "peg", "pegjs", "y", "yy", "l", "ll", "jj", "ebnf", "proto", "thrift",
    "graphql", "gql", "prisma", "glsl", "wgsl", "hlsl", "vert", "frag",
];
const STOPWORDS: &[&str] = &[
    "the", "and", "for", "with", "that", "this", "from", "into", "các", "của", "và", "cho", "một",
    "những", "trong", "khi", "được", "không", "file", "code", "project", "task", "all", "use",
    // từ chỉ hành động/chung chung: không giúp định vị file
    "build", "tạo", "sửa", "thêm", "viết", "src", "test", "tests", "need", "should", "lỗi",
    // từ nối/hư từ tiếng Việt và tiếng Anh chung chung: gây nhiễu xếp hạng
    "tại", "sao", "xem", "sau", "nhận", "hàm", "vẫn", "đúng", "đang", "này", "đó", "thì", "nào",
    "có", "sẽ", "đã", "rồi", "nếu", "hoặc", "mà", "để", "từ", "với", "về", "ra", "vào", "lên",
    "như", "cũng", "chỉ", "còn", "giúp", "hãy", "làm", "cần", "phải", "muốn", "thế", "nhưng",
    "vậy", "đây", "mọi", "bằng", "khác", "gì", "how", "why", "what", "please", "does", "not",
    "are", "was", "can", "you", "but", "have", "has", "when", "then",
];

/// File lớn hơn mức này (hoặc không vừa ngân sách còn lại) chỉ được trích đoạn quanh chỗ khớp.
const MAX_FULL_FILE_TOKENS: usize = 1200;
/// File xếp đầu là nơi nhiều khả năng phải sửa nhất: đoạn trích có thể bỏ đúng dòng có lỗi nên đưa cả
/// file khi còn vừa phải.
const MAX_TOP_FULL_TOKENS: usize = 2000;
const MAX_EXCERPT_TOKENS: usize = 1000;
const MAX_TOP_EXCERPT_TOKENS: usize = 3000;
const EXCERPT_BEFORE: usize = 3;
const EXCERPT_AFTER: usize = 15;
const MAX_BLOCK_LINES: usize = 80;
const OUTLINE_LINES: usize = 60;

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
    /// Khi chỉ trích đoạn: các khoảng dòng `[từ, đến]` (1-based, gồm cả hai đầu). Rỗng = cả file.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ranges: Vec<[usize; 2]>,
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
    /// Project có mã nguồn nhưng không file nào khớp prompt.
    pub no_source_match: bool,
    /// File mã nguồn không được quét vì lớn hơn `MAX_FILE_BYTES`.
    pub large_files: Vec<String>,
}

impl ContextItem {
    /// `path` hoặc `path:từ-đến,từ-đến` khi chỉ trích đoạn.
    pub fn location(&self) -> String {
        if self.ranges.is_empty() {
            return self.name.clone();
        }
        let lines: Vec<String> = self
            .ranges
            .iter()
            .map(|r| format!("{}-{}", r[0], r[1]))
            .collect();
        format!("{}:{}", self.name, lines.join(","))
    }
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
    out.extend(
        joined_names(prompt)
            .into_iter()
            .filter(|n| seen.insert(n.clone())),
    );
    out
}

/// Tên gồm chữ và số được viết rời: "ISO 8601", "SHA-256" -> `iso8601`, `sha256` như trong code.
fn joined_names(prompt: &str) -> Vec<String> {
    let words: Vec<&str> = prompt.split_whitespace().collect();
    let edge = |c: char| !c.is_alphanumeric();
    let is_name = |s: &str| s.len() >= 2 && s.chars().all(|c| c.is_ascii_alphabetic());
    // Số đứng riêng ("32", "8601,", "32-bit"), không phải "3.14" hay "2nd".
    let number = |s: &str| -> Option<String> {
        let n: String = s.chars().take_while(char::is_ascii_digit).collect();
        let mut rest = s[n.len()..].chars();
        let glued = match rest.next() {
            Some('.') => rest.next().is_some_and(char::is_alphanumeric),
            c => c.is_some_and(char::is_alphanumeric),
        };
        (!n.is_empty() && !glued).then_some(n)
    };
    let mut out = Vec::new();
    for (i, w) in words.iter().enumerate() {
        let w = w.trim_start_matches(edge);
        if let Some((name, n)) = w.split_once('-') {
            if let Some(n) = number(n).filter(|_| is_name(name)) {
                out.push(format!("{name}{n}").to_lowercase());
            }
        } else if let Some(n) = words.get(i + 1).and_then(|s| number(s)) {
            // Một chữ số chỉ ghép với từ viết tắt ("MD 5"), không ghép "bước 2".
            if is_name(w) && (n.len() >= 2 || w.chars().all(|c| c.is_ascii_uppercase())) {
                out.push(format!("{w}{n}").to_lowercase());
            }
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
    path: std::path::PathBuf,
    bytes: usize,
    score: usize,
    matched: Vec<String>,
    /// Tên file, hoặc hàm/lớp mà file định nghĩa, được nêu đích danh trong prompt.
    direct: bool,
}

type SourceFile = (String, std::path::PathBuf, u64);

#[derive(Default)]
struct Listing {
    files: Vec<SourceFile>,
    large: Vec<String>,
}

/// Prompt ghi đường dẫn `path` tính từ gốc project (`lib/` không khớp trong `src/lib/`).
fn names_path(prompt_lc: &str, path: &str) -> bool {
    let p = prompt_lc.replace('\\', "/").replace("./", "");
    let path = path.to_lowercase();
    let part = |c: char| c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | '/');
    p.match_indices(&path).any(|(i, m)| {
        let after = p[i + m.len()..].chars().next();
        !p[..i].chars().next_back().is_some_and(part)
            && (path.ends_with('/') || !after.is_some_and(|c| c.is_alphanumeric() || c == '_'))
    })
}

/// Các file nguồn của project. File bị Git bỏ qua thường là kết quả build (`es/`, `lib/`): sửa vào đó
/// sẽ mất ở lần build sau, nên chỉ lấy khi prompt nêu đích danh đường dẫn.
fn list_files(root: &Path, prompt_lc: &str) -> Listing {
    let ignored = Ignored::load(root);
    let mut out = Listing::default();
    walk(root, root, prompt_lc, &ignored, &mut out);
    let base = |rel: &str| rel.rsplit('/').next().unwrap_or(rel).to_string();
    let visible: BTreeSet<String> = out
        .files
        .iter()
        .filter(|f| !ignored.contains(&f.0))
        .map(|f| base(&f.0))
        .collect();
    // "index.js" là file nguồn cùng tên, không phải bản build ở gốc project.
    out.files
        .retain(|f| f.0.contains('/') || !ignored.contains(&f.0) || !visible.contains(&f.0));
    out
}

fn walk(dir: &Path, root: &Path, prompt_lc: &str, ignored: &Ignored, out: &mut Listing) {
    if out.files.len() >= MAX_FILES_SCANNED {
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
        let Ok(rel) = path.strip_prefix(root) else {
            continue;
        };
        let rel = rel.to_string_lossy().replace('\\', "/");
        if ft.is_dir() {
            if name.starts_with('.') || SKIP_DIRS.contains(&name.as_str()) {
                continue;
            }
            if ignored.contains(&rel) && !names_path(prompt_lc, &format!("{rel}/")) {
                continue;
            }
            walk(&path, root, prompt_lc, ignored, out);
        } else if ft.is_file() {
            let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
            if !TEXT_EXT.contains(&ext) || name == "Cargo.lock" || name == "package-lock.json" {
                continue;
            }
            if ignored.contains(&rel) && !names_path(prompt_lc, &rel) {
                continue;
            }
            let len = e.metadata().map(|m| m.len()).unwrap_or(0);
            if len > MAX_FILE_BYTES {
                let data = DATA_EXT.contains(&ext) || name.contains(".min.");
                if !data || mentions_file(prompt_lc, &name.to_lowercase()) {
                    out.large.push(rel);
                }
            } else if len > 0 {
                out.files.push((rel, path, len));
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

fn squash(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Nội dung file là bản sao của prompt (bằng nhau, hoặc chứa nguyên prompt và không dài hơn nhiều).
fn is_prompt_copy(content: &str, prompt: &str) -> bool {
    let p = squash(prompt);
    if p.chars().count() < 20 {
        return false;
    }
    let c = squash(content);
    c == p || (c.contains(&p) && c.len() <= p.len() * 2)
}

fn is_doc(lc_rel: &str) -> bool {
    lc_rel.ends_with(".md") || lc_rel.ends_with(".txt")
}

fn identifier_like(t: &str) -> bool {
    t.contains('_') || t.chars().any(|c| c.is_ascii_digit()) && t.chars().any(|c| c.is_alphabetic())
}

/// Chọn các khoảng dòng (tối đa `max_tokens`) theo ranh giới hàm: định nghĩa được nêu đích danh
/// trước, rồi các hàm chứa nhiều từ khóa nhất. Trả về (khoảng dòng 1-based, số byte đã chọn).
/// Không có chỗ khớp: lấy phần đầu làm outline.
fn excerpt_ranges(
    content: &str,
    anchors: &[String],
    symbols: &Symbols,
    max_tokens: usize,
) -> (Vec<[usize; 2]>, usize) {
    let lines: Vec<&str> = content.lines().collect();
    if lines.is_empty() {
        return (vec![], 0);
    }
    let max_bytes = max_tokens * 4;
    let line_cost = |i: usize| lines[i].len() + 1;
    let direct = symbols.direct_definitions(&lines);
    let types = symbols.named_types(&lines);
    let in_type = |i: usize| types.iter().any(|(a, b)| *a <= i && i <= *b);

    let strong_lc: BTreeSet<String> = symbols.strong.iter().map(|n| n.to_lowercase()).collect();
    let mut scored: Vec<(usize, usize)> = lines
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let mut s = count_terms(l, anchors)
                .iter()
                .zip(anchors)
                .filter(|(n, _)| **n > 0)
                .map(|(_, a)| {
                    if identifier_like(a) || strong_lc.contains(a) {
                        3
                    } else {
                        1
                    }
                })
                .sum::<usize>();
            if let Some(d) = symbols::definition_at(&lines, i) {
                if symbols.words.contains(d.name) {
                    s += 3;
                }
            }
            if in_type(i) && (s > 0 || types.iter().any(|(a, _)| *a == i)) {
                s += 3;
            }
            (s, i)
        })
        .filter(|(s, _)| *s > 0)
        .collect();
    if scored.is_empty() && direct.is_empty() {
        let mut bytes = 0;
        let mut end = 0;
        while end < lines.len().min(OUTLINE_LINES) && bytes + line_cost(end) <= max_bytes {
            bytes += line_cost(end);
            end += 1;
        }
        return if end == 0 {
            (vec![], 0)
        } else {
            (vec![[1, end]], bytes)
        };
    }
    // Điểm cao trước; hòa thì dòng đứng trước.
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));

    let mut picked = vec![false; lines.len()];
    let mut bytes = 0usize;
    let targets = direct.into_iter().chain(scored.into_iter().map(|(_, i)| i));
    for i in targets {
        if picked[i] {
            continue;
        }
        let (a, b) = window(&lines, i);
        // Lấy từ đầu cửa sổ; nếu không đủ chỗ để tới dòng khớp thì bắt đầu ngay tại dòng khớp.
        let need: usize = (a..=i).filter(|k| !picked[*k]).map(line_cost).sum();
        let from = if bytes + need <= max_bytes { a } else { i };
        for (k, p) in picked.iter_mut().enumerate().take(b + 1).skip(from) {
            if *p {
                continue;
            }
            if bytes + line_cost(k) > max_bytes {
                break;
            }
            bytes += line_cost(k);
            *p = true;
        }
    }
    // Nối các đoạn chỉ cách nhau bởi dòng trống để danh sách khoảng dòng không bị vụn.
    let mut last: Option<usize> = None;
    for i in 0..lines.len() {
        if !picked[i] {
            continue;
        }
        if let Some(p) = last {
            let gap = p + 1..i;
            let cost: usize = gap.clone().map(line_cost).sum();
            if gap.clone().all(|k| lines[k].trim().is_empty()) && bytes + cost <= max_bytes {
                bytes += cost;
                picked[gap].fill(true);
            }
        }
        last = Some(i);
    }
    let mut ranges: Vec<[usize; 2]> = Vec::new();
    for (i, _) in picked.iter().enumerate().filter(|(_, p)| **p) {
        match ranges.last_mut() {
            Some(last) if last[1] == i => last[1] = i + 1,
            _ => ranges.push([i + 1, i + 1]),
        }
    }
    (ranges, bytes)
}

/// Khoảng dòng nên đọc quanh dòng `i`: cả hàm chứa nó; hàm quá dài, hoặc dòng nằm ngoài hàm/ở thân
/// lớp, thì chỉ lấy vùng lân cận.
fn window(lines: &[&str], i: usize) -> (usize, usize) {
    let near = |lo: usize, hi: usize| {
        (
            i.saturating_sub(EXCERPT_BEFORE).max(lo),
            (i + EXCERPT_AFTER).min(hi),
        )
    };
    match symbols::enclosing(lines, i) {
        Some(d) => {
            let end = symbols::block_end(lines, d);
            let is_type = symbols::definition_at(lines, d).is_some_and(|x| x.is_type);
            if !is_type && end - d < MAX_BLOCK_LINES {
                (d, end)
            } else {
                near(d, end)
            }
        }
        None => near(0, lines.len() - 1),
    }
}

/// File test: chỉ là nơi mô tả lỗi, không phải nơi cần sửa (trừ khi prompt nói về test).
pub(crate) fn is_test_path(lc_rel: &str) -> bool {
    let base = lc_rel.rsplit('/').next().unwrap_or(lc_rel);
    let stem = base.split('.').next().unwrap_or(base);
    lc_rel.split('/').any(|d| {
        matches!(
            d,
            "test" | "tests" | "androidtest" | "__tests__" | "spec" | "specs"
        )
    }) || stem.starts_with("test_")
        || stem.ends_with("_test")
        // PHPUnit, Pest: `CartTest.php`.
        || base.ends_with("test.php") && !base.ends_with("latest.php")
        || base.contains(".test.")
        || base.contains(".spec.")
}

struct Scan {
    rel: String,
    path: std::path::PathBuf,
    bytes: usize,
    in_path: Vec<usize>,
    in_text: Vec<usize>,
    soft: Vec<String>,
    defined: BTreeSet<String>,
    mentions: Vec<String>,
    similar: Vec<String>,
}

struct Sources {
    cands: Vec<Candidate>,
    total_bytes: usize,
    /// Term có trong hơn nửa số file: không giúp định vị.
    common: BTreeSet<String>,
    symbols: Symbols,
    large: Vec<String>,
}

/// Tên có định nghĩa ở quá nhiều file (`get`, `run`...) không giúp định vị.
const MAX_DEFINING_FILES: usize = 4;

/// Từ thường được nêu như tên hàm chỉ thành định danh khi project có định nghĩa hàm đó.
fn confirm_functions(symbols: &mut Symbols, files: &[SourceFile]) {
    if symbols.likely.is_empty() {
        return;
    }
    let mut defining: std::collections::BTreeMap<String, usize> = Default::default();
    for (rel, path, _) in files {
        let lc_rel = rel.to_lowercase();
        if is_doc(&lc_rel) || is_test_path(&lc_rel) {
            continue;
        }
        for name in symbols.likely_in(&fs::read_to_string(path).unwrap_or_default()) {
            *defining.entry(name).or_default() += 1;
        }
    }
    for (name, n) in defining {
        if n <= MAX_DEFINING_FILES {
            symbols.confirm(&name);
        }
    }
}

const IMPORTING_FILES: usize = 2;

fn rank(cands: &mut [Candidate]) {
    cands.sort_by(|a, b| {
        b.direct
            .cmp(&a.direct)
            .then(b.score.cmp(&a.score))
            .then(a.bytes.cmp(&b.bytes))
            .then(a.rel.cmp(&b.rel))
    });
}

/// `source` (JS/TS) import file `rel` bằng đường dẫn tương đối: `from './Route.js'`, `require('../a')`.
fn imports(source: &str, rel: &str) -> bool {
    let base = rel.rsplit('/').next().unwrap_or(rel);
    let stem = base.rsplit_once('.').map_or(base, |(s, _)| s);
    source
        .lines()
        .filter(|l| l.contains("from ") || l.contains("require(") || l.contains("import "))
        .filter_map(|l| {
            let start = l.find(['\'', '"'])? + 1;
            let end = start + l[start..].find(['\'', '"'])?;
            l[start..end].starts_with('.').then(|| &l[start..end])
        })
        .any(|p| {
            let last = p.rsplit('/').next().unwrap_or(p);
            last == base || last == stem || last.strip_suffix(".js") == Some(stem)
        })
}

/// Prompt nêu tên hàm/lớp chưa có ở đâu trong mã nguồn (tính năng mới): tìm các định nghĩa có tên gần
/// giống để làm mẫu.
fn find_similar(symbols: &mut Symbols, scans: &mut [Scan]) {
    if symbols.strong.is_empty() {
        return;
    }
    let mut missing = symbols.strong.clone();
    let mut code = Vec::new();
    for s in scans.iter() {
        let lc_rel = s.rel.to_lowercase();
        let ext = lc_rel.rsplit('.').next().unwrap_or("");
        if is_test_path(&lc_rel) || DATA_EXT.contains(&ext) || is_doc(&lc_rel) {
            continue;
        }
        let content = fs::read_to_string(&s.path).unwrap_or_default();
        missing.retain(|n| !symbols::mentions(&content, n));
        if missing.is_empty() {
            return;
        }
        code.push(content);
    }
    for new in &missing {
        symbols
            .similar
            .extend(symbols::nearest_names(new, &code, MAX_DEFINING_FILES));
    }
    symbols.similar = &symbols.similar - &symbols.strong;
    if symbols.similar.is_empty() {
        return;
    }
    let near = Symbols {
        strong: symbols.similar.clone(),
        ..Default::default()
    };
    for s in scans.iter_mut() {
        let lc_rel = s.rel.to_lowercase();
        if !is_test_path(&lc_rel) && !is_doc(&lc_rel) {
            let content = fs::read_to_string(&s.path).unwrap_or_default();
            s.similar = near.defined_in(&content).into_iter().collect();
        }
    }
}

fn score_sources(
    project_root: &Path,
    terms: &[String],
    soft: &[String],
    prompt: &str,
    adding: bool,
) -> Sources {
    let prompt_lc = prompt.to_lowercase();
    let mut symbols = Symbols::from_prompt(prompt);
    let Listing { files, mut large } = list_files(project_root, &prompt_lc);
    // File khớp nhiều từ của prompt trước; sắp xếp ổn định nên còn lại theo thứ tự đường dẫn.
    large.sort_by_key(|rel| {
        let hits = count_terms(rel, terms).iter().filter(|n| **n > 0).count();
        std::cmp::Reverse(hits + 10 * usize::from(mentions_file(&prompt_lc, &rel.to_lowercase())))
    });
    large.truncate(MAX_LARGE_LISTED);
    confirm_functions(&mut symbols, &files);
    let about_types = ["type", "kiểu", "d.ts", "intellisense"]
        .iter()
        .any(|w| prompt_lc.contains(w));
    // Chỉ khai báo kiểu cho code nằm ở file khác.
    let only_declares = |lc_rel: &str| lc_rel.ends_with(".d.ts") && !about_types;
    let mut total_bytes = 0usize;
    let mut scans = Vec::new();
    for (rel, path, len) in files {
        total_bytes += len as usize;
        let Ok(content) = fs::read_to_string(&path) else {
            continue;
        };
        // File chỉ chứa chính prompt (vd. PROMPT.txt) khớp mọi từ nhưng không có thông tin mới.
        if is_prompt_copy(&content, prompt) {
            continue;
        }
        let lc_rel = rel.to_lowercase();
        let lc_content = content.to_lowercase();
        scans.push(Scan {
            in_path: count_terms(&rel, terms),
            in_text: count_terms(&content, terms),
            soft: soft
                .iter()
                .filter(|t| is_identifier_use(&lc_content, t))
                .cloned()
                .collect(),
            defined: if is_doc(&lc_rel) || only_declares(&lc_rel) {
                BTreeSet::new()
            } else {
                symbols.defined_in(&content)
            },
            mentions: symbols
                .strong
                .iter()
                .chain(&symbols.types)
                .filter(|n| symbols::mentions(&content, n))
                .cloned()
                .collect(),
            similar: vec![],
            rel,
            path,
            bytes: len as usize,
        });
    }

    if adding {
        find_similar(&mut symbols, &mut scans);
    }
    let total = scans.len();
    // Số file chứa từng term: term càng hiếm càng có giá trị định vị.
    let spread: Vec<usize> = (0..terms.len())
        .map(|k| scans.iter().filter(|s| s.in_text[k] > 0).count())
        .collect();
    // Term quá phổ biến chỉ bị bỏ khi còn term khác để định vị.
    let too_common = |k: usize| total >= 10 && spread[k] * 2 > total;
    let has_specific = (0..terms.len()).any(|k| spread[k] > 0 && !too_common(k));
    let is_common = |k: usize| has_specific && too_common(k);
    let is_rare = |k: usize| total >= 10 && spread[k] <= (total / 20).max(2);
    let common: BTreeSet<String> = (0..terms.len())
        .filter(|k| is_common(*k))
        .map(|k| terms[k].clone())
        .collect();
    // Chỉ đếm term có thật trong project: prompt tiếng Việt thường chỉ có một, hai từ trùng với code.
    let distinct = (0..terms.len())
        .filter(|k| spread[*k] > 0 && !is_common(*k))
        .count();
    let strong_lc: BTreeSet<String> = symbols.strong.iter().map(|n| n.to_lowercase()).collect();
    let about_docs = ["tài liệu", "readme", "changelog", "docs", "documentation"]
        .iter()
        .any(|w| prompt_lc.contains(w));
    let about_tests = !count_terms(&prompt_lc, &["test".to_string()])
        .iter()
        .all(|n| *n == 0);
    let defined_anywhere: BTreeSet<String> = scans.iter().flat_map(|s| s.defined.clone()).collect();

    let mut cands = Vec::new();
    for f in scans {
        let lc_rel = f.rel.to_lowercase();
        let mut score = 0usize;
        let mut matched = Vec::new();
        let mut defines = None;
        // Định danh hiếm (vd. `inclusive_range`) xuất hiện trong nội dung là tín hiệu rất đặc hiệu.
        let mut ident_hit = false;
        for (k, t) in terms.iter().enumerate() {
            let mut s = 0;
            if f.in_path[k] > 0 {
                s += 3;
            }
            if f.in_text[k] > 0 && !is_common(k) {
                s += 1 + (f.in_text[k].min(10) / 5) + if is_rare(k) { 2 } else { 0 };
                ident_hit |= identifier_like(t) || strong_lc.contains(t);
            }
            if s > 0 {
                score += s;
                matched.push(t.clone());
            }
        }
        score += 3 * f.soft.len();
        matched.extend(f.soft);
        // Tài liệu và test thường nhắc nhiều từ khóa hơn chính đoạn code cần sửa.
        if score > 1
            && ((is_doc(&lc_rel) && !about_docs)
                || (is_test_path(&lc_rel) && !about_tests)
                || only_declares(&lc_rel))
        {
            score /= 2;
        }
        // File được gọi đích danh trong prompt (tên file hoặc đường dẫn) luôn được chọn.
        let base = lc_rel.rsplit('/').next().unwrap_or(&lc_rel);
        let named = mentions_file(&prompt_lc, &lc_rel) || mentions_file(&prompt_lc, base);
        if named {
            score += 10;
            matched.push("tên file trong prompt".to_string());
        }
        // File định nghĩa hàm/lớp được nêu trong prompt gần như chắc chắn là nơi cần đọc.
        if !f.defined.is_empty() {
            score += 8 + 2 * f.defined.len().min(4);
            let names: Vec<&str> = f.defined.iter().map(String::as_str).collect();
            defines = Some(format!("định nghĩa `{}`", names.join("`, `")));
        }
        if !f.similar.is_empty() {
            score += 8;
            let names = f.similar.join("`, `");
            let near = format!("định nghĩa `{names}` có tên gần với tên cần thêm");
            defines = Some(defines.map_or(near.clone(), |d| format!("{d}, {near}")));
        }
        // Tên module đứng riêng trong prompt (vd. "setutils: ...").
        let stem = base.rsplit_once('.').map_or(base, |(s, _)| s);
        let module = stem.len() >= 4 && symbols.words.contains(stem);
        if module {
            score += 6;
        }
        if ident_hit {
            score += 3;
        }
        // Tên đích danh luôn thắng từ thường, dù file khác khớp nhiều từ thường đến đâu.
        let direct = named || f.defined.iter().any(|d| symbols.strong.contains(d));
        // Yêu cầu khớp ≥2 term khi prompt có nhiều term để giảm nhiễu.
        let need = if distinct >= 4 { 2 } else { 1 };
        let relevant = direct || module || ident_hit || defines.is_some() || matched.len() >= need;
        if module && !matched.iter().any(|m| m == stem) {
            matched.push(format!("tên file trùng từ `{stem}` trong prompt"));
        }
        matched.extend(defines);
        // Prompt nêu đúng tên hàm/lớp có trong project: file không hề nhắc tới tên đó chỉ là nhiễu.
        let off_topic = !defined_anywhere.is_empty()
            && !named
            && !module
            && f.similar.is_empty()
            && !f.mentions.iter().any(|m| defined_anywhere.contains(m));
        if score > 0 && relevant && !off_topic {
            cands.push(Candidate {
                rel: f.rel,
                path: f.path,
                bytes: f.bytes,
                direct,
                score,
                matched,
            });
        }
    }
    rank(&mut cands);
    // Lỗi thấy ở một hàm thường nằm trong file mà file của hàm đó import.
    let leading: String = cands
        .iter()
        .take(IMPORTING_FILES)
        .filter_map(|c| fs::read_to_string(&c.path).ok())
        .collect();
    let is_code = |c: &Candidate| {
        let lc_rel = c.rel.to_lowercase();
        !is_doc(&lc_rel) && !is_test_path(&lc_rel) && !lc_rel.ends_with(".d.ts")
    };
    // Chỉ vượt tài liệu và test đứng ngay trên, dừng ở mã nguồn khác: file gom (`index.ts`) import hàng
    // loạt file không được đẩy file khớp prompt hơn ra khỏi context.
    for i in 1..cands.len() {
        if !is_code(&cands[i]) || !imports(&leading, &cands[i].rel) {
            continue;
        }
        let mut at = i;
        while at > 1 && !cands[at - 1].direct && !is_code(&cands[at - 1]) {
            cands.swap(at - 1, at);
            at -= 1;
        }
        if at < i {
            let why = "được file xếp đầu import".to_string();
            cands[at].matched.push(why);
        }
    }
    Sources {
        cands,
        total_bytes,
        common,
        symbols,
        large,
    }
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
        ranges: vec![],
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
                    ranges: vec![],
                });
            } else {
                dropped.push(name.to_string());
            }
        }
    }

    if class.structural || class.level == "plan" {
        const NAME: &str = "workflows/architecture.md";
        let content = WORKFLOWS.iter().find(|(n, _)| *n == NAME);
        let t = est_tokens(content.map_or(0, |(_, c)| c.len()));
        full += t;
        if used + t <= budget_tokens {
            used += t;
            items.push(ContextItem {
                kind: "rule",
                name: NAME.into(),
                est_tokens: t,
                reason:
                    "đề nói về cấu trúc source (không có trong project thì đọc `~/.pxh/workflows/`)"
                        .into(),
                ranges: vec![],
            });
        } else {
            dropped.push(NAME.into());
        }
    }

    // Skill chuyên môn: theo công nghệ của project và việc được giao.
    for (id, reason) in skill_pick::pick(project_root, prompt) {
        let Some((_, content)) = SHARED_SPECIALIST_SKILLS.iter().find(|(n, _)| *n == id) else {
            continue;
        };
        let t = est_tokens(content.len());
        full += t;
        // Đọc riêng bằng `pxh skills show`, không lấy phần ngân sách dành cho mã nguồn.
        items.push(ContextItem {
            kind: "skill",
            name: id.into(),
            est_tokens: t,
            reason: format!("{reason}; đọc: `pxh skills show {id}`"),
            ranges: vec![],
        });
    }

    // Skill khác: chỉ chọn khi mô tả/tên khớp term hoặc domain; tối đa 3.
    let mut skill_scores: Vec<(usize, &DiscoveredSkill)> = skills
        .iter()
        .filter(|s| s.trusted && !skill_pick::is_managed(&s.id) && !web_design::is_tool(&s.id))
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
                ranges: vec![],
            });
        } else {
            dropped.push(format!("skill:{}", s.id));
        }
    }

    // Source files.
    let Sources {
        cands,
        total_bytes,
        common,
        symbols,
        large,
    } = score_sources(project_root, &terms, &soft, prompt, class.intent != "Debug");
    full += est_tokens(total_bytes);
    let mut picked = 0;
    let strong_lc: BTreeSet<String> = symbols.strong.iter().map(|n| n.to_lowercase()).collect();
    let mut anchors: Vec<String> = terms.iter().chain(soft.iter()).cloned().collect();
    if anchors.iter().any(|a| !common.contains(a)) {
        anchors.retain(|a| !common.contains(a));
    }
    for c in cands {
        if picked >= MAX_SELECTED_FILES {
            dropped.push(c.rel);
            continue;
        }
        let full_t = est_tokens(c.bytes);
        let remaining = budget_tokens.saturating_sub(used);
        let whole = if picked == 0 {
            MAX_TOP_FULL_TOKENS
        } else {
            MAX_FULL_FILE_TOKENS
        };
        if full_t <= whole && full_t <= remaining {
            used += full_t;
            picked += 1;
            items.push(ContextItem {
                kind: "source",
                name: c.rel,
                est_tokens: full_t,
                reason: format!("khớp: {}", c.matched.join(", ")),
                ranges: vec![],
            });
            continue;
        }
        // File lớn hoặc không vừa ngân sách: chỉ trích đoạn quanh chỗ khớp.
        // File xếp đầu là nơi nhiều khả năng phải sửa nhất nên được phần lớn ngân sách.
        let cap = if picked == 0 {
            MAX_TOP_EXCERPT_TOKENS
        } else {
            MAX_EXCERPT_TOKENS
        };
        let allow = remaining.min(cap);
        if allow < 100 {
            dropped.push(c.rel);
            continue;
        }
        let Ok(content) = fs::read_to_string(&c.path) else {
            dropped.push(c.rel);
            continue;
        };
        // Term trùng với chính đường dẫn file (vd. `engine`, `state` trong src/engine/state.rs)
        // khớp mọi dòng `use`/import nên không giúp định vị; chỉ giữ nếu là định danh.
        let lc_rel = c.rel.to_lowercase();
        let file_anchors: Vec<String> = anchors
            .iter()
            .filter(|a| {
                identifier_like(a) || strong_lc.contains(*a) || !lc_rel.contains(a.as_str())
            })
            .cloned()
            .collect();
        let (ranges, bytes) = excerpt_ranges(&content, &file_anchors, &symbols, allow);
        if ranges.is_empty() || bytes == 0 {
            dropped.push(c.rel);
            continue;
        }
        let t = est_tokens(bytes);
        used += t;
        picked += 1;
        let span = ranges
            .iter()
            .map(|r| format!("{}-{}", r[0], r[1]))
            .collect::<Vec<_>>()
            .join(",");
        items.push(ContextItem {
            kind: "source",
            name: c.rel,
            est_tokens: t,
            reason: format!(
                "trích đoạn dòng {span} (file ~{full_t} tok) - khớp: {}",
                c.matched.join(", ")
            ),
            ranges,
        });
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
        no_source_match: picked == 0 && (total_bytes > 0 || !large.is_empty()),
        large_files: large,
    }
}

pub fn large_note(files: &[String]) -> String {
    format!(
        "Chưa quét vì lớn hơn {} KB (tự tìm trong file nếu liên quan): {}",
        MAX_FILE_BYTES / 1024,
        files.join(", ")
    )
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
            i.kind,
            i.location(),
            i.est_tokens,
            i.reason
        ));
    }
    if ctx.no_source_match {
        l.push(
            "CẢNH BÁO: không tìm được file mã nguồn nào khớp prompt. Hãy nêu tên hàm, lớp, file hoặc thông báo lỗi (giữ nguyên như trong code) rồi chạy lại, hoặc tự tìm trong project."
                .to_string(),
        );
    }
    if !ctx.large_files.is_empty() {
        l.push(large_note(&ctx.large_files));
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
    use crate::engine::testdir::TempDir;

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
        let root = TempDir::new("soft");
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
        let Sources { cands: c, .. } = score_sources(&root, &[], &["add".to_string()], "", false);
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].rel, "math.rs");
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
        let root = TempDir::new("named");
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
        let Sources { cands: c, .. } = score_sources(&root, &terms, &[], prompt, false);
        assert!(
            c.iter().any(|x| x.rel == "durations.py"),
            "{:?}",
            c.iter().map(|x| &x.rel).collect::<Vec<_>>()
        );
        assert!(!c.iter().any(|x| x.rel == "other.py"));
    }

    fn big_source() -> String {
        let mut s = String::new();
        for i in 0..400 {
            s.push_str(&format!("fn filler_{i}() {{ let x = {i}; }}\n"));
        }
        s.push_str("fn ack_task(id: &str) {\n    // xác nhận escalate\n    do_it(id);\n}\n");
        for i in 0..400 {
            s.push_str(&format!("fn tail_{i}() {{ let y = {i}; }}\n"));
        }
        s
    }

    #[test]
    fn excerpt_targets_identifier_and_respects_budget() {
        let src = big_source();
        let (r, bytes) = excerpt_ranges(
            &src,
            &["ack_task".to_string(), "task".to_string()],
            &Symbols::default(),
            300,
        );
        assert!(!r.is_empty());
        assert!(bytes <= 300 * 4, "bytes {bytes}");
        // Đoạn phải bao dòng chứa ack_task (dòng 401).
        assert!(r.iter().any(|x| x[0] <= 401 && 401 <= x[1]), "{r:?}");
        // Và nhỏ hơn nhiều so với cả file.
        assert!(bytes < src.len() / 5);
    }

    #[test]
    fn excerpt_without_anchor_returns_outline() {
        let (r, bytes) = excerpt_ranges(
            &big_source(),
            &["khong_co_dau_hieu".to_string()],
            &Symbols::default(),
            300,
        );
        assert_eq!(r[0][0], 1);
        assert!(bytes > 0 && bytes <= 300 * 4);
    }

    #[test]
    fn large_named_file_gets_excerpt_instead_of_being_dropped() {
        let root = TempDir::new("big");
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(root.join("src").join("state.rs"), big_source()).unwrap();
        let class = crate::engine::intent::classify("xem hàm ack_task trong src/state.rs", "tools");
        let ctx = compile(
            "xem hàm ack_task trong src/state.rs",
            &root,
            "tools",
            &class,
            &[],
            3000,
        );
        let item = ctx
            .items
            .iter()
            .find(|i| i.name == "src/state.rs")
            .expect("phải được chọn");
        assert!(!item.ranges.is_empty(), "phải là trích đoạn");
        assert!(item.est_tokens < 1600, "{}", item.est_tokens);
        assert!(ctx.selected_tokens <= 3000);
    }

    #[test]
    fn vietnamese_filler_words_are_not_terms() {
        let t = extract_terms("tại sao verify bị chặn sau khi escalate, xem hàm ack_task");
        assert_eq!(t, vec!["verify", "chặn", "escalate", "ack_task"]);
    }

    #[test]
    fn docs_do_not_outrank_code() {
        let root = TempDir::new("docw");
        let body = "verify escalate flow verify escalate\n";
        fs::write(root.join("guide.md"), body.repeat(6)).unwrap();
        fs::write(
            root.join("engine.rs"),
            "fn ack_task() { verify(); escalate(); }\n",
        )
        .unwrap();
        let p = "verify escalate ack_task";
        let (terms, soft) = (extract_terms(p), extract_soft_terms(p));
        let Sources { cands: c, .. } = score_sources(&root, &terms, &soft, p, false);
        assert_eq!(
            c[0].rel,
            "engine.rs",
            "code phải đứng trước tài liệu: {:?}",
            c.iter().map(|x| (&x.rel, x.score)).collect::<Vec<_>>()
        );
    }

    #[test]
    fn rare_identifier_in_content_bypasses_multi_term_requirement() {
        let root = TempDir::new("ident");
        fs::write(
            root.join("rangeutil.py"),
            "def inclusive_range(a, b):\n    return list(range(a, b))\n",
        )
        .unwrap();
        fs::write(root.join("noise.py"), "x = 1\n").unwrap();
        let p = "sửa lỗi: hàm inclusive_range thiếu phần tử cuối, phải ra đủ";
        let terms = extract_terms(p);
        assert!(terms.len() >= 4);
        let Sources { cands: c, .. } = score_sources(&root, &terms, &[], p, false);
        assert!(c.iter().any(|x| x.rel == "rangeutil.py"));
        assert!(!c.iter().any(|x| x.rel == "noise.py"));
    }

    #[test]
    fn prompt_copy_files_are_not_context() {
        let p = "sửa lỗi: giỏ hàng áp mã giảm giá xong tổng tiền bị sai";
        assert!(is_prompt_copy(p, p));
        assert!(is_prompt_copy(&format!("  {p}\n"), p));
        assert!(is_prompt_copy(&format!("Task: {p}"), p));
        // File dài hơn nhiều chứa câu đó (vd. tài liệu) vẫn là ngữ cảnh hợp lệ.
        assert!(!is_prompt_copy(
            &format!("{p} {}", "nội dung khác ".repeat(20)),
            p
        ));
        // Prompt quá ngắn thì không kết luận.
        assert!(!is_prompt_copy("fix", "fix"));
        let root = TempDir::new("pc");
        fs::write(root.join("PROMPT.txt"), p).unwrap();
        fs::write(
            root.join("coupons.py"),
            "def giam_gia(tien):\n    return tien\n",
        )
        .unwrap();
        let terms = extract_terms(p);
        let Sources { cands: c, .. } = score_sources(&root, &terms, &[], p, false);
        assert!(
            !c.iter().any(|x| x.rel == "PROMPT.txt"),
            "{:?}",
            c.iter().map(|x| &x.rel).collect::<Vec<_>>()
        );
    }

    /// Project JS mà gần như file nào cũng có `const`/`config`, chỉ một file định nghĩa hàm cần sửa.
    fn js_project(name: &str) -> TempDir {
        let root = TempDir::new(name);
        fs::create_dir_all(root.join("lib")).unwrap();
        fs::create_dir_all(root.join("tests")).unwrap();
        for i in 0..14 {
            fs::write(
                root.join(format!("tests/config{i}.test.js")),
                "const program = new Command();\nconst config = undefined;\nprogram.option('x');\n",
            )
            .unwrap();
        }
        let mut c = String::from("export class Command {\n");
        for i in 0..200 {
            c.push_str(&format!(
                "  helper{i}(key) {{\n    const a = key;\n    return a;\n  }}\n\n"
            ));
        }
        c.push_str("  getSourceWithGlobals(key) {\n    let source;\n    return source;\n  }\n}\n");
        fs::write(root.join("lib/command.js"), c).unwrap();
        root
    }

    #[test]
    fn new_name_brings_in_its_closest_relatives() {
        let root = TempDir::new("similar");
        for i in 0..12 {
            fs::write(
                root.join(format!("noise{i}.rs")),
                "// iterator helper\npub fn other(iterator: u8) {}\n",
            )
            .unwrap();
        }
        fs::write(
            root.join("coalesce.rs"),
            "pub fn dedup_by<I>(iter: I) -> I {\n    iter\n}\n",
        )
        .unwrap();
        let first = |prompt: &str| {
            let ctx = compile_for(&root, prompt);
            let i = ctx.items.into_iter().find(|i| i.kind == "source");
            i.map(|i| format!("{} {}", i.name, i.reason))
                .unwrap_or_default()
        };
        let new = first("Thêm hàm dedup_by_key cho iterator");
        assert!(
            new.starts_with("coalesce.rs") && new.contains("`dedup_by` có tên gần"),
            "{new}"
        );
        // Tên đã có trong project, hoặc task sửa lỗi: không đoán.
        assert!(!first("Thêm tham số cho hàm dedup_by").contains("tên gần"));
        assert!(!first("Sửa lỗi hàm dedup_by_key trong iterator").contains("tên gần"));
    }

    fn compile_for(root: &Path, prompt: &str) -> CompiledContext {
        let class = crate::engine::intent::classify(prompt, "tools");
        compile(prompt, root, "tools", &class, &[], 6000)
    }

    #[test]
    fn vietnamese_words_do_not_hijack_a_named_js_method() {
        let root = js_project("vijs");
        let ctx = compile_for(
            &root,
            "sửa lỗi: getSourceWithGlobals trả về nguồn của lệnh con thay vì undefined khi program đặt giá trị",
        );
        let first = ctx.items.iter().find(|i| i.kind == "source").unwrap();
        assert_eq!(first.name, "lib/command.js");
        let src = fs::read_to_string(root.join("lib/command.js")).unwrap();
        let line = src
            .lines()
            .position(|l| l.contains("getSourceWithGlobals"))
            .unwrap()
            + 1;
        assert!(first
            .ranges
            .iter()
            .any(|r| r[0] <= line && line + 3 <= r[1]));
    }

    #[test]
    fn one_real_word_among_vietnamese_words_is_enough() {
        let root = js_project("vione");
        fs::write(
            root.join("lib/fish.js"),
            "// fish completion\nexport const x = 1;\n",
        )
        .unwrap();
        let ctx = compile_for(
            &root,
            "sửa gợi ý lệnh trong fish bị hỏng khi mô tả có nhiều dòng",
        );
        assert!(ctx.items.iter().any(|i| i.name == "lib/fish.js"));
        let none = compile_for(&root, "sửa mật khẩu bắt đầu bằng chữ số");
        assert!(render(&none).contains("CẢNH BÁO"));
    }

    #[test]
    fn split_names_are_joined() {
        assert_eq!(
            joined_names("sai ISO 8601, SHA-256 và (base 32-bit) MD 5."),
            ["iso8601", "sha256", "base32", "md5"]
        );
        assert!(
            joined_names("bước 2, python 3.14, vào ngày 2020-W00-1, test 2nd, về 404").is_empty()
        );
        assert!(extract_terms("lỗi ISO 8601").contains(&"iso8601".to_string()));
    }

    #[test]
    fn split_name_finds_the_joined_identifier() {
        let root = js_project("joined");
        fs::write(
            root.join("lib/isISO8601.js"),
            "export default function isISO8601(s) {}\n",
        )
        .unwrap();
        fs::write(
            root.join("lib/isTax.js"),
            "// iso country\nfunction isTax(s) { return 1; }\n",
        )
        .unwrap();
        let ctx = compile_for(&root, "Sửa lỗi ISO 8601 nhận tuần 0");
        let first = ctx.items.iter().find(|i| i.kind == "source").unwrap();
        assert_eq!(first.name, "lib/isISO8601.js");
    }

    #[test]
    fn git_ignored_build_output_is_not_source() {
        let root = js_project("ignored");
        let git = std::process::Command::new("git")
            .args(["init", "-q"])
            .current_dir(&*root)
            .status();
        if !git.is_ok_and(|s| s.success()) {
            return;
        }
        for d in ["es", "src"] {
            fs::create_dir_all(root.join(d)).unwrap();
            fs::write(
                root.join(d).join("parse.js"),
                "function parseWeek(s) { return s; }\n",
            )
            .unwrap();
        }
        for f in ["index.js", "src/index.js"] {
            fs::write(root.join(f), "export { parseWeek };\n").unwrap();
        }
        fs::write(root.join(".gitignore"), "/es\n/index.js\n").unwrap();
        let names = |p: &str| -> Vec<String> {
            let c = compile_for(&root, p);
            c.items
                .into_iter()
                .filter(|i| i.kind == "source")
                .map(|i| i.name)
                .collect()
        };
        let got = names("Sửa lỗi parseWeek trong index.js");
        assert!(
            got.contains(&"src/parse.js".into()) && got.contains(&"src/index.js".into()),
            "{got:?}"
        );
        assert!(
            !got.iter().any(|n| n.starts_with("es/") || n == "index.js"),
            "{got:?}"
        );
        assert!(names("Sửa parseWeek trong es/parse.js").contains(&"es/parse.js".into()));
    }

    #[test]
    fn moderate_top_file_is_given_whole() {
        let root = TempDir::new("top-whole");
        fs::create_dir_all(root.join("src")).unwrap();
        let body = "        $row = $arrValues; // ghi de ban ghi\n".repeat(140);
        fs::write(
            root.join("src/Row.php"),
            format!("<?php\nclass Row {{\n    public function select() {{}}\n    private function entry() {{\n{body}    }}\n}}\n"),
        )
        .unwrap();
        let ctx = compile_for(&root, "Sửa lỗi Row::select()");
        let item = ctx.items.iter().find(|i| i.name == "src/Row.php").unwrap();
        assert!(item.est_tokens > MAX_FULL_FILE_TOKENS && item.ranges.is_empty());
    }

    #[test]
    fn two_letter_function_is_located_and_reasons_are_never_empty() {
        let root = TempDir::new("short");
        fs::create_dir_all(root.join("src")).unwrap();
        let filler: String = (0..150)
            .map(|i| format!("    public function helper{i}(int $a): int\n    {{\n        return $a + {i};\n    }}\n\n"))
            .collect();
        let tr = "    public function tr(string $name): self\n    {\n        $clone = clone $this;\n        return $clone;\n    }\n";
        fs::write(
            root.join("src/Table.php"),
            format!("<?php\nclass Table\n{{\n{filler}{tr}}}\n"),
        )
        .unwrap();
        fs::write(root.join("src/Offset.php"), "<?php\nclass Limit {}\n").unwrap();
        fs::write(root.join("src/Other.php"), "<?php\nsubstr($x, 1);\n").unwrap();
        let ctx = compile_for(&root, "cho phép gọi tr('') để xóa data-offset đã đặt");
        let sources: Vec<_> = ctx.items.iter().filter(|i| i.kind == "source").collect();
        assert_eq!(sources[0].name, "src/Table.php");
        let at = 3 + 150 * 5 + 1;
        assert!(
            sources[0]
                .ranges
                .iter()
                .any(|r| r[0] <= at && at + 4 <= r[1]),
            "{:?}",
            sources[0].ranges
        );
        assert!(sources
            .iter()
            .all(|i| !i.reason.trim_end().ends_with("khớp:")));
        assert!(!sources.iter().any(|i| i.name == "src/Other.php"));
        let ctx = compile_for(&root, "xóa data-offset đã đặt");
        let offset = ctx.items.iter().find(|i| i.name == "src/Offset.php");
        assert!(offset.is_some_and(|i| i.reason.contains("`offset`")));
    }

    #[test]
    fn phpunit_files_are_tests() {
        assert!(is_test_path("src/query/rowtest.php"));
        assert!(!is_test_path("src/query/row.php") && !is_test_path("src/latest.php"));
    }

    #[test]
    fn root_relative_paths_only() {
        assert!(names_path("sửa ./lib/a.js nhé", "lib/a.js"));
        assert!(names_path("sửa lib\\a.js", "lib/"));
        assert!(!names_path("sửa src/lib/a.js", "lib/a.js"));
    }

    #[test]
    fn oversized_code_files_are_reported() {
        let root = js_project("large");
        let big = "x();\n".repeat(60_000);
        fs::write(root.join("tests/all.test.js"), &big).unwrap();
        fs::write(root.join("data.json"), &big).unwrap();
        let ctx = compile_for(&root, "Sửa lỗi getSourceWithGlobals");
        assert_eq!(ctx.large_files, ["tests/all.test.js"]);
        assert!(render(&ctx).contains("Chưa quét"));
        assert_eq!(
            compile_for(&root, "Sửa data.json").large_files[0],
            "data.json"
        );
    }

    #[test]
    fn imported_file_beats_docs_and_type_declarations() {
        assert!(imports("import Route from './Route.js';", "src/Route.js"));
        assert!(imports("import { a } from '../lib/a.js'", "lib/a.ts"));
        assert!(imports("const a = require(\"./a\")", "lib/a.js"));
        assert!(!imports("import Route from 'route';", "src/route.js"));
        assert!(!imports("import x from './Router.js';", "src/Route.js"));

        let root = js_project("imports");
        let put = |p: &str, s: &str| fs::write(root.join(p), s).unwrap();
        put(
            "lib/finder.js",
            "import Leaf from './leaf.js';\nexport function locate(url) {\n  return new Leaf(url);\n}\n",
        );
        put(
            "lib/leaf.js",
            "// used by locate()\nexport default class Leaf {\n  url;\n}\n",
        );
        put(
            "lib/finder.d.ts",
            "export function locate(url: string): string;\n",
        );
        put("GUIDE.md", "locate url browser malformed locate url\n");
        let ctx = compile_for(&root, "locate() ném lỗi khi url của browser bị malformed");
        let at = |n: &str| ctx.items.iter().position(|i| i.name == n);
        assert_eq!(
            at("lib/finder.js").map(|i| ctx.items[i].reason.contains("định nghĩa `locate`")),
            Some(true)
        );
        let leaf = at("lib/leaf.js").expect("file được import phải có mặt");
        for other in ["lib/finder.d.ts", "GUIDE.md"] {
            assert!(at(other).is_none_or(|i| i > leaf), "{other}");
        }
    }

    #[test]
    fn imports_of_a_barrel_do_not_push_out_better_matches() {
        let root = js_project("barrel");
        let put = |p: &str, s: &str| fs::write(root.join(p), s).unwrap();
        let mut barrel = String::from("export function locate(url) {}\n// zoom lens\n");
        for i in 0..12 {
            barrel.push_str(&format!("export * from './part{i}.js';\n"));
            put(
                &format!("lib/part{i}.js"),
                &format!("// locate zoom lens\nexport const part{i} = 1;\n"),
            );
        }
        for i in 0..30 {
            put(
                &format!("lib/other{i}.js"),
                &format!("export const other{i} = {i};\n"),
            );
        }
        put("lib/index.js", &barrel);
        put(
            "lib/camera.js",
            "// locate zoom lens shutter\nexport const camera = 1;\n",
        );
        put(
            "GUIDE.md",
            &"locate zoom lens shutter focus angle\n".repeat(12),
        );
        let ctx = compile_for(&root, "locate() ném lỗi khi zoom lens shutter focus angle");
        let sources: Vec<&str> = ctx
            .items
            .iter()
            .filter(|i| i.kind == "source")
            .map(|i| i.name.as_str())
            .collect();
        assert!(sources.contains(&"lib/camera.js"), "{sources:?}");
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
