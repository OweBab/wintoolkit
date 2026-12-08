#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod module;
mod modules;
mod util;

use app::WinToolkitApp;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1240.0, 780.0])
            .with_min_inner_size([960.0, 600.0])
            .with_title("WinToolkit"),
        ..Default::default()
    };

    eframe::run_native(
        "WinToolkit",
        options,
        Box::new(|cc| {
            // Tight, utility-style spacing.
            let mut style = (*cc.egui_ctx.style()).clone();
            style.spacing.item_spacing = eframe::egui::vec2(8.0, 6.0);
            style.spacing.button_padding = eframe::egui::vec2(10.0, 5.0);
            cc.egui_ctx.set_style(style);
            Box::new(WinToolkitApp::new())
        }),
    )
}
