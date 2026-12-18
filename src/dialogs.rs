//! Modal dialogs: Preferences and Keyboard Shortcuts. Both dim and block the
//! main window while open (egui `Modal`), close with Escape or their ×, and put
//! confirm/cancel pills at the bottom right, confirm first.

use eframe::egui::{self, Key, RichText};
use puppetcraft_engine::Session;

use crate::menu::MenuSettings;
use crate::number_field::{NumberSpec, ScrubState, number_field};
use crate::shortcuts::BINDINGS;
use crate::theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PrefPage {
    #[default]
    General,
    Timeline,
    Recording,
}

impl PrefPage {
    const ALL: [Self; 3] = [Self::General, Self::Timeline, Self::Recording];

    const fn title(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Timeline => "Timeline",
            Self::Recording => "Recording",
        }
    }
}

/// What Cancel puts back.
#[derive(Debug, Clone)]
struct Snapshot {
    ui_scale: f32,
    settings: MenuSettings,
    fps: Option<f32>,
}

#[derive(Debug, Default)]
pub struct PreferencesDialog {
    page: PrefPage,
    snapshot: Option<Snapshot>,
    numbers: ScrubState,
}

/// A titled title row with a close ×; returns whether × was clicked.
fn title_row(ui: &mut egui::Ui, title: &str) -> bool {
    let mut close = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).strong().color(theme::TEXT_PRIMARY));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            close = ui.small_button("✕").on_hover_text("Close").clicked();
        });
    });
    ui.separator();
    close
}

/// A row whose label is right-aligned against the control, so rows line up on one seam.
fn seam_row(ui: &mut egui::Ui, label: &str, control: impl FnOnce(&mut egui::Ui, egui::Id)) {
    ui.horizontal(|ui| {
        let label_id = ui
            .allocate_ui_with_layout(egui::vec2(theme::DIALOG_LABEL_WIDTH, 20.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(label).color(theme::TEXT_MUTED)).id
            })
            .inner;
        control(ui, label_id);
    });
}

/// A group framed with its title in the top border.
fn group(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(6.0);
    ui.label(RichText::new(title).color(theme::TEXT_MUTED).small());
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        add(ui);
    });
}

impl PreferencesDialog {
    /// Draws the dialog; returns whether it stays open. Values apply live; Cancel restores them.
    pub fn show(&mut self, ctx: &egui::Context, ui_scale: &mut f32, settings: &mut MenuSettings, session: &mut Session) -> bool {
        let initial_fps = session.document.scenes.get(session.document.active_scene).map(|scene| scene.fps);
        let snapshot = self.snapshot.get_or_insert_with(|| Snapshot { ui_scale: *ui_scale, settings: settings.clone(), fps: initial_fps }).clone();
        let mut keep_open = true;
        let mut cancel = false;
        let modal = egui::Modal::new(egui::Id::new("preferences")).show(ctx, |ui| {
            ui.set_width(theme::DIALOG_WIDTH);
            cancel |= title_row(ui, "Preferences");
            ui.horizontal_top(|ui| {
                // Left: categories, the selected one on a lighter band.
                ui.vertical(|ui| {
                    ui.set_width(theme::DIALOG_CATEGORY_WIDTH);
                    for page in PrefPage::ALL {
                        if ui.selectable_label(self.page == page, page.title()).clicked() {
                            self.page = page;
                        }
                    }
                });
                ui.separator();
                ui.vertical(|ui| {
                    ui.label(RichText::new(self.page.title()).strong());
                    match self.page {
                        PrefPage::General => {
                            group(ui, "Interface", |ui| {
                                seam_row(ui, "Interface scale", |ui, _| {
                                    if ui.add(egui::Slider::new(ui_scale, 0.8..=1.6).step_by(0.05)).changed() {
                                        ctx.set_zoom_factor(*ui_scale);
                                    }
                                });
                            });
                            if theme::pill(ui, "Restore Defaults", false).clicked() {
                                *ui_scale = 1.0;
                                ctx.set_zoom_factor(1.0);
                            }
                        }
                        PrefPage::Timeline => {
                            group(ui, "Scene", |ui| {
                                if let Some(fps) = session.document.scenes.get(session.document.active_scene).map(|scene| scene.fps) {
                                    seam_row(ui, "Frame rate", |ui, label_id| {
                                        let spec = NumberSpec { min: 12.0, max: 60.0, suffix: " fps" };
                                        if let Some(new) = number_field(ui, &mut self.numbers, "scene-fps", fps, &spec, true, label_id) {
                                            let _ = session.execute("scene.set_fps", &serde_json::json!({ "fps": new }));
                                        }
                                    });
                                }
                            });
                            group(ui, "Snapping", |ui| {
                                seam_row(ui, "Snap to frames", |ui, _| {
                                    ui.checkbox(&mut settings.snap_to_frames, "");
                                });
                            });
                            if theme::pill(ui, "Restore Defaults", false).clicked() {
                                settings.snap_to_frames = MenuSettings::default().snap_to_frames;
                            }
                        }
                        PrefPage::Recording => {
                            group(ui, "Before recording", |ui| {
                                seam_row(ui, "Countdown", |ui, _| {
                                    ui.checkbox(&mut settings.countdown_before_recording, "");
                                });
                            });
                            if theme::pill(ui, "Restore Defaults", false).clicked() {
                                settings.countdown_before_recording = MenuSettings::default().countdown_before_recording;
                            }
                        }
                    }
                });
            });
            ui.separator();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // Right to left: Cancel is laid out first so OK ends up on its left.
                cancel |= theme::pill(ui, "Cancel", false).clicked();
                if theme::pill(ui, "OK", true).clicked() {
                    keep_open = false;
                }
            });
        });
        if cancel || modal.should_close() {
            *ui_scale = snapshot.ui_scale;
            ctx.set_zoom_factor(snapshot.ui_scale);
            *settings = snapshot.settings;
            if let Some(fps) = snapshot.fps {
                let _ = session.execute("scene.set_fps", &serde_json::json!({ "fps": fps }));
            }
            keep_open = false;
        }
        if !keep_open {
            self.snapshot = None;
        }
        keep_open
    }
}

