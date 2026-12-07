use crate::gp100::{EffectBlock, GlobalControl, Gp100Catalog, PatchBank};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PatchSelection {
    pub(super) bank: PatchBank,
    pub(super) index: usize,
}

pub(super) struct BlockState {
    pub(super) enabled: bool,
    pub(super) type_index: usize,
    pub(super) values: Vec<f32>,
}

pub(super) struct GlobalControlValues {
    pub(super) master_volume: u16,
    pub(super) bpm: u16,
    pub(super) patch_volume: u16,
}

impl Default for GlobalControlValues {
    fn default() -> Self {
        Self {
            master_volume: 50,
            bpm: 125,
            patch_volume: 60,
        }
    }
}

impl GlobalControlValues {
    pub(super) fn set(&mut self, control: GlobalControl, value: u16) {
        match control {
            GlobalControl::MasterVolume => self.master_volume = value,
            GlobalControl::Bpm => self.bpm = value,
            GlobalControl::PatchVolume => self.patch_volume = value,
        }
    }
}

impl BlockState {
    pub(super) fn new(catalog: &Gp100Catalog, block: &EffectBlock) -> Self {
        let values = block
            .types
            .first()
            .map(|effect| {
                catalog
                    .controls_for(block, effect)
                    .iter()
                    .map(|control| control.default)
                    .collect()
            })
            .unwrap_or_default();
        Self {
            enabled: false,
            type_index: 0,
            values,
        }
    }
}

pub(super) enum EditorCommand {
    Patch(PatchSelection),
    GlobalControl {
        control: GlobalControl,
        value: u16,
    },
    EffectOrder(Vec<u8>),
    BlockEnabled {
        block_id: u8,
        enabled: bool,
    },
    EffectType {
        block_id: u8,
        type_code: u32,
    },
    Parameter {
        block_id: u8,
        type_code: u32,
        parameter_index: usize,
        value: f32,
    },
}
