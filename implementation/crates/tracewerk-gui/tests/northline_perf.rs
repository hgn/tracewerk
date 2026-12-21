use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use tracewerk_gui::model::{DashboardTask, HealthCategory, ViewModel};

fn northline_manifest() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/scenarios/northline/workspace/tracewerk.toml")
}

fn p95_ms(samples: &mut [Duration]) -> f64 {
    samples.sort_unstable();
    let idx = ((samples.len() as f64) * 0.95).ceil() as usize;
    let clamped = idx.saturating_sub(1).min(samples.len().saturating_sub(1));
    samples[clamped].as_secs_f64() * 1000.0
}

fn perf_enabled() -> bool {
    if std::env::var_os("TRACEWERK_PERF").is_some_and(|v| v == "1") {
        true
    } else {
        eprintln!("skipping northline perf test: set TRACEWERK_PERF=1 to enable");
        false
    }
}

#[test]
fn req_0117_northline_warm_launch_to_dashboard_p95_within_budget() {
    if !perf_enabled() {
        return;
    }
    let manifest = northline_manifest();
    // Warm up filesystem cache.
    let warmup = ViewModel::open(&manifest);
    assert_eq!(warmup.error(), None);
    let _ = warmup.dashboard();
    let _ = warmup.sankey_flow();

    let mut samples = Vec::with_capacity(30);
    for _ in 0..30 {
        let start = Instant::now();
        let model = ViewModel::open(&manifest);
        let dashboard = model.dashboard().expect("dashboard");
        let sankey = model.sankey_flow().expect("sankey");
        let elapsed = start.elapsed();

        assert_eq!(dashboard.total, 5000);
        assert_eq!(sankey.total, 5000);
        let metrics = model.metrics();
        assert_eq!(metrics.tree_rows_built, 0);
        assert_eq!(metrics.drilldown_rows_built, 0);
        assert_eq!(metrics.violation_rows_built, 0);
        samples.push(elapsed);
    }

    let p95 = p95_ms(&mut samples);
    let budget_ms = if cfg!(debug_assertions) { 750.0 } else { 200.0 };
    eprintln!("REQ-0117 northline warm launch p95: {p95:.2} ms (budget <= {budget_ms:.0} ms)");
    assert!(
        p95 <= budget_ms,
        "warm launch p95 {p95:.2} ms exceeded budget {budget_ms:.0} ms"
    );
}

#[test]
fn req_0118_northline_scroll_frame_interval_and_action_latencies_within_budget() {
    if !perf_enabled() {
        return;
    }
    let manifest = northline_manifest();
    let mut model = ViewModel::open(&manifest);
    assert_eq!(model.error(), None);
    model.start_task(DashboardTask::ExploreRequirements);
    model.set_tree_viewport_rows(24);
    let total = model.visible_row_count();
    assert!(total >= 5000);

    // 10-second scroll simulation in release (1 second in debug to keep debug test runs fast).
    let scroll_duration = if cfg!(debug_assertions) {
        Duration::from_secs(1)
    } else {
        Duration::from_secs(10)
    };
    let scroll_start = Instant::now();
    let mut frame_intervals = Vec::new();
    let mut offset = 0usize;
    while scroll_start.elapsed() < scroll_duration {
        let frame_start = Instant::now();
        model.set_tree_scroll_offset(offset);
        let rows = model.viewport_rows();
        assert!(!rows.is_empty());
        assert!(rows.len() <= 100);
        frame_intervals.push(frame_start.elapsed());
        offset = (offset + 7) % total;
    }

    let scroll_p95 = p95_ms(&mut frame_intervals);
    eprintln!("REQ-0118 northline scroll frame p95: {scroll_p95:.3} ms");
    if !cfg!(debug_assertions) {
        assert!(
            scroll_p95 <= 20.0,
            "release scroll frame p95 {scroll_p95:.3} ms exceeded 20 ms"
        );
    }

    let req_ids: Vec<String> = model
        .requirements()
        .iter()
        .take(30)
        .map(|r| r.id.clone())
        .collect();
    let root_id = model.root_ids()[0].to_string();

    let mut select_samples = Vec::with_capacity(30);
    for id in &req_ids {
        let start = Instant::now();
        model.select(id);
        let _ = model.graph();
        let _ = model.inspector();
        select_samples.push(start.elapsed());
    }
    let select_p95 = p95_ms(&mut select_samples);

    let mut collapse_samples = Vec::with_capacity(30);
    let mut expand_samples = Vec::with_capacity(30);
    for _ in 0..30 {
        let start = Instant::now();
        model.collapse(&root_id);
        let _ = model.viewport_rows();
        collapse_samples.push(start.elapsed());

        let start = Instant::now();
        model.expand(&root_id);
        let _ = model.viewport_rows();
        expand_samples.push(start.elapsed());
    }
    let collapse_p95 = p95_ms(&mut collapse_samples);
    let expand_p95 = p95_ms(&mut expand_samples);

    let mut search_samples = Vec::with_capacity(30);
    for i in 0..30 {
        let query = if i % 2 == 0 { "REQ" } else { "" };
        let start = Instant::now();
        model.set_search(query);
        let _ = model.viewport_rows();
        search_samples.push(start.elapsed());
    }
    let search_p95 = p95_ms(&mut search_samples);

    eprintln!(
        "REQ-0118 action p95s (ms): select={select_p95:.2}, collapse={collapse_p95:.2}, expand={expand_p95:.2}, search={search_p95:.2}"
    );
    if !cfg!(debug_assertions) {
        for (name, val) in [
            ("select", select_p95),
            ("collapse", collapse_p95),
            ("expand", expand_p95),
            ("search", search_p95),
        ] {
            assert!(val <= 50.0, "{name} p95 {val:.2} ms exceeded 50 ms");
        }
    }
}

