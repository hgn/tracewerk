//! Overview drilldowns, global jump (Ctrl+K), and core query helpers on `ViewModel` (`REQ-0128`, `REQ-0129`, `REQ-0141`).

use std::collections::BTreeSet;

use tracewerk_core::MatrixQuery;
use tracewerk_core::MatrixResult;
use tracewerk_core::OverviewQuery;
use tracewerk_core::OverviewResult;
use tracewerk_core::RepairGroupBy;
use tracewerk_core::RepairsQuery;
use tracewerk_core::RepairsResult;
use tracewerk_core::TraceDepth;
use tracewerk_core::TraceDirection;
use tracewerk_core::TraceQuery;
use tracewerk_core::TraceResult;
use tracewerk_core::ops_code;
use tracewerk_core::query_matrix_with_workspace;
use tracewerk_core::query_overview;
use tracewerk_core::query_repairs_with_workspace;
use tracewerk_core::query_trace_with_workspace;
use tracewerk_core::report::ReportRequirement;

use super::work_modes::{GlobalJumpMatch, OverviewHealthCard, SetupSource, WorkMode};
use crate::model::{ViewModel, WorkspaceState};

impl ViewModel {
    /// Computes the workspace overview by delegating directly to `tracewerk_core::query_overview`.
    pub fn workspace_overview(&self) -> Option<OverviewResult> {
        let report = self.report.as_ref()?;
        let query = OverviewQuery {
            active_id: self.selected.clone(),
            priority_limit: None,
        };
        Some(query_overview(report, &self.manifest_groups, &query))
    }

    /// Follows one of the four overview health cards into its matching scope or requirement.
    pub fn open_overview_health_card(&mut self, card: OverviewHealthCard) -> bool {
        let Some(overview) = self.workspace_overview() else {
            return false;
        };
        self.push_navigation_snapshot();
        self.overview_shown = false;
        self.active_category = None;
        self.repair_category_filter = None;
        self.arch_links_open = false;
        self.active_draft = None;
        self.draft_active = false;

        match card {
            OverviewHealthCard::Coverage => {
                self.active_work_mode = Some(WorkMode::Specify);
                if overview.coverage.uncovered > 0 {
                    self.set_category_health_filter(Some("uncovered"));
                } else {
                    self.set_category_health_filter(None);
                }
                if let Some(first) = self
                    .requirements()
                    .iter()
                    .find(|r| !r.covered && r.status != "deprecated")
                    .or_else(|| self.requirements().first())
                    .map(|r| r.id.clone())
                {
                    self.selected = Some(first);
                    self.focused_graph_node = self.selected.clone();
                }
            }
            OverviewHealthCard::FailedTests => {
                self.active_work_mode = Some(WorkMode::Repair);
                self.repair_category_filter = Some("failed".to_string());
                self.set_category_health_filter(Some("failed"));
                if let Some(first) = self
                    .requirements()
                    .iter()
                    .find(|r| r.verification_state.label() == "failed")
                    .map(|r| r.id.clone())
                {
                    self.selected = Some(first);
                    self.focused_graph_node = self.selected.clone();
                }
            }
            OverviewHealthCard::SkippedTests => {
                self.active_work_mode = Some(WorkMode::Repair);
                self.repair_category_filter = Some("skipped".to_string());
                self.set_category_health_filter(Some("skipped"));
                if let Some(first) = self
                    .requirements()
                    .iter()
                    .find(|r| r.verification_state.label() == "skipped")
                    .map(|r| r.id.clone())
                {
                    self.selected = Some(first);
                    self.focused_graph_node = self.selected.clone();
                }
            }
            OverviewHealthCard::StructuralFindings => {
                self.active_work_mode = Some(WorkMode::Repair);
                self.repair_category_filter = Some("structural_finding".to_string());
                self.violations_open = true;
                self.violations_page = 0;
                if let Some(first) = self
                    .report
                    .as_ref()
                    .and_then(|r| r.violations.iter().find_map(|v| v.target_id.clone()))
                {
                    self.selected = Some(first);
                    self.focused_graph_node = self.selected.clone();
                }
            }
        }
        self.reveal_selected();
        if self.active_work_mode == Some(WorkMode::Repair) {
            self.refresh_repair_queue(false);
        }
        true
    }

