//! The behaviour list in the Properties panel: one row per behaviour of a
//! puppet with an on/off eye, an arm indicator, an expand chevron, its name
//! and a row menu; expanded, its inputs and parameter rows. The list only
//! reads the puppet and returns edits; the caller runs them as
//! `behavior.*` engine commands.

use std::collections::BTreeSet;

use eframe::egui::{self, Color32, RichText, Sense, Stroke, WidgetInfo, WidgetType};
use puppetcraft_rig::Puppet;
use puppetcraft_rig::behavior::{ArmState, Behavior, BehaviorParam, ParamValue};

use crate::theme;

/// User-facing text of the behaviour list. The app has no translation system
/// yet; keeping the strings here lets one be added without hunting for them.
mod text {
    pub const NO_BEHAVIORS: &str = "This puppet has no behaviors.";
    pub const ROW_MENU: &str = "Behavior menu";
    pub const ROW_MENU_NOT_IMPLEMENTED: &str = "The behavior menu is not implemented yet.";

    pub fn enabled(name: &str) -> String {
        format!("{name} on")
    }

    pub fn armed(name: &str) -> String {
        format!("{name} armed for recording")
    }

    pub fn no_input(name: &str) -> String {
        format!("{name} has no input to record")
    }

    pub fn expand(name: &str) -> String {
        format!("Show {name} settings")
    }
}

/// View state of the list that is not part of the document.
#[derive(Debug, Default)]
pub struct BehaviorListState {
    expanded: BTreeSet<String>,
    /// A number being dragged, by parameter key. It is sent as one command when
    /// the drag ends, so one drag is one undo step.
    dragging: Option<(String, f32)>,
}

/// An edit the list asks for: an engine command id and its arguments.
pub struct Edit {
    pub command: &'static str,
    pub args: serde_json::Value,
}

/// What the list returns besides edits.
#[derive(Default)]
pub struct Outcome {
    pub edits: Vec<Edit>,
    pub status: Option<String>,
}

struct Row<'a> {
    puppet: &'a Puppet,
    behavior: &'a Behavior,
}

impl Row<'_> {
    fn key(&self) -> String {
        format!("{}/{}", self.puppet.id, self.behavior.id)
    }

    fn args(&self, extra: serde_json::Value) -> serde_json::Value {
        let mut args = serde_json::json!({ "puppet": self.puppet.id, "behavior": self.behavior.id });
        if let (Some(args), serde_json::Value::Object(extra)) = (args.as_object_mut(), extra) {
            args.extend(extra);
        }
        args
    }
}

/// Draws the behaviours of `puppet`. `show_arm` hides the arm column where
/// recording does not apply (rig mode).
pub fn draw(ui: &mut egui::Ui, puppet: &Puppet, state: &mut BehaviorListState, show_arm: bool) -> Outcome {
    let mut outcome = Outcome::default();
    if puppet.behaviors.is_empty() {
        ui.label(RichText::new(text::NO_BEHAVIORS).color(theme::TEXT_MUTED).size(theme::FONT_SIZE_BEHAVIOR));
        return outcome;
    }
    for behavior in &puppet.behaviors {
        let row = Row { puppet, behavior };
        draw_behavior(ui, &row, state, show_arm, &mut outcome);
    }
    outcome
}

fn draw_behavior(ui: &mut egui::Ui, row: &Row<'_>, state: &mut BehaviorListState, show_arm: bool, outcome: &mut Outcome) {
    let behavior = row.behavior;
    let key = row.key();
    let expanded = state.expanded.contains(&key);

    ui.horizontal(|ui| {
        let eye = icon_button(ui, if behavior.enabled { "👁" } else { "◌" });
        let enabled = behavior.enabled;
        eye.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, enabled, text::enabled(&behavior.name)));
        if eye.clicked() {
            outcome.edits.push(Edit { command: "behavior.set_enabled", args: row.args(serde_json::json!({ "enabled": !behavior.enabled })) });
        }

        if show_arm {
            let arm = arm_indicator(ui, behavior.arm_state(), &behavior.name);
            if arm.clicked() {
                let armed = behavior.arm_state() != ArmState::Armed;
                outcome.edits.push(Edit { command: "behavior.set_armed", args: row.args(serde_json::json!({ "armed": armed })) });
            }
        }

        if chevron(ui, expanded, &behavior.name).clicked() {
            toggle(&mut state.expanded, key.clone());
        }

        let name_color = if behavior.enabled { theme::TEXT_PRIMARY } else { theme::TEXT_MUTED };
        ui.label(RichText::new(&behavior.name).color(name_color).size(theme::FONT_SIZE_BEHAVIOR));

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let menu = icon_button(ui, "☰");
            menu.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, text::ROW_MENU));
            if menu.on_hover_text(text::ROW_MENU_NOT_IMPLEMENTED).clicked() {
                outcome.status = Some(text::ROW_MENU_NOT_IMPLEMENTED.to_owned());
            }
        });
    });

    if !expanded {
        return;
    }
    ui.indent(&key, |ui| {
        if show_arm {
            for input in &behavior.inputs {
                ui.horizontal(|ui| {
                    let state = if input.armed { ArmState::Armed } else { ArmState::NotArmed };
                    if arm_indicator(ui, state, &format!("{}: {}", behavior.name, input.name)).clicked() {
                        outcome.edits.push(Edit {
                            command: "behavior.set_armed",
                            args: row.args(serde_json::json!({ "input": input.id, "armed": !input.armed })),
                        });
                    }
                    ui.label(RichText::new(&input.name).color(theme::TEXT_MUTED).size(theme::FONT_SIZE_BEHAVIOR));
                });
            }
        }
        draw_params(ui, row, &behavior.params, state, outcome);
    });
}

