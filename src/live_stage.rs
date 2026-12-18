use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2 as EguiVec2};
use puppetcraft_geom::Vec2;
use puppetcraft_rig::behaviors::dragger::AfterDrag;
use puppetcraft_rig::behaviors::face::FaceInput;
use puppetcraft_rig::behaviors::particles::EmitterMode;
use puppetcraft_rig::behaviors::runtime::{BehaviorRuntime, LiveRigSnapshot};

use crate::theme;

#[derive(Debug)]
pub struct LiveStageController {
    pub runtime: BehaviorRuntime,
    pub last_snapshot: Option<LiveRigSnapshot>,
    pub show_inspector: bool,
    pub show_safe_zones: bool,
    pub show_rule_of_thirds: bool,
    pub simulated_yaw: f32,
    pub simulated_pitch: f32,
    pub simulated_amplitude: f32,
}

impl Default for LiveStageController {
    fn default() -> Self {
        Self {
            runtime: BehaviorRuntime::default(),
            last_snapshot: None,
            show_inspector: false,
            show_safe_zones: false,
            show_rule_of_thirds: false,
            simulated_yaw: 0.0,
            simulated_pitch: 0.0,
            simulated_amplitude: 0.0,
        }
    }
}

impl LiveStageController {
    pub fn step_frame(&mut self, ctx: &egui::Context, speech_amplitude: f32) {
        let dt = ctx.input(|i| i.stable_dt).clamp(1.0 / 240.0, 0.05);
        let pointer_norm = ctx.input(|i| {
            let rect = i.screen_rect();
            i.pointer.hover_pos().map_or(Vec2::ZERO, |p| {
                let nx = ((p.x - rect.center().x) / (rect.width().max(1.0) * 0.5)).clamp(-1.0, 1.0);
                let ny = ((p.y - rect.center().y) / (rect.height().max(1.0) * 0.5)).clamp(-1.0, 1.0);
                Vec2::new(nx, ny)
            })
        });
        let amp = speech_amplitude.max(self.simulated_amplitude);
        let snap = self.runtime.step(dt, FaceInput::default(), pointer_norm, self.simulated_yaw, self.simulated_pitch, amp, 4);
        self.last_snapshot = Some(snap);
    }

    pub fn show_inspector_window(&mut self, ctx: &egui::Context) {
        if !self.show_inspector {
            return;
        }
        let mut open = self.show_inspector;
        egui::Window::new("Live Behaviors & Camera")
            .open(&mut open)
            .collapsible(true)
            .resizable(true)
            .default_width(320.0)
            .show(ctx, |ui| {
                if let Some(snap) = &self.last_snapshot {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(format!("View: {:?}", snap.head_view)).color(theme::ACCENT_BLUE).strong());
                        ui.label(format!("Blink: {:.0}%", snap.blink_closure * 100.0));
                        ui.label(format!("Particles: {}", snap.particles.len()));
                    });
                    ui.separator();
                }

                ui.collapsing("Auto-Blink & Eye Gaze", |ui| {
                    ui.add(egui::Slider::new(&mut self.runtime.config.auto_blink.blinks_per_minute, 2.0..=60.0).text("Blinks/min"));
                    if ui.button("Blink Now").clicked() {
                        self.runtime.blink.trigger_manual_blink();
                    }
                    ui.add(egui::Slider::new(&mut self.runtime.config.eye_gaze.smoothing, 0.0..=0.95).text("Gaze smoothing"));
                });

                ui.collapsing("Head Turner & Jaw", |ui| {
                    ui.add(egui::Slider::new(&mut self.simulated_yaw, -1.0..=1.0).text("Head Yaw"));
                    ui.add(egui::Slider::new(&mut self.simulated_pitch, -1.0..=1.0).text("Head Pitch"));
                    ui.add(egui::Slider::new(&mut self.simulated_amplitude, 0.0..=1.0).text("Jaw Speech Amp"));
                    ui.add(egui::Slider::new(&mut self.runtime.config.jaw.max_drop_px, 0.0..=60.0).text("Max Jaw Drop"));
                });

