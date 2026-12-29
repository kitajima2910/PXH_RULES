//! `pxh engine ...`: giao diện CLI cho Intelligence Engine.

use std::path::Path;
use std::time::Duration;

use clap::Subcommand;

use crate::engine::brief;
use crate::engine::context::{compile, large_note, render as render_context, DEFAULT_TOKEN_BUDGET};
use crate::engine::game;
use crate::engine::intent::{classify, UNRECOGNIZED_WARNING};
use crate::engine::listen;
use crate::engine::page;
use crate::engine::plan::{decompose, validate_dag, Status, Task};
use crate::engine::recovery::Action;
use crate::engine::shot;
use crate::engine::state::{
    is_missing_step, load, new_run_id, render_status, save, ContextSummary, Run, STATE_VERSION,
};
use crate::engine::verify::{now_secs, run_tests, Check};
use crate::error::{PxhError, Result};
use crate::services::project::detect_project_context;
use crate::services::skills::discover_skills;
use crate::services::tools::probe_capabilities;

/// Ngắn hơn giới hạn 2 phút thường gặp của tool chạy lệnh trong agent.
const BASELINE_TIMEOUT: Duration = Duration::from_secs(90);
/// Quy trình ngắn không chờ bộ test chậm: quá mức này thì chỉ chạy test riêng của lỗi.
const FIX_BASELINE_TIMEOUT: Duration = Duration::from_secs(20);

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
        /// Không chạy bộ test trước khi sửa (nhanh hơn, nhưng không phân biệt được lỗi có sẵn)
        #[arg(long)]
        no_baseline: bool,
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
        /// Mọi đối số sau `cmd <program>` được giữ nguyên kể cả khi bắt đầu bằng `-`;
        /// nếu cần `--run ID` thì đặt TRƯỚC task.
        #[arg(required = true, trailing_var_arg = true, allow_hyphen_values = true)]
        spec: Vec<String>,
        #[arg(long)]
        run: Option<String>,
    },
    /// Gỡ check khỏi task theo số thứ tự 1-based (xem `pxh engine status`)
    RmCheck {
        task: String,
        index: usize,
        #[arg(long)]
        run: Option<String>,
    },
    /// Chạy check của task, ghi evidence và áp dụng retry/escalation policy. Có thể gắn check ngay
    /// trong lệnh này: `verify <task> cmd <program> [args...]` (`--run ID` đặt TRƯỚC `cmd`)
    Verify {
        task: String,
        /// Check cần gắn thêm trước khi chạy, cùng cú pháp với `add-check`
        #[arg(trailing_var_arg = true)]
        spec: Vec<String>,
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
    /// Mở game web bằng trình duyệt chạy ẩn để chụp và đếm tam giác tính cả bóng đổ: `hien-tai` và
    /// `blender` để so hai bản hình, `do` để đi một vòng tìm khung nặng nhất. `trang` để mở trang web ở
    /// ba cỡ màn hình, tìm chữ vỡ dấu, tràn ngang, hình bị cắt, chữ khó đọc. `vong-choi` để chơi thử một
    /// vòng game: màn hình mở đầu, thắng, thua, chơi lại. `nghe-thu` để tạo trang cho người dùng nghe duyệt
    /// từng tiếng
    Shot {
        #[arg(value_parser = [shot::CURRENT, shot::BLENDER, shot::TRIANGLES, page::PAGE, brief::LOOP, listen::LISTEN])]
        name: String,
        /// Phần thêm vào địa chỉ game, ví dụ "?goc=nha"
        #[arg(long, allow_hyphen_values = true)]
        path: Option<String>,
        /// Game đang tự chạy sẵn trên máy này; bỏ trống thì engine tự mở (Vite hoặc index.html)
        #[arg(long)]
        url: Option<String>,
        #[arg(long)]
        run: Option<String>,
    },
    /// Báo cáo số liệu đo được của một run hoặc tổng hợp mọi run (`--all`)
    Report {
        #[arg(long)]
        run: Option<String>,
        /// Tổng hợp mọi run trong .pxh/runs
        #[arg(long)]
        all: bool,
        #[arg(long)]
        json: bool,
    },
    /// Xác nhận đã đổi sang model đủ tier sau Escalate (bắt buộc trước khi verify tiếp)
    Ack {
        task: String,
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

/// Tách `cargo test "a b"` thành các đối số, giữ nguyên phần trong ngoặc và dấu `\` của Windows. Lệnh
/// không chạy qua shell nên toán tử shell bị từ chối thay vì thành đối số vô nghĩa.
fn split_command(line: &str) -> Result<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    let mut word: Option<String> = None;
    let mut quote = None;
    for c in line.chars() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => word.get_or_insert_default().push(c),
            None if c == '"' || c == '\'' => {
                quote = Some(c);
                word.get_or_insert_default();
            }
            None if c.is_whitespace() => out.extend(word.take()),
            None if matches!(c, '|' | '&' | ';' | '<' | '>') => {
                return Err(PxhError::Validation(format!(
                    "`{line}` có toán tử shell `{c}`, nhưng check chạy đúng một chương trình, không qua shell. Gắn mỗi lệnh thành một check riêng; đối số thật sự chứa `{c}` thì đặt trong ngoặc"
                )))
            }
            None => word.get_or_insert_default().push(c),
        }
    }
    if quote.is_some() {
        return Err(PxhError::Validation(format!("`{line}` thiếu ngoặc đóng")));
    }
    out.extend(word);
    Ok(out)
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
        // Tên chương trình không bao giờ có khoảng trắng: cả lệnh đã được bọc trong ngoặc kép.
        Some("cmd") if spec.len() >= 2 && spec[1].contains(char::is_whitespace) => {
            let mut words = split_command(&spec[1])?;
            if words.is_empty() {
                return Err(bad());
            }
            let program = words.remove(0);
            words.extend_from_slice(&spec[2..]);
            Ok(Check::Command {
                program,
                args: words,
            })
        }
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
            "game_3d" => "game_3d",
            _ => continue,
        };
        if let Some(c) = caps.iter().find(|c| c.id == cap_id) {
            notes.push(match (&c.active_provider, c.verified()) {
                (Some(p), true) => format!("{cap_id}: dùng {p} [evidence: {}]{}", c.evidence, c.at()),
                (Some(p), false) => format!("{cap_id}: {p} mới chỉ được KHAI BÁO, chưa chứng minh chạy được -> không tính là verified; fallback: {}", c.fallback),
                (None, _) => format!("{cap_id}: không có provider -> dùng fallback {}", c.fallback),
            });
            notes.extend(c.install_hint().map(|h| format!("{cap_id}: {h}")));
        }
    }
    notes
}

