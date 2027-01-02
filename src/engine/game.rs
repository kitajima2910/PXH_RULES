//! Việc làm game: âm thanh mp3 và so hình Blender là phần bắt buộc, có check riêng.
//!
//! Đo trên model nhỏ: khi chỉ nằm trong file hướng dẫn, cả hai quy tắc đều bị bỏ qua vì tiêu chí
//! "không thêm feature ngoài yêu cầu" của bước viết code được ưu tiên hơn.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use serde_json::Value;

use crate::engine::brief::{self, Stage};
use crate::engine::fingerprint::list;
use crate::engine::intent::Classification;
use crate::engine::listen;
use crate::engine::plan::{is_write_step, Task};
use crate::engine::verify::{safe_join, Check};
use crate::services::skill_pick::{find, padded, plain};

/// Mức chung cho game chạy trên điện thoại.
const MAX_TRIANGLES: u64 = 300_000;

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

/// Danh sách model bảo tàng để người dùng tự tải (phải đăng nhập, AI không tải được).
pub const MUSEUM_FILE: &str = "MODEL_CAN_TAI.md";

const NO_MUSEUM: &[&str] = &["không cần bảo tàng", "không dùng bảo tàng"];

/// Đồ mà bảo tàng có bản quét CC0.
const RELICS: &[&str] = &[
    "tượng",
    "đồ cổ",
    "cổ vật",
    "pháp khí",
    "đồ thờ",
    "đỉnh hương",
    "lư hương",
    "bia đá",
    "statue",
    "statues",
    "relic",
    "relics",
    "artifact",
    "artifacts",
];

/// Có nhắc đồ cổ. "tưởng tượng", "đối tượng", "ấn tượng"... không phải bức tượng.
fn mentions_relic(text: &str) -> bool {
    let mut t = padded(text);
    for other in [
        "tưởng tượng",
        "đối tượng",
        "hiện tượng",
        "ấn tượng",
        "biểu tượng",
        "trừu tượng",
        "hình tượng",
        "khí tượng",
        "tượng trưng",
    ] {
        t = t.replace(other, "_");
    }
    find(&t, RELICS).is_some()
}

pub fn museum_problems(root: &Path) -> Vec<String> {
    let text = fs::read_to_string(root.join(MUSEUM_FILE)).unwrap_or_default();
    let is_model = |rest: &str| {
        let url: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
            .collect();
        url.rsplit('-')
            .next()
            .is_some_and(|id| id.len() == 32 && id.chars().all(|c| c.is_ascii_hexdigit()))
    };
    let linked = text
        .split("https://sketchfab.com/3d-models/")
        .skip(1)
        .any(is_model);
    // Tìm thật mà không có món nào: ghi các từ khóa đã thử thì vẫn đạt.
    let tried = text.lines().any(|l| {
        l.to_lowercase()
            .split_once("không tìm thấy:")
            .is_some_and(|(_, words)| {
                words.split(',').filter(|w| !w.trim().is_empty()).count() >= 3
            })
    });
    if linked || tried {
        return vec![];
    }
    vec![format!("chưa có link model bảo tàng cho người dùng: đọc `pxh skills show free-3d-assets`, lưu `museum-asset.mjs` ở mục 3, chạy `node museum-asset.mjs model \"<từ khóa tiếng Anh>\"`, rồi ghi tối đa 3 món hợp nhất vào `{MUSEUM_FILE}`, mỗi dòng gồm tên, link script in ra, dùng vào đâu. Không bịa link. Thử ít nhất 3 từ khóa mà không có gì thì ghi một dòng `Không tìm thấy: <các từ khóa>`")]
}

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

/// Động từ làm ra thứ mới, ngoài `MAKE`.
const ADD: &[&str] = &[
    "thêm",
    "them",
    "vẽ",
    "ve",
    "thay",
    "bổ sung",
    "thiết kế",
    "nâng cấp",
    "add",
    "draw",
    "design",
    "replace",
];

