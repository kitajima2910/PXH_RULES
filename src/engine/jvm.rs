//! Maven và Gradle: rút gọn output fail thành từng test hoặc lỗi biên dịch, và đọc báo cáo XML của
//! Gradle (output của nó không in giá trị mong đợi/nhận được).
//! Dạng rút gọn (`✗ JUnit: tên`, `✗ Compile: file:dòng ...`) đọc lại được nên rút gọn lần hai vẫn đúng.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::time::SystemTime;

use crate::engine::js_focus::{render, start, Block, MAX_BLOCK_LINES};

const TEST: &str = "✗ JUnit: ";
const COMPILE: &str = "✗ Compile: ";
/// Từ lỗi thứ mấy trở đi chỉ giữ tên test, bỏ nội dung.
const MAX_DETAILED: usize = 50;

pub fn is_wrapper(program: &str) -> bool {
    matches!(program, "mvnw" | "gradlew")
}

/// Đối số thêm để Gradle không để lại tiến trình nền (daemon của Gradle và của Kotlin): trên Windows
/// chúng giữ luôn stdout của pxh, khiến agent gọi pxh bị treo tới khi daemon tự tắt sau vài giờ.
pub fn no_background(program: &str) -> &'static [&'static str] {
    if program.starts_with("gradle") {
        &[
            "--no-daemon",
            "-Pkotlin.compiler.execution.strategy=in-process",
        ]
    } else {
        &[]
    }
}

/// Tên file của wrapper trên hệ điều hành đang chạy.
pub fn wrapper_file(program: &str) -> String {
    match (cfg!(windows), program) {
        (true, "mvnw") => "mvnw.cmd".into(),
        (true, _) => format!("{program}.bat"),
        _ => program.into(),
    }
}

