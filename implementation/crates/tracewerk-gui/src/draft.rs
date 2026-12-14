//! Session-only requirement drafts, undo/redo, discard confirmation, and offline ID generation
//! (`REQ-0064`, `REQ-0065`, `REQ-0071`, `REQ-0072`, `REQ-0098`, `REQ-0099`, `REQ-0100`).

use tracewerk_core::DefinitionFields;
use tracewerk_core::DefinitionFormat;
use tracewerk_core::GeneratedId;
use tracewerk_core::LINK_ROLES;
use tracewerk_core::LinkRole;
use tracewerk_core::NewIdFormat;
use tracewerk_core::NewIdMode;
use tracewerk_core::PasteTarget;
use tracewerk_core::RevisionBase;
use tracewerk_core::TitleMatch;

use crate::model::revision::{RevisionSourceIssue, RevisionState, RevisionVersionView};

#[path = "draft-ops.rs"]
mod ops;

const MAX_COLLISION_RETRIES: usize = 64;
const MAX_DRAFT_HISTORY: usize = 256;

/// Non-color text label shown for every draft in the tree, inspector, and form (`REQ-0071`).
pub const DRAFT_LABEL: &str = "Draft";

/// Output syntax for a drafted requirement definition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DraftFormat {
    #[default]
    Markdown,
    Yaml,
}

impl DraftFormat {
    pub fn to_core(self) -> DefinitionFormat {
        match self {
            Self::Markdown => DefinitionFormat::Markdown,
            Self::Yaml => DefinitionFormat::Yaml,
        }
    }
}

/// Edit state of an in-memory draft.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DraftState {
    #[default]
    Clean,
    Dirty,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct DraftSnapshot {
    title: String,
    description: String,
    title_cursor: usize,
    description_cursor: usize,
}

fn clamp_cursor(text: &str, pos: usize) -> usize {
    let mut clamped = pos.min(text.len());
    while clamped > 0 && !text.is_char_boundary(clamped) {
        clamped -= 1;
    }
    clamped
}

/// Session-only requirement draft held in memory (`ADR-0011`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    pub id: String,
    pub role: LinkRole,
    pub title: String,
    pub description: String,
    pub title_cursor: usize,
    pub description_cursor: usize,
    pub format: DraftFormat,
    pub state: DraftState,
    base: Option<RevisionBase>,
    pub(super) revision_state: Option<RevisionState>,
    pub(super) workspace_version: Option<RevisionBase>,
    pub(super) revision_source_issue: Option<RevisionSourceIssue>,
    pub(super) reconciliation_required: bool,
    pub context_id: Option<String>,
    pub context_title: Option<String>,
    pub context_group: Option<String>,
    pub context_parent_ids: Vec<String>,
    pub mode: NewIdMode,
    pub new_id_format: NewIdFormat,
    pub category: Option<String>,
    pub parent_id: Option<String>,
    pub evidence_target_id: Option<String>,
    pub evidence_role: Option<LinkRole>,
    pub batch_count: usize,
    pub reserved_ids: Vec<String>,
    pub title_matches: Vec<TitleMatch>,
    pub paste_target: Option<PasteTarget>,
    undo_stack: Vec<DraftSnapshot>,
    redo_stack: Vec<DraftSnapshot>,
}