/// Keyboard rows for the drawing: each key's egui key and its cap label.
const KEYBOARD: &[&[(Key, &str)]] = &[
    &[
        (Key::Escape, "Esc"),
        (Key::F1, "F1"),
        (Key::F2, "F2"),
        (Key::F3, "F3"),
        (Key::F4, "F4"),
        (Key::F5, "F5"),
        (Key::F6, "F6"),
        (Key::F7, "F7"),
        (Key::F8, "F8"),
        (Key::F9, "F9"),
    ],
    &[
        (Key::Backtick, "`"),
        (Key::Num1, "1"),
        (Key::Num2, "2"),
        (Key::Num3, "3"),
        (Key::Num4, "4"),
        (Key::Num5, "5"),
        (Key::Num6, "6"),
        (Key::Num7, "7"),
        (Key::Num8, "8"),
        (Key::Num9, "9"),
        (Key::Num0, "0"),
        (Key::Minus, "-"),
        (Key::Equals, "="),
    ],
    &[
        (Key::Q, "Q"),
        (Key::W, "W"),
        (Key::E, "E"),
        (Key::R, "R"),
        (Key::T, "T"),
        (Key::Y, "Y"),
        (Key::U, "U"),
        (Key::I, "I"),
        (Key::O, "O"),
        (Key::P, "P"),
        (Key::OpenBracket, "["),
        (Key::CloseBracket, "]"),
        (Key::Backslash, "\\"),
    ],
    &[
        (Key::A, "A"),
        (Key::S, "S"),
        (Key::D, "D"),
        (Key::F, "F"),
        (Key::G, "G"),
        (Key::H, "H"),
        (Key::J, "J"),
        (Key::K, "K"),
        (Key::L, "L"),
        (Key::Home, "Home"),
    ],
    &[
        (Key::Z, "Z"),
        (Key::X, "X"),
        (Key::C, "C"),
        (Key::V, "V"),
        (Key::B, "B"),
        (Key::N, "N"),
        (Key::M, "M"),
        (Key::ArrowLeft, "←"),
        (Key::ArrowRight, "→"),
    ],
    &[(Key::Space, "Space")],
];