/// Maven, Gradle in đường dẫn tuyệt đối; đưa về tương đối so với project để tên file không bị cắt mất.
pub fn relative_paths(root: &Path, output: &str) -> String {
    let Ok(root) = fs::canonicalize(root) else {
        return output.to_string();
    };
    let root = root.to_string_lossy();
    let native = root.strip_prefix(r"\\?\").unwrap_or(&root);
    let slashed = native.replace('\\', "/");
    if slashed.trim_matches('/').is_empty() {
        return output.to_string();
    }
    // `/C:/p/` (Maven) phải đứng trước `C:/p/`
    output
        .replace(&format!("/{}/", slashed.trim_start_matches('/')), "")
        .replace(&format!("{native}{}", std::path::MAIN_SEPARATOR), "")
        .replace(&format!("{slashed}/"), "")
}

/// None nếu không phải output của Maven/Gradle hoặc không nêu test hay lỗi biên dịch nào.
pub fn jvm_focus(clean: &str, max: usize) -> Option<String> {
    let blocks = blocks(clean);
    let summary = clean.lines().map(str::trim).rfind(|l| {
        l.contains("Tests run: ") && !l.contains("Time elapsed")
            || l.contains(" tests completed, ")
            || l.contains(" test completed, ")
    });
    (!blocks.is_empty()).then(|| render(summary, &blocks, max))
}

pub fn failing(clean: &str) -> Vec<String> {
    blocks(clean).into_iter().map(|b| b.head).collect()
}

/// `reported`: đã có báo cáo XML của Gradle, nên bỏ các dòng `X > y FAILED` cùng nội dung.
fn head(l: &str, reported: bool) -> Option<String> {
    let t = l.trim();
    if t.starts_with(TEST) || t.starts_with(COMPILE) {
        return Some(t.to_string());
    }
    // Surefire: `[ERROR] a.FooTest.bar -- Time elapsed: 0.1 s <<< FAILURE!`
    if let Some(r) = t
        .strip_suffix(" <<< FAILURE!")
        .or_else(|| t.strip_suffix(" <<< ERROR!"))
    {
        let name = r.strip_prefix("[ERROR] ").unwrap_or(r);
        let name = name.split("Time elapsed:").next()?.trim();
        let name = name.trim_end_matches("--").trim();
        return (!name.starts_with("Tests run:")).then(|| format!("{TEST}{}", short(name)));
    }
    // Gradle: `FooTest > bar() FAILED`
    if let Some(name) = t.strip_suffix(" FAILED") {
        return (!reported && name.contains(" > ") && !t.starts_with('>'))
            .then(|| format!("{TEST}{name}"));
    }
    compile_error(t).map(|e| format!("{COMPILE}{e}"))
}

/// Lỗi biên dịch của javac (qua Maven hoặc Gradle) và Kotlin, đưa về `<file>:<dòng> <thông báo>`.
fn compile_error(t: &str) -> Option<String> {
    let place = |at: &str, message: &str| {
        let line = at.split([',', ':']).next()?;
        let ok = !line.is_empty() && line.chars().all(|c| c.is_ascii_digit());
        ok.then(|| (line.to_string(), message.trim().to_string()))
    };
    let clean_path = |p: &str| {
        let p = p.strip_prefix("file://").unwrap_or(p);
        // `/C:/x` -> `C:/x`
        let b = p.as_bytes();
        let drive = b.len() > 2 && b[0] == b'/' && b[2] == b':';
        p[usize::from(drive)..].to_string()
    };
    let is_source = |p: &str| {
        [".java", ".kt", ".kts", ".scala"]
            .iter()
            .any(|e| p.ends_with(e))
    };
    if let Some((path, rest)) = t.strip_prefix("[ERROR] ").and_then(|r| r.split_once(":[")) {
        let (at, message) = rest.split_once(']')?;
        let (line, message) = place(at, message)?;
        return is_source(path).then(|| format!("{}:{line} {message}", clean_path(path)));
    }
    if let Some(r) = t.strip_prefix("e: ") {
        // `e: file:///x/A.kt:12:5 Unresolved reference`
        let (loc, message) = r.split_once(' ')?;
        let end = [".kt:", ".kts:", ".java:"]
            .iter()
            .find_map(|e| loc.find(e).map(|i| i + e.len()))?;
        let (line, message) = place(&loc[end..], message)?;
        return Some(format!("{}:{line} {message}", clean_path(&loc[..end - 1])));
    }
    let (at, message) = t.split_once(": error: ")?;
    let (path, line) = at.rsplit_once(':')?;
    let (line, message) = place(line, message)?;
    is_source(path).then(|| format!("{path}:{line} {message}"))
}

/// Bỏ tên package ở đầu (`org.x.FooTest.bar` -> `FooTest.bar`) để dành chỗ cho thông báo lỗi.
fn short(s: &str) -> &str {
    let mut rest = s;
    while let Some((head, tail)) = rest.split_once('.') {
        let package = head
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
        if head.is_empty() || !package || !tail.starts_with(|c: char| c.is_alphabetic()) {
            break;
        }
        rest = tail;
    }
    // Không có tên lớp nào phía sau thì đây không phải tên có package.
    if rest.starts_with(|c: char| c.is_ascii_uppercase()) {
        rest
    } else {
        s
    }
}

/// Khung stack của framework không giúp tìm lỗi.
fn is_framework(frame: &str) -> bool {
    // `at app//a.FooTest.bar(...)`, `at java.base/java.util...`
    let f = frame.trim_start_matches("at ");
    let f = f.rsplit_once("//").map_or(f, |(_, r)| r);
    [
        "org.junit.",
        "org.opentest4j.",
        "org.assertj.",
        "org.hamcrest.",
        "org.mockito.",
        "org.gradle.",
        "org.apache.maven.",
        "java.",
        "javax.",
        "jdk.",
        "sun.",
        "kotlin.",
        "junit.",
    ]
    .iter()
    .any(|p| f.starts_with(p))
}

fn blocks(clean: &str) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    let mut open = false;
    let mut framed = false;
    let reported = clean.lines().any(|l| l.trim().starts_with(TEST));
    for l in clean.lines() {
        let t = l.trim();
        if let Some(h) = head(l, reported) {
            open = start(&mut out, h);
            framed = false;
            continue;
        }
        // Dòng của công cụ build, không thuộc nội dung lỗi. Surefire có dòng trống giữa thông báo
        // nên dòng trống chỉ kết thúc khối khi đã qua stack trace.
        let other = [
            "[INFO]",
            "[ERROR]",
            "[WARNING]",
            "> Task ",
            "BUILD ",
            "FAILURE:",
            "* ",
        ]
        .iter()
        .any(|p| t.starts_with(p))
            || t.contains(" tests completed, ");
        if other || (t.is_empty() && framed) {
            open = false;
        }
        if !open || t.is_empty() || framed && t.starts_with("at ") {
            continue;
        }
        let Some(b) = out.last_mut() else { continue };
        if t.starts_with("at ") {
            if is_framework(t) {
                continue;
            }
            framed = true;
        } else if framed || b.body.len() >= MAX_BLOCK_LINES - 1 {
            continue;
        }
        let line = match t.strip_prefix("at ") {
            Some(f) => format!("at {}", short(f.rsplit_once("//").map_or(f, |(_, r)| r))),
            None if b.body.is_empty() => short(t).to_string(),
            None => l.trim_end().to_string(),
        };
        b.body.push(format!("  {}", line.trim_start_matches("  ")));
    }
    out
}

