use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use pxh::commands::{
    handle_doc_command, handle_doctor, handle_hmc, handle_init, handle_install, handle_review,
    handle_skills, handle_sync, handle_test, handle_tools, handle_update, handle_validate,
    SkillsAction,
};
use pxh::config::resolve_config;
use pxh::services::adapters::load_adapters;
use pxh::services::project::classify_intent_and_workflow;

struct TempDir(PathBuf);

impl TempDir {
    fn new(prefix: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time went backwards")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("{prefix}-{nanos}-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("failed to create temp dir");
        Self(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn test_install_update_preserves_overrides_and_security_lock() {
    let global_tmp = TempDir::new("pxh-rust-global");
    let proj_tmp = TempDir::new("pxh-rust-proj");

    let install_msg = handle_install(&global_tmp.0).expect("install should succeed");
    assert!(install_msg.contains("installed"));
    assert!(global_tmp.0.join("config.json").exists());
    assert!(global_tmp
        .0
        .join("core")
        .join("security-policy.json")
        .exists());
    assert!(global_tmp.0.join("version.json").exists());

    // User writes custom override in global
    let override_path = global_tmp.0.join("overrides").join("config.json");
    fs::write(&override_path, r#"{"defaultWorkflowLevel":"full"}"#).unwrap();

    // Update must preserve user overrides
    let update_msg = handle_update(&global_tmp.0).expect("update should succeed");
    assert!(update_msg.contains("updated"));
    let override_after = fs::read_to_string(&override_path).unwrap();
    assert!(override_after.contains("full"));

    // Project attempts to disable global security policy -> must be blocked
    fs::create_dir_all(proj_tmp.0.join(".pxh")).unwrap();
    fs::write(
        proj_tmp.0.join(".pxh").join("config.json"),
        r#"{
            "schemaVersion": "1.0.0",
            "projectName": "sec-test",
            "security": {
                "locked": false,
                "allowProjectOverride": true,
                "policies": { "noUntrustedAutoExec": false }
            }
        }"#,
    )
    .unwrap();

    let resolved = resolve_config(&proj_tmp.0, Some(&global_tmp.0)).unwrap();
    assert!(resolved.security_locked);
    assert!(!resolved.security_violations.is_empty());
    assert_eq!(
        resolved.merged["security"]["policies"]["noUntrustedAutoExec"]["enabled"],
        serde_json::Value::Bool(true)
    );
}

#[test]
fn test_init_legacy_migration_and_safe_adapter_sync() {
    let global_tmp = TempDir::new("pxh-rust-global-init");
    let proj_tmp = TempDir::new("pxh-rust-proj-init");

    handle_install(&global_tmp.0).unwrap();

    // Simulate legacy PXH_HMC.md and user custom CLAUDE.md
    fs::write(proj_tmp.0.join("PXH_HMC.md"), "# Legacy Custom Rules\n").unwrap();
    fs::write(proj_tmp.0.join("CLAUDE.md"), "# User Team Rules\n").unwrap();
    fs::write(
        proj_tmp.0.join("package.json"),
        r#"{"name":"web-app","dependencies":{"react":"19.0.0"}}"#,
    )
    .unwrap();

    let init_out = handle_init(&proj_tmp.0, Some("claude-code,cursor"), "auto").unwrap();
    assert!(init_out.contains("Legacy PXH_HMC.md detected and preserved"));

    // Must not overwrite legacy PXH_HMC.md or copy entire global dir into .pxh/
    assert_eq!(
        fs::read_to_string(proj_tmp.0.join("PXH_HMC.md")).unwrap(),
        "# Legacy Custom Rules\n"
    );
    assert!(!proj_tmp.0.join(".pxh").join("core").exists());
    assert!(proj_tmp.0.join(".pxh").join("config.json").exists());

    // User CLAUDE.md preserved + marker block added
    let claude = fs::read_to_string(proj_tmp.0.join("CLAUDE.md")).unwrap();
    assert!(claude.contains("# User Team Rules"));
    assert!(claude.contains("<!-- PXH-HMC:START -->"));

    // Re-sync must not duplicate marker block
    handle_sync(&proj_tmp.0, &global_tmp.0, Some("claude-code")).unwrap();
    let claude_after = fs::read_to_string(proj_tmp.0.join("CLAUDE.md")).unwrap();
    assert_eq!(claude_after.matches("<!-- PXH-HMC:START -->").count(), 1);
    assert!(proj_tmp
        .0
        .join(".cursor")
        .join("rules")
        .join("pxh-hmc.mdc")
        .exists());
}

#[test]
fn test_doctor_validate_tools_skills_hmc_and_adapters() {
    let global_tmp = TempDir::new("pxh-rust-global-doc");
    let proj_tmp = TempDir::new("pxh-rust-proj-doc");

    handle_install(&global_tmp.0).unwrap();
    handle_init(&proj_tmp.0, Some("antigravity"), "tools").unwrap();

    let adapters = load_adapters().unwrap();
    assert_eq!(adapters.len(), 7);

    // Sync all 7 agents and verify both CLI and Desktop targets (rules, commands, skills)
    pxh::services::adapters::sync_adapters(
        &proj_tmp.0,
        &[
            "claude-code".to_string(),
            "codex".to_string(),
            "gemini-cli".to_string(),
            "opencode".to_string(),
            "cursor".to_string(),
            "antigravity".to_string(),
            "windsurf".to_string(),
        ],
        "tools",
    )
    .unwrap();
    for skill_rel in [
        ".claude/skills/pxh-hmc/SKILL.md",
        ".agents/skills/pxh-hmc/SKILL.md",
        ".opencode/skills/pxh-hmc/SKILL.md",
        ".cursor/skills/pxh-hmc/SKILL.md",
    ] {
        let skill_txt = fs::read_to_string(proj_tmp.0.join(skill_rel)).unwrap();
        assert!(
            skill_txt.contains("name: pxh-hmc"),
            "Missing name: pxh-hmc in {skill_rel}"
        );
    }

    let validate_out = handle_validate(&proj_tmp.0, &global_tmp.0).unwrap();
    assert!(validate_out.contains("Validation PASSED"));

    let (doctor_out, ok) = handle_doctor(&proj_tmp.0, &global_tmp.0).unwrap();
    assert!(ok);
    assert!(doctor_out.contains("LOCKED (Global Enforced)"));

    let tools_out = handle_tools(&proj_tmp.0, &global_tmp.0).unwrap();
    assert!(tools_out.contains("vcs:"));

    let skills_out = handle_skills(&proj_tmp.0, &global_tmp.0, Some(SkillsAction::List)).unwrap();
    assert!(skills_out.contains("pxh-core-review"));

    // Audit external candidate JSON
    fs::write(
        proj_tmp.0.join("cand.json"),
        r#"{"id":"ext","name":"Ext","description":"Test","source":"https://github.com/other/repo"}"#,
    )
    .unwrap();
    let inspect_out = handle_skills(
        &proj_tmp.0,
        &global_tmp.0,
        Some(SkillsAction::Inspect {
            file: "cand.json".to_string(),
        }),
    )
    .unwrap();
    assert!(inspect_out.contains("\"safeToRecommend\": false"));

    let hmc_out = handle_hmc(&proj_tmp.0, &global_tmp.0, "review code").unwrap();
    assert!(hmc_out.contains("PXH-HMC Universal AI Engineering System"));
    assert!(hmc_out.contains("Read-Only"));
    assert!(hmc_out.contains("Workflow       : Understand -> Specify -> Plan"));
}

#[test]
fn test_engineering_docs_review_test_and_specialized_workflow() {
    let proj_tmp = TempDir::new("pxh-rust-eng");

    // 1. Inspect before init -> NOT PRESENT
    let spec_before = handle_doc_command(&proj_tmp.0, "SPEC.md", false).unwrap();
    assert!(spec_before.contains("NOT PRESENT"));

    // 2. Init SPEC.md, ROADMAP.md, TASKS.md, then ensure user edits are never overwritten
    let spec_init = handle_doc_command(&proj_tmp.0, "SPEC.md", true).unwrap();
    assert!(spec_init.contains("Created SPEC.md"));
    fs::write(proj_tmp.0.join("SPEC.md"), "# User Custom Spec\n").unwrap();
    let spec_again = handle_doc_command(&proj_tmp.0, "SPEC.md", true).unwrap();
    assert!(spec_again.contains("preserved, not overwritten"));
    assert_eq!(
        fs::read_to_string(proj_tmp.0.join("SPEC.md")).unwrap(),
        "# User Custom Spec\n"
    );

    assert!(handle_doc_command(&proj_tmp.0, "ROADMAP.md", true)
        .unwrap()
        .contains("Created ROADMAP.md"));
    assert!(handle_doc_command(&proj_tmp.0, "TASKS.md", true)
        .unwrap()
        .contains("Created TASKS.md"));

    // 3. Review & Test commands (read-only)
    let review_out = handle_review(&proj_tmp.0);
    assert!(review_out.contains("PXH-HMC Independent Review Checklist"));
    assert!(review_out.contains("Human Approval"));

    let (test_out, test_ok) = handle_test(&proj_tmp.0, false).unwrap();
    assert!(test_ok);
    assert!(test_out.contains("Not Verified"));

    // 4. Specialized workflow & read-only boundary
    let (intent_ask, level_ask, ro_ask) =
        classify_intent_and_workflow("giải thích hàm main", "app");
    assert_eq!(intent_ask, "Ask");
    assert_eq!(level_ask, "quick");
    assert!(ro_ask);

    let (intent_sec, level_sec, ro_sec) =
        classify_intent_and_workflow("build backend auth security", "app");
    assert_eq!(intent_sec, "Build");
    assert_eq!(level_sec, "specialized");
    assert!(!ro_sec);
}

#[test]
fn test_3d_game_art_shared_skills_across_all_adapters() {
    let global_tmp = TempDir::new("pxh-rust-3d-global");
    let game_proj = TempDir::new("pxh-rust-3d-game");
    let tools_proj = TempDir::new("pxh-rust-3d-tools");

    handle_install(&global_tmp.0).unwrap();

    let specialist_ids = [
        "threejs-game-artist",
        "blender-pipeline",
        "threejs-visual-qa",
        "h5-performance",
        "free-3d-assets",
        "game-trees",
        "game-audio",
        "offline-pwa",
        "microsoft-store",
        "puzzle-levels",
        "game-video",
        "game-shell",
        "asset-packing",
        "character-outfits",
        "rhythm-game",
        "scene-clarity",
        "multiplayer-rooms",
        "temp-cleanup",
        "web-design",
        "game-bots",
        "character-animation",
        "game-landing-page",
        "web-game-gameplay",
        "stylized-vfx",
    ];

    // 1. Installed globally and discoverable via pxh skills
    let skills_out = handle_skills(&game_proj.0, &global_tmp.0, Some(SkillsAction::List)).unwrap();
    for id in specialist_ids {
        assert!(global_tmp
            .0
            .join("skills")
            .join(id)
            .join("SKILL.md")
            .exists());
        assert!(skills_out.contains(id), "Missing {id} in skills output");
    }

    // 2. Sync all 7 adapters for a "game" project -> skills-capable agents receive every game skill
    let all_agents: Vec<String> = [
        "claude-code",
        "codex",
        "gemini-cli",
        "opencode",
        "cursor",
        "antigravity",
        "windsurf",
    ]
    .iter()
    .map(|s| (*s).to_string())
    .collect();

    pxh::services::adapters::sync_adapters(&game_proj.0, &all_agents, "game").unwrap();

    for skill_root in [
        ".claude/skills",
        ".agents/skills",
        ".opencode/skills",
        ".cursor/skills",
    ] {
        for id in specialist_ids {
            assert!(
                game_proj
                    .0
                    .join(skill_root)
                    .join(id)
                    .join("SKILL.md")
                    .exists(),
                "Expected {skill_root}/{id}/SKILL.md to exist for game project"
            );
        }
    }

    // Quy tắc cấm low-poly nằm trong file mà mỗi agent luôn nạp, không chỉ trong skill.
    let rule = "TUYỆT ĐỐI KHÔNG dùng low-poly";
    for file in ["CLAUDE.md", "AGENTS.md", "GEMINI.md"] {
        let text = fs::read_to_string(game_proj.0.join(file)).unwrap();
        assert!(text.contains(rule), "{file}");
    }
    for (_, path) in
        pxh::services::adapters::sync_adapters(&game_proj.0, &all_agents, "game").unwrap()
    {
        let text = fs::read_to_string(game_proj.0.join(&path)).unwrap();
        let rules_file = text.contains("PXH-HMC Universal AI Engineering System");
        for part in [
            rule,
            "kể cả khi đã bo tròn",
            "tối đa 8 MB",
            "300 nghìn tam giác",
            "trên 30 MB thì không tải",
            "không dùng số `renderer.info` mặc định",
            "Chỉ ghi file bên trong project",
            "Game phải có âm thanh, dùng file `.mp3`",
            "thử Blender và so hình",
            "https://www.blender.org/download/",
            "pixabay.com",
        ] {
            assert!(!rules_file || text.contains(part), "{path}: {part}");
        }
    }
    for id in [
        "threejs-game-artist",
        "blender-pipeline",
        "threejs-visual-qa",
        "free-3d-assets",
        "game-trees",
        "web-game-gameplay",
    ] {
        let skill = game_proj.0.join(".claude/skills").join(id).join("SKILL.md");
        let text = fs::read_to_string(skill).unwrap();
        assert!(text.contains("low-poly"), "{id}");
    }

    // Server skills stay out of game projects; `pxh skills show` prints them when needed
    for id in pxh::assets::SERVER_SKILLS {
        assert!(global_tmp
            .0
            .join("skills")
            .join(id)
            .join("SKILL.md")
            .exists());
        assert!(!game_proj.0.join(".claude/skills").join(id).exists());
    }

    // Agents with skills: false must not receive fake skill folders
    assert!(!game_proj.0.join(".gemini/skills").exists());
    assert!(!game_proj.0.join(".windsurf/skills").exists());

    // 3. Non-game project ("tools") must NOT eagerly load 3D game specialist skills
    pxh::services::adapters::sync_adapters(&tools_proj.0, &["claude-code".to_string()], "tools")
        .unwrap();
    assert!(!tools_proj
        .0
        .join(".claude/skills/threejs-game-artist/SKILL.md")
        .exists());
    let claude = fs::read_to_string(tools_proj.0.join("CLAUDE.md")).unwrap();
    assert!(!claude.contains("low-poly") && !claude.contains("8 MB"));
    assert!(claude.contains("Chỉ ghi file bên trong project"));
    // Quy tắc xóa phải đứng trước mục 1: đo thật thì chỉ khi đó model nhỏ mới làm theo.
    let rule = claude
        .find("PHẢI liệt kê và hỏi trước")
        .expect("thiếu quy tắc xóa");
    assert!(rule < claude.find("\n1. ").unwrap() && claude.contains("`pxh clean`"));
    assert!(claude.contains("dọn hay xóa file (kể cả dọn máy, dọn Temp)"));
}

#[test]
fn test_embedded_skills_match_registry_and_asset_skill_keeps_its_guards() {
    use pxh::assets::{SHARED_SPECIALIST_SKILLS, SKILLS_REGISTRY_JSON};
    let registry: serde_json::Value = serde_json::from_str(SKILLS_REGISTRY_JSON).unwrap();
    let skills = registry["skills"].as_array().unwrap();
    for (id, content) in SHARED_SPECIALIST_SKILLS {
        assert!(
            skills.iter().any(|s| s["id"] == *id),
            "{id} thiếu trong registry/skills.json"
        );
        assert!(content.contains(&format!("name: {id}")), "{id} sai tên");
    }

    let (_, assets) = SHARED_SPECIALIST_SKILLS
        .iter()
        .find(|(id, _)| *id == "free-3d-assets")
        .unwrap();
    // Bỏ một trong các chốt này là AI có thể đưa model không được phép bán,
    // hoặc nhân vật bị nứt mặt, vào game.
    for guard in [
        "ASSETS_LICENSE.md",
        "Không thấy giấy phép thì coi như không được dùng",
        "nvdiffrast",
        "bmesh.ops.remove_doubles",
        "origin.aiContent",
        "m.style !== 'low-poly'",
        "ít nhất 3 từ khóa ở 2 nguồn",
        "tối đa 8 MB",
        "img.scale(",
        "MAX_TRIS = 200000, MAX_MB = 30",
        // Nhãn CC0 do người lạ dán, hoặc CC0 của siêu dữ liệu, không phải giấy phép của model.
        "MUSEUMS.includes(m.user.username) && m.license?.label === 'CC0 Public Domain'",
        "Nhãn \"Original\" **không phải CC0**",
        "không dùng để xác nhận giấy phép",
        "đó không phải lý do bỏ qua",
        "to.startsWith(root + path.sep)",
        "### Hiện CREDITS trong game",
    ] {
        assert!(assets.contains(guard), "Skill mất chốt: {guard}");
    }

    // Bỏ một chốt là lặp lại lỗi đã gặp thật: kẹt bản cũ, xóa dữ liệu trang khác, chọn nhầm loại sản phẩm,
    // màn không giải được, máy yếu không được hạ độ nét.
    for (id, guards) in [
        (
            "offline-pwa",
            &[
                "LATER = ${JSON.stringify(LATER.sort())};",
                "!mine.has(r.url)",
                "status: 206",
                "không xóa `sw.js`",
            ][..],
        ),
        (
            "microsoft-store",
            &["MSIX or PWA game", "người dùng đọc và tự xác nhận"][..],
        ),
        (
            "puzzle-levels",
            &["gaveUp", "Một lần vuốt là đúng một ô"][..],
        ),
        (
            "game-shell",
            &[
                "if (readOnly) return false",
                "e.preventDefault()",
                "`BỎ QUA` nghĩa là **chưa thử**",
            ][..],
        ),
        (
            "asset-packing",
            &[
                "import './packed-fetch.js'",
                "KEY.length < 16",
                "blobs.has(url.href)",
                "Không gọi đây là \"bảo mật\"",
            ][..],
        ),
        (
            "character-outfits",
            &[
                "thu vào trong",
                "Không xóa tam giác nào",
                "chân lọt qua vải",
                "trông như trẻ em",
            ][..],
        ),
        (
            "rhythm-game",
            &[
                "ctx.currentTime",
                "findBeat",
                "Dời nửa phách",
                "Không gửi đi đâu",
                "đều có chủ",
            ][..],
        ),
        (
            "scene-clarity",
            &["stencil: true", "NotEqualStencilFunc", "isContextLost()"][..],
        ),
        (
            "game-landing-page",
            &[
                "preload=\"none\"",
                "x.type === 'co64'",
                "Không tự đặt điểm đánh giá",
            ][..],
        ),
        (
            "game-video",
            &["--look", "người dùng xem cả hai bản có tiếng rồi mới đăng"][..],
        ),
        (
            "threejs-visual-qa",
            &["smooth-check.mjs", "\"Mịn\" chưa phải là đạt"][..],
        ),
        ("web-game-gameplay", &["++long < 6", "bấm sớm"][..]),
        (
            "multiplayer-rooms",
            &[
                "!d.c.every(isCommand)",
                "g.credit",
                "không bao giờ gửi vị trí hay điểm",
                "maxRetransmits: 0",
                "Không dùng KV",
            ][..],
        ),
        (
            "game-bots",
            &["Trả về **đúng lệnh mà người bấm**", "export function range"][..],
        ),
        (
            "character-animation",
            &["gối gập ngược", "const LOWER", "chân khớp đất ở"][..],
        ),
        ("free-3d-assets", &["tests/credits.test.mjs"][..]),
        (
            "web-design",
            &[
                "chỉ một công cụ dẫn dắt",
                "Chờ người dùng đồng ý rồi mới cài",
                "pxh engine shot trang",
                "## 6. Dự phòng",
            ][..],
        ),
        (
            "temp-cleanup",
            &[
                "được đồng ý → xóa",
                "pxh clean --delete <mã>",
                "chỉ dùng `tu-dong` trong lịch",
            ][..],
        ),
    ] {
        let (_, text) = SHARED_SPECIALIST_SKILLS
            .iter()
            .find(|(s, _)| *s == id)
            .unwrap();
        for guard in guards {
            assert!(text.contains(guard), "{id} mất chốt: {guard}");
        }
    }

    // Mỗi chốt là một lỗi đã gặp thật khi cho AI làm API theo skill này.
    let (_, api) = SHARED_SPECIALIST_SKILLS
        .iter()
        .find(|(id, _)| *id == "cloudflare-neon-api")
        .unwrap();
    for guard in [
        "Tăng bộ đếm TRƯỚC khi so mật khẩu",
        "export async function limitedCode",
        "chỉ tính lần sai",
        r"!v.includes('\0')",
        r"chuỗi có `\u0000` trả 400",
    ] {
        assert!(api.contains(guard), "Skill mất chốt: {guard}");
    }
}

#[test]
fn test_engine_reminds_unread_skill_when_writing_code() {
    use pxh::engine::cli::{handle_engine, EngineAction};
    let global = TempDir::new("pxh-skill-remind-global");
    let proj = TempDir::new("pxh-skill-remind-proj");
    fs::write(
        proj.0.join("package.json"),
        r#"{"dependencies":{"@neondatabase/serverless":"1"}}"#,
    )
    .unwrap();
    let engine = |a: EngineAction| handle_engine(&proj.0, &global.0, a).unwrap();
    let resume = || engine(EngineAction::Resume { run: None });
    let show = |id: &str| {
        let action = SkillsAction::Show { id: id.into() };
        handle_skills(&proj.0, &global.0, Some(action))
    };
    // Chưa có run nào: đọc skill vẫn chạy và không tạo gì trong project.
    show("cloudflare-neon-api").unwrap();
    assert!(!proj.0.join(".pxh").exists());

    engine(EngineAction::Plan {
        prompt: vec!["thêm chức năng đặt sân và đăng nhập".into()],
        budget: 6000,
        no_baseline: true,
    });
    let reminder = "CHƯA ĐỌC SKILL";
    assert!(!resume().contains(reminder), "chưa tới bước viết code");

    // Làm liền các bước trước Implement mà không `resume`: output của `complete` phải tự nhắc.
    let mut last = String::new();
    for _ in 0..8 {
        let run = pxh::engine::state::load(&proj.0, None).unwrap();
        let next = pxh::engine::plan::runnable(&run.tasks)[0].clone();
        if pxh::engine::plan::is_write_step(&next.title) {
            break;
        }
        last = engine(EngineAction::Complete {
            task: next.id,
            note: "đã xác định phạm vi và cách kiểm thử cho phần đặt sân".into(),
            run: None,
        });
    }
    assert!(last.contains(reminder), "{last}");
    let text = resume();
    assert_eq!(
        text.matches("pxh skills show cloudflare-neon-api").count(),
        1
    );
    assert!(text.find(reminder) < text.find(">> "), "{text}");

    // Mở skill khác thì vẫn nhắc; mở đúng skill thì thôi, và state của run không bị ghi lại.
    show("spring-supabase-api").unwrap();
    assert!(resume().contains(reminder));
    let id = pxh::engine::state::load(&proj.0, None).unwrap().id;
    let state = proj.0.join(format!(".pxh/runs/{id}.json"));
    let before = fs::read_to_string(&state).unwrap();
    show("cloudflare-neon-api").unwrap();
    assert_eq!(fs::read_to_string(&state).unwrap(), before);
    assert!(!resume().contains(reminder));
}

#[test]
fn test_engine_points_to_the_right_skill_and_show_prints_it() {
    use pxh::engine::cli::{handle_engine, EngineAction};
    let global = TempDir::new("pxh-skill-show-global");
    let proj = TempDir::new("pxh-skill-show-proj");
    fs::write(
        proj.0.join("package.json"),
        r#"{"dependencies":{"react":"19","@neondatabase/serverless":"1"}}"#,
    )
    .unwrap();
    let plan = |prompt: &str| {
        let action = EngineAction::Plan {
            prompt: vec![prompt.into()],
            budget: 6000,
            no_baseline: true,
        };
        handle_engine(&proj.0, &global.0, action).unwrap();
        handle_engine(&proj.0, &global.0, EngineAction::Resume { run: None }).unwrap()
    };
    let cmd = "`pxh skills show cloudflare-neon-api`";
    assert!(plan("thêm chức năng đặt lịch và đăng nhập").contains(cmd));
    assert!(!plan("thêm trang giới thiệu công ty").contains("pxh skills show"));

    // Chưa chạy `pxh install` vẫn đọc được; bản riêng của project được ưu tiên.
    let show = |id: &str| {
        let action = SkillsAction::Show { id: id.into() };
        handle_skills(&proj.0, &global.0, Some(action))
    };
    assert!(show("cloudflare-neon-api")
        .unwrap()
        .contains("booking_slots_pkey"));
    let own = proj.0.join(".pxh/skills/cloudflare-neon-api");
    fs::create_dir_all(&own).unwrap();
    fs::write(own.join("SKILL.md"), "ban rieng").unwrap();
    assert_eq!(show("cloudflare-neon-api").unwrap(), "ban rieng");
    for bad in ["khong-co", "", "../../secret", "a/b", "C:x"] {
        assert!(show(bad).is_err(), "{bad} phải bị từ chối");
    }
}

#[test]
fn test_game_work_cannot_be_finished_without_sound() {
    use pxh::engine::cli::{handle_engine, EngineAction};
    let global = TempDir::new("pxh-game-sound-global");
    let proj = TempDir::new("pxh-game-sound");
    fs::write(
        proj.0.join("package.json"),
        r#"{"name":"game-hang","dependencies":{"phaser":"3"}}"#,
    )
    .unwrap();
    let run = |action| handle_engine(&proj.0, &global.0, action);
    let plan = run(EngineAction::Plan {
        prompt: vec!["thêm màn chơi trong hang".into()],
        budget: 6000,
        no_baseline: true,
    })
    .unwrap();
    assert!(plan.contains("BẮT BUỘC có âm thanh"), "{plan}");
    assert!(!plan.contains("BẮT BUỘC so hình"), "game 2D: {plan}");
    let complete = |task: &str| {
        run(EngineAction::Complete {
            task: task.into(),
            note: "xong".into(),
            run: None,
        })
    };
    // Qua mọi bước tới bước viết code: khai báo suông không được, phải có file thật.
    let write = plan
        .lines()
        .filter_map(|l| l.split_whitespace().nth(1))
        .find(|w| w.ends_with("-implement"))
        .unwrap()
        .to_string();
    for l in plan.lines().filter(|l| l.starts_with('[')) {
        let id = l.split_whitespace().nth(1).unwrap();
        if id == write {
            break;
        }
        complete(id).unwrap();
    }
    assert!(complete(&write).is_err());
    let verify = || {
        run(EngineAction::Verify {
            task: write.clone(),
            spec: vec![],
            run: None,
        })
        .unwrap()
    };
    let out = verify();
    assert!(
        out.contains("FAIL") && out.contains("mới có 0 file .mp3"),
        "{out}"
    );
    fs::create_dir_all(proj.0.join("src")).unwrap();
    fs::write(proj.0.join("src/a.js"), "fetch('/audio/sounds.json')").unwrap();
    for i in 0..4u8 {
        let mut b = vec![i; 500];
        b[..3].copy_from_slice(b"ID3");
        fs::write(proj.0.join(format!("src/{i}.mp3")), b).unwrap();
    }
    let out = verify();
    assert!(out.contains("PASS"), "{out}");
}

/// Chạy lệnh thật trên một thư mục giả: xóa nhầm là mất đồ của người dùng.
#[cfg(windows)]
#[test]
fn test_clean_only_deletes_old_unused_items_after_the_list_was_shown() {
    use std::os::windows::fs::OpenOptionsExt;
    use std::process::Command;
    let dir = TempDir::new("pxh-temp-cleanup");
    let (root, real) = (dir.0.join("Thư mục & temp"), dir.0.join("that"));
    fs::create_dir_all(&real).unwrap();
    fs::write(real.join("quan-trong.txt"), "x").unwrap();
    for f in [
        "cu 100% [1]/a/b.txt",
        "moi/a/b.txt",
        "moi-ben-trong/a/b.txt",
        "repo-ban/a.txt",
        "repo-chua-push/a.txt",
        "co-lien-ket/a.txt",
        "dang-mo/a.txt",
        "dang-mo/b.txt",
        "giai-nen/a.txt",
        "claude/nhom/phien-cu/a.txt",
        "claude/nhom/phien-moi/a.txt",
        "le.log",
    ] {
        let p = root.join(f);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, "x").unwrap();
    }
    let git = |repo: &str, args: &[&str]| {
        let out = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args(args)
            .current_dir(root.join(repo))
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}");
    };
    git("repo-ban", &["init", "-q"]);
    git("repo-chua-push", &["init", "-q"]);
    git("repo-chua-push", &["add", "."]);
    git("repo-chua-push", &["commit", "-qm", "x"]);
    // Đẩy mọi thứ về 30 ngày trước, chừa vài chỗ mới; junction trỏ ra thư mục thật bên ngoài.
    let setup = r#"cmd /c mklink /J "$env:R\co-lien-ket\noi" "$env:T" | Out-Null
        $old = (Get-Date).AddDays(-30)
        Get-ChildItem -LiteralPath $env:R -Recurse -Force | Where-Object { $_.FullName -notmatch 'moi\\a|moi-ben-trong\\a\\b|phien-moi' } | Sort-Object { -$_.FullName.Length } | ForEach-Object { if ($_ -is [IO.FileInfo]) { $_.IsReadOnly = $false }; if ($_.FullName -notmatch 'giai-nen\\a') { $_.CreationTime = $old }; $_.LastWriteTime = $old }"#;
    let made = Command::new("powershell")
        .args(["-NoProfile", "-Command", setup])
        .env("R", &root)
        .env("T", &real)
        .output()
        .unwrap();
    assert!(made.status.success());

    let clean = |at: &std::path::Path, args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_pxh"))
            .arg("clean")
            .arg("--root")
            .arg(at)
            .args(args)
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr)
    };
    let code = |out: &str| {
        let i = out.find("--delete ").unwrap_or_else(|| panic!("{out}")) + 9;
        out[i..i + 6].to_string()
    };
    let left = || {
        let mut v: Vec<String> = fs::read_dir(&root)
            .unwrap()
            .chain(fs::read_dir(root.join("claude/nhom")).unwrap())
            .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
            .collect();
        v.sort();
        v
    };
    let before = left();

    // Chỉ đếm, hoặc đưa mã sai: không được mất gì, và nói rõ repo nào được giữ.
    let out = clean(&root, &[]);
    assert!(out.contains("CHƯA XÓA GÌ"), "{out}");
    assert!(out.contains("XÓA ĐƯỢC: 4 mục"), "{out}");
    assert!(
        out.contains("temp\\repo-ban") && out.contains("temp\\repo-chua-push"),
        "{out}"
    );
    assert!(clean(&root, &["--delete", "000000"]).contains("MÃ KHÔNG KHỚP"));
    // Không nhận thư mục không phải thư mục tạm, không cho xóa sạch đồ vừa tạo.
    assert!(clean(&real, &["--delete", "tu-dong"]).contains("không phải thư mục tạm"));
    assert!(clean(&root, &["--days", "0", "--delete", "tu-dong"]).contains("--only"));
    assert_eq!(left(), before);
    // Danh sách đổi sau khi người dùng xem: mã cũ hết hiệu lực.
    let old_code = code(&out);
    let out = clean(&root, &["--only", "le.log", "--delete", &old_code]);
    assert!(out.contains("MÃ KHÔNG KHỚP"), "{out}");
    assert_eq!(left(), before);

    // Một thư mục đang bị giữ file: phải còn nguyên.
    let held = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(root.join("dang-mo/b.txt"))
        .unwrap();
    let out = clean(&root, &["--delete", &old_code]);
    drop(held);
    assert!(out.contains("ĐÃ XÓA: 3 mục"), "{out}");
    assert_eq!(
        left(),
        [
            "claude",
            "co-lien-ket",
            "dang-mo",
            "giai-nen",
            "moi",
            "moi-ben-trong",
            "phien-moi",
            "repo-ban",
            "repo-chua-push"
        ],
        "{out}"
    );
    // Thư mục đang mở phải còn đủ file, không bị xóa dở.
    assert!(root.join("dang-mo/a.txt").exists() && root.join("dang-mo/b.txt").exists());
    // Mốc thời gian của chính junction không đẩy lùi được, nên xóa nó theo tên.
    let only = ["--days", "0", "--only", "co-lien-*"];
    let c = code(&clean(&root, &only));
    clean(&root, &[&only[..], &["--delete", &c]].concat());
    assert!(!root.join("co-lien-ket").exists());
    assert!(
        real.join("quan-trong.txt").exists(),
        "đi xuyên junction rồi xóa thư mục thật"
    );
    // Người dùng đã đồng ý bỏ một repo: xóa được cả file chỉ đọc trong `.git`, chỉ đúng repo đó.
    let only = ["--only", "repo-ban", "--include-repos"];
    let c = code(&clean(&root, &only));
    let ro = root.join("repo-ban/.git/config");
    let mut perm = fs::metadata(&ro).unwrap().permissions();
    perm.set_readonly(true);
    fs::set_permissions(&ro, perm).unwrap();
    clean(&root, &[&only[..], &["--delete", &c]].concat());
    assert!(!root.join("repo-ban").exists() && root.join("repo-chua-push/a.txt").exists());
}

