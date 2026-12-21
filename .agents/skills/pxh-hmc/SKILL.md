---
name: pxh-hmc
description: >-
  Universal AI Engineering Orchestrator & Dashboard (Understand → Specify → Plan → Test Strategy → Implement → Verify → Review → Report).
---

# /pxh-hmc - Universal Orchestrator

Khi người dùng gọi `/pxh-hmc`:
1. Chạy `pxh hmc` (hoặc kiểm tra thực tế project/capabilities/docs) để hiển thị Engineering Dashboard.
2. Xác định Task Contract: TARGET, EXPECTED RESULT, SCOPE, ACCEPTANCE CRITERIA, VERIFICATION STRATEGY. QUY TRÌNH BẮT BUỘC cho intent Build/Debug (kể cả model nhỏ, làm đúng thứ tự, không bỏ bước): (a) chạy `pxh engine plan "<mô tả>"`; (b) lặp: chạy `pxh engine resume`, làm đúng MỘT task theo chỉ dẫn in ra, gắn check bằng `pxh engine add-check`, rồi `pxh engine verify <task>`; (c) khi in `Escalate` thì DỪNG, đổi sang model đủ tier rồi chạy `pxh engine ack <task>` (verify bị chặn nếu chưa ack); khi in `ASK HUMAN` thì hỏi người dùng, không tự thử tiếp; (d) khi hết task chạy `pxh engine status` và báo đúng verdict. Intent Ask/Analyze/Plan/Review: không sửa code, dùng `pxh engine context` để nạp context. Chỉ báo `Verified` khi có evidence thực thi; không tuyên bố independent review nếu chưa có reviewer chạy thật.
3. Chọn Adaptive Workflow (`Quick` | `Standard` | `Full` | `Specialized`) và chỉ nạp rules/skills cần thiết. Khi task liên quan cấu trúc source, chất lượng code hoặc design pattern: tự khảo sát project thật và đề xuất giải pháp theo `workflows/architecture.md` (không áp MVC cố định; chờ duyệt trước khi sửa). Khi task liên quan front-end design: dùng skill `ui-ux-pro-max` (https://github.com/nextlevelbuilder/ui-ux-pro-max-skill) theo `workflows/ui-ux.md`; nếu chưa cài thì đề xuất cài và chờ duyệt.
4. Trước khi commit, push hoặc CI/CD: thực thi Doc Sync Checkpoint (`workflows/doc-sync.md` - đối chiếu `README.md`, `LICENSE`, `*.md` với source code thực tế; không sửa source code khi sync doc; dừng nếu validate lỗi).
5. Kiểm tra Quality Gates & Human Approval trước khi commit, push, merge, release, deploy hoặc thao tác phá hủy.

## Project Context
- Project Type: `tools`
