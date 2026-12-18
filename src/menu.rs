use eframe::egui;

use crate::shortcuts::{self, Action};
use crate::theme;
use crate::workspace::{PanelId, WorkspaceKind};

#[derive(Debug, Clone)]
pub struct MenuSettings {
    pub snap_to_frames: bool,
    pub snap_to_objects: bool,
    pub link_recording_selection: bool,
    pub scroll_during_playback: bool,
    pub return_to_start_on_stop: bool,
    pub countdown_before_recording: bool,
    pub show_workspaces_bar: bool,
}

impl Default for MenuSettings {
    fn default() -> Self {
        Self {
            snap_to_frames: true,
            snap_to_objects: true,
            link_recording_selection: false,
            scroll_during_playback: true,
            return_to_start_on_stop: false,
            countdown_before_recording: true,
            show_workspaces_bar: true,
        }
    }
}

#[derive(Debug, Clone)]
pub enum MenuAction {
    NewProject,
    OpenProjectDialog,
    SaveProjectDialog,
    ImportPuppetDialog,
    ComputeLipSyncDialog,
    NewScene,
    TakeSnapshotDialog,
    AddMarker { stop: bool },
    WorkArea(&'static str),
    Undo,
    Redo,
    SwitchWorkspace(WorkspaceKind),
    SwitchCustomWorkspace(usize),
    ResetWorkspace,
    SaveWorkspace,
    SaveWorkspaceAsDialog,
    DeleteWorkspace,
    TogglePanel(PanelId),
    ShowShortcuts,
    ShowPreferences,
    ShowAbout,
    Exit,
    Stub(&'static str),
}

/// What the Window > Workspace menu lists besides the built-in workspaces.
pub struct WorkspaceMenu<'a> {
    pub custom: &'a [&'a str],
    pub active_custom: Option<usize>,
}

