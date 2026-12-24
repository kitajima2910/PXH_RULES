//! Thực thi tiến trình có kiểm soát (không qua shell, có timeout, giới hạn output).

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::engine::js_focus::{failing_tests, js_focus};
use crate::engine::jvm;
use crate::engine::pao;
use crate::engine::php_focus::{self, php_focus};
use crate::engine::testcount::executed;
use crate::engine::unittest_focus::{is_summary, unittest_focus};

const MAX_OUTPUT_BYTES: usize = 64 * 1024;
/// JSON phải còn nguyên mới đọc được; vài trăm test lỗi đã là 400 KB.
const MAX_JSON_BYTES: usize = 8 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct ExecResult {
    pub exit_code: Option<i32>,
    pub success: bool,
    pub timed_out: bool,
    pub spawn_error: Option<String>,
    pub duration_ms: u128,
    pub output: String,
}

fn read_capped<R: Read + Send + 'static>(mut r: R) -> thread::JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut half = MAX_OUTPUT_BYTES / 2;
        let mut buf = Vec::new();
        let mut last: Vec<u8> = Vec::new();
        let mut middle = FailureLines::default();
        let mut skipped = false;
        let mut chunk = [0u8; 8192];
        while let Ok(n) = r.read(&mut chunk) {
            if n == 0 {
                break;
            }
            if buf.is_empty() && chunk[..n].starts_with(pao::PREFIX) {
                half = MAX_JSON_BYTES / 2;
            }
            // Vẫn đọc hết để tiến trình con không bị block, nhưng chỉ giữ phần đầu, phần cuối (dòng
            // tổng kết của test runner) và các đoạn báo fail ở giữa.
            let take = n.min(half - buf.len());
            buf.extend_from_slice(&chunk[..take]);
            last.extend_from_slice(&chunk[take..n]);
            if last.len() > half {
                skipped = true;
                let cut = last.len() - half;
                middle.feed(&last[..cut]);
                last.drain(..cut);
            }
        }
        if skipped {
            buf.extend_from_slice(b"\n...\n");
            if !middle.kept.is_empty() {
                buf.extend_from_slice(&middle.kept);
                buf.extend_from_slice(b"...\n");
            }
        }
        buf.extend_from_slice(&last);
        buf
    })
}

/// Số dòng chẩn đoán giữ lại sau mỗi dòng báo fail (khối YAML của TAP dài khoảng 20 dòng).
const LINES_AFTER_FAILURE: usize = 22;

/// Lọc các đoạn báo fail trong phần output bị bỏ qua, đọc theo luồng.
#[derive(Default)]
struct FailureLines {
    kept: Vec<u8>,
    partial: Vec<u8>,
    remaining: usize,
}

impl FailureLines {
    fn feed(&mut self, bytes: &[u8]) {
        for piece in bytes.split_inclusive(|b| *b == b'\n') {
            self.partial.extend_from_slice(piece);
            if !piece.ends_with(b"\n") {
                // Dòng cực dài (vd. JS đã minify) không được làm bộ đệm phình vô hạn.
                self.partial.truncate(4096);
                continue;
            }
            let line = std::mem::take(&mut self.partial);
            let text = strip_ansi(&String::from_utf8_lossy(&line));
            if is_test_failure(&text) {
                self.remaining = LINES_AFTER_FAILURE + 1;
            }
            // Dòng tổng kết ở giữa (nhiều target/package) cần cho việc đếm số test đã chạy.
            if self.remaining == 0 && executed(&text).is_some() {
                self.remaining = 1;
            }
            if self.remaining > 0 {
                self.remaining -= 1;
                if self.kept.len() + line.len() <= MAX_OUTPUT_BYTES / 2 {
                    self.kept.extend_from_slice(&line);
                    if self.remaining == 0 {
                        self.kept.extend_from_slice(b"...\n");
                    }
                }
            }
        }
    }
}

/// Dòng chắc chắn báo fail, không chỉ chứa chữ "error" (nhiều test pass có tên như vậy).
fn is_test_failure(l: &str) -> bool {
    let t = l.trim();
    is_tap_failure(t)
        || is_pytest_error(l)
        || [
            "FAIL",
            "✖",
            "✗",
            "●",
            "--- FAIL",
            "error:",
            "error[",
            "Error:",
            "AssertionError",
            "Traceback (",
        ]
        .iter()
        .any(|p| t.starts_with(p))
        || t.ends_with("... FAILED")
        || t.ends_with("<<< FAILURE!")
        || t.ends_with("<<< ERROR!")
        || t.contains("panicked at ")
        || php_focus::is_numbered_test(t)
}

