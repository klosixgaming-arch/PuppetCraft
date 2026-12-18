use std::collections::{BTreeSet, HashMap};

use eframe::egui::{self, Color32, ColorImage, CornerRadius, Margin, Pos2, Rect, Stroke, TextureHandle, TextureOptions, Vec2, WidgetText};
use egui_dock::TabViewer;
use puppetcraft_capture::{FacePose, PoseSmoother};
use puppetcraft_doc::{MarkerKind, Take, TakePayload, TrackKind};
use puppetcraft_engine::Session;
use puppetcraft_engine::selection::Selection;
use puppetcraft_geom::Vec2 as GeomVec2;
use puppetcraft_lipsync::{
    Viseme,
    live::{LiveMicSource, VisemeHold},
};
use puppetcraft_rig::behavior::{self, BehaviorKind};
use puppetcraft_rig::issues as rig_issues;
use puppetcraft_rig::pick;
use puppetcraft_rig::tree as rig_tree;
use puppetcraft_rig::{
    BreathingParams, PartTag, Puppet, PuppetLayer, RigPin, TriggerDef, TriggerRuntime, WalkParams, blink_coverage, ease_progress, sample_walk_cycle,
    solve_two_bone_ik,
};

use crate::behavior_list::{self, BehaviorListState};
use crate::project_list::{self, Sort, SortColumn};
use crate::rig_canvas::{self, CanvasView, RigTool};
use crate::selection_properties;
use crate::shortcuts::{self, Action};
use crate::theme;
use crate::timeline_view::{self, TimeAxis, ZoomRequest, text as timeline_text, visible_frames};
use crate::transport_bar;
use crate::workspace::{DockRequest, PanelId, WorkspaceKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlsSubTab {
    Perform,
    Layout,
}

pub struct PanelState {
    pub project_search: String,
    pub rig_search: String,
    pub triggers_search: String,
    pub properties_search: String,
    pub timeline_search: String,
    /// Timeline zoom and scroll as (pixels per frame, first visible frame); `None` until zoomed or scrolled.
    pub timeline_view: Option<(f32, f64)>,
    /// A zoom asked for by a shortcut, applied when the timeline next draws.
    pub timeline_zoom_request: Option<ZoomRequest>,
    pub project_sort: Sort,
    /// Puppets folded to their presence row in the timeline.
    pub timeline_collapsed: BTreeSet<String>,
    /// Scene panel zoom; `None` fits the scene to the panel.
    pub scene_zoom: Option<f32>,
    /// The scale "fit" used last frame, shown as "(NN%)".
    pub scene_fit_scale: f32,
    /// Nothing was picked in the project list: Properties stays empty (no scene fallback).
    pub properties_blank: bool,
    pub controls_sub_tab: ControlsSubTab,
    pub active_rig_tool: RigTool,
    pub recording: bool,
    pub record_start_frame: u64,
    pub recorded_face_keys: Vec<(u64, FacePose)>,
    pub auto_sync_artwork: bool,
    pub camera_enabled: bool,
    pub mic_enabled: bool,
    /// Smooths the live face pose fed to stage evaluation, from Head Follow's Smoothing parameter.
    pub pose_smoother: PoseSmoother,
    /// Wall-clock time (egui input clock) of the previous smoothed-pose step, for its delta.
    pub last_pose_tick: Option<f64>,
    /// The opened microphone feeding live visemes while `mic_enabled`; dropping it releases the device.
    pub mic_source: Option<LiveMicSource>,
    /// Holds voiced mouth shapes through short pauses while the microphone is live.
    pub viseme_hold: VisemeHold,
    pub controls_generated: bool,
    pub trigger_runtime: TriggerRuntime,
    pub dragger_target: Option<GeomVec2>,
    /// While a released drag eases back: where it was let go and when (egui clock seconds).
    pub drag_release: Option<(GeomVec2, f64)>,
    /// Whether the stage drag was held on the previous frame, to spot the release moment.
    pub drag_was_held: bool,
    pub walk_x: f32,
    pub walk_dir: f32,
    pub walk_time: f32,
    /// Rig canvas zoom and pan; `None` fits the artwork to the panel.
    pub rig_view: Option<CanvasView>,
    /// Groups collapsed in the rig layer tree.
    pub rig_collapsed: BTreeSet<String>,
    /// Scroll the layer tree to the selected row on the next draw (set by a canvas pick).
    pub rig_reveal_selection: bool,
    /// Layer row to give keyboard focus on the next draw.
    pub rig_focus_layer: Option<String>,
    /// The rigging-issues drawer under the rig canvas is open.
    pub rig_issues_open: bool,
    /// Issues dismissed this session, by their text.
    pub rig_dismissed_issues: BTreeSet<String>,
    /// Size of the rig canvas panel last frame, so the zoom menu can keep the view centre.
    pub rig_canvas_size: GeomVec2,
    pub layer_textures: HashMap<String, TextureHandle>,
    pub behavior_list: BehaviorListState,
    pub status_message: Option<String>,
    /// The dock panel under the pointer, for the maximize shortcut and the hover outline.
    pub hovered_panel: Option<PanelId>,
    /// Requests from panel menus, applied to the dock after it draws.
    pub dock_requests: Vec<DockRequest>,
}

impl Default for PanelState {
    fn default() -> Self {
        Self {
            project_search: String::new(),
            rig_search: String::new(),
            triggers_search: String::new(),
            properties_search: String::new(),
            timeline_search: String::new(),
            timeline_view: None,
            timeline_zoom_request: None,
            project_sort: Sort::default(),
            timeline_collapsed: BTreeSet::new(),
            scene_zoom: None,
            scene_fit_scale: 1.0,
            properties_blank: false,
            controls_sub_tab: ControlsSubTab::Perform,
            active_rig_tool: RigTool::Select,
            recording: false,
            record_start_frame: 0,
            recorded_face_keys: Vec::new(),
            auto_sync_artwork: true,
            camera_enabled: true,
            mic_enabled: false,
            pose_smoother: PoseSmoother::default(),
            last_pose_tick: None,
            mic_source: None,
            viseme_hold: VisemeHold::default(),
            controls_generated: false,
            trigger_runtime: TriggerRuntime::new(),
            dragger_target: None,
            drag_release: None,
            drag_was_held: false,
            walk_x: 0.0,
            walk_dir: 0.0,
            walk_time: 0.0,
            rig_view: None,
            rig_collapsed: BTreeSet::new(),
            rig_reveal_selection: false,
            rig_focus_layer: None,
            rig_issues_open: false,
            rig_dismissed_issues: BTreeSet::new(),
            rig_canvas_size: GeomVec2::new(1.0, 1.0),
            layer_textures: HashMap::new(),
            behavior_list: BehaviorListState::default(),
            status_message: None,
            hovered_panel: None,
            dock_requests: Vec::new(),
        }
    }
}

pub struct StudioTabViewer<'a> {
    pub workspace: WorkspaceKind,
    pub session: &'a mut Session,
    pub pose: &'a mut FacePose,
    pub viseme: &'a mut Viseme,
    pub state: &'a mut PanelState,
}

impl TabViewer for StudioTabViewer<'_> {
    type Tab = PanelId;

    /// The panel menu, opened by right-clicking a panel's tab.
    fn context_menu(&mut self, ui: &mut egui::Ui, tab: &mut Self::Tab, _surface: egui_dock::SurfaceIndex, _node: egui_dock::NodeIndex) {
        for (label, request) in [
            ("Close Panel", DockRequest::Close(*tab)),
            ("Undock Panel", DockRequest::Undock(*tab)),
            ("Close Other Panels in This Group", DockRequest::CloseOthers(*tab)),
        ] {
            if ui.button(label).clicked() {
                self.state.dock_requests.push(request);
                ui.close_menu();
            }
        }
    }

    fn on_tab_button(&mut self, tab: &mut Self::Tab, response: &egui::Response) {
        if response.hovered() {
            self.state.hovered_panel = Some(*tab);
        }
        let _ = response.clone().on_hover_text(format!("{} (right-click for the panel menu)", tab.title()));
    }

    fn title(&mut self, tab: &mut Self::Tab) -> WidgetText {
        let puppet_name = self.active_puppet_name();
        let scene_name = self.active_scene_name();
        match tab {
            PanelId::Puppet => format!("Puppet: {puppet_name}").into(),
            PanelId::Scene => format!("Scene: {scene_name}").into(),
            PanelId::Timeline => format!("Timeline: {scene_name}").into(),
            other => other.title().into(),
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, tab: &mut Self::Tab) {
        let panel_rect = ui.max_rect();
        let hovered = ui.rect_contains_pointer(panel_rect);
        if hovered {
            self.state.hovered_panel = Some(*tab);
        }
        match tab {
            PanelId::Project => self.draw_project_panel(ui),
            PanelId::History => self.draw_history_panel(ui),
            PanelId::Triggers => self.draw_triggers_panel(ui),
            PanelId::Controls => self.draw_controls_panel(ui),
            PanelId::Puppet => self.draw_puppet_panel(ui),
            PanelId::Scene => self.draw_scene_panel(ui),
            PanelId::Timeline => self.draw_timeline_panel(ui),
            PanelId::CameraMic => self.draw_camera_mic_panel(ui),
            PanelId::Properties => self.draw_properties_panel(ui),
        }
        // A thin outline marks the panel under the pointer, the one ` maximizes.
        if hovered {
            ui.painter().rect_stroke(
                panel_rect,
                0.0,
                egui::Stroke::new(theme::PANEL_HOVER_OUTLINE_WIDTH, theme::PANEL_HOVER_OUTLINE),
                egui::StrokeKind::Inside,
            );
        }
    }
}

