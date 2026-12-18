//! The editable number field used wherever a number can be changed.
//!
//! - Press and drag scrubs the value; the change is sent once, when the drag
//!   ends, and not at all when the drag ends where it started.
//! - A click without movement turns the field into a text box with the number
//!   selected and the unit hidden. Enter (or leaving the field) sends the typed
//!   value through the same path; Escape cancels and sends nothing.
//! - Up/Down while typing step the value; each step is sent.
//!
//! The text editing comes from egui's `DragValue`; this module decides what
//! is sent, so every field records undo steps the same way.

use eframe::egui;

/// What happened to a field this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FieldEvent {
    /// Dragging moved the value to this.
    Dragged(f32),
    /// The drag was released.
    DragReleased,
    /// A typed or stepped value was accepted.
    Entered(f32),
}

/// Remembers the one field being dragged, so it is sent once on release.
#[derive(Debug, Default)]
pub struct ScrubState {
    /// (field key, value when the drag started, value now)
    dragging: Option<(String, f32, f32)>,
}

impl ScrubState {
    /// The value to show: the dragged one while this field is being dragged.
    #[must_use]
    pub fn shown(&self, key: &str, value: f32) -> f32 {
        self.dragging.as_ref().filter(|(k, _, _)| k == key).map_or(value, |(_, _, now)| *now)
    }

    /// Feeds one event for the field `key` whose stored value is `value`;
    /// returns the value to send, if any.
    pub fn on(&mut self, key: &str, value: f32, event: FieldEvent) -> Option<f32> {
        match event {
            FieldEvent::Dragged(now) => {
                let start = self.dragging.as_ref().filter(|(k, _, _)| k == key).map_or(value, |(_, start, _)| *start);
                self.dragging = Some((key.to_owned(), start, now));
                None
            }
            FieldEvent::DragReleased => match self.dragging.take() {
                Some((k, start, now)) if k == key && now != start => Some(now),
                Some(other) if other.0 != key => {
                    self.dragging = Some(other);
                    None
                }
                _ => None,
            },
            FieldEvent::Entered(new) => (new != value).then_some(new),
        }
    }
}

/// Limits and unit of a field.
pub struct NumberSpec {
    pub min: f32,
    pub max: f32,
    /// Shown after the number, not while typing.
    pub suffix: &'static str,
}

/// Draws the field (in the editable-number colour) and returns a value to send, if any.
pub fn number_field(
    ui: &mut egui::Ui,
    state: &mut ScrubState,
    key: &str,
    value: f32,
    spec: &NumberSpec,
    enabled: bool,
    label: egui::Id,
) -> Option<f32> {
    let mut shown = state.shown(key, value);
    let drag_speed = f64::from((spec.max - spec.min).abs() / 200.0).max(0.01);
    let field = egui::DragValue::new(&mut shown).range(spec.min..=spec.max).suffix(spec.suffix).speed(drag_speed).update_while_editing(false);
    let response = ui
        .scope(|ui| {
            if enabled {
                ui.visuals_mut().override_text_color = Some(crate::theme::EDITABLE_NUMBER);
            }
            ui.add_enabled(enabled, field)
        })
        .inner
        .labelled_by(label);
    let mut send = None;
    if response.dragged() && response.changed() {
        send = state.on(key, value, FieldEvent::Dragged(shown));
    } else if response.changed() {
        send = state.on(key, value, FieldEvent::Entered(shown));
    }
    if response.drag_stopped() {
        send = state.on(key, value, FieldEvent::DragReleased).or(send);
    }
    send
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drag_is_sent_once_on_release_and_not_at_all_when_it_ends_where_it_began() {
        let mut state = ScrubState::default();
        assert_eq!(state.on("a", 10.0, FieldEvent::Dragged(12.0)), None);
        assert_eq!(state.on("a", 10.0, FieldEvent::Dragged(15.0)), None);
        assert_eq!(state.shown("a", 10.0), 15.0, "the field shows the dragged value while dragging");
        assert_eq!(state.on("a", 10.0, FieldEvent::DragReleased), Some(15.0));
        assert_eq!(state.shown("a", 10.0), 10.0);

        assert_eq!(state.on("a", 10.0, FieldEvent::Dragged(14.0)), None);
        assert_eq!(state.on("a", 10.0, FieldEvent::Dragged(10.0)), None);
        assert_eq!(state.on("a", 10.0, FieldEvent::DragReleased), None, "a drag back to the start sends nothing");
    }

    #[test]
    fn typing_sends_only_a_changed_value_and_leaves_another_fields_drag_alone() {
        let mut state = ScrubState::default();
        assert_eq!(state.on("a", 10.0, FieldEvent::Entered(10.0)), None, "Enter on the same number sends nothing");
        assert_eq!(state.on("a", 10.0, FieldEvent::Entered(3.5)), Some(3.5));
        state.on("b", 1.0, FieldEvent::Dragged(2.0));
        assert_eq!(state.on("a", 10.0, FieldEvent::DragReleased), None);
        assert_eq!(state.on("b", 1.0, FieldEvent::DragReleased), Some(2.0), "b's drag survived a stray release on a");
    }
}