/// Máy thiếu JDK/Android SDK phù hợp hoặc không có mạng để tải thư viện.
fn jvm_environment_error(l: &str) -> bool {
    l.contains("JAVA_HOME") && (l.contains(" not ") || l.contains("invalid"))
        || l.contains("SDK location not found")
        || l.contains("Unsupported class file major version")
        || l.contains("Could not determine java version")
        || l.contains("release version ") && l.contains(" not supported")
        || l.contains("java.net.UnknownHostException")
}

/// Máy thiếu linker, `dlltool` hoặc trình biên dịch C nên chưa build được: trả về dòng báo lỗi, bỏ phần
/// đường dẫn dài phía sau.
pub fn missing_build_tool(output: &str) -> Option<&str> {
    // Code cũng sai thì phải sửa code trước.
    if output.lines().any(|l| l.trim().starts_with("error[")) {
        return None;
    }
    output.lines().map(str::trim).find_map(|l| {
        let hit = l.starts_with("error: error calling dlltool ")
            || l.starts_with("error: dlltool could not create import library")
            || l.starts_with("error: linker `") && l.ends_with("` not found")
            || l.starts_with("error occurred") && l.to_lowercase().contains("failed to find tool")
            || l.starts_with("cgo: C compiler ") && l.contains(" not found");
        hit.then(|| l.split(" with ").next().unwrap_or(l))
    })
}

/// Lệnh test không khởi chạy được trên máy này (thiếu công cụ, cú pháp của shell khác, npm script
/// không tồn tại): trả về dòng báo lỗi. None nếu đã có test chạy và fail.
pub fn launch_failure(output: &str) -> Option<&str> {
    let jvm = output
        .lines()
        .map(str::trim)
        .find(|l| jvm_environment_error(l));
    if jvm.is_some() && failing_tests(output).is_empty() {
        return jvm;
    }
    if let Some(l) = missing_build_tool(output)
        .filter(|_| crate::engine::baseline::failing_names(output).is_empty())
    {
        return Some(l);
    }
    if output.lines().any(is_test_failure) {
        return None;
    }
    output.lines().map(str::trim).find(|l| {
        l.ends_with("is not recognized as an internal or external command,")
            || (l.starts_with("sh: ") || l.starts_with("/bin/sh: ") || l.starts_with("bash: "))
                && l.ends_with("not found")
            || l.starts_with("npm error Missing script:")
            || l.starts_with("npm ERR! Missing script:")
            || l.starts_with("Could not open input file: ")
            || l.starts_with("PHPUnit requires the ")
            || l.contains("Failed opening required") && l.contains("autoload.php")
            || l.starts_with("Composer detected issues in your platform")
    })
}

/// `not ok 3 - tên`, trừ các test được đánh dấu TODO/SKIP (TAP không coi là fail).
fn is_tap_failure(l: &str) -> bool {
    let t = l.trim_start();
    t.starts_with("not ok") && !t.contains("# TODO") && !t.contains("# SKIP")
}

