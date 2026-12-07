use super::super::state::{BlockState, EditorCommand};
use super::theme::parse_hex_color;
use crate::gp100::Gp100Catalog;
use egui::{self, Color32, RichText, Stroke};

const PEDAL_CARD_WIDTH: f32 = 116.0;

pub(in crate::app) fn draw(
    ui: &mut egui::Ui,
    catalog: &Gp100Catalog,
    states: &mut [BlockState],
    order: &mut Vec<usize>,
    selected_block: usize,
) -> (usize, Vec<EditorCommand>) {
    let mut selected = selected_block;
    let mut commands = Vec::new();
    let mut pending_reorder = None;
    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            ui.heading("PEDALBOARD");
            ui.label(RichText::new("Select a pedal to edit its effect").weak());
        });
        egui::ScrollArea::horizontal()
            .auto_shrink([true, true])
            .drag_to_scroll(false)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for &index in order.iter() {
                        let Some(block) = catalog.blocks.get(index) else {
                            continue;
                        };
                        let Some(state) = states.get_mut(index) else {
                            continue;
                        };
                        let color = parse_hex_color(&block.color);
                        let card = egui::Frame::group(ui.style())
                            .fill(Color32::from_rgb(29, 31, 39))
                            .stroke(Stroke::new(
                                if index == selected { 2.0_f32 } else { 1.0_f32 },
                                if index == selected {
                                    Color32::from_rgb(92, 132, 255)
                                } else {
                                    color
                                },
                            ))
                            .show(ui, |ui| {
                                ui.set_width(PEDAL_CARD_WIDTH);
                                ui.vertical_centered(|ui| {
                                    ui.horizontal(|ui| {
                                        if ui
                                            .add_sized(
                                                [PEDAL_CARD_WIDTH - 56.0 + 40.0, 40.0],
                                                egui::Button::new(
                                                    RichText::new(&block.name)
                                                        .strong()
                                                        .color(color),
                                                )
                                                .fill(Color32::from_rgb(45, 47, 57)),
                                            )
                                            .clicked()
                                        {
                                            selected = index;
                                        }
                                        let drag_source = ui.dnd_drag_source(
                                            egui::Id::new(("pedal-drag", index)),
                                            index,
                                            |ui| {
                                                ui.add_sized(
                                                    [PEDAL_CARD_WIDTH - 56.0 - 40.0, 40.0],
                                                    egui::Label::new(RichText::new("::")),
                                                )
                                            },
                                        );
                                        drag_source
                                            .response
                                            .on_hover_text("Drag to reorder pedals");
                                    });
                                    let effect_name = block
                                        .types
                                        .get(state.type_index)
                                        .map(|effect| effect.name.as_str())
                                        .unwrap_or("Unknown");
                                    ui.label(RichText::new(effect_name).small());
                                    if ui.checkbox(&mut state.enabled, "On").changed() {
                                        commands.push(EditorCommand::BlockEnabled {
                                            block_id: block.id,
                                            enabled: state.enabled,
                                        });
                                    }
                                });
                            });

                        if card.response.dnd_hover_payload::<usize>().is_some() {
                            ui.painter().rect_stroke(
                                card.response.rect,
                                egui::Rounding::same(4.0),
                                Stroke::new(2.0_f32, Color32::from_rgb(110, 155, 255)),
                            );
                        }
                        if let Some(source) = card.response.dnd_release_payload::<usize>() {
                            let insert_after = ui
                                .ctx()
                                .pointer_interact_pos()
                                .is_some_and(|pointer| pointer.x >= card.response.rect.center().x);
                            pending_reorder = Some((*source, index, insert_after));
                        }
                    }
                });
            });
    });

    if let Some((source, target, insert_after)) = pending_reorder {
        if move_pedal(order, source, target, insert_after) {
            commands.push(EditorCommand::EffectOrder(
                order
                    .iter()
                    .map(|&index| catalog.blocks[index].id)
                    .collect(),
            ));
        }
    }

    (selected, commands)
}

fn move_pedal(order: &mut Vec<usize>, source: usize, target: usize, insert_after: bool) -> bool {
    let Some(source_position) = order.iter().position(|&block| block == source) else {
        return false;
    };
    let Some(target_position) = order.iter().position(|&block| block == target) else {
        return false;
    };
    if source_position == target_position {
        return false;
    }

    let block = order.remove(source_position);
    let Some(target_position) = order.iter().position(|&block| block == target) else {
        return false;
    };
    let insert_position = target_position + usize::from(insert_after);
    order.insert(insert_position, block);
    true
}

#[cfg(test)]
mod tests {
    use super::move_pedal;

    #[test]
    fn moving_pedals_preserves_every_block_and_inserts_at_target() {
        let mut order = vec![0, 1, 2, 3];
        assert!(move_pedal(&mut order, 1, 3, true));
        assert_eq!(order, [0, 2, 3, 1]);

        assert!(move_pedal(&mut order, 1, 0, true));
        assert_eq!(order, [0, 1, 2, 3]);
    }

    #[test]
    fn unknown_or_same_pedal_drops_do_not_change_order() {
        let mut order = vec![0, 1, 2];
        assert!(!move_pedal(&mut order, 1, 1, true));
        assert!(!move_pedal(&mut order, 8, 1, true));
        assert_eq!(order, [0, 1, 2]);
    }
}
