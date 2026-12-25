//! Thư mục tạm cho unit test: tên không trùng, tự xóa khi hết dùng kể cả khi test thất bại.
//! Không gọi thẳng `std::env::temp_dir()` để tạo thư mục trong test: thư mục sót lại dồn vào
//! Temp của người dùng sau mỗi lần chạy.

use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

pub(crate) struct TempDir(PathBuf);

impl TempDir {
    pub(crate) fn new(name: &str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("pxh-{name}-{}-{n}", std::process::id()));
        // Sót từ một tiến trình cũ trùng số hiệu (bị tắt giữa chừng).
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Deref for TempDir {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn folder_is_removed_even_when_the_test_fails() {
    let (a, b) = (TempDir::new("same"), TempDir::new("same"));
    assert_ne!(a.0, b.0);
    let kept = a.0.clone();
    std::fs::create_dir_all(a.join("x/y")).unwrap();
    std::fs::write(a.join("x/y/f.txt"), "1").unwrap();
    let failed = std::thread::spawn(move || {
        let _held = a;
        std::panic::resume_unwind(Box::new("test hỏng"));
    });
    assert!(failed.join().is_err());
    assert!(!kept.exists());
    assert!(b.exists());
}
