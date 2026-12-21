use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use tempfile::tempdir;
use tracewerk_core::check::CheckOutcome;
use tracewerk_core::check::check_workspace;
use tracewerk_core::manifest::load_manifest;
use tracewerk_core::model::Link;
use tracewerk_core::model::Requirement;

use super::draft_tests::market_bell_workspace;
use super::*;

const PARENT: &str = "A000000000000001";
const REFERENCE: &str = "A000000000000002";
const CHILD: &str = "A000000000000003";

fn check(root: &Path) -> CheckOutcome {
    let manifest = load_manifest(&root.join("tracewerk.toml")).expect("manifest");
    let checked = check_workspace(root, &manifest);
    assert!(checked.intermediate.is_some(), "{:?}", checked.diagnostics);
    checked
}

fn cli_json(manifest: &Path, args: &[&str]) -> serde_json::Value {
    static CLI: OnceLock<PathBuf> = OnceLock::new();
    let cli = CLI.get_or_init(|| {
        let implementation = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let status = Command::new(env!("CARGO"))
            .args(["build", "--quiet", "--locked", "-p", "tracewerk-cli"])
            .current_dir(&implementation)
            .status()
            .expect("build the CLI");
        assert!(status.success());
        std::env::var_os("CARGO_TARGET_DIR")
            .map(|dir| implementation.join(dir))
            .unwrap_or_else(|| implementation.join("target"))
            .join("debug/tracewerk")
    });
    let output = Command::new(cli)
        .args(args)
        .args(["--format", "json", "--manifest"])
        .arg(manifest)
        .output()
        .expect("run the CLI");
    assert!(matches!(output.status.code(), Some(0 | 1)), "{output:?}");
    serde_json::from_slice(&output.stdout).expect("CLI prints JSON")
}

#[test]
fn req_0073_revise_each_market_bell_requirement() {
    let workspace = market_bell_workspace();
    let checked = check(&workspace);
    let original = checked.intermediate.expect("extract records");
    assert_eq!(original.requirements.len(), 5);
    let mut model = ViewModel::open(&workspace.join("tracewerk.toml"));

    for requirement in &original.requirements {
        model.select(&requirement.id);
        let draft = model
            .revise_selected()
            .expect("Revise opens the selected requirement");
        let base = draft.revision_base().expect("captured source");
        assert_eq!(base.status, requirement.status);
        assert_eq!(base.rationale, requirement.rationale);
        assert_eq!(base.coverage_rule, requirement.coverage_rule);
        assert_eq!(base.note, requirement.note);
        assert_eq!(base.attributes, requirement.attributes);
        let mut refs: Vec<_> = original
            .links
            .iter()
            .filter(|link| {
                link.role == tracewerk_core::LinkRole::Ref
                    && link.source_id.as_deref() == Some(&requirement.id)
            })
            .map(|link| link.target_id.clone())
            .collect();
        refs.sort();
        assert_eq!(base.refines, refs);
        let sha256 = base.sha256.clone();
        assert_eq!(sha256.len(), 64);
        let form = model.draft_form().expect("revision form");
        assert!(form.id_read_only);
        assert_eq!(form.id, requirement.id);
        assert_eq!(form.title, requirement.title);
        assert_eq!(form.description, requirement.description);

        model.set_draft_title("Revised title");
        assert_eq!(
            model.draft_form().expect("edited revision").id,
            requirement.id
        );
        model
            .revise_selected()
            .expect("reopen the existing revision");
        assert_eq!(
            model
                .active_draft()
                .unwrap()
                .revision_base()
                .unwrap()
                .sha256,
            sha256
        );
        assert_eq!(
            model.draft_form().expect("reopened revision").title,
            "Revised title"
        );
    }
    assert_eq!(model.drafts().len(), 5);
}

fn semantic_links(links: &[Link]) -> Vec<(tracewerk_core::LinkRole, Option<&str>, &str)> {
    let mut semantic: Vec<_> = links
        .iter()
        .map(|link| {
            (
                link.role,
                link.source_id.as_deref(),
                link.target_id.as_str(),
            )
        })
        .collect();
    semantic.sort_unstable();
    semantic
}

fn definition_without_location(requirement: &Requirement) -> Requirement {
    let mut requirement = requirement.clone();
    requirement.file.clear();
    requirement.line = 0;
    requirement
}

