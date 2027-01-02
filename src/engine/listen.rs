//! Trang nghe thử: AI không nghe được nên người dùng phải nghe từng file rồi chọn "Được" hoặc "Đổi".

use std::fs;
use std::path::Path;

use serde_json::Value;

use crate::engine::fingerprint::list;

/// Tên trong `pxh engine shot`.
pub const LISTEN: &str = "nghe-thu";
pub const FILE: &str = ".pxh/nghe-thu.html";
pub const LICENSES: &str = "ASSETS_LICENSE.md";

/// Vật có thật: bản tự tổng hợp nghe giả, chỉ được dùng tạm. Trùng với `REAL` trong skill `game-audio`.
const REAL: &[&str] = &["hit", "explosion", "step", "wind", "rain", "fire"];

const PAGE: &str = include_str!("nghe-thu.html");

struct Sound {
    file: String,
    kind: String,
    synth: Option<String>,
    /// Dòng của file này trong `ASSETS_LICENSE.md`.
    license: Option<String>,
}

fn name(file: &str) -> &str {
    file.rsplit('/').next().unwrap_or(file)
}

/// `hit.mp3` không khớp với dòng của `big-hit.mp3`.
fn mentions(line: &str, file: &str) -> bool {
    line.match_indices(file).any(|(at, _)| {
        !line[..at]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_alphanumeric() || c == '-' || c == '_')
    })
}

fn sounds(root: &Path) -> Vec<Sound> {
    let licenses = fs::read_to_string(root.join(LICENSES)).unwrap_or_default();
    list(root)
        .into_iter()
        .filter(|f| {
            f.to_lowercase().ends_with(".mp3")
                && !f
                    .split('/')
                    .any(|p| matches!(p, "dist" | "build" | "raw-audio") || p.starts_with('.'))
        })
        .map(|file| {
            let n = name(&file).to_string();
            let folder = &file[..file.len() - n.len()];
            let entry = fs::read_to_string(root.join(folder).join("sounds.json"))
                .ok()
                .and_then(|t| serde_json::from_str::<Value>(&t).ok())
                .and_then(|v| v.as_object()?.values().find(|s| s["file"] == *n).cloned())
                .unwrap_or_default();
            let text = |k: &str| entry[k].as_str().map(String::from);
            Sound {
                kind: text("kind").unwrap_or_default(),
                synth: text("synth"),
                license: licenses
                    .lines()
                    .find(|l| mentions(l, &n))
                    .map(|l| l.trim().to_string()),
                file,
            }
        })
        .collect()
}

/// Tiếng của vật có thật mà lại tự tổng hợp, chưa ghi rõ là để tạm.
pub fn fakes(root: &Path) -> Vec<String> {
    sounds(root)
        .iter()
        .filter(|s| s.synth.as_deref().is_some_and(|k| REAL.contains(&k)))
        .filter(|s| {
            !s.license
                .as_deref()
                .is_some_and(|l| l.to_lowercase().contains("tổng hợp tạm"))
        })
        .map(|s| name(&s.file).to_string())
        .collect()
}

/// Danh sách link để người dùng tự tải bản thu thay cho tiếng tổng hợp tạm.
pub const WANTED: &str = "TIENG_CAN_TAI.md";

const PAGES: [&str; 2] = [
    "https://pixabay.com/sound-effects/",
    "https://pixabay.com/music/",
];

/// File ghi là "tổng hợp tạm" mà chưa có dòng nào đưa link Pixabay cho nó.
pub fn unlinked(root: &Path) -> Vec<String> {
    let wanted = fs::read_to_string(root.join(WANTED)).unwrap_or_default();
    let linked = |n: &str| {
        wanted.lines().any(|l| {
            mentions(l, n)
                && PAGES.iter().any(|p| {
                    l.split(p)
                        .skip(1)
                        .any(|rest| rest.starts_with(|c: char| c.is_alphanumeric()))
                })
        })
    };
    sounds(root)
        .iter()
        .filter(|s| {
            s.license
                .as_deref()
                .is_some_and(|l| l.to_lowercase().contains("tổng hợp tạm"))
        })
        .map(|s| name(&s.file))
        .filter(|n| !linked(n))
        .map(String::from)
        .collect()
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Địa chỉ của file tính từ `.pxh/`.
fn address(file: &str) -> String {
    let mut s = String::from("../");
    for b in file.bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.".contains(&b) {
            s.push(b as char);
        } else {
            s.push_str(&format!("%{b:02X}"));
        }
    }
    s
}