/// The first action bound to `key` (any modifiers), for the key cap.
fn action_on(key: Key) -> Option<&'static str> {
    BINDINGS.iter().find(|b| b.shortcut.logical_key == key).map(|b| b.label)
}

/// The group a binding is listed under: the part of its label before ':', or "General".
fn group_of(label: &str) -> &str {
    label.split_once(':').map_or("General", |(group, _)| group)
}

/// Draws the shortcuts window; returns whether it stays open.
pub fn shortcuts(ctx: &egui::Context, filter: &mut String) -> bool {
    let mut close = false;
    let modal = egui::Modal::new(egui::Id::new("keyboard_shortcuts")).show(ctx, |ui| {
        ui.set_width(theme::SHORTCUT_DIALOG_WIDTH);
        close |= title_row(ui, "Keyboard Shortcuts");
        // Keyboard drawing: bound keys tinted, with their action on top and the key label below.
        for row in KEYBOARD {
            ui.horizontal(|ui| {
                for (key, cap) in *row {
                    let action = action_on(*key);
                    let width = if *key == Key::Space { theme::KEY_CAP * 6.0 } else { theme::KEY_CAP };
                    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, theme::KEY_CAP), egui::Sense::hover());
                    let fill = if action.is_some() { theme::KEY_BOUND } else { theme::BG_INPUT };
                    ui.painter().rect(rect, 3.0, fill, egui::Stroke::new(1.0_f32, theme::BORDER_CONTROL), egui::StrokeKind::Inside);
                    if let Some(action) = action {
                        let short: String = action.rsplit(':').next().unwrap_or(action).trim().chars().take(6).collect();
                        ui.painter().text(
                            rect.left_top() + egui::vec2(3.0, 2.0),
                            egui::Align2::LEFT_TOP,
                            short,
                            egui::FontId::proportional(7.5),
                            theme::TEXT_PRIMARY,
                        );
                        let _ = response.on_hover_text(action);
                    }
                    ui.painter().text(
                        rect.left_bottom() + egui::vec2(3.0, -2.0),
                        egui::Align2::LEFT_BOTTOM,
                        *cap,
                        egui::FontId::proportional(9.0),
                        theme::TEXT_MUTED,
                    );
                }
            });
        }
        ui.horizontal(|ui| {
            let (swatch, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
            ui.painter().rect_filled(swatch, 2.0, theme::KEY_BOUND);
            ui.label(RichText::new("Bound to a command (with or without modifiers)").small().color(theme::TEXT_MUTED));
        });
        ui.separator();
        ui.add(egui::TextEdit::singleline(filter).hint_text("Search shortcuts...").desired_width(f32::INFINITY));
        let query = filter.to_lowercase();
        egui::ScrollArea::vertical().max_height(theme::SHORTCUT_LIST_HEIGHT).show(ui, |ui| {
            let mut groups: Vec<&str> = BINDINGS.iter().map(|b| group_of(b.label)).collect();
            groups.dedup();
            groups.sort_unstable();
            groups.dedup();
            for group in groups {
                let rows: Vec<_> = BINDINGS
                    .iter()
                    .filter(|b| group_of(b.label) == group)
                    .filter(|b| {
                        query.is_empty()
                            || b.label.to_lowercase().contains(&query)
                            || ctx.format_shortcut(&b.shortcut).to_lowercase().contains(&query)
                    })
                    .collect();
                if rows.is_empty() {
                    continue;
                }
                ui.label(RichText::new(group).strong());
                egui::Grid::new(("shortcut_group", group)).num_columns(2).show(ui, |ui| {
                    for binding in rows {
                        ui.label(binding.label.rsplit(':').next().unwrap_or(binding.label).trim());
                        ui.label(RichText::new(ctx.format_shortcut(&binding.shortcut)).monospace().color(theme::TEXT_MUTED));
                        ui.end_row();
                    }
                });
            }
        });
        ui.separator();
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            close |= theme::pill(ui, "Close", true).clicked();
        });
    });
    !(close || modal.should_close())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bound_key_is_on_the_drawn_keyboard() {
        for binding in BINDINGS {
            let key = binding.shortcut.logical_key;
            assert!(KEYBOARD.iter().any(|row| row.iter().any(|(k, _)| *k == key)), "{} ({key:?}) has no key cap", binding.label);
        }
    }
}
