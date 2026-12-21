//! Accessible control names/states, primary-action limits, and header/rare-control
//! reachability (`REQ-0101`, `REQ-0103`, `REQ-0104`).

use crate::model::{FocusTarget, RevisionState, ViewModel, WorkspaceState};

/// UI region owning an accessible control (`REQ-0101`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlRegion {
    Header,
    Dashboard,
    Search,
    Tree,
    Graph,
    Inspector,
    DraftForm,
    Dialogs,
}

/// Requirement-specific badge state exposed alongside non-color text (`REQ-0101`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RequirementBadgeState {
    Draft,
    Stale,
    Missing,
}

/// Accessible state of one interactive control or graph node (`REQ-0101`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControlState {
    pub enabled: bool,
    pub selected: bool,
    pub expanded: Option<bool>,
    pub focused: bool,
    pub requirement_state: Option<RequirementBadgeState>,
    pub non_color_indicator: String,
}

/// Accessible name and state for one interactive control (`REQ-0101`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessibleControl {
    pub id: String,
    pub name: String,
    pub region: ControlRegion,
    pub state: ControlState,
}

/// Logical view kinds checked for primary-action and reachability invariants (`REQ-0103`, `REQ-0104`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewKind {
    NoWorkspace,
    Dashboard,
    Tree,
    DraftForm,
    Diagnostics,
}

/// Metadata for a persistent header control (`REQ-0104`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeaderControl {
    pub id: &'static str,
    pub label: &'static str,
    pub visible: bool,
    pub enabled: bool,
    pub primary: bool,
}

/// Reachability descriptor for a rare control (`REQ-0104`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RareControlPath {
    pub id: &'static str,
    pub label: &'static str,
    pub activations: u8,
    pub hidden_until_needed: bool,
}

impl ViewModel {
    /// Whether the rare draft actions (such as Discard) are currently revealed (`REQ-0104`).
    pub fn draft_more_open(&self) -> bool {
        self.draft_more_open
    }

    /// Toggles visibility of rare draft actions such as Discard (`REQ-0104`).
    pub fn toggle_draft_more(&mut self) {
        self.draft_more_open = !self.draft_more_open;
    }

