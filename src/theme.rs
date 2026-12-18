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

/// Behaviour list in the Properties panel.
pub const FONT_SIZE_BEHAVIOR: f32 = 11.5;
pub const BEHAVIOR_ICON_SIZE: f32 = 18.0;
pub const ARM_DOT_RADIUS: f32 = 4.5;
pub const ARM_RING_WIDTH: f32 = 1.5;
/// Much smaller than [`ARM_DOT_RADIUS`], so "nothing to record" reads by size, not colour.
pub const ARM_NO_INPUT_RADIUS: f32 = 1.5;
pub const DIAL_STROKE_WIDTH: f32 = 1.5;
pub const FOCUS_CORNER_RADIUS: f32 = 2.0;
pub const BEHAVIOR_RENAME_WIDTH: f32 = 140.0;

pub const ACCENT_BLUE: Color32 = Color32::from_rgb(0x26, 0x80, 0xEB);
pub const ACCENT_BLUE_TEXT: Color32 = Color32::from_rgb(0x4B, 0x9C, 0xFF);
pub const RECORD_RED: Color32 = Color32::from_rgb(0xE0, 0x46, 0x46);
pub const TAKE_BLUE: Color32 = Color32::from_rgb(0x2C, 0x99, 0xEB);
pub const TAKE_SLATE: Color32 = Color32::from_rgb(0x6D, 0x7A, 0x85);
pub const TAKE_OLIVE: Color32 = Color32::from_rgb(0x5E, 0x7D, 0x4E);
pub const TAKE_TEAL: Color32 = Color32::from_rgb(0x2E, 0x7A, 0x7B);
/// Height kept for the project list's bottom button strip.
pub const PROJECT_STRIP_HEIGHT: f32 = 34.0;

/// Rig layer tree: indent per depth, also the width of a row's empty chevron cell.
pub const LAYER_TREE_INDENT: f32 = 14.0;
/// Width of a layer row's eye cell, kept when a swap-set member has no eye.
pub const LAYER_TREE_EYE_CELL: f32 = 20.0;
pub const RIG_ISSUES_HEIGHT: f32 = 110.0;
pub const WARNING: Color32 = Color32::from_rgb(0xE8, 0xB8, 0x38);
/// Pills by the selected layer on the rig canvas: tags (warm) and swap set (accent).
pub const CANVAS_PILL_HEIGHT: f32 = 16.0;
pub const CANVAS_PILL_RADIUS: u8 = 8;
pub const CANVAS_TAG_PILL: Color32 = Color32::from_rgb(0x8A, 0x4B, 0x12);
pub const CANVAS_SWAP_PILL: Color32 = Color32::from_rgb(0x1D, 0x5F, 0xB8);
pub const CANVAS_PILL_TEXT: Color32 = Color32::WHITE;
/// Numbers the user can drag or type are drawn in the accent colour; values
/// they cannot change are grey, so the two read apart at a glance.
pub const EDITABLE_NUMBER: Color32 = ACCENT_BLUE_TEXT;
pub const READ_ONLY_VALUE: Color32 = TEXT_MUTED;
/// Outline of the dock panel under the pointer.
pub const PANEL_HOVER_OUTLINE: Color32 = ACCENT_BLUE;
pub const PANEL_HOVER_OUTLINE_WIDTH: f32 = 1.0;

/// Adds a number field drawn in [`EDITABLE_NUMBER`].
pub fn editable_number(ui: &mut egui::Ui, field: egui::DragValue<'_>) -> egui::Response {
    ui.scope(|ui| {
        ui.visuals_mut().override_text_color = Some(EDITABLE_NUMBER);
        ui.add(field)
    })
    .inner
}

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

    // Flat selection: a slightly lighter full-row band, no accent fill (accent is for takes and active tools).
    visuals.selection.bg_fill = BG_ROW_SELECTED;
    visuals.selection.stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    // Checkbox squares and dropdown boxes are dark with a light outline.
    visuals.widgets.inactive.bg_fill = BG_INPUT;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_CONTROL);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    // Tooltips and menus: a dark box with a light border, no shadow, square-ish corners.
    visuals.popup_shadow = egui::Shadow::NONE;
    visuals.window_shadow = egui::Shadow::NONE;
    visuals.window_stroke = Stroke::new(1.0_f32, BORDER_POPUP);
    visuals.menu_corner_radius = CornerRadius::same(3);

    let mut style = (*ctx.style()).clone();
    style.visuals = visuals;
    style.interaction.tooltip_delay = TOOLTIP_DELAY_SECS;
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

    // The active tab is brighter with a thin underline under its name.
    dock.tab.hline_below_active_tab_name = true;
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

