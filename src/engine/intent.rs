//! Phân loại intent có chấm điểm (deterministic, không gọi model).

use serde::Serialize;

use crate::engine::plan_doc;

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
    /// false khi prompt không chứa từ khóa intent nào: `Ask` chỉ là mặc định an toàn (read-only),
    /// không phải kết luận của bộ phân loại.
    pub recognized: bool,
    /// Đề nói về cấu trúc source, khả năng mở rộng hoặc dựng project mới.
    pub structural: bool,
    /// Người dùng yêu cầu ghi kế hoạch ra file này (đường dẫn như trong đề).
    pub plan_file: Option<String>,
}

/// Cảnh báo hiển thị khi `recognized == false`.
pub const UNRECOGNIZED_WARNING: &str = "Không nhận diện được intent từ prompt; mặc định Ask/Read-Only (sẽ KHÔNG có bước ghi). Nếu cần sửa code, viết lại prompt với động từ rõ ràng: tạo/thêm/sửa/xóa/cập nhật hoặc fix/add/implement/remove.";

/// Mở đầu của một yêu cầu tính năng không dùng động từ có trong `INTENTS`. Chỉ xét ở đầu câu, vì ở giữa
/// câu chúng thường là mô tả.
const REQUESTS: &[&str] = &[
    "làm",
    "mở rộng",
    "tôi muốn",
    "mình muốn",
    "tôi cần",
    "mình cần",
    "cho",
    "tăng",
    "giảm",
    "gộp",
    "tách",
    "di chuyển",
    "đưa",
    "chỉnh",
    "điều chỉnh",
    "đặt",
    "đảm bảo",
    "tự động",
    "extend",
    "let",
    "make",
    "i want",
    "i need",
    "i'd like",
    "we need",
    "expose",
    "accept",
    "handle",
    "ensure",
    "increase",
    "reduce",
    "split",
    "merge",
    "move",
    "turn",
    "write",
    "provide",
    "use",
    "change",
    "switch",
    "convert",
    "dùng",
    "sử dụng",
    "auto",
    "encode",
    "encrypt",
    "compress",
    "hide",
    "mã hóa",
    "mã hoá",
    "ma hoa",
    "nén",
    "giấu",
    "đóng gói",
    "đừng hiện",
    "đừng hiển thị",
    "đừng để",
    "không hiện",
];
/// Các mở đầu đủ rõ để thắng cả từ khóa read-only phía sau ("cho phép người dùng kiểm tra đơn hàng").
const CLEAR_REQUESTS: &[&str] = &[
    "cho phép",
    "làm cho",
    "bật",
    "tắt",
    "ẩn",
    "allow",
    "enable",
    "disable",
];
/// Đi ngay sau phần mở đầu thì là muốn biết, không phải muốn sửa ("tôi muốn hiểu", "cho tôi xem").
const WANT_TO_KNOW: &[&str] = &[
    "biết",
    "hiểu",
    "hỏi",
    "xem",
    "sao",
    "rõ",
    "gì",
    "thế",
    "know",
    "understand",
    "see",
    "learn",
    "ask",
    "me",
    "sense",
];

#[derive(PartialEq)]
enum Request {
    None,
    Likely,
    Clear,
}

fn feature_request(lower: &str) -> Request {
    let mut s = lower;
    for polite in [
        "hãy ",
        "giúp tôi ",
        "giúp mình ",
        "giúp ",
        "nhờ bạn ",
        "bạn hãy ",
        "please ",
        "can you ",
        "could you ",
    ] {
        s = s.strip_prefix(polite).unwrap_or(s).trim_start();
    }
    let end = s.trim_end_matches(['.', '!', ' ']);
    if end.ends_with('?')
        || [" không", " chưa", " ko", " gì", " sao"]
            .iter()
            .any(|q| end.ends_with(q))
    {
        return Request::None;
    }
    let after = |list: &[&str]| {
        list.iter()
            .filter_map(|k| s.strip_prefix(k))
            .find(|r| r.starts_with(' '))
    };
    // "hiện" đứng một mình thường là "hiện tại"; chỉ khi có lời nhờ hay "hãy" đứng trước mới chắc là
    // bảo làm. Nói "cho tôi" là muốn xem, không phải sửa game.
    let show = || {
        if s.len() == lower.len() {
            return None;
        }
        let r = ["hiện", "hiển thị"]
            .iter()
            .find_map(|k| s.strip_prefix(k))?;
        let not_work = ["cho tôi", "cho mình", "tôi xem"]
            .iter()
            .any(|w| r.contains(w))
            || [" tại ", " nay ", " giờ ", " đang "]
                .iter()
                .any(|w| r.starts_with(w));
        (r.starts_with(' ') && !not_work).then_some(r)
    };
    let (rest, found) = match (after(CLEAR_REQUESTS), after(REQUESTS).or_else(show)) {
        (Some(r), _) => (r, Request::Clear),
        (None, Some(r)) => (r, Request::Likely),
        (None, None) => return Request::None,
    };
    let asks = tokenize(rest)
        .iter()
        .take(2)
        .any(|w| WANT_TO_KNOW.contains(&w.as_str()));
    if asks || rest.trim().is_empty() {
        Request::None
    } else {
        found
    }
}

