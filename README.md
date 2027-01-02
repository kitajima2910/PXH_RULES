# PXH-HMC - Universal AI Engineering System

Hệ thống kỹ thuật AI dùng chung cho **Website, Game, Tools, App, Android** và nhiều **AI Coding Agents**, viết bằng **Rust** (standalone binary `pxh`, không cần cài Rust, Cargo hay Node.js), kết hợp kiến trúc PXH-HMC và Universal Engineering Workflow từ [PXH_HMC.md](PXH_HMC.md).

## Kiến trúc cốt lõi

| Thành phần | Vai trò |
| :--- | :--- |
| [PXH_HMC.md](PXH_HMC.md) | Quy tắc trung tâm (Single Source of Truth) cho toàn bộ dự án. |
| `core/` & `schemas/` | Security Policy Lock (Global bất biến), modular rules, shared 3D Game Art skills (`threejs-game-artist`, `blender-pipeline`, `threejs-visual-qa`, `h5-performance`, `free-3d-assets`, `game-trees`, `game-audio`, `offline-pwa`, `microsoft-store`, `puzzle-levels`, `game-video`, `game-shell`, `asset-packing`, `multiplayer-rooms`, `game-bots`, `character-animation`, `character-outfits`, `rhythm-game`, `scene-clarity`, `game-landing-page`, `web-game-gameplay`, `stylized-vfx`), skill server (`cloudflare-neon-api`, `spring-supabase-api`), skill chọn công cụ thiết kế web (`web-design`), skill dọn máy (`temp-cleanup`), doc templates (`SPEC`, `ROADMAP`, `TASKS`, `DECISIONS`) và JSON Schemas. |
| `src/config/` | Configuration Resolver (`~/.pxh/` + `.pxh/`), versioning, migration an toàn. |
| `src/services/` | Tool Capability Registry (probe thực tế + fallback), Skill Discovery, Agent Adapters, Project Detector, Engineering Docs / Review / Test Runner. |
| `src/commands/` | CLI handlers: `install`, `init`, `update`, `sync`, `doctor`, `skills`, `tools`, `validate`, `hmc`, `spec`, `roadmap`, `tasks`, `review`, `test`. |
| `.github/workflows/` | CI (`ci.yml`) & GitHub Releases (`release.yml`) hiện cấu hình cho Windows (`x86_64-pc-windows-msvc`) kèm `SHA256SUMS.txt`. |

## Engineering Workflow & Quality Gates

- **Quy trình 8 bước**: `Understand → Specify → Plan → Test Strategy → Implement → Verify → Review → Report`.
- **Adaptive Workflow 6 cấp độ**: `Quick`, `Fix` (một lỗi đơn lẻ, hai lệnh), `Plan` (chỉ ghi `Plan.md`, không sửa code), `Standard`, `Full`, `Specialized` (UI/UX, Game 3D, Android, Backend, Database, Security).
- **Ranh giới Intent**: Không tự ý sửa source code khi intent là `Ask`, `Analyze`, `Plan` hoặc `Review`.
- **Verification & Human Approval**: Phân loại kết quả `Verified` / `Partially Verified` / `Not Verified`; khi gọi `/pxh-hmc`, chạy Doc Sync Checkpoint ([workflows/doc-sync.md](workflows/doc-sync.md)) trước commit/push/CI/CD; yêu cầu xác nhận của người dùng trước khi commit, push, merge, release hoặc deploy.

## Hỗ trợ AI Coding Agents (CLI & Desktop)

- **Claude Code**: `CLAUDE.md`, `.claude/commands/pxh-hmc.md`, `.claude/skills/pxh-hmc/SKILL.md`
- **OpenAI Codex**: `AGENTS.md`, `.agents/skills/pxh-hmc/SKILL.md`
- **Gemini CLI**: `GEMINI.md`, `.gemini/commands/pxh-hmc.toml`
- **OpenCode**: `AGENTS.md`, `.opencode/commands/pxh-hmc.md`, `.opencode/skills/pxh-hmc/SKILL.md`
- **Cursor**: `.cursor/rules/pxh-hmc.mdc`, `.cursor/skills/pxh-hmc/SKILL.md`
- **Google Antigravity**: `GEMINI.md`, `AGENTS.md`, `.agents/rules/pxh-hmc.md`, `.agents/skills/pxh-hmc/SKILL.md` (slash command `/pxh-hmc`)
- **Windsurf**: `.windsurf/rules/pxh-hmc.md`, `.windsurf/workflows/pxh-hmc.md`