/// Các test fail trong báo cáo JUnit XML mà Gradle ghi từ lúc `since`, ở dạng rút gọn. XML không ghi
/// tên hàm của test có tham số, nên lấy từ dòng `Lớp > hàm(...) > [1] x FAILED` trong `output`. Các lỗi
/// vẫn trùng tên được đánh số: thiếu một lỗi thì lỗi mới sẽ bị coi là lỗi có sẵn.
pub fn gradle_failures(root: &Path, since: SystemTime, output: &str) -> String {
    let mut files = Vec::new();
    report_files(root, 0, false, since, &mut files);
    files.sort();
    let mut printed: Vec<&str> = output
        .lines()
        .filter_map(|l| l.trim().strip_suffix(" FAILED"))
        .filter(|l| l.contains(" > ") && !l.starts_with('>'))
        .collect();
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    let mut out = Vec::new();
    for f in files {
        let xml = fs::read_to_string(&f).unwrap_or_default();
        for (class, case, body) in xml_failures(&xml) {
            let name = full_name(&mut printed, &class, &case, &body)
                .unwrap_or_else(|| format!("{class} > {case}"));
            let n = seen.entry(name.clone()).or_default();
            *n += 1;
            let head = if *n > 1 {
                format!("{TEST}{name} #{n}")
            } else {
                format!("{TEST}{name}")
            };
            out.push(if out.len() < MAX_DETAILED {
                format!("{head}\n{body}")
            } else {
                head
            });
        }
    }
    out.join("\n")
}

/// Lấy ra khỏi `printed` dòng ứng với test này; nhiều dòng cùng khớp thì chọn hàm có trong stack trace.
fn full_name(printed: &mut Vec<&str>, class: &str, case: &str, body: &str) -> Option<String> {
    let class = class.split('$').next().unwrap_or(class);
    let suffix = format!(" > {case}");
    let fits = |l: &str| {
        l.strip_prefix(class).is_some_and(|r| r.starts_with(" > ")) && l.ends_with(&suffix)
    };
    let in_trace = |l: &str| {
        l.split(" > ").skip(1).any(|p| {
            p.split_once('(')
                .is_some_and(|(m, _)| !m.is_empty() && body.contains(&format!(".{m}(")))
        })
    };
    let i = printed
        .iter()
        .position(|l| fits(l) && in_trace(l))
        .or_else(|| printed.iter().position(|l| fits(l)))?;
    Some(printed.remove(i).to_string())
}

fn report_files(
    dir: &Path,
    depth: usize,
    in_results: bool,
    since: SystemTime,
    out: &mut Vec<std::path::PathBuf>,
) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_dir() {
            // Module nằm nông; trong `build` chỉ quan tâm `test-results`.
            let in_build = dir.file_name().is_some_and(|n| n == "build");
            let skip = name.starts_with('.') || matches!(name.as_str(), "node_modules" | "src");
            if depth < 7 && !skip && (!in_build || in_results || name == "test-results") {
                let inside = in_results || (in_build && name == "test-results");
                report_files(&e.path(), depth + 1, inside, since, out);
            }
        } else if in_results
            && name.starts_with("TEST-")
            && name.ends_with(".xml")
            && e.metadata()
                .and_then(|m| m.modified())
                .is_ok_and(|m| m >= since)
        {
            out.push(e.path());
        }
    }
}

