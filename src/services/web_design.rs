//! Chọn công cụ thiết kế giao diện: Hallmark cho trang web mới, UI UX Pro Max cho màn hình ứng dụng và
//! giao diện đang có. Mỗi việc chỉ một công cụ dẫn dắt. Chỉ đọc đĩa, không tải và không cài gì.

use std::fs;
use std::path::{Path, PathBuf};

use super::skill_pick::{find, padded, plain};
use super::skills::AGENT_DIRS;

pub const SKILL: &str = "web-design";
const HALLMARK: &str = "hallmark";
const PRO_MAX: &str = "ui-ux-pro-max";

/// Trang để người lạ đọc và quyết định.
const PAGES: &[&str] = &[
    "landing page",
    "landing",
    "trang giới thiệu",
    "trang chủ",
    "homepage",
    "home page",
    "trang bán hàng",
    "trang sản phẩm",
    "trang web",
    "website",
    "web site",
    "portfolio",
    "web bán hàng",
    "web giới thiệu",
    "web cá nhân",
    "web công ty",
];

/// Trong project game hay ứng dụng gốc, chỉ những trang này chắc chắn là trang web giới thiệu.
const INTRO_PAGES: &[&str] = &["landing page", "landing", "trang giới thiệu"];

const REDESIGN: &[&str] = &[
    "làm lại",
    "thiết kế lại",
    "làm mới lại",
    "đổi giao diện",
    "đổi thiết kế",
    "lột xác",
    "redesign",
    "revamp",
];

const MAKE: &[&str] = &[
    "làm",
    "tạo",
    "thiết kế",
    "xây",
    "dựng",
    "viết",
    "code",
    "build",
    "create",
    "design",
    "make",
];

/// Từ được phép đứng giữa động từ và tên trang. Có từ khác ("tạo nút ở trang chủ") là việc nhỏ trong trang.
const FILLER: &[&str] = &[
    "một", "1", "cái", "cho", "tôi", "mình", "em", "anh", "chị", "giúp", "hộ", "luôn", "mới",
    "đẹp", "hiện", "đại", "dựng", "a", "an", "the", "new", "me", "modern", "simple", "đơn", "giản",
];

const SCREENS: &[&str] = &[
    "dashboard",
    "trang quản trị",
    "trang admin",
    "giao diện",
    "ui",
    "ux",
    "bảng màu",
    "phối màu",
    "typography",
    "design system",
    "responsive",
    "dark mode",
    "chế độ tối",
];

const NOT_VISUAL: &[&str] = &[
    "giao diện dòng lệnh",
    "giao diện lập trình",
    "command line",
    "cli",
    "tui",
];

const GAME: &[&str] = &["game", "trò chơi"];

const NATIVE: &[&str] = &[
    "flutter",
    "swiftui",
    "react native",
    "jetpack compose",
    "android",
    "ios",
    "wpf",
    "winui",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Job {
    NewPage,
    Redesign,
    Screen,
}

/// Tên trang đứng ngay sau động từ tạo mới, chỉ cách bằng từ đệm.
fn new_page<'a>(prompt: &str, pages: &[&'a str]) -> Option<&'a str> {
    let ascii = prompt.is_ascii();
    let same = |word: &str, w: &str| word == w || ascii && word == plain(w);
    pages.iter().copied().find(|page| {
        let forms = [page.to_string(), plain(page)];
        forms.iter().take(if ascii { 2 } else { 1 }).any(|form| {
            prompt.match_indices(&format!(" {form} ")).any(|(at, _)| {
                let before: Vec<&str> = prompt[..at].split_whitespace().collect();
                let gap = before
                    .iter()
                    .rev()
                    .take_while(|w| FILLER.iter().any(|f| same(w, f)))
                    .count();
                // "dựng" vừa là từ đệm ("xây dựng") vừa là động từ, nên soi mọi chỗ trong khoảng đệm.
                (0..=gap).any(|i| {
                    let head = format!(" {} ", before[..before.len() - i].join(" "));
                    MAKE.iter().any(|m| {
                        head.ends_with(&format!(" {m} "))
                            || ascii && head.ends_with(&format!(" {} ", plain(m)))
                    })
                })
            })
        })
    })
}

