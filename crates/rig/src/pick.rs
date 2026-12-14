//! Finding the layer under a point of the artwork, the way a click on the rig
//! canvas selects one: the deepest visible layer drawn on top, except that a
//! shape inside a group selects its group (clicking a mouth selects the mouth
//! group, not one mouth shape).

use puppetcraft_geom::{Rect, Vec2};

use crate::PuppetLayer;

/// A layer's extent in canvas pixels: its own bounds, or the union of its children's.
#[must_use]
pub fn layer_bounds(layer: &PuppetLayer) -> Option<Rect> {
    layer.bounds.or_else(|| {
        layer.children.iter().filter_map(layer_bounds).reduce(|a, b| Rect {
            min: Vec2::new(a.min.x.min(b.min.x), a.min.y.min(b.min.y)),
            max: Vec2::new(a.max.x.max(b.max.x), a.max.y.max(b.max.y)),
        })
    })
}

/// The ids from `root` down to the deepest visible layer under `point`, in
/// draw order (later children are drawn on top, so they are tried first).
fn deepest_hit(layer: &PuppetLayer, point: Vec2) -> Option<Vec<String>> {
    if !layer.visible || !layer_bounds(layer).is_some_and(|bounds| bounds.contains(point)) {
        return None;
    }
    let below = layer.children.iter().rev().find_map(|child| deepest_hit(child, point));
    match below {
        Some(mut path) => {
            path.insert(0, layer.id.clone());
            Some(path)
        }
        // Inside this layer's extent but on none of its children: only a layer with its own artwork counts.
        None if layer.children.is_empty() || layer.bounds.is_some() => Some(vec![layer.id.clone()]),
        None => None,
    }
}

/// The layer a click at `point` (canvas pixels) selects, or `None` on empty canvas.
/// A shape whose parent is a group below the root selects that group.
#[must_use]
pub fn pick_layer(root: &PuppetLayer, point: Vec2) -> Option<String> {
    let path = deepest_hit(root, point)?;
    let hit = path.len() - 1;
    // path[0] is the root; a hit two or more levels down selects its enclosing group.
    let chosen = if hit >= 2 { hit - 1 } else { hit };
    // The root itself is never picked: it is the whole puppet.
    path.get(chosen).filter(|_| chosen > 0).cloned()
}

/// The ids of `id`'s ancestors, root first, or `None` when `id` is not in the tree.
#[must_use]
pub fn ancestors(root: &PuppetLayer, id: &str) -> Option<Vec<String>> {
    if root.id == id {
        return Some(Vec::new());
    }
    root.children.iter().find_map(|child| {
        ancestors(child, id).map(|mut path| {
            path.insert(0, root.id.clone());
            path
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shape(id: &str, min: (f32, f32), max: (f32, f32)) -> PuppetLayer {
        let mut layer = PuppetLayer::new(id, id);
        layer.bounds = Some(Rect { min: Vec2::new(min.0, min.1), max: Vec2::new(max.0, max.1) });
        layer
    }

    fn group(id: &str, children: Vec<PuppetLayer>) -> PuppetLayer {
        let mut layer = PuppetLayer::new(id, id);
        layer.children = children;
        layer
    }

    /// root ── body (shape) ── head (group) ── mouth (group) ── open, closed (shapes)
    fn puppet() -> PuppetLayer {
        let mut closed = shape("closed", (40.0, 60.0), (60.0, 70.0));
        closed.visible = false;
        let mouth = group("mouth", vec![shape("open", (40.0, 60.0), (60.0, 70.0)), closed]);
        let head = group("head", vec![shape("face", (20.0, 20.0), (80.0, 80.0)), mouth]);
        group("root", vec![shape("body", (0.0, 70.0), (100.0, 200.0)), head])
    }

    #[test]
    fn a_shape_inside_a_group_selects_the_group() {
        assert_eq!(pick_layer(&puppet(), Vec2::new(50.0, 65.0)).as_deref(), Some("mouth"));
    }

    #[test]
    fn a_shape_directly_under_the_root_selects_itself() {
        assert_eq!(pick_layer(&puppet(), Vec2::new(50.0, 150.0)).as_deref(), Some("body"));
    }

    #[test]
    fn the_layer_drawn_on_top_wins_where_layers_overlap() {
        // (50, 75) is inside both the body and the face; head is drawn after body.
        assert_eq!(pick_layer(&puppet(), Vec2::new(50.0, 75.0)).as_deref(), Some("head"));
    }

    #[test]
    fn hidden_layers_and_empty_canvas_select_nothing() {
        let mut tree = puppet();
        assert_eq!(pick_layer(&tree, Vec2::new(500.0, 500.0)), None);
        tree.children.retain(|c| c.id != "body");
        if let Some(head) = tree.children.iter_mut().find(|c| c.id == "head") {
            head.visible = false;
        }
        assert_eq!(pick_layer(&tree, Vec2::new(50.0, 65.0)), None);
    }

    #[test]
    fn ancestors_run_from_the_root_down_to_the_parent() {
        let tree = puppet();
        assert_eq!(ancestors(&tree, "open"), Some(vec!["root".to_owned(), "head".to_owned(), "mouth".to_owned()]));
        assert_eq!(ancestors(&tree, "missing"), None);
    }
}