/// Động từ mở đầu nói rõ là phải làm ra thứ gì đó: các từ "kiểm tra", "kế hoạch" ở giữa câu chỉ mô tả
/// thứ cần làm ("thêm kiểm tra email", "tạo trang quản lý kế hoạch").
const BUILD_OPENERS: &[&str] = &[
    "thêm",
    "bổ sung",
    "tạo",
    "xây dựng",
    "viết",
    "dựng",
    "triển khai",
    "tích hợp",
    "nâng cấp",
    "add",
    "create",
    "implement",
    "build",
    "them",
    "bo sung",
    "tao",
];
/// Thứ được tạo ra chính là kế hoạch hay bản đánh giá: không phải viết code.
const PAPERWORK: &[&str] = &[
    "kế hoạch",
    "plan",
    "roadmap",
    "lộ trình",
    "thiết kế",
    "kiến trúc",
    "architecture",
    "bản đánh giá",
    "báo cáo",
    "review",
    "ke hoach",
];

/// "Thiết kế trang chủ", "redesign website": phải làm ra trang, không phải viết tài liệu thiết kế.
fn asks_for_a_page(s: &str) -> bool {
    let opens = ["thiết kế ", "thiet ke ", "design ", "redesign ", "revamp "]
        .iter()
        .any(|v| s.starts_with(v));
    let words = format!(" {} ", tokenize(s).join(" "));
    let on_paper = [
        "kế hoạch",
        "ke hoach",
        "phương án",
        "đề xuất",
        "ý tưởng",
        "tài liệu",
        "plan",
        "proposal",
    ]
    .iter()
    .any(|k| words.contains(&format!(" {k} ")));
    opens && !on_paper && crate::services::web_design::is_design_work(s)
}

fn opens_with_build(lower: &str) -> bool {
    let s = lower
        .trim_start_matches("hãy ")
        .trim_start_matches("giúp tôi ")
        .trim_start_matches("please ");
    let asks = s.trim_end().ends_with('?')
        || [" không", " chưa"]
            .iter()
            .any(|q| s.trim_end().ends_with(q));
    if !asks && asks_for_a_page(s) {
        return true;
    }
    let Some(rest) = BUILD_OPENERS
        .iter()
        .filter_map(|k| s.strip_prefix(k))
        .find(|r| r.starts_with(' '))
    else {
        return false;
    };
    let object: Vec<&str> = rest.split_whitespace().take(3).collect();
    let object = format!(" {} ", object.join(" "));
    !asks && !PAPERWORK.iter().any(|k| object.contains(&format!(" {k} ")))
}

/// "Check project này, export skills đưa vào repo": xem chỉ là bước đầu, vế sau mới là việc phải làm.
fn works_after_looking(lower: &str) -> bool {
    let text = [" rồi ", " sau đó ", "; "]
        .iter()
        .fold(lower.to_string(), |s, k| s.replace(k, ", "));
    let moves = |s: &str| {
        let verb = ["export ", "xuất ", "đưa ", "chép ", "bỏ ", "chuyển "]
            .iter()
            .any(|v| s.starts_with(v));
        verb && [" vào ", " sang "].iter().any(|k| s.contains(k)) && !asks(s)
    };
    text.split(", ")
        .skip(1)
        .map(str::trim)
        .any(|s| moves(s) || opens_with_build(s))
}

/// "Tạo kế hoạch nâng cấp hệ thống": thứ phải làm ra là kế hoạch, "nâng cấp" chỉ là nội dung của nó.
fn asks_for_a_plan(lower: &str) -> bool {
    let words = tokenize(lower);
    let verbs = ["tạo", "viết", "lập", "soạn", "dựng", "đưa", "cho"];
    words.iter().take(3).enumerate().any(|(i, w)| {
        verbs.contains(&w.as_str())
            && words[i + 1..]
                .iter()
                .find(|w| !matches!(w.as_str(), "một" | "ra" | "bản" | "tôi" | "cho"))
                .is_some_and(|w| w == "kế")
            && lower.contains("kế hoạch")
    }) && !words.iter().any(|w| w == "rồi")
}

/// Đề hỏi về cách tổ chức source, không phải cấu trúc của dữ liệu hay câu lệnh.
fn is_structural(lower: &str) -> bool {
    const PHRASES: &[&str] = &[
        "kiến trúc",
        "architecture",
        "cấu trúc source",
        "cấu trúc project",
        "cấu trúc dự án",
        "cấu trúc thư mục",
        "cấu trúc code",
        "cấu trúc mã nguồn",
        "tổ chức source",
        "tổ chức code",
        "tổ chức thư mục",
        "project structure",
        "folder structure",
        "code structure",
        "dễ mở rộng",
        "khả năng mở rộng",
        "mở rộng về sau",
        "mở rộng sau này",
        "mở rộng lâu dài",
        "scalable",
        "scalability",
        "extensible",
        "project mới",
        "dự án mới",
        "new project",
        "from scratch",
        "từ con số 0",
        "scaffold",
        "dựng khung",
        "cau truc source",
        "kien truc",
        "de mo rong",
        "du an moi",
    ];
    if PHRASES.iter().any(|k| lower.contains(k)) {
        return true;
    }
    // "tạo website bán hàng": sản phẩm mới chưa có source.
    ["tạo", "dựng", "xây dựng", "làm", "create", "build"]
        .iter()
        .filter_map(|v| lower.strip_prefix(v))
        .any(|rest| {
            rest.starts_with(' ')
                && tokenize(rest)
                    .iter()
                    .take(3)
                    .any(|w| matches!(w.as_str(), "website" | "app" | "game" | "dụng"))
        })
}