/// `prompt` đã qua `padded`. `is_game`, `is_native`: công nghệ của project.
fn job(prompt: &str, is_game: bool, is_native: bool) -> Option<(Job, &'static str)> {
    let named = (
        find(prompt, &["hallmark"]).is_some(),
        find(prompt, &["ui ux pro max"]).is_some(),
    );
    let game = is_game || find(prompt, GAME).is_some();
    let native = is_native || find(prompt, NATIVE).is_some();
    let pages = if game || native { INTRO_PAGES } else { PAGES };
    let redo = find(prompt, REDESIGN).and_then(|_| find(prompt, pages));
    // Người dùng gọi đích danh một công cụ thì theo họ.
    match named {
        (true, false) if redo.is_some() => return Some((Job::Redesign, "hallmark")),
        (true, false) => return Some((Job::NewPage, "hallmark")),
        (false, true) => return Some((Job::Screen, "ui ux pro max")),
        _ => {}
    }
    // Tên công cụ chứa "UI UX", không phải lời tả công việc.
    let prompt = &prompt.replace(" ui ux pro max ", " ");
    if let Some(w) = redo {
        return Some((Job::Redesign, w));
    }
    if find(prompt, NOT_VISUAL).is_some() {
        return None;
    }
    // "tạo trang web quản trị" vẫn là màn hình để làm việc.
    let screen = (!game).then(|| find(prompt, SCREENS)).flatten();
    match (new_page(prompt, pages), screen) {
        (Some(_), Some(s @ ("dashboard" | "trang quản trị" | "trang admin"))) => {
            Some((Job::Screen, s))
        }
        (Some(w), _) => Some((Job::NewPage, w)),
        (None, s) => s.map(|w| (Job::Screen, w)),
    }
}

/// Đề là việc thiết kế giao diện, xét riêng câu chữ.
pub fn is_design_work(prompt: &str) -> bool {
    job(&padded(prompt), false, false).is_some()
}

/// Hai công cụ này chỉ do module này gợi ý, để không có hai lời khuyên trái nhau.
pub fn is_tool(id: &str) -> bool {
    [HALLMARK, PRO_MAX].contains(&id)
}

/// Chỗ đã cài: thư mục skill của project, của người dùng, hoặc plugin Claude Code.
fn installed(project_root: &Path, home: Option<&Path>, id: &str) -> Option<PathBuf> {
    [Some(project_root), home]
        .into_iter()
        .flatten()
        .flat_map(|base| {
            AGENT_DIRS
                .iter()
                .map(move |d| base.join(d).join("skills").join(id))
        })
        .find(|dir| dir.join("SKILL.md").is_file())
        .or_else(|| {
            let list = home?.join(".claude/plugins/installed_plugins.json");
            let text = fs::read_to_string(&list).ok()?;
            text.contains(&format!("\"{id}@")).then_some(list)
        })
}