/// Bỏ mã màu/điều khiển terminal (`ESC [ ... m`): nhiều runner in màu cả khi output không phải terminal.
pub fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c == '\u{1b}' {
            if it.next() == Some('[') {
                it.by_ref().find(|c| c.is_ascii_alphabetic());
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Trên Windows nhiều công cụ (npm, npx, yarn...) là `.cmd`/`.bat`, mà `Command::new("npm")` chỉ
/// tìm `.exe` nên báo "program not found". Tìm trong PATH theo thứ tự `.exe`, `.cmd`, `.bat`.
/// Nơi khác (hoặc khi program đã có đường dẫn/đuôi file) giữ nguyên.
pub fn resolve_program(program: &str) -> PathBuf {
    #[cfg(windows)]
    {
        let p = Path::new(program);
        if p.extension().is_some() || p.components().count() > 1 {
            return p.to_path_buf();
        }
        if let Some(paths) = std::env::var_os("PATH") {
            for dir in std::env::split_paths(&paths) {
                for ext in ["exe", "cmd", "bat"] {
                    let cand = dir.join(format!("{program}.{ext}"));
                    if cand.is_file() {
                        return cand;
                    }
                }
            }
        }
    }
    PathBuf::from(program)
}

/// Như `resolve_program`, nhưng `mvnw`/`gradlew` là script nằm trong chính project.
pub fn resolve_in(root: &Path, program: &str) -> PathBuf {
    if let Some(p) = venv_tool(root, program) {
        return p;
    }
    if !jvm::is_wrapper(program) {
        return resolve_program(program);
    }
    let p = root.join(jvm::wrapper_file(program));
    std::path::absolute(&p).unwrap_or(p)
}

const VENV_BIN: &str = if cfg!(windows) { "Scripts" } else { "bin" };

/// `pytest`/`python` trong môi trường ảo ở gốc project (`.venv`, `venv`): ở đó mới có thư viện của
/// project. Người dùng đã tự kích hoạt môi trường nào thì dùng môi trường đó.
pub fn venv_tool(root: &Path, program: &str) -> Option<PathBuf> {
    if !matches!(program, "pytest" | "python" | "python3")
        || std::env::var_os("VIRTUAL_ENV").is_some()
    {
        return None;
    }
    let file = match program {
        "python3" if cfg!(windows) => "python.exe".to_string(),
        p if cfg!(windows) => format!("{p}.exe"),
        p => p.to_string(),
    };
    [".venv", "venv"]
        .iter()
        .map(|d| root.join(d))
        .filter(|d| d.join("pyvenv.cfg").is_file())
        .map(|d| d.join(VENV_BIN).join(&file))
        .find(|p| p.is_file())
        .map(|p| std::path::absolute(&p).unwrap_or(p))
}

/// Lệnh chạy `program` của project. Công cụ trong môi trường ảo được chạy như khi đã kích hoạt nó, để
/// tiến trình con mà test gọi (`python ...`) cũng dùng đúng môi trường.
pub fn project_command(root: &Path, program: &str) -> Command {
    let path = resolve_in(root, program);
    let mut c = Command::new(&path);
    if venv_tool(root, program).is_some() {
        if let Some(bin) = path.parent() {
            let old = std::env::var_os("PATH").unwrap_or_default();
            let dirs = std::iter::once(bin.to_path_buf()).chain(std::env::split_paths(&old));
            if let Ok(joined) = std::env::join_paths(dirs) {
                c.env("PATH", joined);
            }
            if let Some(env) = bin.parent() {
                c.env("VIRTUAL_ENV", env);
            }
        }
    }
    c
}

/// Trên Windows `kill` chỉ dừng `npm`/`cmd`, còn tiến trình test bên trong vẫn chạy và giữ pipe mở.
fn kill_tree(child: &mut std::process::Child) {
    #[cfg(windows)]
    let _ = Command::new("taskkill")
        .args(["/T", "/F", "/PID", &child.id().to_string()])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let _ = child.kill();
}

/// Chạy `program args` trong `cwd`; kill khi quá `timeout`.
pub fn run_with_timeout(
    program: &str,
    args: &[String],
    cwd: &Path,
    timeout: Duration,
) -> ExecResult {
    let start = Instant::now();
    let mut command = project_command(cwd, program);
    if program == "php" {
        // Pest cắt tên test theo bề rộng terminal; hai test khác nhau có thể thành trùng tên.
        command.env("COLUMNS", "300");
    }
    let spawned = command
        .args(args)
        .args(jvm::no_background(program))
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();

    let mut child = match spawned {
        Ok(c) => c,
        Err(e) => {
            return ExecResult {
                exit_code: None,
                success: false,
                timed_out: false,
                spawn_error: Some(e.to_string()),
                duration_ms: start.elapsed().as_millis(),
                output: String::new(),
            }
        }
    };

    let out_h = child.stdout.take().map(read_capped);
    let err_h = child.stderr.take().map(read_capped);

    let mut timed_out = false;
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Some(s),
            Ok(None) => {
                if start.elapsed() >= timeout {
                    timed_out = true;
                    kill_tree(&mut child);
                    break child.wait().ok();
                }
                thread::sleep(Duration::from_millis(20));
            }
            Err(_) => break None,
        }
    };

    let mut output = String::new();
    for h in [out_h, err_h].into_iter().flatten() {
        if let Ok(bytes) = h.join() {
            let s = strip_ansi(&String::from_utf8_lossy(&bytes));
            if !s.trim().is_empty() {
                if !output.is_empty() {
                    output.push('\n');
                }
                output.push_str(s.trim());
            }
        }
    }

    if let Some(text) = pao::expand(&output) {
        output = text;
    }

    ExecResult {
        exit_code: status.and_then(|s| s.code()),
        success: !timed_out && status.is_some_and(|s| s.success()),
        timed_out,
        spawn_error: None,
        duration_ms: start.elapsed().as_millis(),
        output,
    }
}

/// Giữ lại `max` ký tự cuối (nơi lỗi thường xuất hiện) của output.
pub fn tail(s: &str, max: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max {
        return s.to_string();
    }
    let t: String = chars[chars.len() - max..].iter().collect();
    format!("...{t}")
}

/// Dòng chỉ gồm ký tự ngăn cách (`-----`, `=====`, ...) hoặc rỗng.
pub fn is_separator(l: &str) -> bool {
    let t = l.trim();
    // Tiêu đề mục kiểu pytest (`==== FAILURES ====`) cũng chỉ là dòng ngăn cách.
    t.is_empty()
        || t.chars()
            .all(|c| matches!(c, '-' | '=' | '_' | '*' | '#' | '~'))
        || (t.starts_with("=== ") || t.starts_with("===="))
            && t.ends_with("===")
            && !t.contains(" failed")
            && !t.contains(" error")
}

