#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod module;
mod modules;
mod util;

use app::WinToolkitApp;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([980.0, 620.0])
            .with_title("WinToolkit — Lightweight Windows Utilities"),
        ..Default::default()
    };

    eframe::run_native(
        "WinToolkit",
        options,
        Box::new(|cc| {
            let mut style = (*cc.egui_ctx.style()).clone();
            style.spacing.item_spacing = eframe::egui::vec2(10.0, 8.0);
            style.spacing.button_padding = eframe::egui::vec2(12.0, 6.0);
            style.spacing.indent = 18.0;
            style.visuals.window_rounding = eframe::egui::Rounding::same(8.0);
            style.visuals.menu_rounding = eframe::egui::Rounding::same(8.0);
            style.visuals.widgets.noninteractive.rounding = eframe::egui::Rounding::same(6.0);
            style.visuals.widgets.inactive.rounding = eframe::egui::Rounding::same(6.0);
            style.visuals.widgets.hovered.rounding = eframe::egui::Rounding::same(6.0);
            style.visuals.widgets.active.rounding = eframe::egui::Rounding::same(6.0);

            // Subtle professional accent.
            let accent = eframe::egui::Color32::from_rgb(76, 140, 255);
            style.visuals.selection.bg_fill = accent;
            style.visuals.selection.stroke.color = eframe::egui::Color32::from_rgb(180, 210, 255);
            style.visuals.hyperlink_color = accent;
            style.visuals.widgets.hovered.fg_stroke.color = eframe::egui::Color32::WHITE;
            style.visuals.widgets.active.fg_stroke.color = eframe::egui::Color32::WHITE;

            cc.egui_ctx.set_style(style);
            Box::new(WinToolkitApp::new())
        }),
    )
}
