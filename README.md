# PXH_RULES

Bộ quy tắc dùng chung cho AI Agent và Coding Assistant trong các dự án PXH.

## Nội dung

| File | Vai trò |
| --- | --- |
| [PXH_HMC.md](PXH_HMC.md) | Quy tắc trung tâm (Single Source of Truth) cho toàn bộ dự án. |
| [CLAUDE.md](CLAUDE.md) | Hướng dẫn cho Claude Code: đọc và tuân thủ `PXH_HMC.md` trước khi làm task. |
| [AGENTS.md](AGENTS.md) | Hướng dẫn cho các AI agent đọc file `AGENTS.md`. |
| [GEMINI.md](GEMINI.md) | Hướng dẫn cho Gemini. |

`CLAUDE.md`, `AGENTS.md` và `GEMINI.md` có cùng nội dung, đều trỏ về `PXH_HMC.md` làm nguồn quy tắc duy nhất.

## Cách sử dụng

1. Sao chép `PXH_HMC.md` vào thư mục gốc của dự án.
2. Sao chép file hướng dẫn tương ứng với công cụ đang dùng (`CLAUDE.md`, `AGENTS.md` hoặc `GEMINI.md`) vào cùng thư mục.
3. Trước khi thực hiện task, agent sẽ đọc `PXH_HMC.md` và làm theo các quy tắc trong đó.

## Quy tắc chính

- Làm việc bằng tiếng Việt.
- Source code hiện tại là nguồn sự thật cao nhất; không giả định project đang ở trạng thái ban đầu.
- Xác định nguyên nhân gốc trước khi sửa. Ưu tiên minimal patch, chỉ thay đổi trong phạm vi task và không tự ý mở rộng phạm vi.
- Không ghi đè thay đổi hiện có của người dùng.
- Verify kết quả thực tế trước khi báo cáo, nêu rõ file đã thay đổi và kết quả kiểm tra.

## Giấy phép

Dự án được phát hành theo [giấy phép MIT](LICENSE).

Bản quyền thuộc về Phạm Xuân Hoài (Kitajima2910 aka PXH2910).
