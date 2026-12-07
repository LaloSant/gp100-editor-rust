use crate::gp100::startup::{self, StartupResponse, PRESET_CHUNK_COUNT, USER_PRESET_COUNT};
use std::time::{Duration, Instant};

const RESPONSE_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Handshake,
    SystemSettings,
    GlobalSettings,
    PresetHeader,
    PresetChunk,
    PresetEnd,
    Complete,
    Failed,
}

pub(super) struct StartupSync {
    phase: Phase,
    last_progress: Instant,
    current_preset: u8,
    next_chunk: u8,
    first_chunk: Option<Vec<u8>>,
    preset_names: Vec<Option<String>>,
    completed_presets: usize,
    failure: Option<String>,
}

#[derive(Default)]
pub(super) struct StartupUpdate {
    pub(super) outgoing: Vec<Vec<u8>>,
    pub(super) preset_name: Option<(usize, String)>,
    pub(super) consumed: bool,
    pub(super) completed: bool,
}

impl StartupSync {
    pub(super) fn begin(now: Instant) -> (Self, Vec<Vec<u8>>) {
        (
            Self {
                phase: Phase::Handshake,
                last_progress: now,
                current_preset: 0,
                next_chunk: 0,
                first_chunk: None,
                preset_names: vec![None; USER_PRESET_COUNT],
                completed_presets: 0,
                failure: None,
            },
            vec![startup::handshake_request()],
        )
    }

    pub(super) fn on_message(&mut self, message: &[u8], now: Instant) -> StartupUpdate {
        let Some(response) = startup::parse_startup_response(message) else {
            return StartupUpdate::default();
        };
        let mut update = StartupUpdate {
            consumed: true,
            ..StartupUpdate::default()
        };

        match (&self.phase, response) {
            (Phase::Handshake, StartupResponse::Handshake) => {
                self.phase = Phase::SystemSettings;
                update.outgoing.push(startup::system_settings_request());
                self.last_progress = now;
            }
            (Phase::SystemSettings, StartupResponse::SystemSettings) => {
                self.phase = Phase::GlobalSettings;
                update.outgoing.push(startup::global_settings_request());
                self.last_progress = now;
            }
            (Phase::GlobalSettings, StartupResponse::GlobalSettings) => {
                self.phase = Phase::PresetHeader;
                self.current_preset = 0;
                update
                    .outgoing
                    .push(startup::user_preset_request(self.current_preset).unwrap());
                self.last_progress = now;
            }
            (Phase::PresetHeader, StartupResponse::UserPresetHeader { index })
                if index == self.current_preset =>
            {
                self.phase = Phase::PresetChunk;
                self.next_chunk = 0;
                self.first_chunk = None;
                update
                    .outgoing
                    .push(startup::user_preset_ready(index).unwrap());
                self.last_progress = now;
            }
            (Phase::PresetChunk, StartupResponse::UserPresetHeader { index })
                if index == self.current_preset && self.next_chunk == 0 =>
            {
                update
                    .outgoing
                    .push(startup::user_preset_ready(index).unwrap());
                self.last_progress = now;
            }
            (Phase::PresetChunk, StartupResponse::UserPresetChunk { index, chunk, data })
                if index == self.current_preset && chunk == self.next_chunk =>
            {
                if chunk == 0 {
                    self.first_chunk = Some(data.to_vec());
                }
                update
                    .outgoing
                    .push(startup::user_preset_chunk_ack(index, chunk).unwrap());
                self.next_chunk += 1;
                if self.next_chunk == PRESET_CHUNK_COUNT {
                    self.phase = Phase::PresetEnd;
                }
                self.last_progress = now;
            }
            (Phase::PresetEnd, StartupResponse::UserPresetEnd { index })
                if index == self.current_preset =>
            {
                if let Some(name) = self
                    .first_chunk
                    .as_deref()
                    .and_then(startup::decode_user_preset_name)
                {
                    self.preset_names[usize::from(index)] = Some(name.clone());
                    update.preset_name = Some((usize::from(index), name));
                }
                self.completed_presets += 1;
                if usize::from(index) + 1 == USER_PRESET_COUNT {
                    self.phase = Phase::Complete;
                    update.completed = true;
                } else {
                    self.current_preset = index + 1;
                    self.phase = Phase::PresetHeader;
                    self.next_chunk = 0;
                    update
                        .outgoing
                        .push(startup::user_preset_request(self.current_preset).unwrap());
                }
                self.last_progress = now;
            }
            _ => {}
        }

        update
    }

    pub(super) fn check_timeout(&mut self, now: Instant) -> bool {
        if self.is_active() && now.duration_since(self.last_progress) >= RESPONSE_TIMEOUT {
            let phase = match self.phase {
                Phase::Handshake => "device handshake",
                Phase::SystemSettings => "system settings",
                Phase::GlobalSettings => "global settings",
                Phase::PresetHeader => "preset header",
                Phase::PresetChunk => "preset data",
                Phase::PresetEnd => "preset completion",
                Phase::Complete | Phase::Failed => return false,
            };
            self.fail(format!(
                "Startup synchronization timed out waiting for {phase}"
            ));
            return true;
        }
        false
    }

    pub(super) fn fail(&mut self, error: String) {
        self.failure = Some(error);
        self.phase = Phase::Failed;
    }

    pub(super) fn is_active(&self) -> bool {
        !matches!(self.phase, Phase::Complete | Phase::Failed)
    }