fn draw_params(ui: &mut egui::Ui, row: &Row<'_>, params: &[BehaviorParam], state: &mut BehaviorListState, outcome: &mut Outcome) {
    for param in params {
        let enabled = row.behavior.param_enabled(&param.id);
        let key = format!("{}/{}", row.key(), param.id);
        let label_color = if enabled { theme::TEXT_MUTED } else { theme::TEXT_DISABLED };

        if let ParamValue::Group(children) = &param.value {
            let expanded = state.expanded.contains(&key);
            ui.horizontal(|ui| {
                if chevron(ui, expanded, &param.label).clicked() {
                    toggle(&mut state.expanded, key.clone());
                }
                ui.label(RichText::new(&param.label).color(label_color).size(theme::FONT_SIZE_BEHAVIOR));
            });
            if expanded {
                ui.indent(&key, |ui| draw_params(ui, row, children, state, outcome));
            }
            continue;
        }

        ui.horizontal(|ui| {
            let label = ui.label(RichText::new(&param.label).color(label_color).size(theme::FONT_SIZE_BEHAVIOR));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // Editable values are drawn in the accent text colour; disabled ones greyed by egui.
                ui.visuals_mut().override_text_color = Some(if enabled { theme::ACCENT_BLUE_TEXT } else { theme::TEXT_DISABLED });
                let set = |value: serde_json::Value| Edit {
                    command: "behavior.set_param",
                    args: row.args(serde_json::json!({ "param": param.id, "value": value })),
                };
                match &param.value {
                    ParamValue::Bool(value) => {
                        let mut checked = *value;
                        if ui.add_enabled(enabled, egui::Checkbox::without_text(&mut checked)).labelled_by(label.id).changed() {
                            outcome.edits.push(set(serde_json::json!(checked)));
                        }
                    }
                    ParamValue::Number { value, unit, min, max } => {
                        let spec = NumberSpec { min: *min, max: *max, suffix: unit.suffix() };
                        if let Some(committed) = number_field(ui, enabled, &spec, *value, &key, state, label.id) {
                            outcome.edits.push(set(serde_json::json!(committed)));
                        }
                    }
                    ParamValue::Angle(degrees) => {
                        let spec = NumberSpec { min: -180.0, max: 180.0, suffix: "°" };
                        let committed = number_field(ui, enabled, &spec, *degrees, &key, state, label.id);
                        angle_dial(ui, shown_value(state, &key, *degrees), enabled);
                        if let Some(committed) = committed {
                            outcome.edits.push(set(serde_json::json!(committed)));
                        }
                    }
                    ParamValue::Choice { selected, options } => {
                        ui.add_enabled_ui(enabled, |ui| {
                            let current = options.get(*selected).map_or("", String::as_str);
                            let combo = egui::ComboBox::from_id_salt(&key).selected_text(current).show_ui(ui, |ui| {
                                for (index, option) in options.iter().enumerate() {
                                    if ui.selectable_label(index == *selected, option).clicked() && index != *selected {
                                        outcome.edits.push(set(serde_json::json!(index)));
                                    }
                                }
                            });
                            let _ = combo.response.labelled_by(label.id);
                        });
                    }
                    ParamValue::Group(_) => {}
                }
            });
        });
    }
}

struct NumberSpec {
    min: f32,
    max: f32,
    suffix: &'static str,
}