/// Dòng có dấu hiệu lỗi (test fail, panic, assert, traceback...).
pub fn is_failure_line(l: &str) -> bool {
    let l = l.trim().to_lowercase();
    // Dòng báo pass không phải lỗi dù tên test chứa "failure"/"error" hay tổng kết ghi "0 failed".
    if l.ends_with("... ok")
        || l.starts_with("ok ")
        || l.starts_with("test result: ok")
        || l.ends_with(" no errors")
    {
        return false;
    }
    FAILURE_MARKERS.iter().any(|m| l.contains(m))
}

/// Dòng đáng đọc nhất để làm tiêu đề cho một đoạn lỗi: dòng lỗi đầu tiên không phải dòng ngăn cách;
/// không có thì dòng đầu tiên không phải dòng ngăn cách.
pub fn headline(text: &str) -> String {
    // Lỗi mới do thay đổi gây ra quan trọng hơn các lỗi có sẵn liệt kê bên dưới.
    if let Some(l) = text.lines().next().filter(|l| l.starts_with("Mới hỏng")) {
        return l.to_string();
    }
    // pytest: dòng `E   ...` đầu tiên chính là thông báo lỗi.
    if let Some(l) = text.lines().find(|l| is_pytest_error(l)) {
        return l[1..].trim().to_string();
    }
    if let Some(name) = failing_tests(text).into_iter().next() {
        return name;
    }
    let mut first_plain = None;
    for l in text.lines() {
        // Thông báo của npm/pnpm về mã thoát và dòng nhắc lại lệnh (`> demo test`) không nói lên lỗi gì.
        if is_separator(l)
            || is_summary(l)
            || php_focus::is_summary(l)
            || l.contains("ELIFECYCLE")
            || l.starts_with("npm error")
            || l.starts_with("> ")
        {
            continue;
        }
        if is_failure_line(l) {
            return l.trim().to_string();
        }
        first_plain.get_or_insert(l);
    }
    first_plain
        .map(|l| l.trim().to_string())
        .unwrap_or_default()
}

const FAILURE_MARKERS: &[&str] = &[
    "not ok",
    "fail:",
    "error",
    "failed",
    "failure",
    "panicked",
    "assert",
    "expected",
    "left:",
    "right:",
    "traceback",
    "exception",
    "✖",
    "×",
];

/// Dòng tổng kết của các test runner phổ biến (cargo, unittest, pytest, node --test).
fn is_summary_line(l: &str) -> bool {
    let l = l.trim();
    l.starts_with("test result:")
        || l == "OK"
        || l.starts_with("OK (")
        || (l.starts_with("Ran ") && l.contains(" test"))
        || php_focus::is_summary(l)
        || l.starts_with("# pass")
        || l.starts_with("# fail")
        || (l.contains(" passed") && l.contains(" in "))
}

/// Trích output của lần chạy PASS: mọi dòng tổng kết, rồi phần đuôi trong giới hạn còn lại.
pub fn pass_excerpt(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let mut out = String::new();
    let mut used = 0;
    for l in s.lines().filter(|l| is_summary_line(l)) {
        let n = l.chars().count() + 1;
        if used + n > max {
            break;
        }
        out.push_str(l);
        out.push('\n');
        used += n;
    }
    let left = max - used;
    if left > 10 {
        out.push_str(&tail(s, left));
    }
    out.trim_end().to_string()
}

fn is_pytest_error(l: &str) -> bool {
    l.starts_with("E  ") && !l[1..].trim().is_empty()
}

/// Output TAP (`node --test`): với mỗi `not ok` chỉ giữ tên, vị trí, thông báo lỗi và giá trị mong
/// đợi/thực tế. Test cha chỉ báo "có test con fail" thì bỏ. None nếu không có `not ok` nào.
fn tap_focus(s: &str, max: usize) -> Option<String> {
    let lines: Vec<&str> = s.lines().collect();
    let depth = |l: &str| l.len() - l.trim_start().len();
    let mut blocks: Vec<(Vec<&str>, bool)> = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let head = lines[i];
        i += 1;
        if !is_tap_failure(head) {
            continue;
        }
        let mut block = vec![head];
        let mut parent = false;
        // Khóa đang xét có được giữ không; dòng thụt sâu hơn khóa thuộc về khóa đó.
        let mut key_depth = 0;
        let mut keep = false;
        while i < lines.len() && (lines[i].trim().is_empty() || depth(lines[i]) > depth(head)) {
            let l = lines[i];
            let t = l.trim();
            i += 1;
            if t == "..." {
                break;
            }
            parent |= t.contains("subtestsFailed");
            if t.is_empty() || t == "---" {
                continue;
            }
            if !keep || depth(l) <= key_depth {
                let key = t.split(':').next().unwrap_or("");
                keep = matches!(key, "location" | "error" | "expected" | "actual");
                key_depth = depth(l);
            }
            if keep {
                block.push(l);
            }
        }
        blocks.push((block, parent));
    }
    let has_leaf = blocks.iter().any(|(_, parent)| !parent);
    let mut out = String::new();
    let mut used = 0;
    'all: for (block, parent) in blocks {
        if parent && has_leaf {
            continue;
        }
        for l in block {
            let n = l.chars().count() + 1;
            if used + n > max {
                break 'all;
            }
            used += n;
            out.push_str(l);
            out.push('\n');
        }
    }
    (!out.is_empty()).then(|| out.trim_end().to_string())
}