pub fn draw_menu_bar(
    ui: &mut egui::Ui,
    active_workspace: WorkspaceKind,
    workspaces: &WorkspaceMenu<'_>,
    open_panels: &[PanelId],
    settings: &mut MenuSettings,
    actions: &mut Vec<MenuAction>,
) {
    egui::menu::bar(ui, |ui| {
        ui.spacing_mut().button_padding = egui::vec2(8.0, 3.0);

        ui.menu_button("File", |ui| {
            ui.set_min_width(290.0);
            if shortcut_item(ui, "New Project...", "Ctrl+Alt+N", true) {
                actions.push(MenuAction::NewProject);
                ui.close_menu();
            }
            if shortcut_item(ui, "Open Project...", "Ctrl+O", true) {
                actions.push(MenuAction::OpenProjectDialog);
                ui.close_menu();
            }
            ui.menu_button("Open Recent Project", |ui| {
                stub_item(ui, "Starter Puppet Project", "", true, actions);
            });
            stub_item(ui, "Reveal Project in File Manager", "", true, actions);
            ui.separator();
            stub_item(ui, "New Folder", "", true, actions);
            ui.separator();
            stub_item(ui, "Close", "Ctrl+W", true, actions);
            stub_item(ui, "Save Project (auto-saved)", "", false, actions);
            if shortcut_item(ui, "Save Project Version", "Ctrl+S", true) {
                actions.push(MenuAction::SaveProjectDialog);
                ui.close_menu();
            }
            stub_item(ui, "Save Named Project Version...", "Ctrl+Alt+S", true, actions);
            if shortcut_item(ui, "Save Project As...", "Ctrl+Shift+S", true) {
                actions.push(MenuAction::SaveProjectDialog);
                ui.close_menu();
            }
            ui.separator();
            stub_item(ui, "Open Puppet Builder...", "", true, actions);
            stub_item(ui, "Open Portrait Stylizer...", "", true, actions);
            ui.separator();
            if shortcut_item(ui, "Import...", "Ctrl+I", true) {
                actions.push(MenuAction::ImportPuppetDialog);
                ui.close_menu();
            }
            stub_item(ui, "Import Cycle...", "", true, actions);
            stub_item(ui, "Batch Import Transcripts for Lip Sync", "", false, actions);
            ui.menu_button("Export", |ui| {
                stub_item(ui, "Video (MP4 / WebM)...", "", true, actions);
                stub_item(ui, "PNG Sequence & WAV...", "", true, actions);
                stub_item(ui, "Puppet Package (.puppetcraft)...", "", true, actions);
            });
            ui.separator();
            stub_item(ui, "Clear History...", "", true, actions);
            ui.separator();
            stub_item(ui, "Copy Media Files into Project Folder", "", true, actions);
            ui.separator();
            if shortcut_item(ui, "Exit", "Ctrl+Q", true) {
                actions.push(MenuAction::Exit);
                ui.close_menu();
            }
        });

        ui.menu_button("Edit", |ui| {
            ui.set_min_width(280.0);
            if shortcut_item(ui, "Undo", "Ctrl+Z", true) {
                actions.push(MenuAction::Undo);
                ui.close_menu();
            }
            if shortcut_item(ui, "Redo", "Ctrl+Shift+Z", true) {
                actions.push(MenuAction::Redo);
                ui.close_menu();
            }
            ui.separator();
            stub_item(ui, "Cut", "Ctrl+X", true, actions);
            stub_item(ui, "Copy", "Ctrl+C", true, actions);
            stub_item(ui, "Copy Behaviors", "", false, actions);
            stub_item(ui, "Paste", "Ctrl+V", false, actions);
            stub_item(ui, "Delete", "Delete", false, actions);
            stub_item(ui, "Duplicate", "Ctrl+D", false, actions);
            stub_item(ui, "Split", "Ctrl+Shift+D", false, actions);
            ui.separator();
            stub_item(ui, "Find", "Ctrl+F", false, actions);
            ui.separator();
            stub_item(ui, "Edit Original...", "Ctrl+E", true, actions);
            ui.separator();
            if shortcut_item(ui, "Keyboard Shortcuts...", "Ctrl+Alt+Shift+K", true) {
                actions.push(MenuAction::ShowShortcuts);
                ui.close_menu();
            }
            if shortcut_item(ui, "Preferences...", "Ctrl+K", true) {
                actions.push(MenuAction::ShowPreferences);
                ui.close_menu();
            }
        });

        ui.menu_button("Scene", |ui| {
            ui.set_min_width(280.0);
            if shortcut_item(ui, "New Scene", "Ctrl+N", true) {
                actions.push(MenuAction::NewScene);
                ui.close_menu();
            }
            ui.separator();
            stub_item(ui, "New Scene Camera", "Ctrl+Alt+Shift+C", true, actions);
            ui.separator();
            stub_item(ui, "Add to New Scene", "Ctrl+\\", true, actions);
            ui.separator();
            if shortcut_item(ui, "Take Snapshot", "Shift+F6", true) {
                actions.push(MenuAction::TakeSnapshotDialog);
                ui.close_menu();
            }
            stub_item(ui, "Show Snapshot", "F6", false, actions);
            stub_item(ui, "Increase Snapshot Opacity", "Ctrl+Alt+=", false, actions);
            stub_item(ui, "Decrease Snapshot Opacity", "Ctrl+Alt+-", false, actions);
        });

        ui.menu_button("Puppet", |ui| {
            ui.set_min_width(280.0);
            stub_item(ui, "New Empty Puppet", "", true, actions);
            stub_item(ui, "Group", "Ctrl+G", false, actions);
            stub_item(ui, "Ungroup", "Ctrl+Shift+G", false, actions);
            ui.separator();
            stub_item(ui, "Make Independent", "", false, actions);
            stub_item(ui, "Create Swap Set", "", false, actions);
            stub_item(ui, "Create Trigger", "", false, actions);
            ui.separator();
            stub_item(ui, "Show Mesh", "", true, actions);
            stub_item(ui, "Show Rigging Issues", "", true, actions);
            stub_item(ui, "Reset Puppet Pose", "", true, actions);
        });

        ui.menu_button("Timeline", |ui| {
            ui.set_min_width(320.0);
            ui.menu_button("Arrange", |ui| {
                stub_item(ui, "Bring to Front", "", true, actions);
                stub_item(ui, "Send to Back", "", true, actions);
            });
            ui.menu_button("Blend Take", |ui| {
                stub_item(ui, "Ease In", "", true, actions);
                stub_item(ui, "Ease Out", "", true, actions);
            });
            stub_item(ui, "Merge Takes", "Ctrl+Shift+E", true, actions);
            ui.separator();
            stub_item(ui, "Trim In to Playhead", "Alt+[", true, actions);
            stub_item(ui, "Trim Out to Playhead", "Alt+]", true, actions);
            ui.separator();
            stub_item(ui, "Move Selection In to Playhead", "[", true, actions);
            stub_item(ui, "Move Selection Out to Playhead", "]", true, actions);
            stub_item(ui, "Sequence Takes...", "", true, actions);
            ui.separator();
            if shortcut_item(ui, "Compute Lip Sync Take from Scene Audio", "", true) {
                actions.push(MenuAction::ComputeLipSyncDialog);
                ui.close_menu();
            }
            stub_item(ui, "Compute Lip Sync Take from Audio and Transcript", "", true, actions);
            stub_item(ui, "Compute Head Movement from Speech", "", true, actions);
            ui.separator();
            stub_item(ui, "Record 1-frame Take", "Ctrl+1", true, actions);
            stub_item(ui, "Record 2-frame Take", "Ctrl+2", true, actions);
            stub_item(ui, "Record Take for Work Area", "Ctrl+3", false, actions);
            ui.separator();
            stub_item(ui, "New Hold Take", "Ctrl+Alt+Shift+D", true, actions);
            ui.separator();
            if shortcut_item(ui, "Add Marker", "* (Num)", true) {
                actions.push(MenuAction::AddMarker { stop: false });
                ui.close_menu();
            }
            if shortcut_item(ui, "Add Stop Marker", "Shift+* (Num)", true) {
                actions.push(MenuAction::AddMarker { stop: true });
                ui.close_menu();
            }
            ui.separator();
            if shortcut_item(ui, "Enable Work Area", "", true) {
                actions.push(MenuAction::WorkArea("toggle"));
                ui.close_menu();
            }
            if shortcut_item(ui, "Set Work Area Start to Playhead", "Alt+I", true) {
                actions.push(MenuAction::WorkArea("set_start"));
                ui.close_menu();
            }
            if shortcut_item(ui, "Set Work Area End to Playhead", "Alt+O", true) {
                actions.push(MenuAction::WorkArea("set_end"));
                ui.close_menu();
            }
            stub_item(ui, "Set Work Area to Selection", "Alt+/", true, actions);
            if shortcut_item(ui, "Advance Work Area", "Ctrl+4", true) {
                actions.push(MenuAction::WorkArea("advance"));
                ui.close_menu();
            }
            ui.separator();
            stub_item(ui, "Clear", "", false, actions);
            stub_item(ui, "Ripple Delete", "", false, actions);
            stub_item(ui, "Insert Time", "", false, actions);
            stub_item(ui, "Trim Scene to Work Area", "", false, actions);
            ui.separator();
            stub_item(ui, "Set Scene Duration to Playhead", "", true, actions);
            ui.separator();
            ui.checkbox(&mut settings.snap_to_frames, "Snap to Frames");
            ui.checkbox(&mut settings.snap_to_objects, "Snap to Objects");
            ui.separator();
            ui.checkbox(&mut settings.link_recording_selection, "Link Recording Selection");
            ui.checkbox(&mut settings.scroll_during_playback, "Scroll During Playback");
            ui.checkbox(&mut settings.return_to_start_on_stop, "Return to Start Position on Stop");
            ui.checkbox(&mut settings.countdown_before_recording, "Countdown Before Recording");
            ui.menu_button("Body Tracker Countdown", |ui| {
                stub_item(ui, "3 Seconds", "", true, actions);
                stub_item(ui, "5 Seconds", "", true, actions);
            });
        });

        ui.menu_button("Window", |ui| {
            ui.set_min_width(240.0);
            ui.menu_button("Workspace", |ui| {
                ui.set_min_width(250.0);
                // Keys come from the shortcut table, in the platform's form.
                for kind in [WorkspaceKind::Home, WorkspaceKind::Rig, WorkspaceKind::Record, WorkspaceKind::Stream] {
                    let current = active_workspace == kind && workspaces.active_custom.is_none();
                    let shortcut = shortcuts::binding(Action::Workspace(kind)).map(|b| ui.ctx().format_shortcut(&b.shortcut)).unwrap_or_default();
                    if checked_item(ui, current, kind.label(), &shortcut) {
                        actions.push(MenuAction::SwitchWorkspace(kind));
                        ui.close_menu();
                    }
                }
                for (index, name) in workspaces.custom.iter().enumerate() {
                    if checked_item(ui, workspaces.active_custom == Some(index), name, "") {
                        actions.push(MenuAction::SwitchCustomWorkspace(index));
                        ui.close_menu();
                    }
                }
                ui.separator();
                let has_layout = active_workspace != WorkspaceKind::Home;
                if shortcut_item(ui, "Reset to Saved Layout", "", has_layout) {
                    actions.push(MenuAction::ResetWorkspace);
                    ui.close_menu();
                }
                if shortcut_item(ui, "Save Changes to this Workspace", "", has_layout) {
                    actions.push(MenuAction::SaveWorkspace);
                    ui.close_menu();
                }
                if shortcut_item(ui, "Save as New Workspace...", "", has_layout) {
                    actions.push(MenuAction::SaveWorkspaceAsDialog);
                    ui.close_menu();
                }
                // Built-in workspaces cannot be deleted.
                let delete = ui
                    .add_enabled(workspaces.active_custom.is_some(), egui::Button::new("Delete Workspace"))
                    .on_disabled_hover_text("Built-in workspaces cannot be deleted.");
                if delete.clicked() {
                    actions.push(MenuAction::DeleteWorkspace);
                    ui.close_menu();
                }
            });
            ui.separator();
            for panel in PanelId::ALL {
                let is_open = open_panels.contains(&panel);
                let mut checked = is_open;
                if ui.checkbox(&mut checked, panel.title()).changed() {
                    actions.push(MenuAction::TogglePanel(panel));
                    ui.close_menu();
                }
            }
            ui.separator();
            ui.checkbox(&mut settings.show_workspaces_bar, "Workspaces");
        });

        ui.menu_button("Help", |ui| {
            ui.set_min_width(250.0);
            stub_item(ui, "What's New...", "", true, actions);
            stub_item(ui, "PuppetCraft Help...", "F1", true, actions);
            ui.menu_button("PuppetCraft Tutorials", |ui| {
                stub_item(ui, "Start First Tutorial", "", true, actions);
                stub_item(ui, "Recording Lessons", "", true, actions);
                stub_item(ui, "Online Tutorials", "", true, actions);
            });
            if shortcut_item(ui, "Keyboard Shortcuts...", "F1", true) {
                actions.push(MenuAction::ShowShortcuts);
                ui.close_menu();
            }
            ui.separator();
            stub_item(ui, "PuppetCraft Community...", "", true, actions);
            stub_item(ui, "Provide Feedback...", "", true, actions);
            ui.separator();
            if shortcut_item(ui, "About PuppetCraft...", "", true) {
                actions.push(MenuAction::ShowAbout);
                ui.close_menu();
            }
            ui.separator();
            stub_item(ui, "Updates...", "", true, actions);
        });

        ui.add_space(6.0);
        ui.label(egui::RichText::new(concat!("Version ", env!("CARGO_PKG_VERSION"))).color(theme::TEXT_MUTED).size(12.0));
    });
}

fn stub_item(ui: &mut egui::Ui, label: &'static str, shortcut: &str, enabled: bool, actions: &mut Vec<MenuAction>) {
    if shortcut_item(ui, label, shortcut, enabled) {
        actions.push(MenuAction::Stub(label));
        ui.close_menu();
    }
}

/// A menu item with a check mark when `checked`, reported to assistive technology as checked.
fn checked_item(ui: &mut egui::Ui, checked: bool, label: &str, shortcut: &str) -> bool {
    let mut button = egui::Button::new(format!("{}{label}", if checked { "✓ " } else { "   " }));
    if !shortcut.is_empty() {
        button = button.shortcut_text(shortcut);
    }
    let response = ui.add(button);
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, checked, label));
    response.clicked()
}

fn shortcut_item(ui: &mut egui::Ui, label: &str, shortcut: &str, enabled: bool) -> bool {
    let mut button = egui::Button::new(label);
    if !shortcut.is_empty() {
        button = button.shortcut_text(shortcut);
    }
    ui.add_enabled(enabled, button).clicked()
}
