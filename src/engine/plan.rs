//! Task decomposition: workflow level -> DAG task có dependency, acceptance criteria và check.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::assets::ADAPTIVE_WORKFLOW_JSON;
use crate::engine::exec::focus_lines;
use crate::engine::intent::Classification;
use crate::engine::recovery::{
    classify_failure, tier_for_complexity, tier_index, Action, FailureKind,
};
use crate::engine::verify::{Check, Evidence};
use crate::services::engineering::{detect_test_runner, find_changelog};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Pending,
    Done,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    pub id: String,
    pub title: String,
    /// `ai` = cần reasoning; `deterministic` = Rust tự kiểm tra, không tốn model call.
    pub executor: String,
    pub tier: String,
    pub depends_on: Vec<String>,
    pub acceptance: Vec<String>,
    pub checks: Vec<Check>,
    pub status: Status,
    pub attempts: u32,
    pub attempts_at_tier: u32,
    /// true chỉ khi mọi check đã pass với evidence thực thi.
    pub verified: bool,
    pub evidence: Vec<Evidence>,
    pub last_signature: Option<String>,
    pub next_action: Option<Action>,
    pub note: Option<String>,
    /// Số lần verify lại sau một lần FAIL (verify lại sau khi đã pass không phải là retry).
    #[serde(default)]
    pub retries: u32,
    /// Lần FAIL gần nhất xảy ra khi mới chỉ có file test thay đổi: chưa phải một lần sửa hỏng.
    #[serde(default)]
    pub test_first: bool,
    /// Dấu vân tay mã nguồn lúc verify pass (xem `engine::fingerprint`).
    #[serde(default)]
    pub fingerprint: Option<String>,
    /// Dấu vân tay mã nguồn lúc engine đòi thử thêm biến thể của lỗi. None = chưa đòi.
    #[serde(default)]
    pub variants_asked: Option<String>,
    /// Tính lại mỗi lần load: đã verified nhưng mã nguồn liên quan đã đổi.
    #[serde(default, skip_deserializing)]
    pub stale: bool,
}

impl Task {
    /// Có evidence pass và evidence đó còn đúng với mã nguồn hiện tại.
    pub fn is_fresh_verified(&self) -> bool {
        self.verified && !self.stale
    }

    /// Lỗi của lần chạy check gần nhất bị fail, rút gọn; rỗng nếu check không chạy tới nơi
    /// (thiếu công cụ, bị từ chối...) vì khi đó lý do đã nói đủ.
    pub fn failure_focus(&self, max: usize) -> String {
        self.evidence
            .iter()
            .rev()
            .find(|e| !e.passed)
            .filter(|e| {
                matches!(
                    classify_failure(e),
                    FailureKind::Failed | FailureKind::Timeout
                )
            })
            .map(|e| focus_lines(&e.excerpt, max))
            .unwrap_or_default()
    }

    /// Lần chạy gần nhất của mọi check đều pass.
    pub fn checks_passed(&self) -> bool {
        self.checks.iter().all(|c| {
            let label = c.label();
            self.evidence
                .iter()
                .rev()
                .find(|e| e.check == label)
                .is_some_and(|e| e.passed)
        })
    }
}

