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
];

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

/// Dòng cuối (0-based) của khối bắt đầu tại `start`, dựa vào thụt lề.
pub fn block_end(lines: &[&str], start: usize) -> usize {
    let base = indent(lines[start]);
    let mut end = start;
    for (i, l) in lines.iter().enumerate().skip(start + 1) {
        let t = l.trim_start();
        if t.is_empty() {
            continue;
        }
        if indent(l) <= base {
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
    if definition(lines[i]).is_some() {
        return Some(i);
    }
    let mut limit = if lines[i].trim().is_empty() {
        usize::MAX
    } else {
        indent(lines[i])
    };
    for j in (0..i).rev() {
        // Dòng đóng ngoặc của chữ ký nhiều dòng thụt bằng dòng `def` nhưng không phải định nghĩa.
        if lines[j].trim().is_empty() || lines[j].trim_start().starts_with([')', ']']) {
            continue;
        }
        let ind = indent(lines[j]);
        if ind < limit {
            if definition(lines[j]).is_some() {
                return (block_end(lines, j) >= i).then_some(j);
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
            for (k, p) in parts.iter().enumerate() {
                s.add(p, called && k + 1 == parts.len());
            }
        }
        s
    }

    fn add(&mut self, name: &str, called: bool) {
        if name.chars().count() < 3 || name.starts_with(|c: char| c.is_ascii_digit()) {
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

    /// Tên của các định nghĩa trong file mà prompt nêu rõ (không tính từ thường).
    pub fn defined_in(&self, content: &str) -> BTreeSet<String> {
        content
            .lines()
            .filter_map(definition)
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
                        definition(lines[*j]).is_some_and(|d| !d.is_type && d.name == method)
                    }));
                }
            }
        }
        for (i, l) in lines.iter().enumerate() {
            if definition(l).is_some_and(|d| !d.is_type && self.strong.contains(d.name)) {
                out.push(i);
            }
        }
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
