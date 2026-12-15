use eframe::egui;
use egui_dock::{DockState, NodeIndex};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WorkspaceKind {
    Home,
    Rig,
    Record,
    Stream,
}

impl WorkspaceKind {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Home => "Home",
            Self::Rig => "Rig",
            Self::Record => "Record",
            Self::Stream => "Stream",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PanelId {
    CameraMic,
    Controls,
    History,
    Project,
    Properties,
    Puppet,
    Scene,
    Timeline,
    Triggers,
}

impl PanelId {
    pub const ALL: [Self; 9] =
        [Self::CameraMic, Self::Controls, Self::History, Self::Project, Self::Properties, Self::Puppet, Self::Scene, Self::Timeline, Self::Triggers];

    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::CameraMic => "Camera & Microphone",
            Self::Controls => "Controls",
            Self::History => "History",
            Self::Project => "Project",
            Self::Properties => "Properties",
            Self::Puppet => "Puppet",
            Self::Scene => "Scene",
            Self::Timeline => "Timeline",
            Self::Triggers => "Triggers",
        }
    }
}

pub struct WorkspaceManager {
    pub active: WorkspaceKind,
    /// Per workspace, the layout its maximized panel replaced.
    maximized: Vec<(WorkspaceKind, DockState<PanelId>)>,
    rig: DockState<PanelId>,
    record: DockState<PanelId>,
    stream: DockState<PanelId>,
    /// Layouts saved into a built-in workspace; reset goes back to these.
    saved: Vec<(WorkspaceKind, DockState<PanelId>)>,
    /// Workspaces saved under a name, for this session (the app has no settings store yet).
    custom: Vec<CustomWorkspace>,
    /// The named workspace in use, if one is.
    active_custom: Option<usize>,
}

/// A layout saved under a name; it opens in the mode of the workspace it was saved from.
pub struct CustomWorkspace {
    pub name: String,
    pub kind: WorkspaceKind,
    layout: DockState<PanelId>,
}

