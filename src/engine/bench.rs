//! Benchmark nhỏ, deterministic. Hai phần:
//!
//! * `run`: đo chính ENGINE trên fixture có đáp án chuẩn (oracle): phân loại intent, context có chứa
//!   file/dòng lỗi không, mức giảm token, verify có phân biệt được fail/pass không. KHÔNG đo chất
//!   lượng của bất kỳ model nào.
//! * `prepare` + `grade`: sinh bài cho agent/model bất kỳ tự làm, rồi chấm bằng test thật. Đây là
//!   cách có số liệu để so sánh model; tool không tự gọi model.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::engine::context::compile;
use crate::engine::intent::classify;
use crate::engine::plan::decompose;
use crate::engine::verify::{run_check, Check};
use crate::error::{PxhError, Result};
use crate::services::engineering::detect_test_runner;

enum Fix {
    Replace {
        file: &'static str,
        old: &'static str,
        new: &'static str,
    },
    Append {
        file: &'static str,
        text: &'static str,
    },
}

struct Fixture {
    id: &'static str,
    prompt: &'static str,
    expected_intent: &'static str,
    expected_recognized: bool,
    files: fn() -> Vec<(String, String)>,
    /// File mà lời giải phải sửa (context phải chứa).
    target: Option<&'static str>,
    /// Chuỗi nằm đúng dòng lỗi (nếu context chỉ trích đoạn thì đoạn phải phủ dòng này).
    marker: Option<&'static str>,
    fix: Option<Fix>,
}

fn s(a: &str, b: &str) -> (String, String) {
    (a.to_string(), b.to_string())
}

fn f_range() -> Vec<(String, String)> {
    vec![
        s("rangeutil.py", "def inclusive_range(start, end):\n    \"\"\"Danh sách số nguyên từ start đến end, gồm cả end.\"\"\"\n    return list(range(start, end))\n\n\ndef total(values):\n    return sum(values)\n"),
        s("test_rangeutil.py", "import unittest\nfrom rangeutil import inclusive_range, total\n\n\nclass T(unittest.TestCase):\n    def test_inclusive(self):\n        self.assertEqual(inclusive_range(1, 3), [1, 2, 3])\n\n    def test_single(self):\n        self.assertEqual(inclusive_range(5, 5), [5])\n\n    def test_total(self):\n        self.assertEqual(total([1, 2]), 3)\n"),
    ]
}

/// File lớn (~600 dòng) để kiểm tra trích đoạn: lỗi nằm sâu giữa file.
fn f_big() -> Vec<(String, String)> {
    let mut b = String::from("\"\"\"Module tính toán hóa đơn (file lớn).\"\"\"\n\n");
    for i in 1..=60 {
        b.push_str(&format!("def helper_{i}(x):\n    \"\"\"Hàm phụ số {i}.\"\"\"\n    total = x * {i}\n    total += {i}\n    return total\n\n"));
    }
    b.push_str("def compute_tax(amount, rate_percent, exempt=False):\n    \"\"\"Thuế = amount * rate_percent / 100, làm tròn xuống. Hàng miễn thuế (exempt) thì thuế = 0.\"\"\"\n    if amount < 0:\n        raise ValueError(\"amount âm\")\n    tax = amount * rate_percent // 10\n    return 0 if exempt else tax\n\n");
    for i in 61..=120 {
        b.push_str(&format!(
            "def helper_{i}(x):\n    \"\"\"Hàm phụ số {i}.\"\"\"\n    return x + {i}\n\n"
        ));
    }
    vec![
        ("billing.py".into(), b),
        s("test_billing.py", "import unittest\nfrom billing import compute_tax\n\n\nclass T(unittest.TestCase):\n    def test_basic(self):\n        self.assertEqual(compute_tax(200, 10), 20)\n\n    def test_exempt(self):\n        self.assertEqual(compute_tax(200, 10, exempt=True), 0)\n\n    def test_negative(self):\n        with self.assertRaises(ValueError):\n            compute_tax(-1, 10)\n"),
    ]
}