impl StudioTabViewer<'_> {
    /// Runs an engine command; a failure goes to the status bar.
    fn run_command(&mut self, command: &str, args: &serde_json::Value) {
        if let Err(err) = self.session.execute(command, args) {
            self.state.status_message = Some(err.to_string());
        }
    }

    fn active_scene_name(&self) -> String {
        self.session.document.scenes.get(self.session.document.active_scene).map_or_else(|| "Stage 1".to_owned(), |s| s.name.clone())
    }

    fn active_puppet_name(&self) -> String {
        self.session
            .document
            .scenes
            .get(self.session.document.active_scene)
            .and_then(|s| s.puppets.first())
            .map_or_else(|| "Starter Puppet".to_owned(), |p| p.name.clone())
    }

    fn draw_project_panel(&mut self, ui: &mut egui::Ui) {
        let all = project_list::items(&self.session.document);
        let selection = self.session.selection().clone();
        let mut pick: Option<Selection> = None;

        egui::Frame::NONE.inner_margin(Margin::same(6)).show(ui, |ui| {
            search_box(ui, &mut self.state.project_search, "Search project...");
            ui.add_space(6.0);

            // Column headers sort; the arrow marks the active column and its direction.
            let sort = self.state.project_sort;
            let header = |ui: &mut egui::Ui, column: SortColumn, label: &str| {
                let arrow = if sort.column == column { if sort.ascending { " ↑" } else { " ↓" } } else { "" };
                let color = if sort.column == column { theme::TEXT_PRIMARY } else { theme::TEXT_MUTED };
                let response = ui.add(egui::Button::new(egui::RichText::new(format!("{label}{arrow}")).color(color).size(11.0)).frame(false));
                response.on_hover_text(format!("Sort by {label}")).clicked()
            };
            ui.horizontal(|ui| {
                if header(ui, SortColumn::Name, project_list::text::NAME) {
                    self.state.project_sort = sort.clicked(SortColumn::Name);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if header(ui, SortColumn::Type, project_list::text::TYPE) {
                        self.state.project_sort = sort.clicked(SortColumn::Type);
                    }
                });
            });
            ui.separator();

            let rows = project_list::shown(&all, &self.state.project_search, self.state.project_sort);
            if rows.is_empty() {
                ui.label(egui::RichText::new(project_list::text::NO_MATCHES).color(theme::TEXT_MUTED).size(11.0));
            }
            for item in &rows {
                let selected = item.selects != Selection::None && item.selects == selection;
                let bg = if selected { theme::BG_ROW_SELECTED } else { Color32::TRANSPARENT };
                let resp = egui::Frame::NONE
                    .fill(bg)
                    .inner_margin(Margin::symmetric(4, 3))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(egui::RichText::new(item.kind.label()).color(theme::TEXT_MUTED).size(11.0));
                                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                    // Long names are cut to the column; the full name shows on hover.
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(format!("{}  {}", item.kind.glyph(), item.name))
                                                .color(theme::TEXT_PRIMARY)
                                                .size(11.5),
                                        )
                                        .truncate(),
                                    )
                                    .on_hover_text(&item.name);
                                });
                            });
                        });
                    })
                    .response
                    .interact(egui::Sense::click());
                resp.widget_info(|| {
                    egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, format!("{}: {}", item.kind.label(), item.name))
                });
                if resp.clicked() {
                    pick = Some(item.selects.clone());
                }
            }

            // Clicking empty space under the rows selects nothing and leaves Properties blank.
            let empty = ui.allocate_response(
                egui::vec2(ui.available_width(), (ui.available_height() - theme::PROJECT_STRIP_HEIGHT).max(0.0)),
                egui::Sense::click(),
            );
            if empty.clicked() {
                pick = Some(Selection::None);
                self.state.properties_blank = true;
            }

            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                ui.horizontal(|ui| {
                    // Bare icon buttons; each says what it does, and those not built yet say so.
                    for (glyph, tip, message) in [
                        ("🎬", "New Scene from Selection (not implemented yet)", "Making a scene from the selection is not implemented yet."),
                        ("📁", "New Folder (not implemented yet)", "Project folders are not implemented yet."),
                        (
                            "✎",
                            "Edit Original Artwork (Ctrl+E) (not implemented yet)",
                            "Opening the original artwork in its editor is not implemented yet.",
                        ),
                    ] {
                        if ui.add(egui::Button::new(glyph).frame(false)).on_hover_text(tip).clicked() {
                            self.state.status_message = Some(message.to_owned());
                        }
                    }
                });
                ui.separator();
            });
        });

        // Selecting retargets the other panels: a puppet shows its source properties and its triggers.
        match pick {
            Some(Selection::Puppet(id)) => self.run_command("selection.select_puppet", &serde_json::json!({ "puppet": id })),
            Some(Selection::Take(id)) => self.run_command("selection.select_take", &serde_json::json!({ "take": id })),
            Some(_) => self.run_command("selection.clear", &serde_json::json!({})),
            None => {}
        }
    }

    /// Index of the puppet the other panels follow: the selected one, or the
    /// owner of a selected take (the scene's first puppet), else the first.
    fn selected_puppet_index(&self) -> usize {
        let scene = self.session.document.scenes.get(self.session.document.active_scene);
        match (self.session.selection(), scene) {
            (Selection::Puppet(id), Some(scene)) => scene.puppets.iter().position(|p| p.id == *id).unwrap_or(0),
            _ => 0,
        }
    }

    /// Whether a puppet (or one of its takes) is selected, so puppet panels have something to show.
    fn puppet_selected(&self) -> bool {
        matches!(self.session.selection(), Selection::Puppet(_) | Selection::Take(_))
    }

    fn draw_history_panel(&mut self, ui: &mut egui::Ui) {
        egui::Frame::NONE.inner_margin(Margin::same(8)).show(ui, |ui| {
            ui.label(egui::RichText::new("Session History").color(theme::TEXT_MUTED).size(11.0));
            ui.separator();
            ui.label(egui::RichText::new("• Project opened").color(theme::TEXT_PRIMARY).size(12.0));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Undo").on_hover_text(shortcuts::with_shortcut(ui.ctx(), "Undo", Action::Undo)).clicked() {
                    let _ = self.session.execute("edit.undo", &serde_json::json!({}));
                }
                if ui.button("Redo").on_hover_text(shortcuts::with_shortcut(ui.ctx(), "Redo", Action::Redo)).clicked() {
                    let _ = self.session.execute("edit.redo", &serde_json::json!({}));
                }
            });
        });
    }

    fn draw_triggers_panel(&mut self, ui: &mut egui::Ui) {
        // The triggers of the selected puppet.
        let puppet_index = self.selected_puppet_index();
        let puppet_name = self
            .session
            .document
            .scenes
            .get(self.session.document.active_scene)
            .and_then(|s| s.puppets.get(puppet_index))
            .map_or_else(|| self.active_puppet_name(), |p| p.name.clone());
        egui::Frame::NONE.inner_margin(Margin::same(6)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(format!("🎹  {puppet_name}")).color(theme::TEXT_PRIMARY).size(12.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("+").on_hover_text("Add Trigger to Active Swap Set").clicked() {
                        if let Some(scene) = self.session.document.scenes.get_mut(self.session.document.active_scene) {
                            if let Some(puppet) = scene.puppets.get_mut(puppet_index) {
                                if let Some(set) = puppet.swap_sets.first_mut() {
                                    let idx = set.triggers.len() + 1;
                                    set.triggers.push(TriggerDef {
                                        id: format!("trig-custom-{idx}"),
                                        name: format!("Trigger {idx}"),
                                        key: Some(idx.to_string()),
                                        latch: true,
                                        target_layer_ids: Vec::new(),
                                    });
                                }
                            }
                        }
                    }
                });
            });
            ui.add_space(4.0);
            search_box(ui, &mut self.state.triggers_search, "Search triggers...");
            ui.add_space(6.0);

            let filter = self.state.triggers_search.to_ascii_lowercase();
            let swap_sets_snapshot = self
                .session
                .document
                .scenes
                .get(self.session.document.active_scene)
                .and_then(|s| s.puppets.get(puppet_index))
                .map(|p| p.swap_sets.clone())
                .unwrap_or_default();

            if swap_sets_snapshot.is_empty() {
                ui.centered_and_justified(|ui| {
                    ui.label(egui::RichText::new("Drop layers, replays, or audio here to create triggers.").color(theme::TEXT_MUTED).size(11.5));
                });
                return;
            }

            let mut latch_toggle: Option<(usize, usize)> = None;
            let mut fire_id: Option<String> = None;

            egui::ScrollArea::vertical().show(ui, |ui| {
                for (set_idx, set) in swap_sets_snapshot.iter().enumerate() {
                    egui::CollapsingHeader::new(format!("⇄  {}", set.name)).default_open(true).show(ui, |ui| {
                        for (trig_idx, trig) in set.triggers.iter().enumerate() {
                            if !filter.is_empty() && !trig.name.to_ascii_lowercase().contains(&filter) {
                                continue;
                            }
                            let active = self.state.trigger_runtime.is_trigger_active(&swap_sets_snapshot, &trig.id);
                            ui.horizontal(|ui| {
                                let dot = if active { theme::ACCENT_BLUE_TEXT } else { theme::TEXT_DISABLED };
                                let fire_tip = trig.key.as_deref().map_or_else(|| "Fire Trigger".to_owned(), |key| format!("Fire Trigger ({key})"));
                                if ui.small_button(egui::RichText::new("●").color(dot)).on_hover_text(fire_tip).clicked() {
                                    fire_id = Some(trig.id.clone());
                                }
                                let key_text = trig.key.as_deref().unwrap_or("—");
                                ui.label(egui::RichText::new(format!("[{key_text}]")).color(theme::READ_ONLY_VALUE).monospace().size(11.0));
                                theme::truncated_label(ui, egui::RichText::new(&trig.name).color(theme::TEXT_PRIMARY).size(11.5), &trig.name);
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    let mut latch = trig.latch;
                                    if ui.checkbox(&mut latch, "Latch").changed() {
                                        latch_toggle = Some((set_idx, trig_idx));
                                    }
                                });
                            });
                        }
                    });
                }
            });

            if let Some(id) = fire_id {
                self.state.trigger_runtime.press(&swap_sets_snapshot, &id);
            }
            if let Some((si, ti)) = latch_toggle {
                if let Some(scene) = self.session.document.scenes.get_mut(self.session.document.active_scene) {
                    if let Some(puppet) = scene.puppets.get_mut(puppet_index) {
                        if let Some(trig) = puppet.swap_sets.get_mut(si).and_then(|s| s.triggers.get_mut(ti)) {
                            trig.latch = !trig.latch;
                        }
                    }
                }
            }
        });
    }

    fn draw_controls_panel(&mut self, ui: &mut egui::Ui) {
        let puppet_index = self.selected_puppet_index();
        let puppet_name = self
            .session
            .document
            .scenes
            .get(self.session.document.active_scene)
            .and_then(|s| s.puppets.get(puppet_index))
            .map_or_else(|| self.active_puppet_name(), |p| p.name.clone());
        let swap_sets = self
            .session
            .document
            .scenes
            .get(self.session.document.active_scene)
            .and_then(|s| s.puppets.get(puppet_index))
            .map(|p| p.swap_sets.clone())
            .unwrap_or_default();

        egui::Frame::NONE.inner_margin(Margin::same(8)).show(ui, |ui| {
            ui.horizontal(|ui| {
                for (tab, label) in [(ControlsSubTab::Perform, "Perform"), (ControlsSubTab::Layout, "Layout")] {
                    let active = self.state.controls_sub_tab == tab;
                    let color = if active { Color32::WHITE } else { theme::TEXT_MUTED };
                    let resp = ui.add(egui::Label::new(egui::RichText::new(label).color(color).size(12.0)).sense(egui::Sense::click()));
                    if active {
                        let y = resp.rect.max.y + 2.0;
                        ui.painter()
                            .line_segment([Pos2::new(resp.rect.min.x, y), Pos2::new(resp.rect.max.x, y)], Stroke::new(2.0_f32, Color32::WHITE));
                    }
                    if resp.clicked() {
                        self.state.controls_sub_tab = tab;
                    }
                    ui.add_space(10.0);
                }
            });
            ui.separator();

            if !self.puppet_selected() {
                ui.centered_and_justified(|ui| {
                    ui.label(egui::RichText::new("Select a puppet to build its controls.").color(theme::TEXT_MUTED).size(11.5));
                });
                return;
            }
            if !self.state.controls_generated {
                ui.centered_and_justified(|ui| {
                    if theme::pill_button(ui, &format!("Generate Controls for \"{puppet_name}\"")).clicked() {
                        self.state.controls_generated = true;
                        self.state.status_message = Some(format!("Generated live controls for \"{puppet_name}\"."));
                    }
                });
                return;
            }

            egui::ScrollArea::vertical().show(ui, |ui| {
                for set in &swap_sets {
                    ui.label(egui::RichText::new(&set.name).color(theme::TEXT_MUTED).size(11.0).strong());
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        for trig in &set.triggers {
                            let active = self.state.trigger_runtime.is_trigger_active(&swap_sets, &trig.id);
                            let fill = if active { theme::ACCENT_BLUE } else { theme::BG_SUBHEADER };
                            let stroke =
                                if active { Stroke::new(1.5_f32, theme::ACCENT_BLUE_TEXT) } else { Stroke::new(1.0_f32, theme::BORDER_SUBTLE) };
                            let label = match &trig.key {
                                Some(k) => format!("[{k}] {}", trig.name),
                                None => trig.name.clone(),
                            };
                            let resp = ui.add(
                                egui::Button::new(egui::RichText::new(label).color(Color32::WHITE).size(11.5))
                                    .fill(fill)
                                    .stroke(stroke)
                                    .min_size(Vec2::new(88.0, 34.0)),
                            );
                            if resp.clicked() {
                                self.state.trigger_runtime.press(&swap_sets, &trig.id);
                            } else if !trig.latch && resp.drag_stopped() {
                                self.state.trigger_runtime.release(&swap_sets, &trig.id);
                            }
                        }
                    });
                    ui.add_space(8.0);
                }
            });
        });
    }

    fn draw_puppet_panel(&mut self, ui: &mut egui::Ui) {
        let puppet = self.session.document.scenes.get(self.session.document.active_scene).and_then(|s| s.puppets.first()).cloned();
        let selected_layer = match self.session.selection() {
            Selection::Layer(id) => Some(id.clone()),
            _ => None,
        };
        let mut commands: Vec<(&'static str, serde_json::Value)> = Vec::new();

        egui::SidePanel::left("puppet_layer_tree").resizable(true).default_width(230.0).show_inside(ui, |ui| {
            egui::Frame::NONE.fill(theme::BG_PANEL).inner_margin(Margin::same(6)).show(ui, |ui| {
                search_box(ui, &mut self.state.rig_search, "Search layers...");
                ui.add_space(6.0);
                if let Some(scene) = self.session.document.scenes.get_mut(self.session.document.active_scene) {
                    if let Some(p) = scene.puppets.first_mut() {
                        ui.label(egui::RichText::new(format!("♟  {}", p.name)).color(theme::TEXT_PRIMARY).size(12.0).strong());
                        ui.separator();
                        let ancestors = selected_layer.as_deref().and_then(|id| pick::ancestors(&p.root, id)).unwrap_or_default();
                        if self.state.rig_reveal_selection {
                            // A canvas pick opens every group on the way to the selection.
                            for id in &ancestors {
                                self.state.rig_collapsed.remove(id);
                            }
                        }
                        let keep = rig_tree::search_keep(&p.root, &self.state.rig_search);
                        let swap_members = rig_tree::swap_set_members(&p.swap_sets);
                        let mut tree = LayerTree {
                            selected: selected_layer.as_deref(),
                            ancestors: &ancestors,
                            collapsed: &mut self.state.rig_collapsed,
                            keep: keep.as_ref(),
                            swap_members: &swap_members,
                            reveal: std::mem::take(&mut self.state.rig_reveal_selection),
                            focus: self.state.rig_focus_layer.take(),
                            clicked: None,
                            moved: None,
                        };
                        egui::ScrollArea::vertical().max_height(ui.available_height() - 88.0).show(ui, |ui| {
                            tree.draw(ui, &mut p.root, 0);
                        });
                        if let Some(id) = tree.clicked {
                            commands.push(("selection.select_layer", serde_json::json!({ "layer": id })));
                        }
                        // Up/Down from a focused row: select the previous/next visible row and move focus with it.
                        if let Some(delta) = tree.moved {
                            let rows = rig_tree::visible_rows(&p.root, &self.state.rig_collapsed, keep.as_ref());
                            if let Some(id) = rig_tree::step(&rows, selected_layer.as_deref(), delta) {
                                commands.push(("selection.select_layer", serde_json::json!({ "layer": id })));
                                self.state.rig_focus_layer = Some(id);
                                self.state.rig_reveal_selection = true;
                            }
                        }
                        if let Some(sel_id) = selected_layer.clone() {
                            if let Some(layer) = find_layer_mut(&mut p.root, &sel_id) {
                                ui.separator();
                                ui.label(egui::RichText::new(format!("Tags: {}", layer.name)).color(theme::TEXT_MUTED).size(10.5));
                                ui.horizontal_wrapped(|ui| {
                                    for (tag, label) in [
                                        (PartTag::Head, "Head"),
                                        (PartTag::Mouth, "Mouth"),
                                        (PartTag::LeftEye, "L Eye"),
                                        (PartTag::RightEye, "R Eye"),
                                        (PartTag::Torso, "Torso"),
                                        (PartTag::LeftArm, "L Arm"),
                                        (PartTag::RightArm, "R Arm"),
                                    ] {
                                        let has = layer.tags.contains(&tag);
                                        if ui.selectable_label(has, egui::RichText::new(label).size(10.5)).clicked() {
                                            if has {
                                                layer.tags.retain(|t| *t != tag);
                                            } else {
                                                layer.add_tag(tag);
                                            }
                                        }
                                    }
                                });
                            }
                        }
                    }
                }
            });
        });

        let canvas_size = puppet.as_ref().and_then(|p| p.canvas_size).unwrap_or(GeomVec2::new(DEFAULT_CANVAS, DEFAULT_CANVAS));

        let issues: Vec<rig_issues::Issue> = puppet
            .as_ref()
            .map(rig_issues::rigging_issues)
            .unwrap_or_default()
            .into_iter()
            .filter(|issue| !self.state.rig_dismissed_issues.contains(&issue.text))
            .collect();
        let issue_count = issues.len();

        egui::TopBottomPanel::bottom("rig_toolbar").exact_height(30.0).show_inside(ui, |ui| {
            egui::Frame::NONE.fill(theme::BG_HEADER).inner_margin(Margin::symmetric(8, 4)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    // Left cluster: issues drawer chevron, issues warning, mesh and outline toggles.
                    let open = self.state.rig_issues_open;
                    let chevron =
                        ui.small_button(if open { "⏷" } else { "⏶" }).on_hover_text(if open { "Hide Rigging Issues" } else { "Show Rigging Issues" });
                    ui.ctx().accesskit_node_builder(chevron.id, |node| node.set_expanded(open));
                    if chevron.clicked() {
                        self.state.rig_issues_open = !open;
                    }
                    let warning_color = if issue_count > 0 { theme::WARNING } else { theme::TEXT_MUTED };
                    let warning_tip = format!("Rigging issues: {issue_count}");
                    if ui.small_button(egui::RichText::new("⚠").color(warning_color)).on_hover_text(warning_tip).clicked() {
                        self.state.rig_issues_open = true;
                    }
                    if ui.small_button(egui::RichText::new("▦").color(theme::TEXT_MUTED)).on_hover_text("Show Mesh (not implemented yet)").clicked()
                    {
                        self.state.status_message = Some("Showing the mesh on the rig canvas is not implemented yet.".to_owned());
                    }
                    if ui
                        .small_button(egui::RichText::new("◌").color(theme::TEXT_MUTED))
                        .on_hover_text("Show Mesh Outline and Automatic Handles (not implemented yet)")
                        .clicked()
                    {
                        self.state.status_message = Some("Showing the mesh outline is not implemented yet.".to_owned());
                    }
                    ui.with_layout(egui::Layout::centered_and_justified(egui::Direction::LeftToRight), |ui| {
                        ui.horizontal(|ui| {
                            for tool in RigTool::ALL {
                                let selected = self.state.active_rig_tool == tool;
                                let text =
                                    egui::RichText::new(tool.icon()).color(if selected { theme::ACCENT_BLUE_TEXT } else { theme::TEXT_PRIMARY });
                                let tip = shortcuts::with_shortcut(ui.ctx(), tool.label(), Action::RigTool(tool));
                                if ui.selectable_label(selected, text).on_hover_text(tip).clicked() {
                                    self.state.active_rig_tool = tool;
                                }
                            }
                        });
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        // Zoom menu: fit, or a level of the ladder; a level keeps the view centre.
                        let current = self.state.rig_view.map(|view| view.scale);
                        let shown = current.map_or_else(|| "Fit".to_owned(), |scale| format!("{:.1}%", scale * 100.0));
                        let panel_center = self.state.rig_canvas_size.scale(0.5);
                        let mut choice: Option<Option<f32>> = None;
                        egui::ComboBox::from_id_salt("rig_zoom").selected_text(egui::RichText::new(shown).color(theme::EDITABLE_NUMBER)).show_ui(
                            ui,
                            |ui| {
                                if ui.selectable_label(current.is_none(), "Fit").clicked() {
                                    choice = Some(None);
                                }
                                for level in rig_canvas::ZOOM_LADDER {
                                    if ui.selectable_label(current == Some(level), format!("{:.1}%", level * 100.0)).clicked() {
                                        choice = Some(Some(level));
                                    }
                                }
                            },
                        );
                        match choice {
                            Some(None) => self.state.rig_view = None,
                            Some(Some(level)) => {
                                let view = self.state.rig_view.unwrap_or_else(|| CanvasView::fit(self.state.rig_canvas_size, canvas_size));
                                self.state.rig_view = Some(view.zoom_about(GeomVec2::new(panel_center.x, panel_center.y), level));
                            }
                            None => {}
                        }
                    });
                });
            });
        });

        if self.state.rig_issues_open {
            egui::TopBottomPanel::bottom("rig_issues").resizable(true).default_height(theme::RIG_ISSUES_HEIGHT).show_inside(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Rigging Issues").color(theme::TEXT_PRIMARY).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("✕").on_hover_text("Close").clicked() {
                            self.state.rig_issues_open = false;
                        }
                        ui.menu_button("…", |ui| {
                            if ui.add_enabled(!self.state.rig_dismissed_issues.is_empty(), egui::Button::new("Show Dismissed Issues")).clicked() {
                                self.state.rig_dismissed_issues.clear();
                                ui.close_menu();
                            }
                        });
                    });
                });
                ui.separator();
                if issues.is_empty() {
                    ui.label(egui::RichText::new("No rigging issues.").color(theme::TEXT_MUTED));
                }
                egui::Grid::new("rig_issue_rows").num_columns(3).striped(false).show(ui, |ui| {
                    ui.label(egui::RichText::new("Area").color(theme::TEXT_MUTED));
                    ui.label(egui::RichText::new("Issue").color(theme::TEXT_MUTED));
                    ui.end_row();
                    for issue in &issues {
                        // The area is a link: it selects that layer (or clears the selection for the whole puppet).
                        if ui.link(egui::RichText::new(&issue.area).color(theme::ACCENT_BLUE_TEXT)).clicked() {
                            match &issue.layer {
                                Some(id) => {
                                    commands.push(("selection.select_layer", serde_json::json!({ "layer": id })));
                                    self.state.rig_reveal_selection = true;
                                }
                                None => commands.push(("selection.clear", serde_json::json!({}))),
                            }
                        }
                        let text = ui.label(&issue.text);
                        // Dismiss appears while the row is hovered (or keyboard-focused).
                        let row_hovered = text.hovered() || ui.rect_contains_pointer(text.rect.expand2(egui::vec2(200.0, 2.0)));
                        let dismiss = ui.add_visible(row_hovered, egui::Button::new("✕").small()).on_hover_text("Dismiss this issue");
                        if dismiss.clicked() {
                            self.state.rig_dismissed_issues.insert(issue.text.clone());
                        }
                        ui.end_row();
                    }
                });
            });
        }

        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::BG_APP)).show_inside(ui, |ui| {
            let rect = ui.available_rect_before_wrap();
            let resp = ui.allocate_rect(rect, egui::Sense::click_and_drag());
            self.state.rig_canvas_size = GeomVec2::new(rect.width(), rect.height());
            let painter = ui.painter_at(rect);
            let view = self.state.rig_view.unwrap_or_else(|| CanvasView::fit(GeomVec2::new(rect.width(), rect.height()), canvas_size));
            let to_screen = |p: GeomVec2| {
                let s = view.to_screen(p);
                Pos2::new(rect.min.x + s.x, rect.min.y + s.y)
            };
            let canvas_rect = Rect::from_min_max(to_screen(GeomVec2::ZERO), to_screen(canvas_size));
            let mut remove_tag: Option<(String, PartTag)> = None;
            // The transparency checkerboard covers the artwork's canvas only; outside it is the panel colour.
            draw_checkerboard(&painter, canvas_rect.intersect(rect));
            // Pins and the drawn starter puppet use the canvas centre and a scale of its size.
            let figure_center = canvas_rect.center();
            let figure_scale = canvas_rect.height().min(canvas_rect.width()) * 0.36;
            if let Some(ref p) = puppet {
                if has_any_pixels(&p.root) {
                    draw_raster_puppet_at(
                        &mut RasterContext {
                            ctx: ui.ctx(),
                            painter: &painter,
                            origin: canvas_rect.min,
                            scale: view.scale,
                            swap_sets: &p.swap_sets,
                            pose: self.pose,
                            triggers: &self.state.trigger_runtime,
                            textures: &mut self.state.layer_textures,
                        },
                        &p.root,
                    );
                } else {
                    draw_clean_room_puppet(
                        &painter,
                        &PuppetDrawParams {
                            center: figure_center,
                            scale: figure_scale,
                            pose: self.pose,
                            viseme: *self.viseme,
                            jaw_scale: mouth_jaw_scale_for(p),
                            dragger: None,
                            stretchiness: 0.0,
                            release_from: None,
                            release_blend: 1.0,
                            time_sec: 0.0,
                            walk_dir: 0.0,
                            walk_time: 0.0,
                            walk: WalkParams::default(),
                            breathing: None,
                        },
                    );
                }
                // A thin rectangle around the selected layer, with its tags and swap set as pills at its corner.
                let selected = selected_layer.as_deref().and_then(|id| find_layer(&p.root, id));
                if let Some((layer, bounds)) = selected.and_then(|layer| pick::layer_bounds(layer).map(|bounds| (layer, bounds))) {
                    let frame = Rect::from_min_max(to_screen(bounds.min), to_screen(bounds.max));
                    painter.rect_stroke(frame, CornerRadius::ZERO, Stroke::new(1.0_f32, theme::ACCENT_BLUE), egui::StrokeKind::Outside);
                    let mut pill_pos = frame.left_top() + egui::vec2(0.0, -theme::CANVAS_PILL_HEIGHT - 2.0);
                    for tag in &layer.tags {
                        let text = format!("{tag:?}  ×");
                        let width = painter.layout_no_wrap(text.clone(), egui::FontId::proportional(10.0), Color32::WHITE).size().x + 12.0;
                        let pill = Rect::from_min_size(pill_pos, egui::vec2(width, theme::CANVAS_PILL_HEIGHT));
                        let button = egui::Button::new(egui::RichText::new(text).size(10.0).color(theme::CANVAS_PILL_TEXT))
                            .fill(theme::CANVAS_TAG_PILL)
                            .corner_radius(CornerRadius::same(theme::CANVAS_PILL_RADIUS));
                        if ui.put(pill, button).on_hover_text(format!("Remove the {tag:?} tag")).clicked() {
                            remove_tag = Some((layer.id.clone(), *tag));
                        }
                        pill_pos.x += width + 4.0;
                    }
                    if let Some(set) = rig_tree::swap_set_of(&p.swap_sets, &layer.id) {
                        let pill = Rect::from_min_size(pill_pos, egui::vec2(0.0, theme::CANVAS_PILL_HEIGHT));
                        let width = painter.layout_no_wrap(set.name.clone(), egui::FontId::proportional(10.0), Color32::WHITE).size().x + 12.0;
                        ui.put(
                            Rect::from_min_size(pill.min, egui::vec2(width, theme::CANVAS_PILL_HEIGHT)),
                            egui::Label::new(
                                egui::RichText::new(&set.name).size(10.0).color(theme::CANVAS_PILL_TEXT).background_color(theme::CANVAS_SWAP_PILL),
                            ),
                        )
                        .on_hover_text("Swap set this layer belongs to");
                    }
                }
            }

            if let Some((layer_id, tag)) = remove_tag.take() {
                if let Some(layer) = self
                    .session
                    .document
                    .scenes
                    .get_mut(self.session.document.active_scene)
                    .and_then(|s| s.puppets.first_mut())
                    .and_then(|p| find_layer_mut(&mut p.root, &layer_id))
                {
                    layer.tags.retain(|t| *t != tag);
                }
            }

            let pointer_in_panel = |pos: Pos2| GeomVec2::new(pos.x - rect.min.x, pos.y - rect.min.y);
            match self.state.active_rig_tool {
                RigTool::Pan if resp.dragged() => {
                    let delta = resp.drag_delta();
                    let mut moved = view;
                    moved.origin = GeomVec2::new(view.origin.x + delta.x, view.origin.y + delta.y);
                    self.state.rig_view = Some(moved);
                }
                RigTool::Zoom if resp.clicked() => {
                    if let Some(pos) = resp.interact_pointer_pos() {
                        self.state.rig_view = Some(view.zoom_about(pointer_in_panel(pos), rig_canvas::step_zoom(view.scale, true)));
                    }
                }
                RigTool::Select if resp.clicked() => {
                    if let (Some(pos), Some(p)) = (resp.interact_pointer_pos(), puppet.as_ref()) {
                        let point = view.to_canvas(pointer_in_panel(pos));
                        match pick::pick_layer(&p.root, point) {
                            Some(id) => {
                                commands.push(("selection.select_layer", serde_json::json!({ "layer": id })));
                                self.state.rig_reveal_selection = true;
                            }
                            None if has_any_pixels(&p.root) => commands.push(("selection.clear", serde_json::json!({}))),
                            None => self.state.status_message = Some("This puppet has no artwork to select from; use the layer list.".to_owned()),
                        }
                    }
                }
                RigTool::AddStick if resp.clicked() => {
                    self.state.status_message = Some(format!("{} is not implemented yet.", RigTool::AddStick.label()));
                }
                tool @ (RigTool::AddPin | RigTool::AddHandle | RigTool::AddDragHandle | RigTool::AddDangle) if resp.clicked() => {
                    if let Some(pos) = resp.interact_pointer_pos() {
                        let norm =
                            GeomVec2::new((pos.x - figure_center.x) / figure_scale.max(1.0), (pos.y - figure_center.y) / figure_scale.max(1.0));
                        if let Some(scene) = self.session.document.scenes.get_mut(self.session.document.active_scene) {
                            if let Some(p) = scene.puppets.first_mut() {
                                let idx = p.root.pins.len() + 1;
                                let (prefix, fixed, draggable) = match tool {
                                    RigTool::AddPin => ("Pin", true, false),
                                    RigTool::AddDragHandle => ("Drag Handle", false, true),
                                    RigTool::AddDangle => ("Dangle", false, false),
                                    _ => ("Handle", false, false),
                                };
                                p.root.pins.push(RigPin { name: format!("{prefix} {idx}"), position: norm, fixed, draggable, tags: Vec::new() });
                            }
                        }
                    }
                }
                _ => {}
            }

            if let Some(scene) = self.session.document.scenes.get(self.session.document.active_scene) {
                if let Some(p) = scene.puppets.first() {
                    for pin in &p.root.pins {
                        let screen_pos = Pos2::new(figure_center.x + pin.position.x * figure_scale, figure_center.y + pin.position.y * figure_scale);
                        let pin_color = if pin.fixed { Color32::from_rgb(0xE8, 0xB8, 0x38) } else { theme::ACCENT_BLUE_TEXT };
                        painter.circle_filled(screen_pos, 5.5, pin_color);
                        painter.circle_stroke(screen_pos, 5.5, Stroke::new(1.5_f32, Color32::WHITE));
                        painter.text(
                            Pos2::new(screen_pos.x + 8.0, screen_pos.y - 6.0),
                            egui::Align2::LEFT_CENTER,
                            &pin.name,
                            egui::FontId::proportional(10.0),
                            Color32::WHITE,
                        );
                    }
                }
            }
        });

        for (command, args) in commands {
            self.run_command(command, &args);
        }
    }

    fn draw_scene_panel(&mut self, ui: &mut egui::Ui) {
        egui::TopBottomPanel::bottom("scene_transport").exact_height(theme::TRANSPORT_BAR_HEIGHT).show_inside(ui, |ui| {
            let events = transport_bar::draw(
                ui,
                self.session,
                self.state.recording,
                &mut self.state.status_message,
                &mut self.state.scene_zoom,
                self.state.scene_fit_scale,
            );
            if events.stop_clicked && self.state.recording {
                self.finish_recording_take();
            }
            if events.record_clicked {
                if self.state.recording {
                    self.finish_recording_take();
                    self.run_command("transport.stop", &serde_json::json!({}));
                } else {
                    self.state.recording = true;
                    self.run_command("transport.play", &serde_json::json!({}));
                    self.state.record_start_frame = self.session.transport().frame();
                    self.state.recorded_face_keys.clear();
                    self.state.status_message = Some(format!("Recording take from frame {}...", self.state.record_start_frame));
                }
            }
        });

        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::BG_APP)).show_inside(ui, |ui| {
            let avail = ui.available_rect_before_wrap();
            let stage_resp = ui.allocate_rect(avail, egui::Sense::click_and_drag());
            let aspect = 16.0 / 9.0;
            let mut stage_w = (avail.width() - 24.0).max(120.0);
            let mut stage_h = stage_w / aspect;
            if stage_h > avail.height() - 16.0 {
                stage_h = (avail.height() - 16.0).max(90.0);
                stage_w = stage_h * aspect;
            }
            // Fit fills the panel; a picked zoom level draws the scene at that scale of its size.
            let scene_size = self
                .session
                .document
                .scenes
                .get(self.session.document.active_scene)
                .map_or(Vec2::new(1280.0, 720.0), |s| Vec2::new(s.width.max(1) as f32, s.height.max(1) as f32));
            self.state.scene_fit_scale = stage_w / scene_size.x;
            if let Some(zoom) = self.state.scene_zoom {
                stage_w = scene_size.x * zoom;
                stage_h = scene_size.y * zoom;
            }
            let stage_rect = Rect::from_center_size(avail.center(), Vec2::new(stage_w, stage_h));
            let motion = StageMotion::of(self.session.document.scenes.get(self.session.document.active_scene).and_then(|s| s.puppets.first()));
            let walk_dir = if motion.walk.is_some() { self.state.walk_dir } else { 0.0 };
            let walk_params = motion.walk.unwrap_or_default();
            let walk_pose = sample_walk_cycle(self.state.walk_time + motion.walk_phase, walk_dir, walk_params);
            let puppet_center =
                Pos2::new(stage_rect.center().x + stage_w * 0.06 + self.state.walk_x, stage_rect.center().y + stage_h * 0.04 + walk_pose.body_bob_y);
            let puppet_scale = stage_h * 0.36;

            let holding = stage_resp.dragged() && motion.drag_stretch.is_some();
            if holding {
                if let Some(pointer) = stage_resp.interact_pointer_pos() {
                    self.state.dragger_target = Some(GeomVec2::new(pointer.x - puppet_center.x, pointer.y - puppet_center.y));
                }
                self.state.drag_release = None;
            } else if stage_resp.double_clicked() {
                self.state.dragger_target = None;
                self.state.drag_release = None;
            } else if self.state.drag_was_held && motion.hand_drag_release.is_some_and(|secs| secs > 0.0) {
                // The pointer just let go: start easing the limb back toward its rest pose.
                if let Some(from) = self.state.dragger_target {
                    let release_start = ui.ctx().input(|i| i.time);
                    self.state.drag_release = Some((from, release_start));
                }
            }
            self.state.drag_was_held = holding;

            // Blend factor for an in-flight release ease. Once it completes the target clears and
            // the arm rests exactly where the no-dragger default puts it.
            let mut release_from: Option<GeomVec2> = None;
            let mut release_blend = 1.0_f32;
            if let Some((from, start)) = self.state.drag_release {
                match motion.hand_drag_release {
                    Some(secs) => {
                        let now_t = ui.ctx().input(|i| i.time);
                        let blend = ease_progress((now_t - start) as f32, secs);
                        if blend >= 1.0 {
                            self.state.drag_release = None;
                            self.state.dragger_target = None;
                        } else {
                            release_from = Some(from);
                            release_blend = blend;
                            ui.ctx().request_repaint();
                        }
                    }
                    None => self.state.drag_release = None,
                }
            }

            let painter = ui.painter_at(stage_rect);

            // Clean-room painted backdrop (sky, hills, water)
            painter.rect_filled(stage_rect, CornerRadius::ZERO, Color32::from_rgb(0xB4, 0xD6, 0xDE));
            let hill = Rect::from_min_max(Pos2::new(stage_rect.min.x, stage_rect.min.y + stage_h * 0.56), stage_rect.max);
            painter.rect_filled(hill, CornerRadius::ZERO, Color32::from_rgb(0xD8, 0xA8, 0x38));
            let pond = Rect::from_min_max(
                Pos2::new(stage_rect.min.x + stage_w * 0.08, stage_rect.min.y + stage_h * 0.64),
                Pos2::new(stage_rect.max.x - stage_w * 0.06, stage_rect.min.y + stage_h * 0.84),
            );
            painter.rect_filled(pond, CornerRadius::same(18), Color32::from_rgb(0x5B, 0x82, 0xA4));

            // Re-evaluated every frame the panel draws, so any playhead change shows at once.
            let playhead = self.session.transport().frame();
            // The live pose is folded through Head Follow's smoothing before evaluation; with
            // the behaviour off or missing, raw samples go straight through as before.
            let now = ui.ctx().input(|i| i.time);
            let dt = self.state.last_pose_tick.map_or(0.0, |last| (now - last).max(0.0));
            self.state.last_pose_tick = Some(now);
            let mut eval_pose = match motion.head_follow_tau {
                Some(tau) => {
                    self.state.pose_smoother.tau_seconds = tau;
                    let smoothed = self.state.pose_smoother.step(*self.pose, dt as f32);
                    if tau > 0.0 && !pose_converged(&smoothed, self.pose) {
                        ui.ctx().request_repaint();
                    }
                    smoothed
                }
                None => *self.pose,
            };
            // Eye Gaze scales the tracked gaze before evaluation; off or missing leaves it untouched.
            if let Some(gain) = motion.eye_gaze_gain {
                eval_pose.gaze.x *= gain;
                eval_pose.gaze.y *= gain;
            }
            // The auto-blinker modulates eye openness on the wall clock — it keeps blinking while
            // the timeline is paused, and multiplies onto tracked values so a future camera driver's
            // blinks blend with it instead of being replaced. Stage-only, like the walk cycle and dragger.
            if let Some(blinker) = motion.blinker {
                let coverage = blink_coverage(now as f32, blinker.blinks_per_minute, blinker.length_seconds, blinker.randomness);
                eval_pose.left_eye_open *= coverage;
                eval_pose.right_eye_open *= coverage;
                let delay_ms = if coverage < 0.999 { 16 } else { 33 };
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(delay_ms));
            }
            // With the microphone live, classified voice drives the mouth; when it is off or the
            // device failed to start, the manual viseme buttons remain the only input. Mouth Sync's
            // Silence Hold smooths inter-syllable pauses; with that behaviour off or missing, raw
            // classifications pass through untouched.
            let now_ms = (ui.ctx().input(|i| i.time) * 1000.0) as u64;
            if self.state.mic_enabled {
                let mut mic_error = None;
                if let Some(source) = self.state.mic_source.as_mut() {
                    if let Some(err) = source.last_error() {
                        mic_error = Some(err);
                    } else {
                        if let Some(frame) = source.poll_latest() {
                            let silence_hold = self
                                .session
                                .document
                                .scenes
                                .get(self.session.document.active_scene)
                                .and_then(|s| s.puppets.first())
                                .and_then(|p| p.behaviors.iter().find(|b| b.kind == BehaviorKind::MouthSync && b.enabled))
                                .map(behavior::mouth_silence_hold_seconds);
                            *self.viseme = match silence_hold {
                                Some(seconds) => self.state.viseme_hold.update(&frame, now_ms, (seconds * 1000.0) as u64),
                                None => frame.viseme,
                            };
                        }
                        ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
                    }
                }
                if let Some(err) = mic_error {
                    self.state.mic_source = None;
                    self.state.mic_enabled = false;
                    self.state.status_message = Some(format!("Microphone disconnected: {err}."));
                }
            }
            let evaluated = self.session.document.evaluate(playhead, eval_pose, *self.viseme);
            let fps = self.session.document.scenes.get(self.session.document.active_scene).map_or(24.0, |s| s.fps).max(1.0);
            let time_sec = playhead as f32 / fps;
            let active_puppet = self.session.document.scenes.get(self.session.document.active_scene).and_then(|s| s.puppets.first()).cloned();
            if let Some(ref p) = active_puppet {
                if has_any_pixels(&p.root) {
                    draw_raster_puppet(
                        ui.ctx(),
                        &painter,
                        stage_rect,
                        p,
                        &evaluated.pose,
                        &self.state.trigger_runtime,
                        &mut self.state.layer_textures,
                    );
                } else {
                    draw_clean_room_puppet(
                        &painter,
                        &PuppetDrawParams {
                            center: puppet_center,
                            scale: puppet_scale,
                            pose: &evaluated.pose,
                            viseme: evaluated.viseme,
                            jaw_scale: mouth_jaw_scale_for(p),
                            // While easing back, the stored target stands aside; the release blend drives the arm.
                            dragger: if release_from.is_some() { None } else { motion.drag_stretch.and(self.state.dragger_target) },
                            stretchiness: motion.drag_stretch.unwrap_or(0.0),
                            release_from,
                            release_blend,
                            time_sec,
                            walk_dir,
                            walk_time: self.state.walk_time + motion.walk_phase,
                            walk: walk_params,
                            breathing: motion.breathing,
                        },
                    );
                }
            }
            painter.rect_stroke(stage_rect, CornerRadius::ZERO, Stroke::new(1.0_f32, theme::BORDER_SUBTLE), egui::StrokeKind::Inside);
        });
    }

    fn finish_recording_take(&mut self) {
        self.state.recording = false;
        let start = self.state.record_start_frame;
        let end = self.session.transport().frame().max(start + 1);
        let keys = std::mem::take(&mut self.state.recorded_face_keys);
        if let Some(scene) = self.session.document.scenes.get_mut(self.session.document.active_scene) {
            let take_num = scene.timeline.takes.len() + 1;
            let take_id = format!("take-rec-{take_num}");
            scene.timeline.takes.push(Take {
                id: take_id.clone(),
                track: TrackKind::Face,
                name: format!("Recorded Take {take_num}"),
                start_frame: start,
                end_frame: end,
                blend_in_frames: 4,
                blend_out_frames: 4,
                muted: false,
                locked: false,
                payload: TakePayload::Face(keys),
            });
            self.run_command("selection.select_take", &serde_json::json!({ "take": take_id }));
            self.state.status_message = Some(format!("Recorded take (frames {start}..{end})."));
        }
    }

    fn draw_timeline_panel(&mut self, ui: &mut egui::Ui) {
        let scene = self.session.document.scenes.get(self.session.document.active_scene).cloned();
        let Some(scene) = scene else {
            ui.centered_and_justified(|ui| {
                ui.label(egui::RichText::new("No active scene.").color(theme::TEXT_MUTED));
            });
            return;
        };
        let timeline = &scene.timeline;
        let selection = self.session.selection().clone();
        let selected_take = match &selection {
            Selection::Take(id) => Some(id.clone()),
            _ => None,
        };
        let mut commands: Vec<(&'static str, serde_json::Value)> = Vec::new();
        // Takes belong to the scene's puppet (the first); folding it hides their rows.
        let takes_shown = scene.puppets.first().is_none_or(|p| !self.state.timeline_collapsed.contains(&p.id));
        let mut toggle_mute_idx: Option<usize> = None;
        let mut split_requested = false;

        egui::SidePanel::left("timeline_tracks").resizable(true).default_width(230.0).show_inside(ui, |ui| {
            egui::Frame::NONE.fill(theme::BG_PANEL).inner_margin(Margin::same(6)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.state.timeline_search).hint_text("Search tracks...").desired_width(145.0));
                    if ui.add_enabled(selected_take.is_some(), egui::Button::new("Split")).on_hover_text("Split selected take at playhead").clicked()
                    {
                        split_requested = true;
                    }
                });
                ui.add_space(6.0);
                for puppet in &scene.puppets {
                    ui.horizontal(|ui| {
                        // The chevron folds the puppet to its presence row, hiding its takes.
                        let expanded = !self.state.timeline_collapsed.contains(&puppet.id);
                        let chevron = ui.small_button(if expanded { "⏷" } else { "⏵" }).on_hover_text(if expanded {
                            "Collapse puppet"
                        } else {
                            "Expand puppet"
                        });
                        ui.ctx().accesskit_node_builder(chevron.id, |node| node.set_expanded(expanded));
                        if chevron.clicked() && !self.state.timeline_collapsed.remove(&puppet.id) {
                            self.state.timeline_collapsed.insert(puppet.id.clone());
                        }
                        let selected = selection == Selection::Puppet(puppet.id.clone());
                        let row =
                            ui.selectable_label(selected, egui::RichText::new(format!("♟  {}", puppet.name)).color(theme::TEXT_PRIMARY).size(11.0));
                        if row.clicked() {
                            commands.push(("selection.select_puppet", serde_json::json!({ "puppet": puppet.id })));
                        }
                    });
                    ui.add_space(2.0);
                }
                for (idx, take) in timeline.takes.iter().enumerate().filter(|_| takes_shown) {
                    ui.horizontal(|ui| {
                        let icon = if take.track == TrackKind::Audio { "🔊" } else { "👁" };
                        let color = if take.muted { theme::TEXT_DISABLED } else { theme::TEXT_MUTED };
                        if ui.small_button(egui::RichText::new(icon).color(color).size(11.0)).on_hover_text("Mute / Unmute Take").clicked() {
                            toggle_mute_idx = Some(idx);
                        }
                        let is_selected = selected_take.as_deref() == Some(take.id.as_str());
                        let label = egui::RichText::new(track_label(take.track)).color(theme::TEXT_PRIMARY).size(11.0);
                        if ui.selectable_label(is_selected, label).clicked() {
                            commands.push(("selection.select_take", serde_json::json!({ "take": take.id })));
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(egui::RichText::new(&take.name).color(theme::TEXT_MUTED).size(10.0));
                        });
                    });
                    ui.add_space(2.0);
                }
            });
        });

        if let Some(idx) = toggle_mute_idx {
            if let Some(scene) = self.session.document.scenes.get_mut(self.session.document.active_scene) {
                if let Some(take) = scene.timeline.takes.get_mut(idx) {
                    take.muted = !take.muted;
                }
            }
        }
        if split_requested {
            if let Some(sel_id) = selected_take.clone() {
                let frame = self.session.transport().frame();
                if let Some(scene) = self.session.document.scenes.get_mut(self.session.document.active_scene) {
                    if let Some(pos) = scene.timeline.takes.iter().position(|t| t.id == sel_id) {
                        let second_id = format!("{sel_id}-b-{}", scene.timeline.takes.len() + 1);
                        if let Some((left, right)) = scene.timeline.takes[pos].split_at(frame, second_id) {
                            scene.timeline.takes[pos] = left;
                            scene.timeline.takes.insert(pos + 1, right);
                            self.state.status_message = Some(format!("Split take at frame {frame}."));
                        } else {
                            self.state.status_message = Some("Move the playhead inside the selected take to split.".to_owned());
                        }
                    }
                }
            }
        }

        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::BG_APP)).show_inside(ui, |ui| {
            let rect = ui.available_rect_before_wrap();
            let _ = ui.allocate_rect(rect, egui::Sense::hover());
            let painter = ui.painter_at(rect);
            let duration = timeline.duration_frames;
            let playhead = self.session.transport().frame();
            let lane_left = rect.min.x + theme::TIMELINE_UNIT_GUTTER;
            let lane_width = rect.width() - theme::TIMELINE_UNIT_GUTTER;
            // Until zoomed or scrolled, the view shows the scene and a little past its end and follows resizing.
            let mut axis = self.state.timeline_view.map_or_else(
                || TimeAxis::fit(lane_left, lane_width, visible_frames(duration)),
                |(px_per_frame, first_frame)| TimeAxis { origin_x: lane_left - first_frame as f32 * px_per_frame, px_per_frame },
            );
            let mut view_changed = false;
            if let Some(request) = self.state.timeline_zoom_request.take() {
                axis = match request {
                    ZoomRequest::In => timeline_view::zoom_anchored(&axis, playhead as f64, theme::TIMELINE_ZOOM_STEP),
                    ZoomRequest::Out => timeline_view::zoom_anchored(&axis, playhead as f64, 1.0 / theme::TIMELINE_ZOOM_STEP),
                    ZoomRequest::Fit => timeline_view::fit_scene(lane_left, lane_width, duration),
                };
                view_changed = true;
            }
            // Sideways scrolling over the timeline pans it; the plain wheel does not zoom.
            let scroll_x = if ui.rect_contains_pointer(rect) { ui.input(|i| i.smooth_scroll_delta.x) } else { 0.0 };
            if scroll_x != 0.0 {
                axis.origin_x += scroll_x;
                view_changed = true;
            }
            axis.origin_x = axis.origin_x.min(lane_left);
            if view_changed {
                self.state.timeline_view = Some((axis.px_per_frame, f64::from((lane_left - axis.origin_x) / axis.px_per_frame)));
            }
            // Zoom strip along the bottom: fit button, small icon, non-linear slider, large icon.
            let fit_scale = timeline_view::fit_scene(lane_left, lane_width, duration).px_per_frame;
            let strip = Rect::from_min_max(
                Pos2::new(rect.max.x - theme::TIMELINE_ZOOM_STRIP_WIDTH, rect.max.y - theme::TIMELINE_ZOOM_STRIP_HEIGHT),
                rect.max,
            );
            let mut slider = timeline_view::scale_to_slider(axis.px_per_frame, fit_scale, timeline_view::MAX_PX_PER_FRAME);
            let mut strip_ui = ui.new_child(egui::UiBuilder::new().max_rect(strip).layout(egui::Layout::left_to_right(egui::Align::Center)));
            let fit_tip = shortcuts::with_shortcut(ui.ctx(), "Zoom to Fit Scene", Action::TimelineZoomFit);
            if strip_ui.small_button("⇔").on_hover_text(fit_tip).clicked() {
                axis = timeline_view::fit_scene(lane_left, lane_width, duration);
                view_changed = true;
            }
            strip_ui.label(egui::RichText::new("▴").color(theme::TEXT_MUTED).size(9.0));
            let zoom_slider = strip_ui.add(egui::Slider::new(&mut slider, 0.0..=1.0).show_value(false)).on_hover_text("Timeline Zoom");
            strip_ui.label(egui::RichText::new("▲").color(theme::TEXT_MUTED).size(13.0));
            if zoom_slider.changed() {
                let scale = timeline_view::slider_to_scale(slider, fit_scale, timeline_view::MAX_PX_PER_FRAME);
                axis = timeline_view::zoom_anchored(&axis, playhead as f64, scale / axis.px_per_frame);
                view_changed = true;
            }
            axis.origin_x = axis.origin_x.min(lane_left);
            if view_changed {
                self.state.timeline_view = Some((axis.px_per_frame, f64::from((lane_left - axis.origin_x) / axis.px_per_frame)));
            }
            let scene_end_x = axis.x_of(duration as f64);
            let first_visible_frame = axis.frame_at(lane_left);

            // Work-area strip, then the frame ruler, then the minutes:seconds ruler.
            let work_strip = Rect::from_min_size(rect.min, Vec2::new(rect.width(), theme::TIMELINE_WORK_AREA_HEIGHT));
            let frame_ruler = Rect::from_min_size(work_strip.left_bottom(), Vec2::new(rect.width(), theme::TIMELINE_RULER_HEIGHT));
            let time_ruler = Rect::from_min_size(frame_ruler.left_bottom(), Vec2::new(rect.width(), theme::TIMELINE_RULER_HEIGHT));
            let rulers = work_strip.union(time_ruler);
            let lanes = Rect::from_min_max(Pos2::new(rect.min.x, rulers.max.y), rect.max);

            painter.rect_filled(rulers, CornerRadius::ZERO, theme::BG_HEADER);
            // Past the scene's end: darker lanes and rulers, and a line at the end.
            let past_end = |area: Rect| Rect::from_min_max(Pos2::new(scene_end_x.max(area.min.x), area.min.y), area.max);
            painter.rect_filled(past_end(rulers), CornerRadius::ZERO, theme::BG_TIMELINE_PAST_END_RULER);
            painter.rect_filled(past_end(lanes), CornerRadius::ZERO, theme::BG_TIMELINE_PAST_END);
            painter.line_segment(
                [Pos2::new(scene_end_x, rulers.min.y), Pos2::new(scene_end_x, rect.max.y)],
                Stroke::new(1.0_f32, theme::TIMELINE_SCENE_END),
            );

            let label_font = egui::FontId::monospace(theme::FONT_SIZE_RULER);
            let ruler_text = |frame: f64| if frame > duration as f64 { theme::TEXT_DISABLED } else { theme::TEXT_MUTED };
            for (ruler, unit) in [(frame_ruler, timeline_text::FRAMES_UNIT), (time_ruler, timeline_text::TIME_UNIT)] {
                painter.text(Pos2::new(ruler.min.x + 4.0, ruler.center().y), egui::Align2::LEFT_CENTER, unit, label_font.clone(), theme::TEXT_MUTED);
            }
            // Everything time-based is clipped to the lanes, right of the unit labels.
            let painter = painter.with_clip_rect(Rect::from_min_max(Pos2::new(lane_left, rect.min.y), rect.max));
            let tick = |ruler: Rect, x: f32| [Pos2::new(x, ruler.max.y - theme::TIMELINE_TICK_LENGTH), Pos2::new(x, ruler.max.y)];
            let step = timeline_view::frame_step(&axis, theme::TIMELINE_MIN_LABEL_SPACING);
            if let Some(minor) = timeline_view::minor_step(step).filter(|m| *m as f32 * axis.px_per_frame >= theme::TIMELINE_MIN_TICK_SPACING) {
                let mut frame = first_visible_frame / minor * minor;
                while axis.x_of(frame as f64) <= rect.max.x {
                    let x = axis.x_of(frame as f64);
                    painter.line_segment(
                        [Pos2::new(x, frame_ruler.max.y - theme::TIMELINE_MINOR_TICK_LENGTH), Pos2::new(x, frame_ruler.max.y)],
                        Stroke::new(1.0_f32, theme::BORDER_SUBTLE),
                    );
                    frame += minor;
                }
            }
            let mut frame = first_visible_frame / step * step;
            while axis.x_of(frame as f64) <= rect.max.x {
                let x = axis.x_of(frame as f64);
                painter.line_segment(tick(frame_ruler, x), Stroke::new(1.0_f32, theme::BORDER_SUBTLE));
                painter.text(
                    Pos2::new(x + 3.0, frame_ruler.min.y + 2.0),
                    egui::Align2::LEFT_TOP,
                    frame.to_string(),
                    label_font.clone(),
                    ruler_text(frame as f64),
                );
                frame += step;
            }
            let seconds_step = timeline_view::second_step(&axis, scene.fps, theme::TIMELINE_MIN_LABEL_SPACING);
            let rate = f64::from(scene.fps.max(1.0));
            let mut seconds = (first_visible_frame as f64 / rate) as u64 / seconds_step * seconds_step;
            while scene.fps > 0.0 && axis.x_of_seconds(seconds, scene.fps) <= rect.max.x {
                let x = axis.x_of_seconds(seconds, scene.fps);
                painter.line_segment(tick(time_ruler, x), Stroke::new(1.0_f32, theme::BORDER_SUBTLE));
                let label = timeline_view::minutes_seconds(seconds);
                painter.text(
                    Pos2::new(x + 3.0, time_ruler.min.y + 2.0),
                    egui::Align2::LEFT_TOP,
                    label,
                    label_font.clone(),
                    ruler_text(seconds as f64 * f64::from(scene.fps)),
                );
                seconds += seconds_step;
            }

            if timeline.work_area.enabled {
                let start = axis.x_of(timeline.work_area.start_frame as f64);
                let end = axis.x_of(timeline.work_area.end_frame as f64);
                painter.rect_filled(Rect::from_x_y_ranges(start..=end, work_strip.y_range()), CornerRadius::ZERO, theme::BORDER_PILL);
            }
            for marker in &timeline.markers {
                let mx = axis.x_of(marker.frame as f64);
                let m_color = if marker.kind == MarkerKind::Stop { theme::RECORD_RED } else { Color32::from_rgb(0xE8, 0xB8, 0x38) };
                painter.circle_filled(Pos2::new(mx, frame_ruler.max.y - 5.0), 4.0, m_color);
            }

            // Rulers: click or drag sets the playhead to a whole frame; arrow keys step it.
            let ruler_response = ui.interact(rulers, ui.id().with("timeline_rulers"), egui::Sense::click_and_drag());
            ruler_response.widget_info(|| egui::WidgetInfo::slider(true, playhead as f64, timeline_text::PLAYHEAD));
            // A drag that started on the rulers keeps following the pointer's x after it leaves them.
            if ruler_response.clicked() || ruler_response.dragged() {
                if let Some(pointer) = ruler_response.interact_pointer_pos() {
                    commands.push(("transport.set_frame", serde_json::json!({ "frame": axis.frame_at(pointer.x) })));
                }
            }
            if ruler_response.has_focus() {
                ui.memory_mut(|m| m.set_focus_lock_filter(ruler_response.id, egui::EventFilter { horizontal_arrows: true, ..Default::default() }));
                if ui.input(|i| i.key_pressed(egui::Key::ArrowLeft)) {
                    commands.push(("transport.previous_frame", serde_json::json!({})));
                }
                if ui.input(|i| i.key_pressed(egui::Key::ArrowRight)) {
                    commands.push(("transport.next_frame", serde_json::json!({})));
                }
                painter.rect_stroke(rulers, CornerRadius::ZERO, ui.visuals().selection.stroke, egui::StrokeKind::Inside);
            }

            // Lanes: puppet presence rows, then one row per take.
            let row_step = theme::TIMELINE_ROW_HEIGHT + theme::TIMELINE_ROW_GAP;
            let row_rect = |index: usize, x0: f32, x1: f32| {
                let y = lanes.min.y + theme::TIMELINE_ROW_GAP + index as f32 * row_step;
                Rect::from_min_max(Pos2::new(x0, y), Pos2::new(x1.max(x0 + theme::TIMELINE_MIN_TAKE_WIDTH), y + theme::TIMELINE_ROW_HEIGHT))
            };
            let mut any_bar_hovered = false;
            let bars = scene
                .puppets
                .iter()
                .map(|p| (Selection::Puppet(p.id.clone()), p.name.clone(), 0, duration, theme::TIMELINE_PUPPET_BAR, timeline_text::PUPPET_KIND, None))
                .chain(timeline.takes.iter().filter(|_| takes_shown).map(|t| {
                    (Selection::Take(t.id.clone()), t.name.clone(), t.start_frame, t.end_frame, track_color(t.track), track_label(t.track), Some(t))
                }));
            let mut row = 0;
            for (target, name, start, end, fill, kind, take) in bars {
                let bar = row_rect(row, axis.x_of(start as f64), axis.x_of(end as f64));
                row += 1;
                let selected = selection == target;
                let response = ui.interact(bar, ui.id().with(("timeline_bar", &target)), egui::Sense::click());
                any_bar_hovered |= response.hovered();
                let accessible_name = timeline_text::bar_name(kind, &name);
                response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, &accessible_name));
                let fill = if selected { theme::TAKE_SELECTED } else { fill };
                painter.rect_filled(bar, CornerRadius::same(theme::TIMELINE_TAKE_RADIUS), fill);
                if selected {
                    // Selection shows as an outline and an always-visible label, not only a colour.
                    painter.rect_stroke(
                        bar,
                        CornerRadius::same(theme::TIMELINE_TAKE_RADIUS),
                        Stroke::new(theme::TIMELINE_SELECTED_OUTLINE, theme::TEXT_PRIMARY),
                        egui::StrokeKind::Outside,
                    );
                }
                if response.has_focus() {
                    painter.rect_stroke(
                        bar.expand(3.0),
                        CornerRadius::same(theme::TIMELINE_TAKE_RADIUS),
                        ui.visuals().selection.stroke,
                        egui::StrokeKind::Outside,
                    );
                }
                // The selected bar always shows its label; others only when it fits.
                let text_color = if selected { theme::TAKE_SELECTED_TEXT } else { theme::TAKE_LABEL_TEXT };
                let galley = painter.layout_no_wrap(name.clone(), egui::FontId::proportional(theme::FONT_SIZE_TAKE_LABEL), text_color);
                if selected || galley.size().x + theme::TIMELINE_LABEL_PADDING * 2.0 <= bar.width() {
                    let pos = Pos2::new(bar.min.x.max(lane_left) + theme::TIMELINE_LABEL_PADDING, bar.center().y - galley.size().y / 2.0);
                    painter.with_clip_rect(bar.intersect(painter.clip_rect())).galley(pos, galley, text_color);
                }
                // The name is always available on hover, even when the bar is too narrow to show it.
                let response = response.on_hover_text(timeline_text::bar_tooltip(&name, kind));
                if response.clicked() {
                    commands.push(match &target {
                        Selection::Puppet(id) => ("selection.select_puppet", serde_json::json!({ "puppet": id })),
                        Selection::Take(id) => ("selection.select_take", serde_json::json!({ "take": id })),
                        Selection::Layer(_) | Selection::None => ("selection.clear", serde_json::json!({})),
                    });
                }
                if response.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    commands.push(("selection.clear", serde_json::json!({})));
                }

                // A mouth-sync take has a child row of mouth shapes, highlighted with its take.
                if let Some(take) = take.filter(|t| matches!(t.payload, TakePayload::LipSync(_))) {
                    let child = row_rect(row, axis.x_of(start as f64), axis.x_of(end as f64));
                    row += 1;
                    let backdrop = if selected { theme::TIMELINE_CHILD_ROW_SELECTED } else { theme::TIMELINE_CHILD_ROW };
                    painter.rect_filled(child, CornerRadius::ZERO, backdrop);
                    for segment in timeline_view::viseme_segments(take) {
                        if segment.viseme == Viseme::Neutral {
                            continue; // silence stays a dark gap
                        }
                        let seg = Rect::from_min_max(
                            Pos2::new(axis.x_of(segment.start as f64), child.min.y + 1.0),
                            Pos2::new(axis.x_of(segment.end as f64), child.max.y - 1.0),
                        );
                        painter.rect_filled(seg.shrink2(Vec2::new(0.5, 0.0)), CornerRadius::ZERO, theme::TIMELINE_VISEME_SEGMENT);
                        let letter = timeline_text::viseme_letter(segment.viseme);
                        let galley = painter.layout_no_wrap(
                            letter.to_owned(),
                            egui::FontId::proportional(theme::FONT_SIZE_TAKE_LABEL),
                            theme::TAKE_LABEL_TEXT,
                        );
                        if galley.size().x + theme::TIMELINE_LABEL_PADDING <= seg.width() {
                            painter.galley(seg.center() - galley.size() / 2.0, galley, theme::TAKE_LABEL_TEXT);
                        }
                    }
                }
            }
            // A click on empty lane space selects nothing.
            if !any_bar_hovered && ui.rect_contains_pointer(lanes) && ui.input(|i| i.pointer.primary_clicked()) {
                commands.push(("selection.clear", serde_json::json!({})));
                self.state.properties_blank = false;
            }

            // At frame level: one stripe per frame and the current frame's column highlighted.
            if axis.px_per_frame >= theme::TIMELINE_FRAME_STRIPE_MIN_PX {
                let mut frame = first_visible_frame;
                while axis.x_of(frame as f64) <= rect.max.x {
                    if frame % 2 == 1 {
                        let column = Rect::from_x_y_ranges(axis.x_of(frame as f64)..=axis.x_of(frame as f64 + 1.0), lanes.y_range());
                        painter.rect_filled(column, CornerRadius::ZERO, theme::TIMELINE_FRAME_STRIPE);
                    }
                    frame += 1;
                }
                let current = Rect::from_x_y_ranges(axis.x_of(playhead as f64)..=axis.x_of(playhead as f64 + 1.0), lanes.y_range());
                painter.rect_filled(current, CornerRadius::ZERO, theme::TIMELINE_CURRENT_FRAME);
            }

            // Playhead: a line over rulers and lanes, with a pentagon head on the rulers.
            let playhead_x = axis.x_of(playhead as f64);
            painter.line_segment(
                [Pos2::new(playhead_x, frame_ruler.min.y), Pos2::new(playhead_x, rect.max.y)],
                Stroke::new(1.5_f32, theme::ACCENT_BLUE),
            );
            let half = theme::TIMELINE_PLAYHEAD_HEAD / 2.0;
            let top = frame_ruler.min.y;
            painter.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(playhead_x - half, top),
                    Pos2::new(playhead_x + half, top),
                    Pos2::new(playhead_x + half, top + half * 1.2),
                    Pos2::new(playhead_x, top + half * 2.0),
                    Pos2::new(playhead_x - half, top + half * 1.2),
                ],
                theme::ACCENT_BLUE,
                Stroke::NONE,
            ));
        });

        for (command, args) in commands {
            if let Err(err) = self.session.execute(command, &args) {
                self.state.status_message = Some(err.to_string());
            }
        }
    }

    fn draw_camera_mic_panel(&mut self, ui: &mut egui::Ui) {
        egui::TopBottomPanel::bottom("camera_mic_bar").exact_height(34.0).show_inside(ui, |ui| {
            egui::Frame::NONE.fill(theme::BG_HEADER).inner_margin(Margin::symmetric(8, 4)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new(egui::RichText::new("Calibrate").color(theme::TEXT_PRIMARY).size(11.5))
                                .fill(Color32::TRANSPARENT)
                                .stroke(Stroke::new(1.0_f32, theme::BORDER_PILL))
                                .corner_radius(CornerRadius::same(12)),
                        )
                        .clicked()
                    {
                        *self.pose = FacePose::neutral();
                        *self.viseme = Viseme::Neutral;
                        self.state.pose_smoother.reset();
                        self.state.walk_x = 0.0;
                        self.state.status_message = Some("Calibrated face pose and stage position to neutral.".to_owned());
                    }
                    ui.add_space(6.0);
                    let cam_color = if self.state.camera_enabled { theme::ACCENT_BLUE_TEXT } else { theme::TEXT_MUTED };
                    if ui.small_button(egui::RichText::new("📷").color(cam_color)).on_hover_text("Toggle Camera Input").clicked() {
                        self.state.camera_enabled = !self.state.camera_enabled;
                    }
                    let mic_color = if self.state.mic_enabled { theme::ACCENT_BLUE_TEXT } else { theme::TEXT_MUTED };
                    if ui
                        .small_button(egui::RichText::new("🎤").color(mic_color))
                        .on_hover_text("Toggle Live Microphone — the mouth follows your voice")
                        .clicked()
                    {
                        self.state.mic_enabled = !self.state.mic_enabled;
                        if self.state.mic_enabled && self.state.mic_source.is_none() {
                            match LiveMicSource::start() {
                                Ok(source) => {
                                    let name = source.device_name().to_owned();
                                    self.state.status_message = Some(format!("Live microphone active on {name} — the mouth follows your voice."));
                                    self.state.mic_source = Some(source);
                                }
                                Err(err) => {
                                    self.state.status_message =
                                        Some(format!("Microphone unavailable: {err}. The viseme buttons still work manually."));
                                }
                            }
                        } else if !self.state.mic_enabled {
                            // Toggling off drops the stream, which releases the hardware device, and clears any held shape.
                            self.state.mic_source = None;
                            self.state.viseme_hold.reset();
                        }
                    }
                });
            });
        });

        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::BG_APP)).show_inside(ui, |ui| {
            egui::Frame::NONE.inner_margin(Margin::same(8)).show(ui, |ui| {
                let status = match (self.state.camera_enabled, self.state.mic_enabled) {
                    (true, true) => "Live Input: Interactive Pose & Lip-Sync",
                    (true, false) => "Camera armed · Mic muted",
                    (false, true) => "Camera off · Mic armed",
                    (false, false) => "Camera & Mic off",
                };
                ui.label(egui::RichText::new(status).color(theme::TEXT_MUTED).size(11.0));
                ui.add_space(4.0);
                if self.state.camera_enabled {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Head X").color(theme::TEXT_MUTED).size(10.5));
                        ui.add(egui::Slider::new(&mut self.pose.head_offset.x, -1.0..=1.0).show_value(false));
                    });
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Head Y").color(theme::TEXT_MUTED).size(10.5));
                        ui.add(egui::Slider::new(&mut self.pose.head_offset.y, -1.0..=1.0).show_value(false));
                    });
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Gaze X").color(theme::TEXT_MUTED).size(10.5));
                        ui.add(egui::Slider::new(&mut self.pose.gaze.x, -1.0..=1.0).show_value(false));
                    });
                }
                if self.state.mic_enabled {
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        for (v, label) in [
                            (Viseme::Neutral, "—"),
                            (Viseme::Ah, "Ah"),
                            (Viseme::D, "D"),
                            (Viseme::Ee, "Ee"),
                            (Viseme::F, "F"),
                            (Viseme::L, "L"),
                            (Viseme::M, "M"),
                            (Viseme::Oh, "Oh"),
                            (Viseme::R, "R"),
                            (Viseme::S, "S"),
                            (Viseme::Uh, "Uh"),
                            (Viseme::Woo, "Woo"),
                        ] {
                            if ui.selectable_label(*self.viseme == v, egui::RichText::new(label).size(10.5)).clicked() {
                                *self.viseme = v;
                            }
                        }
                    });
                }
            });
        });
    }

    fn draw_properties_panel(&mut self, ui: &mut egui::Ui) {
        // Record and Stream follow the selection: nothing selected shows the scene;
        // a puppet, or a take (which belongs to the scene's puppet), shows the puppet view below.
        if *self.session.selection() != Selection::None {
            self.state.properties_blank = false;
        }
        if self.state.properties_blank && *self.session.selection() == Selection::None {
            return;
        }
        if self.workspace != WorkspaceKind::Rig && *self.session.selection() == Selection::None {
            if let Some(scene) = self.session.document.scenes.get(self.session.document.active_scene) {
                egui::Frame::NONE.inner_margin(Margin::same(6)).show(ui, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| selection_properties::draw_scene(ui, scene));
                });
                return;
            }
        }
        let puppet_name = self.active_puppet_name();
        egui::Frame::NONE.inner_margin(Margin::same(6)).show(ui, |ui| {
            // Puppet banner header (matches purple-tinted bar in Record/Stream)
            let banner_fill = if self.workspace == WorkspaceKind::Rig { theme::BG_HEADER } else { theme::BG_PUPPET_BANNER };
            egui::Frame::NONE.fill(banner_fill).inner_margin(Margin::symmetric(6, 4)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(format!("♟  {puppet_name}")).color(Color32::WHITE).size(12.0).strong());
                });
            });
            ui.add_space(4.0);
            search_box(ui, &mut self.state.properties_search, "Search properties...");
            ui.add_space(6.0);

            // Rig mode, or a puppet picked in the project list, shows the puppet's source properties.
            let source_view = self.workspace == WorkspaceKind::Rig || matches!(self.session.selection(), Selection::Puppet(_));
            egui::ScrollArea::vertical().show(ui, |ui| {
                if source_view {
                    theme::section(ui, "Puppet", true, |ui| {
                        ui.label(egui::RichText::new("source/starter-puppet.puppetcraft").color(theme::ACCENT_BLUE_TEXT).size(11.0));
                        ui.checkbox(&mut self.state.auto_sync_artwork, "Auto-sync with Artwork");
                    });

                    theme::section(ui, "Puppet Mesh", true, |ui| {
                        property_text_row(ui, "Mesh Shape", "Contour");
                        property_text_row(ui, "Connect Islands", "Nearest");
                    });

                    ui.add_space(4.0);
                    theme::section(ui, "Behaviors", true, |ui| {
                        self.draw_behavior_list(ui, false);
                    });
                } else {
                    theme::section(ui, "Puppet Track Behaviors", true, |ui| {
                        self.draw_behavior_list(ui, true);
                    });
                    if self.workspace == WorkspaceKind::Stream {
                        ui.add_space(6.0);
                        theme::section(ui, "Replays", true, |ui| {
                            ui.label(egui::RichText::new("No replays recorded yet.").color(theme::TEXT_MUTED).size(11.0));
                        });
                    }
                }
            });
        });
    }
}

