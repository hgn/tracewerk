//! Session-only requirement drafts, undo/redo, discard confirmation, and offline ID generation
//! (`REQ-0064`, `REQ-0065`, `REQ-0071`, `REQ-0072`, `REQ-0098`, `REQ-0099`, `REQ-0100`).

use tracewerk_core::DefinitionFields;
use tracewerk_core::DefinitionFormat;
use tracewerk_core::GeneratedId;
use tracewerk_core::LINK_ROLES;
use tracewerk_core::LinkRole;
use tracewerk_core::RevisionBase;

use crate::model::revision::{RevisionSourceIssue, RevisionState, RevisionVersionView};
use crate::model::{FocusTarget, ViewModel};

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
    undo_stack: Vec<DraftSnapshot>,
    redo_stack: Vec<DraftSnapshot>,
}

impl Draft {
    pub(super) fn from_revision(base: RevisionBase) -> Self {
        let title_cursor = base.title.len();
        let description_cursor = base.description.len();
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
            tracewerk_core::render_definition(&self.definition_fields(), format)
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

impl ViewModel {
    /// Generates a unique `DEF` Tracewerk ID via `tracewerk-core` and opens a new draft.
    pub fn new_id(&mut self) -> Result<&Draft, String> {
        self.new_id_with(&mut CoreIdGenerator)
    }

    /// Generates a unique `DEF` Tracewerk ID using `generator`, redrawing on collisions.
    pub fn new_id_with(&mut self, generator: &mut dyn IdGenerator) -> Result<&Draft, String> {
        for _ in 0..=MAX_COLLISION_RETRIES {
            let generated = match generator.generate(LinkRole::Def) {
                Ok(id) => id,
                Err(err) => {
                    self.id_generation_error = Some(err.clone());
                    return Err(err);
                }
            };
            if self.id_collides(&generated.id) {
                continue;
            }
            self.id_generation_error = None;
            let draft_id = generated.id.clone();
            self.drafts.push(Draft {
                id: generated.id,
                role: generated.role,
                title: String::new(),
                description: String::new(),
                title_cursor: 0,
                description_cursor: 0,
                format: DraftFormat::default(),
                state: DraftState::Clean,
                base: None,
                revision_state: None,
                workspace_version: None,
                revision_source_issue: None,
                reconciliation_required: false,
                undo_stack: Vec::new(),
                redo_stack: Vec::new(),
            });
            self.active_draft = Some(self.drafts.len() - 1);
            self.draft_active = true;
            self.selected = Some(draft_id);
            self.overview_shown = false;
            self.focus = FocusTarget::DraftTitle;
            self.search_selected = false;
            return Ok(self.drafts.last().expect("draft was just pushed"));
        }

        let err = "generated ID collided with existing workspace or draft IDs".to_string();
        self.id_generation_error = Some(err.clone());
        Err(err)
    }

    /// Retries ID generation after a previous failure using `tracewerk-core`.
    pub fn retry_new_id(&mut self) -> Result<&Draft, String> {
        self.retry_new_id_with(&mut CoreIdGenerator)
    }

    /// Retries ID generation after a previous failure using `generator`.
    pub fn retry_new_id_with(&mut self, generator: &mut dyn IdGenerator) -> Result<&Draft, String> {
        self.new_id_with(generator)
    }

    /// All open session-only drafts in creation order.
    pub fn drafts(&self) -> &[Draft] {
        &self.drafts
    }

    /// Currently active draft, if any.
    pub fn active_draft(&self) -> Option<&Draft> {
        self.active_draft.and_then(|idx| self.drafts.get(idx))
    }

    /// Deactivates the current draft in the view while preserving all drafts and their edits.
    pub(super) fn deactivate_active_draft(&mut self) {
        self.active_draft = None;
        self.sync_legacy_draft_flags();
    }

    /// Last ID generation error message, if generation failed.
    pub fn id_generation_error(&self) -> Option<&str> {
        self.id_generation_error.as_deref()
    }

    /// True when an ID generation error is present and Retry is available.
    pub fn can_retry_new_id(&self) -> bool {
        self.id_generation_error.is_some()
    }

    /// Clears the ID generation error banner without creating a draft.
    pub fn dismiss_id_generation_error(&mut self) {
        self.id_generation_error = None;
    }

    /// Selects an open draft by ID and activates it in the form.
    pub fn select_draft(&mut self, id: &str) -> bool {
        let Some(idx) = self.drafts.iter().position(|d| d.id == id) else {
            return false;
        };
        self.active_draft = Some(idx);
        self.sync_legacy_draft_flags();
        self.selected = Some(id.to_string());
        self.overview_shown = false;
        true
    }

    /// Updates the active draft's title at once and records an undo step (`REQ-0065`, `REQ-0072`).
    pub fn set_draft_title(&mut self, title: &str) {
        let Some(idx) = self.active_draft else {
            return;
        };
        let Some(draft) = self.drafts.get_mut(idx) else {
            return;
        };
        if draft.title == title {
            return;
        }
        draft.push_undo();
        draft.title = title.to_string();
        draft.title_cursor = draft.title.len();
        self.sync_legacy_draft_flags();
    }

    /// Updates the active draft's multi-line description at once and records an undo step (`REQ-0065`, `REQ-0072`).
    pub fn set_draft_description(&mut self, description: &str) {
        let normalized = description.replace("\r\n", "\n");
        let Some(idx) = self.active_draft else {
            return;
        };
        let Some(draft) = self.drafts.get_mut(idx) else {
            return;
        };
        if draft.description == normalized {
            return;
        }
        draft.push_undo();
        draft.description = normalized;
        draft.description_cursor = draft.description.len();
        self.sync_legacy_draft_flags();
    }

    /// Updates the active draft's title cursor position, clamped to a valid char boundary.
    pub fn set_draft_title_cursor(&mut self, pos: usize) {
        if let Some(idx) = self.active_draft
            && let Some(draft) = self.drafts.get_mut(idx)
        {
            draft.title_cursor = clamp_cursor(&draft.title, pos);
        }
    }

    /// Updates the active draft's description cursor position, clamped to a valid char boundary.
    pub fn set_draft_description_cursor(&mut self, pos: usize) {
        if let Some(idx) = self.active_draft
            && let Some(draft) = self.drafts.get_mut(idx)
        {
            draft.description_cursor = clamp_cursor(&draft.description, pos);
        }
    }

    /// Updates the active draft's output format (`REQ-0065`).
    pub fn set_draft_format(&mut self, format: DraftFormat) {
        if let Some(idx) = self.active_draft
            && let Some(draft) = self.drafts.get_mut(idx)
        {
            draft.format = format;
        }
    }

    /// Undoes the last title/description edit when the draft form holds focus (`REQ-0072`).
    pub fn undo_draft(&mut self) -> bool {
        if !self.is_draft_focused() {
            return false;
        }
        let Some(idx) = self.active_draft else {
            return false;
        };
        let Some(draft) = self.drafts.get_mut(idx) else {
            return false;
        };
        let Some(prev) = draft.undo_stack.pop() else {
            return false;
        };
        let current = draft.snapshot();
        draft.redo_stack.push(current);
        draft.apply_snapshot(prev);
        self.sync_legacy_draft_flags();
        true
    }

    /// Redoes the last undone title/description edit when the draft form holds focus (`REQ-0072`).
    pub fn redo_draft(&mut self) -> bool {
        if !self.is_draft_focused() {
            return false;
        }
        let Some(idx) = self.active_draft else {
            return false;
        };
        let Some(draft) = self.drafts.get_mut(idx) else {
            return false;
        };
        let Some(next) = draft.redo_stack.pop() else {
            return false;
        };
        let current = draft.snapshot();
        draft.undo_stack.push(current);
        draft.apply_snapshot(next);
        self.sync_legacy_draft_flags();
        true
    }

    /// Number of undo steps currently stored for the active draft.
    pub fn draft_undo_len(&self) -> usize {
        self.active_draft().map_or(0, |d| d.undo_stack.len())
    }

    /// Number of redo steps currently stored for the active draft.
    pub fn draft_redo_len(&self) -> usize {
        self.active_draft().map_or(0, |d| d.redo_stack.len())
    }

    /// Headless snapshot of the active draft form (`REQ-0065`, `REQ-0071`).
    pub fn draft_form(&self) -> Option<DraftFormView> {
        let draft = self.active_draft()?;
        let blocked = self.copy_definition_blocked_reason();
        let preview = if blocked.is_none() {
            draft.render().ok()
        } else {
            None
        };
        let can_reconcile = draft.base.is_some()
            && draft.workspace_version.is_some()
            && (draft.revision_state == Some(RevisionState::Stale)
                || draft.reconciliation_required);
        let can_copy_plain_text = draft.revision_state == Some(RevisionState::Missing);
        Some(DraftFormView {
            id: draft.id.clone(),
            id_read_only: true,
            source_file: draft.base.as_ref().map(|base| base.file.clone()),
            title: draft.title.clone(),
            description: draft.description.clone(),
            format: draft.format,
            state: draft.state,
            draft_label: DRAFT_LABEL,
            can_undo: draft.can_undo(),
            can_redo: draft.can_redo(),
            copy_definition_blocked_reason: blocked,
            preview,
            revision_state: draft.revision_state,
            draft_version: draft.base.as_ref().map(|base| {
                let mut view = RevisionVersionView::from(base);
                view.title = draft.title.clone();
                view.description = draft.description.clone();
                view
            }),
            workspace_version: draft
                .workspace_version
                .as_ref()
                .map(RevisionVersionView::from),
            can_reconcile,
            can_copy_plain_text,
        })
    }

    pub(super) fn selected_definition_fields(&self) -> Option<DefinitionFields<'_>> {
        let req = self.selected_requirement()?;
        Some(DefinitionFields {
            id: &req.id,
            title: &req.title,
            description: "",
        })
    }

    pub fn draft_preview(&self) -> Option<String> {
        let draft = self.active_draft()?;
        draft.render().ok()
    }

    pub fn copy_link_roles(&self) -> &'static [LinkRole] {
        &COPY_LINK_ROLES
    }

