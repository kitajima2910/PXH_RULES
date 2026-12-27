---
name: pxh-hmc
description: >-
  Sửa lỗi, làm tính năng, lập kế hoạch, review code hoặc dọn máy theo quy trình có kiểm chứng: tự chọn mức phù hợp (từ sửa nhanh đến đầy đủ), viết test, chạy kiểm tra thật rồi mới báo kết quả. Dùng: /pxh-hmc kèm mô tả việc cần làm.
---

# /pxh-hmc - Universal Orchestrator

Khi người dùng gọi `/pxh-hmc`:
1. Khi được giao sửa lỗi, làm tính năng, dọn hay xóa file (kể cả dọn máy, dọn Temp) hoặc việc nào khác có thay đổi file, lệnh ĐẦU TIÊN là `pxh engine plan "<mô tả>"`, trước khi đọc, sửa hay xóa gì. Chạy nó một mình: không ghép `&&`, `|`, `;` hay bọc trong `( )`, không dò `which pxh` trước; mô tả là nguyên câu của người dùng trên một dòng (giữ dấu tiếng Việt và mọi tên file như `Plan.md`, không tóm tắt hay viết lại), chỉ bỏ dấu backtick và `$`. Nếu lệnh bị chặn hoặc lỗi cú pháp thì chạy lại đúng dạng đơn giản này, không bỏ qua engine; chỉ khi máy báo không tìm thấy `pxh` mới làm không có engine, và phải nói rõ với người dùng. Sau đó làm theo từng bước engine in ra.
2. Khi `plan` in mức `fix` (một lỗi đơn lẻ): chỉ có hai lệnh `pxh`. Đọc file được chỉ ra, viết test và sửa code, rồi chạy đúng lệnh `pxh engine verify ...` đã in; không gọi thêm `resume`, `add-check` hay `status`. Mức khác, làm đúng thứ tự, không bỏ bước: (a) `pxh engine plan`; (b) lặp: chạy `pxh engine resume`, làm đúng MỘT task theo chỉ dẫn in ra, gắn check bằng `pxh engine add-check`, rồi `pxh engine verify <task>`; khi in `CHƯA THỬ BIẾN THỂ` thì thêm test cho các trường hợp ngoài ví dụ được giao rồi verify lại; (c) ở mọi mức, khi in `Escalate` thì DỪNG, đổi sang model đủ tier rồi chạy `pxh engine ack <task>` (verify bị chặn nếu chưa ack); khi in `ASK HUMAN` thì hỏi người dùng, không tự thử tiếp; (d) khi hết task chạy `pxh engine status` và báo đúng verdict. Intent Ask/Analyze/Plan/Review: không sửa code, dùng `pxh engine context` để nạp context. Khi người dùng yêu cầu ghi kế hoạch ra `Plan.md`: cũng bắt đầu bằng `pxh engine plan "<mô tả>"`, chỉ ghi đúng file đó theo khung in ra, chạy `pxh engine verify t1-write-plan` rồi dừng chờ duyệt. Khi in `Môi trường còn thiếu`: hỏi người dùng trước khi cài, cài xong chạy lệnh xác nhận đã in. Chỉ báo `Verified` khi có evidence thực thi; không tuyên bố independent review nếu chưa có reviewer chạy thật.
3. Task Contract: TARGET, EXPECTED RESULT, SCOPE, ACCEPTANCE CRITERIA, VERIFICATION STRATEGY. `pxh hmc` hiển thị Engineering Dashboard khi cần xem project/capabilities. Chọn Adaptive Workflow (`Quick` | `Fix` | `Standard` | `Full` | `Specialized`) và chỉ nạp rules/skills cần thiết. Khi task liên quan cấu trúc source, chất lượng code hoặc design pattern: tự khảo sát project thật và đề xuất giải pháp theo `workflows/architecture.md` (không áp MVC cố định; chờ duyệt trước khi sửa). Khi task liên quan front-end design: dùng skill `ui-ux-pro-max` (https://github.com/nextlevelbuilder/ui-ux-pro-max-skill) theo `workflows/ui-ux.md`; nếu chưa cài thì đề xuất cài và chờ duyệt.
4. Trước khi commit, push hoặc CI/CD: thực thi Doc Sync Checkpoint (`workflows/doc-sync.md` - đối chiếu `README.md`, `LICENSE`, `*.md` với source code thực tế; không sửa source code khi sync doc; dừng nếu validate lỗi).
5. Kiểm tra Quality Gates & Human Approval trước khi commit, push, merge, release, deploy hoặc thao tác phá hủy.

## Project Context
- Project Type: `tools`
