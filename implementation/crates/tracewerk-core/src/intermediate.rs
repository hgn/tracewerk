//! Open intermediate file, `schema_version = 1`, with canonical ordering.

use std::path::{Path, PathBuf};
use std::{fmt, fs};

use serde::de::{Error, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, map::Entry};

use crate::adapters::Extraction;
use crate::error::{Diagnostic, E_IO, E_LONE_CR, E_PARSE, E_UTF8, W_JUNIT_EMPTY};
use crate::extract::lone_cr_line;
use crate::model::{Link, MalformedToken, Requirement, TestResult, Warning};

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntermediateFile {
    pub schema_version: u32,
    pub requirements: Vec<Requirement>,
    pub links: Vec<Link>,
    pub test_results: Vec<TestResult>,
    #[serde(default)]
    pub malformed_tokens: Vec<MalformedToken>,
    #[serde(default)]
    pub warnings: Vec<Warning>,
}

impl Default for IntermediateFile {
    fn default() -> Self {
        Self::new()
    }
}

impl IntermediateFile {
    pub fn new() -> Self {
        IntermediateFile {
            schema_version: SCHEMA_VERSION,
            requirements: Vec::new(),
            links: Vec::new(),
            test_results: Vec::new(),
            malformed_tokens: Vec::new(),
            warnings: Vec::new(),
        }
    }

    pub fn absorb(&mut self, extraction: Extraction) {
        self.requirements.extend(extraction.requirements);
        self.links.extend(extraction.links);
        self.malformed_tokens.extend(extraction.malformed_tokens);
        self.test_results.extend(extraction.test_results);
    }

    /// Merges several files into one and sorts every array canonically.
    pub fn concat(files: Vec<IntermediateFile>) -> IntermediateFile {
        let mut all = IntermediateFile::new();
        for file in files {
            all.requirements.extend(file.requirements);
            all.links.extend(file.links);
            all.test_results.extend(file.test_results);
            all.malformed_tokens.extend(file.malformed_tokens);
            all.warnings.extend(file.warnings);
        }
        all.canonicalize();
        all
    }

    /// Sorts every array by its canonical key from `specs/spec.md`.
    pub fn canonicalize(&mut self) {
        self.canonicalize_with_pool(None);
    }

    pub(crate) fn canonicalize_with_pool(&mut self, pool: Option<&rayon::ThreadPool>) {
        let Self {
            requirements,
            links,
            test_results,
            ..
        } = self;
        let mut sort_requirements = || {
            // Different intermediate files can define the same ID at the same location.
            requirements.sort_by(|a, b| {
                (&a.id, &a.file, a.line)
                    .cmp(&(&b.id, &b.file, b.line))
                    .then_with(|| a.title.cmp(&b.title))
                    .then_with(|| a.description.cmp(&b.description))
                    .then_with(|| a.status.cmp(&b.status))
                    .then_with(|| a.rationale.cmp(&b.rationale))
                    .then_with(|| a.coverage_rule.cmp(&b.coverage_rule))
                    .then_with(|| a.note.cmp(&b.note))
                    .then_with(|| a.attributes.cmp(&b.attributes))
            });
        };
        let mut sort_links = || links.sort();
        let mut sort_tests = || {
            for result in test_results.iter_mut() {
                result.target_ids.sort();
                result.target_ids.dedup();
            }
            test_results.sort_by(|a, b| {
                (&a.classname, &a.name, &a.file, a.line).cmp(&(
                    &b.classname,
                    &b.name,
                    &b.file,
                    b.line,
                ))
            });
        };
        match pool {
            Some(pool) => {
                pool.install(|| {
                    rayon::join(sort_requirements, || rayon::join(sort_links, sort_tests))
                });
            }
            None => {
                sort_requirements();
                sort_links();
                sort_tests();
            }
        }
        self.malformed_tokens
            .sort_by(|a, b| (&a.file, a.line, &a.raw).cmp(&(&b.file, b.line, &b.raw)));
        self.warnings
            .sort_by(|a, b| (&a.code, &a.file, &a.message).cmp(&(&b.code, &b.file, &b.message)));
    }

    /// Pretty JSON with a final newline. Call `canonicalize` first for stable order.
    pub fn to_canonical_json(&self) -> String {
        // Serialization cannot fail: every map key is a string and no value is a float.
        let mut json = serde_json::to_string_pretty(self).unwrap_or_default();
        json.push('\n');
        json
    }

