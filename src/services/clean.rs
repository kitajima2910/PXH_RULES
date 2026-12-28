//! `pxh clean`: dọn đồ tạm trong Temp và CLAUDE-TEMP. Mặc định chỉ đếm; chỉ xóa khi được đưa đúng mã
//! của danh sách vừa đếm. Là lệnh có sẵn vì model nhỏ hay viết lại script dài và làm mất các chốt an toàn.

use std::collections::BTreeMap;
use std::fs::{self, Metadata};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::error::{PxhError, Result};

/// Dùng thay cho mã khi chạy theo lịch, không có người xem bảng.
const UNATTENDED: &str = "tu-dong";

pub struct Options {
    pub roots: Vec<PathBuf>,
    pub days: u64,
    pub only: Vec<String>,
    pub include_repos: bool,
    pub delete: Option<String>,
}

struct Item {
    root: PathBuf,
    path: PathBuf,
    name: String,
    is_dir: bool,
    files: u64,
    bytes: u64,
    /// Lý do giữ lại; rỗng là xóa được.
    keep: String,
}

fn text(p: &Path) -> String {
    p.to_string_lossy().to_string()
}

pub(crate) fn home() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)
}

/// Chỉ nhận thư mục tạm thật: tên là temp/tmp, hoặc đúng là thư mục tạm của hệ thống.
fn is_temp_root(root: &Path) -> bool {
    let Some(name) = root.file_name() else {
        return false;
    };
    let name = name.to_string_lossy().to_lowercase();
    let named = ["temp", "tmp"].iter().any(|t| {
        name.strip_suffix(t)
            .is_some_and(|rest| rest.is_empty() || rest.ends_with(['-', '_', '.', ' ']))
    });
    let system = fs::canonicalize(std::env::temp_dir())
        .is_ok_and(|t| Some(t) == fs::canonicalize(root).ok());
    let holds_home = home().is_some_and(|h| h.starts_with(root));
    let real_dir = fs::symlink_metadata(root).is_ok_and(|m| m.is_dir());
    (named || system) && !holds_home && real_dir && !root.join(".git").exists()
}

fn default_roots() -> Vec<PathBuf> {
    let var = |k: &str| {
        std::env::var_os(k)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    let mut v = vec![std::env::temp_dir()];
    v.extend(var("LOCALAPPDATA").map(|p| p.join("Temp")));
    // Không đặt chỗ riêng thì vẫn xem tên hay dùng ở gốc ổ đĩa hệ thống.
    v.extend(var("CLAUDE_CODE_TMPDIR").or_else(|| {
        var("SystemDrive").map(|d| PathBuf::from(format!("{}\\CLAUDE-TEMP", d.to_string_lossy())))
    }));
    v.retain(|p| p.is_dir());
    v
}

/// Mẫu tên với `*`, không phân biệt hoa thường.
fn matches(pattern: &str, name: &str) -> bool {
    let (pattern, name) = (pattern.to_lowercase(), name.to_lowercase());
    let parts: Vec<&str> = pattern.split('*').collect();
    if parts.len() == 1 {
        return pattern == name;
    }
    let (first, last) = (parts[0], parts[parts.len() - 1]);
    let Some(mut rest) = name.strip_prefix(first).and_then(|r| r.strip_suffix(last)) else {
        return false;
    };
    for p in &parts[1..parts.len() - 1] {
        let Some(i) = rest.find(p) else {
            return false;
        };
        rest = &rest[i + p.len()..];
    }
    true
}

/// Phần tên chung của một nhóm: bỏ đuôi ngẫu nhiên và mọi thứ từ chữ số đầu tiên.
fn family(name: &str) -> String {
    let cut = name.rfind(['-', '_', '.']).filter(|i| {
        name.len() - i == 7 && name[i + 1..].bytes().all(|b| b.is_ascii_alphanumeric())
    });
    let base = cut.map_or(name, |i| &name[..=i]);
    match base.find(|c: char| c.is_ascii_digit()) {
        Some(i) => format!("{}#", &base[..i]),
        None if cut.is_some() => format!("{base}#"),
        None => base.to_string(),
    }
}

/// Thư mục đã đổi tên để xóa ở lần trước nhưng chưa xóa xong.
fn is_leftover(name: &str) -> bool {
    name.strip_prefix("pxh-del-")
        .and_then(|r| r.strip_suffix(".deleting"))
        .is_some_and(|r| r.len() == 16 && r.bytes().all(|b| b.is_ascii_hexdigit()))
}

struct Measure {
    files: u64,
    bytes: u64,
    newest: SystemTime,
    repos: Vec<PathBuf>,
    unreadable: bool,
}

impl Measure {
    /// File giải nén mang ngày sửa cũ nhưng ngày tạo mới: lấy mốc muộn hơn.
    fn see(&mut self, m: &Metadata) {
        for t in [m.modified(), m.created()].into_iter().flatten() {
            self.newest = self.newest.max(t);
        }
        if !m.is_dir() {
            self.files += 1;
            self.bytes += m.len();
        }
    }
}

/// Đếm một mục, không đi theo liên kết.
fn measure(path: &Path, meta: &Metadata) -> Measure {
    let mut r = Measure {
        files: 0,
        bytes: 0,
        newest: UNIX_EPOCH,
        repos: vec![],
        unreadable: false,
    };
    r.see(meta);
    let mut stack = if meta.is_dir() {
        vec![path.to_path_buf()]
    } else {
        vec![]
    };
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            r.unreadable = true;
            continue;
        };
        for e in entries {
            let Ok((e, m)) = e.and_then(|e| e.metadata().map(|m| (e, m))) else {
                r.unreadable = true;
                continue;
            };
            r.see(&m);
            if e.file_name() == ".git" {
                r.repos.push(dir.clone());
            }
            if m.is_dir() {
                stack.push(e.path());
            }
        }
    }
    r
}