/// Việc không làm ra hình hay cách chơi mới: "lưu tiến độ để nhân vật vẫn ở chỗ cũ" chỉ nhắc tới nhân vật.
const PLUMBING: &[&str] = &[
    "lưu",
    "tiến độ",
    "vị trí",
    "tải lại",
    "cài đặt",
    "menu",
    "nút",
    "giao diện",
    "thanh máu",
    "bảng điểm",
    "điểm số",
    "xếp hạng",
    "đăng nhập",
    "ngôn ngữ",
    "tốc độ",
    "điều khiển",
    "tạm dừng",
    "thông báo",
    "save",
    "saves",
    "saving",
    "progress",
    "position",
    "reload",
    "settings",
    "button",
    "hud",
    "score",
    "leaderboard",
    "login",
    "speed",
    "controls",
    "pause",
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

const TREES: &[&str] = &[
    "cây",
    "cây cối",
    "rừng",
    "khu rừng",
    "cánh rừng",
    "tree",
    "trees",
    "forest",
    "jungle",
    "woods",
];

/// Không dùng riêng từ "nhà": "nhà thám hiểm" là người.
const HOUSES: &[&str] = &[
    "ngôi nhà",
    "căn nhà",
    "nhà gỗ",
    "nhà cửa",
    "nhà tranh",
    "nhà ngói",
    "nhà sàn",
    "house",
    "houses",
    "cabin",
    "cabins",
    "cottage",
];
/// Công trình vốn để hở.
const OPEN_HOUSES: &[&str] = &[
    "nhà hoang",
    "hoang tàn",
    "đổ nát",
    "sập",
    "nhà cháy",
    "ruin",
    "ruins",
    "ruined",
    "abandoned",
    "destroyed",
];

const OTHER_ENGINES: &[&str] = &["godot", "unity", "unreal"];
const DESKTOP: &[&str] = &["máy tính", "desktop", "pc", "laptop"];
const MOBILE: &[&str] = &["điện thoại", "mobile", "phone", "android", "ios", "di động"];

/// Phần bắt buộc của đề này.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Needs {
    pub sound: bool,
    pub blender: bool,
    /// Engine mở được game để tự chụp và đo.
    pub measured: bool,
    pub triangles: Option<u64>,
    /// Đề có nhà và máy có Blender để kiểm nhà kín mái.
    pub house: bool,
    /// Đề có tượng, đồ cổ: phải đưa link model bảo tàng cho người dùng.
    pub museum: bool,
    /// Skill phải mở trước khi thiết kế.
    pub skills: Vec<&'static str>,
    /// Chặng của game mới; `None` khi chỉ thêm vào game đang có.
    pub stage: Option<Stage>,
    /// Engine tự chơi thử được một vòng.
    pub plays: bool,
}

