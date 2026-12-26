//! Tự mở nhà bằng Blender để xem mái và tường có kín không.
//!
//! Đo trên model nhỏ: có sẵn script trong skill mà chỉ 2/6 lượt tự chạy; ba nhà bị hở đều không ai kiểm,
//! có lượt còn báo "mái kín".

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::time::Duration;

use crate::engine::exec::run_with_timeout;
use crate::engine::fingerprint::list;
use crate::engine::shot::loaded_assets;
use crate::engine::verify::safe_join;
use crate::services::tools::blender_program;

/// Cùng một script với skill `blender-pipeline`.
const SCRIPT: &str = include_str!("check-house.py");
const TIMEOUT: Duration = Duration::from_secs(50);
/// Mỗi file mất vài giây.
const MAX_FILES: usize = 3;
const NAMES: &[&str] = &["house", "cabin", "cottage", "nha", "nhago", "hut", "home"];

/// "public/models/nha-go_2.glb", "CabinOld.glb" có một từ là tên nhà.
fn is_house(path: &str) -> bool {
    let file = path.rsplit('/').next().unwrap_or(path);
    let Some(stem) = file.to_lowercase().strip_suffix(".glb").map(String::from) else {
        return false;
    };
    let words: Vec<&str> = stem.split(|c: char| !c.is_alphabetic()).collect();
    // "nha-tham-hiem" là nhà thám hiểm.
    if words.contains(&"tham") {
        return false;
    }
    words.iter().copied().any(|w| {
        NAMES.contains(&w)
            || ["house", "cabin", "cottage"]
                .iter()
                .any(|n| w.starts_with(n) || w.ends_with(n) && !w.ends_with("greenhouse"))
    })
}

/// File nhà trong project; đã biết game nạp gì thì chỉ lấy file được nạp.
fn houses(files: &[String], loaded: &BTreeSet<String>) -> Vec<String> {
    let all: Vec<&String> = files
        .iter()
        .filter(|f| !f.starts_with(".pxh/") && is_house(f))
        .collect();
    let used: Vec<&String> = all
        .iter()
        .copied()
        .filter(|f| {
            loaded.iter().any(|u| {
                let u = u.trim_start_matches('/');
                !u.is_empty() && (*f == u || f.ends_with(&format!("/{u}")))
            })
        })
        .collect();
    let picked = if used.is_empty() { all } else { used };
    picked.into_iter().take(MAX_FILES).cloned().collect()
}

pub fn check(root: &Path, dir: &str) -> Result<String, Vec<String>> {
    let found = houses(&list(root), &loaded_assets(root, dir));
    if found.is_empty() {
        return Err(vec!["chưa thấy file GLB nào của ngôi nhà: lưu nhà thành file có tên chứa `house`, `cabin` hoặc `nha` trong project (không nằm trong .gitignore)".into()]);
    }
    let Some(blender) = blender_program() else {
        return Err(vec!["không gọi được Blender để kiểm nhà".into()]);
    };
    let fail = |e: String| vec![format!("không kiểm được nhà: {e}")];
    let work = safe_join(root, dir).ok_or_else(|| fail(format!("đường dẫn sai: {dir}")))?;
    fs::create_dir_all(&work).map_err(|e| fail(e.to_string()))?;
    let script = work.join("check-house.py");
    fs::write(&script, SCRIPT).map_err(|e| fail(e.to_string()))?;
    let full = |p: &Path| {
        std::path::absolute(p)
            .unwrap_or_else(|_| p.to_path_buf())
            .display()
            .to_string()
    };
    let problems: Vec<String> = std::thread::scope(|s| {
        let runs: Vec<_> = found
            .iter()
            .map(|f| {
                let args: Vec<String> =
                    ["-b", "--factory-startup", "--python-exit-code", "1", "-P"]
                        .map(String::from)
                        .into_iter()
                        .chain([full(&script), "--".into(), full(&root.join(f))])
                        .collect();
                let blender = &blender;
                s.spawn(move || (f, run_with_timeout(blender, &args, root, TIMEOUT)))
            })
            .collect();
        runs.into_iter()
            .filter_map(|h| {
                let (f, r) = h.join().ok()?;
                verdict(f, r.success, r.timed_out, &r.output)
            })
            .collect()
    });
    let _ = fs::remove_file(&script);
    if problems.is_empty() {
        Ok(format!(
            "engine tự kiểm bằng Blender: {} kín mái. Khe hẹp nấp sau mép mái thì không thấy được",
            found.join(", ")
        ))
    } else {
        Err(problems)
    }
}