    pub(crate) fn warning_diagnostics(&self) -> Vec<Diagnostic> {
        self.warnings
            .iter()
            .filter(|w| w.code == W_JUNIT_EMPTY)
            .map(|w| Diagnostic::warning(W_JUNIT_EMPTY, Some(&w.file), None, w.message.clone()))
            .collect()
    }
}

/// Keys that must be present, each holding an array of objects.
const REQUIRED_ARRAYS: [&str; 3] = ["requirements", "links", "test_results"];
const OPTIONAL_ARRAYS: [&str; 2] = ["malformed_tokens", "warnings"];

fn parse_error(file: &str, line: Option<u32>, message: String) -> Diagnostic {
    Diagnostic::error(E_PARSE, Some(file), line, message)
}

/// Deserializes a JSON value without letting repeated keys overwrite earlier members.
struct UniqueJsonValue(Value);

impl<'de> Deserialize<'de> for UniqueJsonValue {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(UniqueJsonValueVisitor)
    }
}

struct UniqueJsonValueVisitor;

impl<'de> Visitor<'de> for UniqueJsonValueVisitor {
    type Value = UniqueJsonValue;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a JSON value")
    }

    fn visit_unit<E: Error>(self) -> Result<Self::Value, E> {
        Ok(UniqueJsonValue(Value::Null))
    }

    fn visit_bool<E: Error>(self, value: bool) -> Result<Self::Value, E> {
        Ok(UniqueJsonValue(Value::from(value)))
    }

    fn visit_i64<E: Error>(self, value: i64) -> Result<Self::Value, E> {
        Ok(UniqueJsonValue(Value::from(value)))
    }

    fn visit_u64<E: Error>(self, value: u64) -> Result<Self::Value, E> {
        Ok(UniqueJsonValue(Value::from(value)))
    }

    fn visit_f64<E: Error>(self, value: f64) -> Result<Self::Value, E> {
        Ok(UniqueJsonValue(Value::from(value)))
    }

    fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
        Ok(UniqueJsonValue(Value::from(value)))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        let mut values = Vec::new();
        while let Some(UniqueJsonValue(value)) = seq.next_element()? {
            values.push(value);
        }
        Ok(UniqueJsonValue(Value::Array(values)))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut object = Map::new();
        while let Some(key) = map.next_key::<String>()? {
            match object.entry(key) {
                Entry::Occupied(entry) => {
                    return Err(A::Error::custom(format!("duplicate key {:?}", entry.key())));
                }
                Entry::Vacant(entry) => {
                    let UniqueJsonValue(value) = map.next_value()?;
                    entry.insert(value);
                }
            }
        }
        Ok(UniqueJsonValue(Value::Object(object)))
    }
}

