//! Hỏi Git xem file nào bị bỏ qua (thường là kết quả build) và file test nào đang được sửa.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

/// Đường dẫn (phân cách bằng `/`, tính từ `root`) mà lệnh git in ra. None khi không phải git repo.
fn git_paths(root: &Path, args: &[&str]) -> Option<Vec<String>> {
    let out = Command::new("git")
        .args(args)
        .current_dir(root)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    Some(
        out.stdout
            .split(|b| *b == 0)
            .filter(|s| !s.is_empty())
            .map(|s| String::from_utf8_lossy(s).to_string())
            .collect(),
    )
}

/// File và thư mục bị `.gitignore` loại. File đã được Git theo dõi không bao giờ nằm trong đây.
#[derive(Default)]
pub struct Ignored(BTreeSet<String>);

impl Ignored {
    pub fn load(root: &Path) -> Self {
        let args = [
            "ls-files",
            "-z",
            "-o",
            "-i",
            "--exclude-standard",
            "--directory",
        ];
        let paths = git_paths(root, &args).unwrap_or_default();
        // Chính project nằm trong thư mục bị ignore của một repo khác: không có gì để lọc.
        if paths.iter().any(|p| p == "./") {
            return Self::default();
        }
        Self(
            paths
                .iter()
                .map(|p| p.trim_end_matches('/').to_string())
                .collect(),
        )
    }

    /// `rel` hoặc một thư mục cha của nó bị ignore.
    pub fn contains(&self, rel: &str) -> bool {
        !self.0.is_empty()
            && (self.0.contains(rel)
                || rel
                    .match_indices('/')
                    .any(|(i, _)| self.0.contains(&rel[..i])))
    }
}

/// Có file test nào mới hoặc đang được sửa so với commit gần nhất. None khi không phải git repo.
pub fn tests_changed(root: &Path, is_test: impl Fn(&str) -> bool) -> Option<bool> {
    let mut files = git_paths(root, &["ls-files", "-z", "-m", "-o", "--exclude-standard"])?;
    let staged = ["diff", "--cached", "--name-only", "--relative", "-z"];
    files.extend(git_paths(root, &staged).unwrap_or_default());
    Some(files.iter().any(|f| {
        is_test(&f.to_lowercase())
            // Rust đặt unit test ngay trong file nguồn.
            || (f.ends_with(".rs")
                && fs::read_to_string(root.join(f)).is_ok_and(|c| c.contains("#[test]")))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignored_covers_children_only() {
        let i = Ignored(["es", "index.js"].map(String::from).into());
        assert!(i.contains("es") && i.contains("es/lib/a.js") && i.contains("index.js"));
        assert!(!i.contains("src/index.js") && !i.contains("est/a.js"));
        assert!(!Ignored::default().contains("es"));
    }
}