/// Hai lớp có phương thức trùng tên trong một file dài; prompt nêu rõ lớp. Mô phỏng ca đã trượt khi thử
/// trên dự án thật: đoạn trích dừng ở lớp đầu, còn lỗi nằm ở lớp sau.
fn f_same_method() -> Vec<(String, String)> {
    let mut b = String::from("\"\"\"Bộ đệm ghi/đọc: write, seek, read.\"\"\"\n");
    let class = |name: &str, count: &str| {
        let mut c = format!("\n\nclass {name}:\n    \"\"\"Bộ đệm {name}: write rồi seek rồi read.\"\"\"\n\n    def __init__(self):\n        self.data = []\n        self.pos = 0\n");
        for i in 0..25 {
            c.push_str(&format!("\n    def helper_{i}(self):\n        \"\"\"write/seek/read phụ {i}.\"\"\"\n        value = self.pos + {i}\n        return value\n"));
        }
        c.push_str(&format!("\n    def write(self, items):\n        self.data.extend(items)\n        self.pos += len(items)\n        return {count}\n\n    def seek(self, pos):\n        self.pos = pos\n        return self.pos\n"));
        c
    };
    b.push_str(&class("ByteBuffer", "len(items)"));
    b.push_str(&class("TextBuffer", "len(self.data)"));
    vec![
        ("buffers.py".into(), b),
        s("test_buffers.py", "import unittest\nfrom buffers import ByteBuffer, TextBuffer\n\n\nclass T(unittest.TestCase):\n    def test_bytes(self):\n        b = ByteBuffer()\n        b.write([1, 2])\n        self.assertEqual(b.write([3]), 1)\n\n    def test_text(self):\n        t = TextBuffer()\n        t.write(['a', 'b'])\n        self.assertEqual(t.write(['c']), 1)\n"),
    ]
}

/// Prompt tiếng Việt có từ ngắn ("con") trùng chuỗi con với `const`/`config` ở hầu hết các file, còn hàm
/// được nêu tên là phương thức JavaScript. Chỉ đo context, không có bước verify.
fn f_vi_js() -> Vec<(String, String)> {
    let mut c = String::from("export class Command {\n");
    for i in 0..200 {
        c.push_str(&format!(
            "  helper{i}(key) {{\n    const value = key;\n    return value;\n  }}\n\n"
        ));
    }
    c.push_str("  resolveSource(key) {\n    let source;\n    this.parents().forEach((cmd) => {\n      if (cmd.sourceOf(key) !== undefined) source = cmd.sourceOf(key);\n    });\n    return source;\n  }\n}\n");
    let mut v = vec![("lib/command.js".to_string(), c)];
    for i in 0..14 {
        v.push((
            format!("tests/config{i}.test.js"),
            "const program = new Command();\nconst config = undefined;\nprogram.option('x');\n"
                .repeat(30),
        ));
    }
    v
}

/// Prompt chỉ mô tả triệu chứng (không nêu tên hàm/file); nhiều file gây nhiễu cùng chủ đề.
fn f_symptom() -> Vec<(String, String)> {
    let mut v = vec![
        s("cart.py", "\"\"\"Giỏ hàng: cộng tiền các mặt hàng rồi áp mã giảm giá.\"\"\"\nfrom coupons import apply_coupon\n\n\ndef cart_total(prices, percent=0):\n    return apply_coupon(sum(prices), percent)\n"),
        s("coupons.py", "\"\"\"Mã giảm giá: áp phần trăm giảm lên tổng tiền, trả về số tiền còn phải trả.\"\"\"\n\n\ndef apply_coupon(total, percent):\n    return total * percent // 100\n"),
        s("test_cart.py", "import unittest\nfrom cart import cart_total\n\n\nclass T(unittest.TestCase):\n    def test_discount(self):\n        self.assertEqual(cart_total([60, 40], 10), 90)\n\n    def test_no_discount(self):\n        self.assertEqual(cart_total([60, 40], 0), 100)\n"),
    ];
    let topics = [
        "kho hàng",
        "vận chuyển hàng",
        "thanh toán tiền",
        "hóa đơn tổng",
        "khách hàng",
        "đơn hàng",
        "báo cáo tiền",
        "thuế hàng",
        "đổi trả hàng",
        "nhà cung cấp hàng",
        "kế toán tiền",
        "khuyến mãi hàng",
    ];
    for (i, t) in topics.iter().enumerate() {
        v.push((format!("mod_{i}.py"), format!("\"\"\"Quản lý {t}: tính tổng và ghi nhận.\"\"\"\n\n\ndef record_{i}(x):\n    return x + {i}\n")));
    }
    v
}

fn f_build() -> Vec<(String, String)> {
    vec![
        s("textutil.py", "def capitalize(s):\n    return s[:1].upper() + s[1:]\n"),
        s("test_textutil.py", "import unittest\nfrom textutil import capitalize, truncate\n\n\nclass T(unittest.TestCase):\n    def test_cap(self):\n        self.assertEqual(capitalize('abc'), 'Abc')\n\n    def test_cut(self):\n        self.assertEqual(truncate('hello world', 8), 'hello...')\n\n    def test_short(self):\n        self.assertEqual(truncate('hi', 8), 'hi')\n"),
    ]
}

