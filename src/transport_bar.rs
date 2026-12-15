//! Transport bar under the stage: time readout, playback controls and speed.
//! Every action runs a `transport.*` engine command, so automation and the
//! keyboard shortcuts (see `shortcuts`) do the same.

use eframe::egui::{self, Color32, Margin, RichText, WidgetInfo, WidgetType};
use puppetcraft_engine::Session;
use puppetcraft_engine::transport::{MAX_SPEED, MIN_SPEED, Timecode};

use crate::shortcuts::{self, Action};
use crate::theme;
use crate::timeline_view::SCENE_ZOOM_LADDER;

/// User-facing text of the transport bar. The app has no translation system
/// yet; keeping the strings here lets one be added without hunting for them.
mod text {
    pub const GO_TO_START: &str = "Go to Start";
    pub const PREVIOUS_FRAME: &str = "Previous Frame";
    pub const STOP: &str = "Stop";
    pub const PLAY: &str = "Play";
    pub const NEXT_FRAME: &str = "Next Frame";
    pub const RECORD: &str = "Record";
    pub const SPEED: &str = "Speed";
    pub const PLAYING: &str = "Playing";
    pub const STOPPED: &str = "Stopped";
    pub const NO_SCENE: &str = "No scene";

    pub fn frame_number(frame: u64) -> String {
        format!("frame {frame}")
    }

    pub fn frame_rate(fps: f32) -> String {
        format!("{fps} fps")
    }
}

/// What the bar asks of the panel beyond transport commands: recording is
/// still the panel's (it turns live input into a take when it stops).
#[derive(Default)]
pub struct BarEvents {
    pub record_clicked: bool,
    pub stop_clicked: bool,
}

