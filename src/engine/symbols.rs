//! Tìm định nghĩa hàm/lớp được nêu trong prompt, theo dòng và thụt lề (không phân tích cú pháp).

use std::collections::BTreeSet;

const DEF_KEYWORDS: &[&str] = &[
    "def",
    "class",
    "fn",
    "function",
    "func",
    "struct",
    "enum",
    "trait",
    "impl",
    "interface",
    "type",
    "module",
    "macro_rules!",
    "fun",
    "object",
];
const TYPE_KEYWORDS: &[&str] = &[
    "class",
    "struct",
    "enum",
    "trait",
    "impl",
    "interface",
    "type",
    "module",
    "object",
];
const MODIFIERS: &[&str] = &[
    "pub",
    "pub(crate)",
    "pub(super)",
    "export",
    "default",
    "async",
    "static",
    "public",
    "private",
    "protected",
    "abstract",
    "final",
    "unsafe",
    "const",
    "data",
    "open",
    "override",
    "internal",
    "sealed",
    "partial",
    "readonly",
];

/// Đuôi file: `utils.py`, `package.json` không phải `module.hàm`.
const FILE_EXT: &[&str] = &[
    "rs", "toml", "json", "md", "rst", "txt", "js", "mjs", "cjs", "jsx", "ts", "mts", "tsx", "py",
    "pyi", "go", "java", "kt", "kts", "xml", "html", "css", "scss", "yml", "yaml", "ini", "cfg",
    "lock", "log", "sh", "ps1", "exe", "zip", "gradle", "cpp", "hpp", "php", "sql", "com", "org",
];

fn is_plain_word(p: &str) -> bool {
    p.chars().count() >= 3 && p.starts_with(|c: char| c.is_lowercase())
}

/// Từ nằm cạnh chữ "hàm"/"function": `hàm split`, `function split`, `the split function`.
fn names_function(before: &str, after: &str) -> bool {
    let prev = before
        .trim_end_matches([' ', '`', '\'', '"'])
        .to_lowercase();
    let next = after
        .trim_start_matches([' ', '`', '\'', '"'])
        .to_lowercase();
    let prev_word = prev.rsplit(char::is_whitespace).next().unwrap_or("");
    let next_word = next
        .split(|c: char| !c.is_alphabetic())
        .next()
        .unwrap_or("");
    matches!(prev_word, "hàm" | "function" | "method" | "func" | "fn")
        || prev.ends_with("phương thức")
        || matches!(next_word, "function" | "method")
}

fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

pub fn indent(l: &str) -> usize {
    l.len() - l.trim_start().len()
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Def<'a> {
    pub name: &'a str,
    pub is_type: bool,
}

/// Dòng định nghĩa hàm/lớp: `def x(`, `pub fn x<`, `class X:`, `impl T for X {`, `func (r *R) x(`.
pub fn definition(line: &str) -> Option<Def<'_>> {
    let mut rest = line.trim_start();
    loop {
        let (word, tail) = rest.split_once(char::is_whitespace)?;
        if MODIFIERS.contains(&word) {
            rest = tail.trim_start();
            continue;
        }
        // `impl<T> X`: từ khóa dính với tham số kiểu.
        let key = word.split('<').next().unwrap_or(word);
        if !DEF_KEYWORDS.contains(&key) {
            return None;
        }
        let mut t = tail.trim_start();
        if key == "impl" {
            if let Some((_, target)) = t.split_once(" for ") {
                t = target;
            }
        }
        if key == "func" && t.starts_with('(') {
            t = t.split_once(')')?.1.trim_start();
        }
        let end = t.find(|c| !is_ident(c)).unwrap_or(t.len());
        return (end > 0).then_some(Def {
            name: &t[..end],
            is_type: TYPE_KEYWORDS.contains(&key),
        });
    }
}

/// Từ khóa điều khiển: `if (x) {`, `match f(x) {`... không phải định nghĩa.
const NOT_A_METHOD: &[&str] = &[
    "if",
    "for",
    "while",
    "switch",
    "catch",
    "return",
    "else",
    "do",
    "with",
    "new",
    "throw",
    "case",
    "await",
    "in",
    "of",
    "typeof",
    "match",
    "loop",
    "try",
    "finally",
    "synchronized",
    "using",
    "lock",
    "fixed",
    "elif",
    "elseif",
    "unless",
    "until",
    "when",
    "foreach",
    "guard",
    "yield",
    "delete",
    "not",
    "and",
    "or",
];