/// Returns true when `value` matches `^[a-z][a-z0-9-]*$` (`REQ-0159`).
fn is_valid_origin(value: &str) -> bool {
    let mut bytes = value.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    first.is_ascii_lowercase()
        && bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Checks the named-key shape that serde alone does not enforce: serde also reads a JSON array
/// as a struct, by position. The root and every record must be an object, with the required keys.
fn check_shape(value: &Value, file: &str) -> Result<(), Diagnostic> {
    let invalid =
        |why: String| parse_error(file, None, format!("invalid intermediate file: {why}"));
    let root = value
        .as_object()
        .ok_or_else(|| invalid("top level must be an object".to_string()))?;
    for key in ["schema_version"].into_iter().chain(REQUIRED_ARRAYS) {
        if !root.contains_key(key) {
            return Err(invalid(format!("missing required key \"{key}\"")));
        }
    }
    for key in REQUIRED_ARRAYS.into_iter().chain(OPTIONAL_ARRAYS) {
        let Some(items) = root.get(key) else { continue };
        let records = items
            .as_array()
            .ok_or_else(|| invalid(format!("\"{key}\" must be an array")))?;
        if records.iter().any(|record| !record.is_object()) {
            return Err(invalid(format!("every \"{key}\" entry must be an object")));
        }
        if key == "links"
            && records
                .iter()
                .any(|record| record.get("source_id").is_none())
        {
            return Err(invalid(
                "missing required key \"source_id\" in links entry".into(),
            ));
        }
        if REQUIRED_ARRAYS.contains(&key) {
            for record in records {
                if let Some(origin) = record.get("origin")
                    && !origin.as_str().is_some_and(is_valid_origin)
                {
                    return Err(invalid(format!(
                        "invalid \"origin\" value {origin} in \"{key}\" entry: must match ^[a-z][a-z0-9-]*$"
                    )));
                }
            }
        }
    }
    Ok(())
}

/// Parses intermediate JSON. `file` only labels diagnostics.
///
/// A lone CR is `E_LONE_CR`. Syntax and shape errors, duplicate keys, missing required keys,
/// invalid `origin` values (`REQ-0159`), and a `schema_version` other than 1 are `E_PARSE`.
pub fn parse_intermediate(text: &str, file: &str) -> Result<IntermediateFile, Diagnostic> {
    if let Some(line) = lone_cr_line(text) {
        let message = "lone CR line ending";
        return Err(Diagnostic::error(
            E_LONE_CR,
            Some(file),
            Some(line),
            message,
        ));
    }
    let UniqueJsonValue(value) = serde_json::from_str(text).map_err(|e| {
        let line = u32::try_from(e.line()).ok().filter(|&l| l > 0);
        parse_error(file, line, format!("invalid intermediate file: {e}"))
    })?;
    check_shape(&value, file)?;
    let parsed: IntermediateFile = serde_json::from_value(value)
        .map_err(|e| parse_error(file, None, format!("invalid intermediate file: {e}")))?;
    if parsed.schema_version != SCHEMA_VERSION {
        let message = format!("unsupported schema_version {}", parsed.schema_version);
        return Err(parse_error(file, None, message));
    }
    Ok(parsed)
}

/// Reads and parses one intermediate file. The label is the path as given.
pub fn load_intermediate(path: &Path) -> Result<IntermediateFile, Diagnostic> {
    let label = path.to_string_lossy().replace('\\', "/");
    load_intermediate_labeled(path, &label)
}

/// Reads and parses one intermediate file. `label` names the file in diagnostics.
pub fn load_intermediate_labeled(path: &Path, label: &str) -> Result<IntermediateFile, Diagnostic> {
    let bytes = fs::read(path).map_err(|e| {
        Diagnostic::error(E_IO, Some(label), None, format!("cannot read file: {e}"))
    })?;
    let text = String::from_utf8(bytes)
        .map_err(|_| Diagnostic::error(E_UTF8, Some(label), None, "file is not valid UTF-8"))?;
    parse_intermediate(&text, label)
}

/// Loads each file independently and returns the merged records and sorted load errors.
/// Files under `root` are named relative to it in diagnostics.
pub fn load_intermediates_in(
    root: &Path,
    paths: &[PathBuf],
) -> (IntermediateFile, Vec<Diagnostic>) {
    load_intermediates(Some(root), paths)
}

pub(crate) fn load_intermediates(
    root: Option<&Path>,
    paths: &[PathBuf],
) -> (IntermediateFile, Vec<Diagnostic>) {
    let (mut files, mut errors) = (Vec::new(), Vec::new());
    for path in paths {
        let result = match root {
            Some(root) => load_intermediate_labeled(path, &workspace_label(root, path)),
            None => load_intermediate(path),
        };
        match result {
            Ok(file) => files.push(file),
            Err(error) => errors.push(error),
        }
    }
    errors.sort();
    (IntermediateFile::concat(files), errors)
}

/// Canonical form of `path`. A missing file keeps its canonical parent directory.
fn canonical_or_parent(path: &Path) -> Option<PathBuf> {
    if let Ok(canonical) = path.canonicalize() {
        return Some(canonical);
    }
    let name = path.file_name()?;
    let parent = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    Some(parent.canonicalize().ok()?.join(name))
}

/// The label of an intermediate file in diagnostics.
///
/// A file inside the workspace `root` gets its path relative to `root`, with `/` separators.
/// Any other file keeps the path as given.
pub fn workspace_label(root: &Path, path: &Path) -> String {
    let relative = canonical_or_parent(root)
        .zip(canonical_or_parent(path))
        .and_then(|(root, file)| file.strip_prefix(&root).ok().map(Path::to_path_buf))
        .filter(|relative| !relative.as_os_str().is_empty());
    let shown = relative.as_deref().unwrap_or(path);
    shown.to_string_lossy().replace('\\', "/")
}
