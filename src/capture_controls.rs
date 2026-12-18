use eframe::egui::{self, Color32};
use puppetcraft_capture::FacePose;
use puppetcraft_capture::events::ControlEvent;
use puppetcraft_capture::pipeline::CapturePipeline;
use puppetcraft_engine::Session;
use puppetcraft_engine::stream_server::StreamPreviewServer;
use puppetcraft_lipsync::Viseme;
use puppetcraft_render::{encode_png, render_frame};

use crate::theme;

pub struct CaptureControlsPanel {
    pub open: bool,
    pub pipeline: CapturePipeline,
    pub stream_server: Option<StreamPreviewServer>,
    pub stream_port: u16,
    pub last_event_label: String,
}

impl Default for CaptureControlsPanel {
    fn default() -> Self {
        Self {
            open: false,
            pipeline: CapturePipeline::default(),
            stream_server: None,
            stream_port: 8787,
            last_event_label: "None".to_owned(),
        }
    }
}

impl CaptureControlsPanel {
    pub fn push_stream_frame(&self, session: &Session, pose: FacePose, viseme: Viseme) {
        if let Some(srv) = &self.stream_server {
            let eval = session.document.evaluate(0, pose, viseme);
            let fb = render_frame(&session.document, &eval);
            srv.update_frame(encode_png(&fb));
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, session: &Session, pose: FacePose, viseme: Viseme, status_out: &mut Option<String>) {
        if !self.open {
            return;
        }
        let mut still_open = self.open;
        egui::Window::new("Live Capture, Controls & OBS Stream").open(&mut still_open).collapsible(true).resizable(true).default_width(360.0).show(
            ctx,
            |ui| {
                ui.label(egui::RichText::new("Rest-Pose Calibration & One-Euro Filter").strong());
                ui.horizontal(|ui| {
                    if ui.button("Calibrate Neutral").clicked() {
                        self.pipeline.calibrate_neutral(pose);
                        *status_out = Some("Calibrated neutral rest pose.".to_owned());
                    }
                    if ui.button("Reset").clicked() {
                        self.pipeline.reset_calibration();
                        *status_out = Some("Reset pose calibration.".to_owned());
                    }
                });
                ui.checkbox(&mut self.pipeline.filter_enabled, "Enable One-Euro Smoothing");
                ui.add(egui::Slider::new(&mut self.pipeline.min_cutoff_hz, 0.1..=10.0).text("Min Cutoff (Hz)"));
                ui.add(egui::Slider::new(&mut self.pipeline.beta, 0.0..=1.0).text("Speed Beta"));

                ui.separator();
                ui.label(egui::RichText::new("Control Router (Key / MIDI / OSC)").strong());
                ui.horizontal(|ui| {
                    if ui.button("MIDI Note 60 On").clicked() {
                        if let Some(id) = self.pipeline.dispatch_event(&ControlEvent::MidiNoteOn { channel: 0, note: 60, velocity: 110 }) {
                            self.last_event_label = format!("MIDI -> {id}");
                        }
                    }
                    if ui.button("OSC /puppet/blink").clicked() {
                        if let Some(id) = self.pipeline.dispatch_event(&ControlEvent::OscFloat { address: "/puppet/blink".to_owned(), value: 1.0 }) {
                            self.last_event_label = format!("OSC -> {id}");
                        }
                    }
                });
                ui.label(egui::RichText::new(format!("Last routed trigger: {}", self.last_event_label)).color(theme::TEXT_MUTED).size(11.0));

                ui.separator();
                ui.label(egui::RichText::new("OBS Browser Source Preview Server").strong());
                ui.horizontal(|ui| {
                    ui.label("Port:");
                    ui.add(egui::DragValue::new(&mut self.stream_port).range(1024..=65535));
                    if self.stream_server.is_none() {
                        if ui.button("Start Stream").clicked() {
                            let eval = session.document.evaluate(0, pose, viseme);
                            let png = encode_png(&render_frame(&session.document, &eval));
                            match StreamPreviewServer::start(self.stream_port, png) {
                                Ok(srv) => {
                                    *status_out = Some(format!("OBS stream live at http://{}/", srv.addr));
                                    self.stream_server = Some(srv);
                                }
                                Err(err) => {
                                    *status_out = Some(format!("Stream server failed: {err}"));
                                }
                            }
                        }
                    } else if ui.button("Stop Stream").clicked() {
                        self.stream_server = None;
                        *status_out = Some("Stopped OBS preview server.".to_owned());
                    }
                });
                if let Some(srv) = &self.stream_server {
                    ui.label(egui::RichText::new(format!("LIVE: http://{}/", srv.addr)).color(Color32::from_rgb(0x6D, 0xD3, 0x8A)).strong());
                }
            },
        );
        self.open = still_open;
    }
}
