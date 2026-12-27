use std::fs;
use std::path::Path;

use clap::{Parser, Subcommand};

use crate::assets::{
    ADAPTER_MANIFESTS, CORE_RULES, DOC_TEMPLATES, PXH_HMC_MD, SCHEMAS, SECURITY_POLICY_JSON,
    SHARED_SPECIALIST_SKILLS, SKILLS_REGISTRY_JSON, TOOLS_REGISTRY_JSON, WORKFLOWS,
};
use crate::config::{get_global_dir, resolve_config, PXH_VERSION};
use crate::engine::cli::{handle_engine, verify_with, EngineAction};
use crate::error::{PxhError, Result};
use crate::services::adapters::{load_adapters, sync_adapters};
use crate::services::clean;
use crate::services::engineering::{
    build_review_report, detect_test_runners, init_project_doc, inspect_project_docs,
    run_detected_tests,
};
use crate::services::project::{
    classify_intent_and_workflow, detect_project_context, render_dashboard,
};
use crate::services::skills::{audit_external_candidate, discover_skills, read_skill};
use crate::services::tools::{load_tools_registry, probe_capabilities};

#[derive(Parser, Debug)]
#[command(
    name = "pxh",
    version = PXH_VERSION,
    about = "PXH-HMC - Universal AI Engineering System CLI"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Install Global PXH into ~/.pxh/ (%USERPROFILE%\.pxh\)
    Install,
    /// Initialize .pxh/ in the current project
    Init {
        /// Comma-separated list of agent adapters (e.g. antigravity,claude-code,cursor)
        #[arg(long)]
        agents: Option<String>,
        /// Project type: auto, website, game, tools, app, android
        #[arg(long = "type", default_value = "auto")]
        project_type: String,
    },
    /// Update Global PXH core files while preserving user config and overrides
    Update,
    /// Sync Global and Project-local config to Agent Adapters
    Sync {
        /// Comma-separated list of agent adapters
        #[arg(long)]
        agents: Option<String>,
    },
    /// Check PXH installation, config, security lock, and real-time tool availability
    Doctor,
    /// Discover and audit skills
    Skills {
        #[command(subcommand)]
        action: Option<SkillsAction>,
    },
    /// Probe tool capabilities and integrations
    Tools,
    /// Validate schemas, adapters, registry, and configuration
    Validate,
    /// Run /pxh-hmc Orchestrator and render real-time Dashboard
    Hmc {
        /// Optional task prompt for intent classification
        prompt: Vec<String>,
    },
    /// Inspect or initialize SPEC.md
    Spec {
        /// Create SPEC.md from template if missing (never overwrites existing)
        #[arg(long)]
        init: bool,
    },
    /// Inspect or initialize ROADMAP.md
    Roadmap {
        /// Create ROADMAP.md from template if missing (never overwrites existing)
        #[arg(long)]
        init: bool,
    },
    /// Inspect or initialize TASKS.md
    Tasks {
        /// Create TASKS.md from template if missing (never overwrites existing)
        #[arg(long)]
        init: bool,
    },
    /// Display Independent Review checklist and real-time git working tree status
    Review,
    /// PXH Intelligence Engine: context compiler, task plan, verify, recovery, resume
    Engine {
        #[command(subcommand)]
        action: EngineAction,
    },
    /// Benchmark nhỏ: đo engine bằng fixture oracle, hoặc tạo/chấm bài cho model bất kỳ
    Bench {
        #[command(subcommand)]
        action: Option<BenchAction>,
    },
    /// Dọn đồ tạm trong Temp và CLAUDE-TEMP: mặc định chỉ đếm, giữ repo chưa lưu và đồ đang mở
    Clean {
        /// Thư mục tạm cần xem (lặp lại được); mặc định Temp của hệ thống và CLAUDE_CODE_TMPDIR
        #[arg(long)]
        root: Vec<String>,
        /// Giữ mọi thứ có file mới hơn số ngày này
        #[arg(long, default_value_t = 7, value_parser = clap::value_parser!(u64).range(0..=3650))]
        days: u64,
        /// Chỉ những tên khớp, cách nhau bằng dấu phẩy, dùng được `*`
        #[arg(long, value_delimiter = ',')]
        only: Vec<String>,
        /// Xóa cả repo còn thay đổi chưa commit hoặc chưa push
        #[arg(long)]
        include_repos: bool,
        /// Xóa đúng danh sách đã cho người dùng xem: đưa mã in ở cuối bảng
        #[arg(long, value_name = "MÃ")]
        delete: Option<String>,
    },
    /// Inspect test strategy and optionally run detected project tests
    Test {
        /// Execute the detected test runner
        #[arg(long)]
        run: bool,
    },
}