/// Draws the transport bar and runs its transport commands.
/// `scene_zoom` is the scene panel's zoom (`None` = fit); `fit_scale` is what fit currently shows.
pub fn draw(
    ui: &mut egui::Ui,
    session: &mut Session,
    recording: bool,
    status_message: &mut Option<String>,
    scene_zoom: &mut Option<f32>,
    fit_scale: f32,
) -> BarEvents {
    let mut events = BarEvents::default();
    let scene = session.document.scenes.get(session.document.active_scene).map(|scene| scene.fps);
    let transport = session.transport().clone();
    let mut commands: Vec<(&'static str, serde_json::Value)> = Vec::new();

    egui::Frame::NONE.fill(theme::BG_PANEL).inner_margin(Margin::symmetric(10, 4)).show(ui, |ui| {
        ui.horizontal_centered(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.horizontal(|ui| {
                    let timecode = scene.map_or_else(|| text::NO_SCENE.to_owned(), |fps| Timecode::from_frame(transport.frame(), fps).to_string());
                    ui.label(RichText::new(timecode).monospace().size(theme::FONT_SIZE_TIMECODE).color(theme::TEXT_PRIMARY));
                    ui.label(RichText::new(text::frame_number(transport.frame())).size(theme::FONT_SIZE_TRANSPORT_DETAIL).color(theme::TEXT_MUTED));
                });
                ui.horizontal(|ui| {
                    if let Some(fps) = scene {
                        ui.label(RichText::new(text::frame_rate(fps)).size(theme::FONT_SIZE_TRANSPORT_DETAIL).color(theme::TEXT_MUTED));
                    }
                    // The play state in words, so it never depends on the button colour alone.
                    // A live region, so a change by shortcut is announced.
                    let state = if transport.playing() { text::PLAYING } else { text::STOPPED };
                    let state = ui.label(RichText::new(state).size(theme::FONT_SIZE_TRANSPORT_DETAIL).color(theme::TEXT_MUTED));
                    ui.ctx().accesskit_node_builder(state.id, |node| node.set_live(egui::accesskit::Live::Polite));
                });
            });

            ui.add_space(24.0);
            let ctx = ui.ctx().clone();
            let tip = |label: &str, action: Action| shortcuts::with_shortcut(&ctx, label, action);

            if transport_button(ui, "⏮", text::GO_TO_START, None).on_hover_text(tip(text::GO_TO_START, Action::GoToStart)).clicked() {
                commands.push(("transport.go_to_start", serde_json::json!({})));
            }
            if transport_button(ui, "◀", text::PREVIOUS_FRAME, None).on_hover_text(tip(text::PREVIOUS_FRAME, Action::PreviousFrame)).clicked() {
                commands.push(("transport.previous_frame", serde_json::json!({})));
            }
            if transport_button(ui, "⏹", text::STOP, Some(!transport.playing())).on_hover_text(tip(text::STOP, Action::PlayStop)).clicked() {
                commands.push(("transport.stop", serde_json::json!({})));
                events.stop_clicked = true;
            }
            if transport_button(ui, "▶", text::PLAY, Some(transport.playing())).on_hover_text(tip(text::PLAY, Action::PlayStop)).clicked() {
                commands.push(("transport.play", serde_json::json!({})));
            }
            if transport_button(ui, "▶|", text::NEXT_FRAME, None).on_hover_text(tip(text::NEXT_FRAME, Action::NextFrame)).clicked() {
                commands.push(("transport.next_frame", serde_json::json!({})));
            }
            let rec_color = if recording { Color32::WHITE } else { theme::RECORD_RED };
            let rec_fill = if recording { theme::RECORD_RED } else { theme::BG_SUBHEADER };
            let record = ui
                .add(egui::Button::new(RichText::new("●").color(rec_color)).fill(rec_fill).min_size(egui::Vec2::splat(theme::TRANSPORT_BUTTON_SIZE)));
            record.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, recording, text::RECORD));
            if record.on_hover_text(text::RECORD).clicked() {
                events.record_clicked = true;
            }

            ui.add_space(8.0);
            let speed_label = ui.label(RichText::new(text::SPEED).size(theme::FONT_SIZE_TRANSPORT_DETAIL).color(theme::TEXT_MUTED));
            let mut speed = transport.speed();
            let speed_field = ui
                .add(egui::DragValue::new(&mut speed).range(MIN_SPEED..=MAX_SPEED).speed(0.05).fixed_decimals(1).suffix("x"))
                .labelled_by(speed_label.id);
            if speed_field.changed() {
                commands.push(("transport.set_speed", serde_json::json!({ "speed": speed })));
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // Fit shows its current percentage in parentheses; a ladder level shows plainly.
                let shown = scene_zoom.map_or_else(|| format!("({:.0}%)", fit_scale * 100.0), |z| format!("{:.1}%", z * 100.0));
                egui::ComboBox::from_id_salt("scene_zoom").selected_text(RichText::new(shown).color(theme::ACCENT_BLUE_TEXT)).show_ui(ui, |ui| {
                    if ui.selectable_label(scene_zoom.is_none(), "Fit").clicked() {
                        *scene_zoom = None;
                    }
                    for level in SCENE_ZOOM_LADDER {
                        if ui.selectable_label(*scene_zoom == Some(level), format!("{:.1}%", level * 100.0)).clicked() {
                            *scene_zoom = Some(level);
                        }
                    }
                });
                ui.label(RichText::new("↺  ▦  📷  ◈").color(theme::TEXT_MUTED).size(12.0));
            });
        });
    });

    for (command, args) in commands {
        if let Err(err) = session.execute(command, &args) {
            *status_message = Some(err.to_string());
        }
    }
    events
}

/// An icon button whose accessible name is `name`, not its glyph. `selected`
/// marks a button that shows state (Play, Stop): it is filled and reported as pressed.
fn transport_button(ui: &mut egui::Ui, glyph: &str, name: &'static str, selected: Option<bool>) -> egui::Response {
    let active = selected == Some(true);
    let mut button = egui::Button::new(RichText::new(glyph).color(if active { Color32::WHITE } else { theme::TEXT_PRIMARY }))
        .min_size(egui::Vec2::splat(theme::TRANSPORT_BUTTON_SIZE));
    if active {
        button = button.fill(theme::TRANSPORT_ACTIVE_FILL);
    }
    let response = ui.add(button);
    response.widget_info(|| match selected {
        Some(selected) => WidgetInfo::selected(WidgetType::Button, true, selected, name),
        None => WidgetInfo::labeled(WidgetType::Button, true, name),
    });
    response
}