/// A change to the dock asked for from a panel's menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockRequest {
    Close(PanelId),
    /// Move the panel into its own floating window.
    Undock(PanelId),
    /// Close every other panel in this panel's group.
    CloseOthers(PanelId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkspaceError {
    EmptyName,
    NameTaken,
    BuiltIn,
}

impl Default for WorkspaceManager {
    fn default() -> Self {
        Self {
            active: WorkspaceKind::Record,
            maximized: Vec::new(),
            rig: build_rig_layout(),
            record: build_record_layout(),
            stream: build_stream_layout(),
            saved: Vec::new(),
            custom: Vec::new(),
            active_custom: None,
        }
    }
}

impl WorkspaceManager {
    #[must_use]
    pub fn active_dock_mut(&mut self) -> Option<&mut DockState<PanelId>> {
        match self.active {
            WorkspaceKind::Home => None,
            WorkspaceKind::Rig => Some(&mut self.rig),
            WorkspaceKind::Record => Some(&mut self.record),
            WorkspaceKind::Stream => Some(&mut self.stream),
        }
    }

    #[must_use]
    pub fn open_panels(&self) -> Vec<PanelId> {
        let dock = match self.active {
            WorkspaceKind::Home => return Vec::new(),
            WorkspaceKind::Rig => &self.rig,
            WorkspaceKind::Record => &self.record,
            WorkspaceKind::Stream => &self.stream,
        };
        dock.iter_all_tabs().map(|(_, &panel)| panel).collect()
    }

    pub fn toggle_panel(&mut self, panel: PanelId) {
        if self.active == WorkspaceKind::Home {
            self.active = WorkspaceKind::Record;
        }
        if let Some(dock) = self.active_dock_mut() {
            if let Some(location) = dock.find_tab(&panel) {
                dock.remove_tab(location);
            } else {
                dock.push_to_focused_leaf(panel);
            }
        }
    }

    /// Whether the active workspace shows one maximized panel.
    #[must_use]
    pub fn is_maximized(&self) -> bool {
        self.maximized.iter().any(|(kind, _)| *kind == self.active)
    }

    /// Fills the active workspace with `panel`, or, when a panel is already
    /// maximized there, puts back the layout it replaced exactly as it was.
    pub fn toggle_maximize(&mut self, panel: Option<PanelId>) {
        let active = self.active;
        if let Some(index) = self.maximized.iter().position(|(kind, _)| *kind == active) {
            let (_, saved) = self.maximized.swap_remove(index);
            if let Some(dock) = self.active_dock_mut() {
                *dock = saved;
            }
            return;
        }
        let Some(panel) = panel else {
            return;
        };
        if let Some(dock) = self.active_dock_mut() {
            let saved = std::mem::replace(dock, DockState::new(vec![panel]));
            self.maximized.push((active, saved));
        }
    }

    /// Puts the active workspace back to its saved layout, or its default if none was saved.
    pub fn reset_active(&mut self) {
        let active = self.active;
        self.maximized.retain(|(kind, _)| *kind != active);
        let layout = match self.active_custom.and_then(|i| self.custom.get(i)) {
            Some(custom) => Some(custom.layout.clone()),
            None => self.saved.iter().find(|(kind, _)| *kind == active).map(|(_, layout)| layout.clone()).or_else(|| default_layout(active)),
        };
        if let (Some(dock), Some(layout)) = (self.active_dock_mut(), layout) {
            *dock = layout;
        }
    }

    /// Switches to a built-in workspace.
    pub fn switch_to(&mut self, kind: WorkspaceKind) {
        self.active = kind;
        self.active_custom = None;
    }

    /// Saves the current layout into the workspace in use (a named one, or the built-in).
    pub fn save_active(&mut self) {
        let active = self.active;
        let Some(layout) = self.active_dock_mut().map(|dock| dock.clone()) else {
            return;
        };
        match self.active_custom.and_then(|i| self.custom.get_mut(i)) {
            Some(custom) => custom.layout = layout,
            None => {
                self.saved.retain(|(kind, _)| *kind != active);
                self.saved.push((active, layout));
            }
        }
    }

    /// Saves the current layout as a new named workspace and switches to it.
    pub fn save_as_new(&mut self, name: &str) -> Result<(), WorkspaceError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(WorkspaceError::EmptyName);
        }
        let taken = self.custom.iter().any(|c| c.name.eq_ignore_ascii_case(name)) || ALL_KINDS.iter().any(|k| k.label().eq_ignore_ascii_case(name));
        if taken {
            return Err(WorkspaceError::NameTaken);
        }
        let kind = self.active;
        let layout = self.active_dock_mut().map(|dock| dock.clone()).ok_or(WorkspaceError::BuiltIn)?;
        self.custom.push(CustomWorkspace { name: name.to_owned(), kind, layout });
        self.active_custom = Some(self.custom.len() - 1);
        Ok(())
    }

    /// Opens a named workspace: its mode, with a copy of its saved layout.
    pub fn switch_to_custom(&mut self, index: usize) {
        let Some((kind, layout)) = self.custom.get(index).map(|c| (c.kind, c.layout.clone())) else {
            return;
        };
        self.active = kind;
        self.maximized.retain(|(k, _)| *k != kind);
        if let Some(dock) = self.active_dock_mut() {
            *dock = layout;
        }
        self.active_custom = Some(index);
    }

    /// Deletes the named workspace in use; built-in workspaces cannot be deleted.
    pub fn delete_active(&mut self) -> Result<String, WorkspaceError> {
        let index = self.active_custom.ok_or(WorkspaceError::BuiltIn)?;
        self.active_custom = None;
        Ok(self.custom.remove(index).name)
    }

    #[must_use]
    pub fn custom_names(&self) -> Vec<&str> {
        self.custom.iter().map(|c| c.name.as_str()).collect()
    }

    #[must_use]
    pub fn active_custom(&self) -> Option<usize> {
        self.active_custom
    }

    /// Applies a panel-menu request to the active workspace. `window` is where an undocked panel opens.
    pub fn apply(&mut self, request: DockRequest, window: egui::Rect) {
        let Some(dock) = self.active_dock_mut() else {
            return;
        };
        match request {
            DockRequest::Close(panel) => {
                if let Some(location) = dock.find_tab(&panel) {
                    dock.remove_tab(location);
                }
            }
            DockRequest::Undock(panel) => {
                if let Some(location) = dock.find_tab(&panel) {
                    dock.detach_tab(location, window);
                }
            }
            DockRequest::CloseOthers(panel) => {
                let Some((surface, node, _)) = dock.find_tab(&panel) else {
                    return;
                };
                let others: Vec<PanelId> =
                    dock[surface][node].tabs().map(|tabs| tabs.iter().copied().filter(|p| *p != panel).collect()).unwrap_or_default();
                for other in others {
                    if let Some(location) = dock.find_tab(&other) {
                        dock.remove_tab(location);
                    }
                }
            }
        }
    }
}