fn track_label(track: TrackKind) -> &'static str {
    match track {
        TrackKind::Puppet => "Puppet",
        TrackKind::Dragger => "Dragger",
        TrackKind::EyeGaze => "Eye Gaze",
        TrackKind::Face => "Face",
        TrackKind::LipSync => "Lip Sync",
        TrackKind::Trigger => "Triggers",
        TrackKind::Audio => "Audio",
    }
}

fn track_color(track: TrackKind) -> Color32 {
    match track {
        TrackKind::Puppet => Color32::from_rgb(0x52, 0x5C, 0x88),
        TrackKind::Dragger => theme::TAKE_BLUE,
        TrackKind::EyeGaze | TrackKind::Face => theme::TAKE_SLATE,
        TrackKind::LipSync => theme::TAKE_OLIVE,
        TrackKind::Trigger => Color32::from_rgb(0x88, 0x52, 0x7A),
        TrackKind::Audio => theme::TAKE_TEAL,
    }
}

impl StudioTabViewer<'_> {
    /// The active puppet's behaviours. Edits from the list run as engine commands.
    fn draw_behavior_list(&mut self, ui: &mut egui::Ui, show_arm: bool) {
        let puppet = self.session.document.scenes.get(self.session.document.active_scene).and_then(|s| s.puppets.first()).cloned();
        let Some(puppet) = puppet else {
            return;
        };
        let outcome = behavior_list::draw(ui, &puppet, &mut self.state.behavior_list, show_arm);
        if let Some(status) = outcome.status {
            self.state.status_message = Some(status);
        }
        for edit in outcome.edits {
            if let Err(err) = self.session.execute(edit.command, &edit.args) {
                self.state.status_message = Some(err.to_string());
            }
        }
    }
}

