use eframe::egui::{self, Color32, Margin, Pos2, Stroke};
use egui_dock::DockArea;
use puppetcraft_capture::FacePose;
use puppetcraft_engine::Session;
use puppetcraft_lipsync::Viseme;
use puppetcraft_rig::Puppet;

use crate::home::{self, HomeAction};
use crate::menu::{self, MenuAction, MenuSettings};
use crate::panels::{PanelState, StudioTabViewer};
use crate::theme;
use crate::workspace::{WorkspaceKind, WorkspaceManager};

pub const RELEASE_STAGE: &str = "early alpha";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PathDialogKind {
    OpenProject,
    SaveProject,
    ImportPuppet,
    ComputeLipSync,
    TakeSnapshot,
}

impl PathDialogKind {
    const fn title(self) -> &'static str {
        match self {
            Self::OpenProject => "Open PuppetCraft Project (.puppetcraft)",
            Self::SaveProject => "Save PuppetCraft Project (.puppetcraft)",
            Self::ImportPuppet => "Import Layered Artwork (.psd / .svg)",
            Self::ComputeLipSync => "Compute Lip Sync from Audio (.wav / .aiff)",
            Self::TakeSnapshot => "Save Scene Snapshot (.png)",
        }
    }

    const fn command_id(self) -> &'static str {
        match self {
            Self::OpenProject => "doc.open",
            Self::SaveProject => "doc.save",
            Self::ImportPuppet => "puppet.import",
            Self::ComputeLipSync => "lipsync.compute",
            Self::TakeSnapshot => "scene.snapshot",
        }
    }
}

pub struct PuppetCraftApp {
    session: Session,
    pose: FacePose,
    viseme: Viseme,
    workspaces: WorkspaceManager,
    menu_settings: MenuSettings,
    panel_state: PanelState,
    path_dialog: Option<(PathDialogKind, String)>,
    show_about: bool,
    theme_applied: bool,
}

impl Default for PuppetCraftApp {
    fn default() -> Self {
        Self {
            session: Session::default(),
            pose: FacePose::neutral(),
            viseme: Viseme::Neutral,
            workspaces: WorkspaceManager::default(),
            menu_settings: MenuSettings::default(),
            panel_state: PanelState::default(),
            path_dialog: None,
            show_about: false,
            theme_applied: false,
        }
    }
}

impl PuppetCraftApp {
    fn handle_menu_actions(&mut self, ctx: &egui::Context, actions: Vec<MenuAction>) {
        for action in actions {
            match action {
                MenuAction::NewProject => {
                    let _ = self.session.execute("doc.new", &serde_json::json!({}));
                    self.panel_state.status_message = Some("Created a fresh starter project.".to_owned());
                }
                MenuAction::OpenProjectDialog => {
                    self.path_dialog = Some((PathDialogKind::OpenProject, "project.puppetcraft".to_owned()));
                }
                MenuAction::SaveProjectDialog => {
                    self.path_dialog = Some((PathDialogKind::SaveProject, "project.puppetcraft".to_owned()));
                }
                MenuAction::ImportPuppetDialog => {
                    self.path_dialog = Some((PathDialogKind::ImportPuppet, "puppet.psd".to_owned()));
                }
                MenuAction::ComputeLipSyncDialog => {
                    self.path_dialog = Some((PathDialogKind::ComputeLipSync, "voice.wav".to_owned()));
                }
                MenuAction::NewScene => {
                    if let Ok(res) = self.session.execute("scene.new", &serde_json::json!({})) {
                        let name = res.get("name").and_then(serde_json::Value::as_str).unwrap_or("New Scene");
                        self.panel_state.status_message = Some(format!("Created scene \"{name}\"."));
                    }
                }
                MenuAction::TakeSnapshotDialog => {
                    self.path_dialog = Some((PathDialogKind::TakeSnapshot, "snapshot.png".to_owned()));
                }
                MenuAction::AddMarker { stop } => {
                    let frame = self.panel_state.playhead_frame as u64;
                    let _ = self.session.execute("timeline.add_marker", &serde_json::json!({ "frame": frame, "stop": stop }));
                    self.panel_state.status_message = Some(format!("Added {} marker at frame {frame}.", if stop { "stop" } else { "timeline" }));
                }
                MenuAction::WorkArea(wa_action) => {
                    let frame = self.panel_state.playhead_frame as u64;
                    let _ = self.session.execute("timeline.work_area", &serde_json::json!({ "action": wa_action, "frame": frame }));
                }
                MenuAction::Undo => {
                    let _ = self.session.execute("edit.undo", &serde_json::json!({}));
                }
                MenuAction::Redo => {
                    let _ = self.session.execute("edit.redo", &serde_json::json!({}));
                }
                MenuAction::SwitchWorkspace(kind) => {
                    self.workspaces.active = kind;
                }
                MenuAction::ResetWorkspace => {
                    self.workspaces.reset_active();
                    self.panel_state.status_message = Some(format!("Reset \"{}\" workspace layout.", self.workspaces.active.label()));
                }
                MenuAction::TogglePanel(panel) => {
                    self.workspaces.toggle_panel(panel);
                }
                MenuAction::ShowAbout => {
                    self.show_about = true;
                }
                MenuAction::Exit => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                MenuAction::Stub(name) => {
                    self.panel_state.status_message = Some(format!("\"{name}\" is not yet implemented."));
                }
            }
        }
    }