/// Output của pytest: với mỗi test fail chỉ giữ tên test, dòng code lỗi (`>`), thông báo (`E`) và vị
/// trí `file:dòng`. Phần còn lại là mã nguồn mà agent đọc được trong file. None nếu không phải pytest.
fn pytest_focus(s: &str, max: usize) -> Option<String> {
    if !s.lines().any(is_pytest_error) {
        return None;
    }
    let is_header = |l: &str| {
        let name = l.trim_matches('_').trim();
        l.starts_with('_') && l.ends_with('_') && !name.is_empty() && !name.contains("_ _")
    };
    let is_location = |l: &str| {
        !l.starts_with([' ', 'E', '>'])
            && l.rsplit_once(": ").is_some_and(|(head, kind)| {
                !kind.contains(' ')
                    && head.rsplit_once(':').is_some_and(|(_, n)| {
                        !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())
                    })
            })
    };
    let mut out = String::new();
    let mut used = 0;
    for l in s.lines() {
        // Tên test đã được thu gọn thành `[tên]` ở lần trích trước.
        let kept_header = l.starts_with('[') && l.ends_with(']');
        if !(is_header(l)
            || kept_header
            || l.starts_with('>')
            || is_pytest_error(l)
            || is_location(l))
        {
            continue;
        }
        let l = if is_header(l) {
            format!("[{}]", l.trim_matches('_').trim())
        } else {
            l.to_string()
        };
        let n = l.chars().count() + 1;
        if used + n > max {
            break;
        }
        used += n;
        out.push_str(&l);
        out.push('\n');
    }
    (!out.is_empty()).then(|| out.trim_end().to_string())
}

const MIN_CLIPPED: usize = 80;

/// Phần dài tối đa `max` ký tự của một dòng, lấy quanh dấu hiệu lỗi đầu tiên.
fn clip(l: &str, max: usize) -> String {
    let lower = l.to_ascii_lowercase();
    let at = FAILURE_MARKERS
        .iter()
        .filter_map(|m| lower.find(m))
        .min()
        .map_or(0, |b| lower[..b].chars().count());
    let room = max.saturating_sub(6);
    let start = if at + room / 2 <= room {
        0
    } else {
        at - room / 4
    };
    let part: String = l.chars().skip(start).take(room).collect();
    let before = if start > 0 { "..." } else { "" };
    let after = if start + room < l.chars().count() {
        "..."
    } else {
        ""
    };
    format!("{before}{part}{after}")
}

