//! JUnit report adapter (`kind = "junit"`): one `TestResult` per `<testcase>` element.

use roxmltree::{Document, Node};

use super::Extraction;
use crate::error::{Diagnostic, E_PARSE};
use crate::model::{LinkRole, MalformedToken, TestResult};
use crate::tokens::{TokenMatch, scan_line_at};

/// Collects the tokens of one testcase while its carriers are read.
struct Collector<'a> {
    file: &'a str,
    ids: Vec<String>,
    malformed: Vec<MalformedToken>,
}

impl Collector<'_> {
    /// Scans `text` line by line. `line` is the 1-based line where `text` starts.
    fn scan(&mut self, text: &str, line: u32) {
        let mut current = line;
        for part in text.split('\n') {
            for (_, token) in scan_line_at(part.strip_suffix('\r').unwrap_or(part)) {
                match token {
                    TokenMatch::Valid {
                        role: LinkRole::Ver,
                        id,
                    } => self.ids.push(id),
                    TokenMatch::Valid { .. } => {}
                    TokenMatch::Malformed { raw } => self.malformed.push(MalformedToken {
                        raw,
                        file: self.file.to_string(),
                        line: current,
                    }),
                }
            }
            current = current.saturating_add(1);
        }
    }
}

fn parse_error(file: &str, line: Option<u32>, message: impl Into<String>) -> Vec<Diagnostic> {
    vec![Diagnostic::error(E_PARSE, Some(file), line, message)]
}

fn row(doc: &Document, offset: usize) -> u32 {
    doc.text_pos_at(offset).row
}

fn outcome(testcase: Node) -> &'static str {
    let has = |name: &str| testcase.children().any(|c| c.has_tag_name(name));
    if has("error") {
        "errored"
    } else if has("failure") {
        "failed"
    } else if has("skipped") {
        "skipped"
    } else {
        "passed"
    }
}

fn read_testcase(doc: &Document, testcase: Node, file: &str, found: &mut Extraction) {
    let mut collector = Collector {
        file,
        ids: Vec::new(),
        malformed: Vec::new(),
    };
    let attribute = |name: &str| testcase.attribute(name).unwrap_or_default().to_string();
    if let Some(name) = testcase.attributes().find(|a| a.name() == "name") {
        collector.scan(name.value(), row(doc, name.range_value().start));
    }
    for node in testcase.descendants().filter(Node::is_element) {
        if node.has_tag_name("property") {
            let line = row(doc, node.range().start);
            for name in ["name", "value"] {
                collector.scan(node.attribute(name).unwrap_or_default(), line);
            }
        } else if node.has_tag_name("system-out") {
            for text in node.children().filter(Node::is_text) {
                collector.scan(
                    text.text().unwrap_or_default(),
                    row(doc, text.range().start),
                );
            }
        }
    }
    collector.ids.sort();
    collector.ids.dedup();
    found.test_results.push(TestResult {
        classname: attribute("classname"),
        name: attribute("name"),
        outcome: outcome(testcase).to_string(),
        target_ids: collector.ids,
        file: file.to_string(),
        line: row(doc, testcase.range().start),
    });
    found.malformed_tokens.extend(collector.malformed);
}

/// `relative` is the workspace-relative path with `/` separators. Line numbers are 1-based.
///
/// A zero-byte, unparsable or non-JUnit document is `E_PARSE`. A well-formed report with zero
/// testcases is `Ok` with no results. The caller decides on `W_JUNIT_EMPTY`.
pub fn extract_junit(relative: &str, content: &str) -> Result<Extraction, Vec<Diagnostic>> {
    if content.trim().is_empty() {
        return Err(parse_error(relative, None, "empty JUnit report"));
    }
    let doc = Document::parse(content).map_err(|e| {
        let message = format!("invalid XML: {e}");
        parse_error(relative, Some(e.pos().row), message)
    })?;
    let root = doc.root_element();
    if !(root.has_tag_name("testsuite") || root.has_tag_name("testsuites")) {
        let message = format!(
            "root element <{}> is not <testsuite> or <testsuites>",
            root.tag_name().name()
        );
        return Err(parse_error(
            relative,
            Some(row(&doc, root.range().start)),
            message,
        ));
    }
    let mut found = Extraction::default();
    for testcase in root.descendants().filter(|n| n.has_tag_name("testcase")) {
        read_testcase(&doc, testcase, relative, &mut found);
    }
    Ok(found)
}