#[derive(Subcommand, Debug)]
pub enum BenchAction {
    /// Chạy fixture oracle (deterministic): intent, context recall/locus, verify fail->pass
    Run {
        #[arg(long)]
        json: bool,
    },
    /// Tạo các bài code có lỗi/thiếu vào thư mục rỗng để agent/model tự làm
    Prepare { dir: String },
    /// Chấm các bài trong thư mục bằng test thật
    Grade {
        dir: String,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand, Debug)]
pub enum SkillsAction {
    /// List discovered skills in priority order
    List,
    /// Audit an external skill candidate JSON file without executing it
    Inspect {
        /// Path to candidate JSON file
        file: String,
    },
    /// Print the full SKILL.md of one skill
    Show {
        /// Skill id, as printed by `pxh skills`
        id: String,
    },
}

/// Đầu ra đang trỏ vào `/dev/null` hoặc `NUL`.
fn output_is_discarded() -> bool {
    use std::io::IsTerminal;
    let out = std::io::stdout();
    if out.is_terminal() {
        return false;
    }
    #[cfg(windows)]
    {
        use std::os::windows::io::AsHandle;
        // Đo trên Windows: chỉ `NUL` từ chối hỏi thông tin với mã 1 (ERROR_INVALID_FUNCTION); pipe và file thì trả lời.
        out.as_handle().try_clone_to_owned().is_ok_and(|h| {
            fs::File::from(h)
                .metadata()
                .is_err_and(|e| e.raw_os_error() == Some(1))
        })
    }
    #[cfg(unix)]
    {
        use std::os::{fd::AsFd, unix::fs::MetadataExt};
        let null = fs::metadata("/dev/null").map(|m| m.rdev());
        out.as_fd().try_clone_to_owned().is_ok_and(|h| {
            fs::File::from(h)
                .metadata()
                .is_ok_and(|m| m.rdev() != 0 && null.is_ok_and(|n| n == m.rdev()))
        })
    }
    #[cfg(not(any(windows, unix)))]
    false
}

fn write_embedded_file(base_dir: &Path, rel_path: &str, content: &str) -> Result<()> {
    let dest = base_dir.join(rel_path);
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(dest, content)?;
    Ok(())
}

