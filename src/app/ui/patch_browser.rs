use super::super::state::{EditorCommand, PatchSelection};
use crate::gp100::{startup::USER_PRESET_COUNT, PatchBank};
use egui::{self, RichText};

pub(in crate::app) fn draw(
    ui: &mut egui::Ui,
    selected_patch: &mut PatchSelection,
    user_preset_names: &[Option<String>],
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
                    for index in 0..USER_PRESET_COUNT {
                        let patch_number =
                            format!("{}{:02}", selected_patch.bank.label(), index + 1);
                        let label = if selected_patch.bank == PatchBank::User {
                            user_preset_names
                                .get(index)
                                .and_then(Option::as_deref)
                                .map(|name| format!("{patch_number}  {name}"))
                                .unwrap_or(patch_number)
                        } else {
                            patch_number
                        };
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