/// The value to show: the one being dragged, if this field is being dragged.
fn shown_value(state: &BehaviorListState, key: &str, value: f32) -> f32 {
    state.dragging.as_ref().filter(|(k, _)| k == key).map_or(value, |(_, v)| *v)
}

/// A number field that sends one edit when a drag ends, and one per typed or
/// keyboard change. Returns the value to send, if any.
fn number_field(
    ui: &mut egui::Ui,
    enabled: bool,
    spec: &NumberSpec,
    value: f32,
    key: &str,
    state: &mut BehaviorListState,
    label: egui::Id,
) -> Option<f32> {
    let mut shown = shown_value(state, key, value);
    let drag_speed = f64::from((spec.max - spec.min).abs() / 200.0).max(0.01);
    let field = egui::DragValue::new(&mut shown).range(spec.min..=spec.max).suffix(spec.suffix).speed(drag_speed).update_while_editing(false);
    let response = ui.add_enabled(enabled, field).labelled_by(label);
    let mut commit = None;
    if response.dragged() {
        if response.changed() {
            state.dragging = Some((key.to_owned(), shown));
        }
    } else if response.changed() {
        commit = Some(shown);
    }
    if response.drag_stopped() {
        if let Some((dragged_key, dragged_value)) = state.dragging.take() {
            if dragged_key == key {
                commit = Some(dragged_value);
            }
        }
    }
    commit
}

fn toggle(set: &mut BTreeSet<String>, key: String) {
    if !set.remove(&key) {
        set.insert(key);
    }
}

fn icon_button(ui: &mut egui::Ui, glyph: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(glyph).size(theme::FONT_SIZE_BEHAVIOR).color(theme::TEXT_MUTED))
            .frame(false)
            .min_size(egui::Vec2::splat(theme::BEHAVIOR_ICON_SIZE)),
    )
}

/// Expand/collapse chevron, reported to assistive technology with its expanded state.
fn chevron(ui: &mut egui::Ui, expanded: bool, name: &str) -> egui::Response {
    let response = icon_button(ui, if expanded { "⏷" } else { "⏵" });
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, text::expand(name)));
    ui.ctx().accesskit_node_builder(response.id, |node| node.set_expanded(expanded));
    response
}

/// The arm indicator. Its three states differ in shape, not only colour:
/// a large filled dot (armed), a ring (can record, not armed) and a small dot
/// (nothing to record). Only the first two can be clicked.
fn arm_indicator(ui: &mut egui::Ui, state: ArmState, name: &str) -> egui::Response {
    let has_input = state != ArmState::NoInput;
    let sense = if has_input { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(egui::Vec2::splat(theme::BEHAVIOR_ICON_SIZE), sense);
    let center = rect.center();
    let radius = theme::ARM_DOT_RADIUS;
    let painter = ui.painter();
    match state {
        ArmState::Armed => {
            painter.circle_filled(center, radius, theme::RECORD_RED);
        }
        ArmState::NotArmed => {
            painter.circle_stroke(center, radius - theme::ARM_RING_WIDTH / 2.0, Stroke::new(theme::ARM_RING_WIDTH, theme::TEXT_MUTED));
        }
        ArmState::NoInput => {
            painter.circle_filled(center, theme::ARM_NO_INPUT_RADIUS, theme::TEXT_DISABLED);
        }
    }
    if response.has_focus() {
        painter.rect_stroke(rect, theme::FOCUS_CORNER_RADIUS, ui.visuals().selection.stroke, egui::StrokeKind::Inside);
    }
    if has_input {
        let armed = state == ArmState::Armed;
        response.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, armed, text::armed(name)));
    } else {
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, false, text::no_input(name)));
    }
    response
}

/// A small dial showing a direction; the number field next to it edits it.
fn angle_dial(ui: &mut egui::Ui, degrees: f32, enabled: bool) {
    let (_, rect) = ui.allocate_space(egui::Vec2::splat(theme::BEHAVIOR_ICON_SIZE));
    let color: Color32 = if enabled { theme::ACCENT_BLUE_TEXT } else { theme::TEXT_DISABLED };
    let center = rect.center();
    let radius = rect.width() * 0.4;
    let painter = ui.painter();
    painter.circle_stroke(center, radius, Stroke::new(theme::DIAL_STROKE_WIDTH, color));
    let (sin, cos) = degrees.to_radians().sin_cos();
    // 0° points up, positive angles turn clockwise.
    painter.line_segment([center, center + egui::vec2(sin, -cos) * radius], Stroke::new(theme::DIAL_STROKE_WIDTH, color));
}
