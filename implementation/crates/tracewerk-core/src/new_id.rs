//! Headless New ID draft preparation: collision-checked IDs, title matching,
//! snippet rendering, and paste-target suggestion (`REQ-0146`..`REQ-0150`, `REQ-0154`).

use std::collections::BTreeSet;
use std::fs;
use std::path::{Component, Path};

use serde::{Deserialize, Serialize};

use crate::check::check_workspace_with_workers;
use crate::error::{Diagnostic, E_CLI, E_IO};
use crate::id::generate_id;
use crate::manifest::{Manifest, SourceKind, load_manifest};
use crate::model::LinkRole;
use crate::render::{DefinitionFields, DefinitionFormat, render_link, render_new_definition};
use crate::report::{CheckReport, ReportRequirement, build_check_report};
use crate::tokens::is_tracewerk_id;

const MAX_COLLISION_RETRIES: usize = 64;
const MIN_BATCH_COUNT: usize = 2;
const MAX_BATCH_COUNT: usize = 20;

/// Draft mode for New ID preparation (`REQ-0146`, `REQ-0147`, `REQ-0148`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NewIdMode {
    #[default]
    Requirement,
    Evidence,
    Batch,
}

/// Output format for the prepared snippet (`REQ-0150`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NewIdFormat {
    #[default]
    Markdown,
    Yaml,
    Id,
}

/// Match strength against an existing workspace requirement title (`REQ-0149`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TitleMatchKind {
    Exact,
    Similar,
}

/// Existing workspace requirement matching the current draft title (`REQ-0149`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TitleMatch {
    pub kind: TitleMatchKind,
    pub title: String,
    pub id: String,
    pub file: String,
    pub line: u32,
}

/// Suggested insertion location for a prepared snippet (`REQ-0151`, `REQ-0154`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PasteTarget {
    pub file: String,
    pub line: u32,
}

/// Input parameters for preparing a New ID draft (`REQ-0154`).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NewIdRequest {
    pub mode: NewIdMode,
    pub format: NewIdFormat,
    pub title: String,
    pub description: String,
    pub category: Option<String>,
    pub parent_id: Option<String>,
    pub evidence_target_id: Option<String>,
    pub evidence_role: Option<LinkRole>,
    pub batch_count: Option<usize>,
    pub draft_ids: Vec<String>,
    pub excluded_ids: Vec<String>,
}

/// Prepared New ID draft result shared by core, CLI, and GUI (`REQ-0154`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewIdResult {
    pub ids: Vec<String>,
    pub matches: Vec<TitleMatch>,
    pub snippet: String,
    pub paste_target: Option<PasteTarget>,
}

fn cli_error(message: impl Into<String>) -> Vec<Diagnostic> {
    vec![Diagnostic::error(E_CLI, None, None, message.into())]
}

fn workspace_root(manifest_path: &Path) -> &Path {
    manifest_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
}

/// Prepares a New ID draft against an optional workspace manifest (`REQ-0154`).
pub fn prepare_new_id_workspace(
    manifest_path: Option<&Path>,
    request: &NewIdRequest,
) -> Result<NewIdResult, Vec<Diagnostic>> {
    let Some(path) = manifest_path else {
        return prepare_new_id_from_report(None, None, request);
    };
    let manifest = load_manifest(path).map_err(|d| vec![d])?;
    let root = workspace_root(path);
    let outcome = check_workspace_with_workers(root, &manifest, Some(0));
    let Some(report) = build_check_report(&outcome) else {
        return Err(outcome.diagnostics);
    };
    prepare_new_id_from_workspace_parts(Some(path), Some(&manifest), Some(&report), request)
}