    pub(super) fn write_clipboard_payload(
        &mut self,
        payload: String,
        clipboard: &mut dyn Clipboard,
    ) -> Result<(), String> {
        match clipboard.write(&payload) {
            Ok(()) => {
                self.copy_error = None;
                self.pending_copy_payload = None;
                Ok(())
            }
            Err(err) => {
                self.copy_error = Some(err.clone());
                self.pending_copy_payload = Some(payload);
                Err(err)
            }
        }
    }

    pub fn copy_error(&self) -> Option<&str> {
        self.copy_error.as_deref()
    }

    pub fn can_retry_copy(&self) -> bool {
        self.copy_error.is_some() && self.pending_copy_payload.is_some()
    }

    pub fn dismiss_copy_error(&mut self) {
        self.copy_error = None;
        self.pending_copy_payload = None;
    }

    /// Requests discarding the active draft (`REQ-0099`, `REQ-0100`).
    /// Unedited drafts are removed immediately; drafts with edits or undo history require confirmation.
    pub fn request_discard_draft(&mut self) -> DiscardDraftOutcome {
        let Some(idx) = self.active_draft else {
            return DiscardDraftOutcome::NoActiveDraft;
        };
        let Some(draft) = self.drafts.get(idx) else {
            return DiscardDraftOutcome::NoActiveDraft;
        };
        if draft.has_edits_or_history() {
            self.discard_confirmation_pending = true;
            return DiscardDraftOutcome::ConfirmationRequired;
        }
        self.remove_draft_at(idx);
        DiscardDraftOutcome::Discarded
    }

