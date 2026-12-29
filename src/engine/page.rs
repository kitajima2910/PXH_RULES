//! Phần bắt buộc khi làm giao diện web: mở công cụ thiết kế đã cài, và để engine tự mở trang tìm lỗi.
//!
//! Đo trên model nhỏ: công cụ đã cài mà 4/6 lượt không mở, script kiểm font 0/17 lượt chạy, trong khi trang
//! nộp ra vỡ dấu tiếng Việt, tràn ngang hoặc có nút không đọc được.

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::engine::game::compare_dir;
use crate::engine::intent::Classification;
use crate::engine::plan::{is_write_step, Task};
use crate::engine::shot;
use crate::engine::verify::{safe_join, Check};
use crate::services::skill_pick::{find, padded};
use crate::services::web_design::{self, Route};

/// Tên lượt mở trang trong `pxh engine shot`.
pub const PAGE: &str = "trang";
const RECORD: &str = "trang.json";

/// Đề nói rõ sản phẩm là trang web.
const WEB: &[&str] = &[
    "html",
    "css",
    "javascript",
    "js",
    "web",
    "website",
    "trang",
    "react",
    "vue",
    "svelte",
    "vite",
];

/// Có một trong các file này ở gốc: trang do server hoặc công cụ khác dựng, engine không tự mở được.
const SERVERS: &[&str] = &[
    "composer.json",
    "pom.xml",
    "build.gradle",
    "build.gradle.kts",
    "manage.py",
    "requirements.txt",
    "pyproject.toml",
    "pubspec.yaml",
    "Gemfile",
    "go.mod",
    "Cargo.toml",
];

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Opened {
    path: Option<String>,
    url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Found {
    url: String,
    problems: Vec<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Needs {
    /// Trang để người lạ đọc; còn lại là màn hình để làm việc.
    page: bool,
    /// Công cụ thiết kế đã cài.
    tool: Option<&'static str>,
    /// Sản phẩm là trang web.
    web: bool,
    /// Engine tự mở được trang khi verify.
    checked: bool,
}

fn has_page(root: &Path) -> bool {
    ["", "dist", "build", "public"]
        .iter()
        .any(|d| root.join(d).join("index.html").is_file())
}

/// Trang tĩnh, Vite, hoặc project còn trống.
fn can_open(root: &Path) -> bool {
    if SERVERS.iter().any(|f| root.join(f).exists()) {
        return false;
    }
    match fs::read_to_string(root.join("package.json")) {
        Ok(pkg) => pkg.contains("\"vite\"") || has_page(root) && !pkg.contains("\"next\""),
        Err(_) => true,
    }
}

/// `browser` chỉ được gọi khi thật sự cần, vì nó chạy thử Node.
pub fn needs(
    prompt: &str,
    class: &Classification,
    root: &Path,
    route: Option<Route>,
    browser: &dyn Fn() -> bool,
) -> Option<Needs> {
    if class.read_only || class.intent != "Build" || class.level == "quick" {
        return None;
    }
    let route = route?;
    let page = route.is_page();
    let web = page || !route.native && (has_page(root) || find(&padded(prompt), WEB).is_some());
    // Giao diện đang có: lỗi sẵn có ở chỗ khác không phải việc được giao, nên chỉ gợi ý.
    let whole = page || !has_page(root) && !root.join("package.json").exists();
    Some(Needs {
        page,
        tool: route.tool(),
        web,
        checked: web && whole && can_open(root) && browser(),
    })
}

/// Gắn tiêu chí và check vào bước lập kế hoạch và bước viết code.
pub fn apply(tasks: &mut [Task], needs: &Needs, run: &str) {
    let Some(write) = tasks.iter().position(|t| is_write_step(&t.title)) else {
        return;
    };
    let skills: Vec<&str> = needs
        .page
        .then_some(web_design::SKILL)
        .into_iter()
        .chain(needs.tool)
        .collect();
    if !skills.is_empty() {
        let at = tasks[..write]
            .iter()
            .position(|t| t.title.contains("Plan"))
            .unwrap_or(write.saturating_sub(1));
        let cmds: Vec<String> = skills
            .iter()
            .map(|id| format!("`pxh skills show {id}`"))
            .collect();
        let mut ac = format!("BẮT BUỘC đọc trước khi thiết kế: {}", cmds.join(" rồi "));
        if let Some(tool) = needs.tool {
            ac.push_str(&format!(". `{tool}` ĐÃ CÀI SẴN trên máy: làm theo nó không phải là cài thêm phần mềm, nên câu \"không cài thêm gì\" không cấm dùng"));
        }
        tasks[at].acceptance.push(ac);
        tasks[at].checks.push(Check::SkillsRead {
            run: run.into(),
            ids: skills.iter().map(|s| s.to_string()).collect(),
        });
    }
    if !needs.web {
        return;
    }
    let t = &mut tasks[write];
    if !needs.page {
        t.acceptance.push("Màn hình làm việc: số và bảng là chính, ít trang trí. Cột lưới dùng `minmax(0, 1fr)`; bảng rộng nằm trong khung `overflow-x: auto`; biểu đồ tự co theo bề rộng khung và thấy hết ở máy tính; có trạng thái trống khi lọc không ra gì".into());
    }
    let dir = compare_dir(run);
    if needs.checked {
        t.acceptance.push(format!("Engine tự mở trang ở 375, 768, 1280px khi verify và từ chối nếu chữ vỡ dấu tiếng Việt, tràn ngang, biểu đồ bị cắt, chữ khó đọc hoặc lỗi JavaScript. Xem trước: `pxh engine shot {PAGE}` (trang không phải `index.html` thì thêm `--path <file>.html`), rồi MỞ ẢNH `{dir}/trang-1280.png` và `{dir}/trang-375.png` ra xem"));
        t.checks.push(Check::WebPage { dir });
    } else {
        t.acceptance.push(format!("Làm xong thì chạy trang trên máy rồi `pxh engine shot {PAGE} --url http://localhost:<cổng>/<đường dẫn>`: engine mở ở ba cỡ màn hình, báo chữ vỡ dấu, tràn ngang, biểu đồ bị cắt, chữ khó đọc. Chỉ sửa lỗi thuộc phần được giao; không mở được thì nói rõ là chưa xem"));
    }
}

/// Mở trang và trả về địa chỉ cùng danh sách lỗi. Không đưa địa chỉ thì dùng lại địa chỉ lần trước.
pub fn look(
    root: &Path,
    dir: &str,
    path: Option<&str>,
    url: Option<&str>,
) -> Result<(String, Vec<String>), String> {
    let at = safe_join(root, dir).ok_or_else(|| format!("đường dẫn không hợp lệ: {dir}"))?;
    fs::create_dir_all(&at).map_err(|e| format!("không ghi được vào {dir}: {e}"))?;
    let record = at.join(RECORD);
    let target = if path.is_some() || url.is_some() {
        let new = Opened {
            path: path.map(String::from),
            url: url.map(String::from),
        };
        let text = serde_json::to_string(&new).map_err(|e| e.to_string())?;
        fs::write(&record, text).map_err(|e| format!("không ghi được vào {dir}: {e}"))?;
        new
    } else {
        fs::read_to_string(&record)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    };
    let options = json!({ "page": shot::full(&at), "path": target.path, "url": target.url, "saved": url.is_none() });
    let text = shot::open(root, &at, PAGE, options).map_err(|e| {
        format!("không mở được trang: {e}\nTrang cần cách mở riêng thì tự chạy nó rồi: `pxh engine shot {PAGE} --url http://localhost:<cổng>`; trang không phải `index.html` thì thêm `--path <file>.html`")
    })?;
    let f: Found = serde_json::from_str(&text).map_err(|_| "không đọc được kết quả".to_string())?;
    Ok((f.url, f.problems))
}

const GOOD: &str = "ở 375, 768 và 1280px: không thấy chữ vỡ dấu, tràn ngang, biểu đồ bị cắt, chữ khó đọc hay lỗi JavaScript. Engine chưa bấm nút nào, không xét chữ nằm trên ảnh hay nền chuyển màu, và không biết trang đẹp hay xấu";

pub fn check(root: &Path, dir: &str) -> Result<String, Vec<String>> {
    match look(root, dir, None, None) {
        Err(e) => Err(vec![e]),
        Ok((url, problems)) if problems.is_empty() => Ok(format!("engine tự mở {url} {GOOD}")),
        Ok((url, mut problems)) => {
            problems.insert(
                0,
                format!(
                    "engine tự mở {url} và thấy {} lỗi, sửa hết rồi verify lại:",
                    problems.len()
                ),
            );
            Err(problems)
        }
    }
}

/// Kết quả cho lệnh `pxh engine shot trang`.
pub fn describe(url: &str, dir: &str, problems: &[String]) -> String {
    let mut l = if problems.is_empty() {
        vec![format!("{url} {GOOD}")]
    } else {
        let mut l = vec![format!("{url}: {} lỗi", problems.len())];
        l.extend(problems.iter().map(|p| format!("- {p}")));
        l
    };
    l.push(format!(
        "Ảnh: {dir}/trang-375.png, trang-768.png, trang-1280.png. Mở ra xem."
    ));
    l.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::intent::classify;
    use crate::engine::plan::decompose;
    use crate::engine::testdir::TempDir;

    fn asked(root: &Path, prompt: &str) -> Option<Needs> {
        let route = web_design::route(root, None, &padded(prompt), false);
        needs(prompt, &classify(prompt, "website"), root, route, &|| true)
    }

    #[test]
    fn only_whole_web_pages_must_pass_the_browser_check() {
        let empty = TempDir::new("page-empty");
        for p in [
            "làm landing page cho quán cà phê",
            "làm dashboard doanh thu bằng HTML CSS JS thuần",
        ] {
            assert!(asked(&empty, p).unwrap().checked, "{p}");
        }
        // Không phải trang web, hoặc không nói rõ là trang web.
        for p in [
            "thiết kế giao diện máy tính bỏ túi bằng Tkinter",
            "làm giao diện cho app Flutter",
        ] {
            assert!(!asked(&empty, p).unwrap().web, "{p}");
        }
        assert_eq!(asked(&empty, "thêm API đăng nhập"), None);
        assert_eq!(asked(&empty, "dashboard này có tốt không?"), None);

        // Có sẵn trang: thêm màn hình thì chỉ gợi ý, làm lại cả trang thì phải kiểm.
        let site = TempDir::new("page-site");
        fs::write(site.join("index.html"), "x").unwrap();
        assert!(!asked(&site, "thêm dashboard doanh thu").unwrap().checked);
        assert!(asked(&site, "thiết kế lại trang chủ").unwrap().checked);

        // Trang do server dựng: engine không tự mở được.
        let php = TempDir::new("page-php");
        fs::write(php.join("composer.json"), "{}").unwrap();
        let n = asked(&php, "làm landing page").unwrap();
        assert!(n.web && !n.checked);
        let next = TempDir::new("page-next");
        fs::write(
            next.join("package.json"),
            r#"{"dependencies":{"next":"15"}}"#,
        )
        .unwrap();
        assert!(!asked(&next, "làm landing page").unwrap().checked);
    }

    #[test]
    fn installed_tools_must_be_opened_and_dashboards_get_the_short_path() {
        let plan = |needs: &Needs| {
            let root = TempDir::new("page-plan");
            let p = "làm landing page cho quán cà phê";
            let mut tasks = decompose(&classify(p, "website"), &root);
            apply(&mut tasks, needs, "r1");
            let read = tasks
                .iter()
                .flat_map(|t| &t.checks)
                .find_map(|c| match c {
                    Check::SkillsRead { ids, .. } => Some(ids.join("+")),
                    _ => None,
                })
                .unwrap_or_default();
            let write = tasks.iter().find(|t| is_write_step(&t.title)).unwrap();
            let opens = write.checks.contains(&Check::WebPage {
                dir: compare_dir("r1"),
            });
            let all: Vec<String> = tasks.iter().flat_map(|t| t.acceptance.clone()).collect();
            (read, opens, all.join("\n"))
        };
        let mut n = Needs {
            page: true,
            tool: Some("hallmark"),
            web: true,
            checked: true,
        };
        let (read, opens, text) = plan(&n);
        assert_eq!((read.as_str(), opens), ("web-design+hallmark", true));
        assert!(text.contains("ĐÃ CÀI SẴN") && !text.contains("Màn hình làm việc"));

        n.page = false;
        n.tool = None;
        n.checked = false;
        let (read, opens, text) = plan(&n);
        assert_eq!((read.as_str(), opens), ("", false));
        assert!(text.contains("Màn hình làm việc") && text.contains("--url"));

        n.web = false;
        assert!(!plan(&n).2.contains("pxh engine shot"));
    }
}
