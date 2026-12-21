//! `ViewModel` operations for session-only requirement drafts: creation, editing,
//! undo/redo, form snapshots, clipboard payload handling, and discard confirmation.

use tracewerk_core::DefinitionFields;
use tracewerk_core::LinkRole;
use tracewerk_core::NewIdFormat;
use tracewerk_core::NewIdMode;
use tracewerk_core::NewIdRequest;
use tracewerk_core::NewIdResult;
use tracewerk_core::prepare_new_id_from_report;

use crate::model::revision::{RevisionState, RevisionVersionView};
use crate::model::{FocusTarget, TimedCommand, ViewModel};

use super::{
    COPY_LINK_ROLES, Clipboard, CoreIdGenerator, DRAFT_LABEL, DiscardDraftOutcome, Draft,
    DraftFormView, DraftFormat, DraftState, IdGenerator, MAX_COLLISION_RETRIES, clamp_cursor,
};

impl ViewModel {
    /// Generates a unique `DEF` Tracewerk ID via `tracewerk-core` and opens a new draft.
    pub fn new_id(&mut self) -> Result<&Draft, String> {
        self.new_id_with(&mut CoreIdGenerator)
    }

    /// Generates a unique `DEF` Tracewerk ID using `generator`, redrawing on collisions.
    pub fn new_id_with(&mut self, generator: &mut dyn IdGenerator) -> Result<&Draft, String> {
        self.record_command_dispatch(TimedCommand::NewId);
        let idx = self.create_new_id_draft(generator, true)?;
        Ok(&self.drafts[idx])
    }

    /// True when the blocking New ID modal is currently open (`REQ-0144`).
    pub fn is_new_id_modal_open(&self) -> bool {
        self.new_id_modal_open
    }

    fn capture_suspended_revision_draft(&mut self) {
        if !self.new_id_modal_open
            && let Some(draft) = self.active_draft()
            && draft.is_revision()
        {
            self.suspended_revision_draft = Some(draft.id.clone());
        }
    }

    /// Opens the blocking New ID modal, restoring an existing session draft when available (`REQ-0144`).
    pub fn open_new_id_modal(&mut self) -> Result<(), String> {
        self.record_command_dispatch(TimedCommand::NewId);
        self.capture_suspended_revision_draft();
        if !self.new_id_modal_open
            && let Some(idx) = self
                .drafts
                .iter()
                .rposition(|d| !d.is_revision() && !self.cache.has_requirement(&d.id))
        {
            let should_refresh_context = self.drafts[idx].state == DraftState::Clean
                && self.drafts[idx].title.is_empty()
                && self.drafts[idx].description.is_empty()
                && self.drafts[idx].reserved_ids.is_empty();
            if should_refresh_context {
                let (context_id, context_title, context_group, context_parent_ids) =
                    if let Some(req) = self.selected_requirement() {
                        (
                            Some(req.id.clone()),
                            Some(req.title.clone()),
                            req.attributes
                                .get("group")
                                .map(|s| s.trim().to_string())
                                .filter(|s| !s.is_empty()),
                            req.parent_ids.clone(),
                        )
                    } else {
                        (None, None, None, Vec::new())
                    };
                let draft = &mut self.drafts[idx];
                draft.context_id = context_id.clone();
                draft.context_title = context_title;
                draft.context_group = context_group.clone();
                draft.context_parent_ids = context_parent_ids;
                draft.mode = NewIdMode::Requirement;
                draft.category = context_group;
                draft.parent_id = context_id.clone();
                draft.evidence_target_id = context_id;
            }
            self.active_draft = Some(idx);
            self.sync_legacy_draft_flags();
            self.new_id_modal_open = true;
            self.focus = FocusTarget::DraftTitle;
            self.search_selected = false;
            self.refresh_active_new_id();
            return Ok(());
        }
        self.create_new_id_draft(&mut CoreIdGenerator, false)?;
        Ok(())
    }