/// What the stage animates for a puppet, from its behaviours: a behaviour that
/// is off (or missing) leaves its motion out.
struct StageMotion {
    drag_stretch: Option<f32>,
    walk: Option<WalkParams>,
    /// Seconds the walk cycle is shifted by its Step Phase.
    walk_phase: f32,
    breathing: Option<BreathingParams>,
    head_follow_tau: Option<f32>,
    eye_gaze_gain: Option<f32>,
    hand_drag_release: Option<f32>,
    blinker: Option<behavior::BlinkerSpec>,
}

impl StageMotion {
    fn of(puppet: Option<&Puppet>) -> Self {
        let find = |kind: BehaviorKind| puppet.and_then(|p| p.behaviors.iter().find(|b| b.kind == kind && b.enabled));
        Self {
            drag_stretch: find(BehaviorKind::HandDrag).map(behavior::drag_stretch),
            walk: find(BehaviorKind::Walk).map(behavior::walk_params),
            walk_phase: find(BehaviorKind::Walk).map_or(0.0, behavior::walk_phase_seconds),
            breathing: find(BehaviorKind::Breathing).map(behavior::breathing_params),
            head_follow_tau: find(BehaviorKind::HeadFollow).map(behavior::head_follow_tau_seconds),
            eye_gaze_gain: find(BehaviorKind::EyeGaze).map(behavior::eye_gaze_gain),
            hand_drag_release: find(BehaviorKind::HandDrag).map(behavior::hand_drag_release_seconds),
            blinker: find(BehaviorKind::Blinker).map(behavior::blinker_spec),
        }
    }
}