fn install_or_update_global(global_dir: &Path, is_update: bool) -> Result<String> {
    fs::create_dir_all(global_dir)?;
    fs::create_dir_all(global_dir.join("overrides"))?;
    fs::create_dir_all(global_dir.join("skills"))?;

    write_embedded_file(
        global_dir,
        "core/security-policy.json",
        SECURITY_POLICY_JSON,
    )?;
    write_embedded_file(global_dir, "registry/tools.json", TOOLS_REGISTRY_JSON)?;
    write_embedded_file(global_dir, "registry/skills.json", SKILLS_REGISTRY_JSON)?;

    for (rel, content) in CORE_RULES {
        write_embedded_file(global_dir, rel, content)?;
    }
    for (rel, content) in SCHEMAS {
        write_embedded_file(global_dir, rel, content)?;
    }
    for (rel, content) in WORKFLOWS {
        write_embedded_file(global_dir, rel, content)?;
    }
    for (rel, content) in ADAPTER_MANIFESTS {
        write_embedded_file(global_dir, rel, content)?;
    }
    for (name, content) in DOC_TEMPLATES {
        write_embedded_file(global_dir, &format!("core/templates/docs/{name}"), content)?;
    }
    for (skill_id, content) in SHARED_SPECIALIST_SKILLS {
        write_embedded_file(global_dir, &format!("skills/{skill_id}/SKILL.md"), content)?;
    }

    let config_path = global_dir.join("config.json");
    if !config_path.exists() {
        let default_global = serde_json::json!({
            "schemaVersion": "1.0.0",
            "version": PXH_VERSION,
            "language": "vi",
            "defaultWorkflowLevel": "standard",
            "trustedSkillSources": ["local", "global", "official-pxh"],
            "preferredAgents": ["antigravity", "claude-code"]
        });
        fs::write(
            &config_path,
            format!("{}\n", serde_json::to_string_pretty(&default_global)?),
        )?;
    }

    let version_meta = serde_json::json!({
        "version": PXH_VERSION,
        "schemaVersion": "1.0.0"
    });
    fs::write(
        global_dir.join("version.json"),
        format!("{}\n", serde_json::to_string_pretty(&version_meta)?),
    )?;

    if is_update {
        Ok(format!(
            "PXH-HMC v{PXH_VERSION} updated in {} (user config & overrides preserved)",
            global_dir.display()
        ))
    } else {
        Ok(format!(
            "PXH-HMC v{PXH_VERSION} installed to {}",
            global_dir.display()
        ))
    }
}

pub fn handle_install(global_dir: &Path) -> Result<String> {
    install_or_update_global(global_dir, false)
}

pub fn handle_update(global_dir: &Path) -> Result<String> {
    install_or_update_global(global_dir, true)
}

pub fn handle_init(
    project_root: &Path,
    agents_arg: Option<&str>,
    project_type_arg: &str,
) -> Result<String> {
    let pxh_dir = project_root.join(".pxh");
    fs::create_dir_all(pxh_dir.join("skills"))?;

    let config_path = pxh_dir.join("config.json");
    let legacy_path = project_root.join("PXH_HMC.md");
    let legacy_detected = legacy_path.exists() && !config_path.exists();
    let detected = detect_project_context(project_root);

    let agents: Vec<String> = if let Some(raw) = agents_arg {
        raw.split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .collect()
    } else if !detected.detected_agents.is_empty() {
        detected.detected_agents.clone()
    } else {
        vec!["antigravity".to_string()]
    };

    let project_name = project_root
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("pxh-project")
        .to_string();

    if !config_path.exists() {
        let project_cfg = serde_json::json!({
            "schemaVersion": "1.0.0",
            "projectName": project_name,
            "projectType": project_type_arg,
            "language": "vi",
            "workflowLevel": "auto",
            "agents": agents,
            "legacyDetected": legacy_detected
        });
        fs::write(
            &config_path,
            format!("{}\n", serde_json::to_string_pretty(&project_cfg)?),
        )?;
    }

    if !legacy_path.exists() {
        fs::write(&legacy_path, PXH_HMC_MD)?;
    }

    let effective_type = if project_type_arg == "auto" {
        detected.project_type.as_str()
    } else {
        project_type_arg
    };

    let synced = sync_adapters(project_root, &agents, effective_type)?;

    let mut lines = vec![
        format!("Initialized PXH-HMC in {}", project_root.display()),
        format!("Project Type: {effective_type}"),
        format!(
            "Agents Synced: {} ({} targets)",
            agents.join(", "),
            synced.len()
        ),
    ];
    if legacy_detected {
        lines.push("Migration: Legacy PXH_HMC.md detected and preserved.".to_string());
    }
    Ok(lines.join("\n"))
}

