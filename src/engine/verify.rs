//! Verification Engine: chạy check deterministic và ghi evidence thực thi.
//! Không có evidence thì không có "Verified".

use std::collections::BTreeSet;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::engine::baseline::{failing_names, line_hashes};
use crate::engine::brief;
use crate::engine::exec::{focus_lines, launch_failure, pass_excerpt, run_with_timeout};
use crate::engine::game;
use crate::engine::house;
use crate::engine::jvm;
use crate::engine::listen;
use crate::engine::page;
use crate::engine::plan_doc;
use crate::engine::repo::Stamps;
use crate::engine::shot;
use crate::engine::state::skills_opened;
use crate::engine::testcount::{ran_no_tests, NO_TESTS_HINT};
use crate::services::engineering::{audit_project_docs, detect_test_runners, TestRunnerInfo};
use crate::services::npm_scripts;
use crate::services::runner_select;

const COMMAND_TIMEOUT: Duration = Duration::from_secs(300);
const EXCERPT_CHARS: usize = 1500;
/// Mở đầu evidence khi lệnh chạy nhưng công cụ bên trong không khởi chạy được.
pub const LAUNCH_FAILED: &str = "lệnh test không khởi chạy được";
/// Doc Sync không có gì để đối chiếu: pass nhưng không phải bằng chứng.
pub const NO_DOCS: &str = "không có file markdown nào ở gốc project hoặc `docs/` để đối chiếu, nên bước này KHÔNG được tính là verified; nếu tài liệu ở định dạng khác (.rst, .adoc...) thì tự đối chiếu với thay đổi";
pub const NEEDS_CONSENT: &str = "chưa chạy lệnh test vì cần người dùng cho phép";

/// Chỉ cho phép các chương trình này (không qua shell) để state file bị sửa tay
/// cũng không biến thành đường thực thi tùy ý.
const PROGRAM_ALLOWLIST: &[&str] = &[
    "cargo", "npm", "pytest", "node", "python", "python3", "go", "git", "mvn", "mvnw", "gradle",
    "gradlew", "php",
];
const JVM_PROGRAMS: &[&str] = &["mvn", "mvnw", "gradle", "gradlew"];
const GIT_READONLY: &[&str] = &["status", "diff", "log", "show", "rev-parse"];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Check {
    TestRunner,
    DocSync,
    FileExists {
        path: String,
    },
    FileContains {
        path: String,
        needle: String,
    },
    /// File kế hoạch đủ mục, đã điền và nêu đúng file có thật.
    PlanFile {
        path: String,
    },
    /// Game có đủ file mp3 thật và có mã phát chúng.
    GameAudio,
    /// Có file liệt kê link model bảo tàng cho người dùng tự tải.
    MuseumLinks,
    /// Hai ảnh chụp và kết luận so bản hiện tại với bản qua Blender.
    BlenderCompare {
        dir: String,
        /// Engine mở được game trên máy này: chỉ nhận ảnh do engine chụp.
        #[serde(default)]
        measured: bool,
    },
    /// Engine tự mở game và đếm tam giác ở khung nặng nhất, tính cả bóng đổ.
    GameTriangles {
        dir: String,
        max: u64,
    },
    /// Engine tự chạy Blender để xem nhà trong game có kín mái không.
    HouseClosed {
        dir: String,
    },
    /// Bản tóm tắt game đủ mục; `stage` là chặng mà dòng `Chặng` phải ghi, rỗng thì không xét.
    GameBrief {
        stage: String,
    },
    /// Mỗi điều kiện thắng, thua trong bản tóm tắt có một test mang đúng câu đó.
    GameRules,
    /// Engine tự chơi một vòng: màn hình mở đầu, vào chơi, thắng, thua, chơi lại.
    GameLoop {
        dir: String,
    },
    /// Engine tự mở trang ở ba cỡ màn hình để tìm chữ vỡ dấu, tràn ngang, hình bị cắt, chữ khó đọc.
    WebPage {
        dir: String,
    },
    /// Skill phải được mở bằng `pxh skills show` trước khi viết code.
    SkillsRead {
        run: String,
        ids: Vec<String>,
    },
    Command {
        program: String,
        args: Vec<String>,
    },
}

