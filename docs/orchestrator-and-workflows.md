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
- `pxh test [--run]`: Kiểm tra test runner thực tế (`cargo test --no-fail-fast`, `npm test`, `pytest`, Maven `test`, Gradle `test --continue`, `go test ./...`; `npm test` có bước ghi file (`--write`, `--fix`, `rimraf`, cập nhật snapshot, script `build`/`clean`) thì không được tự chạy: pxh chỉ chạy các script test bên trong như `test:unit`, hoặc dừng và hỏi khi không tách được hay khi test dùng bản đã build; việc nhận ra dựa trên nội dung `scripts` nên không thấy được file do chính chương trình bên trong ghi, vì vậy sau mỗi lần chạy còn cảnh báo nếu có file được Git theo dõi bị ghi lại; Maven/Gradle ưu tiên `mvnw`/`gradlew` của project và Gradle luôn chạy với `--no-daemon`, để không có tiến trình nền giữ output, nên chậm hơn khi có daemon; Python: có cấu hình pytest hoặc bất kỳ test nào viết kiểu pytest thì cần `pytest`, chưa cài thì báo thiếu chứ không thay bằng unittest vì sẽ tạo pass giả; mọi test đều là unittest thì dùng `python -m unittest`, chạy riêng từng thư mục không phải package, nhận cả `test*.py` và `*_test.py`; mọi runner: thoát mã 0 mà không có test nào chạy, do lọc sai tên, test bị skip hết hoặc project chưa có test, thì tính là fail) và phân loại `Verified` / `Partially Verified` / `Not Verified`.
- `pxh hmc [prompt]`: Hiển thị Engineering Dashboard thực tế (Project Type; dự án Gradle chỉ là `android` khi có `AndroidManifest.xml` hoặc plugin `com.android`, còn lại là `app`, Workflow, Project Docs, Test Runner, Capabilities).

## 4. PXH Intelligence Engine (`pxh engine`)
Lớp orchestration deterministic viết bằng Rust, không phụ thuộc provider/model; AI chỉ được dùng cho các task cần reasoning (`executor: ai`). Mã nguồn: `src/engine/`.

