//! Kế hoạch ghi ra file (`Plan.md`): nhận ra yêu cầu, khung bắt buộc và kiểm tra nội dung.
//!
//! Chỉ kiểm được hình thức và những điều đối chiếu được với project (đường dẫn có thật, không file nào
//! khác bị sửa). Kế hoạch hay hay dở là việc của người duyệt.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::engine::fingerprint;
use crate::engine::verify::safe_join;

#[derive(Debug, PartialEq)]
pub struct Request {
    /// Đường dẫn như trong đề.
    pub path: String,
    /// Chỉ cần kế hoạch. false = đề còn bảo làm việc khác (viết code) ngoài kế hoạch.
    pub only: bool,
}

const WRITE: &[&str] = &[
    "tạo", "ghi", "viết", "lập", "xuất", "soạn", "lưu", "làm", "đưa", "nhật", "create", "write",
    "generate", "make", "update", "save", "output", "tao", "viet", "lap", "xuat", "luu", "nhat",
];
/// Đứng giữa động từ và tên file.
const FILLER: &[&str] = &[
    "file", "tệp", "tập", "tin", "ra", "vào", "thành", "tài", "liệu", "một", "cái", "the", "a",
    "an", "to", "into", "in", "as", "new", "mới", "trong", "kế", "hoạch", "lại", "giúp", "cho",
    "tôi", "mình", "plan", "me", "hãy", "ke", "hoach", "vao",
];
const INTO: &[&str] = &["ra", "vào", "thành", "into", "to", "vao"];
const NOT: &[&str] = &[
    "không", "đừng", "chưa", "khỏi", "cấm", "not", "don't", "never", "no",
];
/// Đứng ngay trước động từ thì đó là mô tả một tính năng, không phải yêu cầu ("tính năng tạo Plan.md").
const DESCRIBES: &[&str] = &[
    "năng", "lệnh", "nút", "hàm", "thể", "khi", "lỗi", "engine", "that", "feature", "command",
    "button", "biết",
];

fn is_plan_file(word: &str) -> bool {
    word.rsplit(['/', '\\'])
        .next()
        .is_some_and(|n| n.eq_ignore_ascii_case("plan.md"))
}

/// Yêu cầu ghi kế hoạch ra `Plan.md`. "Làm theo Plan.md" hay "đọc Plan.md" thì không phải.
pub fn requested(prompt: &str) -> Option<Request> {
    let words: Vec<&str> = prompt
        .split_whitespace()
        .map(|w| {
            w.trim_matches(|c: char| !c.is_alphanumeric() && !matches!(c, '/' | '\\' | '.' | '_'))
                .trim_end_matches('.')
        })
        .filter(|w| !w.is_empty())
        .collect();
    let lower: Vec<String> = words.iter().map(|w| w.to_lowercase()).collect();
    let end = prompt.trim_end().trim_end_matches(['.', '!']);
    let last = lower.last().map(String::as_str);
    if end.ends_with('?') || matches!(last, Some("chưa" | "không" | "ko")) {
        return None;
    }
    let at = words.iter().position(|w| is_plan_file(w))?;
    let path = words[at].replace('\\', "/");
    safe_join(Path::new("."), &path)?;

    // Lùi qua các từ đệm tới động từ.
    let mut i = at;
    while i > 0 && FILLER.contains(&lower[i - 1].as_str()) {
        i -= 1;
    }
    let verb = i
        .checked_sub(1)
        .filter(|v| WRITE.contains(&lower[*v].as_str()));
    let before = match verb {
        Some(v) => {
            // "cập nhật"
            let v = if v > 0 && matches!(lower[v - 1].as_str(), "cập" | "cap") {
                v - 1
            } else {
                v
            };
            let near = &lower[v.saturating_sub(2)..v];
            if near.iter().any(|w| NOT.contains(&w.as_str()))
                || near.last().is_some_and(|w| DESCRIBES.contains(&w.as_str()))
            {
                return None;
            }
            v
        }
        // "cho tôi file Plan.md"
        None if i == 0 && at > 0 => 0,
        // "lập kế hoạch nâng cấp hệ thống vào Plan.md"
        None if lower[i..at].iter().any(|w| INTO.contains(&w.as_str()))
            && lower[..i].join(" ").contains("kế hoạch") =>
        {
            i
        }
        None => return None,
    };

    // Trước đó hoặc sau đó còn bảo viết code thì kế hoạch chỉ là một phần của việc.
    let lead = lower[..before].join(" ");
    let also_before = !lead.is_empty()
        && matches!(
            crate::engine::intent::classify(&lead, "tools").intent,
            "Build" | "Debug"
        );
    let rest = &lower[at + 1..];
    let also_after = rest
        .iter()
        .enumerate()
        .position(|(i, w)| match w.as_str() {
            "rồi" | "xong" | "then" => true,
            "đó" => i > 0 && rest[i - 1] == "sau",
            _ => false,
        })
        .is_some_and(|p| {
            let next = &rest[p + 1..];
            !next.is_empty()
                && !next.iter().take(4).any(|w| {
                    matches!(
                        w.as_str(),
                        "dừng" | "chờ" | "đợi" | "stop" | "wait" | "hỏi" | "báo" | "ask"
                    )
                })
        });
    Some(Request {
        path,
        only: !also_before && !also_after,
    })
}

