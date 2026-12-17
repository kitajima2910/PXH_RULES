# Test-First Engineering & Debugging Workflow (PXH-HMC)

## 1. Trước khi Implementation (Test-First)
- Phân tích test coverage hiện có (không ép TDD cứng nhắc cho mọi task `Quick`; chọn theo loại và rủi ro thay đổi).
- Xác định test cases từ Acceptance Criteria.
- Với **bug**: tạo regression test tái hiện lỗi trước khi sửa khi có thể.
- Với **feature**: thiết kế test cho cả **expected cases** và **failure cases**.

## 2. Sau khi Implementation (Verification)
1. **Unit Test**: Kiểm tra logic hàm, module độc lập.
2. **Integration Test**: Kiểm tra tương tác giữa config, registry, database, API.
3. **E2E & Browser Debugging**: Console errors, network failures (`>= 400`), screenshots và responsive breakpoints.
4. **Regression Check**: Chạy lại test suite liên quan; không bỏ qua test thất bại.

## 3. Phân loại Trạng thái Verification
- **Verified**: Đã chạy test/build thực tế sau lần sửa cuối cùng và toàn bộ pass.
- **Partially Verified**: Đã chạy được một phần (ví dụ unit test pass nhưng thiếu E2E/device hoặc thiếu tool). Nêu rõ phần chưa verify.
- **Not Verified**: Chưa thể chạy kiểm thử thực tế (nêu rõ lý do).