/// Định nghĩa tại dòng `i`, gồm cả các dạng không có từ khóa: phương thức `name(args) {` (JS, TS, Java,
/// C#, C++; danh sách tham số có thể xuống dòng) và hàm gán cho tên (`x.send = function`, `f = () =>`).
pub fn definition_at<'a>(lines: &[&'a str], i: usize) -> Option<Def<'a>> {
    let line = lines[i];
    definition(line)
        .or_else(|| assigned_function(line))
        .or_else(|| {
            let t = line.trim();
            let open = t.find('(')?;
            let name = method_name(&t[..open])?;
            let signature_ends = |tail: &str| {
                tail.ends_with('{')
                    && !tail.contains(['=', ';'])
                    && !tail.starts_with(['.', ',', ')', '&', '|', '?'])
            };
            // `{` ở dòng riêng ngay dưới chữ ký (C#, C++, PHP).
            let brace_at = |k: usize| {
                lines
                    .get(k)
                    .is_some_and(|l| l.trim() == "{" && indent(l) == indent(line))
            };
            let ok = if let Some(close) = matching_paren(&t[open..]) {
                let tail = t[open + close + 1..].trim_start();
                signature_ends(tail) || brace_at(i + 1) && signature_ends(&format!("{tail}{{"))
            } else if t.ends_with(',') {
                // Tham số xuống dòng, dấu `)` nằm cuối dòng tham số cuối.
                (i + 2..lines.len().min(i + 20))
                    .find(|k| indent(lines[*k]) <= indent(line))
                    .is_some_and(|k| brace_at(k) && lines[k - 1].trim_end().ends_with(')'))
            } else {
                // `name(` rồi mỗi tham số một dòng, kết thúc bằng `) {` cùng mức thụt lề.
                t.ends_with('(')
                    && lines
                        .iter()
                        .skip(i + 1)
                        .take(20)
                        .find(|l| !l.trim().is_empty() && indent(l) <= indent(line))
                        .and_then(|l| l.trim().strip_prefix(')'))
                        .is_some_and(|tail| signature_ends(tail.trim_start()))
            };
            ok.then_some(Def {
                name,
                is_type: false,
            })
        })
}

/// `name` được nhắc trong file. Tên hai ký tự nằm trong vô số từ khác nên phải đứng riêng, trước `(`.
pub fn mentions(content: &str, name: &str) -> bool {
    if name.chars().count() > 2 {
        return content.contains(name);
    }
    content.match_indices(name).any(|(i, _)| {
        !content[..i].ends_with(is_ident) && content[i + name.len()..].starts_with('(')
    })
}