fn attr(tag: &str, name: &str) -> String {
    tag.split_once(&format!(" {name}=\""))
        .and_then(|(_, r)| r.split_once('"'))
        .map(|(v, _)| unescape(v))
        .unwrap_or_default()
}

fn unescape(s: &str) -> String {
    // `&#10;`, `&#x10ffff;`
    let mut parts = s.split("&#");
    let mut text = parts.next().unwrap_or_default().to_string();
    for p in parts {
        let char = p.split_once(';').and_then(|(code, rest)| {
            let n = match code.strip_prefix('x') {
                Some(hex) => u32::from_str_radix(hex, 16),
                None => code.parse(),
            };
            Some((char::from_u32(n.ok()?)?, rest))
        });
        match char {
            Some((c, rest)) => {
                text.push(c);
                text.push_str(rest);
            }
            None => {
                text.push_str("&#");
                text.push_str(p);
            }
        }
    }
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// Tên lớp, tên test và nội dung lỗi của từng test fail.
fn xml_failures(xml: &str) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    for case in xml.split("<testcase").skip(1) {
        let case = case.split("</testcase>").next().unwrap_or(case);
        let Some((tag, rest)) = case.split_once('>') else {
            continue;
        };
        // `<testcase .../>` là test pass; phần sau thuộc thẻ khác.
        if tag.ends_with('/') {
            continue;
        }
        let Some(body) = ["<failure", "<error"]
            .iter()
            .find_map(|t| rest.split_once(t))
            .and_then(|(_, r)| r.split_once('>'))
            .map(|(_, r)| r.split("</").next().unwrap_or(r))
        else {
            continue;
        };
        out.push((
            short(&attr(tag, "classname")).to_string(),
            attr(tag, "name").replace(['\r', '\n'], " "),
            unescape(body).trim_end().to_string(),
        ));
    }
    out
}

/// Số test mà một dòng output cho biết đã chạy; `None` nếu dòng không nói gì về việc đó.
pub fn executed(l: &str) -> Option<i64> {
    let m = l
        .trim_start_matches("[INFO] ")
        .trim_start_matches("[WARNING] ")
        .trim_start_matches("[ERROR] ");
    // Dòng tổng của Surefire; dòng của từng class có `Time elapsed`.
    if let Some(r) = m
        .strip_prefix("Tests run: ")
        .filter(|r| !r.contains("Time elapsed"))
    {
        let n = r.split(',').next()?.trim().parse::<i64>().ok()?;
        let skipped = r
            .split_once("Skipped: ")
            .and_then(|(_, s)| s.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok())
            .unwrap_or(0);
        return Some(n - skipped);
    }
    if m == "No tests to run." || m == "Tests are skipped." {
        return Some(0);
    }
    // Gradle không in số test khi pass, chỉ cho biết task test có gì để chạy hay không.
    let task = l.strip_prefix("> Task ")?;
    let mut words = task.split_whitespace();
    let name = words.next()?.rsplit(':').next()?;
    if !is_gradle_test_task(name) {
        return None;
    }
    Some(!matches!(words.next(), Some("NO-SOURCE" | "SKIPPED")) as i64)
}

fn is_gradle_test_task(name: &str) -> bool {
    name == "test" || (name.starts_with("test") && name.ends_with("UnitTest")) || {
        // `integrationTest`; `connected...Test` cần thiết bị thật.
        name.ends_with("Test") && !name.starts_with("connected")
    }
}

