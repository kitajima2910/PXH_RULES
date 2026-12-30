//! Chọn skill chuyên môn theo công nghệ thật của project và nội dung đề. Không gọi model.
//!
//! Skill có trong `PICKS` không đi qua cách chấm điểm theo từ của Context Compiler: mô tả của chúng
//! chứa các từ rất phổ biến ("đăng nhập", "tìm kiếm") nên sẽ bị gợi ý cho cả project PHP hay Python.

use std::fs;
use std::path::Path;

use super::{clean, web_design};

struct Pick {
    id: &'static str,
    /// Dấu hiệu công nghệ trong manifest của project.
    stack: &'static [&'static str],
    stack_name: &'static str,
    /// Tên công nghệ được nêu thẳng trong đề: đủ để chọn, kể cả khi project còn trống.
    named: &'static [&'static str],
    /// Việc mà skill giúp được; chỉ tính khi project đã có công nghệ đó.
    topics: &'static [&'static str],
}

const API_TOPICS: &[&str] = &[
    "api",
    "endpoint",
    "backend",
    "server",
    "database",
    "cơ sở dữ liệu",
    "đăng nhập",
    "đăng ký",
    "đăng xuất",
    "mật khẩu",
    "tài khoản",
    "phân quyền",
    "phiên",
    "token",
    "login",
    "auth",
    "session",
    "đặt lịch",
    "đặt chỗ",
    "đặt sân",
    "đặt phòng",
    "đặt vé",
    "đặt hàng",
    "booking",
    "phân trang",
    "pagination",
    "tìm kiếm",
    "search",
    "upload",
    "tải lên",
    "cors",
    "migration",
    "deploy",
    "rate limit",
    "spam",
];

/// Thứ cần dọn, khi đề mở đầu bằng "dọn", "xóa".
pub(crate) const CLEANUP_TARGETS: &[&str] = &[
    "claude temp",
    "temp",
    "tmp",
    "tmpdir",
    "thư mục tạm",
    "file tạm",
    "đồ tạm",
];

/// Than máy chậm khi mở: cũng là việc của lệnh dọn.
pub(crate) const SLOW_COMPUTER: &[&str] = &[
    "ổ c đầy",
    "đầy ổ c",
    "mở máy chậm",
    "mở máy lâu",
    "khởi động máy chậm",
    "máy khởi động chậm",
    "đăng nhập windows chậm",
    "đăng nhập windows lâu",
];

const CLEANUP: &[&str] = &[
    "claude temp",
    "dọn temp",
    "xóa temp",
    "dọn thư mục temp",
    "xóa thư mục temp",
    "dọn thư mục tạm",
    "dọn file tạm",
    "xóa file tạm",
    "dọn đồ tạm",
    "dọn máy",
    "dọn laptop",
    "dọn ổ c",
    "ổ c đầy",
    "đầy ổ c",
    "mở máy chậm",
    "mở máy lâu",
    "khởi động máy chậm",
    "máy khởi động chậm",
    "đăng nhập windows chậm",
    "đăng nhập windows lâu",
    "máy tính chậm",
    "laptop chậm",
    "máy tính nhẹ",
    "laptop nhẹ",
];

