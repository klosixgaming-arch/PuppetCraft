//! The app's keyboard shortcuts, in one table. The same table routes key
//! presses, fills the Keyboard Shortcuts window, and gives tooltips their
//! "(key)" suffix, so a shortcut is written down once.

use eframe::egui::{self, Key, KeyboardShortcut, Modifiers};

use crate::rig_canvas::RigTool;
use crate::workspace::WorkspaceKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    PlayStop,
    GoToStart,
    PreviousFrame,
    NextFrame,
    Undo,
    Redo,
    OpenProject,
    SaveProject,
    ImportArtwork,
    NewScene,
    TakeSnapshot,
    Preferences,
    KeyboardShortcuts,
    Workspace(WorkspaceKind),
    MaximizePanel,
    TimelineZoomIn,
    TimelineZoomOut,
    TimelineZoomFit,
    RigTool(RigTool),
}

pub struct Binding {
    pub action: Action,
    pub shortcut: KeyboardShortcut,
    /// What the action does, as shown in the shortcuts window and tooltips.
    pub label: &'static str,
}

const fn bind(action: Action, modifiers: Modifiers, key: Key, label: &'static str) -> Binding {
    Binding { action, shortcut: KeyboardShortcut::new(modifiers, key), label }
}

const CTRL_SHIFT: Modifiers = Modifiers { shift: true, ..Modifiers::COMMAND };
const ALT_SHIFT: Modifiers = Modifiers { alt: true, shift: true, ..Modifiers::NONE };

/// Every binding. egui matches extra Shift/Alt loosely (Ctrl+Shift+Z also
/// matches Ctrl+Z), so a binding with more modifiers must come before the
/// same key with fewer; `bindings_with_more_modifiers_come_first` checks it.
/// User-facing text here is English until the app has a translation system.
pub const BINDINGS: &[Binding] = &[
    bind(Action::Redo, CTRL_SHIFT, Key::Z, "Redo"),
    bind(Action::Undo, Modifiers::COMMAND, Key::Z, "Undo"),
    bind(Action::OpenProject, Modifiers::COMMAND, Key::O, "Open Project"),
    bind(Action::SaveProject, Modifiers::COMMAND, Key::S, "Save Project"),
    bind(Action::ImportArtwork, Modifiers::COMMAND, Key::I, "Import Puppet / Artwork (PSD / SVG)"),
    bind(Action::NewScene, Modifiers::COMMAND, Key::N, "New Scene"),
    bind(Action::Preferences, Modifiers::COMMAND, Key::K, "Preferences"),
    bind(Action::KeyboardShortcuts, Modifiers::NONE, Key::F1, "Keyboard Shortcuts"),
    bind(Action::TakeSnapshot, Modifiers::SHIFT, Key::F6, "Take Snapshot (PNG)"),
    bind(Action::Workspace(WorkspaceKind::Home), ALT_SHIFT, Key::Num1, "Workspace: Home"),
    bind(Action::Workspace(WorkspaceKind::Rig), ALT_SHIFT, Key::Num2, "Workspace: Rig"),
    bind(Action::Workspace(WorkspaceKind::Record), ALT_SHIFT, Key::Num3, "Workspace: Record"),
    bind(Action::Workspace(WorkspaceKind::Stream), ALT_SHIFT, Key::Num4, "Workspace: Stream"),
    bind(Action::PreviousFrame, Modifiers::COMMAND, Key::ArrowLeft, "Previous Frame"),
    bind(Action::NextFrame, Modifiers::COMMAND, Key::ArrowRight, "Next Frame"),
    bind(Action::MaximizePanel, Modifiers::NONE, Key::Backtick, "Maximize / Restore Panel Under Pointer"),
    bind(Action::TimelineZoomIn, Modifiers::NONE, Key::Equals, "Timeline: Zoom In"),
    bind(Action::TimelineZoomOut, Modifiers::NONE, Key::Minus, "Timeline: Zoom Out"),
    bind(Action::TimelineZoomFit, Modifiers::NONE, Key::Backslash, "Timeline: Fit Scene"),
    bind(Action::RigTool(RigTool::Select), Modifiers::NONE, Key::V, "Rig: Select Tool"),
    bind(Action::RigTool(RigTool::Pan), Modifiers::NONE, Key::H, "Rig: Pan Tool"),
    bind(Action::RigTool(RigTool::Zoom), Modifiers::NONE, Key::Z, "Rig: Zoom Tool"),
    bind(Action::RigTool(RigTool::AddHandle), Modifiers::NONE, Key::L, "Rig: Handle Tool"),
    bind(Action::RigTool(RigTool::AddStick), Modifiers::NONE, Key::S, "Rig: Stick Tool"),
    bind(Action::RigTool(RigTool::AddPin), Modifiers::NONE, Key::P, "Rig: Pin Tool"),
    bind(Action::RigTool(RigTool::AddDragHandle), Modifiers::NONE, Key::M, "Rig: Drag Handle Tool"),
    bind(Action::RigTool(RigTool::AddDangle), Modifiers::NONE, Key::D, "Rig: Dangle Tool"),
    bind(Action::PlayStop, Modifiers::NONE, Key::Space, "Play / Stop"),
    bind(Action::GoToStart, Modifiers::NONE, Key::Home, "Go to Start"),
];