fn f_ask() -> Vec<(String, String)> {
    vec![s("config.py", "def parse_config(text):\n    return dict(l.split('=', 1) for l in text.splitlines() if '=' in l)\n")]
}

fn fixtures() -> Vec<Fixture> {
    vec![
        Fixture { id: "debug-off-by-one", prompt: "sửa lỗi: hàm inclusive_range thiếu phần tử cuối, inclusive_range(1, 3) phải ra [1, 2, 3]", expected_intent: "Debug", expected_recognized: true, files: f_range, target: Some("rangeutil.py"), marker: Some("list(range(start, end))"), fix: Some(Fix::Replace { file: "rangeutil.py", old: "list(range(start, end))", new: "list(range(start, end + 1))" }) },
        Fixture { id: "debug-big-file", prompt: "sửa lỗi: hàm compute_tax tính thuế sai, 10% của 200 phải ra 20", expected_intent: "Debug", expected_recognized: true, files: f_big, target: Some("billing.py"), marker: Some("rate_percent // 10"), fix: Some(Fix::Replace { file: "billing.py", old: "amount * rate_percent // 10", new: "amount * rate_percent // 100" }) },
        Fixture { id: "debug-symptom-only", prompt: "sửa lỗi: giỏ hàng áp mã giảm giá xong tổng tiền bị sai, 100 đồng giảm 10% phải còn 90", expected_intent: "Debug", expected_recognized: true, files: f_symptom, target: Some("coupons.py"), marker: Some("total * percent // 100"), fix: Some(Fix::Replace { file: "coupons.py", old: "return total * percent // 100", new: "return total - total * percent // 100" }) },
        Fixture { id: "debug-same-method", prompt: "sửa lỗi: TextBuffer.write trả về tổng số phần tử thay vì số phần tử vừa ghi", expected_intent: "Debug", expected_recognized: true, files: f_same_method, target: Some("buffers.py"), marker: Some("return len(self.data)"), fix: Some(Fix::Replace { file: "buffers.py", old: "return len(self.data)", new: "return len(items)" }) },
        Fixture { id: "context-vi-js", prompt: "sửa lỗi: resolveSource trả về nguồn của lệnh con thay vì undefined khi program đặt giá trị", expected_intent: "Debug", expected_recognized: true, files: f_vi_js, target: Some("lib/command.js"), marker: Some("if (cmd.sourceOf(key)"), fix: None },
        Fixture { id: "build-vi-them", prompt: "thêm hàm truncate(s, n) vào textutil.py: chuỗi dài hơn n thì cắt còn n ký tự và kết thúc bằng '...'", expected_intent: "Build", expected_recognized: true, files: f_build, target: Some("textutil.py"), marker: None, fix: Some(Fix::Append { file: "textutil.py", text: "\n\ndef truncate(s, n):\n    return s if len(s) <= n else s[: n - 3] + '...'\n" }) },
        Fixture { id: "ask-explain", prompt: "giải thích thêm về hàm parse_config làm gì", expected_intent: "Ask", expected_recognized: true, files: f_ask, target: Some("config.py"), marker: None, fix: None },
        Fixture { id: "unrecognized-warns", prompt: "hello xyz", expected_intent: "Ask", expected_recognized: false, files: f_ask, target: None, marker: None, fix: None },
    ]
}