    fn handle_home_actions(&mut self, actions: Vec<HomeAction>) {
        for action in actions {
            match action {
                HomeAction::NewProject => {
                    let _ = self.session.execute("doc.new", &serde_json::json!({}));
                    self.workspaces.active = WorkspaceKind::Record;
                }
                HomeAction::OpenProject => {
                    self.panel_state.status_message = Some("Open Project is not yet implemented.".to_owned());
                }
                HomeAction::LoadStarterPuppet(name) => {
                    if let Some(scene) = self.session.document.scenes.get_mut(self.session.document.active_scene) {
                        scene.puppets = vec![Puppet::starter(name)];
                        scene.name = format!("Scene - {name}");
                    }
                    let _ = self.session.execute("doc.rename", &serde_json::json!({ "title": name }));
                    self.workspaces.active = WorkspaceKind::Rig;
                }
                HomeAction::SwitchToRig => {
                    self.workspaces.active = WorkspaceKind::Rig;
                }
                HomeAction::Stub(name) => {
                    self.panel_state.status_message = Some(format!("\"{name}\" is not yet implemented."));
                }
            }
        }
    }

    fn draw_workspace_header(&mut self, ui: &mut egui::Ui, actions: &mut Vec<MenuAction>) {
        egui::Frame::NONE.fill(theme::BG_HEADER).inner_margin(Margin::symmetric(12, 6)).show(ui, |ui| {
            ui.horizontal(|ui| {
                // Left: Home icon + Rig / Record / Stream workspace tabs
                for (kind, label) in
                    [(WorkspaceKind::Home, "⌂"), (WorkspaceKind::Rig, "Rig"), (WorkspaceKind::Record, "Record"), (WorkspaceKind::Stream, "Stream")]
                {
                    let active = self.workspaces.active == kind;
                    let text_color = if active { Color32::WHITE } else { theme::TEXT_MUTED };
                    let size = if kind == WorkspaceKind::Home { 16.0 } else { 13.0 };
                    let resp = ui.add(egui::Label::new(egui::RichText::new(label).color(text_color).size(size)).sense(egui::Sense::click()));
                    if active {
                        let y = resp.rect.max.y + 4.0;
                        ui.painter().line_segment(
                            [Pos2::new(resp.rect.min.x - 2.0, y), Pos2::new(resp.rect.max.x + 2.0, y)],
                            Stroke::new(2.0_f32, Color32::WHITE),
                        );
                    }
                    if resp.clicked() {
                        actions.push(MenuAction::SwitchWorkspace(kind));
                    }
                    ui.add_space(12.0);
                }

                // Center: Active project title
                ui.with_layout(egui::Layout::centered_and_justified(egui::Direction::LeftToRight), |ui| {
                    ui.label(egui::RichText::new(&self.session.document.title).color(theme::TEXT_MUTED).size(12.5));
                });

                // Right: Mode badge + quick actions
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("⇪").on_hover_text("Export (not yet implemented)").clicked() {
                        actions.push(MenuAction::Stub("Export"));
                    }
                    if ui.small_button("↪").on_hover_text("Redo").clicked() {
                        actions.push(MenuAction::Redo);
                    }
                    if ui.small_button("↩").on_hover_text("Undo").clicked() {
                        actions.push(MenuAction::Undo);
                    }
                    ui.label(egui::RichText::new("STUDIO").color(theme::TEXT_MUTED).size(10.5).strong());
                });
            });
        });
    }
}