    /// Opens the blocking New ID modal prefilled with a category path (`REQ-0144`, `REQ-0145`).
    pub fn open_new_id_for_category(&mut self, category: &str) -> Result<(), String> {
        if !self.new_id_modal_open {
            self.open_new_id_modal()?;
        }
        let cleaned = category.trim();
        let cleaned = (!cleaned.is_empty()).then(|| cleaned.to_string());
        if let Some(idx) = self.active_draft
            && let Some(draft) = self.drafts.get_mut(idx)
            && !draft.is_revision()
        {
            draft.mode = NewIdMode::Requirement;
            draft.category = cleaned.clone();
            draft.context_group = cleaned;
            draft.parent_id = None;
            draft.context_id = None;
            draft.context_title = None;
            draft.context_parent_ids.clear();
        }
        self.refresh_active_new_id();
        Ok(())
    }

    /// Opens the blocking New ID modal in Link Evidence mode for a missing evidence cell (`REQ-0145`).
    pub fn open_new_id_for_missing_evidence(
        &mut self,
        row_id: &str,
        role: LinkRole,
    ) -> Result<(), String> {
        if !self.new_id_modal_open {
            self.open_new_id_modal()?;
        }
        let cleaned = row_id.trim();
        let cleaned = (!cleaned.is_empty()).then(|| cleaned.to_string());
        if let Some(idx) = self.active_draft
            && let Some(draft) = self.drafts.get_mut(idx)
            && !draft.is_revision()
        {
            draft.mode = NewIdMode::Evidence;
            draft.evidence_target_id = cleaned;
            draft.evidence_role = Some(role);
        }
        self.refresh_active_new_id();
        Ok(())
    }

    /// Clears inherited context fields on the active New ID draft without changing workspace selection (`REQ-0145`).
    pub fn clear_new_id_context(&mut self) {
        let Some(idx) = self.active_draft else {
            return;
        };
        if let Some(draft) = self.drafts.get_mut(idx)
            && !draft.is_revision()
        {
            draft.parent_id = None;
            draft.category = None;
            draft.context_id = None;
            draft.context_title = None;
            draft.context_group = None;
            draft.context_parent_ids.clear();
            draft.evidence_target_id = None;
            draft.evidence_role = None;
        }
        self.refresh_active_new_id();
    }

    /// Closes the blocking New ID modal while retaining the session draft for same-session restore (`REQ-0144`).
    pub fn close_new_id_modal(&mut self) {
        self.new_id_modal_open = false;
        self.pending_copy_closes_modal = false;
        if let Some(rev_id) = self.suspended_revision_draft.take()
            && let Some(idx) = self
                .drafts
                .iter()
                .position(|d| d.id == rev_id && d.is_revision())
        {
            self.active_draft = Some(idx);
            self.sync_legacy_draft_flags();
            self.focus = FocusTarget::DraftTitle;
            return;
        }
        self.deactivate_active_draft();
        self.focus = if self.report().is_some() {
            if self.overview_shown {
                FocusTarget::Dashboard
            } else {
                FocusTarget::Tree
            }
        } else {
            FocusTarget::Open
        };
    }

    /// Handles a pointer click on the dimmed backdrop behind the blocking New ID modal (`REQ-0144`).
    pub fn handle_new_id_backdrop_click(&mut self) {
        // Blocking modal: clicking outside leaves the modal open and workspace selection unchanged.
    }

    /// Opens the suggested paste target in the configured editor (`REQ-0151`).
    pub fn open_new_id_paste_target_with(
        &self,
        opener: &mut dyn crate::model::SourceOpener,
    ) -> Result<(), String> {
        let draft = self
            .active_draft()
            .filter(|d| !d.is_revision())
            .ok_or_else(|| "No active New ID draft".to_string())?;
        let target = draft
            .paste_target
            .as_ref()
            .ok_or_else(|| "No editable paste target is available".to_string())?;
        let raw_path = std::path::Path::new(&target.file);
        let full_path = if raw_path.is_relative() {
            if let Some(root) = self.manifest_path.as_deref().and_then(|p| p.parent()) {
                root.join(raw_path)
            } else {
                raw_path.to_path_buf()
            }
        } else {
            raw_path.to_path_buf()
        };
        opener.open(&full_path, target.line)
    }