struct Section {
    title: &'static str,
    keys: &'static [&'static str],
}

/// Thứ tự xét, không phải thứ tự trong file: tiêu đề "Cấu trúc hiện tại" phải thuộc về Hiện trạng.
const SECTIONS: &[Section] = &[
    Section {
        title: "Hiện trạng",
        keys: &["hiện trạng", "hiện tại", "current", "existing"],
    },
    Section {
        title: TASKS,
        keys: &["ưu tiên", "priorit"],
    },
    Section {
        title: "Hướng mở rộng",
        keys: &["mở rộng", "về sau", "extension", "future", "scal"],
    },
    Section {
        title: "Cấu trúc đề xuất",
        keys: &["cấu trúc", "kiến trúc", "structure", "architecture"],
    },
    Section {
        title: "Mục tiêu",
        keys: &["mục tiêu", "goal", "objective"],
    },
];
const TASKS: &str = "Việc theo thứ tự ưu tiên";

/// Khung in cho AI. Chữ trong `<điền ...>` còn sót lại thì check sẽ từ chối.
pub fn skeleton() -> &'static str {
    "## Mục tiêu
<điền: làm cho ai, xong thì có gì, cái gì KHÔNG làm>
## Hiện trạng
<điền: đã có gì, thiếu gì; nêu file thật trong dấu backtick>
## Cấu trúc đề xuất
<điền: cây thư mục, mỗi phần giữ việc gì, vì sao hợp với project này hơn cách khác>
## Hướng mở rộng
<điền: 1-3 hướng có khả năng xảy ra và căn cứ; cấu trúc trên chừa chỗ thế nào; thứ gì CHƯA làm bây giờ>
## Việc theo thứ tự ưu tiên
| Ưu tiên | Việc | Phụ thuộc | Cách kiểm tra |
| --- | --- | --- | --- |
| P1 | <điền> | <điền> | <điền: lệnh chạy được hoặc điều quan sát được> |"
}

struct Heading<'a> {
    title: String,
    body: Vec<&'a str>,
}

/// Các mục của tài liệu; phần thân gồm cả mục con. `#` trong khối code không phải tiêu đề.
fn headings(text: &str) -> Vec<Heading<'_>> {
    let lines: Vec<&str> = text.lines().collect();
    let mut fenced = false;
    let mut found: Vec<(usize, usize, String)> = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        let t = l.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            fenced = !fenced;
        } else if !fenced {
            let level = t.chars().take_while(|c| *c == '#').count();
            if (1..=6).contains(&level) && t[level..].starts_with(' ') {
                found.push((i, level, t[level..].trim().to_lowercase()));
            }
        }
    }
    // Tiêu đề của cả tài liệu ("# Kế hoạch mở rộng website") không phải một mục.
    if found.iter().any(|(_, l, _)| *l > 1) {
        found.retain(|(_, l, _)| *l > 1);
    }
    found
        .iter()
        .enumerate()
        .map(|(n, (at, level, title))| {
            let end = found[n + 1..]
                .iter()
                .find(|(_, l, _)| l <= level)
                .map_or(lines.len(), |(i, _, _)| *i);
            Heading {
                title: title.clone(),
                body: lines[at + 1..end].to_vec(),
            }
        })
        .collect()
}

/// Bỏ khối code và đoạn code trong dòng: `{{ x }}` hay `...` ở đó là code thật.
fn prose(text: &str) -> Vec<String> {
    let mut fenced = false;
    text.lines()
        .map(|l| {
            let t = l.trim_start();
            if t.starts_with("```") || t.starts_with("~~~") {
                fenced = !fenced;
                return String::new();
            }
            if fenced {
                return String::new();
            }
            l.split('`').step_by(2).collect::<Vec<_>>().join(" ")
        })
        .collect()
}

