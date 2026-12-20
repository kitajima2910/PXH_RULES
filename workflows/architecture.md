# Architecture & Code Quality Workflow (`/pxh-hmc`)

## Nguyên tắc
- Không áp một mô hình cố định cho mọi project. Agent phải **tự khảo sát project thật**, hiểu hiện trạng rồi mới đề xuất giải pháp.
- Source code hiện tại là nguồn sự thật cao nhất; ưu tiên kiến trúc và quy ước **đang có**, không rewrite ngoài `SCOPE`.
- Intent `Ask` / `Analyze` / `Plan` / `Review`: chỉ đề xuất, **không sửa code**. Chỉ triển khai khi người dùng duyệt.

## Khi nào chạy
- Task thay đổi cấu trúc, thêm module/feature lớn, hoặc người dùng hỏi về kiến trúc, chất lượng code, pattern.
- Task nhỏ (`Quick`) chỉ cần tuân thủ quy ước hiện có, không chạy đủ quy trình này.

## Quy trình
1. **Probe** (chỉ đọc): xác định `Project Type`, ngôn ngữ, framework, build/test/lint tool, cấu trúc thư mục, entry point, ranh giới module, và công cụ chất lượng đã cấu hình (formatter, linter, CI).
2. **Nhận diện kiến trúc hiện có**: layered, MVC/MVVM, component-based, ECS, CLI command/service, plugin... Ghi rõ bằng chứng (file/thư mục cụ thể).
3. **Đánh giá**: chỉ ra vấn đề thực tế (logic lẫn lớp, trùng lặp, coupling cao, file quá lớn, thiếu test, vi phạm quy ước đang có). Không nêu vấn đề không có bằng chứng.
4. **Đề xuất giải pháp**: 1–3 phương án, mỗi phương án nêu rõ lợi ích, chi phí, rủi ro, phạm vi file ảnh hưởng và cách verify; kèm khuyến nghị.
5. **Chờ duyệt** rồi mới `Implement` theo phương án đã chọn, minimal patch, giữ behavior đang hoạt động.

## Gợi ý theo Project Type (tham khảo, không bắt buộc)
| Type | Hướng ưu tiên |
| --- | --- |
| `website` / `app` có UI + dữ liệu | Tách View / Controller / Model (MVC, MVVM hoặc component + service) nếu project chưa tách; giữ framework convention. |
| `tools` / CLI | Tách command (parse) / service (logic) / model; ít pattern, tránh over-engineering. |
| `game` | Game loop, component/ECS, state machine, object pool; không ép MVC. |
| `android` | MVVM / Clean Architecture theo hướng dẫn nền tảng. |
| Backend API | Controller / Service / Repository, validate ở biên. |

## Design Pattern
- Chỉ đề xuất pattern khi giải quyết **vấn đề cụ thể** đã chỉ ra (vd. Strategy thay chuỗi `if/else` theo loại, Adapter cho tích hợp ngoài, Factory khi khởi tạo phức tạp).
- Không thêm abstraction hoặc dependency "để cho đúng pattern".

## Tiêu chí chất lượng code
- Đúng phạm vi, dễ đọc, một trách nhiệm cho mỗi module/hàm, không trùng lặp đáng kể.
- Tuân thủ formatter/linter của project; build, test, lint pass; không bỏ qua test thất bại.
- Hành vi mới có test hoặc nêu rõ vì sao chưa verify được.