fn search_box(ui: &mut egui::Ui, value: &mut String, hint: &str) {
    ui.add(egui::TextEdit::singleline(value).hint_text(hint).desired_width(f32::INFINITY));
}

fn property_text_row(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(label).color(theme::TEXT_MUTED).size(11.0));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(egui::RichText::new(value).color(theme::TEXT_PRIMARY).size(11.0));
        });
    });
}

/// Size of the canvas assumed for a puppet without one (the drawn starter puppet).
const DEFAULT_CANVAS: f32 = 512.0;

/// The rig layer tree. Rows keep their visibility and independence toggles;
/// the selected row is highlighted, the names on the path to it are tinted,
/// and a click on a name asks for that layer to be selected.
struct LayerTree<'a> {
    selected: Option<&'a str>,
    ancestors: &'a [String],
    collapsed: &'a mut BTreeSet<String>,
    /// While searching, the layers to show (matches and their ancestors), all open.
    keep: Option<&'a BTreeSet<String>>,
    /// Layers whose visibility a swap set decides: their eye cell stays empty.
    swap_members: &'a BTreeSet<String>,
    /// Scroll the selected row into view this frame.
    reveal: bool,
    /// Give this row keyboard focus this frame (after an Up/Down move).
    focus: Option<String>,
    clicked: Option<String>,
    /// Up (-1) or Down (+1) pressed on a focused row.
    moved: Option<isize>,
}

