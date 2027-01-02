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

Mọi file trên đều mở đầu bằng cùng một chỉ dẫn: khi được giao sửa lỗi, làm tính năng, dọn hay xóa file, chạy `pxh engine plan "<mô tả>"` trước, một mình một lệnh; bị chặn thì chạy lại dạng đơn giản đó. Đây là chỉ dẫn cho AI, không phải cơ chế ép buộc: model vẫn có thể bỏ qua.

Các file dùng chung (như `CLAUDE.md`, `AGENTS.md`, `GEMINI.md`) được đồng bộ bằng block `<!-- PXH-HMC:START --> ... <!-- PXH-HMC:END -->` nên `pxh sync` không ghi đè nội dung riêng của người dùng.

Khi `projectType` là `game`, các Agent hỗ trợ `skills: true` (`claude-code`, `codex`, `opencode`, `cursor`, `antigravity`) tự động kế thừa các specialist skill dùng chung từ `core/skills/`:
- `threejs-game-artist`
- `blender-pipeline`
- `threejs-visual-qa`
- `h5-performance`
- `free-3d-assets` (nguồn model 3D miễn phí được phép kinh doanh, gồm hiện vật bảo tàng CC0 và cách ghép cảnh châu Á, tu tiên; cổng giấy phép, cách giảm lưới)
- `game-trees` (cây, bụi tả thực mà nhẹ: sinh GLB có vỏ và lá thật, rải thành rừng)
- `game-audio` (âm thanh mp3: tìm bản thu CC0 và loại bản kém, ghép lớp, chuẩn hóa, tiếng vang, tiếng xe lướt qua, phát trong trình duyệt)
- `offline-pwa` (cài được như ứng dụng, chạy khi mất mạng, bài kiểm tra ngắt mạng thật)
- `microsoft-store` (đóng gói, kiểm tra và nộp web app lên Microsoft Store)
- `puzzle-levels` (màn giải đố chắc chắn giải được: bộ giải, gợi ý, máy tìm màn)
- `game-video` (trailer MP4 dựng từ chính game, bản ngang và dọc)
- `game-shell` (lưu tiến độ, cài đặt, giảm chuyển động, nối lại card đồ họa, bài thử trên nhiều trình duyệt)
- `multiplayer-rooms` (chơi chung qua link bằng WebRTC, bài thử trên đường truyền xấu)
- `game-bots` (đối thủ máy không gian lận, máy tự đấu để cân bằng luật)
- `character-animation` (đo lún đất, trượt chân, khớp gập ngược; chuyển hoạt ảnh sang xương khác)
- `character-outfits` (nhân vật thay đồ: món dùng chung xương, da không lòi qua áo, váy mô phỏng vải, phối đồ, mã bộ đồ)
- `rhythm-game` (game nhịp nhạc: dò phách từ mp3, đồng hồ âm thanh, chấm điểm, bù trễ, nhảy đúng phách)
- `scene-clarity` (thấy vật bị che, ô sáng theo luật chơi, ảnh thu nhỏ từ model)
- `asset-packing` (lúc build tự nén, trộn dữ liệu và đổi tên `.glb`, `.mp3`; tab Network không thấy tên, đuôi hay nội dung; không phải bảo mật)
- `game-landing-page` (trang giới thiệu, SEO, video chỉ tải khi bấm, script kiểm tra trước khi đăng)
- `web-design` (chọn Hallmark hoặc UI UX Pro Max theo việc, engine tự mở trang tìm lỗi nhìn thấy được, phần dự phòng khi chưa cài)
- `web-game-gameplay` (bước cố định, luật tách khỏi hình, bot tự chơi để kiểm thử, camera, cảm ứng, tự chỉnh đồ họa, cổng từng mốc)
- `stylized-vfx` (hiệu ứng nhiều lớp cho Three.js, kèm mẫu chạy được)

Hai skill cho phần server không được chép vào project:
- `cloudflare-neon-api` (web full-stack trên Cloudflare và Neon Postgres)
- `spring-supabase-api` (REST API Spring Boot với Supabase)