/// Vị trí dấu `)` đóng cho `(` ở đầu chuỗi.
fn matching_paren(s: &str) -> Option<usize> {
    let mut depth = 0;
    for (i, c) in s.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// Tên phương thức trong phần đứng trước `(`: `static async parse`, `public List<X> find`, `#run<T>`.
fn method_name(before: &str) -> Option<&str> {
    let before = before.trim_end();
    // Bỏ tham số kiểu của chính phương thức: `run<T>(`.
    let mut before = before;
    if before.ends_with('>') {
        let mut depth = 0;
        let open = before.char_indices().rev().find(|(_, c)| {
            match c {
                '>' => depth += 1,
                '<' => depth -= 1,
                _ => {}
            }
            depth == 0
        });
        before = &before[..open?.0];
    }
    let start = before.rfind(|c| !is_ident(c)).map_or(0, |i| {
        i + before[i..].chars().next().map_or(1, char::len_utf8)
    });
    let name = &before[start..];
    let prefix_ok = before[..start]
        .chars()
        .all(|c| is_ident(c) || c.is_whitespace() || "<>[],*&:#$~?".contains(c));
    let words_ok = before
        .split(|c| !is_ident(c))
        .all(|w| !NOT_A_METHOD.contains(&w));
    (!name.is_empty() && !name.starts_with(|c: char| c.is_ascii_digit()) && prefix_ok && words_ok)
        .then_some(name)
}

/// `const f = (a) => {`, `res.send = function (`, `render: async function (`.
fn assigned_function(line: &str) -> Option<Def<'_>> {
    let t = line.trim();
    let (lhs, rhs) = match (t.split_once(" = "), t.split_once(": ")) {
        (Some(x), _) => x,
        (None, Some(x)) => x,
        _ => return None,
    };
    let rhs = rhs.trim_start();
    let rhs = rhs.strip_prefix("async ").unwrap_or(rhs);
    let is_fn = rhs
        .strip_prefix("function")
        .is_some_and(|r| r.starts_with(['(', ' ', '*']))
        || (rhs.contains("=>")
            && (rhs.starts_with('(') || rhs.starts_with(|c: char| is_ident(c)))
            && !rhs[..rhs.find("=>").unwrap_or(0)].contains(['.', '\'', '"']));
    // Bỏ chú thích kiểu của TypeScript: `const f: Handler = ...`.
    let lhs = lhs.split(':').next().unwrap_or(lhs).trim_end();
    let start = lhs
        .rfind(|c| !is_ident(c))
        .map_or(0, |i| i + lhs[i..].chars().next().map_or(1, char::len_utf8));
    let name = &lhs[start..];
    (is_fn && !name.is_empty() && !lhs.contains(['(', '[', '{'])).then_some(Def {
        name,
        is_type: false,
    })
}

/// Dòng cuối (0-based) của khối bắt đầu tại `start`, dựa vào thụt lề.
pub fn block_end(lines: &[&str], start: usize) -> usize {
    let base = indent(lines[start]);
    let first = lines[start].trim_end();
    let mut opened = first.ends_with(['{', ':', ';', '}']);
    let mut end = start;
    for (i, l) in lines.iter().enumerate().skip(start + 1) {
        let t = l.trim_start();
        if t.is_empty() {
            continue;
        }
        if indent(l) <= base {
            // Dấu mở khối nằm ở dòng riêng.
            if !opened && indent(l) == base && t.trim_end() == "{" {
                opened = true;
                end = i;
                continue;
            }
            // Đóng ngoặc của chữ ký nhiều dòng hoặc của thân khối vẫn thuộc khối.
            if t.starts_with([')', ']', '}']) {
                end = i;
                if t.starts_with('}') {
                    break;
                }
                continue;
            }
            break;
        }
        end = i;
    }
    end
}

/// Dòng định nghĩa gần nhất bao quanh `i` (chính nó nếu là định nghĩa).
pub fn enclosing(lines: &[&str], i: usize) -> Option<usize> {
    if definition_at(lines, i).is_some() {
        return Some(i);
    }
    let mut limit = if lines[i].trim().is_empty() || lines[i].trim() == "{" {
        usize::MAX
    } else {
        indent(lines[i])
    };
    for j in (0..i).rev() {
        // Dòng đóng ngoặc của chữ ký nhiều dòng, hay dòng chỉ có `{`, thụt bằng dòng `def` nhưng không
        // phải định nghĩa.
        if lines[j].trim().is_empty()
            || lines[j].trim() == "{"
            || lines[j].trim_start().starts_with([')', ']'])
        {
            continue;
        }
        let ind = indent(lines[j]);
        if ind < limit {
            if definition_at(lines, j).is_some() && block_end(lines, j) >= i {
                return Some(j);
            }
            limit = ind;
        }
    }
    None
}

/// Các tên được nêu trong prompt, phân biệt hoa thường.
#[derive(Debug, Clone, Default)]
pub struct Symbols {
    /// `Lớp.phương_thức` hoặc `Lớp::phương_thức`.
    pub qualified: Vec<(String, String)>,
    /// Tên chắc chắn là định danh: có `_`, viết hoa giữa từ, hoặc đứng ngay trước `(`.
    pub strong: BTreeSet<String>,
    /// Từ viết hoa đầu: chỉ có nghĩa nếu trong code có lớp/kiểu trùng tên.
    pub types: BTreeSet<String>,
    /// Từ thường: chỉ là tín hiệu yếu khi trùng tên hàm.
    pub words: BTreeSet<String>,
    /// Từ thường được nêu như tên hàm (`hàm split`, `` `split` ``, `sqlparse.split`): thành `strong` khi
    /// project có định nghĩa hàm đó, xem `confirm`.
    pub likely: BTreeSet<String>,
    /// Hàm/lớp có sẵn mang tên gần với một tên chưa có trong project (`dedup_by` khi cần thêm
    /// `dedup_by_key`): thường là mẫu để làm theo.
    pub similar: BTreeSet<String>,
}