/// Repo còn thay đổi, còn stash, có commit chưa push, hoặc git không trả lời được.
fn unsaved(repo: &Path) -> bool {
    [
        &["status", "--porcelain"][..],
        &["stash", "list"],
        &[
            "log",
            "HEAD",
            "--branches",
            "--not",
            "--remotes",
            "--oneline",
            "-1",
        ],
    ]
    .iter()
    .any(|args| {
        // fsmonitor có thể chạy chương trình do chính repo chỉ định; khóa tùy chọn làm đổi mốc của index.
        Command::new("git")
            .args(["-c", "core.fsmonitor=false", "-C"])
            .arg(repo)
            .args(*args)
            .env("GIT_OPTIONAL_LOCKS", "0")
            .stdin(Stdio::null())
            .output()
            .map_or(true, |o| !o.status.success() || !o.stdout.is_empty())
    })
}

/// Dòng lệnh của mọi chương trình đang chạy, chữ thường, dấu `/`.
fn running() -> String {
    let out = if cfg!(windows) {
        Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", "[Console]::OutputEncoding = [Text.Encoding]::UTF8; Get-CimInstance Win32_Process | ForEach-Object { $_.CommandLine }"])
            .stdin(Stdio::null())
            .output()
    } else {
        Command::new("ps").args(["-axo", "args"]).output()
    };
    out.map(|o| {
        String::from_utf8_lossy(&o.stdout)
            .to_lowercase()
            .replace('\\', "/")
    })
    .unwrap_or_default()
}

/// Tên mục nằm trong một đường dẫn đang chạy, hoặc là mã phiên. Tên chỉ vô tình xuất hiện thì không tính.
fn is_running(name: &str, commands: &str) -> bool {
    let name = name.to_lowercase();
    let session = name.len() == 36
        && name.bytes().enumerate().all(|(i, b)| {
            if [8, 13, 18, 23].contains(&i) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        });
    if session && commands.contains(&name) {
        return true;
    }
    commands.match_indices(&format!("/{name}")).any(|(i, m)| {
        !commands[i + m.len()..]
            .starts_with(|c: char| c.is_alphanumeric() || matches!(c, '-' | '_' | '.'))
    })
}