    /// Follows one of the four overview flow bands into its matching mode, filter, and sample ID.
    pub fn open_overview_flow_band(&mut self, band_key: &str) -> bool {
        let Some(overview) = self.workspace_overview() else {
            return false;
        };
        let Some(band) = overview.flow.bands.into_iter().find(|b| b.key == band_key) else {
            return false;
        };
        let mode = WorkMode::from_key(&band.target_mode).unwrap_or(WorkMode::Trace);
        self.push_navigation_snapshot();
        self.active_work_mode = Some(mode);
        self.repair_category_filter = if mode == WorkMode::Repair {
            band.health_filter
                .as_deref()
                .filter(|f| *f == "failed" || *f == "skipped" || *f == "structural_finding")
                .map(str::to_string)
        } else {
            None
        };
        self.overview_shown = false;
        self.active_category = None;
        self.violations_open = false;
        self.arch_links_open = false;
        self.active_draft = None;
        self.draft_active = false;
        self.set_category_health_filter(band.health_filter.as_deref());
        if let Some(sample_id) = band.sample_id {
            self.selected = Some(sample_id);
            self.focused_graph_node = self.selected.clone();
        }
        self.reveal_selected();
        if mode == WorkMode::Repair {
            self.refresh_repair_queue(false);
        }
        true
    }

    /// Follows a priority queue item into Repair (or Trace) with that requirement selected.
    pub fn open_overview_priority_item(&mut self, id: &str) -> bool {
        if !self.cache.has_requirement(id) {
            return false;
        }
        self.push_navigation_snapshot();
        self.active_work_mode = Some(WorkMode::Repair);
        self.repair_category_filter = None;
        self.overview_shown = false;
        self.active_category = None;
        self.violations_open = false;
        self.arch_links_open = false;
        self.active_draft = None;
        self.draft_active = false;
        self.selected = Some(id.to_string());
        self.focused_graph_node = self.selected.clone();
        self.reveal_selected();
        true
    }

    /// Follows the active context card into Trace with the active requirement selected.
    pub fn open_overview_active_context(&mut self) -> bool {
        let Some(overview) = self.workspace_overview() else {
            return false;
        };
        let Some(ctx) = overview.active_context else {
            return false;
        };
        self.push_navigation_snapshot();
        self.active_work_mode = Some(WorkMode::Trace);
        self.repair_category_filter = None;
        self.overview_shown = false;
        self.active_category = None;
        self.violations_open = false;
        self.arch_links_open = false;
        self.active_draft = None;
        self.draft_active = false;
        self.selected = Some(ctx.id);
        self.focused_graph_node = self.selected.clone();
        self.reveal_selected();
        true
    }

    pub fn open_global_jump(&mut self) -> bool {
        if self.workspace_state() != WorkspaceState::Ready {
            return false;
        }
        self.global_jump_open = true;
        true
    }

    pub fn close_global_jump(&mut self) {
        self.global_jump_open = false;
        self.global_jump_query.clear();
    }

    pub fn global_jump_open(&self) -> bool {
        self.global_jump_open
    }

    pub fn global_jump_query(&self) -> &str {
        &self.global_jump_query
    }

    pub fn set_global_jump_query(&mut self, query: &str) {
        self.global_jump_query = query.to_string();
    }

