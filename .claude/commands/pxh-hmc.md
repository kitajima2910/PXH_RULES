# /pxh-hmc - Universal Orchestrator

Khi người dùng gọi `/pxh-hmc`:
1. Chạy `pxh hmc` (hoặc kiểm tra thực tế project/capabilities/docs) để hiển thị Engineering Dashboard.
2. Xác định Task Contract: TARGET, EXPECTED RESULT, SCOPE, ACCEPTANCE CRITERIA, VERIFICATION STRATEGY.
3. Chọn Adaptive Workflow (`Quick` | `Standard` | `Full` | `Specialized`) và chỉ nạp rules/skills cần thiết.
4. Trước khi commit, push hoặc CI/CD: thực thi Doc Sync Checkpoint (`workflows/doc-sync.md` - đối chiếu `README.md`, `LICENSE`, `*.md` với source code thực tế; không sửa source code khi sync doc; dừng nếu validate lỗi).
5. Kiểm tra Quality Gates & Human Approval trước khi commit, push, merge, release, deploy hoặc thao tác phá hủy.
