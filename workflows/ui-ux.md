# UI/UX Workflow (PXH-HMC)

## Luồng chuẩn
1. **Google Stitch (`ui_design`)**: Tạo hoặc cập nhật màn hình, layout và Design System.
2. **Design System**: Chuẩn hóa tokens (màu sắc, typography, spacing, component variants).
3. **Implementation**: Cài đặt UI theo Design System và minimal patch.
4. **Playwright Visual QA (`browser_qa`)**: Chụp screenshot, kiểm tra responsive (mobile/tablet/desktop), console errors và network failures.

## Skill thiết kế front-end: UI UX Pro Max
Khi task liên quan **front-end design** (giao diện, layout, landing page, dashboard, component, design system, màu sắc, typography), ưu tiên dùng skill [ui-ux-pro-max-skill](https://github.com/nextlevelbuilder/ui-ux-pro-max-skill) (MIT) cho bước thiết kế và Design System.

1. **Kiểm tra đã cài chưa** (chỉ đọc): thư mục `ui-ux-pro-max` trong `.claude/skills/`, `.agents/skills/`, `.cursor/skills/` của project, hoặc thư mục skills toàn cục của Agent đang dùng.
2. **Đã cài**: dùng skill để sinh Design System và khuyến nghị style/màu/typography theo project; sau đó vào bước Implementation và Visual QA như luồng chuẩn.
3. **Chưa cài**: nêu lý do và đề xuất một cách cài, rồi **chờ người dùng duyệt**, không tự cài. Cách cài (theo README của skill):
   - Claude Code: `/plugin marketplace add nextlevelbuilder/ui-ux-pro-max-skill` rồi `/plugin install ui-ux-pro-max@ui-ux-pro-max-skill`.
   - GitHub CLI: `gh skill install nextlevelbuilder/ui-ux-pro-max-skill ui-ux-pro-max --agent claude-code --scope project` (đổi `--agent` theo Agent đang dùng; `--scope user` để cài toàn cục).
   - npm CLI: `npm install -g ui-ux-pro-max-cli` rồi `uipro init --ai <agent>` trong project.
   - Yêu cầu Python 3.x để chạy script tra cứu của skill.
4. **Không cài được hoặc người dùng từ chối**: áp dụng Fallback bên dưới; nêu rõ phần việc không có skill hỗ trợ.

Skill là mã của bên thứ ba: không thay thế Task Contract, SCOPE hay Quality Gates của PXH-HMC, và đầu ra của skill vẫn phải được verify như mọi thay đổi khác.

## Fallback khi thiếu Capability
- **Thiếu Google Stitch**: Kiểm tra Figma MCP hoặc đọc Design System/CSS tokens hiện có trong project; nếu không có, lập UI spec bằng Markdown để người dùng duyệt trước khi code.
- **Thiếu Playwright**: Dùng Browser Subagent (nếu Agent hỗ trợ) hoặc thông báo rõ giới hạn không thể tự động chụp screenshot/inspect DOM và cung cấp checklist kiểm tra thủ công.
