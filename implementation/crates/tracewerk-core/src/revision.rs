use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use sha2::{Digest, Sha256};

use crate::adapters::{markdown::extract_markdown, yaml::extract_yaml};
use crate::check::CheckOutcome;
use crate::intermediate::IntermediateFile;
use crate::manifest::{Manifest, SourceKind};
use crate::model::{Link, LinkRole, Requirement};
use crate::render::{DefinitionFields, DefinitionFormat, RenderError, link_counts, render_fields};

/// Read-only records retained from the successful workspace check.
#[derive(Debug, Clone)]
pub struct RevisionWorkspace(
    pub(crate) Arc<IntermediateFile>,
    pub(crate) Arc<BTreeMap<String, SourceKind>>,
    pub(crate) Option<PathBuf>,
    pub(crate) Option<Arc<Manifest>>,
);

struct RevisionHashInput<'a> {
    title: &'a str,
    description_lf: &'a str,
    refines: &'a [String],
    evidence: &'a [(LinkRole, String)],
    status: &'a str,
    rationale: &'a str,
    coverage_rule: &'a str,
    note: &'a str,
    attributes: &'a BTreeMap<String, String>,
}

fn compute_revision_sha256(input: &RevisionHashInput<'_>) -> Result<String, String> {
    let normalized = serde_json::to_vec(&(
        format!("{}\n{}", input.title, input.description_lf),
        input.refines,
        input.evidence,
        input.status,
        input.rationale,
        input.coverage_rule,
        input.note,
        input.attributes,
    ))
    .map_err(|error| error.to_string())?;
    Ok(format!("{:x}", Sha256::digest(normalized)))
}