    fn create_new_id_draft(
        &mut self,
        generator: &mut dyn IdGenerator,
        select_new_draft: bool,
    ) -> Result<usize, String> {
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
            let (context_id, context_title, context_group, context_parent_ids) =
                if let Some(req) = self.selected_requirement() {
                    (
                        Some(req.id.clone()),
                        Some(req.title.clone()),
                        req.attributes
                            .get("group")
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty()),
                        req.parent_ids.clone(),
                    )
                } else {
                    (None, None, None, Vec::new())
                };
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
                context_id: context_id.clone(),
                context_title,
                context_group: context_group.clone(),
                context_parent_ids,
                mode: NewIdMode::Requirement,
                new_id_format: NewIdFormat::Markdown,
                category: context_group,
                parent_id: context_id.clone(),
                evidence_target_id: context_id,
                evidence_role: Some(LinkRole::Arch),
                batch_count: 2,
                reserved_ids: Vec::new(),
                title_matches: Vec::new(),
                paste_target: None,
                undo_stack: Vec::new(),
                redo_stack: Vec::new(),
            });
            let idx = self.drafts.len() - 1;
            self.active_draft = Some(idx);
            self.draft_active = true;
            if select_new_draft {
                self.selected = Some(draft_id);
                self.overview_shown = false;
            }
            self.new_id_modal_open = true;
            self.focus = FocusTarget::DraftTitle;
            self.search_selected = false;
            self.cache.invalidate_tree_order();
            self.refresh_active_new_id();
            return Ok(idx);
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

    /// ID of the revision draft that is currently active or suspended behind the New ID modal.
    pub(in crate::model) fn active_or_suspended_revision_draft_id(&self) -> Option<&str> {
        if let Some(draft) = self.active_draft()
            && draft.revision_base().is_some()
        {
            return Some(&draft.id);
        }
        if self.is_new_id_modal_open()
            && let Some(id) = self.suspended_revision_draft.as_deref()
            && self
                .drafts
                .iter()
                .any(|d| d.id == id && d.revision_base().is_some())
        {
            return Some(id);
        }
        None
    }

    /// True when a revision draft is currently active or suspended behind the New ID modal.
    pub(in crate::model) fn has_active_or_suspended_revision_draft(&self) -> bool {
        self.active_or_suspended_revision_draft_id().is_some()
    }

    /// Currently active draft, if any.
    pub fn active_draft(&self) -> Option<&Draft> {
        self.active_draft.and_then(|idx| self.drafts.get(idx))
    }

    /// Deactivates the current draft in the view while preserving all drafts and their edits.
    pub(in crate::model) fn deactivate_active_draft(&mut self) {
        self.active_draft = None;
        self.suspended_revision_draft = None;
        self.new_id_modal_open = false;
        self.pending_copy_closes_modal = false;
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
        let changed = self.active_draft != Some(idx)
            || self.selected.as_deref() != Some(id)
            || self.overview_shown;
        let dispatch_ms = self.command_dispatch_time();
        self.active_draft = Some(idx);
        self.sync_legacy_draft_flags();
        self.selected = Some(id.to_string());
        self.overview_shown = false;
        if changed {
            self.commit_command_dispatch(TimedCommand::Select, dispatch_ms);
        }
        true
    }

    /// Updates the active draft's title at once and records an undo step (`REQ-0065`, `REQ-0072`).
    pub fn set_draft_title(&mut self, title: &str) {
        let dispatch_ms = self.command_dispatch_time();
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
        self.cache.invalidate_tree_order();
        self.refresh_active_new_id();
        self.sync_legacy_draft_flags();
        self.commit_command_dispatch(TimedCommand::Edit, dispatch_ms);
    }

    /// Updates the active draft's multi-line description at once and records an undo step (`REQ-0065`, `REQ-0072`).
    pub fn set_draft_description(&mut self, description: &str) {
        let dispatch_ms = self.command_dispatch_time();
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
        self.commit_command_dispatch(TimedCommand::Edit, dispatch_ms);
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
        let dispatch_ms = self.command_dispatch_time();
        if let Some(idx) = self.active_draft
            && let Some(draft) = self.drafts.get_mut(idx)
            && draft.format != format
        {
            draft.format = format;
            draft.new_id_format = match format {
                DraftFormat::Markdown => NewIdFormat::Markdown,
                DraftFormat::Yaml => NewIdFormat::Yaml,
            };
            self.refresh_active_new_id();
            self.commit_command_dispatch(TimedCommand::Edit, dispatch_ms);
        }
    }

    /// Switches the New ID draft mode (`REQ-0146`, `REQ-0147`, `REQ-0148`).
    pub fn set_draft_mode(&mut self, mode: NewIdMode) {
        let Some(idx) = self.active_draft else {
            return;
        };
        if let Some(draft) = self.drafts.get_mut(idx) {
            if draft.base.is_some() || draft.mode == mode {
                return;
            }
            draft.mode = mode;
            if mode == NewIdMode::Batch && draft.new_id_format == NewIdFormat::Markdown {
                draft.new_id_format = NewIdFormat::Id;
            }
        }
        self.refresh_active_new_id();
    }

    /// Updates the active draft's category (`REQ-0146`).
    pub fn set_draft_category(&mut self, category: Option<&str>) {
        let Some(idx) = self.active_draft else {
            return;
        };
        let cleaned = category
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        if let Some(draft) = self.drafts.get_mut(idx) {
            draft.category = cleaned;
        }
        self.refresh_active_new_id();
    }

    /// Updates or clears the active draft's parent ID (`REQ-0146`).
    pub fn set_draft_parent(&mut self, parent_id: Option<&str>) {
        let Some(idx) = self.active_draft else {
            return;
        };
        let cleaned = parent_id
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        if let Some(draft) = self.drafts.get_mut(idx) {
            draft.parent_id = cleaned;
        }
        self.refresh_active_new_id();
    }

    /// Sets the evidence role for Link Evidence mode (`REQ-0147`).
    pub fn set_draft_evidence_role(&mut self, role: LinkRole) {
        let Some(idx) = self.active_draft else {
            return;
        };
        if let Some(draft) = self.drafts.get_mut(idx) {
            draft.evidence_role = Some(role);
        }
        self.refresh_active_new_id();
    }

    /// Sets the target requirement ID for Link Evidence mode (`REQ-0147`).
    pub fn set_draft_evidence_target(&mut self, target_id: Option<&str>) {
        let Some(idx) = self.active_draft else {
            return;
        };
        let cleaned = target_id
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        if let Some(draft) = self.drafts.get_mut(idx) {
            draft.evidence_target_id = cleaned;
        }
        self.refresh_active_new_id();
    }

    /// Sets the batch reservation count (2..=20) and reserves distinct IDs (`REQ-0148`).
    pub fn set_draft_batch_count(&mut self, count: usize) -> Result<(), String> {
        if !(2..=20).contains(&count) {
            return Err("Batch count must be between 2 and 20".to_string());
        }
        let Some(idx) = self.active_draft else {
            return Err("No active draft".to_string());
        };
        if let Some(draft) = self.drafts.get_mut(idx) {
            draft.batch_count = count;
            draft.reserved_ids.clear();
        }
        self.refresh_active_new_id();
        Ok(())
    }

    /// Switches the New ID preview format between Markdown, YAML, and ID only (`REQ-0150`).
    pub fn set_draft_new_id_format(&mut self, format: NewIdFormat) {
        let Some(idx) = self.active_draft else {
            return;
        };
        if let Some(draft) = self.drafts.get_mut(idx) {
            draft.new_id_format = format;
            match format {
                NewIdFormat::Markdown => draft.format = DraftFormat::Markdown,
                NewIdFormat::Yaml => draft.format = DraftFormat::Yaml,
                NewIdFormat::Id => {}
            }
        }
        self.refresh_active_new_id();
    }

    /// Regenerates the active draft's ID (or batch of IDs) and updates the preview (`REQ-0150`).
    pub fn regenerate_draft_ids(&mut self) -> Result<(), String> {
        let Some(idx) = self.active_draft else {
            return Err("No active draft".to_string());
        };
        let mode = self.drafts.get(idx).map(|d| d.mode).unwrap_or_default();
        if self.drafts.get(idx).is_some_and(|d| d.base.is_some()) {
            return Err("Cannot regenerate ID of an existing revision".to_string());
        }
        let mut req = self.build_new_id_request(idx)?;
        req.draft_ids.clear();
        if mode == NewIdMode::Requirement {
            if let Some(draft) = self.drafts.get(idx) {
                req.excluded_ids.push(draft.id.clone());
            }
            if req.format != NewIdFormat::Id && req.title.trim().is_empty() {
                req.format = NewIdFormat::Id;
            }
        } else if mode == NewIdMode::Batch {
            if let Some(draft) = self.drafts.get(idx) {
                req.excluded_ids.extend(draft.reserved_ids.iter().cloned());
            }
            if req.format != NewIdFormat::Id && req.title.trim().is_empty() {
                req.format = NewIdFormat::Id;
            }
        }
        let result =
            prepare_new_id_from_report(self.manifest_path.as_deref(), self.report.as_ref(), &req)
                .map_err(|diags| {
                diags
                    .into_iter()
                    .map(|d| d.to_string())
                    .collect::<Vec<_>>()
                    .join("; ")
            })?;
        if let Some(draft) = self.drafts.get_mut(idx) {
            if mode == NewIdMode::Requirement {
                if let Some(new_id) = result.ids.first().cloned() {
                    draft.id = new_id.clone();
                    self.selected = Some(new_id);
                }
            } else if mode == NewIdMode::Batch {
                draft.reserved_ids = result.ids;
            }
            draft.title_matches = result.matches;
            draft.paste_target = result.paste_target;
        }
        self.cache.invalidate_tree_order();
        Ok(())
    }

    /// Inspects a matching workspace requirement from New ID title matches (`REQ-0149`).
    pub fn inspect_title_match(&mut self, id: &str) -> bool {
        if !self.requirements().iter().any(|req| req.id == id) {
            return false;
        }
        self.deactivate_active_draft();
        self.select(id);
        true
    }

    /// Computes the current New ID result from `tracewerk-core` (`REQ-0154`).
    pub fn new_id_preview(&self) -> Result<NewIdResult, String> {
        let idx = self
            .active_draft
            .ok_or_else(|| "No active draft".to_string())?;
        let req = self.build_new_id_request(idx)?;
        prepare_new_id_from_report(self.manifest_path.as_deref(), self.report.as_ref(), &req)
            .map_err(|diags| {
                diags
                    .into_iter()
                    .map(|d| d.to_string())
                    .collect::<Vec<_>>()
                    .join("; ")
            })
    }

    fn build_new_id_request(&self, idx: usize) -> Result<NewIdRequest, String> {
        let draft = self
            .drafts
            .get(idx)
            .ok_or_else(|| "No active draft".to_string())?;
        let mut excluded_ids = Vec::new();
        for (other_idx, other) in self.drafts.iter().enumerate() {
            if other_idx == idx {
                continue;
            }
            excluded_ids.push(other.id.clone());
            excluded_ids.extend(other.reserved_ids.iter().cloned());
        }
        let draft_ids = match draft.mode {
            NewIdMode::Requirement => vec![draft.id.clone()],
            NewIdMode::Evidence => Vec::new(),
            NewIdMode::Batch => draft.reserved_ids.clone(),
        };
        Ok(NewIdRequest {
            mode: draft.mode,
            format: draft.new_id_format,
            title: draft.title.clone(),
            description: draft.description.clone(),
            category: draft.category.clone(),
            parent_id: draft.parent_id.clone(),
            evidence_target_id: draft.evidence_target_id.clone(),
            evidence_role: draft.evidence_role,
            batch_count: Some(draft.batch_count),
            draft_ids,
            excluded_ids,
        })
    }

    fn refresh_active_new_id(&mut self) {
        let Some(idx) = self.active_draft else {
            return;
        };
        if self.drafts.get(idx).is_some_and(|d| d.base.is_some()) {
            return;
        }
        let Ok(mut req) = self.build_new_id_request(idx) else {
            return;
        };
        // Keep paste target resolved even before a title is entered.
        let empty_title = req.title.trim().is_empty();
        if req.mode == NewIdMode::Requirement && req.format != NewIdFormat::Id && empty_title {
            req.title = "Draft".to_string();
        }
        if let Ok(result) =
            prepare_new_id_from_report(self.manifest_path.as_deref(), self.report.as_ref(), &req)
            && let Some(draft) = self.drafts.get_mut(idx)
        {
            if draft.mode == NewIdMode::Batch && draft.reserved_ids.is_empty() {
                draft.reserved_ids = result.ids;
            }
            draft.title_matches = if empty_title {
                Vec::new()
            } else {
                result.matches
            };
            draft.paste_target = result.paste_target;
        }
    }

    /// Undoes the last title/description edit when the draft form holds focus (`REQ-0072`).
    pub fn undo_draft(&mut self) -> bool {
        let dispatch_ms = self.command_dispatch_time();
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
        self.commit_command_dispatch(TimedCommand::Undo, dispatch_ms);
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
        let core_result = if draft.base.is_none() {
            Some(self.new_id_preview())
        } else {
            None
        };
        let (blocked, preview) = if let Some(result) = &core_result {
            match result {
                Ok(res) => (None, Some(res.snippet.clone())),
                Err(err) => (Some(err.clone()), None),
            }
        } else {
            let blocked = self.copy_definition_blocked_reason();
            let preview = if blocked.is_none() {
                draft.render().ok()
            } else {
                None
            };
            (blocked, preview)
        };
        let can_reconcile = draft.base.is_some()
            && draft.workspace_version.is_some()
            && (draft.revision_state == Some(RevisionState::Stale)
                || draft.reconciliation_required);
        let can_copy_plain_text = draft.revision_state == Some(RevisionState::Missing);
        let can_copy_id = self.can_copy_id();
        let can_copy_evidence = draft.mode == NewIdMode::Evidence
            && draft
                .evidence_target_id
                .as_deref()
                .is_some_and(|s| !s.trim().is_empty())
            && matches!(
                draft.evidence_role,
                Some(LinkRole::Arch | LinkRole::Impl | LinkRole::Ver)
            );
        let evidence_target_prompt = if draft.mode == NewIdMode::Evidence
            && draft
                .evidence_target_id
                .as_deref()
                .is_none_or(|s| s.trim().is_empty())
        {
            Some("Select a requirement before copying evidence".to_string())
        } else {
            None
        };
        let title_matches = core_result
            .as_ref()
            .and_then(|r| r.as_ref().ok())
            .map_or_else(|| draft.title_matches.clone(), |r| r.matches.clone());
        let paste_target = core_result
            .as_ref()
            .and_then(|r| r.as_ref().ok())
            .map_or_else(|| draft.paste_target.clone(), |r| r.paste_target.clone());
        let mut available_categories: Vec<String> = self
            .requirements()
            .iter()
            .filter_map(|req| req.attributes.get("group"))
            .chain(self.manifest_groups.keys())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        if let Some(cat) = draft.category.as_ref().filter(|s| !s.trim().is_empty()) {
            available_categories.push(cat.clone());
        }
        available_categories.sort();
        available_categories.dedup();
        let available_parents: Vec<(String, String)> = self
            .requirements()
            .iter()
            .map(|req| (req.id.clone(), req.title.clone()))
            .collect();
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
            context_id: draft.context_id.clone(),
            context_title: draft.context_title.clone(),
            context_group: draft.context_group.clone(),
            context_parent_ids: draft.context_parent_ids.clone(),
            mode: draft.mode,
            new_id_format: draft.new_id_format,
            category: draft.category.clone(),
            parent_id: draft.parent_id.clone(),
            evidence_target_id: draft.evidence_target_id.clone(),
            evidence_role: draft.evidence_role,
            batch_count: draft.batch_count,
            reserved_ids: draft.reserved_ids.clone(),
            title_matches,
            paste_target,
            can_copy_id,
            can_copy_evidence,
            evidence_target_prompt,
            available_categories,
            available_parents,
        })
    }

    pub(in crate::model) fn selected_definition_fields(&self) -> Option<DefinitionFields<'_>> {
        let req = self.selected_requirement()?;
        Some(DefinitionFields {
            id: &req.id,
            title: &req.title,
            description: "",
        })
    }

    pub fn draft_preview(&self) -> Option<String> {
        let draft = self.active_draft()?;
        if draft.base.is_none() {
            return self.new_id_preview().ok().map(|res| res.snippet);
        }
        draft.render().ok()
    }

    pub fn copy_link_roles(&self) -> &'static [LinkRole] {
        &COPY_LINK_ROLES
    }

    pub(in crate::model) fn write_clipboard_payload(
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
        self.pending_copy_closes_modal = false;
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
        self.cache.invalidate_tree_order();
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
            self.new_id_modal_open = false;
            self.pending_copy_closes_modal = false;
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

    pub(in crate::model) fn sync_legacy_draft_flags(&mut self) {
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
            || self.drafts.iter().any(|draft| {
                draft.id == candidate || draft.reserved_ids.iter().any(|id| id == candidate)
            })
    }
}
