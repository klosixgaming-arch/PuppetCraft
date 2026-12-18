mod app;
mod behavior_list;
mod capture_controls;
mod dialogs;
mod home;
mod live_stage;
mod menu;
mod number_field;
mod palette;
mod panels;
mod project_list;
mod rig_canvas;
mod rig_tools;
mod selection_properties;
mod shortcuts;
mod theme;
mod theme_file;
mod timeline_tools;
mod timeline_view;
mod transport_bar;
mod workspace;

#[cfg(test)]
mod architecture_tests;

use std::path::Path;

use puppetcraft_engine::{Session, i18n::Catalog};

struct LaunchArgs {
    catalog: Catalog,
    screenshot_path: Option<String>,
}

fn parse_launch_args() -> LaunchArgs {
    let mut args = std::env::args().skip(1);
    let mut catalog = Catalog::english();
    let mut screenshot_path = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--lang" => {
                if let Some(code) = args.next() {
                    if code == "pseudo" {
                        catalog = Catalog::pseudo();
                    } else if let Ok(tsv) = std::fs::read_to_string(Path::new(&code)) {
                        catalog = Catalog::from_tsv(code, &tsv);
                    }
                }
            }
            "--screenshot" => {
                screenshot_path = args.next();
            }
            _ => {}
        }
    }
    LaunchArgs { catalog, screenshot_path }
}

fn main() -> eframe::Result {
    let launch = parse_launch_args();
    if let Some(out_path) = launch.screenshot_path {
        let mut session = Session::default();
        if let Err(err) = session.execute("scene.snapshot", &serde_json::json!({ "path": out_path })) {
            eprintln!("screenshot capture failed: {err}");
            std::process::exit(1);
        }
        return Ok(());
    }

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default().with_inner_size([1440.0, 860.0]).with_min_inner_size([960.0, 600.0]),
        ..Default::default()
    };
    let catalog = launch.catalog;
    eframe::run_native("PuppetCraft", options, Box::new(move |_cc| Ok(Box::new(app::PuppetCraftApp::with_catalog(catalog)))))
}
