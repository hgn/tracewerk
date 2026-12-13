//! Session-only requirement drafts and offline Tracewerk ID generation (`REQ-0064`, `REQ-0098`).

use tracewerk_core::GeneratedId;
use tracewerk_core::model::LinkRole;

use crate::model::ViewModel;

const MAX_COLLISION_RETRIES: usize = 64;

/// Output syntax for a drafted requirement definition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DraftFormat {
    #[default]
    Markdown,
    Yaml,
}

/// Edit state of an in-memory draft.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DraftState {
    #[default]
    Clean,
    Dirty,
}

/// Session-only requirement draft held in memory (`ADR-0011`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    pub id: String,
    pub role: LinkRole,
    pub title: String,
    pub description: String,
    pub format: DraftFormat,
    pub state: DraftState,
}

/// Port for offline Tracewerk ID generation so tests can inject deterministic or failing sources.
pub trait IdGenerator {
    fn generate(&mut self, role: LinkRole) -> Result<GeneratedId, String>;
}

/// Default adapter calling `tracewerk_core::generate_id` with zero network or file I/O.
#[derive(Debug, Default, Clone, Copy)]
pub struct CoreIdGenerator;

impl IdGenerator for CoreIdGenerator {
    fn generate(&mut self, role: LinkRole) -> Result<GeneratedId, String> {
        tracewerk_core::generate_id(role).map_err(|err| err.to_string())
    }
}

impl ViewModel {
    /// Generates a unique `DEF` Tracewerk ID via `tracewerk-core` and opens a new draft.
    pub fn new_id(&mut self) -> Result<&Draft, String> {
        self.new_id_with(&mut CoreIdGenerator)
    }

    /// Generates a unique `DEF` Tracewerk ID using `generator`, redrawing on collisions.
    pub fn new_id_with(&mut self, generator: &mut dyn IdGenerator) -> Result<&Draft, String> {
        for _ in 0..=MAX_COLLISION_RETRIES {
            let generated = match generator.generate(LinkRole::Def) {
                Ok(id) => id,
                Err(err) => {
                    self.id_generation_error = Some(err.clone());
                    return Err(err);
                }
            };
            if self.id_collides(&generated.id) {
                continue;
            }
            self.id_generation_error = None;
            self.drafts.push(Draft {
                id: generated.id,
                role: generated.role,
                title: String::new(),
                description: String::new(),
                format: DraftFormat::default(),
                state: DraftState::Clean,
            });
            self.active_draft = Some(self.drafts.len() - 1);
            self.draft_active = true;
            return Ok(self.drafts.last().expect("draft was just pushed"));
        }

        let err = "generated ID collided with existing workspace or draft IDs".to_string();
        self.id_generation_error = Some(err.clone());
        Err(err)
    }

    /// Retries ID generation after a previous failure using `tracewerk-core`.
    pub fn retry_new_id(&mut self) -> Result<&Draft, String> {
        self.retry_new_id_with(&mut CoreIdGenerator)
    }

    /// Retries ID generation after a previous failure using `generator`.
    pub fn retry_new_id_with(&mut self, generator: &mut dyn IdGenerator) -> Result<&Draft, String> {
        self.new_id_with(generator)
    }

    /// All open session-only drafts in creation order.
    pub fn drafts(&self) -> &[Draft] {
        &self.drafts
    }

    /// Currently active draft, if any.
    pub fn active_draft(&self) -> Option<&Draft> {
        self.active_draft.and_then(|idx| self.drafts.get(idx))
    }

    /// Last ID generation error message, if generation failed.
    pub fn id_generation_error(&self) -> Option<&str> {
        self.id_generation_error.as_deref()
    }

    /// True when an ID generation error is present and Retry is available.
    pub fn can_retry_new_id(&self) -> bool {
        self.id_generation_error.is_some()
    }

    /// Clears the ID generation error banner without creating a draft.
    pub fn dismiss_id_generation_error(&mut self) {
        self.id_generation_error = None;
    }

    fn id_collides(&self, candidate: &str) -> bool {
        self.requirements().iter().any(|req| req.id == candidate)
            || self.drafts.iter().any(|draft| draft.id == candidate)
    }
}