fn verdict(file: &str, success: bool, timed_out: bool, output: &str) -> Option<String> {
    let line = |mark: &str| output.lines().find(|l| l.trim_start().starts_with(mark));
    if success && line("ĐẠT").is_some() {
        return None;
    }
    Some(match line("HỎNG") {
        Some(l) => format!("`{file}` {}. Tính mái từ tường theo `pxh skills show blender-pipeline`, mục \"Nhà tự dựng phải kín\", rồi xuất lại", l.trim()),
        None if timed_out => format!("`{file}`: Blender chạy quá {} giây chưa xong", TIMEOUT.as_secs()),
        None => format!("`{file}`: Blender không mở được file: {}", output.lines().rev().find(|l| l.contains("rror")).unwrap_or("không rõ lý do").trim()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_house_files_by_name() {
        for f in [
            "public/models/cabin.glb",
            "a/nha-go.glb",
            "NHA_2.glb",
            "log-cabin-v2.glb",
            "treehouse.glb",
            "x/House01.glb",
        ] {
            assert!(is_house(f), "{f}");
        }
        for f in [
            "nhanvat.glb",
            "nha-tham-hiem.glb",
            "nha-tham-hiem.txt",
            "warehouse.png",
            "houses/tree.glb",
            "greenhouse.glb",
            "homework.glb",
            "chute.glb",
        ] {
            assert!(!is_house(f), "{f}");
        }
    }

    #[test]
    fn only_the_houses_in_the_game_are_checked() {
        let files: Vec<String> = [
            ".pxh/runs/cabin.glb",
            "public/models/cabin-old.glb",
            "public/models/cabin.glb",
            "src/tree.glb",
        ]
        .map(String::from)
        .into();
        let loaded = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<BTreeSet<_>>();
        assert_eq!(
            houses(&files, &loaded(&["/models/cabin.glb", "/src/tree.glb"])),
            ["public/models/cabin.glb"]
        );
        assert_eq!(
            houses(&files, &loaded(&["/public/models/cabin.glb"])),
            ["public/models/cabin.glb"]
        );
        // Chưa biết game nạp gì, hoặc chỉ nạp thứ khác: kiểm hết.
        assert_eq!(houses(&files, &loaded(&[])).len(), 2);
        assert_eq!(houses(&files, &loaded(&["/", "/src/tree.glb"])).len(), 2);
        assert!(houses(&files[3..], &loaded(&[])).is_empty());
    }

    #[test]
    fn blender_output_becomes_one_clear_line() {
        assert_eq!(verdict("a.glb", true, false, "x\nĐẠT: kín"), None);
        let bad = |ok, late, out| verdict("a.glb", ok, late, out).unwrap();
        assert!(bad(false, false, "Blender 5\nHỎNG: mái hở\n").contains("mái hở. Tính mái"));
        assert!(bad(false, true, "").contains("quá 50 giây"));
        assert!(bad(false, false, "RuntimeError: bad glTF").contains("bad glTF"));
        // Thoát êm mà không có kết luận thì không được tính là đạt.
        assert!(bad(true, false, "").contains("không rõ"));
    }

    #[test]
    fn the_skill_teaches_the_same_script() {
        let skill =
            include_str!("../../core/skills/blender-pipeline/SKILL.md").replace("\r\n", "\n");
        assert!(skill.contains(&SCRIPT.replace("\r\n", "\n")));
    }
}
