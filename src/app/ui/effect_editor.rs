use super::super::state::{BlockState, EditorCommand};
use super::theme::parse_hex_color;
use crate::gp100::{ControlKind, EffectBlock, EffectControl, Gp100Catalog};
use egui::{self, Color32, RichText, Stroke};

pub(in crate::app) fn draw(
    ui: &mut egui::Ui,
    block_index: usize,
    block: &EffectBlock,
    state: &mut BlockState,
    catalog: &Gp100Catalog,
) -> Vec<EditorCommand> {
    let mut commands = Vec::new();
    let color = parse_hex_color(&block.color);
    egui::Frame::group(ui.style())
        .fill(Color32::from_rgb(35, 38, 49))
        .stroke(Stroke::new(1.0_f32, color))
        .show(ui, |ui| {
            ui.set_min_height(280.0);
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.heading(RichText::new(&block.name).color(color).strong());
                    ui.label(RichText::new("EFFECT").weak());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.checkbox(&mut state.enabled, "Enabled").changed() {
                            commands.push(EditorCommand::BlockEnabled {
                                block_id: block.id,
                                enabled: state.enabled,
                            });
                        }
                    });
                });
                ui.separator();

                let old_type_index = state.type_index;
                let selected_type = block
                    .types
                    .get(state.type_index)
                    .map(|effect| effect.name.as_str())
                    .unwrap_or("Unknown effect");
                egui::ComboBox::from_id_source(("effect_type", block_index))
                    .selected_text(selected_type)
                    .width(190.0)
                    .show_ui(ui, |ui| {
                        for (type_index, effect) in block.types.iter().enumerate() {
                            ui.selectable_value(&mut state.type_index, type_index, &effect.name);
                        }
                    });
                if old_type_index != state.type_index {
                    if let Some(effect) = block.types.get(state.type_index) {
                        let controls = catalog.controls_for(block, effect);
                        state.values = controls.iter().map(|control| control.default).collect();
                        state.enabled = true;
                        commands.push(EditorCommand::EffectType {
                            block_id: block.id,
                            type_code: effect.code,
                        });
                    }
                }

                let Some(effect) = block.types.get(state.type_index) else {
                    ui.colored_label(Color32::RED, "No effect type available");
                    return;
                };
                let controls = catalog.controls_for(block, effect);
                if state.values.len() != controls.len() {
                    state.values = controls.iter().map(|control| control.default).collect();
                }
                ui.add_space(12.0);
                ui.horizontal_wrapped(|ui| {
                    for (parameter_index, control) in controls.iter().enumerate() {
                        draw_control(
                            ui,
                            block,
                            effect.code,
                            parameter_index,
                            control,
                            state,
                            &mut commands,
                        );
                    }
                });
            });
        });
    commands
}

fn draw_control(
    ui: &mut egui::Ui,
    block: &EffectBlock,
    type_code: u32,
    parameter_index: usize,
    control: &EffectControl,
    state: &mut BlockState,
    commands: &mut Vec<EditorCommand>,
) {
    let Some(value) = state.values.get_mut(parameter_index) else {
        return;
    };
    let changed = match control.kind {
        ControlKind::Knob => {
            let step = f64::from(control.step.max(0.001));
            ui.vertical(|ui| {
                ui.set_min_width(145.0);
                ui.label(RichText::new(&control.name).strong());
                ui.add(
                    egui::Slider::new(value, control.min_value..=control.max_value)
                        .step_by(step)
                        .show_value(true),
                )
                .changed()
            })
            .inner
        }
        ControlKind::Switch | ControlKind::Combo => {
            let selected = control
                .options
                .iter()
                .find(|option| (option.value - *value).abs() < f32::EPSILON)
                .map(|option| option.label.as_str())
                .unwrap_or("Select...");
            let mut changed = false;
            ui.vertical(|ui| {
                ui.set_min_width(145.0);
                ui.label(RichText::new(&control.name).strong());
                egui::ComboBox::from_id_source(("control", block.id, parameter_index))
                    .selected_text(selected)
                    .width(132.0)
                    .show_ui(ui, |ui| {
                        for option in &control.options {
                            changed |= ui
                                .selectable_value(value, option.value, &option.label)
                                .changed();
                        }
                    });
            });
            changed
        }
    };
    if changed {
        commands.push(EditorCommand::Parameter {
            block_id: block.id,
            type_code,
            parameter_index,
            value: *value,
        });
    }
}