/// Các mục xét riêng: con trực tiếp, riêng `claude/<nhóm>/<phiên>` thì xét từng phiên.
fn candidates(root: &Path) -> Vec<(PathBuf, Metadata)> {
    let list = |dir: &Path| -> Vec<(PathBuf, Metadata)> {
        fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| e.metadata().ok().map(|m| (e.path(), m)))
            .collect()
    };
    let mut out = vec![];
    for (path, meta) in list(root) {
        if meta.is_dir() && path.file_name().is_some_and(|n| n == "claude") {
            for (group, m) in list(&path) {
                if m.is_dir() {
                    out.extend(list(&group).into_iter().filter(|(_, m)| m.is_dir()));
                }
            }
        } else {
            out.push((path, meta));
        }
    }
    out
}

#[cfg(unix)]
fn is_mine(meta: &Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    home()
        .and_then(|h| fs::metadata(h).ok())
        .is_some_and(|h| h.uid() == meta.uid())
}
#[cfg(not(unix))]
fn is_mine(_: &Metadata) -> bool {
    true
}

fn scan(o: &Options, skipped: &mut Vec<String>) -> Vec<Item> {
    let asked = !o.roots.is_empty();
    let roots = if asked {
        o.roots.clone()
    } else {
        default_roots()
    };
    let commands = running();
    let cut = SystemTime::now() - Duration::from_secs(o.days * 86_400);
    let mut seen: Vec<PathBuf> = vec![];
    let mut items = vec![];
    for root in roots {
        let Ok(real) = fs::canonicalize(&root) else {
            skipped.push(format!("{}: không tìm thấy", text(&root)));
            continue;
        };
        if seen.contains(&real) {
            continue;
        }
        if !is_temp_root(&root) {
            skipped.push(format!("{}: không phải thư mục tạm", text(&root)));
            continue;
        }
        seen.push(real);
        for (path, meta) in candidates(&root) {
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            if !is_mine(&meta) || !o.only.is_empty() && !o.only.iter().any(|p| matches(p, &name)) {
                continue;
            }
            let m = measure(&path, &meta);
            let keep = if meta.file_type().is_symlink() {
                "liên kết".to_string()
            } else if is_leftover(&name) {
                String::new()
            } else if m.unreadable {
                "không đọc hết được".into()
            } else if m.newest > cut {
                format!("mới hơn {} ngày", o.days)
            } else if is_running(&name, &commands) {
                "đang chạy".into()
            } else if !o.include_repos && m.repos.iter().any(|r| unsaved(r)) {
                UNSAVED.into()
            } else {
                String::new()
            };
            items.push(Item {
                root: root.clone(),
                path,
                name,
                is_dir: meta.is_dir(),
                files: m.files,
                bytes: m.bytes,
                keep,
            });
        }
    }
    items
}

const UNSAVED: &str = "repo chưa commit hoặc chưa push";

/// Mã của đúng danh sách này: danh sách khác đi thì mã khác, nên không thể xóa thứ chưa cho người dùng xem.
fn code(items: &[&Item]) -> String {
    let mut paths: Vec<String> = items.iter().map(|i| text(&i.path)).collect();
    paths.sort();
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in paths.join("\n").bytes() {
        h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
    format!("{:06x}", h & 0x00ff_ffff)
}

fn total<'a>(items: impl IntoIterator<Item = &'a Item>) -> String {
    let (mut n, mut files, mut bytes) = (0, 0, 0);
    for i in items {
        n += 1;
        files += i.files;
        bytes += i.bytes;
    }
    format!(
        "{n} mục, {files} file, {:.1} MB",
        bytes as f64 / 1_048_576.0
    )
}

/// Lệnh xóa đúng danh sách vừa in, kèm lại mọi tùy chọn đã dùng.
fn delete_command(o: &Options, code: &str) -> String {
    let mut s = String::from("pxh clean");
    for r in &o.roots {
        s += &format!(" --root \"{}\"", text(r));
    }
    if o.days != 7 {
        s += &format!(" --days {}", o.days);
    }
    if !o.only.is_empty() {
        s += &format!(" --only \"{}\"", o.only.join(","));
    }
    if o.include_repos {
        s += " --include-repos";
    }
    format!("{s} --delete {code}")
}