pub fn handle_sync(
    project_root: &Path,
    global_dir: &Path,
    agents_arg: Option<&str>,
) -> Result<String> {
    let resolved = resolve_config(project_root, Some(global_dir))?;
    let detected = detect_project_context(project_root);

    let agents: Vec<String> = if let Some(raw) = agents_arg {
        raw.split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .collect()
    } else if let Some(arr) = resolved.merged.get("agents").and_then(|v| v.as_array()) {
        arr.iter()
            .filter_map(|x| x.as_str().map(ToString::to_string))
            .collect()
    } else if !detected.detected_agents.is_empty() {
        detected.detected_agents.clone()
    } else {
        vec!["antigravity".to_string()]
    };

    let effective_type = resolved
        .merged
        .get("projectType")
        .and_then(|v| v.as_str())
        .filter(|s| *s != "auto")
        .unwrap_or(detected.project_type.as_str());

    let synced = sync_adapters(project_root, &agents, effective_type)?;
    Ok(format!(
        "Synced {} adapter target(s) for [{}].",
        synced.len(),
        agents.join(", ")
    ))
}

pub fn handle_doctor(project_root: &Path, global_dir: &Path) -> Result<(String, bool)> {
    let resolved = resolve_config(project_root, Some(global_dir))?;
    let caps = probe_capabilities(project_root, global_dir)?;
    let available_tools: Vec<String> = caps
        .iter()
        .filter(|c| c.available)
        .map(|c| c.id.clone())
        .collect();

    let project_status = if resolved.project_initialized {
        "OK (.pxh/config.json)"
    } else if resolved.legacy_detected {
        "LEGACY PXH_HMC.md"
    } else {
        "NOT INITIALIZED"
    };

    let mut lines = vec![
        "PXH-HMC Doctor Report:".to_string(),
        format!("- CLI Version    : v{}", resolved.version),
        format!(
            "- Global (~/.pxh): {} ({})",
            if resolved.global_installed {
                "OK"
            } else {
                "NOT INSTALLED"
            },
            resolved.global_dir.display()
        ),
        format!("- Project (.pxh) : {project_status}"),
        format!(
            "- Security Lock  : {}",
            if resolved.security_locked {
                "LOCKED (Global Enforced)"
            } else {
                "ERROR"
            }
        ),
        format!("- Schema Errors  : {}", resolved.validation_errors.len()),
        format!(
            "- Available Tools: {}",
            if available_tools.is_empty() {
                "none".to_string()
            } else {
                available_tools.join(", ")
            }
        ),
    ];

    if !resolved.security_violations.is_empty() {
        lines.push(format!(
            "- Security Violations Blocked: {}",
            resolved.security_violations.len()
        ));
    }

    lines.extend(crate::services::environment::render(project_root));

    let ok = resolved.validation_errors.is_empty();
    Ok((lines.join("\n"), ok))
}

pub fn handle_tools(project_root: &Path, global_dir: &Path) -> Result<String> {
    let caps = probe_capabilities(project_root, global_dir)?;
    let mut lines = vec!["PXH-HMC Tool Capabilities (Probed Real-Time):".to_string()];
    for cap in caps {
        let status = match cap.active_provider {
            Some(ref p) => format!("AVAILABLE ({p}) [evidence: {}]{}", cap.evidence, cap.at()),
            None => format!("UNAVAILABLE (fallback: {})", cap.fallback),
        };
        lines.push(format!("- {}: {status}", cap.id));
        lines.extend(cap.install_hint().map(|h| format!("    {h}")));
    }
    Ok(lines.join("\n"))
}

