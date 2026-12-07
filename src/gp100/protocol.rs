use anyhow::{ensure, Result};

const HEADER: [u8; 9] = [0xF0, 0x21, 0x25, 0x7F, 0x47, 0x50, 0x2D, 0x64, 0x12];
const EFFECT_BLOCK_COUNT: usize = 9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PatchBank {
    Factory,
    User,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlobalControl {
    MasterVolume,
    Bpm,
    PatchVolume,
}

impl GlobalControl {
    fn value_range(self) -> std::ops::RangeInclusive<u16> {
        match self {
            Self::MasterVolume | Self::PatchVolume => 0..=99,
            Self::Bpm => 40..=250,
        }
    }

    fn message_prefix(self) -> [u8; 4] {
        match self {
            Self::MasterVolume => [0x00, 0x02, 0x00, 0x03],
            Self::Bpm => [0x11, 0x00, 0x00, 0x02],
            Self::PatchVolume => [0x11, 0x00, 0x00, 0x03],
        }
    }
}

impl PatchBank {
    pub fn protocol_byte(self) -> u8 {
        match self {
            Self::Factory => 0x01,
            Self::User => 0x00,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Factory => "F",
            Self::User => "P",
        }
    }
}

pub fn nibbles(value: u32, byte_count: usize) -> Vec<u8> {
    let mut result = Vec::with_capacity(byte_count * 2);
    for byte_index in 0..byte_count {
        let byte = ((value >> (byte_index * 8)) & 0xFF) as u8;
        result.extend([byte >> 4, byte & 0x0F]);
    }
    result
}

fn sysex(data: &[u8]) -> Vec<u8> {
    let mut message = Vec::with_capacity(HEADER.len() + data.len() + 1);
    message.extend(HEADER);
    message.extend(data);
    message.push(0xF7);
    message
}

pub fn patch_message(bank: PatchBank, patch_index: usize) -> Result<Vec<u8>> {
    ensure!(patch_index < 99, "patch index must be between 0 and 98");
    let mut data = vec![0x00, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
    data[5] = bank.protocol_byte();
    data.extend(nibbles(patch_index as u32, 1));
    data.extend([0x00, 0x00]);
    Ok(sysex(&data))
}

pub fn global_control_message(control: GlobalControl, value: u16) -> Result<Vec<u8>> {
    ensure!(
        control.value_range().contains(&value),
        "value {value} is outside the range for {control:?}"
    );
    let mut data = control.message_prefix().to_vec();
    data.extend(nibbles(u32::from(value), 1));
    data.extend([0x00, 0x00]);
    Ok(sysex(&data))
}

pub fn parse_global_control_message(message: &[u8]) -> Option<(GlobalControl, u16)> {
    if message.len() != 18
        || message.get(..HEADER.len()) != Some(HEADER.as_slice())
        || message.get(15..17) != Some(&[0x00, 0x00])
        || message[17] != 0xF7
    {
        return None;
    }

    let control = [
        GlobalControl::MasterVolume,
        GlobalControl::Bpm,
        GlobalControl::PatchVolume,
    ]
    .into_iter()
    .find(|control| message.get(9..13) == Some(control.message_prefix().as_slice()))?;
    let high = message[13];
    let low = message[14];
    if high > 0x0F || low > 0x0F {
        return None;
    }
    let value = u16::from((high << 4) | low);
    control
        .value_range()
        .contains(&value)
        .then_some((control, value))
}

pub fn parse_patch_message(message: &[u8]) -> Option<(PatchBank, usize)> {
    if message.len() < 20 || message.first() != Some(&0xF0) || message.last() != Some(&0xF7) {
        return None;
    }
    if message.get(..HEADER.len()) != Some(HEADER.as_slice()) {
        return None;
    }
    if message.get(9..11) != Some(&[0x00, 0x02]) {
        return None;
    }

    let bank = match message.get(14).copied()? {
        0x00 => PatchBank::User,
        0x01 => PatchBank::Factory,
        _ => return None,
    };
    let high = *message.get(17)?;
    let low = *message.get(18)?;
    if high > 0x0F || low > 0x0F {
        return None;
    }
    let patch_index = usize::from((high << 4) | low);
    (patch_index < 99).then_some((bank, patch_index))
}

pub fn block_enabled_message(block_id: u8, enabled: bool) -> Vec<u8> {
    let mut data = vec![0x10, block_id, 0x00, 0x00];
    data.extend(nibbles(u32::from(enabled), 2));
    sysex(&data)
}

pub fn parse_block_enabled_message(message: &[u8]) -> Option<(u8, bool)> {
    if message.len() != 18
        || message.get(..HEADER.len()) != Some(HEADER.as_slice())
        || message[9] != 0x10
        || message[11..13] != [0x00, 0x00]
        || message[17] != 0xF7
    {
        return None;
    }

    let value_nibbles = &message[13..17];
    if value_nibbles.iter().any(|nibble| *nibble > 0x0F) {
        return None;
    }
    let low_byte = (value_nibbles[0] << 4) | value_nibbles[1];
    let high_byte = (value_nibbles[2] << 4) | value_nibbles[3];
    let value = u16::from(low_byte) | (u16::from(high_byte) << 8);

    match value {
        0 => Some((message[10], false)),
        1 => Some((message[10], true)),
        _ => None,
    }
}

pub fn parse_effect_order_message(message: &[u8]) -> Option<Vec<usize>> {
    if message.len() != 50
        || message.get(..HEADER.len()) != Some(HEADER.as_slice())
        || message.get(9..14) != Some(&[0x11, 0x00, 0x00, 0x01, 0x00])
        || message[49] != 0xF7
    {
        return None;
    }

    let mut positions = Vec::with_capacity(EFFECT_BLOCK_COUNT);
    for index in 0..EFFECT_BLOCK_COUNT {
        let start = 14 + index * 4;
        if message[start + 1] != 0 || message[start + 2] != 0 {
            return None;
        }
        if index + 1 < EFFECT_BLOCK_COUNT && message[start + 3] != 0 {
            return None;
        }

        let position = usize::from(message[start]);
        if position >= EFFECT_BLOCK_COUNT || positions.contains(&position) {
            return None;
        }
        positions.push(position);
    }

    let mut order = vec![0; EFFECT_BLOCK_COUNT];
    for (block_index, position) in positions.into_iter().enumerate() {
        order[position] = block_index;
    }
    Some(order)
}

pub fn effect_order_message(order: &[u8]) -> Result<Vec<u8>> {
    ensure!(
        order.len() == EFFECT_BLOCK_COUNT,
        "pedal order must contain exactly {EFFECT_BLOCK_COUNT} block IDs"
    );

    let mut positions = [0; EFFECT_BLOCK_COUNT];
    let mut seen = [false; EFFECT_BLOCK_COUNT];
    for (position, &block_id) in order.iter().enumerate() {
        ensure!(
            (1..=EFFECT_BLOCK_COUNT as u8).contains(&block_id),
            "unknown effect block ID {block_id}"
        );
        let block_index = usize::from(block_id - 1);
        ensure!(!seen[block_index], "duplicate effect block ID {block_id}");
        seen[block_index] = true;
        positions[block_index] = u8::try_from(position)?;
    }

    let mut data = vec![0x11, 0x00, 0x00, 0x01, 0x00];
    for &position in positions.iter().take(EFFECT_BLOCK_COUNT - 1) {
        data.extend([position, 0x00, 0x00, 0x00]);
    }
    data.extend([positions[EFFECT_BLOCK_COUNT - 1], 0x00, 0x00]);
    Ok(sysex(&data))
}

pub fn effect_type_messages(block_id: u8, type_code: u32) -> Vec<Vec<u8>> {
    let mut data = vec![0x10, block_id, 0x00, 0x01];
    data.extend(nibbles(type_code, 4));
    vec![sysex(&data), block_enabled_message(block_id, true)]
}

pub fn parameter_message(
    block_id: u8,
    type_code: u32,
    parameter_index: usize,
    value: f32,
) -> Result<Vec<u8>> {
    ensure!(value.is_finite(), "parameter value must be finite");
    ensure!(
        parameter_index <= u32::MAX as usize,
        "parameter index is too large"
    );

    let bits = u32::from_be_bytes(value.to_be_bytes());
    let top_16_bits = bits >> 16;
    let mut data = vec![0x10, block_id, 0x00, 0x02];
    data.extend(nibbles(type_code, 4));
    data.extend(nibbles(parameter_index as u32, 4));
    data.extend(nibbles(top_16_bits, 2));
    Ok(sysex(&data))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gp100::Gp100Catalog;

    #[test]
    fn encodes_values_as_low_byte_first_nibbles() {
        assert_eq!(nibbles(0x1234, 2), [0x03, 0x04, 0x01, 0x02]);
    }

    #[test]
    fn encodes_known_patch_and_effect_messages() {
        assert_eq!(
            patch_message(PatchBank::User, 0).unwrap(),
            [
                HEADER.as_slice(),
                &[0x00, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xF7]
            ]
            .concat()
        );
        assert_eq!(
            patch_message(PatchBank::Factory, 98).unwrap(),
            [
                HEADER.as_slice(),
                &[0x00, 0x02, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x06, 0x02, 0x00, 0x00, 0xF7]
            ]
            .concat()
        );
        assert_eq!(
            block_enabled_message(0x02, true),
            [
                HEADER.as_slice(),
                &[0x10, 0x02, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0xF7]
            ]
            .concat()
        );
        let messages = effect_type_messages(0x02, 0x03000000);
        assert_eq!(messages.len(), 2);
        assert_eq!(
            &messages[0][HEADER.len()..messages[0].len() - 1],
            &[0x10, 0x02, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03]
        );
    }

    #[test]
    fn encodes_captured_global_control_message_shapes() {
        assert_eq!(
            global_control_message(GlobalControl::MasterVolume, 99).unwrap(),
            [
                HEADER.as_slice(),
                &[0x00, 0x02, 0x00, 0x03, 0x06, 0x03, 0x00, 0x00, 0xF7]
            ]
            .concat()
        );
        assert_eq!(
            global_control_message(GlobalControl::Bpm, 250).unwrap(),
            [
                HEADER.as_slice(),
                &[0x11, 0x00, 0x00, 0x02, 0x0F, 0x0A, 0x00, 0x00, 0xF7]
            ]
            .concat()
        );
        assert_eq!(
            global_control_message(GlobalControl::PatchVolume, 99).unwrap(),
            [
                HEADER.as_slice(),
                &[0x11, 0x00, 0x00, 0x03, 0x06, 0x03, 0x00, 0x00, 0xF7]
            ]
            .concat()
        );
        assert!(global_control_message(GlobalControl::MasterVolume, 100).is_err());
        assert!(global_control_message(GlobalControl::Bpm, 39).is_err());
        assert!(global_control_message(GlobalControl::PatchVolume, 100).is_err());
    }

    #[test]
    fn parses_captured_global_control_feedback() {
        let master_volume = [
            0xF0, 0x21, 0x25, 0x7F, 0x47, 0x50, 0x2D, 0x64, 0x12, 0x00, 0x02, 0x00, 0x03, 0x06,
            0x03, 0x00, 0x00, 0xF7,
        ];
        let bpm = [
            0xF0, 0x21, 0x25, 0x7F, 0x47, 0x50, 0x2D, 0x64, 0x12, 0x11, 0x00, 0x00, 0x02, 0x0F,
            0x0A, 0x00, 0x00, 0xF7,
        ];
        let patch_volume = [
            0xF0, 0x21, 0x25, 0x7F, 0x47, 0x50, 0x2D, 0x64, 0x12, 0x11, 0x00, 0x00, 0x03, 0x06,
            0x03, 0x00, 0x00, 0xF7,
        ];

        assert_eq!(
            parse_global_control_message(&master_volume),
            Some((GlobalControl::MasterVolume, 99))
        );
        assert_eq!(
            parse_global_control_message(&bpm),
            Some((GlobalControl::Bpm, 250))
        );
        assert_eq!(
            parse_global_control_message(&patch_volume),
            Some((GlobalControl::PatchVolume, 99))
        );
    }

    #[test]
    fn rejects_invalid_global_control_values() {
        let mut bpm_below_range = global_control_message(GlobalControl::Bpm, 40).unwrap();
        bpm_below_range[13..15].copy_from_slice(&[0x02, 0x07]);
        assert_eq!(parse_global_control_message(&bpm_below_range), None);

        let mut invalid_nibble = global_control_message(GlobalControl::MasterVolume, 50).unwrap();
        invalid_nibble[14] = 0x10;
        assert_eq!(parse_global_control_message(&invalid_nibble), None);
    }

    #[test]
    fn parses_captured_block_enabled_and_disabled_messages() {
        let enabled = [
            0xF0, 0x21, 0x25, 0x7F, 0x47, 0x50, 0x2D, 0x64, 0x12, 0x10, 0x01, 0x00, 0x00, 0x00,
            0x01, 0x00, 0x00, 0xF7,
        ];
        let disabled = [
            0xF0, 0x21, 0x25, 0x7F, 0x47, 0x50, 0x2D, 0x64, 0x12, 0x10, 0x09, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0xF7,
        ];

        assert_eq!(parse_block_enabled_message(&enabled), Some((1, true)));
        assert_eq!(parse_block_enabled_message(&disabled), Some((9, false)));
    }

    #[test]
    fn rejects_invalid_block_state_messages() {
        let mut message = block_enabled_message(2, true);
        message[14] = 0x10;
        assert_eq!(parse_block_enabled_message(&message), None);

        let mut message = block_enabled_message(2, true);
        message[14] = 0x02;
        assert_eq!(parse_block_enabled_message(&message), None);
    }

    #[test]
    fn parses_captured_effect_order_changes() {
        let dst_amp_swapped = [
            0xF0, 0x21, 0x25, 0x7F, 0x47, 0x50, 0x2D, 0x64, 0x12, 0x11, 0x00, 0x00, 0x01, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x02, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x03, 0x00,
            0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x05, 0x00, 0x00, 0x00, 0x06, 0x00, 0x00, 0x00,
            0x07, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0xF7,
        ];
        let original_order = [
            0xF0, 0x21, 0x25, 0x7F, 0x47, 0x50, 0x2D, 0x64, 0x12, 0x11, 0x00, 0x00, 0x01, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x02, 0x00, 0x00, 0x00, 0x03, 0x00,
            0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x05, 0x00, 0x00, 0x00, 0x06, 0x00, 0x00, 0x00,
            0x07, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0xF7,
        ];
        let dst_moved_to_end = [
            0xF0, 0x21, 0x25, 0x7F, 0x47, 0x50, 0x2D, 0x64, 0x12, 0x11, 0x00, 0x00, 0x01, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x02, 0x00,
            0x00, 0x00, 0x03, 0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x05, 0x00, 0x00, 0x00,
            0x06, 0x00, 0x00, 0x00, 0x07, 0x00, 0x00, 0xF7,
        ];

        assert_eq!(
            parse_effect_order_message(&dst_amp_swapped),
            Some(vec![0, 2, 1, 3, 4, 5, 6, 7, 8])
        );
        assert_eq!(
            parse_effect_order_message(&original_order),
            Some(vec![0, 1, 2, 3, 4, 5, 6, 7, 8])
        );
        assert_eq!(
            parse_effect_order_message(&dst_moved_to_end),
            Some(vec![0, 2, 3, 4, 5, 6, 7, 8, 1])
        );
    }

    #[test]
    fn encodes_gui_effect_order_changes_in_captured_format() {
        let original_order = [1, 2, 3, 4, 5, 6, 7, 8, 9];
        let message = effect_order_message(&original_order).unwrap();
        assert_eq!(message.len(), 50);
        assert_eq!(&message[9..14], &[0x11, 0x00, 0x00, 0x01, 0x00]);
        assert_eq!(&message[14..18], &[0x00, 0x00, 0x00, 0x00]);
        assert_eq!(&message[46..50], &[0x08, 0x00, 0x00, 0xF7]);
        assert_eq!(
            parse_effect_order_message(&message),
            Some(vec![0, 1, 2, 3, 4, 5, 6, 7, 8])
        );

        let dst_pre_swapped = [2, 1, 3, 4, 5, 6, 7, 8, 9];
        let message = effect_order_message(&dst_pre_swapped).unwrap();
        assert_eq!(
            &message[14..22],
            &[0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]
        );
        assert_eq!(
            parse_effect_order_message(&message),
            Some(vec![1, 0, 2, 3, 4, 5, 6, 7, 8])
        );
    }

    #[test]
    fn rejects_invalid_effect_orders_for_encoding() {
        assert!(effect_order_message(&[1, 2, 3, 4, 5, 6, 7, 8]).is_err());
        assert!(effect_order_message(&[1, 2, 3, 4, 5, 6, 7, 8, 8]).is_err());
        assert!(effect_order_message(&[0, 2, 3, 4, 5, 6, 7, 8, 9]).is_err());
    }

    #[test]
    fn rejects_invalid_effect_order_reports() {
        let mut message = [
            0xF0, 0x21, 0x25, 0x7F, 0x47, 0x50, 0x2D, 0x64, 0x12, 0x11, 0x00, 0x00, 0x01, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x02, 0x00, 0x00, 0x00, 0x03, 0x00,
            0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x05, 0x00, 0x00, 0x00, 0x06, 0x00, 0x00, 0x00,
            0x07, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0xF7,
        ];
        message[18] = 0;
        assert_eq!(parse_effect_order_message(&message), None);
    }

    #[test]
    fn encodes_float_parameter_value_like_python_prototype() {
        let message = parameter_message(0x02, 0, 0, 99.0).unwrap();
        assert_eq!(
            &message[HEADER.len()..message.len() - 1],
            &[
                0x10, 0x02, 0x00, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
                0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x0C, 0x06, 0x04, 0x02
            ]
        );
        assert!(parameter_message(0x02, 0, 0, f32::NAN).is_err());
    }

    #[test]
    fn loads_catalog_and_effect_controls() {
        let catalog = Gp100Catalog::from_json(include_str!("catalog.json")).unwrap();
        assert_eq!(catalog.blocks.len(), 9);
        assert_eq!(
            catalog
                .blocks
                .iter()
                .map(|block| block.types.len())
                .sum::<usize>(),
            165
        );

        let block = catalog
            .blocks
            .iter()
            .find(|block| block.name == "DST")
            .unwrap();
        let effect = block
            .types
            .iter()
            .find(|effect| effect.name == "Penesas")
            .unwrap();
        let controls = catalog.controls_for(block, effect);
        assert_eq!(controls[0].name, "Gain");
        assert_eq!(controls[0].default, 50.0);
    }

    #[test]
    fn rejects_patch_numbers_outside_sysex_range() {
        assert!(patch_message(PatchBank::User, 99).is_err());
    }

    #[test]
    fn parses_user_and_factory_patch_rx_messages() {
        let user = patch_message(PatchBank::User, 98).unwrap();
        assert_eq!(parse_patch_message(&user), Some((PatchBank::User, 98)));
        let factory = patch_message(PatchBank::Factory, 0).unwrap();
        assert_eq!(parse_patch_message(&factory), Some((PatchBank::Factory, 0)));
    }

    #[test]
    fn does_not_parse_effect_order_messages_as_patch_changes() {
        let swapped = [
            0xF0, 0x21, 0x25, 0x7F, 0x47, 0x50, 0x2D, 0x64, 0x12, 0x11, 0x00, 0x00, 0x01, 0x00,
            0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x02, 0x00, 0x00, 0x00, 0x03, 0x00,
            0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x05, 0x00, 0x00, 0x00, 0x06, 0x00, 0x00, 0x00,
            0x07, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0xF7,
        ];
        let restored = [
            0xF0, 0x21, 0x25, 0x7F, 0x47, 0x50, 0x2D, 0x64, 0x12, 0x11, 0x00, 0x00, 0x01, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x02, 0x00, 0x00, 0x00, 0x03, 0x00,
            0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x05, 0x00, 0x00, 0x00, 0x06, 0x00, 0x00, 0x00,
            0x07, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0xF7,
        ];

        assert_eq!(parse_patch_message(&swapped), None);
        assert_eq!(parse_patch_message(&restored), None);
    }

    #[test]
    fn parses_captured_patch_boundaries() {
        let p99 = [
            0xF0, 0x21, 0x25, 0x7F, 0x47, 0x50, 0x2D, 0x64, 0x12, 0x00, 0x02, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x06, 0x02, 0x00, 0x00, 0xF7,
        ];
        assert_eq!(parse_patch_message(&p99), Some((PatchBank::User, 98)));

        let f01 = [
            0xF0, 0x21, 0x25, 0x7F, 0x47, 0x50, 0x2D, 0x64, 0x12, 0x00, 0x02, 0x00, 0x00, 0x00,
            0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xF7,
        ];
        assert_eq!(parse_patch_message(&f01), Some((PatchBank::Factory, 0)));

        let f99 = [
            0xF0, 0x21, 0x25, 0x7F, 0x47, 0x50, 0x2D, 0x64, 0x12, 0x00, 0x02, 0x00, 0x00, 0x00,
            0x01, 0x00, 0x00, 0x06, 0x02, 0x00, 0x00, 0xF7,
        ];
        assert_eq!(parse_patch_message(&f99), Some((PatchBank::Factory, 98)));

        let p01 = [
            0xF0, 0x21, 0x25, 0x7F, 0x47, 0x50, 0x2D, 0x64, 0x12, 0x00, 0x02, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xF7,
        ];
        assert_eq!(parse_patch_message(&p01), Some((PatchBank::User, 0)));
    }
}