    /// Returns bounded deterministic matches across Tracewerk ID, OPS code, title, and category path.
    pub fn global_jump_results(&self) -> Vec<GlobalJumpMatch> {
        let query = self.global_jump_query.trim().to_ascii_lowercase();
        let reqs = self.requirements();
        let mut ranked: Vec<(u8, &ReportRequirement, Option<String>, Option<String>)> = Vec::new();
        let mut seen_ids = BTreeSet::new();

        for req in reqs {
            if !seen_ids.insert(req.id.as_str()) {
                continue;
            }
            let ops_code = ops_code(req);
            let group = req
                .attributes
                .get("group")
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .map(str::to_string);

            if query.is_empty() {
                ranked.push((3, req, ops_code, group));
                continue;
            }

            let id_lower = req.id.to_ascii_lowercase();
            let ops_lower = ops_code.as_deref().map(str::to_ascii_lowercase);
            let title_lower = req.title.to_ascii_lowercase();
            let group_lower = group.as_deref().map(str::to_ascii_lowercase);

            let rank = if id_lower == query || ops_lower.as_deref() == Some(query.as_str()) {
                0
            } else if id_lower.starts_with(&query)
                || ops_lower
                    .as_deref()
                    .is_some_and(|ops| ops.starts_with(&query))
            {
                1
            } else if id_lower.contains(&query)
                || ops_lower.as_deref().is_some_and(|ops| ops.contains(&query))
                || title_lower.contains(&query)
                || group_lower.as_deref().is_some_and(|g| g.contains(&query))
            {
                2
            } else {
                continue;
            };
            ranked.push((rank, req, ops_code, group));
        }

        ranked.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.id.cmp(&b.1.id)));
        ranked
            .into_iter()
            .take(20)
            .map(|(_, req, ops_code, group)| GlobalJumpMatch {
                id: req.id.clone(),
                ops_code,
                title: req.title.clone(),
                group,
                verification_state: req.verification_state.label(),
            })
            .collect()
    }

    /// Jumps to a requirement selected from Ctrl+K, closing the palette and preserving Back state.
    pub fn activate_global_jump_match(&mut self, id: &str) -> bool {
        if !self.cache.has_requirement(id) {
            return false;
        }
        self.push_navigation_snapshot();
        self.global_jump_open = false;
        self.global_jump_query.clear();
        self.overview_shown = false;
        if self.active_work_mode.is_none() {
            self.active_work_mode = Some(WorkMode::Trace);
        }
        self.active_draft = None;
        self.draft_active = false;
        self.selected = Some(id.to_string());
        self.focused_graph_node = self.selected.clone();
        self.reveal_selected();
        true
    }

    pub fn repair_category_filter(&self) -> Option<&str> {
        self.repair_category_filter.as_deref()
    }

    pub fn set_repair_category_filter(&mut self, filter: Option<&str>) {
        self.repair_category_filter = filter.map(str::to_string);
        self.refresh_repair_queue(false);
    }

    /// Returns the layered trace result for the currently selected requirement (or first requirement).
    pub fn layered_trace(
        &self,
        depth: TraceDepth,
        direction: TraceDirection,
    ) -> Option<TraceResult> {
        let report = self.report.as_ref()?;
        let focus_id = self
            .selected
            .clone()
            .or_else(|| report.requirements.first().map(|r| r.id.clone()))?;
        query_trace_with_workspace(
            report,
            self.revision_workspace.as_ref(),
            &TraceQuery {
                focus_id,
                depth,
                direction,
            },
        )
        .ok()
    }

    /// Returns the actionable repair queue from core, optionally filtered by category.
    pub fn repair_queue(
        &self,
        search: Option<&str>,
        group_by: RepairGroupBy,
    ) -> Option<RepairsResult> {
        let report = self.report.as_ref()?;
        Some(query_repairs_with_workspace(
            report,
            self.revision_workspace.as_ref(),
            &RepairsQuery {
                search: search.map(str::to_string),
                category: self.repair_category_filter.clone(),
                group_by,
                page: None,
                page_size: Some(200),
            },
        ))
    }

    /// Returns the coverage matrix from core for the Release view.
    pub fn coverage_matrix(&self, query: &MatrixQuery) -> Option<MatrixResult> {
        let report = self.report.as_ref()?;
        Some(query_matrix_with_workspace(
            report,
            self.revision_workspace.as_ref(),
            query,
        ))
    }

    /// Returns `(manifest_path, configured_group_count, diagnostics)` for the Setup view.
    pub fn setup_summary(&self) -> (Option<String>, usize, Vec<String>) {
        (
            self.manifest_path.as_ref().map(|p| p.display().to_string()),
            self.manifest_groups.len(),
            self.diagnostics.clone(),
        )
    }

    /// Returns the configured manifest sources and their include/exclude rules for the Setup view.
    pub fn setup_sources(&self) -> &[SetupSource] {
        &self.manifest_sources
    }
}
