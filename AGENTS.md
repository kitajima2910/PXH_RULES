# Hướng Dẫn Dự Án

Trước khi thực hiện bất kỳ task nào:

1. Đọc file `PXH_HMC.md` tại thư mục gốc project.
2. Tuân thủ toàn bộ quy tắc được định nghĩa trong `PXH_HMC.md`.
3. Chỉ đọc thêm tài liệu dự án có liên quan trực tiếp đến task hiện tại.
4. Không đọc lại tài liệu hoặc context không cần thiết.

`PXH_HMC.md` là nguồn quy tắc duy nhất (Single Source of Truth) cho toàn bộ project.

<!-- PXH-HMC:START -->
# PXH-HMC Universal AI Engineering System

1. Đọc `PXH_HMC.md` (Single Source of Truth) và `.pxh/config.json` nếu có.
2. Ngôn ngữ làm việc: Tiếng Việt 100%.
3. Engineering Workflow: `Understand → Specify → Plan → Test Strategy → Implement → Verify → Review → Report`.
4. Không tự ý sửa code khi intent là `Ask`, `Analyze`, `Plan` hoặc `Review`.
5. Luôn kiểm tra capability thực tế, phân loại kết quả (`Verified`/`Partially Verified`/`Not Verified`) và yêu cầu Human Approval trước khi merge/release/deploy.
6. Project Type hiện tại: `tools`.
<!-- PXH-HMC:END -->
