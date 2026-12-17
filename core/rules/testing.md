# PXH-HMC Testing & Debugging Rules

- Test-First Engineering (tùy rủi ro, không ép TDD cứng nhắc cho task `Quick`): xác định test cases từ Acceptance Criteria; với bug ưu tiên regression test tái hiện lỗi; với feature kiểm thử cả expected và failure cases.
- Phân tầng kiểm thử: Unit Test -> Integration Test -> E2E / Visual QA.
- Khi debug web/app: kiểm tra console errors, network failures, layout responsive và screenshot thực tế nếu có capability.
- Phân biệt rõ kết quả: `Verified`, `Partially Verified`, `Not Verified`; không bỏ qua test thất bại.