/// Chỉ cho phép lệnh test/biên dịch, không cho `deploy`, `publish`, `exec:java`, script tự chọn...
pub fn validate(program: &str, args: &[String]) -> Result<(), String> {
    let maven = matches!(program, "mvn" | "mvnw");
    let mut goals = 0;
    let mut it = args.iter().map(String::as_str);
    while let Some(a) = it.next() {
        let ok = if maven {
            match a {
                "-pl" | "--projects" => it.next().is_some(),
                "test" | "verify" | "compile" | "test-compile" => {
                    goals += 1;
                    true
                }
                "-B" | "--batch-mode" | "-q" | "-o" | "--offline" | "-ntp" | "-am" | "-fae"
                | "--fail-at-end" | "-e" => true,
                _ => [
                    "-Dtest=",
                    "-Dit.test=",
                    "-Dgroups=",
                    "-Dsurefire.failIfNoSpecifiedTests=",
                ]
                .iter()
                .any(|p| a.starts_with(p)),
            }
        } else {
            match a {
                "--tests" => it.next().is_some(),
                "--continue" | "--console=plain" | "--offline" | "--rerun-tasks" | "--rerun"
                | "--no-daemon" | "--stacktrace" | "--info" | "-q" => true,
                _ if a.starts_with('-') => false,
                _ => {
                    goals += 1;
                    let name = a.rsplit(':').next().unwrap_or(a);
                    is_gradle_test_task(name)
                        || matches!(name, "check" | "testClasses")
                        || name.starts_with("compile")
                }
            }
        };
        if !ok {
            return Err(format!(
                "`{program}` chỉ được chạy test hoặc biên dịch; không cho phép `{a}`. Ví dụ: {}",
                if maven {
                    "`mvnw test -Dtest=TenTest`"
                } else {
                    "`gradlew test --tests TenTest`"
                }
            ));
        }
    }
    if goals == 0 {
        return Err(format!("`{program}` cần nêu lệnh, vd. `{program} test`"));
    }
    Ok(())
}