/// Lỗi đang phải xử lý, để người hoặc model tiếp nhận không phải chạy lại check mới biết.
fn last_failure(t: &Task) -> Option<String> {
    let focus = t.failure_focus(600);
    (!focus.is_empty()).then(|| {
        format!(
            "Lỗi của lần chạy gần nhất:\n    {}",
            focus.replace('\n', "\n    ")
        )
    })
}

/// Chỉ dẫn dạng mệnh lệnh cho đúng một task, để model nhỏ chỉ cần làm theo.
pub fn instruction_for(t: &Task) -> Vec<String> {
    let id = &t.id;
    let mut l = Vec::new();
    match &t.next_action {
        Some(Action::AskHuman { reason }) => {
            l.push(format!("DỪNG. Hỏi người dùng, không tự thử tiếp: {reason}"));
            l.extend(last_failure(t));
            return l;
        }
        Some(Action::Escalate { to, reason }) => {
            l.push(format!(
                "DỪNG model hiện tại. Task này vượt khả năng ở tier trước ({reason}). Task đã được nâng lên tier `{to}`. Nếu model đang chạy chưa đạt tier này: đổi sang model mạnh hơn. Khi đã dùng model đủ tier, chạy `pxh engine ack {id}` rồi `pxh engine verify {id}` (verify bị chặn cho tới khi ack)."
            ));
            l.extend(last_failure(t));
            return l;
        }
        Some(Action::Retry { focus }) => {
            if is_missing_step(focus) {
                l.push(focus.clone());
                return l;
            }
            l.push(format!(
                "Lần verify trước FAIL. Chỉ sửa đúng lỗi này rồi chạy lại `pxh engine verify {id}`:"
            ));
            l.push(format!("    {}", focus.replace('\n', "\n    ")));
            return l;
        }
        None => {}
    }
    if t.executor == "deterministic" && !t.checks.is_empty() {
        l.push(format!(
            "Không cần suy luận. Chạy: `pxh engine verify {id}`"
        ));
        return l;
    }
    l.push(format!(
        "1. Làm: {} - đáp ứng đủ các AC ở trên, không vượt SCOPE.",
        t.title
    ));
    if crate::engine::plan::is_review_title(&t.title) {
        l.push(format!(
            "   Đây là SELF-REVIEW: trong `complete {id} --note` ghi rõ \"self-review, không độc lập\" trừ khi một reviewer riêng đã chạy thật và bạn có bằng chứng; chỉ tính là attested."
        ));
    }
    if t.checks.is_empty() {
        let hint = if t.title.contains("Implement") || t.title == "Minimal Patch" {
            format!("`pxh engine add-check {id} tests` (hoặc `cmd <program> <args>`, `exists <path>`, `contains <path> <text>`)")
        } else {
            format!("`pxh engine add-check {id} exists|contains|cmd ...` nếu kiểm tra tự động được")
        };
        l.push(format!(
            "2. Gắn check: {hint}. Rồi `pxh engine verify {id}`."
        ));
        l.push(format!(
            "3. Nếu không thể tự động hóa: `pxh engine complete {id} --note \"<kết quả cụ thể>\"` (chỉ tính là attested)."
        ));
    } else {
        l.push(format!("2. Chạy: `pxh engine verify {id}`"));
        if crate::engine::plan::is_review_title(&t.title) {
            l.push(format!(
                "3. Check phụ pass rồi vẫn phải: `pxh engine complete {id} --note \"<findings; self-review, không độc lập>\"`."
            ));
        }
    }
    l
}