#[test]
fn req_0119_northline_covered_drilldown_p95_within_budget() {
    if !perf_enabled() {
        return;
    }
    let manifest = northline_manifest();
    let mut model = ViewModel::open(&manifest);
    assert_eq!(model.error(), None);
    let _ = model.dashboard();

    let mut samples = Vec::with_capacity(30);
    for _ in 0..30 {
        model.close_category();
        let before = model.metrics().drilldown_rows_built;
        let start = Instant::now();
        let dd = model
            .open_category(HealthCategory::Covered)
            .expect("covered drilldown");
        let elapsed = start.elapsed();
        let after = model.metrics().drilldown_rows_built;
        assert_eq!(dd.count, 4760);
        assert!(dd.items.len() <= 50);
        assert!(after - before <= 50);
        samples.push(elapsed);
    }

    let p95 = p95_ms(&mut samples);
    eprintln!("REQ-0119 northline covered drilldown p95: {p95:.3} ms");
    if !cfg!(debug_assertions) {
        assert!(
            p95 <= 50.0,
            "release covered drilldown p95 {p95:.3} ms exceeded 50 ms"
        );
    }
}

#[cfg(feature = "gui")]
fn tracewerk_gui_bin() -> PathBuf {
    let implementation = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut args = vec![
        "build",
        "-q",
        "-p",
        "tracewerk-gui",
        "--bin",
        "tracewerk-gui",
    ];
    if !cfg!(debug_assertions) {
        args.push("--release");
    }
    let status = std::process::Command::new(env!("CARGO"))
        .args(&args)
        .current_dir(&implementation)
        .status()
        .expect("build tracewerk-gui binary");
    assert!(status.success(), "tracewerk-gui build failed");
    let target = std::env::var("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| implementation.join("target"));
    let profile = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    target.join(profile).join("tracewerk-gui")
}

#[cfg(feature = "gui")]
fn parse_metric(stdout: &str, key: &str) -> f64 {
    stdout
        .lines()
        .find_map(|line| line.strip_prefix(&format!("{key}=")))
        .and_then(|v| v.trim().parse::<f64>().ok())
        .unwrap_or_else(|| panic!("missing {key} in desktop benchmark stdout:\n{stdout}"))
}

#[cfg(feature = "gui")]
const GUI_CHILD_TIMEOUT: Duration = Duration::from_secs(60);

#[cfg(feature = "gui")]
fn has_display() -> bool {
    ["WAYLAND_DISPLAY", "DISPLAY"]
        .into_iter()
        .any(|var| std::env::var_os(var).is_some_and(|v| !v.is_empty()))
}

#[cfg(feature = "gui")]
fn run_with_timeout(
    cmd: &mut std::process::Command,
    timeout: Duration,
    label: &str,
) -> std::process::Output {
    use std::io::Read;
    use std::process::Stdio;

    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd
        .spawn()
        .unwrap_or_else(|e| panic!("failed to spawn {label}: {e}"));

    let stdout_pipe = child.stdout.take().expect("piped stdout");
    let stderr_pipe = child.stderr.take().expect("piped stderr");
    let stdout_handle = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let mut reader = stdout_pipe;
        let _ = reader.read_to_end(&mut buf);
        buf
    });
    let stderr_handle = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let mut reader = stderr_pipe;
        let _ = reader.read_to_end(&mut buf);
        buf
    });

    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if start.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    let stdout = stdout_handle.join().unwrap_or_default();
                    let stderr = stderr_handle.join().unwrap_or_default();
                    panic!(
                        "{label} timed out after {}s and was killed\nstdout:\n{}\nstderr:\n{}",
                        timeout.as_secs(),
                        String::from_utf8_lossy(&stdout),
                        String::from_utf8_lossy(&stderr),
                    );
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(e) => panic!("error waiting for {label}: {e}"),
        }
    };

    let stdout = stdout_handle.join().unwrap_or_default();
    let stderr = stderr_handle.join().unwrap_or_default();
    std::process::Output {
        status,
        stdout,
        stderr,
    }
}

