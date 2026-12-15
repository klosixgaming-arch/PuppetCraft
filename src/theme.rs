use eframe::egui::{self, Color32, CornerRadius, FontId, Margin, Stroke, TextStyle, Visuals};
use egui_dock::Style as DockStyle;

pub const BG_APP: Color32 = Color32::from_rgb(0x16, 0x16, 0x16);
pub const BG_PANEL: Color32 = Color32::from_rgb(0x1E, 0x1E, 0x1E);
pub const BG_HEADER: Color32 = Color32::from_rgb(0x25, 0x25, 0x25);
pub const BG_SUBHEADER: Color32 = Color32::from_rgb(0x2B, 0x2B, 0x2B);
pub const BG_INPUT: Color32 = Color32::from_rgb(0x14, 0x14, 0x14);
pub const BG_ROW_SELECTED: Color32 = Color32::from_rgb(0x37, 0x37, 0x37);
pub const BG_PUPPET_BANNER: Color32 = Color32::from_rgb(0x3B, 0x34, 0x54);

pub const BORDER_DARK: Color32 = Color32::from_rgb(0x0E, 0x0E, 0x0E);
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(0x34, 0x34, 0x34);
pub const BORDER_PILL: Color32 = Color32::from_rgb(0x8A, 0x8A, 0x8A);

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xDC, 0xDC, 0xDC);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x8C, 0x8C, 0x8C);
pub const TEXT_DISABLED: Color32 = Color32::from_rgb(0x5A, 0x5A, 0x5A);

pub const ACCENT_BLUE: Color32 = Color32::from_rgb(0x26, 0x80, 0xEB);
pub const ACCENT_BLUE_TEXT: Color32 = Color32::from_rgb(0x4B, 0x9C, 0xFF);
pub const RECORD_RED: Color32 = Color32::from_rgb(0xE0, 0x46, 0x46);
pub const TAKE_BLUE: Color32 = Color32::from_rgb(0x2C, 0x99, 0xEB);
pub const TAKE_SLATE: Color32 = Color32::from_rgb(0x6D, 0x7A, 0x85);
pub const TAKE_OLIVE: Color32 = Color32::from_rgb(0x5E, 0x7D, 0x4E);
pub const TAKE_TEAL: Color32 = Color32::from_rgb(0x2E, 0x7A, 0x7B);

/// Transport bar under the stage.
pub const TRANSPORT_BAR_HEIGHT: f32 = 48.0;
pub const FONT_SIZE_TIMECODE: f32 = 18.0;
pub const FONT_SIZE_TRANSPORT_DETAIL: f32 = 10.5;
pub const TRANSPORT_BUTTON_SIZE: f32 = 26.0;
/// Fill of the transport button that shows the current state (Play while playing, Stop while stopped).
pub const TRANSPORT_ACTIVE_FILL: Color32 = ACCENT_BLUE;

/// Timeline: rulers, lanes, takes and playhead.
pub const TIMELINE_UNIT_GUTTER: f32 = 44.0;
pub const TIMELINE_WORK_AREA_HEIGHT: f32 = 4.0;
pub const TIMELINE_RULER_HEIGHT: f32 = 16.0;
pub const TIMELINE_TICK_LENGTH: f32 = 5.0;
pub const TIMELINE_MIN_LABEL_SPACING: f32 = 48.0;
pub const TIMELINE_ROW_HEIGHT: f32 = 20.0;
pub const TIMELINE_ROW_GAP: f32 = 3.0;
pub const TIMELINE_MIN_TAKE_WIDTH: f32 = 8.0;
pub const TIMELINE_TAKE_RADIUS: u8 = 3;
pub const TIMELINE_SELECTED_OUTLINE: f32 = 2.0;
pub const TIMELINE_LABEL_PADDING: f32 = 5.0;
pub const TIMELINE_PLAYHEAD_HEAD: f32 = 10.0;
/// Zoom factor of one zoom-in/zoom-out key press.
pub const TIMELINE_ZOOM_STEP: f32 = 1.5;
pub const TIMELINE_ZOOM_STRIP_WIDTH: f32 = 200.0;
pub const TIMELINE_ZOOM_STRIP_HEIGHT: f32 = 22.0;
/// From this many pixels per frame, frames get stripes and the current one a column.
pub const TIMELINE_FRAME_STRIPE_MIN_PX: f32 = 8.0;
pub const TIMELINE_FRAME_STRIPE: Color32 = Color32::from_rgba_premultiplied(0x10, 0x10, 0x10, 0x10);
pub const TIMELINE_CURRENT_FRAME: Color32 = Color32::from_rgba_premultiplied(0x0D, 0x22, 0x3C, 0x40);
pub const TIMELINE_MINOR_TICK_LENGTH: f32 = 3.0;
/// Minor ticks closer than this are left out.
pub const TIMELINE_MIN_TICK_SPACING: f32 = 6.0;
pub const TIMELINE_CHILD_ROW: Color32 = Color32::from_rgb(0x1C, 0x1C, 0x1C);
/// A child row under the selected take.
pub const TIMELINE_CHILD_ROW_SELECTED: Color32 = Color32::from_rgb(0x1F, 0x3A, 0x5C);
pub const TIMELINE_VISEME_SEGMENT: Color32 = Color32::from_rgb(0x4E, 0x5E, 0x40);
pub const FONT_SIZE_RULER: f32 = 9.5;
pub const FONT_SIZE_TAKE_LABEL: f32 = 10.0;
/// Lanes past the scene's end are darker than the lanes inside it (`BG_APP`).
pub const BG_TIMELINE_PAST_END: Color32 = Color32::from_rgb(0x0C, 0x0C, 0x0C);
/// Rulers past the scene's end are darker than the rulers inside it (`BG_HEADER`).
pub const BG_TIMELINE_PAST_END_RULER: Color32 = Color32::from_rgb(0x1A, 0x1A, 0x1A);
pub const TIMELINE_SCENE_END: Color32 = Color32::from_rgb(0x8A, 0x8A, 0x8A);
pub const TIMELINE_PUPPET_BAR: Color32 = Color32::from_rgb(0x52, 0x5C, 0x88);
pub const TAKE_SELECTED: Color32 = Color32::from_rgb(0x3D, 0xA5, 0xFF);
/// Dark text on the bright selected take (about 6.9:1).
pub const TAKE_SELECTED_TEXT: Color32 = BG_APP;
pub const TAKE_LABEL_TEXT: Color32 = Color32::WHITE;
/// Properties: context header and read-only rows.
pub const FONT_SIZE_PROPERTIES_HEADER: f32 = 12.0;
pub const FONT_SIZE_PROPERTY: f32 = 11.0;

