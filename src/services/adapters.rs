use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::Path;

use serde::Deserialize;

use crate::assets::{ADAPTER_MANIFESTS, SERVER_SKILLS, SHARED_SPECIALIST_SKILLS};
use crate::error::{PxhError, Result};

const START_MARKER: &str = "<!-- PXH-HMC:START -->";
const END_MARKER: &str = "<!-- PXH-HMC:END -->";

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdapterCapabilities {
    pub rules: bool,
    pub skills: bool,
    pub slash_commands: bool,
    pub mcp: bool,
    #[serde(default)]
    pub hooks: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AdapterTarget {
    pub kind: String,
    pub path: String,
    pub mode: String,
    pub format: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AdapterManifest {
    pub id: String,
    pub name: String,
    pub capabilities: AdapterCapabilities,
    pub targets: Vec<AdapterTarget>,
}

pub fn load_adapters() -> Result<BTreeMap<String, AdapterManifest>> {
    let mut map = BTreeMap::new();
    for (_path, raw) in ADAPTER_MANIFESTS {
        let manifest: AdapterManifest = serde_json::from_str(raw)?;
        map.insert(manifest.id.clone(), manifest);
    }
    Ok(map)
}

pub fn upsert_marker_block(existing: &str, inner_content: &str) -> String {
    let block = format!("{START_MARKER}\n{}\n{END_MARKER}", inner_content.trim());
    if existing.trim().is_empty() {
        return format!("{block}\n");
    }

    if let (Some(start_idx), Some(end_idx)) =
        (existing.find(START_MARKER), existing.find(END_MARKER))
    {
        if end_idx > start_idx {
            let before = &existing[..start_idx];
            let after = &existing[end_idx + END_MARKER.len()..];
            return format!("{before}{block}{after}");
        }
    }

    let sep = if existing.ends_with('\n') {
        "\n"
    } else {
        "\n\n"
    };
    format!("{existing}{sep}{block}\n")
}

/// Dòng đầu tiên của mọi file hướng dẫn. Model nhỏ hay ghép lệnh dò tìm, bị chặn rồi bỏ luôn engine.
const ENGINE_FIRST: &str = "Khi được giao sửa lỗi, làm tính năng, dọn hay xóa file (kể cả dọn máy, dọn Temp) hoặc việc nào khác có thay đổi file, lệnh ĐẦU TIÊN là `pxh engine plan \"<mô tả>\"`, trước khi đọc, sửa hay xóa gì. Chạy nó một mình: không ghép `&&`, `|`, `;` hay bọc trong `( )`, không dò `which pxh` trước; mô tả là nguyên câu của người dùng trên một dòng (giữ dấu tiếng Việt và mọi tên file như `Plan.md`, không tóm tắt hay viết lại), chỉ bỏ dấu backtick và `$`. Nếu lệnh bị chặn hoặc lỗi cú pháp thì chạy lại đúng dạng đơn giản này, không bỏ qua engine; chỉ khi máy báo không tìm thấy `pxh` mới làm không có engine, và phải nói rõ với người dùng. Sau đó làm theo từng bước engine in ra.";

/// Đứng riêng ở đầu: khi nằm lẫn trong một mục khác, model nhỏ vẫn xóa cả Temp kèm repo chưa commit.
const DELETE_RULE: &str = "**Dọn máy, dọn Temp, xóa nhiều file không do phiên này tạo ra: PHẢI liệt kê và hỏi trước, chưa được đồng ý thì không xóa gì.** Dọn máy thì chạy `pxh clean` (chỉ đếm), đưa bảng cho người dùng rồi dừng chờ. CẤM tự viết `Remove-Item`, `rm -rf` cho việc này: đã từng xóa mất repo chưa commit.";

/// Hiện trong danh sách lệnh, và là thứ AI đọc để quyết định có tự gọi skill hay không: phải nói rõ
/// khi nào dùng. Nằm trong YAML và TOML nên không có dấu nháy kép; định dạng skill cấm thẻ `<...>`.
const HMC_DESCRIPTION: &str = "Sửa lỗi, làm tính năng, lập kế hoạch, review code hoặc dọn máy theo quy trình có kiểm chứng: tự chọn mức phù hợp (từ sửa nhanh đến đầy đủ), viết test, chạy kiểm tra thật rồi mới báo kết quả. Dùng: /pxh-hmc kèm mô tả việc cần làm.";

/// `core/rules/game.md` không được chép vào project, nên các quy tắc này phải nằm ngay trong file hướng dẫn
/// mà agent luôn nạp.
const GAME_RULES: &str = "\n8. **TUYỆT ĐỐI KHÔNG dùng low-poly để làm game**: không tải, không tự dựng, không đề xuất. Low-poly là hình nhìn thấy ở góc máy chơi (viền gãy khúc, lộ từng mặt phẳng, khối cơ bản ghép lại **kể cả khi đã bo tròn**, mảng màu phẳng không chi tiết), không phải số tam giác: vẫn giảm lưới để chạy nhanh miễn là hình còn mịn. Phải tìm model theo skill `free-3d-assets` (ít nhất 3 từ khóa, 2 nguồn) trước khi nói là không có; không có thì báo người dùng, không lấy low-poly thay tạm. Cây tả thực thì làm theo skill `game-trees`.\n9. Game chạy trên điện thoại: model và texture tải lần đầu tối đa 8 MB, khung nặng nhất tối đa 300 nghìn tam giác tính cả bóng đổ (trừ khi người dùng đặt mức khác). Đo theo skill `free-3d-assets` và `h5-performance` trước khi báo xong; **không dùng số `renderer.info` mặc định để báo đạt, vì nó không tính bóng đổ** (kể cả khi lệnh đo có sẵn của project in ra số đó): đo game web bằng `pxh engine shot do` (cần Node 22 và Edge hoặc Chrome), hoặc cộng bằng `frame-budget.js`; không báo số ước tính; vượt thì giảm tiếp, chưa được báo xong. Xem dung lượng trước khi tải model: trên 30 MB thì không tải.\n10. **Game phải có âm thanh, dùng file `.mp3`** (mục 10 và 11 luôn là một phần của yêu cầu khi làm game mới, cảnh, nhân vật hay cách chơi, kể cả khi người dùng không nhắc tới; chỉ bỏ khi người dùng nói không cần), làm theo skill `game-audio`: nhạc nền, môi trường, hành động chính, giao diện. Nguồn: tiếng CC0 tự tải được, tiếng tự tổng hợp, hoặc nhờ người dùng tải từ trang miễn phí như pixabay.com (đưa link tìm kiếm và tên file cần lưu). Bạn không nghe được: nhờ người dùng nghe duyệt, không tự nhận là hay.\n11. **Game 3D: thử Blender và so hình.** Kiểm tra bằng `pxh tools`; cần mà chưa cài thì nói người dùng cài từ https://www.blender.org/download/, không tự cài. Có Blender thì làm thêm một bản qua Blender headless (script Python; hoặc `rust-blender-mcp` nếu người dùng đã cài), đưa từng bản vào game rồi chụp cùng góc máy (`pxh engine shot hien-tai`, `pxh engine shot blender`) và mở ra xem; ảnh render bằng Blender không tính. Bản Blender đẹp hơn và trong ngân sách thì dùng, không thì giữ bản cũ. Cách làm trong skill `blender-pipeline`.";

fn render_target_content(target: &AdapterTarget, project_type: &str) -> String {
    let game_rule = if project_type == "game" {
        GAME_RULES
    } else {
        ""
    };
    let rules_summary = format!(
        "# PXH-HMC Universal AI Engineering System\n\n\
        {DELETE_RULE}\n\n\
        1. {ENGINE_FIRST}\n\
        2. Đọc `PXH_HMC.md` (Single Source of Truth) và `.pxh/config.json` nếu có. Ngôn ngữ làm việc: Tiếng Việt 100%.\n\
        3. Engineering Workflow: `Understand → Specify → Plan → Test Strategy → Implement → Verify → Review → Report`.\n\
        4. Không tự ý sửa code khi intent là `Ask`, `Analyze`, `Plan` hoặc `Review`.\n\
        5. Luôn kiểm tra capability thực tế, phân loại kết quả (`Verified`/`Partially Verified`/`Not Verified`) và yêu cầu Human Approval trước khi merge/release/deploy.\n\
        6. Project Type hiện tại: `{project_type}`.\n\
        7. Chỉ ghi file bên trong project hoặc thư mục tạm riêng của phiên. Không ghi, tải hay để script vào thư mục người dùng, gốc ổ đĩa hay thư mục cha của project, trừ khi người dùng yêu cầu.{game_rule}"
    );

    let hmc_command_body = format!("\
        # /pxh-hmc - Universal Orchestrator\n\n\
        Khi người dùng gọi `/pxh-hmc`:\n\
        1. {ENGINE_FIRST}\n\
        2. Khi `plan` in mức `fix` (một lỗi đơn lẻ): chỉ có hai lệnh `pxh`. Đọc file được chỉ ra, viết test và sửa code, rồi chạy đúng lệnh `pxh engine verify ...` đã in; không gọi thêm `resume`, `add-check` hay `status`. Mức khác, làm đúng thứ tự, không bỏ bước: (a) `pxh engine plan`; (b) lặp: chạy `pxh engine resume`, làm đúng MỘT task theo chỉ dẫn in ra, gắn check bằng `pxh engine add-check`, rồi `pxh engine verify <task>`; khi in `CHƯA THỬ BIẾN THỂ` thì thêm test cho các trường hợp ngoài ví dụ được giao rồi verify lại; (c) ở mọi mức, khi in `Escalate` thì DỪNG, đổi sang model đủ tier rồi chạy `pxh engine ack <task>` (verify bị chặn nếu chưa ack); khi in `ASK HUMAN` thì hỏi người dùng, không tự thử tiếp; (d) khi hết task chạy `pxh engine status` và báo đúng verdict. Intent Ask/Analyze/Plan/Review: không sửa code, dùng `pxh engine context` để nạp context. Khi người dùng yêu cầu ghi kế hoạch ra `Plan.md`: cũng bắt đầu bằng `pxh engine plan \"<mô tả>\"`, chỉ ghi đúng file đó theo khung in ra, chạy `pxh engine verify t1-write-plan` rồi dừng chờ duyệt. Khi in `Môi trường còn thiếu`: hỏi người dùng trước khi cài, cài xong chạy lệnh xác nhận đã in. Chỉ báo `Verified` khi có evidence thực thi; không tuyên bố independent review nếu chưa có reviewer chạy thật.\n\
        3. Task Contract: TARGET, EXPECTED RESULT, SCOPE, ACCEPTANCE CRITERIA, VERIFICATION STRATEGY. `pxh hmc` hiển thị Engineering Dashboard khi cần xem project/capabilities. Chọn Adaptive Workflow (`Quick` | `Fix` | `Standard` | `Full` | `Specialized`) và chỉ nạp rules/skills cần thiết. Khi task liên quan cấu trúc source, chất lượng code hoặc design pattern: tự khảo sát project thật và đề xuất giải pháp theo `workflows/architecture.md` (không áp MVC cố định; chờ duyệt trước khi sửa). Khi task liên quan front-end design: trang web mới hoặc làm lại cả trang thì đọc `pxh skills show web-design`; dashboard, màn hình ứng dụng thì theo tiêu chí ngắn engine in ra. Dùng đúng một công cụ dẫn dắt, công cụ engine nói ĐÃ CÀI SẴN thì mở bằng `pxh skills show <tên>` và dùng; chưa cài thì không tự cài. Xong thì `pxh engine shot trang` và mở ảnh ra xem.\n\
        4. Trước khi commit, push hoặc CI/CD: thực thi Doc Sync Checkpoint (`workflows/doc-sync.md` - đối chiếu `README.md`, `LICENSE`, `*.md` với source code thực tế; không sửa source code khi sync doc; dừng nếu validate lỗi).\n\
        5. Kiểm tra Quality Gates & Human Approval trước khi commit, push, merge, release, deploy hoặc thao tác phá hủy.");

    match target.format.as_deref() {
        Some("mdc") => format!(
            "---\ndescription: PXH-HMC Universal AI Engineering System rules\nglobs:\nalwaysApply: true\n---\n\n{rules_summary}\n"
        ),
        Some("toml") => format!(
            "description = \"{HMC_DESCRIPTION}\"\nprompt = \"\"\"\n{hmc_command_body}\n\"\"\"\n"
        ),
        _ => {
            if target.kind == "skill" {
                format!(
                    "---\nname: pxh-hmc\ndescription: >-\n  {HMC_DESCRIPTION}\n---\n\n{hmc_command_body}\n\n## Project Context\n- Project Type: `{project_type}`\n"
                )
            } else if target.kind == "command" || target.kind == "workflow" {
                format!("{hmc_command_body}\n")
            } else {
                format!("{rules_summary}\n")
            }
        }
    }
}

/// Ghi file chỉ khi nội dung thực sự thay đổi (bỏ qua khác biệt CRLF/LF),
/// tránh làm bẩn mtime/index của git khi `pxh sync` chạy lại.
fn write_if_changed(path: &Path, content: &str) -> Result<()> {
    if let Ok(existing) = fs::read_to_string(path) {
        if existing.replace("\r\n", "\n") == content.replace("\r\n", "\n") {
            return Ok(());
        }
    }
    fs::write(path, content)?;
    Ok(())
}

pub fn sync_adapters(
    project_root: &Path,
    agent_ids: &[String],
    project_type: &str,
) -> Result<Vec<(String, String)>> {
    let adapters = load_adapters()?;
    let mut synced = Vec::new();
    let mut written_marker_files = HashSet::new();
    let mut written_dedicated_files = HashSet::new();

    for agent_id in agent_ids {
        let adapter = adapters
            .get(agent_id)
            .ok_or_else(|| PxhError::UnknownAgent(agent_id.clone()))?;

        for target in &adapter.targets {
            let dest_path = project_root.join(&target.path);
            if let Some(parent) = dest_path.parent() {
                fs::create_dir_all(parent)?;
            }

            let content = render_target_content(target, project_type);

            if target.mode == "marker-block" {
                if !written_marker_files.insert(dest_path.clone()) {
                    continue;
                }
                let existing = if dest_path.exists() {
                    fs::read_to_string(&dest_path)?
                } else {
                    String::new()
                };
                let updated = upsert_marker_block(&existing, &content);
                write_if_changed(&dest_path, &updated)?;
            } else {
                if !written_dedicated_files.insert(dest_path.clone()) {
                    continue;
                }
                write_if_changed(&dest_path, &content)?;
            }

            synced.push((agent_id.clone(), target.path.clone()));
        }

        // Lazy-sync shared specialist skills (e.g., 3D Game Art) to any agent that supports skills
        if project_type == "game" && adapter.capabilities.skills {
            if let Some(skill_target) = adapter.targets.iter().find(|t| t.kind == "skill") {
                if let Some(skills_root) = Path::new(&skill_target.path)
                    .parent()
                    .and_then(|p| p.parent())
                {
                    for (skill_id, skill_content) in SHARED_SPECIALIST_SKILLS
                        .iter()
                        .filter(|(id, _)| !SERVER_SKILLS.contains(id))
                    {
                        let rel = skills_root.join(skill_id).join("SKILL.md");
                        let dest_path = project_root.join(&rel);
                        if !written_dedicated_files.insert(dest_path.clone()) {
                            continue;
                        }
                        if let Some(parent) = dest_path.parent() {
                            fs::create_dir_all(parent)?;
                        }
                        write_if_changed(&dest_path, skill_content)?;
                        synced.push((agent_id.clone(), rel.to_string_lossy().into_owned()));
                    }
                }
            }
        }
    }

    Ok(synced)
}
