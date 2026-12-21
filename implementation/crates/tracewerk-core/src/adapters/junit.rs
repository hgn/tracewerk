//! JUnit report adapter (`kind = "junit"`): one `TestResult` per `<testcase>` element.
//!
//! The report is read as an event stream with `quick-xml`. The predefined entities, character
//! references and the internal general entities of the `<!DOCTYPE>` are resolved, with a limit
//! on the total size of the replacements. Nothing outside the document is ever read.

use quick_xml::events::{BytesStart, Event};
use quick_xml::reader::Reader;

use super::Extraction;
use super::xml_entities::Entities;
use super::xml_rules;
use crate::error::{Diagnostic, E_PARSE};
use crate::model::{LinkRole, MalformedToken, TestResult};
use crate::tokens::{TokenMatch, scan_line_at};

/// Byte offsets of the line starts of one document.
struct Lines(Vec<usize>);

impl Lines {
    fn new(text: &str) -> Self {
        let breaks = text.match_indices('\n').map(|(at, _)| at + 1);
        Lines(std::iter::once(0).chain(breaks).collect())
    }

    /// 1-based line of the byte `offset`.
    fn row(&self, offset: usize) -> u32 {
        let count = self.0.partition_point(|&start| start <= offset);
        u32::try_from(count).unwrap_or(u32::MAX)
    }
}

/// Decoded text of one token carrier, with the source line of each part of it.
#[derive(Default)]
struct Carrier {
    text: String,
    /// `(byte index in text, source line)`, ascending. The line holds until the next mark.
    marks: Vec<(usize, u32)>,
}

impl Carrier {
    /// Adds source text that is copied as it is, so each raw line break starts a new source line.
    fn push_raw(&mut self, raw: &str, offset: usize, lines: &Lines) {
        let base = self.text.len();
        self.marks.push((base, lines.row(offset)));
        for (at, _) in raw.match_indices('\n') {
            self.marks.push((base + at + 1, lines.row(offset + at + 1)));
        }
        self.text.push_str(raw);
    }

    /// Adds text that was decoded from the source line `line`, such as the result of an entity.
    fn push_decoded(&mut self, decoded: &str, line: u32) {
        self.marks.push((self.text.len(), line));
        self.text.push_str(decoded);
    }

    /// Adds literal attribute text. XML attribute-value normalization turns each literal tab,
    /// line feed and carriage return (`\r\n` counts as one) into one space. A line break still
    /// starts a new source line for the text that follows it.
    fn push_normalized(&mut self, raw: &str, offset: usize, lines: &Lines) {
        self.marks.push((self.text.len(), lines.row(offset)));
        let mut chars = raw.char_indices().peekable();
        while let Some((at, c)) = chars.next() {
            if !matches!(c, '\t' | '\n' | '\r') {
                self.text.push(c);
                continue;
            }
            let mut end = at + 1;
            if c == '\r' && chars.next_if(|&(_, next)| next == '\n').is_some() {
                end += 1;
            }
            self.text.push(' ');
            if c != '\t' {
                self.marks.push((self.text.len(), lines.row(offset + end)));
            }
        }
    }

    /// Adds an attribute value. `offset` is the byte offset of its first character.
    ///
    /// Literal white space is normalized and each reference is decoded on its own, so the
    /// text equals the value a conforming XML parser reports, and every part keeps its own line.
    fn push_attribute(
        &mut self,
        raw: &str,
        offset: usize,
        lines: &Lines,
        entities: &Entities,
    ) -> Result<(), String> {
        let mut at = 0;
        while at < raw.len() {
            let rest = &raw[at..];
            if rest.starts_with('&') {
                let end = rest
                    .find(';')
                    .ok_or_else(|| "invalid XML: reference is not closed".to_string())?;
                let decoded = entities.decode(&rest[..=end], true)?;
                self.push_decoded(&decoded, lines.row(offset + at));
                at += end + 1;
            } else {
                let end = rest.find('&').unwrap_or(rest.len());
                self.push_normalized(&rest[..end], offset + at, lines);
                at += end;
            }
        }
        Ok(())
    }

    fn line_at(&self, index: usize) -> u32 {
        let at = self.marks.partition_point(|&(start, _)| start <= index);
        at.checked_sub(1).map_or(1, |i| self.marks[i].1)
    }
}

