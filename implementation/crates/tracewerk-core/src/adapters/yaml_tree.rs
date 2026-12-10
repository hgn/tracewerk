//! Node tree of the YAML adapter, built from parser events. Every node keeps its span.
//!
//! The builder resolves aliases by copying the anchored node, and it reports duplicate mapping
//! keys. Both are checked here because the finished tree no longer shows them.

use std::collections::BTreeMap;

use saphyr_parser::{Event, ScalarStyle, Span, SpannedEventReceiver};

use super::yaml_scalar::{Kind, classify, line_of};

/// Most nodes that aliases may add to the tree. Nested aliases grow exponentially, and a small
/// file could otherwise exhaust memory.
const ALIAS_BUDGET: usize = 100_000;

#[derive(Clone)]
pub(super) enum Node {
    Scalar {
        text: String,
        kind: Kind,
        style: ScalarStyle,
        span: Span,
    },
    Seq {
        items: Vec<Node>,
        span: Span,
    },
    Map {
        pairs: Vec<(Node, Node)>,
        span: Span,
    },
}

impl Node {
    pub(super) fn span(&self) -> Span {
        match self {
            Node::Scalar { span, .. } | Node::Seq { span, .. } | Node::Map { span, .. } => *span,
        }
    }

    pub(super) fn line(&self) -> u32 {
        line_of(self.span())
    }

    pub(super) fn is_null(&self) -> bool {
        matches!(
            self,
            Node::Scalar {
                kind: Kind::Null,
                ..
            }
        )
    }

    fn size(&self) -> usize {
        match self {
            Node::Scalar { .. } => 1,
            Node::Seq { items, .. } => 1 + items.iter().map(Node::size).sum::<usize>(),
            Node::Map { pairs, .. } => {
                1 + pairs
                    .iter()
                    .map(|(k, v)| k.size() + v.size())
                    .sum::<usize>()
            }
        }
    }

    /// Two keys are the same key when they have the same text and the same type.
    fn same_key(&self, other: &Node) -> bool {
        match (self, other) {
            (
                Node::Scalar {
                    text: a, kind: ka, ..
                },
                Node::Scalar {
                    text: b, kind: kb, ..
                },
            ) => ka == kb && (a == b || *ka == Kind::Null),
            _ => false,
        }
    }
}

enum Open {
    Seq(Vec<Node>, Span, usize),
    Map(Vec<(Node, Node)>, Option<Node>, Span, usize),
}

/// Builds a node tree from parser events. Every document adds one root.
#[derive(Default)]
pub(super) struct Builder {
    stack: Vec<Open>,
    pub(super) roots: Vec<Node>,
    /// Nodes by anchor ID. The parser numbers anchors from 1, and 0 means no anchor.
    anchors: BTreeMap<usize, Node>,
    spent: usize,
    /// Problems found while building: `(span, message)`.
    pub(super) errors: Vec<(Span, String)>,
}

impl Builder {
    fn place(&mut self, node: Node) {
        match self.stack.last_mut() {
            Some(Open::Seq(items, ..)) => items.push(node),
            Some(Open::Map(pairs, key, ..)) => match key.take() {
                Some(k) => pairs.push((k, node)),
                None => {
                    if let Some((first, _)) = pairs.iter().find(|(k, _)| k.same_key(&node)) {
                        let name = match first {
                            Node::Scalar { text, .. } => text.clone(),
                            _ => String::new(),
                        };
                        self.errors
                            .push((node.span(), format!("duplicate mapping key \"{name}\"")));
                    }
                    *key = Some(node);
                }
            },
            None => self.roots.push(node),
        }
    }

    fn finish(&mut self, node: Node, anchor: usize) {
        if anchor != 0 {
            self.anchors.insert(anchor, node.clone());
        }
        self.place(node);
    }

    fn alias(&mut self, anchor: usize, span: Span) {
        let Some(node) = self.anchors.get(&anchor).cloned() else {
            self.errors.push((span, "unknown YAML alias".to_string()));
            return;
        };
        self.spent = self.spent.saturating_add(node.size());
        if self.spent > ALIAS_BUDGET {
            let message = "YAML aliases expand to too many nodes";
            self.errors.push((span, message.to_string()));
            return;
        }
        self.place(node);
    }
}

impl<'input> SpannedEventReceiver<'input> for Builder {
    fn on_event(&mut self, event: Event<'input>, span: Span) {
        match event {
            Event::Scalar(text, style, anchor, tag) => {
                let kind = classify(&text, style, tag.as_deref());
                let node = Node::Scalar {
                    text: text.into_owned(),
                    kind,
                    style,
                    span,
                };
                self.finish(node, anchor);
            }
            Event::SequenceStart(anchor, _) => {
                self.stack.push(Open::Seq(Vec::new(), span, anchor));
            }
            Event::MappingStart(anchor, _) => {
                self.stack.push(Open::Map(Vec::new(), None, span, anchor));
            }
            Event::SequenceEnd => {
                if let Some(Open::Seq(items, start, anchor)) = self.stack.pop() {
                    self.finish(Node::Seq { items, span: start }, anchor);
                }
            }
            Event::MappingEnd => {
                if let Some(Open::Map(pairs, _, start, anchor)) = self.stack.pop() {
                    self.finish(Node::Map { pairs, span: start }, anchor);
                }
            }
            Event::Alias(anchor) => self.alias(anchor, span),
            _ => {}
        }
    }
}