impl LayerTree<'_> {
    fn draw(&mut self, ui: &mut egui::Ui, layer: &mut PuppetLayer, depth: usize) {
        if self.keep.is_some_and(|keep| !keep.contains(&layer.id)) {
            return;
        }
        let is_selected = self.selected == Some(layer.id.as_str());
        let on_path = self.ancestors.contains(&layer.id);
        let has_children = !layer.children.is_empty();
        let mut expanded = self.keep.is_some() || !self.collapsed.contains(&layer.id);
        let row = egui::Frame::NONE.fill(if is_selected { theme::BG_ROW_SELECTED } else { Color32::TRANSPARENT }).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add_space(depth as f32 * theme::LAYER_TREE_INDENT);
                if self.swap_members.contains(&layer.id) {
                    // The swap set shows one member at a time, so the layer has no eye of its own.
                    ui.add_space(theme::LAYER_TREE_EYE_CELL);
                } else {
                    let eye = if layer.visible { "👁" } else { "·" };
                    let eye_color = if layer.visible { theme::TEXT_PRIMARY } else { theme::TEXT_DISABLED };
                    let eye_button = ui.add_sized(
                        egui::vec2(theme::LAYER_TREE_EYE_CELL, theme::LAYER_TREE_EYE_CELL),
                        egui::Button::new(egui::RichText::new(eye).color(eye_color).size(11.0)).small(),
                    );
                    if eye_button.on_hover_text("Toggle Visibility").clicked() {
                        layer.visible = !layer.visible;
                    }
                }
                let crown_color = if layer.independent { theme::ACCENT_BLUE_TEXT } else { theme::TEXT_DISABLED };
                if ui.small_button(egui::RichText::new("♛").color(crown_color).size(10.5)).on_hover_text("Toggle Independence").clicked() {
                    layer.independent = !layer.independent;
                }
                if has_children {
                    let chevron = ui.small_button(if expanded { "⏷" } else { "⏵" }).on_hover_text(if expanded { "Collapse" } else { "Expand" });
                    ui.ctx().accesskit_node_builder(chevron.id, |node| node.set_expanded(expanded));
                    if chevron.clicked() {
                        expanded = !expanded;
                        self.set_collapsed(&layer.id, !expanded);
                    }
                } else {
                    ui.add_space(theme::LAYER_TREE_INDENT);
                }
                // Selected and on-the-path names are accent; the selected row also has a background.
                let name_color = if is_selected || on_path { theme::ACCENT_BLUE_TEXT } else { theme::TEXT_PRIMARY };
                let name = ui
                    .add(
                        egui::Button::new(egui::RichText::new(&layer.name).color(name_color).size(11.5))
                            .selected(is_selected)
                            .frame(false)
                            .truncate(),
                    )
                    .on_hover_text(&layer.name);
                if has_children {
                    ui.ctx().accesskit_node_builder(name.id, |node| node.set_expanded(expanded));
                }
                if self.focus.as_deref() == Some(layer.id.as_str()) {
                    name.request_focus();
                }
                if name.clicked() {
                    self.clicked = Some(layer.id.clone());
                }
                if name.has_focus() {
                    // Arrow keys belong to the tree while a row has focus.
                    ui.memory_mut(|m| {
                        m.set_focus_lock_filter(name.id, egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() })
                    });
                    let (up, down, left, right) = ui.input(|i| {
                        (
                            i.key_pressed(egui::Key::ArrowUp),
                            i.key_pressed(egui::Key::ArrowDown),
                            i.key_pressed(egui::Key::ArrowLeft),
                            i.key_pressed(egui::Key::ArrowRight),
                        )
                    });
                    if up {
                        self.moved = Some(-1);
                    } else if down {
                        self.moved = Some(1);
                    } else if has_children && right && !expanded {
                        expanded = true;
                        self.set_collapsed(&layer.id, false);
                    } else if has_children && left && expanded {
                        expanded = false;
                        self.set_collapsed(&layer.id, true);
                    }
                }
            });
        });
        if is_selected && self.reveal {
            row.response.scroll_to_me(Some(egui::Align::Center));
        }
        if expanded {
            for child in &mut layer.children {
                self.draw(ui, child, depth + 1);
            }
        }
    }

    /// Collapsing while searching changes the saved state, which shows again once the search is cleared.
    fn set_collapsed(&mut self, id: &str, collapsed: bool) {
        if collapsed {
            self.collapsed.insert(id.to_owned());
        } else {
            self.collapsed.remove(id);
        }
    }
}