#[derive(Debug, Clone, Serialize)]
pub struct FixtureResult {
    pub id: String,
    pub intent_ok: bool,
    pub plan_ok: bool,
    /// None khi fixture không có file mục tiêu.
    pub recall_ok: Option<bool>,
    /// Đoạn trích (hoặc cả file) phủ dòng lỗi. None khi không có marker.
    pub locus_ok: Option<bool>,
    pub context_tokens: usize,
    pub naive_tokens: usize,
    pub reduction: f32,
    /// verify FAIL trước khi sửa và PASS sau khi áp lời giải chuẩn. None khi không áp dụng/thiếu python.
    pub verify_discriminates: Option<bool>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BenchReport {
    pub fixtures: Vec<FixtureResult>,
    pub intent_accuracy: f32,
    pub recall_rate: f32,
    pub locus_rate: f32,
    pub mean_reduction: f32,
    pub verify_discrimination_rate: f32,
    pub all_passed: bool,
    pub python_available: bool,
}

fn write_files(dir: &Path, files: &[(String, String)]) -> Result<()> {
    fs::create_dir_all(dir)?;
    for (rel, content) in files {
        let p = dir.join(rel);
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(p, content)?;
    }
    Ok(())
}

fn apply_fix(dir: &Path, fix: &Fix) -> Result<()> {
    match fix {
        Fix::Replace { file, old, new } => {
            let p = dir.join(file);
            let c = fs::read_to_string(&p)?;
            if c.matches(old).count() != 1 {
                return Err(PxhError::Validation(format!(
                    "fixture lỗi: '{old}' phải xuất hiện đúng 1 lần trong {file}"
                )));
            }
            fs::write(p, c.replacen(old, new, 1))?;
        }
        Fix::Append { file, text } => {
            let p = dir.join(file);
            let mut c = fs::read_to_string(&p)?;
            c.push_str(text);
            fs::write(p, c)?;
        }
    }
    Ok(())
}

fn has_python() -> bool {
    detect_python_binary().is_some()
}

fn detect_python_binary() -> Option<&'static str> {
    ["python", "python3"].into_iter().find(|c| {
        crate::engine::exec::run_with_timeout(
            c,
            &["--version".to_string()],
            Path::new("."),
            std::time::Duration::from_secs(10),
        )
        .success
    })
}

fn run_fixture(f: &Fixture, root: &Path, python: bool) -> Result<FixtureResult> {
    let dir = root.join(f.id);
    write_files(&dir, &(f.files)())?;
    let mut notes = Vec::new();

    let class = classify(f.prompt, "tools");
    let intent_ok = class.intent == f.expected_intent && class.recognized == f.expected_recognized;
    if !intent_ok {
        notes.push(format!(
            "intent={} recognized={}, kỳ vọng {} / {}",
            class.intent, class.recognized, f.expected_intent, f.expected_recognized
        ));
    }

    // Plan: bước ghi chỉ có khi không read-only; fixture có test thì Verify phải deterministic.
    let tasks = decompose(&class, &dir);
    let has_impl = tasks
        .iter()
        .any(|t| crate::engine::plan::is_write_step(&t.title));
    let mut plan_ok = has_impl == !class.read_only;
    if f.fix.is_some() && python {
        // Quy trình ngắn không có bước Verify riêng: chính bước sửa phải chạy test.
        let det = tasks.iter().any(|t| {
            t.checks == vec![Check::TestRunner]
                && (t.title == "Verify" && t.executor == "deterministic" || class.level == "fix")
        });
        plan_ok &= det;
        if !det {
            notes.push("Không bước nào tự chạy test".into());
        }
    }

    let ctx = compile(f.prompt, &dir, "tools", &class, &[], 6000);
    let item = f
        .target
        .and_then(|t| ctx.items.iter().find(|i| i.kind == "source" && i.name == t));
    let recall_ok = f.target.map(|_| item.is_some());
    if recall_ok == Some(false) {
        notes.push(format!("context thiếu {}", f.target.unwrap_or("")));
    }
    let locus_ok = match (f.target, f.marker, item) {
        (Some(t), Some(m), Some(it)) => {
            let content = fs::read_to_string(dir.join(t))?;
            let line = content.lines().position(|l| l.contains(m)).map(|i| i + 1);
            Some(match line {
                None => false,
                Some(n) => it.ranges.is_empty() || it.ranges.iter().any(|r| r[0] <= n && n <= r[1]),
            })
        }
        (Some(_), Some(_), None) => Some(false),
        _ => None,
    };
    if locus_ok == Some(false) {
        notes.push("đoạn trích không phủ dòng lỗi".into());
    }

    let verify_discriminates = match (&f.fix, python && detect_test_runner(&dir).is_some()) {
        (Some(fix), true) => {
            let before = run_check(&dir, &Check::TestRunner).passed;
            apply_fix(&dir, fix)?;
            let after = run_check(&dir, &Check::TestRunner).passed;
            if before || !after {
                notes.push(format!(
                    "verify trước sửa passed={before}, sau sửa passed={after}"
                ));
            }
            Some(!before && after)
        }
        _ => None,
    };

    Ok(FixtureResult {
        id: f.id.into(),
        intent_ok,
        plan_ok,
        recall_ok,
        locus_ok,
        context_tokens: ctx.selected_tokens,
        naive_tokens: ctx.full_corpus_tokens,
        reduction: ctx.reduction,
        verify_discriminates,
        notes,
    })
}