#[cfg(feature = "gui")]
#[test]
fn req_0117_northline_desktop_executable_warm_launch_p95_within_budget() {
    if !perf_enabled() {
        return;
    }
    if !has_display() {
        eprintln!("skipping desktop GUI test: neither WAYLAND_DISPLAY nor DISPLAY is set");
        return;
    }

    let bin = tracewerk_gui_bin();
    let manifest = northline_manifest();

    // Warm up OS cache and GPU/shader pipeline.
    let mut warm_cmd = std::process::Command::new(&bin);
    warm_cmd
        .env("TRACEWERK_BENCH_STARTUP", "1")
        .arg("--manifest")
        .arg(&manifest);
    let warm = run_with_timeout(&mut warm_cmd, GUI_CHILD_TIMEOUT, "tracewerk-gui warmup");
    assert!(
        warm.status.success(),
        "tracewerk-gui warmup failed (requires Wayland/X11 display): {}",
        String::from_utf8_lossy(&warm.stderr)
    );

    let mut samples = Vec::with_capacity(30);
    let mut analysis_samples = Vec::with_capacity(30);
    for _ in 0..30 {
        let mut cmd = std::process::Command::new(&bin);
        cmd.env("TRACEWERK_BENCH_STARTUP", "1")
            .arg("--manifest")
            .arg(&manifest);
        let out = run_with_timeout(&mut cmd, GUI_CHILD_TIMEOUT, "tracewerk-gui");
        assert!(
            out.status.success(),
            "tracewerk-gui exited with failure: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let stdout = String::from_utf8_lossy(&out.stdout);
        let ms = parse_metric(&stdout, "BENCH_STARTUP_MS");
        let analysis_ms = parse_metric(&stdout, "BENCH_ANALYSIS_MS");
        assert!(
            stdout.contains("BENCH_METRICS tree_rows=0 drilldown=0 violation=0 detail=0"),
            "unexpected initial dashboard metrics:\n{stdout}"
        );
        samples.push(Duration::from_secs_f64(ms / 1000.0));
        analysis_samples.push(Duration::from_secs_f64(analysis_ms / 1000.0));
    }

    let p95 = p95_ms(&mut samples);
    let analysis_p95 = p95_ms(&mut analysis_samples);
    let budget_ms = if cfg!(debug_assertions) { 750.0 } else { 200.0 };
    let analysis_budget_ms = if cfg!(debug_assertions) { 500.0 } else { 75.0 };
    eprintln!(
        "REQ-0117 desktop executable warm launch p95: {p95:.2} ms (budget <= {budget_ms:.0} ms), analysis p95: {analysis_p95:.2} ms (budget <= {analysis_budget_ms:.0} ms)"
    );
    assert!(
        p95 <= budget_ms,
        "desktop warm launch p95 {p95:.2} ms exceeded budget {budget_ms:.0} ms"
    );
    assert!(
        analysis_p95 <= analysis_budget_ms,
        "desktop warm analysis p95 {analysis_p95:.2} ms exceeded budget {analysis_budget_ms:.0} ms"
    );
}

#[test]
fn req_0122_northline_warm_launch_analysis_p95_within_75ms() {
    if !perf_enabled() {
        return;
    }
    let manifest = northline_manifest();
    let mut warmup = ViewModel::empty();
    let warm_req = warmup.begin_open(&manifest).expect("open request");
    warmup.finish_analysis(warm_req.run());
    assert_eq!(warmup.error(), None);

    let mut samples = Vec::with_capacity(30);
    for _ in 0..30 {
        let mut model = ViewModel::empty();
        let request = model.begin_open(&manifest).expect("open request");
        let result = request.run();
        let duration = result.analysis_duration();
        model.finish_analysis(result);
        assert_eq!(model.error(), None);
        assert_eq!(model.last_analysis_duration(), Some(duration));
        let dashboard = model.dashboard().expect("dashboard");
        assert_eq!(dashboard.total, 5000);
        samples.push(duration);
    }

    let p95 = p95_ms(&mut samples);
    let budget_ms = if cfg!(debug_assertions) { 500.0 } else { 75.0 };
    eprintln!("REQ-0122 northline warm analysis p95: {p95:.2} ms (budget <= {budget_ms:.0} ms)");
    assert!(
        p95 <= budget_ms,
        "warm analysis p95 {p95:.2} ms exceeded budget {budget_ms:.0} ms"
    );
}

#[cfg(feature = "gui")]
#[test]
fn req_0118_northline_desktop_executable_scroll_and_actions_within_budget() {
    if !perf_enabled() {
        return;
    }
    if !has_display() {
        eprintln!("skipping desktop GUI test: neither WAYLAND_DISPLAY nor DISPLAY is set");
        return;
    }

    let bin = tracewerk_gui_bin();
    let manifest = northline_manifest();
    let mut cmd = std::process::Command::new(&bin);
    cmd.env("TRACEWERK_BENCH_INTERACTIONS", "1")
        .arg("--manifest")
        .arg(&manifest);
    let out = run_with_timeout(
        &mut cmd,
        GUI_CHILD_TIMEOUT,
        "tracewerk-gui interaction bench",
    );
    assert!(
        out.status.success(),
        "tracewerk-gui interaction bench failed (requires Wayland/X11 display): {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    let scroll_p95 = parse_metric(&stdout, "BENCH_SCROLL_P95_MS");
    let select_p95 = parse_metric(&stdout, "BENCH_SELECT_P95_MS");
    let collapse_p95 = parse_metric(&stdout, "BENCH_COLLAPSE_P95_MS");
    let expand_p95 = parse_metric(&stdout, "BENCH_EXPAND_P95_MS");
    let search_p95 = parse_metric(&stdout, "BENCH_SEARCH_P95_MS");
    let covered_p95 = parse_metric(&stdout, "BENCH_COVERED_P95_MS");
    eprintln!(
        "REQ-0118/0119 desktop presented p95s (ms): scroll={scroll_p95:.2}, select={select_p95:.2}, collapse={collapse_p95:.2}, expand={expand_p95:.2}, search={search_p95:.2}, covered={covered_p95:.2}"
    );
    if !cfg!(debug_assertions) {
        assert!(
            scroll_p95 <= 20.0,
            "desktop scroll frame p95 {scroll_p95:.2} ms exceeded 20 ms"
        );
        for (name, val) in [
            ("select", select_p95),
            ("collapse", collapse_p95),
            ("expand", expand_p95),
            ("search", search_p95),
            ("covered", covered_p95),
        ] {
            assert!(val <= 50.0, "desktop {name} p95 {val:.2} ms exceeded 50 ms");
        }
    }
}

#[cfg(feature = "gui")]
#[test]
fn req_0122_req_0088_northline_desktop_feedback_p95_and_max_under_400ms() {
    if !perf_enabled() {
        return;
    }
    if !has_display() {
        eprintln!("skipping desktop GUI test: neither WAYLAND_DISPLAY nor DISPLAY is set");
        return;
    }

    let bin = tracewerk_gui_bin();
    let manifest = northline_manifest();
    let mut cmd = std::process::Command::new(&bin);
    cmd.env("TRACEWERK_BENCH_FEEDBACK", "1")
        .arg("--manifest")
        .arg(&manifest);
    let out = run_with_timeout(&mut cmd, GUI_CHILD_TIMEOUT, "tracewerk-gui feedback bench");
    assert!(
        out.status.success(),
        "tracewerk-gui feedback bench failed (requires Wayland/X11 display): {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    let violations = parse_metric(&stdout, "BENCH_FEEDBACK_VIOLATIONS");
    assert_eq!(violations, 0.0, "feedback violations in:\n{stdout}");

    for key in ["OPEN", "RELOAD", "RETRY", "IMPACT"] {
        let p95 = parse_metric(&stdout, &format!("BENCH_FEEDBACK_{key}_P95_MS"));
        let max = parse_metric(&stdout, &format!("BENCH_FEEDBACK_{key}_MAX_MS"));
        eprintln!("REQ-0122/0088 Northline desktop {key}: p95={p95:.0} ms, max={max:.0} ms");
        assert!(p95 < 400.0, "{key} p95 {p95} ms >= 400 ms");
        assert!(max < 400.0, "{key} max {max} ms >= 400 ms");
    }
}
