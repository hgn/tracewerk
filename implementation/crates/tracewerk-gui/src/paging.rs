//! Bounded paging for category drilldowns and violation lists, plus CLI-ordered
//! reference-to-fix stepping (`REQ-0119`, `REQ-0120`).

use std::collections::BTreeSet;

use tracewerk_core::report::ReportViolation;

use crate::model::ViewModel;

pub const DRILLDOWN_PAGE_SIZE: usize = 50;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageInfo {
    pub page: usize,
    pub page_size: usize,
    pub start: usize,
    pub end: usize,
    pub total: usize,
    pub has_prev: bool,
    pub has_next: bool,
}

impl PageInfo {
    pub fn range_label(&self) -> String {
        if self.total == 0 {
            "0 of 0".to_string()
        } else {
            format!("{}-{} of {}", self.start + 1, self.end, self.total)
        }
    }
}

pub fn page_bounds(total: usize, page: usize, page_size: usize) -> (PageInfo, usize, usize) {
    let size = page_size.max(1);
    if total == 0 {
        return (
            PageInfo {
                page: 0,
                page_size: size,
                start: 0,
                end: 0,
                total: 0,
                has_prev: false,
                has_next: false,
            },
            0,
            0,
        );
    }
    let page_count = total.div_ceil(size);
    let clamped_page = page.min(page_count.saturating_sub(1));
    let start = clamped_page * size;
    let end = (start + size).min(total);
    (
        PageInfo {
            page: clamped_page,
            page_size: size,
            start,
            end,
            total,
            has_prev: clamped_page > 0,
            has_next: clamped_page + 1 < page_count,
        },
        start,
        end,
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixReference {
    pub violation_index: usize,
    pub page: usize,
    pub code: String,
    pub target_id: String,
    pub file: String,
    pub line: u32,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViolationPage {
    pub page: PageInfo,
    pub items: Vec<ReportViolation>,
    pub fixable_count: usize,
    pub active_fix: Option<FixReference>,
    pub fix_complete: bool,
}

pub type ViolationKey = (String, String, u32, Option<String>, String);
type ViolationSig = (String, String, Option<String>, String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FixCursor {
    pub key: ViolationKey,
    pub predecessors: BTreeSet<ViolationKey>,
    pub successors: Vec<ViolationKey>,
}

pub fn is_fixable_violation(v: &ReportViolation) -> bool {
    v.code == "E_UNRESOLVED_REF" || v.code == "E_DEPRECATED_REF"
}

fn violation_key(v: &ReportViolation) -> ViolationKey {
    (
        v.code.clone(),
        v.file.clone(),
        v.line,
        v.target_id.clone(),
        v.message.clone(),
    )
}

fn violation_sig(v: &ReportViolation) -> ViolationSig {
    (
        v.code.clone(),
        v.file.clone(),
        v.target_id.clone(),
        v.message.clone(),
    )
}

fn sig_from_key(k: &ViolationKey) -> ViolationSig {
    (k.0.clone(), k.1.clone(), k.3.clone(), k.4.clone())
}

fn make_fix_cursor(fixables: &[(usize, &ReportViolation)], pos: usize) -> FixCursor {
    FixCursor {
        key: violation_key(fixables[pos].1),
        predecessors: fixables[..pos]
            .iter()
            .map(|(_, v)| violation_key(v))
            .collect(),
        successors: fixables[pos + 1..]
            .iter()
            .map(|(_, v)| violation_key(v))
            .collect(),
    }
}

fn find_surviving_successor(fixables: &[(usize, &ReportViolation)], cursor: &FixCursor) -> usize {
    for succ_key in &cursor.successors {
        if let Some(pos) = fixables
            .iter()
            .position(|(_, v)| violation_key(v) == *succ_key)
        {
            return pos;
        }
        let succ_sig = sig_from_key(succ_key);
        if let Some(pos) = fixables.iter().position(|(_, v)| {
            violation_sig(v) == succ_sig && !cursor.predecessors.contains(&violation_key(v))
        }) {
            return pos;
        }
    }
    fixables
        .iter()
        .position(|(_, v)| violation_key(v) > cursor.key)
        .unwrap_or(0)
}

fn fix_reference_from(index: usize, v: &ReportViolation) -> FixReference {
    FixReference {
        violation_index: index,
        page: index / DRILLDOWN_PAGE_SIZE,
        code: v.code.clone(),
        target_id: v.target_id.clone().unwrap_or_default(),
        file: v.file.clone(),
        line: v.line,
        message: v.message.clone(),
    }
}

impl ViewModel {
    pub fn open_violations(&mut self) {
        if self.violations_open {
            return;
        }
        let dispatch_ms = self.command_dispatch_time();
        self.violations_open = true;
        self.commit_command_dispatch(crate::model::TimedCommand::Drilldown, dispatch_ms);
    }

    pub fn close_violations(&mut self) {
        self.violations_open = false;
    }

    pub fn violations_open(&self) -> bool {
        self.violations_open
    }

    pub fn violation_page(&self) -> Option<ViolationPage> {
        self.report()?;
        if !self.violations_open {
            return None;
        }
        let violations = self.violations();
        let (page, start, end) =
            page_bounds(violations.len(), self.violations_page, DRILLDOWN_PAGE_SIZE);
        let items = violations[start..end].to_vec();
        self.cache
            .with_state(|state| state.metrics.violation_rows_built += items.len());
        let fixable_count = violations
            .iter()
            .filter(|v| is_fixable_violation(v))
            .count();
        let active_fix = self.active_fix_reference();
        let fix_complete = self.fix_session_active && fixable_count == 0;
        Some(ViolationPage {
            page,
            items,
            fixable_count,
            active_fix,
            fix_complete,
        })
    }

    pub fn violations_next_page(&mut self) {
        let total = self.violations().len();
        let page_count = total.div_ceil(DRILLDOWN_PAGE_SIZE);
        if self.violations_page + 1 < page_count {
            self.violations_page += 1;
        }
    }

    pub fn violations_prev_page(&mut self) {
        self.violations_page = self.violations_page.saturating_sub(1);
    }

    pub fn set_violations_page(&mut self, page: usize) {
        let (info, _, _) = page_bounds(self.violations().len(), page, DRILLDOWN_PAGE_SIZE);
        self.violations_page = info.page;
    }

    pub fn remaining_references_to_fix(&self) -> usize {
        self.violations()
            .iter()
            .filter(|v| is_fixable_violation(v))
            .count()
    }

    pub fn active_fix_reference(&self) -> Option<FixReference> {
        let cursor = self.active_fix.as_ref()?;
        self.violations()
            .iter()
            .enumerate()
            .find(|(_, v)| is_fixable_violation(v) && violation_key(v) == cursor.key)
            .map(|(ix, v)| fix_reference_from(ix, v))
    }

    pub fn next_reference_to_fix(&mut self) -> Option<FixReference> {
        self.report()?;
        self.violations_open = true;
        self.fix_session_active = true;
        let fixables: Vec<(usize, &ReportViolation)> = self
            .violations()
            .iter()
            .enumerate()
            .filter(|(_, v)| is_fixable_violation(v))
            .collect();
        if fixables.is_empty() {
            self.active_fix = None;
            return None;
        }
        let next_pos = match &self.active_fix {
            None => 0,
            Some(cursor) => {
                if let Some(pos) = fixables
                    .iter()
                    .position(|(_, v)| violation_key(v) == cursor.key)
                {
                    (pos + 1) % fixables.len()
                } else {
                    fixables
                        .iter()
                        .position(|(_, v)| violation_key(v) > cursor.key)
                        .unwrap_or(0)
                }
            }
        };
        let (ix, v) = fixables[next_pos];
        let fix_ref = fix_reference_from(ix, v);
        let next_cursor = make_fix_cursor(&fixables, next_pos);
        self.violations_page = fix_ref.page;
        self.active_fix = Some(next_cursor);
        Some(fix_ref)
    }

    pub(crate) fn reconcile_fix_after_reload(&mut self) {
        if self.report.is_none() {
            self.active_fix = None;
            self.fix_session_active = false;
            self.violations_page = 0;
            return;
        }
        let (info, _, _) = page_bounds(
            self.violations().len(),
            self.violations_page,
            DRILLDOWN_PAGE_SIZE,
        );
        self.violations_page = info.page;

        let Some(cursor) = self.active_fix.clone() else {
            return;
        };
        let fixables: Vec<(usize, &ReportViolation)> = self
            .violations()
            .iter()
            .enumerate()
            .filter(|(_, v)| is_fixable_violation(v))
            .collect();
        if fixables.is_empty() {
            self.active_fix = None;
            return;
        }
        let next_pos = if let Some(pos) = fixables
            .iter()
            .position(|(_, v)| violation_key(v) == cursor.key)
        {
            pos
        } else {
            find_surviving_successor(&fixables, &cursor)
        };
        let (ix, _) = fixables[next_pos];
        let next_cursor = make_fix_cursor(&fixables, next_pos);
        self.violations_page = ix / DRILLDOWN_PAGE_SIZE;
        self.active_fix = Some(next_cursor);
    }
}
