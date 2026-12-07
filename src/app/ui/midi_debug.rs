use egui::{self, RichText, TextStyle};
use std::collections::VecDeque;

pub(in crate::app) fn draw(ui: &mut egui::Ui, entries: &mut VecDeque<String>) {
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.heading("MIDI DEBUG");
            ui.label(RichText::new("Unix timestamps · raw messages in hexadecimal").weak());
            if ui.button("Copy text").clicked() {
                let text = entries.iter().cloned().collect::<Vec<_>>().join("\n");
                ui.output_mut(|output| output.copied_text = text);
            }
            if ui.button("Clear").clicked() {
                entries.clear();
            }
        });

        let mut text = entries.iter().cloned().collect::<Vec<_>>().join("\n");
        egui::ScrollArea::vertical()
            .stick_to_bottom(true)
            .max_height(155.0)
            .show(ui, |ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut text)
                        .font(TextStyle::Monospace)
                        .desired_rows(5)
                        .interactive(false)
                        .desired_width(f32::INFINITY),
                );
            });
    });
}
