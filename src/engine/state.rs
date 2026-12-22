//! Task state management: checkpoint nguyên tử vào `.pxh/runs/<id>.json`, resume, metrics.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::engine::context::CompiledContext;
use crate::engine::plan::{runnable, validate_dag, Status, Task};
use crate::engine::recovery::{classify_failure, decide, next_tier, signature, Action};
use crate::engine::verify::{now_secs, run_check, validate_check, Check};
use crate::error::{PxhError, Result};

pub const STATE_VERSION: u32 = 1;
const MAX_EVENTS: usize = 100;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContextSummary {
    pub selected_tokens: usize,
    pub full_corpus_tokens: usize,
    pub reduction: f32,
    pub items: Vec<String>,
}

impl From<&CompiledContext> for ContextSummary {
    fn from(c: &CompiledContext) -> Self {
        Self {
            selected_tokens: c.selected_tokens,
            full_corpus_tokens: c.full_corpus_tokens,
            reduction: c.reduction,
            items: c
                .items
                .iter()
                .map(|i| format!("{}:{}", i.kind, i.name))
                .collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Run {
    pub version: u32,
    pub id: String,
    pub prompt: String,
    pub created_at: u64,
    pub updated_at: u64,
    pub intent: String,
    pub level: String,
    pub read_only: bool,
    pub complexity: u8,
    pub context: ContextSummary,
    pub capability_notes: Vec<String>,
    pub tasks: Vec<Task>,
    pub escalations: u32,
    pub events: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Metrics {
    pub tasks_total: usize,
    pub tasks_done: usize,
    /// Task có evidence thực thi pass.
    pub tasks_verified: usize,
    /// Task done nhưng chỉ do agent tự khai (không có check).
    pub tasks_attested: usize,
    pub tasks_with_checks: usize,
    /// verified / total: tỷ lệ task được kiểm chứng bằng evidence.
    pub verification_coverage: f32,
    pub retries: u32,
    pub escalations: u32,
    pub deterministic_tasks: usize,
    pub context_reduction: f32,
    pub est_context_tokens: usize,
    pub verdict: &'static str,
}

pub fn runs_dir(project_root: &Path) -> PathBuf {
    project_root.join(".pxh").join("runs")
}

impl Run {
    pub fn event(&mut self, msg: impl Into<String>) {
        self.events.push(msg.into());
        if self.events.len() > MAX_EVENTS {
            let drop = self.events.len() - MAX_EVENTS;
            self.events.drain(0..drop);
        }
    }

    pub fn task_mut(&mut self, id: &str) -> Result<&mut Task> {
        self.tasks.iter_mut().find(|t| t.id == id).ok_or_else(|| {
            PxhError::Validation(format!("không có task '{id}' trong run {}", self.id))
        })
    }

    pub fn metrics(&self) -> Metrics {
        let total = self.tasks.len();
        let done = self
            .tasks
            .iter()
            .filter(|t| t.status == Status::Done)
            .count();
        let verified = self.tasks.iter().filter(|t| t.verified).count();
        let attested = self
            .tasks
            .iter()
            .filter(|t| t.status == Status::Done && !t.verified)
            .count();
        let with_checks = self.tasks.iter().filter(|t| !t.checks.is_empty()).count();
        let retries = self
            .tasks
            .iter()
            .map(|t| t.attempts.saturating_sub(1))
            .sum();
        let all_done = done == total && total > 0;
        let verdict = if verified == 0 {
            "Not Verified"
        } else if all_done && attested == 0 {
            "Verified"
        } else {
            "Partially Verified"
        };
        Metrics {
            tasks_total: total,
            tasks_done: done,
            tasks_verified: verified,
            tasks_attested: attested,
            tasks_with_checks: with_checks,
            verification_coverage: if total == 0 {
                0.0
            } else {
                verified as f32 / total as f32
            },
            retries,
            escalations: self.escalations,
            deterministic_tasks: self
                .tasks
                .iter()
                .filter(|t| t.executor == "deterministic")
                .count(),
            context_reduction: self.context.reduction,
            est_context_tokens: self.context.selected_tokens,
            verdict,
        }
    }

    /// Gắn check vào task (đã validate allowlist/path). Task đã verified sẽ phải verify lại.
    pub fn add_check(&mut self, task_id: &str, check: Check) -> Result<()> {
        validate_check(&check).map_err(PxhError::Validation)?;
        let t = self.task_mut(task_id)?;
        t.checks.push(check);
        if t.status == Status::Done {
            t.status = Status::Pending;
            t.verified = false;
        }
        self.event(format!("add-check {task_id}"));
        Ok(())
    }

    /// Gỡ check (1-based). Task đã verified phải verify/complete lại; lỗi Retry cũ bị xóa vì
    /// thuộc về check đã gỡ. Escalate/AskHuman giữ nguyên để không lách chốt chặn.
    pub fn remove_check(&mut self, task_id: &str, index: usize) -> Result<String> {
        let t = self.task_mut(task_id)?;
        if index == 0 || index > t.checks.len() {
            return Err(PxhError::Validation(format!(
                "task {task_id} có {} check; index hợp lệ: 1..={}",
                t.checks.len(),
                t.checks.len()
            )));
        }
        let removed = t.checks.remove(index - 1);
        if t.status == Status::Done {
            t.status = Status::Pending;
        }
        t.verified = false;
        if matches!(t.next_action, Some(Action::Retry { .. })) {
            t.next_action = None;
            t.last_signature = None;
            if t.status == Status::Failed {
                t.status = Status::Pending;
            }
        }
        let msg = format!("{task_id}: đã gỡ check [{index}] {}", removed.label());
        self.event(msg.clone());
        Ok(msg)
    }

    fn deps_done(&self, task_id: &str) -> Result<()> {
        let t = self
            .tasks
            .iter()
            .find(|t| t.id == task_id)
            .ok_or_else(|| PxhError::Validation(format!("không có task '{task_id}'")))?;
        let pending: Vec<&str> = t
            .depends_on
            .iter()
            .filter(|d| {
                !self
                    .tasks
                    .iter()
                    .any(|x| &x.id == *d && x.status == Status::Done)
            })
            .map(String::as_str)
            .collect();
        if pending.is_empty() {
            Ok(())
        } else {
            Err(PxhError::Validation(format!(
                "task {task_id} bị chặn bởi dependency chưa xong: {}",
                pending.join(", ")
            )))
        }
    }

    /// Xác nhận đã chuyển sang model đủ tier sau `Escalate`. Chỉ là cam kết của agent/người dùng
    /// (engine không biết model thật đang chạy), không phải bằng chứng. `AskHuman` không ack được.
    pub fn ack_task(&mut self, task_id: &str) -> Result<String> {
        let t = self.task_mut(task_id)?;
        match &t.next_action {
            Some(Action::Escalate { .. }) => {
                let focus = t
                    .evidence
                    .iter()
                    .rev()
                    .find(|e| !e.passed)
                    .map(|e| crate::engine::exec::focus_lines(&e.excerpt, 600))
                    .unwrap_or_default();
                let tier = t.tier.clone();
                t.next_action = Some(Action::Retry { focus });
                let msg = format!("{task_id}: ack escalate, tiếp tục ở tier {tier}");
                self.event(msg.clone());
                Ok(msg)
            }
            Some(Action::AskHuman { reason }) => Err(PxhError::Validation(format!(
                "task {task_id} cần người dùng quyết định, không tự ack được: {reason}"
            ))),
            _ => Err(PxhError::Validation(format!(
                "task {task_id} không có escalation nào cần ack"
            ))),
        }
    }

    /// Chạy mọi check của task, ghi evidence, áp dụng recovery policy khi fail.
    pub fn verify_task(&mut self, project_root: &Path, task_id: &str) -> Result<String> {
        self.deps_done(task_id)?;
        if let Some(Action::Escalate { to, .. }) = self
            .tasks
            .iter()
            .find(|t| t.id == task_id)
            .and_then(|t| t.next_action.clone())
        {
            return Err(PxhError::Validation(format!(
                "task {task_id} đang chờ escalate lên tier `{to}`: đổi sang model đủ tier rồi chạy `pxh engine ack {task_id}` trước khi verify"
            )));
        }
        let checks = self.task_mut(task_id)?.checks.clone();
        if checks.is_empty() {
            return Err(PxhError::Validation(format!(
                "task {task_id} chưa có check deterministic: dùng `pxh engine add-check` hoặc `pxh engine complete` (sẽ chỉ được tính là attested, không phải verified)"
            )));
        }
        let results: Vec<_> = checks.iter().map(|c| run_check(project_root, c)).collect();
        let all_pass = results.iter().all(|e| e.passed);
        let failing = results.iter().find(|e| !e.passed).cloned();

        let mut escalated = false;
        let msg;
        {
            let t = self.task_mut(task_id)?;
            t.attempts += 1;
            t.attempts_at_tier += 1;
            t.evidence.extend(results.iter().cloned());
            if t.evidence.len() > 40 {
                let d = t.evidence.len() - 40;
                t.evidence.drain(0..d);
            }
            if all_pass {
                t.status = Status::Done;
                t.verified = true;
                t.next_action = None;
                msg = format!("{task_id}: PASS ({} check, evidence đã ghi)", results.len());
            } else {
                let f = failing.expect("có check fail");
                t.status = Status::Failed;
                t.verified = false;
                let sig = signature(&f);
                let action = decide(
                    classify_failure(&f),
                    &t.tier,
                    t.attempts_at_tier,
                    &sig,
                    t.last_signature.as_deref(),
                    &f.excerpt,
                );
                t.last_signature = Some(sig);
                if let Action::Escalate { to, .. } = &action {
                    t.tier = to.clone();
                    t.attempts_at_tier = 0;
                    escalated = true;
                }
                msg = format!("{task_id}: FAIL [{}] -> {}", f.check, describe(&action));
                t.next_action = Some(action);
            }
        }
        if escalated {
            self.escalations += 1;
        }
        self.event(msg.clone());
        Ok(msg)
    }

    /// Đánh dấu xong cho task không có check. Chỉ là *attested*, không bao giờ *verified*.
    pub fn complete_task(&mut self, task_id: &str, note: &str) -> Result<String> {
        self.deps_done(task_id)?;
        if note.trim().is_empty() {
            return Err(PxhError::Validation(
                "cần --note mô tả kết quả/bằng chứng của bước này".into(),
            ));
        }
        let t = self.task_mut(task_id)?;
        if !t.checks.is_empty() && !t.verified {
            return Err(PxhError::Validation(format!(
                "task {task_id} có check: chạy `pxh engine verify {task_id}` thay vì tự khai báo"
            )));
        }
        t.status = Status::Done;
        t.note = Some(note.trim().to_string());
        t.attempts += 1;
        let msg = format!(
            "{task_id}: DONE ({})",
            if t.verified {
                "verified"
            } else {
                "attested - không có evidence thực thi"
            }
        );
        self.event(msg.clone());
        Ok(msg)
    }

    pub fn escalate_manually(&mut self, task_id: &str, reason: &str) -> Result<String> {
        let t = self.task_mut(task_id)?;
        let to = next_tier(&t.tier).ok_or_else(|| {
            PxhError::Validation(format!("task {task_id} đã ở tier cao nhất ({})", t.tier))
        })?;
        t.tier = to.into();
        t.attempts_at_tier = 0;
        t.next_action = None;
        self.escalations += 1;
        let msg = format!("{task_id}: escalate -> {to} ({reason})");
        self.event(msg.clone());
        Ok(msg)
    }
}

fn describe(a: &Action) -> String {
    match a {
        Action::Retry { focus } => format!(
            "RETRY cùng tier, context thu hẹp vào lỗi: {}",
            crate::engine::exec::headline(focus)
        ),
        Action::Escalate { to, reason } => format!("ESCALATE -> {to} ({reason})"),
        Action::AskHuman { reason } => format!("ASK HUMAN ({reason})"),
    }
}

pub fn new_run_id(project_root: &Path) -> String {
    let secs = now_secs();
    let dir = runs_dir(project_root);
    let mut n = 0;
    loop {
        let id = if n == 0 {
            format!("r{secs:010}")
        } else {
            format!("r{secs:010}-{n}")
        };
        if !dir.join(format!("{id}.json")).exists() {
            return id;
        }
        n += 1;
    }
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// Checkpoint: ghi tạm rồi rename để không bao giờ để lại state nửa chừng.
pub fn save(project_root: &Path, run: &mut Run) -> Result<PathBuf> {
    if !valid_id(&run.id) {
        return Err(PxhError::Validation(format!(
            "run id không hợp lệ: {}",
            run.id
        )));
    }
    run.updated_at = now_secs();
    let dir = runs_dir(project_root);
    fs::create_dir_all(&dir)?;
    let dest = dir.join(format!("{}.json", run.id));
    let tmp = dir.join(format!("{}.json.tmp", run.id));
    fs::write(&tmp, serde_json::to_string_pretty(run)?)?;
    fs::rename(&tmp, &dest)?;
    Ok(dest)
}

pub fn load(project_root: &Path, id: Option<&str>) -> Result<Run> {
    let dir = runs_dir(project_root);
    let id = match id {
        Some(i) => i.to_string(),
        None => {
            let mut names: Vec<String> = fs::read_dir(&dir)
                .map_err(|_| {
                    PxhError::Validation("chưa có run nào (chạy `pxh engine plan <prompt>`)".into())
                })?
                .flatten()
                .filter_map(|e| {
                    e.file_name()
                        .to_str()
                        .and_then(|n| n.strip_suffix(".json"))
                        .map(String::from)
                })
                .collect();
            names.sort();
            names.pop().ok_or_else(|| {
                PxhError::Validation("chưa có run nào (chạy `pxh engine plan <prompt>`)".into())
            })?
        }
    };
    if !valid_id(&id) {
        return Err(PxhError::Validation(format!("run id không hợp lệ: {id}")));
    }
    let raw = fs::read_to_string(dir.join(format!("{id}.json")))
        .map_err(|_| PxhError::Validation(format!("không tìm thấy run '{id}'")))?;
    let run: Run = serde_json::from_str(&raw)?;
    if run.version > STATE_VERSION {
        return Err(PxhError::Validation(format!(
            "state version {} mới hơn bản pxh này hỗ trợ ({STATE_VERSION})",
            run.version
        )));
    }
    validate_dag(&run.tasks).map_err(PxhError::Validation)?;
    // State có thể bị sửa tay: validate lại mọi check trước khi cho chạy.
    for t in &run.tasks {
        for c in &t.checks {
            validate_check(c)
                .map_err(|e| PxhError::Validation(format!("{}: check không hợp lệ ({e})", t.id)))?;
        }
    }
    Ok(run)
}

/// Tải mọi run hợp lệ (bỏ qua file hỏng) theo thứ tự thời gian.
pub fn load_all(project_root: &Path) -> Result<Vec<Run>> {
    let dir = runs_dir(project_root);
    let mut names: Vec<String> = fs::read_dir(&dir)
        .map_err(|_| {
            PxhError::Validation("chưa có run nào (chạy `pxh engine plan <prompt>`)".into())
        })?
        .flatten()
        .filter_map(|e| {
            e.file_name()
                .to_str()
                .and_then(|n| n.strip_suffix(".json"))
                .map(String::from)
        })
        .collect();
    names.sort();
    let runs: Vec<Run> = names
        .iter()
        .filter_map(|n| load(project_root, Some(n)).ok())
        .collect();
    if runs.is_empty() {
        return Err(PxhError::Validation("không có run hợp lệ nào".into()));
    }
    Ok(runs)
}

pub fn render_status(run: &Run) -> String {
    let m = run.metrics();
    let mut l = vec![
        format!("Run {} | {} / {} ({}) | prompt: {}", run.id, run.intent, run.level, if run.read_only { "Read-Only" } else { "Write-Allowed" }, run.prompt),
        format!(
            "Verdict: {} | done {}/{} | verified {} | attested {} | coverage {:.0}% | retries {} | escalations {}",
            m.verdict, m.tasks_done, m.tasks_total, m.tasks_verified, m.tasks_attested, m.verification_coverage * 100.0, m.retries, m.escalations
        ),
        format!("Context: ~{} token (giảm {:.0}% so với nạp toàn bộ) | model calls tiết kiệm: {} task deterministic", m.est_context_tokens, m.context_reduction * 100.0, m.deterministic_tasks),
    ];
    for n in &run.capability_notes {
        l.push(format!("Capability: {n}"));
    }
    let ready: Vec<&str> = runnable(&run.tasks).iter().map(|t| t.id.as_str()).collect();
    for t in &run.tasks {
        let mark = match (t.status, t.verified) {
            (Status::Done, true) => "[verified]",
            (Status::Done, false) => "[attested]",
            (Status::Failed, _) => "[FAILED]  ",
            (Status::Pending, _) if ready.contains(&t.id.as_str()) => "[ready]   ",
            (Status::Pending, _) => "[blocked] ",
        };
        l.push(format!(
            "{mark} {} - {} (tier {}, {}; deps: {})",
            t.id,
            t.title,
            t.tier,
            t.executor,
            if t.depends_on.is_empty() {
                "-".into()
            } else {
                t.depends_on.join(",")
            }
        ));
        if t.status != Status::Done {
            for a in &t.acceptance {
                l.push(format!("      - AC: {a}"));
            }
            for (i, c) in t.checks.iter().enumerate() {
                l.push(format!("      - check[{}]: {}", i + 1, c.label()));
            }
        }
        if let Some(a) = &t.next_action {
            l.push(format!("      => {}", describe(a)));
        }
    }
    l.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::intent::classify;
    use crate::engine::plan::decompose;

    fn tmp(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("pxh-state-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    fn make_run(root: &Path) -> Run {
        let c = classify("implement a cache layer for the parser", "tools");
        Run {
            version: STATE_VERSION,
            id: new_run_id(root),
            prompt: "p".into(),
            created_at: 0,
            updated_at: 0,
            intent: c.intent.into(),
            level: c.level.into(),
            read_only: c.read_only,
            complexity: c.complexity,
            context: ContextSummary {
                selected_tokens: 100,
                full_corpus_tokens: 1000,
                reduction: 0.9,
                items: vec![],
            },
            capability_notes: vec![],
            tasks: decompose(&c, root, false),
            escalations: 0,
            events: vec![],
        }
    }

    #[test]
    fn save_load_roundtrip_and_latest() {
        let root = tmp("rt");
        let mut run = make_run(&root);
        save(&root, &mut run).unwrap();
        let loaded = load(&root, None).unwrap();
        assert_eq!(loaded.id, run.id);
        assert_eq!(loaded.tasks.len(), run.tasks.len());
        assert!(load(&root, Some("../evil")).is_err());
    }

    #[test]
    fn verify_pass_marks_verified_and_unblocks_next() {
        let root = tmp("pass");
        let mut run = make_run(&root);
        fs::write(root.join("x.txt"), "ok").unwrap();
        let id0 = run.tasks[0].id.clone();
        run.add_check(
            &id0,
            Check::FileExists {
                path: "x.txt".into(),
            },
        )
        .unwrap();
        run.verify_task(&root, &id0).unwrap();
        assert!(run.tasks[0].verified && run.tasks[0].status == Status::Done);
        assert_eq!(runnable(&run.tasks)[0].id, run.tasks[1].id);
    }

    #[test]
    fn blocked_by_dependency_and_complete_requires_note() {
        let root = tmp("blk");
        let mut run = make_run(&root);
        let id1 = run.tasks[1].id.clone();
        assert!(run.complete_task(&id1, "x").is_err());
        let id0 = run.tasks[0].id.clone();
        assert!(run.complete_task(&id0, " ").is_err());
        run.complete_task(&id0, "đã xác định TARGET").unwrap();
        assert_eq!(run.metrics().verdict, "Not Verified");
        assert_eq!(run.metrics().tasks_attested, 1);
    }

    #[test]
    fn failure_retries_then_escalates_then_asks_human() {
        let root = tmp("fail");
        let mut run = make_run(&root);
        let id0 = run.tasks[0].id.clone();
        run.add_check(
            &id0,
            Check::FileExists {
                path: "missing.txt".into(),
            },
        )
        .unwrap();
        run.verify_task(&root, &id0).unwrap();
        assert!(matches!(
            run.tasks[0].next_action,
            Some(Action::Retry { .. })
        ));
        // Cùng chữ ký lỗi lần 2 -> escalate
        run.verify_task(&root, &id0).unwrap();
        assert!(matches!(
            run.tasks[0].next_action,
            Some(Action::Escalate { .. })
        ));
        assert_eq!(run.escalations, 1);
        assert_eq!(run.tasks[0].tier, "standard");
        // Chưa ack thì không được verify tiếp (chốt chặn escalate).
        assert!(run
            .verify_task(&root, &id0)
            .unwrap_err()
            .to_string()
            .contains("ack"));
        run.ack_task(&id0).unwrap();
        assert!(matches!(
            run.tasks[0].next_action,
            Some(Action::Retry { .. })
        ));
        run.verify_task(&root, &id0).unwrap();
        assert_eq!(run.tasks[0].tier, "premium");
        run.ack_task(&id0).unwrap();
        run.verify_task(&root, &id0).unwrap();
        // AskHuman không tự ack được.
        assert!(run.ack_task(&id0).is_err());
        assert!(matches!(
            run.tasks[0].next_action,
            Some(Action::AskHuman { .. })
        ));
        assert!(!run.tasks[0].verified);
    }

    #[test]
    fn tampered_state_with_bad_check_is_rejected_on_load() {
        let root = tmp("tamper");
        let mut run = make_run(&root);
        run.tasks[0].checks.push(Check::Command {
            program: "rm".into(),
            args: vec!["-rf".into(), ".".into()],
        });
        save(&root, &mut run).unwrap();
        assert!(load(&root, None).is_err());
    }

    #[test]
    fn remove_check_resets_state_and_validates_index() {
        let root = tmp("rm");
        let mut run = make_run(&root);
        let id0 = run.tasks[0].id.clone();
        run.add_check(
            &id0,
            Check::FileExists {
                path: "missing.txt".into(),
            },
        )
        .unwrap();
        run.verify_task(&root, &id0).unwrap();
        assert_eq!(run.tasks[0].status, Status::Failed);
        assert!(run.remove_check(&id0, 0).is_err());
        assert!(run.remove_check(&id0, 2).is_err());
        run.remove_check(&id0, 1).unwrap();
        assert!(run.tasks[0].checks.is_empty());
        assert_eq!(run.tasks[0].status, Status::Pending);
        assert!(run.tasks[0].next_action.is_none());
        // Không thể dùng rm-check để lách chốt chặn Escalate.
        run.add_check(
            &id0,
            Check::FileExists {
                path: "missing.txt".into(),
            },
        )
        .unwrap();
        // attempts_at_tier vẫn giữ lượt thử trước đó nên lần fail này đã chạm ngưỡng.
        run.verify_task(&root, &id0).unwrap();
        assert!(matches!(
            run.tasks[0].next_action,
            Some(Action::Escalate { .. })
        ));
        run.remove_check(&id0, 1).unwrap();
        assert!(matches!(
            run.tasks[0].next_action,
            Some(Action::Escalate { .. })
        ));
    }

    #[test]
    fn no_checks_cannot_verify() {
        let root = tmp("nochk");
        let mut run = make_run(&root);
        let id0 = run.tasks[0].id.clone();
        assert!(run.verify_task(&root, &id0).is_err());
    }
}
