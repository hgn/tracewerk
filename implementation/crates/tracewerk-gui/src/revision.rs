use std::collections::BTreeMap;

use crate::model::TimedCommand;

use tracewerk_core::DefinitionFormat;
use tracewerk_core::ImpactDirection;
use tracewerk_core::ImpactReport;
use tracewerk_core::LinkRole;
use tracewerk_core::RevisionBase;
use tracewerk_core::RevisionWorkspace;
use tracewerk_core::render_definition;
use tracewerk_core::render_link;
use tracewerk_core::validate_definition;

use super::{Clipboard, Draft, FocusTarget, ProgressOperation, ViewModel};

/// Reload classification of a session-only revision (`REQ-0076`, `REQ-0077`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RevisionState {
    Pending,
    Applied,
    Stale,
    Missing,
}

/// Non-editable source condition that blocks copying a revised definition (`REQ-0076`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RevisionSourceIssue {
    Ambiguous,
    Unsupported,
}

/// Snapshot of the current workspace requirement for side-by-side stale comparison (`REQ-0076`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevisionVersionView {
    pub title: String,
    pub description: String,
    pub note: String,
    pub refines: Vec<String>,
    pub status: String,
    pub rationale: String,
    pub coverage_rule: String,
    pub attributes: BTreeMap<String, String>,
}

impl From<&RevisionBase> for RevisionVersionView {
    fn from(base: &RevisionBase) -> Self {
        Self {
            title: base.title.clone(),
            description: base.description.clone(),
            note: base.note.clone(),
            refines: base.refines.clone(),
            status: base.status.clone(),
            rationale: base.rationale.clone(),
            coverage_rule: base.coverage_rule.clone(),
            attributes: base.attributes.clone(),
        }
    }
}

