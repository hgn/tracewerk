//! REQ-0086, REQ-0101, REQ-0102, REQ-0103, REQ-0104, REQ-0111:
//! Keyboard/pointer navigation, accessible control names/states, primary action limits,
//! header & rare-control reachability, and exact graph node hit-testing.

use std::collections::HashSet;
use std::fs;

use super::draft_tests::market_bell_workspace;
use super::revision_state_tests::temp_market_bell;
use super::*;
use crate::layout::{LayoutMode, SUPPORTED_DISPLAYS};

fn find_four_neighbor_req(model: &ViewModel) -> String {
    model
        .requirements()
        .iter()
        .find(|r| r.parent_ids.len() + r.child_ids.len() == 4)
        .map(|r| r.id.clone())
        .expect("Market Bell should have a requirement with 4 neighbors")
}

#[test]
fn req_0086_tab_shift_tab_enter_and_three_esc_presses() {
    let manifest = market_bell_workspace().join("tracewerk.toml");
    let mut model = ViewModel::open(&manifest);
    model.set_layout_mode(LayoutMode::Wide);

    // 1. On dashboard: only Dashboard and Search are visible/enabled (no tree/graph/inspector/draft).
    assert!(model.dashboard_shown());
    let order = model.focus_order();
    assert_eq!(order, vec![FocusTarget::Dashboard, FocusTarget::Search]);

    model.set_focus(FocusTarget::Dashboard);
    assert!(model.handle_shortcut(Shortcut::Tab));
    assert_eq!(model.focus(), FocusTarget::Search);
    assert!(model.handle_shortcut(Shortcut::Tab));
    assert_eq!(model.focus(), FocusTarget::Dashboard);

    // Shift+Tab cycles backward.
    assert!(model.handle_shortcut(Shortcut::ShiftTab));
    assert_eq!(model.focus(), FocusTarget::Search);
    assert!(model.handle_shortcut(Shortcut::ShiftTab));
    assert_eq!(model.focus(), FocusTarget::Dashboard);

    // Enter on a focused category opens its drilldown list.
    model.set_focused_category(Some(HealthCategory::Uncovered));
    assert!(model.handle_shortcut(Shortcut::Enter));
    assert!(model.category_drilldown().is_some());

    // 2. Tree + Graph + Inspector + Draft: full canonical order.
    let req_id = find_four_neighbor_req(&model);
    model.select(&req_id);
    let _ = model.revise_selected();
    assert!(!model.dashboard_shown());
    assert_eq!(
        model.focus_order(),
        vec![
            FocusTarget::Search,
            FocusTarget::Tree,
            FocusTarget::Graph,
            FocusTarget::Inspector,
            FocusTarget::DraftTitle,
            FocusTarget::DraftDescription,
        ]
    );

    // Compact mode hides Tree (explorer) and Inspector, so Tab skips them.
    model.set_layout_mode(LayoutMode::Compact);
    let compact_order = model.focus_order();
    assert!(!compact_order.contains(&FocusTarget::Tree));
    assert!(!compact_order.contains(&FocusTarget::Inspector));

    // Restore Wide mode and verify Enter on a focused tree row selects it.
    model.set_layout_mode(LayoutMode::Wide);
    let other_id = model
        .visible_rows()
        .iter()
        .find(|r| r.id != req_id)
        .expect("another row")
        .id
        .clone();
    model.set_focus(FocusTarget::Tree);
    model.set_focused_tree_row(Some(other_id.clone()));
    assert!(model.handle_shortcut(Shortcut::Enter));
    assert_eq!(model.selected_id(), Some(other_id.as_str()));

    // 3. Three Esc presses: close message/dialog -> clear search -> focus tree, draft kept.
    let draft_count_before = model.drafts().len();
    assert_eq!(draft_count_before, 1);
    model.open_settings();
    model.set_search("pickup");
    model.set_focus(FocusTarget::DraftTitle);

    model.handle_shortcut(Shortcut::Esc);
    assert!(!model.settings_open());
    assert_eq!(model.search(), "pickup");

    model.handle_shortcut(Shortcut::Esc);
    assert!(model.search().is_empty());

    model.handle_shortcut(Shortcut::Esc);
    assert_eq!(model.focus(), FocusTarget::Tree);
    assert_eq!(model.drafts().len(), draft_count_before);
}

