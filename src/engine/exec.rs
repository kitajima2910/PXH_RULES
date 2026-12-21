//! Thực thi tiến trình có kiểm soát (không qua shell, có timeout, giới hạn output).

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const MAX_OUTPUT_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone)]
pub struct ExecResult {
    pub exit_code: Option<i32>,
    pub success: bool,
    pub timed_out: bool,
    pub spawn_error: Option<String>,
    pub duration_ms: u128,
    pub output: String,
}

fn read_capped<R: Read + Send + 'static>(mut r: R) -> thread::JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut buf = Vec::new();
        let mut chunk = [0u8; 8192];
        while let Ok(n) = r.read(&mut chunk) {
            if n == 0 {
                break;
            }
            // Vẫn đọc hết để tiến trình con không bị block, nhưng chỉ giữ phần đầu.
            if buf.len() < MAX_OUTPUT_BYTES {
                let take = n.min(MAX_OUTPUT_BYTES - buf.len());
                buf.extend_from_slice(&chunk[..take]);
            }
        }
        buf
    })
}

/// Chạy `program args` trong `cwd`; kill khi quá `timeout`.
pub fn run_with_timeout(
    program: &str,
    args: &[String],
    cwd: &Path,
    timeout: Duration,
) -> ExecResult {
    let start = Instant::now();
    let spawned = Command::new(program)
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();

    let mut child = match spawned {
        Ok(c) => c,
        Err(e) => {
            return ExecResult {
                exit_code: None,
                success: false,
                timed_out: false,
                spawn_error: Some(e.to_string()),
                duration_ms: start.elapsed().as_millis(),
                output: String::new(),
            }
        }
    };

    let out_h = child.stdout.take().map(read_capped);
    let err_h = child.stderr.take().map(read_capped);

    let mut timed_out = false;
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Some(s),
            Ok(None) => {
                if start.elapsed() >= timeout {
                    timed_out = true;
                    let _ = child.kill();
                    break child.wait().ok();
                }
                thread::sleep(Duration::from_millis(20));
            }
            Err(_) => break None,
        }
    };

    let mut output = String::new();
    for h in [out_h, err_h].into_iter().flatten() {
        if let Ok(bytes) = h.join() {
            let s = String::from_utf8_lossy(&bytes);
            if !s.trim().is_empty() {
                if !output.is_empty() {
                    output.push('\n');
                }
                output.push_str(s.trim());
            }
        }
    }

    ExecResult {
        exit_code: status.and_then(|s| s.code()),
        success: !timed_out && status.is_some_and(|s| s.success()),
        timed_out,
        spawn_error: None,
        duration_ms: start.elapsed().as_millis(),
        output,
    }
}

/// Giữ lại `max` ký tự cuối (nơi lỗi thường xuất hiện) của output.
pub fn tail(s: &str, max: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max {
        return s.to_string();
    }
    let t: String = chars[chars.len() - max..].iter().collect();
    format!("...{t}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tail_keeps_end() {
        assert_eq!(tail("abcdef", 3), "...def");
        assert_eq!(tail("abc", 5), "abc");
    }

    #[test]
    fn missing_binary_reports_spawn_error() {
        let r = run_with_timeout(
            "pxh-definitely-not-a-binary",
            &[],
            Path::new("."),
            Duration::from_secs(2),
        );
        assert!(!r.success);
        assert!(r.spawn_error.is_some());
    }
}
