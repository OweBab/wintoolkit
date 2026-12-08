use eframe::egui;
use crate::module::{status_bar, ToolModule};

pub struct QuickUtilsModule {
    always_on_top: bool,
    color_picker: bool,
    picked_color: [u8; 3],
    status: String,
}

impl QuickUtilsModule {
    pub fn new() -> Self {
        Self {
            always_on_top: false,
            color_picker: false,
            picked_color: [64, 160, 255],
            status: "Hotkey daemon placeholder (no polling).".into(),
        }
    }
}

impl ToolModule for QuickUtilsModule {
    fn id(&self) -> &'static str { "quick_utils" }
    fn name(&self) -> &'static str { "Quick Utilities" }
    fn icon(&self) -> &'static str { "⚡" }
    fn description(&self) -> &'static str { "Tiny tray/hotkey helpers (always-on-top, color picker)." }

    fn is_background(&self) -> bool { true }

    fn background_tick(&mut self, _ctx: &egui::Context) {
        // TODO: consume hotkey events from a Win32 message-loop thread via mpsc.
        // Must remain non-blocking and event-driven (no busy polling).
    }

    fn show(&mut self, _ctx: &egui::Context, ui: &mut egui::Ui) {
        ui.label("Lightweight background helpers. No polling loops.");
        ui.add_space(8.0);

        ui.group(|ui| {
            ui.label(egui::RichText::new("Always on Top").strong());
            ui.checkbox(&mut self.always_on_top, "Enable hotkey (Win+Ctrl+T)");
            ui.label(egui::RichText::new("TODO: RegisterHotKey + GetForegroundWindow + SetWindowPos(HWND_TOPMOST).").small());
        });

        ui.add_space(6.0);
        ui.group(|ui| {
            ui.label(egui::RichText::new("Screen Color Picker").strong());
            ui.checkbox(&mut self.color_picker, "Enable hotkey (Win+Ctrl+C)");
            ui.horizontal(|ui| {
                ui.label("Last picked:");
                let color = egui::Color32::from_rgb(self.picked_color[0], self.picked_color[1], self.picked_color[2]);
                let (rect, _) = ui.allocate_exact_size(egui::vec2(40.0, 20.0), egui::Sense::hover());
                ui.painter().rect_filled(rect, 4.0, color);
                ui.painter().rect_stroke(rect, 4.0, ui.visuals().widgets.noninteractive.bg_stroke);
                ui.monospace(format!("#{:02X}{:02X}{:02X}", self.picked_color[0], self.picked_color[1], self.picked_color[2]));
            });
            ui.label(egui::RichText::new("TODO: GetCursorPos + GetPixel/DC, copy hex to clipboard.").small());
        });

        ui.add_space(6.0);
        ui.label(&self.status);

        ui.collapsing("Implementation plan", |ui| {
            ui.label("• Win32 RegisterHotKey on a dedicated thread with GetMessageW (blocks, ~0% idle CPU).");
            ui.label("• Send events to UI via std::sync::mpsc.");
            ui.label("• Optional tray icon via `tray-icon` crate.");
            ui.label("• Feature-gate Windows code with #[cfg(windows)].");
        });

        status_bar(ui, "Background module: event-driven Win32 hotkeys, no polling.");
    }
}
