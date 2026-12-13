use tracewerk_core::ImpactDirection;
use tracewerk_core::ImpactReport;
use tracewerk_core::RevisionWorkspace;

use super::{Draft, FocusTarget, ViewModel};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RevisionImpact {
    Loading,
    Ready(ImpactReport),
    Failed(String),
}

pub struct RevisionImpactRequest {
    number: u64,
    id: String,
    workspace: RevisionWorkspace,
}

pub struct RevisionImpactResult {
    number: u64,
    state: RevisionImpact,
}

impl RevisionImpactRequest {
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
            state,
        }
    }
}

impl ViewModel {
    /// Opens the selected workspace requirement in a session-only revision (REQ-0073).
    pub fn revise_selected(&mut self) -> Result<&Draft, String> {
        let id = self
            .selected_requirement()
            .ok_or("No requirement selected")?
            .id
            .clone();
        if !self.select_draft(&id) {
            let workspace = self
                .revision_workspace
                .as_ref()
                .ok_or("No workspace loaded")?;
            let base = workspace.prepare_revision(&id)?;
            self.drafts.push(Draft::from_revision(base));
            self.active_draft = Some(self.drafts.len() - 1);
        }
        self.overview_shown = false;
        self.set_focus(FocusTarget::DraftTitle);
        self.sync_legacy_draft_flags();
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
        self.impact_request_id += 1;
        let number = self.impact_request_id;
        self.revision_impact = Some((number, id.clone(), RevisionImpact::Loading));
        Some(RevisionImpactRequest {
            number,
            id,
            workspace,
        })
    }

    pub fn finish_revision_impact(&mut self, result: RevisionImpactResult) {
        if let Some((number, _, state)) = &mut self.revision_impact
            && *number == result.number
        {
            *state = result.state;
        }
    }

    pub fn revision_impact(&self) -> Option<&RevisionImpact> {
        let (_, id, state) = self.revision_impact.as_ref()?;
        (self.active_draft()?.id == *id && self.selected_id()? == id).then_some(state)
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
}