const PICKS: &[Pick] = &[
    // Việc hẹp đứng trước việc rộng: mỗi lần chỉ lấy hai skill.
    Pick {
        id: "temp-cleanup",
        // Việc của cái máy, không phải của project: chỉ chọn theo lời trong đề.
        stack: &[],
        stack_name: "",
        named: CLEANUP,
        topics: &[],
    },
    Pick {
        id: "microsoft-store",
        stack: &[
            "\"three\"",
            "\"phaser\"",
            "\"pixi.js\"",
            "\"@babylonjs/core\"",
            "\"vite\"",
            "\"react\"",
        ],
        stack_name: "web",
        named: &[
            "microsoft store",
            "partner center",
            "pwabuilder",
            "cửa hàng microsoft",
        ],
        topics: &["msix", "windows store", "lên store"],
    },
    Pick {
        id: "offline-pwa",
        stack: &[
            "\"three\"",
            "\"phaser\"",
            "\"pixi.js\"",
            "\"@babylonjs/core\"",
            "\"vite\"",
            "\"react\"",
        ],
        stack_name: "web",
        named: &["pwa", "service worker", "progressive web app"],
        topics: &[
            "offline",
            "mất mạng",
            "ngoại tuyến",
            "không có mạng",
            "không cần mạng",
            "cài như ứng dụng",
            "cài đặt như ứng dụng",
            "kẹt bản cũ",
        ],
    },
    Pick {
        id: "game-landing-page",
        stack: &[
            "\"three\"",
            "\"phaser\"",
            "\"pixi.js\"",
            "\"@babylonjs/core\"",
        ],
        stack_name: "game web",
        named: &["landing page game", "trang giới thiệu game", "seo cho game"],
        topics: &[
            "landing page",
            "trang giới thiệu",
            "seo",
            "open graph",
            "ảnh chia sẻ",
            "json ld",
            "dữ liệu có cấu trúc",
            "sitemap",
            "lên google",
        ],
    },
    Pick {
        id: "game-video",
        stack: &[
            "\"three\"",
            "\"phaser\"",
            "\"pixi.js\"",
            "\"@babylonjs/core\"",
        ],
        stack_name: "game web",
        named: &[
            "game trailer",
            "trailer game",
            "video quảng cáo game",
            "video giới thiệu game",
        ],
        topics: &[
            "trailer",
            "video quảng cáo",
            "video giới thiệu",
            "quay video",
            "dựng video",
            "làm video",
        ],
    },
    Pick {
        id: "puzzle-levels",
        stack: &[
            "\"three\"",
            "\"phaser\"",
            "\"pixi.js\"",
            "\"@babylonjs/core\"",
            "\"vite\"",
        ],
        stack_name: "game web",
        named: &["game giải đố", "puzzle game", "sokoban", "game đẩy hộp"],
        topics: &[
            "giải đố",
            "câu đố",
            "puzzle",
            "đẩy hộp",
            "bộ giải",
            "sinh màn",
            "tạo màn",
            "gợi ý nước đi",
        ],
    },
    Pick {
        id: "asset-packing",
        stack: &[
            "\"three\"",
            "\"phaser\"",
            "\"pixi.js\"",
            "\"@babylonjs/core\"",
            "\"vite\"",
        ],
        stack_name: "game web",
        named: &["encode glb", "encode mp3", "mã hóa glb", "mã hóa mp3"],
        topics: &[
            "tab network",
            "network tab",
            "encode file",
            "encode files",
            "encode model",
            "encode sound",
            "encode assets",
            "mã hóa file",
            "mã hoá file",
            "mã hóa model",
            "mã hoá model",
            "mã hóa âm thanh",
            "mã hóa tên file",
            "giấu file",
            "giấu model",
            "giấu tên file",
            "ẩn file",
            "ẩn tên file",
            "tải trộm",
            "lấy trộm",
            "lấy cắp",
            "chống tải",
            "bảo vệ model",
            "đóng gói model",
            "obfuscate",
        ],
    },
    Pick {
        id: "multiplayer-rooms",
        stack: &[
            "\"three\"",
            "\"phaser\"",
            "\"pixi.js\"",
            "\"@babylonjs/core\"",
        ],
        stack_name: "game web",
        named: &[
            "game multiplayer",
            "multiplayer game",
            "game nhiều người chơi",
            "game online",
            "online game",
        ],
        topics: &[
            "multiplayer",
            "nhiều người chơi",
            "chơi với bạn",
            "chơi cùng bạn",
            "chơi chung",
            "chơi online",
            "đấu online",
            "trực tuyến",
            "tạo phòng",
            "phòng chơi",
            "vào phòng",
            "mã phòng",
            "ghép phòng",
            "ghép trận",
            "webrtc",
            "websocket",
            "netcode",
            "đồng bộ trận",
            "độ trễ mạng",
            "co op",
            "pvp",
        ],
    },
    Pick {
        id: "character-animation",
        stack: &["\"three\"", "\"@babylonjs/core\""],
        stack_name: "game 3D",
        named: &["mixamo", "retarget"],
        topics: &[
            "hoạt ảnh",
            "animation",
            "animations",
            "động tác",
            "trượt chân",
            "chân nhân vật",
            "tay nhân vật",
            "cổ tay",
            "lún đất",
            "lún xuống đất",
            "lơ lửng",
            "gập ngược",
            "khung xương",
            "gắn xương",
            "skinned mesh",
        ],
    },
    Pick {
        id: "game-bots",
        stack: &[
            "\"three\"",
            "\"phaser\"",
            "\"pixi.js\"",
            "\"@babylonjs/core\"",
        ],
        stack_name: "game web",
        named: &["game ai opponent", "ai đối thủ", "bot đối thủ"],
        topics: &[
            "bot",
            "bots",
            "đấu với máy",
            "chơi với máy",
            "máy chơi",
            "đối thủ máy",
            "đồng đội máy",
            "mức khó",
            "độ khó",
            "cân bằng",
            "mất cân bằng",
            "balance",
            "tự đấu",
            "mô phỏng trận",
        ],
    },
    Pick {
        id: "scene-clarity",
        stack: &["\"three\""],
        stack_name: "three.js",
        named: &[],
        topics: &[
            "bị che",
            "che khuất",
            "ô sáng",
            "tô sáng ô",
            "vùng tấn công",
            "tầm nhìn",
            "ảnh thu nhỏ",
            "thumbnail",
            "thumbnails",
        ],
    },
    Pick {
        id: "game-shell",
        stack: &[
            "\"three\"",
            "\"phaser\"",
            "\"pixi.js\"",
            "\"@babylonjs/core\"",
        ],
        stack_name: "game web",
        named: &["save game", "lưu game"],
        topics: &[
            "lưu tiến độ",
            "tiến độ chơi",
            "mất tiến độ",
            "chọn màn",
            "màn hình cài đặt",
            "menu cài đặt",
            "chấm sao",
            "giảm chuyển động",
            "mù màu",
            "màn hình đen",
            "mất card đồ họa",
            "context lost",
            "firefox",
            "safari",
            "nhiều trình duyệt",
        ],
    },
    Pick {
        id: "cloudflare-neon-api",
        stack: &[
            "@neondatabase/serverless",
            "\"wrangler\"",
            "wrangler.toml",
            "wrangler.json",
        ],
        stack_name: "Cloudflare/Neon",
        named: &[
            "cloudflare pages",
            "cloudflare workers",
            "cloudflare worker",
            "neon postgres",
            "pages functions",
        ],
        topics: API_TOPICS,
    },
    Pick {
        id: "spring-supabase-api",
        stack: &["spring-boot", "org.springframework.boot"],
        stack_name: "Spring Boot",
        named: &["spring boot"],
        topics: API_TOPICS,
    },
    Pick {
        id: "rhythm-game",
        stack: GAME_ENGINES,
        stack_name: "game web",
        named: &[
            "game nhịp",
            "game nhịp điệu",
            "game âm nhạc",
            "game nhảy theo nhạc",
            "game nhảy audition",
            "rhythm game",
            "dance game",
        ],
        topics: &[
            "theo nhạc",
            "theo nhịp",
            "đúng nhịp",
            "khớp nhịp",
            "lệch nhịp",
            "dò nhịp",
            "nhịp nhạc",
            "bpm",
            "phách",
            "vũ đạo",
            "nhảy múa",
            "điệu nhảy",
            "rhythm",
        ],
    },
    Pick {
        id: "character-outfits",
        stack: &["\"three\"", "\"@babylonjs/core\""],
        stack_name: "game 3D",
        named: &[
            "thay đồ nhân vật",
            "thay đồ cho nhân vật",
            "tủ đồ nhân vật",
            "quần áo nhân vật",
            "character customization",
        ],
        topics: &[
            "thay đồ",
            "đổi đồ",
            "mặc đồ",
            "phối đồ",
            "tủ đồ",
            "trang phục",
            "quần áo",
            "xuyên áo",
            "xuyên quần",
            "váy",
            "áo dài",
            "áo choàng",
            "outfit",
            "outfits",
            "wardrobe",
            "costume",
            "skirt",
        ],
    },
    Pick {
        id: "game-audio",
        stack: GAME_ENGINES,
        stack_name: "game web",
        named: &[
            "âm thanh game",
            "âm thanh cho game",
            "game audio",
            "game sound",
        ],
        topics: &[
            "âm thanh",
            "sfx",
            "nhạc nền",
            "nhạc game",
            "tiếng động",
            "tiếng bước chân",
            "tiếng xe",
            "tiếng súng",
            "tiếng nổ",
            "hình và tiếng",
            "không có tiếng",
            "không nghe thấy",
            "thêm tiếng",
            "nghe giả",
            "mp3",
            "sound",
            "sounds",
            "audio",
            "music",
        ],
    },
    Pick {
        id: "stylized-vfx",
        stack: &["\"three\""],
        stack_name: "Three.js",
        named: &["three.js vfx", "vfx three.js"],
        topics: &[
            "hiệu ứng",
            "vfx",
            "effect",
            "effects",
            "particle",
            "particles",
            "shader",
            "bloom",
            "kiếm khí",
            "vệt chém",
            "vệt kiếm",
            "vụ nổ",
            "cháy nổ",
            "tia lửa",
            "tia sét",
            "khói",
            "phát sáng",
            "explosion",
            "trail",
            "slash",
            "trận pháp",
            "hỏa cầu",
            "cầu lửa",
        ],
    },
    Pick {
        id: "web-game-gameplay",
        stack: &[
            "\"three\"",
            "\"phaser\"",
            "\"pixi.js\"",
            "\"@babylonjs/core\"",
        ],
        stack_name: "game web",
        named: &[
            "game three.js",
            "game web",
            "game trình duyệt",
            "browser game",
            "three.js game",
        ],
        topics: &[
            "game",
            "gameplay",
            "người chơi",
            "nhân vật",
            "kẻ địch",
            "quái",
            "boss",
            "enemy",
            "player",
            "chiến đấu",
            "đòn đánh",
            "combat",
            "camera",
            "điều khiển",
            "tay cầm",
            "gamepad",
            "cảm ứng",
            "cần ảo",
            "touch",
            "joystick",
            "va chạm",
            "nhảy",
            "màn chơi",
            "level",
            "độ khó",
            "fps",
            "giật",
            "lag",
            "hud",
            "bot",
        ],
    },
];

