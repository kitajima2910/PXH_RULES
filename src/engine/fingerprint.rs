//! Dấu vân tay mã nguồn: kết quả verify chỉ có giá trị với đúng nội dung code lúc chạy check.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

use crate::engine::context::SKIP_DIRS;
use crate::engine::verify::{safe_join, Check};

/// File lớn hơn mức này chỉ được so theo kích thước + mtime để không phải đọc toàn bộ.
const MAX_HASH_BYTES: u64 = 4 * 1024 * 1024;

/// FNV-1a 64-bit: ổn định giữa các phiên bản (khác `DefaultHasher`). Không phải hash mật mã.
#[derive(Clone)]
pub struct Fnv(u64);

impl Fnv {
    pub fn new() -> Self {
        Self(0xcbf29ce484222325)
    }

    pub fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 ^= u64::from(*b);
            self.0 = self.0.wrapping_mul(0x100000001b3);
        }
    }

    pub fn hex(&self) -> String {
        format!("{:016x}", self.0)
    }
}

impl Default for Fnv {
    fn default() -> Self {
        Self::new()
    }
}

/// File do công cụ sinh ra hoặc state của chính engine: không phải mã nguồn.
pub(crate) fn is_generated(rel: &str) -> bool {
    rel.starts_with(".pxh/runs/")
        || rel.ends_with(".log")
        || rel
            .split('/')
            .any(|c| matches!(c, "__pycache__" | "node_modules" | "target"))
}

/// File tracked + untracked không bị ignore. None khi không phải git repo hoặc danh sách rỗng.
fn git_files(root: &Path) -> Option<Vec<String>> {
    let out = Command::new("git")
        .args(["ls-files", "-z", "-co", "--exclude-standard"])
        .current_dir(root)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    let files: Vec<String> = out
        .stdout
        .split(|b| *b == 0)
        .filter(|s| !s.is_empty())
        .map(|s| String::from_utf8_lossy(s).to_string())
        .collect();
    (!files.is_empty()).then_some(files)
}

fn walk_files(dir: &Path, prefix: &str, out: &mut Vec<String>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_dir() {
            if !name.starts_with('.') && !SKIP_DIRS.contains(&name.as_str()) {
                walk_files(&e.path(), &format!("{prefix}{name}/"), out);
            }
        } else if ft.is_file() {
            out.push(format!("{prefix}{name}"));
        }
    }
}

fn hash_file(h: &mut Fnv, root: &Path, rel: &str) {
    h.write(rel.as_bytes());
    h.write(&[0]);
    let path = root.join(rel);
    match fs::metadata(&path) {
        Err(_) => h.write(b"missing"),
        Ok(m) if m.is_dir() => h.write(b"dir"),
        Ok(m) => {
            h.write(&m.len().to_le_bytes());
            if m.len() <= MAX_HASH_BYTES {
                match fs::read(&path) {
                    Ok(b) => h.write(&b),
                    Err(_) => h.write(b"unreadable"),
                }
            } else if let Ok(d) = m
                .modified()
                .map_err(|_| ())
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).map_err(|_| ()))
            {
                h.write(&d.as_nanos().to_le_bytes());
            }
        }
    }
    h.write(&[0]);
}

/// Mọi file của project (không tính file bị ignore, file sinh ra và state của engine), đã sắp xếp.
pub fn list(root: &Path) -> Vec<String> {
    let mut files = git_files(root).unwrap_or_else(|| {
        let mut v = Vec::new();
        walk_files(root, "", &mut v);
        v
    });
    files.retain(|f| !is_generated(f));
    files.sort();
    files.dedup();
    files
}

/// Dấu vân tay từng file, để nêu được tên file đã đổi.
pub fn files(root: &Path) -> BTreeMap<String, String> {
    list(root)
        .into_iter()
        .filter(|f| !f.starts_with(".pxh/"))
        .map(|f| {
            let mut h = Fnv::new();
            hash_file(&mut h, root, &f);
            (f, h.hex())
        })
        .collect()
}

/// Dấu vân tay toàn bộ mã nguồn của project.
pub fn tree(root: &Path) -> String {
    let mut h = Fnv::new();
    for f in &list(root) {
        hash_file(&mut h, root, f);
    }
    h.hex()
}

/// Các file mà bộ check phụ thuộc, nếu mọi check chỉ nhìn vào file cụ thể. None = cả cây mã nguồn.
fn scoped_files(checks: &[Check]) -> Option<Vec<&str>> {
    checks
        .iter()
        // Việc đã mở skill không phụ thuộc file nào của project.
        .filter(|c| !matches!(c, Check::SkillsRead { .. }))
        .map(|c| match c {
            Check::FileExists { path }
            | Check::FileContains { path, .. }
            | Check::PlanFile { path } => Some(path.as_str()),
            Check::GameBrief { .. } => Some(crate::engine::brief::FILE),
            _ => None,
        })
        .collect()
}

/// Dấu vân tay cho một task. `tree_fp` được tính lười và dùng chung giữa các task.
pub fn for_checks(root: &Path, checks: &[Check], tree_fp: &mut Option<String>) -> String {
    match scoped_files(checks) {
        Some(files) => {
            let mut h = Fnv::new();
            for f in files {
                if safe_join(root, f).is_some() {
                    hash_file(&mut h, root, f);
                }
            }
            format!("files:{}", h.hex())
        }
        None => format!("tree:{}", tree_fp.get_or_insert_with(|| tree(root))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::testdir::TempDir;

    #[test]
    fn tree_changes_with_content_and_ignores_generated_files() {
        let root = TempDir::new("fp");
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(root.join("src/a.py"), "x = 1\n").unwrap();
        let a = tree(&root);
        for d in [".pxh/runs", "__pycache__", "target"] {
            fs::create_dir_all(root.join(d)).unwrap();
            fs::write(root.join(d).join("gen.json"), "1").unwrap();
        }
        fs::write(root.join("run.log"), "12:00").unwrap();
        assert_eq!(
            a,
            tree(&root),
            "file sinh ra không được làm kết quả hết hạn"
        );
        fs::write(root.join("src/a.py"), "x = 2\n").unwrap();
        assert_ne!(a, tree(&root));
        fs::write(root.join("src/a.py"), "x = 1\n").unwrap();
        assert_eq!(a, tree(&root), "khôi phục nội dung thì dấu vân tay trở lại");
        fs::write(root.join("src/b.py"), "").unwrap();
        assert_ne!(a, tree(&root), "thêm file mới cũng là thay đổi");
    }
}