/// Các task đã verified nhưng hết hạn vì mã nguồn đổi.
fn stale_ids(r: &Run) -> Vec<&str> {
    r.tasks
        .iter()
        .filter(|t| t.verified && t.stale)
        .map(|t| t.id.as_str())
        .collect()
}

pub fn verify_command(
    project_root: &Path,
    task: &str,
    run: Option<&str>,
) -> Result<(String, bool)> {
    verify_with(project_root, task, &[], run)
}

/// Chạy verify một task, gắn thêm check `spec` nếu có. `bool` = false khi check FAIL (CLI phải thoát
/// mã khác 0).
pub fn verify_with(
    project_root: &Path,
    task: &str,
    spec: &[String],
    run: Option<&str>,
) -> Result<(String, bool)> {
    let mut r = load(project_root, run)?;
    if !spec.is_empty() {
        let check = parse_check(spec)?;
        // Chạy lại đúng lệnh cũ sau khi sửa tiếp thì không gắn trùng.
        if !r.task_mut(task)?.checks.contains(&check) {
            r.add_check(task, check)?;
        }
    }
    let out = r.verify_task(project_root, task);
    // Checkpoint kể cả khi fail để giữ evidence.
    save(project_root, &mut r)?;
    let msg = out?;
    let m = r.metrics();
    let failed = r
        .tasks
        .iter()
        .find(|t| t.id == task && t.status == Status::Failed);
    let next = failed
        .map(|t| format!("\n{}", instruction_for(t).join("\n")))
        .unwrap_or_default();
    let after = if failed.is_none() {
        then_next(&r)
    } else {
        String::new()
    };
    let text = if r.is_short() || r.is_plan_doc() {
        format!("{msg}{next}{after}")
    } else {
        format!(
            "{msg}{next}\nVerdict hiện tại: {} (coverage {:.0}%){after}",
            m.verdict,
            m.verification_coverage * 100.0
        )
    };
    Ok((text, failed.is_none()))
}

/// Số liệu của một run tại thời điểm verify (đo được, không ước đoán). Report là số liệu lịch sử
/// nên không trừ các kết quả đã hết hạn, chỉ ghi riêng ở `tasks_stale`; trạng thái hiện tại xem `status`.
fn run_report(r: &Run) -> serde_json::Value {
    let stale = r.metrics().tasks_stale;
    let mut at_run = r.clone();
    for t in &mut at_run.tasks {
        t.stale = false;
    }
    let m = at_run.metrics();
    let first_pass = r
        .tasks
        .iter()
        .filter(|t| t.verified && t.retries == 0)
        .count();
    let highest = r
        .tasks
        .iter()
        .map(|t| t.tier.as_str())
        .max_by_key(|t| crate::engine::recovery::tier_index(t))
        .unwrap_or("economy");
    serde_json::json!({
        "run": r.id,
        "intent": r.intent,
        "level": r.level,
        "complexity": r.complexity,
        "verdict": m.verdict,
        "tasks_total": m.tasks_total,
        "tasks_done": m.tasks_done,
        "tasks_verified": m.tasks_verified,
        "tasks_stale": stale,
        "tasks_attested": m.tasks_attested,
        "verification_coverage": m.verification_coverage,
        "first_pass_verified": first_pass,
        "retries": m.retries,
        "escalations": m.escalations,
        "highest_tier": highest,
        "deterministic_tasks": m.deterministic_tasks,
        "context_tokens": m.est_context_tokens,
        "context_reduction": m.context_reduction,
        "completed": m.tasks_done == m.tasks_total && m.tasks_total > 0,
    })
}