#[test]
fn req_0101_every_control_named_with_non_color_state() {
    let (_dir, ws) = temp_market_bell();
    let manifest = ws.join("tracewerk.toml");
    let mut model = ViewModel::open(&manifest);
    model.set_layout_mode(LayoutMode::Wide);

    // Dashboard controls
    let dash_controls = model.accessible_controls();
    assert!(!dash_controls.is_empty());
    assert_eq!(
        dash_controls
            .iter()
            .filter(|c| c.name.trim().is_empty())
            .count(),
        0
    );

    // Tree, Graph, Inspector on Market Bell
    let req_id = find_four_neighbor_req(&model);
    model.select(&req_id);
    let controls = model.accessible_controls();
    assert_eq!(
        controls.iter().filter(|c| c.name.trim().is_empty()).count(),
        0
    );
    assert!(controls.iter().any(|c| c.region == ControlRegion::Tree));
    assert!(controls.iter().any(|c| c.region == ControlRegion::Graph));
    assert!(
        controls
            .iter()
            .any(|c| c.region == ControlRegion::Inspector)
    );
    assert!(controls.iter().any(|c| c.state.selected));

    // Draft form shows Draft badge state
    let draft_id = model.new_id().expect("new id").id.clone();
    let draft_controls = model.accessible_controls();
    assert_eq!(
        draft_controls
            .iter()
            .filter(|c| c.name.trim().is_empty())
            .count(),
        0
    );
    assert!(draft_controls.iter().any(|c| {
        c.id == draft_id
            && c.state.requirement_state == Some(RequirementBadgeState::Draft)
            && !c.state.non_color_indicator.is_empty()
    }));

    // Stale revision shows Stale badge state
    let orig_title = model
        .requirements()
        .iter()
        .find(|r| r.id == req_id)
        .expect("req")
        .title
        .clone();
    model.select(&req_id);
    let source_rel = model
        .revise_selected()
        .expect("revise")
        .revision_base()
        .expect("base")
        .file
        .clone();
    let source_path = ws.join(&source_rel);
    let orig_text = fs::read_to_string(&source_path).expect("read source");
    let changed = orig_text.replacen(&orig_title, "Changed title on disk", 1);
    fs::write(&source_path, changed).expect("write changed");
    model.reload();

    let stale_controls = model.accessible_controls();
    assert!(stale_controls.iter().any(|c| {
        c.id == req_id
            && c.state.requirement_state == Some(RequirementBadgeState::Stale)
            && !c.state.non_color_indicator.is_empty()
    }));
}

#[test]
fn req_0102_graph_arrow_keys_and_enter_match_click() {
    let manifest = market_bell_workspace().join("tracewerk.toml");
    let mut key_model = ViewModel::open(&manifest);
    let mut click_model = ViewModel::open(&manifest);

    let req_id = find_four_neighbor_req(&key_model);
    key_model.select(&req_id);
    click_model.select(&req_id);

    let parent_id = key_model
        .selected_requirement()
        .expect("selected")
        .parent_ids[0]
        .clone();
    let expected_neighbors: HashSet<String> = key_model
        .graph()
        .expect("graph")
        .nodes
        .into_iter()
        .filter(|n| n.kind == GraphNodeKind::Requirement && n.id != req_id)
        .map(|n| n.id)
        .collect();
    assert_eq!(expected_neighbors.len(), 4);

    // Arrow keys reach all neighbors of the selected requirement and show focus ring.
    key_model.set_focus(FocusTarget::Graph);
    let mut visited = HashSet::new();
    for dir in [
        Shortcut::ArrowUp,
        Shortcut::ArrowDown,
        Shortcut::ArrowLeft,
        Shortcut::ArrowRight,
    ] {
        for _ in 0..expected_neighbors.len() + 2 {
            assert!(key_model.handle_shortcut(dir));
            if let Some(focused) = key_model.focused_graph_node() {
                assert!(key_model.graph_node_has_focus_ring(focused));
                if expected_neighbors.contains(focused) {
                    visited.insert(focused.to_string());
                }
            }
        }
    }
    assert_eq!(visited, expected_neighbors);

    // Search hides parent (REQ-0059), then Enter on parent matches click on parent.
    let child_title = key_model
        .selected_requirement()
        .expect("selected")
        .title
        .clone();
    key_model.set_search(&child_title);
    click_model.set_search(&child_title);

    // Focus the parent via arrow keys, then press Enter.
    key_model.set_focus(FocusTarget::Graph);
    let mut found_parent = false;
    for _ in 0..8 {
        if key_model.focused_graph_node() == Some(parent_id.as_str()) {
            found_parent = true;
            break;
        }
        key_model.handle_shortcut(Shortcut::ArrowUp);
    }
    assert!(found_parent, "arrow keys must reach parent node");
    assert!(key_model.handle_shortcut(Shortcut::Enter));

    // Click the same parent node in click_model.
    let layout = click_model.graph_layout(2560.0, 1600.0).expect("layout");
    let parent_box = layout
        .nodes
        .iter()
        .find(|n| n.id == parent_id)
        .expect("parent box");
    let (cx, cy) = parent_box.rect.center();
    assert_eq!(
        click_model.click_graph_at(2560.0, 1600.0, cx, cy),
        Some(parent_id.clone())
    );

    assert_eq!(key_model.selected_id(), click_model.selected_id());
    assert_eq!(key_model.search(), click_model.search());
    assert!(key_model.search().is_empty());
    assert_eq!(key_model.graph(), click_model.graph());
    assert_eq!(key_model.inspector(), click_model.inspector());
}