fn table(items: &[Item], skipped: &[String]) -> String {
    let mut out = vec![];
    let mut roots: BTreeMap<&Path, Vec<&Item>> = BTreeMap::new();
    for i in items {
        roots.entry(&i.root).or_default().push(i);
    }
    for (root, v) in &roots {
        out.push(format!("{}: {}", text(root), total(v.iter().copied())));
    }
    out.extend(skipped.iter().map(|s| format!("Bỏ qua {s}")));

    let go: Vec<&Item> = items.iter().filter(|i| i.keep.is_empty()).collect();
    out.push(format!("\nXÓA ĐƯỢC: {}", total(go.iter().copied())));
    let mut groups: BTreeMap<(&Path, String), Vec<&Item>> = BTreeMap::new();
    for i in &go {
        groups
            .entry((&i.root, family(&i.name)))
            .or_default()
            .push(i);
    }
    let mut groups: Vec<_> = groups.into_iter().collect();
    groups.sort_by_key(|(_, v)| std::cmp::Reverse(v.iter().map(|i| i.files).sum::<u64>()));
    for ((root, _), v) in groups.iter().take(30) {
        let name = if v.len() == 1 {
            v[0].name.clone()
        } else {
            family(&v[0].name)
        };
        out.push(format!(
            "  - {name} ({}): {}",
            root.file_name().unwrap_or_default().to_string_lossy(),
            total(v.iter().copied())
        ));
    }
    if groups.len() > 30 {
        out.push(format!("  - và {} nhóm nhỏ hơn", groups.len() - 30));
    }

    let mut kept: BTreeMap<&str, Vec<&Item>> = BTreeMap::new();
    for i in items.iter().filter(|i| !i.keep.is_empty()) {
        kept.entry(&i.keep).or_default().push(i);
    }
    if !kept.is_empty() {
        out.push("\nGIỮ LẠI:".into());
    }
    for (why, v) in kept {
        out.push(format!("  - {why}: {}", total(v.iter().copied())));
        if why == UNSAVED {
            out.extend(v.iter().map(|i| format!("      {}", text(&i.path))));
        }
    }
    out.join("\n")
}

/// Xóa một mục. Đổi tên trước: thư mục đang mở sẽ không đổi tên được và được giữ nguyên vẹn.
fn remove(item: &Item, n: usize) -> bool {
    if !item.is_dir {
        return fs::remove_file(&item.path).is_ok();
    }
    let gone = if is_leftover(&item.name) {
        item.path.clone()
    } else {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let id = (now.as_nanos() as u64).wrapping_add(n as u64);
        let to = item
            .path
            .with_file_name(format!("pxh-del-{id:016x}.deleting"));
        if fs::rename(&item.path, &to).is_err() {
            return false;
        }
        to
    };
    // `remove_dir_all` gỡ liên kết chứ không đi theo nó.
    fs::remove_dir_all(&gone).is_ok() || !gone.exists()
}

pub fn run(o: &Options) -> Result<String> {
    if o.days == 0 && o.only.is_empty() {
        return Err(PxhError::Validation(
            "`--days 0` phải đi kèm `--only <tên>` để không xóa đồ đang dùng".into(),
        ));
    }
    let mut skipped = vec![];
    let items = scan(o, &mut skipped);
    let go: Vec<&Item> = items.iter().filter(|i| i.keep.is_empty()).collect();
    let mut out = table(&items, &skipped);
    if go.is_empty() {
        out += "\n\nKhông có gì để xóa.";
        return Ok(out);
    }
    let code = code(&go);
    match o.delete.as_deref() {
        Some(c) if c == code || c == UNATTENDED => {}
        given => {
            if given.is_some() {
                out += "\n\nMÃ KHÔNG KHỚP: danh sách đã đổi so với lúc người dùng xem.";
            }
            out += &format!(
                "\n\nCHƯA XÓA GÌ. DỪNG Ở ĐÂY: đưa bảng trên cho người dùng (cả phần giữ lại) và hỏi có xóa không. Xóa rồi không lấy lại được.\nChỉ khi người dùng đồng ý sau khi xem bảng mới chạy: `{}`",
                delete_command(o, &code)
            );
            return Ok(out);
        }
    }
    let (done, busy): (Vec<_>, Vec<_>) = go
        .iter()
        .copied()
        .enumerate()
        .partition(|(n, i)| remove(i, *n));
    let mut out = format!("ĐÃ XÓA: {}", total(done.into_iter().map(|(_, i)| i)));
    if !busy.is_empty() {
        out += "\nCòn lại vì đang có chương trình mở (đóng chương trình đó rồi chạy lại, không tắt hộ):";
        for (_, i) in busy {
            out += &format!("\n  - {}", text(&i.path));
        }
    }
    let kept = total(items.iter().filter(|i| !i.keep.is_empty()));
    out += &format!("\nGiữ lại theo quy tắc: {kept}");
    Ok(out)
}

