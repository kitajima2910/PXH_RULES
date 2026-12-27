# Hướng Dẫn Dự Án

Trước khi thực hiện bất kỳ task nào:

1. Đọc file `PXH_HMC.md` tại thư mục gốc project.
2. Tuân thủ toàn bộ quy tắc được định nghĩa trong `PXH_HMC.md`.
3. Chỉ đọc thêm tài liệu dự án có liên quan trực tiếp đến task hiện tại.
4. Không đọc lại tài liệu hoặc context không cần thiết.

`PXH_HMC.md` là nguồn quy tắc duy nhất (Single Source of Truth) cho toàn bộ project.

<!-- PXH-HMC:START -->
# PXH-HMC Universal AI Engineering System

**Dọn máy, dọn Temp, xóa nhiều file không do phiên này tạo ra: PHẢI liệt kê và hỏi trước, chưa được đồng ý thì không xóa gì.** Dọn máy thì chạy `pxh clean` (chỉ đếm), đưa bảng cho người dùng rồi dừng chờ. CẤM tự viết `Remove-Item`, `rm -rf` cho việc này: đã từng xóa mất repo chưa commit.

1. Khi được giao sửa lỗi, làm tính năng, dọn hay xóa file (kể cả dọn máy, dọn Temp) hoặc việc nào khác có thay đổi file, lệnh ĐẦU TIÊN là `pxh engine plan "<mô tả>"`, trước khi đọc, sửa hay xóa gì. Chạy nó một mình: không ghép `&&`, `|`, `;` hay bọc trong `( )`, không dò `which pxh` trước; mô tả là nguyên câu của người dùng trên một dòng (giữ dấu tiếng Việt và mọi tên file như `Plan.md`, không tóm tắt hay viết lại), chỉ bỏ dấu backtick và `$`. Nếu lệnh bị chặn hoặc lỗi cú pháp thì chạy lại đúng dạng đơn giản này, không bỏ qua engine; chỉ khi máy báo không tìm thấy `pxh` mới làm không có engine, và phải nói rõ với người dùng. Sau đó làm theo từng bước engine in ra.
2. Đọc `PXH_HMC.md` (Single Source of Truth) và `.pxh/config.json` nếu có. Ngôn ngữ làm việc: Tiếng Việt 100%.
3. Engineering Workflow: `Understand → Specify → Plan → Test Strategy → Implement → Verify → Review → Report`.
4. Không tự ý sửa code khi intent là `Ask`, `Analyze`, `Plan` hoặc `Review`.
5. Luôn kiểm tra capability thực tế, phân loại kết quả (`Verified`/`Partially Verified`/`Not Verified`) và yêu cầu Human Approval trước khi merge/release/deploy.
6. Project Type hiện tại: `tools`.
7. Chỉ ghi file bên trong project hoặc thư mục tạm riêng của phiên. Không ghi, tải hay để script vào thư mục người dùng, gốc ổ đĩa hay thư mục cha của project, trừ khi người dùng yêu cầu.
<!-- PXH-HMC:END -->
