use std::collections::{BTreeMap, BTreeSet};

use puppetcraft_geom::Vec2;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ControlEvent {
    KeyDown(String),
    KeyUp(String),
    MidiNoteOn { channel: u8, note: u8, velocity: u8 },
    MidiNoteOff { channel: u8, note: u8 },
    MidiCc { channel: u8, controller: u8, value: u8 },
    OscFloat { address: String, value: f32 },
    PointerDrag { position: Vec2, active: bool },
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ControlBinding {
    Key(String),
    MidiNote { channel: u8, note: u8 },
    Osc(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TriggerRoute {
    pub trigger_id: String,
    pub latch: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ControlRouter {
    bindings: BTreeMap<ControlBinding, TriggerRoute>,
    active_triggers: BTreeSet<String>,
}

impl ControlRouter {
    pub fn bind(&mut self, binding: ControlBinding, trigger_id: impl Into<String>, latch: bool) {
        self.bindings.insert(binding, TriggerRoute { trigger_id: trigger_id.into(), latch });
    }

    pub fn dispatch(&mut self, event: &ControlEvent) -> Option<String> {
        match event {
            ControlEvent::KeyDown(k) => self.handle_press(&ControlBinding::Key(k.clone())),
            ControlEvent::KeyUp(k) => self.handle_release(&ControlBinding::Key(k.clone())),
            ControlEvent::MidiNoteOn { channel, note, velocity } => {
                if *velocity == 0 {
                    self.handle_release(&ControlBinding::MidiNote { channel: *channel, note: *note })
                } else {
                    self.handle_press(&ControlBinding::MidiNote { channel: *channel, note: *note })
                }
            }
            ControlEvent::MidiNoteOff { channel, note } => self.handle_release(&ControlBinding::MidiNote { channel: *channel, note: *note }),
            ControlEvent::OscFloat { address, value } => {
                if value.is_finite() && *value >= 0.5 {
                    self.handle_press(&ControlBinding::Osc(address.clone()))
                } else {
                    self.handle_release(&ControlBinding::Osc(address.clone()))
                }
            }
            ControlEvent::MidiCc { .. } | ControlEvent::PointerDrag { .. } => None,
        }
    }

    #[must_use]
    pub fn is_active(&self, trigger_id: &str) -> bool {
        self.active_triggers.contains(trigger_id)
    }

    fn handle_press(&mut self, binding: &ControlBinding) -> Option<String> {
        let route = self.bindings.get(binding)?.clone();
        if route.latch {
            if !self.active_triggers.remove(&route.trigger_id) {
                self.active_triggers.insert(route.trigger_id.clone());
            }
        } else {
            self.active_triggers.insert(route.trigger_id.clone());
        }
        Some(route.trigger_id)
    }

    fn handle_release(&mut self, binding: &ControlBinding) -> Option<String> {
        let route = self.bindings.get(binding)?.clone();
        if !route.latch {
            self.active_triggers.remove(&route.trigger_id);
        }
        Some(route.trigger_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_router_handles_momentary_and_latch_across_key_midi_osc() {
        let mut router = ControlRouter::default();
        router.bind(ControlBinding::Key("A".to_owned()), "wave", false);
        router.bind(ControlBinding::MidiNote { channel: 0, note: 60 }, "hat", true);
        router.bind(ControlBinding::Osc("/puppet/blink".to_owned()), "blink", false);

        router.dispatch(&ControlEvent::KeyDown("A".to_owned()));
        assert!(router.is_active("wave"));
        router.dispatch(&ControlEvent::KeyUp("A".to_owned()));
        assert!(!router.is_active("wave"));

        router.dispatch(&ControlEvent::MidiNoteOn { channel: 0, note: 60, velocity: 100 });
        assert!(router.is_active("hat"));
        router.dispatch(&ControlEvent::MidiNoteOff { channel: 0, note: 60 });
        assert!(router.is_active("hat"));
        router.dispatch(&ControlEvent::MidiNoteOn { channel: 0, note: 60, velocity: 100 });
        assert!(!router.is_active("hat"));

        router.dispatch(&ControlEvent::OscFloat { address: "/puppet/blink".to_owned(), value: 1.0 });
        assert!(router.is_active("blink"));
    }
}