fn rate<I: Iterator<Item = bool>>(it: I) -> f32 {
    let v: Vec<bool> = it.collect();
    if v.is_empty() {
        1.0
    } else {
        v.iter().filter(|b| **b).count() as f32 / v.len() as f32
    }
}

pub fn run() -> Result<BenchReport> {
    let python = has_python();
    let root = std::env::temp_dir().join(format!(
        "pxh-bench-{}-{}",
        std::process::id(),
        crate::engine::verify::now_secs()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root)?;
    let mut results = Vec::new();
    let mut err = None;
    for f in fixtures() {
        match run_fixture(&f, &root, python) {
            Ok(r) => results.push(r),
            Err(e) => {
                err = Some(e);
                break;
            }
        }
    }
    let _ = fs::remove_dir_all(&root);
    if let Some(e) = err {
        return Err(e);
    }
    let intent_accuracy = rate(results.iter().map(|r| r.intent_ok));
    let recall_rate = rate(results.iter().filter_map(|r| r.recall_ok));
    let locus_rate = rate(results.iter().filter_map(|r| r.locus_ok));
    let verify_rate = rate(results.iter().filter_map(|r| r.verify_discriminates));
    let with_ctx: Vec<f32> = results
        .iter()
        .filter(|r| r.recall_ok.is_some())
        .map(|r| r.reduction)
        .collect();
    let mean_reduction = if with_ctx.is_empty() {
        0.0
    } else {
        with_ctx.iter().sum::<f32>() / with_ctx.len() as f32
    };
    let all_passed = results.iter().all(|r| {
        r.intent_ok
            && r.plan_ok
            && r.recall_ok != Some(false)
            && r.locus_ok != Some(false)
            && r.verify_discriminates != Some(false)
    });
    Ok(BenchReport {
        fixtures: results,
        intent_accuracy,
        recall_rate,
        locus_rate,
        mean_reduction,
        verify_discrimination_rate: verify_rate,
        all_passed,
        python_available: python,
    })
}

pub fn render_report(r: &BenchReport) -> String {
    let yn = |b: bool| if b { "ok" } else { "FAIL" };
    let opt = |o: Option<bool>| o.map_or("n/a", yn);
    let mut l = vec![format!(
        "PXH Bench - oracle, deterministic ({} fixture, python: {})",
        r.fixtures.len(),
        if r.python_available {
            "có"
        } else {
            "KHÔNG - bỏ qua phần verify"
        }
    )];
    l.push(format!(
        "{:<20} {:<7} {:<6} {:<7} {:<6} {:<19} {}",
        "fixture", "intent", "plan", "recall", "locus", "ctx/naive token", "verify fail→pass"
    ));
    for f in &r.fixtures {
        l.push(format!(
            "{:<20} {:<7} {:<6} {:<7} {:<6} {:<19} {}",
            f.id,
            yn(f.intent_ok),
            yn(f.plan_ok),
            opt(f.recall_ok),
            opt(f.locus_ok),
            format!(
                "{}/{} (-{:.0}%)",
                f.context_tokens,
                f.naive_tokens,
                f.reduction * 100.0
            ),
            opt(f.verify_discriminates)
        ));
        for n in &f.notes {
            l.push(format!("    ! {n}"));
        }
    }
    l.push(format!("Tổng: intent {:.0}% | recall {:.0}% | locus {:.0}% | context giảm TB {:.0}% | verify phân biệt fail/pass {:.0}% => {}", r.intent_accuracy * 100.0, r.recall_rate * 100.0, r.locus_rate * 100.0, r.mean_reduction * 100.0, r.verify_discrimination_rate * 100.0, if r.all_passed { "PASS" } else { "FAIL" }));
    l.push("Phạm vi: đo engine (phân loại, context, verify) trên các fixture nhỏ do chính dự án viết; KHÔNG đo chất lượng model. Để so sánh model: `pxh bench prepare <dir>` -> cho agent làm -> `pxh bench grade <dir>`.".into());
    l.join("\n")
}

fn fnv(bytes: &[u8]) -> String {
    let mut h = crate::engine::fingerprint::Fnv::new();
    h.write(bytes);
    h.hex()
}

const MANIFEST: &str = ".bench.json";

fn is_test_file(name: &str) -> bool {
    let n = name.to_lowercase();
    n.starts_with("test") && n.ends_with(".py")
}

fn test_hashes(dir: &Path) -> std::collections::BTreeMap<String, String> {
    let mut m = std::collections::BTreeMap::new();
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if e.path().is_file() && is_test_file(&name) {
                if let Ok(b) = fs::read(e.path()) {
                    m.insert(name, fnv(&b));
                }
            }
        }
    }
    m
}

