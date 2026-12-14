//! What the user has selected: a puppet, a take on the timeline, or nothing.
//! Selection is session state, not part of the document, so changing it is
//! not an undo step. Properties shows the selection's context.

use puppetcraft_doc::Scene;
use puppetcraft_rig::pick::ancestors;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize)]
#[serde(tag = "kind", content = "id", rename_all = "snake_case")]
pub enum Selection {
    /// Nothing selected: Properties shows the scene.
    #[default]
    None,
    Puppet(String),
    Take(String),
    /// A layer or group of one of the scene's puppets (rig mode).
    Layer(String),
}

impl Selection {
    /// Whether what is selected still exists in `scene`.
    #[must_use]
    pub fn exists_in(&self, scene: Option<&Scene>) -> bool {
        match self {
            Self::None => true,
            Self::Puppet(id) => scene.is_some_and(|scene| scene.puppets.iter().any(|puppet| puppet.id == *id)),
            Self::Take(id) => scene.is_some_and(|scene| scene.timeline.takes.iter().any(|take| take.id == *id)),
            Self::Layer(id) => scene.is_some_and(|scene| scene.puppets.iter().any(|puppet| ancestors(&puppet.root, id).is_some())),
        }
    }
}
