use crate::midi::MidiDevice;
use egui::{self, Color32, RichText};

pub(in crate::app) enum HeaderAction {
    None,
    Refresh,
    ToggleConnection,
}

pub(in crate::app) fn draw(
    ctx: &egui::Context,
    devices: &[MidiDevice],
    selected_device: &mut Option<usize>,
    connected: bool,
) -> HeaderAction {
    let mut action = HeaderAction::None;
    egui::TopBottomPanel::top("header").show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.heading(RichText::new("GP-100").strong().color(Color32::WHITE));
            ui.label(RichText::new("MULTI-EFFECTS EDITOR").weak());
            ui.separator();

            let selected_name = selected_device
                .and_then(|index| devices.get(index))
                .map(|device| device.name.as_str())
                .unwrap_or("No paired device");
            egui::ComboBox::from_id_source("midi_device")
                .selected_text(selected_name)
                .width(230.0)
                .show_ui(ui, |ui| {
                    for (index, device) in devices.iter().enumerate() {
                        ui.selectable_value(selected_device, Some(index), &device.name);
                    }
                });
            if ui.button("Refresh").clicked() {
                action = HeaderAction::Refresh;
            }
            if ui
                .button(if connected { "Disconnect" } else { "Connect" })
                .clicked()
            {
                action = HeaderAction::ToggleConnection;
            }

            ui.separator();
            let (label, color) = if connected {
                ("CONNECTED", Color32::from_rgb(77, 212, 145))
            } else {
                ("OFFLINE", Color32::from_rgb(158, 162, 174))
            };
            ui.colored_label(color, RichText::new(label).strong());
        });
    });
    action
}