    /// Returns accessible names and non-color states for all active controls (`REQ-0101`).
    pub fn accessible_controls(&self) -> Vec<AccessibleControl> {
        let mut out = Vec::new();
        for hc in self.header_controls() {
            out.push(AccessibleControl {
                id: hc.id.to_string(),
                name: hc.label.to_string(),
                region: ControlRegion::Header,
                state: ControlState {
                    enabled: hc.enabled,
                    selected: false,
                    expanded: None,
                    focused: match hc.id {
                        "open" => self.focus() == FocusTarget::Open,
                        "reload" => self.focus() == FocusTarget::Reload,
                        "search" => self.focus() == FocusTarget::Search,
                        _ => false,
                    },
                    requirement_state: None,
                    non_color_indicator: if hc.enabled { "enabled" } else { "disabled" }.into(),
                },
            });
        }

        if self.dashboard_shown()
            && let Some(dash) = self.dashboard()
        {
            for entry in dash.categories {
                out.push(AccessibleControl {
                    id: format!("category-{}", entry.category.key()),
                    name: format!("{} ({})", entry.label, entry.count),
                    region: ControlRegion::Dashboard,
                    state: ControlState {
                        enabled: true,
                        selected: self.active_category() == Some(entry.category),
                        expanded: Some(self.active_category() == Some(entry.category)),
                        focused: self.focus() == FocusTarget::Dashboard
                            && self.focused_category() == Some(entry.category),
                        requirement_state: None,
                        non_color_indicator: format!("{} items", entry.count),
                    },
                });
            }
            for task in dash.tasks {
                out.push(AccessibleControl {
                    id: format!("task-{}", task.task.key()),
                    name: task.label.to_string(),
                    region: ControlRegion::Dashboard,
                    state: ControlState {
                        enabled: true,
                        selected: false,
                        expanded: None,
                        focused: false,
                        requirement_state: None,
                        non_color_indicator: "action".into(),
                    },
                });
            }
        }

        let tree_rows = if self.dashboard_shown() {
            Vec::new()
        } else {
            self.viewport_rows()
        };
        for row in tree_rows {
            let rev_state = self
                .drafts()
                .iter()
                .find(|d| d.id == row.id)
                .and_then(|d| d.revision_state);
            let req_state = if row.is_draft {
                Some(RequirementBadgeState::Draft)
            } else if rev_state == Some(RevisionState::Stale) {
                Some(RequirementBadgeState::Stale)
            } else if rev_state == Some(RevisionState::Missing)
                || row.verification_state == "unverified"
            {
                Some(RequirementBadgeState::Missing)
            } else {
                None
            };
            let indicator = match req_state {
                Some(RequirementBadgeState::Draft) => "Draft".to_string(),
                Some(RequirementBadgeState::Stale) => "Stale".to_string(),
                Some(RequirementBadgeState::Missing) => "Missing".to_string(),
                None => row.verification_state.clone(),
            };
            out.push(AccessibleControl {
                id: row.id.clone(),
                name: format!("{} {}", row.id, row.title),
                region: ControlRegion::Tree,
                state: ControlState {
                    enabled: true,
                    selected: self.selected_id() == Some(row.id.as_str()),
                    expanded: row.has_children.then_some(!self.is_collapsed(&row.id)),
                    focused: self.focus() == FocusTarget::Tree
                        && self.focused_tree_row() == Some(row.id.as_str()),
                    requirement_state: req_state,
                    non_color_indicator: indicator,
                },
            });
        }

        if let Some(graph) = self.graph() {
            for node in graph.nodes {
                let is_center = node.id == graph.center;
                let rev_state = self
                    .drafts()
                    .iter()
                    .find(|d| d.id == node.id)
                    .and_then(|d| d.revision_state);
                let req_state = if rev_state == Some(RevisionState::Stale) {
                    Some(RequirementBadgeState::Stale)
                } else if rev_state == Some(RevisionState::Missing) {
                    Some(RequirementBadgeState::Missing)
                } else {
                    None
                };
                out.push(AccessibleControl {
                    id: node.id.clone(),
                    name: node.label.clone(),
                    region: ControlRegion::Graph,
                    state: ControlState {
                        enabled: !is_center,
                        selected: self.selected_graph_link().map_or(is_center, |link| {
                            link.kind == node.kind && link.id == node.id
                        }),
                        expanded: None,
                        focused: self.graph_node_has_focus_ring(&node.id),
                        requirement_state: req_state,
                        non_color_indicator: if is_center { "selected" } else { "neighbor" }.into(),
                    },
                });
            }
        }

        if let Some(insp) = self.inspector() {
            out.push(AccessibleControl {
                id: format!("inspector-{}", insp.id),
                name: format!("Inspector: {}", insp.title),
                region: ControlRegion::Inspector,
                state: ControlState {
                    enabled: true,
                    selected: true,
                    expanded: None,
                    focused: self.focus() == FocusTarget::Inspector,
                    requirement_state: insp.is_draft.then_some(RequirementBadgeState::Draft),
                    non_color_indicator: insp.verification_state,
                },
            });
            out.push(AccessibleControl {
                id: "inspector-copy-id".into(),
                name: "Copy ID".into(),
                region: ControlRegion::Inspector,
                state: ControlState {
                    enabled: true,
                    selected: false,
                    expanded: None,
                    focused: false,
                    requirement_state: None,
                    non_color_indicator: "enabled".into(),
                },
            });
            for &role in self.copy_link_roles() {
                let (id, label) = match role {
                    tracewerk_core::LinkRole::Ref => ("inspector-copy-link-ref", "REF"),
                    tracewerk_core::LinkRole::Arch => ("inspector-copy-link-arch", "ARCH"),
                    tracewerk_core::LinkRole::Impl => ("inspector-copy-link-impl", "IMPL"),
                    tracewerk_core::LinkRole::Ver => ("inspector-copy-link-ver", "VER"),
                    tracewerk_core::LinkRole::Def => ("inspector-copy-link-def", "DEF"),
                };
                out.push(AccessibleControl {
                    id: id.into(),
                    name: format!("Copy link {label}"),
                    region: ControlRegion::Inspector,
                    state: ControlState {
                        enabled: true,
                        selected: false,
                        expanded: None,
                        focused: false,
                        requirement_state: None,
                        non_color_indicator: "enabled".into(),
                    },
                });
            }
        }

        if let Some(draft) = self.active_draft() {
            out.push(AccessibleControl {
                id: draft.id.clone(),
                name: format!("Draft {}", draft.id),
                region: ControlRegion::DraftForm,
                state: ControlState {
                    enabled: true,
                    selected: self.selected_id() == Some(draft.id.as_str()),
                    expanded: None,
                    focused: self.is_draft_focused(),
                    requirement_state: Some(RequirementBadgeState::Draft),
                    non_color_indicator: "Draft".into(),
                },
            });
            out.push(AccessibleControl {
                id: "draft-title".into(),
                name: "Draft title".into(),
                region: ControlRegion::DraftForm,
                state: ControlState {
                    enabled: true,
                    selected: false,
                    expanded: None,
                    focused: self.focus() == FocusTarget::DraftTitle,
                    requirement_state: Some(RequirementBadgeState::Draft),
                    non_color_indicator: "editable".into(),
                },
            });
            out.push(AccessibleControl {
                id: "draft-description".into(),
                name: "Draft description".into(),
                region: ControlRegion::DraftForm,
                state: ControlState {
                    enabled: true,
                    selected: false,
                    expanded: None,
                    focused: self.focus() == FocusTarget::DraftDescription,
                    requirement_state: Some(RequirementBadgeState::Draft),
                    non_color_indicator: "editable".into(),
                },
            });
            if let Some(form) = self.draft_form() {
                let is_revision = form.id_read_only;
                let can_copy_def = form.copy_definition_blocked_reason.is_none();
                let copy_def_label = if is_revision {
                    "Copy definition"
                } else {
                    "Copy Snippet"
                };
                for (id, name, enabled) in [
                    ("draft-copy-id", "Copy ID", form.can_copy_id),
                    ("draft-copy-definition", copy_def_label, can_copy_def),
                    ("draft-undo", "Undo", form.can_undo),
                    ("draft-redo", "Redo", form.can_redo),
                ] {
                    out.push(AccessibleControl {
                        id: id.into(),
                        name: name.into(),
                        region: ControlRegion::DraftForm,
                        state: ControlState {
                            enabled,
                            selected: false,
                            expanded: None,
                            focused: false,
                            requirement_state: Some(RequirementBadgeState::Draft),
                            non_color_indicator: if enabled { "enabled" } else { "disabled" }
                                .into(),
                        },
                    });
                }
                if !is_revision {
                    out.push(AccessibleControl {
                        id: "draft-copy-and-close".into(),
                        name: "Copy & Close".into(),
                        region: ControlRegion::DraftForm,
                        state: ControlState {
                            enabled: can_copy_def,
                            selected: false,
                            expanded: None,
                            focused: false,
                            requirement_state: Some(RequirementBadgeState::Draft),
                            non_color_indicator: if can_copy_def { "enabled" } else { "disabled" }
                                .into(),
                        },
                    });
                }
                out.push(AccessibleControl {
                    id: "draft-more".into(),
                    name: "More draft actions".into(),
                    region: ControlRegion::DraftForm,
                    state: ControlState {
                        enabled: true,
                        selected: false,
                        expanded: Some(self.draft_more_open),
                        focused: false,
                        requirement_state: Some(RequirementBadgeState::Draft),
                        non_color_indicator: if self.draft_more_open {
                            "expanded"
                        } else {
                            "collapsed"
                        }
                        .into(),
                    },
                });
                if self.draft_more_open {
                    out.push(AccessibleControl {
                        id: "draft-discard".into(),
                        name: "Discard".into(),
                        region: ControlRegion::DraftForm,
                        state: ControlState {
                            enabled: true,
                            selected: false,
                            expanded: None,
                            focused: false,
                            requirement_state: Some(RequirementBadgeState::Draft),
                            non_color_indicator: "enabled".into(),
                        },
                    });
                }
            }
        }

        out
    }

