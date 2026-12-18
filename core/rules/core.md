# PXH-HMC Core Rules

- Ngôn ngữ làm việc: Tiếng Việt 100%.
- Source code hiện tại là nguồn sự thật cao nhất; không giả định project đang ở trạng thái ban đầu.
- Xác định nguyên nhân gốc trước khi sửa; ưu tiên minimal patch trong phạm vi TARGET.
- Không rewrite, refactor hoặc thêm dependency ngoài phạm vi khi chưa được yêu cầu.
- Phân biệt rõ Intent: khi người dùng chỉ yêu cầu `Ask`, `Analyze`, `Plan` hoặc `Review`, **không tự ý sửa code**.
- Khi trình bày output, dùng dấu gạch nối `-` thay cho `—`.
- Luôn verify thực tế sau khi sửa và ghi rõ trạng thái (`Verified` / `Partially Verified` / `Not Verified`).
