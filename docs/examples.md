# Ví dụ thực tế PXH-HMC

## 1. Website (Next.js / React + UI/UX QA)
```powershell
pxh init --agents claude-code,cursor --type website
pxh hmc "xây dựng trang dashboard và kiểm tra responsive"
```
- Orchestrator chọn `Build` + mức `Full`, nạp `core`, `security`, `ui-ux`, `testing`.
- Kiểm tra `ui_design` (Stitch/Figma) và `browser_qa` (Playwright). Nếu thiếu, tự động chuyển sang fallback (`design-spec-markdown` / `manual-browser-checklist`).

## 2. Android App
```powershell
pxh init --agents antigravity --type android
pxh hmc "sửa lỗi build gradle"
```
- Orchestrator chọn `Debug` + mức `Specialized`, nạp `core`, `security`, `android`, `testing`.
- Kiểm tra `android` CLI / `adb` thực tế trước khi đề xuất lệnh chạy trên emulator/device.

## 3. Game 3D (Godot / Unity / Three.js)
```powershell
pxh init --agents cursor,antigravity --type game
pxh doctor
```
- Tự động nhận diện `project.godot`, `ProjectSettings/ProjectVersion.txt` hoặc `three` trong `package.json`.

## 4. Kiểm tra Skill ngoài trước khi cài
```powershell
pxh skills inspect ./candidate-skill.json
```
- Trả về cảnh báo về nguồn, license, compatibility và dependencies mà không tải hoặc chạy mã nguồn.
