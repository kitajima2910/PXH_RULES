//! Việc làm game: âm thanh mp3 và so hình Blender là phần bắt buộc, có check riêng.
//!
//! Đo trên model nhỏ: khi chỉ nằm trong file hướng dẫn, cả hai quy tắc đều bị bỏ qua vì tiêu chí
//! "không thêm feature ngoài yêu cầu" của bước viết code được ưu tiên hơn.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use serde_json::Value;

use crate::engine::fingerprint::list;
use crate::engine::intent::Classification;
use crate::engine::plan::{is_write_step, Task};
use crate::engine::verify::{safe_join, Check};
use crate::services::skill_pick::{find, padded};

/// Nhạc nền, môi trường, hành động chính, giao diện.
const MIN_SOUNDS: usize = 4;
const SCOPE_AC: &str = "Không thêm dependency/feature ngoài yêu cầu";

/// Việc làm ra hình mới: cảnh, nhân vật, đồ vật.
const LOOKS: &[&str] = &[
    "cảnh",
    "khung cảnh",
    "màn chơi",
    "bản đồ mới",
    "thế giới",
    "khu rừng",
    "rừng",
    "thành phố",
    "ngôi làng",
    "ngôi nhà",
    "địa hình",
    "nhân vật",
    "kẻ địch",
    "quái",
    "quái vật",
    "boss",
    "zombie",
    "vũ khí",
    "đồ họa",
    "đồ hoạ",
    "scene",
    "world",
    "terrain",
    "character",
    "characters",
    "enemy",
    "enemies",
    "weapon",
    "weapons",
    "monster",
    "monsters",
    "graphics",
];

/// Thêm cách chơi: cần tiếng, không nhất thiết có hình mới.
const PLAY: &[&str] = &[
    "gameplay",
    "lối chơi",
    "cách chơi",
    "chiến đấu",
    "đòn đánh",
    "bắn súng",
    "kỹ năng",
    "vật phẩm",
    "level",
    "levels",
    "combat",
    "power up",
    "powerup",
];

const MAKE: &[&str] = &[
    "làm",
    "tạo",
    "dựng",
    "viết",
    "phát triển",
    "xây dựng",
    "lam",
    "tao",
    "dung",
    "viet",
    "build",
    "make",
    "create",
    "develop",
];

/// Từ được phép nằm giữa động từ và "game" trong "làm một con game 3D nhỏ".
const FILLER: &[&str] = &[
    "cho", "tôi", "mình", "một", "mot", "1", "con", "cái", "tựa", "bản", "ra", "a", "an", "the",
    "me", "new", "mới", "moi", "nhỏ", "nho", "small", "simple", "đơn", "giản", "mini", "web", "3d",
    "2d", "browser", "three.js",
];

/// Đề mở đầu bằng các từ này là chỉnh cái đang có, không làm thêm nội dung.
const TWEAK: &[&str] = &[
    "sửa", "đổi", "chỉnh", "giảm", "tăng", "xóa", "xoá", "bỏ", "gỡ", "tối", "tách", "refactor",
    "fix", "rename", "remove", "delete", "optimize", "tweak", "adjust", "test", "sua", "doi",
    "chinh", "giam", "tang", "xoa",
];

const NO_SOUND: &[&str] = &[
    "không cần âm thanh",
    "không có âm thanh",
    "không âm thanh",
    "không làm âm thanh",
    "không thêm âm thanh",
    "chưa cần âm thanh",
    "không cần tiếng",
    "không cần nhạc",
    "no sound",
    "no audio",
    "without sound",
    "without audio",
];

const NO_BLENDER: &[&str] = &[
    "không dùng blender",
    "không cần blender",
    "chưa cần blender",
    "no blender",
    "without blender",
];

/// Phần bắt buộc của đề này.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Needs {
    pub sound: bool,
    pub blender: bool,
}