pub const BORDER_CONTROL: Color32 = Color32::from_rgb(0x6A, 0x6A, 0x6A);
pub const BORDER_POPUP: Color32 = Color32::from_rgb(0x5A, 0x5A, 0x5A);
/// The default (confirm) pill in a dialog has a brighter border.
pub const BORDER_PILL_DEFAULT: Color32 = Color32::from_rgb(0xD0, 0xD0, 0xD0);
pub const BG_SECTION_STRIP: Color32 = Color32::from_rgb(0x2A, 0x2A, 0x2A);
/// Units after a number are muted.
pub const UNIT_TEXT: Color32 = TEXT_MUTED;
pub const TOOLTIP_DELAY_SECS: f32 = 0.8;
/// Dialogs.
pub const DIALOG_WIDTH: f32 = 520.0;
pub const DIALOG_CATEGORY_WIDTH: f32 = 110.0;
/// Labels in a dialog row end on this seam.
pub const DIALOG_LABEL_WIDTH: f32 = 140.0;
pub const SHORTCUT_DIALOG_WIDTH: f32 = 620.0;
pub const SHORTCUT_LIST_HEIGHT: f32 = 220.0;
pub const KEY_CAP: f32 = 36.0;
pub const KEY_BOUND: Color32 = Color32::from_rgb(0x24, 0x4E, 0x80);

/// Groups digits in threes with commas: "1920" → "1,920". Leaves a sign and decimals alone.
#[must_use]
pub fn group_thousands(number: &str) -> String {
    let (sign, rest) = number.strip_prefix('-').map_or(("", number), |r| ("-", r));
    let (int, frac) = rest.split_once('.').map_or((rest, None), |(i, f)| (i, Some(f)));
    if !int.chars().all(|c| c.is_ascii_digit()) {
        return number.to_owned();
    }
    let mut grouped = String::new();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(c);
    }
    match frac {
        Some(f) => format!("{sign}{grouped}.{f}"),
        None => format!("{sign}{grouped}"),
    }
}

/// A value with its unit: the number in the editable accent (or grey when read-only),
/// then the unit muted, separated by a space ("1,920 px").
pub fn value_with_unit(ui: &mut egui::Ui, value: f64, decimals: usize, unit: &str, editable: bool, size: f32) -> egui::Response {
    let number = group_thousands(&format!("{value:.decimals$}"));
    let mut job = egui::text::LayoutJob::default();
    let number_color = if editable { ACCENT_BLUE_TEXT } else { TEXT_MUTED };
    job.append(&number, 0.0, egui::TextFormat { font_id: FontId::proportional(size), color: number_color, ..Default::default() });
    if !unit.is_empty() {
        job.append(unit, size * 0.3, egui::TextFormat { font_id: FontId::proportional(size), color: UNIT_TEXT, ..Default::default() });
    }
    ui.label(job)
}

/// A label that ends in an ellipsis when it does not fit, with the full text on hover.
pub fn truncated_label(ui: &mut egui::Ui, text: egui::RichText, full: &str) -> egui::Response {
    ui.add(egui::Label::new(text).truncate()).on_hover_text(full)
}

/// A Properties section: a full-width strip a step lighter than the panel, with a chevron and label.
pub fn section(ui: &mut egui::Ui, title: &str, default_open: bool, add_contents: impl FnOnce(&mut egui::Ui)) {
    let id = ui.make_persistent_id(("section", title));
    let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, default_open);
    let open = state.is_open();
    let strip = egui::Frame::NONE.fill(BG_SECTION_STRIP).inner_margin(Margin::symmetric(4, 3)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(if open { "⏷" } else { "⏵" }).color(TEXT_MUTED).size(10.0));
            ui.label(egui::RichText::new(title).color(TEXT_PRIMARY).strong());
        });
    });
    let header = strip.response.interact(egui::Sense::click());
    header.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::CollapsingHeader, true, title));
    ui.ctx().accesskit_node_builder(header.id, |node| node.set_expanded(open));
    if header.clicked() {
        state.toggle(ui);
    }
    state.store(ui.ctx());
    if open {
        egui::Frame::NONE.inner_margin(Margin { left: 10, right: 2, top: 2, bottom: 4 }).show(ui, add_contents);
    }
}

/// A pill-shaped outline text button; `default` gives the dialog's confirm button a brighter border.
pub fn pill(ui: &mut egui::Ui, label: &str, default: bool) -> egui::Response {
    ui.add(
        egui::Button::new(egui::RichText::new(label).color(TEXT_PRIMARY))
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::new(1.0_f32, if default { BORDER_PILL_DEFAULT } else { BORDER_PILL }))
            .corner_radius(CornerRadius::same(14)),
    )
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thousands_are_grouped_and_signs_decimals_and_short_numbers_kept() {
        assert_eq!(group_thousands("1920"), "1,920");
        assert_eq!(group_thousands("1234567.25"), "1,234,567.25");
        assert_eq!(group_thousands("-12000"), "-12,000");
        assert_eq!(group_thousands("999"), "999");
        assert_eq!(group_thousands("NaN"), "NaN");
    }
}
