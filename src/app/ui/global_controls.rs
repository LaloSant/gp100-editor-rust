use super::super::state::{EditorCommand, GlobalControlValues};
use crate::gp100::GlobalControl;
use egui::{self, Color32, RichText, Sense, Stroke, Vec2};

pub(in crate::app) fn draw(
    ctx: &egui::Context,
    values: &mut GlobalControlValues,
) -> Vec<EditorCommand> {
    let mut commands = Vec::new();
    egui::TopBottomPanel::top("global_controls")
        .resizable(false)
        .default_height(98.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("GLOBAL").strong());
                ui.separator();
                egui::ScrollArea::horizontal()
                    .max_width(ui.available_width())
                    .max_height(82.0)
                    .auto_shrink([true, true])
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if draw_knob(ui, "Master Volume", &mut values.master_volume, 0..=99) {
                                commands.push(EditorCommand::GlobalControl {
                                    control: GlobalControl::MasterVolume,
                                    value: values.master_volume,
                                });
                            }
                            if draw_knob(ui, "BPM", &mut values.bpm, 40..=250) {
                                commands.push(EditorCommand::GlobalControl {
                                    control: GlobalControl::Bpm,
                                    value: values.bpm,
                                });
                            }
                            if draw_knob(ui, "P-VOL", &mut values.patch_volume, 0..=99) {
                                commands.push(EditorCommand::GlobalControl {
                                    control: GlobalControl::PatchVolume,
                                    value: values.patch_volume,
                                });
                            }
                        });
                    });
            });
        });
    commands
}

fn draw_knob(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut u16,
    range: std::ops::RangeInclusive<u16>,
) -> bool {
    let minimum = *range.start();
    let maximum = *range.end();
    let original_value = *value;
    ui.allocate_ui_with_layout(
        Vec2::new(100.0, 76.0),
        egui::Layout::top_down(egui::Align::Center),
        |ui| {
            ui.label(RichText::new(label).small());
            let (rect, response) =
                ui.allocate_exact_size(Vec2::splat(52.0), Sense::click_and_drag());
            let max_delta = (maximum - minimum) as f32;
            if response.dragged() {
                let change = (-response.drag_delta().y * (max_delta / 140.0)).round() as i32;
                if change != 0 {
                    *value = ((*value as i32 + change)
                        .clamp(i32::from(minimum), i32::from(maximum)))
                        as u16;
                }
            }

            let painter = ui.painter();
            let center = rect.center();
            let visuals = ui.visuals();
            painter.circle_filled(center, 23.0, visuals.widgets.inactive.bg_fill);
            painter.circle_stroke(center, 23.0, visuals.widgets.inactive.fg_stroke);
            let progress = f32::from(*value - minimum) / max_delta;
            let angle = std::f32::consts::PI * (0.75 + progress * 1.5);
            let pointer_end = center + Vec2::new(angle.cos(), angle.sin()) * 16.0;
            painter.line_segment(
                [center, pointer_end],
                Stroke::new(2.5_f32, Color32::from_rgb(79, 195, 247)),
            );
            painter.text(
                center + Vec2::new(0.0, 7.0),
                egui::Align2::CENTER_CENTER,
                value.to_string(),
                egui::FontId::proportional(11.0),
                visuals.text_color(),
            );
            response.on_hover_text("Drag vertically to adjust");
        },
    );
    *value != original_value
}
