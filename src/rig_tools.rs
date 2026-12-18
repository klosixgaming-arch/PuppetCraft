use eframe::egui::{self, Color32, Pos2, Sense, Stroke, Vec2 as EguiVec2};
use puppetcraft_engine::Session;
use puppetcraft_geom::{Mesh2D, Rect as GeomRect, Vec2};
use puppetcraft_rig::{DiagnosticSeverity, PinControl, deform_mesh_with_pins, validate_puppet};

use crate::theme;

#[derive(Debug)]
pub struct RigToolsPanel {
    pub open: bool,
    pub show_wireframe: bool,
    pub pins: Vec<PinControl>,
    pub dragging_pin: Option<usize>,
    pub place_fixed: bool,
}

impl Default for RigToolsPanel {
    fn default() -> Self {
        Self {
            open: false,
            show_wireframe: true,
            pins: vec![
                PinControl { rest_pos: Vec2::new(60.0, 40.0), target_pos: Vec2::new(60.0, 40.0), fixed: true },
                PinControl { rest_pos: Vec2::new(180.0, 120.0), target_pos: Vec2::new(200.0, 105.0), fixed: false },
            ],
            dragging_pin: None,
            place_fixed: false,
        }
    }
}

impl RigToolsPanel {
    pub fn show(&mut self, ctx: &egui::Context, session: &Session) {
        if !self.open {
            return;
        }
        let mut still_open = self.open;
        egui::Window::new("Rig Mesh & Diagnostics").open(&mut still_open).collapsible(true).resizable(true).default_width(360.0).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.show_wireframe, "Wireframe");
                ui.checkbox(&mut self.place_fixed, "Place Fixed Pin");
                if ui.button("Reset Pins").clicked() {
                    for p in &mut self.pins {
                        p.target_pos = p.rest_pos;
                    }
                }
            });
            ui.add_space(4.0);

            let (rect, resp) = ui.allocate_exact_size(EguiVec2::new(300.0, 170.0), Sense::click_and_drag());
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, 4.0, Color32::from_rgb(0x18, 0x18, 0x1C));

            let bounds = GeomRect { min: Vec2::new(20.0, 20.0), max: Vec2::new(280.0, 150.0) };
            let rest_mesh = Mesh2D::grid(bounds, 6, 4);
            let warped = deform_mesh_with_pins(&rest_mesh, &self.pins, 2.0);

            if self.show_wireframe {
                let wire = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(100, 170, 255, 130));
                for tri in &warped.triangles {
                    let p0 = rect.min + EguiVec2::new(warped.vertices[tri[0]].x, warped.vertices[tri[0]].y);
                    let p1 = rect.min + EguiVec2::new(warped.vertices[tri[1]].x, warped.vertices[tri[1]].y);
                    let p2 = rect.min + EguiVec2::new(warped.vertices[tri[2]].x, warped.vertices[tri[2]].y);
                    painter.line_segment([p0, p1], wire);
                    painter.line_segment([p1, p2], wire);
                    painter.line_segment([p2, p0], wire);
                }
            }

            if let Some(pointer) = resp.interact_pointer_pos() {
                let local = Vec2::new((pointer.x - rect.min.x).clamp(0.0, rect.width()), (pointer.y - rect.min.y).clamp(0.0, rect.height()));
                if resp.drag_started() {
                    self.dragging_pin = self.pins.iter().position(|p| (p.target_pos - local).length() < 12.0);
                }
                if resp.dragged() {
                    if let Some(idx) = self.dragging_pin {
                        if let Some(pin) = self.pins.get_mut(idx) {
                            if !pin.fixed {
                                pin.target_pos = local;
                            }
                        }
                    }
                }
                if resp.drag_stopped() {
                    self.dragging_pin = None;
                }
                if resp.clicked() && self.pins.iter().all(|p| (p.target_pos - local).length() >= 12.0) {
                    self.pins.push(PinControl { rest_pos: local, target_pos: local, fixed: self.place_fixed });
                }
            }

            for pin in &self.pins {
                let pos = Pos2::new(rect.min.x + pin.target_pos.x, rect.min.y + pin.target_pos.y);
                let col = if pin.fixed { Color32::from_rgb(0xFF, 0xB8, 0x3D) } else { theme::ACCENT_BLUE };
                painter.circle_filled(pos, 5.5_f32, col);
                painter.circle_stroke(pos, 5.5_f32, Stroke::new(1.0_f32, Color32::WHITE));
            }

            ui.separator();
            ui.label(egui::RichText::new("Rigging Issues (puppet.validate)").strong());
            egui::ScrollArea::vertical().max_height(140.0).show(ui, |ui| {
                let mut total = 0_usize;
                if let Some(scene) = session.document.scenes.get(session.document.active_scene) {
                    for puppet in &scene.puppets {
                        for d in validate_puppet(puppet) {
                            total += 1;
                            let color = match d.severity {
                                DiagnosticSeverity::Error => Color32::from_rgb(0xF0, 0x5A, 0x5A),
                                DiagnosticSeverity::Warning => Color32::from_rgb(0xF0, 0xB4, 0x4C),
                                DiagnosticSeverity::Info => theme::TEXT_MUTED,
                            };
                            ui.label(egui::RichText::new(format!("[{}] {} — {}", d.code, puppet.name, d.message)).color(color).size(11.0));
                        }
                    }
                }
                if total == 0 {
                    ui.label(egui::RichText::new("No rigging issues found.").color(Color32::from_rgb(0x6D, 0xD3, 0x8A)));
                }
            });
        });
        self.open = still_open;
    }
}