impl Check {
    /// Lệnh của một test runner quen thuộc.
    fn runs_tests(&self) -> bool {
        const TOOLS: &[&str] = &["phpunit", "pest", "pytest", "vitest", "jest", "unittest"];
        match self {
            Check::TestRunner => true,
            Check::Command { program, args } => {
                program == "pytest"
                    || args.iter().any(|a| {
                        a == "test" || a == "--test" || TOOLS.iter().any(|t| a.contains(t))
                    })
            }
            _ => false,
        }
    }

    /// Kết quả của check nói lên điều gì đó về việc code chạy được, thay vì chỉ về tài liệu, về việc
    /// file có mặt hay lịch sử Git.
    pub fn runs_code(&self) -> bool {
        match self {
            Check::TestRunner => true,
            Check::Command { program, .. } => program != "git",
            Check::DocSync
            | Check::FileExists { .. }
            | Check::FileContains { .. }
            | Check::PlanFile { .. }
            | Check::MuseumLinks
            | Check::GameAudio
            | Check::BlenderCompare { .. }
            | Check::GameTriangles { .. }
            | Check::HouseClosed { .. }
            | Check::WebPage { .. }
            | Check::GameBrief { .. }
            | Check::GameRules
            | Check::GameLoop { .. }
            | Check::SkillsRead { .. } => false,
        }
    }

    /// Check mở sản phẩm ra soi: lời báo lỗi là danh sách việc còn thiếu.
    pub fn lists_all_problems(&self) -> bool {
        matches!(
            self,
            Check::GameAudio
                | Check::MuseumLinks
                | Check::BlenderCompare { .. }
                | Check::GameTriangles { .. }
                | Check::HouseClosed { .. }
                | Check::WebPage { .. }
                | Check::GameBrief { .. }
                | Check::GameRules
                | Check::GameLoop { .. }
        )
    }