pub(super) fn revision_copy_blocked_reason(draft: &Draft) -> Option<String> {
    if draft.revision_source_issue == Some(RevisionSourceIssue::Ambiguous) {
        return Some("Requirement ID appears in more than one definition".to_string());
    }
    if draft.revision_source_issue == Some(RevisionSourceIssue::Unsupported) {
        return Some("Requirement source is not Markdown or YAML".to_string());
    }
    if draft.revision_state == Some(RevisionState::Missing) {
        return Some(
            "Requirement is missing from the workspace; copy plain text or restore and reconcile"
                .to_string(),
        );
    }
    if draft.reconciliation_required {
        return Some("Requirement was restored; reconcile before copying definition".to_string());
    }
    if draft.revision_state == Some(RevisionState::Stale) {
        return Some(
            "Workspace requirement changed since revision started; reconcile before copying definition"
                .to_string(),
        );
    }
    None
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RevisionImpact {
    Loading,
    Ready(ImpactReport),
    Failed(String),
}

pub struct RevisionImpactRequest {
    number: u64,
    progress_id: u64,
    id: String,
    workspace: RevisionWorkspace,
}

pub struct RevisionImpactResult {
    number: u64,
    progress_id: u64,
    state: RevisionImpact,
}

impl RevisionImpactRequest {
    pub fn progress_id(&self) -> u64 {
        self.progress_id
    }

    pub fn run(self) -> RevisionImpactResult {
        let state = match tracewerk_core::impact(&self.workspace, &[self.id], ImpactDirection::Both)
        {
            Ok(report) => RevisionImpact::Ready(report),
            Err(diagnostics) => RevisionImpact::Failed(
                diagnostics
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("\n"),
            ),
        };
        RevisionImpactResult {
            number: self.number,
            progress_id: self.progress_id,
            state,
        }
    }

    /// Runs a caller-supplied impact computation (such as a simulated failure in tests).
    pub fn run_with<F>(self, f: F) -> RevisionImpactResult
    where
        F: FnOnce(&RevisionWorkspace, &str) -> RevisionImpact,
    {
        let state = f(&self.workspace, &self.id);
        RevisionImpactResult {
            number: self.number,
            progress_id: self.progress_id,
            state,
        }
    }
}

impl ViewModel {
    pub(super) fn push_revision_draft(&mut self, base: RevisionBase, supported: bool) {
        let mut draft = Draft::from_revision(base);
        if !supported {
            draft.revision_source_issue = Some(RevisionSourceIssue::Unsupported);
        }
        let id = draft.id.clone();
        self.drafts.push(draft);
        self.active_draft = Some(self.drafts.len() - 1);
        self.selected = Some(id);
    }

    pub(super) fn activate_revision_view(&mut self) -> Result<&Draft, String> {
        self.overview_shown = false;
        self.set_focus(FocusTarget::DraftTitle);
        self.sync_legacy_draft_flags();
        self.active_draft()
            .ok_or_else(|| "No active revision".to_string())
    }

    /// Opens the selected workspace requirement in a session-only revision (REQ-0073).
    pub fn revise_selected(&mut self) -> Result<&Draft, String> {
        let dispatch_ms = self.command_dispatch_time();
        let id = self
            .selected_requirement()
            .ok_or("No requirement selected")?
            .id
            .clone();
        let selected_existing = self.with_command_scope(|this| this.select_draft(&id));
        if !selected_existing {
            let workspace = self
                .revision_workspace
                .as_ref()
                .ok_or("No workspace loaded")?;
            let base = workspace.prepare_revision(&id)?;
            let supported = workspace.is_supported_source(&id);
            self.push_revision_draft(base, supported);
        }
        self.new_id_modal_open = false;
        self.suspended_revision_draft = None;
        self.activate_revision_view()?;
        self.commit_command_dispatch(TimedCommand::Edit, dispatch_ms);
        self.active_draft()
            .ok_or_else(|| "No active revision".to_string())
    }

    pub(super) fn deactivate_revision(&mut self) {
        if self.active_draft().and_then(Draft::revision_base).is_some() {
            self.active_draft = None;
            self.discard_confirmation_pending = false;
            self.sync_legacy_draft_flags();
            if self.is_draft_focused() {
                self.set_focus(FocusTarget::Tree);
            }
        }
    }

    /// Publishes feedback before handing the impact query to the background worker (REQ-0075).
    pub fn begin_revision_impact(&mut self) -> Option<RevisionImpactRequest> {
        let workspace = self.revision_workspace.clone()?;
        let id = self.active_draft()?.revision_base()?.id.clone();
        if self.selected_id()? != id
            || matches!(self.revision_impact(), Some(RevisionImpact::Loading))
        {
            return None;
        }
        self.record_async_command_dispatch(TimedCommand::Impact);
        self.impact_request_id += 1;
        let number = self.impact_request_id;
        let progress_id = self.begin_operation(ProgressOperation::Impact);
        self.revision_impact = Some((number, id.clone(), RevisionImpact::Loading));
        Some(RevisionImpactRequest {
            number,
            progress_id,
            id,
            workspace,
        })
    }

    pub fn finish_revision_impact(&mut self, result: RevisionImpactResult) {
        if matches!(result.state, RevisionImpact::Failed(_)) {
            self.fail_operation(result.progress_id);
        } else {
            self.finish_operation(result.progress_id);
        }
        if let Some((number, _, state)) = &mut self.revision_impact
            && *number == result.number
        {
            *state = result.state;
        }
    }

    pub fn revision_impact(&self) -> Option<&RevisionImpact> {
        let (_, id, state) = self.revision_impact.as_ref()?;
        (self.active_or_suspended_revision_draft_id()? == id && self.selected_id()? == id)
            .then_some(state)
    }

    pub(super) fn clear_revision_impact(&mut self, id: &str) {
        if self
            .revision_impact
            .as_ref()
            .is_some_and(|(_, query_id, _)| id == query_id)
        {
            self.revision_impact = None;
        }
    }

    /// Re-evaluates all open revisions in strict order: missing, pending, applied, stale (`REQ-0077`).
    pub fn refresh_revision_states(&mut self) {
        let Some(workspace) = self.revision_workspace.as_ref() else {
            return;
        };
        for draft in &mut self.drafts {
            let Some(base) = draft.revision_base().cloned() else {
                continue;
            };
            let count = workspace.definition_count(&draft.id);
            if count == 0 {
                draft.revision_state = Some(RevisionState::Missing);
                draft.workspace_version = None;
                draft.revision_source_issue = None;
                draft.reconciliation_required = true;
                continue;
            }
            if count > 1 {
                draft.revision_source_issue = Some(RevisionSourceIssue::Ambiguous);
                draft.workspace_version = None;
                draft.revision_state = Some(RevisionState::Stale);
                continue;
            }
            let supported = workspace.is_supported_source(&draft.id);
            draft.revision_source_issue = (!supported).then_some(RevisionSourceIssue::Unsupported);
            let Ok(current) = workspace.prepare_revision(&draft.id) else {
                draft.workspace_version = None;
                draft.revision_state = Some(RevisionState::Stale);
                continue;
            };
            let state = if current.sha256 == base.sha256 {
                RevisionState::Pending
            } else if base.matches_draft(
                &current,
                &draft.title,
                &draft.description,
                draft.format.to_core(),
            ) {
                RevisionState::Applied
            } else {
                RevisionState::Stale
            };
            draft.workspace_version = Some(current);
            draft.revision_state = Some(state);
        }
    }

    /// Keeps the active revision draft without changing its base or stale state (`REQ-0076`).
    pub fn keep_revision_draft(&mut self) -> bool {
        self.active_draft().and_then(Draft::revision_base).is_some()
    }

    /// Refreshes the displayed workspace version without changing base or draft text (`REQ-0076`).
    pub fn refresh_revision(&mut self) -> Result<&RevisionBase, String> {
        let idx = self.active_draft.ok_or("No active draft")?;
        let workspace = self
            .revision_workspace
            .as_ref()
            .ok_or("No workspace loaded")?;
        let draft = self.drafts.get_mut(idx).ok_or("No active draft")?;
        if draft.revision_base().is_none() {
            return Err("Active draft is not a revision".to_string());
        }
        let current = workspace.prepare_revision(&draft.id)?;
        draft.workspace_version = Some(current);
        Ok(draft
            .workspace_version
            .as_ref()
            .expect("workspace version was just set"))
    }

    /// Explicitly sets the current workspace version as the new base (`REQ-0076`, `REQ-0078`).
    pub fn reconcile_revision(&mut self) -> Result<RevisionState, String> {
        let idx = self.active_draft.ok_or("No active draft")?;
        let workspace = self
            .revision_workspace
            .as_ref()
            .ok_or("No workspace loaded")?;
        let id = {
            let draft = self.drafts.get(idx).ok_or("No active draft")?;
            if draft.revision_base().is_none() {
                return Err("Active draft is not a revision".to_string());
            }
            draft.id.clone()
        };
        let current = workspace.prepare_revision(&id)?;
        let draft = self.drafts.get_mut(idx).ok_or("No active draft")?;
        draft.set_revision_base(current.clone());
        draft.workspace_version = Some(current);
        draft.reconciliation_required = false;
        let supported = workspace.is_supported_source(&id);
        draft.revision_source_issue = (!supported).then_some(RevisionSourceIssue::Unsupported);
        draft.revision_state = Some(RevisionState::Pending);
        Ok(RevisionState::Pending)
    }

    /// True when the active draft is a missing revision that allows plain-text recovery (`REQ-0078`).
    pub fn can_copy_plain_text(&self) -> bool {
        self.active_draft()
            .is_some_and(|draft| draft.revision_state == Some(RevisionState::Missing))
    }

    /// Copies only the edited title and description as plain text (`REQ-0078`).
    pub fn copy_plain_text_with(&mut self, clipboard: &mut dyn Clipboard) -> Result<(), String> {
        self.record_command_dispatch(TimedCommand::Copy);
        let draft = self.active_draft().ok_or("No active draft")?;
        if draft.revision_state != Some(RevisionState::Missing) {
            return Err("Plain text copy is only for missing revisions".to_string());
        }
        let payload = if draft.description.is_empty() {
            draft.title.clone()
        } else {
            format!("{}\n\n{}", draft.title, draft.description)
        };
        self.write_clipboard_payload(payload, clipboard)
    }

    fn is_active_revision_missing(&self) -> bool {
        self.active_draft()
            .is_some_and(|draft| draft.revision_state == Some(RevisionState::Missing))
    }

    pub fn can_copy_id(&self) -> bool {
        if let Some(draft) = self.active_draft()
            && !draft.is_revision()
        {
            return match draft.mode {
                tracewerk_core::NewIdMode::Requirement => true,
                tracewerk_core::NewIdMode::Batch => !draft.reserved_ids.is_empty(),
                tracewerk_core::NewIdMode::Evidence => draft
                    .evidence_target_id
                    .as_deref()
                    .is_some_and(|s| !s.trim().is_empty()),
            };
        }
        self.selected_id().is_some() && !self.is_active_revision_missing()
    }

    pub fn can_copy_definition(&self) -> bool {
        (self.active_draft().is_some() || self.selected_requirement().is_some())
            && self.copy_definition_blocked_reason().is_none()
    }

    pub fn copy_definition_blocked_reason(&self) -> Option<String> {
        if let Some(draft) = self.active_draft() {
            if let Some(reason) = revision_copy_blocked_reason(draft) {
                return Some(reason);
            }
            if !draft.is_revision() {
                return self.new_id_preview().err();
            }
            return draft.render().err();
        }
        validate_definition(&self.selected_definition_fields()?)
            .err()
            .map(|err| err.to_string())
    }

    pub fn copy_id_with(&mut self, clipboard: &mut dyn Clipboard) -> Result<(), String> {
        self.record_command_dispatch(TimedCommand::Copy);
        if self.is_active_revision_missing() {
            return Err(
                "Requirement is missing from the workspace; only plain text copy is allowed"
                    .to_string(),
            );
        }
        let payload = if let Some(draft) = self.active_draft()
            && !draft.is_revision()
        {
            match draft.mode {
                tracewerk_core::NewIdMode::Requirement => draft.id.clone(),
                tracewerk_core::NewIdMode::Batch => {
                    if draft.reserved_ids.is_empty() {
                        return Err("No reserved batch IDs".to_string());
                    }
                    draft.reserved_ids.join("\n")
                }
                tracewerk_core::NewIdMode::Evidence => draft
                    .evidence_target_id
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .ok_or_else(|| "Select a requirement before copying".to_string())?,
            }
        } else {
            self.selected_id()
                .map(str::to_string)
                .ok_or_else(|| "No requirement or draft selected".to_string())?
        };
        let res = self.write_clipboard_payload(payload, clipboard);
        if res.is_ok() {
            self.pending_copy_closes_modal = false;
            self.record_copied_new_id();
        }
        res
    }

    pub fn copy_snippet_with(&mut self, clipboard: &mut dyn Clipboard) -> Result<(), String> {
        self.pending_copy_closes_modal = false;
        self.copy_definition_with(clipboard)
    }

    pub fn copy_and_close_with(&mut self, clipboard: &mut dyn Clipboard) -> Result<(), String> {
        self.record_command_dispatch(TimedCommand::Copy);
        if let Some(reason) = self.copy_definition_blocked_reason() {
            return Err(reason);
        }
        let rendered = if let Some(draft) = self.active_draft() {
            if !draft.is_revision() {
                self.new_id_preview()?.snippet
            } else {
                draft.render()?
            }
        } else {
            let fields = self
                .selected_definition_fields()
                .ok_or("No requirement or draft selected")?;
            render_definition(&fields, DefinitionFormat::Markdown).map_err(|err| err.to_string())?
        };
        self.pending_copy_closes_modal = true;
        match self.write_clipboard_payload(rendered, clipboard) {
            Ok(()) => {
                self.record_copied_new_id();
                self.close_new_id_modal();
                Ok(())
            }
            Err(err) => Err(err),
        }
    }

    pub fn copy_definition_with(&mut self, clipboard: &mut dyn Clipboard) -> Result<(), String> {
        self.record_command_dispatch(TimedCommand::Copy);
        if let Some(reason) = self.copy_definition_blocked_reason() {
            return Err(reason);
        }
        let rendered = if let Some(draft) = self.active_draft() {
            if !draft.is_revision() {
                self.new_id_preview()?.snippet
            } else {
                draft.render()?
            }
        } else {
            let fields = self
                .selected_definition_fields()
                .ok_or("No requirement or draft selected")?;
            render_definition(&fields, DefinitionFormat::Markdown).map_err(|err| err.to_string())?
        };
        let res = self.write_clipboard_payload(rendered, clipboard);
        if res.is_ok() {
            self.pending_copy_closes_modal = false;
            self.record_copied_new_id();
        }
        res
    }

    pub fn copy_link_with(
        &mut self,
        role: LinkRole,
        clipboard: &mut dyn Clipboard,
    ) -> Result<(), String> {
        self.record_command_dispatch(TimedCommand::Copy);
        if self.is_active_revision_missing() {
            return Err(
                "Requirement is missing from the workspace; only plain text copy is allowed"
                    .to_string(),
            );
        }
        if let Some(draft) = self.active_draft()
            && !draft.is_revision()
            && draft.mode == tracewerk_core::NewIdMode::Evidence
        {
            if !matches!(role, LinkRole::Arch | LinkRole::Impl | LinkRole::Ver) {
                return Err("Evidence links only support ARCH, IMPL, and VER".to_string());
            }
            let target_id = draft
                .evidence_target_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| "Select a requirement before copying evidence".to_string())?;
            let req = tracewerk_core::NewIdRequest {
                mode: tracewerk_core::NewIdMode::Evidence,
                evidence_target_id: Some(target_id.to_string()),
                evidence_role: Some(role),
                ..Default::default()
            };
            let res = tracewerk_core::prepare_new_id_from_report(
                self.manifest_path.as_deref(),
                self.report.as_ref(),
                &req,
            )
            .map_err(|diags| {
                diags
                    .into_iter()
                    .map(|d| d.to_string())
                    .collect::<Vec<_>>()
                    .join("; ")
            })?;
            return self.write_clipboard_payload(res.snippet, clipboard);
        }
        let id = if let Some(draft) = self.active_draft()
            && !draft.is_revision()
        {
            draft.id.clone()
        } else if let Some(id) = self.selected_id().map(str::to_string) {
            id
        } else {
            return Err("No requirement or draft selected".to_string());
        };
        let token = render_link(role, &id).map_err(|err| err.to_string())?;
        self.write_clipboard_payload(token, clipboard)
    }

    pub fn retry_copy_with(&mut self, clipboard: &mut dyn Clipboard) -> Result<(), String> {
        self.record_command_dispatch(TimedCommand::Copy);
        let Some(payload) = self.pending_copy_payload.clone() else {
            return Err("Nothing to retry".to_string());
        };
        let should_close = self.pending_copy_closes_modal;
        self.write_clipboard_payload(payload, clipboard)?;
        self.record_copied_new_id();
        if should_close {
            self.close_new_id_modal();
        }
        Ok(())
    }

    fn record_copied_new_id(&mut self) {
        let Some(draft) = self.active_draft() else {
            return;
        };
        if draft.is_revision() || draft.mode != tracewerk_core::NewIdMode::Requirement {
            return;
        }
        let id = draft.id.clone();
        if !self.pending_new_ids.contains(&id) {
            self.pending_new_ids.push(id.clone());
        }
        self.new_id_reload_notice = Some(crate::model::NewIdReloadNotice::Pending { id });
    }
}