#[test]
fn req_0074_copy_preserves_definition_fields_and_semantic_links_in_both_formats() {
    let markdown = format!(
        "# TW:DEF:{CHILD} Original title TW:ARCH:{CHILD}\nstatus: waived\ncoverage: any\n\
         rationale: Pilot approval\nnote: Keep this note\nattr.area: pickup\n\
         attr.owner: counter\n\nOriginal text TW:IMPL:{CHILD}\n\
         TW:REF:{PARENT}\nTW:REF:{REFERENCE}\n"
    );
    let yaml = format!(
        "requirements:\n  - id: {CHILD}\n    title: 'Original title TW:ARCH:{CHILD}'\n\
         \x20   description: 'Original text TW:IMPL:{CHILD}'\n\
         \x20   status: waived\n    coverage: any\n\
         \x20   rationale: Pilot approval\n    note: Keep this note\n\
         \x20   attributes: {{area: pickup, owner: counter}}\n\
         \x20   refines: [{PARENT}, 'TW:REF:{REFERENCE}']\n"
    );
    for (kind, source, format) in [
        ("markdown", &markdown, DraftFormat::Markdown),
        ("yaml", &yaml, DraftFormat::Yaml),
    ] {
        let workspace = tempdir().expect("temporary workspace");
        let root = workspace.path();
        let manifest = root.join("tracewerk.toml");
        fs::write(
            &manifest,
            format!(
                "[[sources]]\nname = 'parents'\nkind = 'markdown'\nroot = '.'\n\
                 include = ['parents.md']\n[[sources]]\nname = 'revision'\nkind = '{kind}'\n\
                 root = '.'\ninclude = ['definition']\n"
            ),
        )
        .expect("write manifest");
        fs::write(
            root.join("parents.md"),
            format!("# TW:DEF:{PARENT} Parent\n# TW:DEF:{REFERENCE} Other parent\n"),
        )
        .expect("write parents");
        let definition = root.join("definition");
        fs::write(&definition, source).expect("write original definition");
        let before = check(root);
        let before_report = cli_json(&manifest, &["check"]);
        let mut model = ViewModel::open(&manifest);
        model.select(CHILD);
        model.revise_selected().expect("prepare revision");
        model.set_draft_title("Edited title");
        model.set_draft_description("Edited description");
        model.set_draft_format(format);
        let mut clipboard = TestClipboard::default();
        model
            .copy_definition_with(&mut clipboard)
            .expect("copy revision");
        assert_eq!(
            fs::read_to_string(&definition).expect("original source"),
            *source
        );
        fs::write(definition, clipboard.0).expect("paste into the temporary source");
        let after = check(root);
        let after_report = cli_json(&manifest, &["check"]);
        let before_requirements = before_report["requirements"]
            .as_array()
            .expect("original report");
        let after_requirements = after_report["requirements"]
            .as_array()
            .expect("revised report");
        assert_eq!(before_requirements.len(), after_requirements.len());
        for (original, edited) in before_requirements.iter().zip(after_requirements) {
            for key in [
                "id",
                "status",
                "coverage_rule",
                "note",
                "attributes",
                "parent_ids",
                "child_ids",
            ] {
                assert_eq!(original[key], edited[key], "{kind} {key}");
            }
        }
        let before = before.intermediate.expect("original extract");
        let after = after.intermediate.expect("revised extract");
        assert_eq!(semantic_links(&before.links), semantic_links(&after.links));
        assert_eq!(before.requirements.len(), after.requirements.len());
        for (original, edited) in before.requirements.iter().zip(&after.requirements) {
            let mut expected = definition_without_location(original);
            if expected.id == CHILD {
                assert_eq!(edited.title, "Edited title");
                assert!(edited.description.starts_with("Edited description"));
                expected.title = edited.title.clone();
                expected.description = edited.description.clone();
            }
            assert_eq!(definition_without_location(edited), expected);
        }
    }
}

#[test]
fn req_0073_revision_base_normalizes_line_endings_and_locations_and_covers_metadata_and_links() {
    let workspace = tempdir().expect("temporary workspace");
    let root = workspace.path();
    let manifest = root.join("tracewerk.toml");
    fs::write(
        &manifest,
        "[[sources]]\nname = 'defs'\nkind = 'yaml'\nroot = '.'\ninclude = ['*.yaml']\n",
    )
    .expect("write manifest");
    let original = format!(
        "- id: {CHILD}\n  title: Child\n  description: \"First\\r\\nSecond\"\n\
         \x20 note: A note\n  refines: [{PARENT}, {REFERENCE}]\n\
         - id: {PARENT}\n  title: Parent\n- id: {REFERENCE}\n  title: Other parent\n"
    );
    let fingerprint = || {
        let mut model = ViewModel::open(&manifest);
        model.select(CHILD);
        model
            .revise_selected()
            .expect("prepare revision")
            .revision_base()
            .expect("captured source")
            .sha256
            .clone()
    };
    let source = root.join("original.yaml");
    fs::write(&source, &original).expect("write original");
    let base = fingerprint();
    let moved_source = root.join("moved.yaml");
    fs::rename(source, &moved_source).expect("move the definition");
    let normalized = format!("\n\n{}", original.replace("\\r\\n", "\\n")).replace(
        &format!("{PARENT}, {REFERENCE}"),
        &format!("{REFERENCE}, {PARENT}"),
    );
    fs::write(&moved_source, &normalized).expect("write normalized source");
    assert_eq!(base, fingerprint());
    fs::write(&moved_source, normalized.replace("A note", "Edited note")).expect("change note");
    assert_ne!(base, fingerprint());
    fs::write(
        &moved_source,
        normalized.replace(&format!("{REFERENCE}, {PARENT}"), PARENT),
    )
    .expect("change REF link");
    assert_ne!(base, fingerprint());
}