const GAME_ENGINES: &[&str] = &[
    "\"three\"",
    "\"phaser\"",
    "\"pixi.js\"",
    "\"@babylonjs/core\"",
];

/// Skill do module này quyết định; Context Compiler không tự chấm điểm chúng.
pub fn is_managed(id: &str) -> bool {
    id == web_design::SKILL || PICKS.iter().any(|p| p.id == id)
}

/// Các dấu hiệu công nghệ của project và module con tối đa `depth` cấp.
fn manifests(dir: &Path, depth: usize, out: &mut String) {
    const FILES: &[&str] = &[
        "package.json",
        "pom.xml",
        "build.gradle",
        "build.gradle.kts",
        "wrangler.toml",
        "wrangler.json",
        "wrangler.jsonc",
    ];
    for f in FILES {
        if let Ok(text) = fs::read_to_string(dir.join(f)) {
            out.push_str(f);
            out.push('\n');
            out.push_str(&text);
            out.push('\n');
        }
    }
    if depth == 0 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let skip = name.starts_with('.')
            || ["node_modules", "target", "dist", "build", "vendor", "src"]
                .contains(&name.as_str());
        if !skip && e.file_type().is_ok_and(|t| t.is_dir()) {
            manifests(&e.path(), depth - 1, out);
        }
    }
}