fn find_layer<'a>(layer: &'a PuppetLayer, id: &str) -> Option<&'a PuppetLayer> {
    if layer.id == id {
        return Some(layer);
    }
    layer.children.iter().find_map(|child| find_layer(child, id))
}

fn find_layer_mut<'a>(layer: &'a mut PuppetLayer, id: &str) -> Option<&'a mut PuppetLayer> {
    if layer.id == id {
        return Some(layer);
    }
    for child in &mut layer.children {
        if let Some(found) = find_layer_mut(child, id) {
            return Some(found);
        }
    }
    None
}

fn has_any_pixels(layer: &PuppetLayer) -> bool {
    layer.pixels.is_some() || layer.children.iter().any(has_any_pixels)
}

struct RasterContext<'a> {
    ctx: &'a egui::Context,
    painter: &'a egui::Painter,
    origin: Pos2,
    scale: f32,
    swap_sets: &'a [puppetcraft_rig::SwapSet],
    pose: &'a FacePose,
    triggers: &'a TriggerRuntime,
    textures: &'a mut HashMap<String, TextureHandle>,
}

fn draw_raster_puppet(
    ctx: &egui::Context,
    painter: &egui::Painter,
    target_rect: Rect,
    puppet: &Puppet,
    pose: &FacePose,
    triggers: &TriggerRuntime,
    textures: &mut HashMap<String, TextureHandle>,
) {
    let canvas = puppet.canvas_size.unwrap_or(GeomVec2::new(512.0, 512.0));
    let scale = (target_rect.width() / canvas.x.max(1.0)).min(target_rect.height() / canvas.y.max(1.0)) * 0.9;
    let draw_w = canvas.x * scale;
    let draw_h = canvas.y * scale;
    let origin = Pos2::new(target_rect.center().x - draw_w * 0.5, target_rect.center().y - draw_h * 0.5);
    let mut rctx = RasterContext { ctx, painter, origin, scale, swap_sets: &puppet.swap_sets, pose, triggers, textures };
    draw_raster_puppet_at(&mut rctx, &puppet.root);
}

