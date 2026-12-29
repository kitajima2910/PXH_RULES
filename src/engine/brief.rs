//! Game mới làm theo hai chặng: khối xám để thử luật chơi, người dùng duyệt rồi mới làm hình và tiếng.
//!
//! Chặng được ghi trong `GAME_BRIEF.md` của project nên phiên sau, model khác vẫn biết đang ở đâu.

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::engine::context::is_test_path;
use crate::engine::fingerprint::list;
use crate::engine::plan::{is_write_step, Task};
use crate::engine::shot;
use crate::engine::verify::{safe_join, Check};
use crate::services::skill_pick::find;

pub const FILE: &str = "GAME_BRIEF.md";
/// Ảnh người dùng đã chọn làm đích cho phần hình.
pub const REFERENCE: &str = "GAME_REFERENCE.png";
/// Tên lượt chơi thử trong `pxh engine shot`.
pub const LOOP: &str = "vong-choi";
const RECORD: &str = "vong-choi.json";

const GREY: &str = "khối xám";
const FINISH: &str = "hoàn thiện";
const FIELDS: &[&str] = &[
    "Ý tưởng",
    "Nền tảng",
    "Điều khiển",
    "Số người chơi",
    "Vòng chơi",
    "Thắng khi",
    "Thua khi",
    "Phong cách hình",
    "Chặng",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// Khối xám, dừng cho người dùng chơi thử.
    Grey,
    /// Người dùng đã duyệt cách chơi: làm hình và tiếng.
    Finish,
    /// Người dùng bảo làm một lượt, không dừng.
    Whole,
}

/// Người dùng không muốn dừng giữa chừng.
const ONE_GO: &[&str] = &[
    "làm luôn",
    "cứ làm",
    "một lượt",
    "không hỏi lại",
    "không cần hỏi",
    "đừng hỏi",
    "không cần chơi thử",
    "in one go",
    "don t ask",
    "no questions",
];
const GREY_WORDS: &[&str] = &[
    "khối xám",
    "gray box",
    "grey box",
    "graybox",
    "greybox",
    "bản thử",
    "prototype",
];
/// Câu đồng ý sang chặng hai.
const NEXT_WORDS: &[&str] = &[
    "phần hình",
    "hình và tiếng",
    "làm đẹp",
    "đồ họa",
    "đồ hoạ",
    "hoàn thiện",
    "chặng 2",
    "chặng hai",
    "graphics",
    "polish",
    "next stage",
];
const CODE: &[&str] = &[
    ".js", ".mjs", ".ts", ".jsx", ".tsx", ".html", ".gd", ".cs", ".cpp", ".py", ".lua", ".rs",
];

/// `| Nền tảng | web |`, `- **Nền tảng:** web`, `Nền tảng: web`.
fn field(text: &str, name: &str) -> Option<String> {
    text.lines().find_map(|l| {
        let l = l.replace(['*', '`'], "");
        let l = l.trim().trim_start_matches(['-', '|', '#', ' ']);
        let rest = l.strip_prefix(name)?.trim_start();
        let v = rest.strip_prefix([':', '|'])?;
        Some(v.trim().trim_end_matches('|').trim().to_string())
    })
}

fn read(root: &Path) -> Option<String> {
    fs::read_to_string(root.join(FILE)).ok()
}

fn is_grey(text: &str) -> bool {
    field(text, "Chặng").is_some_and(|v| v.to_lowercase().starts_with(GREY))
}

/// Chặng của việc được giao. `prompt` đã qua `padded`; `whole`: đề bảo làm cả game.
pub fn stage(root: &Path, prompt: &str, whole: bool) -> Option<Stage> {
    if let Some(text) = read(root) {
        return is_grey(&text).then(|| {
            if find(prompt, NEXT_WORDS).is_some() && find(prompt, GREY_WORDS).is_none() {
                Stage::Finish
            } else {
                Stage::Grey
            }
        });
    }
    // Đã có mã nguồn mà chưa có bản tóm tắt: game làm dở từ trước, giữ cách làm cũ.
    if !whole
        || list(root)
            .iter()
            .any(|f| CODE.iter().any(|e| f.ends_with(e)))
    {
        return None;
    }
    Some(
        if find(prompt, GREY_WORDS).is_none() && find(prompt, ONE_GO).is_some() {
            Stage::Whole
        } else {
            Stage::Grey
        },
    )
}