/// Bỏ tên file khỏi đề khi tìm động từ: `Plan.md`, `workflows/architecture.md` không phải là yêu cầu
/// lập kế hoạch.
fn without_file_names(lower: &str) -> String {
    let is_file = |w: &str| {
        let w = w.trim_matches(|c: char| !c.is_alphanumeric());
        w.rsplit_once('.').is_some_and(|(stem, ext)| {
            !stem.is_empty()
                && (1..=5).contains(&ext.len())
                && ext.chars().all(|c| c.is_ascii_alphanumeric())
                && ext.chars().any(|c| c.is_ascii_alphabetic())
        })
    };
    lower
        .split(' ')
        .filter(|w| !is_file(w))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Mô tả triệu chứng mà không dùng từ nào trong `INTENTS` ("ném QueryException").
const SYMPTOMS: &[&str] = &[
    " ném ",
    " văng ",
    " trả về null",
    " trả về undefined",
    " trả về none",
    " trả về rỗng",
    " trả về nan",
    " throws ",
    " raises ",
    " panics ",
    " cannot ",
    " can not ",
    " can't ",
    " doesn't ",
    " does not ",
    " isn't ",
    " won't ",
    " unable to ",
    " no longer ",
    " unexpectedly ",
    " returns null",
    " returns undefined",
    " returns none",
    " returns nan",
];
/// Mở đầu của câu muốn biết hoặc muốn xem.
const READ_OPENINGS: &[&str] = &[
    "does ",
    "do ",
    "did ",
    "is ",
    "are ",
    "can ",
    "could ",
    "should ",
    "will ",
    "would ",
    "which ",
    "who ",
    "where ",
    "how ",
    "what ",
    "list ",
    "show ",
    "find ",
    "tell ",
    "describe ",
    "summarize ",
    "read ",
    "liệt kê ",
    "tìm ",
    "xem ",
    "đọc ",
    "mô tả ",
    "tóm tắt ",
    "cho tôi ",
    "cho mình ",
    "có phải ",
    "liệu ",
    "tôi ",
    "mình ",
];

/// Câu hỏi hoặc câu muốn biết, muốn xem.
fn asks(s: &str) -> bool {
    let end = s.trim_end_matches(['.', '!', ' ']);
    s.contains('?')
        || [" không", " chưa", " ko", " nào", " gì", " sao"]
            .iter()
            .any(|q| end.ends_with(q))
        || [" nào ", " khi nào", " có phải "]
            .iter()
            .any(|q| s.contains(q))
        || READ_OPENINGS.iter().any(|o| s.starts_with(o))
}

/// "A thay vì B": hoặc là kết quả sai so với mong đợi, hoặc là yêu cầu đổi cách làm.
const CONTRASTS: &[&str] = &[" thay vì ", " instead of ", " rather than "];
/// Động từ kể kết quả của phần mềm, đứng trước "thay vì" và sau chủ ngữ.
const OUTCOMES: &[&str] = &[
    "trả",
    "tạo",
    "mở",
    "hiện",
    "hiển thị",
    "in ra",
    "ghi",
    "lưu",
    "gọi",
    "nhận",
    "lấy",
    "đọc",
    "gửi",
    "chạy",
    "ra",
    "chuyển",
    "tính",
    "chọn",
    "xóa",
    "returns",
    "writes",
    "creates",
    "generates",
    "opens",
    "shows",
    "displays",
    "prints",
    "renders",
    "gives",
    "goes",
    "sends",
    "reads",
    "picks",
    "selects",
    "saves",
    "stores",
    "redirects",
    "calls",
    "uses",
    "runs",
    "produces",
    "outputs",
    "emits",
    "takes",
    "points",
    "resolves",
    "deletes",
    "removes",
    "gets",
    "becomes",
];

/// "nút Lưu mở trang chủ thay vì trang chi tiết": có chủ ngữ rồi mới tới kết quả là báo lỗi. Câu bắt
/// đầu bằng động từ ("dùng Redis thay vì file") là yêu cầu.
fn wrong_outcome(lower: &str) -> bool {
    let s = lower.replace('’', "'");
    let Some(at) = CONTRASTS.iter().filter_map(|c| s.find(c)).min() else {
        return false;
    };
    let ordered = feature_request(&s) != Request::None
        || ["hãy ", "please ", "giúp "]
            .iter()
            .any(|p| s.starts_with(p))
        || INTENTS
            .iter()
            .flat_map(|(_, kws)| *kws)
            .any(|k| s.strip_prefix(k).is_some_and(|r| r.starts_with(' ')));
    if asks(&s) || ordered {
        return false;
    }
    let before = format!(" {} ", s[..at].trim());
    OUTCOMES.iter().any(|v| {
        before
            .find(&format!(" {v} "))
            // Tiếng Anh chia động từ nên không cần chủ ngữ: "returns null instead of []".
            .is_some_and(|i| i > 0 || v.is_ascii() && v.ends_with('s'))
    })
}

/// Yêu cầu đổi cách làm mà động từ không có trong danh sách nào: "cache in Redis instead of files".
fn asks_for_contrast(lower: &str) -> bool {
    let s = lower.strip_prefix("show ").unwrap_or(lower);
    CONTRASTS.iter().any(|c| lower.contains(c)) && !asks(s)
}

/// Câu kể một triệu chứng, không phải câu hỏi: người dùng đang báo lỗi.
fn symptom(lower: &str) -> bool {
    let s = lower.replace('’', "'");
    let end = s.trim_end_matches(['.', '!', ' ']);
    if asks(&s) {
        return false;
    }
    let padded = format!(" {end} ");
    // "không tìm được", "không đọc ra được", "không nhận diện được"
    let words: Vec<&str> = end.split_whitespace().collect();
    let cannot = words.iter().enumerate().any(|(i, w)| {
        *w == "không"
            && words[i + 1..]
                .iter()
                .take(4)
                .any(|n| matches!(*n, "được" | "thấy" | "nổi"))
    });
    cannot || SYMPTOMS.iter().any(|k| padded.contains(k))
}

/// Câu hỏi/giải thích: thắng khi điểm >= điểm của các intent khác (an toàn: read-only).
const ASK_PHRASES: &[&str] = &[
    "giải thích",
    "là gì",
    "tại sao",
    "vì sao",
    "như thế nào",
    "làm sao để",
    "có nên",
    "làm thế nào để",
    "có nghĩa",
    "explain",
    "what is",
    "what are",
    "what does",
    "why",
    "how does",
    "how do",
];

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
            "hỏng",
            "sai",
            "không chạy",
            "không hoạt động",
            "làm mất",
            "biến mất",
            "bị mất",
            "bị thiếu",
            "bị trùng",
            "bị lặp",
            "bị treo",
            "bị nhầm",
            "bị lệch",
            "bị trượt",
            "bị lún",
            "bị lật",
            "bị giật",
            "bị kẹt",
            "bị rách",
            "bị gãy",
            "bị méo",
            "bị xuyên",
            "bị hở",
            "không hiển thị",
            "không được đọc",
            "incorrect",
            "disappear",
            "loses",
            "hangs",
            "broken",
            "wrong",
            "fails",
            "failing",
            "loi",
            "sua",
        ],
    ),
    (
        "Review",
        &[
            "review",
            "audit",
            "kiểm tra",
            "đánh giá",
            "check",
            "xem lại",
            "rà soát",
        ],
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
            "thêm",
            "bổ sung",
            "cài đặt",
            "triển khai",
            "cập nhật",
            "hỗ trợ",
            "tích hợp",
            "cải thiện",
            "tối ưu",
            "chuyển",
            "đổi",
            "thay",
            "xóa",
            "dọn",
            "loại bỏ",
            "update",
            "remove",
            "delete",
            "rename",
            "migrate",
            "optimize",
            "improve",
            "integrate",
            "modify",
            "replace",
            "support",
            "tao",
            "bo sung",
            "cai dat",
            "trien khai",
            "cap nhat",
            "xoa",
        ],
    ),
    (
        "Analyze",
        &[
            "analyze",
            "analyse",
            "phân tích",
            "inspect",
            "khảo sát",
            "tìm hiểu",
            "so sánh",
        ],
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
    (
        "database",
        &[
            "database",
            "db",
            "sql",
            "mysql",
            "postgres",
            "sqlite",
            "mongodb",
            "prisma",
            "cơ sở dữ liệu",
            "csdl",
            "co so du lieu",
        ],
    ),
    (
        "security",
        &[
            "security",
            "auth",
            "bảo mật",
            // Model nhỏ hay viết lại đề bài không dấu.
            "bao mat",
            "lỗ hổng",
            "lo hong",
            "vulnerability",
            "xss",
            "csrf",
            "secret",
            "credential",
        ],
    ),
    ("android", &["android", "gradle", "compose"]),
    ("game_3d", &["game", "three.js", "threejs", "3d", "blender"]),
];

