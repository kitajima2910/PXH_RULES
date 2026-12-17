# Independent Review Workflow (PXH-HMC)

## 1. Tiêu chí Review
- **Correctness**: Logic đúng với Acceptance Criteria và edge cases.
- **Security**: Tuân thủ Global Security Policy Lock, không rò rỉ secrets, không bypass auth/sandbox.
- **Performance**: Không tạo bottleneck rõ rệt, N+1 query hoặc cấp phát thừa.
- **Maintainability**: Modular, dễ đọc, không trùng lặp logic.
- **Regression**: Không làm hỏng hành vi đang hoạt động.

## 2. Chọn Reviewer theo Capability thực tế
- Nếu môi trường hỗ trợ nhiều Agent hoặc subagent độc lập: ưu tiên giao bước Review cho reviewer độc lập khác context với người implement.
- Nếu môi trường chỉ có 1 Agent: thực hiện **Structured Self-Review** trên `git diff` thực tế và nêu rõ giới hạn chỉ có 1 Agent.

## 3. Phân loại Severity & Gate
- **Critical / High**: Bắt buộc xử lý hoặc giải thích rõ trước khi kết luận pass.
- **Medium / Low**: Ghi nhận và đề xuất hướng xử lý trong Scope hoặc TASKS.
