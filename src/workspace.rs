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
}

impl Default for WorkspaceManager {
    fn default() -> Self {
        Self {
            active: WorkspaceKind::Record,
            maximized: Vec::new(),
            rig: build_rig_layout(),
            record: build_record_layout(),
            stream: build_stream_layout(),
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

    pub fn reset_active(&mut self) {
        let active = self.active;
        self.maximized.retain(|(kind, _)| *kind != active);
        match self.active {
            WorkspaceKind::Home => {}
            WorkspaceKind::Rig => self.rig = build_rig_layout(),
            WorkspaceKind::Record => self.record = build_record_layout(),
            WorkspaceKind::Stream => self.stream = build_stream_layout(),
        }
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
}
