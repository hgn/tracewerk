//! Source ownership and evidence provenance query (`REQ-0138`, `REQ-0141`).

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use quick_xml::Reader;
use quick_xml::events::Event;
use serde::Serialize;

use crate::check::check_workspace_with_workers;
use crate::error::Diagnostic;
use crate::manifest::{Manifest, SourceKind, load_manifest};
use crate::report::{CheckReport, ReportRequirement, build_check_report};
use crate::revision::RevisionWorkspace;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EvidenceLocation {
    pub file: String,
    pub line: u32,
    pub role: String,
    pub editability: String,
    pub owner: Option<String>,
    pub last_change: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TestcaseProvenance {
    pub classname: String,
    pub name: String,
    pub outcome: String,
    pub report_reason: Option<String>,
    pub report_location: Option<EvidenceLocation>,
    pub source_location: Option<EvidenceLocation>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RequirementProvenance {
    pub id: String,
    pub title: String,
    pub owner: Option<String>,
    pub last_change: Option<String>,
    pub def_location: EvidenceLocation,
    pub evidence_locations: Vec<EvidenceLocation>,
    pub testcases: Vec<TestcaseProvenance>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProvenanceQuery {
    pub id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProvenanceResult {
    pub requirements: Vec<RequirementProvenance>,
}

#[derive(Debug, Clone)]
pub(crate) struct JunitCaseInfo {
    pub file: String,
    pub line: u32,
    pub reason: Option<String>,
}

pub(crate) struct ProvenanceIndex<'a> {
    workspace: Option<&'a RevisionWorkspace>,
    junit_cases: BTreeMap<(String, String), JunitCaseInfo>,
    file_lines: BTreeMap<String, Vec<String>>,
}

impl<'a> ProvenanceIndex<'a> {
    pub(crate) fn build(workspace: Option<&'a RevisionWorkspace>) -> Self {
        let mut junit_cases = BTreeMap::new();
        if let Some(ws) = workspace
            && let Some(root) = ws.root()
        {
            for (rel_path, kind) in ws.source_kinds() {
                if *kind == SourceKind::Junit {
                    collect_junit_cases(root, rel_path, &mut junit_cases);
                }
            }
        }
        Self {
            workspace,
            junit_cases,
            file_lines: BTreeMap::new(),
        }
    }

    pub(crate) fn artifact_owner_and_change(&self, file: &str) -> (Option<String>, Option<String>) {
        let Some(manifest) = self.workspace.and_then(|ws| ws.manifest()) else {
            return (None, None);
        };
        artifact_owner_and_change_from_manifest(manifest, file)
    }

    pub(crate) fn editability(&self, file: &str) -> &'static str {
        match self
            .workspace
            .and_then(|ws| ws.source_kinds().get(file).copied())
        {
            Some(SourceKind::Junit) => "generated",
            Some(_) => "editable",
            None => {
                if file.ends_with(".xml") {
                    "generated"
                } else {
                    "editable"
                }
            }
        }
    }

    pub(crate) fn junit_case(&self, classname: &str, name: &str) -> Option<&JunitCaseInfo> {
        self.junit_cases
            .get(&(classname.to_string(), name.to_string()))
    }

    pub(crate) fn find_testcase_source(
        &mut self,
        req: &ReportRequirement,
        tc_name: &str,
    ) -> Option<EvidenceLocation> {
        if tc_name.is_empty() || tc_name == format!("TW_VER_{}", req.id) {
            return None;
        }
        let root = self.workspace.and_then(|ws| ws.root())?;
        let mut candidates: Vec<String> = req
            .ver_static_links
            .iter()
            .filter(|l| self.editability(&l.file) == "editable")
            .map(|l| l.file.clone())
            .collect();
        candidates.sort();
        candidates.dedup();

        for file in candidates {
            if !self.file_lines.contains_key(&file) {
                let full_path = root.join(&file);
                let lines = fs::read_to_string(&full_path)
                    .map(|text| {
                        text.replace("\r\n", "\n")
                            .lines()
                            .map(str::to_string)
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                self.file_lines.insert(file.clone(), lines);
            }
            if let Some(lines) = self.file_lines.get(&file) {
                for (idx, line) in lines.iter().enumerate() {
                    if is_testcase_definition_line(line, tc_name) {
                        let (owner, last_change) = self.artifact_owner_and_change(&file);
                        return Some(EvidenceLocation {
                            file,
                            line: u32::try_from(idx + 1).unwrap_or(u32::MAX),
                            role: "VER".to_string(),
                            editability: "editable".to_string(),
                            owner,
                            last_change,
                        });
                    }
                }
            }
        }
        None
    }
}

pub(crate) fn artifact_owner_and_change_from_manifest(
    manifest: &Manifest,
    file: &str,
) -> (Option<String>, Option<String>) {
    let Some(meta) = manifest.artifacts.get(file) else {
        return (None, None);
    };
    let owner = meta
        .owner
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let last_change = meta
        .last_change
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    (owner, last_change)
}

pub(crate) fn requirement_owner_and_change(
    req: &ReportRequirement,
) -> (Option<String>, Option<String>) {
    let owner = req
        .attributes
        .get("owner")
        .map(String::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let last_change = req
        .attributes
        .get("last_change")
        .map(String::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    (owner, last_change)
}

fn is_comment_line(trimmed: &str) -> bool {
    trimmed.is_empty()
        || trimmed.starts_with('#')
        || trimmed.starts_with("//")
        || trimmed.starts_with("/*")
        || trimmed.starts_with('*')
        || trimmed.starts_with("--")
        || trimmed.starts_with("<!--")
}

fn is_testcase_definition_line(line: &str, tc_name: &str) -> bool {
    let trimmed = line.trim_start();
    if is_comment_line(trimmed) {
        return false;
    }
    for prefix in [
        "def ",
        "async def ",
        "fn ",
        "pub fn ",
        "async fn ",
        "pub async fn ",
        "function ",
        "async function ",
        "func ",
        "void ",
        "public void ",
    ] {
        if let Some(rest) = trimmed.strip_prefix(prefix) {
            let rest = rest.trim_start();
            if let Some(after_name) = rest.strip_prefix(tc_name) {
                let next = after_name.trim_start();
                if next.starts_with('(') || next.starts_with('<') {
                    return true;
                }
            }
        }
    }
    for runner in ["test(", "it(", "TEST(", "TEST_F("] {
        if let Some(rest) = trimmed.strip_prefix(runner)
            && contains_whole_identifier(rest, tc_name)
        {
            return true;
        }
    }
    false
}

fn contains_whole_identifier(haystack: &str, needle: &str) -> bool {
    let mut start = 0;
    while let Some(pos) = haystack[start..].find(needle) {
        let abs = start + pos;
        let before_ok = haystack[..abs]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_ascii_alphanumeric() && c != '_');
        let after_ok = haystack[abs + needle.len()..]
            .chars()
            .next()
            .is_none_or(|c| !c.is_ascii_alphanumeric() && c != '_');
        if before_ok && after_ok {
            return true;
        }
        start = abs + needle.len();
    }
    false
}

fn line_starts(text: &str) -> Vec<usize> {
    std::iter::once(0)
        .chain(text.match_indices('\n').map(|(at, _)| at + 1))
        .collect()
}

fn line_at_offset(starts: &[usize], offset: usize) -> u32 {
    let count = starts.partition_point(|&start| start <= offset);
    u32::try_from(count).unwrap_or(u32::MAX).max(1)
}

fn collect_junit_cases(
    root: &Path,
    rel_path: &str,
    out: &mut BTreeMap<(String, String), JunitCaseInfo>,
) {
    let Ok(text) = fs::read_to_string(root.join(rel_path)) else {
        return;
    };
    let starts = line_starts(&text);
    let mut reader = Reader::from_str(&text);
    reader.config_mut().trim_text(true);

    struct ActiveCase {
        classname: String,
        name: String,
        line: u32,
        depth: usize,
        in_reason_tag: bool,
        reason: Option<String>,
    }

    let mut current: Option<ActiveCase> = None;

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let tag = e.name();
                if current.is_none() && tag.as_ref() == b"testcase" {
                    let pos = usize::try_from(reader.buffer_position()).unwrap_or(0);
                    let line = line_at_offset(&starts, pos.saturating_sub(1));
                    let (classname, name) = parse_testcase_attrs(&e);
                    current = Some(ActiveCase {
                        classname,
                        name,
                        line,
                        depth: 1,
                        in_reason_tag: false,
                        reason: None,
                    });
                } else if let Some(case) = current.as_mut() {
                    case.depth += 1;
                    if matches!(tag.as_ref(), b"failure" | b"error" | b"skipped") {
                        case.in_reason_tag = true;
                        if case.reason.is_none() {
                            case.reason = parse_message_attr(&e);
                        }
                    }
                }
            }
            Ok(Event::Empty(e)) => {
                let tag = e.name();
                if current.is_none() && tag.as_ref() == b"testcase" {
                    let pos = usize::try_from(reader.buffer_position()).unwrap_or(0);
                    let line = line_at_offset(&starts, pos.saturating_sub(1));
                    let (classname, name) = parse_testcase_attrs(&e);
                    out.entry((classname, name)).or_insert(JunitCaseInfo {
                        file: rel_path.to_string(),
                        line,
                        reason: None,
                    });
                } else if let Some(case) = current.as_mut()
                    && matches!(tag.as_ref(), b"failure" | b"error" | b"skipped")
                    && case.reason.is_none()
                {
                    case.reason = parse_message_attr(&e);
                }
            }
            Ok(Event::Text(t)) => {
                if let Some(case) = current.as_mut()
                    && case.in_reason_tag
                    && case.reason.is_none()
                    && let Ok(decoded) = t.decode()
                {
                    let trimmed = decoded.replace("\r\n", "\n").trim().to_string();
                    if !trimmed.is_empty() {
                        case.reason = Some(trimmed);
                    }
                }
            }
            Ok(Event::End(e)) => {
                if let Some(case) = current.as_mut() {
                    if matches!(e.name().as_ref(), b"failure" | b"error" | b"skipped") {
                        case.in_reason_tag = false;
                    }
                    case.depth = case.depth.saturating_sub(1);
                    if case.depth == 0
                        && let Some(finished) = current.take()
                    {
                        out.entry((finished.classname, finished.name))
                            .or_insert(JunitCaseInfo {
                                file: rel_path.to_string(),
                                line: finished.line,
                                reason: finished.reason,
                            });
                    }
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
}

fn parse_testcase_attrs(e: &quick_xml::events::BytesStart<'_>) -> (String, String) {
    let mut classname = String::new();
    let mut name = String::new();
    for attr in e.attributes().flatten() {
        let Ok(val) = attr.normalized_value(quick_xml::XmlVersion::default()) else {
            continue;
        };
        match attr.key.as_ref() {
            b"classname" => classname = val.trim().to_string(),
            b"name" => name = val.trim().to_string(),
            _ => {}
        }
    }
    (classname, name)
}

fn parse_message_attr(e: &quick_xml::events::BytesStart<'_>) -> Option<String> {
    for attr in e.attributes().flatten() {
        if attr.key.as_ref() == b"message"
            && let Ok(val) = attr.normalized_value(quick_xml::XmlVersion::default())
        {
            let trimmed = val.replace("\r\n", "\n").trim().to_string();
            if !trimmed.is_empty() {
                return Some(trimmed);
            }
        }
    }
    None
}

pub fn query_evidence_provenance(
    report: &CheckReport,
    workspace: Option<&RevisionWorkspace>,
    query: &ProvenanceQuery,
) -> ProvenanceResult {
    let mut index = ProvenanceIndex::build(workspace);
    let mut requirements = Vec::new();
    let filter_id = query.id.as_deref().map(str::trim).filter(|s| !s.is_empty());

    for req in &report.requirements {
        if let Some(target_id) = filter_id
            && req.id != target_id
        {
            continue;
        }
        let (req_owner, req_last_change) = requirement_owner_and_change(req);
        let (def_file_owner, def_file_change) = index.artifact_owner_and_change(&req.file);
        let def_location = EvidenceLocation {
            file: req.file.clone(),
            line: req.line,
            role: "DEF".to_string(),
            editability: index.editability(&req.file).to_string(),
            owner: def_file_owner.or_else(|| req_owner.clone()),
            last_change: def_file_change.or_else(|| req_last_change.clone()),
        };

        let mut evidence_locations = Vec::new();
        for link in &req.arch_links {
            let (owner, last_change) = index.artifact_owner_and_change(&link.file);
            evidence_locations.push(EvidenceLocation {
                file: link.file.clone(),
                line: link.line,
                role: "ARCH".to_string(),
                editability: index.editability(&link.file).to_string(),
                owner,
                last_change,
            });
        }
        for link in &req.impl_links {
            let (owner, last_change) = index.artifact_owner_and_change(&link.file);
            evidence_locations.push(EvidenceLocation {
                file: link.file.clone(),
                line: link.line,
                role: "IMPL".to_string(),
                editability: index.editability(&link.file).to_string(),
                owner,
                last_change,
            });
        }
        for link in &req.ver_static_links {
            let (owner, last_change) = index.artifact_owner_and_change(&link.file);
            evidence_locations.push(EvidenceLocation {
                file: link.file.clone(),
                line: link.line,
                role: "VER".to_string(),
                editability: index.editability(&link.file).to_string(),
                owner,
                last_change,
            });
        }
        evidence_locations.sort_by(|a, b| {
            a.role
                .cmp(&b.role)
                .then_with(|| a.file.cmp(&b.file))
                .then_with(|| a.line.cmp(&b.line))
        });

        let mut testcases = Vec::new();
        for tc in &req.ver_tests {
            let junit_info = index.junit_case(&tc.classname, &tc.name).cloned();
            let report_location = junit_info.as_ref().map(|info| {
                let (owner, last_change) = index.artifact_owner_and_change(&info.file);
                EvidenceLocation {
                    file: info.file.clone(),
                    line: info.line,
                    role: "JUNIT".to_string(),
                    editability: "generated".to_string(),
                    owner,
                    last_change,
                }
            });
            let source_location = index.find_testcase_source(req, &tc.name);
            testcases.push(TestcaseProvenance {
                classname: tc.classname.clone(),
                name: tc.name.clone(),
                outcome: tc.outcome.to_string(),
                report_reason: junit_info.and_then(|info| info.reason),
                report_location,
                source_location,
            });
        }

        requirements.push(RequirementProvenance {
            id: req.id.clone(),
            title: req.title.clone(),
            owner: req_owner,
            last_change: req_last_change,
            def_location,
            evidence_locations,
            testcases,
        });
    }

    ProvenanceResult { requirements }
}

pub fn query_evidence_provenance_workspace(
    manifest_path: &Path,
    query: &ProvenanceQuery,
) -> Result<ProvenanceResult, Vec<Diagnostic>> {
    let manifest = load_manifest(manifest_path).map_err(|d| vec![d])?;
    let root = manifest_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let outcome = check_workspace_with_workers(root, &manifest, Some(0));
    let Some(report) = build_check_report(&outcome) else {
        return Err(outcome.diagnostics);
    };
    let workspace = RevisionWorkspace::from_check_with_manifest(outcome, root, &manifest);
    Ok(query_evidence_provenance(
        &report,
        workspace.as_ref(),
        query,
    ))
}