/// Prepares a New ID draft using an already-analyzed `CheckReport` (`REQ-0154`).
pub fn prepare_new_id_from_report(
    manifest_path: Option<&Path>,
    report: Option<&CheckReport>,
    request: &NewIdRequest,
) -> Result<NewIdResult, Vec<Diagnostic>> {
    let manifest = match manifest_path {
        Some(path) => Some(load_manifest(path).map_err(|d| vec![d])?),
        None => None,
    };
    prepare_new_id_from_workspace_parts(manifest_path, manifest.as_ref(), report, request)
}

fn prepare_new_id_from_workspace_parts(
    manifest_path: Option<&Path>,
    manifest: Option<&Manifest>,
    report: Option<&CheckReport>,
    request: &NewIdRequest,
) -> Result<NewIdResult, Vec<Diagnostic>> {
    let mut collisions = BTreeSet::new();
    if let Some(report) = report {
        for req in &report.requirements {
            collisions.insert(req.id.clone());
        }
    }
    for id in &request.excluded_ids {
        collisions.insert(id.clone());
    }

    let ids = resolve_ids(request, &mut collisions)?;
    let matches = match (request.mode, report) {
        (NewIdMode::Requirement, Some(report)) => find_title_matches(&request.title, report),
        _ => Vec::new(),
    };
    let snippet = render_snippet(request, &ids)?;
    let paste_target = resolve_paste_target(manifest_path, manifest, report, request);

    Ok(NewIdResult {
        ids,
        matches,
        snippet,
        paste_target,
    })
}

fn generate_unique_id(collisions: &mut BTreeSet<String>) -> Result<String, Vec<Diagnostic>> {
    for _ in 0..=MAX_COLLISION_RETRIES {
        let generated = generate_id(LinkRole::Def).map_err(|err| cli_error(err.to_string()))?;
        if collisions.insert(generated.id.clone()) {
            return Ok(generated.id);
        }
    }
    Err(cli_error(
        "Generated ID collided with existing workspace or draft IDs",
    ))
}

fn validate_existing_ids(
    ids: &[String],
    expected_len: usize,
) -> Result<Vec<String>, Vec<Diagnostic>> {
    if ids.len() != expected_len {
        return Err(cli_error(format!(
            "Expected {expected_len} draft ID(s), got {}",
            ids.len()
        )));
    }
    let mut seen = BTreeSet::new();
    for id in ids {
        if !is_tracewerk_id(id) {
            return Err(cli_error(format!("Invalid Tracewerk ID: {id}")));
        }
        if !seen.insert(id.clone()) {
            return Err(cli_error(format!("Duplicate draft ID: {id}")));
        }
    }
    Ok(ids.to_vec())
}

fn resolve_ids(
    request: &NewIdRequest,
    collisions: &mut BTreeSet<String>,
) -> Result<Vec<String>, Vec<Diagnostic>> {
    match request.mode {
        NewIdMode::Evidence => {
            if !request.draft_ids.is_empty() {
                return Err(cli_error("Evidence mode does not accept draft_ids"));
            }
            Ok(Vec::new())
        }
        NewIdMode::Requirement => {
            if request.draft_ids.is_empty() {
                Ok(vec![generate_unique_id(collisions)?])
            } else {
                validate_existing_ids(&request.draft_ids, 1)
            }
        }
        NewIdMode::Batch => {
            let count = request
                .batch_count
                .unwrap_or(if request.draft_ids.is_empty() {
                    MIN_BATCH_COUNT
                } else {
                    request.draft_ids.len()
                });
            if !(MIN_BATCH_COUNT..=MAX_BATCH_COUNT).contains(&count) {
                return Err(cli_error(format!(
                    "batch_count must be between {MIN_BATCH_COUNT} and {MAX_BATCH_COUNT}"
                )));
            }
            if request.draft_ids.is_empty() {
                let mut out = Vec::with_capacity(count);
                for _ in 0..count {
                    out.push(generate_unique_id(collisions)?);
                }
                Ok(out)
            } else {
                validate_existing_ids(&request.draft_ids, count)
            }
        }
    }
}