    pub(super) fn failure(&self) -> Option<&str> {
        self.failure.as_deref()
    }

    pub(super) fn progress(&self) -> (f32, usize, String) {
        let status = match self.phase {
            Phase::Handshake => "Waiting for device handshake".to_owned(),
            Phase::SystemSettings => "Reading device settings".to_owned(),
            Phase::GlobalSettings => "Reading global controls".to_owned(),
            Phase::PresetHeader | Phase::PresetChunk | Phase::PresetEnd => format!(
                "Loading user presets: P{:02} ({}/{USER_PRESET_COUNT}), data chunk {}/{}",
                self.current_preset + 1,
                self.completed_presets,
                self.next_chunk,
                PRESET_CHUNK_COUNT
            ),
            Phase::Complete => "Startup synchronization complete".to_owned(),
            Phase::Failed => "Startup synchronization failed".to_owned(),
        };
        let current_preset_progress = if matches!(self.phase, Phase::PresetChunk | Phase::PresetEnd)
        {
            self.next_chunk as f32 / f32::from(PRESET_CHUNK_COUNT)
        } else {
            0.0
        };
        (
            self.completed_presets as f32 + current_preset_progress,
            USER_PRESET_COUNT,
            status,
        )
    }

    pub(super) fn preset_names(&self) -> &[Option<String>] {
        &self.preset_names
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE_HEADER: [u8; 8] = [0xF0, 0x21, 0x25, 0x7F, 0x47, 0x50, 0x2D, 0x64];

    fn response(payload: &[u8]) -> Vec<u8> {
        [BASE_HEADER.as_slice(), &[0x12], payload, &[0xF7]].concat()
    }

    fn preset_header(index: u8) -> Vec<u8> {
        response(&[0x13, 0x01, 0x00, 0x01, 0x01, index, 0x0C, 0x1C, 0x01, 0x40])
    }

    fn preset_chunk(index: u8, chunk: u8, name: Option<&str>) -> Vec<u8> {
        let data_len = if chunk + 1 == PRESET_CHUNK_COUNT {
            startup::FINAL_PRESET_CHUNK_NIBBLE_COUNT
        } else {
            startup::PRESET_CHUNK_NIBBLE_COUNT
        };
        let mut data = vec![0; data_len];
        if let Some(name) = name {
            for (pair, byte) in data[4..36]
                .chunks_exact_mut(2)
                .zip(name.bytes().chain(std::iter::once(0)))
            {
                pair[0] = byte >> 4;
                pair[1] = byte & 0x0F;
            }
        }
        [
            BASE_HEADER.as_slice(),
            &[0x12, 0x13, 0x01, 0x00, 0x03, 0x01, index, 0x00, chunk],
            data.as_slice(),
            &[0xF7],
        ]
        .concat()
    }

    fn finish_preset(sync: &mut StartupSync, index: u8, name: &str, now: Instant) {
        let header = sync.on_message(&preset_header(index), now);
        assert_eq!(
            header.outgoing,
            [startup::user_preset_ready(index).unwrap()]
        );
        let duplicate_header = sync.on_message(&preset_header(index), now);
        assert_eq!(
            duplicate_header.outgoing,
            [startup::user_preset_ready(index).unwrap()]
        );
        for chunk in 0..PRESET_CHUNK_COUNT {
            let frame = preset_chunk(index, chunk, (chunk == 0).then_some(name));
            let data = sync.on_message(&frame, now + Duration::from_millis(u64::from(chunk) + 1));
            assert_eq!(data.outgoing.len(), 1);
        }
        let end = response(&[0x13, 0x01, 0x00, 0x05, 0x01, index, 0x00, 0x09]);
        sync.on_message(&end, now + Duration::from_millis(20));
    }

    #[test]
    fn runs_startup_sync_and_collects_all_user_preset_names() {
        let now = Instant::now();
        let (mut sync, outgoing) = StartupSync::begin(now);
        assert_eq!(outgoing, [startup::handshake_request()]);

        let handshake = response(&[0x12, 0x00, 0x00, 0x00, 0x01, 0x00]);
        assert_eq!(
            sync.on_message(&handshake, now).outgoing,
            [startup::system_settings_request()]
        );
        let system_settings = response(&[0x13, 0x00, 0x00, 0x00, 0x01]);
        assert_eq!(
            sync.on_message(&system_settings, now).outgoing,
            [startup::global_settings_request()]
        );
        let global_settings = response(&[0x13, 0x02, 0x00, 0x07, 0x01]);
        assert_eq!(
            sync.on_message(&global_settings, now).outgoing,
            [startup::user_preset_request(0).unwrap()]
        );

        for index in 0..USER_PRESET_COUNT as u8 {
            let name = format!("Preset {index:02}");
            finish_preset(&mut sync, index, &name, now);
        }

        assert!(!sync.is_active());
        assert_eq!(sync.progress().0, USER_PRESET_COUNT as f32);
        assert_eq!(sync.preset_names()[0].as_deref(), Some("Preset 00"));
        assert_eq!(sync.preset_names()[98].as_deref(), Some("Preset 98"));
    }

    #[test]
    fn fails_clearly_if_the_device_stops_responding() {
        let now = Instant::now();
        let (mut sync, _) = StartupSync::begin(now);
        assert!(sync.check_timeout(now + RESPONSE_TIMEOUT));
        assert!(sync.failure().unwrap().contains("handshake"));
        assert!(!sync.is_active());
    }
}