#[test]
fn req_0103_at_most_one_primary_action_per_view() {
    let manifest = market_bell_workspace().join("tracewerk.toml");
    let mut model = ViewModel::open(&manifest);
    let req_id = find_four_neighbor_req(&model);
    model.select(&req_id);

    let views = [
        ViewKind::NoWorkspace,
        ViewKind::Dashboard,
        ViewKind::Tree,
        ViewKind::DraftForm,
        ViewKind::Diagnostics,
    ];
    let mut two_or_more = 0;
    for view in views {
        let primaries = model.primary_actions_for_view(view);
        if primaries.len() >= 2 {
            two_or_more += 1;
        }
        assert!(
            primaries.len() <= 1,
            "view {view:?} has {} primary actions: {primaries:?}",
            primaries.len()
        );
    }
    assert_eq!(two_or_more, 0);
}

#[test]
fn req_0104_header_controls_and_rare_control_reachability() {
    let manifest = market_bell_workspace().join("tracewerk.toml");
    let mut model = ViewModel::open(&manifest);
    let req_id = find_four_neighbor_req(&model);
    model.select(&req_id);

    for mode in [
        LayoutMode::Compact,
        LayoutMode::TwoPane,
        LayoutMode::ThreePane,
        LayoutMode::Wide,
    ] {
        model.set_layout_mode(mode);
        let header = model.header_controls();
        for expected in ["Dashboard", "Search", "New ID", "Reload"] {
            let ctrl = header
                .iter()
                .find(|c| c.label == expected)
                .unwrap_or_else(|| panic!("missing header control {expected} in {mode:?}"));
            assert!(ctrl.visible, "{expected} must be visible in {mode:?}");
            assert!(
                ctrl.enabled,
                "{expected} must be enabled in Ready state in {mode:?}"
            );
        }
    }

    for view in [ViewKind::Dashboard, ViewKind::Tree, ViewKind::DraftForm] {
        let rare = model.rare_controls_from(view);
        assert!(!rare.is_empty());
        for path in rare {
            assert!(
                path.activations <= 2,
                "rare control {} from {view:?} took {} activations",
                path.label,
                path.activations
            );
        }
    }
}