## Cài đặt nhanh từ GitHub Releases (Không cần Rust/Cargo)

Tải bản phát hành mới nhất (`v1.1.68`) từ [GitHub Releases](https://github.com/kitajima2910/PXH_RULES/releases):

- **Windows (`x86_64-pc-windows-msvc`, PowerShell)**:
  ```powershell
  # Giải nén pxh-v1.1.68-x86_64-pc-windows-msvc.zip vào C:\Tools\pxh\
  # Thêm C:\Tools\pxh vào User PATH (chỉ của bạn, không chép PATH của hệ thống):
  $dir = "C:\Tools\pxh"
  $old = [Environment]::GetEnvironmentVariable("Path", "User")
  if (("$old" -split ";") -notcontains $dir) { [Environment]::SetEnvironmentVariable("Path", "$old;$dir".Trim(";"), "User") }
  # Mở cửa sổ PowerShell mới rồi chạy:
  pxh --version
  ```
- **Linux / macOS**:
  - Hiện tại workflow `v1.1.68` đang cấu hình phát hành cho Windows; trên Linux/macOS có thể build trực tiếp từ source bằng Cargo (`cargo build --release`) hoặc dùng bản binary `v1.0.0` trước đó.

### Nâng cấp từ phiên bản cũ

1. Tải binary `pxh` mới từ [GitHub Releases](https://github.com/kitajima2910/PXH_RULES/releases) và ghi đè vào thư mục trong `PATH` (lệnh `pxh update` chỉ cập nhật dữ liệu từ binary đang chạy, chưa tự tải binary mới).
2. Chạy `pxh update` để cập nhật `~/.pxh/` (giữ nguyên `config.json` và `overrides/`).
3. Chạy `pxh sync` trong các project đã `init` để đồng bộ các agent adapters.

## Sử dụng CLI & `/pxh-hmc`

```powershell
# 1. Cài đặt Global PXH vào ~/.pxh/ (%USERPROFILE%\.pxh\)
pxh install

# 2. Khởi tạo trong project của bạn (không sao chép toàn bộ Global vào .pxh/)
pxh init --agents antigravity,claude-code,cursor

# 3. Kiểm tra cài đặt, bảo mật, engineering status và khả năng thực tế của máy
pxh doctor
pxh hmc

# 4. Quản lý tài liệu kỹ thuật, review và kiểm thử
pxh spec
pxh roadmap
pxh tasks
pxh review
pxh test

# Dọn máy: đếm đồ tạm AI để lại, xem bảng rồi mới xóa bằng mã in ở cuối
pxh clean

# 5. Intelligence Engine: context tối thiểu, task có dependency, verify có evidence, resume
pxh engine plan "mô tả task"      # classify + compile context + phân rã task + checkpoint
pxh engine resume                 # task sẵn sàng tiếp theo (kể cả sau khi mất phiên)
pxh engine add-check <task> exists <path>   # gắn check deterministic
pxh engine verify <task>          # chạy check, ghi evidence, retry/escalate theo policy
pxh engine shot do                # game web 3D: tự mở game, đếm tam giác tính cả bóng đổ
pxh engine shot trang             # trang web: tự mở ở ba cỡ màn hình, tìm chữ vỡ dấu, tràn ngang, chữ khó đọc
pxh engine shot vong-choi         # game web: tự chơi thử mở đầu, thắng, thua, chơi lại
pxh engine shot nghe-thu          # game: tạo trang để bạn nghe và duyệt từng tiếng
pxh engine report --all           # số liệu đo được để so sánh model
pxh bench run                     # benchmark oracle đo chính engine (không cần model)
pxh bench prepare <dir> && pxh bench grade <dir>   # tạo bài / chấm bài cho model bất kỳ
```

Sau khi `pxh init`, mở AI Agent trong project và gọi `/pxh-hmc <prompt>` (hoặc nhập prompt bình thường với Agent dùng rules/skills).

## Tài liệu chi tiết

- [Cài đặt, PATH, GitHub Releases & Cấu hình](docs/installation-and-config.md)
- [Orchestrator `/pxh-hmc`, Lazy Loading & Workflows](docs/orchestrator-and-workflows.md)
- [Agent Adapters, Tool Capabilities & Skill Discovery](docs/adapters-and-capabilities.md)
- [Ví dụ thực tế (Website, Android, Game 3D, Skill Audit)](docs/examples.md)

## Giấy phép

Dự án được phát hành theo [giấy phép MIT](LICENSE).

Bản quyền thuộc về Phạm Xuân Hoài (Kitajima2910 aka PXH2910).