pub fn handle_skills(
    project_root: &Path,
    global_dir: &Path,
    action: Option<SkillsAction>,
) -> Result<String> {
    match action {
        Some(SkillsAction::Inspect { file }) => {
            let path = project_root.join(file);
            let raw = fs::read_to_string(path)?;
            let candidate: serde_json::Value = serde_json::from_str(&raw)?;
            let report = audit_external_candidate(&candidate);
            Ok(serde_json::to_string_pretty(&report)?)
        }
        Some(SkillsAction::Show { id }) => {
            let text = read_skill(project_root, global_dir, &id)?;
            if output_is_discarded() {
                eprintln!("CHƯA TÍNH LÀ ĐÃ ĐỌC `{id}`: nội dung bị bỏ đi (`> /dev/null`). Chạy lại không chuyển hướng rồi đọc.");
            } else {
                crate::engine::state::note_skill_read(project_root, &id);
            }
            Ok(text)
        }
        _ => {
            let skills = discover_skills(project_root, global_dir)?;
            let mut lines = vec![format!("Discovered {} skill(s):", skills.len())];
            for s in skills {
                lines.push(format!(
                    "- [{}] {} ({}) | trusted={} | license={}",
                    s.scope, s.id, s.name, s.trusted, s.license
                ));
            }
            Ok(lines.join("\n"))
        }
    }
}

pub fn handle_validate(project_root: &Path, global_dir: &Path) -> Result<String> {
    let adapters = load_adapters()?;
    let _tools = load_tools_registry(global_dir)?;
    let resolved = resolve_config(project_root, Some(global_dir))?;

    if !resolved.validation_errors.is_empty() {
        return Err(PxhError::Validation(resolved.validation_errors.join("; ")));
    }

    Ok(format!(
        "Validation PASSED ({} adapters, tools registry, schemas & config).",
        adapters.len()
    ))
}

pub fn handle_doc_command(project_root: &Path, doc_name: &str, init: bool) -> Result<String> {
    if init {
        return init_project_doc(project_root, doc_name);
    }
    let docs = inspect_project_docs(project_root);
    let status = docs.iter().find(|d| d.name == doc_name);
    match status {
        Some(s) if s.exists => Ok(format!(
            "{doc_name}: PRESENT at {}",
            s.path
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_default()
        )),
        _ => Ok(format!(
            "{doc_name}: NOT PRESENT (run `pxh {} --init` to create from template if needed)",
            doc_name.trim_end_matches(".md").to_lowercase()
        )),
    }
}

pub fn handle_review(project_root: &Path) -> String {
    let ctx = detect_project_context(project_root);
    build_review_report(project_root, &ctx.detected_agents)
}

pub fn handle_test(project_root: &Path, run: bool) -> Result<(String, bool)> {
    if run {
        return run_detected_tests(project_root);
    }
    let runners = detect_test_runners(project_root);
    if runners.is_empty() {
        return Ok((
            "Detected Test Runner: none\nVerification Status: Not Verified".to_string(),
            true,
        ));
    }
    let mut out = String::new();
    for r in &runners {
        out.push_str(&format!(
            "Detected Test Runner: {} (`{}`)\nBinary Available: {}\n",
            r.name,
            r.command_line(),
            r.available
        ));
        if let Some(n) = r.ask.as_ref().or(r.note.as_ref()) {
            out.push_str(&format!("Note: {n}\n"));
        }
    }
    out.push_str("Verification Status: Not Verified (pass `--run` to execute)");
    Ok((out, true))
}

pub fn handle_bench(project_root: &Path, action: Option<BenchAction>) -> Result<String> {
    use crate::engine::bench;
    match action.unwrap_or(BenchAction::Run { json: false }) {
        BenchAction::Run { json } => {
            let r = bench::run()?;
            let out = if json {
                serde_json::to_string_pretty(&r)?
            } else {
                bench::render_report(&r)
            };
            if r.all_passed {
                Ok(out)
            } else {
                Err(PxhError::Validation(out))
            }
        }
        BenchAction::Prepare { dir } => bench::prepare(&project_root.join(dir)),
        BenchAction::Grade { dir, json } => {
            let rows = bench::grade(&project_root.join(dir))?;
            if json {
                Ok(serde_json::to_string_pretty(&rows)?)
            } else {
                Ok(bench::render_grade(&rows))
            }
        }
    }
}