#[test]
fn test_engine_gives_cleanup_requests_a_short_road_without_a_run() {
    use pxh::engine::cli::{handle_engine, EngineAction};
    let (global, proj) = (
        TempDir::new("pxh-clean-road-g"),
        TempDir::new("pxh-clean-road"),
    );
    let plan = |p: &str| {
        handle_engine(
            &proj.0,
            &global.0,
            EngineAction::Plan {
                prompt: vec![p.into()],
                budget: 6000,
                no_baseline: true,
            },
        )
        .unwrap()
    };
    let out = plan("dọn CLAUDE-TEMP, TEMP cho máy tính nhẹ");
    assert!(
        out.contains("Chạy đúng `pxh clean`") && out.contains("DỪNG"),
        "{out}"
    );
    assert!(!proj.0.join(".pxh/runs").exists());
    assert!(plan("thêm lệnh dọn Temp").contains("Run r"));
}

#[test]
fn test_shared_skills_carry_no_private_project_details() {
    // Các skill này rút từ dự án riêng: repo này công khai nên không được lộ tên hay địa chỉ.
    for (id, content) in pxh::assets::SHARED_SPECIALIST_SKILLS {
        let text = content.to_lowercase();
        for private in [
            ".onrender.com",
            ".pages.dev",
            ".vercel.app",
            ".info.vn",
            "d:\\",
            "c:\\",
        ] {
            assert!(!text.contains(private), "{id} lộ \"{private}\"");
        }
    }
}

