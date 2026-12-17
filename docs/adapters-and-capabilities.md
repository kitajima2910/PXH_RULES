# Agent Adapters, Tool Capabilities & Skill Discovery

## 1. Danh sách Agent Adapters

| Agent | File cấu hình | Rules | Skills | Slash Commands | MCP |
| :--- | :--- | :---: | :---: | :---: | :---: |
| `claude-code` | `CLAUDE.md`, `.claude/commands/pxh-hmc.md` | Có | Có | Có | Có |
| `codex` | `AGENTS.md` | Có | Có | Không | Có |
| `gemini-cli` | `GEMINI.md`, `.gemini/commands/pxh-hmc.toml` | Có | Không | Có | Có |
| `opencode` | `AGENTS.md`, `.opencode/commands/pxh-hmc.md` | Có | Có | Có | Có |
| `cursor` | `.cursor/rules/pxh-hmc.mdc` | Có | Có | Không | Có |
| `antigravity` | `GEMINI.md`, `AGENTS.md`, `.agents/rules/pxh-hmc.md` | Có | Có | Có | Có |
| `windsurf` | `.windsurf/rules/pxh-hmc.md`, `.windsurf/workflows/pxh-hmc.md` | Có | Không | Có | Có |

Các file dùng chung (như `CLAUDE.md`, `AGENTS.md`, `GEMINI.md`) được đồng bộ bằng block `<!-- PXH-HMC:START --> ... <!-- PXH-HMC:END -->` nên `pxh sync` không ghi đè nội dung riêng của người dùng.

## 2. Thứ tự tìm kiếm Skill (Skill Discovery)

1. `Project-local`: `.pxh/skills/`
2. `Global`: `~/.pxh/skills/`
3. `Agent-supported`: `.agents/skills/`, `.claude/skills/`, `.cursor/skills/`, `.codex/skills/`, `.opencode/skills/`, `.gemini/skills/`
4. `External / Curated`: `registry/skills.json` hoặc metadata GitHub (chỉ inspect `source`, `license`, `compatibility`, `dependencies` — không tự tải hay thực thi).