    pub fn label(&self) -> String {
        match self {
            Check::TestRunner => "test_runner".into(),
            Check::DocSync => "doc_sync".into(),
            Check::FileExists { path } => format!("file_exists:{path}"),
            Check::FileContains { path, needle } => format!("file_contains:{path}:{needle}"),
            Check::PlanFile { path } => format!("plan_file:{path}"),
            Check::GameAudio => "game_audio".into(),
            Check::MuseumLinks => "museum_links".into(),
            Check::BlenderCompare { .. } => "blender_compare".into(),
            Check::GameTriangles { max, .. } => format!("game_triangles:{max}"),
            Check::HouseClosed { .. } => "house_closed".into(),
            Check::WebPage { .. } => "web_page".into(),
            Check::GameBrief { .. } => "game_brief".into(),
            Check::GameRules => "game_rules".into(),
            Check::GameLoop { .. } => "game_loop".into(),
            Check::SkillsRead { ids, .. } => format!("skills_read:{}", ids.join(",")),
            Check::Command { program, args } => format!("command:{program} {}", args.join(" ")),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Evidence {
    pub check: String,
    pub passed: bool,
    pub exit_code: Option<i32>,
    pub duration_ms: u128,
    pub excerpt: String,
    pub at: u64,
    /// Tên các test fail, để so với lần chạy trước khi sửa.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub failures: Vec<String>,
    /// Dấu vân tay từng dòng output của `test_runner` khi fail mà không nêu tên test.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<u64>,
    /// Điều cần cho người dùng biết dù pass hay fail: bước bị bỏ qua, file nguồn bị lệnh ghi lại.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Chỉ nhận đường dẫn tương đối nằm trong project.
pub fn safe_join(root: &Path, rel: &str) -> Option<PathBuf> {
    let p = Path::new(rel);
    if rel.is_empty()
        || p.is_absolute()
        || p.components()
            .any(|c| !matches!(c, Component::Normal(_) | Component::CurDir))
    {
        return None;
    }
    Some(root.join(p))
}

pub fn validate_check(check: &Check) -> Result<(), String> {
    match check {
        Check::Command { program, args } => {
            if !PROGRAM_ALLOWLIST.contains(&program.as_str()) {
                return Err(format!(
                    "chương trình '{program}' không nằm trong allowlist ({})",
                    PROGRAM_ALLOWLIST.join(", ")
                ));
            }
            if program == "git"
                && !args
                    .first()
                    .is_some_and(|a| GIT_READONLY.contains(&a.as_str()))
            {
                return Err(format!("git chỉ cho phép: {}", GIT_READONLY.join(", ")));
            }
            if JVM_PROGRAMS.contains(&program.as_str()) {
                return jvm::validate(program, args);
            }
            Ok(())
        }
        Check::FileExists { path }
        | Check::FileContains { path, .. }
        | Check::PlanFile { path } => {
            if safe_join(Path::new("."), path).is_none() {
                Err(format!(
                    "đường dẫn không hợp lệ (phải tương đối, không chứa '..'): {path}"
                ))
            } else {
                Ok(())
            }
        }
        _ => Ok(()),
    }
}

/// Lệnh của test runner nhưng chỉ liệt kê hoặc biên dịch test, không chạy test nào. Trả về đối số gây
/// ra điều đó.
pub fn runs_no_test(check: &Check) -> Option<&str> {
    let Check::Command { program, args } = check else {
        return None;
    };
    let has = |names: &[&str]| {
        args.iter()
            .map(String::as_str)
            .find(|a| names.contains(&a.split('=').next().unwrap_or(a)))
    };
    match program.as_str() {
        "cargo" if args.iter().any(|a| a == "test" || a == "nextest") => {
            has(&["--no-run", "--list"])
        }
        "pytest" | "python" | "python3" => has(&["--collect-only", "--collectonly", "--co"]),
        "go" if args.first().is_some_and(|a| a == "test") => has(&["-list", "--list", "-c"]),
        p if JVM_PROGRAMS.contains(&p) => jvm::compiles_only(args),
        "php"
            if args
                .iter()
                .any(|a| a.contains("phpunit") || a.contains("pest")) =>
        {
            has(&[
                "--list-tests",
                "--list-tests-xml",
                "--list-suites",
                "--list-groups",
                "--list-test-files",
            ])
        }
        "npm" | "node" => has(&["--listTests", "--dry-run"]),
        _ => None,
    }
}

fn fail(check: &Check, msg: String) -> Evidence {
    Evidence {
        check: check.label(),
        passed: false,
        exit_code: None,
        duration_ms: 0,
        excerpt: msg,
        at: now_secs(),
        failures: vec![],
        lines: vec![],
        note: None,
    }
}

/// Kết quả của check file kế hoạch từ danh sách điều còn thiếu.
pub fn plan_evidence(check: &Check, problems: Vec<String>) -> Evidence {
    listed_evidence(
        check,
        problems,
        "đủ mục, đã điền, đường dẫn nêu ra đều có thật",
    )
}

fn listed_evidence(check: &Check, problems: Vec<String>, good: &str) -> Evidence {
    let mut e = fail(check, problems.join("\n"));
    // Có mã thoát: lời mô tả ở trên không bị nhận nhầm thành lỗi môi trường.
    e.exit_code = Some(i32::from(!problems.is_empty()));
    if problems.is_empty() {
        e.passed = true;
        e.excerpt = good.into();
    }
    e
}

pub fn run_check(project_root: &Path, check: &Check) -> Evidence {
    run_check_since(project_root, check, &[])
}

/// Như `run_check`, nhưng Doc Sync chỉ fail vì lỗi mới so với `doc_baseline` (các lỗi đã có sẵn lúc tạo
/// plan). Lỗi có sẵn vẫn được liệt kê trong evidence.
pub fn run_check_since(project_root: &Path, check: &Check, doc_baseline: &[String]) -> Evidence {
    if let Err(e) = validate_check(check) {
        return fail(check, format!("bị từ chối: {e}"));
    }
    match check {
        Check::TestRunner => run_tests(project_root, COMMAND_TIMEOUT, false),
        Check::DocSync => {
            let audit = audit_project_docs(project_root);
            let note = audit.scanned_files.is_empty().then(|| NO_DOCS.to_string());
            let (old, new): (Vec<String>, Vec<String>) = audit
                .issues
                .into_iter()
                .partition(|i| doc_baseline.contains(i));
            Evidence {
                check: check.label(),
                passed: new.is_empty(),
                exit_code: None,
                duration_ms: 0,
                excerpt: if !new.is_empty() {
                    new.join("; ")
                } else if old.is_empty() {
                    format!("{} markdown file(s) khớp", audit.scanned_files.len())
                } else {
                    let shown: Vec<&str> = old.iter().take(5).map(String::as_str).collect();
                    format!(
                        "không có lỗi tài liệu mới; {} lỗi có sẵn từ trước, không chặn: {}{}",
                        old.len(),
                        shown.join("; "),
                        if old.len() > 5 { "; ..." } else { "" }
                    )
                },
                at: now_secs(),
                failures: vec![],
                lines: vec![],
                note,
            }
        }
        Check::FileExists { path } => {
            let ok = safe_join(project_root, path).is_some_and(|p| p.exists());
            Evidence {
                check: check.label(),
                passed: ok,
                exit_code: None,
                duration_ms: 0,
                excerpt: if ok {
                    "tồn tại".into()
                } else {
                    "không tồn tại".into()
                },
                at: now_secs(),
                failures: vec![],
                lines: vec![],
                note: None,
            }
        }
        Check::FileContains { path, needle } => {
            let found = safe_join(project_root, path)
                .and_then(|p| fs::read_to_string(p).ok())
                .map(|c| c.contains(needle.as_str()));
            let (passed, msg) = match found {
                Some(true) => (true, "tìm thấy".to_string()),
                Some(false) => (false, "không tìm thấy nội dung".to_string()),
                None => (false, "không đọc được file".to_string()),
            };
            Evidence {
                check: check.label(),
                passed,
                exit_code: None,
                duration_ms: 0,
                excerpt: msg,
                at: now_secs(),
                failures: vec![],
                lines: vec![],
                note: None,
            }
        }
        Check::PlanFile { path } => plan_evidence(check, plan_doc::problems(project_root, path)),
        Check::GameAudio => listed_evidence(
            check,
            game::audio_problems(project_root),
            &match listen::write(project_root) {
                Ok(n) => format!("đủ file mp3 thật và mã có nạp. Engine không nghe được: nhờ người dùng mở {} nghe duyệt {n} tiếng", listen::FILE),
                Err(e) => format!("đủ file mp3 thật và mã có nạp; tiếng hay hay dở thì người dùng phải nghe ({e})"),
            },
        ),
        Check::MuseumLinks => listed_evidence(
            check,
            game::museum_problems(project_root),
            "có danh sách model bảo tàng; engine không mở link nên không biết món đó có hợp game hay không",
        ),
        Check::BlenderCompare { dir, measured } => {
            let mut l = game::compare_problems(project_root, dir);
            if *measured {
                l.extend(shot::pair_problems(project_root, dir));
            }
            listed_evidence(
                check,
                l,
                if *measured && shot::no_visible_change(project_root, dir) {
                    "đã thử bản Blender nhưng không nhìn ra khác biệt nên giữ bản cũ; báo người dùng đúng như vậy, không nói hình đã đẹp hơn"
                } else if *measured {
                    "hai ảnh do engine chụp trong game, khác nhau nhìn thấy được, có kết luận; engine không tự đánh giá được ảnh nào đẹp hơn"
                } else {
                    "có hai ảnh cùng cỡ và kết luận; engine không tự chụp nên không biết ảnh có phải từ trong game, cũng không đánh giá được ảnh nào đẹp hơn"
                },
            )
        }
        Check::GameTriangles { dir, max } => match shot::triangles(project_root, dir, *max) {
            Ok(good) => listed_evidence(check, vec![], &good),
            Err(problems) => listed_evidence(check, problems, ""),
        },
        Check::HouseClosed { dir } => match house::check(project_root, dir) {
            Ok(good) => listed_evidence(check, vec![], &good),
            Err(problems) => listed_evidence(check, problems, ""),
        },
        Check::GameBrief { stage } => listed_evidence(
            check,
            brief::problems(project_root, stage),
            "bản tóm tắt game đủ mục; engine không biết ý tưởng có hay không",
        ),
        Check::GameRules => listed_evidence(
            check,
            brief::rule_problems(project_root),
            "điều kiện thắng, thua trong bản tóm tắt đều có test mang đúng câu đó; engine không biết test có thử đúng luật hay không",
        ),
        Check::GameLoop { dir } => match brief::check_loop(project_root, dir) {
            Ok(good) => listed_evidence(check, vec![], &good),
            Err(problems) => listed_evidence(check, problems, ""),
        },
        Check::WebPage { dir } => match page::check(project_root, dir) {
            Ok(good) => listed_evidence(check, vec![], &good),
            Err(problems) => listed_evidence(check, problems, ""),
        },
        Check::SkillsRead { run, ids } => {
            let opened = skills_opened(project_root, run);
            let missing = ids.iter().filter(|id| !opened.contains(id));
            listed_evidence(
                check,
                missing
                    .map(|id| format!("chưa mở skill `{id}`: chạy `pxh skills show {id}` và đọc trước khi thiết kế (bỏ nội dung đi bằng `> /dev/null` thì không tính)"))
                    .collect(),
                "đã mở đủ skill; engine không biết nội dung có được làm theo hay không",
            )
        }
        Check::Command { program, args } => {
            exec_evidence(check, project_root, program, args, COMMAND_TIMEOUT)
        }
    }
}

/// Chạy bộ test ứng với các file đang sửa; `timeout` áp cho từng lần chạy, hoặc chia sẻ cho mọi bộ test
/// khi `shared` (lần chạy trước khi sửa phải kết thúc trong giới hạn đó).
pub fn run_tests(project_root: &Path, timeout: Duration, shared: bool) -> Evidence {
    let selection = runner_select::select(project_root, detect_test_runners(project_root));
    if selection.runners.is_empty() {
        return fail(&Check::TestRunner, "không phát hiện test runner".into());
    }
    let start = Instant::now();
    let mut runs: Vec<Evidence> = Vec::new();
    for r in selection.runners {
        let left = if shared {
            timeout
                .saturating_sub(start.elapsed())
                .max(Duration::from_secs(5))
        } else {
            timeout
        };
        runs.push(run_runner(project_root, r, left));
    }
    // Không rõ thay đổi thuộc bộ nào: bộ thiếu công cụ không được che kết quả của bộ chạy được.
    let mut skipped = None;
    let launched = |e: &Evidence| !e.excerpt.starts_with(LAUNCH_FAILED);
    if !selection.certain && runs.iter().any(launched) {
        skipped = runs
            .iter()
            .find(|e| !launched(e))
            .and_then(|e| e.excerpt.lines().next())
            .map(|l| format!("có bộ test chưa chạy được: {l}"));
        runs.retain(launched);
    }
    // Bộ hết giờ thì không biết lỗi nào có sẵn, nên không được coi là đã biết hết.
    let timed_out = |e: &Evidence| !e.passed && e.excerpt.starts_with("timeout sau");
    runs.sort_by_key(|e| (timed_out(e) != shared, !launched(e)));
    let mut e = merge_runs(runs);
    for n in [skipped, selection.note].into_iter().flatten() {
        e.note = Some(e.note.map_or(n.clone(), |w| format!("{n}. {w}")));
    }
    e
}

fn run_runner(project_root: &Path, runner: TestRunnerInfo, timeout: Duration) -> Evidence {
    let check = &Check::TestRunner;
    match runner {
        r if !r.available => fail(check, r.missing_reason()),
        TestRunnerInfo { ask: Some(why), .. } => fail(check, format!("{NEEDS_CONSENT}: {why}")),
        r => {
            let mut e = merge_runs(
                r.runs()
                    .map(|args| exec_evidence(check, project_root, &r.command, args, timeout))
                    .collect(),
            );
            if let Some(n) = r.note {
                e.note = Some(e.note.map_or(n.clone(), |w| format!("{n}. {w}")));
            }
            if let (true, Some(cmd)) = (
                r.command == "npm" && e.excerpt.starts_with(LAUNCH_FAILED),
                runner_select::js_install_hint(project_root),
            ) {
                let (first, rest) = e.excerpt.split_once('\n').unwrap_or((&e.excerpt, ""));
                e.excerpt = format!(
                    "{} (chưa có node_modules, cần `{cmd}`)\n{rest}",
                    first.trim_end_matches([',', '.'])
                );
            }
            let other = npm_scripts::alternatives(project_root);
            if r.command == "npm" && e.excerpt.starts_with(LAUNCH_FAILED) && !other.is_empty() {
                let (first, rest) = e.excerpt.split_once('\n').unwrap_or((&e.excerpt, ""));
                e.excerpt = format!(
                    "{} (package.json còn script test khác: `npm run {}`)\n{rest}",
                    first.trim_end_matches([',', '.']),
                    other.join("`, `npm run ")
                );
            }
            e
        }
    }
}

/// Gộp nhiều lần chạy của một check: pass khi tất cả pass; nếu có lần fail thì giữ evidence của
/// lần fail đầu tiên để phần trích chỉ đúng chỗ lỗi.
fn merge_runs(runs: Vec<Evidence>) -> Evidence {
    let duration_ms = runs.iter().map(|e| e.duration_ms).sum();
    let mut e = match runs.iter().find(|e| !e.passed) {
        Some(f) => f.clone(),
        None => {
            let mut e = runs[0].clone();
            e.excerpt = runs
                .iter()
                .map(|r| r.excerpt.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            e
        }
    };
    e.duration_ms = duration_ms;
    e.note = runs.iter().find_map(|r| r.note.clone());
    let names: BTreeSet<String> = runs.iter().flat_map(|r| r.failures.clone()).collect();
    e.failures = names.into_iter().collect();
    let lines: BTreeSet<u64> = runs.iter().flat_map(|r| r.lines.clone()).collect();
    e.lines = lines.into_iter().collect();
    e
}

fn exec_evidence(
    check: &Check,
    root: &Path,
    program: &str,
    args: &[String],
    timeout: Duration,
) -> Evidence {
    let since = SystemTime::now();
    let stamps = (program != "git").then(|| Stamps::take(root));
    let mut r = run_with_timeout(program, args, root, timeout);
    if JVM_PROGRAMS.contains(&program) || program == "php" {
        r.output = jvm::relative_paths(root, &r.output);
    }
    if !r.success && program.starts_with("gradle") {
        let reported = jvm::gradle_failures(root, since, &r.output);
        if !reported.is_empty() {
            r.output = format!("{reported}\n\n{}", r.output);
        }
    }
    let excerpt = if let Some(e) = &r.spawn_error {
        format!("không chạy được: {e}")
    } else if !r.success && !r.timed_out && r.output.trim().is_empty() {
        let code = r
            .exit_code
            .map_or("không rõ".to_string(), |c| c.to_string());
        let what = format!("lệnh thoát với mã {code} mà không in gì ra");
        if check.runs_tests() {
            // Bộ test chạy được thì luôn in kết quả.
            let hint = if program == "php" {
                "; thường do PHP thiếu extension (vd. mbstring), xem `php -m`"
            } else {
                ""
            };
            format!("{LAUNCH_FAILED}: {what}{hint}")
        } else {
            format!("error: {what}")
        }
    } else if r.timed_out {
        format!(
            "timeout sau {}s\n{}",
            timeout.as_secs(),
            focus_lines(&r.output, EXCERPT_CHARS)
        )
    } else if r.success {
        pass_excerpt(&r.output, EXCERPT_CHARS)
    } else if let Some(l) = launch_failure(&r.output) {
        format!(
            "{LAUNCH_FAILED}: {l}\n{}",
            focus_lines(&r.output, EXCERPT_CHARS)
        )
    } else {
        focus_lines(&r.output, EXCERPT_CHARS)
    };
    let no_tests = r.success && program != "git" && ran_no_tests(&r.output, args);
    let excerpt = if no_tests {
        format!(
            "error: {NO_TESTS_HINT}. Check ghi sai tên test thì `pxh engine rm-check` rồi `add-check` lại\n{excerpt}"
        )
    } else {
        excerpt
    };
    let failures = if r.success {
        vec![]
    } else {
        failing_names(&r.output)
    };
    let lines = if r.success || !failures.is_empty() || *check != Check::TestRunner {
        vec![]
    } else {
        line_hashes(&r.output)
    };
    let symlink = (!r.success && symlink_denied(&r.output)).then(|| SYMLINK_DENIED.to_string());
    let notes: Vec<String> = [symlink, stamps.and_then(|s| s.warning(root))]
        .into_iter()
        .flatten()
        .collect();
    Evidence {
        check: check.label(),
        passed: r.success && !no_tests,
        exit_code: r.exit_code,
        duration_ms: r.duration_ms,
        excerpt,
        at: now_secs(),
        failures,
        lines,
        note: (!notes.is_empty()).then(|| notes.join(". ")),
    }
}

const SYMLINK_DENIED: &str = "có test hỏng vì Windows không cho tạo symlink, không phải do code: bật Developer Mode trong Settings hoặc chạy terminal bằng quyền Administrator rồi chạy lại";

/// Windows từ chối tạo symlink khi không có quyền: Node báo `EPERM ... symlink`, công cụ khác báo mã 1314.
fn symlink_denied(output: &str) -> bool {
    output.lines().any(|l| {
        l.contains("EPERM") && l.contains("symlink")
            || l.contains("WinError 1314")
            || l.contains("os error 1314")
            || l.contains("A required privilege is not held by the client")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::testdir::TempDir;

    #[test]
    fn denied_symlinks_are_recognized() {
        for l in [
            "Error: EPERM: operation not permitted, symlink 'C:\\a' -> 'C:\\b'",
            "OSError: [WinError 1314] A required privilege is not held by the client: 'a' -> 'b'",
            "Os { code: 1314, message: \"A required privilege is not held by the client.\" }",
        ] {
            assert!(symlink_denied(&format!("FAIL x\n{l}\n")), "{l}");
        }
        for l in [
            "Error: EPERM: operation not permitted, unlink 'C:\\a'",
            "expected symlink to exist",
        ] {
            assert!(!symlink_denied(l), "{l}");
        }
    }

    #[test]
    fn rejects_path_traversal_and_absolute() {
        assert!(safe_join(Path::new("."), "../x").is_none());
        assert!(safe_join(Path::new("."), "a/../../x").is_none());
        assert!(safe_join(Path::new("."), "src/lib.rs").is_some());
        #[cfg(windows)]
        assert!(safe_join(Path::new("."), "C:\\x").is_none());
        #[cfg(not(windows))]
        assert!(safe_join(Path::new("."), "/etc/passwd").is_none());
    }

    #[test]
    fn allowlist_blocks_shell_and_mutating_git() {
        let c = |p: &str, a: &[&str]| Check::Command {
            program: p.into(),
            args: a.iter().map(|s| s.to_string()).collect(),
        };
        assert!(validate_check(&c("rm", &["-rf", "."])).is_err());
        assert!(validate_check(&c("powershell", &[])).is_err());
        assert!(validate_check(&c("git", &["push"])).is_err());
        assert!(validate_check(&c("git", &["status"])).is_ok());
        assert!(validate_check(&c("cargo", &["test"])).is_ok());
    }

    #[test]
    fn listing_or_compiling_tests_is_not_running_them() {
        let c = |p: &str, a: &str| Check::Command {
            program: p.into(),
            args: a.split(' ').map(String::from).collect(),
        };
        for (p, a) in [
            ("cargo", "test --no-run"),
            ("php", "vendor/bin/phpunit --list-tests"),
            ("cargo", "test -- --list"),
            ("pytest", "--collect-only -q"),
            ("python", "-m pytest --co"),
            ("go", "test -list=. ./..."),
            ("npm", "exec -- jest --listTests"),
        ] {
            assert!(runs_no_test(&c(p, a)).is_some(), "{p} {a}");
        }
        for (p, a) in [
            ("cargo", "test --lib"),
            ("cargo", "build"),
            ("pytest", "-q -k collect"),
            ("go", "test ./..."),
            ("npm", "test"),
            ("git", "log -c"),
        ] {
            assert!(runs_no_test(&c(p, a)).is_none(), "{p} {a}");
        }
    }

    #[test]
    fn rejected_check_yields_failed_evidence() {
        let e = run_check(
            Path::new("."),
            &Check::Command {
                program: "rm".into(),
                args: vec![],
            },
        );
        assert!(!e.passed);
        assert!(e.excerpt.contains("bị từ chối"));
    }

    #[test]
    fn file_checks_use_real_filesystem() {
        let root = TempDir::new("verify");
        fs::write(root.join("a.txt"), "hello world").unwrap();
        assert!(
            run_check(
                &root,
                &Check::FileExists {
                    path: "a.txt".into()
                }
            )
            .passed
        );
        assert!(
            !run_check(
                &root,
                &Check::FileExists {
                    path: "b.txt".into()
                }
            )
            .passed
        );
        assert!(
            run_check(
                &root,
                &Check::FileContains {
                    path: "a.txt".into(),
                    needle: "world".into()
                }
            )
            .passed
        );
        assert!(
            !run_check(
                &root,
                &Check::FileContains {
                    path: "a.txt".into(),
                    needle: "nope".into()
                }
            )
            .passed
        );
    }
}