/// Ghi các bài code vào `dir/<id>/` (kèm PROMPT.txt) cho agent/model bất kỳ tự làm.
pub fn prepare(dir: &Path) -> Result<String> {
    if dir.exists()
        && fs::read_dir(dir)
            .map(|mut d| d.next().is_some())
            .unwrap_or(false)
    {
        return Err(PxhError::Validation(format!(
            "{} không rỗng; chọn thư mục mới/rỗng để không ghi đè dữ liệu",
            dir.display()
        )));
    }
    let mut ids = Vec::new();
    for f in fixtures().iter().filter(|f| f.fix.is_some()) {
        let d = dir.join(f.id);
        write_files(&d, &(f.files)())?;
        fs::write(d.join("PROMPT.txt"), f.prompt)?;
        fs::write(
            d.join(MANIFEST),
            serde_json::to_string_pretty(&serde_json::json!({ "tests": test_hashes(&d) }))?,
        )?;
        ids.push(f.id);
    }
    Ok(format!(
        "Đã tạo {} bài trong {}: {}\nMỗi bài: PROMPT.txt + code có lỗi/thiếu + test. Cho agent/model làm trong từng thư mục (nên theo `/pxh-hmc` hoặc `pxh engine plan`), rồi chạy `pxh bench grade {}`.",
        ids.len(), dir.display(), ids.join(", "), dir.display()
    ))
}

#[derive(Debug, Clone, Serialize)]
pub struct GradeRow {
    pub id: String,
    pub passed: bool,
    pub detail: String,
}

/// Chấm bằng test thật của từng bài trong `dir`.
pub fn grade(dir: &Path) -> Result<Vec<GradeRow>> {
    let mut rows = Vec::new();
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|_| PxhError::Validation(format!("không đọc được {}", dir.display())))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.join("PROMPT.txt").exists())
        .collect();
    entries.sort();
    for p in entries {
        let id = p
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        // Toàn vẹn: file test bị sửa/xóa/thêm so với lúc prepare thì không tính là pass.
        let expected: Option<std::collections::BTreeMap<String, String>> =
            fs::read_to_string(p.join(MANIFEST))
                .ok()
                .and_then(|r| serde_json::from_str::<serde_json::Value>(&r).ok())
                .and_then(|v| serde_json::from_value(v.get("tests")?.clone()).ok());
        if let Some(exp) = &expected {
            if &test_hashes(&p) != exp {
                rows.push(GradeRow {
                    id,
                    passed: false,
                    detail: "file test bị thay đổi so với lúc prepare (không hợp lệ)".into(),
                });
                continue;
            }
        }
        let ev = run_check(&p, &Check::TestRunner);
        let detail = if ev.passed {
            "test pass".to_string()
        } else {
            let f = crate::engine::exec::focus_lines(&ev.excerpt, 400);
            f.lines()
                .find(|l| {
                    let l = l.to_lowercase();
                    (l.contains("error") || l.contains("fail") || l.contains("assert"))
                        && !l.starts_with("=====")
                })
                .unwrap_or_else(|| f.lines().next().unwrap_or(""))
                .trim()
                .to_string()
        };
        rows.push(GradeRow {
            id,
            passed: ev.passed,
            detail,
        });
    }
    if rows.is_empty() {
        return Err(PxhError::Validation(
            "không có bài nào (thư mục con có PROMPT.txt)".into(),
        ));
    }
    Ok(rows)
}

pub fn render_grade(rows: &[GradeRow]) -> String {
    let pass = rows.iter().filter(|r| r.passed).count();
    let mut l = vec![format!(
        "PXH Bench grade: {pass}/{} bài pass ({:.0}%)",
        rows.len(),
        pass as f32 / rows.len() as f32 * 100.0
    )];
    for r in rows {
        l.push(format!(
            "- {:<20} {}{}",
            r.id,
            if r.passed { "PASS" } else { "FAIL" },
            if r.passed {
                String::new()
            } else {
                format!("  | {}", r.detail.lines().next().unwrap_or(""))
            }
        ));
    }
    l.push("Chấm bằng test thật, không dựa vào lời khai của agent. File test được băm lúc `prepare`; sửa test thì bài bị tính FAIL.".into());
    l.join("\n")
}
