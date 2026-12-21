---
name: pxh-hmc
description: >-
  Universal AI Engineering Orchestrator & Dashboard (Understand → Specify → Plan → Test Strategy → Implement → Verify → Review → Report).
---

# /pxh-hmc - Universal Orchestrator

Khi người dùng gọi `/pxh-hmc`:
1. Chạy `pxh hmc` (hoặc kiểm tra thực tế project/capabilities/docs) để hiển thị Engineering Dashboard.
2. Xác định Task Contract: TARGET, EXPECTED RESULT, SCOPE, ACCEPTANCE CRITERIA, VERIFICATION STRATEGY. Với task nhiều bước: dùng `pxh engine plan|context|resume|verify` (nếu có) để nạp context tối thiểu, theo dõi task có dependency và ghi evidence; chỉ báo `Verified` khi có evidence thực thi, không tuyên bố independent review nếu chưa có reviewer chạy thật.
3. Chọn Adaptive Workflow (`Quick` | `Standard` | `Full` | `Specialized`) và chỉ nạp rules/skills cần thiết. Khi task liên quan cấu trúc source, chất lượng code hoặc design pattern: tự khảo sát project thật và đề xuất giải pháp theo `workflows/architecture.md` (không áp MVC cố định; chờ duyệt trước khi sửa). Khi task liên quan front-end design: dùng skill `ui-ux-pro-max` (https://github.com/nextlevelbuilder/ui-ux-pro-max-skill) theo `workflows/ui-ux.md`; nếu chưa cài thì đề xuất cài và chờ duyệt.
4. Trước khi commit, push hoặc CI/CD: thực thi Doc Sync Checkpoint (`workflows/doc-sync.md` - đối chiếu `README.md`, `LICENSE`, `*.md` với source code thực tế; không sửa source code khi sync doc; dừng nếu validate lỗi).
5. Kiểm tra Quality Gates & Human Approval trước khi commit, push, merge, release, deploy hoặc thao tác phá hủy.

## Project Context
- Project Type: `tools`