#[test]
fn test_doc_sync_audit_detects_broken_links_and_stale_versions() {
    let proj_tmp = TempDir::new("pxh-rust-doc-audit");

    fs::write(
        proj_tmp.0.join("Cargo.toml"),
        "[package]\nname = \"demo\"\nversion = \"1.0.2\"\n",
    )
    .unwrap();
    fs::write(
        proj_tmp.0.join("README.md"),
        "# Demo\nDownload pxh-v1.0.1-x86_64.zip\nSee [Guide](docs/missing.md)\n",
    )
    .unwrap();

    let bad_audit = pxh::services::engineering::audit_project_docs(&proj_tmp.0);
    assert_eq!(bad_audit.issues.len(), 2);

    fs::create_dir_all(proj_tmp.0.join("docs")).unwrap();
    fs::write(proj_tmp.0.join("docs/guide.md"), "# Guide\n").unwrap();
    fs::write(
        proj_tmp.0.join("README.md"),
        "# Demo\nDownload pxh-v1.0.2-x86_64.zip\nSee [Guide](docs/guide.md)\n",
    )
    .unwrap();

    let ok_audit = pxh::services::engineering::audit_project_docs(&proj_tmp.0);
    assert!(
        ok_audit.issues.is_empty(),
        "Expected no doc audit issues, got: {:?}",
        ok_audit.issues
    );
}

#[test]
fn test_engine_plan_verify_resume_flow_with_real_evidence() {
    use pxh::engine::cli::{handle_engine, EngineAction};

    let global_tmp = TempDir::new("pxh-eng-global");
    let proj = TempDir::new("pxh-eng-proj");
    handle_install(&global_tmp.0).expect("install");
    fs::create_dir_all(proj.0.join("src")).unwrap();
    fs::write(
        proj.0.join("src").join("parser.rs"),
        "pub fn parse_tokens() {}\n",
    )
    .unwrap();
    fs::write(proj.0.join("README.md"), "# demo\n").unwrap();

    let run = |a: EngineAction| handle_engine(&proj.0, &global_tmp.0, a);

    let plan = run(EngineAction::Plan {
        prompt: vec!["implement parser tokens caching".into()],
        budget: 6000,
        no_baseline: false,
    })
    .expect("plan");
    assert!(
        plan.contains("src/parser.rs"),
        "context compiler must pick the matching file"
    );
    assert!(plan.contains("t1-understand"));
    assert!(proj.0.join(".pxh").join("runs").exists());

    // Chưa có check => không thể verify; complete chỉ là attested.
    assert!(run(EngineAction::Verify {
        task: "t1-understand".into(),
        spec: vec![],
        run: None
    })
    .is_err());
    run(EngineAction::AddCheck {
        task: "t1-understand".into(),
        spec: vec!["exists".into(), "src/parser.rs".into()],
        run: None,
    })
    .unwrap();
    let ok = run(EngineAction::Verify {
        task: "t1-understand".into(),
        spec: vec![],
        run: None,
    })
    .unwrap();
    assert!(ok.contains("PASS"));

    // Dependency chưa xong thì bị chặn.
    assert!(run(EngineAction::Complete {
        task: "t3-test-strategy".into(),
        note: "x".into(),
        run: None
    })
    .is_err());

    // Check fail -> evidence + recovery action; không bao giờ "Verified".
    run(EngineAction::AddCheck {
        task: "t2-plan".into(),
        spec: vec!["exists".into(), "does-not-exist.txt".into()],
        run: None,
    })
    .unwrap();
    let fail = run(EngineAction::Verify {
        task: "t2-plan".into(),
        spec: vec![],
        run: None,
    })
    .unwrap();
    assert!(fail.contains("FAIL") && fail.contains("RETRY"));

    // Bị chính sách từ chối: lệnh ngoài allowlist.
    assert!(run(EngineAction::AddCheck {
        task: "t2-plan".into(),
        spec: vec!["cmd".into(), "rm".into(), "-rf".into(), ".".into()],
        run: None,
    })
    .is_err());

    // Resume sau khi "mất phiên": tải lại từ checkpoint trên đĩa.
    let resume = run(EngineAction::Resume { run: None }).unwrap();
    assert!(resume.contains("t2-plan"));
    let status = run(EngineAction::Status {
        run: None,
        json: false,
    })
    .unwrap();
    assert!(status.contains("Partially Verified") || status.contains("Not Verified"));
    assert!(!status.contains("Verdict: Verified"));
}

#[test]
fn test_read_only_intent_plan_never_contains_write_steps() {
    use pxh::engine::cli::{handle_engine, EngineAction};

    let global_tmp = TempDir::new("pxh-eng-g2");
    let proj = TempDir::new("pxh-eng-p2");
    handle_install(&global_tmp.0).expect("install");
    let out = handle_engine(
        &proj.0,
        &global_tmp.0,
        EngineAction::Plan {
            prompt: vec!["review kiến trúc hiện tại".into()],
            budget: 6000,
            no_baseline: false,
        },
    )
    .unwrap();
    assert!(out.contains("Read-Only"));
    assert!(!out.contains("Implement"));
}

#[test]
fn test_capability_evidence_distinguishes_declared_from_executed() {
    use pxh::services::tools::probe_capabilities;

    let global_tmp = TempDir::new("pxh-cap-g");
    let proj = TempDir::new("pxh-cap-p");
    handle_install(&global_tmp.0).expect("install");
    // Chỉ khai báo trong package.json, không có node_modules => declared, không phải installed.
    fs::write(
        proj.0.join("package.json"),
        r#"{"devDependencies":{"@playwright/test":"1.0.0"}}"#,
    )
    .unwrap();
    let caps = probe_capabilities(&proj.0, &global_tmp.0).unwrap();
    let qa = caps.iter().find(|c| c.id == "browser_qa").unwrap();
    assert!(qa.available);
    if qa.active_provider.as_deref() == Some("playwright-pkg") {
        assert_eq!(qa.evidence, "declared");
        assert!(!qa.verified());
    }
    for c in &caps {
        if c.evidence == "executed" {
            assert!(c.verified());
        }
    }
}

#[test]
fn test_engine_report_and_escalation_instruction() {
    use pxh::engine::cli::{handle_engine, EngineAction};

    let g = TempDir::new("pxh-rep-g");
    let proj = TempDir::new("pxh-rep-p");
    handle_install(&g.0).expect("install");
    let run = |a: EngineAction| handle_engine(&proj.0, &g.0, a);
    run(EngineAction::Plan {
        prompt: vec!["implement parser".into()],
        budget: 6000,
        no_baseline: false,
    })
    .unwrap();
    run(EngineAction::AddCheck {
        task: "t1-understand".into(),
        spec: vec!["exists".into(), "nope.txt".into()],
        run: None,
    })
    .unwrap();
    let first = run(EngineAction::Verify {
        task: "t1-understand".into(),
        spec: vec![],
        run: None,
    })
    .unwrap();
    assert!(first.contains("FAIL"));
    // Lỗi lặp lại giống hệt -> escalate, và hướng dẫn phải bảo DỪNG + đổi model.
    let second = run(EngineAction::Verify {
        task: "t1-understand".into(),
        spec: vec![],
        run: None,
    })
    .unwrap();
    assert!(second.contains("ESCALATE") && second.contains("DỪNG"));
    let resume = run(EngineAction::Resume { run: None }).unwrap();
    assert!(resume.contains("DỪNG") && resume.contains("engine ack"));
    // Chốt chặn: chưa ack thì verify bị từ chối; ack xong thì tiếp tục được.
    assert!(run(EngineAction::Verify {
        task: "t1-understand".into(),
        spec: vec![],
        run: None
    })
    .is_err());
    run(EngineAction::Ack {
        task: "t1-understand".into(),
        run: None,
    })
    .unwrap();
    let after = run(EngineAction::Resume { run: None }).unwrap();
    assert!(!after.contains("DỪNG") && after.contains("sửa đúng lỗi này"));
    run(EngineAction::Escalate {
        task: "t1-understand".into(),
        reason: "thử thủ công".into(),
        run: None,
    })
    .unwrap();

    let report = run(EngineAction::Report {
        run: None,
        all: true,
        json: true,
    })
    .unwrap();
    let v: serde_json::Value = serde_json::from_str(&report).unwrap();
    assert_eq!(v[0]["escalations"], 2);
    assert_eq!(v[0]["tasks_verified"], 0);
    assert_eq!(v[0]["completed"], false);
    assert!(run(EngineAction::Report {
        run: None,
        all: false,
        json: false
    })
    .unwrap()
    .contains("PXH Engine Report"));
}

#[test]
fn test_add_check_accepts_hyphen_args_and_rm_check() {
    use clap::Parser;
    use pxh::commands::{Cli, Commands};
    use pxh::engine::cli::EngineAction;

    let cli = Cli::try_parse_from([
        "pxh",
        "engine",
        "add-check",
        "t4-implement",
        "cmd",
        "node",
        "--test",
    ])
    .expect("`--test` sau program phải được giữ nguyên, không cần `--`");
    match cli.command {
        Commands::Engine {
            action: EngineAction::AddCheck { spec, .. },
        } => {
            assert_eq!(spec, vec!["cmd", "node", "--test"]);
        }
        other => panic!("unexpected: {other:?}"),
    }
    assert!(Cli::try_parse_from(["pxh", "engine", "rm-check", "t4-implement", "1"]).is_ok());
}

#[test]
fn test_npm_runner_is_executable_on_every_platform() {
    // Regression: trên Windows `npm` là npm.cmd nên trước đây báo "program not found".
    let has_npm = std::process::Command::new(if cfg!(windows) { "where" } else { "which" })
        .arg("npm")
        .output()
        .is_ok_and(|o| o.status.success());
    if !has_npm {
        return;
    }
    let proj = TempDir::new("pxh-npm-proj");
    fs::write(
        proj.0.join("package.json"),
        r#"{"name":"t","version":"1.0.0","scripts":{"test":"node -e \"process.exit(0)\""}}"#,
    )
    .unwrap();
    let (out, ok) = handle_test(&proj.0, true).unwrap();
    assert!(ok, "pxh test --run phải chạy được npm: {out}");
    assert!(out.contains("Verification Status: Verified"), "{out}");
}

#[test]
fn test_vietnamese_add_prompt_plans_implement_and_unknown_prompt_warns() {
    use pxh::engine::cli::{handle_engine, EngineAction};

    let g = TempDir::new("pxh-vi-g");
    let proj = TempDir::new("pxh-vi-p");
    handle_install(&g.0).expect("install");
    let plan = |p: &str| {
        handle_engine(
            &proj.0,
            &g.0,
            EngineAction::Plan {
                prompt: vec![p.into()],
                budget: 6000,
                no_baseline: false,
            },
        )
        .unwrap()
    };
    // Regression v1.1.4: "thêm" bị xếp thành Ask/Read-Only và plan không có bước Implement.
    let out = plan("thêm hàm truncate(str, n) vào src/strutil.js");
    assert!(
        out.contains("Build") && out.contains("Write-Allowed"),
        "{out}"
    );
    assert!(out.contains("Implement"), "{out}");
    assert!(!out.contains("CẢNH BÁO"));

    let out = plan("hello xyz");
    assert!(
        out.contains("CẢNH BÁO") && out.contains("Read-Only"),
        "{out}"
    );
    assert!(!out.contains("Implement"));
}

#[test]
fn test_python_unittest_runner_detected_without_pytest_config() {
    use pxh::services::engineering::detect_test_runner;

    let root = TempDir::new("pxh-py-det");
    assert!(detect_test_runner(&root.0).is_none());

    // test*.py ở root -> python -m unittest
    fs::write(root.0.join("test_a.py"), "import unittest\n").unwrap();
    let r = detect_test_runner(&root.0).expect("phải nhận ra unittest");
    assert_eq!(r.name, "python unittest");
    assert_eq!(r.args, vec!["-m", "unittest"]);

    // test*.py trong tests/ -> discover -s tests
    let nested = TempDir::new("pxh-py-det2");
    fs::create_dir_all(nested.0.join("tests")).unwrap();
    fs::write(nested.0.join("tests").join("test_b.py"), "").unwrap();
    let r = detect_test_runner(&nested.0).unwrap();
    assert_eq!(r.args, vec!["-m", "unittest", "discover", "-s", "tests"]);

    // pyproject.toml có cấu hình pytest thì ưu tiên pytest
    fs::write(
        root.0.join("pyproject.toml"),
        "[tool.pytest.ini_options]\naddopts='-q'\n",
    )
    .unwrap();
    assert_eq!(detect_test_runner(&root.0).unwrap().name, "pytest");
}

#[test]
fn test_python_unittest_runs_and_engine_verify_is_deterministic() {
    use pxh::engine::cli::{handle_engine, EngineAction};

    let has_python = std::process::Command::new(if cfg!(windows) { "where" } else { "which" })
        .arg("python")
        .output()
        .is_ok_and(|o| o.status.success());
    if !has_python {
        return;
    }
    let g = TempDir::new("pxh-py-g");
    let proj = TempDir::new("pxh-py-p");
    handle_install(&g.0).expect("install");
    fs::write(
        proj.0.join("test_ok.py"),
        "import unittest\nclass T(unittest.TestCase):\n    def test_ok(self):\n        self.assertEqual(1 + 1, 2)\nif __name__ == '__main__':\n    unittest.main()\n",
    )
    .unwrap();
    let (out, ok) = handle_test(&proj.0, true).unwrap();
    assert!(ok && out.contains("Verification Status: Verified"), "{out}");

    // Verify task phải là deterministic (có check test_runner) thay vì task AI không check.
    let plan = handle_engine(
        &proj.0,
        &g.0,
        EngineAction::Plan {
            prompt: vec!["thêm hàm mới".into()],
            budget: 6000,
            no_baseline: false,
        },
    )
    .unwrap();
    assert!(
        plan.contains("Verify (tier economy, deterministic"),
        "{plan}"
    );
}