    /// Returns the primary actions for `view` (at most 1 per view), derived from header
    /// control definitions and the view body primary action (`REQ-0103`).
    pub fn primary_actions_for_view(&self, view: ViewKind) -> Vec<&'static str> {
        let mut primaries: Vec<&'static str> = self
            .header_controls()
            .into_iter()
            .filter(|c| c.primary)
            .map(|c| c.label)
            .collect();
        let body_primary = match view {
            ViewKind::NoWorkspace => Some("Open"),
            ViewKind::Dashboard => Some("Explore requirements"),
            ViewKind::Tree => Some("New ID"),
            ViewKind::DraftForm => Some("Copy Definition"),
            ViewKind::Diagnostics => Some("Retry"),
        };
        if let Some(label) = body_primary {
            primaries.push(label);
        }
        primaries
    }

    /// Returns the persistent header controls across all 4 layout modes (`REQ-0104`).
    pub fn header_controls(&self) -> Vec<HeaderControl> {
        let ready = self.workspace_state() == WorkspaceState::Ready;
        vec![
            HeaderControl {
                id: "open",
                label: "Open",
                visible: true,
                enabled: self.can_open(),
                primary: false,
            },
            HeaderControl {
                id: "dashboard",
                label: "Dashboard",
                visible: true,
                enabled: true,
                primary: false,
            },
            HeaderControl {
                id: "search",
                label: "Search",
                visible: true,
                enabled: ready,
                primary: false,
            },
            HeaderControl {
                id: "new-id",
                label: "New ID",
                visible: true,
                enabled: ready,
                primary: false,
            },
            HeaderControl {
                id: "reload",
                label: "Reload",
                visible: true,
                enabled: self.can_reload(),
                primary: false,
            },
        ]
    }

    /// Returns rare controls reachable from `view` in at most 2 activations (`REQ-0104`).
    pub fn rare_controls_from(&self, view: ViewKind) -> Vec<RareControlPath> {
        let mut paths = vec![
            RareControlPath {
                id: "settings",
                label: "Settings",
                activations: 2,
                hidden_until_needed: true,
            },
            RareControlPath {
                id: "theme-light",
                label: "Theme: Light",
                activations: 2,
                hidden_until_needed: true,
            },
            RareControlPath {
                id: "theme-dark",
                label: "Theme: Dark",
                activations: 2,
                hidden_until_needed: true,
            },
            RareControlPath {
                id: "shortcuts",
                label: "Keyboard Shortcuts",
                activations: 2,
                hidden_until_needed: true,
            },
            RareControlPath {
                id: "about",
                label: "About Tracewerk",
                activations: 2,
                hidden_until_needed: true,
            },
            RareControlPath {
                id: "close-workspace",
                label: "Close Workspace",
                activations: 2,
                hidden_until_needed: true,
            },
        ];
        if matches!(view, ViewKind::Tree | ViewKind::DraftForm) {
            paths.push(RareControlPath {
                id: "copy-id",
                label: "Copy ID",
                activations: 1,
                hidden_until_needed: true,
            });
            paths.push(RareControlPath {
                id: "copy-definition",
                label: "Copy Definition",
                activations: 1,
                hidden_until_needed: true,
            });
        }
        if view == ViewKind::DraftForm {
            paths.push(RareControlPath {
                id: "discard-draft",
                label: "Discard",
                activations: 2,
                hidden_until_needed: true,
            });
        }
        paths
    }
}
