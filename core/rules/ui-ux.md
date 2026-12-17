# PXH-HMC UI/UX Workflow Rules

- Luồng chuẩn: Google Stitch -> Design System -> Implementation -> Playwright Visual QA.
- Kiểm tra capability `ui_design` và `browser_qa` trước khi chạy.
- Nếu thiếu Stitch: dùng Design System / token hiện có trong project hoặc lập spec UI trước khi code.
- Nếu thiếu Playwright: dùng browser subagent (nếu Agent hỗ trợ) hoặc ghi rõ giới hạn và checklist kiểm tra thủ công (responsive, console, network).
