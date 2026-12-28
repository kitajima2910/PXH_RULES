# UI/UX Workflow (PXH-HMC)

## Luồng chuẩn
1. **Google Stitch (`ui_design`)**: Tạo hoặc cập nhật màn hình, layout và Design System.
2. **Design System**: Chuẩn hóa tokens (màu sắc, typography, spacing, component variants).
3. **Implementation**: Cài đặt UI theo Design System và minimal patch.
4. **Playwright Visual QA (`browser_qa`)**: Chụp screenshot, kiểm tra responsive (mobile/tablet/desktop), console errors và network failures.

## Công cụ thiết kế front-end: Hallmark và UI UX Pro Max
Khi làm **trang web mới hoặc làm lại cả trang**, đọc `pxh skills show web-design`; dashboard và màn hình ứng dụng thì theo tiêu chí ngắn engine in ra. Mỗi việc chỉ **một** công cụ dẫn dắt:

| Việc | Công cụ dẫn dắt |
| :--- | :--- |
| Trang web mới; người dùng yêu cầu làm lại cả trang | [Hallmark](https://github.com/Nutlope/hallmark) (MIT, cần Node 18) |
| Dashboard, trang quản trị, form, ứng dụng; sửa giao diện đang có | [UI UX Pro Max](https://github.com/nextlevelbuilder/ui-ux-pro-max-skill) (MIT, cần Python 3) |
| Sửa nhỏ | Không cần, giữ kiểu sẵn có |

1. `pxh engine plan` tự chọn và in công cụ nào, đã cài ở đâu. **Đã cài thì phải mở** bằng `pxh skills show <tên>`; mới cài một trong hai thì dùng công cụ đó.
2. **Chưa cài**: nêu lý do, đưa lệnh cài trong skill `web-design`, rồi **chờ người dùng duyệt**, không tự cài.
3. **Người dùng không cài**: làm theo phần dự phòng của skill `web-design`; nêu rõ phần việc không có công cụ hỗ trợ.
4. **Xong thì để engine mở trang**: `pxh engine shot trang`, sửa hết lỗi nó báo và mở ảnh ra xem.

Đây là mã của bên thứ ba: không thay thế Task Contract, SCOPE hay Quality Gates của PXH-HMC, và đầu ra vẫn phải được verify như mọi thay đổi khác.

## Fallback khi thiếu Capability
- **Thiếu Google Stitch**: Kiểm tra Figma MCP hoặc đọc Design System/CSS tokens hiện có trong project; nếu không có, lập UI spec bằng Markdown để người dùng duyệt trước khi code.
- **Thiếu Playwright**: Chạy `pxh engine shot trang` (cần Node 22 và Edge hoặc Chrome), dùng Browser Subagent (nếu Agent hỗ trợ) hoặc thông báo rõ giới hạn không thể tự động chụp screenshot/inspect DOM và cung cấp checklist kiểm tra thủ công.
