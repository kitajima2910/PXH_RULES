# Documentation Synchronization Workflow (`/pxh-hmc`)

## Trigger & Execution Policy
- Chỉ chạy quy trình này khi người dùng **gọi tường minh `/pxh-hmc`**.
- Là **checkpoint bắt buộc trước Git commit, push và CI/CD**.
- Nếu đồng bộ hoặc kiểm tra tài liệu thất bại: **dừng ngay và báo lỗi**, không tự động commit hoặc push khi chưa có sự cho phép của người dùng.

## Quy trình 7 bước
1. **Scan**: Quét source code, kiến trúc, cấu hình và các file `*.md` hiện có (`README.md`, `LICENSE`, `PXH_HMC.md`, `docs/*.md`).
2. **Compare**: Đối chiếu tài liệu với source code thực tế (source code là nguồn sự thật cao nhất).
3. **Identify**: Xác định các phần tài liệu lỗi thời, thiếu, sai hoặc không nhất quán.
4. **Update**: Chỉ cập nhật các file tài liệu bị ảnh hưởng, giữ nguyên cấu trúc và quy ước hiện có.
5. **Preserve Source**: Không sửa source code hoặc thêm thay đổi ngoài phạm vi khi đang sync tài liệu.
6. **Validate**: Kiểm tra toàn bộ liên kết file, tên lệnh, version và trạng thái dự án thực tế.
7. **Report**: Tổng hợp ngắn gọn danh sách file đã sửa và các vấn đề chưa giải quyết (nếu có).