/// Tạo trang nghe thử, trả về số tiếng trong trang.
pub fn write(root: &Path) -> Result<usize, String> {
    let all = sounds(root);
    if all.is_empty() {
        return Err("chưa có file .mp3 nào trong project".into());
    }
    let rows: String = all
        .iter()
        .map(|s| {
            let kind = match s.kind.as_str() {
                "music" => "nhạc nền",
                "loop" => "tiếng lặp",
                "sfx" => "hiệu ứng",
                _ => "chưa phân loại",
            };
            let source = match (&s.synth, &s.license) {
                (Some(_), _) => "máy tự tổng hợp",
                (None, Some(l)) => l.as_str(),
                (None, None) => "chưa ghi nguồn",
            };
            format!(
                "<li data-file=\"{0}\"><h2>{0}</h2><p>{kind} · {1}</p><audio controls preload=\"none\" src=\"{2}\"></audio><button type=\"button\" class=\"five\">Nghe 5 lần liền</button><fieldset><legend>{0}</legend><label><input type=\"radio\" name=\"{0}\" value=\"ok\"> Được</label><label><input type=\"radio\" name=\"{0}\" value=\"no\"> Đổi</label></fieldset><input class=\"why\" aria-label=\"Lý do đổi {0}\" placeholder=\"Vì sao? Ví dụ: nghe giả, to quá\"></li>\n",
                escape(&s.file),
                escape(source.trim_matches(['|', ' '])),
                address(&s.file),
            )
        })
        .collect();
    fs::create_dir_all(root.join(".pxh"))
        .and_then(|()| fs::write(root.join(FILE), PAGE.replace("<!--ROWS-->", &rows)))
        .map_err(|e| format!("không ghi được {FILE}: {e}"))?;
    Ok(all.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::testdir::TempDir;

    #[test]
    fn temporary_sounds_need_a_download_link() {
        let d = TempDir::new("wanted");
        let a = d.join("public/audio");
        fs::create_dir_all(&a).unwrap();
        for n in ["bgm.mp3", "wind.mp3", "gong.mp3"] {
            fs::write(a.join(n), "x").unwrap();
        }
        fs::write(
            d.join(LICENSES),
            "| public/audio/bgm.mp3 | Tổng hợp tạm |\n| public/audio/wind.mp3 | tổng hợp tạm |\n| public/audio/gong.mp3 | CC0 |",
        )
        .unwrap();
        assert_eq!(unlinked(&d), ["bgm.mp3", "wind.mp3"]);
        let want = |t: &str| fs::write(d.join(WANTED), t).unwrap();
        // Link trơn không kèm từ khóa, hoặc link trang khác, không giúp được người dùng.
        want("bgm.mp3 https://pixabay.com/music/\nwind.mp3 https://example.com/wind");
        assert_eq!(unlinked(&d).len(), 2);
        want("| bgm.mp3 | https://pixabay.com/music/search/zen/ |\n| wind.mp3 | [gió](https://pixabay.com/sound-effects/search/cave%20wind/) |");
        assert!(unlinked(&d).is_empty());
    }

    #[test]
    fn synthetic_sounds_of_real_things_must_be_declared() {
        let d = TempDir::new("listen");
        assert!(write(&d).is_err());
        let a = d.join("public/audio");
        fs::create_dir_all(&a).unwrap();
        for n in ["gio dem.mp3", "coin.mp3", "duck.mp3"] {
            fs::write(a.join(n), "x").unwrap();
        }
        fs::write(
            a.join("sounds.json"),
            r#"{"w":{"file":"gio dem.mp3","kind":"loop","synth":"wind"},"coin":{"file":"coin.mp3","kind":"sfx","synth":"coin"},"duck":{"file":"duck.mp3","kind":"sfx"}}"#,
        )
        .unwrap();
        assert_eq!(fakes(&d), ["gio dem.mp3"]);
        let note = |t: &str| fs::write(d.join(LICENSES), t).unwrap();
        // Có dòng nguồn nhưng không nói là để tạm, hoặc dòng của file khác.
        note("| gio dem.mp3 | của project |");
        assert_eq!(fakes(&d).len(), 1);
        note("| ngoai-gio dem.mp3 | tổng hợp tạm |");
        assert_eq!(fakes(&d).len(), 1);
        note("| public/audio/gio dem.mp3 | Tổng hợp tạm |\n| duck.mp3 | A <b> | CC0 |");
        assert!(fakes(&d).is_empty());

        assert_eq!(write(&d), Ok(3));
        let page = fs::read_to_string(d.join(FILE)).unwrap();
        assert!(page.contains("../public/audio/gio%20dem.mp3"), "{page}");
        assert!(page.contains("A &lt;b&gt;") && !page.contains("<!--ROWS-->"));
        // Bản build không hiện lần hai.
        fs::create_dir_all(d.join("dist")).unwrap();
        fs::write(d.join("dist/coin.mp3"), "x").unwrap();
        assert_eq!(write(&d), Ok(3));
    }
}
