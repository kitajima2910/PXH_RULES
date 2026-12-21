//! `pxh engine ...`: giao diện CLI cho Intelligence Engine.

use std::path::Path;

use clap::Subcommand;

use crate::engine::context::{compile, render as render_context, DEFAULT_TOKEN_BUDGET};
use crate::engine::intent::classify;
use crate::engine::plan::{decompose, validate_dag};
use crate::engine::state::{
    load, new_run_id, render_status, save, ContextSummary, Run, STATE_VERSION,
};
use crate::engine::verify::{now_secs, Check};
use crate::error::{PxhError, Result};
use crate::services::project::detect_project_context;
use crate::services::skills::discover_skills;
use crate::services::tools::probe_capabilities;

#[derive(Subcommand, Debug)]
pub enum EngineAction {
    /// Compile context tối thiểu (rules, skills, source) cho một prompt
    Context {
        prompt: Vec<String>,
        /// Ngân sách token ước lượng
        #[arg(long, default_value_t = DEFAULT_TOKEN_BUDGET)]
        budget: usize,
        /// Xuất JSON cho agent/tool khác
        #[arg(long)]
        json: bool,
    },
    /// Phân loại, compile context, phân rã task và tạo run có checkpoint
    Plan {
        prompt: Vec<String>,
        #[arg(long, default_value_t = DEFAULT_TOKEN_BUDGET)]
        budget: usize,
    },
    /// Xem trạng thái run (mặc định: run mới nhất)
    Status {
        #[arg(long)]
        run: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Resume: hiển thị task sẵn sàng tiếp theo của run (mặc định: run mới nhất)
    Resume {
        #[arg(long)]
        run: Option<String>,
    },
    /// Gắn check deterministic vào task: exists <path> | contains <path> <text> | cmd <program> [args...]
    AddCheck {
        task: String,
        #[arg(required = true)]
        spec: Vec<String>,
        #[arg(long)]
        run: Option<String>,
    },
    /// Chạy check của task, ghi evidence và áp dụng retry/escalation policy
    Verify {
        task: String,
        #[arg(long)]
        run: Option<String>,
    },
    /// Hoàn tất task không có check (chỉ được tính attested, không phải verified)
    Complete {
        task: String,
        #[arg(long)]
        note: String,
        #[arg(long)]
        run: Option<String>,
    },
    /// Nâng tier model của task thủ công (kèm lý do)
    Escalate {
        task: String,
        #[arg(long)]
        reason: String,
        #[arg(long)]
        run: Option<String>,
    },
}

fn join(prompt: &[String]) -> Result<String> {
    let p = prompt.join(" ");
    if p.trim().is_empty() {
        return Err(PxhError::Validation("cần nhập prompt/TARGET".into()));
    }
    Ok(p)
}

fn parse_check(spec: &[String]) -> Result<Check> {
    let bad = || {
        PxhError::Validation(
            "spec: exists <path> | contains <path> <text> | cmd <program> [args...] | tests | docs"
                .into(),
        )
    };
    match spec.first().map(String::as_str) {
        Some("exists") if spec.len() == 2 => Ok(Check::FileExists {
            path: spec[1].clone(),
        }),
        Some("contains") if spec.len() >= 3 => Ok(Check::FileContains {
            path: spec[1].clone(),
            needle: spec[2..].join(" "),
        }),
        Some("cmd") if spec.len() >= 2 => Ok(Check::Command {
            program: spec[1].clone(),
            args: spec[2..].to_vec(),
        }),
        Some("tests") if spec.len() == 1 => Ok(Check::TestRunner),
        Some("docs") if spec.len() == 1 => Ok(Check::DocSync),
        _ => Err(bad()),
    }
}

/// Ghi chú capability theo domain dựa trên evidence thực tế (không chỉ khai báo registry).
fn capability_notes(
    domains: &[&str],
    caps: &[crate::services::tools::CapabilityStatus],
) -> Vec<String> {
    let mut notes = Vec::new();
    for d in domains {
        let cap_id = match *d {
            "ui_ux" => "ui_design",
            "browser_qa" => "browser_qa",
            "database" => "database",
            "android" => "android",
            _ => continue,
        };
        if let Some(c) = caps.iter().find(|c| c.id == cap_id) {
            notes.push(match (&c.active_provider, c.verified()) {
                (Some(p), true) => format!("{cap_id}: dùng {p} [evidence: {}]", c.evidence),
                (Some(p), false) => format!("{cap_id}: {p} mới chỉ được KHAI BÁO, chưa chứng minh chạy được -> không tính là verified; fallback: {}", c.fallback),
                (None, _) => format!("{cap_id}: không có provider -> dùng fallback {}", c.fallback),
            });
        }
    }
    notes
}

pub fn handle_engine(
    project_root: &Path,
    global_dir: &Path,
    action: EngineAction,
) -> Result<String> {
    match action {
        EngineAction::Context {
            prompt,
            budget,
            json,
        } => {
            let p = join(&prompt)?;
            let pt = detect_project_context(project_root).project_type;
            let class = classify(&p, &pt);
            let skills = discover_skills(project_root, global_dir)?;
            let ctx = compile(&p, project_root, &pt, &class, &skills, budget);
            if json {
                Ok(serde_json::to_string_pretty(&ctx)?)
            } else {
                Ok(render_context(&ctx))
            }
        }
        EngineAction::Plan { prompt, budget } => {
            let p = join(&prompt)?;
            let pt = detect_project_context(project_root).project_type;
            let class = classify(&p, &pt);
            let skills = discover_skills(project_root, global_dir)?;
            let ctx = compile(&p, project_root, &pt, &class, &skills, budget);
            let caps = probe_capabilities(project_root, global_dir)?;
            let tasks = decompose(&class, project_root, !ctx.dropped_for_budget.is_empty());
            validate_dag(&tasks).map_err(PxhError::Validation)?;
            let mut run = Run {
                version: STATE_VERSION,
                id: new_run_id(project_root),
                prompt: p,
                created_at: now_secs(),
                updated_at: now_secs(),
                intent: class.intent.into(),
                level: class.level.into(),
                read_only: class.read_only,
                complexity: class.complexity,
                context: ContextSummary::from(&ctx),
                capability_notes: capability_notes(&class.domains, &caps),
                tasks,
                escalations: 0,
                events: vec![],
            };
            run.event(format!(
                "plan created ({} task, confidence {:.2})",
                run.tasks.len(),
                class.confidence
            ));
            let path = save(project_root, &mut run)?;
            Ok(format!(
                "{}\n\n{}\n\nCheckpoint: {}\nTiếp theo: `pxh engine resume` | gắn check: `pxh engine add-check <task> ...` | `pxh engine verify <task>`",
                render_context(&ctx),
                render_status(&run),
                path.display()
            ))
        }
        EngineAction::Status { run, json } => {
            let r = load(project_root, run.as_deref())?;
            if json {
                Ok(serde_json::to_string_pretty(
                    &serde_json::json!({ "run": r.id, "metrics": r.metrics(), "tasks": r.tasks }),
                )?)
            } else {
                Ok(render_status(&r))
            }
        }
        EngineAction::Resume { run } => {
            let r = load(project_root, run.as_deref())?;
            let ready = crate::engine::plan::runnable(&r.tasks);
            if ready.is_empty() {
                let m = r.metrics();
                return Ok(format!(
                    "Không còn task sẵn sàng. Verdict hiện tại: {}\n{}",
                    m.verdict,
                    render_status(&r)
                ));
            }
            let mut l = vec![format!(
                "Resume run {} - {} task sẵn sàng:",
                r.id,
                ready.len()
            )];
            for t in ready {
                l.push(format!(
                    "- {} ({}, tier {}, {} lần thử)",
                    t.id, t.title, t.tier, t.attempts
                ));
                for a in &t.acceptance {
                    l.push(format!("    AC: {a}"));
                }
                if let Some(a) = &t.next_action {
                    l.push(format!("    Recovery: {a:?}"));
                }
            }
            l.push(
                "Context cần nạp: `pxh engine context --json <prompt>` (đã tóm tắt trong run)."
                    .into(),
            );
            l.push(format!("Context items: {}", r.context.items.join(", ")));
            Ok(l.join("\n"))
        }
        EngineAction::AddCheck { task, spec, run } => {
            let mut r = load(project_root, run.as_deref())?;
            let check = parse_check(&spec)?;
            r.add_check(&task, check)?;
            save(project_root, &mut r)?;
            Ok(format!("Đã gắn check vào {task}."))
        }
        EngineAction::Verify { task, run } => {
            let mut r = load(project_root, run.as_deref())?;
            let out = r.verify_task(project_root, &task);
            // Checkpoint kể cả khi fail để giữ evidence.
            save(project_root, &mut r)?;
            let msg = out?;
            let m = r.metrics();
            Ok(format!(
                "{msg}\nVerdict hiện tại: {} (coverage {:.0}%)",
                m.verdict,
                m.verification_coverage * 100.0
            ))
        }
        EngineAction::Complete { task, note, run } => {
            let mut r = load(project_root, run.as_deref())?;
            let msg = r.complete_task(&task, &note)?;
            save(project_root, &mut r)?;
            Ok(msg)
        }
        EngineAction::Escalate { task, reason, run } => {
            let mut r = load(project_root, run.as_deref())?;
            let msg = r.escalate_manually(&task, &reason)?;
            save(project_root, &mut r)?;
            Ok(msg)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_check_variants() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert!(matches!(
            parse_check(&s(&["exists", "a"])).unwrap(),
            Check::FileExists { .. }
        ));
        assert!(
            matches!(parse_check(&s(&["contains", "a", "x", "y"])).unwrap(), Check::FileContains { needle, .. } if needle == "x y")
        );
        assert!(matches!(
            parse_check(&s(&["cmd", "cargo", "test"])).unwrap(),
            Check::Command { .. }
        ));
        assert!(parse_check(&s(&["bogus"])).is_err());
    }
}
