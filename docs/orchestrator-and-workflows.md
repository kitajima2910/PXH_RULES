# Orchestrator (`/pxh-hmc`) & Workflows

## 1. Dashboard thực tế

Khi chạy `pxh hmc [prompt]` hoặc gọi `/pxh-hmc` trong AI Agent hỗ trợ slash command:
- Hệ thống đọc config thực tế (`Global + Project-local`).
- Quét cấu trúc project (`Website`, `Game`, `Tools`, `App`, `Android`).
- Kiểm tra availability thực tế của các tool/MCP (`probeCapabilities`).
- Phân loại intent (`Ask`, `Analyze`, `Plan`, `Build`, `Review`, `Debug`) và chọn Adaptive Workflow (`Quick`, `Standard`, `Full`, `Specialized`).

## 2. Lazy Loading

Thay vì nạp toàn bộ tài liệu vào context, `lazy-loader.js` luôn nạp `core.md` + `security.md`, và chỉ nạp thêm:
- `ui-ux.md` khi làm `website` hoặc intent `Build` / `UI`.
- `testing.md` khi `Build`, `Review`, `Debug`.
- `android.md` khi project là `android`.
- `game.md` khi project là `game`.

## 3. UI/UX & Testing Workflows

Xem chi tiết tại:
- [workflows/ui-ux.md](../workflows/ui-ux.md)
- [workflows/testing-debug.md](../workflows/testing-debug.md)
- [workflows/adaptive.json](../workflows/adaptive.json)