                ui.collapsing("Dragger, Cycle & Particles", |ui| {
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut self.runtime.config.dragger.after_drag, AfterDrag::ReturnToRest, "Return to Rest");
                        ui.selectable_value(&mut self.runtime.config.dragger.after_drag, AfterDrag::HoldInPlace, "Hold in Place");
                    });
                    if ui.button("Trigger Cycle Layers").clicked() {
                        self.runtime.cycle.trigger_start(4, self.runtime.config.cycle);
                    }
                    ui.checkbox(&mut self.runtime.config.particles_emitting, "Emit Particles");
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut self.runtime.config.particles.mode, EmitterMode::Cannon, "Cannon");
                        ui.selectable_value(&mut self.runtime.config.particles.mode, EmitterMode::Snowfall, "Snowfall");
                    });
                });

                ui.collapsing("Camera2D & Stage Guides", |ui| {
                    ui.add(egui::Slider::new(&mut self.runtime.camera.zoom, 0.25..=4.0).text("Zoom"));
                    ui.add(egui::Slider::new(&mut self.runtime.config.camera_shake_px, 0.0..=12.0).text("Handheld Shake"));
                    ui.checkbox(&mut self.show_safe_zones, "Broadcast Safe Zone");
                    ui.checkbox(&mut self.show_rule_of_thirds, "Rule of Thirds Grid");
                });
            });
        self.show_inspector = open;
    }

    pub fn paint_overlays(&self, ctx: &egui::Context) {
        let Some(snap) = &self.last_snapshot else {
            return;
        };
        if !self.show_safe_zones && !self.show_rule_of_thirds && snap.particles.is_empty() && snap.trail_segments.is_empty() {
            return;
        }
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("live_stage_overlays")));
        let screen = ctx.screen_rect();
        let center = screen.center();

        if self.show_safe_zones {
            let safe = snap.camera.safe_zone_rect(0.08);
            let sx = screen.width() / snap.camera.viewport_width.max(1.0);
            let sy = screen.height() / snap.camera.viewport_height.max(1.0);
            let rect = Rect::from_min_max(
                Pos2::new(screen.min.x + safe.min.x * sx, screen.min.y + safe.min.y * sy),
                Pos2::new(screen.min.x + safe.max.x * sx, screen.min.y + safe.max.y * sy),
            );
            painter.rect_stroke(rect, 0.0, Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(80, 180, 255, 110)), egui::StrokeKind::Inside);
        }

        if self.show_rule_of_thirds {
            let stroke = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 55));
            for i in 1..=2 {
                let x = screen.min.x + screen.width() * (i as f32 / 3.0);
                let y = screen.min.y + screen.height() * (i as f32 / 3.0);
                painter.line_segment([Pos2::new(x, screen.min.y), Pos2::new(x, screen.max.y)], stroke);
                painter.line_segment([Pos2::new(screen.min.x, y), Pos2::new(screen.max.x, y)], stroke);
            }
        }

        for seg in &snap.trail_segments {
            let a = (seg.alpha.clamp(0.0, 1.0) * 200.0) as u8;
            let p0 = center + EguiVec2::new(seg.start.x, seg.start.y);
            let p1 = center + EguiVec2::new(seg.end.x, seg.end.y);
            painter.line_segment([p0, p1], Stroke::new(seg.width.max(1.0_f32), Color32::from_rgba_unmultiplied(120, 210, 255, a)));
        }

        for p in &snap.particles {
            let a = (p.alpha.clamp(0.0, 1.0) * 220.0) as u8;
            let pos = center + EguiVec2::new(p.position.x, p.position.y);
            painter.circle_filled(pos, 3.5_f32, Color32::from_rgba_unmultiplied(235, 245, 255, a));
        }
    }
}
