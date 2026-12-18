//! The project list: what the project holds, filtered by the search field
//! and sorted by a column. Kept free of egui so the ordering rules are tested.

use puppetcraft_doc::{Document, TrackKind};
use puppetcraft_engine::selection::Selection;

/// User-facing text of the project list. English until the app has a translation system.
pub mod text {
    pub const NAME: &str = "Name";
    pub const TYPE: &str = "Type";
    pub const PUPPET: &str = "Puppet";
    pub const SCENE: &str = "Scene";
    pub const AUDIO: &str = "Audio";
    pub const NO_MATCHES: &str = "No items match the search.";
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ItemKind {
    Audio,
    Puppet,
    Scene,
}

impl ItemKind {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Audio => text::AUDIO,
            Self::Puppet => text::PUPPET,
            Self::Scene => text::SCENE,
        }
    }

    #[must_use]
    pub const fn glyph(self) -> &'static str {
        match self {
            Self::Audio => "♪",
            Self::Puppet => "♟",
            Self::Scene => "🎬",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub name: String,
    pub kind: ItemKind,
    /// What selecting the row selects: a puppet, an audio take, or nothing (a scene shows scene properties).
    pub selects: Selection,
}

/// The active scene's puppets and audio takes, then every scene, in project order.
#[must_use]
pub fn items(document: &Document) -> Vec<Item> {
    let mut items = Vec::new();
    if let Some(scene) = document.scenes.get(document.active_scene) {
        items.extend(scene.puppets.iter().map(|p| Item { name: p.name.clone(), kind: ItemKind::Puppet, selects: Selection::Puppet(p.id.clone()) }));
        items.extend(scene.timeline.takes.iter().filter(|t| t.track == TrackKind::Audio).map(|t| Item {
            name: t.name.clone(),
            kind: ItemKind::Audio,
            selects: Selection::Take(t.id.clone()),
        }));
    }
    items.extend(document.scenes.iter().map(|s| Item { name: s.name.clone(), kind: ItemKind::Scene, selects: Selection::None }));
    items
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortColumn {
    Name,
    Type,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sort {
    pub column: SortColumn,
    pub ascending: bool,
}

impl Default for Sort {
    fn default() -> Self {
        Self { column: SortColumn::Type, ascending: true }
    }
}

impl Sort {
    /// Clicking a header: the same header flips the direction, another header sorts ascending by it.
    #[must_use]
    pub fn clicked(self, column: SortColumn) -> Self {
        if self.column == column { Self { column, ascending: !self.ascending } } else { Self { column, ascending: true } }
    }
}

/// Rows whose name contains `query` (ignoring case), sorted by `sort`. Ties
/// keep project order, so clearing the search shows every row in the same order as before.
#[must_use]
pub fn shown(items: &[Item], query: &str, sort: Sort) -> Vec<Item> {
    let query = query.trim().to_lowercase();
    let mut rows: Vec<Item> = items.iter().filter(|item| query.is_empty() || item.name.to_lowercase().contains(&query)).cloned().collect();
    rows.sort_by(|a, b| {
        let order = match sort.column {
            SortColumn::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            SortColumn::Type => a.kind.cmp(&b.kind),
        };
        if sort.ascending { order } else { order.reverse() }
    });
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str, kind: ItemKind) -> Item {
        Item { name: name.to_owned(), kind, selects: Selection::None }
    }

    fn names(rows: &[Item]) -> Vec<&str> {
        rows.iter().map(|r| r.name.as_str()).collect()
    }

    fn sample() -> Vec<Item> {
        vec![item("Bob", ItemKind::Puppet), item("stage", ItemKind::Scene), item("alice", ItemKind::Puppet), item("Voice", ItemKind::Audio)]
    }

    #[test]
    fn search_keeps_names_containing_the_text_ignoring_case_and_clearing_restores_the_order() {
        let sort = Sort::default();
        assert_eq!(names(&shown(&sample(), "LI", sort)), ["alice"]);
        assert!(shown(&sample(), "zzz", sort).is_empty());
        assert_eq!(shown(&sample(), "", sort), shown(&sample(), "  ", sort));
        assert_eq!(shown(&sample(), "", sort).len(), sample().len());
    }

    #[test]
    fn sorting_by_name_ignores_case_and_the_other_direction_reverses_it() {
        let up = Sort { column: SortColumn::Name, ascending: true };
        assert_eq!(names(&shown(&sample(), "", up)), ["alice", "Bob", "stage", "Voice"]);
        let down = up.clicked(SortColumn::Name);
        assert!(!down.ascending);
        assert_eq!(names(&shown(&sample(), "", down)), ["Voice", "stage", "Bob", "alice"]);
    }

    #[test]
    fn sorting_by_type_keeps_project_order_within_a_type() {
        let rows = shown(&sample(), "", Sort { column: SortColumn::Type, ascending: true });
        assert_eq!(names(&rows), ["Voice", "Bob", "alice", "stage"], "puppets stay Bob then alice, as in the project");
    }
}