/// One `<testcase>` while its content is read.
struct Case {
    /// Number of open elements around the testcase.
    depth: usize,
    classname: String,
    name: String,
    line: u32,
    errored: bool,
    failed: bool,
    skipped: bool,
    ids: Vec<String>,
    malformed: Vec<MalformedToken>,
    /// Text of the `<system-out>` element that is open now.
    out: Option<Carrier>,
}

impl Case {
    /// Scans `carrier` line by line for `VER` tokens and malformed tokens.
    fn scan(&mut self, carrier: &Carrier, file: &str) {
        let mut start = 0;
        for part in carrier.text.split('\n') {
            let line = part.strip_suffix('\r').unwrap_or(part);
            for (column, token) in scan_line_at(line) {
                match token {
                    TokenMatch::Valid {
                        role: LinkRole::Ver,
                        id,
                    } => self.ids.push(id),
                    TokenMatch::Valid { .. } => {}
                    TokenMatch::Malformed { raw } => self.malformed.push(MalformedToken {
                        raw,
                        file: file.to_string(),
                        line: carrier.line_at(start + column),
                    }),
                }
            }
            start += part.len() + 1;
        }
    }

    fn outcome(&self) -> &'static str {
        if self.errored {
            "errored"
        } else if self.failed {
            "failed"
        } else if self.skipped {
            "skipped"
        } else {
            "passed"
        }
    }
}

/// A parse failure: the message and the byte offset where it was found.
struct Failure {
    message: String,
    offset: usize,
}

struct Parser<'a> {
    file: &'a str,
    input: &'a str,
    lines: Lines,
    entities: Entities,
    stack: Vec<String>,
    cases: Vec<Case>,
    found: Extraction,
    root_seen: bool,
    doctype_seen: bool,
}

fn utf8(bytes: &[u8]) -> Result<&str, String> {
    std::str::from_utf8(bytes).map_err(|_| "invalid XML: text is not valid UTF-8".to_string())
}

/// Text inside the open `<system-out>` element. `None` when no such element is open.
fn out_carrier(cases: &mut [Case], open_elements: usize) -> Option<&mut Carrier> {
    let case = cases.last_mut()?;
    if open_elements != case.depth + 2 {
        return None;
    }
    case.out.as_mut()
}

