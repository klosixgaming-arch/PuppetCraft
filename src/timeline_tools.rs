use eframe::egui::{self, Color32, Pos2, Sense, Stroke, Vec2 as EguiVec2};
use puppetcraft_engine::Session;
use puppetcraft_lipsync::AudioBuffer;
use puppetcraft_lipsync::waveform::{compute_waveform_peaks, measure_dbfs};

use crate::theme;

#[derive(Debug)]
pub struct TimelineToolsPanel {
    pub open: bool,
    pub insert_at: u64,
    pub insert_frames: u64,
    pub ripple_start: u64,
    pub ripple_end: u64,
    pub sequence_gap: u64,
    pub preview_audio: AudioBuffer,
}

impl Default for TimelineToolsPanel {
    fn default() -> Self {
        let mut samples = Vec::with_capacity(4096);
        for i in 0..4096_u32 {
            let t = i as f32 / 4096.0;
            let env = (t * std::f32::consts::TAU * 3.0).sin().abs();
            samples.push((t * 160.0).sin() * env * 0.85);
        }
        Self {
            open: false,
            insert_at: 0,
            insert_frames: 12,
            ripple_start: 0,
            ripple_end: 12,
            sequence_gap: 2,
            preview_audio: AudioBuffer { sample_rate: 16_000, mono_samples: samples },
        }
    }
}

impl TimelineToolsPanel {
    pub fn show(&mut self, ctx: &egui::Context, session: &mut Session, status_out: &mut Option<String>) {
        if !self.open {
            return;
        }
        let mut still_open = self.open;
        egui::Window::new("Timeline Ops & Audio Waveform").open(&mut still_open).collapsible(true).resizable(true).default_width(360.0).show(
            ctx,
            |ui| {
                let meter = measure_dbfs(&self.preview_audio.mono_samples);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Audio Waveform").strong());
                    ui.label(
                        egui::RichText::new(format!("Peak {:.1} dBFS  |  RMS {:.1} dBFS", meter.peak_dbfs, meter.rms_dbfs))
                            .color(theme::TEXT_MUTED)
                            .size(11.0),
                    );
                });

                let (rect, _) = ui.allocate_exact_size(EguiVec2::new(320.0, 64.0), Sense::hover());
                let painter = ui.painter_at(rect);
                painter.rect_filled(rect, 3.0, Color32::from_rgb(0x16, 0x1A, 0x1E));
                let peaks = compute_waveform_peaks(&self.preview_audio, 96);
                let mid_y = rect.center().y;
                let half_h = rect.height() * 0.45;
                if !peaks.is_empty() {
                    let dx = rect.width() / (peaks.len() as f32);
                    for (i, b) in peaks.iter().enumerate() {
                        let x = rect.min.x + (i as f32 + 0.5) * dx;
                        let y0 = mid_y - b.max * half_h;
                        let y1 = mid_y - b.min * half_h;
                        painter.line_segment([Pos2::new(x, y0), Pos2::new(x, y1)], Stroke::new(1.5_f32, Color32::from_rgb(0x4C, 0xC2, 0xA8)));
                    }
                }

                ui.separator();
                ui.label(egui::RichText::new("Timeline Editing Operations").strong());

                ui.horizontal(|ui| {
                    ui.label("At:");
                    ui.add(egui::DragValue::new(&mut self.insert_at).speed(1));
                    ui.label("Frames:");
                    ui.add(egui::DragValue::new(&mut self.insert_frames).speed(1));
                    if ui.button("Insert Time").clicked() {
                        let args = serde_json::json!({ "at_frame": self.insert_at, "frames": self.insert_frames });
                        if session.execute("timeline.insert_time", &args).is_ok() {
                            *status_out = Some(format!("Inserted {} frames at {}.", self.insert_frames, self.insert_at));
                        }
                    }
                });

                ui.horizontal(|ui| {
                    ui.label("Range:");
                    ui.add(egui::DragValue::new(&mut self.ripple_start).speed(1));
                    ui.label("..");
                    ui.add(egui::DragValue::new(&mut self.ripple_end).speed(1));
                    if ui.button("Ripple Delete").clicked() {
                        let args = serde_json::json!({ "start_frame": self.ripple_start, "end_frame": self.ripple_end });
                        if session.execute("timeline.ripple_delete", &args).is_ok() {
                            *status_out = Some(format!("Ripple deleted {}..{}.", self.ripple_start, self.ripple_end));
                        }
                    }
                });

                ui.horizontal(|ui| {
                    ui.label("Gap:");
                    ui.add(egui::DragValue::new(&mut self.sequence_gap).speed(1));
                    if ui.button("Sequence Takes").clicked() {
                        let args = serde_json::json!({ "gap_frames": self.sequence_gap });
                        if session.execute("timeline.sequence_takes", &args).is_ok() {
                            *status_out = Some("Sequenced Lip Sync takes.".to_owned());
                        }
                    }
                    if ui.button("Merge Takes").clicked() {
                        if session.execute("timeline.merge_takes", &serde_json::json!({})).is_ok() {
                            *status_out = Some("Merged unlocked Lip Sync takes.".to_owned());
                        }
                    }
                });
            },
        );
        self.open = still_open;
    }
}