| Module | Chức năng thực tế |
| --- | --- |
| `intent` | Chấm điểm intent theo token (không khớp nhầm `add` trong `address`), thêm `confidence`, `domains`, `complexity` (0–10). Từ đơn (kể cả tiếng Việt có dấu như `thêm`, `sửa`, `xóa`) khớp theo token; cụm từ khớp theo substring. "schema" và "migration" chỉ tính là domain `database` khi đi cùng nhau hoặc cùng từ như bảng, cột, table, column, `chạy migration` (tránh nhầm JSON schema, GraphQL schema). Câu hỏi/giải thích (`giải thích`, `tại sao`, `what is`...) thắng khi điểm >= điểm động từ ghi nên luôn read-only. Yêu cầu tính năng không có động từ quen thuộc nhưng mở đầu như một lời yêu cầu (`cho phép`, `làm cho`, `mở rộng`, `tôi muốn`, `allow`, `enable`, `let`...) là `Build`, trừ khi là câu hỏi hoặc muốn biết (`tôi muốn hiểu`, `cho tôi xem`). Prompt không chứa từ khóa nào cho `recognized=false`: mặc định `Ask`/Read-Only **kèm cảnh báo** ở `pxh hmc` và `pxh engine plan`. `classify_intent_and_workflow` giữ nguyên chữ ký và gọi lại module này. |
| `context` | Context Compiler: chọn rules theo intent/domain, tối đa 3 skill trusted khớp, tối đa 8 source file xếp hạng theo term khớp path/nội dung, trong ngân sách token ước lượng (`bytes/4`, mặc định 6000). Định danh dạng `snake_case`/chứa số xuất hiện trong nội dung file (vd. `inclusive_range`) là tín hiệu đặc hiệu: file đó được chọn dù chỉ khớp một term. File có tên (hoặc đường dẫn) xuất hiện nguyên văn trong prompt luôn được chọn, kể cả khi chỉ khớp một term (`durations.py` không khớp bên trong `test_durations.py`). Tên hàm viết thường được nhận ra khi prompt nêu rõ (`hàm split`, `split()`, `` `split` ``, `sqlparse.split`, `split function`) và project có định nghĩa hàm đó ở tối đa 4 file: file định nghĩa được xếp đầu. Từ khóa khớp theo từ (tách cả `camelCase`/`snake_case`), không theo chuỗi con; từ có trong hơn nửa số file bị bỏ qua, từ hiếm được cộng điểm; file test và tài liệu bị giảm điểm trừ khi prompt nói về chúng. File chỉ chứa chính prompt (vd. `PROMPT.txt`) bị loại khỏi context. File bị Git bỏ qua (thường là kết quả build như `es/`, `lib/`) không được chọn, trừ khi prompt nêu đường dẫn tính từ gốc project; file đã được Git theo dõi thì vẫn chọn bình thường. Tên viết rời được ghép lại như trong code ("ISO 8601", "SHA-256" → `iso8601`, `sha256`). Ngoài mã nguồn thông thường còn quét grammar và file định nghĩa (`.g4`, `.y`, `.proto`, `.graphql`, `.prisma`...). File mã nguồn trên 200 KB không được quét, nhưng được nêu tên (tối đa 3 file) để tự tìm. File lớn (>~1.2k token) hoặc không vừa ngân sách còn lại không bị bỏ mà được **trích đoạn** quanh chỗ khớp (tối đa ~3k token cho file xếp đầu, ~1k cho file khác, cắt theo ranh giới hàm; định nghĩa được nêu trong prompt như `Table.to_text` hay `ack_task` được lấy trước, và khi định nghĩa đó có trong project thì file không nhắc tới nó bị loại; ưu tiên định danh như `ack_task`; term trùng với đường dẫn file bị loại khỏi việc chọn dòng). Output có `ranges` (dòng 1-based, ghi dạng `src/engine/state.rs:158-201,214-257`) để agent chỉ đọc đúng đoạn đó. Từ nối tiếng Việt/Anh (`tại`, `sao`, `xem`, `hàm`, `why`, `what`...) bị loại khỏi term. Báo `reduction` so với nạp toàn bộ corpus. Động từ chung (`add`, `fix`, `build`...) không bị bỏ hẳn: chúng là "soft term", chỉ được tính khi xuất hiện như định danh trong code (`fn add`, `add(`, `add_item`), không tính khi chỉ là văn xuôi. |
| `plan` | Phân rã level trong `workflows/adaptive.json` thành DAG task (dependency, acceptance criteria, check). Intent read-only không bao giờ sinh bước ghi. Task `Verify`/`Doc Sync` là `deterministic` (không tốn model call). Kiểm tra id trùng, dependency thiếu, chu trình. |
| `verify` | Check: `test_runner`, `doc_sync`, `file_exists`, `file_contains`, `command`. `command` chạy không qua shell (trên Windows tự resolve `.exe`/`.cmd`/`.bat` trong PATH, nên `npm`, `npx` chạy được), có timeout 300s, chỉ cho `cargo, npm, pytest, node, python, python3, go, git, mvn, mvnw, gradle, gradlew` (git chỉ `status/diff/log/show/rev-parse`; Maven/Gradle chỉ nhận lệnh test và biên dịch, từ chối `deploy`, `publish`, `clean`...; `mvnw`/`gradlew` lấy từ gốc project). Đường dẫn phải tương đối, không chứa `..`. Mỗi lần chạy ghi evidence (exit code, thời lượng, trích các dòng quanh chỗ lỗi (với pytest: tên test, dòng code lỗi, thông báo `E` và vị trí; với unittest: tổng số lỗi, tên test, thông báo lỗi cuối traceback và vị trí trong mã của project; với TAP của `node --test`: tên, vị trí, thông báo lỗi; với Jest/Vitest/Mocha: tên từng test fail, giá trị mong đợi/nhận được, vị trí, bỏ log của thư viện; với Vitest còn nêu lỗi ngoài test như lỗi kiểu TypeScript kèm file và dòng; với Maven/Gradle: tên test JUnit, giá trị mong đợi/nhận được (Gradle đọc từ báo cáo XML của chính lần chạy đó), lỗi biên dịch Java/Kotlin kèm file và dòng). Output rất dài chỉ giữ phần đầu, phần cuối và các đoạn báo fail ở giữa; tiêu đề RETRY là dòng lỗi đầu tiên, bỏ qua dòng ngăn cách `-----` như `not ok`, `panicked`, `expected`, không chỉ phần đuôi output). `add-check ... cmd <program> [args]` nhận đối số bắt đầu bằng `-` (vd. `cmd node --test`); nếu cần `--run ID` thì đặt trước task. Lệnh chỉ liệt kê hoặc biên dịch test (`pytest --collect-only`, `cargo test --no-run`, `jest --listTests`...) bị từ chối ở bước Implement và Verify; gắn vào Test Strategy thì được. |
| `recovery` | Sau khi check fail: `Retry` (context thu hẹp vào lỗi, tối đa 2 lần/tier; lần FAIL đầu khi mới chỉ có file test thay đổi trong git repo là viết test trước, không tính vào ngân sách này) → `Escalate` (economy → standard → premium khi lỗi lặp lại giống hệt hoặc hết retry) → `AskHuman` (tier cao nhất, thiếu tool, lệnh test không khởi chạy được trên máy này (nêu script test khác trong package.json nếu có), lệnh test sẽ ghi vào file của project, check bị từ chối, bộ test đã hỏng y như vậy từ trước khi sửa; riêng task Debug chỉ dừng khi Implement đã đạt check `cmd` của nó, vì trước đó test hỏng sẵn có thể chính là lỗi được giao). Tier là mức trừu tượng; adapter/người dùng ánh xạ sang model cụ thể. Tier khởi đầu chỉ theo `complexity`; context vượt ngân sách không nâng tier. Khi `Escalate` hoặc `AskHuman` vì check chạy mà fail, chỉ dẫn in kèm lỗi của lần chạy gần nhất. |
| `state` | Checkpoint nguyên tử (ghi tạm + rename) vào `.pxh/runs/<id>.json` (thư mục này tự có `.gitignore` riêng nên không bị commit nhầm). `pxh engine resume` tải lại sau khi mất phiên; state bị sửa tay vẫn bị validate lại DAG và allowlist khi load. |