    /// Confirms discarding the active draft (`REQ-0100`).
    pub fn confirm_discard_draft(&mut self) -> bool {
        self.discard_confirmation_pending = false;
        let Some(idx) = self.active_draft else {
            return false;
        };
        self.remove_draft_at(idx);
        true
    }

    /// Cancels discard confirmation and keeps the active draft, its text, undo history, and focus (`REQ-0099`).
    pub fn cancel_discard_draft(&mut self) {
        self.discard_confirmation_pending = false;
    }

    fn remove_draft_at(&mut self, idx: usize) {
        if idx >= self.drafts.len() {
            return;
        }
        let removed = self.drafts.remove(idx);
        if removed.base.is_some() {
            self.active_draft = None;
            self.clear_revision_impact(&removed.id);
            self.sync_legacy_draft_flags();
            self.set_focus(FocusTarget::Tree);
            return;
        }
        let removed_id = removed.id;
        if self.drafts.is_empty() {
            self.active_draft = None;
            self.draft_active = false;
            self.draft_dirty = false;
            self.draft_can_undo = false;
            self.draft_can_redo = false;
            if self.selected.as_deref() == Some(removed_id.as_str()) {
                self.selected = None;
            }
        } else {
            let new_idx = idx.min(self.drafts.len() - 1);
            self.active_draft = Some(new_idx);
            self.draft_active = true;
            if self.selected.as_deref() == Some(removed_id.as_str()) {
                self.selected = Some(self.drafts[new_idx].id.clone());
            }
            self.sync_legacy_draft_flags();
        }
    }

    pub(super) fn sync_legacy_draft_flags(&mut self) {
        if let Some((dirty, can_undo, can_redo)) = self
            .active_draft()
            .map(|d| (d.has_edits_or_history(), d.can_undo(), d.can_redo()))
        {
            self.draft_active = true;
            self.draft_dirty = dirty;
            self.draft_can_undo = can_undo;
            self.draft_can_redo = can_redo;
        } else {
            self.draft_active = false;
            self.draft_dirty = false;
            self.draft_can_undo = false;
            self.draft_can_redo = false;
        }
    }

    fn id_collides(&self, candidate: &str) -> bool {
        self.requirements().iter().any(|req| req.id == candidate)
            || self.drafts.iter().any(|draft| draft.id == candidate)
    }
}