/// "schema" và "migration" còn chỉ JSON schema, schema validate, hướng dẫn nâng cấp...: chỉ nói về
/// database khi đi cùng một từ trong `DB_CONTEXT` hoặc cùng nhau.
const DB_HINTS: &[&str] = &["schema", "migration"];
const DB_CONTEXT: &[&str] = &[
    "bảng",
    "cột",
    "table",
    "column",
    "khóa ngoại",
    "khoá ngoại",
    "foreign key",
    "rollback",
    "chạy migration",
    "tạo migration",
    "viết migration",
    "thêm migration",
    "run migration",
    "create migration",
    "add migration",
    "write migration",
];

fn about_database(lower: &str, tokens: &[String]) -> bool {
    let hints = DB_HINTS.iter().filter(|k| hits(lower, tokens, k)).count();
    hints == DB_HINTS.len() || (hints > 0 && DB_CONTEXT.iter().any(|k| hits(lower, tokens, k)))
}

fn tokenize(lower: &str) -> Vec<String> {
    lower
        .split(|c: char| !(c.is_alphanumeric() || c == '.'))
        .map(|w| w.trim_matches('.').to_string())
        .filter(|w| !w.is_empty())
        .collect()
}

/// Từ đơn (toàn chữ/số, kể cả tiếng Việt có dấu) khớp theo token, hoặc theo tiền tố khi là ASCII dài
/// ≥5 (vd. "implementing"). Cụm từ/ký tự đặc biệt khớp theo substring. Tránh "add" khớp "address"
/// và "thêm" khớp bên trong từ khác.
fn hits(lower: &str, tokens: &[String], kw: &str) -> bool {
    let plain = kw.chars().all(|c| c.is_alphanumeric());
    if !plain {
        return lower.contains(kw);
    }
    let prefix_ok = kw.is_ascii() && kw.len() >= 5;
    tokens
        .iter()
        .any(|t| t == kw || (prefix_ok && t.starts_with(kw)))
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

/// Số dòng dạng gạch đầu dòng hoặc đánh số.
fn list_items(lower: &str) -> usize {
    lower
        .lines()
        .filter(|l| {
            let t = l.trim_start();
            t.starts_with("- ")
                || t.starts_with("* ")
                || t.chars().next().is_some_and(|ch| ch.is_ascii_digit())
        })
        .count()
}

/// Một lỗi đơn lẻ, đủ để đi quy trình ngắn. Không dùng `complexity`: nó tăng theo độ dài, dấu phẩy
/// và chữ "và", nên lỗi càng được mô tả rõ càng bị coi là lớn.
fn is_single_bug(lower: &str, tokens: &[String]) -> bool {
    list_items(lower) < 2 && tokens.len() <= 200
}

fn complexity(lower: &str, tokens: &[String], domain_count: usize) -> u8 {
    let mut c = 1usize;
    c += tokens.len() / 25; // độ dài
    c += lower.matches(" và ").count()
        + lower.matches(" and ").count()
        + lower.matches(',').count() / 2;
    c += list_items(lower);
    c += domain_count.saturating_sub(1) * 2;
    c.min(10) as u8
}

/// "Đồng ý, làm tiếp phần hình": lời đồng ý ở đầu câu không phải là việc được giao.
fn after_agreement(lower: &str) -> &str {
    let Some((head, rest)) = lower.split_once(',') else {
        return lower;
    };
    let words = tokenize(head);
    let has = |list: &[&str]| words.iter().any(|w| list.contains(&w.as_str()));
    let agrees = has(&["ok", "oke", "okay", "ừ", "duyệt", "yes"])
        || ["đồng ý", "được rồi", "dong y", "duoc roi"]
            .iter()
            .any(|a| words.join(" ").contains(a));
    if agrees && words.len() <= 5 && !has(&["không", "chưa", "not"]) && !rest.trim().is_empty() {
        rest.trim()
    } else {
        lower
    }
}

pub fn classify(prompt: &str, project_type: &str) -> Classification {
    let lower = prompt.trim().to_lowercase();
    let lower = after_agreement(&lower).to_string();
    let tokens = tokenize(&lower);

    // "thay vì" không phải động từ "thay".
    let verbs = without_file_names(&lower).replace("thay vì", " ");
    let scores = score_table(&verbs, &tokenize(&verbs), INTENTS);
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

    let ask_score = ASK_PHRASES
        .iter()
        .filter(|k| hits(&lower, &tokens, k))
        .count();
    let request = feature_request(&lower);
    let plan = plan_doc::requested(prompt);
    let (intent, confidence, recognized) = if lower.is_empty() {
        ("Analyze", 0.5, true)
    } else if plan.as_ref().is_some_and(|p| p.only) {
        ("Plan", 0.9, true)
    } else if best.0 == "Build" && asks_for_a_plan(&lower) {
        ("Plan", 0.7, true)
    } else if ask_score > 0 && ask_score >= best.1 {
        ("Ask", (0.5 + 0.1 * ask_score as f32).min(0.9), true)
    } else if ask_score == 0 && (best.1 == 0 || best.0 == "Build") && wrong_outcome(&lower) {
        ("Debug", 0.6, true)
    } else if ask_score == 0
        && (best.1 == 0 || !matches!(best.0, "Debug" | "Build"))
        && (opens_with_build(&lower)
            || matches!(best.0, "Review" | "Analyze") && works_after_looking(&lower))
    {
        ("Build", 0.7, true)
    } else if ask_score == 0
        && request != Request::None
        && (best.1 == 0 || request == Request::Clear && !matches!(best.0, "Debug" | "Build"))
    {
        ("Build", 0.6, true)
    } else if best.1 == 0 && ask_score == 0 && symptom(&lower) {
        ("Debug", 0.6, true)
    } else if best.1 == 0 && ask_score == 0 && asks_for_contrast(&lower) {
        ("Build", 0.6, true)
    } else if best.1 == 0 {
        ("Ask", 0.3, false)
    } else {
        (
            best.0,
            (0.5 + 0.5 * (best.1 - second) as f32 / best.1 as f32).min(1.0),
            true,
        )
    };

    // Đường dẫn URL trong ví dụ (`/api/users`, `https://...`) không nói lên lĩnh vực của task.
    let prose: String = lower
        .split_whitespace()
        .filter(|w| {
            let w = w.trim_start_matches(['"', '\'', '`', '(', '[']);
            !(w.starts_with('/') || w.contains("://"))
        })
        .collect::<Vec<_>>()
        .join(" ");
    let words = tokenize(&prose);
    let database = about_database(&prose, &words);
    let domains: Vec<&'static str> = score_table(&prose, &words, DOMAINS)
        .into_iter()
        .filter(|(n, s)| *s > 0 || (*n == "database" && database))
        // Dự án Java dùng Gradle: riêng từ "gradle" không nói lên là Android.
        .filter(|(n, s)| {
            !(*n == "android" && *s == 1 && project_type == "app" && hits(&prose, &words, "gradle"))
        })
        .map(|(n, _)| n)
        .collect();
    let complexity = complexity(&lower, &tokens, domains.len());

    let is_specialized = project_type == "android" || project_type == "game" || !domains.is_empty();
    // Lỗi đơn lẻ ở lĩnh vực khó hoàn tác hoặc không kiểm được bằng test thường vẫn đi đủ bước.
    let risky = matches!(project_type, "android" | "game")
        || domains
            .iter()
            .any(|d| matches!(*d, "security" | "database" | "android" | "game_3d"));
    let level = if plan.as_ref().is_some_and(|p| p.only) {
        "plan"
    } else if intent == "Debug" && !risky && is_single_bug(&lower, &tokens) {
        "fix"
    } else if is_specialized {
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
        recognized,
        // Sửa một lỗi thì không bàn lại kiến trúc.
        structural: intent != "Debug" && is_structural(&lower),
        plan_file: plan.map(|p| p.path),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_opening_verb_decides_over_words_in_the_middle() {
        let intent = |p: &str| classify(p, "tools").intent;
        for p in [
            "Thêm vào pxh bốn tính năng: kiểm tra file kế hoạch, báo môi trường còn thiếu",
            "Thêm kiểm tra email cho form đăng ký",
            "Them nhac viec theo ngay cho todo app",
            "Tạo trang quản lý kế hoạch, đánh giá nhân viên",
            "add a screen to review and audit orders",
            "Thêm tính năng tạo Plan.md vào pxh, theo workflows/architecture.md",
        ] {
            assert_eq!(intent(p), "Build", "{p}");
        }
        for p in [
            "Tạo kế hoạch nâng cấp hệ thống",
            "lập một kế hoạch để thêm đăng nhập và cập nhật giao diện",
            "viết kế hoạch và kiến trúc cho dự án",
            "create a roadmap and architecture",
        ] {
            assert_eq!(intent(p), "Plan", "{p}");
        }
        assert_eq!(intent("kiểm tra workflows/adaptive.json"), "Review");
        assert_eq!(intent("Làm theo Plan.md"), "Build");
    }

    #[test]
    fn designing_a_page_means_making_it() {
        let intent = |p: &str| classify(p, "website").intent;
        for p in [
            "thiết kế lại trang chủ cho đẹp hơn",
            "hãy thiết kế website bán hoa",
            "thiet ke trang chu moi cho tiem banh",
            "redesign website này",
            "design a landing page for my cafe",
            "thiết kế giao diện dashboard",
        ] {
            assert_eq!(intent(p), "Build", "{p}");
        }
        for p in [
            "thiết kế database cho cửa hàng",
            "thiết kế kiến trúc hệ thống",
            "thiết kế trang chủ, đưa phương án trước",
            "lập kế hoạch thiết kế lại trang chủ",
        ] {
            assert_eq!(intent(p), "Plan", "{p}");
        }
        assert_eq!(intent("có nên thiết kế lại trang chủ không?"), "Ask");
    }

    #[test]
    fn a_plan_file_is_its_own_read_only_level() {
        let c = classify(
            "Lập kế hoạch cho game 3D mới, đề xuất cấu trúc source, ghi ra Plan.md",
            "tools",
        );
        assert_eq!((c.intent, c.level, c.read_only), ("Plan", "plan", true));
        assert_eq!(c.plan_file.as_deref(), Some("Plan.md"));
        let c = classify("Tạo website bán hàng và ghi kế hoạch ra Plan.md", "tools");
        assert!(!c.read_only && c.level != "plan" && c.plan_file.is_some());
    }

    #[test]
    fn structure_questions_are_recognised() {
        let is = |p: &str| classify(p, "tools").structural;
        for p in [
            "Phân tích kiến trúc project",
            "đề xuất cấu trúc source tốt nhất",
            "tách module cho dễ mở rộng",
            "Tạo website bán hàng bằng Next.js",
            "làm một game đua xe",
        ] {
            assert!(is(p), "{p}");
        }
        for p in [
            "sửa lỗi kiến trúc plugin nạp sai",
            "thêm cấu trúc dữ liệu cây",
            "mở rộng hàm chunked nhận step",
            "thêm nút vào app",
        ] {
            assert!(!is(p), "{p}");
        }
    }

    #[test]
    fn url_paths_are_not_domains() {
        let c = classify(
            "withBase nhận nhầm: base /api nhưng url `/api/auth` sai",
            "tools",
        );
        assert!(c.domains.is_empty(), "{:?}", c.domains);
        assert_eq!(
            classify("sửa lỗi api đăng nhập", "tools").domains,
            ["backend"]
        );
        assert_eq!(classify("sửa ui/ux trang chủ", "tools").domains, ["ui_ux"]);
    }

    #[test]
    fn schema_alone_is_not_a_database() {
        let db = |p: &str| classify(p, "tools").domains.contains(&"database");
        for p in [
            "Fix intersect schema to infer correct types",
            "Sửa lỗi GraphQL schema thiếu field",
            "Fix JSON schema validation for nested arrays",
            "Fix migration guide link",
            "Khi bọc schema bằng cache thì path của issue bị dài thêm",
        ] {
            assert!(!db(p), "{p}");
        }
        for p in [
            "Sửa lỗi bảng users thiếu cột email trong schema",
            "chạy migration cho users",
            "add a column to the users schema",
            "fix schema migrations",
            "Fix SQL injection in query builder",
            "tối ưu database",
            "sửa lỗi kết nối PostgreSQL",
        ] {
            assert!(db(p), "{p}");
        }
    }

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
    fn only_small_ordinary_bugs_take_the_short_plan() {
        for p in [
            "sửa lỗi crash khi mở file",
            // Mô tả kỹ một lỗi không làm nó thành việc lớn.
            "Sửa lỗi: hàm cắt link làm mất dấu ngoặc cuối, ví dụ f(a(b)) còn f(a(b. Đúng phải: chỉ bỏ dấu ngoặc khi ngoặc đóng nhiều hơn ngoặc mở, dấu câu vẫn bị bỏ như cũ, và link dài vẫn phải xử lý nhanh, không chậm đi.",
        ] {
            assert_eq!(classify(p, "tools").level, "fix", "{p}");
        }
        // Lĩnh vực rủi ro và lỗi nhiều phần vẫn đi đủ bước.
        for p in [
            "sửa lỗi bảo mật khi đăng nhập",
            "Sua loi bao mat: nonce khong duoc escape HTML",
            "sua loi xss trong o binh luan",
            "sua loi ket noi co so du lieu",
            "sửa các lỗi sau:\n- mở file bị crash\n- lưu file mất dấu",
        ] {
            assert_ne!(classify(p, "tools").level, "fix", "{p}");
        }
        assert_ne!(classify("thêm lệnh xuất csv", "tools").level, "fix");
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

    fn check(prompt: &str, intent: &str, read_only: bool) {
        let c = classify(prompt, "tools");
        assert_eq!(c.intent, intent, "prompt: {prompt}");
        assert_eq!(c.read_only, read_only, "prompt: {prompt}");
        assert!(c.recognized, "prompt: {prompt}");
    }

    #[test]
    fn vietnamese_build_verbs_are_recognized() {
        for p in [
            "thêm hàm truncate(str, n) vào src/strutil.js",
            "bổ sung validate cho form đăng ký",
            "cài đặt thư viện dayjs",
            "triển khai cache cho API",
            "cập nhật README",
            "hỗ trợ tiếng Việt có dấu",
            "tích hợp thanh toán",
            "tối ưu truy vấn",
            "xóa hàm cũ",
            "loại bỏ dependency không dùng",
            "chuyển sang TypeScript",
            "cap nhat tai lieu",
        ] {
            check(p, "Build", false);
        }
    }

    #[test]
    fn vietnamese_debug_and_review_verbs() {
        check("hàm add trả sai kết quả", "Debug", false);
        check("trang đăng nhập bị hỏng", "Debug", false);
        check("app không chạy trên Android", "Debug", false);
        check(
            "List làm mất giá trị undefined: phần tử đã thêm trước đó biến mất",
            "Debug",
            false,
        );
        check("menu bị lặp hai lần", "Debug", false);
        check("the cart loses items after refresh", "Debug", false);
        check(
            "thêm xác nhận trước khi xóa để tránh mất dữ liệu",
            "Build",
            false,
        );
        check("xem lại đoạn code này", "Review", true);
        check("rà soát bảo mật module auth", "Review", true);
        check("tìm hiểu cách module cache hoạt động", "Analyze", true);
    }

    #[test]
    fn questions_win_over_verbs_so_read_only_stays_safe() {
        check("giải thích thêm về hàm main", "Ask", true);
        check("tại sao hàm này bị lỗi", "Ask", true);
        check("explain how to add a route", "Ask", true);
        check("what is the update flow", "Ask", true);
        // Có nhiều động từ ghi hơn câu hỏi thì vẫn là task ghi.
        check("sửa lỗi crash và giải thích nguyên nhân", "Debug", false);
    }

    #[test]
    fn feature_requests_without_a_known_verb_are_build() {
        for p in [
            "Cho phép iter_index nhận start và stop âm, giống list",
            "Làm cho iter_index chạy được với start âm",
            "Mở rộng iter_index cho generator",
            "Tôi muốn iter_index nhận start âm",
            "hãy cho iter_index nhận start âm",
            "Cho phép người dùng kiểm tra đơn hàng",
            "Bật chế độ tối",
            "Allow iter_index to accept negative start",
            "Let iter_index accept negative start",
            "Enable negative indexes",
            "please make the parser faster",
            "I want iter_index to take a key function",
        ] {
            check(p, "Build", false);
        }
    }

    #[test]
    fn describing_a_symptom_is_debug() {
        for p in [
            "select(0, 'name') ném QueryException",
            "Row::select() không tìm được cột theo tên nếu tên đứng sau số thứ tự",
            "parser không nhận ra được dấu phẩy cuối dòng",
            "parse('') trả về null",
            "Row::select throws QueryException for a name after an offset",
            "Row::select() cannot resolve a column name after an offset",
            "when the list is empty, sum() doesn’t return 0",
        ] {
            check(p, "Debug", false);
        }
        for p in [
            "vì sao select() ném QueryException?",
            "khi nào select() ném QueryException",
            "hàm nào ném QueryException",
            "liệt kê các hàm ném QueryException",
            "does select() throw when a column cannot be found",
            "which function throws QueryException",
            "tôi không hiểu được module cache",
            "select() có ném QueryException không",
            "show functions that cannot return",
            "review the code that throws",
        ] {
            assert!(classify(p, "tools").read_only, "{p}");
        }
    }

    #[test]
    fn contrast_is_a_bug_report_or_a_request() {
        for p in [
            "Lệnh X tạo ra file tên là 1 thay vì file mặc định",
            "nút Lưu mở trang chủ thay vì trang chi tiết",
            "generate writes a file named 1 instead of ziggy.d.ts",
            "route() returns the home url instead of the post url",
            "returns null instead of an empty list",
        ] {
            check(p, "Debug", false);
        }
        for p in [
            "dùng Redis thay vì file cho cache",
            "thêm lệnh export tạo file CSV thay vì JSON",
            "use Redis instead of files for the cache",
            "cache in Redis instead of files",
            "show 20 rows instead of 10",
            "hiển thị 20 dòng thay vì 10",
            "change the default port",
        ] {
            check(p, "Build", false);
        }
        for p in [
            "why does route() return the home url instead of the post url",
            "vì sao nút Lưu mở trang chủ thay vì trang chi tiết",
            "is it better to use Redis instead of files",
            "review code trả về null thay vì 0",
            "tôi muốn hiểu khi nào hàm trả về null thay vì 0",
            "có nên dùng Redis thay vì file không",
            "which function returns null instead of throwing",
        ] {
            assert!(classify(p, "tools").read_only, "{p}");
        }
    }

    #[test]
    fn wanting_to_know_stays_read_only() {
        for p in [
            "tôi muốn hiểu module cache",
            "tôi muốn biết iter_index chạy ra sao",
            "cho tôi xem danh sách route",
            "làm sao để chạy project",
            "làm rõ luồng đăng nhập",
            "iter_index có cho phép start âm không",
            "cho phép start âm được không?",
            "let me know the routes",
            "i want to understand the cache",
            "can you allow negative start?",
            "make sense of this module",
            "tôi muốn review code phần auth",
            "tôi cần kế hoạch tách module",
        ] {
            assert!(classify(p, "tools").read_only, "{p}");
        }
    }

    #[test]
    fn single_words_match_whole_tokens_only() {
        // "thêm" không được khớp bên trong từ khác; "add" không khớp "address".
        assert!(!classify("địa chỉ address", "tools").recognized);
        // "them" không dấu trùng đại từ tiếng Anh nên không là từ khóa ở giữa câu; mở đầu câu thì chỉ có
        // thể là "thêm".
        assert_eq!(classify("them ham moi", "tools").intent, "Build");
        assert!(classify("give them time", "tools").read_only);
    }

    #[test]
    fn unrecognized_prompt_defaults_to_read_only_with_warning_flag() {
        let c = classify("hello xyz", "tools");
        assert_eq!(c.intent, "Ask");
        assert!(c.read_only && !c.recognized);
        assert!(c.confidence < 0.5);
        // Prompt rỗng không phải là "không nhận diện được".
        assert!(classify("", "tools").recognized);
    }

    #[test]
    fn things_that_move_or_look_wrong_are_bugs() {
        for p in [
            "chân nhân vật bị trượt khi chạy",
            "tay nhân vật bị lật ngược",
            "hai bàn chân bị lún xuống đất lúc nhảy",
            "áo bị rách sau khi giảm lưới",
        ] {
            let c = classify(p, "game");
            assert_eq!((c.intent, c.read_only), ("Debug", false), "{p}");
        }
        assert!(classify("vì sao chân bị trượt?", "game").read_only);
    }

    #[test]
    fn cleaning_up_is_work_but_asking_about_it_is_not() {
        for p in [
            "dọn máy giúp tôi",
            "hãy dọn CLAUDE-TEMP, TEMP cho máy tính nhẹ",
            "dọn dẹp code trùng lặp",
        ] {
            assert_eq!(classify(p, "tools").intent, "Build", "{p}");
        }
        for p in [
            "sao mở máy chậm thế",
            "làm sao để dọn thư mục Temp?",
            "làm sao để xóa thư mục cũ?",
            "có nên dọn cache npm không?",
        ] {
            assert_eq!(classify(p, "tools").intent, "Ask", "{p}");
        }
    }

    #[test]
    fn looking_first_then_writing_is_work() {
        for p in [
            "hãy check project D:/x/GAME-A này, export skills tốt đưa vào repo giúp tôi để auto chọn giải pháp",
            "review project này rồi export ra skills để bỏ vào repo",
            "kiểm tra module auth, sau đó thêm test cho phần đăng nhập",
            "xem lại README; đưa phần cài đặt vào docs",
        ] {
            let c = classify(p, "tools");
            assert!(!c.read_only, "{p}: {}", c.intent);
        }
        for p in [
            "review code này, export có đúng không",
            "check project này, tạo báo cáo cho tôi",
            "review PR, đừng thêm gì cả",
            "review module auth, chú ý bảo mật",
            "check lại API export dữ liệu",
        ] {
            assert!(classify(p, "tools").read_only, "{p}");
        }
    }

    #[test]
    fn packing_and_hiding_are_work_not_questions() {
        for p in [
            "hãy auto encode files model .glb, files sound .mp3, để mở tab Network không thấy, encode cả name files và đuôi files",
            "encode model .glb khi build",
            "mã hóa tên file âm thanh",
            "nén ảnh trong public",
            "đừng hiện CREDITS trên game",
            "hide the credits screen",
            "hãy hiện CREDITS trong game, lúc nãy gõ nhầm",
            "hãy hiển thị điểm số ở góc màn hình",
            "bạn hãy hiện tên người chơi",
            "Hãy HIỆN bảng xếp hạng.",
            "hãy giúp tôi hiện nút thoát",
            "hãy  hiện mức âm lượng",
        ] {
            let c = classify(p, "game");
            assert_eq!((c.intent, c.read_only), ("Build", false), "{p}");
        }
        for p in [
            "encode là gì?",
            "mã hóa file để làm gì",
            "đừng sửa code, chỉ giải thích giúp tôi",
            "nén ảnh có làm mờ không",
            "hiện tại game dùng model nào",
            "hãy hiện cho tôi danh sách file",
            "hãy hiển thị cấu trúc project cho tôi xem",
            "hãy hiện",
            "hiện nay có bao nhiêu skill",
            "giúp tôi hiện tại game nặng bao nhiêu MB",
            "hãy hiện credits có đúng luật không",
            "hãy hiện tôi xem file nào nặng nhất",
        ] {
            assert!(classify(p, "game").read_only, "{p}");
        }
    }
}
