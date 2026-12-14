//! REQ-0124: Headless view-model tests for session dashboard focus (`role-dashboard-focus`).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use super::*;

fn northline_dir() -> PathBuf {
    let scenarios_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tests/scenarios");
    for entry in fs::read_dir(&scenarios_dir).expect("read scenarios dir") {
        let entry = entry.expect("dir entry");
        let ws = entry.path().join("workspace");
        let manifest = ws.join("tracewerk.toml");
        if !manifest.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if name.contains("northline") {
            return ws;
        }
        let reqs = ws.join("requirements.md");
        if reqs.is_file()
            && fs::read_to_string(&reqs)
                .map(|s| s.contains("OPS-000031"))
                .unwrap_or(false)
        {
            return ws;
        }
    }
    panic!("Northline workspace not found under {:?}", scenarios_dir);
}

fn copy_dir_recursive(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).expect("create temp dir");
    for entry in fs::read_dir(src).expect("read src dir") {
        let entry = entry.expect("dir entry");
        let path = entry.path();
        let target = dst.join(entry.file_name());
        if path.is_dir() {
            copy_dir_recursive(&path, &target);
        } else {
            fs::copy(&path, &target).expect("copy file");
        }
    }
}

fn snapshot_tree(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(base: &Path, dir: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in fs::read_dir(dir).expect("read dir") {
            let entry = entry.expect("entry");
            let path = entry.path();
            if path.is_dir() {
                walk(base, &path, out);
            } else {
                let rel = path.strip_prefix(base).expect("strip prefix").to_path_buf();
                let bytes = fs::read(&path).expect("read file");
                let digest = Sha256::digest(&bytes).to_vec();
                out.insert(rel, digest);
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

fn expected_card_order(focus: DashboardFocus) -> [DashboardCardKind; 4] {
    match focus {
        DashboardFocus::RequirementsEngineer => [
            DashboardCardKind::Uncovered,
            DashboardCardKind::ArchitectureLinks,
            DashboardCardKind::Failed,
            DashboardCardKind::Violations,
        ],
        DashboardFocus::Architect => [
            DashboardCardKind::ArchitectureLinks,
            DashboardCardKind::Uncovered,
            DashboardCardKind::Failed,
            DashboardCardKind::Violations,
        ],
        DashboardFocus::Tester => [
            DashboardCardKind::Failed,
            DashboardCardKind::Uncovered,
            DashboardCardKind::ArchitectureLinks,
            DashboardCardKind::Violations,
        ],
        DashboardFocus::QualityLead => [
            DashboardCardKind::Violations,
            DashboardCardKind::Uncovered,
            DashboardCardKind::ArchitectureLinks,
            DashboardCardKind::Failed,
        ],
    }
}

#[test]
fn req_0124_northline_keyboard_focus_choice_orders_cards_and_default_drilldown() {
    let mut model = ViewModel::open(&northline_dir().join("tracewerk.toml"));
    assert_eq!(model.error(), None);
    assert_eq!(
        model.dashboard_focus(),
        DashboardFocus::RequirementsEngineer
    );
    assert_eq!(
        model.settings().dashboard_focus,
        DashboardFocus::RequirementsEngineer
    );

    let report = model.report().expect("northline report").clone();
    let expected_arch_count = report
        .requirements
        .iter()
        .filter(|r| !r.arch_links.is_empty())
        .count();
    let expected_violations_count = model.violations().len();

    for (idx, focus) in DashboardFocus::ALL.into_iter().enumerate() {
        // Choose focus in Settings via keyboard Arrow + Enter + Esc.
        model.open_settings();
        assert_eq!(
            model.settings().focused_dashboard_focus,
            model.dashboard_focus()
        );
        while model.settings_focused_dashboard_focus() != focus {
            assert!(model.handle_shortcut(Shortcut::ArrowDown));
        }
        assert!(model.handle_shortcut(Shortcut::Enter));
        assert_eq!(model.dashboard_focus(), focus);
        assert!(model.handle_shortcut(Shortcut::Esc));
        assert!(!model.settings_open());

        let dash = model.dashboard().expect("dashboard");
        assert_eq!(dash.focus, focus);
        let actual_order: Vec<DashboardCardKind> = dash.cards.iter().map(|c| c.kind).collect();
        assert_eq!(
            actual_order,
            expected_card_order(focus),
            "card order mismatch for focus {focus:?} (step {idx})"
        );
        assert_eq!(
            dash.cards
                .iter()
                .find(|c| c.kind == DashboardCardKind::ArchitectureLinks)
                .map(|c| c.count),
            Some(expected_arch_count)
        );
        assert_eq!(
            dash.cards
                .iter()
                .find(|c| c.kind == DashboardCardKind::Violations)
                .map(|c| c.count),
            Some(expected_violations_count)
        );

        // Press Enter on Dashboard (with no category focused) to open the default drilldown.
        model.show_dashboard();
        model.set_focus(FocusTarget::Dashboard);
        model.set_focused_category(None);
        assert!(model.handle_shortcut(Shortcut::Enter));

        let dd = model
            .active_dashboard_drilldown()
            .expect("default drilldown opened by Enter");
        match focus {
            DashboardFocus::RequirementsEngineer => match dd {
                DashboardDrilldown::Category(cd) => {
                    assert_eq!(cd.category, HealthCategory::Uncovered);
                    assert!(!cd.page.range_label().is_empty());
                }
                other => panic!("expected Uncovered category drilldown, got {other:?}"),
            },
            DashboardFocus::Architect => match dd {
                DashboardDrilldown::ArchitectureLinks(ad) => {
                    assert_eq!(ad.count, expected_arch_count);
                    if ad.count == 0 {
                        assert_eq!(ad.page.range_label(), "0 of 0");
                    } else {
                        assert!(ad.page.range_label().starts_with("1-"));
                    }
                }
                other => panic!("expected ArchitectureLinks drilldown, got {other:?}"),
            },
            DashboardFocus::Tester => match dd {
                DashboardDrilldown::Category(cd) => {
                    assert_eq!(cd.category, HealthCategory::Failed);
                    assert!(!cd.page.range_label().is_empty());
                }
                other => panic!("expected Failed category drilldown, got {other:?}"),
            },
            DashboardFocus::QualityLead => match dd {
                DashboardDrilldown::Violations(vp) => {
                    assert_eq!(vp.page.total, expected_violations_count);
                    if vp.page.total == 0 {
                        assert_eq!(vp.page.range_label(), "0 of 0");
                    } else {
                        assert!(vp.page.range_label().starts_with("1-"));
                    }
                }
                other => panic!("expected Violations drilldown, got {other:?}"),
            },
        }
    }
}

#[test]
fn req_0124_pointer_activation_matches_keyboard_activation_for_all_focuses() {
    let mut model = ViewModel::open(&northline_dir().join("tracewerk.toml"));
    assert_eq!(model.error(), None);

    for focus in DashboardFocus::ALL {
        model.set_dashboard_focus(focus);
        model.show_dashboard();
        model.set_focus(FocusTarget::Dashboard);
        model.set_focused_category(None);
        assert!(model.handle_shortcut(Shortcut::Enter));
        let kb_dd = model
            .active_dashboard_drilldown()
            .expect("keyboard default drilldown");

        model.show_dashboard();
        let dash = model.dashboard().expect("dashboard");
        let first_card = dash.cards[0].kind;
        let ptr_dd = model
            .activate_dashboard_card(first_card)
            .expect("pointer card activation");
        assert_eq!(
            kb_dd, ptr_dd,
            "keyboard and pointer drilldown must match for {focus:?}"
        );
        assert_eq!(model.active_dashboard_drilldown(), Some(ptr_dd));

        // Other cards, all 8 categories, and all 4 tasks remain reachable.
        for card in &dash.cards[1..] {
            assert!(
                model.activate_dashboard_card(card.kind).is_some(),
                "non-first card {:?} must stay reachable",
                card.kind
            );
        }
        assert_eq!(dash.categories.len(), 8);
        for cat in HealthCategory::ALL {
            assert!(model.open_category(cat).is_some());
        }
        assert_eq!(dash.tasks.len(), 4);
    }
}

#[test]
fn req_0124_changing_focus_preserves_counts_other_cards_resume_and_summary() {
    let mut model = ViewModel::open(&northline_dir().join("tracewerk.toml"));
    assert_eq!(model.error(), None);

    // Establish an active Resume task context.
    model.start_task(DashboardTask::ExploreRequirements);
    let some_id = model.first_visible_id().expect("first visible id");
    model.select(&some_id);
    model.set_search("OPS");
    model.show_dashboard();

    let baseline = model.dashboard().expect("baseline dashboard");
    let baseline_cat_counts: Vec<(HealthCategory, usize)> = baseline
        .categories
        .iter()
        .map(|c| (c.category, c.count))
        .collect();
    let baseline_card_counts: BTreeMap<DashboardCardKind, usize> =
        baseline.cards.iter().map(|c| (c.kind, c.count)).collect();
    assert!(baseline.resume.is_some());

    for focus in DashboardFocus::ALL {
        model.open_settings();
        model.set_dashboard_focus(focus);
        model.close_settings();

        assert!(model.dashboard_shown());
        assert_eq!(
            model.active_dashboard_drilldown(),
            None,
            "summary remains visible with no auto-opened drilldown for {focus:?}"
        );

        let current = model.dashboard().expect("current dashboard");
        assert_eq!(current.total, baseline.total);
        assert_eq!(current.covered, baseline.covered);
        assert_eq!(current.uncovered, baseline.uncovered);
        assert_eq!(current.coverage_percent, baseline.coverage_percent);
        let current_cat_counts: Vec<(HealthCategory, usize)> = current
            .categories
            .iter()
            .map(|c| (c.category, c.count))
            .collect();
        assert_eq!(current_cat_counts, baseline_cat_counts);

        assert_eq!(current.cards.len(), 4);
        let current_card_counts: BTreeMap<DashboardCardKind, usize> =
            current.cards.iter().map(|c| (c.kind, c.count)).collect();
        assert_eq!(current_card_counts, baseline_card_counts);

        assert_eq!(current.resume, baseline.resume);
    }

    // Resume still restores the saved task context.
    let _resumed = model.resume_task().expect("resume context restored");
    assert_eq!(
        model.active_task(),
        Some(DashboardTask::ExploreRequirements)
    );
    assert_eq!(model.selected_id(), Some(some_id.as_str()));
    assert_eq!(model.search(), "OPS");
}

#[test]
fn req_0124_dashboard_focus_flow_offline_and_zero_workspace_writes() {
    let temp = tempfile::tempdir().expect("tempdir");
    copy_dir_recursive(&northline_dir(), temp.path());
    let before = snapshot_tree(temp.path());

    let mut model = ViewModel::open(&temp.path().join("tracewerk.toml"));
    assert_eq!(model.error(), None);
    let scans_after_open = model.metrics().workspace_scans;

    for focus in DashboardFocus::ALL {
        model.open_settings();
        while model.settings_focused_dashboard_focus() != focus {
            assert!(model.handle_shortcut(Shortcut::ArrowDown));
        }
        assert!(model.handle_shortcut(Shortcut::Enter));
        assert!(model.handle_shortcut(Shortcut::Esc));

        model.show_dashboard();
        model.set_focus(FocusTarget::Dashboard);
        model.set_focused_category(None);
        assert!(model.handle_shortcut(Shortcut::Enter));

        if focus == DashboardFocus::Architect {
            let _ = model.arch_links_next_page();
            let _ = model.arch_links_prev_page();
        } else if focus == DashboardFocus::QualityLead {
            model.violations_next_page();
            model.violations_prev_page();
        } else {
            let _ = model.category_next_page();
            let _ = model.category_prev_page();
        }
        model.show_dashboard();
        let first = model.dashboard().expect("dashboard").cards[0].kind;
        let _ = model.activate_dashboard_card(first);
    }

    assert_eq!(
        model.metrics().workspace_scans,
        scans_after_open,
        "dashboard focus flow must perform zero extra workspace scans"
    );
    let after = snapshot_tree(temp.path());
    assert_eq!(
        before, after,
        "dashboard focus flow must write 0 bytes to the workspace"
    );
}