fn collect_links_for_requirement(
    req: &Requirement,
    links: &[Link],
) -> (Vec<String>, Vec<(LinkRole, String)>) {
    let mut refines: Vec<_> = links
        .iter()
        .filter(|link| link.role == LinkRole::Ref && link.source_id.as_deref() == Some(&req.id))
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
    for link in links {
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
    (refines, evidence)
}

impl RevisionWorkspace {
    pub fn from_check(outcome: CheckOutcome) -> Option<Self> {
        outcome
            .intermediate
            .map(|records| Self(Arc::new(records), Arc::new(BTreeMap::new()), None, None))
    }

    pub fn from_check_with_manifest(
        outcome: CheckOutcome,
        root: &Path,
        manifest: &Manifest,
    ) -> Option<Self> {
        let records = outcome.intermediate?;
        Some(Self(
            Arc::new(records),
            Arc::new(outcome.source_kinds),
            Some(root.to_path_buf()),
            Some(Arc::new(manifest.clone())),
        ))
    }

    pub(crate) fn source_kinds(&self) -> &BTreeMap<String, SourceKind> {
        &self.1
    }

    pub(crate) fn root(&self) -> Option<&Path> {
        self.2.as_deref()
    }

    pub(crate) fn manifest(&self) -> Option<&Manifest> {
        self.3.as_deref()
    }

    /// Number of definitions found in the workspace for `id`.
    pub fn definition_count(&self, id: &str) -> usize {
        self.0
            .requirements
            .iter()
            .filter(|req| req.id == id)
            .count()
    }

    /// True when `id` has a single definition in a Markdown or YAML source (`REQ-0076`).
    pub fn is_supported_source(&self, id: &str) -> bool {
        let mut definitions = self.0.requirements.iter().filter(|req| req.id == id);
        let Some(req) = definitions.next() else {
            return false;
        };
        if definitions.next().is_some() {
            return false;
        }
        match self.1.get(&req.file) {
            Some(kind) => matches!(kind, SourceKind::Markdown | SourceKind::Yaml),
            None => matches!(
                Path::new(&req.file)
                    .extension()
                    .and_then(|ext| ext.to_str()),
                Some("md" | "markdown" | "yaml" | "yml")
            ),
        }
    }

    /// Gets the current source text and metadata for a single definition (REQ-0073).
    pub fn prepare_revision(&self, id: &str) -> Result<RevisionBase, String> {
        let mut definitions = self.0.requirements.iter().filter(|req| req.id == id);
        let req = definitions.next().ok_or("Requirement has no definition")?;
        if definitions.next().is_some() {
            return Err("Requirement has more than one definition".into());
        }
        let (refines, evidence) = collect_links_for_requirement(req, &self.0.links);
        let description = req.description.replace("\r\n", "\n");
        let sha256 = compute_revision_sha256(&RevisionHashInput {
            title: &req.title,
            description_lf: &description,
            refines: &refines,
            evidence: &evidence,
            status: &req.status,
            rationale: &req.rationale,
            coverage_rule: &req.coverage_rule,
            note: &req.note,
            attributes: &req.attributes,
        })?;
        let format = match self.1.get(&req.file) {
            Some(SourceKind::Yaml) => DefinitionFormat::Yaml,
            Some(SourceKind::Markdown) => DefinitionFormat::Markdown,
            _ => match Path::new(&req.file)
                .extension()
                .and_then(|ext| ext.to_str())
            {
                Some("yaml" | "yml") => DefinitionFormat::Yaml,
                _ => DefinitionFormat::Markdown,
            },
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
            sha256,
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

    /// True when `current` matches the draft text and preserved metadata (`REQ-0077`).
    pub fn matches_draft(
        &self,
        current: &RevisionBase,
        title: &str,
        description: &str,
        format: DefinitionFormat,
    ) -> bool {
        let trimmed_title = title.trim();
        let description_lf = description.replace("\r\n", "\n");
        if let Ok(direct_sha) = compute_revision_sha256(&RevisionHashInput {
            title: trimmed_title,
            description_lf: &description_lf,
            refines: &self.refines,
            evidence: &self.evidence,
            status: &self.status,
            rationale: &self.rationale,
            coverage_rule: &self.coverage_rule,
            note: &self.note,
            attributes: &self.attributes,
        }) && direct_sha == current.sha256
        {
            return true;
        }
        let Ok(rendered) = self.render(title, description, format) else {
            return false;
        };
        let extracted = match format {
            DefinitionFormat::Markdown => extract_markdown(&self.file, &rendered),
            DefinitionFormat::Yaml => extract_yaml(&self.file, &rendered),
        };
        let Ok(extraction) = extracted else {
            return false;
        };
        let Some(req) = extraction.requirements.iter().find(|r| r.id == self.id) else {
            return false;
        };
        let (refines, evidence) = collect_links_for_requirement(req, &extraction.links);
        let req_desc = req.description.replace("\r\n", "\n");
        compute_revision_sha256(&RevisionHashInput {
            title: &req.title,
            description_lf: &req_desc,
            refines: &refines,
            evidence: &evidence,
            status: &req.status,
            rationale: &req.rationale,
            coverage_rule: &req.coverage_rule,
            note: &req.note,
            attributes: &req.attributes,
        })
        .is_ok_and(|sha| sha == current.sha256)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::check::check_workspace;
    use crate::manifest::parse_manifest;

    static NEXT_TEMP_ID: AtomicUsize = AtomicUsize::new(0);

    struct TempRoot(PathBuf);

    impl TempRoot {
        fn new(prefix: &str) -> Self {
            let seq = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "tracewerk-rev-{prefix}-{}-{seq}",
                std::process::id()
            ));
            fs::create_dir_all(&path).expect("create temp root");
            Self(path)
        }
    }

    impl Drop for TempRoot {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn req_0076_source_kind_from_manifest_rejects_text_and_counts_duplicates() {
        let dir = TempRoot::new("source-kind");
        let root = &dir.0;
        fs::create_dir_all(root.join("specs")).expect("create specs");
        fs::create_dir_all(root.join("notes")).expect("create notes");
        fs::write(
            root.join("specs/reqs.md"),
            "# TW:DEF:A000000000000001 Markdown req\n\nBody.\n",
        )
        .expect("write md");
        fs::write(
            root.join("specs/dup.md"),
            "# TW:DEF:A000000000000002 First\n\n# TW:DEF:A000000000000002 Second\n",
        )
        .expect("write dup");
        // Extensionless text file configured as kind = "text"
        fs::write(
            root.join("notes/plain"),
            "TW:DEF:A000000000000003 Plain text req\n",
        )
        .expect("write text");

        let manifest = parse_manifest(
            r#"
[[sources]]
name = "md"
kind = "markdown"
root = "specs"
include = ["**/*.md"]

[[sources]]
name = "txt"
kind = "text"
root = "notes"
include = ["plain"]
"#,
            "tracewerk.toml",
        )
        .expect("parse manifest");

        let outcome = check_workspace(root, &manifest);
        let ws = RevisionWorkspace::from_check_with_manifest(outcome, root, &manifest)
            .expect("workspace");

        assert_eq!(ws.definition_count("A000000000000001"), 1);
        assert!(ws.is_supported_source("A000000000000001"));

        assert_eq!(ws.definition_count("A000000000000002"), 2);
        assert!(!ws.is_supported_source("A000000000000002"));

        assert_eq!(ws.definition_count("A000000000000003"), 1);
        assert!(!ws.is_supported_source("A000000000000003"));

        assert_eq!(ws.definition_count("A000000000000099"), 0);
        assert!(!ws.is_supported_source("A000000000000099"));
    }

    #[test]
    fn req_0077_matches_draft_handles_markdown_and_yaml_roundtrip_and_detects_note_or_ref_change() {
        let dir = TempRoot::new("matches-draft");
        let root = &dir.0;
        fs::create_dir_all(root.join("specs")).expect("create specs");
        fs::write(
            root.join("specs/reqs.md"),
            "# TW:DEF:A000000000000001 Original MD\nnote: initial note\n\nOriginal body.\n<!-- TW:REF:A000000000000002 -->\n",
        )
        .expect("write md");
        fs::write(
            root.join("specs/reqs.yaml"),
            "requirements:\n  - id: \"A000000000000002\"\n    title: \"Original YAML\"\n    note: \"yaml note\"\n    description: \"YAML body\"\n    refines:\n      - \"A000000000000001\"\n",
        )
        .expect("write yaml");

        let manifest = parse_manifest(
            r#"
[[sources]]
name = "md"
kind = "markdown"
root = "specs"
include = ["**/*.md"]

[[sources]]
name = "yaml"
kind = "yaml"
root = "specs"
include = ["**/*.yaml"]
"#,
            "tracewerk.toml",
        )
        .expect("parse manifest");

        let ws1 = RevisionWorkspace::from_check_with_manifest(
            check_workspace(root, &manifest),
            root,
            &manifest,
        )
        .expect("ws1");
        let md_base = ws1.prepare_revision("A000000000000001").expect("md base");
        let yaml_base = ws1.prepare_revision("A000000000000002").expect("yaml base");

        let md_rendered = md_base
            .render("Updated MD", "Updated body.", DefinitionFormat::Markdown)
            .expect("render md");
        let yaml_rendered = yaml_base
            .render("Updated YAML", "Updated YAML body", DefinitionFormat::Yaml)
            .expect("render yaml");

        fs::write(root.join("specs/reqs.md"), md_rendered).expect("write updated md");
        fs::write(root.join("specs/reqs.yaml"), yaml_rendered).expect("write updated yaml");

        let ws2 = RevisionWorkspace::from_check_with_manifest(
            check_workspace(root, &manifest),
            root,
            &manifest,
        )
        .expect("ws2");
        let md_current = ws2
            .prepare_revision("A000000000000001")
            .expect("md current");
        let yaml_current = ws2
            .prepare_revision("A000000000000002")
            .expect("yaml current");

        assert!(md_base.matches_draft(
            &md_current,
            "Updated MD",
            "Updated body.",
            DefinitionFormat::Markdown
        ));
        assert!(yaml_base.matches_draft(
            &yaml_current,
            "Updated YAML",
            "Updated YAML body",
            DefinitionFormat::Yaml
        ));

        // Mutating note on disk must make matches_draft return false
        fs::write(
            root.join("specs/reqs.md"),
            "# TW:DEF:A000000000000001 Updated MD\nnote: changed note\n\nUpdated body.\n<!-- TW:REF:A000000000000002 -->\n",
        )
        .expect("write note changed md");
        let ws3 = RevisionWorkspace::from_check_with_manifest(
            check_workspace(root, &manifest),
            root,
            &manifest,
        )
        .expect("ws3");
        let md_note_changed = ws3
            .prepare_revision("A000000000000001")
            .expect("md note changed");
        assert!(!md_base.matches_draft(
            &md_note_changed,
            "Updated MD",
            "Updated body.",
            DefinitionFormat::Markdown
        ));
    }
}