fn render_snippet(request: &NewIdRequest, ids: &[String]) -> Result<String, Vec<Diagnostic>> {
    match request.mode {
        NewIdMode::Evidence => {
            let target = request
                .evidence_target_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| cli_error("Select a requirement before copying evidence"))?;
            let role = request
                .evidence_role
                .ok_or_else(|| cli_error("Evidence role is required"))?;
            if !matches!(role, LinkRole::Arch | LinkRole::Impl | LinkRole::Ver) {
                return Err(cli_error("Evidence role must be ARCH, IMPL, or VER"));
            }
            render_link(role, target).map_err(|err| cli_error(err.to_string()))
        }
        NewIdMode::Requirement => {
            let id = ids.first().ok_or_else(|| cli_error("Missing draft ID"))?;
            match request.format {
                NewIdFormat::Id => Ok(id.clone()),
                NewIdFormat::Markdown | NewIdFormat::Yaml => {
                    let fields = DefinitionFields {
                        id,
                        title: &request.title,
                        description: &request.description,
                    };
                    let fmt = match request.format {
                        NewIdFormat::Markdown => DefinitionFormat::Markdown,
                        NewIdFormat::Yaml => DefinitionFormat::Yaml,
                        NewIdFormat::Id => unreachable!(),
                    };
                    render_new_definition(
                        &fields,
                        fmt,
                        request.category.as_deref(),
                        request.parent_id.as_deref(),
                    )
                    .map_err(|err| cli_error(err.to_string()))
                }
            }
        }
        NewIdMode::Batch => match request.format {
            NewIdFormat::Id => Ok(ids.join("\n")),
            NewIdFormat::Markdown => {
                let mut rendered = Vec::with_capacity(ids.len());
                for (idx, id) in ids.iter().enumerate() {
                    let title = batch_item_title(&request.title, idx);
                    let fields = DefinitionFields {
                        id,
                        title: &title,
                        description: &request.description,
                    };
                    let item = render_new_definition(
                        &fields,
                        DefinitionFormat::Markdown,
                        request.category.as_deref(),
                        request.parent_id.as_deref(),
                    )
                    .map_err(|err| cli_error(err.to_string()))?;
                    rendered.push(item);
                }
                Ok(rendered.join("\n"))
            }
            NewIdFormat::Yaml => {
                let mut out = String::from("requirements:\n");
                for (idx, id) in ids.iter().enumerate() {
                    let title = batch_item_title(&request.title, idx);
                    let fields = DefinitionFields {
                        id,
                        title: &title,
                        description: &request.description,
                    };
                    let item = render_new_definition(
                        &fields,
                        DefinitionFormat::Yaml,
                        request.category.as_deref(),
                        request.parent_id.as_deref(),
                    )
                    .map_err(|err| cli_error(err.to_string()))?;
                    if let Some(entry) = item.strip_prefix("requirements:\n") {
                        out.push_str(entry);
                    } else {
                        out.push_str(&item);
                    }
                }
                Ok(out)
            }
        },
    }
}

fn batch_item_title(raw_title: &str, idx: usize) -> String {
    let trimmed = raw_title.trim();
    if trimmed.is_empty() {
        format!("Reserved requirement {}", idx + 1)
    } else {
        trimmed.to_string()
    }
}

fn normalize_title(text: &str) -> String {
    text.split_whitespace()
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}

fn find_title_matches(query: &str, report: &CheckReport) -> Vec<TitleMatch> {
    let norm_query = normalize_title(query);
    if norm_query.is_empty() {
        return Vec::new();
    }
    let query_words: BTreeSet<&str> = norm_query.split(' ').collect();

    let mut matches = Vec::new();
    for req in &report.requirements {
        let norm_title = normalize_title(&req.title);
        if norm_title.is_empty() {
            continue;
        }
        let kind = if norm_query == norm_title {
            Some(TitleMatchKind::Exact)
        } else if is_similar_title(&norm_query, &query_words, &norm_title) {
            Some(TitleMatchKind::Similar)
        } else {
            None
        };
        if let Some(kind) = kind {
            matches.push(TitleMatch {
                kind,
                title: req.title.clone(),
                id: req.id.clone(),
                file: req.file.clone(),
                line: req.line,
            });
        }
    }
    matches.sort_by(|a, b| a.kind.cmp(&b.kind).then_with(|| a.id.cmp(&b.id)));
    matches
}

