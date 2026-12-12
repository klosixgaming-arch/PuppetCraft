mod app;

#[cfg(test)]
mod architecture_tests;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions::default();
    eframe::run_native("PuppetCraft", options, Box::new(|_cc| Ok(Box::new(app::PuppetCraftApp::default()))))
}
