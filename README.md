# PXH-HMC — Universal AI Engineering System

Hệ thống kỹ thuật AI dùng chung cho **Website, Game, Tools, App, Android** và nhiều **AI Coding Agents**, viết bằng **Rust** (standalone binary `pxh`, không cần cài Rust, Cargo hay Node.js), phát triển từ bộ quy tắc [PXH_HMC.md](PXH_HMC.md).

## Kiến trúc cốt lõi

| Thành phần | Vai trò |
| :--- | :--- |
| [PXH_HMC.md](PXH_HMC.md) | Quy tắc trung tâm (Single Source of Truth) cho toàn bộ dự án. |
| `core/` & `schemas/` | Security Policy Lock (Global bất biến), modular rules và JSON Schemas. |
| `src/config/` | Configuration Resolver (`~/.pxh/` + `.pxh/`), versioning, migration an toàn. |
| `src/services/` | Tool Capability Registry (probe thực tế + fallback), Skill Discovery, Agent Adapters, Project Detector. |
| `src/commands/` | CLI handlers: `install`, `init`, `update`, `sync`, `doctor`, `skills`, `tools`, `validate`, `hmc`, `spec`, `roadmap`, `tasks`, `review`, `test`. |
| `.github/workflows/` | CI (`ci.yml`) & Multi-platform GitHub Releases (`release.yml`) kèm `SHA256SUMS.txt`. |

## Hỗ trợ AI Coding Agents

- **Claude Code** (`CLAUDE.md`, `.claude/commands/pxh-hmc.md`)
- **OpenAI Codex CLI** (`AGENTS.md`)
- **Gemini CLI** (`GEMINI.md`, `.gemini/commands/pxh-hmc.toml`)
- **OpenCode** (`AGENTS.md`, `.opencode/commands/pxh-hmc.md`)
- **Cursor** (`.cursor/rules/pxh-hmc.mdc`)
- **Google Antigravity** (`GEMINI.md`, `AGENTS.md`, `.agents/rules/pxh-hmc.md`)
- **Windsurf** (`.windsurf/rules/pxh-hmc.md`, `.windsurf/workflows/pxh-hmc.md`)

## Cài đặt nhanh từ GitHub Releases (Không cần Rust/Cargo)

Tải file phù hợp từ [GitHub Releases](https://github.com/kitajima2910/PXH_RULES/releases):

- **Windows (PowerShell)**:
  ```powershell
  # Giải nén pxh-vX.Y.Z-x86_64-pc-windows-msvc.zip vào C:\Tools\pxh\
  # Thêm C:\Tools\pxh vào User PATH:
  [Environment]::SetEnvironmentVariable("Path", $env:Path + ";C:\Tools\pxh", "User")
  pxh --version
  ```
- **Linux (`x86_64` / `aarch64`)**:
  ```bash
  tar -xzf pxh-vX.Y.Z-x86_64-unknown-linux-musl.tar.gz
  sudo install -m 755 pxh /usr/local/bin/pxh
  pxh --version
  ```
- **macOS (Intel / Apple Silicon)**:
  ```bash
  tar -xzf pxh-vX.Y.Z-aarch64-apple-darwin.tar.gz
  sudo install -m 755 pxh /usr/local/bin/pxh
  pxh --version
  ```

## Sử dụng CLI

```powershell
# 1. Cài đặt Global PXH vào ~/.pxh/ (%USERPROFILE%\.pxh\)
pxh install

# 2. Khởi tạo trong project của bạn (không sao chép toàn bộ Global vào .pxh/)
pxh init --agents antigravity,claude-code,cursor

# 3. Kiểm tra cài đặt, bảo mật và khả năng thực tế của máy
pxh doctor
pxh hmc
```

## Tài liệu chi tiết

- [Cài đặt, PATH, GitHub Releases & Cấu hình](docs/installation-and-config.md)
- [Orchestrator `/pxh-hmc`, Lazy Loading & Workflows](docs/orchestrator-and-workflows.md)
- [Agent Adapters, Tool Capabilities & Skill Discovery](docs/adapters-and-capabilities.md)
- [Ví dụ thực tế (Website, Android, Game 3D, Skill Audit)](docs/examples.md)

## Giấy phép

Dự án được phát hành theo [giấy phép MIT](LICENSE).

Bản quyền thuộc về Phạm Xuân Hoài (Kitajima2910 aka PXH2910).