### Tự chọn skill
`pxh engine plan` tự chọn trong hai mươi skill `web-design`, `temp-cleanup`, `microsoft-store`, `offline-pwa`, `game-landing-page`, `game-video`, `puzzle-levels`, `asset-packing`, `multiplayer-rooms`, `character-animation`, `character-outfits`, `rhythm-game`, `game-audio`, `game-bots`, `scene-clarity`, `game-shell`, `web-game-gameplay`, `stylized-vfx`, `cloudflare-neon-api`, `spring-supabase-api`, nhiều nhất hai skill mỗi lần. Một skill được chọn khi project dùng đúng công nghệ (đọc từ `package.json`, `pom.xml`, `build.gradle`, `wrangler.*`, sâu tối đa 2 cấp thư mục) **và** đề nói về việc skill đó giúp được, hoặc khi đề nêu thẳng tên công nghệ ("Spring Boot", "Cloudflare Pages"). Engine in lệnh `pxh skills show <id>` để AI đọc; lệnh này chạy được với mọi agent, kể cả agent không hỗ trợ thư mục skill và project chưa sync. Tới bước viết code mà skill chưa được mở bằng lệnh này, engine nhắc lại ngay đầu bước (chỉ nhắc, không chặn); việc đã mở được ghi ở `.pxh/runs/<run>.skills`. Mức `fix` (một lỗi đơn lẻ) không in gợi ý này để giữ quy trình ngắn.

`pxh skills show <id>` ưu tiên bản riêng của project ở `.pxh/skills/<id>/SKILL.md`, rồi tới bản có sẵn trong `pxh`.

Riêng `web-design` không dựa vào `package.json`: engine đọc đề, chọn **một** công cụ thiết kế và in luôn công cụ đó đã cài ở đâu hay chưa cài. Mới cài một trong hai thì dùng công cụ đã cài. Skill này chỉ được gợi ý cho trang web mới và làm lại cả trang; dashboard và màn hình ứng dụng dùng vài tiêu chí ngắn in sẵn trong bước viết code.