/// `dedup_by_key`, `dedupByKey` -> `[dedup, by, key]`.
fn name_parts(name: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut prev_lower = false;
    let mut fresh = true;
    for c in name.chars() {
        if c == '_' {
            fresh = true;
            continue;
        }
        if fresh || prev_lower && c.is_uppercase() {
            out.push(String::new());
        }
        fresh = false;
        prev_lower = !c.is_uppercase();
        if let Some(w) = out.last_mut() {
            w.extend(c.to_lowercase());
        }
    }
    out
}

/// Càng nhiều từ chung ở đầu hoặc cuối hai tên thì càng cao, cùng số từ thì phần đầu thắng; 0 khi chỉ
/// giống tình cờ (`is_empty` và `is_ready`).
fn name_affinity(new: &[String], old: &[String]) -> usize {
    let head = new.iter().zip(old).take_while(|(a, b)| a == b).count();
    let tail = new
        .iter()
        .rev()
        .zip(old.iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let base = head == old.len() && old.iter().map(String::len).sum::<usize>() >= 4;
    let n = head.max(tail);
    if (n >= 2 || base) && n * 2 >= new.len() {
        2 * n + usize::from(head >= tail)
    } else {
        0
    }
}

/// Các định nghĩa trong `files` có tên gần với `new` nhất. Rỗng nếu chúng nằm ở quá nhiều file.
pub fn nearest_names(new: &str, files: &[String], max_files: usize) -> BTreeSet<String> {
    let want = name_parts(new);
    let (Some(first), Some(last)) = (want.first(), want.last()) else {
        return BTreeSet::new();
    };
    let mut best = 0;
    let mut names = BTreeSet::new();
    let mut defining = BTreeSet::new();
    for (k, content) in files.iter().enumerate() {
        let lines: Vec<&str> = content.lines().collect();
        for (i, l) in lines.iter().enumerate() {
            let lc = l.to_lowercase();
            if !lc.contains(first.as_str()) && !lc.contains(last.as_str()) {
                continue;
            }
            let Some(d) = definition_at(&lines, i) else {
                continue;
            };
            let n = name_affinity(&want, &name_parts(d.name));
            if n == 0 || n < best {
                continue;
            }
            if n > best {
                best = n;
                names.clear();
                defining.clear();
            }
            names.insert(d.name.to_string());
            defining.insert(k);
        }
    }
    if defining.len() > max_files {
        names.clear();
    }
    names
}

impl Symbols {
    pub fn from_prompt(prompt: &str) -> Self {
        let mut s = Self::default();
        let text = prompt.replace("::", ".").replace('#', ".");
        let chars: Vec<char> = text.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            if !is_ident(chars[i]) {
                i += 1;
                continue;
            }
            let start = i;
            while i < chars.len()
                && (is_ident(chars[i])
                    || (chars[i] == '.' && chars.get(i + 1).is_some_and(|c| is_ident(*c))))
            {
                i += 1;
            }
            let token: String = chars[start..i].iter().collect();
            let called = chars.get(i) == Some(&'(');
            let parts: Vec<&str> = token.split('.').collect();
            for w in parts.windows(2) {
                s.qualified.push((w[0].to_string(), w[1].to_string()));
            }
            if let Some(last) = parts.last().filter(|p| self::is_plain_word(p)) {
                let quoted = start > 0 && chars[start - 1] == '`' && chars.get(i) == Some(&'`');
                let dotted = parts.len() > 1 && !FILE_EXT.contains(last);
                let before: String = chars[..start].iter().collect();
                let after: String = chars[i..].iter().take(24).collect();
                if quoted || dotted || names_function(&before, &after) {
                    s.likely.insert(last.to_string());
                }
            }
            for (k, p) in parts.iter().enumerate() {
                s.add(p, called && k + 1 == parts.len());
            }
        }
        s
    }

    fn add(&mut self, name: &str, called: bool) {
        // Tên hai ký tự chỉ có nghĩa khi viết như lời gọi: `tr('')`.
        let shortest = if called { 2 } else { 3 };
        if name.chars().count() < shortest || name.starts_with(|c: char| c.is_ascii_digit()) {
            return;
        }
        let chars: Vec<char> = name.chars().collect();
        let inner_upper = chars
            .windows(2)
            .any(|w| w[0].is_lowercase() && w[1].is_uppercase());
        let underscore = name.trim_matches('_').contains('_') || name.starts_with('_');
        if called || inner_upper || underscore {
            self.strong.insert(name.to_string());
        } else if chars[0].is_uppercase() {
            self.types.insert(name.to_string());
        } else {
            self.words.insert(name.to_string());
        }
    }

    /// Các tên trong `likely` mà file có định nghĩa hàm.
    pub fn likely_in(&self, content: &str) -> BTreeSet<String> {
        if !self.likely.iter().any(|n| content.contains(n.as_str())) {
            return BTreeSet::new();
        }
        let lines: Vec<&str> = content.lines().collect();
        (0..lines.len())
            .filter(|i| self.likely.iter().any(|n| lines[*i].contains(n.as_str())))
            .filter_map(|i| definition_at(&lines, i))
            .filter(|d| !d.is_type && self.likely.contains(d.name))
            .map(|d| d.name.to_string())
            .collect()
    }

    /// Nâng tên đã xác nhận có định nghĩa trong project thành định danh chắc chắn.
    pub fn confirm(&mut self, name: &str) {
        self.words.remove(name);
        self.strong.insert(name.to_string());
    }

    /// Tên của các định nghĩa trong file mà prompt nêu rõ (không tính từ thường).
    pub fn defined_in(&self, content: &str) -> BTreeSet<String> {
        let lines: Vec<&str> = content.lines().collect();
        (0..lines.len())
            .filter(|i| {
                let l = lines[*i];
                self.strong.iter().any(|n| l.contains(n.as_str()))
                    || self.types.iter().any(|n| l.contains(n.as_str()))
            })
            .filter_map(|i| definition_at(&lines, i))
            .filter(|d| self.strong.contains(d.name) || (d.is_type && self.types.contains(d.name)))
            .map(|d| d.name.to_string())
            .collect()
    }

    /// Dòng bắt đầu (0-based) của các định nghĩa được nêu đích danh, quan trọng nhất trước:
    /// phương thức có ghi rõ lớp, rồi hàm. Lớp không vào đây vì cả lớp thường quá dài.
    pub fn direct_definitions(&self, lines: &[&str]) -> Vec<usize> {
        let mut out = Vec::new();
        for (class, method) in &self.qualified {
            for (i, l) in lines.iter().enumerate() {
                if definition(l).is_some_and(|d| d.is_type && d.name == class) {
                    let end = block_end(lines, i);
                    out.extend((i + 1..=end).filter(|j| {
                        definition_at(lines, *j).is_some_and(|d| !d.is_type && d.name == method)
                    }));
                }
            }
        }
        for (i, l) in lines.iter().enumerate() {
            if self.strong.iter().any(|n| l.contains(n.as_str()))
                && definition_at(lines, i)
                    .is_some_and(|d| !d.is_type && self.strong.contains(d.name))
            {
                out.push(i);
            }
        }
        out.extend((0..lines.len()).filter(|i| {
            self.similar.iter().any(|n| lines[*i].contains(n.as_str()))
                && definition_at(lines, *i)
                    .is_some_and(|d| !d.is_type && self.similar.contains(d.name))
        }));
        let mut seen = BTreeSet::new();
        out.retain(|i| seen.insert(*i));
        out
    }

    /// Các khối lớp/kiểu được nêu tên.
    pub fn named_types(&self, lines: &[&str]) -> Vec<(usize, usize)> {
        lines
            .iter()
            .enumerate()
            .filter(|(_, l)| {
                definition(l).is_some_and(|d| {
                    d.is_type && (self.types.contains(d.name) || self.strong.contains(d.name))
                })
            })
            .map(|(i, _)| (i, block_end(lines, i)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_names_need_a_hint_and_a_definition() {
        let likely = |p: &str| {
            let s = Symbols::from_prompt(p);
            s.likely.into_iter().collect::<Vec<_>>().join(",")
        };
        for p in [
            "sửa sqlparse.split khi rỗng",
            "sửa hàm split khi rỗng",
            "sửa phương thức split",
            "fix `split` on empty input",
            "Fix the split function",
            "Fix function 'split'",
        ] {
            assert_eq!(likely(p), "split", "{p}");
        }
        for p in [
            "sửa lỗi split khi rỗng",
            "sửa utils.py và package.json",
            "xem README.md",
        ] {
            assert_eq!(likely(p), "", "{p}");
        }
        let mut s = Symbols::from_prompt("sửa hàm split");
        assert!(s.strong.is_empty());
        assert!(s.likely_in("x = split(y)\nclass split:\n").is_empty());
        assert!(s.likely_in("def split(sql):\n    pass\n").contains("split"));
        s.confirm("split");
        assert!(s.strong.contains("split") && !s.words.contains("split"));
    }

    #[test]
    fn nearest_names_share_whole_words() {
        let near = |new: &str, code: &str| {
            let v = nearest_names(new, &[code.to_string()], 4);
            v.into_iter().collect::<Vec<_>>().join(",")
        };
        let code =
            "fn dedup(a) {\nfn dedup_by(a) {\nfn dedup_by_with_count(a) {\nfn max_by_key(a) {\n";
        assert_eq!(near("dedup_by_key", code), "dedup_by,dedup_by_with_count");
        assert_eq!(near("sum_by_key", code), "max_by_key");
        assert_eq!(
            near("getUserByEmail", "  getUserById(id) {\n  getOrder(id) {\n"),
            "getUserById"
        );
        assert_eq!(near("send_async", "def send(x):\n"), "send");
        // Chỉ chung một từ phổ biến.
        assert_eq!(near("is_ready", "fn is_empty(a) {\nfn is(a) {\n"), "");
        let many = vec!["fn dedup_by(a) {".to_string(); 5];
        assert!(nearest_names("dedup_by_key", &many, 4).is_empty());
    }

    fn name(l: &str) -> Option<&str> {
        definition(l).map(|d| d.name)
    }

    #[test]
    fn recognises_definitions_across_languages() {
        assert_eq!(name("    async def read_all(self):"), Some("read_all"));
        assert_eq!(name("pub(crate) fn go<T>(x: T) {"), Some("go"));
        assert_eq!(name("impl<T> Display for Table<T> {"), Some("Table"));
        assert_eq!(name("func (r *Repo) Save(x int) error {"), Some("Save"));
        assert_eq!(name("export default class Menu extends X {"), Some("Menu"));
        assert_eq!(name("    return definition(x)"), None);
        assert_eq!(name("# class of problems"), None);
        assert!(definition("class A:").unwrap().is_type);
        assert!(!definition("def a():").unwrap().is_type);
    }

    #[test]
    fn recognises_methods_without_keyword() {
        let one = |l: &'static str| definition_at(&[l], 0).map(|d| d.name);
        for (line, want) in [
            ("  getSource(key) {", "getSource"),
            ("  static async parse(argv, { from } = {}) {", "parse"),
            ("  lexer(src: string, opts?: Opts): Token[] {", "lexer"),
            ("  private run<T>(x: T): Promise<T> {", "run"),
            (
                "  public List<Item> findAll(int n) throws IOException {",
                "findAll",
            ),
            ("res.send = function send(body) {", "send"),
            ("export const useThing = (a, b) => {", "useThing"),
            ("  render: function () {", "render"),
        ] {
            assert_eq!(one(line), Some(want), "{line}");
        }
        for line in [
            "  if (x) {",
            "  } else if (cond(x)) {",
            "  for (const a of list(b)) {",
            "test('does x', () => {",
            "  items.forEach((cmd) => {",
            "    match parse(x) {",
            "        Some(x) => {",
            "  foo(a, b);",
            "  return build(x) {",
        ] {
            assert_eq!(one(line), None, "{line}");
        }
        let multi = [
            "  configure(",
            "    a,",
            "    b,",
            "  ) {",
            "    go();",
            "  }",
        ];
        assert_eq!(definition_at(&multi, 0).map(|d| d.name), Some("configure"));
        assert_eq!(enclosing(&multi, 4), Some(0));
        let call = ["  configure(", "    a,", "  );"];
        assert_eq!(definition_at(&call, 0), None);
    }

    #[test]
    fn block_follows_indentation() {
        let py = "class A:\n    def f(\n        self,\n    ):\n        return 1\n\n    def g(self):\n        pass\n\nx = 1";
        let l: Vec<&str> = py.lines().collect();
        assert_eq!(block_end(&l, 0), 7);
        assert_eq!(block_end(&l, 1), 4);
        assert_eq!(enclosing(&l, 4), Some(1));
        assert_eq!(enclosing(&l, 9), None);
        let rs = "fn a() {\n    x();\n}\n\nfn b() {\n}";
        let l: Vec<&str> = rs.lines().collect();
        assert_eq!(block_end(&l, 0), 2);
    }

    #[test]
    fn brace_on_its_own_line_opens_the_block() {
        let php = "class Cart\n{\n    public function tr(string $a): string\n    {\n        if ($a) {\n            x();\n        }\n\n        return $a;\n    }\n\n    public function td()\n    {\n        y();\n    }\n}\n\nfunction z()\n{\n}";
        let l: Vec<&str> = php.lines().collect();
        assert_eq!(block_end(&l, 0), 15);
        assert_eq!(block_end(&l, 2), 9);
        assert_eq!(enclosing(&l, 5), Some(2));
        assert_eq!(enclosing(&l, 3), Some(2));
        assert_eq!(enclosing(&l, 13), Some(11));
        let cs = "public sealed class Player : MonoBehaviour\n{\n    void TakeDamage(int n)\n    {\n        foreach (var x in y)\n        {\n            hp -= n;\n        }\n    }\n\n    protected override Task<int> Run(string a,\n        int b)\n    {\n        go();\n    }\n\n    int hp;\n}";
        let l: Vec<&str> = cs.lines().collect();
        let at = |i: usize| definition_at(&l, i).map(|d| d.name);
        assert_eq!(at(0), Some("Player"));
        assert_eq!(at(2), Some("TakeDamage"));
        assert_eq!(at(4), None);
        assert_eq!(at(10), Some("Run"));
        assert_eq!(block_end(&l, 2), 8);
        assert_eq!(block_end(&l, 10), 14);
        assert_eq!(enclosing(&l, 6), Some(2));
        assert_eq!(enclosing(&l, 13), Some(10));
        // `{` của một phần tử mảng: hàm bao quanh vẫn là `make`, không phải `near`.
        let js = [
            "function make() {",
            "  function near() {",
            "    a();",
            "  }",
            "  return [",
            "  {",
            "    b: 1,",
            "  },",
            "  ];",
            "}",
        ];
        assert_eq!(enclosing(&js, 6), Some(0));
        // Lời gọi, hoặc khối đứng riêng sau một câu lệnh.
        let call = ["  foo(a);", "  {", "    b();", "  }"];
        assert_eq!(definition_at(&call, 0), None);
        assert_eq!(block_end(&call, 0), 0);
        assert_eq!(definition_at(&["elseif (x)", "{"], 0), None);
    }

    #[test]
    fn two_letter_functions_count_when_called() {
        let s = Symbols::from_prompt("gọi tr('') hoặc td('') để xóa, vd (a)");
        assert_eq!(s.strong.iter().collect::<Vec<_>>(), ["td", "tr"]);
        assert!(!s.words.contains("vd") && !s.strong.contains("a"));
    }

    #[test]
    fn prompt_symbols_are_classified() {
        let s = Symbols::from_prompt(
            "sửa lỗi: SpooledIO.seek và Table::to_text, add(1) ở Bits, write sai",
        );
        assert!(s.qualified.contains(&("SpooledIO".into(), "seek".into())));
        assert!(s.qualified.contains(&("Table".into(), "to_text".into())));
        assert!(s.strong.contains("SpooledIO") && s.strong.contains("add"));
        assert!(s.types.contains("Bits") && s.words.contains("write"));
    }
}