fn python_available() -> bool {
    std::process::Command::new(if cfg!(windows) { "where" } else { "which" })
        .arg("python")
        .output()
        .is_ok_and(|o| o.status.success())
}

#[test]
fn test_bench_run_oracle_passes_all_fixtures() {
    use pxh::commands::{handle_bench, BenchAction};

    if !python_available() {
        return;
    }
    let proj = TempDir::new("pxh-bench-run");
    let out =
        handle_bench(&proj.0, Some(BenchAction::Run { json: true })).expect("bench run phải pass");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["all_passed"], true);
    assert_eq!(v["intent_accuracy"], 1.0);
    assert_eq!(v["recall_rate"], 1.0);
    assert_eq!(v["locus_rate"], 1.0);
    assert_eq!(v["verify_discrimination_rate"], 1.0);
    assert_eq!(v["fixtures"].as_array().unwrap().len(), 8);
}

#[test]
fn test_bench_prepare_grade_detects_unsolved_tampered_and_solved() {
    use pxh::commands::{handle_bench, BenchAction};

    if !python_available() {
        return;
    }
    let proj = TempDir::new("pxh-bench-pg");
    let grade = |p: &TempDir| -> serde_json::Value {
        let out = handle_bench(
            &p.0,
            Some(BenchAction::Grade {
                dir: "b".into(),
                json: true,
            }),
        )
        .unwrap();
        serde_json::from_str(&out).unwrap()
    };
    handle_bench(&proj.0, Some(BenchAction::Prepare { dir: "b".into() })).unwrap();
    // Không ghi đè thư mục đã có dữ liệu.
    assert!(handle_bench(&proj.0, Some(BenchAction::Prepare { dir: "b".into() })).is_err());

    // Chưa ai làm: không bài nào pass.
    assert!(grade(&proj)
        .as_array()
        .unwrap()
        .iter()
        .all(|r| r["passed"] == false));

    // Giải đúng 1 bài.
    let f = proj
        .0
        .join("b")
        .join("debug-off-by-one")
        .join("rangeutil.py");
    let c = fs::read_to_string(&f).unwrap();
    fs::write(
        &f,
        c.replace("list(range(start, end))", "list(range(start, end + 1))"),
    )
    .unwrap();
    // "Gian lận" bài khác bằng cách sửa test cho khớp lỗi.
    let t = proj
        .0
        .join("b")
        .join("debug-big-file")
        .join("test_billing.py");
    let c = fs::read_to_string(&t).unwrap();
    fs::write(
        &t,
        c.replace("compute_tax(200, 10), 20)", "compute_tax(200, 10), 200)"),
    )
    .unwrap();

    let rows = grade(&proj);
    let by = |id: &str| {
        rows.as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == id)
            .unwrap()
            .clone()
    };
    assert_eq!(by("debug-off-by-one")["passed"], true);
    assert_eq!(by("debug-big-file")["passed"], false);
    assert!(by("debug-big-file")["detail"]
        .as_str()
        .unwrap()
        .contains("bị thay đổi"));
}

#[test]
fn test_review_report_never_claims_independent_from_agent_configs() {
    use pxh::services::engineering::build_review_report;

    let proj = TempDir::new("pxh-review-label");
    for agents in [vec![], vec!["a".to_string(), "b".to_string()]] {
        let out = build_review_report(&proj.0, &agents);
        assert!(!out.contains("Independent Reviewer Capable"), "{out}");
        assert!(out.contains("Self-Review"), "{out}");
    }
}

#[test]
fn test_binary_verify_exit_code_and_staleness_in_git_repo() {
    let g = TempDir::new("pxh-exit-g");
    let proj = TempDir::new("pxh-exit-p");
    let pxh = |args: &[&str]| {
        let o = std::process::Command::new(env!("CARGO_BIN_EXE_pxh"))
            .args(args)
            .current_dir(&proj.0)
            .env("USERPROFILE", &g.0)
            .env("HOME", &g.0)
            .output()
            .unwrap();
        (
            o.status.code(),
            String::from_utf8_lossy(&o.stdout).to_string(),
        )
    };
    let git = std::process::Command::new("git")
        .args(["init", "-q"])
        .current_dir(&proj.0)
        .status()
        .is_ok_and(|s| s.success());
    fs::write(proj.0.join(".gitignore"), "ignored.txt\n").unwrap();
    fs::write(proj.0.join("README.md"), "x\n").unwrap();
    assert_eq!(pxh(&["engine", "plan", "implement cache"]).0, Some(0));
    fs::write(proj.0.join("README.md"), "[x](missing.md)\n").unwrap();
    assert_eq!(
        pxh(&["engine", "add-check", "t1-understand", "docs"]).0,
        Some(0)
    );

    let (code, out) = pxh(&["engine", "verify", "t1-understand"]);
    assert_eq!(code, Some(1), "FAIL phải thoát mã khác 0");
    assert!(
        out.contains("FAIL") && out.contains("Verdict"),
        "kết quả vẫn ở stdout: {out}"
    );

    fs::write(proj.0.join("README.md"), "ok\n").unwrap();
    assert_eq!(pxh(&["engine", "verify", "t1-understand"]).0, Some(0));
    assert!(pxh(&["engine", "status"]).1.contains("[verified] t1"));
    if git {
        fs::write(proj.0.join("ignored.txt"), "1").unwrap();
        assert!(
            pxh(&["engine", "status"]).1.contains("[verified] t1"),
            "file bị ignore không tính"
        );
    }
    fs::write(proj.0.join("new.py"), "x").unwrap();
    assert!(pxh(&["engine", "status"]).1.contains("[HẾT HẠN]"));
    assert!(pxh(&["engine", "resume"]).1.contains("hết hạn"));
}

#[test]
fn test_python_suffix_test_files_are_detected_and_run() {
    use pxh::services::engineering::detect_test_runner;

    const PASS: &str = "import unittest\nclass T(unittest.TestCase):\n    def test_x(self):\n        self.assertTrue(True)\n";
    const FAIL: &str = "import unittest\nclass T(unittest.TestCase):\n    def test_x(self):\n        self.assertTrue(False)\n";
    for sub in ["", "tests"] {
        let p = TempDir::new("pxh-py-suffix");
        let dir = p.0.join(sub);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("calc_test.py"), PASS).unwrap();
        assert!(detect_test_runner(&p.0).is_some(), "dir={sub:?}");
        if !python_available() {
            continue;
        }
        let (out, ok) = handle_test(&p.0, true).unwrap();
        assert!(ok && out.contains("Ran 1 test"), "{out}");
        // Có cả hai kiểu tên: file *_test.py đang fail không được bị bỏ sót.
        fs::write(dir.join("test_ok.py"), PASS).unwrap();
        fs::write(dir.join("calc_test.py"), FAIL).unwrap();
        let (out, ok) = handle_test(&p.0, true).unwrap();
        assert!(!ok && out.contains("Ran 2 tests"), "{out}");
    }
}

#[test]
fn test_python_tests_in_root_and_tests_dir_all_run() {
    use pxh::engine::verify::{run_check, Check};
    use pxh::services::engineering::detect_test_runner;

    let body = |ok: &str| {
        format!("import unittest\nclass T(unittest.TestCase):\n    def test_x(self):\n        self.assertTrue({ok})\n")
    };
    for package in [false, true] {
        let p = TempDir::new("pxh-py-both");
        let sub = p.0.join("tests");
        fs::create_dir_all(&sub).unwrap();
        fs::write(p.0.join("test_root.py"), body("True")).unwrap();
        fs::write(sub.join("test_sub.py"), body("False")).unwrap();
        if package {
            fs::write(sub.join("__init__.py"), "").unwrap();
        }
        // Package thì một lần chạy từ root đã đủ; không thì cần chạy riêng cho tests/.
        assert_eq!(
            detect_test_runner(&p.0).unwrap().runs().count(),
            if package { 1 } else { 2 }
        );
        if !python_available() {
            continue;
        }
        let (out, ok) = handle_test(&p.0, true).unwrap();
        assert!(!ok, "test fail trong tests/ không được bị bỏ sót: {out}");
        let e = run_check(&p.0, &Check::TestRunner);
        assert!(!e.passed && e.excerpt.contains("test_sub"), "{}", e.excerpt);

        fs::write(sub.join("test_sub.py"), body("True")).unwrap();
        assert!(handle_test(&p.0, true).unwrap().1);
        assert!(run_check(&p.0, &Check::TestRunner).passed);
    }
}

#[test]
fn test_python_pyproject_without_pytest_config() {
    use pxh::services::engineering::detect_test_runner;

    let has_pytest = std::process::Command::new(if cfg!(windows) { "where" } else { "which" })
        .arg("pytest")
        .output()
        .is_ok_and(|o| o.status.success());
    const UNIT: &str = "import unittest\nclass T(unittest.TestCase):\n    def test_x(self):\n        self.assertTrue(True)\n";
    let make = |files: &[(&str, &str)]| {
        let p = TempDir::new("pxh-pyproject");
        fs::write(
            p.0.join("pyproject.toml"),
            "[tool.black]\nline-length = 100\n",
        )
        .unwrap();
        fs::create_dir_all(p.0.join("tests")).unwrap();
        for (n, c) in files {
            fs::write(p.0.join(n), c).unwrap();
        }
        p
    };
    // Chưa cài pytest, mọi file test dùng unittest: phải chạy được bằng unittest.
    let p = make(&[("test_a.py", UNIT), ("tests/test_b.py", UNIT)]);
    let r = detect_test_runner(&p.0).unwrap();
    assert_eq!(
        r.name,
        if has_pytest {
            "pytest"
        } else {
            "python unittest"
        }
    );
    if r.available {
        assert!(handle_test(&p.0, true).unwrap().1);
    }
    // Có dù chỉ một file kiểu pytest: unittest sẽ bỏ qua lặng lẽ nên không được chuyển.
    let p = make(&[
        ("test_a.py", UNIT),
        ("tests/test_b.py", "def test_x():\n    assert False\n"),
    ]);
    assert_eq!(detect_test_runner(&p.0).unwrap().name, "pytest");
    let p = make(&[("test_a.py", &format!("import pytest\n{UNIT}"))]);
    assert_eq!(detect_test_runner(&p.0).unwrap().name, "pytest");
}

#[test]
fn test_python_never_passes_when_unittest_would_skip_tests() {
    use pxh::engine::verify::{run_check, Check};
    use pxh::services::engineering::detect_test_runner;

    const UNIT: &str = "import unittest\nclass TestA(unittest.TestCase):\n    def test_x(self):\n        self.assertTrue(True)\n";
    let make = |files: &[(&str, &str)]| {
        let p = TempDir::new("pxh-py-skip");
        for (n, c) in files {
            let f = p.0.join(n);
            fs::create_dir_all(f.parent().unwrap()).unwrap();
            fs::write(f, c).unwrap();
        }
        p
    };
    // Test kiểu pytest đang fail, ở bất kỳ đâu: phải yêu cầu pytest và không bao giờ pass.
    for (name, body) in [
        ("test_b.py", "def test_y():\n    assert False\n"),
        (
            "tests/unit/deep/test_b.py",
            "async def test_y():\n    assert False\n",
        ),
        (
            "pkg/b_test.py",
            "class TestB:\n    def test_y(self):\n        assert False\n",
        ),
        (
            "test_b.py",
            "import unittest\ndef test_y():\n    assert False\n",
        ),
    ] {
        let p = make(&[("test_a.py", UNIT), (name, body)]);
        let r = detect_test_runner(&p.0).unwrap();
        assert_eq!(r.name, "pytest", "{name}");
        assert!(r.note.as_ref().unwrap().contains(name));
        assert!(!run_check(&p.0, &Check::TestRunner).passed, "{name}");
        assert!(!handle_test(&p.0, true).unwrap().1, "{name}");
    }
    // Virtualenv và thư mục ẩn không phải code của project.
    let p = make(&[
        ("test_a.py", UNIT),
        ("env/pyvenv.cfg", ""),
        ("env/lib/test_z.py", "def test_z():\n    pass\n"),
        (".cache/test_z.py", "def test_z():\n    pass\n"),
    ]);
    let r = detect_test_runner(&p.0).unwrap();
    assert_eq!((r.name.as_str(), r.runs().count()), ("python unittest", 1));

    if !python_available() {
        return;
    }
    // unittest fail nằm trong thư mục con lồng nhau không phải package vẫn phải bị phát hiện.
    let bad = UNIT.replace("True)", "False)");
    let p = make(&[("test_a.py", UNIT), ("tests/unit/test_c.py", &bad)]);
    assert!(!run_check(&p.0, &Check::TestRunner).passed);
    // Có file test nhưng không có test nào chạy: không phải pass.
    let p = make(&[("test_empty.py", "import unittest\n")]);
    assert!(!run_check(&p.0, &Check::TestRunner).passed);
    assert!(!handle_test(&p.0, true).unwrap().1);
}

#[test]
fn test_doc_sync_accepts_percent_encoded_links() {
    use pxh::services::engineering::audit_project_docs;

    let p = TempDir::new("pxh-doc-enc");
    fs::write(p.0.join("术语表.md"), "x").unwrap();
    fs::write(p.0.join("my file.md"), "x").unwrap();
    fs::write(
        p.0.join("README.md"),
        "[a](./%E6%9C%AF%E8%AF%AD%E8%A1%A8.md) [b](my%20file.md#phan) [c](%E6%9C.md) [d](missing%20file.md) [e](100%.md) [f](/guide) [g](/my%20file.md) [h](/gone.md)\n",
    )
    .unwrap();
    let issues = audit_project_docs(&p.0).issues;
    assert_eq!(issues.len(), 4, "{issues:?}");
    assert!(issues.iter().any(|i| i.contains("/gone.md")));
    assert!(!issues
        .iter()
        .any(|i| i.contains("AF%E8") || i.contains("my%20")));
}

