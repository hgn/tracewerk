use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use sha2::{Digest, Sha256};

use crate::check::CheckOutcome;
use crate::intermediate::IntermediateFile;
use crate::model::LinkRole;
use crate::render::{DefinitionFields, DefinitionFormat, RenderError, link_counts, render_fields};

/// Read-only records retained from the successful workspace check.
#[derive(Debug, Clone)]
pub struct RevisionWorkspace(pub(crate) Arc<IntermediateFile>);

impl RevisionWorkspace {
    pub fn from_check(outcome: CheckOutcome) -> Option<Self> {
        outcome.intermediate.map(|records| Self(Arc::new(records)))
    }

    /// Gets the current source text and metadata for a single definition (REQ-0073).
    pub fn prepare_revision(&self, id: &str) -> Result<RevisionBase, String> {
        let mut definitions = self.0.requirements.iter().filter(|req| req.id == id);
        let req = definitions.next().ok_or("Requirement has no definition")?;
        if definitions.next().is_some() {
            return Err("Requirement has more than one definition".into());
        }
        let mut refines: Vec<_> = self
            .0
            .links
            .iter()
            .filter(|link| link.role == LinkRole::Ref && link.source_id.as_deref() == Some(id))
            .map(|link| link.target_id.clone())
            .collect();
        refines.sort_unstable();
        let mut text_links = link_counts(
            [&req.title, &req.description, &req.rationale, &req.note]
                .into_iter()
                .chain(req.attributes.values())
                .map(String::as_str),
        );
        let mut evidence = Vec::new();
        for link in &self.0.links {
            if link.file == req.file
                && matches!(link.role, LinkRole::Arch | LinkRole::Impl | LinkRole::Ver)
            {
                let key = (link.role, link.target_id.clone());
                if let Some(count) = text_links.get_mut(&key)
                    && *count > 0
                {
                    *count -= 1;
                    evidence.push(key);
                }
            }
        }
        evidence.sort_unstable();
        let description = req.description.replace("\r\n", "\n");
        let normalized = serde_json::to_vec(&(
            format!("{}\n{description}", req.title),
            &refines,
            &evidence,
            &req.status,
            &req.rationale,
            &req.coverage_rule,
            &req.note,
            &req.attributes,
        ))
        .map_err(|error| error.to_string())?;
        // shortcut: infer the initial format by extension until source kind is retained in records.
        let format = match Path::new(&req.file)
            .extension()
            .and_then(|ext| ext.to_str())
        {
            Some("yaml" | "yml") => DefinitionFormat::Yaml,
            _ => DefinitionFormat::Markdown,
        };
        Ok(RevisionBase {
            id: req.id.clone(),
            file: req.file.clone(),
            format,
            title: req.title.clone(),
            description,
            status: req.status.clone(),
            rationale: req.rationale.clone(),
            coverage_rule: req.coverage_rule.clone(),
            note: req.note.clone(),
            attributes: req.attributes.clone(),
            refines,
            evidence,
            sha256: format!("{:x}", Sha256::digest(normalized)),
        })
    }
}

/// Source text, metadata and fingerprint captured when a revision is opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevisionBase {
    pub id: String,
    pub file: String,
    pub format: DefinitionFormat,
    pub title: String,
    pub description: String,
    pub status: String,
    pub rationale: String,
    pub coverage_rule: String,
    pub note: String,
    pub attributes: BTreeMap<String, String>,
    pub refines: Vec<String>,
    pub(crate) evidence: Vec<(LinkRole, String)>,
    pub sha256: String,
}

impl RevisionBase {
    /// Renders the replacement at the fixed source ID (REQ-0074).
    pub fn render(
        &self,
        title: &str,
        description: &str,
        format: DefinitionFormat,
    ) -> Result<String, RenderError> {
        let fields = DefinitionFields {
            id: &self.id,
            title,
            description,
        };
        render_fields(&fields, format, Some(self))
    }
}