fn placeholder(line: &str) -> bool {
    let lc = line.to_lowercase();
    if ["<điền", "[điền", "{{", "lorem ipsum"]
        .iter()
        .any(|p| lc.contains(p))
    {
        return true;
    }
    let word = |k: &str| line.split(|c: char| !c.is_alphanumeric()).any(|w| w == k);
    if word("TBD") || word("TBA") || word("FIXME") || line.contains("TODO:") {
        return true;
    }
    line.split('|').any(|cell| {
        matches!(
            cell.trim().trim_start_matches(['-', '*', ' ']),
            "..." | "…" | "TODO"
        )
    })
}

fn cells(row: &str) -> Vec<String> {
    let row = row.trim().trim_start_matches('|');
    let row = row.strip_suffix('|').unwrap_or(row);
    row.replace("\\|", "\u{1}")
        .split('|')
        .map(|c| c.trim().replace('\u{1}', "|"))
        .collect()
}

/// Số thứ tự ưu tiên trong ô: "P1", "1", "Cao".
fn rank(cell: &str) -> Option<u32> {
    let digits: String = cell
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(char::is_ascii_digit)
        .collect();
    if let Ok(n) = digits.parse() {
        return Some(n);
    }
    let lc = cell.to_lowercase();
    [
        (1, ["cao", "high"]),
        (2, ["trung bình", "medium"]),
        (3, ["thấp", "low"]),
    ]
    .iter()
    .find(|(_, k)| k.iter().any(|k| lc.contains(k)))
    .map(|(n, _)| *n)
}

fn check_tasks(body: &[&str], out: &mut Vec<String>) {
    let table: Vec<Vec<String>> = body
        .iter()
        .filter(|l| l.trim_start().starts_with('|'))
        .map(|l| cells(l))
        .collect();
    let find = |keys: &[&str]| {
        table.first().and_then(|h| {
            h.iter()
                .position(|c| keys.iter().any(|k| c.to_lowercase().contains(k)))
        })
    };
    let (Some(p), Some(v)) = (
        find(&["ưu tiên", "priorit"]),
        find(&["kiểm tra", "kiểm chứng", "nghiệm thu", "verif", "check"]),
    ) else {
        out.push(format!(
            "mục \"{TASKS}\" cần bảng có cột `Ưu tiên` và `Cách kiểm tra`"
        ));
        return;
    };
    let rows: Vec<&Vec<String>> = table
        .iter()
        .skip(1)
        .filter(|r| {
            !r.iter()
                .all(|c| c.chars().all(|c| matches!(c, '-' | ':' | ' ')))
        })
        .collect();
    if rows.is_empty() {
        out.push(format!("bảng trong mục \"{TASKS}\" chưa có việc nào"));
    }
    let mut before = 0;
    for (i, r) in rows.iter().enumerate() {
        let n = i + 1;
        let how = r.get(v).map(String::as_str).unwrap_or_default();
        if how.chars().filter(|c| c.is_alphanumeric()).count() < 6 {
            out.push(format!("việc thứ {n} chưa có cách kiểm tra cụ thể"));
        }
        match r.get(p).and_then(|c| rank(c)) {
            None => out.push(format!("việc thứ {n} chưa có mức ưu tiên (P1, P2, ...)")),
            Some(x) if x < before => out.push(format!(
                "việc thứ {n} ưu tiên cao hơn việc đứng trước nó: sắp lại theo thứ tự làm"
            )),
            Some(x) => before = x,
        }
    }
}

/// Đường dẫn nêu trong mục Hiện trạng mà không có trong project.
fn unknown_paths(root: &Path, body: &[&str]) -> Vec<String> {
    let mut files: Option<Vec<String>> = None;
    let mut out: Vec<String> = Vec::new();
    let text = body.join("\n");
    let mut fenced = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        }
        if fenced {
            continue;
        }
        let parts: Vec<&str> = line.split('`').collect();
        for (i, code) in parts.iter().enumerate().skip(1).step_by(2) {
            if said_absent(&parts, i) {
                continue;
            }
            let Some(path) = as_path(code) else { continue };
            if safe_join(root, &path).is_none_or(|p| p.exists()) || out.contains(&path) {
                continue;
            }
            // Nêu tên file mà không nêu thư mục: tìm trong cả project.
            let all = files.get_or_insert_with(|| fingerprint::list(root));
            let inside = format!("/{path}");
            let known = all.iter().any(|f| {
                let f = format!("/{f}");
                if path.ends_with('/') {
                    f.contains(&inside)
                } else {
                    f.ends_with(&inside)
                }
            });
            if !known {
                out.push(path);
            }
        }
    }
    out
}

