//! Scene properties, shown when nothing is selected. Values are shown
//! read-only; editing them needs commands that do not exist yet.

use eframe::egui::{self, Margin, RichText};
use puppetcraft_doc::Scene;
use puppetcraft_engine::transport::Timecode;

use crate::theme;

/// User-facing text of these sections. The app has no translation system yet;
/// keeping the strings here lets one be added without hunting for them.
mod text {
    pub const SCENE: &str = "Scene";
    pub const FRAME_RATE: &str = "Frame Rate";
    pub const DURATION: &str = "Duration";
    pub const WIDTH: &str = "Width";
    pub const HEIGHT: &str = "Height";
    pub const READ_ONLY: &str = "Editing these values is not implemented yet.";

    pub fn fps(fps: f32) -> String {
        format!("{fps} fps")
    }

    pub fn frames_with_time(frames: u64, timecode: &str) -> String {
        format!("{frames} frames ({timecode})")
    }

    pub fn pixels(pixels: u32) -> String {
        format!("{pixels} px")
    }
}

/// Context header: a glyph and a name on a full-width strip.
fn header(ui: &mut egui::Ui, glyph: &str, name: &str) {
    egui::Frame::NONE.fill(theme::BG_HEADER).inner_margin(Margin::symmetric(6, 4)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(format!("{glyph}  {name}")).color(theme::TEXT_PRIMARY).size(theme::FONT_SIZE_PROPERTIES_HEADER).strong());
    });
    ui.add_space(4.0);
}

fn row(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).color(theme::TEXT_MUTED).size(theme::FONT_SIZE_PROPERTY));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(value).color(theme::TEXT_PRIMARY).size(theme::FONT_SIZE_PROPERTY));
        });
    });
}

fn read_only_note(ui: &mut egui::Ui) {
    ui.add_space(4.0);
    ui.label(RichText::new(text::READ_ONLY).color(theme::TEXT_MUTED).size(theme::FONT_SIZE_PROPERTY));
}

pub fn draw_scene(ui: &mut egui::Ui, scene: &Scene) {
    header(ui, "🎬", &scene.name);
    egui::CollapsingHeader::new(text::SCENE).default_open(true).show(ui, |ui| {
        let duration = scene.timeline.duration_frames;
        row(ui, text::FRAME_RATE, &text::fps(scene.fps));
        row(ui, text::DURATION, &text::frames_with_time(duration, &Timecode::from_frame(duration, scene.fps).to_string()));
        row(ui, text::WIDTH, &text::pixels(scene.width));
        row(ui, text::HEIGHT, &text::pixels(scene.height));
        read_only_note(ui);
    });
}