fn render_report(rows: &[serde_json::Value]) -> String {
    let n = rows.len() as f64;
    let sum = |k: &str| {
        rows.iter()
            .map(|r| r[k].as_f64().unwrap_or(0.0))
            .sum::<f64>()
    };
    let completed = rows
        .iter()
        .filter(|r| r["completed"].as_bool() == Some(true))
        .count();
    let mut l = vec![format!("PXH Engine Report ({} run)", rows.len())];
    for r in rows {
        l.push(format!(
            "- {} | {} | {} | verified {}/{} | first-pass {} | retries {} | escalations {} | tier cao nhất {} | context ~{} tok (-{:.0}%)",
            r["run"].as_str().unwrap_or("?"),
            r["intent"].as_str().unwrap_or("?"),
            r["verdict"].as_str().unwrap_or("?"),
            r["tasks_verified"],
            r["tasks_total"],
            r["first_pass_verified"],
            r["retries"],
            r["escalations"],
            r["highest_tier"].as_str().unwrap_or("?"),
            r["context_tokens"],
            r["context_reduction"].as_f64().unwrap_or(0.0) * 100.0
        ));
    }
    if n > 0.0 {
        l.push(format!(
            "Tổng: hoàn tất {completed}/{} run | coverage TB {:.0}% | retries {} | escalations {} | context giảm TB {:.0}%",
            rows.len(),
            sum("verification_coverage") / n * 100.0,
            sum("retries") as u32,
            sum("escalations") as u32,
            sum("context_reduction") / n * 100.0
        ));
    }
    l.push("Lưu ý: số liệu đo trên các run thực tế của máy này; để so sánh model hãy chạy cùng bộ task và dùng `--json`.".into());
    l.join("\n")
}

/// Skill chuyên môn engine đã chọn cho run này.
fn skill_note(items: &[String]) -> Option<String> {
    let cmds: Vec<String> = items
        .iter()
        .filter_map(|i| i.strip_prefix("skill:"))
        .filter(|id| crate::services::skill_pick::is_managed(id))
        .map(|id| format!("`pxh skills show {id}`"))
        .collect();
    (!cmds.is_empty()).then(|| {
        format!(
            "Skill hợp với việc này, đọc một lần trước khi thiết kế và viết code, chỉ áp dụng phần liên quan: {}",
            cmds.join(", ")
        )
    })
}

/// Tới bước viết code mà skill được chọn chưa được mở: gợi ý in lúc tạo plan dễ bị bỏ qua.
fn unread_skill_reminder(r: &Run) -> Option<String> {
    let writing = crate::engine::plan::runnable(&r.tasks)
        .iter()
        .any(|t| crate::engine::plan::is_write_step(&t.title));
    if r.is_short() || !writing {
        return None;
    }
    let cmds: Vec<String> = r
        .context
        .items
        .iter()
        .filter_map(|i| i.strip_prefix("skill:"))
        .filter(|id| crate::services::skill_pick::is_managed(id))
        .filter(|id| !r.skills_read.iter().any(|s| s == id))
        .map(|id| format!("`pxh skills show {id}`"))
        .collect();
    (!cmds.is_empty()).then(|| {
        format!(
            "CHƯA ĐỌC SKILL. Trước khi viết code, chạy {} rồi đối chiếu thiết kế và test với các mục liên quan (đã viết code thì soát lại theo đó).",
            cmds.join(" và ")
        )
    })
}

/// Task kế tiếp cần làm. `with_context` = in kèm danh sách context (chỉ cần một lần mỗi phiên).
fn render_next(r: &Run, with_context: bool) -> String {
    if r.is_short() || r.is_plan_doc() {
        return render_short(r, with_context);
    }
    let ready = crate::engine::plan::runnable(&r.tasks);
    let stale = stale_ids(r);
    if ready.is_empty() && !stale.is_empty() {
        let mut l = vec![format!(
            "Mã nguồn đã đổi sau khi verify: {} kết quả HẾT HẠN. Chạy lại lần lượt, chưa được báo Verified:",
            stale.len()
        )];
        l.extend(stale.iter().map(|id| format!("- `pxh engine verify {id}`")));
        return l.join("\n");
    }
    if ready.is_empty() {
        let m = r.metrics();
        return format!(
            "Không còn task sẵn sàng. Verdict hiện tại: {}\n{}",
            m.verdict,
            render_status(r)
        ) + if r.level == "fix" {
            "\nBáo cho người dùng đúng verdict này: đã sửa gì, đã thử biến thể nào, phần nào chưa kiểm chứng."
        } else {
            ""
        };
    }
    let mut l = vec![format!(
        "Resume run {} - {} task sẵn sàng. Làm LẦN LƯỢT từng task, không nhảy bước:",
        r.id,
        ready.len()
    )];
    if !stale.is_empty() && ready.iter().any(|t| t.title == "Report") {
        l.push(
            "TRƯỚC HẾT chạy lại các kết quả đã hết hạn (Report bị chặn cho tới khi xong):".into(),
        );
        l.extend(stale.iter().map(|id| format!("- `pxh engine verify {id}`")));
    }
    let reminder = unread_skill_reminder(r);
    l.extend(reminder.iter().map(|m| format!("\n{m}")));
    for t in ready {
        l.push(format!(
            "\n>> {} ({}, tier {}, đã thử {} lần)",
            t.id, t.title, t.tier, t.attempts
        ));
        for a in &t.acceptance {
            l.push(format!("   AC: {a}"));
        }
        for line in instruction_for(t) {
            l.push(format!("   {line}"));
        }
    }
    if !stale.is_empty() {
        l.push(format!(
            "\nLưu ý: kết quả verify của {} đã hết hạn vì mã nguồn đổi; phải verify lại trước khi báo cáo kết quả.",
            stale.join(", ")
        ));
    }
    if !with_context {
        return l.join("\n");
    }
    if let Some(note) = skill_note(&r.context.items).filter(|_| reminder.is_none()) {
        l.push(format!("\n{note}"));
    }
    if r.context.no_source_match {
        l.push(format!(
            "\nCHƯA TÌM ĐƯỢC FILE MÃ NGUỒN nào khớp mô tả. Tự tìm trước khi sửa: dịch mô tả sang từ tiếng Anh thường dùng trong code rồi chạy `pxh engine context \"<tên hàm/lớp/thông báo lỗi>\"`, hoặc tìm bằng grep. Quy tắc cần nạp: {}",
            r.context.items.join(", ")
        ));
    } else {
        l.push(format!(
        "\nContext cần nạp (đã chọn sẵn, đừng đọc cả repo; `file:từ-đến` = đọc các dòng đó trước, số dòng tính lúc tạo plan. Đoạn trích là phỏng đoán: nếu chưa thấy hàm/lớp cần sửa thì tìm theo tên trong chính file đó rồi mới sang file khác): {}",
        r.context.items.join(", ")
        ));
    }
    if !r.context.large_files.is_empty() {
        l.push(large_note(&r.context.large_files));
    }
    l.join("\n")
}

