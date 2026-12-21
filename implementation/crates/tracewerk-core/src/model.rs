//! Records of the open intermediate file. Field order equals JSON key order.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Variant order matches the byte order of the serialized names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum LinkRole {
    Arch,
    Def,
    Impl,
    Ref,
    Ver,
}

impl LinkRole {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "DEF" => Some(LinkRole::Def),
            "REF" => Some(LinkRole::Ref),
            "ARCH" => Some(LinkRole::Arch),
            "IMPL" => Some(LinkRole::Impl),
            "VER" => Some(LinkRole::Ver),
            _ => None,
        }
    }
}

/// Default origin system id when a record omits `origin` (`REQ-0159`).
pub const DEFAULT_ORIGIN: &str = "workspace";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Requirement {
    pub id: String,
    pub title: String,
    pub description: String,
    pub status: String,
    pub rationale: String,
    pub coverage_rule: String,
    pub note: String,
    pub attributes: BTreeMap<String, String>,
    pub file: String,
    pub line: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
}

impl Requirement {
    pub fn new(id: &str, file: &str, line: u32) -> Self {
        Requirement {
            id: id.to_string(),
            title: String::new(),
            description: String::new(),
            status: "active".to_string(),
            rationale: String::new(),
            coverage_rule: "all".to_string(),
            note: String::new(),
            attributes: BTreeMap::new(),
            file: file.to_string(),
            line,
            origin: None,
        }
    }
}

/// Field order is the canonical sort key: role, target, source, file, line.
/// Trailing `origin` is optional metadata (`REQ-0159`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Link {
    pub role: LinkRole,
    pub target_id: String,
    pub source_id: Option<String>,
    pub file: String,
    pub line: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TestResult {
    pub classname: String,
    pub name: String,
    pub outcome: String,
    pub target_ids: Vec<String>,
    pub file: String,
    pub line: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MalformedToken {
    pub raw: String,
    pub file: String,
    pub line: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Warning {
    pub code: String,
    pub file: String,
    pub message: String,
}
