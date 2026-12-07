const BASE_HEADER: [u8; 8] = [0xF0, 0x21, 0x25, 0x7F, 0x47, 0x50, 0x2D, 0x64];
pub const USER_PRESET_COUNT: usize = 99;
pub const PRESET_CHUNK_COUNT: u8 = 9;
pub const PRESET_CHUNK_NIBBLE_COUNT: usize = 192;
pub const FINAL_PRESET_CHUNK_NIBBLE_COUNT: usize = 28;

#[derive(Debug, PartialEq, Eq)]
pub enum StartupResponse<'a> {
    Handshake,
    SystemSettings,
    GlobalSettings,
    UserPresetHeader {
        index: u8,
    },
    UserPresetChunk {
        index: u8,
        chunk: u8,
        data: &'a [u8],
    },
    UserPresetEnd {
        index: u8,
    },
}

pub fn handshake_request() -> Vec<u8> {
    host_request(&[0x12, 0x00, 0x00, 0x00])
}

pub fn system_settings_request() -> Vec<u8> {
    host_request(&[0x13, 0x00, 0x00, 0x00])
}

pub fn global_settings_request() -> Vec<u8> {
    host_request(&[0x13, 0x02, 0x00, 0x07])
}

pub fn user_preset_request(index: u8) -> Option<Vec<u8>> {
    valid_preset_index(index).then(|| host_request(&[0x13, 0x01, 0x00, 0x00, 0x01, index]))
}

pub fn user_preset_ready(index: u8) -> Option<Vec<u8>> {
    valid_preset_index(index).then(|| device_command(&[0x13, 0x01, 0x00, 0x02, 0x01, index, 0x01]))
}

pub fn user_preset_chunk_ack(index: u8, chunk: u8) -> Option<Vec<u8>> {
    (valid_preset_index(index) && chunk < PRESET_CHUNK_COUNT)
        .then(|| device_command(&[0x13, 0x01, 0x00, 0x04, 0x01, index, 0x00, chunk, 0x01]))
}

pub fn parse_startup_response(message: &[u8]) -> Option<StartupResponse<'_>> {
    if message.len() < BASE_HEADER.len() + 2
        || message.get(..BASE_HEADER.len()) != Some(BASE_HEADER.as_slice())
        || message.last() != Some(&0xF7)
    {
        return None;
    }

    let payload = &message[BASE_HEADER.len()..message.len() - 1];
    match payload {
        [0x12, 0x12, 0x00, 0x00, 0x00, 0x01, 0x00] => Some(StartupResponse::Handshake),
        [0x12, 0x13, 0x00, 0x00, 0x00, ..] => Some(StartupResponse::SystemSettings),
        [0x12, 0x13, 0x02, 0x00, 0x07, ..] => Some(StartupResponse::GlobalSettings),
        [0x12, 0x13, 0x01, 0x00, 0x01, 0x01, index, 0x0C, 0x1C, 0x01, 0x40]
            if valid_preset_index(*index) =>
        {
            Some(StartupResponse::UserPresetHeader { index: *index })
        }
        [0x12, 0x13, 0x01, 0x00, 0x03, 0x01, index, 0x00, chunk, data @ ..]
            if valid_preset_index(*index)
                && *chunk < PRESET_CHUNK_COUNT
                && data.len()
                    == if *chunk + 1 == PRESET_CHUNK_COUNT {
                        FINAL_PRESET_CHUNK_NIBBLE_COUNT
                    } else {
                        PRESET_CHUNK_NIBBLE_COUNT
                    }
                && data.iter().all(|nibble| *nibble <= 0x0F) =>
        {
            Some(StartupResponse::UserPresetChunk {
                index: *index,
                chunk: *chunk,
                data,
            })
        }
        [0x12, 0x13, 0x01, 0x00, 0x05, 0x01, index, 0x00, 0x09] if valid_preset_index(*index) => {
            Some(StartupResponse::UserPresetEnd { index: *index })
        }
        _ => None,
    }
}

pub fn decode_user_preset_name(first_chunk: &[u8]) -> Option<String> {
    if first_chunk.len() != PRESET_CHUNK_NIBBLE_COUNT
        || first_chunk.iter().any(|nibble| *nibble > 0x0F)
    {
        return None;
    }

    let name_bytes: Vec<u8> = first_chunk[4..36]
        .chunks_exact(2)
        .map(|pair| (pair[0] << 4) | pair[1])
        .take_while(|byte| *byte != 0)
        .collect();
    if name_bytes.is_empty() || name_bytes.iter().any(|byte| !(0x20..=0x7E).contains(byte)) {
        return None;
    }

    String::from_utf8(name_bytes).ok()
}

fn valid_preset_index(index: u8) -> bool {
    usize::from(index) < USER_PRESET_COUNT
}

