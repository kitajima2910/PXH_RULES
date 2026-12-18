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

    // 2. Sync all 7 adapters for a "game" project -> skills-capable agents receive all 4 skills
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