| Việc | Công cụ dẫn dắt |
| :--- | :--- |
| Trang web mới, làm lại trang web | [Hallmark](https://github.com/Nutlope/hallmark) |
| Dashboard, trang quản trị, ứng dụng, sửa giao diện đang có | [UI UX Pro Max](https://github.com/nextlevelbuilder/ui-ux-pro-max-skill) |
| Sửa nhỏ (đổi màu nút), giao diện trong game | Không cần |

Gọi đích danh một công cụ trong đề thì engine theo người dùng. Hai công cụ là mã của bên thứ ba (đều MIT): `pxh` không kèm theo, không tự tải, chỉ đề xuất và chờ duyệt.

Việc thiết kế giao diện web được gắn thêm hai check (không gắn ở mức `quick`, `fix` và intent chỉ đọc):
- `skills_read`, ở bước lập kế hoạch: phải mở `web-design` và công cụ **đã cài** bằng `pxh skills show <tên>`. Chưa cài công cụ nào thì không đòi.
- `web_page`, ở bước viết code: engine tự mở trang ở 375, 768, 1280px và từ chối khi chữ có dấu bị chắp bằng font khác, trang tràn ngang hoặc nội dung bị cắt ở mép, biểu đồ bị cắt, chữ có độ tương phản dưới 4.5:1 (chữ lớn 3:1), trang trống hoặc lỗi JavaScript. Ảnh lưu ở `.pxh/runs/<run>-so-hinh/trang-<cỡ>.png`.

`web_page` chỉ gắn khi làm trang mới hoặc làm lại cả trang, project là trang tĩnh, Vite hoặc còn trống, và máy có Node 22 cùng Edge hoặc Chrome. Trường hợp khác (Next.js, Laravel, sửa giao diện đang có) thì chỉ gợi ý chạy `pxh engine shot trang --url`. Check không bấm nút, không xét chữ nằm trên ảnh hay nền chuyển màu và không chấm được đẹp xấu.

### Game mới: hai chặng
Đề bảo làm cả game trong project chưa có mã nguồn thì `pxh engine plan` chia hai chặng và ghi chặng vào `GAME_BRIEF.md`, nên phiên sau hay model khác vẫn biết đang ở đâu.

| Chặng | Làm gì | Check |
| :--- | :--- | :--- |
| Khối xám | Tóm tắt game một trang, hỏi tối đa 4 câu, làm khối xám chơi được trọn vòng rồi **dừng** cho người dùng chơi thử | `game_brief`, `game_loop`, `game_rules` |
| Hoàn thiện | Bắt đầu khi người dùng trả lời `làm tiếp phần hình và tiếng` | thêm các check hình và tiếng ở mục dưới |

- `game_brief`: đủ 9 dòng (ý tưởng, nền tảng, điều khiển, số người chơi, vòng chơi, thắng khi, thua khi, phong cách hình, chặng).
- `game_loop`: engine tự mở game web, bấm bắt đầu, để bot của game chơi tới lúc thắng và thua, rồi bấm chơi lại. Engine tin trạng thái game tự khai báo, chỉ từ chối ván kết thúc dưới 1,5 giây; không biết game có vui hay không.
- `game_rules`: mỗi dòng `Thắng khi`, `Thua khi` phải có một test mang đúng câu đó (không tính câu trong chú thích hay test bị bỏ qua). Engine không biết test có thử đúng luật hay không. Chỉ gắn với game web mà engine chơi thử được.
- Chặng hoàn thiện có thêm bốn tiêu chí cho cảnh chơi (không trống, vật không hiện ra giữa chỗ trống, không chồng nhau, nhận ra nhân vật). Đây là tiêu chí cho AI tự xem ảnh, engine không đo.
- Ghi "làm luôn", "không hỏi lại" trong đề thì gộp một lượt, không dừng.
- `GAME_REFERENCE.png` ở gốc project là ảnh chuẩn cho phần hình. Engine nhắc AI so và chỉ sửa tối đa 3 chỗ mỗi lượt, không tự chấm được ảnh giống hay chưa.

Project đã có mã nguồn mà chưa có `GAME_BRIEF.md` thì giữ cách làm cũ. Godot, Unity, Unreal cũng có hai chặng nhưng engine không tự chơi thử.

### Phần bắt buộc khi làm game
Khi game mới ở chặng hoàn thiện, hoặc đề là thêm cảnh, nhân vật, kẻ địch hoặc cách chơi, `pxh engine plan` gắn thêm check vào bước viết code. Đề chỉ nhắc tới nhân vật hay cảnh khi làm việc khác (lưu tiến độ, cài đặt, menu, thanh máu) thì không gắn. Bước này không khai báo xong bằng lời được. Riêng `skills_read` gắn vào bước lập kế hoạch.
- `game_audio`: có ít nhất 4 file `.mp3` thật, khác nhau, và mã của game có nạp chúng. Tiếng mà `sounds.json` ghi là tự tổng hợp cho vật có thật (va chạm, nổ, bước chân, gió, mưa, lửa) bị từ chối, trừ khi `ASSETS_LICENSE.md` có dòng nêu tên file và chữ `tổng hợp tạm`. File nào ghi `tổng hợp tạm` còn phải có một dòng trong `TIENG_CAN_TAI.md` nêu tên file và link Pixabay để người dùng tự tải bản thu thật. Đạt thì engine tạo trang `.pxh/nghe-thu.html` cho người dùng nghe duyệt. Không gắn khi project đã dùng `.ogg`, `.wav`, `.m4a`.
- `skills_read`: chỉ với hình 3D. Phải mở `free-3d-assets` (và `game-trees` khi đề có cây, rừng) bằng `pxh skills show` trước khi viết code. Bước này chỉ tính là attested, vì mở ra không có nghĩa là làm theo.
- `museum_links`: đề hoặc `GAME_BRIEF.md` nhắc tượng, đồ cổ, pháp khí, đỉnh hương, bia đá (game hoặc cảnh 3D ở chặng hoàn thiện). Cần `MODEL_CAN_TAI.md` có link model Sketchfab, hoặc một dòng `Không tìm thấy:` kèm ít nhất 3 từ khóa. Engine không mở link. Bỏ bằng câu "không cần bảo tàng".
- `house_closed`: đề có ngôi nhà (không phải nhà đổ nát) và máy có Blender. Engine tự chạy Blender trên file GLB nhà mà game nạp; mái hở khỏi tường hay thiếu tường thì không đạt.
- `blender_compare`: chỉ với hình 3D và khi máy có Blender. Cần hai ảnh cùng cỡ `hien-tai.png`, `blender.png` và `ket-luan.md` trong `.pxh/runs/<run>-so-hinh/`. Với game web, ảnh phải do `pxh engine shot` chụp, bản Blender phải nạp file model hoặc texture mới, và hai ảnh phải khác nhau từ 3% trở lên, hoặc có một chỗ nhỏ khác hẳn như thêm ống khói (bỏ qua chỗ tự chuyển động như lá cây). Giữ bản cũ vì đẹp hơn vẫn đạt. Hai ảnh không khác nhau thì phải ghi `Chọn: hiện tại` và `Khác biệt: không`.
- `game_triangles`: chỉ với game web 3D. Engine tự mở game, đi một vòng và đếm tam giác từ lệnh vẽ, tính cả bóng đổ và hậu kỳ; đổi code thì đo lại. Mức mặc định 300.000; đổi bằng cách ghi trong đề ("tối đa 500 nghìn tam giác") hoặc `"maxTriangles"` trong `.pxh/config.json`. Đề nói chỉ chạy trên máy tính thì không gắn.

Engine cần Node 22 và Edge hoặc Chrome để mở game (đặt `PXH_BROWSER` nếu trình duyệt nằm chỗ khác). Máy thiếu, hoặc project dùng Godot, Unity, Unreal: `game_triangles` không được gắn và `blender_compare` chỉ kiểm file như trước. Trình duyệt chạy ẩn với hồ sơ tạm riêng, xóa ngay sau khi đo; chỉ mở địa chỉ trên máy này.

Không áp dụng cho việc chỉnh nhỏ (đổi màu, sửa lỗi, giảm tốc độ, thêm nút). Người dùng bỏ được bằng cách ghi trong đề "không cần âm thanh" hoặc "không dùng Blender". Các check này không chấm được cái đẹp: tiếng hay, hình đẹp vẫn phải do người dùng duyệt.

## Capability Evidence
`pxh tools` / `pxh hmc` không tin riêng registry: mỗi capability kèm mức bằng chứng của provider đang active.
- `executed`: CLI có trên PATH và `--version` chạy thành công (timeout 5s).
- Riêng Blender trên Windows: không có trên PATH thì tìm ở thư mục cài mặc định (`Program Files`, `%LOCALAPPDATA%\Programs`, Steam), chọn bản mới nhất và in đường dẫn đầy đủ để gọi.
- Việc 3D mà máy chưa có Blender: `pxh engine plan` và `pxh tools` in link tải để AI nói người dùng cài. `pxh` không bao giờ tự cài.
- `resolved`: có trên PATH nhưng `--version` thất bại.
- `installed`: package có trong `node_modules`.
- `declared`: chỉ được khai báo (`package.json`, hoặc tên MCP xuất hiện trong file cấu hình MCP) — **chưa chứng minh dùng được**. Vẫn `AVAILABLE` để tương thích ngược nhưng `pxh hmc` liệt kê ở `Unverified Cap` và `pxh engine plan` ghi chú không tính là verified.
Khi nhiều provider cùng khả dụng, provider có bằng chứng mạnh hơn được chọn.

## 2. Thứ tự tìm kiếm Skill (Skill Discovery)

1. `Project-local`: `.pxh/skills/`
2. `Global`: `~/.pxh/skills/`
3. `Agent-supported`: `.agents/skills/`, `.claude/skills/`, `.cursor/skills/`, `.codex/skills/`, `.opencode/skills/`, `.gemini/skills/`
4. `External / Curated`: `registry/skills.json` hoặc metadata GitHub (chỉ inspect `source`, `license`, `compatibility`, `dependencies` — không tự tải hay thực thi).