#[test]
fn req_0111_graph_node_hit_test_exact_bounds_at_three_resolutions() {
    let manifest = market_bell_workspace().join("tracewerk.toml");
    let mut model = ViewModel::open(&manifest);
    let req_id = find_four_neighbor_req(&model);
    model.select(&req_id);

    let expected_nodes = model.graph().expect("graph").nodes.len();
    assert!(
        expected_nodes >= 5,
        "expected at least center + 4 neighbors"
    );

    for display in SUPPORTED_DISPLAYS {
        let (w, h) = display.logical_size();
        let layout = model.graph_layout(w, h).expect("graph layout");
        assert_eq!(
            layout.nodes.len(),
            expected_nodes,
            "expected all {expected_nodes} nodes at {}x{}",
            display.physical_width,
            display.physical_height
        );

        for node in &layout.nodes {
            let r = node.rect;
            let (cx, cy) = r.center();
            assert_eq!(
                model.hit_test_graph_at(w, h, cx, cy).as_deref(),
                Some(node.id.as_str()),
                "center miss for {} at {}x{}",
                node.id,
                display.physical_width,
                display.physical_height
            );

            let inside_corners = [
                (r.x, r.y),
                (r.x + r.width - 1.0, r.y),
                (r.x, r.y + r.height - 1.0),
                (r.x + r.width - 1.0, r.y + r.height - 1.0),
            ];
            for (ix, iy) in inside_corners {
                assert_eq!(
                    model.hit_test_graph_at(w, h, ix, iy).as_deref(),
                    Some(node.id.as_str()),
                    "inside corner ({ix}, {iy}) miss for {}",
                    node.id
                );
            }

            let outside_points = [
                (r.x - 1.0, cy),
                (r.x + r.width + 1.0, cy),
                (cx, r.y - 1.0),
                (cx, r.y + r.height + 1.0),
            ];
            for (ox, oy) in outside_points {
                assert_eq!(
                    model.hit_test_graph_at(w, h, ox, oy),
                    None,
                    "outside point ({ox}, {oy}) hit a node near {}",
                    node.id
                );
            }
        }
    }
}

#[test]
fn graph_linked_node_click_and_enter_select_in_inspector() {
    let manifest = market_bell_workspace().join("tracewerk.toml");
    let mut key_model = ViewModel::open(&manifest);
    let mut click_model = ViewModel::open(&manifest);

    let req_id = key_model
        .requirements()
        .iter()
        .find(|r| {
            !r.arch_links.is_empty() || !r.impl_links.is_empty() || !r.ver_static_links.is_empty()
        })
        .expect("requirement with linked nodes")
        .id
        .clone();
    key_model.select(&req_id);
    click_model.select(&req_id);

    let link_node = key_model
        .graph()
        .expect("graph")
        .nodes
        .into_iter()
        .find(|n| n.kind != GraphNodeKind::Requirement)
        .expect("linked node");

    key_model.set_focus(FocusTarget::Graph);
    let mut found = false;
    for _ in 0..20 {
        if key_model.focused_graph_node() == Some(link_node.id.as_str()) {
            found = true;
            break;
        }
        key_model.handle_shortcut(Shortcut::ArrowDown);
    }
    assert!(found, "arrow keys must reach linked node {}", link_node.id);
    assert!(key_model.handle_shortcut(Shortcut::Enter));

    let layout = click_model.graph_layout(2560.0, 1600.0).expect("layout");
    let link_box = layout
        .nodes
        .iter()
        .find(|n| n.id == link_node.id)
        .expect("linked node box");
    let (cx, cy) = link_box.rect.center();
    assert_eq!(
        click_model.click_graph_at(2560.0, 1600.0, cx, cy),
        Some(link_node.id.clone())
    );

    assert_eq!(key_model.selected_id(), click_model.selected_id());
    assert_eq!(key_model.graph(), click_model.graph());
    assert_eq!(key_model.inspector(), click_model.inspector());
    let insp = key_model.inspector().expect("linked node inspector");
    assert_eq!(insp.id, link_node.id);
    assert!(!insp.locations.is_empty());
    assert_eq!(
        format!("{}:{}", insp.locations[0].file, insp.locations[0].line),
        link_node.id
    );
}

