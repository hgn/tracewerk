use super::*;
use crate::check::{CheckOutcome, check_workspace_with_workers};
use crate::error::E_UNRESOLVED_REF;
use crate::impact::{ImpactDirection, ImpactOutcome, impact_workspace_with_workers};
use crate::manifest::parse_manifest;
use crate::policy::tests::temp_dir;
use crate::report::{build_check_report, render_json};
use crate::{impact_report, report_markdown};
use std::error::Error;

#[test]
fn req_0037_worker_counts_and_outputs() -> Result<(), Box<dyn Error>> {
    let root = temp_dir("worker-counts");
    let manifest = parse_manifest(
        r#"
coverage_threshold = 0.0

[[sources]]
name = "requirements"
kind = "markdown"
root = "docs"
include = ["**/*.md"]

[[sources]]
name = "implementation"
kind = "text"
root = "src"
include = ["**/*.txt"]
"#,
        "tracewerk.toml",
    )
    .map_err(|error| error.to_string())?;
    let id = "0123456789ABCDEF";
    let other_id = "0123456789ABCDE0";
    let ids = [id.to_owned()];
    let write = |path: &str, content: &[u8]| -> Result<(), Box<dyn Error>> {
        let path = root.join(path);
        let parent = path
            .parent()
            .ok_or("fixture file has no parent directory")?;
        fs::create_dir_all(parent)?;
        fs::write(path, content)?;
        Ok(())
    };
    write(
        "docs/z.md",
        format!("# TW:DEF:{id} First\nstatus: active\n").as_bytes(),
    )?;
    write(
        "docs/a.md",
        format!("# TW:DEF:{other_id} Second\n").as_bytes(),
    )?;
    write("src/impl.txt", format!("TW:IMPL:{id}\n").as_bytes())?;
    // Keep enough files in one source root for multiple scan batches.
    for i in 0..40 {
        write(
            &format!("src/impl-{i:02}.txt"),
            format!("TW:IMPL:{id}\n").as_bytes(),
        )?;
    }
    write(
        &format!(".tracewerk/policies/{other_id}.toml"),
        b"status = \"waived\"\nrationale = \"Policy rationale\"\n",
    )?;
    write(
        &format!(".tracewerk/policies/{id}.toml"),
        b"status = \"active\"\nnote = \"Policy note\"\n",
    )?;

    let extract = |workers| extract_workspace_with_workers(&root, &manifest, workers);
    let check = |workers| check_workspace_with_workers(&root, &manifest, workers);
    let impact = |workers| {
        impact_workspace_with_workers(&root, &manifest, &ids, ImpactDirection::Both, workers)
    };
    let check_bytes = |outcome: CheckOutcome| -> Result<_, &'static str> {
        let report = build_check_report(&outcome).ok_or("missing check report")?;
        Ok((
            outcome.exit_code,
            render_json(&report),
            report_markdown::render_markdown(&report),
            outcome.diagnostics,
        ))
    };
    let impact_bytes = |outcome: ImpactOutcome| -> Result<_, &'static str> {
        assert_eq!(outcome.exit_code, 0);
        let report = outcome.report.ok_or("missing impact report")?;
        Ok((
            impact_report::render_json(&report),
            impact_report::render_markdown(&report),
            outcome.diagnostics,
        ))
    };
    let baseline = extract(Some(1));
    let baseline_file = baseline
        .intermediate
        .ok_or("missing one-worker intermediate file")?;
    assert_eq!(
        baseline_file
            .links
            .iter()
            .filter(|link| link.file.starts_with("src/"))
            .count(),
        41
    );
    let baseline_bytes = baseline_file.to_canonical_json();
    assert!(baseline_bytes.contains("Policy rationale"));
    assert!(baseline_bytes.contains("Policy note"));
    let baseline_check = check_bytes(check(Some(1)))?;
    assert_eq!(baseline_check.0, 0);
    let baseline_impact = impact_bytes(impact(Some(1)))?;
    let available = std::thread::available_parallelism().map_or(1, usize::from);
    let settings = [
        (Some(1), 1),
        (Some(2), 2),
        (None, available),
        (Some(0), available),
    ];
    for (workers, size) in settings {
        let pool = scan_pool(workers).map_err(|error| error.to_string())?;
        assert_eq!(pool.install(rayon::current_num_threads), size);
        let outcome = extract(workers);
        assert_eq!(
            outcome
                .intermediate
                .ok_or("missing intermediate file")?
                .to_canonical_json(),
            baseline_bytes
        );
        assert_eq!(outcome.diagnostics, baseline.diagnostics);
        assert_eq!(outcome.exit_code, baseline.exit_code);
        assert_eq!(check_bytes(check(workers))?, baseline_check);
        assert_eq!(impact_bytes(impact(workers))?, baseline_impact);
    }

    write("src/unresolved.txt", b"TW:REF:FFFFFFFFFFFFFFFF\n")?;
    let graph_error = check(Some(1));
    assert_eq!(graph_error.exit_code, 1);
    assert!(
        graph_error
            .diagnostics
            .iter()
            .any(|d| d.code == E_UNRESOLVED_REF)
    );
    let graph_error_bytes = check_bytes(graph_error)?;
    for (workers, _) in settings {
        assert_eq!(check_bytes(check(workers))?, graph_error_bytes);
    }
    write("src/00-lone-cr.txt", b"line one\nline two\r")?;
    write("src/zz-utf8.txt", b"\xff")?;
    let errors = extract(Some(1)).diagnostics;
    assert_eq!(
        errors.iter().map(|d| d.code).collect::<Vec<_>>(),
        [E_LONE_CR, E_UTF8]
    );
    for (workers, _) in settings {
        let extraction = extract(workers);
        let checked = check(workers);
        let impacted = impact(workers);
        assert_eq!(extraction.exit_code, 2);
        assert_eq!(checked.exit_code, 2);
        assert_eq!(impacted.exit_code, 2);
        assert_eq!(extraction.diagnostics, errors);
        assert_eq!(checked.diagnostics, errors);
        assert_eq!(impacted.diagnostics, errors);
        assert!(extraction.intermediate.is_none());
        assert!(checked.violations.is_empty());
        assert!(impacted.report.is_none());
    }
    fs::remove_dir_all(&root)?;
    Ok(())
}
