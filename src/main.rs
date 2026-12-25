// No console window next to the app on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui::ViewportBuilder;
use kervana::ui::App;

fn main() {
    if let Err(error) = start() {
        eprintln!("{error}");
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("Kervana")
            .set_description(error)
            .show();
        std::process::exit(1);
    }
}

fn start() -> Result<(), String> {
    // Keys: the environment wins, then .env in or above the current folder, then .env next to the map.
    dotenvy::dotenv().ok();
    dotenvy::from_path(kervana::data_folder()?.join(".env")).ok();
    let path = kervana::database_path()?;
    // A database for testing starts empty.
    let old = if std::env::var_os("KERVANA_DB").is_none() { kervana::old_database() } else { None };
    let (conn, _lock) = kervana::open(&path, old)?;
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"));
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_app_id("kervana")
            .with_decorations(false)
            .with_inner_size([1400.0, 900.0])
            .with_min_inner_size([1000.0, 600.0])
            .with_icon(icon.unwrap_or_default()),
        persistence_path: Some(path.with_file_name("window.ron")),
        ..Default::default()
    };
    eframe::run_native("Kervana", options, Box::new(|cc| Ok(Box::new(App::new(&cc.egui_ctx, conn, cc.storage)?))))
        .map_err(|e| e.to_string())
}