/// Điều còn thiếu trong bản tóm tắt.
pub fn problems(root: &Path, stage: &str) -> Vec<String> {
    let Some(text) = read(root) else {
        return vec![format!(
            "chưa có `{FILE}` ở gốc project. Mỗi mục một dòng `- Tên: nội dung`: {}",
            FIELDS.join(", ")
        )];
    };
    let mut l: Vec<String> = FIELDS
        .iter()
        .filter(|f| field(&text, f).is_none_or(|v| v.is_empty() || v.starts_with(['<', '['])))
        .map(|f| format!("`{FILE}` thiếu hoặc chưa điền dòng `- {f}: ...`"))
        .collect();
    let now = field(&text, "Chặng").unwrap_or_default().to_lowercase();
    if !stage.is_empty() && !now.is_empty() && !now.starts_with(stage) {
        l.push(format!("dòng `Chặng` trong `{FILE}` phải là `{stage}`"));
    }
    l
}

/// Bỏ phần không thuộc luật để so câu trong bản tóm tắt với tên test.
fn bare(s: &str) -> String {
    let s = s.to_lowercase().replace("(ai chọn)", " ");
    let s: String = s
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Luật thắng, thua chưa có test nào mang đúng câu trong bản tóm tắt.
///
/// Đo trên model nhỏ: bản tóm tắt ghi "xe đụng bất kỳ con vịt nào", code chỉ tính vịt mẹ, mọi test vẫn đạt.
pub fn rule_problems(root: &Path) -> Vec<String> {
    let Some(text) = read(root) else {
        return vec![format!("chưa có `{FILE}`")];
    };
    // Mỗi dòng code một mục: câu nằm trong chú thích hoặc test bị bỏ qua thì không tính.
    let lines: Vec<String> = list(root)
        .iter()
        .filter(|f| is_test_path(&f.to_lowercase()) && CODE.iter().any(|e| f.ends_with(e)))
        .filter_map(|f| fs::read_to_string(root.join(f)).ok())
        .flat_map(|t| t.lines().map(str::to_string).collect::<Vec<_>>())
        .filter(|l| {
            let l = l.trim_start();
            !l.starts_with(['/', '*', '#'])
                && ![".skip(", ".todo(", "xit("].iter().any(|s| l.contains(s))
        })
        .map(|l| bare(&l))
        .collect();
    ["Thắng khi", "Thua khi"]
        .iter()
        .filter(|n| !never(&text, n))
        .filter_map(|n| Some((n, field(&text, n).filter(|v| !v.is_empty())?)))
        .filter(|(n, v)| {
            let want = bare(&format!("{n} {v}"));
            !lines.iter().any(|l| l.contains(&want))
        })
        .map(|(n, v)| format!("chưa có test tên `{n}: {v}`. Test phải chạy luật thật của game và thử MỌI trường hợp câu đó nêu. Code đang chạy khác câu đó thì sửa code; người dùng đã chọn luật khác thì sửa dòng trong `{FILE}` và nói cho họ"))
        .collect()
}

fn never(text: &str, name: &str) -> bool {
    field(text, name).is_some_and(|v| {
        let v = v.to_lowercase();
        v == "không" || v.starts_with("không có") || v.starts_with("none")
    })
}

/// Các ván bot phải chơi: game không có thắng (chơi mãi) hay không có thua thì bỏ ván đó.
fn bots(root: &Path) -> Vec<&'static str> {
    let text = read(root).unwrap_or_default();
    [("Thắng khi", "thang"), ("Thua khi", "thua")]
        .iter()
        .filter(|(f, _)| !never(&text, f))
        .map(|(_, b)| *b)
        .collect()
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Opened {
    url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Found {
    url: String,
    problems: Vec<String>,
}

/// Mở game và chơi hết các ván. Không đưa địa chỉ thì dùng lại địa chỉ lần trước.
pub fn play(root: &Path, dir: &str, url: Option<&str>) -> Result<(String, Vec<String>), String> {
    let at = safe_join(root, dir).ok_or_else(|| format!("đường dẫn không hợp lệ: {dir}"))?;
    let io = |e: std::io::Error| format!("không ghi được vào {dir}: {e}");
    fs::create_dir_all(&at).map_err(io)?;
    let record = at.join(RECORD);
    let saved = url.is_none();
    let url = match url {
        Some(u) => {
            let o = Opened {
                url: Some(u.into()),
            };
            let text = serde_json::to_string(&o).map_err(|e| e.to_string())?;
            fs::write(&record, text).map_err(io)?;
            Some(u.to_string())
        }
        None => fs::read_to_string(&record)
            .ok()
            .and_then(|t| serde_json::from_str::<Opened>(&t).ok())
            .and_then(|o| o.url),
    };
    let options = json!({ "bots": bots(root), "dir": shot::full(&at), "url": url, "saved": saved });
    let text = shot::open(root, &at, LOOP, options).map_err(|e| {
        format!("không chơi thử được: {e}\nGame cần cách mở riêng thì tự chạy nó rồi: `pxh engine shot {LOOP} --url http://localhost:<cổng>`")
    })?;
    let f: Found = serde_json::from_str(&text).map_err(|_| "không đọc được kết quả".to_string())?;
    Ok((f.url, f.problems))
}

/// Lỗi người nhìn thấy ngay ở góc máy chơi mà các check khác không bắt được.
const SCENE: &str = "CẢNH CHƠI, chụp trong game (game web: `pxh engine shot hien-tai`), mở ảnh ra xem và sửa tới khi đạt cả bốn: (1) ngoài khu chơi có cảnh vật tới tận mép khung hình, không có mảng trống một màu; (2) vật di chuyển hiện ra và biến mất ở ngoài khung hình hoặc sau vật che, không đứng trên chỗ nó không thể đi; (3) vật cùng loại không chồng lên nhau, có ít nhất 3 màu hoặc kiểu; (4) nhìn ở góc chơi là nhận ra ngay nhân vật là gì, không thì đổi model hoặc góc máy. Ghi kết quả từng mục vào báo cáo, mục chưa đạt thì nói thẳng";

const GOOD: &str = "đủ màn hình mở đầu, vào chơi, các kết quả ghi trong bản tóm tắt và chơi lại. Engine tin trạng thái game tự khai báo, và không biết game có vui hay không: người dùng phải chơi thử";

pub fn check_loop(root: &Path, dir: &str) -> Result<String, Vec<String>> {
    match play(root, dir, None) {
        Err(e) => Err(vec![e]),
        Ok((url, l)) if l.is_empty() => Ok(format!("engine tự chơi {url}: {GOOD}")),
        Ok((_, l)) => Err(l),
    }
}

/// Kết quả cho lệnh `pxh engine shot vong-choi`.
pub fn describe(url: &str, dir: &str, problems: &[String]) -> String {
    if problems.is_empty() {
        return format!("{url}: {GOOD}\nẢnh: {dir}/mo-dau.png, thang.png, thua.png. Mở ra xem.");
    }
    let mut l = vec![format!("{url}: {} lỗi", problems.len())];
    l.extend(problems.iter().map(|p| format!("- {p}")));
    l.join("\n")
}

/// Gắn tiêu chí và check của chặng vào các bước.
pub fn apply(tasks: &mut [Task], stage: Stage, plays: bool, dir: &str) {
    let Some(write) = tasks.iter().position(|t| is_write_step(&t.title)) else {
        return;
    };
    let plan = tasks[..write]
        .iter()
        .position(|t| t.title.contains("Plan"))
        .unwrap_or(write.saturating_sub(1));
    let (line, now) = match stage {
        Stage::Grey => (GREY, GREY),
        Stage::Finish | Stage::Whole => (FINISH, FINISH),
    };
    tasks[plan].acceptance.push(match stage {
        Stage::Finish => format!("Người dùng đã duyệt cách chơi. Đọc lại `{FILE}`, đổi dòng cuối thành `- Chặng: {line}`. Giữ nguyên luật và cảm giác điều khiển, chỉ làm hình, tiếng và menu"),
        _ => format!(
            "Trước khi viết code, ghi `{FILE}` (một trang, mỗi mục một dòng `- Tên: nội dung`): {}. Dòng cuối là `- Chặng: {line}`. Game chơi mãi không có thắng thì ghi `Thắng khi: không có`. {}",
            FIELDS[..FIELDS.len() - 1].join(", "),
            if stage == Stage::Whole {
                "Người dùng bảo làm luôn: tự chọn phần đề không nói và ghi thêm `(AI chọn)`"
            } else {
                "Đề chưa nói rõ nền tảng, điều khiển, số người chơi hay phong cách hình thì hỏi MỘT lần, tối đa 4 câu, mỗi câu kèm lựa chọn đề xuất; đã rõ thì không hỏi. Không hỏi được thì tự chọn và ghi thêm `(AI chọn)`"
            }
        ),
    });
    tasks[plan]
        .checks
        .push(Check::GameBrief { stage: now.into() });

    let t = &mut tasks[write];
    match stage {
        Stage::Grey => t.acceptance.push("CHẶNG KHỐI XÁM: chỉ dùng khối hộp, trụ, cầu màu phẳng trong một sân thử nhỏ. KHÔNG tải model, KHÔNG làm tiếng, hiệu ứng hay đồ họa. Dồn sức cho di chuyển, hành động chính, thắng thua, độ khó. Quy tắc cấm low-poly áp dụng từ chặng sau".into()),
        Stage::Whole => t.acceptance.push("Làm bản khối xám chơi được trọn vòng TRƯỚC, chạy `pxh engine shot vong-choi` đạt rồi mới thay bằng hình và tiếng thật; bản nộp không còn khối xám nào".into()),
        Stage::Finish => t.acceptance.push(format!("Có `{REFERENCE}` ở gốc project thì đó là đích: mở ảnh ra xem trước, làm xong mỗi lượt chạy `pxh engine shot hien-tai`, so hai ảnh, chỉ sửa tối đa 3 chỗ lệch nhất (ánh sáng, sương mù, màu, chất liệu trước; chi tiết nhỏ sau), tối đa 3 lượt. Chưa có thì làm đẹp MỘT góc cảnh trước, ưng rồi mới làm phần còn lại")),
    }
    if stage != Stage::Grey {
        t.acceptance.push(SCENE.into());
    }
    if plays {
        t.acceptance.push("Để engine chơi thử khi verify: mỗi lần đổi màn hình, đặt `document.documentElement.dataset.game` thành `mo-dau`, `choi`, `thang` hoặc `thua`. Địa chỉ có `?bot=thang` hay `?bot=thua` thì sau khi bấm nút bắt đầu, bot tự bấm qua đúng lớp điều khiển của người chơi và kết thúc như vậy trong 30 giây (không gán thẳng kết quả). Xong ván phải có nút chơi lại. Xem trước: `pxh engine shot vong-choi`".into());
        t.checks.push(Check::GameLoop { dir: dir.into() });
        t.acceptance.push(format!("Mỗi dòng `Thắng khi`, `Thua khi` trong `{FILE}` có một test tự động mang tên đúng nguyên câu đó, ví dụ `test('Thua khi: xe đụng bất kỳ con vịt nào', ...)`, gọi luật thật của game và thử mọi trường hợp câu đó nêu (vịt mẹ VÀ vịt con), cả trường hợp chưa thua"));
        t.checks.push(Check::GameRules);
    } else {
        t.acceptance.push("Phải đủ màn hình mở đầu, vào chơi, thắng, thua, chơi lại. Engine không tự chơi thử được trên máy này nên tự kiểm và nói rõ đã thử gì".into());
    }

    if let Some(last) = tasks.last_mut() {
        match stage {
            Stage::Grey => last.acceptance.push(format!("DỪNG ở chặng khối xám, KHÔNG tự làm hình hay tiếng. Nói người dùng cách mở game, nhờ chơi thử 5-10 phút rồi trả lời một trong hai: `làm tiếp phần hình và tiếng`, hoặc nêu tối đa 3 chỗ chưa thích để sửa. Nhắc: có ảnh mẫu ưng ý (ảnh game khác, ảnh AI vẽ) thì lưu thành `{REFERENCE}` ở gốc project")),
            _ => last.acceptance.push(format!("Đưa ảnh chụp game cho người dùng xem. Họ ưng thì chép ảnh đó thành `{REFERENCE}` để các lần sau so theo; chưa ưng thì hỏi 3 chỗ cần sửa nhất")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::intent::classify;
    use crate::engine::plan::decompose;
    use crate::engine::testdir::TempDir;
    use crate::services::skill_pick::padded;

    const BRIEF: &str = "# Vịt chạy\n- Ý tưởng: vịt né xe\n- **Nền tảng:** web, điện thoại\n| Điều khiển | vuốt |\n- Số người chơi: 1\n- Vòng chơi: chạy, nhặt, nâng cấp\n- Thắng khi: tới hồ\n- Thua khi: bị xe đụng\n- Phong cách hình: hoạt hình\n- Chặng: khối xám\n";

    #[test]
    fn new_games_start_grey_and_move_on_only_when_the_user_agrees() {
        let d = TempDir::new("brief-stage");
        let at = |p: &str, whole: bool| stage(&d, &padded(p), whole);
        assert_eq!(at("làm game vịt chạy", true), Some(Stage::Grey));
        assert_eq!(
            at("làm game vịt chạy, cứ làm luôn", true),
            Some(Stage::Whole)
        );
        assert_eq!(at("make a duck game, don't ask", true), Some(Stage::Whole));
        assert_eq!(
            at("cứ làm luôn bản thử khối xám game vịt", true),
            Some(Stage::Grey)
        );
        assert_eq!(at("thêm nhân vật", false), None);

        fs::write(d.join(FILE), BRIEF).unwrap();
        assert_eq!(at("vịt chạy nhanh hơn", false), Some(Stage::Grey));
        assert_eq!(
            at("làm tiếp phần hình và tiếng", false),
            Some(Stage::Finish)
        );
        fs::write(d.join(FILE), BRIEF.replace("khối xám", "hoàn thiện")).unwrap();
        assert_eq!(at("thêm nhân vật", false), None);
        assert_eq!(at("làm game vịt chạy", true), None);

        // Game làm dở từ trước khi có bản tóm tắt.
        fs::remove_file(d.join(FILE)).unwrap();
        fs::write(d.join("main.js"), "x").unwrap();
        assert_eq!(at("làm game vịt chạy", true), None);
    }

    #[test]
    fn the_reply_we_suggest_is_understood_as_work() {
        for p in [
            "làm tiếp phần hình và tiếng",
            "đồng ý, làm tiếp phần hình và tiếng",
            "ok, làm tiếp phần hình và tiếng",
            "chơi ok rồi, làm đẹp đi",
            "được rồi, làm tiếp phần hình và tiếng cho game",
        ] {
            let c = classify(p, "game");
            assert!(c.intent == "Build" && !c.read_only, "{p}: {}", c.intent);
            assert_ne!(c.level, "quick", "{p}");
        }
        let heard = classify("Sửa âm thanh trong game, đổi các tiếng sau: public/audio/xe.mp3 (nghe giả).\nĐã nghe và duyệt: public/audio/vit.mp3.", "game");
        assert!(!heard.read_only, "{}", heard.intent);
        assert!(classify("chưa ok, vì sao vịt chạy chậm?", "game").read_only);
        assert!(classify("ok, game này chạy thế nào?", "game").read_only);
    }

    #[test]
    fn a_brief_must_be_complete_and_match_the_stage() {
        let d = TempDir::new("brief-file");
        assert!(problems(&d, GREY)[0].contains("chưa có"));
        fs::write(d.join(FILE), BRIEF).unwrap();
        assert_eq!(problems(&d, GREY), Vec::<String>::new());
        assert_eq!(problems(&d, "").len(), 0);
        assert!(problems(&d, FINISH)[0].contains("phải là `hoàn thiện`"));
        assert_eq!(bots(&d), ["thang", "thua"]);
        let edit = |a: &str, b: &str| fs::write(d.join(FILE), BRIEF.replace(a, b)).unwrap();
        edit("- Thua khi: bị xe đụng", "- Thua khi: <điền>");
        assert!(problems(&d, GREY).join("").contains("Thua khi"));
        edit("tới hồ", "không có, chơi mãi để lấy điểm");
        assert_eq!(bots(&d), ["thua"]);
        edit("tới hồ", "không còn xe nào");
        assert_eq!(bots(&d), ["thang", "thua"]);
    }

    #[test]
    fn win_and_lose_rules_need_a_test_with_the_same_words() {
        let d = TempDir::new("brief-rules");
        let brief = BRIEF.replace(
            "bị xe đụng",
            "xe đụng **bất kỳ** con vịt nào (mẹ hoặc con) (AI chọn)",
        );
        fs::write(d.join(FILE), &brief).unwrap();
        fs::create_dir_all(d.join("tests")).unwrap();
        let tests = |t: &str| {
            fs::write(d.join("tests/rules.test.js"), t).unwrap();
            rule_problems(&d).join("\n")
        };
        assert_eq!(rule_problems(&d).len(), 2);
        let l = tests("test('Thắng khi: tới hồ', f)\ntest('Thua khi: xe đụng vịt mẹ', f)");
        assert!(l.contains("mẹ hoặc con") && !l.contains("tới hồ"), "{l}");
        let good = "  it(\"Thua khi: xe đụng bất kỳ con vịt nào (mẹ hoặc con)\", f)";
        let win = "test('thắng khi tới hồ', f)\n";
        assert_eq!(tests(&format!("{win}{good}")), "");
        for bad in ["// ", "test.skip('x'); test.skip(", "* "] {
            assert!(!tests(&format!("{win}{bad}{good}")).is_empty(), "{bad}");
        }
        // Câu nằm trong mã game thì không phải là test.
        tests(win);
        fs::write(d.join("rules.js"), good).unwrap();
        assert_eq!(rule_problems(&d).len(), 1);
        // Chơi mãi, không có thắng.
        fs::write(d.join(FILE), brief.replace("tới hồ", "không có")).unwrap();
        assert!(tests(good).is_empty());
    }

    #[test]
    fn each_stage_gets_its_own_steps() {
        let d = TempDir::new("brief-plan");
        let text = |s: Stage, plays: bool| {
            let mut tasks = decompose(&classify("làm game vịt chạy", "app"), &d);
            apply(&mut tasks, s, plays, "x");
            let checks = tasks
                .iter()
                .flat_map(|t| t.checks.clone())
                .collect::<Vec<_>>();
            let ac: Vec<String> = tasks.iter().flat_map(|t| t.acceptance.clone()).collect();
            (ac.join("\n"), checks)
        };
        let (ac, checks) = text(Stage::Grey, true);
        assert!(ac.contains("DỪNG ở chặng khối xám") && ac.contains("tối đa 4 câu"));
        assert!(checks.contains(&Check::GameLoop { dir: "x".into() }));
        assert!(checks.contains(&Check::GameBrief { stage: GREY.into() }));
        assert!(!ac.contains("CẢNH CHƠI") && checks.contains(&Check::GameRules));
        let (ac, _) = text(Stage::Whole, true);
        assert!(ac.contains("CẢNH CHƠI"));
        assert!(!ac.contains("DỪNG") && ac.contains("Người dùng bảo làm luôn"));
        let (ac, checks) = text(Stage::Finish, false);
        assert!(ac.contains(REFERENCE) && ac.contains("tối đa 3 chỗ"));
        assert!(!checks.iter().any(|c| matches!(c, Check::GameLoop { .. })));
    }
}
