//! Tự mở game để chụp và đo, thay vì tin ảnh và con số do model đưa.
//!
//! Đo trên model nhỏ: khi chỉ đòi có file, model nộp ảnh dựng sẵn trong Blender, hai ảnh gần như giống
//! nhau, hoặc số tam giác "ước tính" thấp hơn thực tế.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::engine::exec::run_with_timeout;
use crate::engine::fingerprint::{tree, Fnv};
use crate::engine::game::kept_as_no_better;
use crate::engine::verify::safe_join;

const SCRIPT: &str = include_str!("measure-game.mjs");
const PAGE_SCRIPT: &str = include_str!("check-page.mjs");
const LOOP_SCRIPT: &str = include_str!("check-loop.mjs");
/// Thường mất 10-30 giây. Ngắn hơn giới hạn 2 phút của tool chạy lệnh trong agent.
const TIMEOUT: Duration = Duration::from_secs(110);
const RECORD: &str = "do.json";
/// Lượt đo tam giác; hai lượt còn lại là hai ảnh cần so.
pub const TRIANGLES: &str = "do";
pub const CURRENT: &str = "hien-tai";
pub const BLENDER: &str = "blender";
/// Một ô 16x16 điểm ảnh coi là khác khi một kênh màu lệch quá mức này.
const CELL_DIFF: u8 = 12;
/// Phần ảnh phải khác. Đo trên 6 cặp ảnh thật: cặp không nhìn ra khác biệt lệch dưới 2%, cặp thay hẳn
/// ngôi nhà ở xa lệch 6%.
const MIN_CHANGED: f64 = 0.03;
/// Vật nhỏ nhưng thấy rõ (thêm ống khói): các ô liền nhau đều lệch mạnh. Đo trên 12 cặp ảnh thật với mức
/// 30: ống khói được 24 ô liền nhau, bốn cặp không nhìn ra khác biệt được 0 ô.
const STRONG_DIFF: u8 = 30;
const MIN_SPOT: usize = 12;
/// Số ô mỗi hàng; phải khớp `COLS` trong measure-game.mjs.
const COLS: usize = 80;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Measure {
    /// Mã nguồn lúc đo; đổi rồi thì số cũ không còn giá trị.
    pub tree: String,
    pub url: String,
    /// Địa chỉ do người gọi đưa, dùng lại cho lần đo sau.
    pub given_url: Option<String>,
    pub peak: u64,
    pub still: u64,
    pub frames: u64,
    /// Dung lượng model và texture đã tải.
    pub bytes: u64,
    pub assets: BTreeMap<String, String>,
    pub errors: Vec<String>,
    /// Dấu vân tay của file ảnh đã chụp.
    pub image: String,
    /// Màu trung bình từng ô (hex) của ảnh, và của khung hình chụp sau đó gần một giây.
    pub grid: String,
    pub moved: String,
    /// Lần mở đầu bị kẹt ở đâu, nếu phải mở lại trình duyệt.
    pub retried: String,
}

fn hash(bytes: &[u8]) -> String {
    let mut h = Fnv::new();
    h.write(bytes);
    h.hex()
}

fn find_browser() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("PXH_BROWSER") {
        return Some(PathBuf::from(p)).filter(|p| p.is_file());
    }
    let mut all: Vec<PathBuf> = Vec::new();
    if cfg!(windows) {
        for var in ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"] {
            let Some(base) = std::env::var_os(var).map(PathBuf::from) else {
                continue;
            };
            all.push(base.join("Microsoft/Edge/Application/msedge.exe"));
            all.push(base.join("Google/Chrome/Application/chrome.exe"));
        }
    } else {
        for app in ["Google Chrome", "Microsoft Edge", "Chromium"] {
            all.push(format!("/Applications/{app}.app/Contents/MacOS/{app}").into());
        }
        let path = std::env::var_os("PATH").unwrap_or_default();
        for dir in std::env::split_paths(&path) {
            for name in [
                "google-chrome",
                "chromium",
                "chromium-browser",
                "microsoft-edge",
            ] {
                all.push(dir.join(name));
            }
        }
    }
    all.into_iter().find(|p| p.is_file())
}

