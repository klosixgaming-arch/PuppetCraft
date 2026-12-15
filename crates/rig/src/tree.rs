//! The layer tree as the rig panel lists it: which rows are visible given
//! collapsed groups and a search, keyboard moves between them, and which
//! layers are swap-set members (their visibility belongs to the swap set).

use std::collections::BTreeSet;

use crate::{PuppetLayer, SwapSet};

/// One visible row: a layer id and its depth below the root (the root is depth 0).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub id: String,
    pub depth: usize,
}

/// Ids of layers whose name contains `query` (ignoring case), plus all their
/// ancestors, so every match keeps its path. An empty query keeps everything.
#[must_use]
pub fn search_keep(root: &PuppetLayer, query: &str) -> Option<BTreeSet<String>> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return None;
    }
    let mut keep = BTreeSet::new();
    collect_matches(root, &query, &mut keep);
    Some(keep)
}

fn collect_matches(layer: &PuppetLayer, query: &str, keep: &mut BTreeSet<String>) -> bool {
    let mut any = layer.name.to_lowercase().contains(query);
    for child in &layer.children {
        any |= collect_matches(child, query, keep);
    }
    if any {
        keep.insert(layer.id.clone());
    }
    any
}

/// The rows shown, top to bottom. While searching (`keep` is `Some`), only kept
/// rows show and every kept group is open, without touching `collapsed`, so
/// clearing the search brings back the earlier expand state.
#[must_use]
pub fn visible_rows(root: &PuppetLayer, collapsed: &BTreeSet<String>, keep: Option<&BTreeSet<String>>) -> Vec<Row> {
    let mut rows = Vec::new();
    push_rows(root, 0, collapsed, keep, &mut rows);
    rows
}

fn push_rows(layer: &PuppetLayer, depth: usize, collapsed: &BTreeSet<String>, keep: Option<&BTreeSet<String>>, rows: &mut Vec<Row>) {
    if keep.is_some_and(|keep| !keep.contains(&layer.id)) {
        return;
    }
    rows.push(Row { id: layer.id.clone(), depth });
    let open = keep.is_some() || !collapsed.contains(&layer.id);
    if open {
        for child in &layer.children {
            push_rows(child, depth + 1, collapsed, keep, rows);
        }
    }
}

/// The row `delta` steps from `current` among `rows`, staying at the ends.
/// With nothing (or a hidden layer) selected, a move selects the first row.
#[must_use]
pub fn step(rows: &[Row], current: Option<&str>, delta: isize) -> Option<String> {
    let index = current.and_then(|id| rows.iter().position(|row| row.id == id));
    let target = match index {
        Some(index) => index.saturating_add_signed(delta).min(rows.len().saturating_sub(1)),
        None => 0,
    };
    rows.get(target).map(|row| row.id.clone())
}

/// Layers switched by a swap set: their eye is the swap set's, not their own.
#[must_use]
pub fn swap_set_members(swap_sets: &[SwapSet]) -> BTreeSet<String> {
    swap_sets.iter().flat_map(|set| &set.triggers).flat_map(|trigger| trigger.target_layer_ids.iter().cloned()).collect()
}

/// The swap set that switches layer `id`, if any.
#[must_use]
pub fn swap_set_of<'a>(swap_sets: &'a [SwapSet], id: &str) -> Option<&'a SwapSet> {
    swap_sets.iter().find(|set| set.triggers.iter().any(|trigger| trigger.target_layer_ids.iter().any(|t| t == id)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layer(id: &str, name: &str, children: Vec<PuppetLayer>) -> PuppetLayer {
        let mut l = PuppetLayer::new(id, name);
        l.children = children;
        l
    }

    /// root ── Head ── (Mouth ── (Open, Closed), Left Eye), Body
    fn tree() -> PuppetLayer {
        let mouth = layer("mouth", "Mouth", vec![layer("open", "Open", vec![]), layer("closed", "Closed", vec![])]);
        let head = layer("head", "Head", vec![mouth, layer("eye", "Left Eye", vec![])]);
        layer("root", "Puppet", vec![head, layer("body", "Body", vec![])])
    }

    fn ids(rows: &[Row]) -> Vec<&str> {
        rows.iter().map(|r| r.id.as_str()).collect()
    }

    #[test]
    fn a_collapsed_group_hides_its_rows_from_the_list_and_from_keyboard_moves() {
        let root = tree();
        let collapsed: BTreeSet<String> = ["mouth".to_owned()].into();
        let rows = visible_rows(&root, &collapsed, None);
        assert_eq!(ids(&rows), ["root", "head", "mouth", "eye", "body"]);
        assert_eq!(step(&rows, Some("mouth"), 1).as_deref(), Some("eye"), "Down skips the hidden mouth shapes");
        assert_eq!(step(&rows, Some("eye"), -1).as_deref(), Some("mouth"));
    }

    #[test]
    fn moves_stop_at_the_ends_and_start_at_the_top() {
        let rows = visible_rows(&tree(), &BTreeSet::new(), None);
        assert_eq!(step(&rows, Some("root"), -1).as_deref(), Some("root"));
        assert_eq!(step(&rows, Some("body"), 1).as_deref(), Some("body"));
        assert_eq!(step(&rows, None, 1).as_deref(), Some("root"));
        assert_eq!(step(&[], Some("root"), 1), None);
    }

    #[test]
    fn search_keeps_matches_with_their_ancestors_ignoring_case_and_collapse() {
        let root = tree();
        let collapsed: BTreeSet<String> = ["mouth".to_owned(), "head".to_owned()].into();
        let keep = search_keep(&root, "oPeN");
        let rows = visible_rows(&root, &collapsed, keep.as_ref());
        assert_eq!(ids(&rows), ["root", "head", "mouth", "open"], "the match shows its whole path, even inside collapsed groups");
        let cleared = visible_rows(&root, &collapsed, search_keep(&root, "  ").as_ref());
        assert_eq!(ids(&cleared), ["root", "head", "body"], "clearing brings back the earlier collapse state");
    }
}