/// Câu văn quanh `parts[i]` nói rằng nó chưa có: "chưa có mã nguồn, `a.js`, test", "`a.js` chưa có".
fn said_absent(parts: &[&str], i: usize) -> bool {
    const ABSENT: &[&str] = &[
        "chưa",
        "không có",
        "không tồn tại",
        "không thấy",
        "thiếu",
        "trống",
        "missing",
        "not exist",
        "no ",
    ];
    // Phủ định trải qua dấu phẩy, tới khi câu kết thúc hoặc chuyển ý.
    let mut left = String::new();
    for (n, p) in parts[..i].iter().enumerate() {
        left.push_str(if n % 2 == 0 { p } else { "x" });
    }
    let left = left.to_lowercase();
    let left = [". ", "; ", "| ", ": "]
        .iter()
        .filter_map(|s| left.rfind(s).map(|at| at + s.len()))
        .max()
        .map_or(left.as_str(), |at| &left[at..]);
    let before = ABSENT
        .iter()
        .filter_map(|a| left.rfind(a).map(|at| at + a.len()))
        .max()
        .is_some_and(|at| {
            ![", có ", ", đã ", " nhưng ", ", dùng ", " but "]
                .iter()
                .any(|k| left[at..].contains(k))
        });
    let right = parts.get(i + 1).copied().unwrap_or_default();
    let right = right
        .split(['.', ';', ',', '|', '(', ')'])
        .next()
        .unwrap_or_default()
        .to_lowercase();
    before || ABSENT.iter().any(|a| right.contains(a))
}

/// Đoạn trong backtick là đường dẫn (`src/main.rs`, `index.html:12`, `public/`), không phải tên hàm,
/// lệnh hay tên gói.
fn as_path(code: &str) -> Option<String> {
    const EXT: &[&str] = &[
        "rs", "js", "mjs", "cjs", "ts", "tsx", "jsx", "vue", "svelte", "py", "php", "java", "kt",
        "go", "cs", "rb", "swift", "html", "css", "scss", "json", "toml", "yml", "yaml", "md",
        "sql", "xml", "gradle", "glb", "gltf", "blend", "fbx", "png", "jpg", "svg", "prisma",
    ];
    let code = code.trim().replace('\\', "/");
    if code.is_empty()
        || code.contains("://")
        || code.contains(|c: char| c.is_whitespace() || "*<>{}$()@=|".contains(c))
        || code.starts_with(['/', '~', '.', '-'])
    {
        return None;
    }
    // `file.rs:12` hoặc `file.rs:12-20`
    let path = match code.rsplit_once(':') {
        Some((p, n)) if n.chars().all(|c| c.is_ascii_digit() || c == '-') => p.to_string(),
        Some(_) => return None,
        None => code,
    };
    let folder = path.ends_with('/') && path.len() > 1;
    let file = path
        .rsplit_once('.')
        .is_some_and(|(stem, e)| !stem.is_empty() && EXT.contains(&e.to_lowercase().as_str()));
    // `Next.js`, `Three.js` là tên thư viện, không phải file.
    let library = !path.contains('/')
        && path.to_lowercase().ends_with(".js")
        && path.starts_with(char::is_uppercase);
    ((folder || file) && !library).then_some(path)
}

/// Những điều còn thiếu trong file kế hoạch; rỗng = đạt.
pub fn problems(root: &Path, path: &str) -> Vec<String> {
    let Some(text) = safe_join(root, path).and_then(|p| fs::read(p).ok()) else {
        return vec![format!("chưa có file {path}")];
    };
    let text = String::from_utf8_lossy(&text).replace("\r\n", "\n");
    if text.trim().is_empty() {
        return vec![format!("{path} còn trống")];
    }
    let mut out = Vec::new();
    let all = headings(&text);
    let mut used: Vec<usize> = Vec::new();
    for s in SECTIONS {
        let hit = all
            .iter()
            .enumerate()
            .find(|(i, h)| !used.contains(i) && s.keys.iter().any(|k| h.title.contains(k)));
        let Some((i, h)) = hit else {
            out.push(format!("thiếu mục \"{}\"", s.title));
            continue;
        };
        used.push(i);
        let size: usize = h
            .body
            .iter()
            .map(|l| l.chars().filter(|c| c.is_alphanumeric()).count())
            .sum();
        if size < 20 {
            out.push(format!("mục \"{}\" còn trống", s.title));
        } else if s.title == TASKS {
            check_tasks(&h.body, &mut out);
        } else if s.title == "Hiện trạng" {
            let missing = unknown_paths(root, &h.body);
            if !missing.is_empty() {
                out.push(format!(
                    "mục \"Hiện trạng\" nêu đường dẫn không có trong project: {}",
                    missing.join(", ")
                ));
            }
        }
    }
    let left: Vec<String> = prose(&text)
        .iter()
        .enumerate()
        .filter(|(_, l)| placeholder(l))
        .map(|(i, _)| (i + 1).to_string())
        .take(6)
        .collect();
    if !left.is_empty() {
        out.push(format!("còn chữ mẫu chưa điền ở dòng {}", left.join(", ")));
    }
    out
}