/// Chữ thường, mỗi từ cách nhau một dấu cách, có dấu cách ở hai đầu để khớp nguyên từ.
pub(crate) fn padded(text: &str) -> String {
    let words: Vec<String> = text
        .to_lowercase()
        .split(|c: char| !(c.is_alphanumeric() || c == '.'))
        .map(|w| w.trim_matches('.').to_string())
        .filter(|w| !w.is_empty())
        .collect();
    format!(" {} ", words.join(" "))
}

/// Bỏ dấu tiếng Việt của chữ thường.
pub(crate) fn plain(text: &str) -> String {
    const GROUPS: &[(&str, char)] = &[
        ("àáảãạăằắẳẵặâầấẩẫậ", 'a'),
        ("èéẻẽẹêềếểễệ", 'e'),
        ("ìíỉĩị", 'i'),
        ("òóỏõọôồốổỗộơờớởỡợ", 'o'),
        ("ùúủũụưừứửữự", 'u'),
        ("ỳýỷỹỵ", 'y'),
        ("đ", 'd'),
    ];
    text.chars()
        .map(|c| {
            GROUPS
                .iter()
                .find(|(g, _)| g.contains(c))
                .map_or(c, |(_, p)| *p)
        })
        .collect()
}

pub(crate) fn find<'a>(prompt: &str, words: &[&'a str]) -> Option<&'a str> {
    // Model nhỏ hay viết lại đề không dấu. Chỉ so không dấu khi cả đề không có dấu, và chỉ với cụm từ:
    // một từ bỏ dấu dễ trùng nghĩa khác.
    let ascii = prompt.is_ascii();
    words.iter().copied().find(|w| {
        prompt.contains(&format!(" {w} "))
            || ascii && w.contains(' ') && prompt.contains(&format!(" {} ", plain(w)))
    })
}