### Lệnh
- `pxh engine context [--json] [--budget N] <prompt>`: chỉ compile context.
- `pxh engine plan <prompt>`: classify + compile + decompose + tạo run. Khi bộ test đã hỏng sẵn và có file dữ liệu test bị Git đổi từ LF sang CRLF thì nêu đó là nguyên nhân có thể; cảnh báo test hỏng sẵn được ẩn khi bộ test đã pass.
- `pxh engine status [--run ID] [--json]` / `resume [--run ID]`: trạng thái và task sẵn sàng; `resume` in kèm khoảng dòng của file được trích đoạn (`file:từ-đến`); khi không file nguồn nào khớp mô tả thì nói rõ và hướng dẫn cách tự tìm.
- `pxh engine add-check <task> exists <path> | contains <path> <text> | cmd <program> [args] | tests | docs`.
- `pxh engine rm-check <task> <index>`: gỡ check theo số thứ tự 1-based (xem `status`). Không lách được chốt chặn Escalate.
- `pxh engine verify <task>`: chạy check, ghi evidence, áp dụng recovery policy.
- `pxh engine complete <task> --note "..."`: chỉ cho task không có check; kết quả là *attested*, không bao giờ *verified*. Hoàn tất Test Strategy khi chưa có file test nào được thêm/sửa và Implement chưa có check thì in cảnh báo (không chặn; chỉ trong git repo). Bước "Independent Review" của workflow Specialized được hiển thị là `Review (self-review, KHÔNG độc lập nếu chưa có reviewer thật)` (id task `*-independent-review` giữ nguyên); `resume` nhắc ghi rõ "self-review, không độc lập" trong `--note`.
- `pxh engine escalate <task> --reason "..."`: nâng tier thủ công.
- `pxh engine ack <task>`: bắt buộc sau khi policy ra `Escalate` — xác nhận đã đổi sang model đủ tier; `verify` bị chặn cho tới khi ack. Đây chỉ là cam kết của agent/người dùng (engine không biết model thật đang chạy), không phải bằng chứng. `AskHuman` không ack được, cần người dùng quyết định.
- `pxh engine report [--run ID | --all] [--json]`: số liệu đo được mỗi run (verdict, verified/total, first-pass, retries, escalations, tier cao nhất, context token/giảm). Dùng cùng một bộ task cho nhiều model rồi so `--json` để có số liệu thật; engine không tự benchmark.