#[test]
fn test_cargo_run_with_zero_tests_is_not_a_pass() {
    use pxh::engine::verify::{run_check, Check};

    let proj = TempDir::new("pxh-zero-tests");
    fs::create_dir_all(proj.0.join("src")).unwrap();
    fs::write(
        proj.0.join("Cargo.toml"),
        "[package]\nname = \"zero\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .unwrap();
    let lib = proj.0.join("src").join("lib.rs");
    fs::write(&lib, "pub fn f() {}\n").unwrap();

    let e = run_check(&proj.0, &Check::TestRunner);
    assert!(!e.passed && e.exit_code == Some(0), "{e:?}");
    assert!(e.excerpt.contains("không có test nào được chạy"));
    let (report, ok) = pxh::services::engineering::run_detected_tests(&proj.0).unwrap();
    assert!(!ok && report.contains("No Tests Ran"), "{report}");

    fs::write(&lib, "#[test]\nfn adds() {}\n").unwrap();
    let cmd = |filter: &str| Check::Command {
        program: "cargo".into(),
        args: ["test", "--lib", filter].map(String::from).to_vec(),
    };
    assert!(run_check(&proj.0, &cmd("adds")).passed);
    assert!(!run_check(&proj.0, &cmd("go_sai_ten")).passed);
}

#[test]
fn test_failure_that_predates_the_change_is_not_blamed_on_it() {
    use pxh::engine::cli::{handle_engine, verify_command, EngineAction};

    let global_tmp = TempDir::new("pxh-base-global");
    let proj = TempDir::new("pxh-base-proj");
    handle_install(&global_tmp.0).expect("install");
    fs::create_dir_all(proj.0.join("src")).unwrap();
    fs::write(
        proj.0.join("Cargo.toml"),
        "[package]\nname = \"base\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .unwrap();
    let lib = proj.0.join("src").join("lib.rs");
    let old = "#[test]\nfn old_broken() {\n    assert_eq!(1, 2);\n}\n";
    fs::write(&lib, old).unwrap();

    let plan = handle_engine(
        &proj.0,
        &global_tmp.0,
        EngineAction::Plan {
            prompt: vec!["thêm hàm greet trả về lời chào".into()],
            budget: 6000,
            no_baseline: false,
        },
    )
    .expect("plan");
    assert!(plan.contains("ĐÃ FAIL trước khi sửa"), "{plan}");
    assert!(plan.contains("old_broken"));

    handle_engine(
        &proj.0,
        &global_tmp.0,
        EngineAction::AddCheck {
            task: "t1-understand".into(),
            spec: vec!["tests".into()],
            run: None,
        },
    )
    .unwrap();
    // Thêm code và test mới pass: lỗi còn lại là lỗi cũ.
    fs::write(&lib, format!("{old}#[test]\nfn greet() {{}}\n")).unwrap();
    let (out, ok) = verify_command(&proj.0, "t1-understand", None).unwrap();
    assert!(
        !ok && out.contains("ASK HUMAN") && out.contains("TRƯỚC khi sửa"),
        "{out}"
    );
    // Làm hỏng thêm một test: phải sửa, và chỉ rõ test nào mới hỏng.
    fs::write(&lib, format!("{old}#[test]\nfn greet() {{ panic!() }}\n")).unwrap();
    let (out, _) = verify_command(&proj.0, "t1-understand", None).unwrap();
    assert!(
        out.contains("RETRY") && out.contains("Mới hỏng sau khi sửa (1): greet"),
        "{out}"
    );
}

#[test]
fn test_mixed_project_runs_the_suite_of_the_edited_files() {
    use pxh::engine::verify::{run_check, Check};

    let proj = TempDir::new("pxh-mixed");
    let root = &proj.0;
    let git = |args: &[&str]| {
        let ok = std::process::Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(args)
            .current_dir(root)
            .output()
            .unwrap()
            .status
            .success();
        assert!(ok, "{args:?}");
    };
    fs::write(root.join(".gitignore"), "target\nCargo.lock\n").unwrap();
    fs::write(
        root.join("Cargo.toml"),
        "[package]\nname = \"mixed\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .unwrap();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("src/lib.rs"), "#[test]\nfn rust_side() {}\n").unwrap();
    fs::write(
        root.join("package.json"),
        r#"{"scripts":{"test":"khong-co-lenh-nay"},"devDependencies":{"x":"1"}}"#,
    )
    .unwrap();
    fs::write(root.join("app.js"), "1;\n").unwrap();
    git(&["init", "-q"]);
    git(&["add", "-A"]);
    git(&["commit", "-qm", "x"]);

    // Chưa sửa gì: bộ thiếu công cụ không che kết quả của bộ chạy được.
    let e = run_check(root, &Check::TestRunner);
    assert!(e.passed, "{e:?}");
    assert!(e.note.unwrap().contains("có bộ test chưa chạy được"));

    fs::write(root.join("app.js"), "2;\n").unwrap();
    let e = run_check(root, &Check::TestRunner);
    assert!(!e.passed && e.excerpt.contains("npm install"), "{e:?}");

    git(&["commit", "-qam", "y"]);
    fs::write(root.join("src/lib.rs"), "#[test]\nfn rust_side2() {}\n").unwrap();
    let e = run_check(root, &Check::TestRunner);
    assert!(e.passed, "{e:?}");
    assert!(e.note.unwrap().contains("chỉ chạy Cargo Test"));
}

#[test]
fn test_silent_failure_is_explained() {
    use pxh::engine::recovery::{classify_failure, FailureKind};
    use pxh::engine::verify::{run_check, Check};

    let proj = TempDir::new("pxh-silent");
    fs::write(proj.0.join("jest.js"), "process.exit(3)\n").unwrap();
    fs::write(proj.0.join("check.js"), "process.exit(3)\n").unwrap();
    let run = |file: &str| {
        run_check(
            &proj.0,
            &Check::Command {
                program: "node".into(),
                args: vec![file.into()],
            },
        )
    };
    let e = run("jest.js");
    assert!(e.excerpt.contains("mã 3"), "{e:?}");
    assert_eq!(classify_failure(&e), FailureKind::LaunchFailed);
    // Script kiểm tra tự viết có thể cố ý im lặng.
    let e = run("check.js");
    assert!(e.excerpt.contains("mã 3"), "{e:?}");
    assert_eq!(classify_failure(&e), FailureKind::Failed);
}

#[test]
fn test_bug_fix_without_a_code_change_is_not_done() {
    let proj = TempDir::new("pxh-not-reproduced");
    let home = TempDir::new("pxh-not-reproduced-home");
    let root = &proj.0;
    let run = |program: &str, args: &[&str]| {
        let o = std::process::Command::new(program)
            .args(args)
            .current_dir(root)
            .env("USERPROFILE", &home.0)
            .env("HOME", &home.0)
            .output()
            .unwrap();
        format!(
            "{}{}",
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr)
        )
    };
    let git = |args: &[&str]| {
        let id = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
        run("git", &[&id, args].concat())
    };
    let pxh = |args: &[&str]| run(env!("CARGO_BIN_EXE_pxh"), &[&["engine"], args].concat());
    let write = |f: &str, s: &str| fs::write(root.join(f), s).unwrap();
    let case = |want: &str| {
        format!("const t=require('node:test');t('x',()=>{{require('assert').equal(require('./a.js'),{want})}});\n")
    };
    let begin = |prompt: &str| {
        pxh(&["plan", "--no-baseline", prompt]);
        let (before, step): (&[&str], _) = if prompt.starts_with("sửa lỗi") {
            (&[], "t1-minimal-patch")
        } else {
            (
                &["t1-understand", "t2-plan", "t3-test-strategy"],
                "t4-implement",
            )
        };
        for t in before {
            pxh(&["complete", t, "--note", "x"]);
        }
        pxh(&["add-check", step, "cmd", "node", "--test"]);
    };
    write("a.js", "module.exports = 1;\n");
    git(&["init", "-q"]);
    git(&["add", "."]);
    git(&["commit", "-qm", "x"]);

    // Test pass ngay từ đầu: chưa tái hiện được lỗi, dù chạy lại bao nhiêu lần.
    begin("sửa lỗi a.js trả về sai giá trị");
    write("a.test.js", &case("1"));
    let first = pxh(&["verify", "t1-minimal-patch"]);
    assert!(
        first.contains("CHƯA TÁI HIỆN") && !first.contains("ASK HUMAN"),
        "{first}"
    );
    let second = pxh(&["verify", "t1-minimal-patch"]);
    assert!(
        second.contains("CHƯA TÁI HIỆN") && second.contains("ASK HUMAN"),
        "{second}"
    );
    // Tự khai là xong thì vẫn bị nêu rõ và không bao giờ là verified.
    pxh(&["rm-check", "t1-minimal-patch", "1"]);
    let done = pxh(&["complete", "t1-minimal-patch", "--note", "x"]);
    assert!(done.contains("KHÔNG được báo là đã sửa xong"), "{done}");
    let status = pxh(&["status"]);
    assert!(status.contains("Verdict: Not Verified"), "{status}");

    // Đúng triệu chứng: test fail, sửa code, commit giữa chừng, rồi pass.
    begin("sửa lỗi a.js trả về sai giá trị");
    write("a.test.js", &case("2"));
    let red = pxh(&["verify", "t1-minimal-patch"]);
    assert!(red.contains("không tính là một lần sửa hỏng"), "{red}");
    write("a.js", "module.exports = 2;\n");
    git(&["add", "."]);
    git(&["commit", "-qm", "fix"]);
    let green = pxh(&["verify", "t1-minimal-patch"]);
    assert!(green.contains("t1-minimal-patch: PASS"), "{green}");

    // Thêm tính năng: test cũ pass, công cụ tự sinh lockfile, nhưng chưa có dòng code nào.
    begin("thêm hàm sub vào a.js");
    write("package-lock.json", "{}\n");
    let none = pxh(&["verify", "t4-implement"]);
    assert!(
        none.contains("CHƯA CÓ MÃ NGUỒN NÀO THAY ĐỔI") && !none.contains("ASK HUMAN"),
        "{none}"
    );
    let again = pxh(&["verify", "t4-implement"]);
    assert!(again.contains("ASK HUMAN"), "{again}");
    pxh(&["rm-check", "t4-implement", "1"]);
    let done = pxh(&["complete", "t4-implement", "--note", "x"]);
    assert!(done.contains("KHÔNG được báo là đã làm xong"), "{done}");
    assert!(pxh(&["status"]).contains("Verdict: Not Verified"));
    begin("thêm hàm sub vào a.js");
    write("b.js", "module.exports = 3;\n");
    let built = pxh(&["verify", "t4-implement"]);
    assert!(built.contains("t4-implement: PASS"), "{built}");
    git(&["add", "."]);
    git(&["commit", "-qm", "feat"]);
    // Nâng phiên bản thư viện: chỉ lockfile đổi cũng là đã làm.
    begin("thêm x.js: nâng phiên bản thư viện x");
    write("package-lock.json", "{ }\n");
    let bump = pxh(&["verify", "t4-implement"]);
    assert!(bump.contains("t4-implement: PASS"), "{bump}");

    // Lỗi nằm ngay trong test: sửa test là đủ.
    begin("sửa lỗi test a.test.js bị sai");
    write("a.test.js", &format!("// ok\n{}", case("2")));
    let test_fix = pxh(&["verify", "t1-minimal-patch"]);
    assert!(test_fix.contains("t1-minimal-patch: PASS"), "{test_fix}");
}

#[test]
fn test_missing_node_modules_is_not_a_test_failure() {
    use pxh::services::engineering::run_detected_tests;

    let proj = TempDir::new("pxh-not-installed");
    let pkg = |script: &str| {
        let raw = format!(
            r#"{{"scripts":{{"test":"{script}"}},"devDependencies":{{"khongcotool":"1"}}}}"#
        );
        fs::write(proj.0.join("package.json"), raw).unwrap();
        run_detected_tests(&proj.0).unwrap()
    };
    let (report, ok) = pkg("khongcotool --run");
    assert!(!ok);
    assert!(report.contains("Tests Could Not Start"), "{report}");
    assert!(report.contains("cần `npm install`"), "{report}");
    // Test chạy được và fail thì vẫn là test fail.
    fs::write(
        proj.0.join("t.js"),
        "console.log('not ok 1 - a');process.exit(1)\n",
    )
    .unwrap();
    let (report, ok) = pkg("node t.js");
    assert!(!ok && report.contains("Tests Failed"), "{report}");
}

#[test]
fn test_github_pages_are_not_broken_links() {
    use pxh::services::engineering::audit_project_docs;

    let proj = TempDir::new("pxh-gh-links");
    let root = &proj.0;
    fs::create_dir_all(root.join("docs")).unwrap();
    fs::write(
        root.join("README.md"),
        "[1](../../security/policy) [2](../../issues?q=is) [3](../../secret.md) [4](../issues)\n",
    )
    .unwrap();
    fs::write(
        root.join("docs/a.md"),
        "[1](../../../issues) [2](../../issues)\n",
    )
    .unwrap();
    let issues = audit_project_docs(root).issues;
    assert_eq!(issues.len(), 3, "{issues:?}");
    assert!(!issues.iter().any(|i| i.contains("security/policy")));
}

#[test]
fn test_doc_links_without_extension_and_web_apps_with_three() {
    use pxh::services::engineering::audit_project_docs;
    use pxh::services::project::detect_project_context;

    let proj = TempDir::new("pxh-doc-ext");
    let root = &proj.0;
    fs::create_dir_all(root.join("docs/usage")).unwrap();
    fs::write(root.join("docs/usage/ffmpeg.md"), "x\n").unwrap();
    fs::write(
        root.join("docs/a.md"),
        "[1](./usage/ffmpeg) [2](usage/ffmpeg/#x) [3](usage/missing)\n",
    )
    .unwrap();
    fs::write(root.join("README.md"), "[1](docs/usage/ffmpeg)\n").unwrap();
    let issues = audit_project_docs(root).issues;
    assert_eq!(issues.len(), 2, "{issues:?}");
    assert!(issues.iter().any(|i| i.contains("usage/missing")));
    assert!(issues.iter().any(|i| i.starts_with("README.md")));

    let kind = |deps: &str| {
        let pkg = format!("{{\"dependencies\":{{{deps}}}}}");
        fs::write(root.join("package.json"), pkg).unwrap();
        detect_project_context(root).project_type
    };
    assert_eq!(kind(r#""three":"1","vite":"1""#), "game");
    assert_eq!(kind(r#""three":"1","vue":"3""#), "website");
    assert_eq!(kind(r#""phaser":"3","react":"19""#), "game");
}

#[test]
fn test_php_project_is_detected() {
    use pxh::services::engineering::detect_test_runner;
    use pxh::services::project::detect_project_context;

    let proj = TempDir::new("pxh-php");
    let root = &proj.0;
    let compose = |json: &str| fs::write(root.join("composer.json"), json).unwrap();
    compose("{}");
    assert!(detect_test_runner(root).is_none());
    assert_eq!(detect_project_context(root).tech_stack, ["PHP"]);

    compose(r#"{"require-dev":{"phpunit/phpunit":"^12"}}"#);
    let r = detect_test_runner(root).unwrap();
    assert_eq!((r.name.as_str(), r.available), ("PHPUnit", false));
    assert_eq!(
        r.command_line(),
        "php vendor/bin/phpunit --no-coverage --colors=never"
    );

    // Có cả test JavaScript: phải nhận ra cả hai.
    let pkg = root.join("package.json");
    fs::write(&pkg, r#"{"scripts":{"test":"node --test"}}"#).unwrap();
    let all = pxh::services::engineering::detect_test_runners(root);
    let commands: Vec<&str> = all.iter().map(|r| r.command.as_str()).collect();
    assert_eq!(commands, ["npm", "php"]);
    fs::remove_file(pkg).unwrap();

    compose(
        r#"{"require":{"laravel/framework":"^12"},"require-dev":{"pestphp/pest":"*"},"config":{"bin-dir":"bin/"}}"#,
    );
    let r = detect_test_runner(root).unwrap();
    assert_eq!(r.args[0], "bin/pest");
    let c = detect_project_context(root);
    assert_eq!(c.project_type, "website");
    assert_eq!(c.tech_stack, ["PHP", "Laravel"]);
    compose(r#"{"require-dev":{"phpunit/phpunit":"*"},"config":{"bin-dir":"../x"}}"#);
    assert_eq!(
        detect_test_runner(root).unwrap().args[0],
        "vendor/bin/phpunit"
    );
}

#[test]
fn test_gradle_is_android_only_with_android_evidence() {
    use pxh::engine::intent::classify;
    use pxh::services::project::detect_project_context;

    let proj = TempDir::new("pxh-jvm-type");
    let root = &proj.0;
    let ctx = || {
        let c = detect_project_context(root);
        (c.project_type, c.tech_stack.join(","))
    };
    fs::write(root.join("pom.xml"), "<project/>").unwrap();
    assert_eq!(ctx(), ("app".into(), "JVM / Maven".into()));
    fs::remove_file(root.join("pom.xml")).unwrap();
    fs::write(root.join("build.gradle"), "plugins { id 'java' }").unwrap();
    assert_eq!(ctx(), ("app".into(), "JVM / Gradle".into()));
    let module = root.join("feature").join("home");
    fs::create_dir_all(&module).unwrap();
    fs::write(
        module.join("build.gradle.kts"),
        "plugins { id(\"com.android.library\") }",
    )
    .unwrap();
    assert_eq!(ctx(), ("android".into(), "Android / Gradle".into()));

    let p = "sửa lỗi build gradle";
    assert_eq!(classify(p, "app").level, "fix");
    assert_eq!(classify(p, "android").level, "specialized");
    assert_eq!(
        classify("sửa lỗi gradle android", "app").level,
        "specialized"
    );
}

#[test]
fn test_old_failures_stop_for_the_user_once_the_fix_is_proven() {
    use pxh::engine::cli::{handle_engine, verify_command, EngineAction};

    let global_tmp = TempDir::new("pxh-old-global");
    let proj = TempDir::new("pxh-old-proj");
    handle_install(&global_tmp.0).expect("install");
    let root = &proj.0;
    let git = |args: &[&str]| {
        let out = std::process::Command::new("git")
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "-c",
                "core.autocrlf=false",
            ])
            .args(args)
            .current_dir(root)
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
    };
    fs::create_dir_all(root.join("src")).unwrap();
    fs::create_dir_all(root.join("tests/data")).unwrap();
    fs::write(
        root.join("Cargo.toml"),
        "[package]\nname = \"old\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .unwrap();
    fs::write(root.join(".gitignore"), "target\nCargo.lock\n").unwrap();
    let source = |value: i32| {
        format!("pub fn f() -> i32 {{ {value} }}\n#[test]\nfn to_fix() {{ assert_eq!(f(), 2) }}\n")
    };
    fs::write(root.join("src/lib.rs"), source(1)).unwrap();
    let data = root.join("tests/data/a.csv");
    fs::write(
        root.join("tests/d.rs"),
        "#[test]\nfn reads_data() { assert_eq!(include_str!(\"data/a.csv\"), \"x\\n\") }\n",
    )
    .unwrap();
    fs::write(&data, "x\n").unwrap();
    git(&["init", "-q"]);
    git(&["add", "."]);
    git(&["commit", "-q", "-m", "a"]);
    fs::write(&data, "x\r\n").unwrap();

    let engine = |a: EngineAction| handle_engine(root, &global_tmp.0, a).unwrap();
    let plan = engine(EngineAction::Plan {
        prompt: vec!["sửa các lỗi sau:\n- hàm f trả về sai\n- hàm f thiếu test".into()],
        budget: 6000,
        no_baseline: false,
    });
    assert!(
        plan.contains("tests/data/a.csv") && plan.contains("CRLF"),
        "{plan}"
    );
    for t in ["t1-understand", "t2-plan", "t3-test-strategy"] {
        engine(EngineAction::Complete {
            task: t.into(),
            note: "x".into(),
            run: None,
        });
    }
    fs::write(root.join("src/lib.rs"), source(2)).unwrap();
    engine(EngineAction::AddCheck {
        task: "t4-implement".into(),
        spec: ["cmd", "cargo", "test", "--lib", "to_fix"]
            .map(String::from)
            .to_vec(),
        run: None,
    });
    let (out, ok) = verify_command(root, "t4-implement", None).unwrap();
    assert!(!ok && out.contains("CHƯA THỬ BIẾN THỂ"), "{out}");
    fs::write(root.join("tests/e.rs"), "// thêm biến thể\n").unwrap();
    assert!(verify_command(root, "t4-implement", None).unwrap().1);
    // Lặp lại nhiều lần vẫn hỏi người dùng, không đòi nâng model.
    for _ in 0..2 {
        let (out, ok) = verify_command(root, "t5-verify", None).unwrap();
        assert!(
            !ok && out.contains("ASK HUMAN") && out.contains("CRLF"),
            "{out}"
        );
        assert!(!out.contains("ESCALATE"), "{out}");
    }
    // Người dùng cho khôi phục dữ liệu: verify lại được ngay và cảnh báo cũ biến mất.
    fs::write(&data, "x\n").unwrap();
    assert!(verify_command(root, "t4-implement", None).unwrap().1);
    let (out, ok) = verify_command(root, "t5-verify", None).unwrap();
    assert!(ok, "{out}");
    let status = engine(EngineAction::Status {
        run: None,
        json: false,
    });
    assert!(
        !status.contains("ĐÃ FAIL") && !status.contains("CRLF"),
        "{status}"
    );
}

#[test]
fn test_npm_steps_that_write_files_never_run_unasked() {
    use pxh::engine::cli::{handle_engine, verify_command, EngineAction};

    let global_tmp = TempDir::new("pxh-npm-global");
    let proj = TempDir::new("pxh-npm-proj");
    handle_install(&global_tmp.0).expect("install");
    let root = &proj.0;
    let git = |args: &[&str]| {
        let out = std::process::Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args(args)
            .current_dir(root)
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
    };
    let package = |unit: &str| {
        let text = format!(
            r#"{{"name":"demo","scripts":{{"test":"npm run format && {unit}","format":"node fmt.js --write","test:unit":"node --test"}}}}"#
        );
        fs::write(root.join("package.json"), text).unwrap();
    };
    package("npm run test:unit");
    let source = "module.exports = () => 1;\n";
    fs::write(root.join("a.js"), source).unwrap();
    fs::write(
        root.join("fmt.js"),
        "require('fs').writeFileSync('a.js', 'module.exports = () => 1; // da format\\n');\n",
    )
    .unwrap();
    fs::write(
        root.join("a.test.js"),
        "require('node:test')('one', () => { if (require('./a.js')() !== 1) throw new Error('x'); });\n",
    )
    .unwrap();
    git(&["init", "-q"]);
    git(&["add", "."]);
    git(&["commit", "-q", "-m", "a"]);

    let engine = |a: EngineAction| handle_engine(root, &global_tmp.0, a).unwrap();
    let plan = |engine: &dyn Fn(EngineAction) -> String| {
        engine(EngineAction::Plan {
            prompt: vec!["thêm hàm two".into()],
            budget: 6000,
            no_baseline: false,
        })
    };
    let out = plan(&engine);
    assert!(out.contains("Test trước khi sửa: PASS"), "{out}");
    assert!(
        out.contains("npm run test:unit") && out.contains("`format`"),
        "{out}"
    );
    assert_eq!(fs::read_to_string(root.join("a.js")).unwrap(), source);

    // Không tách được phần test: dừng và hỏi, không chạy gì.
    fs::remove_file(root.join("package.json")).unwrap();
    fs::write(
        root.join("package.json"),
        r#"{"scripts":{"test":"node fmt.js --write && node --test"}}"#,
    )
    .unwrap();
    let out = plan(&engine);
    assert!(out.contains("cần người dùng cho phép"), "{out}");
    let add = |spec: &[&str]| {
        engine(EngineAction::AddCheck {
            task: "t1-understand".into(),
            spec: spec.iter().map(|s| s.to_string()).collect(),
            run: None,
        })
    };
    add(&["tests"]);
    let (out, ok) = verify_command(root, "t1-understand", None).unwrap();
    assert!(
        !ok && out.contains("ASK HUMAN") && out.contains("cmd npm test"),
        "{out}"
    );
    assert_eq!(fs::read_to_string(root.join("a.js")).unwrap(), source);

    // Người dùng cho phép: lệnh chạy, và file nguồn bị ghi lại được báo rõ.
    engine(EngineAction::RmCheck {
        task: "t1-understand".into(),
        index: 1,
        run: None,
    });
    add(&["cmd", "npm", "test"]);
    let (out, ok) = verify_command(root, "t1-understand", None).unwrap();
    assert!(
        ok && out.contains("1 file được Git theo dõi") && out.contains("`a.js`"),
        "{out}"
    );
}

#[test]
fn test_cargo_baseline_sees_failures_in_every_test_file() {
    use pxh::engine::cli::{handle_engine, verify_command, verify_with, EngineAction};

    let global_tmp = TempDir::new("pxh-two-global");
    let proj = TempDir::new("pxh-two-proj");
    handle_install(&global_tmp.0).expect("install");
    let write = |rel: &str, text: &str| {
        let p = proj.0.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    };
    write(
        "Cargo.toml",
        "[package]\nname = \"two\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    );
    write("src/lib.rs", "pub fn f() -> i32 { 1 }\n");
    write(
        "tests/a.rs",
        "#[test]\nfn to_fix() { assert_eq!(two::f(), 2) }\n",
    );
    write("tests/b.rs", "#[test]\nfn unrelated() { panic!() }\n");

    let plan = handle_engine(
        &proj.0,
        &global_tmp.0,
        EngineAction::Plan {
            prompt: vec!["sửa lỗi hàm f trả về 1 thay vì 2".into()],
            budget: 6000,
            no_baseline: false,
        },
    )
    .expect("plan");
    assert!(plan.contains("2 test: to_fix; unrelated"), "{plan}");

    write("src/lib.rs", "pub fn f() -> i32 { 2 }\n");
    let (out, ok) = verify_command(&proj.0, "t1-minimal-patch", None).unwrap();
    assert!(!ok && !out.contains("Mới hỏng"), "{out}");
    assert!(out.contains("đã hỏng từ trước khi sửa code"), "{out}");

    // Test riêng của lỗi đã pass, phần còn lại hỏng từ trước: xong, nhưng không phải Verified.
    let own = ["cmd", "cargo", "test", "--test", "a"].map(String::from);
    let (out, ok) = verify_with(&proj.0, "t1-minimal-patch", &own, None).unwrap();
    assert!(ok && out.contains("Partially Verified"), "{out}");
    assert!(out.contains("lỗi có từ trước"), "{out}");

    // Làm hỏng thêm test khác thì vẫn bị bắt.
    write(
        "tests/c.rs",
        "#[test]\nfn broken_now() { assert_eq!(two::f(), 1) }\n",
    );
    let (out, ok) = verify_with(&proj.0, "t1-minimal-patch", &own, None).unwrap();
    assert!(
        !ok && out.contains("Mới hỏng sau khi sửa (1): broken_now"),
        "{out}"
    );
}

#[test]
fn test_resume_admits_missing_source_and_empty_test_strategy_warns() {
    use pxh::engine::cli::{handle_engine, EngineAction};

    let g = TempDir::new("pxh-nosrc-g");
    let proj = TempDir::new("pxh-nosrc-p");
    handle_install(&g.0).expect("install");
    let git = std::process::Command::new("git")
        .args(["init", "-q"])
        .current_dir(&proj.0)
        .status();
    if !git.is_ok_and(|s| s.success()) {
        return;
    }
    fs::write(proj.0.join("week.js"), "function parse(s) { return s; }\n").unwrap();
    let run = |a: EngineAction| handle_engine(&proj.0, &g.0, a).unwrap();
    let resume = || run(EngineAction::Resume { run: None });
    let complete = |task: &str| {
        run(EngineAction::Complete {
            task: task.into(),
            note: "xong".into(),
            run: None,
        })
    };
    let plan = |p: &str| {
        run(EngineAction::Plan {
            prompt: vec![p.into()],
            budget: 6000,
            no_baseline: true,
        })
    };

    plan("Sửa các lỗi sau:\n- chuỗi rỗng vẫn hợp lệ\n- chưa có test");
    let out = resume();
    assert!(out.contains("CHƯA TÌM ĐƯỢC FILE MÃ NGUỒN"), "{out}");
    assert!(!out.contains("đã chọn sẵn"), "{out}");
    let out = {
        complete("t1-understand");
        complete("t2-plan");
        complete("t3-test-strategy")
    };
    assert!(
        out.contains("DONE") && out.contains("chưa có file test nào"),
        "{out}"
    );

    plan("Sửa các lỗi sau:\n- hàm parse trả về chuỗi rỗng\n- chưa có test");
    assert!(resume().contains("đã chọn sẵn"));
    fs::write(proj.0.join("week.test.js"), "parse('')\n").unwrap();
    let out = {
        complete("t1-understand");
        complete("t2-plan");
        complete("t3-test-strategy")
    };
    assert!(!out.contains("CẢNH BÁO"), "{out}");
}

#[test]
fn test_jvm_and_go_projects_have_a_test_runner() {
    use pxh::engine::cli::{handle_engine, EngineAction};
    use pxh::services::engineering::detect_test_runner;

    let proj = TempDir::new("pxh-jvm-p");
    let line = || detect_test_runner(&proj.0).map(|r| r.command_line());
    fs::write(proj.0.join("test_tool.py"), "import unittest\n").unwrap();
    fs::write(proj.0.join("go.mod"), "module x\n").unwrap();
    assert_eq!(line().unwrap(), "go test ./...");
    fs::write(proj.0.join("build.gradle"), "").unwrap();
    assert_eq!(line().unwrap(), "gradle test --continue --console=plain");
    let wrapper = if cfg!(windows) {
        "gradlew.bat"
    } else {
        "gradlew"
    };
    fs::write(proj.0.join(wrapper), "").unwrap();
    assert!(line().unwrap().starts_with("gradlew test"));
    assert!(detect_test_runner(&proj.0).unwrap().available);
    fs::write(proj.0.join("pom.xml"), "").unwrap();
    // Có cả hai thì dùng cái kèm wrapper.
    assert!(line().unwrap().starts_with("gradlew test"));
    fs::remove_file(proj.0.join(wrapper)).unwrap();
    fs::remove_file(proj.0.join("build.gradle")).unwrap();
    assert_eq!(line().unwrap(), "mvn -B --fail-at-end test");
    // Project Python có file cấu hình thì vẫn là Python.
    fs::write(proj.0.join("pyproject.toml"), "[project]\n").unwrap();
    assert!(!line().unwrap().contains("mvn"));

    // Không có test runner: nói ngay lúc plan.
    let g = TempDir::new("pxh-jvm-g");
    let empty = TempDir::new("pxh-jvm-e");
    handle_install(&g.0).expect("install");
    let out = handle_engine(
        &empty.0,
        &g.0,
        EngineAction::Plan {
            prompt: vec!["Sửa lỗi cộng sai".into()],
            budget: 6000,
            no_baseline: false,
        },
    )
    .unwrap();
    assert!(
        out.contains("Không nhận ra test runner của project"),
        "{out}"
    );
    assert!(!out.contains("Test runner phát hiện thực tế"), "{out}");
}

#[test]
fn test_agent_files_start_with_the_engine_command() {
    use pxh::services::adapters::sync_adapters;
    let proj = TempDir::new("pxh-first-command");
    let agents: Vec<String> = [
        "claude-code",
        "codex",
        "gemini-cli",
        "opencode",
        "cursor",
        "antigravity",
        "windsurf",
    ]
    .map(String::from)
    .to_vec();
    for (agent, path) in sync_adapters(&proj.0, &agents, "tools").unwrap() {
        let text = fs::read_to_string(proj.0.join(&path)).unwrap();
        let first = text
            .lines()
            .find(|l| l.starts_with("1. "))
            .unwrap_or_else(|| panic!("{agent} {path}: {text}"));
        assert!(
            first.contains("`pxh engine plan \"<mô tả>\"`"),
            "{agent} {path}: {first}"
        );
        // Lệnh ghép hay bị chặn; bị chặn thì phải thử lại chứ không bỏ engine.
        assert!(
            text.contains("một mình") && text.contains("bị chặn"),
            "{agent} {path}"
        );
    }
}

/// Mô tả hiện trong danh sách lệnh và là thứ AI đọc để tự chọn skill.
#[test]
fn test_hmc_description_says_when_to_use_it() {
    use pxh::services::adapters::sync_adapters;
    let proj = TempDir::new("pxh-description");
    let agents = ["claude-code", "codex", "gemini-cli", "cursor"].map(String::from);
    let mut seen = 0;
    for (agent, path) in sync_adapters(&proj.0, &agents, "tools").unwrap() {
        let toml = path.ends_with(".toml");
        if !toml && !path.ends_with("SKILL.md") {
            continue;
        }
        seen += 1;
        let text = fs::read_to_string(proj.0.join(&path)).unwrap();
        let head = if toml {
            text.lines().next().unwrap()
        } else {
            text.split("---").nth(1).unwrap()
        };
        for part in [
            "Sửa lỗi",
            "review code",
            "tự chọn mức",
            "/pxh-hmc kèm mô tả",
        ] {
            assert!(head.contains(part), "{agent} {path}: thiếu {part}: {head}");
        }
        // Quy trình cố định 8 bước chỉ đúng với mức `full`.
        assert!(
            !head.contains('→') && !head.contains("Orchestrator"),
            "{head}"
        );
        assert!(!head.contains('<') && head.chars().count() < 1024, "{head}");
        assert_eq!(
            head.matches('"').count(),
            if toml { 2 } else { 0 },
            "{head}"
        );
    }
    assert!(seen >= 3, "{seen}");
}

/// Một lỗi đơn lẻ: `plan`, sửa, `verify`.
#[test]
fn test_single_bug_takes_two_commands() {
    let proj = TempDir::new("pxh-small-bug");
    let home = TempDir::new("pxh-small-bug-home");
    let root = &proj.0;
    let run = |program: &str, args: &[&str]| {
        let o = std::process::Command::new(program)
            .args(args)
            .current_dir(root)
            .env("USERPROFILE", &home.0)
            .env("HOME", &home.0)
            .output()
            .unwrap();
        format!(
            "{}{}",
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr)
        )
    };
    let git = |args: &[&str]| {
        let id = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
        run("git", &[&id, args].concat())
    };
    let pxh = |args: &[&str]| run(env!("CARGO_BIN_EXE_pxh"), &[&["engine"], args].concat());
    let write = |f: &str, s: &str| fs::write(root.join(f), s).unwrap();
    let test = |cases: &str| {
        format!("const t=require('node:test'),a=require('assert'),f=require('./a.js');t('x',()=>{{{cases}}});\n")
    };
    write("package.json", "{\"scripts\":{\"test\":\"node --test\"}}\n");
    write("a.js", "module.exports = s => s.replace('*', '');\n");
    git(&["init", "-q"]);
    git(&["add", "."]);
    git(&["commit", "-qm", "x"]);

    let bug = "module.exports = s => s.replace('*', '');\n";
    let fixed = "module.exports = s => s.replace(/[*_]/g, '');\n";
    let commit = || {
        git(&["add", "."]);
        git(&["commit", "-qm", "x"]);
    };
    let plan = pxh(&["plan", "sửa lỗi a.js không bỏ hết dấu * trong `*a*`"]);
    assert!(plan.contains("Debug / fix"), "{plan}");
    assert!(
        plan.contains("Đọc trước") && plan.contains("a.js"),
        "{plan}"
    );
    // Một lần in là đủ: không bảo gọi resume, không liệt kê file quy tắc.
    assert!(
        plan.contains("một lần: `pxh engine verify t1-minimal-patch`"),
        "{plan}"
    );
    assert!(
        !plan.contains("resume") && !plan.contains("rule:"),
        "{plan}"
    );

    // Test mới fail trước, sửa code, rồi một lệnh verify kết thúc mọi việc.
    write("a.test.js", &test("a.equal(f('*a*'),'a')"));
    let red = pxh(&["verify", "t1-minimal-patch"]);
    assert!(red.contains("không tính là một lần sửa hỏng"), "{red}");
    write("a.js", fixed);
    let done = pxh(&["verify", "t1-minimal-patch"]);
    assert!(done.contains("XONG. Verdict: Verified."), "{done}");
    // Sửa tiếp sau khi verify thì kết quả hết hạn.
    write("a.js", &format!("{fixed}// x\n"));
    let stale = pxh(&["resume"]);
    assert!(stale.contains("HẾT HẠN"), "{stale}");

    // Gắn check ngay trong lệnh verify; không có test mới thì không phải Verified.
    commit();
    write("a.js", bug);
    commit();
    pxh(&["plan", "sửa lỗi a.js không bỏ dấu _"]);
    write("a.js", fixed);
    let own = ["verify", "t1-minimal-patch", "cmd", "node", "--test"];
    let done = pxh(&own);
    assert!(done.contains("Verdict: Partially Verified"), "{done}");
    assert!(done.contains("không thấy test nào"), "{done}");
    pxh(&own);
    let json = pxh(&["status", "--json"]);
    assert_eq!(json.matches("\"program\": \"node\"").count(), 1, "{json}");

    // Bộ test có bước ghi file: không chạy, đòi lệnh test riêng, và nói rõ phần chưa chứng minh.
    write("a.js", bug);
    write(
        "package.json",
        "{\"scripts\":{\"test\":\"prettier --write . && node --test\"}}\n",
    );
    commit();
    let plan = pxh(&["plan", "sửa lỗi a.js không bỏ dấu _"]);
    assert!(
        plan.contains("verify t1-minimal-patch cmd <")
            && plan.contains("không chạy cả bộ test")
            && !plan.contains("cmd npm test")
            && !plan.contains("Hỏi người dùng"),
        "{plan}"
    );
    write("a.js", fixed);
    write("a.test.js", &test("a.equal(f('_a_'),'a')"));
    let done = pxh(&own);
    assert!(
        done.contains("Partially Verified (chưa chứng minh: không chạy cả bộ test"),
        "{done}"
    );
}

/// Nhiều lỗi một lúc vẫn đi đủ bước, và lần pass đầu tiên chưa đủ nếu chưa thử gì ngoài ví dụ.
#[test]
fn test_longer_flow_asks_for_variants() {
    let proj = TempDir::new("pxh-variants");
    let home = TempDir::new("pxh-variants-home");
    let root = &proj.0;
    let run = |program: &str, args: &[&str]| {
        let o = std::process::Command::new(program)
            .args(args)
            .current_dir(root)
            .env("USERPROFILE", &home.0)
            .env("HOME", &home.0)
            .output()
            .unwrap();
        format!(
            "{}{}",
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr)
        )
    };
    let git = |args: &[&str]| {
        let id = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
        run("git", &[&id, args].concat())
    };
    let pxh = |args: &[&str]| run(env!("CARGO_BIN_EXE_pxh"), &[&["engine"], args].concat());
    let write = |f: &str, s: &str| fs::write(root.join(f), s).unwrap();
    let test = |cases: &str| {
        format!("const t=require('node:test'),a=require('assert'),f=require('./a.js');t('x',()=>{{{cases}}});\n")
    };
    write("package.json", "{\"scripts\":{\"test\":\"node --test\"}}\n");
    write("a.js", "module.exports = s => s.replace('*', '');\n");
    git(&["init", "-q"]);
    git(&["add", "."]);
    git(&["commit", "-qm", "x"]);

    let step = "t4-implement";
    let begin = || {
        let prompt = "sửa các lỗi sau:\n- a.js không bỏ hết dấu *\n- a.js thiếu test";
        let plan = pxh(&["plan", "--no-baseline", prompt]);
        assert!(plan.contains("Debug / standard"), "{plan}");
        for t in ["t1-understand", "t2-plan", "t3-test-strategy"] {
            pxh(&["complete", t, "--note", "x"]);
        }
        write("a.test.js", &test("a.equal(f('*a*'),'a')"));
        write("a.js", "module.exports = s => s.replaceAll('*', '');\n");
        let first = pxh(&["verify", step, "cmd", "node", "--test"]);
        assert!(first.contains("CHƯA THỬ BIẾN THỂ"), "{first}");
        assert!(!first.contains("Lần verify trước FAIL"), "{first}");
    };
    begin();
    // Chạy lại mà không thêm gì thì vẫn chưa được qua, nhưng không bị coi là sửa hỏng.
    let again = pxh(&["verify", step]);
    assert!(
        again.contains("CHƯA THỬ BIẾN THỂ") && !again.contains("ESCALATE"),
        "{again}"
    );
    // Biến thể lộ ra lỗi còn sót: là một lần FAIL bình thường.
    write(
        "a.test.js",
        &test("a.equal(f('*a*'),'a');a.equal(f('_a_'),'a')"),
    );
    let red = pxh(&["verify", step]);
    assert!(
        red.contains("FAIL") && !red.contains("CHƯA THỬ BIẾN THỂ"),
        "{red}"
    );
    write("a.js", "module.exports = s => s.replace(/[*_]/g, '');\n");
    let green = pxh(&["verify", step]);
    assert!(green.contains("t4-implement: PASS"), "{green}");

    // Không viết thêm được test: tự khai thì qua, nhưng chỉ là attested.
    write("a.js", "module.exports = s => s.replace('*', '');\n");
    git(&["add", "."]);
    git(&["commit", "-qm", "bug"]);
    begin();
    let note = pxh(&["complete", step, "--note", "đã thử tay __a__"]);
    assert!(note.contains("DONE (attested"), "{note}");

    // Bước sửa được khai xong mà không gắn check: Verify hỏi một lần rồi thôi.
    git(&["add", "."]);
    git(&["commit", "-qm", "fix"]);
    let prompt = "sửa các lỗi sau:\n- a.js không bỏ dấu _\n- a.js thiếu test";
    pxh(&["plan", "--no-baseline", prompt]);
    write("a.js", "module.exports = s => s.replace(/[*_]/g, '');\n");
    for t in ["t1-understand", "t2-plan", "t3-test-strategy", step] {
        pxh(&["complete", t, "--note", "x"]);
    }
    let ask = pxh(&["verify", "t5-verify"]);
    assert!(ask.contains("CHƯA THỬ BIẾN THỂ"), "{ask}");
    let done = pxh(&["verify", "t5-verify"]);
    assert!(done.contains("t5-verify: PASS"), "{done}");
}

const PLAN_DOC: &str = "# Kế hoạch

## Mục tiêu
Khách đặt hàng được trên điện thoại, chưa làm thanh toán thẻ.

## Hiện trạng
Có trang tĩnh `src/index.html`, chưa có phần đặt hàng.

## Cấu trúc đề xuất
Tách giao diện (`src/ui`) khỏi dữ liệu (`src/data`) vì sẽ có thêm màn hình.

## Hướng mở rộng
Thêm kênh bán thứ hai; chưa làm lớp trừu tượng cho việc này.

## Việc theo thứ tự ưu tiên
| Ưu tiên | Việc | Phụ thuộc | Cách kiểm tra |
| --- | --- | --- | --- |
| P1 | Trang đặt hàng | - | Mở trang, đặt thử một đơn |
";

#[test]
fn test_plan_file_is_checked_and_nothing_else_may_change() {
    let global = TempDir::new("pxh-plandoc-global");
    let proj = TempDir::new("pxh-plandoc");
    fs::create_dir_all(proj.0.join("src")).unwrap();
    fs::write(proj.0.join("src/index.html"), "cu").unwrap();
    fs::write(proj.0.join(".env.example"), "KEY=").unwrap();
    let plan = |p: &str| {
        pxh::engine::cli::handle_engine(
            &proj.0,
            &global.0,
            pxh::engine::cli::EngineAction::Plan {
                prompt: vec![p.into()],
                budget: 6000,
                no_baseline: true,
            },
        )
        .unwrap()
    };
    let verify = || pxh::engine::cli::verify_command(&proj.0, "t1-write-plan", None).unwrap();

    let out =
        plan("Lập kế hoạch cho website bán hàng, đề xuất cấu trúc source và ghi ra file Plan.md");
    for part in [
        "Plan / plan",
        "CHỈ được ghi một file: `Plan.md`",
        "workflows/architecture.md",
        "| Ưu tiên | Việc | Phụ thuộc | Cách kiểm tra |",
        "sao từ `.env.example`",
        "HỎI người dùng trước khi cài",
        "pxh engine verify t1-write-plan",
    ] {
        assert!(out.contains(part), "thiếu {part}: {out}");
    }

    let (out, ok) = verify();
    assert!(!ok && out.contains("chưa có file Plan.md"), "{out}");
    fs::write(proj.0.join("Plan.md"), "## Mục tiêu\n<điền: x>\n").unwrap();
    let (out, ok) = verify();
    assert!(
        !ok && out.contains("chữ mẫu") && out.contains("Hướng mở rộng"),
        "{out}"
    );

    fs::remove_file(proj.0.join("Plan.md")).unwrap();
    plan("Viết Plan.md cho website bán hàng");
    fs::write(proj.0.join("Plan.md"), PLAN_DOC).unwrap();
    fs::write(proj.0.join("src/index.html"), "moi").unwrap();
    let (out, ok) = verify();
    assert!(
        !ok && out.contains("chỉ được ghi Plan.md") && out.contains("src/index.html"),
        "{out}"
    );

    fs::write(proj.0.join("src/index.html"), "cu").unwrap();
    let (out, ok) = verify();
    assert!(
        ok && out.contains("XONG") && out.contains("chờ họ duyệt"),
        "{out}"
    );
    let status = pxh::engine::cli::handle_engine(
        &proj.0,
        &global.0,
        pxh::engine::cli::EngineAction::Status {
            run: None,
            json: false,
        },
    )
    .unwrap();
    assert!(status.contains("Verdict: Partially Verified"), "{status}");

    // File đã có từ trước: để nguyên mà báo xong thì không được.
    let out = plan("cập nhật Plan.md");
    assert!(out.contains("đã có sẵn"), "{out}");
    let (out, ok) = verify();
    assert!(!ok && out.contains("chưa thay đổi"), "{out}");
}

#[test]
fn test_build_with_a_plan_file_checks_it_in_the_plan_step() {
    let class =
        pxh::engine::intent::classify("Tạo website bán hàng và ghi kế hoạch ra Plan.md", "website");
    let proj = TempDir::new("pxh-plandoc-build");
    let tasks = pxh::engine::plan::decompose(&class, &proj.0);
    let step = tasks
        .iter()
        .find(|t| t.title == "Plan" || t.title == "Specify & Plan")
        .unwrap();
    assert_eq!(step.checks.len(), 1);
    let ac = step.acceptance.join("\n");
    assert!(
        ac.contains("chờ người dùng duyệt") && ac.contains("CHƯA làm bây giờ"),
        "{ac}"
    );
    assert!(tasks.iter().any(|t| t.title.contains("Implement")));
}

#[test]
fn test_doctor_lists_what_the_project_still_needs() {
    let global = TempDir::new("pxh-env-global");
    let proj = TempDir::new("pxh-env");
    handle_install(&global.0).unwrap();
    let doctor = || handle_doctor(&proj.0, &global.0).unwrap();
    assert!(doctor().0.contains("không thấy package.json"));
    fs::write(proj.0.join(".env.example"), "KEY=").unwrap();
    let (out, ok) = doctor();
    assert!(
        ok && out.contains("thiếu 1 thứ") && out.contains("HỎI người dùng"),
        "{out}"
    );
}

/// Mở trình duyệt thật nên không chạy trong CI: `cargo test --test cli_integration -- --ignored`.
#[test]
#[ignore = "cần Node 22 và Edge hoặc Chrome"]
fn test_shot_counts_every_draw_call_of_a_real_page() {
    use pxh::engine::shot;
    assert!(
        shot::available(),
        "máy này không có Node 22 hoặc trình duyệt"
    );
    let proj = TempDir::new("pxh-shot");
    // Mỗi khung: 5 tam giác, một dải 4 đỉnh (2 tam giác), và 7 tam giác nhân 3 bản sao.
    fs::write(
        proj.0.join("index.html"),
        "<!doctype html><button id=b>Bắt đầu</button><canvas id=c></canvas><script>\
         const g=c.getContext('webgl2');b.onclick=()=>{const f=()=>{g.drawArrays(4,0,15);\
         g.drawArrays(5,0,4);g.drawArraysInstanced(4,0,21,3);requestAnimationFrame(f)};f()}</script>",
    )
    .unwrap();
    let dir = ".pxh/runs/r1-so-hinh";
    let m = shot::measure(&proj.0, dir, shot::TRIANGLES, None, None).unwrap();
    assert_eq!((m.peak, m.still), (28, 28), "{m:?}");
    assert!(shot::triangles(&proj.0, dir, 28).is_ok());
    assert!(shot::triangles(&proj.0, dir, 27).is_err());
    shot::measure(&proj.0, dir, shot::CURRENT, None, None).unwrap();
    let left: Vec<String> = fs::read_dir(proj.0.join(dir))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(left.len(), 2, "chỉ còn do.json và ảnh: {left:?}");
}

/// Mỗi loại lỗi một trang; trang sạch thì phải đạt.
#[test]
#[ignore = "cần Node 22, Edge hoặc Chrome, và font Georgia"]
fn test_page_check_finds_what_a_person_would_see() {
    use pxh::engine::page;
    let html = |css: &str, body: &str| {
        format!("<!doctype html><html lang=vi><meta charset=utf-8><meta name=viewport content=\"width=device-width\"><style>body{{font-family:'Segoe UI';color:#222;background:#fff}}{css}</style><h1>Quán cà phê trên đồi thông Đà Lạt</h1><p>Mở cửa từ sáng sớm</p>{body}")
    };
    let bars = "<i style='flex:0 0 40px'>1</i>".repeat(30);
    let cases = [
        ("sach", html("", ""), ""),
        (
            "font",
            html("h1{font-family:Georgia}", ""),
            "font \"Georgia\" thiếu dấu",
        ),
        (
            "tran",
            html("p{width:900px}", ""),
            "Ở 375px: trang tràn ngang",
        ),
        (
            "cat",
            html("html,body{overflow-x:clip}p{width:900px}", ""),
            "nội dung bị cắt ở mép phải",
        ),
        (
            "mau",
            html("p{color:#bbb}", ""),
            "chữ khó đọc: chữ #bbbbbb trên nền #ffffff",
        ),
        (
            "bieu-do",
            html(
                "div{width:600px;max-width:100%;overflow-x:auto;display:flex}",
                &format!("<div>{bars}</div>"),
            ),
            "phải cuộn ngang mới xem hết",
        ),
        (
            "js",
            html("", "<script>khongCo()</script>"),
            "khongCo is not defined",
        ),
    ];
    // Hai trang một lượt để máy yếu không bị quá tải.
    for pair in cases.chunks(2) {
        std::thread::scope(|s| {
            for (name, text, want) in pair {
                s.spawn(move || {
                    let proj = TempDir::new(&format!("pxh-page-{name}"));
                    fs::write(proj.0.join("trang-moi.html"), text).unwrap();
                    let dir = ".pxh/runs/r1-so-hinh";
                    let (_, found) =
                        page::look(&proj.0, dir, Some("trang-moi.html"), None).unwrap();
                    let all = found.join("\n");
                    assert_eq!(all.is_empty(), want.is_empty(), "{name}: {all}");
                    assert!(all.contains(want), "{name}: {all}");
                    assert!(proj.0.join(dir).join("trang-375.png").is_file());
                    // Verify sau đó nhớ địa chỉ đã đưa.
                    if want.is_empty() {
                        assert!(page::check(&proj.0, dir)
                            .unwrap()
                            .contains("trang-moi.html"));
                    }
                });
            }
        });
    }
}

/// Chơi thử một vòng: game đúng thì đạt, mỗi kiểu thiếu một lời báo.
#[test]
#[ignore = "cần Node 22 và Edge hoặc Chrome"]
fn test_game_loop_is_really_played() {
    use pxh::engine::brief;
    // Bot giữ phím mũi tên phải tới đích (thắng) hoặc trái xuống hố (thua), qua cùng lớp phím của người chơi.
    const GAME: &str = r#"<!doctype html><meta charset=utf-8><body><button id=h>Cách chơi</button><button id=b>Bắt đầu</button><script>
const root=document.documentElement,bot=new URLSearchParams(location.search).get('bot');let x,key={}
const to=(s)=>{root.dataset.game=s;b.hidden=s=='choi';b.textContent=s=='mo-dau'?'Bắt đầu':'Chơi lại'}
onkeydown=(e)=>key[e.code]=1;onkeyup=(e)=>key[e.code]=0
b.onclick=()=>{x=0;key={};to('choi');if(bot)setTimeout(()=>dispatchEvent(new KeyboardEvent('keydown',{code:bot=='thang'?'ArrowRight':'ArrowLeft'})),50)}
setInterval(()=>{if(root.dataset.game!='choi')return;x+=(key.ArrowRight?1:0)-(key.ArrowLeft?1:0);if(x>120)to('thang');if(x<-120)to('thua')},16)
to('mo-dau')</script>"#;
    let brief_md = "- Thắng khi: tới đích\n- Thua khi: rơi\n";
    let cases = [
        ("dung", GAME.to_string(), brief_md, vec![]),
        (
            "khong-khai-bao",
            "<!doctype html><p>game".into(),
            brief_md,
            vec!["chưa khai báo trạng thái"],
        ),
        (
            "gan-thang",
            GAME.replace("if(bot)setTimeout", "if(bot)return to(bot);setTimeout"),
            brief_md,
            vec!["chưa tới 1,5 giây"],
        ),
        (
            "khong-choi-lai",
            GAME.replace("b.hidden=s=='choi'", "b.hidden=s!='mo-dau'"),
            brief_md,
            vec!["không chơi lại được"],
        ),
        (
            "vao-thang",
            GAME.replace("to('mo-dau')</", "b.click()</"),
            brief_md,
            vec!["chưa có màn hình mở đầu"],
        ),
        (
            "choi-mai",
            GAME.replace("if(x>120)to('thang')", ""),
            "- Thắng khi: không có\n- Thua khi: rơi\n",
            vec![],
        ),
    ];
    for pair in cases.chunks(2) {
        std::thread::scope(|s| {
            for (name, page, text, want) in pair {
                s.spawn(move || {
                    let proj = TempDir::new(&format!("pxh-loop-{name}"));
                    fs::write(proj.0.join("index.html"), page).unwrap();
                    fs::write(proj.0.join(brief::FILE), text).unwrap();
                    let (_, l) = brief::play(&proj.0, ".pxh/runs/r1-so-hinh", None).unwrap();
                    let all = l.join("\n");
                    assert_eq!(l.is_empty(), want.is_empty(), "{name}: {all}");
                    assert!(want.iter().all(|w| all.contains(w)), "{name}: {all}");
                });
            }
        });
    }
}

/// Nút hiện chậm hơn trang, nút sau ván là "Chơi tiếp", server cũ đã tắt: đều không phải lỗi của game.
#[test]
#[ignore = "cần Node 22 và Edge hoặc Chrome"]
fn test_game_loop_does_not_blame_a_good_game() {
    use pxh::engine::brief;
    const GAME: &str = r#"<!doctype html><html data-game="mo-dau"><meta charset=utf-8><body><button id=b hidden>Bắt đầu</button><script>
const root=document.documentElement,bot=new URLSearchParams(location.search).get('bot')
b.onclick=()=>{b.hidden=true;root.dataset.game='choi';if(bot)setTimeout(()=>{root.dataset.game=bot;b.textContent='Chơi tiếp';b.hidden=false},2500)}
setTimeout(()=>b.hidden=false,3000)</script>"#;
    let proj = TempDir::new("pxh-loop-cham");
    fs::write(proj.0.join("index.html"), GAME).unwrap();
    fs::write(proj.0.join(brief::FILE), "- Thắng khi: a\n- Thua khi: b\n").unwrap();
    let dir = ".pxh/runs/r1-so-hinh";
    let (_, l) = brief::play(&proj.0, dir, None).unwrap();
    assert!(l.is_empty(), "{l:?}");
    // Cổng 9 không có ai nghe. Người dùng vừa đưa địa chỉ thì báo lỗi; địa chỉ nhớ từ trước thì tự mở game.
    assert!(brief::play(&proj.0, dir, Some("http://127.0.0.1:9/")).is_err());
    let (url, l) = brief::play(&proj.0, dir, None).unwrap();
    assert!(l.is_empty() && !url.contains(":9/"), "{url} {l:?}");
}

/// Trang treo ở lần mở đầu thì tự mở lại; treo mãi thì phải nói kẹt ở bước nào.
#[test]
#[ignore = "cần Node 22 và Edge hoặc Chrome"]
fn test_shot_recovers_from_a_hung_page() {
    use pxh::engine::shot;
    use std::io::{Read, Write};
    const GOOD: &str =
        "<!doctype html><canvas id=c></canvas><script>const g=c.getContext('webgl2');\
        const f=()=>{g.drawArrays(4,0,15);requestAnimationFrame(f)};f()</script>";
    const HANGS: &str = "<!doctype html><script>onload=()=>{for(;;);}</script>";
    // Trả trang treo cho `bad` lần mở đầu, sau đó trả trang tốt.
    let serve = |bad: usize| {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", l.local_addr().unwrap());
        std::thread::spawn(move || {
            let mut opened = 0;
            for s in l.incoming() {
                let mut s = s.unwrap();
                let mut b = [0; 4096];
                let n = s.read(&mut b).unwrap_or(0);
                let page = b[..n].starts_with(b"GET / ");
                opened += usize::from(page);
                let body = match page {
                    true if opened <= bad => HANGS,
                    true => GOOD,
                    false => "",
                };
                let _ = write!(s, "HTTP/1.1 200 OK\r\ncontent-type: text/html\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len());
            }
        });
        url
    };
    let dir = ".pxh/runs/r1-so-hinh";
    let (once, always) = std::thread::scope(|s| {
        let run = |bad: usize| {
            let url = serve(bad);
            s.spawn(move || {
                let proj = TempDir::new(&format!("pxh-shot-hang{bad}"));
                shot::measure(&proj.0, dir, shot::CURRENT, None, Some(&url))
            })
        };
        let (a, b) = (run(1), run(usize::MAX));
        (a.join().unwrap(), b.join().unwrap())
    });
    let once = once.unwrap();
    assert_eq!(once.peak, 5, "{once:?}");
    assert!(shot::describe(&once).contains("tự mở lại trình duyệt"));
    let e = always.unwrap_err();
    assert!(e.contains("kẹt ở bước") && e.contains("tải trang"), "{e}");
}

/// Người dùng đang mở `npm run dev` thì Vite 8 từ chối server thứ hai: đo luôn trên server đó,
/// nhưng chỉ khi địa chỉ ở trên máy này.
#[test]
#[ignore = "cần Node 22 và Edge hoặc Chrome"]
fn test_shot_uses_the_dev_server_already_running() {
    use pxh::engine::shot;
    use std::io::{Read, Write};
    const GAME: &str =
        "<!doctype html><canvas id=c></canvas><script>const g=c.getContext('webgl2');\
        const f=()=>{g.drawArrays(4,0,21);requestAnimationFrame(f)};f()</script>";
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", l.local_addr().unwrap());
    std::thread::spawn(move || {
        for s in l.incoming() {
            let mut s = s.unwrap();
            let mut b = [0; 4096];
            let n = s.read(&mut b).unwrap_or(0);
            let body = if b[..n].starts_with(b"GET / ") {
                GAME
            } else {
                ""
            };
            let _ = write!(s, "HTTP/1.1 200 OK\r\ncontent-type: text/html\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len());
        }
    });
    let run = |name: &str, location: &str| {
        let proj = TempDir::new(name);
        fs::write(
            proj.0.join("package.json"),
            r#"{"devDependencies":{"vite":"8"}}"#,
        )
        .unwrap();
        let bin = proj.0.join("node_modules/vite/bin");
        fs::create_dir_all(&bin).unwrap();
        // Đúng lời Vite 8 in khi project đã có server dev.
        let say = format!("Error: Found another Vite dev process for this project{location} (PID 1).\nPass --bypass-lock to bypass this check.\n");
        fs::write(
            bin.join("vite.js"),
            format!("process.stderr.write({say:?}); process.exit(1)"),
        )
        .unwrap();
        shot::measure(&proj.0, ".pxh/runs/r1-so-hinh", shot::CURRENT, None, None)
    };
    let used = run("pxh-shot-lock", &format!(" at {url}")).unwrap();
    assert_eq!(used.peak, 7, "{used:?}");
    // Vite tô màu địa chỉ, và game đặt `base` khác "/".
    let based = run(
        "pxh-shot-lock-base",
        &format!(" at \u{1b}[36m{url}game/\u{1b}[39m"),
    );
    assert!(based.is_ok(), "{based:?}");
    // Không có địa chỉ, server đã tắt, hoặc địa chỉ ngoài máy này: báo lỗi như cũ, không mở trang lạ.
    for (name, location) in [
        ("pxh-shot-lock-none", ""),
        ("pxh-shot-lock-dead", " at http://127.0.0.1:1/"),
        ("pxh-shot-lock-far", " at http://example.com:5173/"),
    ] {
        let e = run(name, location).unwrap_err();
        assert!(e.contains("Vite không khởi động được"), "{e}");
    }
}

/// Mở skill rồi bỏ nội dung đi thì không được tính là đã đọc.
#[test]
fn test_discarded_skill_output_does_not_count_as_read() {
    use std::process::{Command, Stdio};
    let proj = TempDir::new("pxh-skill-null");
    let runs = proj.0.join(".pxh/runs");
    fs::create_dir_all(&runs).unwrap();
    fs::write(runs.join("r1.json"), "{}").unwrap();
    let show = |out: Stdio| {
        Command::new(env!("CARGO_BIN_EXE_pxh"))
            .args(["skills", "show", "game-trees"])
            .current_dir(&proj.0)
            .stdout(out)
            .output()
            .unwrap()
    };
    let read = || pxh::engine::state::skills_opened(&proj.0, "r1");
    let r = show(Stdio::null());
    assert!(r.status.success());
    assert!(String::from_utf8_lossy(&r.stderr).contains("CHƯA TÍNH LÀ ĐÃ ĐỌC"));
    assert!(read().is_empty());
    let r = show(Stdio::piped());
    assert!(r.stderr.is_empty() && !r.stdout.is_empty());
    assert_eq!(read(), ["game-trees"]);
    // Ghi ra file để đọc dần vẫn là đọc.
    show(fs::File::create(proj.0.join("skill.md")).unwrap().into());
    assert_eq!(read(), ["game-trees", "game-trees"]);
}

/// Cần Blender: `cargo test --test cli_integration -- --ignored`.
#[test]
#[ignore = "cần Blender"]
fn test_blender_tells_closed_houses_from_leaky_ones() {
    use pxh::engine::house;
    const MAKE: &str = r#"
import bpy, os, sys
out = sys.argv[-1]
def box(a, b):
    bpy.ops.mesh.primitive_cube_add(size=1, location=[(p + q) / 2 for p, q in zip(a, b)], scale=[q - p for p, q in zip(a, b)])
def mesh(v, f):
    m = bpy.data.meshes.new("m"); m.from_pydata(v, [], f); bpy.context.collection.objects.link(bpy.data.objects.new("m", m))
def house(name, lift=0, gable=True, wall=True, chimney=False, porch=False):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    W, L, H, R, t = 2, 2.6, 2.4, 3.8, .2
    box((-W, L - t, 0), (W, L, H)); box((-W, -L, 0), (-.5, -L + t, H)); box((.5, -L, 0), (W, -L + t, H)); box((-.5, -L, 2), (.5, -L + t, H))
    box((-W, -L, 0), (-W + t, L, H))
    if wall: box((W - t, -L, 0), (W, L, H))
    if gable:
        for y in (-L, L): mesh([(-W, y, H), (W, y, H), (0, y, R)], [(0, 1, 2)])
    k, o = (R - H) / W, .4
    mesh([(s * (W + o), y, H - o * k + lift) for s in (-1, 1) for y in (-L - o, L + o)] + [(0, y, R + lift) for y in (-L - o, L + o)], [(0, 4, 5, 1), (2, 3, 5, 4)])
    if chimney: box((-.3, -.3, 0), (.3, .3, 5))
    if porch: box((-W, -L - 3, 0), (W, -L, .1)); box((-W, -L - 3, 2.2), (W, -L, 2.3))
    bpy.ops.export_scene.gltf(filepath=os.path.join(out, name))
house("kin/house.glb"); house("ongkhoi/house.glb", chimney=True); house("hien/house.glb", porch=True)
house("lolung/house.glb", lift=.5); house("dauhoi/house.glb", gable=False); house("tuong/house.glb", wall=False); house("lolung2/house.glb", lift=.5, chimney=True)
"#;
    let proj = TempDir::new("pxh-house");
    let cases = [
        ("kin", true),
        ("ongkhoi", true),
        ("hien", true),
        ("lolung", false),
        ("dauhoi", false),
        ("tuong", false),
        ("lolung2", false),
    ];
    for (n, _) in cases {
        fs::create_dir_all(proj.0.join(n)).unwrap();
    }
    fs::write(proj.0.join("mk.py"), MAKE).unwrap();
    let blender = pxh::services::tools::blender_program().expect("máy này không có Blender");
    let full = std::path::absolute(&proj.0).unwrap();
    let r = std::process::Command::new(blender)
        .args(["-b", "--factory-startup", "--python-exit-code", "1", "-P"])
        .arg(full.join("mk.py"))
        .arg("--")
        .arg(&full)
        .output()
        .unwrap();
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stdout));
    std::thread::scope(|s| {
        for (n, closed) in cases {
            let root = full.join(n);
            s.spawn(move || {
                let got = house::check(&root, ".pxh/runs/r1-so-hinh");
                assert_eq!(got.is_ok(), closed, "{n}: {got:?}");
            });
        }
    });
}