pub fn workflow_steps(level: &str) -> Vec<String> {
    serde_json::from_str::<Value>(ADAPTIVE_WORKFLOW_JSON)
        .ok()
        .and_then(|v| {
            v.get("levels")?
                .get(level)?
                .get("steps")?
                .as_array()
                .cloned()
        })
        .map(|a| {
            a.iter()
                .filter_map(|s| s.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

/// Nhãn hiển thị của task. Engine không thể chứng minh reviewer độc lập (review luôn là attested),
/// nên bước "Independent Review" của workflow Specialized được ghi nhãn đúng thực tế.
/// Id task vẫn sinh từ tên bước gốc (vd. `t7-independent-review`) để run đã lưu không bị vỡ.
pub fn display_title(step: &str) -> String {
    match step {
        "Independent Review" => REVIEW_SELF_LABEL.to_string(),
        other => other.to_string(),
    }
}

pub const REVIEW_SELF_LABEL: &str = "Review (self-review, KHÔNG độc lập nếu chưa có reviewer thật)";

pub fn is_review_title(title: &str) -> bool {
    title == "Review" || title == REVIEW_SELF_LABEL || title == "Independent Review"
}

pub fn is_write_step(step: &str) -> bool {
    matches!(
        step,
        "Minimal Patch" | "Implement" | "Specialized Implement"
    )
}

fn acceptance_for(step: &str) -> Vec<String> {
    let v: &[&str] = match step {
        "Understand" => &["TARGET, EXPECTED RESULT, SCOPE được xác định", "Context Compiler output được dùng thay vì đọc toàn repo"],
        "Specify" | "Specify & Plan" | "Plan" => &["Task contract và các bước được ghi lại", "Phương án có thể kiểm chứng"],
        "Domain Probe" => &["Capability thực tế của domain đã được kiểm tra (evidence: executed/installed)"],
        "Test Strategy" => &["Mỗi acceptance criteria có check cụ thể (`engine add-check`) hoặc lý do không tự động hóa được"],
        "Minimal Patch" | "Implement" | "Specialized Implement" => &["Chỉ sửa trong SCOPE", "Không thêm dependency/feature ngoài yêu cầu"],
        "Write Plan" => &[
            "Đọc project thật trước khi viết. Mỗi nhận xét về hiện trạng phải có căn cứ (file, cấu hình); đường dẫn nêu trong mục Hiện trạng phải có thật",
            "Đưa ra một cấu trúc hợp với project này và lý do; giữ framework và quy ước đang có nếu chúng còn dùng được",
            "Nêu 1-3 hướng mở rộng có khả năng xảy ra kèm căn cứ, và thứ CHƯA nên làm bây giờ. Không dựng sẵn thứ chưa cần",
            "Việc chia nhỏ, xếp theo thứ tự làm, mỗi việc có cách kiểm tra riêng: lệnh chạy được hoặc điều quan sát được",
        ],
        "Verify" => &["Test runner phát hiện thực tế đã chạy và pass"],
        "Review" | "Independent Review" => &["Findings theo Correctness/Security/Performance/Maintainability/Regression", "Không tuyên bố 'independent' nếu không có evidence thực thi từ reviewer riêng"],
        "Report" => &["Báo cáo Verified / Partially Verified / Not Verified kèm evidence", "Nêu rõ phần chưa verify được"],
        _ => &["Hoàn thành bước theo workflow"],
    };
    v.iter().map(|s| s.to_string()).collect()
}

const FIX_AC: [&str; 2] = [
    "Tìm đúng nguyên nhân rồi sửa ở đó; hàm khác có cùng cách xử lý thì cũng xem. Chỉ sửa trong SCOPE, không thêm dependency hay tính năng",
    "Thêm test fail khi chưa sửa và pass khi đã sửa, gồm cả trường hợp ngoài ví dụ: giá trị khác cùng nhóm, rỗng hoặc lặp lại, lồng nhau, trường hợp gần giống phải giữ nguyên",
];

const STRUCTURE_AC: &str = "Đề xuất cấu trúc theo `workflows/architecture.md` (không có trong project thì đọc trong `~/.pxh/workflows/`): 1-3 phương án, khuyến nghị một; nêu 1-3 hướng mở rộng có khả năng xảy ra kèm căn cứ và thứ CHƯA làm bây giờ";

const NO_RUNNER_AC: &str = "Không nhận ra test runner: gắn lệnh test bằng `engine add-check`, hoặc ghi rõ là CHƯA kiểm chứng bằng test";

fn slug(step: &str) -> String {
    step.to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

/// Sinh DAG từ workflow level. Intent read-only không bao giờ có bước ghi.
///
/// Tier chỉ theo độ phức tạp của task. Context không vừa ngân sách không phải dấu hiệu task khó: ở
/// project cỡ vừa trở lên gần như lúc nào cũng có file xếp hạng thấp bị bỏ lại.
pub fn decompose(class: &Classification, project_root: &Path) -> Vec<Task> {
    let base_tier = tier_for_complexity(class.complexity);
    let has_runner = detect_test_runner(project_root).is_some();

    let changelog = matches!(class.intent, "Build" | "Debug")
        .then(|| find_changelog(project_root))
        .flatten();

    let mut tasks: Vec<Task> = Vec::new();
    let mut ids: BTreeMap<String, String> = BTreeMap::new(); // step -> id
    let mk = |id: String,
              title: String,
              executor: &str,
              tier: &str,
              deps: Vec<String>,
              acc: Vec<String>,
              checks: Vec<Check>| Task {
        id,
        title,
        executor: executor.into(),
        tier: tier.into(),
        depends_on: deps,
        acceptance: acc,
        checks,
        status: Status::Pending,
        attempts: 0,
        attempts_at_tier: 0,
        verified: false,
        evidence: vec![],
        last_signature: None,
        next_action: None,
        note: None,
        retries: 0,
        test_first: false,
        fingerprint: None,
        variants_asked: None,
        stale: false,
    };

    let steps: Vec<String> = workflow_steps(class.level)
        .into_iter()
        .filter(|s| !(class.read_only && is_write_step(s)))
        .collect();
    let last = steps.last().cloned();

    for step in steps {
        let n = tasks.len() + 1;
        let id = format!("t{n}-{}", slug(&step));
        let prev = tasks.last().map(|t| t.id.clone());
        let mut deps: Vec<String> = prev.clone().into_iter().collect();
        let (executor, mut tier, mut checks) = match step.as_str() {
            "Verify" => (
                if has_runner { "deterministic" } else { "ai" },
                "economy".to_string(),
                if has_runner {
                    vec![Check::TestRunner]
                } else {
                    vec![]
                },
            ),
            "Understand" | "Report" | "Domain Probe" => ("ai", "economy".to_string(), vec![]),
            "Review" | "Independent Review" => (
                "ai",
                if tier_index(base_tier) < 1 {
                    "standard".to_string()
                } else {
                    base_tier.to_string()
                },
                vec![],
            ),
            _ => ("ai", base_tier.to_string(), vec![]),
        };
        if let Some(path) = class
            .plan_file
            .as_ref()
            .filter(|_| matches!(step.as_str(), "Write Plan" | "Plan" | "Specify & Plan"))
        {
            checks.push(Check::PlanFile { path: path.clone() });
        }
        if step == "Verify" && !has_runner {
            tier = base_tier.to_string();
            checks.clear();
        }
        if matches!(step.as_str(), "Review" | "Independent Review") {
            // Review phụ thuộc cả Verify lẫn Doc Sync (nếu có).
            for k in ["Verify", "Doc Sync"] {
                if let Some(v) = ids.get(k) {
                    if !deps.contains(v) {
                        deps.push(v.clone());
                    }
                }
            }
        }
        let mut acc = if class.level == "fix" {
            // Một bước duy nhất: tự nó phải được kiểm chứng.
            if has_runner {
                checks = vec![Check::TestRunner];
            }
            FIX_AC.iter().map(|s| s.to_string()).collect()
        } else if step == "Verify" && !has_runner {
            vec![NO_RUNNER_AC.to_string()]
        } else {
            acceptance_for(&step)
        };
        if let Some(Check::PlanFile { path }) = checks.first().filter(|_| class.level != "plan") {
            acc.push(format!("Ghi kế hoạch ra `{path}` theo khung ở cuối phần này, rồi chờ người dùng duyệt trước khi sửa code:\n{}", crate::engine::plan_doc::skeleton()));
        }
        if class.structural && matches!(step.as_str(), "Plan" | "Specify & Plan") {
            acc.push(STRUCTURE_AC.into());
        }
        if step == "Test Strategy" && class.intent == "Debug" {
            acc.push(
                "Test FAIL đúng triệu chứng được báo, và có cả trường hợp NGOÀI ví dụ trong mô tả"
                    .into(),
            );
        }
        if let Some(f) = changelog.as_ref().filter(|_| Some(&step) == last.as_ref()) {
            acc.push(format!("Project có `{f}`: nếu thay đổi này đáng ghi vào đó mà chưa ghi thì nhắc người dùng kèm câu đề xuất, không tự sửa"));
        }
        ids.insert(step.clone(), id.clone());
        let title = display_title(&step);
        tasks.push(mk(id.clone(), title, executor, &tier, deps, acc, checks));

        // Doc Sync deterministic ngay sau Verify khi có thay đổi ghi.
        if step == "Verify" && !class.read_only && class.level != "quick" {
            let ds_id = format!("t{}-doc-sync", tasks.len() + 1);
            ids.insert("Doc Sync".into(), ds_id.clone());
            tasks.push(mk(
                ds_id,
                "Doc Sync".into(),
                "deterministic",
                "economy",
                vec![id],
                vec!["README/LICENSE/*.md khớp source thực tế (workflows/doc-sync.md)".into()],
                vec![Check::DocSync],
            ));
        }
    }
    tasks
}

/// Kiểm tra DAG: id duy nhất, dependency tồn tại, không có chu trình.
pub fn validate_dag(tasks: &[Task]) -> Result<(), String> {
    let ids: BTreeSet<&str> = tasks.iter().map(|t| t.id.as_str()).collect();
    if ids.len() != tasks.len() {
        return Err("id task bị trùng".into());
    }
    for t in tasks {
        for d in &t.depends_on {
            if !ids.contains(d.as_str()) {
                return Err(format!("{} phụ thuộc task không tồn tại: {d}", t.id));
            }
            if d == &t.id {
                return Err(format!("{} phụ thuộc chính nó", t.id));
            }
        }
    }
    // Kahn
    let mut indeg: BTreeMap<&str, usize> = tasks
        .iter()
        .map(|t| (t.id.as_str(), t.depends_on.len()))
        .collect();
    let mut queue: Vec<&str> = indeg
        .iter()
        .filter(|(_, d)| **d == 0)
        .map(|(k, _)| *k)
        .collect();
    let mut seen = 0;
    while let Some(n) = queue.pop() {
        seen += 1;
        for t in tasks.iter().filter(|t| t.depends_on.iter().any(|d| d == n)) {
            let e = indeg.get_mut(t.id.as_str()).unwrap();
            *e -= 1;
            if *e == 0 {
                queue.push(t.id.as_str());
            }
        }
    }
    if seen != tasks.len() {
        return Err("dependency có chu trình".into());
    }
    Ok(())
}

/// Task sẵn sàng: chưa xong (pending, hoặc failed) và mọi dependency đã done.
pub fn runnable(tasks: &[Task]) -> Vec<&Task> {
    let done: BTreeSet<&str> = tasks
        .iter()
        .filter(|t| t.status == Status::Done)
        .map(|t| t.id.as_str())
        .collect();
    tasks
        .iter()
        .filter(|t| {
            t.status != Status::Done && t.depends_on.iter().all(|d| done.contains(d.as_str()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::testdir::TempDir;

    #[test]
    fn report_mentions_the_changelog() {
        let root = TempDir::new("changelog");
        std::fs::create_dir_all(root.join("docs")).unwrap();
        std::fs::write(root.join("docs/versions.rst"), "x").unwrap();
        let told = |prompt: &str| {
            decompose(&crate::engine::intent::classify(prompt, "tools"), &root)
                .iter()
                .any(|t| {
                    // Quy trình ngắn không có Report: nhắc ở bước cuối.
                    matches!(t.title.as_str(), "Report" | "Minimal Patch")
                        && t.acceptance.join("").contains("`docs/versions.rst`")
                })
        };
        assert!(told("thêm tham số strict cho chunked"));
        assert!(told("sửa lỗi chunked"));
        assert!(!told("review chunked"));
    }
    use crate::engine::intent::classify;

    fn tmp_empty() -> TempDir {
        TempDir::new("plan")
    }

    #[test]
    fn read_only_plan_has_no_write_steps() {
        let c = classify("review the architecture", "tools");
        let tasks = decompose(&c, &tmp_empty());
        assert!(!tasks.iter().any(|t| is_write_step(&t.title)));
        assert!(validate_dag(&tasks).is_ok());
    }

    #[test]
    fn independent_review_is_labelled_honestly_but_id_is_stable() {
        let c = classify("sửa lỗi bảo mật: hàm read_upload path traversal", "tools");
        assert_eq!(c.level, "specialized");
        let tasks = decompose(&c, &tmp_empty());
        let t = tasks
            .iter()
            .find(|t| t.id.ends_with("-independent-review"))
            .expect("id giữ nguyên để tương thích run cũ");
        assert_eq!(t.title, REVIEW_SELF_LABEL);
        assert!(!t.title.to_lowercase().starts_with("independent"));
        assert!(is_review_title(&t.title));
        assert!(t.depends_on.len() >= 2, "vẫn phụ thuộc Verify và Doc Sync");
        assert!(t
            .acceptance
            .iter()
            .any(|a| a.contains("Không tuyên bố 'independent'")));
        // Workflow Standard giữ nguyên nhãn "Review".
        let std = decompose(&classify("refactor the parser", "tools"), &tmp_empty());
        assert!(std.iter().any(|t| t.title == "Review"));
    }

    #[test]
    fn build_plan_has_doc_sync_and_valid_dag() {
        let c = classify(
            "implement a cache layer for the parser module with tests",
            "tools",
        );
        let tasks = decompose(&c, &tmp_empty());
        assert!(tasks.iter().any(|t| t.title == "Implement"));
        assert!(tasks
            .iter()
            .any(|t| t.title == "Doc Sync" && t.checks == vec![Check::DocSync]));
        assert!(validate_dag(&tasks).is_ok());
        let review = tasks.iter().find(|t| t.title == "Review").unwrap();
        assert!(review.depends_on.len() >= 2);
    }

    #[test]
    fn cycle_and_missing_dep_detected() {
        let c = classify("implement feature", "tools");
        let mut tasks = decompose(&c, &tmp_empty());
        let last = tasks.last().unwrap().id.clone();
        tasks[0].depends_on.push(last);
        assert!(validate_dag(&tasks).is_err());
        let mut tasks = decompose(&c, &tmp_empty());
        tasks[1].depends_on.push("nope".into());
        assert!(validate_dag(&tasks).unwrap_err().contains("không tồn tại"));
    }

    #[test]
    fn runnable_respects_dependencies() {
        let c = classify("implement feature", "tools");
        let mut tasks = decompose(&c, &tmp_empty());
        assert_eq!(runnable(&tasks).len(), 1);
        tasks[0].status = Status::Done;
        assert_eq!(runnable(&tasks)[0].id, tasks[1].id);
    }

    #[test]
    fn small_fix_starts_at_the_cheapest_tier() {
        let c = classify("sửa lỗi hàm split trả về sai", "tools");
        let tasks = decompose(&c, &tmp_empty());
        let titles: Vec<_> = tasks.iter().map(|t| t.title.as_str()).collect();
        assert_eq!(titles, ["Minimal Patch"]);
        assert!(tasks.iter().all(|t| t.tier == "economy"));
        assert!(validate_dag(&tasks).is_ok());
    }
}
