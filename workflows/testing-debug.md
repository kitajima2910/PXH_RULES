# Testing & Debugging Workflow (PXH-HMC)

1. **Unit Test**: Kiểm tra logic hàm, module độc lập (`node --test`, `vitest`, `jest`, `pytest`).
2. **Integration Test**: Kiểm tra tương tác giữa config, registry, database, API.
3. **E2E & Browser Debugging**:
   - Kiểm tra console errors và uncaught exceptions.
   - Kiểm tra network requests (status >= 400, timeout, CORS).
   - Chụp screenshots và kiểm tra responsive ở các breakpoint chính.
4. **Báo cáo**: Chỉ kết luận pass khi đã chạy kiểm thử sau lần sửa cuối cùng và quan sát kết quả thực tế.
