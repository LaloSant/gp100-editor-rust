mod app;
mod gp100;
mod midi;

use eframe::{egui, NativeOptions};

fn main() -> eframe::Result<()> {
    let options = NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([900.0, 620.0]),
        ..NativeOptions::default()
    };
    eframe::run_native(
        "Valeton GP-100 Editor",
        options,
        Box::new(|cc| Box::new(app::Gp100App::new(cc))),
    )
}