### Benchmark (`pxh bench`)
- `pxh bench run [--json]`: chạy 8 fixture nhỏ có đáp án chuẩn (oracle) trong thư mục tạm, không cần model. Đo: độ chính xác phân loại intent, **recall** (context có chứa file cần sửa), **locus** (đoạn trích có phủ đúng dòng lỗi), mức giảm token so với nạp toàn bộ, và **verify phân biệt fail/pass** (test fail trước khi sửa, pass sau khi áp lời giải chuẩn). Thoát lỗi nếu có chỉ số nào fail (dùng được trong CI). Cần `python` cho phần verify.
- `pxh bench prepare <dir>`: sinh 5 bài code (có lỗi/thiếu + test + `PROMPT.txt`) vào thư mục rỗng để agent/model bất kỳ tự làm. Ghi băm file test.
- `pxh bench grade <dir> [--json]`: chấm bằng test thật; file test bị sửa so với lúc `prepare` thì bài bị tính FAIL.
- **Đo trên code thật (v1.1.15):** prompt là tiêu đề các commit sửa lỗi gần nhất của dự án (tiếng Anh gốc, và bản dịch tiếng Việt), so đoạn được chọn với các dòng thật sự bị sửa. "Phủ" là tỷ lệ trung bình số đoạn bị sửa nằm trong context. `marked` là tập giữ riêng, không dùng khi chỉnh thuật toán.

  | Dự án | Prompt | Đúng file (1.1.14 → 1.1.15) | Phủ (1.1.14 → 1.1.15) |
  |---|---|---|---|
  | `marked` (TypeScript, giữ riêng) | Anh, 40 ca | 27 → 38 | 38% → 56% |
  | `marked` | Việt, 27 ca | 9 → 24 | 19% → 56% |
  | `click` (Python) | Anh, 40 ca | 32 → 33 | 50% → 55% |
  | `click` | Việt, 30 ca | 21 → 24 | 39% → 55% |
  | `commander` (JavaScript) | Anh, 32 ca | 21 → 26 | 50% → 66% |
  | `commander` | Việt, 20 ca | 7 → 13 | 25% → 59% |
  | `boltons` (Python) | Anh, 40 ca | 39 → 40 | 71% → 71% |

  Đoạn trích vẫn thường thiếu một phần chỗ cần sửa: agent phải tìm thêm theo tên khi chưa thấy. Nêu tên hàm, lớp hoặc file trong prompt cho kết quả tốt hơn hẳn.
- **Phạm vi trung thực:** `run` chỉ đo engine trên 8 fixture do chính dự án viết (cùng tác giả với engine nên có nguy cơ "học theo bài thi"); nó **không** đo chất lượng model. Muốn so sánh model rẻ/đắt: `prepare` → cho từng model làm (cùng quy trình `/pxh-hmc`) trong thư mục riêng → `grade` mỗi thư mục và so tỷ lệ pass; chạy lặp nhiều lần vì model không deterministic. Tool không tự gọi model.

### Vòng lặp cho model nhỏ
`resume` in chỉ dẫn dạng mệnh lệnh cho từng task (làm gì, gắn check nào, khi fail sửa đúng lỗi nào). Khi policy ra `Escalate` hoặc `AskHuman`, chỉ dẫn là **DỪNG**: đổi sang model tier cao hơn (engine không tự đổi model) hoặc hỏi người dùng. Skill `/pxh-hmc` ghi quy trình bắt buộc này cho intent Build/Debug.