/// So với lúc bắt đầu: file kế hoạch phải được ghi, và không file nào khác được đổi.
pub fn side_effects(before: &BTreeMap<String, String>, root: &Path, path: &str) -> Vec<String> {
    let now = fingerprint::files(root);
    let is_plan = |f: &str| f.eq_ignore_ascii_case(path);
    let hash =
        |m: &BTreeMap<String, String>| m.iter().find(|(f, _)| is_plan(f)).map(|(_, h)| h.clone());
    let mut out = Vec::new();
    if hash(before).is_some() && hash(before) == hash(&now) {
        out.push(format!("{path} chưa thay đổi so với lúc bắt đầu"));
    }
    let mut changed: Vec<&str> = now
        .iter()
        .filter(|(f, h)| before.get(*f) != Some(h))
        .map(|(f, _)| f.as_str())
        .chain(
            before
                .keys()
                .filter(|f| !now.contains_key(*f))
                .map(String::as_str),
        )
        .filter(|f| !is_plan(f))
        .collect();
    changed.sort_unstable();
    if !changed.is_empty() {
        let shown = changed[..changed.len().min(5)].join(", ");
        out.push(format!(
            "chỉ được ghi {path} nhưng {} file khác đã đổi: {shown}. Nếu bạn sửa thì trả chúng về như cũ; nếu người dùng tự sửa thì chạy lại `pxh engine plan`",
            changed.len()
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::testdir::TempDir;

    fn only(p: &str) -> Option<bool> {
        requested(p).map(|r| r.only)
    }

    #[test]
    fn recognises_a_request_for_the_file() {
        for p in [
            "Tạo file Plan.md cho project",
            "Lập kế hoạch cho website bán hàng mới, đề xuất cấu trúc source và ghi ra file Plan.md",
            "Lập kế hoạch nâng cấp hệ thống vào Plan.md",
            "Phân tích project rồi viết Plan.md",
            "cập nhật docs/PLAN.md",
            "Write a plan to Plan.md then stop",
            "cho tôi file Plan.md",
            "Tạo Plan.md để thêm đăng nhập",
            "Tạo Plan.md rồi dừng lại chờ tôi duyệt",
            "Tạo Plan.md trong đó có mục tiêu và cách kiểm tra",
        ] {
            assert_eq!(only(p), Some(true), "{p}");
        }
        for p in [
            "Tạo website bán hàng và ghi kế hoạch ra Plan.md",
            "Tạo Plan.md rồi triển khai luôn",
            "Tạo Plan.md, sau đó sửa code theo nó",
        ] {
            assert_eq!(only(p), Some(false), "{p}");
        }
        for p in [
            "Làm theo Plan.md",
            "Đọc Plan.md và làm việc P1",
            "Thêm tính năng tạo Plan.md vào pxh",
            "Sửa lỗi khi tạo Plan.md",
            "đừng tạo Plan.md",
            "không cần tạo Plan.md, sửa lỗi đăng nhập",
            "đã có thể tạo ra file Plan.md chưa?",
            "tạo ../Plan.md",
            "tạo kế hoạch",
        ] {
            assert_eq!(only(p), None, "{p}");
        }
        assert_eq!(
            requested("cập nhật docs/PLAN.md").unwrap().path,
            "docs/PLAN.md"
        );
    }

    const GOOD: &str = "# Kế hoạch mở rộng shop

## Mục tiêu
Khách đặt hàng được trên điện thoại, không làm thanh toán thẻ.

## Hiện trạng
Có trang tĩnh `src/index.html`, dùng `Three.js` và `npm test`. Chưa có `src/api.js`.

## Cấu trúc đề xuất
Tách giao diện khỏi dữ liệu vì sẽ có thêm màn hình.
```
src/
  # giao diện
  ui/
  ...
```

## Hướng mở rộng
Thêm kênh bán thứ hai; chưa làm lớp trừu tượng cho việc này.

## Việc theo thứ tự ưu tiên
| Ưu tiên | Việc | Phụ thuộc | Cách kiểm tra |
| --- | --- | --- | --- |
| P1 | Tách giao diện | - | `npm test` pass |
| P2 | Trang đặt hàng | P1 | Mở trang, đặt thử một đơn |
";

    fn project(plan: &str) -> TempDir {
        let d = TempDir::new("plandoc");
        fs::create_dir_all(d.join("src")).unwrap();
        fs::write(d.join("src/index.html"), "x").unwrap();
        fs::write(d.join("Plan.md"), plan).unwrap();
        d
    }

    #[test]
    fn a_filled_plan_passes_and_gaps_are_named() {
        assert_eq!(problems(&project(GOOD), "Plan.md"), Vec::<String>::new());
        assert_eq!(
            problems(&project(&GOOD.replace('\n', "\r\n")), "Plan.md"),
            Vec::<String>::new()
        );
        let bad = |from: &str, to: &str| {
            assert!(GOOD.contains(from), "{from}");
            problems(&project(&GOOD.replace(from, to)), "Plan.md").join("; ")
        };
        assert!(bad("## Hướng mở rộng", "## Khác").contains("Hướng mở rộng"));
        assert!(bad("`npm test` pass", "-").contains("việc thứ 1 chưa có cách kiểm tra"));
        assert!(bad("| P1 |", "| P3 |").contains("sắp lại"));
        assert!(bad("| P1 |", "| sớm |").contains("mức ưu tiên"));
        assert!(bad("Tách giao diện", "TBD").contains("chữ mẫu"));
        assert!(bad("src/index.html", "src/app.html").contains("src/app.html"));
        assert!(bad("Cách kiểm tra", "Ghi chú").contains("Cách kiểm tra"));
        assert!(bad(
            "Khách đặt hàng được trên điện thoại, không làm thanh toán thẻ.",
            ""
        )
        .contains("\"Mục tiêu\" còn trống"));
    }

    #[test]
    fn files_said_to_be_absent_are_not_looked_up() {
        let d = project("x");
        let missing = |line: &str| unknown_paths(&d, &[line]).join(",");
        for line in [
            "Chưa có mã nguồn, `package.json`, Three.js hay `tests/`.",
            "Có `src/index.html` nhưng thiếu `src/api.js`",
            "`src/api.js` chưa được viết",
            "Dùng `Next.js`, chạy `npm test`, gọi `app.use()`, xem `https://a.b/c.js`",
        ] {
            assert_eq!(missing(line), "", "{line}");
        }
        assert_eq!(missing("Chưa có test, có sẵn `src/api.js`"), "src/api.js");
        assert_eq!(missing("Chưa có test. Mã ở `lib/a.js:12`"), "lib/a.js");
        assert_eq!(missing("Trang chính là `index.html`"), "");
    }

    #[test]
    fn the_skeleton_itself_is_rejected() {
        let p = problems(&project(skeleton()), "Plan.md").join("; ");
        assert!(p.contains("chữ mẫu"), "{p}");
        assert!(problems(&project("  \n"), "Plan.md")[0].contains("còn trống"));
        assert!(problems(&project(""), "Khac.md")[0].contains("chưa có file"));
    }

    #[test]
    fn a_todo_app_is_not_a_placeholder() {
        assert!(!placeholder("Ứng dụng Todo: thêm, sửa, xóa việc"));
        assert!(!placeholder("Trạng thái TODO và DONE của mỗi thẻ..."));
        assert!(placeholder("- TODO"));
        assert!(placeholder("| P1 | ... |"));
    }

    #[test]
    fn other_changes_are_reported() {
        let d = project("cũ");
        let before = fingerprint::files(&d);
        assert!(side_effects(&before, &d, "Plan.md")[0].contains("chưa thay đổi"));
        fs::write(d.join("Plan.md"), GOOD).unwrap();
        assert!(side_effects(&before, &d, "Plan.md").is_empty());
        fs::write(d.join("src/index.html"), "y").unwrap();
        fs::write(d.join("src/new.js"), "y").unwrap();
        let p = side_effects(&before, &d, "Plan.md").join("");
        assert!(p.contains("2 file khác") && p.contains("src/new.js"), "{p}");
    }
}