pub fn handle_hmc(project_root: &Path, global_dir: &Path, prompt: &str) -> Result<String> {
    let resolved = resolve_config(project_root, Some(global_dir))?;
    let ctx = detect_project_context(project_root);
    let caps = probe_capabilities(project_root, global_dir)?;
    let skills = discover_skills(project_root, global_dir)?;
    let (intent, level, read_only) = classify_intent_and_workflow(prompt, &ctx.project_type);

    let dashboard = render_dashboard(
        &resolved,
        &ctx,
        &caps,
        skills.len(),
        intent,
        level,
        read_only,
    );
    let class = crate::engine::intent::classify(prompt, &ctx.project_type);
    let unverified: Vec<&str> = caps
        .iter()
        .filter(|c| c.available && !c.verified())
        .map(|c| c.id.as_str())
        .collect();
    Ok(format!(
        "{dashboard}\nEngine         : confidence {:.2} | complexity {}/10 | tier gợi ý {} | domains {}{}\nUnverified Cap : {}\nEngine Commands: pxh engine context | plan | status | resume | add-check | rm-check | verify | complete | ack | escalate | report | pxh bench run|prepare|grade",
        class.confidence,
        class.complexity,
        crate::engine::recovery::tier_for_complexity(class.complexity),
        if class.domains.is_empty() { "-".to_string() } else { class.domains.join(",") },
        if class.recognized { String::new() } else { format!("\nCẢNH BÁO        : {}", crate::engine::intent::UNRECOGNIZED_WARNING) },
        if unverified.is_empty() { "none".to_string() } else { format!("{} (chỉ khai báo, chưa chứng minh chạy được)", unverified.join(", ")) },
    ))
}

pub fn dispatch(
    cli: Cli,
    project_root: &Path,
    global_dir_override: Option<&Path>,
) -> Result<String> {
    let global_dir = match global_dir_override {
        Some(p) => p.to_path_buf(),
        None => get_global_dir()?,
    };

    match cli.command {
        Commands::Install => handle_install(&global_dir),
        Commands::Init {
            agents,
            project_type,
        } => handle_init(project_root, agents.as_deref(), &project_type),
        Commands::Update => handle_update(&global_dir),
        Commands::Sync { agents } => handle_sync(project_root, &global_dir, agents.as_deref()),
        Commands::Doctor => {
            let (out, ok) = handle_doctor(project_root, &global_dir)?;
            if !ok {
                return Err(PxhError::Validation(out));
            }
            Ok(out)
        }
        Commands::Skills { action } => handle_skills(project_root, &global_dir, action),
        Commands::Tools => handle_tools(project_root, &global_dir),
        Commands::Validate => handle_validate(project_root, &global_dir),
        Commands::Hmc { prompt } => handle_hmc(project_root, &global_dir, &prompt.join(" ")),
        Commands::Spec { init } => handle_doc_command(project_root, "SPEC.md", init),
        Commands::Roadmap { init } => handle_doc_command(project_root, "ROADMAP.md", init),
        Commands::Tasks { init } => handle_doc_command(project_root, "TASKS.md", init),
        Commands::Review => Ok(handle_review(project_root)),
        Commands::Bench { action } => handle_bench(project_root, action),
        Commands::Engine {
            action: EngineAction::Verify { task, spec, run },
        } => match verify_with(project_root, &task, &spec, run.as_deref())? {
            (out, true) => Ok(out),
            (out, false) => Err(PxhError::CheckFailed(out)),
        },
        Commands::Engine { action } => handle_engine(project_root, &global_dir, action),
        Commands::Clean {
            root,
            days,
            only,
            include_repos,
            delete,
        } => clean::run(&clean::Options {
            roots: root.into_iter().map(Into::into).collect(),
            days,
            only: only.into_iter().filter(|s| !s.is_empty()).collect(),
            include_repos,
            delete,
        }),
        Commands::Test { run } => {
            let (out, ok) = handle_test(project_root, run)?;
            if !ok {
                return Err(PxhError::Validation(out));
            }
            Ok(out)
        }
    }
}
