use eframe::egui;

/// Plugin contract for every tool.
/// Keep heavy state lazy (Option/Vec cleared on deactivate) so inactive modules
/// do not consume meaningful RAM/CPU.
pub trait ToolModule {
    #[allow(dead_code)]
    fn id(&self) -> &'static str;
    fn name(&self) -> &'static str;
    fn icon(&self) -> &'static str;
    fn description(&self) -> &'static str;

    /// Called when the user navigates to this module.
    fn on_activate(&mut self) {}

    /// Called when the user leaves this module.
    /// Release large caches here when background operation is not required.
    fn on_deactivate(&mut self) {}

    /// True only for modules that must do lightweight background work (e.g. hotkeys).
    fn is_background(&self) -> bool {
        false
    }

    /// Called every frame only for background modules that are not active.
    /// Must be cheap/non-blocking.
    fn background_tick(&mut self, _ctx: &egui::Context) {}

    /// Draw the module UI.
    fn show(&mut self, ctx: &egui::Context, ui: &mut egui::Ui);
}

pub fn status_bar(ui: &mut egui::Ui, text: impl Into<String>) {
    ui.add_space(4.0);
    ui.separator();
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        ui.add_space(2.0);
        ui.label(
            egui::RichText::new("●")
                .small()
                .color(egui::Color32::from_rgb(90, 170, 110)),
        );
        ui.label(
            egui::RichText::new(text.into())
                .small()
                .color(ui.visuals().weak_text_color()),
        );
    });
}