#[test]
fn graph_center_node_click_and_enter_return_to_requirement_inspector() {
    let manifest = market_bell_workspace().join("tracewerk.toml");
    let mut key_model = ViewModel::open(&manifest);
    let mut click_model = ViewModel::open(&manifest);

    let req_id = key_model
        .requirements()
        .iter()
        .find(|r| {
            !r.arch_links.is_empty() || !r.impl_links.is_empty() || !r.ver_static_links.is_empty()
        })
        .expect("requirement with linked nodes")
        .id
        .clone();
    key_model.select(&req_id);
    click_model.select(&req_id);

    let link_node = key_model
        .graph()
        .expect("graph")
        .nodes
        .into_iter()
        .find(|n| n.kind != GraphNodeKind::Requirement)
        .expect("linked node");

    key_model.activate_graph_node(&link_node.id);
    click_model.activate_graph_node(&link_node.id);
    assert!(key_model.selected_graph_link().is_some());
    assert!(click_model.selected_graph_link().is_some());

    key_model.set_focus(FocusTarget::Graph);
    let mut found_center = false;
    for _ in 0..20 {
        if key_model.focused_graph_node() == Some(req_id.as_str()) {
            found_center = true;
            break;
        }
        key_model.handle_shortcut(Shortcut::ArrowUp);
    }
    assert!(found_center, "arrow keys must reach center node {req_id}");
    assert!(key_model.handle_shortcut(Shortcut::Enter));

    let layout = click_model.graph_layout(2560.0, 1600.0).expect("layout");
    let center_box = layout
        .nodes
        .iter()
        .find(|n| n.id == req_id)
        .expect("center node box");
    let (cx, cy) = center_box.rect.center();
    assert_eq!(
        click_model.click_graph_at(2560.0, 1600.0, cx, cy),
        Some(req_id.clone())
    );

    assert!(key_model.selected_graph_link().is_none());
    assert!(click_model.selected_graph_link().is_none());
    assert_eq!(key_model.selected_id(), Some(req_id.as_str()));
    assert_eq!(click_model.selected_id(), Some(req_id.as_str()));
    assert_eq!(key_model.inspector(), click_model.inspector());
    assert_eq!(
        key_model.inspector().expect("requirement inspector").id,
        req_id
    );
}

#[test]
fn req_0158_right_and_enter_select_the_sibling_like_a_click() {
    let manifest = market_bell_workspace().join("tracewerk.toml");
    let mut key_model = ViewModel::open(&manifest);
    let mut click_model = ViewModel::open(&manifest);
    let start = key_model
        .requirements()
        .iter()
        .find(|r| r.title == "Show a pickup deadline")
        .expect("deadline requirement")
        .clone();
    let row = key_model
        .requirement_by_id(&start.parent_ids[0])
        .expect("parent")
        .child_ids
        .clone();
    let ix = row.iter().position(|id| *id == start.id).expect("in row");
    assert!(
        ix + 1 < row.len(),
        "the deadline card has a sibling to its right"
    );
    let sibling = row[ix + 1].clone();

    key_model.select(&start.id);
    key_model.set_focus(FocusTarget::Graph);
    key_model.handle_shortcut(Shortcut::ArrowRight);
    assert_eq!(key_model.focused_graph_node(), Some(sibling.as_str()));
    key_model.handle_shortcut(Shortcut::Enter);

    click_model.select(&start.id);
    click_model.select(&sibling);
    assert_eq!(key_model.selected_id(), click_model.selected_id());
    assert_eq!(key_model.selected_id(), Some(sibling.as_str()));

    // Past the last sibling the focus stays put, and Enter selects that last card.
    let last = row.last().expect("row").clone();
    let mut edge_model = ViewModel::open(&manifest);
    edge_model.select(&start.id);
    edge_model.set_focus(FocusTarget::Graph);
    for _ in 0..=row.len() {
        edge_model.handle_shortcut(Shortcut::ArrowRight);
    }
    assert_eq!(edge_model.focused_graph_node(), Some(last.as_str()));
    edge_model.handle_shortcut(Shortcut::Enter);
    assert_eq!(edge_model.selected_id(), Some(last.as_str()));
}

