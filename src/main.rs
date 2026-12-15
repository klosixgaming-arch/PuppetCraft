mod app;
mod home;
mod menu;
mod panels;
mod project_list;
mod selection_properties;
mod shortcuts;
mod theme;
mod timeline_view;
mod transport_bar;
mod workspace;

#[cfg(test)]
mod architecture_tests;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default().with_inner_size([1440.0, 860.0]).with_min_inner_size([960.0, 600.0]),
        ..Default::default()
    };
    eframe::run_native("PuppetCraft", options, Box::new(|_cc| Ok(Box::new(app::PuppetCraftApp::default()))))
}