/// Việc thiết kế giao diện trong đề và công cụ đã cài cho việc đó.
pub fn design_route(project_root: &Path, prompt: &str) -> Option<web_design::Route> {
    let mut stack = String::new();
    manifests(project_root, 2, &mut stack);
    let is_game = GAME_ENGINES.iter().any(|s| stack.contains(s));
    web_design::route(
        project_root,
        clean::home().as_deref(),
        &padded(prompt),
        is_game,
    )
}

/// Skill nên đọc cho đề này kèm lý do, nhiều nhất hai skill.
pub fn pick(project_root: &Path, prompt: &str) -> Vec<(&'static str, String)> {
    // "Hiệu ứng âm thanh" không phải hiệu ứng hình; "không cần âm thanh" không phải việc âm thanh.
    let prompt = padded(prompt)
        .replace(" hiệu ứng âm thanh ", " âm thanh ")
        .replace(" hieu ung am thanh ", " am thanh ")
        .replace(" không cần âm thanh ", " ")
        .replace(" khong can am thanh ", " ");
    let mut stack = String::new();
    manifests(project_root, 2, &mut stack);
    let is_game = GAME_ENGINES.iter().any(|s| stack.contains(s));
    // Màn hình ứng dụng không cần đọc cả skill: tiêu chí ngắn nằm sẵn trong bước viết code.
    let design = web_design::route(project_root, clean::home().as_deref(), &prompt, is_game)
        .filter(|r| r.is_page())
        .map(|r| r.reason());
    let mut out: Vec<(&'static str, String)> = PICKS
        .iter()
        .filter_map(|p| {
            if let Some(w) = find(&prompt, p.named) {
                return Some((p.id, format!("đề nêu \"{w}\"")));
            }
            let has_stack = p.stack.iter().any(|s| stack.contains(s));
            let topic = has_stack.then(|| find(&prompt, p.topics)).flatten()?;
            Some((
                p.id,
                format!("project dùng {}, đề có \"{topic}\"", p.stack_name),
            ))
        })
        .collect();
    if let Some(reason) = design {
        // Skill hẹp nói trang cần có gì nên đứng trước; skill cách chơi chung thì đứng sau.
        let at = out
            .iter()
            .position(|(id, _)| *id == "web-game-gameplay")
            .unwrap_or(out.len());
        out.insert(at, (web_design::SKILL, reason));
    }
    out.truncate(2);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::testdir::TempDir;

    fn ids(files: &[(&str, &str)], prompt: &str) -> Vec<&'static str> {
        let dir = TempDir::new("skill-pick");
        for (name, text) in files {
            let path = dir.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        pick(&dir, prompt).into_iter().map(|(id, _)| id).collect()
    }

    const NEON: (&str, &str) = (
        "package.json",
        r#"{"dependencies":{"react":"19","@neondatabase/serverless":"1"}}"#,
    );
    const THREE: (&str, &str) = ("package.json", r#"{"dependencies":{"three":"0.175"}}"#);
    const POM: &str = "<artifactId>spring-boot-starter-parent</artifactId>";

    #[test]
    fn picks_by_stack_and_topic() {
        assert_eq!(
            ids(&[NEON], "Thêm đăng nhập bằng mật khẩu"),
            ["cloudflare-neon-api"]
        );
        assert_eq!(
            ids(&[("Backend/pom.xml", POM)], "thêm API ghi chú"),
            ["spring-supabase-api"]
        );
        assert_eq!(ids(&[THREE], "làm vụ nổ đẹp hơn"), ["stylized-vfx"]);
        assert_eq!(
            ids(&[THREE], "thêm điều khiển cảm ứng cho điện thoại"),
            ["web-game-gameplay"]
        );
        assert_eq!(
            ids(&[THREE], "hiệu ứng khi trúng kẻ địch"),
            ["stylized-vfx", "web-game-gameplay"]
        );
    }

    #[test]
    fn saves_clarity_and_landing_pages_have_their_own_skill() {
        for (prompt, id) in [
            (
                "làm trang giới thiệu có video cho game",
                "game-landing-page",
            ),
            ("thêm lưu tiến độ và màn hình cài đặt", "game-shell"),
            ("game bị màn hình đen trên Safari", "game-shell"),
            ("nhân vật bị che khi đứng sau nhà", "scene-clarity"),
        ] {
            assert_eq!(ids(&[THREE], prompt).first(), Some(&id), "{prompt}");
        }
        assert_eq!(ids(&[], "thêm phần lưu game"), ["game-shell"]);
        assert_eq!(ids(&[THREE], "dựng video giới thiệu game")[0], "game-video");
        // Cùng từ nhưng không phải game.
        let vite = ("package.json", r#"{"devDependencies":{"vite":"7"}}"#);
        assert_eq!(ids(&[vite], "làm trang giới thiệu công ty"), ["web-design"]);
        assert!(ids(&[vite], "tạo ảnh thu nhỏ cho bài viết").is_empty());
    }

    #[test]
    fn visual_design_has_its_own_skill() {
        assert_eq!(ids(&[], "làm landing page cho quán cà phê"), ["web-design"]);
        // Màn hình ứng dụng: tiêu chí nằm trong bước viết code, không bắt đọc cả skill.
        assert!(ids(&[NEON], "thêm dashboard doanh thu").is_empty());
        // Nội dung trang game theo skill hẹp, hình thức theo công cụ thiết kế.
        assert_eq!(
            ids(&[THREE], "làm landing page cho game"),
            ["game-landing-page", "web-design"]
        );
        assert!(!ids(&[THREE], "sửa giao diện thanh máu").contains(&"web-design"));
        assert!(is_managed("web-design"));
    }

    #[test]
    fn cleaning_the_computer_has_its_own_skill() {
        for prompt in [
            "dọn CLAUDE-TEMP, TEMP do vibe coding để máy tính nhẹ",
            "hãy dọn máy giúp tôi",
            "máy khởi động chậm quá, dọn file tạm đi",
            "don thu muc temp giup toi",
        ] {
            assert_eq!(
                ids(&[THREE], prompt).first(),
                Some(&"temp-cleanup"),
                "{prompt}"
            );
            assert_eq!(ids(&[], prompt), ["temp-cleanup"], "{prompt}");
        }
        // Có từ giống nhưng là việc của code.
        for prompt in [
            "làm game dọn rác",
            "thêm nút xóa mục đã tạm dừng",
            "game chạy chậm trên máy yếu",
            "trang này nặng, làm cho nhẹ hơn",
            "sửa hàm ghi vào thư mục tạm",
            "hiển thị temperature từ cảm biến",
        ] {
            assert!(!ids(&[THREE], prompt).contains(&"temp-cleanup"), "{prompt}");
        }
    }

    #[test]
    fn online_play_bots_and_animation_have_their_own_skill() {
        for (prompt, id) in [
            ("thêm chế độ chơi với bạn qua link", "multiplayer-rooms"),
            ("làm multiplayer 4 người", "multiplayer-rooms"),
            ("cho hai người chơi chung một phòng", "multiplayer-rooms"),
            ("thêm bot đối thủ có 3 mức khó", "game-bots"),
            ("luật đang mất cân bằng, chỉnh lại", "game-bots"),
            ("chân nhân vật bị trượt khi chạy", "character-animation"),
            (
                "thêm hoạt ảnh leo tường cho nhân vật",
                "character-animation",
            ),
            ("tay nhân vật bị lật ngược", "character-animation"),
        ] {
            assert_eq!(ids(&[THREE], prompt).first(), Some(&id), "{prompt}");
        }
        assert_eq!(ids(&[], "làm game multiplayer")[0], "multiplayer-rooms");
        assert_eq!(
            ids(&[THREE], "chơi online với máy có mức khó"),
            ["multiplayer-rooms", "game-bots"]
        );
        // Cùng từ nhưng là việc khác.
        let vite = ("package.json", r#"{"devDependencies":{"vite":"7"}}"#);
        assert!(ids(&[vite], "thêm trang đặt phòng khách sạn online").is_empty());
        assert!(ids(&[vite], "thêm animation cho nút bấm").is_empty());
        assert!(!ids(&[THREE], "thêm phòng ngủ vào căn nhà").contains(&"multiplayer-rooms"));
    }

    #[test]
    fn rhythm_games_and_outfits_have_their_own_skill() {
        for (prompt, id) in [
            ("nhân vật nhảy bị lệch nhịp bài hát", "rhythm-game"),
            (
                "cho nhân vật nhảy theo nhạc mp3 của người chơi",
                "rhythm-game",
            ),
            ("nhan vat nhay theo nhac", "rhythm-game"),
            ("thêm tủ đồ cho nhân vật", "character-outfits"),
            ("váy bị chân xuyên qua khi đá", "character-outfits"),
            ("quần áo xuyên người", "character-outfits"),
        ] {
            assert_eq!(ids(&[THREE], prompt).first(), Some(&id), "{prompt}");
        }
        assert_eq!(ids(&[], "làm game nhảy theo nhạc"), ["rhythm-game"]);
        // Nhảy qua vật cản, tủ đồ trong cảnh nhà, web bán quần áo.
        assert!(!ids(&[THREE], "nhân vật nhảy cao hơn").contains(&"rhythm-game"));
        let api = ("package.json", r#"{"dependencies":{"express":"5"}}"#);
        assert!(ids(&[api], "thêm API giỏ hàng quần áo")
            .iter()
            .all(|i| *i != "character-outfits"));
    }

    #[test]
    fn game_sound_has_its_own_skill() {
        for prompt in [
            "hiệu ứng âm thanh nghe giả quá, sửa đi",
            "hieu ung am thanh nghe gia qua",
            "thêm sfx chân thực cho game",
            "Sửa âm thanh trong game, đổi các tiếng sau: public/audio/xe.mp3 (nghe giả)",
            "chơi thử ok rồi, làm tiếp phần hình và tiếng",
        ] {
            let l = ids(&[THREE], prompt);
            assert_eq!(l.first(), Some(&"game-audio"), "{prompt}");
            assert!(!l.contains(&"stylized-vfx"), "{prompt}");
        }
        assert_eq!(ids(&[], "làm âm thanh cho game bắn súng"), ["game-audio"]);
        for prompt in [
            "thêm quái mới, không cần âm thanh",
            "dịch menu sang tiếng Việt",
        ] {
            assert!(!ids(&[THREE], prompt).contains(&"game-audio"), "{prompt}");
        }
        let api = ("package.json", r#"{"dependencies":{"express":"5"}}"#);
        assert!(ids(&[api], "nén file âm thanh khách tải lên").is_empty());
    }

    #[test]
    fn hiding_assets_has_its_own_skill() {
        for prompt in [
            "auto encode files model .glb, files sound .mp3, để mở tab Network không thấy",
            "giấu file nhạc và nhân vật, chống tải trộm",
            "ma hoa model cho game",
        ] {
            assert_eq!(
                ids(&[THREE], prompt).first(),
                Some(&"asset-packing"),
                "{prompt}"
            );
        }
        assert_eq!(ids(&[], "encode .glb trong bản build"), ["asset-packing"]);
        // Mã hóa thật ở server là việc khác.
        assert!(!ids(&[THREE], "mã hóa mật khẩu người chơi").contains(&"asset-packing"));
        let api = ("package.json", r#"{"dependencies":{"express":"5"}}"#);
        assert!(ids(&[api], "mã hóa file upload của khách").is_empty());
    }

    #[test]
    fn narrow_game_jobs_come_before_general_gameplay() {
        let vite = ("package.json", r#"{"devDependencies":{"vite":"7"}}"#);
        assert_eq!(
            ids(&[THREE], "thêm màn giải đố mới cho game"),
            ["puzzle-levels", "web-game-gameplay"]
        );
        assert_eq!(
            ids(&[THREE], "làm trailer cho game"),
            ["game-video", "web-game-gameplay"]
        );
        assert_eq!(ids(&[vite], "cho trang chạy khi mất mạng"), ["offline-pwa"]);
        assert_eq!(
            ids(&[], "đưa game lên Microsoft Store"),
            ["microsoft-store"]
        );
        assert_eq!(ids(&[], "tạo game giải đố ngày Tết"), ["puzzle-levels"]);
        // Cùng từ nhưng project không phải web, hoặc việc khác.
        assert!(ids(&[], "đọc file khi mất mạng").is_empty());
        assert!(ids(&[vite], "thêm trang phát video").is_empty());
    }

    #[test]
    fn prompt_without_accents_still_matches_phrases() {
        assert_eq!(
            ids(&[NEON], "them dang nhap va phan trang"),
            ["cloudflare-neon-api"]
        );
        assert_eq!(ids(&[THREE], "sua hieu ung kiem khi"), ["stylized-vfx"]);
    }

    #[test]
    fn named_technology_is_enough_for_an_empty_project() {
        assert_eq!(
            ids(&[], "Tạo web bán hàng trên Cloudflare Pages"),
            ["cloudflare-neon-api", "web-design"]
        );
        assert_eq!(
            ids(&[], "tạo REST API bằng Spring Boot"),
            ["spring-supabase-api"]
        );
        assert_eq!(
            ids(&[], "tạo game Three.js bắn súng"),
            ["web-game-gameplay"]
        );
    }

    #[test]
    fn other_stacks_and_unrelated_work_get_nothing() {
        let php = ("composer.json", r#"{"require":{"laravel/framework":"12"}}"#);
        assert!(ids(&[php], "thêm đăng nhập và tìm kiếm").is_empty());
        assert!(ids(&[], "thêm đăng nhập và tìm kiếm").is_empty());
        assert!(ids(&[NEON], "đổi màu nút ở trang chủ").is_empty());
        assert!(ids(&[THREE], "sửa chính tả trong README").is_empty());
        // Từ nằm trong từ khác không tính: "capital" không phải "api", "robot" không phải "bot".
        assert!(ids(&[NEON], "show capital letters").is_empty());
        assert!(ids(&[THREE], "vẽ robot đứng yên").is_empty());
        // Thư viện cài sẵn trong node_modules không phải công nghệ của project.
        assert!(ids(&[("node_modules/x/package.json", NEON.1)], "thêm api").is_empty());
    }
}