impl Parser<'_> {
    /// Byte offset of `part` inside the input, when `part` borrows from it.
    fn offset_of(&self, part: &[u8]) -> Option<usize> {
        let start = self.input.as_ptr() as usize;
        let at = (part.as_ptr() as usize).checked_sub(start)?;
        (at + part.len() <= self.input.len()).then_some(at)
    }

    fn fail(message: impl Into<String>, offset: usize) -> Failure {
        Failure {
            message: message.into(),
            offset,
        }
    }

    /// Reads attribute `wanted` of `tag` into a carrier. `None` when the attribute is absent.
    fn attribute(
        &self,
        tag: &BytesStart,
        wanted: &str,
        at: usize,
    ) -> Result<Option<Carrier>, Failure> {
        for attribute in tag.attributes() {
            let attribute = attribute.map_err(|e| Self::fail(format!("invalid XML: {e}"), at))?;
            if attribute.key.as_ref() != wanted.as_bytes() {
                continue;
            }
            let offset = self.offset_of(&attribute.value).unwrap_or(at);
            let raw = utf8(&attribute.value).map_err(|m| Self::fail(m, at))?;
            let mut carrier = Carrier::default();
            carrier
                .push_attribute(raw, offset, &self.lines, &self.entities)
                .map_err(|m| Self::fail(m, offset))?;
            return Ok(Some(carrier));
        }
        Ok(None)
    }

    /// Checks the syntax of `tag` and every attribute of it, also the ones the adapter does
    /// not read, so that a report that is not well-formed never gives results.
    fn check_attributes(&self, tag: &BytesStart, at: usize) -> Result<(), Failure> {
        let body = utf8(tag).map_err(|m| Self::fail(m, at))?;
        xml_rules::check_tag(body).map_err(|m| Self::fail(m, at))?;
        for attribute in tag.attributes() {
            let attribute = attribute.map_err(|e| Self::fail(format!("invalid XML: {e}"), at))?;
            let raw = utf8(&attribute.value).map_err(|m| Self::fail(m, at))?;
            let decoded = self
                .entities
                .decode(raw, true)
                .map_err(|m| Self::fail(m, at))?;
            if let Some((_, message)) = xml_rules::first_illegal_char(&decoded) {
                return Err(Self::fail(message, at));
            }
        }
        Ok(())
    }

    fn open(&mut self, tag: &BytesStart, at: usize, empty: bool) -> Result<(), Failure> {
        self.check_attributes(tag, at)?;
        let name = utf8(tag.name().as_ref())
            .map_err(|m| Self::fail(m, at))?
            .to_string();
        if self.stack.is_empty() {
            if self.root_seen {
                return Err(Self::fail("invalid XML: more than one root element", at));
            }
            if name != "testsuite" && name != "testsuites" {
                let message = format!("root element <{name}> is not <testsuite> or <testsuites>");
                return Err(Self::fail(message, at));
            }
            self.root_seen = true;
        }
        if name == "testcase" {
            self.open_case(tag, at)?;
        } else if let Some(depth) = self.cases.last().map(|case| case.depth) {
            if self.stack.len() == depth + 1 {
                self.child_of_case(&name, empty);
            } else if self.stack.len() == depth + 2
                && name == "property"
                && self
                    .stack
                    .last()
                    .is_some_and(|parent| parent == "properties")
            {
                self.read_property(tag, at)?;
            }
        }
        if empty {
            if name == "testcase" {
                self.close_case();
            }
        } else {
            self.stack.push(name);
        }
        Ok(())
    }

    fn open_case(&mut self, tag: &BytesStart, at: usize) -> Result<(), Failure> {
        let mut case = Case {
            depth: self.stack.len(),
            classname: String::new(),
            name: String::new(),
            line: self.lines.row(at),
            errored: false,
            failed: false,
            skipped: false,
            ids: Vec::new(),
            malformed: Vec::new(),
            out: None,
        };
        if let Some(carrier) = self.attribute(tag, "classname", at)? {
            case.classname = carrier.text;
        }
        if let Some(carrier) = self.attribute(tag, "name", at)? {
            case.scan(&carrier, self.file);
            case.name = carrier.text;
        }
        self.cases.push(case);
        Ok(())
    }

    /// An element directly inside the open testcase.
    fn child_of_case(&mut self, name: &str, empty: bool) {
        let Some(case) = self.cases.last_mut() else {
            return;
        };
        match name {
            "error" => case.errored = true,
            "failure" => case.failed = true,
            "skipped" => case.skipped = true,
            "system-out" if !empty => case.out = Some(Carrier::default()),
            _ => {}
        }
    }

    /// `name` and `value` attributes of a property inside `<properties>` of the open testcase.
    fn read_property(&mut self, tag: &BytesStart, at: usize) -> Result<(), Failure> {
        let carriers = [
            self.attribute(tag, "name", at)?,
            self.attribute(tag, "value", at)?,
        ];
        if let Some(case) = self.cases.last_mut() {
            for carrier in carriers.iter().flatten() {
                case.scan(carrier, self.file);
            }
        }
        Ok(())
    }

    fn close_case(&mut self) {
        let Some(case) = self.cases.pop() else {
            return;
        };
        let mut ids = case.ids.clone();
        ids.sort();
        ids.dedup();
        self.found.test_results.push(TestResult {
            classname: case.classname.clone(),
            name: case.name.clone(),
            outcome: case.outcome().to_string(),
            target_ids: ids,
            file: self.file.to_string(),
            line: case.line,
            origin: None,
        });
        self.found.malformed_tokens.extend(case.malformed);
    }

    fn close(&mut self) {
        let Some(name) = self.stack.pop() else {
            return;
        };
        let Some(case) = self.cases.last_mut() else {
            return;
        };
        if self.stack.len() == case.depth + 1 && name == "system-out" {
            if let Some(carrier) = case.out.take() {
                case.scan(&carrier, self.file);
            }
        } else if self.stack.len() == case.depth {
            self.close_case();
        }
    }

    fn text(&mut self, raw: &[u8], at: usize) -> Result<(), Failure> {
        let raw = utf8(raw).map_err(|m| Self::fail(m, at))?;
        if self.stack.is_empty() {
            return match raw.trim().is_empty() {
                true => Ok(()),
                false => Err(Self::fail("invalid XML: text outside the root element", at)),
            };
        }
        if let Some(carrier) = out_carrier(&mut self.cases, self.stack.len()) {
            carrier.push_raw(raw, at, &self.lines);
        }
        Ok(())
    }

    fn reference(&mut self, name: &[u8], at: usize) -> Result<(), Failure> {
        let name = utf8(name).map_err(|m| Self::fail(m, at))?;
        if self.stack.is_empty() {
            return Err(Self::fail(
                "invalid XML: reference outside the root element",
                at,
            ));
        }
        let line = self.lines.row(at);
        let decoded = self
            .entities
            .reference(name, false)
            .map_err(|m| Self::fail(m, at))?;
        if let Some((_, message)) = xml_rules::first_illegal_char(&decoded) {
            return Err(Self::fail(message, at));
        }
        if let Some(carrier) = out_carrier(&mut self.cases, self.stack.len()) {
            carrier.push_decoded(&decoded, line);
        }
        Ok(())
    }

    /// Checks the events that carry no testcase data: declarations, comments, processing
    /// instructions and the document type.
    fn check_markup(&mut self, event: &Event, at: usize) -> Result<(), Failure> {
        let outcome = match event {
            Event::Decl(_) if at != 0 => {
                Err("invalid XML: XML declaration is not at the start of the document".to_string())
            }
            Event::Decl(decl) => utf8(decl).and_then(xml_rules::check_declaration),
            Event::Comment(text) => utf8(text).and_then(xml_rules::check_comment),
            Event::PI(content) => utf8(content).and_then(xml_rules::check_processing_instruction),
            Event::DocType(_) if self.root_seen || !self.stack.is_empty() || self.doctype_seen => {
                Err("invalid XML: document type declaration is not allowed here".to_string())
            }
            Event::DocType(text) => utf8(text).and_then(Entities::from_doctype).map(|entities| {
                self.doctype_seen = true;
                self.entities = entities;
            }),
            _ => Ok(()),
        };
        outcome.map_err(|m| Self::fail(m, at))
    }

    fn run(&mut self) -> Result<(), Failure> {
        if let Some((at, message)) = xml_rules::first_illegal_char(self.input) {
            return Err(Self::fail(message, at));
        }
        let mut reader = Reader::from_str(self.input);
        loop {
            let at = usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX);
            let event = reader.read_event().map_err(|e| {
                let at = usize::try_from(reader.error_position()).unwrap_or(at);
                Self::fail(format!("invalid XML: {e}"), at)
            })?;
            match event {
                Event::Start(tag) => self.open(&tag, at, false)?,
                Event::Empty(tag) => self.open(&tag, at, true)?,
                Event::End(_) => self.close(),
                Event::Text(text) => {
                    let raw = utf8(&text).map_err(|m| Self::fail(m, at))?;
                    xml_rules::check_char_data(raw).map_err(|m| Self::fail(m, at))?;
                    self.text(&text, at)?;
                }
                Event::CData(data) => {
                    if self.stack.is_empty() {
                        return Err(Self::fail(
                            "invalid XML: CDATA outside the root element",
                            at,
                        ));
                    }
                    // `<![CDATA[` is nine bytes long.
                    self.text(&data, at + 9)?;
                }
                Event::GeneralRef(reference) => self.reference(&reference, at)?,
                Event::Eof => break,
                markup
                @ (Event::Comment(_) | Event::Decl(_) | Event::PI(_) | Event::DocType(_)) => {
                    self.check_markup(&markup, at)?
                }
            }
        }
        if !self.stack.is_empty() {
            let message = "invalid XML: element is not closed";
            return Err(Self::fail(message, self.input.len()));
        }
        if !self.root_seen {
            return Err(Self::fail("invalid XML: no root element", self.input.len()));
        }
        Ok(())
    }
}

/// `relative` is the workspace-relative path with `/` separators. Line numbers are 1-based.
///
/// A zero-byte, unparsable or non-JUnit document is `E_PARSE`. A well-formed report with zero
/// testcases is `Ok` with no results. The caller decides on `W_JUNIT_EMPTY`.
pub fn extract_junit(relative: &str, content: &str) -> Result<Extraction, Vec<Diagnostic>> {
    let content = content.strip_prefix('\u{feff}').unwrap_or(content);
    if content.trim().is_empty() {
        let error = Diagnostic::error(E_PARSE, Some(relative), None, "empty JUnit report");
        return Err(vec![error]);
    }
    let mut parser = Parser {
        file: relative,
        input: content,
        lines: Lines::new(content),
        entities: Entities::default(),
        stack: Vec::new(),
        cases: Vec::new(),
        found: Extraction::default(),
        root_seen: false,
        doctype_seen: false,
    };
    match parser.run() {
        Ok(()) => Ok(parser.found),
        Err(failure) => {
            let line = parser.lines.row(failure.offset);
            let error = Diagnostic::error(E_PARSE, Some(relative), Some(line), failure.message);
            Err(vec![error])
        }
    }
}