/// Đề chỉ nhờ dọn máy: engine trả đường ngắn thay vì lập kế hoạch viết code.
pub fn is_cleanup_request(prompt: &str) -> bool {
    use super::skill_pick::{find, padded, CLEANUP_TARGETS, SLOW_COMPUTER};
    // "Claude Code", "vibe code" là nguồn gốc của đồ tạm, không phải việc viết code.
    let p = padded(prompt)
        .replace(" claude code ", " ")
        .replace(" vibe code ", " ");
    let mut s = p.trim_start();
    while let Some(rest) = [
        "hãy ",
        "giúp tôi ",
        "giúp mình ",
        "giúp ",
        "nhờ bạn ",
        "bạn ",
        "please ",
        "làm ơn ",
        "tôi muốn ",
        "hay ",
        "giup toi ",
        "giup ",
    ]
    .iter()
    .find_map(|k| s.strip_prefix(k))
    {
        s = rest;
    }
    let Some((verb, rest)) = [
        "dọn ",
        "xóa ",
        "xoá ",
        "làm sạch ",
        "clean ",
        "clear ",
        "delete ",
        "don ",
        "xoa ",
    ]
    .iter()
    .find_map(|k| s.strip_prefix(k).map(|r| (*k, r))) else {
        return !has_code_work(&p) && find(&p, SLOW_COMPUTER).is_some();
    };
    let temp = find(&p, CLEANUP_TARGETS).is_some()
        && find(
            &p,
            &[
                "trong project",
                "trong dự án",
                "trong repo",
                "của project",
                "của dự án",
            ],
        )
        .is_none();
    !has_code_work(&p)
        && (temp || matches!(verb, "dọn " | "don " | "làm sạch ") && names_the_computer(rest))
}

/// Có việc viết code đi kèm thì để quy trình thường lo.
fn has_code_work(padded: &str) -> bool {
    [
        "hàm", "code", "test", "script", "module", "class", "function", "sửa", "thêm", "viết",
        "tạo",
    ]
    .iter()
    .any(|k| padded.contains(&format!(" {k} ")))
}

/// "máy", "laptop", "ổ C" đứng ngay sau "dọn"; không tính "máy chủ", "máy chơi", "giao diện cho máy tính".
fn names_the_computer(rest: &str) -> bool {
    let words: Vec<&str> = rest
        .split(' ')
        .filter(|w| {
            !matches!(
                *w,
                "" | "dẹp" | "sạch" | "giúp" | "tôi" | "mình" | "cái" | "con" | "hộ" | "rác"
            )
        })
        .collect();
    let at = |i: usize| words.get(i).copied().unwrap_or("");
    (0..2).any(|i| match at(i) {
        "laptop" => true,
        "máy" | "may" => !matches!(
            at(i + 1),
            "chủ" | "chơi" | "ảo" | "trạng" | "bay" | "in" | "khách" | "học" | "quét"
        ),
        "ổ" => matches!(at(i + 1), "c" | "d" | "đĩa" | "cứng"),
        _ => false,
    })
}