### Nguyên tắc trung thực của verdict
- `Verified`: mọi task đã xong và không task nào chỉ là attested; `Partially Verified`: có evidence về code nhưng còn task chưa xong/attested; `Not Verified`: chưa có evidence nào về code (chỉ Doc Sync pass thì vẫn là `Not Verified`, kèm lý do). Không tìm thấy test runner thì `pxh engine plan` cảnh báo ngay và ghi vào tiêu chí của bước Verify.
- **Kết quả verify có hạn theo mã nguồn.** Lúc pass, engine lưu dấu vân tay nội dung code (file tracked và untracked không bị ignore; không phải git repo thì quét thư mục, bỏ qua file sinh ra). Code đổi sau đó thì task hiện `[HẾT HẠN]`, không được tính là verified, và `resume` yêu cầu chạy lại. Task Report không hoàn tất được khi còn kết quả hết hạn. Task chỉ có check `exists`/`contains` chỉ theo dõi đúng các file đó. File bị ignore, dependency và công cụ bên ngoài không được theo dõi. Run do bản trước 1.1.11 tạo không có dấu vân tay nên cũng bị coi là hết hạn.
- **Doc Sync không có gì để đối chiếu thì không phải bằng chứng.** Không có file markdown nào ở gốc project hoặc `docs/` thì bước này xong nhưng chỉ là attested, kèm lý do.
- **Changelog.** Với intent Build, nếu project có `CHANGELOG`, `HISTORY`, `docs/versions.rst`... thì bước Report nhắc đề xuất cập nhật, không tự sửa.
- **Doc Sync chỉ chặn lỗi mới.** Lỗi tài liệu có sẵn lúc `engine plan` được ghi lại và liệt kê trong evidence nhưng không chặn. Link dạng `/using_pro` (đường dẫn trang web, không có đuôi file) không bị coi là hỏng. `pxh hmc` vẫn hiển thị mọi lỗi.
- **Lỗi test có sẵn không bị đổ cho thay đổi mới.** Với intent Build/Debug, `engine plan` chạy bộ test một lần trước khi sửa code (tối đa 90 giây mỗi lần chạy; bỏ qua bằng `--no-baseline`). Khi `test_runner` fail: mọi lỗi đều đã có từ trước thì `AskHuman`, không đòi sửa hay đổi model; có lỗi mới thì RETRY nêu các test mới hỏng ngay ở dòng đầu. Ngoại lệ: với intent Debug, test fail có sẵn có thể chính là lỗi được giao nên vẫn RETRY kèm ghi chú. Lỗi không có tên test (lint, định dạng, biên dịch) chỉ được coi là có sẵn khi output không có dòng nào mới, không tính các con số. Lỗi có sẵn vẫn là FAIL, không bao giờ được tính là verified. Check `cmd` không được so sánh. Các test trùng tên (test có tham số của JUnit, cùng tên ở hai file test Cargo hoặc hai package Go) được tính riêng, nên lỗi mới trùng tên lỗi cũ vẫn bị phát hiện. Nếu lần chạy trước khi sửa hết giờ (thường do lần đầu tải thư viện), plan cảnh báo và hướng dẫn chạy `pxh test --run` rồi tạo lại plan.
- Một task FAIL thì kết quả của mọi task phụ thuộc nó bị hủy và phải chạy lại.
- `pxh engine verify` thoát mã 1 khi check FAIL (kết quả vẫn in ra stdout), dùng được trong script/CI.
- `verified` chỉ chứng minh các check đã gắn đều pass. Check yếu (vd. chỉ `exists`) vẫn được tính, nên hãy đọc cả loại check chứ không chỉ con số coverage.
- Review luôn là attested, kể cả khi gắn check phụ và check pass (vẫn phải `complete --note`): engine không thể chứng minh reviewer độc lập, nên không bao giờ tự tuyên bố "independent review".
- Metrics (`status`): `verification_coverage` (task verified / tổng), `tasks_stale`, `retries` (chỉ đếm verify lại sau FAIL), `escalations`, `context_reduction`, số task deterministic (không tốn model call). Các số này đo trên từng run thực tế, chưa có benchmark so sánh model.
- Human Approval và Global Security Lock không bị engine thay đổi; engine không tự commit/merge/release/deploy.

## 5. Chi tiết Workflows
- [workflows/doc-sync.md](../workflows/doc-sync.md) (Doc Sync Checkpoint khi gọi `/pxh-hmc` trước commit/push/CI/CD)
- [workflows/architecture.md](../workflows/architecture.md) (tự khảo sát project và đề xuất giải pháp về cấu trúc source, chất lượng code, design pattern)
- [workflows/engineering.md](../workflows/engineering.md)
- [workflows/game-3d.md](../workflows/game-3d.md) (`Analyze → Implement → Render → Inspect → Critique → Improve`)
- [workflows/review.md](../workflows/review.md)
- [workflows/ui-ux.md](../workflows/ui-ux.md) (dùng skill `ui-ux-pro-max` cho front-end design; chưa cài thì đề xuất và chờ duyệt)
- [workflows/testing-debug.md](../workflows/testing-debug.md)
- [workflows/adaptive.json](../workflows/adaptive.json)