/// Draws a raster puppet with canvas (0, 0) at `rctx.origin` and `rctx.scale` screen pixels per canvas pixel.
fn draw_raster_puppet_at(rctx: &mut RasterContext<'_>, root: &PuppetLayer) {
    draw_raster_layer(rctx, root);
}

fn draw_raster_layer(rctx: &mut RasterContext<'_>, layer: &PuppetLayer) {
    let visible = rctx.triggers.resolve_layer_visibility(rctx.swap_sets, &layer.id, layer.visible);
    if !visible || layer.opacity <= 0.0 {
        return;
    }
    if let Some(ref pix) = layer.pixels {
        let key = format!("{}-{}x{}", layer.id, pix.width, pix.height);
        let handle = rctx.textures.entry(key.clone()).or_insert_with(|| {
            let img = ColorImage::from_rgba_unmultiplied([pix.width as usize, pix.height as usize], &pix.rgba);
            rctx.ctx.load_texture(key, img, TextureOptions::LINEAR)
        });
        let bounds =
            layer.bounds.unwrap_or(puppetcraft_geom::Rect::from_min_size(GeomVec2::ZERO, GeomVec2::new(pix.width as f32, pix.height as f32)));
        let dx = if layer.tags.contains(&PartTag::Head) { rctx.pose.head_offset.x * 24.0 } else { 0.0 };
        let dy = if layer.tags.contains(&PartTag::Head) { rctx.pose.head_offset.y * 24.0 } else { 0.0 };
        let min = Pos2::new(rctx.origin.x + bounds.min.x * rctx.scale + dx, rctx.origin.y + bounds.min.y * rctx.scale + dy);
        let max = Pos2::new(rctx.origin.x + bounds.max.x * rctx.scale + dx, rctx.origin.y + bounds.max.y * rctx.scale + dy);
        let alpha = (layer.opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        rctx.painter.image(handle.id(), Rect::from_min_max(min, max), uv, Color32::from_rgba_unmultiplied(255, 255, 255, alpha));
    }
    for child in &layer.children {
        draw_raster_layer(rctx, child);
    }
}

fn draw_checkerboard(painter: &egui::Painter, rect: Rect) {
    let cell = 12.0;
    let light = Color32::from_rgb(0x4A, 0x4A, 0x4E);
    let dark = Color32::from_rgb(0x3C, 0x3C, 0x40);
    let cols = (rect.width() / cell).ceil() as usize;
    let rows = (rect.height() / cell).ceil() as usize;
    for r in 0..rows {
        for c in 0..cols {
            let color = if (r + c) % 2 == 0 { light } else { dark };
            let min = Pos2::new(rect.min.x + c as f32 * cell, rect.min.y + r as f32 * cell);
            painter.rect_filled(Rect::from_min_size(min, Vec2::splat(cell)), CornerRadius::ZERO, color);
        }
    }
}

struct PuppetDrawParams<'a> {
    center: Pos2,
    scale: f32,
    pose: &'a FacePose,
    viseme: Viseme,
    /// Mouth opening multiplier from the puppet's Mouth Sync jaw-scale parameter.
    jaw_scale: f32,
    dragger: Option<GeomVec2>,
    stretchiness: f32,
    /// Where a released drag was let go (puppet-centre relative) while its ease-back runs.
    release_from: Option<GeomVec2>,
    /// Smoothstep progress 0..=1 of that ease-back; 1 means "not easing".
    release_blend: f32,
    time_sec: f32,
    walk_dir: f32,
    walk_time: f32,
    walk: WalkParams,
    /// `None` when breathing is off.
    breathing: Option<BreathingParams>,
}

/// The drawn mouth's opening multiplier for a puppet: its Mouth Sync jaw scale when the behaviour is present and enabled, otherwise neutral.
fn mouth_jaw_scale_for(puppet: &Puppet) -> f32 {
    puppet.behaviors.iter().find(|b| b.kind == BehaviorKind::MouthSync && b.enabled).map(behavior::mouth_jaw_scale).unwrap_or(1.0)
}

fn draw_clean_room_puppet(painter: &egui::Painter, p: &PuppetDrawParams<'_>) {
    let center = p.center;
    let scale = p.scale;
    let pose = p.pose;
    let viseme = p.viseme;
    let (breath_scale, breath_dy) = p.breathing.map_or((1.0, 0.0), |breathing| breathing.sample(p.time_sec));
    let walk = sample_walk_cycle(p.walk_time, p.walk_dir, p.walk);
    let head_center = Pos2::new(center.x + pose.head_offset.x * 20.0, center.y - scale * 0.32 + pose.head_offset.y * 20.0 + breath_dy * 0.5);
    let torso_rect = Rect::from_center_size(
        Pos2::new(center.x, center.y + scale * 0.45 + breath_dy),
        Vec2::new(scale * 0.9 * breath_scale, scale * 0.95 * breath_scale),
    );

    // Articulated walk-cycle legs
    let leg_len = scale * 0.55;
    let leg_stroke = Stroke::new((scale * 0.14).max(5.0), Color32::from_rgb(0x2E, 0x5B, 0xA8));
    let hip_y = torso_rect.max.y - 4.0;
    for (hip_x, angle) in [(torso_rect.center().x - scale * 0.2, walk.left_leg_rad), (torso_rect.center().x + scale * 0.2, walk.right_leg_rad)] {
        let foot = Pos2::new(hip_x + angle.sin() * leg_len, hip_y + angle.cos() * leg_len);
        painter.line_segment([Pos2::new(hip_x, hip_y), foot], leg_stroke);
    }

    // Articulated 2-bone IK arm driven by stage Dragger
    let shoulder = GeomVec2::new(torso_rect.max.x - 4.0, torso_rect.min.y + scale * 0.14);
    let rest_target = GeomVec2::new(shoulder.x + scale * 0.45, shoulder.y + scale * 0.55);
    // A release ease blends from where the limb was let go back to that resting target.
    let target = match p.release_from {
        Some(from_rel) => {
            let from_abs = GeomVec2::new(center.x + from_rel.x, center.y + from_rel.y);
            from_abs.scale(1.0 - p.release_blend) + rest_target.scale(p.release_blend)
        }
        None => match p.dragger {
            Some(rel) => GeomVec2::new(center.x + rel.x, center.y + rel.y),
            None => rest_target,
        },
    };
    let ik = solve_two_bone_ik(shoulder, target, scale * 0.42, scale * 0.4, 1.0, p.stretchiness);
    let arm_stroke = Stroke::new((scale * 0.12).max(4.0), Color32::from_rgb(0x74, 0xB8, 0x44));
    painter.line_segment([Pos2::new(shoulder.x, shoulder.y), Pos2::new(ik.joint.x, ik.joint.y)], arm_stroke);
    painter.line_segment([Pos2::new(ik.joint.x, ik.joint.y), Pos2::new(ik.end.x, ik.end.y)], arm_stroke);
    painter.circle_filled(Pos2::new(ik.end.x, ik.end.y), (scale * 0.08).max(4.0), Color32::from_rgb(0x9A, 0x5B, 0x36));

    // Torso
    painter.rect_filled(torso_rect, CornerRadius::same(18), Color32::from_rgb(0x74, 0xB8, 0x44));
    painter.rect_stroke(torso_rect, CornerRadius::same(18), Stroke::new(2.0_f32, Color32::from_rgb(0x1E, 0x24, 0x1A)), egui::StrokeKind::Inside);

    // Head
    let head_r = scale * 0.44;
    painter.circle_filled(head_center, head_r, Color32::from_rgb(0x9A, 0x5B, 0x36));
    painter.circle_stroke(head_center, head_r, Stroke::new(2.0_f32, Color32::from_rgb(0x2B, 0x19, 0x10)));

    // Eyes: tracked blink lids, a head-tilt shear and brows that follow brow raise — kept in
    // step with the oracle renderer's primitive face. Sides are viewer-relative.
    let eye_y = head_center.y - head_r * 0.1;
    let eye_dx = head_r * 0.34;
    let eye_r = head_r * 0.2;
    let tilt_dy = pose.head_tilt_rad.sin() * eye_dx;
    let brow_lift = pose.brow_raise.clamp(-1.0, 1.0) * eye_r * 0.5;
    for (side, open) in [(-1.0_f32, pose.left_eye_open), (1.0_f32, pose.right_eye_open)] {
        let eye_pos = Pos2::new(head_center.x + side * eye_dx, eye_y - side * tilt_dy);
        painter.circle_filled(eye_pos, eye_r, Color32::WHITE);
        painter.circle_filled(
            Pos2::new(eye_pos.x + pose.gaze.x * 4.0, eye_pos.y + pose.gaze.y * 4.0),
            eye_r * 0.48,
            Color32::from_rgb(0x20, 0x16, 0x12),
        );
        let lid_h = (1.0 - open.clamp(0.0, 1.0)) * 2.0 * eye_r;
        if lid_h > 0.5 {
            painter.rect_filled(
                Rect::from_min_size(Pos2::new(eye_pos.x - eye_r, eye_pos.y - eye_r), Vec2::new(eye_r * 2.0, lid_h)),
                CornerRadius::ZERO,
                Color32::from_rgb(0x9A, 0x5B, 0x36),
            );
        }
        let brow_rect = Rect::from_center_size(Pos2::new(eye_pos.x, eye_pos.y - eye_r * 1.4 - brow_lift), Vec2::new(eye_r * 1.6, 3.0));
        painter.rect_filled(brow_rect, CornerRadius::same(1), Color32::from_rgb(0x3C, 0x28, 0x1E));
    }

    // Mouth based on viseme, stretched by the puppet's jaw-scale parameter; the oracle renderer keeps this ratio in step.
    let base_h = match viseme {
        Viseme::Neutral => 3.0,
        Viseme::M => 4.0,
        Viseme::F => 5.5,
        Viseme::S => 6.5,
        Viseme::Woo => 7.5,
        Viseme::R => 8.0,
        Viseme::L => 8.5,
        Viseme::D => 9.5,
        Viseme::Uh => 10.5,
        Viseme::Ee => 11.5,
        Viseme::Oh => 13.0,
        Viseme::Ah => 14.0,
    };
    let mouth_h = (base_h * p.jaw_scale).max(1.0);
    let mouth_rect = Rect::from_center_size(Pos2::new(head_center.x, head_center.y + head_r * 0.42), Vec2::new(head_r * 0.42, mouth_h));
    painter.rect_filled(mouth_rect, CornerRadius::same(4), Color32::from_rgb(0xB8, 0x4A, 0x52));
}

fn pose_converged(a: &FacePose, b: &FacePose) -> bool {
    const EPS: f32 = 1e-4;
    (a.head_offset.x - b.head_offset.x).abs() <= EPS
        && (a.head_offset.y - b.head_offset.y).abs() <= EPS
        && (a.head_tilt_rad - b.head_tilt_rad).abs() <= EPS
        && (a.left_eye_open - b.left_eye_open).abs() <= EPS
        && (a.right_eye_open - b.right_eye_open).abs() <= EPS
        && (a.gaze.x - b.gaze.x).abs() <= EPS
        && (a.gaze.y - b.gaze.y).abs() <= EPS
        && (a.brow_raise - b.brow_raise).abs() <= EPS
}