pub const CLEANUP_CARD: &str = "Đường ngắn: DỌN MÁY. Không tạo run, không sửa code; không cần `resume`, `add-check`, `verify`.
1. Chạy đúng `pxh clean`, không thêm gì: lệnh tự tìm Temp và CLAUDE-TEMP, chỉ đếm, không xóa.
2. Đưa bảng đó cho người dùng, nêu rõ cả những thứ được giữ lại và lý do, rồi DỪNG và hỏi có xóa không. Câu nhờ dọn ban đầu chưa phải là đồng ý với danh sách này.
3. Người dùng đồng ý thì chạy đúng lệnh in ở cuối bảng (có `--delete <mã>`). Không chạy lại `engine plan` cho câu đồng ý.
4. Báo số file trước và sau. Không hứa máy nhanh hơn bao nhiêu khi chưa đo.
Không tự viết lệnh hay script xóa (`rm -rf`, `Remove-Item`): chúng xóa cả repo chưa commit và thư mục đang mở. Không tắt chương trình của người dùng.
Đặt lịch dọn hằng tuần, hoặc dọn xong vẫn chậm: `pxh skills show temp-cleanup`.";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::testdir::TempDir;

    #[test]
    fn cleanup_requests_take_the_short_road() {
        for p in [
            "dọn CLAUDE-TEMP, TEMP do vibe coding để lại cho máy tính nhẹ",
            "hãy dọn máy giúp tôi",
            "giúp tôi dọn dẹp laptop",
            "dọn ổ C",
            "dọn CLAUDE-TEMP, TEMP cho nhẹ máy. Đường dẫn ở biến CLAUDE_CODE_TMPDIR và TEMP.",
            "dọn thư mục tmpdir của Claude Code",
            "dọn đồ vibe code để lại trong Temp",
            "xóa file tạm giúp tôi",
            "clean temp",
            "don thu muc temp giup toi",
            "máy khởi động chậm quá",
        ] {
            assert!(is_cleanup_request(p), "{p}");
        }
        for p in [
            "thêm lệnh dọn Temp",
            "dọn dẹp code trùng lặp",
            "xóa nút máy chơi",
            "dọn giao diện cho máy tính bảng",
            "dọn máy chủ cũ khỏi cấu hình",
            "xóa file tạm trong project",
            "sửa hàm xóa file tạm",
            "xóa hàm cũ",
            "làm game dọn rác",
            "tối ưu template",
        ] {
            assert!(!is_cleanup_request(p), "{p}");
        }
    }

    #[test]
    fn patterns_and_families() {
        assert!(matches("puppeteer_*", "Puppeteer_dev-Ab1xY1"));
        assert!(matches("*cache*", "node-compile-cache") && matches("a*b", "aXb"));
        assert!(!matches("a*b*a", "aba-") && !matches("ab*ba", "aba") && !matches("temp", "temp2"));
        assert_eq!(
            family("puppeteer_dev_chrome_profile-Ab1xY1"),
            "puppeteer_dev_chrome_profile-#"
        );
        assert_eq!(family("ed12ab"), "ed#");
        assert_eq!(family("Ảnh-chụp"), "Ảnh-chụp");
    }

    #[test]
    fn running_programs_are_matched_by_path_or_session() {
        let id = "0b5e6c1a-1111-4222-8333-94445555666a";
        let cmds = format!("node c:/temp/ho-so/x.js --resume {id} echo game-thu d:/temp/abc-2/run");
        assert!(is_running("ho-so", &cmds) && is_running(id, &cmds));
        assert!(
            !is_running("game-thu", &cmds) && !is_running("abc", &cmds) && !is_running("ho", &cmds)
        );
    }

    #[test]
    fn only_real_temp_folders_are_accepted() {
        let dir = TempDir::new("clean-root");
        for (name, ok) in [
            ("Temp", true),
            ("CLAUDE-TEMP", true),
            ("my tmp", true),
            ("attempt", false),
            ("Documents", false),
        ] {
            let p = dir.join(name);
            fs::create_dir_all(&p).unwrap();
            assert_eq!(is_temp_root(&p), ok, "{name}");
        }
        fs::create_dir_all(dir.join("Temp/.git")).unwrap();
        assert!(!is_temp_root(&dir.join("Temp")));
        assert!(!is_temp_root(Path::new("/")) && !is_temp_root(&home().unwrap()));
    }
}