const ALL_KINDS: [WorkspaceKind; 4] = [WorkspaceKind::Home, WorkspaceKind::Rig, WorkspaceKind::Record, WorkspaceKind::Stream];

fn default_layout(kind: WorkspaceKind) -> Option<DockState<PanelId>> {
    match kind {
        WorkspaceKind::Home => None,
        WorkspaceKind::Rig => Some(build_rig_layout()),
        WorkspaceKind::Record => Some(build_record_layout()),
        WorkspaceKind::Stream => Some(build_stream_layout()),
    }
}

fn build_rig_layout() -> DockState<PanelId> {
    let mut state = DockState::new(vec![PanelId::Puppet]);
    let surface = state.main_surface_mut();
    let [center, left] = surface.split_left(NodeIndex::root(), 0.18, vec![PanelId::Project, PanelId::History]);
    let [_left_top, _left_bottom] = surface.split_below(left, 0.54, vec![PanelId::Triggers, PanelId::Controls]);
    let [_puppet, _right] = surface.split_right(center, 0.78, vec![PanelId::Properties]);
    state
}

fn build_record_layout() -> DockState<PanelId> {
    let mut state = DockState::new(vec![PanelId::Scene]);
    let surface = state.main_surface_mut();
    let [center, left] = surface.split_left(NodeIndex::root(), 0.18, vec![PanelId::Project, PanelId::History]);
    let [_left_top, _left_bottom] = surface.split_below(left, 0.34, vec![PanelId::Controls, PanelId::Triggers]);
    let [main_col, right] = surface.split_right(center, 0.79, vec![PanelId::CameraMic]);
    let [_right_top, _right_bottom] = surface.split_below(right, 0.45, vec![PanelId::Properties]);
    let [_scene, _timeline] = surface.split_below(main_col, 0.68, vec![PanelId::Timeline]);
    state
}

