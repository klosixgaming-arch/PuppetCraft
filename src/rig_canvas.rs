//! Rig canvas: its tools and its view (zoom and pan). The view math is kept
//! free of egui and tested here; the panel draws with it.

use puppetcraft_geom::Vec2;

/// The rig tools, in tool-strip order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RigTool {
    Select,
    Pan,
    Zoom,
    AddHandle,
    AddStick,
    AddPin,
    AddDragHandle,
    AddDangle,
}

impl RigTool {
    pub const ALL: [Self; 8] =
        [Self::Select, Self::Pan, Self::Zoom, Self::AddHandle, Self::AddStick, Self::AddPin, Self::AddDragHandle, Self::AddDangle];

    /// Name shown in the tool strip's tooltip and the shortcuts window.
    /// English until the app has a translation system.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Select => "Select Tool",
            Self::Pan => "Pan Tool",
            Self::Zoom => "Zoom Tool",
            Self::AddHandle => "Handle Tool: adds a handle",
            Self::AddStick => "Stick Tool: adds a stick that keeps a part rigid",
            Self::AddPin => "Pin Tool: adds a fixed pin",
            Self::AddDragHandle => "Drag Handle Tool: adds a handle the performer can drag",
            Self::AddDangle => "Dangle Tool: adds a handle that swings freely",
        }
    }

    #[must_use]
    pub const fn icon(self) -> &'static str {
        match self {
            Self::Select => "➤",
            Self::Pan => "✋",
            Self::Zoom => "🔍",
            Self::AddHandle => "◎",
            Self::AddStick => "╱",
            Self::AddPin => "📍",
            Self::AddDragHandle => "☝",
            Self::AddDangle => "〰",
        }
    }

    /// Whether using the tool on the canvas does anything yet.
    #[must_use]
    pub const fn implemented(self) -> bool {
        !matches!(self, Self::AddStick)
    }
}

/// Zoom levels the zoom tool and the zoom menu step through: powers of two
/// from 1/64 (about 1.6%) to 32 (3200%).
pub const ZOOM_LADDER: [f32; 12] = [1.0 / 64.0, 1.0 / 32.0, 1.0 / 16.0, 0.125, 0.25, 0.5, 1.0, 2.0, 4.0, 8.0, 16.0, 32.0];

/// The next ladder level above (`zoom_in`) or below the current scale, which
/// may be off the ladder (after "fit"). Stays put at either end.
#[must_use]
pub fn step_zoom(scale: f32, zoom_in: bool) -> f32 {
    const NEAR: f32 = 1.0001;
    let next = if zoom_in {
        ZOOM_LADDER.iter().copied().find(|level| *level > scale * NEAR)
    } else {
        ZOOM_LADDER.iter().rev().copied().find(|level| *level * NEAR < scale)
    };
    next.unwrap_or(scale)
}

/// Where the artwork sits in the panel: screen = panel_min + origin + canvas_point * scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanvasView {
    /// Screen offset of canvas (0, 0) from the panel's top-left corner.
    pub origin: Vec2,
    pub scale: f32,
}

impl CanvasView {
    /// Fits a `canvas` into a `panel` (both in pixels), centred, with a margin.
    #[must_use]
    pub fn fit(panel: Vec2, canvas: Vec2) -> Self {
        const MARGIN: f32 = 0.9;
        let scale = (panel.x / canvas.x.max(1.0)).min(panel.y / canvas.y.max(1.0)).max(f32::EPSILON) * MARGIN;
        Self { origin: Vec2::new((panel.x - canvas.x * scale) / 2.0, (panel.y - canvas.y * scale) / 2.0), scale }
    }

    #[must_use]
    pub fn to_screen(self, canvas_point: Vec2) -> Vec2 {
        Vec2::new(self.origin.x + canvas_point.x * self.scale, self.origin.y + canvas_point.y * self.scale)
    }

    #[must_use]
    pub fn to_canvas(self, panel_point: Vec2) -> Vec2 {
        Vec2::new((panel_point.x - self.origin.x) / self.scale, (panel_point.y - self.origin.y) / self.scale)
    }

    /// Changes the scale keeping the canvas point under `panel_point` where it is.
    #[must_use]
    pub fn zoom_about(self, panel_point: Vec2, scale: f32) -> Self {
        let anchor = self.to_canvas(panel_point);
        let scale = if scale.is_finite() && scale > 0.0 { scale } else { self.scale };
        Self { origin: Vec2::new(panel_point.x - anchor.x * scale, panel_point.y - anchor.y * scale), scale }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zooming_about_a_point_keeps_that_point_of_the_artwork_under_it() {
        let view = CanvasView::fit(Vec2::new(800.0, 600.0), Vec2::new(512.0, 512.0));
        let click = Vec2::new(310.0, 205.0);
        let under = view.to_canvas(click);
        for scale in [view.scale * 2.0, view.scale / 3.0, 32.0] {
            let zoomed = view.zoom_about(click, scale);
            let after = zoomed.to_screen(under);
            assert!((after.x - click.x).abs() < 0.01 && (after.y - click.y).abs() < 0.01, "scale {scale}");
        }
    }

    #[test]
    fn zoom_steps_walk_the_ladder_from_any_scale_and_stop_at_its_ends() {
        let fit = 0.37; // off the ladder, as after "fit"
        let up = step_zoom(fit, true);
        let down = step_zoom(fit, false);
        assert!(ZOOM_LADDER.contains(&up) && ZOOM_LADDER.contains(&down));
        assert!(down < fit && fit < up);
        assert!(!ZOOM_LADDER.iter().any(|l| *l > fit && *l < up), "no level skipped going up");
        let (lowest, highest) = (ZOOM_LADDER[0], ZOOM_LADDER[ZOOM_LADDER.len() - 1]);
        assert_eq!(step_zoom(highest, true), highest);
        assert_eq!(step_zoom(lowest, false), lowest);
        assert!(step_zoom(1.0, true) > 1.0, "a scale on the ladder moves to the next level");
    }

    #[test]
    fn fit_centres_the_whole_canvas_inside_the_panel() {
        for (panel, canvas) in [(Vec2::new(800.0, 600.0), Vec2::new(512.0, 1024.0)), (Vec2::new(300.0, 900.0), Vec2::new(2000.0, 500.0))] {
            let view = CanvasView::fit(panel, canvas);
            let min = view.to_screen(Vec2::ZERO);
            let max = view.to_screen(canvas);
            assert!(min.x >= 0.0 && min.y >= 0.0 && max.x <= panel.x && max.y <= panel.y);
            assert!(((min.x + max.x) / 2.0 - panel.x / 2.0).abs() < 0.01 && ((min.y + max.y) / 2.0 - panel.y / 2.0).abs() < 0.01);
        }
    }
}