/// Trích các dòng quanh chỗ lỗi (kèm 1 dòng trước, 3 dòng sau), tối đa `max` ký tự.
/// Output ngắn thì giữ nguyên; không có dấu hiệu lỗi thì lấy phần đuôi.
pub fn focus_lines(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    if let Some(p) = pytest_focus(s, max)
        .or_else(|| unittest_focus(s, max))
        .or_else(|| tap_focus(s, max))
        .or_else(|| php_focus(s, max))
        .or_else(|| js_focus(s, max))
        .or_else(|| jvm::jvm_focus(s, max))
        .filter(|p| !p.trim().is_empty())
    {
        return p;
    }
    let lines: Vec<&str> = s.lines().collect();
    let hit = is_failure_line;
    let mut keep = vec![false; lines.len()];
    let mut any = false;
    for (i, l) in lines.iter().enumerate() {
        if hit(l) {
            any = true;
            for k in keep
                .iter_mut()
                .take((i + 4).min(lines.len()))
                .skip(i.saturating_sub(1))
            {
                *k = true;
            }
        }
    }
    if !any {
        return tail(s, max);
    }
    let mut out = String::new();
    let mut gap = false;
    for (i, l) in lines.iter().enumerate() {
        if keep[i] {
            if gap && !out.is_empty() {
                out.push_str("...\n");
            }
            gap = false;
            let left = max.saturating_sub(out.chars().count() + 1);
            if l.chars().count() > left {
                // Dòng quá dài (JSON, code đã nén) thì cắt bớt, đừng để mất cả lỗi.
                if out.is_empty() || left >= MIN_CLIPPED && is_failure_line(l) {
                    out.push_str(&clip(l, left));
                }
                break;
            }
            out.push_str(l);
            out.push('\n');
        } else {
            gap = true;
        }
    }
    out.trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focus_lines_finds_failure_not_tail_summary() {
        let mut out = String::from("TAP version 13\n");
        for i in 0..80 {
            out.push_str(&format!("ok {i} - fine test number {i}\n"));
        }
        out.push_str(
            "not ok 81 - trims dashes\n  error: 'Expected values to be strictly equal'\n  expected: 'hi-there'\n",
        );
        for i in 0..80 {
            out.push_str(&format!("# duration_ms {i}.5\n"));
        }
        let f = focus_lines(&out, 400);
        assert!(f.contains("not ok 81") && f.contains("hi-there"));
        assert!(!f.contains("duration_ms 79"));
    }

    #[test]
    fn very_long_lines_never_leave_the_excerpt_empty() {
        let head = format!("{{\"ok\":[{}]", "1,".repeat(3000));
        let line = format!(
            "{head},\"message\":\"Error: no such table ứ\",{}}}",
            "2,".repeat(3000)
        );
        let f = focus_lines(&line, 600);
        assert!(
            f.contains("no such table") && f.chars().count() <= 600,
            "{f}"
        );
        let f = focus_lines(&format!("boot\n{line}\nend"), 600);
        assert!(
            f.contains("no such table") && f.chars().count() <= 600,
            "{f}"
        );
        // Lần rút gọn thứ hai vẫn còn lỗi.
        assert!(focus_lines(&f, 200).contains("no such table"));
    }

    #[test]
    fn pytest_output_is_reduced_to_the_error() {
        let src = "        some context line\n".repeat(60);
        let out = format!("..F\n================ FAILURES ================\n________ TestA.test_write ________\n\n{src}>               self.assertEqual(stream.write(view), 4)\n\ntests\\test_io.py:314: \n_ _ _ _ _ _ _ _ _ _\n{src}>           raise TypeError()\nE           TypeError: bytes expected, got memoryview\n\nlib\\io.py:305: TypeError\n====== short test summary info ======\nFAILED tests/test_io.py::TestA::test_write\n");
        let f = focus_lines(&out, 600);
        for want in [
            "[TestA.test_write]",
            "stream.write(view)",
            "TypeError: bytes expected",
            "io.py:305",
        ] {
            assert!(f.contains(want), "thiếu {want}: {f}");
        }
        assert!(!f.contains("context line"));
        assert_eq!(headline(&f), "TypeError: bytes expected, got memoryview");
        // Thu gọn lần hai (evidence -> RETRY) vẫn giữ thông báo lỗi.
        let again = focus_lines(&f, 200);
        assert!(
            again.contains("TypeError: bytes expected") && again.contains("[TestA.test_write]")
        );
        assert!(is_separator("======= FAILURES ======="));
        assert!(!is_separator("==== 1 failed, 2 passed in 0.1s ===="));
    }

    fn tap(n: usize, fail_at: usize) -> String {
        let mut s = String::from("TAP version 13\n");
        for i in 1..=n {
            s.push_str(&format!("# Subtest: handles error {i}\n"));
            if i == fail_at {
                s.push_str(&format!("    not ok 1 - case {i} should pass\n      ---\n      duration_ms: 2.2\n      type: 'test'\n      location: 'test/run.js:9:3'\n      failureType: 'testCodeFailure'\n      error: |-\n        Expected values to be equal:\n        + actual <em>\n      code: 'ERR_ASSERTION'\n      stack: |-\n        at foo (x.js:1:1)\n      ...\n    1..1\nnot ok {i} - group {i}\n  ---\n  failureType: 'subtestsFailed'\n  error: '1 subtest failed'\n  ...\n"));
            } else {
                s.push_str(&format!("ok {i} - handles error {i}\n  ---\n  duration_ms: 0.2\n  type: 'test'\n  ...\n"));
            }
        }
        s.push_str("# tests 9\n# fail 1\n");
        s
    }

    #[test]
    fn failure_in_the_middle_of_huge_output_survives() {
        let full = tap(6000, 3000);
        assert!(full.len() > MAX_OUTPUT_BYTES * 4);
        let kept = read_capped(std::io::Cursor::new(full.into_bytes()))
            .join()
            .unwrap();
        assert!(kept.len() <= MAX_OUTPUT_BYTES * 3 / 2 + 64);
        let out = String::from_utf8(kept).unwrap();
        let f = focus_lines(&out, 1500);
        for want in ["case 3000 should pass", "test/run.js:9:3", "+ actual <em>"] {
            assert!(f.contains(want), "thiếu {want}: {f}");
        }
        for noise in ["duration_ms", "stack", "group 3000", "at foo"] {
            assert!(!f.contains(noise), "thừa {noise}: {f}");
        }
        assert_eq!(headline(&f), "not ok 1 - case 3000 should pass");
        // Thu gọn lần hai không làm mất gì.
        assert_eq!(tap_focus(&f, 1500).unwrap(), f);
        assert!(out.contains("# fail 1"));
    }

    #[test]
    fn tap_todo_is_not_a_failure() {
        assert!(!is_tap_failure("not ok 3 - later # TODO"));
        assert!(!is_test_failure("ok 4 - Error: is shown"));
        assert!(is_test_failure("test a::b ... FAILED"));
    }

    #[test]
    fn passing_lines_are_not_failures() {
        assert!(!is_failure_line(
            "test a::failure_retries_then_escalates ... ok"
        ));
        assert!(!is_failure_line("ok 3 - handles error"));
        assert!(!is_failure_line(
            "test result: ok. 5 passed; 0 failed; 0 ignored"
        ));
        assert!(is_failure_line("test a::b ... FAILED"));
        assert!(is_failure_line("test result: FAILED. 4 passed; 1 failed"));
        assert!(is_failure_line("not ok 2 - x"));
    }

    #[test]
    fn pass_excerpt_keeps_every_summary_within_limit() {
        let mut s = String::new();
        for i in 0..200 {
            s.push_str(&format!("test mod::failure_case_{i} ... ok\n"));
        }
        s.push_str("test result: ok. 200 passed; 0 failed\n");
        for i in 0..100 {
            s.push_str(&format!("test other_{i} ... ok\n"));
        }
        s.push_str("test result: ok. 100 passed; 0 failed\n");
        let e = pass_excerpt(&s, 500);
        assert!(e.contains("200 passed") && e.contains("100 passed"), "{e}");
        assert!(e.chars().count() <= 510);
        assert_eq!(pass_excerpt("OK", 500), "OK");
    }

    #[test]
    fn test_counts_in_the_middle_of_huge_output_survive() {
        let noise = "warning: unused variable\n".repeat(MAX_OUTPUT_BYTES / 10);
        let zero = "test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured\n";
        let one = "test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured\n";
        for (middle, no_tests) in [(one, false), (zero, true)] {
            let full = format!("{noise}{middle}{noise}{zero}");
            let kept = read_capped(std::io::Cursor::new(full.into_bytes()))
                .join()
                .unwrap();
            let out = String::from_utf8(kept).unwrap();
            assert_eq!(crate::engine::testcount::ran_no_tests(&out, &[]), no_tests);
        }
    }

    #[test]
    fn colour_codes_are_removed() {
        let s = "\u{1b}[2m      Tests \u{1b}[22m \u{1b}[33m1 skipped\u{1b}[39m (1)";
        assert_eq!(strip_ansi(s), "      Tests  1 skipped (1)");
        assert!(crate::engine::testcount::ran_no_tests(&strip_ansi(s), &[]));
        let mut f = FailureLines::default();
        f.feed(b"\x1b[31mtest a ... FAILED\x1b[0m\n");
        assert!(!f.kept.is_empty());
    }

    #[test]
    fn timeout_stops_grandchildren_too() {
        if cfg!(windows) {
            let args = ["-c", "import subprocess,sys;subprocess.run([sys.executable,'-c','import time;time.sleep(20)'])"];
            let r = run_with_timeout(
                "python",
                &args.map(String::from),
                Path::new("."),
                Duration::from_secs(1),
            );
            if r.spawn_error.is_none() {
                assert!(r.timed_out && r.duration_ms < 10_000, "{r:?}");
            }
        }
    }

    #[test]
    fn missing_build_tools_are_not_code_errors() {
        for (l, want) in [
            ("error: error calling dlltool 'dlltool.exe': program not found", ""),
            ("error: dlltool could not create import library with C:\\x\\dlltool.exe -d k.def", "error: dlltool could not create import library"),
            ("error: linker `link.exe` not found", ""),
            ("  error occurred in cc-rs: failed to find tool \"gcc.exe\": program not found", "error occurred in cc-rs: failed to find tool \"gcc.exe\": program not found"),
            ("cgo: C compiler \"gcc\" not found: exec: \"gcc\": executable file not found in %PATH%", ""),
        ] {
            let want = if want.is_empty() { l } else { want };
            let out = format!("   Compiling a v0.1.0\n{l}\nerror: could not compile `a`");
            assert_eq!(launch_failure(&out), Some(want));
            // Code cũng sai, hoặc test đã chạy và fail: vẫn là lỗi code.
            assert_eq!(launch_failure(&format!("error[E0308]: mismatched types\n{out}")), None);
            assert_eq!(launch_failure(&format!("test t ... FAILED\n{out}")), None);
        }
        for l in [
            "error: linking with `x86_64-w64-mingw32-gcc` failed: exit code: 1",
            "error: linker flag `x` not found in table",
            "error: expected `;`, found `}`",
        ] {
            assert_eq!(launch_failure(l), None, "{l}");
        }
    }

    #[test]
    fn launch_failure_is_told_apart_from_test_failure() {
        for l in [
            "'TZ' is not recognized as an internal or external command,",
            "sh: line 1: khongco: command not found",
            "sh: 1: jest: not found",
            "npm error Missing script: \"test-tz\"",
        ] {
            let out = format!("> demo@1.0.0 test\n> cmd\n\n{l}\noperable program or batch file.");
            assert_eq!(launch_failure(&out), Some(l));
            let after_tests = format!("FAIL test/a.test.js\n{out}");
            assert_eq!(launch_failure(&after_tests), None);
        }
        assert_eq!(launch_failure("AssertionError: user not found"), None);
        assert_eq!(launch_failure("lookup: user not found"), None);
    }

    #[test]
    fn project_virtualenv_is_preferred() {
        // Đang ở trong một môi trường ảo thì dùng chính nó.
        if std::env::var_os("VIRTUAL_ENV").is_some() {
            return;
        }
        let root = std::env::temp_dir().join(format!("pxh-venv-{}", std::process::id()));
        let bin = root.join(".venv").join(VENV_BIN);
        std::fs::create_dir_all(&bin).unwrap();
        let exe = |n: &str| bin.join(format!("{n}{}", std::env::consts::EXE_SUFFIX));
        std::fs::write(exe("pytest"), "").unwrap();
        // Thư mục trùng tên nhưng không phải môi trường ảo.
        assert!(venv_tool(&root, "pytest").is_none());
        std::fs::write(root.join(".venv/pyvenv.cfg"), "").unwrap();
        assert!(venv_tool(&root, "pytest").is_some_and(|p| p.is_absolute() && p.is_file()));
        assert!(venv_tool(&root, "python").is_none());
        assert!(venv_tool(&root, "cargo").is_none());
        let c = project_command(&root, "pytest");
        assert!(c.get_envs().any(|(k, v)| k == "VIRTUAL_ENV" && v.is_some()));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn capped_reader_keeps_head_and_tail() {
        let mut data = b"HEAD".to_vec();
        data.extend(vec![b'x'; MAX_OUTPUT_BYTES * 3]);
        data.extend_from_slice(b"TAIL");
        let out = read_capped(std::io::Cursor::new(data)).join().unwrap();
        assert!(out.starts_with(b"HEAD") && out.ends_with(b"TAIL"));
        assert!(out.len() <= MAX_OUTPUT_BYTES + 16);
        let small = read_capped(std::io::Cursor::new(b"abc".to_vec()))
            .join()
            .unwrap();
        assert_eq!(small, b"abc");
    }

    #[test]
    fn headline_skips_separators_and_prefers_failure_line() {
        let t = "----------------------------------------------------------------------\nRan 3 tests in 0.001s\nFAIL: test_cut (test_textutil.T.test_cut)\nAssertionError: 'a' != 'b'";
        assert_eq!(headline(t), "FAIL: test_cut (test_textutil.T.test_cut)");
        assert_eq!(headline("=====\n  plain line\nother"), "plain line");
        assert_eq!(headline("-----\n"), "");
        assert!(is_separator("=======") && !is_separator("== x =="));
    }

    #[test]
    fn focus_lines_short_output_unchanged_and_no_marker_uses_tail() {
        assert_eq!(focus_lines("ok", 100), "ok");
        let long = "x\n".repeat(500);
        assert!(focus_lines(&long, 50).starts_with("..."));
    }

    #[cfg(windows)]
    #[test]
    fn resolves_cmd_shims_on_windows() {
        // `npm` là npm.cmd trên Windows; chỉ kiểm tra khi máy có npm.
        if Command::new("where")
            .arg("npm")
            .output()
            .is_ok_and(|o| o.status.success())
        {
            let p = resolve_program("npm");
            assert!(
                p.extension().is_some(),
                "phải resolve ra file có đuôi: {p:?}"
            );
            let r = run_with_timeout(
                "npm",
                &["--version".into()],
                Path::new("."),
                Duration::from_secs(30),
            );
            assert!(
                r.success,
                "npm --version phải chạy được: {:?}",
                r.spawn_error
            );
        }
    }

    #[test]
    fn tail_keeps_end() {
        assert_eq!(tail("abcdef", 3), "...def");
        assert_eq!(tail("abc", 5), "abc");
    }

    #[test]
    fn missing_binary_reports_spawn_error() {
        let r = run_with_timeout(
            "pxh-definitely-not-a-binary",
            &[],
            Path::new("."),
            Duration::from_secs(2),
        );
        assert!(!r.success);
        assert!(r.spawn_error.is_some());
    }
}
