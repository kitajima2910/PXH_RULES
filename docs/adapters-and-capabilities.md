# Agent Adapters, Tool Capabilities & Skill Discovery

## 1. Danh sách Agent Adapters (CLI & Desktop)

| Agent | Rules | Slash Command / Workflow (`/pxh-hmc`) | Skill (`SKILL.md`) | MCP |
| :--- | :--- | :--- | :--- | :---: |
| `claude-code` | `CLAUDE.md` | `.claude/commands/pxh-hmc.md` | `.claude/skills/pxh-hmc/SKILL.md` | Có |
| `codex` | `AGENTS.md` | *(Không dùng custom slash command)* | `.agents/skills/pxh-hmc/SKILL.md` | Có |
| `gemini-cli` | `GEMINI.md` | `.gemini/commands/pxh-hmc.toml` | *(Chưa hỗ trợ)* | Có |
| `opencode` | `AGENTS.md` | `.opencode/commands/pxh-hmc.md` | `.opencode/skills/pxh-hmc/SKILL.md` | Có |
| `cursor` | `.cursor/rules/pxh-hmc.mdc` | *(Dùng Rules + Agent Skills)* | `.cursor/skills/pxh-hmc/SKILL.md` | Có |
| `antigravity` | `GEMINI.md`, `AGENTS.md`, `.agents/rules/pxh-hmc.md` | Qua Skill `/pxh-hmc` | `.agents/skills/pxh-hmc/SKILL.md` | Có |
| `windsurf` | `.windsurf/rules/pxh-hmc.md` | `.windsurf/workflows/pxh-hmc.md` | *(Chưa hỗ trợ)* | Có |

Các file dùng chung (như `CLAUDE.md`, `AGENTS.md`, `GEMINI.md`) được đồng bộ bằng block `<!-- PXH-HMC:START --> ... <!-- PXH-HMC:END -->` nên `pxh sync` không ghi đè nội dung riêng của người dùng.

Khi `projectType` là `game`, các Agent hỗ trợ `skills: true` (`claude-code`, `codex`, `opencode`, `cursor`, `antigravity`) tự động kế thừa 4 specialist skills dùng chung từ `core/skills/`:
- `threejs-game-artist`
- `blender-pipeline`
- `threejs-visual-qa`
- `h5-performance`

## 2. Thứ tự tìm kiếm Skill (Skill Discovery)

1. `Project-local`: `.pxh/skills/`
2. `Global`: `~/.pxh/skills/`
3. `Agent-supported`: `.agents/skills/`, `.claude/skills/`, `.cursor/skills/`, `.codex/skills/`, `.opencode/skills/`, `.gemini/skills/`
4. `External / Curated`: `registry/skills.json` hoặc metadata GitHub (chỉ inspect `source`, `license`, `compatibility`, `dependencies` — không tự tải hay thực thi).