fn host_request(data: &[u8]) -> Vec<u8> {
    message(0x11, data)
}

fn device_command(data: &[u8]) -> Vec<u8> {
    message(0x12, data)
}

fn message(direction: u8, data: &[u8]) -> Vec<u8> {
    let mut message = Vec::with_capacity(BASE_HEADER.len() + data.len() + 2);
    message.extend(BASE_HEADER);
    message.push(direction);
    message.extend(data);
    message.push(0xF7);
    message
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_startup_handshake_and_preset_transfer_messages() {
        assert_eq!(
            handshake_request(),
            [
                BASE_HEADER.as_slice(),
                &[0x11, 0x12, 0x00, 0x00, 0x00, 0xF7]
            ]
            .concat()
        );
        assert_eq!(
            user_preset_request(98).unwrap(),
            [
                BASE_HEADER.as_slice(),
                &[0x11, 0x13, 0x01, 0x00, 0x00, 0x01, 0x62, 0xF7]
            ]
            .concat()
        );
        assert_eq!(
            user_preset_ready(0).unwrap(),
            [
                BASE_HEADER.as_slice(),
                &[0x12, 0x13, 0x01, 0x00, 0x02, 0x01, 0x00, 0x01, 0xF7]
            ]
            .concat()
        );
        assert_eq!(
            user_preset_chunk_ack(0, 8).unwrap(),
            [
                BASE_HEADER.as_slice(),
                &[0x12, 0x13, 0x01, 0x00, 0x04, 0x01, 0x00, 0x00, 0x08, 0x01, 0xF7]
            ]
            .concat()
        );
        assert!(user_preset_request(99).is_none());
    }

    #[test]
    fn parses_captured_preset_transfer_frames_and_name() {
        let header = [
            BASE_HEADER.as_slice(),
            &[
                0x12, 0x13, 0x01, 0x00, 0x01, 0x01, 0x00, 0x0C, 0x1C, 0x01, 0x40, 0xF7,
            ],
        ]
        .concat();
        assert_eq!(
            parse_startup_response(&header),
            Some(StartupResponse::UserPresetHeader { index: 0 })
        );

        let mut data = vec![0; PRESET_CHUNK_NIBBLE_COUNT];
        for (pair, byte) in data[4..36].chunks_exact_mut(2).zip(b"It's GP100\0") {
            pair[0] = byte >> 4;
            pair[1] = byte & 0x0F;
        }
        let mut chunk = vec![0x12, 0x13, 0x01, 0x00, 0x03, 0x01, 0x00, 0x00, 0x00];
        chunk.extend(&data);
        let chunk = message(0x12, &chunk[1..]);
        assert!(matches!(
            parse_startup_response(&chunk),
            Some(StartupResponse::UserPresetChunk {
                index: 0,
                chunk: 0,
                ..
            })
        ));
        assert_eq!(
            decode_user_preset_name(&data),
            Some("It's GP100".to_owned())
        );

        let end = message(0x12, &[0x13, 0x01, 0x00, 0x05, 0x01, 0x00, 0x00, 0x09]);
        assert_eq!(
            parse_startup_response(&end),
            Some(StartupResponse::UserPresetEnd { index: 0 })
        );
    }

    #[test]
    fn parses_captured_short_final_preset_chunk() {
        let chunk = message(
            0x12,
            &[
                &[0x13, 0x01, 0x00, 0x03, 0x01, 0x00, 0x00, 0x08][..],
                &[
                    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
                    0x00, 0x00, 0x00, 0x01, 0x02, 0x00, 0x00, 0x0E, 0x0E, 0x0A, 0x09, 0x02, 0x00,
                    0x03, 0x06,
                ][..],
            ]
            .concat(),
        );
        assert_eq!(
            parse_startup_response(&chunk),
            Some(StartupResponse::UserPresetChunk {
                index: 0,
                chunk: 8,
                data: &chunk[17..chunk.len() - 1],
            })
        );
    }

    #[test]
    fn rejects_invalid_chunk_data_and_non_ascii_names() {
        let mut chunk_data = vec![0x13, 0x01, 0x00, 0x03, 0x01, 0x00, 0x00, 0x00];
        chunk_data.extend(vec![0; PRESET_CHUNK_NIBBLE_COUNT]);
        let mut chunk = message(0x12, &chunk_data);
        assert!(matches!(
            parse_startup_response(&chunk),
            Some(StartupResponse::UserPresetChunk { .. })
        ));
        chunk[20] = 0x10;
        assert_eq!(parse_startup_response(&chunk), None);

        let mut invalid_name = vec![0; PRESET_CHUNK_NIBBLE_COUNT];
        invalid_name[4] = 0x0F;
        invalid_name[5] = 0x0F;
        assert_eq!(decode_user_preset_name(&invalid_name), None);
    }
}
