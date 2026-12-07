use super::super::state::{EditorCommand, PatchSelection};
use crate::gp100::PatchBank;
use egui::{self, RichText};

const PATCH_COUNT: usize = 99;

pub(in crate::app) fn draw(
    ui: &mut egui::Ui,
    selected_patch: &mut PatchSelection,
) -> Vec<EditorCommand> {
    let mut changed = false;
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.vertical(|ui| {
            ui.heading("PATCHES");
            ui.horizontal(|ui| {
                for (bank, label) in [(PatchBank::Factory, "Factory"), (PatchBank::User, "User")] {
                    if ui
                        .selectable_label(selected_patch.bank == bank, label)
                        .clicked()
                        && selected_patch.bank != bank
                    {
                        selected_patch.bank = bank;
                        changed = true;
                    }
                }
            });
            ui.separator();
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for index in 0..PATCH_COUNT {
                        let label = format!("{}{:02}", selected_patch.bank.label(), index + 1);
                        if ui
                            .selectable_label(selected_patch.index == index, RichText::new(label))
                            .clicked()
                            && selected_patch.index != index
                        {
                            selected_patch.index = index;
                            changed = true;
                        }
                    }
                });
        });
    });

    if changed {
        vec![EditorCommand::Patch(*selected_patch)]
    } else {
        Vec::new()
    }
}