/// Lý do chọn kèm chỉ dẫn dùng công cụ nào; `None` khi đề không phải việc thiết kế giao diện.
pub fn pick(
    project_root: &Path,
    home: Option<&Path>,
    prompt: &str,
    is_game: bool,
) -> Option<String> {
    let is_native = project_root.join("pubspec.yaml").is_file();
    let (job, word) = job(prompt, is_game, is_native)?;
    let (what, lead, other) = match job {
        Job::NewPage => ("trang web mới", HALLMARK, PRO_MAX),
        Job::Redesign => ("làm lại trang web", HALLMARK, PRO_MAX),
        Job::Screen => (
            "màn hình ứng dụng hoặc giao diện đang có",
            PRO_MAX,
            HALLMARK,
        ),
    };
    let at = |id| installed(project_root, home, id);
    let how = match (at(lead), at(other)) {
        (Some(p), _) => format!("dùng `{lead}`, đã cài ở {}", p.display()),
        (None, Some(p)) => format!(
            "hợp nhất là `{lead}` nhưng CHƯA CÀI: hỏi người dùng có muốn cài không; không thì dùng `{other}` ở {}",
            p.display()
        ),
        (None, None) => format!(
            "hợp nhất là `{lead}` nhưng CHƯA CÀI: hỏi người dùng có muốn cài không; không thì làm theo mục 6 của skill"
        ),
    };
    Some(format!("đề có \"{word}\": {what}; {how}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::testdir::TempDir;

    fn kind(prompt: &str) -> Option<Job> {
        job(&padded(prompt), false, false).map(|(j, _)| j)
    }

    #[test]
    fn new_pages_go_to_hallmark() {
        for p in [
            "làm landing page cho quán cà phê",
            "tạo cho tôi một website bán hoa",
            "xây dựng trang web giới thiệu công ty",
            "thiết kế trang chủ mới cho tiệm bánh",
            "tạo web bán hàng",
            "lam trang gioi thieu cho phong kham",
            "Build a modern landing page for my app",
            "làm landing page cho app Flutter của tôi",
            "dùng Hallmark làm trang cho quán phở",
        ] {
            assert_eq!(kind(p), Some(Job::NewPage), "{p}");
        }
    }

    #[test]
    fn redesigns_and_screens_are_told_apart() {
        for p in [
            "thiết kế lại trang chủ cho đẹp hơn",
            "làm lại landing page",
            "redesign website này",
        ] {
            assert_eq!(kind(p), Some(Job::Redesign), "{p}");
        }
        for p in [
            "làm dashboard doanh thu",
            "tạo website có trang quản trị đơn hàng",
            "sửa giao diện trang chủ cho dễ nhìn",
            "thêm dark mode cho website",
            "làm lại giao diện màn hình cài đặt",
            "thiết kế trang chủ cho app Flutter, giao diện sáng",
            "dùng UI UX Pro Max làm landing page",
        ] {
            assert_eq!(kind(p), Some(Job::Screen), "{p}");
        }
    }

    #[test]
    fn small_edits_and_other_work_are_left_alone() {
        for p in [
            "đổi màu nút ở trang chủ",
            "tạo nút đăng ký ở trang chủ",
            "sửa lỗi website không tải được",
            "thêm đăng nhập cho website",
            "tạo giao diện dòng lệnh cho công cụ",
            "tạo API cho trang web",
            "làm game bắn súng, giao diện đẹp",
            "tạo website chơi game cờ vua",
            "thêm skills Hallmark để chọn giữa Hallmark và UI UX Pro Max",
            "build the project",
        ] {
            assert_eq!(kind(p), None, "{p}");
        }
        // Trang giới thiệu của game vẫn là trang web; HUD của game thì không.
        let game = |p: &str| job(&padded(p), true, false).map(|(j, _)| j);
        assert_eq!(game("làm trang giới thiệu cho game"), Some(Job::NewPage));
        assert_eq!(game("sửa giao diện thanh máu"), None);
    }

    #[test]
    fn says_what_is_installed_and_never_installs() {
        let (root, home) = (TempDir::new("web-design"), TempDir::new("web-design-home"));
        let say = |p: &str| pick(&root, Some(&*home), &padded(p), false).unwrap();
        let add = |base: &Path, dir: &str| {
            fs::create_dir_all(base.join(dir)).unwrap();
            fs::write(base.join(dir).join("SKILL.md"), "---\n---\n").unwrap();
        };
        let page = "làm landing page";

        let none = say(page);
        assert!(none.contains("`hallmark` nhưng CHƯA CÀI") && none.contains("mục 6"));

        add(&root, ".claude/skills/ui-ux-pro-max");
        let other = say(page);
        assert!(other.contains("CHƯA CÀI") && other.contains("thì dùng `ui-ux-pro-max`"));
        assert!(say("làm dashboard").contains("dùng `ui-ux-pro-max`, đã cài"));

        // Thư mục rỗng còn sót lại không phải là đã cài.
        fs::create_dir_all(home.join(".agents/skills/hallmark")).unwrap();
        assert!(say(page).contains("CHƯA CÀI"));
        add(&home, ".agents/skills/hallmark");
        assert!(say(page).contains("dùng `hallmark`, đã cài"));

        fs::remove_dir_all(home.join(".agents")).unwrap();
        fs::create_dir_all(home.join(".claude/plugins")).unwrap();
        let list = home.join(".claude/plugins/installed_plugins.json");
        fs::write(&list, r#"{"plugins":{"hallmark@hallmark":[]}}"#).unwrap();
        assert!(say(page).contains("dùng `hallmark`, đã cài"));
    }
}
