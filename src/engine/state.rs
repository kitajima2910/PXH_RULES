//! Task state management: checkpoint nguyên tử vào `.pxh/runs/<id>.json`, resume, metrics.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::engine::baseline;
use crate::engine::context::{is_test_path, CompiledContext};
use crate::engine::fingerprint;
use crate::engine::plan::{is_review_title, is_write_step, runnable, validate_dag, Status, Task};
use crate::engine::plan_doc;
use crate::engine::recovery::{
    classify_failure, decide, next_tier, signature, Action, FailureKind,
};
use crate::engine::repo::{changed_since, only_tests_changed, tests_changed};
use crate::engine::verify::NO_DOCS;
use crate::engine::verify::{
    now_secs, plan_evidence, run_check_since, runs_no_test, validate_check, Check, Evidence,
    NEEDS_CONSENT,
};
use crate::error::{PxhError, Result};

pub const STATE_VERSION: u32 = 1;
const MAX_EVENTS: usize = 100;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContextSummary {
    pub selected_tokens: usize,
    pub full_corpus_tokens: usize,
    pub reduction: f32,
    pub items: Vec<String>,
    #[serde(default)]
    pub no_source_match: bool,
    #[serde(default)]
    pub large_files: Vec<String>,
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
                .map(|i| format!("{}:{}", i.kind, i.location()))
                .collect(),
            no_source_match: c.no_source_match,
            large_files: c.large_files.clone(),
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
    /// Lỗi tài liệu đã có sẵn lúc tạo plan: Doc Sync liệt kê nhưng không chặn. Run cũ không có danh
    /// sách này nên vẫn chặn mọi lỗi.
    #[serde(default)]
    pub doc_baseline: Vec<String>,
    /// Kết quả test runner lúc tạo plan, trước khi sửa code.
    #[serde(default)]
    pub test_baseline: Option<Evidence>,
    /// Lúc tạo plan không nhận ra test runner nào của project.
    #[serde(default)]
    pub no_test_runner: bool,
    /// Khả năng test hỏng sẵn do dữ liệu test bị đổi sang CRLF.
    #[serde(default)]
    pub crlf_hint: Option<String>,
    /// Commit lúc tạo plan, để biết đã có mã nguồn nào được sửa chưa. Run cũ không có.
    #[serde(default)]
    pub start_commit: Option<String>,
    /// Task Build/Debug đã xong bước Implement mà chưa có mã nguồn nào thay đổi.
    #[serde(skip)]
    pub nothing_fixed: bool,
    /// Quy trình ngắn: đã sửa code mà không thấy file test nào thay đổi.
    #[serde(skip)]
    pub no_new_test: bool,
    /// Vì sao cả bộ test không chứng minh được gì ở run này (chậm, đã hỏng sẵn...). None = dùng được.
    #[serde(default)]
    pub suite_gap: Option<String>,
    /// Chỉ ghi file kế hoạch: dấu vân tay từng file lúc bắt đầu, để biết có file nào khác bị sửa.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub files_before: BTreeMap<String, String>,
    /// Thứ project cần mà máy chưa có, kèm lệnh cài (xem `services::environment`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environment: Option<String>,
    /// Skill đã được mở bằng `pxh skills show` từ lúc tạo plan. Nằm ở file riêng cạnh state.
    #[serde(skip)]
    pub skills_read: Vec<String>,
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
    /// Task từng verified nhưng mã nguồn đã đổi sau đó: không được tính là verified.
    pub tasks_stale: usize,
    /// Task done nhưng chỉ do agent tự khai (không có check, hoặc là review).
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

/// Đầu lý do khi check pass mà chưa sửa gì; cũng dùng để nhận ra lần thứ hai.
const NOT_REPRODUCED: &str = "CHƯA TÁI HIỆN ĐƯỢC LỖI";
/// Như trên, cho task thêm hoặc đổi tính năng.
const NOTHING_BUILT: &str = "CHƯA CÓ MÃ NGUỒN NÀO THAY ĐỔI";

/// Check đã pass nhưng chưa thử gì ngoài các ví dụ được giao.
const NO_VARIANTS: &str = "CHƯA THỬ BIẾN THỂ";

/// Retry không phải do sửa hỏng mà do còn thiếu bước: chỉ dẫn nằm trọn trong `focus`.
pub fn is_missing_step(focus: &str) -> bool {
    [NOT_REPRODUCED, NOTHING_BUILT, NO_VARIANTS]
        .iter()
        .any(|p| focus.starts_with(p))
}

fn waits_for_variants(t: &Task) -> bool {
    matches!(&t.next_action, Some(Action::Retry { focus }) if focus.starts_with(NO_VARIANTS))
}

fn variants_action(task_id: &str, fix_step: bool) -> Action {
    let otherwise = if fix_step {
        format!("thử bằng tay rồi `pxh engine complete {task_id} --note \"<đã thử gì, kết quả>\"` (chỉ tính là attested)")
    } else {
        "nêu rõ trong báo cáo là chưa thử biến thể nào".to_string()
    };
    Action::Retry { focus: format!(
        "{NO_VARIANTS}: check đã pass nhưng mới chỉ chứng minh các ví dụ đang có; lỗi còn sót thường nằm ở trường hợp họ hàng. Đọc lại đoạn code vừa sửa rồi thêm vào test ÍT NHẤT 3 trường hợp không có trong mô tả, chọn loại dễ sai nhất:\n- các giá trị còn lại của cùng nhóm mà điều kiện vừa sửa nhắc tới (ký tự, kiểu dữ liệu, nhánh khác)\n- lặp lại, dài hoặc ngắn hơn 1, rỗng\n- có thứ khác đứng ngay trước hoặc ngay sau, lồng nhau\n- hàm khác dùng cùng cách xử lý\n- trường hợp gần giống nhưng phải GIỮ NGUYÊN\nKết quả mong đợi suy ra từ mô tả, không chép từ output hiện tại. Xong chạy lại `pxh engine verify {task_id}`. Không viết thêm test được thì {otherwise}"
    )}
}

fn not_reproduced(a: &Option<Action>) -> bool {
    match a {
        Some(Action::Retry { focus: s } | Action::AskHuman { reason: s }) => {
            s.starts_with(NOT_REPRODUCED) || s.starts_with(NOTHING_BUILT)
        }
        _ => false,
    }
}

/// Check pass mà chưa có mã nguồn nào đổi: lần đầu làm tiếp, lần sau (`again`) hỏi người dùng.
fn unchanged_action(debug: bool, again: bool, task_id: &str) -> Action {
    let close = format!(
        "`pxh engine rm-check {task_id} <số>` rồi `pxh engine complete {task_id} --note \"...\"`"
    );
    match (debug, again) {
        (true, true) => Action::AskHuman { reason: format!(
            "{NOT_REPRODUCED}: check vẫn pass trong khi chưa có mã nguồn nào thay đổi. Lỗi có thể đã được sửa từ trước, chỉ xảy ra ở môi trường khác, hoặc mô tả chưa đúng triệu chứng. Hỏi người dùng cách tái hiện (dữ liệu vào, kết quả thực tế, phiên bản). Nếu người dùng xác nhận không cần sửa: {close}"
        )},
        (true, false) => Action::Retry { focus: format!(
            "{NOT_REPRODUCED}: check pass nhưng chưa có mã nguồn nào thay đổi, nên nó không chứng minh đã sửa được gì. Viết test FAIL đúng triệu chứng được báo (thử cả các biến thể của dữ liệu vào), rồi mới sửa code. Đừng báo là đã sửa xong"
        )},
        (false, true) => Action::AskHuman { reason: format!(
            "{NOTHING_BUILT}: check vẫn pass trong khi so với lúc tạo plan chưa có gì được viết thêm. Có thể tính năng đã có sẵn, hoặc file cần sửa không được Git theo dõi. Hỏi người dùng. Nếu người dùng xác nhận không cần sửa code: {close}"
        )},
        (false, false) => Action::Retry { focus: format!(
            "{NOTHING_BUILT}: check pass nhưng yêu cầu chưa được làm, check chỉ cho biết code cũ vẫn chạy. Viết test cho phần mới (phải FAIL khi chưa có code), rồi viết code. Nếu đã viết thì kiểm tra file có thật sự được ghi. Đừng báo là đã làm xong"
        )},
    }
}

fn is_fix_step(title: &str) -> bool {
    is_write_step(title)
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
        let verified = self.tasks.iter().filter(|t| t.is_fresh_verified()).count();
        let stale = self.tasks.iter().filter(|t| t.verified && t.stale).count();
        let attested = self
            .tasks
            .iter()
            .filter(|t| t.status == Status::Done && !t.verified)
            .count();
        let with_checks = self.tasks.iter().filter(|t| !t.checks.is_empty()).count();
        let retries = self.tasks.iter().map(|t| t.retries).sum();
        let all_done = done == total && total > 0;
        // Tài liệu khớp hoặc file có mặt không chứng minh code chạy được.
        let code_verified = self
            .tasks
            .iter()
            .any(|t| t.is_fresh_verified() && t.checks.iter().any(Check::runs_code));
        let verdict = if self.is_plan_doc() {
            // Engine chỉ kiểm được hình thức của kế hoạch.
            if verified == total {
                "Partially Verified"
            } else {
                "Not Verified"
            }
        } else if !code_verified || self.nothing_fixed {
            "Not Verified"
        } else if all_done
            && attested == 0
            && stale == 0
            && self.suite_gap.is_none()
            && !self.no_new_test
        {
            "Verified"
        } else {
            "Partially Verified"
        };
        Metrics {
            tasks_total: total,
            tasks_done: done,
            tasks_verified: verified,
            tasks_stale: stale,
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
        if let Some(arg) = runs_no_test(&check).filter(|_| needs_running_tests(&t.title)) {
            return Err(PxhError::Validation(format!(
                "check này không chạy test nào (`{arg}` chỉ liệt kê hoặc biên dịch), nên không chứng minh được bước {}. Bỏ `{arg}` để chạy test thật; muốn kiểm tra test đã được viết thì gắn vào bước Test Strategy",
                t.title
            )));
        }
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

    /// Đánh dấu kết quả verify đã hết hạn vì mã nguồn đổi. Run cũ không có dấu vân tay thì không
    /// chứng minh được còn đúng nên cũng coi là hết hạn.
    pub fn refresh_staleness(&mut self, project_root: &Path) {
        let mut tree = None;
        for t in &mut self.tasks {
            t.stale = t.verified
                && t.fingerprint.as_deref()
                    != Some(fingerprint::for_checks(project_root, &t.checks, &mut tree).as_str());
        }
        let patched = self
            .tasks
            .iter()
            .any(|t| is_fix_step(&t.title) && t.status == Status::Done);
        self.nothing_fixed = patched && self.no_code_changed(project_root);
        self.no_new_test = patched
            && self.is_short()
            && self
                .start_commit
                .as_ref()
                .and_then(|c| changed_since(project_root, c, is_test_path))
                .is_some_and(|c| c.code && !c.tests)
            && tests_changed(project_root, is_test_path) == Some(false);
    }

    /// Quy trình một bước cho một lỗi đơn lẻ (run cũ ở mức `fix` có 3 bước).
    pub fn is_short(&self) -> bool {
        self.level == "fix" && self.tasks.len() == 1
    }

    /// Chỉ ghi kế hoạch ra một file, không sửa code.
    pub fn is_plan_doc(&self) -> bool {
        self.level == "plan"
    }

    /// Quy trình ngắn: lần chạy cả bộ test trước khi sửa cho biết nó có dùng được để kiểm chứng không.
    /// Quá chậm, cần xin phép hoặc không khởi chạy được thì thôi, chỉ chạy test riêng của lỗi.
    pub fn set_suite_gap(&mut self, before: &Evidence) {
        if before.passed {
            return;
        }
        let first = before.excerpt.lines().next().unwrap_or_default();
        self.suite_gap = match classify_failure(before) {
            FailureKind::Failed if baseline::is_real_failure(before) => {
                Some("bộ test đã có lỗi từ trước khi sửa".into())
            }
            // Chưa có test nào: test mới viết sẽ chạy được trong bộ test.
            FailureKind::Failed => None,
            kind => {
                self.tasks[0].checks.clear();
                Some(match kind {
                    FailureKind::Timeout => "cả bộ test chạy quá 20 giây nên không chạy".into(),
                    // Bỏ phần hướng dẫn thay check: ở quy trình ngắn check đã được bỏ sẵn.
                    FailureKind::NeedsConsent => format!(
                        "không chạy cả bộ test vì cần người dùng cho phép: {}",
                        first
                            .trim_start_matches(NEEDS_CONSENT)
                            .trim_start_matches(": ")
                            .split(". Hỏi người dùng")
                            .next()
                            .unwrap_or_default()
                    ),
                    _ => format!("không chạy cả bộ test: {first}"),
                })
            }
        };
    }

    /// Những gì kết quả hiện tại chưa chứng minh, để nêu cùng verdict.
    pub fn gaps(&self) -> Vec<String> {
        let mut l: Vec<String> = self.suite_gap.iter().cloned().collect();
        if self.no_new_test {
            l.push("không thấy test nào được thêm hoặc sửa".into());
        }
        l
    }

    /// Task Build/Debug mà so với lúc tạo plan chưa có mã nguồn nào đổi. Việc nằm ngay trong test, tài
    /// liệu hoặc phiên bản thư viện thì khi prompt nói về chúng, thay đổi ở đó được tính.
    fn no_code_changed(&self, project_root: &Path) -> bool {
        let writes = matches!(self.intent.as_str(), "Build" | "Debug");
        let (true, Some(start)) = (writes, &self.start_commit) else {
            return false;
        };
        let Some(changed) = changed_since(project_root, start, is_test_path) else {
            return false;
        };
        let prompt = self.prompt.to_lowercase();
        let about = |words: &[&str]| words.iter().any(|w| prompt.contains(w));
        let tests = changed.tests && about(&["test", "spec", "flaky"]);
        let docs = changed.docs
            && about(&[
                "tài liệu",
                "readme",
                "doc",
                "changelog",
                "link",
                "typo",
                "chính tả",
                ".md",
                ".rst",
                "hướng dẫn",
                "guide",
                "quy tắc",
                "rule",
                "skill",
                "blog",
                "bài viết",
            ]);
        let locks = changed.locks
            && about(&[
                "lock",
                "depend",
                "phụ thuộc",
                "thư viện",
                "package",
                "phiên bản",
                "version",
                "nâng",
                "upgrade",
                "bump",
                "cve",
                "lỗ hổng",
            ]);
        !(changed.code || tests || docs || locks)
    }

    /// Task fail thì kết quả của mọi task phụ thuộc (trực tiếp/gián tiếp) không còn giá trị.
    fn invalidate_dependents(&mut self, task_id: &str) {
        let mut bad = vec![task_id.to_string()];
        let mut i = 0;
        while i < bad.len() {
            for t in &mut self.tasks {
                if t.depends_on.contains(&bad[i]) && !bad.contains(&t.id) {
                    if t.status == Status::Done {
                        t.status = Status::Pending;
                    }
                    t.verified = false;
                    t.fingerprint = None;
                    bad.push(t.id.clone());
                }
            }
            i += 1;
        }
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
                let focus = t.failure_focus(600);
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
                "task {task_id} chưa có check deterministic: dùng `pxh engine verify {task_id} cmd <lệnh test>`, `pxh engine add-check` hoặc `pxh engine complete` (sẽ chỉ được tính là attested, không phải verified)"
            )));
        }
        let results: Vec<_> = checks
            .iter()
            .map(|c| match c {
                Check::PlanFile { path } if self.is_plan_doc() => {
                    let mut l = plan_doc::problems(project_root, path);
                    l.extend(plan_doc::side_effects(
                        &self.files_before,
                        project_root,
                        path,
                    ));
                    plan_evidence(c, l)
                }
                _ => run_check_since(project_root, c, &self.doc_baseline),
            })
            .collect();
        let before = self.test_baseline.clone();
        // Quy trình ngắn: test riêng cho lỗi này đã pass, cả bộ chỉ còn những lỗi có từ trước.
        let old_only = self.is_short()
            && results
                .iter()
                .zip(&checks)
                .any(|(e, c)| e.passed && matches!(c, Check::Command { .. }) && c.runs_code())
            && results.iter().zip(&checks).all(|(e, c)| {
                e.passed
                    || *c == Check::TestRunner
                        && before
                            .as_ref()
                            .is_some_and(|b| baseline::is_preexisting(e, b))
            });
        let all_pass = old_only || results.iter().all(|e| e.passed);
        let mut failing = results.iter().find(|e| !e.passed).cloned();
        // Nêu hết phần còn thiếu trong một lần, để không tốn mỗi lượt thử cho một phần.
        if let Some(f) = &mut failing {
            let first = results.iter().position(|e| !e.passed).unwrap_or(0);
            for (e, _) in results
                .iter()
                .zip(&checks)
                .skip(first + 1)
                .filter(|(e, c)| !e.passed && c.lists_all_problems())
            {
                f.excerpt.push_str(&format!("\n{}", e.excerpt));
            }
        }
        // Cả bộ đã pass thì không còn gì phải ghi chú.
        if results
            .iter()
            .zip(&checks)
            .any(|(e, c)| e.passed && *c == Check::TestRunner)
        {
            self.suite_gap = None;
        }
        if let (true, Some(f)) = (old_only, &failing) {
            self.suite_gap = Some(format!(
                "bộ test còn lỗi có từ trước khi sửa ({})",
                crate::engine::exec::headline(&f.excerpt)
            ));
        }

        // Implement đã đạt check riêng: lỗi được giao đã sửa xong, lỗi có sẵn còn lại là việc khác.
        self.refresh_staleness(project_root);
        let fixed = self.tasks.iter().any(|t| {
            t.id != task_id
                && is_fix_step(&t.title)
                && t.verified
                && !t.stale
                && t.checks.iter().any(|c| matches!(c, Check::Command { .. }))
        });
        let debug = self.intent == "Debug" && !fixed;
        let unfixed = all_pass && self.no_code_changed(project_root);
        let fixing = self.intent == "Debug";
        let crlf_hint = self.crlf_hint.clone();
        let asked = self.tasks.iter().any(|t| t.variants_asked.is_some());
        // Chỉ hỏi khi đã sửa mã nguồn: sửa tài liệu hay sửa chính file test thì không có biến thể.
        let short = self.is_short();
        let code_changed = self
            .start_commit
            .as_ref()
            .and_then(|c| changed_since(project_root, c, is_test_path))
            .map(|c| c.code);
        let tree = (fixing && all_pass && checks.iter().any(Check::runs_code))
            .then(|| fingerprint::tree(project_root));
        let mut escalated = false;
        let mut msg;
        {
            let t = self.task_mut(task_id)?;
            if t.status == Status::Failed && !std::mem::take(&mut t.test_first) {
                t.retries += 1;
            }
            t.attempts += 1;
            t.attempts_at_tier += 1;
            t.evidence.extend(results.iter().cloned());
            if t.evidence.len() > 40 {
                let d = t.evidence.len() - 40;
                t.evidence.drain(0..d);
            }
            let unreproduced_before = not_reproduced(&t.next_action);
            if unfixed && is_fix_step(&t.title) {
                t.status = Status::Failed;
                t.verified = false;
                // Không phải một lần sửa hỏng.
                t.test_first = true;
                t.attempts_at_tier = 0;
                t.last_signature = None;
                let action = unchanged_action(fixing, unreproduced_before, task_id);
                msg = format!("{task_id}: CHƯA ĐẠT -> {}", describe(&action));
                t.next_action = Some(action);
            } else if tree.is_some()
                && !short
                && if is_fix_step(&t.title) {
                    code_changed != Some(false)
                        && (t.variants_asked.is_none() || t.variants_asked == tree)
                } else {
                    // Bước sửa được tự khai là xong nên chưa hỏi: hỏi một lần ở đây.
                    t.title == "Verify" && code_changed == Some(true) && !asked
                }
            {
                t.variants_asked = tree;
                t.status = Status::Failed;
                t.verified = false;
                // Không phải một lần sửa hỏng.
                t.test_first = true;
                t.attempts_at_tier = 0;
                t.last_signature = None;
                msg = format!("{task_id}: check PASS, CHƯA XONG");
                t.next_action = Some(variants_action(task_id, is_fix_step(&t.title)));
            } else if all_pass {
                // Đã pass: ngân sách retry và chữ ký lỗi cũ không áp cho lỗi mới về sau.
                t.attempts_at_tier = 0;
                t.last_signature = None;
                t.next_action = None;
                if is_review_title(&t.title) {
                    // Check phụ không chứng minh được chất lượng review: không bao giờ verified.
                    t.status = Status::Pending;
                    t.verified = false;
                    msg = format!(
                        "{task_id}: check phụ PASS ({}), nhưng review chỉ được tính là attested. Chạy `pxh engine complete {task_id} --note \"<findings; self-review, không độc lập>\"`",
                        results.len()
                    );
                } else if results.iter().all(|e| e.note.as_deref() == Some(NO_DOCS)) {
                    t.status = Status::Done;
                    t.verified = false;
                    t.fingerprint = None;
                    msg = format!("{task_id}: DONE (attested - không có gì để kiểm)");
                } else if checks.iter().all(|c| matches!(c, Check::SkillsRead { .. })) {
                    // Mở tài liệu ra đọc không chứng minh được bước này làm đúng.
                    t.status = Status::Done;
                    t.verified = false;
                    t.fingerprint = None;
                    msg = format!("{task_id}: DONE (attested - đã mở đủ skill cần đọc)");
                } else {
                    t.status = Status::Done;
                    t.verified = true;
                    t.fingerprint = Some(fingerprint::for_checks(project_root, &checks, &mut None));
                    msg = format!("{task_id}: PASS ({} check, evidence đã ghi)", results.len());
                }
            } else {
                let f = failing.expect("có check fail");
                t.status = Status::Failed;
                t.verified = false;
                let measured = t
                    .checks
                    .iter()
                    .any(|c| c.lists_all_problems() && c.label() == f.check);
                let sig = signature(&f, measured);
                let kind = classify_failure(&f);
                let action = decide(
                    kind,
                    &t.tier,
                    t.attempts_at_tier,
                    &sig,
                    t.last_signature.as_deref(),
                    &f.excerpt,
                );
                let known = f.check == Check::TestRunner.label();
                let mut action =
                    baseline::adjust(action, &f, before.as_ref().filter(|_| known), debug);
                t.last_signature = Some(sig);
                if let Action::Retry { focus } = &mut action {
                    if measured {
                        *focus = f.excerpt.clone();
                    }
                }
                // Viết test trước rồi chạy là đúng quy trình: lần FAIL đó không phải do sửa hỏng.
                if let Action::Retry { focus } = &mut action {
                    if (t.attempts == 1 || unreproduced_before)
                        && only_tests_changed(project_root, is_test_path)
                    {
                        t.test_first = true;
                        t.attempts_at_tier = 0;
                        t.last_signature = None;
                        focus.push_str("\nLưu ý: mới chỉ có file test thay đổi nên lần FAIL này không tính là một lần sửa hỏng. Nếu test fail đúng lý do mong đợi thì giờ sửa code.");
                    }
                }
                if let (true, true, Action::Retry { focus }) = (
                    short,
                    known
                        && before
                            .as_ref()
                            .is_some_and(|b| baseline::is_preexisting(&f, b)),
                    &mut action,
                ) {
                    focus.push_str(&format!("\nNếu chúng không liên quan tới lỗi được giao: `pxh engine verify {task_id} cmd <lệnh chạy riêng file test của lỗi này>`"));
                }
                let environment = matches!(
                    kind,
                    FailureKind::ToolMissing
                        | FailureKind::LaunchFailed
                        | FailureKind::NeedsConsent
                );
                let preexisting = known
                    && matches!(action, Action::AskHuman { .. })
                    && before.is_some_and(|b| baseline::is_preexisting(&f, &b));
                if let (true, Action::AskHuman { reason }, Some(hint)) =
                    (preexisting, &mut action, &crlf_hint)
                {
                    reason.push_str(". ");
                    reason.push_str(hint);
                }
                if environment || preexisting {
                    // Không phải lỗi của thay đổi này: không tính vào ngân sách retry của model.
                    t.attempts_at_tier -= 1;
                }
                if let Action::Escalate { to, .. } = &action {
                    t.tier = to.clone();
                    t.attempts_at_tier = 0;
                    escalated = true;
                }
                msg = format!("{task_id}: FAIL [{}] -> {}", f.check, describe(&action));
                t.next_action = Some(action);
            }
        }
        for n in results.iter().filter_map(|e| e.note.as_ref()) {
            msg.push_str(&format!("\nLưu ý: {n}."));
        }
        if escalated {
            self.escalations += 1;
        }
        if !all_pass || self.task_mut(task_id)?.status == Status::Failed {
            self.invalidate_dependents(task_id);
        }
        self.refresh_staleness(project_root);
        self.event(msg.clone());
        Ok(msg)
    }

    /// Đánh dấu xong cho task không có check. Chỉ là *attested*, không bao giờ *verified*.
    pub fn complete_task(
        &mut self,
        project_root: &Path,
        task_id: &str,
        note: &str,
    ) -> Result<String> {
        self.deps_done(task_id)?;
        if note.trim().is_empty() {
            return Err(PxhError::Validation(
                "cần --note mô tả kết quả/bằng chứng của bước này".into(),
            ));
        }
        // Báo cáo dựa trên kết quả đã hết hạn là báo cáo sai: phải verify lại trước.
        self.refresh_staleness(project_root);
        let stale: Vec<String> = self
            .tasks
            .iter()
            .filter(|t| t.verified && t.stale)
            .map(|t| format!("`pxh engine verify {}`", t.id))
            .collect();
        let t = self.task_mut(task_id)?;
        if t.title == "Report" && !stale.is_empty() {
            return Err(PxhError::Validation(format!(
                "chưa thể hoàn tất {task_id}: mã nguồn đã đổi sau khi verify, kết quả hết hạn. Chạy lại: {}. (Nếu chính test ghi ra file trong project làm kết quả luôn hết hạn, hãy đưa file đó vào .gitignore.)",
                stale.join(", ")
            )));
        }
        let is_strategy = t.title == "Test Strategy";
        let review_ok = is_review_title(&t.title) && t.checks_passed();
        let by_hand = is_fix_step(&t.title) && waits_for_variants(t);
        if !t.checks.is_empty() && !t.verified && !review_ok && !by_hand {
            return Err(PxhError::Validation(format!(
                "task {task_id} có check: chạy `pxh engine verify {task_id}` thay vì tự khai báo"
            )));
        }
        if by_hand {
            t.next_action = None;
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
        self.refresh_staleness(project_root);
        if self.nothing_fixed {
            return Ok(format!("{msg}\n{}", self.nothing_changed()));
        }
        if is_strategy && self.strategy_is_empty(project_root) {
            return Ok(format!(
                "{msg}\nCẢNH BÁO: chưa có file test nào được thêm/sửa và chưa có check nào được gắn cho bước Implement. Nếu bạn vừa viết test, hãy kiểm tra file đã thật sự được ghi; nếu chưa, viết test tái hiện lỗi trước khi sửa code."
            ));
        }
        Ok(msg)
    }

    fn nothing_changed(&self) -> &'static str {
        if self.intent == "Debug" {
            NOTHING_FIXED
        } else {
            NOTHING_ADDED
        }
    }

    /// Chưa có gì để kiểm chứng bước Implement: không check, không file test nào thay đổi.
    fn strategy_is_empty(&self, project_root: &Path) -> bool {
        let checked = self
            .tasks
            .iter()
            .any(|t| is_fix_step(&t.title) && !t.checks.is_empty());
        !checked && tests_changed(project_root, is_test_path) == Some(false)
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

const NOTHING_ADDED: &str = "CẢNH BÁO: chưa có mã nguồn nào thay đổi so với lúc tạo plan. KHÔNG được báo là đã làm xong; chỉ được báo là chưa làm hoặc không cần sửa code.";
const NOTHING_FIXED: &str = "CẢNH BÁO: đây là task sửa lỗi nhưng chưa có mã nguồn nào thay đổi so với lúc tạo plan. KHÔNG được báo là đã sửa xong; chỉ được báo là chưa tái hiện được lỗi hoặc không cần sửa.";

/// Các bước mà check phải chạy test thật.
fn needs_running_tests(title: &str) -> bool {
    is_fix_step(title) || title.contains("Verify")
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
    // State chỉ có nghĩa trên máy này: tự loại khỏi git mà không đụng .gitignore của người dùng.
    let ignore = dir.join(".gitignore");
    if !ignore.exists() {
        fs::write(&ignore, "*\n")?;
    }
    let dest = dir.join(format!("{}.json", run.id));
    let tmp = dir.join(format!("{}.json.tmp", run.id));
    fs::write(&tmp, serde_json::to_string_pretty(run)?)?;
    fs::rename(&tmp, &dest)?;
    Ok(dest)
}

fn latest_id(dir: &Path) -> Option<String> {
    fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter_map(|e| {
            e.file_name()
                .to_str()
                .and_then(|n| n.strip_suffix(".json"))
                .map(String::from)
        })
        .max()
}

fn skills_file(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{id}.skills"))
}

/// Các skill đã được mở bằng `pxh skills show` kể từ lúc tạo run.
pub fn skills_opened(project_root: &Path, id: &str) -> Vec<String> {
    if !valid_id(id) {
        return vec![];
    }
    fs::read_to_string(skills_file(&runs_dir(project_root), id))
        .map(|t| t.lines().map(String::from).collect())
        .unwrap_or_default()
}

/// Ghi nhận skill vừa được mở cho run mới nhất. Ghi nối vào file riêng thay vì state: lệnh này hay
/// chạy song song với lệnh `engine` khác và không được ghi đè kết quả của lệnh đó. Lỗi thì bỏ qua,
/// vì đọc skill vẫn phải chạy được khi chưa có run hay thư mục chỉ đọc.
pub fn note_skill_read(project_root: &Path, skill: &str) {
    let dir = runs_dir(project_root);
    let Some(id) = latest_id(&dir).filter(|id| valid_id(id)) else {
        return;
    };
    if let Ok(mut f) = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(skills_file(&dir, &id))
    {
        let _ = f.write_all(format!("{skill}\n").as_bytes());
    }
}

pub fn load(project_root: &Path, id: Option<&str>) -> Result<Run> {
    let dir = runs_dir(project_root);
    let id = match id {
        Some(i) => i.to_string(),
        None => latest_id(&dir).ok_or_else(|| {
            PxhError::Validation("chưa có run nào (chạy `pxh engine plan <prompt>`)".into())
        })?,
    };
    if !valid_id(&id) {
        return Err(PxhError::Validation(format!("run id không hợp lệ: {id}")));
    }
    let raw = fs::read_to_string(dir.join(format!("{id}.json")))
        .map_err(|_| PxhError::Validation(format!("không tìm thấy run '{id}'")))?;
    let mut run: Run = serde_json::from_str(&raw)?;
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
    // Run tạo bởi bản cũ có thể đã đánh dấu review là verified.
    for t in run.tasks.iter_mut().filter(|t| is_review_title(&t.title)) {
        t.verified = false;
    }
    run.skills_read = skills_opened(project_root, &id);
    run.refresh_staleness(project_root);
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

const NO_RUNNER: &str = "Không nhận ra test runner của project: bước Verify KHÔNG tự chạy test. Gắn lệnh test của project bằng `pxh engine add-check <task> cmd ...`; nếu không có cách nào chạy test thì báo rõ là chưa kiểm chứng.";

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
    if let Some(b) = &run.test_baseline {
        let passing = run
            .tasks
            .iter()
            .any(|t| t.verified && !t.stale && t.checks.contains(&Check::TestRunner));
        l.push(baseline::describe(b, passing));
        if let (false, Some(hint)) = (passing, &run.crlf_hint) {
            l.push(hint.clone());
        }
    }
    if run.no_test_runner {
        l.push(NO_RUNNER.into());
    }
    if m.tasks_done == 0 {
        l.extend(run.environment.clone());
    }
    if run.is_plan_doc() {
        l.push("Kế hoạch chỉ được kiểm về hình thức; nội dung cần người dùng duyệt.".into());
    } else if m.verdict == "Not Verified" && m.tasks_verified > 0 {
        l.push("Lý do Not Verified: mới chỉ kiểm tra tài liệu, sự có mặt/nội dung của file hoặc lịch sử Git; chưa có lệnh test nào chạy trên code.".into());
    }
    if run.nothing_fixed {
        l.push(run.nothing_changed().into());
    }
    if m.tasks_done > 0 {
        l.extend(run.gaps().iter().map(|g| format!("Chưa chứng minh: {g}")));
    }
    for n in &run.capability_notes {
        l.push(format!("Capability: {n}"));
    }
    if m.tasks_stale > 0 {
        l.push(format!(
            "CẢNH BÁO: {} kết quả verify đã HẾT HẠN vì mã nguồn thay đổi sau khi chạy check; cần `pxh engine verify` lại.",
            m.tasks_stale
        ));
    }
    let ready: Vec<&str> = runnable(&run.tasks).iter().map(|t| t.id.as_str()).collect();
    for t in &run.tasks {
        let mark = match (t.status, t.verified) {
            (Status::Done, true) if t.stale => "[HẾT HẠN] ",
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
            let focus = t.failure_focus(600);
            if !matches!(a, Action::Retry { .. }) && !focus.is_empty() {
                l.push(format!(
                    "         lỗi: {}",
                    crate::engine::exec::headline(&focus)
                ));
            }
        }
    }
    l.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::intent::classify;
    use crate::engine::plan::decompose;
    use crate::engine::testdir::TempDir;

    fn tmp(name: &str) -> TempDir {
        TempDir::new(&format!("state-{name}"))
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
                no_source_match: false,
                large_files: vec![],
            },
            capability_notes: vec![],
            doc_baseline: vec![],
            test_baseline: None,
            crlf_hint: None,
            start_commit: None,
            nothing_fixed: false,
            no_new_test: false,
            suite_gap: None,
            files_before: BTreeMap::new(),
            environment: None,
            no_test_runner: false,
            skills_read: vec![],
            tasks: decompose(&c, root),
            escalations: 0,
            events: vec![],
        }
    }

    #[test]
    fn opening_skills_is_required_but_never_counts_as_verified() {
        let d = tmp("skills");
        let mut r = make_run(&d);
        save(&d, &mut r).unwrap();
        let id = r.tasks[0].id.clone();
        r.tasks[0].checks = vec![Check::SkillsRead {
            run: r.id.clone(),
            ids: vec!["free-3d-assets".into(), "game-trees".into()],
        }];
        note_skill_read(&d, "free-3d-assets");
        let msg = r.verify_task(&d, &id).unwrap();
        assert!(
            msg.contains("game-trees") && !msg.contains("show free"),
            "{msg}"
        );
        note_skill_read(&d, "game-trees");
        let msg = r.verify_task(&d, &id).unwrap();
        assert!(msg.contains("attested"), "{msg}");
        assert_eq!(r.tasks[0].status, Status::Done);
        assert!(!r.tasks[0].verified);
        assert!(skills_opened(&d, "../x").is_empty());
    }

    #[test]
    fn a_better_measurement_is_not_a_repeated_failure() {
        let d = tmp("progress");
        let mut r = make_run(&d);
        let t = &mut r.tasks[0];
        let id = t.id.clone();
        t.tier = "premium".into();
        t.checks = vec![Check::GameAudio];
        let sound = |n: u8| {
            let mut b = vec![n; 600];
            b[..3].copy_from_slice(b"ID3");
            fs::write(d.join(format!("{n}.mp3")), b).unwrap();
        };
        let mut verify = || {
            r.verify_task(&d, &id).unwrap();
            r.tasks[0].next_action.clone().unwrap()
        };
        assert!(matches!(verify(), Action::Retry { .. }));
        // Từ 0 lên 1 file: có tiến bộ, được làm tiếp.
        sound(1);
        assert!(matches!(verify(), Action::Retry { .. }));
        // Không đổi gì: vẫn là lỗi lặp lại.
        assert!(matches!(verify(), Action::AskHuman { reason } if reason.contains("lặp lại")));
    }

    #[test]
    fn missing_game_parts_are_listed_together() {
        let d = tmp("game-parts");
        let mut r = make_run(&d);
        let t = &mut r.tasks[0];
        let id = t.id.clone();
        // Dạng ghi trong run của bản trước, chưa có `measured`.
        let old = r#"{"kind":"blender_compare","dir":".pxh/runs/r1-so-hinh"}"#;
        t.checks = vec![Check::GameAudio, serde_json::from_str(old).unwrap()];
        let msg = r.verify_task(&d, &id).unwrap();
        assert!(msg.contains("FAIL [game_audio]"), "{msg}");
        let Some(Action::Retry { focus }) = &r.tasks[0].next_action else {
            panic!("{:?}", r.tasks[0].next_action)
        };
        assert!(
            focus.contains(".mp3") && focus.contains("ket-luan.md"),
            "{focus}"
        );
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
    fn a_slow_suite_is_not_part_of_a_short_run() {
        let root = tmp("slow");
        fs::write(root.join("Cargo.toml"), "[package]\nname = \"x\"\n").unwrap();
        let mut run = make_run(&root);
        let c = classify("sửa lỗi hàm split trả về sai", "tools");
        run.level = c.level.into();
        run.tasks = decompose(&c, &root);
        assert_eq!(run.tasks[0].checks, vec![Check::TestRunner]);
        let evidence = |excerpt: &str, passed| Evidence {
            check: Check::TestRunner.label(),
            passed,
            exit_code: None,
            duration_ms: 1,
            excerpt: excerpt.into(),
            at: 0,
            failures: vec![],
            lines: vec![],
            note: None,
        };
        run.set_suite_gap(&evidence("ok", true));
        assert!(run.suite_gap.is_none() && run.tasks[0].checks.len() == 1);
        run.set_suite_gap(&evidence("timeout sau 20s", false));
        assert!(run.tasks[0].checks.is_empty());
        assert!(run.suite_gap.unwrap().contains("quá 20 giây"));
    }

    #[test]
    fn listing_tests_is_refused_where_tests_must_run() {
        let root = tmp("list");
        let mut run = make_run(&root);
        let list = Check::Command {
            program: "cargo".into(),
            args: vec!["test".into(), "--no-run".into()],
        };
        let id = |run: &Run, t: &str| run.tasks.iter().find(|x| x.title == t).unwrap().id.clone();
        let (strategy, implement) = (id(&run, "Test Strategy"), id(&run, "Implement"));
        assert!(run.add_check(&strategy, list.clone()).is_ok());
        let e = run.add_check(&implement, list).unwrap_err().to_string();
        assert!(e.contains("--no-run"), "{e}");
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
        assert!(run.complete_task(&root, &id1, "x").is_err());
        let id0 = run.tasks[0].id.clone();
        assert!(run.complete_task(&root, &id0, " ").is_err());
        run.complete_task(&root, &id0, "đã xác định TARGET")
            .unwrap();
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

    /// Viết test trước (FAIL), sửa hỏng 2 lần, lần thứ 3 vẫn hỏng mới nâng tier.
    #[test]
    fn writing_the_test_first_is_not_a_failed_fix() {
        let root = tmp("tdd");
        let git = |args: &[&str]| {
            std::process::Command::new("git")
                .args(args)
                .current_dir(&*root)
                .output()
                .is_ok_and(|o| o.status.success())
        };
        fs::write(root.join("a.py"), "x = 0\n").unwrap();
        if !git(&["init", "-q"]) || !git(&["add", "."]) {
            return;
        }
        let id = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
        assert!(git(&[&id[..], &["commit", "-q", "-m", "x"]].concat()));

        let mut run = make_run(&root);
        let id0 = run.tasks[0].id.clone();
        run.add_check(
            &id0,
            Check::FileContains {
                path: "a.py".into(),
                needle: "x = 1".into(),
            },
        )
        .unwrap();
        fs::write(root.join("test_a.py"), "import a\nassert a.x == 1\n").unwrap();
        // Ghi lại nội dung cũ (như formatter) không phải là sửa code.
        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::write(root.join("a.py"), "x = 0\n").unwrap();
        run.verify_task(&root, &id0).unwrap();
        let Some(Action::Retry { focus }) = &run.tasks[0].next_action else {
            panic!("phải được sửa tiếp");
        };
        assert!(focus.contains("mới chỉ có file test"), "{focus}");

        // Sửa code lần đầu mà lỗi vẫn y nguyên: đây mới là lần thử thứ nhất.
        fs::write(root.join("a.py"), "x = 2\n").unwrap();
        run.verify_task(&root, &id0).unwrap();
        let Some(Action::Retry { focus }) = &run.tasks[0].next_action else {
            panic!("chưa được nâng tier");
        };
        assert!(!focus.contains("mới chỉ có file test"));
        assert_eq!(run.metrics().retries, 0);
        run.verify_task(&root, &id0).unwrap();
        assert!(matches!(
            run.tasks[0].next_action,
            Some(Action::Escalate { .. })
        ));
        let told = crate::engine::cli::instruction_for(&run.tasks[0]).join("\n");
        assert!(told.contains("Lỗi của lần chạy gần nhất"), "{told}");
        assert!(render_status(&run).contains("lỗi: "));
    }

    #[test]
    fn verified_docs_alone_say_nothing_about_the_code() {
        let root = tmp("docs-only");
        fs::write(root.join("README.md"), "# x\n").unwrap();
        let mut run = make_run(&root);
        let id0 = run.tasks[0].id.clone();
        run.add_check(&id0, Check::DocSync).unwrap();
        run.verify_task(&root, &id0).unwrap();
        assert_eq!(run.metrics().tasks_verified, 1);
        assert_eq!(run.metrics().verdict, "Not Verified");
        assert!(render_status(&run).contains("mới chỉ kiểm tra tài liệu"));
        run.add_check(&id0, exists("README.md")).unwrap();
        run.verify_task(&root, &id0).unwrap();
        assert_eq!(run.metrics().verdict, "Not Verified");
        assert!(!Check::Command {
            program: "git".into(),
            args: vec!["status".into()]
        }
        .runs_code());
        // Có lệnh chạy thật thì mới tính.
        run.tasks[0].checks.push(Check::Command {
            program: "cargo".into(),
            args: vec!["--version".into()],
        });
        run.verify_task(&root, &id0).unwrap();
        assert_eq!(run.metrics().verdict, "Partially Verified");
    }

    #[test]
    fn doc_sync_without_any_document_is_not_verified() {
        let root = tmp("no-docs");
        fs::write(root.join("README.rst"), "x\n").unwrap();
        let mut run = make_run(&root);
        let id0 = run.tasks[0].id.clone();
        run.add_check(&id0, Check::DocSync).unwrap();
        let msg = run.verify_task(&root, &id0).unwrap();
        assert!(msg.contains("attested") && msg.contains(".rst"), "{msg}");
        let m = run.metrics();
        assert_eq!(
            (m.tasks_done, m.tasks_verified, m.tasks_attested),
            (1, 0, 1)
        );
    }

    fn exists(p: &str) -> Check {
        Check::FileExists { path: p.into() }
    }

    #[test]
    fn verified_result_expires_when_source_changes() {
        let root = tmp("stale");
        fs::write(root.join("a.txt"), "1").unwrap();
        fs::write(root.join("README.md"), "# x\n").unwrap();
        let mut run = make_run(&root);
        let (id0, id1) = (run.tasks[0].id.clone(), run.tasks[1].id.clone());
        run.add_check(&id0, exists("a.txt")).unwrap(); // chỉ phụ thuộc a.txt
        run.add_check(&id1, Check::DocSync).unwrap(); // phụ thuộc cả cây
        run.verify_task(&root, &id0).unwrap();
        run.verify_task(&root, &id1).unwrap();
        save(&root, &mut run).unwrap();
        assert_eq!(load(&root, None).unwrap().metrics().tasks_verified, 2);

        fs::write(root.join("code.py"), "broken(").unwrap();
        let r = load(&root, None).unwrap();
        assert!(!r.tasks[0].stale && r.tasks[1].stale);
        let m = r.metrics();
        assert_eq!((m.tasks_verified, m.tasks_stale), (1, 1));
        assert!(render_status(&r).contains("[HẾT HẠN]"));

        fs::write(root.join("a.txt"), "2").unwrap();
        assert_eq!(load(&root, None).unwrap().metrics().verdict, "Not Verified");
        // Verify lại thì có giá trị trở lại.
        let mut r = load(&root, None).unwrap();
        r.verify_task(&root, &id1).unwrap();
        assert!(r.tasks[1].is_fresh_verified());
    }

    #[test]
    fn doc_sync_blocks_only_new_issues() {
        let root = tmp("docbase");
        fs::write(
            root.join("README.md"),
            "[a](old-missing.md) [b](/using_pro)\n",
        )
        .unwrap();
        let mut run = make_run(&root);
        run.doc_baseline = crate::services::engineering::audit_project_docs(&root).issues;
        assert_eq!(
            run.doc_baseline.len(),
            1,
            "đường dẫn trang web không phải link hỏng"
        );
        let id0 = run.tasks[0].id.clone();
        run.add_check(&id0, Check::DocSync).unwrap();
        assert!(run.verify_task(&root, &id0).unwrap().contains("PASS"));
        let e = run.tasks[0].evidence.last().unwrap();
        assert!(e.excerpt.contains("có sẵn") && e.excerpt.contains("old-missing.md"));

        fs::write(
            root.join("README.md"),
            "[a](old-missing.md) [c](new-missing.md)\n",
        )
        .unwrap();
        assert!(run.verify_task(&root, &id0).unwrap().contains("FAIL"));
        let e = run.tasks[0].evidence.last().unwrap();
        assert!(e.excerpt.contains("new-missing.md") && !e.excerpt.contains("old-missing.md"));
    }

    #[test]
    fn report_is_blocked_while_results_are_stale() {
        let root = tmp("report");
        fs::write(root.join("a.txt"), "1").unwrap();
        let mut run = make_run(&root);
        let last = run.tasks.len() - 1;
        assert_eq!(run.tasks[last].title, "Report");
        let (id0, rep) = (run.tasks[0].id.clone(), run.tasks[last].id.clone());
        run.add_check(&id0, exists("a.txt")).unwrap();
        run.verify_task(&root, &id0).unwrap();
        for t in &mut run.tasks[1..last] {
            t.status = Status::Done;
        }
        fs::write(root.join("a.txt"), "2").unwrap();
        let err = run
            .complete_task(&root, &rep, "xong")
            .unwrap_err()
            .to_string();
        assert!(err.contains(&format!("verify {id0}")), "{err}");
        run.verify_task(&root, &id0).unwrap();
        run.complete_task(&root, &rep, "xong").unwrap();
    }

    #[test]
    fn context_summary_keeps_excerpt_ranges() {
        let item = |ranges| crate::engine::context::ContextItem {
            kind: "source",
            name: "src/a.rs".into(),
            est_tokens: 1,
            reason: String::new(),
            ranges,
        };
        let ctx = CompiledContext {
            budget_tokens: 1,
            selected_tokens: 1,
            full_corpus_tokens: 1,
            reduction: 0.0,
            terms: vec![],
            soft_terms: vec![],
            items: vec![item(vec![[3, 9], [20, 30]]), item(vec![])],
            dropped_for_budget: vec![],
            no_source_match: false,
            large_files: vec![],
        };
        assert_eq!(
            ContextSummary::from(&ctx).items,
            ["source:src/a.rs:3-9,20-30", "source:src/a.rs"]
        );
    }

    #[test]
    fn legacy_verified_without_fingerprint_is_stale() {
        let root = tmp("legacy");
        fs::write(root.join("a.txt"), "1").unwrap();
        let mut run = make_run(&root);
        let id0 = run.tasks[0].id.clone();
        run.add_check(&id0, exists("a.txt")).unwrap();
        run.verify_task(&root, &id0).unwrap();
        save(&root, &mut run).unwrap();
        // Mô phỏng state do bản cũ ghi: không có các trường mới.
        let p = runs_dir(&root).join(format!("{}.json", run.id));
        let mut v: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&p).unwrap()).unwrap();
        for t in v["tasks"].as_array_mut().unwrap() {
            let o = t.as_object_mut().unwrap();
            for k in ["fingerprint", "stale", "retries"] {
                o.remove(k);
            }
        }
        fs::write(&p, v.to_string()).unwrap();
        assert!(load(&root, None).unwrap().tasks[0].stale);
    }

    #[test]
    fn failure_after_pass_retries_and_invalidates_dependents() {
        let root = tmp("refail");
        fs::write(root.join("a.txt"), "1").unwrap();
        let mut run = make_run(&root);
        let (id0, id1) = (run.tasks[0].id.clone(), run.tasks[1].id.clone());
        run.add_check(&id0, exists("a.txt")).unwrap();
        run.add_check(&id1, exists("a.txt")).unwrap();
        for _ in 0..3 {
            run.verify_task(&root, &id0).unwrap();
        }
        run.verify_task(&root, &id1).unwrap();
        assert_eq!(
            run.metrics().retries,
            0,
            "verify lại khi đã pass không phải retry"
        );

        fs::remove_file(root.join("a.txt")).unwrap();
        run.verify_task(&root, &id0).unwrap();
        assert!(matches!(
            run.tasks[0].next_action,
            Some(Action::Retry { .. })
        ));
        assert_eq!(run.escalations, 0);
        assert!(!run.tasks[1].verified && run.tasks[1].status == Status::Pending);

        fs::write(root.join("a.txt"), "1").unwrap();
        run.verify_task(&root, &id0).unwrap();
        assert_eq!(run.metrics().retries, 1);
    }

    #[test]
    fn review_is_never_verified_even_with_passing_checks() {
        let root = tmp("review");
        fs::write(root.join("a.txt"), "1").unwrap();
        let mut run = make_run(&root);
        let i = run
            .tasks
            .iter()
            .position(|t| is_review_title(&t.title))
            .unwrap();
        for t in &mut run.tasks[..i] {
            t.status = Status::Done;
        }
        let id = run.tasks[i].id.clone();
        run.add_check(&id, exists("a.txt")).unwrap();
        assert!(
            run.complete_task(&root, &id, "findings").is_err(),
            "phải chạy check trước"
        );
        assert!(run.verify_task(&root, &id).unwrap().contains("attested"));
        assert!(!run.tasks[i].verified && run.tasks[i].status == Status::Pending);
        run.complete_task(&root, &id, "findings; self-review")
            .unwrap();
        assert!(!run.tasks[i].verified && run.tasks[i].status == Status::Done);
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
        // attempts_at_tier vẫn giữ lượt thử trước đó nên chỉ còn một lần retry.
        run.verify_task(&root, &id0).unwrap();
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