/// "làm một con game 3D", "make a small game": làm cả game.
fn whole_game(prompt: &str) -> bool {
    let words: Vec<&str> = prompt.split_whitespace().collect();
    words.iter().enumerate().any(|(i, w)| {
        let joined = words.get(i + 1).map(|n| format!("{w} {n}"));
        let skip = if joined.as_deref().is_some_and(|j| MAKE.contains(&j)) {
            2
        } else if MAKE.contains(w) {
            1
        } else {
            return false;
        };
        let rest: Vec<&&str> = words[i + skip..]
            .iter()
            .skip_while(|w| FILLER.contains(w))
            .take(2)
            .collect();
        matches!(rest.as_slice(), [g, ..] if **g == "game")
            || matches!(rest.as_slice(), [a, b] if (**a == "trò" && **b == "chơi") || (**a == "tro" && **b == "choi"))
    })
}

fn is_tweak(prompt: &str) -> bool {
    prompt
        .split_whitespace()
        .find(|w| !["hãy", "hay", "giúp", "giup", "tôi", "mình", "please"].contains(w))
        .is_some_and(|w| TWEAK.contains(&w))
}

fn read_json(path: &Path) -> Value {
    fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(Value::Null)
}

fn has_dep(pkg: &Value, names: &[&str]) -> bool {
    ["dependencies", "devDependencies"]
        .iter()
        .any(|k| names.iter().any(|n| pkg[k].get(n).is_some()))
}

/// Trang web dùng three.js (showroom, trang giới thiệu) cũng được nhận là loại `game`, nên cần thêm
/// dấu hiệu trước khi đòi âm thanh.
fn is_game(prompt: &str, project_type: &str, root: &Path, pkg: &Value) -> bool {
    let says = |t: &str| find(&padded(t), &["game", "trò chơi"]).is_some();
    match read_json(&root.join(".pxh/config.json"))["projectType"].as_str() {
        Some("game") => return true,
        Some("website" | "tools" | "android") => return false,
        _ => {}
    }
    whole_game(prompt)
        || project_type == "game"
            && (says(prompt)
                || !root.join("package.json").exists()
                || has_dep(pkg, &["phaser"])
                || ["name", "description"]
                    .iter()
                    .any(|k| pkg[k].as_str().is_some_and(says))
                || fs::read_to_string(root.join("README.md")).is_ok_and(|t| says(&t)))
}

/// `blender`: máy có Blender chạy được.
pub fn needs(
    prompt: &str,
    class: &Classification,
    project_type: &str,
    root: &Path,
    blender: bool,
) -> Needs {
    let p = padded(prompt);
    if class.read_only || class.intent != "Build" || class.level == "quick" || is_tweak(&p) {
        return Needs::default();
    }
    let pkg = read_json(&root.join("package.json"));
    let whole = whole_game(&p);
    let looks = whole || find(&p, LOOKS).is_some();
    if !(looks || find(&p, PLAY).is_some()) || !is_game(&p, project_type, root, &pkg) {
        return Needs::default();
    }
    // Project đang dùng định dạng khác thì giữ nguyên, không bắt đổi sang mp3.
    let other_format = list(root)
        .iter()
        .filter(|f| {
            let f = f.to_lowercase();
            [".ogg", ".wav", ".m4a", ".opus", ".webm"]
                .iter()
                .any(|e| f.ends_with(e))
        })
        .count()
        >= 2;
    let is_3d = find(&p, &["2d"]).is_none()
        && (has_dep(&pkg, &["three", "@babylonjs/core", "@react-three/fiber"])
            || find(&p, &["3d", "three.js", "threejs", "blender"]).is_some());
    Needs {
        sound: !other_format && find(&p, NO_SOUND).is_none(),
        blender: blender && looks && is_3d && find(&p, NO_BLENDER).is_none(),
    }
}

/// Thư mục ảnh so sánh của run: nằm trong `.pxh/runs/` nên không vào git, không lẫn với lần trước.
pub fn compare_dir(run: &str) -> String {
    format!(".pxh/runs/{run}-so-hinh")
}

