use egui::{self, Color32, Frame, Id, ProgressBar, Rect, Sense, Vec2};

pub(in crate::app) fn draw(ctx: &egui::Context, completed: f32, total: usize, status: &str) {
    let screen = ctx.screen_rect();
    egui::Area::new(Id::new("startup_sync_modal"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            ui.set_min_size(screen.size());
            ui.allocate_rect(
                Rect::from_min_size(screen.min, screen.size()),
                Sense::click_and_drag(),
            );
            ui.painter()
                .rect_filled(screen, 0.0, Color32::from_rgba_unmultiplied(0, 0, 0, 190));

            let modal_rect = Rect::from_center_size(screen.center(), Vec2::new(380.0, 150.0));
            ui.allocate_ui_at_rect(modal_rect, |ui| {
                Frame::window(ui.style()).show(ui, |ui| {
                    ui.set_min_width(340.0);
                    ui.vertical_centered(|ui| {
                        ui.heading("Synchronizing GP-100");
                        ui.add_space(8.0);
                        ui.spinner();
                        ui.label(status);
                        let fraction = if total == 0 {
                            0.0
                        } else {
                            completed / total as f32
                        };
                        ui.add(ProgressBar::new(fraction).show_percentage());
                        ui.label("Reading preset names and pedal state...");
                    });
                });
            });
        });
}