fn node_major() -> Option<u32> {
    let r = run_with_timeout(
        "node",
        &["--version".into()],
        Path::new("."),
        Duration::from_secs(5),
    );
    let v = r.output.trim().strip_prefix('v')?;
    v.split('.').next()?.parse().ok()
}

/// Máy có Node 22 trở lên và Edge hoặc Chrome.
pub fn available() -> bool {
    static FOUND: OnceLock<bool> = OnceLock::new();
    *FOUND.get_or_init(|| find_browser().is_some() && node_major().is_some_and(|v| v >= 22))
}

fn load(root: &Path, dir: &str) -> BTreeMap<String, Measure> {
    safe_join(root, dir)
        .and_then(|d| fs::read_to_string(d.join(RECORD)).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// Đường dẫn model và texture mà game đã nạp ở các lần mở gần nhất.
pub fn loaded_assets(root: &Path, dir: &str) -> BTreeSet<String> {
    load(root, dir)
        .into_values()
        .flat_map(|m| m.assets.into_keys())
        .collect()
}

/// Mở project bằng trình duyệt chạy ẩn và trả về JSON kết quả. `extra` quyết định đo game hay kiểm trang.
pub fn open(
    root: &Path,
    at: &Path,
    name: &str,
    extra: serde_json::Value,
) -> Result<String, String> {
    let browser = find_browser().ok_or("không tìm thấy Edge hoặc Chrome trên máy")?;
    if node_major().is_none_or(|v| v < 22) {
        return Err("cần Node.js 22 trở lên để engine tự mở trang".into());
    }
    let io = |e: std::io::Error| format!("không ghi được vào {}: {e}", at.display());
    // Mỗi lượt một thư mục làm việc: hai lượt chạy cùng lúc không giẫm lên nhau.
    let work = at.join(format!("{name}-tam"));
    fs::create_dir_all(&work).map_err(io)?;
    let (script, out) = (work.join("do-game.mjs"), work.join("ket-qua.json"));
    fs::write(&script, SCRIPT).map_err(io)?;
    fs::write(work.join("check-page.mjs"), PAGE_SCRIPT).map_err(io)?;
    fs::write(work.join("check-loop.mjs"), LOOP_SCRIPT).map_err(io)?;
    let _ = fs::remove_file(&out);
    let mut options = json!({
        "root": full(root), "browser": browser, "work": full(&work), "out": full(&out),
    });
    if let (Some(o), Some(e)) = (options.as_object_mut(), extra.as_object()) {
        o.extend(e.clone());
    }
    let r = run_with_timeout(
        "node",
        &[full(&script).display().to_string(), options.to_string()],
        root,
        TIMEOUT,
    );
    let found = fs::read_to_string(&out);
    let stage = fs::read_to_string(work.join("buoc.txt")).unwrap_or_default();
    // Máy bận: trình duyệt vừa tắt có thể còn giữ hồ sơ tạm thêm một lúc.
    for _ in 0..20 {
        if fs::remove_dir_all(&work).is_ok() || !work.exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    if r.success {
        return found.map_err(|_| "không đọc được kết quả đo".into());
    }
    Err(if r.timed_out {
        format!(
            "mở quá {} giây chưa xong, đang ở bước \"{stage}\"",
            TIMEOUT.as_secs()
        )
    } else {
        r.output.trim().to_string()
    })
}

pub fn full(p: &Path) -> PathBuf {
    std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf())
}

/// Mở game thật và ghi kết quả vào `<dir>/do.json`; hai lượt chụp còn ghi `<dir>/<name>.png`.
pub fn measure(
    root: &Path,
    dir: &str,
    name: &str,
    path: Option<&str>,
    url: Option<&str>,
) -> Result<Measure, String> {
    measure_at(root, dir, name, path, url, None)
}

/// `saved`: địa chỉ nhớ từ lần trước, chỉ dùng khi server đó còn chạy.
fn measure_at(
    root: &Path,
    dir: &str,
    name: &str,
    path: Option<&str>,
    url: Option<&str>,
    saved: Option<&str>,
) -> Result<Measure, String> {
    let at = safe_join(root, dir).ok_or_else(|| format!("đường dẫn không hợp lệ: {dir}"))?;
    let io = |e: std::io::Error| format!("không ghi được vào {dir}: {e}");
    let png = at.join(format!("{name}.png"));
    let source = tree(root);
    let shoots = name != TRIANGLES;
    let options = json!({ "png": shoots.then(|| full(&png)), "walk": !shoots, "path": path, "url": url.or(saved), "saved": url.is_none() });
    let found = open(root, &at, name, options).map_err(|e| format!("không đo được game: {e}"))?;
    let mut m: Measure = serde_json::from_str(&found).map_err(|_| "không đọc được kết quả đo")?;
    m.tree = source;
    m.given_url = url.or(saved).map(String::from);
    if shoots {
        m.image = hash(&fs::read(&png).map_err(io)?);
    }
    // Đọc lại ngay trước khi ghi để không làm mất kết quả của lượt khác.
    let mut all = load(root, dir);
    all.insert(name.into(), m.clone());
    let text = serde_json::to_string(&all).map_err(|e| e.to_string())?;
    fs::write(at.join(RECORD), text).map_err(io)?;
    Ok(m)
}

/// 331560 -> "331.560".
fn number(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(c);
    }
    out
}

const NOTHING_DRAWN: &str = "không thấy game vẽ tam giác nào: kiểm tra trang có mở được không, có cần bấm nút nào để vào chơi không";

pub fn describe(m: &Measure) -> String {
    let mut l = vec![format!(
        "{}: khung nặng nhất {} tam giác (tính cả bóng đổ), tải {:.1} MB model và texture",
        m.url,
        number(m.peak),
        m.bytes as f64 / 1_048_576.0
    )];
    if m.peak == 0 {
        l.push(format!("CHÚ Ý: {NOTHING_DRAWN}"));
    }
    if !m.retried.is_empty() {
        l.push(format!(
            "Lần mở đầu bị kẹt, đã tự mở lại trình duyệt và đo được. Kẹt ở {}",
            m.retried
        ));
    }
    if !m.errors.is_empty() {
        l.push(format!("Lỗi trong trang: {}", m.errors.join("; ")));
    }
    l.join("\n")
}

/// Số tam giác đo trên đúng mã nguồn hiện tại. Trả câu mô tả khi đạt.
pub fn triangles(root: &Path, dir: &str, max: u64) -> Result<String, Vec<String>> {
    let last = load(root, dir).remove(TRIANGLES);
    let m = match last {
        Some(m) if m.tree == tree(root) && m.peak > 0 => m,
        last => {
            let url = last.and_then(|m| m.given_url);
            measure_at(root, dir, TRIANGLES, None, None, url.as_deref()).map_err(|e| {
                vec![format!("{e}\nGame cần cách mở riêng thì tự chạy nó rồi: `pxh engine shot do --url http://localhost:<cổng>`")]
            })?
        }
    };
    judge(&m, max)
}

fn judge(m: &Measure, max: u64) -> Result<String, Vec<String>> {
    if m.peak == 0 {
        let mut l = vec![NOTHING_DRAWN.to_string()];
        l.extend(m.errors.iter().map(|e| format!("lỗi trong trang: {e}")));
        return Err(l);
    }
    if m.peak > max {
        return Err(vec![format!(
            "khung nặng nhất {} tam giác, mức cho phép {} (engine tự đo, tính cả bóng đổ; đứng yên lúc đầu là {}). Giảm theo thứ tự: tắt castShadow của cỏ và vật ở xa, bớt bản sao ngoài tầm nhìn, giảm lưới vật lặp lại nhiều nhất; không đổi sang low-poly. Báo cáo dùng số này, không dùng số ước tính",
            number(m.peak),
            number(max),
            number(m.still)
        )]);
    }
    Ok(format!(
        "engine tự đo: {}, mức cho phép {}. Đo trên trình duyệt chạy ẩn, chưa đo FPS trên điện thoại thật",
        describe(m),
        number(max)
    ))
}

/// Phần ảnh khác nhau giữa hai bản và cụm ô liền nhau lớn nhất khác hẳn nhau; bỏ qua chỗ tự chuyển động
/// (lá cây, nước).
fn changed(a: &Measure, b: &Measure) -> Option<(f64, usize)> {
    let cells = |s: &str| -> Option<Vec<[u8; 3]>> {
        let v: Option<Vec<u8>> = (0..s.len() / 2)
            .map(|i| u8::from_str_radix(s.get(i * 2..i * 2 + 2)?, 16).ok())
            .collect();
        Some(v?.as_chunks::<3>().0.to_vec())
    };
    let gap = |x: &[u8; 3], y: &[u8; 3]| (0..3).map(|k| x[k].abs_diff(y[k])).max().unwrap_or(0);
    let (a1, a2, b1, b2) = (
        cells(&a.grid)?,
        cells(&a.moved)?,
        cells(&b.grid)?,
        cells(&b.moved)?,
    );
    let n = a1.len();
    if n == 0 || [&a2, &b1, &b2].iter().any(|v| v.len() != n) {
        return None;
    }
    let differs = |i: usize, least: u8| {
        let noise = gap(&a1[i], &a2[i]).max(gap(&b1[i], &b2[i]));
        gap(&a1[i], &b1[i]) > least.max(noise.saturating_mul(2))
    };
    let count = (0..n).filter(|&i| differs(i, CELL_DIFF)).count();
    let mut strong: Vec<bool> = (0..n).map(|i| differs(i, STRONG_DIFF)).collect();
    Some((count as f64 / n as f64, largest_spot(&mut strong)))
}

/// Số ô của cụm liền nhau (trên, dưới, trái, phải) lớn nhất. Xóa dần các ô đã đếm.
fn largest_spot(on: &mut [bool]) -> usize {
    let mut best = 0;
    for first in 0..on.len() {
        let (mut size, mut todo) = (0, vec![first]);
        while let Some(i) = todo.pop() {
            if !std::mem::take(&mut on[i]) {
                continue;
            }
            size += 1;
            if i % COLS > 0 {
                todo.push(i - 1);
            }
            if i % COLS + 1 < COLS && i + 1 < on.len() {
                todo.push(i + 1);
            }
            if i >= COLS {
                todo.push(i - COLS);
            }
            if i + COLS < on.len() {
                todo.push(i + COLS);
            }
        }
        best = best.max(size);
    }
    best
}

fn looks_same((share, spot): (f64, usize)) -> bool {
    share < MIN_CHANGED && spot < MIN_SPOT
}

/// Hai ảnh đã chụp không khác nhau tới mức nhìn ra được.
pub fn no_visible_change(root: &Path, dir: &str) -> bool {
    let all = load(root, dir);
    all.get(CURRENT)
        .zip(all.get(BLENDER))
        .and_then(|(a, b)| changed(a, b))
        .is_some_and(looks_same)
}

/// Hai ảnh có phải chụp trong game, từ hai bản khác nhau; không nhìn ra khác nhau thì kết luận phải nói thật.
pub fn pair_problems(root: &Path, dir: &str) -> Vec<String> {
    let all = load(root, dir);
    let mut l = Vec::new();
    for name in [CURRENT, BLENDER] {
        let file = safe_join(root, dir).and_then(|d| fs::read(d.join(format!("{name}.png"))).ok());
        match (all.get(name), file) {
            (Some(m), Some(f)) if m.image == hash(&f) => {
                if m.peak == 0 {
                    l.push(format!("`{name}.png`: {NOTHING_DRAWN}"));
                }
            }
            // Thiếu file thì bước kiểm file đã nêu.
            (_, None) => {}
            _ => l.push(format!("`{name}.png` không phải ảnh do engine chụp trong game (ảnh dựng bằng Blender không tính, vì không đưa vào game được). Đặt đúng bản đó vào game rồi chạy `pxh engine shot {name}`")),
        }
    }
    if !l.is_empty() {
        return l;
    }
    let (Some(a), Some(b)) = (all.get(CURRENT), all.get(BLENDER)) else {
        return l;
    };
    let old: Vec<&String> = a.assets.values().collect();
    if b.assets.values().all(|h| old.contains(&h)) {
        l.push("lúc chụp bản Blender, game không nạp model hay texture nào mới so với bản hiện tại: file từ Blender chưa được đưa vào game. Đổi đường dẫn model sang file mới rồi chụp lại".into());
        return l;
    }
    match changed(a, b) {
        Some(d @ (share, _)) if looks_same(d) && !kept_as_no_better(root, dir) => l.push(format!(
            "hai ảnh gần như giống nhau: chỉ {:.1}% ảnh khác nhau nhìn thấy được. Chọn một: (a) bản Blender đúng là không đẹp hơn thì giữ bản cũ, ghi vào `ket-luan.md` hai dòng `Chọn: hiện tại` và `Khác biệt: không`; giảm lưới cho nhẹ vẫn được dùng trong game nhưng không tính là làm đẹp; (b) làm bản Blender khác hẳn: thêm chi tiết, bo cạnh, texture, đưa camera lại gần, rồi chụp lại cả hai",
            share * 100.0
        )),
        None => l.push("thiếu số liệu so ảnh: chụp lại cả hai bằng `pxh engine shot`".into()),
        _ => {}
    }
    l
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::testdir::TempDir;

    const DIR: &str = ".pxh/runs/r1-so-hinh";

    /// `n` ô đầu có màu `value`, còn lại màu 100.
    fn grid(n: usize, value: u8) -> String {
        (0..1000)
            .map(|i| format!("{:02x}", if i < n { value } else { 100 }).repeat(3))
            .collect()
    }

    fn shot(asset: &str, grid: String) -> Measure {
        Measure {
            peak: 5000,
            assets: [("/nha.glb".to_string(), asset.to_string())].into(),
            image: hash(asset.as_bytes()),
            moved: grid.clone(),
            grid,
            ..Default::default()
        }
    }

    fn put(d: &TempDir, a: &Measure, b: &Measure) {
        let at = d.join(DIR);
        fs::create_dir_all(&at).unwrap();
        for (name, m) in [(CURRENT, a), (BLENDER, b)] {
            fs::write(at.join(format!("{name}.png")), &m.assets["/nha.glb"]).unwrap();
        }
        let all: BTreeMap<_, _> = [(CURRENT, a), (BLENDER, b)].into();
        fs::write(at.join(RECORD), serde_json::to_string(&all).unwrap()).unwrap();
    }

    #[test]
    fn shots_must_come_from_the_game_with_a_new_visible_model() {
        let d = TempDir::new("shot");
        let a = shot("cu", grid(0, 0));
        let good = shot("moi", grid(60, 160));
        put(&d, &a, &good);
        assert!(
            pair_problems(&d, DIR).is_empty(),
            "{:?}",
            pair_problems(&d, DIR)
        );
        // Khác ít quá, hoặc khác quá nhẹ.
        for g in [grid(8, 160), grid(20, 125), grid(900, 108)] {
            put(&d, &a, &shot("moi", g));
            assert!(pair_problems(&d, DIR)
                .join("")
                .contains("gần như giống nhau"));
        }
        // Nói thật là không khác và giữ bản cũ thì được; vẫn khen bản Blender thì không.
        let say = |t: &str| fs::write(d.join(DIR).join("ket-luan.md"), t).unwrap();
        assert!(no_visible_change(&d, DIR));
        say("Chọn: blender\nKhác biệt: không");
        assert_eq!(pair_problems(&d, DIR).len(), 1);
        say("Chọn: hiện tại\nLý do: đẹp hơn");
        assert_eq!(pair_problems(&d, DIR).len(), 1);
        say("- **Chọn: hiện tại**\n- **Khác biệt:** không, hai ảnh như nhau");
        assert!(pair_problems(&d, DIR).is_empty());
        // Chưa đưa bản Blender vào game thì nói gì cũng không được.
        put(&d, &a, &shot("cu", grid(0, 0)));
        assert!(pair_problems(&d, DIR)
            .join("")
            .contains("chưa được đưa vào game"));
        fs::remove_file(d.join(DIR).join("ket-luan.md")).unwrap();
        // Vật nhỏ nhưng thấy rõ: 20 ô trong 1000 là 2%, dưới mức 3%.
        put(&d, &a, &shot("moi", grid(20, 160)));
        assert!(pair_problems(&d, DIR).is_empty());
        // Khác vì xoay camera mà không đổi model.
        put(&d, &a, &shot("cu", grid(500, 160)));
        assert!(pair_problems(&d, DIR)
            .join("")
            .contains("chưa được đưa vào game"));
        // Ảnh Cycles chép đè lên ảnh engine chụp; ảnh chưa từng được engine chụp.
        put(&d, &a, &good);
        fs::write(d.join(DIR).join("blender.png"), "anh cycles").unwrap();
        assert!(pair_problems(&d, DIR)
            .join("")
            .contains("pxh engine shot blender"));
        fs::remove_file(d.join(DIR).join(RECORD)).unwrap();
        assert_eq!(pair_problems(&d, DIR).len(), 2);
        // Trang không vẽ gì.
        put(
            &d,
            &a,
            &Measure {
                peak: 0,
                ..good.clone()
            },
        );
        assert!(pair_problems(&d, DIR).join("").contains("vẽ tam giác nào"));
    }

    #[test]
    fn moving_leaves_are_not_a_difference() {
        let a = Measure {
            moved: grid(300, 140),
            ..shot("cu", grid(0, 0))
        };
        let b = shot("moi", grid(300, 160));
        assert_eq!(changed(&a, &b), Some((0.0, 0)));
        assert_eq!(changed(&shot("cu", grid(0, 0)), &b), Some((0.3, 300)));
        assert_eq!(changed(&a, &shot("moi", String::new())), None);
    }

    #[test]
    fn only_touching_cells_make_a_spot() {
        let spot = |at: &[usize]| {
            let mut on = vec![false; COLS * 45];
            at.iter().for_each(|&i| on[i] = true);
            largest_spot(&mut on)
        };
        assert_eq!(spot(&[]), 0);
        // Hai ô chéo nhau, và ô cuối hàng với ô đầu hàng sau: không liền nhau.
        assert_eq!(spot(&[0, COLS + 1]), 1);
        assert_eq!(spot(&[COLS - 1, COLS]), 1);
        // Khối 2x2 và một dải dọc 3 ô ở góc cuối.
        let end = COLS * 45 - 1;
        assert_eq!(spot(&[5, 6, 85, 86, end, end - COLS, end - 2 * COLS]), 4);
        // Nhiễu rải rác nhiều ô vẫn không phải một vật.
        let dots: Vec<usize> = (0..COLS * 45).step_by(3).collect();
        assert!(spot(&dots[..20]) < MIN_SPOT);
        assert!(SCRIPT.contains(&format!("COLS = {COLS},")));
    }

    #[test]
    fn triangle_limit_uses_a_fresh_measurement() {
        let d = TempDir::new("shot-tri");
        fs::write(d.join("main.js"), "1").unwrap();
        fs::create_dir_all(d.join(DIR)).unwrap();
        let save = |m: Measure| {
            let all: BTreeMap<_, _> = [(TRIANGLES, m)].into();
            fs::write(
                d.join(DIR).join(RECORD),
                serde_json::to_string(&all).unwrap(),
            )
            .unwrap();
        };
        let m = Measure {
            tree: tree(&d),
            peak: 331_560,
            still: 290_000,
            ..Default::default()
        };
        save(m.clone());
        let e = triangles(&d, DIR, 300_000).unwrap_err().join("");
        assert!(e.contains("331.560") && e.contains("300.000"), "{e}");
        assert!(triangles(&d, DIR, 400_000).unwrap().contains("331.560"));
        assert!(judge(&Measure::default(), 300_000).is_err());
        // Đổi mã thì phải đo lại; ở đây không có game nào để mở nên không được dùng số cũ.
        fs::write(d.join("main.js"), "2").unwrap();
        assert!(triangles(&d, DIR, 400_000).is_err());
    }
}