/// Gắn tiêu chí và check vào bước viết code.
pub fn apply(tasks: &mut [Task], needs: &Needs, run: &str) {
    if !needs.sound && !needs.blender {
        return;
    }
    let Some(t) = tasks.iter_mut().find(|t| is_write_step(&t.title)) else {
        return;
    };
    let names = match (needs.sound, needs.blender) {
        (true, true) => "Âm thanh mp3 và so hình Blender",
        (true, false) => "Âm thanh mp3",
        _ => "So hình Blender",
    };
    for a in t.acceptance.iter_mut().filter(|a| *a == SCOPE_AC) {
        *a = format!("{SCOPE_AC}. {names} nêu dưới đây LÀ một phần của yêu cầu, dù người dùng không nhắc tới; không được bỏ với lý do \"người dùng không yêu cầu\"");
    }
    if needs.sound {
        t.acceptance.push(format!("BẮT BUỘC có âm thanh: đọc `pxh skills show game-audio`, có ít nhất {MIN_SOUNDS} file `.mp3` thật (nhạc nền, môi trường, hành động chính, giao diện) và game phát chúng đúng lúc. Chưa có file thì dùng tiếng CC0 hoặc tiếng tổng hợp của skill đó"));
        t.checks.push(Check::GameAudio);
    }
    if needs.blender {
        let dir = compare_dir(run);
        t.acceptance.push(format!("BẮT BUỘC so hình Blender cho phần hình quan trọng nhất: đọc `pxh skills show blender-pipeline`, làm thêm một bản qua Blender headless, chụp hai bản trong game ở cùng góc máy rồi lưu `{dir}/hien-tai.png` và `{dir}/blender.png` (cùng cỡ). MỞ HAI ẢNH RA XEM, sau đó ghi `{dir}/ket-luan.md` có dòng `Chọn: blender` hoặc `Chọn: hiện tại` kèm lý do nhìn thấy trong ảnh. Bản Blender kém hơn thì giữ bản cũ, vẫn đạt"));
        t.checks.push(Check::BlenderCompare { dir });
    }
}

/// File bắt đầu bằng thẻ ID3 hoặc khung MPEG. Đổi đuôi một file .wav sang .mp3 thì không qua được.
fn is_mp3(bytes: &[u8]) -> bool {
    bytes.len() >= 400
        && (bytes.starts_with(b"ID3")
            || bytes[0] == 0xFF && bytes[1] & 0xE0 == 0xE0 && bytes[1] & 0x06 != 0)
}

pub fn audio_problems(root: &Path) -> Vec<String> {
    const CODE: &[&str] = &[
        ".js", ".mjs", ".ts", ".jsx", ".tsx", ".html", ".vue", ".svelte",
    ];
    let files = list(root);
    let (mut good, mut fake) = (BTreeSet::new(), Vec::new());
    for f in files.iter().filter(|f| f.to_lowercase().ends_with(".mp3")) {
        match fs::read(root.join(f)) {
            Ok(b) if is_mp3(&b) => {
                good.insert(b);
            }
            _ => fake.push(f.as_str()),
        }
    }
    let mut l = Vec::new();
    if !fake.is_empty() {
        l.push(format!("không phải file mp3 thật: {}", fake.join(", ")));
    }
    if good.len() < MIN_SOUNDS {
        l.push(format!("mới có {} file .mp3 thật, khác nhau; cần ít nhất {MIN_SOUNDS}: nhạc nền, môi trường, hành động chính, giao diện. Cách làm: `pxh skills show game-audio`", good.len()));
    }
    // Godot, Unity, Unreal gọi tiếng theo tên tài nguyên, không theo đuôi file.
    if root.join("package.json").exists() || root.join("index.html").exists() {
        let helper = |f: &str| {
            f.split('/')
                .any(|p| matches!(p, "tools" | "scripts" | "tests" | "test" | "dist" | "build"))
        };
        let plays = files
            .iter()
            .filter(|f| CODE.iter().any(|e| f.ends_with(e)) && !helper(f))
            .filter_map(|f| fs::read_to_string(root.join(f)).ok())
            .any(|t| t.contains(".mp3") || t.contains("sounds.json"));
        if !plays {
            l.push(
                "chưa thấy mã của game nạp file .mp3 nào (không tính tools/, scripts/, tests/)"
                    .into(),
            );
        }
    }
    l
}