impl eframe::App for PuppetCraftApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.theme_applied {
            theme::apply_studio_theme(ctx);
            self.theme_applied = true;
        }

        if !ctx.wants_keyboard_input() {
            if let Some(scene) = self.session.document.scenes.get(self.session.document.active_scene) {
                if let Some(puppet) = scene.puppets.first() {
                    let swap_sets = &puppet.swap_sets;
                    ctx.input(|input| {
                        for event in &input.events {
                            if let egui::Event::Key { key, pressed, repeat: false, .. } = event {
                                let name = key.name();
                                if *pressed {
                                    self.panel_state.trigger_runtime.press_key(swap_sets, name);
                                } else {
                                    self.panel_state.trigger_runtime.release_key(swap_sets, name);
                                }
                            }
                        }
                    });
                }
            }
        }

        if self.panel_state.playing {
            let dt = ctx.input(|i| i.stable_dt).clamp(0.0, 0.1);
            if let Some(scene) = self.session.document.scenes.get(self.session.document.active_scene) {
                let prev_frame = self.panel_state.playhead_frame as u64;
                self.panel_state.playhead_frame += dt * scene.fps;
                let max_frame =
                    if scene.timeline.work_area.enabled { scene.timeline.work_area.end_frame } else { scene.timeline.duration_frames }.max(1) as f32;
                let min_frame = if scene.timeline.work_area.enabled { scene.timeline.work_area.start_frame as f32 } else { 0.0 };
                if self.panel_state.playhead_frame >= max_frame {
                    self.panel_state.playhead_frame = min_frame;
                }
                let next_frame = self.panel_state.playhead_frame as u64;
                if self.panel_state.recording && next_frame != prev_frame {
                    let local_frame = next_frame.saturating_sub(self.panel_state.record_start_frame);
                    self.panel_state.recorded_face_keys.push((local_frame, self.pose));
                }
                if next_frame != prev_frame && scene.timeline.has_stop_marker_at(next_frame) {
                    self.panel_state.playing = false;
                }
            }
            ctx.request_repaint();
        }

        let mut menu_actions = Vec::new();
        let open_panels = self.workspaces.open_panels();

        egui::TopBottomPanel::top("top_menu_bar").frame(egui::Frame::NONE.fill(theme::BG_SUBHEADER).inner_margin(Margin::symmetric(6, 2))).show(
            ctx,
            |ui| {
                menu::draw_menu_bar(ui, self.workspaces.active, &open_panels, &mut self.menu_settings, &mut menu_actions);
            },
        );

        if self.menu_settings.show_workspaces_bar {
            egui::TopBottomPanel::top("workspace_header_bar").frame(egui::Frame::NONE.fill(theme::BG_HEADER)).show(ctx, |ui| {
                self.draw_workspace_header(ui, &mut menu_actions);
            });
        }

        if let Some(msg) = self.panel_state.status_message.clone() {
            egui::TopBottomPanel::bottom("status_bar").frame(egui::Frame::NONE.fill(theme::BG_HEADER).inner_margin(Margin::symmetric(10, 3))).show(
                ctx,
                |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(msg).color(theme::TEXT_MUTED).size(11.0));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("✕").clicked() {
                                self.panel_state.status_message = None;
                            }
                        });
                    });
                },
            );
        }

        self.handle_menu_actions(ctx, menu_actions);

        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::BG_APP)).show(ctx, |ui| {
            if self.workspaces.active == WorkspaceKind::Home {
                let mut home_actions = Vec::new();
                home::draw_home_screen(ui, &self.session.document.title, &mut home_actions);
                self.handle_home_actions(home_actions);
            } else {
                let workspace = self.workspaces.active;
                let dock_style = theme::dock_style(ui.style());
                if let Some(dock_state) = self.workspaces.active_dock_mut() {
                    let mut viewer = StudioTabViewer {
                        workspace,
                        session: &mut self.session,
                        pose: &self.pose,
                        viseme: self.viseme,
                        state: &mut self.panel_state,
                    };
                    DockArea::new(dock_state).style(dock_style).show_inside(ui, &mut viewer);
                }
            }
        });

        if let Some((kind, mut path)) = self.path_dialog.take() {
            let mut keep_open = true;
            egui::Window::new(kind.title()).collapsible(false).resizable(false).show(ctx, |ui| {
                ui.label("File path:");
                ui.add(egui::TextEdit::singleline(&mut path).desired_width(340.0));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Run").clicked() {
                        let frame = self.panel_state.playhead_frame as u64;
                        let args = serde_json::json!({ "path": path, "frame": frame });
                        match self.session.execute(kind.command_id(), &args) {
                            Ok(_) => {
                                self.panel_state.status_message = Some(format!("Completed {} ({path}).", kind.command_id()));
                                keep_open = false;
                            }
                            Err(err) => {
                                self.panel_state.status_message = Some(format!("{} failed: {err}", kind.command_id()));
                            }
                        }
                    }
                    if ui.button("Cancel").clicked() {
                        keep_open = false;
                    }
                });
            });
            if keep_open {
                self.path_dialog = Some((kind, path));
            }
        }

        if self.show_about {
            egui::Window::new("About PuppetCraft").collapsible(false).resizable(false).show(ctx, |ui| {
                ui.heading(format!("PuppetCraft v{} ({RELEASE_STAGE})", env!("CARGO_PKG_VERSION")));
                ui.add_space(4.0);
                ui.label("Lightweight, clean-room 2D character animation studio in 100% pure Rust.");
                ui.label("Dual-licensed under MIT OR Apache-2.0.");
                ui.add_space(8.0);
                if ui.button("Close").clicked() {
                    self.show_about = false;
                }
            });
        }
    }
}
