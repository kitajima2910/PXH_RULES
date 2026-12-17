# UI/UX Workflow (PXH-HMC)

## Luồng chuẩn
1. **Google Stitch (`ui_design`)**: Tạo hoặc cập nhật màn hình, layout và Design System.
2. **Design System**: Chuẩn hóa tokens (màu sắc, typography, spacing, component variants).
3. **Implementation**: Cài đặt UI theo Design System và minimal patch.
4. **Playwright Visual QA (`browser_qa`)**: Chụp screenshot, kiểm tra responsive (mobile/tablet/desktop), console errors và network failures.

## Fallback khi thiếu Capability
- **Thiếu Google Stitch**: Kiểm tra Figma MCP hoặc đọc Design System/CSS tokens hiện có trong project; nếu không có, lập UI spec bằng Markdown để người dùng duyệt trước khi code.
- **Thiếu Playwright**: Dùng Browser Subagent (nếu Agent hỗ trợ) hoặc thông báo rõ giới hạn không thể tự động chụp screenshot/inspect DOM và cung cấp checklist kiểm tra thủ công.
