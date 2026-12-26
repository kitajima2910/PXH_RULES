# Cài đặt & Cấu hình PXH-HMC (`pxh` Rust CLI)

## 1. Cài đặt từ GitHub Releases (Không cần Rust hoặc Cargo)

Tải bản dựng phù hợp với hệ điều hành từ trang **GitHub Releases** của `kitajima2910/PXH_RULES`:

| Nền tảng | File phát hành |
| :--- | :--- |
| Windows (x64) | `pxh-vX.Y.Z-x86_64-pc-windows-msvc.zip` |
| Linux (x64 GNU) | `pxh-vX.Y.Z-x86_64-unknown-linux-gnu.tar.gz` |
| Linux (x64 Static musl) | `pxh-vX.Y.Z-x86_64-unknown-linux-musl.tar.gz` |
| Linux (ARM64) | `pxh-vX.Y.Z-aarch64-unknown-linux-gnu.tar.gz` |
| macOS (Apple Silicon) | `pxh-vX.Y.Z-aarch64-apple-darwin.tar.gz` |
| macOS (Intel) | `pxh-vX.Y.Z-x86_64-apple-darwin.tar.gz` |

### Kiểm tra SHA256 Checksum
- **Windows (PowerShell)**:
  ```powershell
  Get-FileHash pxh-vX.Y.Z-x86_64-pc-windows-msvc.zip -Algorithm SHA256
  # Đối chiếu với giá trị trong SHA256SUMS.txt
  ```
- **Linux / macOS**:
  ```bash
  sha256sum -c SHA256SUMS.txt --ignore-missing
  ```

### Thêm `pxh` vào PATH
- **Windows**:
  1. Giải nén `pxh.exe` vào thư mục cố định (ví dụ `C:\Tools\pxh\pxh.exe`).
  2. Mở PowerShell mới và chạy:
     ```powershell
     $dir = "C:\Tools\pxh"
     $old = [Environment]::GetEnvironmentVariable("Path", "User")
     if (("$old" -split ";") -notcontains $dir) { [Environment]::SetEnvironmentVariable("Path", "$old;$dir".Trim(";"), "User") }
     ```
  3. Mở lại terminal và kiểm tra `pxh --version`.
- **Linux / macOS**:
  ```bash
  tar -xzf pxh-vX.Y.Z-<target>.tar.gz
  sudo install -m 755 pxh /usr/local/bin/pxh
  pxh --version
  ```
  *(Nếu macOS báo cảnh báo Gatekeeper: `xattr -d com.apple.quarantine /usr/local/bin/pxh`)*

### Build từ source (tùy chọn cho developer)
```bash
cargo build --release
```

---

## 2. Cài đặt Global (`~/.pxh/` / `%USERPROFILE%\.pxh\`)

```powershell
pxh install
```

Cấu trúc sau khi cài đặt:
- `~/.pxh/config.json`: Cấu hình global mặc định.
- `~/.pxh/overrides/config.json`: Tùy biến cá nhân (được bảo toàn khi `pxh update`).
- `~/.pxh/core/security-policy.json`: Security Policies bắt buộc (Global Lock).
- `~/.pxh/skills/`: Kho skill global.

## 3. Khởi tạo trong Project (`.pxh/`)

```powershell
pxh init --agents antigravity,claude-code,cursor
```

- Chỉ tạo `.pxh/config.json` và `.pxh/skills/` (không sao chép toàn bộ Global PXH vào project).
- Nếu project chưa có `PXH_HMC.md`, CLI tự tạo từ bản chuẩn nhúng trong binary.
- Nếu project đã có `PXH_HMC.md` kiểu cũ (legacy), CLI giữ nguyên file cũ và đánh dấu `legacyDetected: true`.

## 4. Thứ tự ưu tiên Configuration Resolver

1. **Global Security Policy Lock** (`core/security-policy.json`) — Bất biến, project-local không thể tắt.
2. **Project-local** (`.pxh/config.json`).
3. **Global Overrides** (`~/.pxh/overrides/config.json`).
4. **Global Config** (`~/.pxh/config.json`).
5. **Core Defaults**.

## 5. Quy trình phát hành GitHub Release an toàn

1. Đảm bảo `ci.yml` pass trên Windows, Linux, macOS (`cargo fmt --check`, `cargo clippy`, `cargo test`).
2. Cập nhật `version` trong `Cargo.toml` và commit.
3. Chỉ tạo và push tag `vX.Y.Z` khi CI xanh:
   ```bash
   git tag v1.0.0
   git push origin v1.0.0
   ```
4. Workflow `release.yml` sẽ tự động verify lại trước khi cross-compile, tạo `SHA256SUMS.txt` và đăng lên GitHub Releases.