fn render_short_header(r: &Run) -> String {
    let mut l = vec![format!(
        "Run {} | {} / {} | {}",
        r.id,
        r.intent,
        r.level,
        r.prompt.chars().take(80).collect::<String>()
    )];
    // Lý do không dùng được cả bộ test đã nằm trong lệnh verify được gợi ý.
    let useful = !r.tasks[0].checks.is_empty();
    if let Some(b) = r.test_baseline.as_ref().filter(|_| useful) {
        l.push(crate::engine::baseline::describe(b, false));
    }
    l.extend(r.crlf_hint.clone());
    l.extend(
        r.capability_notes
            .iter()
            .map(|n| format!("Capability: {n}")),
    );
    l.join("\n")
}

/// Quy trình một bước: mọi thứ cần biết nằm trong một lần in, không cần `resume` hay `status`.
fn render_short(r: &Run, with_context: bool) -> String {
    let t = &r.tasks[0];
    let id = &t.id;
    if r.is_plan_doc() {
        return render_plan_doc(r, with_context);
    }
    if t.status == Status::Done && !t.stale {
        let gaps = r.gaps();
        let gaps = if gaps.is_empty() {
            String::new()
        } else {
            format!(" (chưa chứng minh: {})", gaps.join("; "))
        };
        return format!(
            "XONG. Verdict: {}{gaps}. Báo đúng verdict này kèm nguyên nhân, chỗ đã sửa, test đã thêm. Không cần chạy thêm lệnh `pxh` nào.",
            r.metrics().verdict
        );
    }
    if t.stale {
        return format!(
            "Mã nguồn đã đổi sau khi verify, kết quả HẾT HẠN. Chạy lại: `pxh engine verify {id}`"
        );
    }
    let mut l = Vec::new();
    if with_context {
        let source: Vec<&str> = r
            .context
            .items
            .iter()
            .filter_map(|i| i.strip_prefix("source:"))
            .collect();
        l.push(if r.context.no_source_match || source.is_empty() {
            "CHƯA TÌM ĐƯỢC FILE MÃ NGUỒN nào khớp mô tả: tự tìm bằng grep theo tên hàm hoặc thông báo lỗi.".to_string()
        } else {
            format!(
                "Đọc trước (đã chọn sẵn, `file:từ-đến` = các dòng đó; là phỏng đoán, thiếu thì tìm theo tên hàm): {}",
                source.join(", ")
            )
        });
        if !r.context.large_files.is_empty() {
            l.push(large_note(&r.context.large_files));
        }
    }
    if t.next_action.is_some() {
        l.extend(instruction_for(t));
        return l.join("\n");
    }
    l.push("Làm trong MỘT lượt:".into());
    l.extend(t.acceptance.iter().map(|a| format!("- {a}")));
    // `npm test` bị chặn vì có bước ghi file thì đừng gợi ý chính nó.
    let npm = match &r.suite_gap {
        Some(g) if g.contains("npm") => "",
        _ => ", `cmd npm test -- src/x.test.ts`",
    };
    let own = format!("`pxh engine verify {id} cmd <lệnh chạy riêng file test đó>` (vd. `cmd python -m pytest tests/test_x.py`, `cmd node --test test/x.test.js`{npm}; không dùng được `npx` và toán tử shell)");
    l.push(match (&r.suite_gap, t.checks.is_empty()) {
        (None, false) => {
            format!("Sửa xong mới chạy, một lần: `pxh engine verify {id}` (chạy cả bộ test)")
        }
        (why, _) => format!(
            "Sửa xong mới chạy, một lần: {own}. Lý do cần lệnh riêng: {}. Không có cách nào chạy test thì `pxh engine complete {id} --note \"<đã thử tay gì>\"`",
            why.as_deref().unwrap_or("chưa có check nào")
        ),
    });
    l.join("\n")
}

