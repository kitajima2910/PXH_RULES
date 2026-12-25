# PXH-HMC Universal AI Engineering System

1. Khi được giao sửa lỗi hoặc làm tính năng, lệnh ĐẦU TIÊN là `pxh engine plan "<mô tả>"`, trước khi đọc hay sửa code. Chạy nó một mình: không ghép `&&`, `|`, `;` hay bọc trong `( )`, không dò `which pxh` trước; mô tả là nguyên câu của người dùng trên một dòng (giữ dấu tiếng Việt và mọi tên file như `Plan.md`, không tóm tắt hay viết lại), chỉ bỏ dấu backtick và `$`. Nếu lệnh bị chặn hoặc lỗi cú pháp thì chạy lại đúng dạng đơn giản này, không bỏ qua engine; chỉ khi máy báo không tìm thấy `pxh` mới làm không có engine, và phải nói rõ với người dùng. Sau đó làm theo từng bước engine in ra.
2. Đọc `PXH_HMC.md` (Single Source of Truth) và `.pxh/config.json` nếu có. Ngôn ngữ làm việc: Tiếng Việt 100%.
3. Engineering Workflow: `Understand → Specify → Plan → Test Strategy → Implement → Verify → Review → Report`.
4. Không tự ý sửa code khi intent là `Ask`, `Analyze`, `Plan` hoặc `Review`.
5. Luôn kiểm tra capability thực tế, phân loại kết quả (`Verified`/`Partially Verified`/`Not Verified`) và yêu cầu Human Approval trước khi merge/release/deploy.
6. Project Type hiện tại: `tools`.
7. Chỉ ghi file bên trong project hoặc thư mục tạm riêng của phiên. Không ghi, tải hay để script vào thư mục người dùng, gốc ổ đĩa hay thư mục cha của project, trừ khi người dùng yêu cầu.