fn build_stream_layout() -> DockState<PanelId> {
    let mut state = DockState::new(vec![PanelId::Scene]);
    let surface = state.main_surface_mut();
    let [center, left] = surface.split_left(NodeIndex::root(), 0.18, vec![PanelId::Project]);
    let [_left_top, _left_bottom] = surface.split_below(left, 0.68, vec![PanelId::Timeline]);
    let [stage_col, _controls] = surface.split_left(center, 0.21, vec![PanelId::Controls]);
    let [_stage, right] = surface.split_right(stage_col, 0.76, vec![PanelId::CameraMic]);
    let [_right_top, _right_bottom] = surface.split_below(right, 0.28, vec![PanelId::Properties]);
    state
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tabs(manager: &WorkspaceManager) -> Vec<(egui_dock::SurfaceIndex, egui_dock::NodeIndex, PanelId)> {
        let mut dock_tabs = Vec::new();
        if let Some(dock) = match manager.active {
            WorkspaceKind::Rig => Some(&manager.rig),
            WorkspaceKind::Record => Some(&manager.record),
            WorkspaceKind::Stream => Some(&manager.stream),
            WorkspaceKind::Home => None,
        } {
            for ((surface, node), tab) in dock.iter_all_tabs() {
                dock_tabs.push((surface, node, *tab));
            }
        }
        dock_tabs
    }

    #[test]
    fn maximizing_shows_one_panel_and_restoring_puts_every_panel_back_where_it_was() {
        let mut manager = WorkspaceManager::default();
        manager.toggle_panel(PanelId::History);
        let before = tabs(&manager);
        manager.toggle_maximize(Some(PanelId::Timeline));
        assert!(manager.is_maximized());
        assert_eq!(manager.open_panels(), vec![PanelId::Timeline]);
        manager.toggle_maximize(Some(PanelId::Scene));
        assert!(!manager.is_maximized());
        assert_eq!(tabs(&manager), before, "same panels in the same nodes");
    }

    #[test]
    fn each_workspace_keeps_its_own_maximized_panel() {
        let mut manager = WorkspaceManager::default();
        let record_before = tabs(&manager);
        manager.toggle_maximize(Some(PanelId::Timeline));
        manager.active = WorkspaceKind::Rig;
        let rig_before = tabs(&manager);
        assert!(!manager.is_maximized(), "the rig workspace is not maximized");
        manager.toggle_maximize(Some(PanelId::Puppet));
        manager.toggle_maximize(None);
        assert_eq!(tabs(&manager), rig_before);
        manager.active = WorkspaceKind::Record;
        assert!(manager.is_maximized(), "record is still maximized");
        manager.toggle_maximize(None);
        assert_eq!(tabs(&manager), record_before);
    }

    #[test]
    fn reset_goes_back_to_the_saved_layout_and_otherwise_to_the_default() {
        let mut manager = WorkspaceManager::default();
        let default = tabs(&manager);
        manager.toggle_panel(PanelId::History);
        let changed = tabs(&manager);
        assert_ne!(changed, default);
        manager.reset_active();
        assert_eq!(tabs(&manager), default, "nothing saved: reset restores the default");
        manager.toggle_panel(PanelId::History);
        manager.save_active();
        manager.toggle_panel(PanelId::Controls);
        manager.reset_active();
        assert_eq!(tabs(&manager), changed, "reset restores what was saved");
    }

    #[test]
    fn a_named_workspace_keeps_its_layout_and_only_named_workspaces_can_be_deleted() {
        let mut manager = WorkspaceManager::default();
        assert_eq!(manager.delete_active(), Err(WorkspaceError::BuiltIn));
        manager.toggle_panel(PanelId::History);
        let mine = tabs(&manager);
        manager.save_as_new("Mine").unwrap();
        assert_eq!(manager.save_as_new(" mine "), Err(WorkspaceError::NameTaken));
        assert_eq!(manager.save_as_new("record"), Err(WorkspaceError::NameTaken), "built-in names are taken");
        assert_eq!(manager.save_as_new("  "), Err(WorkspaceError::EmptyName));

        manager.switch_to(WorkspaceKind::Record);
        manager.reset_active();
        assert_ne!(tabs(&manager), mine);
        manager.switch_to_custom(0);
        assert_eq!(tabs(&manager), mine, "opening the named workspace brings its layout back");
        assert_eq!(manager.delete_active().as_deref(), Ok("Mine"));
        assert!(manager.custom_names().is_empty());
    }

    #[test]
    fn closing_the_other_panels_of_a_group_keeps_that_panel_and_the_other_groups() {
        let mut manager = WorkspaceManager::default();
        let before = manager.open_panels();
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(100.0, 100.0));
        // Project shares its group with History in the record layout.
        manager.apply(DockRequest::CloseOthers(PanelId::Project), window);
        let after = manager.open_panels();
        assert!(after.contains(&PanelId::Project) && !after.contains(&PanelId::History));
        assert_eq!(after.len(), before.len() - 1, "only History closed");
    }
}