#[derive(Default)]
struct TestClipboard(String);

impl Clipboard for TestClipboard {
    fn write(&mut self, text: &str) -> Result<(), String> {
        self.0 = text.to_string();
        Ok(())
    }
}

#[test]
fn req_0075_impact_uses_the_cli_query_for_each_market_bell_requirement() {
    let workspace = market_bell_workspace();
    let records = check(&workspace).intermediate.expect("extract records");
    let manifest = workspace.join("tracewerk.toml");
    let mut model = ViewModel::open(&manifest);
    for requirement in &records.requirements {
        let expected = cli_json(&manifest, &["impact", &requirement.id]);
        model.select(&requirement.id);
        model.revise_selected().expect("prepare revision");
        let request = model
            .begin_revision_impact()
            .expect("revision impact request");
        assert_eq!(model.revision_impact(), Some(&RevisionImpact::Loading));
        model.finish_revision_impact(request.run());
        let Some(RevisionImpact::Ready(report)) = model.revision_impact() else {
            panic!("expected a completed impact report");
        };
        assert_eq!(
            serde_json::to_value(report).expect("serialize impact report"),
            expected
        );
    }
}

#[test]
fn req_0075_northline_impact_request_returns_control_within_400_ms() {
    let workspace = market_bell_workspace().join("../../northline/workspace");
    let mut model = ViewModel::open(&workspace.join("tracewerk.toml"));
    let id = model.requirements()[0].id.clone();
    model.select(&id);
    model.revise_selected().expect("prepare revision");
    let dispatch = Instant::now();
    let request = model
        .begin_revision_impact()
        .expect("revision impact request");
    assert_eq!(model.revision_impact(), Some(&RevisionImpact::Loading));
    if super::acceptance_tests::enforce_time_budgets() {
        assert!(dispatch.elapsed() < Duration::from_millis(400));
    }
    model.reload();
    model.finish_revision_impact(request.run());
    assert_eq!(model.revision_impact(), None, "result from before Reload");
}

#[test]
fn req_0144_revision_impact_remains_available_behind_new_id_modal() {
    let manifest = market_bell_workspace().join("tracewerk.toml");
    let mut model = ViewModel::open(&manifest);
    let req_id = model.requirements()[0].id.clone();
    model.select(&req_id);
    model.revise_selected().expect("prepare revision");
    model.set_draft_title("Edited revision title");

    let request = model
        .begin_revision_impact()
        .expect("revision impact request");
    model.finish_revision_impact(request.run());
    assert!(matches!(
        model.revision_impact(),
        Some(RevisionImpact::Ready(_))
    ));
    assert_eq!(model.workspace_view(), ActiveView::Revision);
    assert_eq!(model.active_view(), ActiveView::Revision);

    // Opening the New ID modal suspends the revision draft behind the modal.
    model.open_new_id_modal().expect("open new id modal");
    assert!(model.is_new_id_modal_open());
    assert_eq!(model.active_view(), ActiveView::NewId);
    assert_eq!(model.workspace_view(), ActiveView::Revision);
    assert_eq!(model.selected_id(), Some(req_id.as_str()));
    assert!(
        matches!(model.revision_impact(), Some(RevisionImpact::Ready(_))),
        "impact panel must stay available for the suspended revision behind the New ID modal"
    );

    // Closing the New ID modal restores the revision draft and its impact state.
    model.close_new_id_modal();
    assert!(!model.is_new_id_modal_open());
    assert_eq!(model.active_view(), ActiveView::Revision);
    assert_eq!(model.workspace_view(), ActiveView::Revision);
    assert_eq!(
        model.draft_form().expect("restored revision").title,
        "Edited revision title"
    );
    assert!(matches!(
        model.revision_impact(),
        Some(RevisionImpact::Ready(_))
    ));
}
