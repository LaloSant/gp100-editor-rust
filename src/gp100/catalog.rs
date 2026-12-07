use anyhow::{ensure, Result};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct Gp100Catalog {
    pub blocks: Vec<EffectBlock>,
}

#[derive(Debug, Deserialize)]
pub struct EffectBlock {
    pub name: String,
    pub id: u8,
    pub color: String,
    pub default_params: Vec<String>,
    pub types: Vec<EffectType>,
}

#[derive(Debug, Deserialize)]
pub struct EffectType {
    pub name: String,
    pub code: u32,
    pub has_custom_controls: bool,
    pub controls: Vec<EffectControl>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ControlKind {
    Knob,
    Switch,
    Combo,
}

#[derive(Clone, Debug, Deserialize)]
pub struct EffectControl {
    pub name: String,
    pub kind: ControlKind,
    #[serde(rename = "min")]
    pub min_value: f32,
    #[serde(rename = "max")]
    pub max_value: f32,
    pub default: f32,
    pub step: f32,
    pub options: Vec<ControlOption>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ControlOption {
    pub label: String,
    pub value: f32,
}

impl Gp100Catalog {
    pub fn from_json(json: &str) -> Result<Self> {
        let catalog: Self = serde_json::from_str(json)?;
        ensure!(
            !catalog.blocks.is_empty(),
            "effect catalog contains no blocks"
        );
        for block in &catalog.blocks {
            ensure!(
                !block.types.is_empty(),
                "block {} has no effect types",
                block.name
            );
            for effect in &block.types {
                for control in &effect.controls {
                    if control.kind != ControlKind::Knob {
                        ensure!(
                            !control.options.is_empty(),
                            "control {} in {} has no options",
                            control.name,
                            effect.name
                        );
                    }
                }
            }
        }
        Ok(catalog)
    }

    pub fn controls_for(&self, block: &EffectBlock, effect: &EffectType) -> Vec<EffectControl> {
        if effect.has_custom_controls {
            return effect.controls.clone();
        }

        block
            .default_params
            .iter()
            .map(|name| EffectControl {
                name: name.clone(),
                kind: ControlKind::Knob,
                min_value: 0.0,
                max_value: 99.0,
                default: 50.0,
                step: 1.0,
                options: Vec::new(),
            })
            .collect()
    }
}
