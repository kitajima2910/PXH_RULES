//! Khớp từ khóa theo từ, không theo chuỗi con: "con" (lệnh con) không được khớp `const`/`config`.

/// Gọi `f` với từng từ (chữ thường) trong `text`: định danh nguyên vẹn, rồi các phần của nó khi tách
/// theo `_` và chữ hoa giữa từ (`getOptionValue` -> get, option, value).
pub fn for_each_word(text: &str, mut f: impl FnMut(&str)) {
    for ident in text.split(|c: char| !(c.is_alphanumeric() || c == '_')) {
        if ident.is_empty() {
            continue;
        }
        f(&ident.to_lowercase());
        let chars: Vec<char> = ident.chars().collect();
        let mut part = String::new();
        let mut parts = Vec::new();
        for (i, &c) in chars.iter().enumerate() {
            let hump = c.is_uppercase()
                && i > 0
                && (chars[i - 1].is_lowercase()
                    || chars.get(i + 1).is_some_and(|n| n.is_lowercase()));
            if (c == '_' || hump) && !part.is_empty() {
                parts.push(std::mem::take(&mut part));
            }
            if c != '_' {
                part.extend(c.to_lowercase());
            }
        }
        if !part.is_empty() {
            parts.push(part);
        }
        if parts.len() > 1 || ident.contains('_') {
            parts.iter().for_each(|p| f(p));
        }
    }
}

/// `term` và `word` đều chữ thường. Từ ngắn phải trùng nguyên từ (cho phép số nhiều); từ ASCII dài ≥5
/// được khớp theo tiền tố ("chunk" khớp "chunked").
fn same_word(word: &str, term: &str) -> bool {
    word == term
        || word.strip_suffix('s') == Some(term)
        || (term.len() >= 4 && term.strip_suffix('s') == Some(word))
        || (term.is_ascii() && term.len() >= 5 && word.starts_with(term))
}

/// Số lần mỗi term xuất hiện trong `text`. Term có `_`/`-` được khớp nguyên cụm.
pub fn count_terms(text: &str, terms: &[String]) -> Vec<usize> {
    let mut n = vec![0; terms.len()];
    let compound = |t: &String| t.contains(['_', '-']);
    for_each_word(text, |w| {
        for (k, t) in terms.iter().enumerate() {
            if !compound(t) && same_word(w, t) {
                n[k] += 1;
            }
        }
    });
    if terms.iter().any(compound) {
        let lc = text.to_lowercase();
        for (k, t) in terms.iter().enumerate().filter(|(_, t)| compound(t)) {
            n[k] = lc.matches(t.as_str()).count();
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(text: &str, term: &str) -> usize {
        count_terms(text, &[term.to_string()])[0]
    }

    #[test]
    fn short_words_do_not_match_inside_other_words() {
        assert_eq!(n("const config = context.connect()", "con"), 0);
        assert_eq!(n("lệnh con của program", "con"), 1);
        assert_eq!(n("setOpt(); opts", "opt"), 2);
    }

    #[test]
    fn identifiers_match_whole_and_by_part() {
        assert_eq!(
            n("cmd.getOptionValueSource(key)", "getoptionvaluesource"),
            1
        );
        assert_eq!(n("cmd.getOptionValueSource(key)", "option"), 1);
        assert_eq!(n("parseHTTPHeader", "http"), 1);
        assert_eq!(n("_chunked_iter(x)", "chunk"), 1);
        assert_eq!(n("def ack_task(id):", "ack_task"), 1);
        assert_eq!(n("giảm giá", "giảm"), 1);
    }
}
