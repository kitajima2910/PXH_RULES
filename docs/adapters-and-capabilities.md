# Agent Adapters, Tool Capabilities & Skill Discovery

## 1. Danh sách Agent Adapters (CLI & Desktop)

| Agent | Rules | Slash Command / Workflow (`/pxh-hmc`) | Skill (`SKILL.md`) | MCP |
| :--- | :--- | :--- | :--- | :---: |
| `claude-code` | `CLAUDE.md` | `.claude/commands/pxh-hmc.md` | `.claude/skills/pxh-hmc/SKILL.md` | Có |
| `codex` | `AGENTS.md` | Gọi skill bằng `$pxh-hmc` hoặc `/skills` | `.agents/skills/pxh-hmc/SKILL.md` | Có |
| `gemini-cli` | `GEMINI.md` | `.gemini/commands/pxh-hmc.toml` | Đọc được `.agents/skills/` nếu có, pxh không tạo riêng | Có |
| `opencode` | `AGENTS.md` | `.opencode/commands/pxh-hmc.md` | `.opencode/skills/pxh-hmc/SKILL.md` | Có |
| `cursor` | `.cursor/rules/pxh-hmc.mdc` | *(Dùng Rules + Agent Skills)* | `.cursor/skills/pxh-hmc/SKILL.md` | Có |
| `antigravity` | `GEMINI.md`, `AGENTS.md`, `.agents/rules/pxh-hmc.md` | Qua Skill `/pxh-hmc` | `.agents/skills/pxh-hmc/SKILL.md` | Có |
| `windsurf` | `.windsurf/rules/pxh-hmc.md` | `.windsurf/workflows/pxh-hmc.md` | *(Chưa hỗ trợ)* | Có |

Mọi file trên đều mở đầu bằng cùng một chỉ dẫn: khi được giao sửa lỗi hoặc làm tính năng, chạy `pxh engine plan "<mô tả>"` trước, một mình một lệnh; bị chặn thì chạy lại dạng đơn giản đó. Đây là chỉ dẫn cho AI, không phải cơ chế ép buộc: model vẫn có thể bỏ qua.

Các file dùng chung (như `CLAUDE.md`, `AGENTS.md`, `GEMINI.md`) được đồng bộ bằng block `<!-- PXH-HMC:START --> ... <!-- PXH-HMC:END -->` nên `pxh sync` không ghi đè nội dung riêng của người dùng.

Khi `projectType` là `game`, các Agent hỗ trợ `skills: true` (`claude-code`, `codex`, `opencode`, `cursor`, `antigravity`) tự động kế thừa 5 specialist skills dùng chung từ `core/skills/`:
- `threejs-game-artist`
- `blender-pipeline`
- `threejs-visual-qa`
- `h5-performance`
- `free-3d-assets` (nguồn model 3D miễn phí được phép kinh doanh, cổng giấy phép, cách giảm lưới)

## Capability Evidence
`pxh tools` / `pxh hmc` không tin riêng registry: mỗi capability kèm mức bằng chứng của provider đang active.
- `executed`: CLI có trên PATH và `--version` chạy thành công (timeout 5s).
- Riêng Blender trên Windows: không có trên PATH thì tìm ở thư mục cài mặc định (`Program Files`, `%LOCALAPPDATA%\Programs`, Steam), chọn bản mới nhất và in đường dẫn đầy đủ để gọi.
- `resolved`: có trên PATH nhưng `--version` thất bại.
- `installed`: package có trong `node_modules`.
- `declared`: chỉ được khai báo (`package.json`, hoặc tên MCP xuất hiện trong file cấu hình MCP) — **chưa chứng minh dùng được**. Vẫn `AVAILABLE` để tương thích ngược nhưng `pxh hmc` liệt kê ở `Unverified Cap` và `pxh engine plan` ghi chú không tính là verified.
Khi nhiều provider cùng khả dụng, provider có bằng chứng mạnh hơn được chọn.

## 2. Thứ tự tìm kiếm Skill (Skill Discovery)

1. `Project-local`: `.pxh/skills/`
2. `Global`: `~/.pxh/skills/`
3. `Agent-supported`: `.agents/skills/`, `.claude/skills/`, `.cursor/skills/`, `.codex/skills/`, `.opencode/skills/`, `.gemini/skills/`
4. `External / Curated`: `registry/skills.json` hoặc metadata GitHub (chỉ inspect `source`, `license`, `compatibility`, `dependencies` — không tự tải hay thực thi).