#[test]
fn req_0086_tab_sets_actionable_category_and_tree_row_without_manual_seeding() {
    let manifest = market_bell_workspace().join("tracewerk.toml");
    let mut model = ViewModel::open(&manifest);
    assert!(model.dashboard_shown());

    // Tab from Search to Dashboard must focus a real category so Enter opens its list.
    model.set_focus(FocusTarget::Search);
    assert!(model.handle_shortcut(Shortcut::Tab));
    assert_eq!(model.focus(), FocusTarget::Dashboard);
    assert!(
        model.focused_category().is_some(),
        "Tab onto Dashboard must select a focused category"
    );
    assert!(model.handle_shortcut(Shortcut::Enter));
    assert!(
        model.active_category().is_some() || model.category_drilldown().is_some(),
        "Enter on Dashboard after Tab must open a category list"
    );

    // Select a requirement and Tab onto Tree; focused_tree_row must be populated.
    let req_id = find_four_neighbor_req(&model);
    model.select(&req_id);
    model.resize(1920.0, 1080.0);
    model.set_focus(FocusTarget::Search);
    assert!(model.handle_shortcut(Shortcut::Tab));
    assert_eq!(model.focus(), FocusTarget::Tree);
    assert!(
        model.focused_tree_row().is_some(),
        "Tab onto Tree must select a focused tree row"
    );
}

#[test]
fn req_0086_resize_to_compact_excludes_hidden_tree_and_inspector_from_tab() {
    let manifest = market_bell_workspace().join("tracewerk.toml");
    let mut model = ViewModel::open(&manifest);
    let req_id = find_four_neighbor_req(&model);
    model.select(&req_id);

    model.resize(800.0, 600.0);
    assert_eq!(model.layout_mode(), LayoutMode::Compact);
    let order = model.focus_order();
    assert!(!order.contains(&FocusTarget::Tree));
    assert!(!order.contains(&FocusTarget::Inspector));

    model.set_focus(FocusTarget::Search);
    assert!(model.handle_shortcut(Shortcut::Tab));
    assert_ne!(model.focus(), FocusTarget::Tree);
}

#[test]
fn req_0101_inspector_and_draft_action_buttons_have_accessible_entries() {
    let manifest = market_bell_workspace().join("tracewerk.toml");
    let mut model = ViewModel::open(&manifest);
    let req_id = find_four_neighbor_req(&model);
    model.select(&req_id);

    let controls = model.accessible_controls();
    assert!(
        controls
            .iter()
            .any(|c| c.id == "inspector-copy-id" && c.region == ControlRegion::Inspector),
        "inspector Copy ID button must have its own accessible entry"
    );

    let _ = model.new_id();
    let draft_controls = model.accessible_controls();
    for expected_id in ["draft-copy-definition", "draft-discard"] {
        assert!(
            draft_controls
                .iter()
                .any(|c| c.id == expected_id && c.region == ControlRegion::DraftForm),
            "draft control {expected_id} must have its own accessible entry"
        );
    }
}

#[test]
fn req_0102_graph_arrow_uses_current_viewport_layout_size() {
    let manifest = market_bell_workspace().join("tracewerk.toml");
    let mut model = ViewModel::open(&manifest);
    let req_id = find_four_neighbor_req(&model);
    model.select(&req_id);
    model.resize(1920.0, 1080.0);
    model.set_focus(FocusTarget::Graph);

    // Ensure graph_layout at the active viewport size yields all expected nodes.
    let layout = model.graph_layout(1920.0, 1080.0).expect("layout");
    assert!(layout.nodes.len() >= 5);
    assert!(model.handle_shortcut(Shortcut::ArrowUp));
    let focused = model.focused_graph_node().expect("focused node");
    assert!(layout.nodes.iter().any(|n| n.id == focused));
}

#[test]
fn req_0103_no_workspace_header_does_not_duplicate_primary_open() {
    let model = ViewModel::empty();
    let header_primaries: Vec<_> = model
        .header_controls()
        .into_iter()
        .filter(|c| c.primary)
        .collect();
    let view_primaries = model.primary_actions_for_view(ViewKind::NoWorkspace);
    assert!(
        header_primaries.len() + view_primaries.len() <= 1,
        "no-workspace view must have at most 1 primary action across header ({header_primaries:?}) and body ({view_primaries:?})"
    );
}

#[test]
fn req_0104_discard_draft_is_hidden_behind_menu_within_two_activations() {
    let manifest = market_bell_workspace().join("tracewerk.toml");
    let mut model = ViewModel::open(&manifest);
    let _ = model.new_id();
    let rare = model.rare_controls_from(ViewKind::DraftForm);
    let discard = rare
        .iter()
        .find(|p| p.id == "discard-draft")
        .expect("discard-draft rare path");
    assert!(discard.hidden_until_needed);
    assert_eq!(discard.activations, 2);
}