/// Chỉ ghi file kế hoạch: việc phải làm, khung bắt buộc và một lệnh kiểm tra.
fn render_plan_doc(r: &Run, with_context: bool) -> String {
    let t = &r.tasks[0];
    let id = &t.id;
    let path = t
        .checks
        .iter()
        .find_map(|c| match c {
            Check::PlanFile { path } => Some(path.as_str()),
            _ => None,
        })
        .unwrap_or("Plan.md");
    if t.status == Status::Done && !t.stale {
        return format!("XONG. `{path}` đủ mục, đã điền, đường dẫn nêu ra đều có thật và không file nào khác bị sửa. Engine KHÔNG đánh giá được kế hoạch hay hay dở: tóm tắt cho người dùng rồi DỪNG, chờ họ duyệt. Chưa sửa code, chưa cài gì.");
    }
    if t.stale {
        return format!("`{path}` đã đổi sau khi kiểm. Chạy lại: `pxh engine verify {id}`");
    }
    if t.next_action.is_some() {
        return instruction_for(t).join("\n");
    }
    let mut l = vec![format!(
        "CHỈ được ghi một file: `{path}`. Không sửa code, không cài gì, không tạo file khác."
    )];
    if with_context {
        let items: Vec<&str> = r
            .context
            .items
            .iter()
            .filter_map(|i| {
                i.strip_prefix("source:").or_else(|| {
                    i.strip_prefix("rule:")
                        .filter(|n| n.starts_with("workflows/"))
                })
            })
            .collect();
        l.push(format!(
            "Đọc trước: file cấu hình và cây thư mục của project, rồi {} (`workflows/` không có trong project thì đọc trong `~/.pxh/workflows/`)",
            items.join(", ")
        ));
    }
    if r.files_before.keys().any(|f| f.eq_ignore_ascii_case(path)) {
        l.push(format!(
            "`{path}` đã có sẵn: đọc và cập nhật nó, giữ những gì người dùng đã quyết định."
        ));
    }
    if let Some(e) = &r.environment {
        l.push(format!("{e}. Đưa việc này vào kế hoạch ở mức P1."));
    }
    l.extend(t.acceptance.iter().map(|a| format!("- {a}")));
    l.push(format!(
        "Khung bắt buộc (giữ tên mục và cột của bảng, thay hết phần trong <điền ...>):\n{}",
        crate::engine::plan_doc::skeleton()
    ));
    l.push(format!("Viết xong chạy một lần: `pxh engine verify {id}`"));
    l.join("\n")
}