/// Lệnh chỉ biên dịch, không chạy test nào: trả về đối số đó.
pub fn compiles_only(args: &[String]) -> Option<&str> {
    let compile = |a: &&String| {
        let name = a.rsplit(':').next().unwrap_or(a);
        name == "testClasses" || name == "test-compile" || name.starts_with("compile")
    };
    let runs = args.iter().any(|a| {
        let name = a.rsplit(':').next().unwrap_or(a);
        matches!(name, "verify" | "check") || is_gradle_test_task(name)
    });
    (!runs)
        .then(|| args.iter().find(compile).map(String::as_str))
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::exec::{focus_lines, headline};
    use crate::engine::testcount::ran_no_tests;

    const MAVEN: &str = "[INFO] Running a.FooTest\n[ERROR] Tests run: 3, Failures: 2, Errors: 0, Skipped: 0, Time elapsed: 1.6 s <<< FAILURE! -- in a.FooTest\n[ERROR] a.FooTest.parses(String, boolean)[2] -- Time elapsed: 0.009 s <<< FAILURE!\norg.opentest4j.AssertionFailedError: \n\nexpected: true\n but was: false\n\tat org.junit.jupiter.api.Assertions.assertEquals(Assertions.java:1199)\n\tat a.FooTest.parses(FooTest.java:93)\n\tat a.Other.x(Other.java:1)\n\n[ERROR] a.FooTest.adds -- Time elapsed: 0.001 s <<< ERROR!\njava.lang.NullPointerException: x\n\tat a.Foo.add(Foo.java:7)\n\n[INFO] \n[ERROR] Failures: \n[ERROR]   FooTest.parses:93 \nexpected: true\n[INFO] \n[ERROR] Tests run: 1109, Failures: 2, Errors: 0, Skipped: 0\n[INFO] BUILD FAILURE\n[ERROR] Failed to execute goal org.apache.maven.plugins:maven-surefire-plugin\n";

    #[test]
    fn maven_failures_keep_values_and_place() {
        let noise = "[INFO] --- compiler:3.16.0:compile ---\n".repeat(60);
        let f = focus_lines(&format!("{noise}{MAVEN}"), 1500);
        let again = focus_lines(&f, 330);
        for f in [&f, &again] {
            assert_eq!(headline(f), "✗ JUnit: FooTest.parses(String, boolean)[2]");
            for want in [
                "Tests run: 1109, Failures: 2",
                "expected: true",
                "but was: false",
                "FooTest.java:93",
                "✗ JUnit: FooTest.adds",
                "Foo.java:7",
            ] {
                assert!(f.contains(want), "thiếu {want}:\n{f}");
            }
            for bad in ["Assertions.java", "Other.java", "surefire", "compiler"] {
                assert!(!f.contains(bad), "thừa {bad}:\n{f}");
            }
        }
        assert_eq!(failing(MAVEN).len(), 2);
    }

    #[test]
    fn compile_errors_name_file_and_line() {
        for (out, want) in [
            (
                "[ERROR] /C:/p/src/A.java:[24,52] cannot find symbol\n  symbol:   variable LT",
                "✗ Compile: C:/p/src/A.java:24 cannot find symbol",
            ),
            (
                "/p/src/A.java:24: error: cannot find symbol\n    LT.x();\n    ^",
                "✗ Compile: /p/src/A.java:24 cannot find symbol",
            ),
            (
                "e: file:///p/src/A.kt:12:5 Unresolved reference: foo",
                "✗ Compile: /p/src/A.kt:12 Unresolved reference: foo",
            ),
            (
                "e: file:///C:/p/A.kt:12:5 Unresolved reference: foo",
                "✗ Compile: C:/p/A.kt:12 Unresolved reference: foo",
            ),
        ] {
            assert_eq!(failing(out), [want], "{out}");
        }
        for other in [
            "[ERROR] BUILD FAILURE",
            "> Task :test FAILED",
            "test a::b ... FAILED",
            "main.c:3: error: x",
            "FAILED tests/t.py::test_x - a > b",
        ] {
            assert!(failing(other).is_empty(), "{other}");
        }
    }

    #[test]
    fn compile_errors_use_project_relative_paths() {
        let root = fs::canonicalize(std::env::temp_dir()).unwrap();
        let native = root.to_string_lossy().replace(r"\\?\", "");
        let slashed = native.replace('\\', "/");
        let sep = std::path::MAIN_SEPARATOR;
        for (out, want) in [
            (
                format!("{native}{sep}src{sep}A.java:2: error: bad"),
                format!("✗ Compile: src{sep}A.java:2 bad"),
            ),
            (
                format!(
                    "[ERROR] /{}/src/A.java:[2,1] bad",
                    slashed.trim_start_matches('/')
                ),
                "✗ Compile: src/A.java:2 bad".into(),
            ),
            (
                format!(
                    "e: file:///{}/src/A.kt:2:1 bad",
                    slashed.trim_start_matches('/')
                ),
                "✗ Compile: src/A.kt:2 bad".into(),
            ),
        ] {
            assert_eq!(failing(&relative_paths(&root, &out)), [want], "{out}");
        }
    }

    #[test]
    fn gradle_tests_with_the_same_name_stay_apart() {
        let case = |f: &str| {
            format!("<testcase name=\"[1] 1\" classname=\"a.T\"><failure>E: x\n\tat app//a.T.{f}(T.java:1)\n</failure></testcase>")
        };
        let root = std::env::temp_dir().join(format!("pxh-gradle-same-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let dir = root.join("build/test-results/test");
        fs::create_dir_all(&dir).unwrap();
        let xml = format!("<testsuite>{}{}</testsuite>", case("sub"), case("old"));
        fs::write(dir.join("TEST-a.T.xml"), xml).unwrap();
        let since = SystemTime::now() - std::time::Duration::from_secs(3600);
        let heads = |output: &str| failing(&gradle_failures(&root, since, output));
        let printed =
            "T > old(int) > [1] 1 FAILED\nT > sub(int) > [1] 1 FAILED\n> Task :test FAILED";
        assert_eq!(
            heads(printed),
            [
                "✗ JUnit: T > sub(int) > [1] 1",
                "✗ JUnit: T > old(int) > [1] 1"
            ]
        );
        assert_eq!(heads(""), ["✗ JUnit: T > [1] 1", "✗ JUnit: T > [1] 1 #2"]);

        let many =
            "<testcase name=\"n\" classname=\"a.T\"><failure>E</failure></testcase>".repeat(120);
        fs::write(dir.join("TEST-a.T.xml"), many).unwrap();
        assert_eq!(heads("").len(), 120);
        fs::remove_dir_all(&root).unwrap();
        assert_eq!(
            unescape("a&#10;b&#x10ffff;&#zz; &amp;#1;"),
            "a\nb\u{10ffff}&#zz; &#1;"
        );
    }

    #[test]
    fn gradle_reports_give_the_values() {
        let xml = "<testsuite><testcase name=\"zero()\" classname=\"a.T\" time=\"0\"/>\n<testcase name=\"adds()\" classname=\"a.T\" time=\"0.05\">\n<failure message=\"m\" type=\"E\">E: expected: &lt;5&gt; but was: &lt;-1&gt;\n\tat app//org.junit.jupiter.api.Assertions.assertEquals(Assertions.java:569)\n\tat app//a.T.adds(T.java:7)\n</failure>\n</testcase></testsuite>";
        let root = std::env::temp_dir().join(format!("pxh-gradle-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let dir = root.join("app/build/test-results/testDebugUnitTest");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("TEST-a.T.xml"), xml).unwrap();
        let hour = std::time::Duration::from_secs(3600);
        let text = gradle_failures(&root, SystemTime::now() - hour, "");
        let f = jvm_focus(&text, 500).unwrap();
        assert_eq!(headline(&f), "✗ JUnit: T > adds()");
        assert!(
            f.contains("expected: <5> but was: <-1>") && f.contains("T.java:7"),
            "{f}"
        );
        assert!(!f.contains("Assertions.java") && !f.contains("zero"), "{f}");
        // Báo cáo của lần chạy trước không phải lỗi của lần này.
        assert!(gradle_failures(&root, SystemTime::now() + hour, "").is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn builds_without_tests_are_recognised() {
        let none = |o: &str| ran_no_tests(o, &["test".into()]);
        assert!(none("[INFO] No tests to run.\n[INFO] BUILD SUCCESS"));
        assert!(none("[INFO] Tests are skipped."));
        assert!(none("[INFO] BUILD SUCCESS"));
        assert!(none(
            "[WARNING] Tests run: 2, Failures: 0, Errors: 0, Skipped: 2"
        ));
        assert!(!none(
            "[INFO] Tests run: 5, Failures: 0, Errors: 0, Skipped: 0\n[INFO] No tests to run."
        ));
        assert!(none(
            "> Task :compileTestJava NO-SOURCE\n> Task :test NO-SOURCE\nBUILD SUCCESSFUL in 1s"
        ));
        assert!(!none(
            "> Task :a:test NO-SOURCE\n> Task :b:test UP-TO-DATE\nBUILD SUCCESSFUL in 1s"
        ));
        assert!(!none(
            "> Task :app:testDebugUnitTest\nBUILD SUCCESSFUL in 1s"
        ));
    }

    #[test]
    fn only_test_and_compile_commands_are_allowed() {
        let v = |c: &str| {
            let w: Vec<String> = c.split(' ').map(String::from).collect();
            validate(&w[0], &w[1..])
        };
        for ok in [
            "mvnw -B test",
            "mvn -pl core -am test -Dtest=FooTest#bar",
            "gradlew :app:testDebugUnitTest --tests a.FooTest",
            "gradle test --continue",
            "gradlew :app:compileDebugKotlin",
        ] {
            assert!(v(ok).is_ok(), "{ok}");
        }
        for bad in [
            "mvnw deploy",
            "mvn test deploy",
            "mvn exec:java",
            "mvn test -DskipTests",
            "mvn -f other.xml test",
            "mvnw -B",
            "gradlew publish",
            "gradlew test -x test",
            "gradlew -I evil.gradle test",
            "gradlew installDebug",
            "gradlew connectedDebugAndroidTest",
        ] {
            assert!(v(bad).is_err(), "{bad}");
        }
        let args = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        assert_eq!(
            compiles_only(&args("-q test-compile")),
            Some("test-compile")
        );
        assert_eq!(
            compiles_only(&args(":app:compileDebugKotlin")),
            Some(":app:compileDebugKotlin")
        );
        assert!(compiles_only(&args("compile test")).is_none());
    }
}
