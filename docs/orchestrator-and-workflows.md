# Orchestrator (`/pxh-hmc`) & Universal Engineering Workflows

## 1. Engineering Workflow 8 bước
`Understand → Specify → Plan → Test Strategy → Implement → Verify → Review → Report`

- **Read-Only Intents (`Ask`, `Analyze`, `Plan`, `Review`)**: Không tự ý sửa source code.
- **Write-Allowed Intents (`Build`, `Debug`)**: Chỉ sửa trong `SCOPE` đã xác định.
- **Quality Gates & Human Approval**: Yêu cầu sự chấp thuận của người dùng trước khi merge, release, production deploy hoặc destructive operations.

## 2. Adaptive Workflow 4 cấp độ
- `Quick`: Câu hỏi, thay đổi nhỏ 1–2 dòng.
- `Standard`: Feature hoặc bug thông thường.
- `Full`: Kiến trúc mới, nhiều module, release.
- `Specialized`: UI/UX, Game 3D, Android, Backend, Database, Security.

## 3. Project Engineering Docs & CLI
- `pxh spec [--init]` / `pxh roadmap [--init]` / `pxh tasks [--init]`: Kiểm tra hoặc khởi tạo `SPEC.md`, `ROADMAP.md`, `TASKS.md` (không tự tạo thừa cho project nhỏ, không bao giờ ghi đè file đã có).
- `pxh review`: Hiển thị checklist Independent Review và trạng thái git thực tế.
- `pxh test [--run]`: Kiểm tra test runner thực tế (`cargo test`, `npm test`, `pytest`) và phân loại `Verified` / `Partially Verified` / `Not Verified`.
- `pxh hmc [prompt]`: Hiển thị Engineering Dashboard thực tế (Project Type, Workflow, Project Docs, Test Runner, Capabilities).

## 4. Chi tiết Workflows
- [workflows/doc-sync.md](../workflows/doc-sync.md) (Doc Sync Checkpoint khi gọi `/pxh-hmc` trước commit/push/CI/CD)
- [workflows/architecture.md](../workflows/architecture.md) (tự khảo sát project và đề xuất giải pháp về cấu trúc source, chất lượng code, design pattern)
- [workflows/engineering.md](../workflows/engineering.md)
- [workflows/game-3d.md](../workflows/game-3d.md) (`Analyze → Implement → Render → Inspect → Critique → Improve`)
- [workflows/review.md](../workflows/review.md)
- [workflows/ui-ux.md](../workflows/ui-ux.md) (dùng skill `ui-ux-pro-max` cho front-end design; chưa cài thì đề xuất và chờ duyệt)
- [workflows/testing-debug.md](../workflows/testing-debug.md)
- [workflows/adaptive.json](../workflows/adaptive.json)