/// Quy trình ngắn: in luôn bước kế tiếp để không phải gọi thêm `resume`. Quy trình dài: chỉ nhắc
/// skill chưa đọc, vì model hay `complete` nhiều bước liền mà không `resume`.
fn then_next(r: &Run) -> String {
    if r.level == "fix" || r.is_plan_doc() {
        format!("\n\n{}", render_next(r, false))
    } else {
        unread_skill_reminder(r)
            .map(|m| format!("\n\n{m}"))
            .unwrap_or_default()
    }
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
        EngineAction::Plan {
            prompt,
            budget,
            no_baseline,
        } => {
            let p = join(&prompt)?;
            if crate::services::clean::is_cleanup_request(&p) {
                return Ok(crate::services::clean::CLEANUP_CARD.into());
            }
            let pt = detect_project_context(project_root).project_type;
            let class = classify(&p, &pt);
            let skills = discover_skills(project_root, global_dir)?;
            let ctx = compile(&p, project_root, &pt, &class, &skills, budget);
            let caps = probe_capabilities(project_root, global_dir)?;
            let id = new_run_id(project_root);
            let mut tasks = decompose(&class, project_root);
            let blender = caps.iter().any(|c| {
                c.id == "game_3d" && c.active_provider.as_deref() == Some("blender") && c.verified()
            });
            let needs = game::needs(&p, &class, &pt, project_root, blender, &shot::available);
            game::apply(&mut tasks, &needs, &id);
            let route = crate::services::skill_pick::design_route(project_root, &p);
            if let Some(n) = page::needs(&p, &class, project_root, route, &shot::available) {
                page::apply(&mut tasks, &n, &id);
            }
            validate_dag(&tasks).map_err(PxhError::Validation)?;
            let mut run = Run {
                version: STATE_VERSION,
                id,
                prompt: p,
                created_at: now_secs(),
                updated_at: now_secs(),
                intent: class.intent.into(),
                level: class.level.into(),
                read_only: class.read_only,
                complexity: class.complexity,
                context: ContextSummary::from(&ctx),
                capability_notes: capability_notes(&class.domains, &caps),
                doc_baseline: crate::services::engineering::audit_project_docs(project_root).issues,
                test_baseline: None,
                crlf_hint: None,
                start_commit: crate::engine::repo::head(project_root),
                nothing_fixed: false,
                no_new_test: false,
                suite_gap: None,
                files_before: if class.level == "plan" {
                    crate::engine::fingerprint::files(project_root)
                } else {
                    Default::default()
                },
                // Lỗi đơn lẻ: thiếu thư viện đã được báo qua lần chạy test trước khi sửa.
                environment: if class.level == "plan" || !class.read_only && class.level != "fix" {
                    crate::services::environment::missing_line(project_root)
                } else {
                    None
                },
                skills_read: vec![],
                no_test_runner: !class.read_only
                    && crate::services::engineering::detect_test_runner(project_root).is_none(),
                tasks,
                escalations: 0,
                events: vec![],
            };
            run.event(format!(
                "plan created ({} task, confidence {:.2})",
                run.tasks.len(),
                class.confidence
            ));
            if !class.recognized {
                run.event("cảnh báo: intent không nhận diện được, mặc định Ask/Read-Only");
            }
            // Lưu trước: plan vẫn dùng được nếu bị ngắt trong lúc chạy test.
            let path = save(project_root, &mut run)?;
            let has_test_check = run
                .tasks
                .iter()
                .any(|t| t.checks.contains(&Check::TestRunner));
            if !no_baseline && !run.read_only && has_test_check {
                let limit = if run.is_short() {
                    FIX_BASELINE_TIMEOUT
                } else {
                    BASELINE_TIMEOUT
                };
                let before = run_tests(project_root, limit, true);
                if crate::engine::baseline::is_real_failure(&before) {
                    let files = crate::engine::repo::crlf_test_data(
                        project_root,
                        crate::engine::context::is_test_path,
                        &before.failures,
                    );
                    run.crlf_hint = crate::engine::baseline::crlf_hint(&files, &before.failures);
                }
                if run.is_short() {
                    run.set_suite_gap(&before);
                }
                run.test_baseline = Some(before);
                save(project_root, &mut run)?;
            }
            let warning = if class.recognized {
                String::new()
            } else {
                format!("CẢNH BÁO: {UNRECOGNIZED_WARNING}\n\n")
            };
            if run.is_plan_doc() {
                return Ok(format!(
                    "{}\n{}",
                    render_short_header(&run),
                    render_plan_doc(&run, true)
                ));
            }
            if run.is_short() {
                if run.no_test_runner {
                    run.suite_gap = Some("Không nhận ra test runner của project".into());
                    save(project_root, &mut run)?;
                }
                return Ok(format!(
                    "{}\n{}",
                    render_short_header(&run),
                    render_short(&run, true)
                ));
            }
            Ok(format!(
                "{warning}{}\n\n{}\n\nCheckpoint: {}\nTiếp theo: `pxh engine resume` | gắn check: `pxh engine add-check <task> ...` | `pxh engine verify <task>`{}",
                render_context(&ctx),
                render_status(&run),
                path.display(),
                then_next(&run)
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
        EngineAction::Resume { run } => Ok(render_next(&load(project_root, run.as_deref())?, true)),
        EngineAction::AddCheck { task, spec, run } => {
            let mut r = load(project_root, run.as_deref())?;
            let check = parse_check(&spec)?;
            r.add_check(&task, check)?;
            save(project_root, &mut r)?;
            Ok(format!("Đã gắn check vào {task}."))
        }
        EngineAction::Verify { task, spec, run } => {
            verify_with(project_root, &task, &spec, run.as_deref()).map(|(text, _)| text)
        }
        EngineAction::Complete { task, note, run } => {
            let mut r = load(project_root, run.as_deref())?;
            let msg = r.complete_task(project_root, &task, &note)?;
            save(project_root, &mut r)?;
            Ok(format!("{msg}{}", then_next(&r)))
        }
        EngineAction::Shot {
            name,
            path,
            url,
            run,
        } => {
            if name == listen::LISTEN {
                let n = listen::write(project_root).map_err(PxhError::Validation)?;
                return Ok(format!("Đã tạo {} với {n} tiếng. Nhờ người dùng mở bằng trình duyệt, nghe rồi dán kết quả lại; AI không nghe được nên không tự duyệt.", listen::FILE));
            }
            let r = load(project_root, run.as_deref())?;
            let dir = game::compare_dir(&r.id);
            if name == page::PAGE {
                let (url, problems) =
                    page::look(project_root, &dir, path.as_deref(), url.as_deref())
                        .map_err(PxhError::Validation)?;
                return Ok(page::describe(&url, &dir, &problems));
            }
            if name == brief::LOOP {
                let (at, problems) = brief::play(project_root, &dir, url.as_deref())
                    .map_err(PxhError::Validation)?;
                return Ok(brief::describe(&at, &dir, &problems));
            }
            let m = shot::measure(project_root, &dir, &name, path.as_deref(), url.as_deref())
                .map_err(PxhError::Validation)?;
            let mut text = shot::describe(&m);
            if name != shot::TRIANGLES {
                text.push_str(&format!("\nĐã chụp: {dir}/{name}.png. Mở ảnh ra xem."));
                if project_root.join(brief::REFERENCE).is_file() {
                    text.push_str(&format!(
                        " Mở cả ảnh chuẩn {} rồi nêu tối đa 3 chỗ lệch nhất để sửa lượt này.",
                        brief::REFERENCE
                    ));
                }
            }
            Ok(text)
        }
        EngineAction::Report { run, all, json } => {
            let runs: Vec<Run> = if all {
                crate::engine::state::load_all(project_root)?
            } else {
                vec![load(project_root, run.as_deref())?]
            };
            let rows: Vec<_> = runs.iter().map(run_report).collect();
            if json {
                Ok(serde_json::to_string_pretty(&rows)?)
            } else {
                Ok(render_report(&rows))
            }
        }
        EngineAction::RmCheck { task, index, run } => {
            let mut r = load(project_root, run.as_deref())?;
            let msg = r.remove_check(&task, index)?;
            save(project_root, &mut r)?;
            Ok(msg)
        }
        EngineAction::Ack { task, run } => {
            let mut r = load(project_root, run.as_deref())?;
            let msg = r.ack_task(&task)?;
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

    fn blank_task() -> Task {
        crate::engine::plan::decompose(&classify("implement feature", "tools"), Path::new("."))
            .remove(0)
    }

    #[test]
    fn instruction_stops_on_escalate_and_ask_human() {
        let mut t = blank_task();
        t.next_action = Some(Action::Escalate {
            to: "standard".into(),
            reason: "lặp lỗi".into(),
        });
        let i = instruction_for(&t).join("\n");
        assert!(i.contains("DỪNG") && i.contains("standard"));
        t.next_action = Some(Action::AskHuman {
            reason: "thiếu tool".into(),
        });
        assert!(instruction_for(&t).join("\n").contains("Hỏi người dùng"));
        t.next_action = Some(Action::Retry {
            focus: "error: x".into(),
        });
        assert!(instruction_for(&t).join("\n").contains("error: x"));
    }

    #[test]
    fn review_instruction_requires_self_review_disclosure() {
        let mut t = blank_task();
        t.title = crate::engine::plan::REVIEW_SELF_LABEL.to_string();
        let i = instruction_for(&t).join("\n");
        assert!(i.contains("SELF-REVIEW") && i.contains("không độc lập"));
        let mut t2 = blank_task();
        t2.title = "Review".into();
        assert!(instruction_for(&t2).join("\n").contains("SELF-REVIEW"));
        assert!(!instruction_for(&blank_task())
            .join("\n")
            .contains("SELF-REVIEW"));
    }

    #[test]
    fn instruction_for_fresh_ai_task_lists_steps() {
        let i = instruction_for(&blank_task()).join("\n");
        assert!(i.contains("add-check") && i.contains("complete"));
    }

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
        let args = |v: &[&str]| match parse_check(&s(v)).unwrap() {
            Check::Command { program, args } => format!("{program}|{}", args.join("|")),
            _ => panic!("phải là command"),
        };
        assert_eq!(args(&["cmd", "cargo test"]), "cargo|test");
        assert_eq!(
            args(&["cmd", "npm test -- -t 'a & b' tests\\x.js", "--ci"]),
            "npm|test|--|-t|a & b|tests\\x.js|--ci"
        );
        // Đã tách sẵn thì giữ nguyên từng đối số.
        assert_eq!(args(&["cmd", "go", "test", "a & b"]), "go|test|a & b");
        for bad in [
            "cd x && cargo test",
            "cargo test | tail",
            "cargo 'test",
            "  ",
        ] {
            assert!(parse_check(&s(&["cmd", bad])).is_err(), "{bad}");
        }
    }
}
