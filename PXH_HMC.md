# PXH_HMC.md

## 1. CORE RULES

- Ngôn ngữ làm việc: Tiếng Việt 100%.
- Áp dụng cho mọi AI Agent và Coding Assistant.
- Đọc file này trước khi thực hiện task.
- Đọc history, memory và context liên quan trực tiếp đến TARGET nếu có thể truy cập.
- Không hỏi lại thông tin đã có trong context.
- Không giả định project đang ở trạng thái ban đầu.
- Source code hiện tại là nguồn sự thật cao nhất.
- Không tự ý mở rộng phạm vi công việc.

## 2. CONTEXT MANAGEMENT

- Chỉ đọc những file thực sự liên quan đến TARGET.
- Không đọc lại toàn bộ lịch sử hoặc tài liệu dài không cần thiết.
- Ưu tiên summary, mục lục và thông tin liên quan trước.
- Không nạp lại context đã có trong phiên làm việc.
- Không sao chép source code, log hoặc lịch sử dài vào file này.
- Nếu thiếu thông tin mới mở rộng phạm vi tìm kiếm.

## 3. DEVELOPMENT RULES

- Xác định nguyên nhân gốc trước khi sửa.
- Chỉ thay đổi trong phạm vi TARGET.
- Ưu tiên minimal patch.
- Không rewrite hoặc refactor ngoài TARGET.
- Giữ nguyên kiến trúc và behavior đang hoạt động.
- Không ghi đè thay đổi hiện có của người dùng.
- Không thêm dependency nếu không cần thiết.
- Không tạo file hoặc tính năng ngoài yêu cầu.

## 4. VERIFICATION

- Kiểm tra source sau khi sửa.
- Chạy test, build hoặc kiểm tra phù hợp với TARGET.
- Xác nhận kết quả thực tế, không suy đoán.
- Nếu không verify được, nói rõ lý do.
- Báo cáo file đã thay đổi và kết quả kiểm tra.

## 5. MEMORY & DOCUMENTATION

- PXH_HMC.md là nguồn quy tắc trung tâm.
- Không append lịch sử task vào file này.
- Cập nhật nội dung cũ thay vì tạo thông tin trùng lặp.
- Bug history, technical decisions và project details lưu trong tài liệu riêng.
- Chỉ lưu thông tin có giá trị sử dụng lâu dài.
- Không lưu log tạm thời hoặc thông tin không còn hiệu lực.

## 6. EXECUTION WORKFLOW

1. Đọc PXH_HMC.md.
2. Xác định TARGET, EXPECTED RESULT và SCOPE.
3. Kiểm tra source code và context liên quan.
4. Xác định nguyên nhân gốc hoặc phương án thực hiện.
5. Thực hiện minimal patch.
6. Verify TARGET.
7. Cập nhật tài liệu nếu cần.
8. Báo cáo kết quả ngắn gọn.

## 7. DOCUMENTATION MANAGEMENT

- PXH_HMC.md là file quy tắc trung tâm, do người dùng quản lý.
- AI Agent chịu trách nhiệm tạo và duy trì tài liệu dự án khi cần.
- Không tạo folder hoặc tài liệu nếu chưa thực sự cần thiết.
- Chỉ tạo docs/ khi project có đủ thông tin cần tách riêng.
- Tự xác định tài liệu cần thiết dựa trên quy mô project.
- Trước khi tạo file mới, kiểm tra tài liệu hiện có để tránh trùng lặp.
- Khi cập nhật tài liệu, ưu tiên sửa nội dung cũ thay vì append.
- Không tự ý xóa hoặc ghi đè tài liệu hiện có.
- Mọi tài liệu phải phản ánh trạng thái source code thực tế.
- Không tạo documentation chỉ để làm đầy cấu trúc project.

---

**TASK TEMPLATE (sử dụng riêng cho mỗi task)**

TARGET:
[Mô tả chính xác lỗi hoặc tính năng cần xử lý]

EXPECTED RESULT:
[Kết quả mong muốn]

SCOPE:
[Phạm vi được phép thay đổi]