/// Whether a shortcut should act, or the key belongs to what has focus.
/// A text field keeps every key; a focused control keeps a bare Space, which activates it.
fn applies(shortcut: &KeyboardShortcut, text_field_focused: bool, control_focused: bool) -> bool {
    if text_field_focused {
        return false;
    }
    !(control_focused && shortcut.logical_key == Key::Space && shortcut.modifiers.is_none())
}

/// The actions whose shortcuts were pressed this frame; their key presses are consumed.
pub fn pressed(ctx: &egui::Context) -> Vec<Action> {
    let text_field_focused = ctx.wants_keyboard_input();
    let control_focused = ctx.memory(|memory| memory.focused().is_some());
    BINDINGS
        .iter()
        .filter(|binding| applies(&binding.shortcut, text_field_focused, control_focused))
        .filter(|binding| ctx.input_mut(|input| input.consume_shortcut(&binding.shortcut)))
        .map(|binding| binding.action)
        .collect()
}

#[must_use]
pub fn binding(action: Action) -> Option<&'static Binding> {
    BINDINGS.iter().find(|binding| binding.action == action)
}

/// `label (key)` in the platform's form when `action` has a shortcut, else `label`.
#[must_use]
pub fn with_shortcut(ctx: &egui::Context, label: &str, action: Action) -> String {
    match binding(action) {
        Some(binding) => format!("{label} ({})", ctx.format_shortcut(&binding.shortcut)),
        None => label.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_leave_keys_to_text_fields_and_space_to_focused_controls() {
        for binding in BINDINGS {
            assert!(applies(&binding.shortcut, false, false), "{} acts when nothing has focus", binding.label);
            assert!(!applies(&binding.shortcut, true, true), "{} belongs to a focused text field", binding.label);
        }
        let space = binding(Action::PlayStop).map(|b| b.shortcut).expect("play/stop is bound");
        let next = binding(Action::NextFrame).map(|b| b.shortcut).expect("next frame is bound");
        assert!(!applies(&space, false, true), "Space activates the focused control");
        assert!(applies(&next, false, true), "frame stepping still works with a control focused");
    }

    #[test]
    fn bindings_with_more_modifiers_come_first() {
        let count = |m: Modifiers| [m.alt, m.shift, m.command || m.ctrl || m.mac_cmd].iter().filter(|&&on| on).count();
        for (i, earlier) in BINDINGS.iter().enumerate() {
            for later in &BINDINGS[i + 1..] {
                if earlier.shortcut.logical_key == later.shortcut.logical_key {
                    assert!(count(earlier.shortcut.modifiers) > count(later.shortcut.modifiers), "{} must come after {}", earlier.label, later.label);
                }
            }
        }
    }

    #[test]
    fn every_action_has_at_most_one_binding() {
        for (i, a) in BINDINGS.iter().enumerate() {
            assert!(BINDINGS[i + 1..].iter().all(|b| b.action != a.action), "{} bound twice", a.label);
        }
    }
}