/// Mức người dùng nêu trong đề: "500 nghìn tam giác", "tối đa 400.000 tam giác", "500k triangles".
fn stated_triangles(prompt: &str) -> Option<u64> {
    let words: Vec<&str> = prompt.split_whitespace().collect();
    let at = words
        .iter()
        .enumerate()
        .position(|(i, w)| *w == "tam" && words.get(i + 1) == Some(&"giác") || *w == "triangles")?;
    let unit = |w: &str| match w {
        "nghìn" | "ngàn" | "k" => Some(1000),
        "triệu" => Some(1_000_000),
        _ => None,
    };
    let last = *words.get(at.checked_sub(1)?)?;
    let (number, times) = match unit(last) {
        Some(u) => (*words.get(at.checked_sub(2)?)?, u),
        None => match last.strip_suffix('k') {
            Some(n) => (n, 1000),
            None => (last, 1),
        },
    };
    let n: u64 = number.replace('.', "").parse().ok()?;
    n.checked_mul(times).filter(|n| *n >= 1000)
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

/// Đề có làm ra một trong các thứ này không. Đề chỉ nói về hình và cách chơi thì nhắc tới là đủ; đề có
/// việc khác (lưu, cài đặt, menu...) thì thứ đó phải đứng sau một động từ "làm", "thêm" trong cùng câu, và
/// ở giữa không phải là việc khác.
fn asks_for(prompt: &str, things: &[&str]) -> bool {
    let whole = padded(prompt);
    if find(&whole, PLUMBING).is_none() {
        return find(&whole, things).is_some();
    }
    let ascii = whole.is_ascii();
    prompt
        .split_inclusive(['.', ';', ':', '!', '?', '\n'])
        // "three.js", "1.5": dấu chấm giữa từ không kết thúc câu; tách nhầm chỉ làm mất phần sau nó.
        .map(padded)
        .any(|clause| {
            things
                .iter()
                .flat_map(|t| {
                    [
                        Some(t.to_string()),
                        (ascii && t.contains(' ')).then(|| plain(t)),
                    ]
                })
                .flatten()
                .any(|t| {
                    clause.match_indices(&format!(" {t} ")).any(|(at, _)| {
                        let before = format!("{} ", &clause[..at]);
                        let verb = MAKE
                            .iter()
                            .chain(ADD)
                            .filter_map(|v| before.rfind(&format!(" {v} ")))
                            .max();
                        verb.is_some_and(|v| find(&before[v..], PLUMBING).is_none())
                    })
                })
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
    if root.join(brief::FILE).is_file() {
        return true;
    }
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

/// Game web mở được bằng trình duyệt.
fn runs_in_browser(prompt: &str, root: &Path) -> bool {
    find(prompt, OTHER_ENGINES).is_none()
        && !root.join("project.godot").exists()
        && !root.join("ProjectSettings").exists()
        && !fs::read_dir(root).is_ok_and(|d| {
            d.flatten()
                .any(|e| e.path().extension().is_some_and(|x| x == "uproject"))
        })
}

/// `blender`: máy có Blender chạy được. `can_measure`: máy mở được game để đo, chỉ hỏi khi cần vì phải
/// chạy thử Node.
pub fn needs(
    prompt: &str,
    class: &Classification,
    project_type: &str,
    root: &Path,
    blender: bool,
    can_measure: &dyn Fn() -> bool,
) -> Needs {
    let p = padded(prompt);
    if class.read_only || class.intent != "Build" || class.level == "quick" || is_tweak(&p) {
        return Needs::default();
    }
    let pkg = read_json(&root.join("package.json"));
    let whole = whole_game(&p);
    let stage = brief::stage(root, &p, whole);
    if whole && stage.is_none() && project_type == "tools" {
        // "làm game theo hai chặng" gửi cho một công cụ dòng lệnh: đó là tính năng, không phải game.
        return Needs::default();
    }
    let looks = whole || stage == Some(Stage::Finish) || asks_for(prompt, LOOKS);
    if !(looks || asks_for(prompt, PLAY)) || !is_game(&p, project_type, root, &pkg) {
        return Needs::default();
    }
    let plays = stage.is_some() && runs_in_browser(&p, root) && can_measure();
    if stage == Some(Stage::Grey) {
        // Hình và tiếng để chặng sau: luật chơi dở thì làm đẹp cũng không cứu được.
        return Needs {
            stage,
            plays,
            skills: vec!["web-game-gameplay"],
            ..Needs::default()
        };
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
    let shows = looks && is_3d;
    let measured = shows && runs_in_browser(&p, root) && can_measure();
    let limit = stated_triangles(&p)
        .or_else(|| read_json(&root.join(".pxh/config.json"))["maxTriangles"].as_u64());
    let desktop_only = find(&p, DESKTOP).is_some() && find(&p, MOBILE).is_none();
    let mut skills = Vec::new();
    if shows {
        skills.push("free-3d-assets");
        if find(&p, TREES).is_some() {
            skills.push("game-trees");
        }
    }
    Needs {
        sound: !other_format && find(&p, NO_SOUND).is_none(),
        blender: blender && shows && find(&p, NO_BLENDER).is_none(),
        measured,
        triangles: limit
            .or((!desktop_only).then_some(MAX_TRIANGLES))
            .filter(|_| measured),
        house: blender && shows && find(&p, HOUSES).is_some() && find(&p, OPEN_HOUSES).is_none(),
        museum: shows
            && find(&p, NO_MUSEUM).is_none()
            && (mentions_relic(&p)
                || fs::read_to_string(root.join(brief::FILE)).is_ok_and(|t| mentions_relic(&t))),
        skills,
        stage,
        plays,
    }
}

/// Thư mục ảnh so sánh của run: nằm trong `.pxh/runs/` nên không vào git, không lẫn với lần trước.
pub fn compare_dir(run: &str) -> String {
    format!(".pxh/runs/{run}-so-hinh")
}

/// Gắn tiêu chí và check vào bước viết code.
pub fn apply(tasks: &mut [Task], needs: &Needs, run: &str) {
    let Some(write) = tasks.iter().position(|t| is_write_step(&t.title)) else {
        return;
    };
    if let Some(stage) = needs.stage {
        brief::apply(tasks, stage, needs.plays, &compare_dir(run));
    }
    if !needs.skills.is_empty() {
        // Đọc ở bước lập kế hoạch: tới lúc viết code thì đã chọn tự dựng hình khối.
        let at = tasks[..write]
            .iter()
            .position(|t| t.title.contains("Plan"))
            .unwrap_or(write.saturating_sub(1));
        let t = &mut tasks[at];
        let cmds: Vec<String> = needs
            .skills
            .iter()
            .map(|id| format!("`pxh skills show {id}`"))
            .collect();
        let how = if needs.stage == Some(Stage::Grey) {
            "Làm theo mục 1 (hai chặng, trạng thái và bot để engine chơi thử)"
        } else {
            "Chọn nguồn model theo đó rồi mới viết code: cây, nhân vật, nhà KHÔNG tự ghép từ nón, cầu, hộp"
        };
        t.acceptance.push(format!(
            "BẮT BUỘC đọc trước khi thiết kế: {}. {how}",
            cmds.join(" và ")
        ));
        t.checks.push(Check::SkillsRead {
            run: run.into(),
            ids: needs.skills.iter().map(|s| s.to_string()).collect(),
        });
    }
    let names: Vec<&str> = [
        (needs.sound, "âm thanh mp3"),
        (needs.blender, "so hình Blender"),
        (needs.triangles.is_some(), "giới hạn tam giác"),
        (needs.house, "nhà kín mái"),
        (needs.museum, "link model bảo tàng"),
    ]
    .iter()
    .filter_map(|(on, n)| on.then_some(*n))
    .collect();
    if names.is_empty() {
        return;
    }
    let names = names.join(", ");
    let t = &mut tasks[write];
    for a in t.acceptance.iter_mut().filter(|a| *a == SCOPE_AC) {
        *a = format!("{SCOPE_AC}. Phần {names} nêu dưới đây LÀ một phần của yêu cầu, dù người dùng không nhắc tới; không được bỏ với lý do \"người dùng không yêu cầu\"");
    }
    if needs.sound {
        t.acceptance.push(format!("BẮT BUỘC có âm thanh: đọc `pxh skills show game-audio`, có ít nhất {MIN_SOUNDS} file `.mp3` thật (nhạc nền, môi trường, hành động chính, giao diện) và game phát chúng đúng lúc. Vật có thật (xe, thú, bước chân, va chạm, gió, mưa) phải là bản thu thật: lấy vài bản CC0 rồi `rank` để loại bản rè; tiếng lặp nhiều có 3-5 bản; va chạm và nổ ghép 2-3 lớp. Tiếng tự tổng hợp chỉ cho giao diện, hoặc để tạm và ghi rõ"));
        t.checks.push(Check::GameAudio);
    }
    if needs.blender {
        let dir = compare_dir(run);
        let shoot = if needs.measured {
            format!("làm thêm một bản qua Blender headless. Để engine chụp trong game: khi game đang dùng bản hiện tại chạy `pxh engine shot hien-tai`, đổi đường dẫn model sang file từ Blender rồi chạy `pxh engine shot blender` (cần góc riêng thì thêm `--path \"?...\"`, cùng một góc gần vật đó cho cả hai lần). Ảnh lưu ở `{dir}/`; ảnh tự dựng bằng Blender, ảnh chưa đổi model đều bị từ chối. Hai ảnh không khác nhau thì nói thật: thêm dòng `Khác biệt: không`, `Chọn: hiện tại`, vẫn đạt")
        } else {
            format!("làm thêm một bản qua Blender headless, chụp hai bản trong game ở cùng góc máy rồi lưu `{dir}/hien-tai.png` và `{dir}/blender.png` (cùng cỡ)")
        };
        t.acceptance.push(format!("BẮT BUỘC so hình Blender cho phần hình quan trọng nhất: đọc `pxh skills show blender-pipeline`, {shoot}. MỞ HAI ẢNH RA XEM, sau đó ghi `{dir}/ket-luan.md` có dòng `Chọn: blender` hoặc `Chọn: hiện tại` kèm lý do nhìn thấy trong ảnh. Bản Blender kém hơn thì giữ bản cũ, vẫn đạt"));
        t.checks.push(Check::BlenderCompare {
            dir,
            measured: needs.measured,
        });
    }
    if needs.museum {
        t.acceptance.push(format!("BẮT BUỘC đưa link model bảo tàng CC0 cho người dùng tự tải: ghi vào `{MUSEUM_FILE}` theo `pxh skills show free-3d-assets` (`museum-asset.mjs`). Phải đăng nhập mới tải được không phải lý do bỏ qua; trong lúc chờ vẫn làm bằng model tự tải được"));
        t.checks.push(Check::MuseumLinks);
    }
    if needs.house {
        t.acceptance.push("Nhà phải kín: mái chạm tường, đủ bốn tường, hai đầu có tường tam giác. Lưu nhà thành file GLB có tên chứa `house`, `cabin` hoặc `nha`; engine tự chạy Blender kiểm file đó khi verify. Cách tính mái từ tường: `pxh skills show blender-pipeline`".into());
        t.checks.push(Check::HouseClosed {
            dir: compare_dir(run),
        });
    }
    if let Some(max) = needs.triangles {
        t.acceptance.push(format!("Khung nặng nhất tối đa {max} tam giác, TÍNH CẢ BÓNG ĐỔ. Engine tự mở game và đo khi verify; muốn xem trước thì chạy `pxh engine shot do`. Báo cáo dùng số engine đo, không dùng số ước tính hay `renderer.info` mặc định"));
        t.checks.push(Check::GameTriangles {
            dir: compare_dir(run),
            max,
        });
    }
    if needs.museum {
        if let Some(last) = tasks.last_mut() {
            last.acceptance.push(format!("Chép các link trong `{MUSEUM_FILE}` vào báo cáo cuối và nói rõ người dùng cần đăng nhập Sketchfab, tải GLB rồi đặt vào `.asset-cache/`"));
        }
    }
    if needs.sound {
        if let Some(last) = tasks.last_mut() {
            last.acceptance.push(format!("Nhờ người dùng mở `{}` nghe từng tiếng, chọn Được hoặc Đổi rồi dán kết quả lại. Nói rõ tiếng nào chỉ là tổng hợp tạm. Không tự nhận tiếng hay", listen::FILE));
            last.acceptance.push(format!("Nếu có `{}` thì chép các link trong đó vào báo cáo cuối, để người dùng tải bản thu thật về `raw-audio/` rồi nhờ thay", listen::WANTED));
        }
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
    let fakes = listen::fakes(root);
    if !fakes.is_empty() {
        l.push(format!("tiếng tự tổng hợp cho vật có thật, nghe giả: {}. Thay bằng bản thu CC0 (`find-sound.mjs` rồi `audio.py rank` trong skill `game-audio`). Đã tìm mà chưa có thì ghi vào `{}` mỗi file một dòng có tên file và chữ `tổng hợp tạm`, rồi nói cho người dùng", fakes.join(", "), listen::LICENSES));
    }
    let unlinked = listen::unlinked(root);
    if !unlinked.is_empty() {
        l.push(format!("tiếng tổng hợp tạm chưa có link cho người dùng tự tải bản thu thật: {}. Ghi vào `{}` mỗi file một dòng gồm tên file, link tìm `https://pixabay.com/sound-effects/search/<từ khóa tiếng Anh>/` (nhạc: `/music/search/<từ khóa>/`) và nơi lưu `raw-audio/<tên file>`", unlinked.join(", "), listen::WANTED));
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

#[derive(PartialEq, Eq)]
enum Choice {
    Blender,
    Current,
}

/// Dòng `Chọn: blender` hoặc `Chọn: hiện tại`.
fn choice(text: &str) -> Option<Choice> {
    let line = text
        .lines()
        .map(|x| {
            x.trim_matches(|c: char| !c.is_alphanumeric())
                .to_lowercase()
        })
        .find_map(|x| x.strip_prefix("chọn").map(String::from))?;
    if line
        .trim_matches(|c: char| !c.is_alphanumeric())
        .starts_with("blender")
    {
        Some(Choice::Blender)
    } else {
        line.contains("hiện tại").then_some(Choice::Current)
    }
}

/// Kết luận nói thật là hai bản không khác nhau và giữ bản cũ.
pub fn kept_as_no_better(root: &Path, dir: &str) -> bool {
    let text = safe_join(root, dir)
        .and_then(|d| fs::read_to_string(d.join("ket-luan.md")).ok())
        .unwrap_or_default();
    let same = text.to_lowercase().replace('*', "").lines().any(|l| {
        l.trim_start_matches(|c: char| !c.is_alphanumeric())
            .strip_prefix("khác biệt")
            .is_some_and(|r| r.trim_start_matches([':', ' ']).starts_with("không"))
    });
    same && choice(&text) == Some(Choice::Current)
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
    let choice = choice(&text);
    if choice.is_none() {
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
        let n = needs(prompt, &classify(prompt, &pt), &pt, d, true, &|| true);
        (n.sound, n.blender)
    }

    #[test]
    fn building_a_game_needs_sound_and_a_blender_comparison() {
        let d = project(THREE_GAME);
        for p in [
            "Dựng cảnh rừng tả thực cho nhân vật đi dạo",
            "thêm kẻ địch mới biết đuổi theo người chơi",
            "làm một con game 3D bắn zombie, cứ làm luôn",
            "add a new enemy character",
        ] {
            assert_eq!(ask(&d, p), (true, true), "{p}");
        }
        // Chưa có project vẫn nhận ra là làm game.
        let empty = project("");
        assert_eq!(
            ask(&empty, "tạo game Three.js bắn súng 3D, làm luôn"),
            (true, true)
        );
        assert_eq!(
            ask(&empty, "tao mot game ban sung 3d, khong can hoi"),
            (true, true)
        );
        // Cách chơi mới không có hình mới; game 2D không dùng Blender.
        assert_eq!(ask(&d, "thêm vật phẩm hồi máu"), (true, false));
        let phaser = project(r#"{"dependencies":{"phaser":"3"}}"#);
        assert_eq!(ask(&phaser, "thêm màn chơi trong hang"), (true, false));
        assert_eq!(ask(&empty, "tạo game 2D xếp hình, làm luôn"), (true, false));
        // Không bảo làm luôn: khối xám trước, chưa đòi hình và tiếng.
        assert_eq!(ask(&empty, "tạo game Three.js bắn súng 3D"), (false, false));
        // Công cụ dòng lệnh có tính năng nói về game.
        let tool = project("");
        fs::write(tool.join("Cargo.toml"), "[package]").unwrap();
        fs::write(tool.join("main.rs"), "").unwrap();
        assert_eq!(ask(&tool, "làm game theo hai chặng"), (false, false));
    }

    #[test]
    fn mentioning_a_character_is_not_making_one() {
        let d = project(THREE_GAME);
        for p in [
            // Đề thật đã bị gắn nhầm.
            "Thêm lưu tiến độ và màn hình cài đặt cho game này: tải lại trang thì nhân vật vẫn ở chỗ cũ; cài đặt có chỉnh tốc độ xoay camera và bật tắt giảm chuyển động.",
            "them luu tien do va man hinh cai dat: tai lai trang thi nhan vat van o cho cu",
            "thêm lưu vị trí nhân vật trong khu rừng",
            "làm menu chọn vũ khí",
            "thêm thanh máu cho kẻ địch",
            "lưu level đã mở khi tải lại trang",
            "add saving so the character stays in the forest after a reload",
        ] {
            assert_eq!(ask(&d, p), (false, false), "{p}");
        }
        // Vừa làm hình mới vừa có việc khác thì vẫn đủ yêu cầu.
        for p in [
            "thêm nhân vật mới và lưu tiến độ",
            "thêm menu cài đặt; dựng thêm khu rừng phía bắc",
            "Lưu tiến độ. Thêm hai kẻ địch và một boss",
            "them nhan vat moi va luu tien do",
            "add a cave scene with a pause button",
            "làm luôn game 3D trong rừng có lưu tiến độ và cài đặt",
        ] {
            assert_eq!(ask(&d, p), (true, true), "{p}");
        }
        assert_eq!(
            ask(&d, "thêm vật phẩm hồi máu và nút dùng nhanh"),
            (true, false)
        );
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
        assert!(!needs(p, &classify(p, "game"), "game", &d, false, &|| true).blender);
        for f in ["a.ogg", "b.ogg"] {
            fs::write(d.join(f), "x").unwrap();
        }
        assert!(!ask(&d, p).0, "project đang dùng định dạng khác");
    }

    #[test]
    fn relic_games_must_list_museum_links() {
        let d = project(THREE_GAME);
        let get = |p: &str| needs(p, &classify(p, "game"), "game", &d, false, &|| false).museum;
        for p in [
            "thêm cảnh đền có tượng Phật",
            "thêm màn chơi tìm pháp khí",
            "thêm cảnh kho đồ cổ",
            "add a scene with ancient statues",
        ] {
            assert!(get(p), "{p}");
        }
        // "tượng" trong từ khác, đề không có đồ cổ, hoặc người dùng không muốn.
        for p in [
            "thêm cảnh thế giới tưởng tượng",
            "thêm cảnh rừng thật ấn tượng",
            "thêm nhân vật, mỗi đối tượng có một màu",
            "thêm màn chơi dự báo khí tượng",
            "thêm cảnh đền có tượng Phật, không cần bảo tàng",
            "thêm cảnh hang động",
        ] {
            assert!(!get(p), "{p}");
        }
        // Chặng sau chỉ nói "làm tiếp phần hình": đồ cổ nằm trong bản tóm tắt.
        fs::write(
            d.join(brief::FILE),
            "- Ý tưởng: tìm đủ pháp khí\n- Chặng: khối xám\n",
        )
        .unwrap();
        assert!(get("làm tiếp phần hình và tiếng"));
    }

    #[test]
    fn museum_list_needs_real_model_links_or_the_words_tried() {
        let d = project(THREE_GAME);
        let check = |text: &str| {
            fs::write(d.join(MUSEUM_FILE), text).unwrap();
            museum_problems(&d).is_empty()
        };
        assert!(!museum_problems(&d).is_empty(), "chưa có file");
        let link = "https://sketchfab.com/3d-models/none-5906d7cce06041729039423f36c974d5";
        assert!(check(&format!("- Tiên nhân | {link} | đặt trên bàn thờ")));
        assert!(check(&format!(
            "[Tượng](https://sketchfab.com/3d-models/tuong-phat-{})",
            "a".repeat(32)
        )));
        assert!(check("Không tìm thấy: dragon, lion, incense"));
        for bad in [
            "sẽ đưa link sau",
            "https://sketchfab.com/search?q=buddha",
            "https://sketchfab.com/3d-models/buddha-statue",
            "Không tìm thấy: dragon",
        ] {
            assert!(!check(bad), "{bad}");
        }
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
            measured: true,
            triangles: Some(300_000),
            house: true,
            museum: true,
            skills: vec!["free-3d-assets"],
            ..Needs::default()
        };
        apply(&mut tasks, &Needs::default(), "r1");
        assert_eq!(tasks.len(), plain.len());
        apply(&mut tasks, &all, "r1");
        let t = tasks.iter().find(|t| is_write_step(&t.title)).unwrap();
        assert!(t.checks.contains(&Check::GameAudio));
        assert!(t.checks.contains(&Check::BlenderCompare {
            dir: ".pxh/runs/r1-so-hinh".into(),
            measured: true,
        }));
        assert!(t.checks.contains(&Check::GameTriangles {
            dir: ".pxh/runs/r1-so-hinh".into(),
            max: 300_000,
        }));
        assert!(!t
            .checks
            .iter()
            .any(|c| matches!(c, Check::SkillsRead { .. })));
        let plan = tasks.iter().find(|t| t.title.contains("Plan")).unwrap();
        assert!(matches!(&plan.checks[..], [Check::SkillsRead { run, .. }] if run == "r1"));
        let text = t.acceptance.join("\n");
        assert!(text.contains("LÀ một phần của yêu cầu"), "{text}");
        assert!(text.contains("game-audio") && text.contains("blender-pipeline"));
        assert!(t.checks.contains(&Check::MuseumLinks) && text.contains(MUSEUM_FILE));
        let others = tasks.iter().filter(|x| x.id != t.id);
        assert!(others
            .zip(&plain)
            .all(|(a, _)| !a.checks.contains(&Check::GameAudio)));
    }

    #[test]
    fn triangle_limits_and_skills_follow_the_request() {
        let d = project(THREE_GAME);
        let get = |p: &str, can: bool| needs(p, &classify(p, "game"), "game", &d, true, &|| can);
        let n = get("thêm cảnh khu rừng có ngôi nhà", true);
        assert_eq!(n.triangles, Some(300_000));
        assert_eq!(n.skills, ["free-3d-assets", "game-trees"]);
        assert_eq!(get("thêm nhân vật mới", true).skills, ["free-3d-assets"]);
        assert!(get("thêm vật phẩm hồi máu", true).skills.is_empty());
        for (p, max) in [
            (
                "thêm cảnh hang động, tối đa 500 nghìn tam giác",
                Some(500_000),
            ),
            ("thêm cảnh hang động dưới 400.000 tam giác", Some(400_000)),
            ("add a cave scene, max 250k triangles", Some(250_000)),
            ("thêm cảnh hang động gồm 1 triệu tam giác", Some(1_000_000)),
            ("thêm cảnh hang động có hình tam giác", Some(300_000)),
            ("thêm cảnh hang động cho bản máy tính", None),
            (
                "thêm cảnh hang động cho máy tính và điện thoại",
                Some(300_000),
            ),
            ("thêm cảnh hang động trong Unity", None),
        ] {
            assert_eq!(get(p, true).triangles, max, "{p}");
        }
        // Nhà: chỉ khi đề có nhà thật, và không phải nhà cố ý để hở.
        for (p, want) in [
            (
                "dựng cảnh rừng có một căn nhà gỗ và một nhà thám hiểm",
                true,
            ),
            ("add a forest scene with a cabin", true),
            ("thêm nhân vật nhà thám hiểm", false),
            ("thêm cảnh ngôi nhà đổ nát trong rừng", false),
            ("sửa mái ngôi nhà bị hở", false),
        ] {
            assert_eq!(get(p, true).house, want, "{p}");
        }
        assert!(
            !needs(
                "thêm cảnh ngôi nhà",
                &classify("thêm cảnh ngôi nhà", "game"),
                "game",
                &d,
                false,
                &|| true
            )
            .house
        );
        // Máy không mở được game: vẫn đòi so hình như cũ, không đòi số đo.
        let n = get("thêm cảnh hang động", false);
        assert_eq!((n.blender, n.measured, n.triangles), (true, false, None));
        fs::create_dir_all(d.join(".pxh")).unwrap();
        fs::write(
            d.join(".pxh/config.json"),
            r#"{"projectType":"game","maxTriangles":800000}"#,
        )
        .unwrap();
        assert_eq!(get("thêm cảnh hang động", true).triangles, Some(800_000));
        fs::write(d.join("project.godot"), "").unwrap();
        assert!(!get("thêm cảnh hang động", true).measured);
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
