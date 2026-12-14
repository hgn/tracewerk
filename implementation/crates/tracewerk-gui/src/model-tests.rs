use super::*;

use std::path::Path;

const LABEL_ID: &str = "0EDC04B9D2F718AC";

fn market_bell() -> ViewModel {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/scenarios/small-startup-minimal/workspace/tracewerk.toml");
    let model = ViewModel::open(&path);
    assert_eq!(model.error(), None);
    model
}

#[test]
fn search_pickup_matches_titles() {
    let mut model = market_bell();
    model.set_search("pickup");
    let rows = model.visible_rows();
    assert!(!rows.is_empty());
    assert!(rows.iter().any(|r| r.title == "Print a pickup label"));
    assert!(
        rows.iter()
            .all(|r| r.title.to_lowercase().contains("pickup"))
    );
}

#[test]
fn search_lowercase_id_prefix_and_full_id() {
    let mut model = market_bell();
    model.set_search("0edc04");
    let rows = model.visible_rows();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, LABEL_ID);
    model.set_search(&LABEL_ID.to_lowercase());
    let rows = model.visible_rows();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, LABEL_ID);
}

#[test]
fn clearing_search_shows_all_rows() {
    let mut model = market_bell();
    model.set_search("pickup");
    model.set_search("");
    assert_eq!(model.visible_rows().len(), model.tree_rows().len());
    assert_eq!(model.visible_rows().len(), 5);
}

#[test]
fn select_gives_inspector_with_skipped_and_locations() {
    let mut model = market_bell();
    model.select(LABEL_ID);
    assert_eq!(model.selected_id(), Some(LABEL_ID));
    let inspector = model.inspector().expect("inspector");
    assert_eq!(inspector.id, LABEL_ID);
    assert_eq!(inspector.title, "Print a pickup label");
    assert_eq!(inspector.verification_state, "skipped");
    assert!(inspector.tests.iter().any(|t| t.outcome == "skipped"));
    let first = &inspector.locations[0];
    assert_eq!(first.kind, "definition");
    assert!(first.file.ends_with("counter.md"));
    assert!(first.line > 0);
    assert!(inspector.locations.iter().all(|l| !l.file.is_empty()));
}

#[test]
fn graph_follow_and_back() {
    let mut model = market_bell();
    model.select(LABEL_ID);
    model.set_search(LABEL_ID);
    let parent = model
        .selected_requirement()
        .expect("selected requirement")
        .parent_ids[0]
        .clone();
    let g = model.graph().expect("graph");
    assert!(g.nodes.iter().any(|n| n.id == parent));
    assert!(!model.can_back());
    model.follow(&parent);
    assert_eq!(model.search(), "");
    assert_eq!(model.selected_id(), Some(parent.as_str()));
    assert_eq!(model.graph().expect("graph").center, parent);
    model.back();
    assert_eq!(model.selected_id(), Some(LABEL_ID));
    assert_eq!(model.search(), LABEL_ID);
    assert!(!model.can_back());
}

#[test]
fn back_restores_search_that_shows_outgoing_requirement() {
    let mut model = market_bell();
    model.select(LABEL_ID);
    model.set_search("Show a pickup deadline");
    let next = model.visible_rows()[0].id.clone();
    assert_ne!(next, LABEL_ID);
    model.select(&next);
    model.back();
    assert_eq!(model.selected_id(), Some(LABEL_ID));
    assert!(model.visible_rows().iter().any(|r| r.id == LABEL_ID));
}

#[test]
fn unknown_id_clears_selection_and_inspector() {
    let mut model = market_bell();
    model.select(LABEL_ID);
    model.select("UNKNOWN");
    assert_eq!(model.selected_id(), None);
    assert!(model.inspector().is_none());
}

#[test]
fn overview_counts_equal_the_report_summary() {
    let model = market_bell();
    let overview = model.overview().expect("overview after open");
    assert_eq!(overview.total, model.total());
    assert_eq!(overview.covered, model.covered());
    let uncovered = model.summary().map(|s| s.uncovered);
    assert_eq!(Some(overview.uncovered), uncovered);
    let by_state: usize = overview.states.iter().map(|(_, n)| n).sum();
    assert_eq!(by_state, model.requirements().len());
    assert!(overview.states.iter().all(|(_, n)| *n > 0));
}

#[test]
fn overview_lists_attention_items_without_selecting() {
    let mut model = market_bell();
    let overview = model.overview().expect("overview");
    assert!(!overview.attention.is_empty());
    assert!(overview.attention.iter().all(|a| !a.covered
        || a.verification_state == "failed"
        || a.verification_state == "skipped"));
    assert_eq!(model.selected_id(), None);
    // Opening a requirement from the overview adds no history entry.
    let first = overview.attention[0].id.clone();
    model.select(&first);
    assert_eq!(model.selected_id(), Some(first.as_str()));
    assert!(!model.can_back());
}

#[test]
fn overview_is_none_without_a_report() {
    assert!(ViewModel::empty().overview().is_none());
}

#[test]
fn overview_action_keeps_selection_and_survives_reload() {
    let mut m = ViewModel::empty();
    assert!(!m.overview_shown());
    m.show_overview();
    assert!(m.overview_shown());
    m.reload();
    assert!(m.overview_shown());
    m.select("unknown");
    assert!(!m.overview_shown());
}