fn is_similar_title(norm_query: &str, query_words: &BTreeSet<&str>, norm_title: &str) -> bool {
    if norm_query.len() >= 3 && (norm_title.contains(norm_query) || norm_query.contains(norm_title))
    {
        return true;
    }
    let title_words: BTreeSet<&str> = norm_title.split(' ').collect();
    if query_words.is_empty() || title_words.is_empty() {
        return false;
    }
    let shared = query_words.intersection(&title_words).count();
    let union = query_words.union(&title_words).count();
    shared >= 2 && shared * 2 >= union
}

fn resolve_paste_target(
    manifest_path: Option<&Path>,
    manifest: Option<&Manifest>,
    report: Option<&CheckReport>,
    request: &NewIdRequest,
) -> Option<PasteTarget> {
    if request.mode != NewIdMode::Requirement || request.format != NewIdFormat::Markdown {
        return None;
    }
    let parent_id = request
        .parent_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())?;
    let report = report?;
    let parent = report.requirements.iter().find(|r| r.id == parent_id)?;
    let manifest_path = manifest_path?;
    let has_markdown_source = manifest
        .map(|m| m.sources.iter().any(|s| s.kind == SourceKind::Markdown))
        .unwrap_or(true);
    if !has_markdown_source || !is_markdown_file(&parent.file) {
        return None;
    }
    let line = markdown_insertion_line(workspace_root(manifest_path), parent)?;
    Some(PasteTarget {
        file: parent.file.clone(),
        line,
    })
}

fn is_markdown_file(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    lower.ends_with(".md") || lower.ends_with(".markdown")
}

fn markdown_insertion_line(root: &Path, parent: &ReportRequirement) -> Option<u32> {
    let rel = Path::new(&parent.file);
    if rel.is_absolute()
        || rel.components().any(|c| {
            matches!(
                c,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return None;
    }
    let full_path = root.join(rel);
    let canonical_root = root.canonicalize().ok()?;
    let canonical_file = full_path.canonicalize().ok()?;
    if !canonical_file.starts_with(&canonical_root) {
        return None;
    }
    let text = fs::read_to_string(&canonical_file)
        .map_err(|e| Diagnostic::error(E_IO, Some(&parent.file), None, e.to_string()))
        .ok()?;
    let lines: Vec<&str> = text.lines().collect();
    let start_idx = (parent.line as usize).saturating_sub(1);
    if start_idx >= lines.len() {
        return None;
    }
    let parent_level = heading_level(lines[start_idx]).unwrap_or(1);
    let mut end_idx = start_idx;
    let mut in_fence = false;
    for (idx, line) in lines.iter().enumerate().skip(start_idx + 1) {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
        }
        if !in_fence
            && let Some(level) = heading_level(line)
            && level <= parent_level
        {
            break;
        }
        if !line.trim().is_empty() {
            end_idx = idx;
        }
    }
    Some((end_idx + 2) as u32)
}

fn heading_level(line: &str) -> Option<usize> {
    let indent = line.bytes().take_while(|&b| b == b' ').count();
    if indent > 3 {
        return None;
    }
    let rest = &line[indent..];
    let level = rest.bytes().take_while(|&b| b == b'#').count();
    let tail = &rest[level..];
    if (1..=6).contains(&level) && (tail.is_empty() || tail.starts_with(char::is_whitespace)) {
        Some(level)
    } else {
        None
    }
}