/// Rộng và cao của ảnh PNG.
fn png_size(b: &[u8]) -> Option<(u32, u32)> {
    let n = |at: usize| {
        b.get(at..at + 4)
            .map(|x| u32::from_be_bytes([x[0], x[1], x[2], x[3]]))
    };
    b.starts_with(b"\x89PNG\r\n\x1a\n")
        .then(|| Some((n(16)?, n(20)?)))
        .flatten()
}

pub fn compare_problems(root: &Path, dir: &str) -> Vec<String> {
    let Some(at) = safe_join(root, dir) else {
        return vec![format!("đường dẫn không hợp lệ: {dir}")];
    };
    let mut l = Vec::new();
    let mut shots = Vec::new();
    for name in ["hien-tai.png", "blender.png"] {
        match fs::read(at.join(name)) {
            Err(_) => l.push(format!("chưa có `{dir}/{name}`")),
            Ok(b) => match png_size(&b) {
                None => l.push(format!("`{name}` không phải ảnh PNG")),
                Some((w, h)) if w.max(h) < 640 || w.min(h) < 360 => {
                    l.push(format!("`{name}` quá nhỏ ({w}x{h}), cần từ 640x360"));
                }
                Some(size) => shots.push((size, b)),
            },
        }
    }
    if let [(a, x), (b, y)] = shots.as_slice() {
        if a != b {
            l.push(format!(
                "hai ảnh khác cỡ ({}x{} và {}x{}): chụp lại cùng góc máy, cùng cỡ",
                a.0, a.1, b.0, b.1
            ));
        } else if x == y {
            l.push("hai ảnh giống hệt nhau: chưa phải hai bản".into());
        }
    }
    let text = fs::read_to_string(at.join("ket-luan.md")).unwrap_or_default();
    let choice = text.lines().find_map(|x| {
        let x = x
            .trim_matches(|c: char| !c.is_alphanumeric())
            .to_lowercase();
        x.strip_prefix("chọn").map(|r| {
            r.trim_matches(|c: char| !c.is_alphanumeric())
                .starts_with("blender")
                || r.contains("hiện tại")
        })
    });
    if choice != Some(true) {
        l.push(format!(
            "`{dir}/ket-luan.md` cần dòng `Chọn: blender` hoặc `Chọn: hiện tại`"
        ));
    } else if text.chars().count() < 80 {
        l.push("`ket-luan.md` chưa nêu lý do nhìn thấy trong ảnh".into());
    }
    l
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::intent::classify;
    use crate::engine::plan::decompose;
    use crate::engine::testdir::TempDir;

    const THREE_GAME: &str = r#"{"name":"game-rung","dependencies":{"three":"0.175"}}"#;

    fn project(pkg: &str) -> TempDir {
        let d = TempDir::new("game");
        if !pkg.is_empty() {
            fs::write(d.join("package.json"), pkg).unwrap();
        }
        d
    }

    fn ask(d: &Path, prompt: &str) -> (bool, bool) {
        let pt = crate::services::project::detect_project_context(d).project_type;
        let n = needs(prompt, &classify(prompt, &pt), &pt, d, true);
        (n.sound, n.blender)
    }

    #[test]
    fn building_a_game_needs_sound_and_a_blender_comparison() {
        let d = project(THREE_GAME);
        for p in [
            "Dựng cảnh rừng tả thực cho nhân vật đi dạo",
            "thêm kẻ địch mới biết đuổi theo người chơi",
            "làm một con game 3D bắn zombie",
            "add a new enemy character",
        ] {
            assert_eq!(ask(&d, p), (true, true), "{p}");
        }
        // Chưa có project vẫn nhận ra là làm game.
        let empty = project("");
        assert_eq!(ask(&empty, "tạo game Three.js bắn súng 3D"), (true, true));
        assert_eq!(ask(&empty, "tao mot game ban sung 3d"), (true, true));
        // Cách chơi mới không có hình mới; game 2D không dùng Blender.
        assert_eq!(ask(&d, "thêm vật phẩm hồi máu"), (true, false));
        let phaser = project(r#"{"dependencies":{"phaser":"3"}}"#);
        assert_eq!(ask(&phaser, "thêm màn chơi trong hang"), (true, false));
        assert_eq!(ask(&empty, "tạo game 2D xếp hình"), (true, false));
    }

    #[test]
    fn small_edits_and_other_projects_are_left_alone() {
        let d = project(THREE_GAME);
        for p in [
            "đổi màu áo nhân vật sang đỏ",
            "sửa lỗi nhân vật đi xuyên tường",
            "giảm tốc độ kẻ địch",
            "thêm nút tạm dừng",
            "thêm menu cài đặt cho game",
            "làm bảng điểm cho game",
            "refactor the enemy loader",
            "nhân vật đi như thế nào?",
            "review cảnh rừng",
        ] {
            assert_eq!(ask(&d, p), (false, false), "{p}");
        }
        // three.js trong trang giới thiệu không phải game.
        let site = project(r#"{"name":"showroom","dependencies":{"three":"0.175"}}"#);
        assert_eq!(ask(&site, "thêm cảnh phòng khách"), (false, false));
        let web = project(r#"{"dependencies":{"react":"19"}}"#);
        assert_eq!(ask(&web, "thêm trang nhân vật lịch sử"), (false, false));
        fs::create_dir_all(site.join(".pxh")).unwrap();
        let config = |t: &str| {
            fs::write(
                site.join(".pxh/config.json"),
                format!(r#"{{"projectType":"{t}"}}"#),
            )
            .unwrap();
        };
        config("game");
        assert_eq!(ask(&site, "thêm cảnh phòng khách"), (true, true));
        config("website");
        assert!(ask(&d, "thêm cảnh hang động").0);
        assert_eq!(ask(&site, "thêm cảnh cho game"), (false, false));
    }

    #[test]
    fn the_user_and_the_machine_can_rule_them_out() {
        let d = project(THREE_GAME);
        assert_eq!(
            ask(&d, "thêm cảnh hang động, không cần âm thanh"),
            (false, true)
        );
        assert_eq!(
            ask(&d, "thêm cảnh hang động, không dùng Blender"),
            (true, false)
        );
        let p = "thêm cảnh hang động";
        assert!(!needs(p, &classify(p, "game"), "game", &d, false).blender);
        for f in ["a.ogg", "b.ogg"] {
            fs::write(d.join(f), "x").unwrap();
        }
        assert!(!ask(&d, p).0, "project đang dùng định dạng khác");
    }

    #[test]
    fn criteria_and_checks_go_to_the_writing_step() {
        let d = project(THREE_GAME);
        let class = classify("thêm cảnh hang động", "game");
        let mut tasks = decompose(&class, &d);
        let plain = decompose(&class, &d);
        let all = Needs {
            sound: true,
            blender: true,
        };
        apply(&mut tasks, &Needs::default(), "r1");
        assert_eq!(tasks.len(), plain.len());
        apply(&mut tasks, &all, "r1");
        let t = tasks.iter().find(|t| is_write_step(&t.title)).unwrap();
        assert!(t.checks.contains(&Check::GameAudio));
        assert!(t.checks.contains(&Check::BlenderCompare {
            dir: ".pxh/runs/r1-so-hinh".into()
        }));
        let text = t.acceptance.join("\n");
        assert!(text.contains("LÀ một phần của yêu cầu"), "{text}");
        assert!(text.contains("game-audio") && text.contains("blender-pipeline"));
        let others = tasks.iter().filter(|x| x.id != t.id);
        assert!(others
            .zip(&plain)
            .all(|(a, _)| !a.checks.contains(&Check::GameAudio)));
    }

    fn mp3(seed: u8) -> Vec<u8> {
        let mut b = vec![seed; 600];
        b[..4].copy_from_slice(&[0xFF, 0xFB, 0x90, 0x64]);
        b
    }

    #[test]
    fn sound_files_must_be_real_different_and_played() {
        let d = project(THREE_GAME);
        assert_eq!(audio_problems(&d).len(), 2);
        fs::create_dir_all(d.join("public/audio")).unwrap();
        fs::create_dir_all(d.join("src")).unwrap();
        fs::create_dir_all(d.join("tools")).unwrap();
        let put = |n: &str, b: &[u8]| fs::write(d.join("public/audio").join(n), b).unwrap();
        for n in ["a", "b", "c", "d"] {
            put(&format!("{n}.mp3"), &mp3(1));
        }
        fs::write(d.join("tools/get.js"), "'x.mp3'").unwrap();
        let l = audio_problems(&d).join("\n");
        assert!(
            l.contains("mới có 1 file") && l.contains("chưa thấy mã"),
            "{l}"
        );
        for (i, n) in ["a", "b", "c"].iter().enumerate() {
            put(&format!("{n}.mp3"), &mp3(i as u8 + 2));
        }
        fs::write(d.join("src/audio.js"), "load(`/audio/${n}.mp3`)").unwrap();
        assert!(audio_problems(&d).is_empty(), "{:?}", audio_problems(&d));
        // .wav đổi đuôi, file rỗng.
        put("a.mp3", &[b"RIFF".as_slice(), &[0; 600]].concat());
        put("b.mp3", b"");
        let l = audio_problems(&d).join("\n");
        assert!(l.contains("a.mp3") && l.contains("b.mp3"), "{l}");
    }

    fn png(w: u32, h: u32, seed: u8) -> Vec<u8> {
        let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        b.extend(w.to_be_bytes());
        b.extend(h.to_be_bytes());
        b.push(seed);
        b
    }

    #[test]
    fn comparison_needs_two_shots_and_a_reasoned_choice() {
        let d = project(THREE_GAME);
        let dir = compare_dir("r1");
        assert_eq!(compare_problems(&d, &dir).len(), 3);
        let at = d.join(&dir);
        fs::create_dir_all(&at).unwrap();
        let put = |n: &str, b: &[u8]| fs::write(at.join(n), b).unwrap();
        let why =
            "Lý do: mái hiên và khe gỗ có bóng rõ hơn, viền mái không còn gãy khúc như bản cũ.";
        put("hien-tai.png", &png(1280, 720, 1));
        put("blender.png", &png(1280, 720, 1));
        put(
            "ket-luan.md",
            format!("**Chọn: Blender**\n{why}").as_bytes(),
        );
        assert!(compare_problems(&d, &dir).join("").contains("giống hệt"));
        put("blender.png", &png(1280, 720, 2));
        assert!(compare_problems(&d, &dir).is_empty());
        put("ket-luan.md", format!("- Chọn: hiện tại\n{why}").as_bytes());
        assert!(compare_problems(&d, &dir).is_empty());
        for (text, part) in [
            ("Chọn: blender", "lý do"),
            ("Chọn: blender hoặc", "lý do"),
            (why, "cần dòng"),
            ("", "cần dòng"),
        ] {
            put("ket-luan.md", text.as_bytes());
            assert!(compare_problems(&d, &dir).join("").contains(part), "{text}");
        }
        put("blender.png", &png(800, 600, 2));
        assert!(compare_problems(&d, &dir).join("").contains("khác cỡ"));
        put("blender.png", &png(64, 64, 2));
        assert!(compare_problems(&d, &dir).join("").contains("quá nhỏ"));
        put("blender.png", b"RIFFxxxxWEBP");
        assert!(compare_problems(&d, &dir)
            .join("")
            .contains("không phải ảnh PNG"));
        assert!(!compare_problems(&d, "../x").is_empty());
    }
}
