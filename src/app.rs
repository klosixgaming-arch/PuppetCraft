use eframe::egui;
use puppetcraft_capture::FacePose;
use puppetcraft_engine::Session;
use puppetcraft_lipsync::Viseme;

pub const RELEASE_STAGE: &str = "early alpha";

#[derive(Debug, Default)]
pub struct PuppetCraftApp {
    session: Session,
    pose: FacePose,
    viseme: Viseme,
}

impl eframe::App for PuppetCraftApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::TopBottomPanel::top("menu_bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.strong(format!("PuppetCraft ({RELEASE_STAGE})"));
                ui.separator();
                ui.label(&self.session.document.title);
            });
        });

        egui::SidePanel::left("rig_panel").default_width(220.0).show(ctx, |ui| {
            ui.heading("Rig");
            if let Some(scene) = self.session.document.scenes.get(self.session.document.active_scene) {
                for puppet in &scene.puppets {
                    ui.label(&puppet.name);
                    ui.label(format!("Layers: {}", puppet.root.layer_count()));
                }
            }
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Stage");
            ui.label(format!("Head tilt: {:.2} rad · Viseme: {:?}", self.pose.head_tilt_rad, self.viseme));
            if ui.button("Reset Project").clicked() {
                let _ = self.session.execute("doc.new", &serde_json::json!({}));
            }
        });
    }
}