pub fn apply_studio_theme(ctx: &egui::Context) {
    let mut visuals = Visuals::dark();
    visuals.dark_mode = true;
    visuals.override_text_color = Some(TEXT_PRIMARY);
    visuals.panel_fill = BG_PANEL;
    visuals.window_fill = BG_HEADER;
    visuals.extreme_bg_color = BG_INPUT;
    visuals.faint_bg_color = BG_SUBHEADER;
    visuals.code_bg_color = BG_INPUT;
    visuals.selection.bg_fill = ACCENT_BLUE;
    visuals.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.window_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.window_corner_radius = CornerRadius::same(4);

    visuals.widgets.noninteractive.bg_fill = BG_PANEL;
    visuals.widgets.noninteractive.weak_bg_fill = BG_PANEL;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);

    visuals.widgets.inactive.bg_fill = BG_SUBHEADER;
    visuals.widgets.inactive.weak_bg_fill = BG_HEADER;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(3);

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(0x38, 0x38, 0x38);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x32, 0x32, 0x32);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT_BLUE);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(3);

    visuals.widgets.active.bg_fill = ACCENT_BLUE;
    visuals.widgets.active.weak_bg_fill = ACCENT_BLUE;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT_BLUE_TEXT);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.active.corner_radius = CornerRadius::same(3);

    let mut style = (*ctx.style()).clone();
    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(6.0, 4.0);
    style.spacing.button_padding = egui::vec2(8.0, 3.0);
    style.spacing.window_margin = Margin::same(8);
    style.text_styles.insert(TextStyle::Body, FontId::proportional(12.5));
    style.text_styles.insert(TextStyle::Button, FontId::proportional(12.5));
    style.text_styles.insert(TextStyle::Small, FontId::proportional(11.0));
    style.text_styles.insert(TextStyle::Heading, FontId::proportional(14.5));
    style.text_styles.insert(TextStyle::Monospace, FontId::monospace(12.0));
    ctx.set_style(style);
}

#[must_use]
pub fn dock_style(style: &egui::Style) -> DockStyle {
    let mut dock = DockStyle::from_egui(style);
    dock.dock_area_padding = Some(Margin::same(2));
    dock.main_surface_border_stroke = Stroke::new(1.0_f32, BORDER_DARK);
    dock.main_surface_border_rounding = CornerRadius::ZERO;

    dock.separator.width = 2.0;
    dock.separator.color_idle = BORDER_DARK;
    dock.separator.color_hovered = ACCENT_BLUE;
    dock.separator.color_dragged = ACCENT_BLUE_TEXT;

    dock.tab_bar.bg_fill = BG_HEADER;
    dock.tab_bar.height = 26.0;
    dock.tab_bar.hline_color = BORDER_DARK;
    dock.tab_bar.corner_radius = CornerRadius::ZERO;

    dock.tab.tab_body.bg_fill = BG_PANEL;
    dock.tab.tab_body.stroke = Stroke::new(1.0_f32, BORDER_DARK);
    dock.tab.tab_body.inner_margin = Margin::same(0);

    dock.tab.active.bg_fill = BG_PANEL;
    dock.tab.active.text_color = TEXT_PRIMARY;
    dock.tab.active.outline_color = BORDER_DARK;

    dock.tab.focused.bg_fill = BG_PANEL;
    dock.tab.focused.text_color = Color32::WHITE;
    dock.tab.focused.outline_color = ACCENT_BLUE;

    dock.tab.inactive.bg_fill = BG_HEADER;
    dock.tab.inactive.text_color = TEXT_MUTED;
    dock.tab.inactive.outline_color = BORDER_DARK;

    dock.tab.hovered.bg_fill = BG_SUBHEADER;
    dock.tab.hovered.text_color = Color32::WHITE;
    dock.tab.hovered.outline_color = BORDER_SUBTLE;

    dock.tab.active_with_kb_focus.bg_fill = BG_PANEL;
    dock.tab.active_with_kb_focus.text_color = Color32::WHITE;
    dock.tab.active_with_kb_focus.outline_color = ACCENT_BLUE;

    dock
}

pub fn pill_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(egui::RichText::new(label).color(TEXT_PRIMARY).size(12.0))
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::new(1.0_f32, BORDER_PILL))
            .corner_radius(CornerRadius::same(14))
            .min_size(egui::vec2(110.0, 26.0)),
    )
}