impl Draft {
    pub(super) fn from_revision(base: RevisionBase) -> Self {
        let title_cursor = base.title.len();
        let description_cursor = base.description.len();
        let new_id_format = match base.format {
            DefinitionFormat::Markdown => NewIdFormat::Markdown,
            DefinitionFormat::Yaml => NewIdFormat::Yaml,
        };
        let category = base.attributes.get("group").cloned();
        let parent_id = base.refines.first().cloned();
        Self {
            id: base.id.clone(),
            role: LinkRole::Def,
            title: base.title.clone(),
            description: base.description.clone(),
            title_cursor,
            description_cursor,
            format: match base.format {
                DefinitionFormat::Markdown => DraftFormat::Markdown,
                DefinitionFormat::Yaml => DraftFormat::Yaml,
            },
            state: DraftState::Clean,
            base: Some(base),
            revision_state: Some(RevisionState::Pending),
            workspace_version: None,
            revision_source_issue: None,
            reconciliation_required: false,
            context_id: None,
            context_title: None,
            context_group: None,
            context_parent_ids: Vec::new(),
            mode: NewIdMode::Requirement,
            new_id_format,
            category,
            parent_id,
            evidence_target_id: None,
            evidence_role: None,
            batch_count: 2,
            reserved_ids: Vec::new(),
            title_matches: Vec::new(),
            paste_target: None,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    pub fn revision_base(&self) -> Option<&RevisionBase> {
        self.base.as_ref()
    }

    pub(super) fn set_revision_base(&mut self, base: RevisionBase) {
        self.base = Some(base);
    }

    pub(super) fn render(&self) -> Result<String, String> {
        let format = self.format.to_core();
        let rendered = if let Some(base) = &self.base {
            base.render(&self.title, &self.description, format)
        } else {
            tracewerk_core::render_new_definition(
                &self.definition_fields(),
                format,
                self.category.as_deref(),
                self.parent_id.as_deref(),
            )
        };
        rendered.map_err(|err| err.to_string())
    }

    fn definition_fields(&self) -> DefinitionFields<'_> {
        DefinitionFields {
            id: &self.id,
            title: &self.title,
            description: &self.description,
        }
    }

    fn snapshot(&self) -> DraftSnapshot {
        DraftSnapshot {
            title: self.title.clone(),
            description: self.description.clone(),
            title_cursor: self.title_cursor,
            description_cursor: self.description_cursor,
        }
    }

    fn apply_snapshot(&mut self, snapshot: DraftSnapshot) {
        self.title = snapshot.title;
        self.description = snapshot.description;
        self.title_cursor = clamp_cursor(&self.title, snapshot.title_cursor);
        self.description_cursor = clamp_cursor(&self.description, snapshot.description_cursor);
    }

    fn push_undo(&mut self) {
        self.undo_stack.push(self.snapshot());
        if self.undo_stack.len() > MAX_DRAFT_HISTORY {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
        self.state = DraftState::Dirty;
    }

    pub(crate) fn has_edits_or_history(&self) -> bool {
        self.state == DraftState::Dirty
            || !self.undo_stack.is_empty()
            || !self.redo_stack.is_empty()
            || (self.base.is_none() && (!self.title.is_empty() || !self.description.is_empty()))
    }

    pub(in crate::model) fn is_revision(&self) -> bool {
        self.base.is_some()
    }

    pub(crate) fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub(crate) fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }
}

/// Port for system clipboard writes so tests can inject deterministic or failing clipboards.
pub trait Clipboard {
    fn write(&mut self, text: &str) -> Result<(), String>;
}

/// Roles offered by Copy link (`REQ-0096`). `DEF` is excluded.
pub const COPY_LINK_ROLES: [LinkRole; 4] = LINK_ROLES;

/// Headless view of the active draft form (`REQ-0065`, `REQ-0071`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DraftFormView {
    pub id: String,
    pub id_read_only: bool,
    pub source_file: Option<String>,
    pub title: String,
    pub description: String,
    pub format: DraftFormat,
    pub state: DraftState,
    pub draft_label: &'static str,
    pub can_undo: bool,
    pub can_redo: bool,
    pub preview: Option<String>,
    pub copy_definition_blocked_reason: Option<String>,
    pub revision_state: Option<RevisionState>,
    pub draft_version: Option<RevisionVersionView>,
    pub workspace_version: Option<RevisionVersionView>,
    pub can_reconcile: bool,
    pub can_copy_plain_text: bool,
    pub context_id: Option<String>,
    pub context_title: Option<String>,
    pub context_group: Option<String>,
    pub context_parent_ids: Vec<String>,
    pub mode: NewIdMode,
    pub new_id_format: NewIdFormat,
    pub category: Option<String>,
    pub parent_id: Option<String>,
    pub evidence_target_id: Option<String>,
    pub evidence_role: Option<LinkRole>,
    pub batch_count: usize,
    pub reserved_ids: Vec<String>,
    pub title_matches: Vec<TitleMatch>,
    pub paste_target: Option<PasteTarget>,
    pub can_copy_id: bool,
    pub can_copy_evidence: bool,
    pub evidence_target_prompt: Option<String>,
    pub available_categories: Vec<String>,
    pub available_parents: Vec<(String, String)>,
}

/// Outcome of requesting to discard the active draft (`REQ-0099`, `REQ-0100`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscardDraftOutcome {
    Discarded,
    ConfirmationRequired,
    NoActiveDraft,
}

/// Port for offline Tracewerk ID generation so tests can inject deterministic or failing sources.
pub trait IdGenerator {
    fn generate(&mut self, role: LinkRole) -> Result<GeneratedId, String>;
}

/// Default adapter calling `tracewerk_core::generate_id` with zero network or file I/O.
#[derive(Debug, Default, Clone, Copy)]
pub struct CoreIdGenerator;

impl IdGenerator for CoreIdGenerator {
    fn generate(&mut self, role: LinkRole) -> Result<GeneratedId, String> {
        tracewerk_core::generate_id(role).map_err(|err| err.to_string())
    }
}
