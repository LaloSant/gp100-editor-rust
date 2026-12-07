mod startup_sync;
mod state;
mod ui;

use crate::gp100::{self, Gp100Catalog, PatchBank};
use crate::midi::{self, MidiDevice, MidiSession};
use eframe::{egui, App, Frame};
use startup_sync::StartupSync;
use state::{BlockState, EditorCommand, GlobalControlValues, PatchSelection};
use std::collections::VecDeque;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const CATALOG_JSON: &str = include_str!("../gp100/catalog.json");
const MAX_DEBUG_ENTRIES: usize = 500;

pub struct Gp100App {
    catalog: Option<Gp100Catalog>,
    startup_error: Option<String>,
    last_error: Option<String>,
    block_states: Vec<BlockState>,
    pedal_order: Vec<usize>,
    selected_block: usize,
    global_controls: GlobalControlValues,
    midi_devices: Vec<MidiDevice>,
    selected_device: Option<usize>,
    session: Option<MidiSession>,
    startup_sync: Option<StartupSync>,
    user_preset_names: Vec<Option<String>>,
    selected_patch: PatchSelection,
    debug_log: VecDeque<String>,
}

impl Gp100App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        ui::theme::apply(&cc.egui_ctx);

        let (catalog, startup_error) = match Gp100Catalog::from_json(CATALOG_JSON) {
            Ok(catalog) => (Some(catalog), None),
            Err(error) => (
                None,
                Some(format!("Failed to load effect catalog: {error:#}")),
            ),
        };
        let block_states = catalog
            .as_ref()
            .map(|catalog| {
                catalog
                    .blocks
                    .iter()
                    .map(|block| BlockState::new(catalog, block))
                    .collect()
            })
            .unwrap_or_default();
        let pedal_order = catalog
            .as_ref()
            .map(|catalog| (0..catalog.blocks.len()).collect())
            .unwrap_or_default();

        let mut app = Self {
            catalog,
            startup_error: startup_error.clone(),
            last_error: startup_error,
            block_states,
            pedal_order,
            selected_block: 0,
            global_controls: GlobalControlValues::default(),
            midi_devices: Vec::new(),
            selected_device: None,
            session: None,
            startup_sync: None,
            user_preset_names: vec![None; gp100::startup::USER_PRESET_COUNT],
            selected_patch: PatchSelection {
                bank: PatchBank::User,
                index: 0,
            },
            debug_log: VecDeque::new(),
        };
        app.refresh_devices();
        app
    }

    fn refresh_devices(&mut self) {
        let selected_name = self
            .selected_device
            .and_then(|index| self.midi_devices.get(index))
            .map(|device| device.name.clone());
        match midi::list_midi_devices() {
            Ok(devices) => {
                self.selected_device = selected_name
                    .as_ref()
                    .and_then(|name| devices.iter().position(|device| &device.name == name))
                    .or_else(|| (!devices.is_empty()).then_some(0));
                self.midi_devices = devices;
                self.last_error = None;
                self.push_debug(format!(
                    "MIDI: found {} paired device(s)",
                    self.midi_devices.len()
                ));
            }
            Err(error) => {
                self.midi_devices.clear();
                self.selected_device = None;
                let message = format!("Failed to list MIDI devices: {error:#}");
                self.last_error = Some(message.clone());
                self.push_debug(format!("ERROR: {message}"));
            }
        }
    }

    fn toggle_connection(&mut self) {
        if self.session.is_some() {
            self.session = None;
            self.startup_sync = None;
            self.last_error = None;
            self.push_debug("MIDI: disconnected");
            return;
        }
        let Some(device) = self
            .selected_device
            .and_then(|index| self.midi_devices.get(index))
            .cloned()
        else {
            let message = "No paired MIDI device selected".to_owned();
            self.last_error = Some(message.clone());
            self.push_debug(format!("ERROR: {message}"));
            return;
        };
        self.push_debug(format!("MIDI: connecting to {}", device.name));
        match midi::connect(&device) {
            Ok(session) => {
                self.session = Some(session);
                self.last_error = None;
                self.push_debug(format!("MIDI: connected to {}", device.name));
                let (sync, messages) = StartupSync::begin(Instant::now());
                self.startup_sync = Some(sync);
                self.send_startup_messages(messages);
            }
            Err(error) => {
                let message = format!("Failed to connect: {error:#}");
                self.last_error = Some(message.clone());
                self.push_debug(format!("ERROR: {message}"));
            }
        }
    }

    fn send_command(&mut self, command: EditorCommand) {
        let description = match &command {
            EditorCommand::Patch(patch) => {
                format!("Patch {}{:02}", patch.bank.label(), patch.index + 1)
            }
            EditorCommand::GlobalControl { control, value } => {
                format!("{control:?} -> {value}")
            }
            EditorCommand::EffectOrder(order) => format!("Pedal order -> {order:?}"),
            EditorCommand::BlockEnabled { block_id, enabled } => {
                format!("Block {block_id} {}", if *enabled { "ON" } else { "OFF" })
            }
            EditorCommand::EffectType {
                block_id,
                type_code,
            } => format!("Block {block_id} type 0x{type_code:08X}"),
            EditorCommand::Parameter {
                block_id,
                parameter_index,
                ..
            } => format!("Block {block_id} parameter {parameter_index}"),
        };

        let messages = match command {
            EditorCommand::Patch(patch) => {
                gp100::patch_message(patch.bank, patch.index).map(|message| vec![message])
            }
            EditorCommand::GlobalControl { control, value } => {
                gp100::global_control_message(control, value).map(|message| vec![message])
            }
            EditorCommand::EffectOrder(order) => {
                gp100::effect_order_message(&order).map(|message| vec![message])
            }
            EditorCommand::BlockEnabled { block_id, enabled } => {
                Ok(vec![gp100::block_enabled_message(block_id, enabled)])
            }
            EditorCommand::EffectType {
                block_id,
                type_code,
            } => Ok(gp100::effect_type_messages(block_id, type_code)),
            EditorCommand::Parameter {
                block_id,
                type_code,
                parameter_index,
                value,
            } => gp100::parameter_message(block_id, type_code, parameter_index, value)
                .map(|message| vec![message]),
        };

        let messages = match messages {
            Ok(messages) => messages,
            Err(error) => {
                let message = format!("{description} failed: {error:#}");
                self.last_error = Some(message.clone());
                self.push_debug(format!("ERROR: {message}"));
                return;
            }
        };

        let mut debug_entries = Vec::new();
        let mut send_error = None;
        if let Some(session) = self.session.as_mut() {
            for message in messages {
                let bytes = format_bytes(&message);
                match session.send(&message) {
                    Ok(()) => debug_entries.push(format!("TX {description}: {bytes}")),
                    Err(error) => {
                        let message = format!("TX failed for {description}: {error:#}");
                        debug_entries.push(format!("ERROR: {message}; bytes: {bytes}"));
                        send_error = Some(message);
                        break;
                    }
                }
            }
        } else {
            for message in messages {
                self.push_debug(format!(
                    "TX skipped (offline) {description}: {}",
                    format_bytes(&message)
                ));
            }
        }
        for entry in debug_entries {
            self.push_debug(entry);
        }
        if let Some(error) = send_error {
            self.last_error = Some(error);
        }
    }

    fn poll_midi(&mut self) {
        self.check_startup_timeout();
        let messages: Vec<Vec<u8>> = self
            .session
            .as_ref()
            .map(|session| session.received_messages.try_iter().collect())
            .unwrap_or_default();
        for message in messages {
            let startup_update = self
                .startup_sync
                .as_mut()
                .map(|sync| sync.on_message(&message, Instant::now()))
                .unwrap_or_default();
            if let Some((index, name)) = startup_update.preset_name.as_ref() {
                if let Some(slot) = self.user_preset_names.get_mut(*index) {
                    *slot = Some(name.clone());
                }
                if (index + 1) % 10 == 0 || index + 1 == gp100::startup::USER_PRESET_COUNT {
                    self.push_debug(format!(
                        "MIDI sync: loaded user preset names {}/{}",
                        index + 1,
                        gp100::startup::USER_PRESET_COUNT
                    ));
                }
            }
            for outgoing in startup_update.outgoing {
                self.send_startup_message(outgoing);
            }

            let patch = gp100::parse_patch_message(&message);
            let block_state = gp100::parse_block_enabled_message(&message);
            let pedal_order = gp100::parse_effect_order_message(&message);
            let global_control = gp100::parse_global_control_message(&message);
            if let Some((bank, index)) = patch {
                self.selected_patch = PatchSelection { bank, index };
            }
            if let Some((block_id, enabled)) = block_state {
                if let Some(index) = self.catalog.as_ref().and_then(|catalog| {
                    catalog.blocks.iter().position(|block| block.id == block_id)
                }) {
                    self.block_states[index].enabled = enabled;
                }
            }
            if let Some(order) = pedal_order.as_ref() {
                if self
                    .catalog
                    .as_ref()
                    .is_some_and(|catalog| order.len() == catalog.blocks.len())
                {
                    self.pedal_order.clone_from(order);
                }
            }
            if let Some((control, value)) = global_control {
                self.global_controls.set(control, value);
            }
            let mut entry = format!("RX: {}", format_bytes(&message));
            if let Some((bank, index)) = patch {
                entry.push_str(&format!(" (selected {}{:02})", bank.label(), index + 1));
            }
            if let Some((block_id, enabled)) = block_state {
                let block_name = self.catalog.as_ref().and_then(|catalog| {
                    catalog
                        .blocks
                        .iter()
                        .find(|block| block.id == block_id)
                        .map(|block| block.name.as_str())
                });
                entry.push_str(&format!(
                    " ({} {})",
                    block_name.unwrap_or("block"),
                    if enabled { "ON" } else { "OFF" }
                ));
            }
            if pedal_order.is_some() {
                entry.push_str(" (pedal order updated)");
            }
            if let Some((control, value)) = global_control {
                entry.push_str(&format!(" ({control:?} = {value})"));
            }
            if !startup_update.consumed {
                self.push_debug(entry);
            }
            if startup_update.completed {
                if let Some(sync) = self.startup_sync.take() {
                    self.user_preset_names = sync.preset_names().to_vec();
                }
                self.push_debug("MIDI sync: loaded all 99 user preset names");
            }
        }
    }

    fn send_startup_messages(&mut self, messages: Vec<Vec<u8>>) {
        for message in messages {
            self.send_startup_message(message);
            if self
                .startup_sync
                .as_ref()
                .is_some_and(|sync| !sync.is_active())
            {
                break;
            }
        }
    }

    fn send_startup_message(&mut self, message: Vec<u8>) {
        let is_chunk_ack = message.get(12) == Some(&0x04);
        let is_preset_request = message.get(8) == Some(&0x11)
            && message.get(9..14) == Some(&[0x13, 0x01, 0x00, 0x00, 0x01]);
        let log_preset_request = is_preset_request
            && message
                .get(14)
                .is_some_and(|index| usize::from(*index) % 10 == 0);
        let log_message = !is_chunk_ack && (!is_preset_request || log_preset_request);
        if let Some(session) = self.session.as_mut() {
            match session.send(&message) {
                Ok(()) => {
                    if log_message {
                        self.push_debug(format!("TX startup: {}", format_bytes(&message)));
                    }
                }
                Err(error) => {
                    let error = format!("Startup sync send failed: {error:#}");
                    if let Some(sync) = self.startup_sync.as_mut() {
                        sync.fail(error.clone());
                    }
                    self.last_error = Some(error.clone());
                    self.push_debug(format!("ERROR: {error}"));
                }
            }
        }
    }

    fn check_startup_timeout(&mut self) {
        let now = Instant::now();
        if let Some(sync) = self.startup_sync.as_mut() {
            sync.check_timeout(now);
        }
        if let Some(error) = self
            .startup_sync
            .as_ref()
            .and_then(StartupSync::failure)
            .map(str::to_owned)
        {
            self.startup_sync = None;
            self.last_error = Some(error.clone());
            self.push_debug(format!("ERROR: {error}"));
        }
    }

    fn push_debug(&mut self, entry: impl Into<String>) {
        if self.debug_log.len() == MAX_DEBUG_ENTRIES {
            self.debug_log.pop_front();
        }
        let entry = entry.into();
        self.debug_log
            .push_back(format!("{} {entry}", format_timestamp(SystemTime::now())));
    }

    fn draw_panels(&mut self, ctx: &egui::Context) {
        if let Some(sync) = self.startup_sync.as_ref() {
            if sync.is_active() {
                let (completed, total, status) = sync.progress();
                ui::startup_modal::draw(ctx, completed, total, &status);
                return;
            }
        }

        let mut commands = Vec::new();
        let header_action = ui::header::draw(
            ctx,
            &self.midi_devices,
            &mut self.selected_device,
            self.session.is_some(),
        );
        match header_action {
            ui::header::HeaderAction::Refresh => self.refresh_devices(),
            ui::header::HeaderAction::ToggleConnection => self.toggle_connection(),
            ui::header::HeaderAction::None => {}
        }

        commands.extend(ui::global_controls::draw(ctx, &mut self.global_controls));

        if let Some(catalog) = self.catalog.as_ref() {
            egui::TopBottomPanel::bottom("pedalboard")
                .resizable(false)
                .default_height(184.0)
                .show(ctx, |ui| {
                    let (selected_block, pedal_commands) = ui::pedalboard::draw(
                        ui,
                        catalog,
                        &mut self.block_states,
                        &mut self.pedal_order,
                        self.selected_block,
                    );
                    self.selected_block = selected_block;
                    commands.extend(pedal_commands);
                });

            egui::SidePanel::right("patch_browser")
                .resizable(true)
                .default_width(290.0)
                .min_width(220.0)
                .show(ctx, |ui| {
                    commands.extend(ui::patch_browser::draw(
                        ui,
                        &mut self.selected_patch,
                        &self.user_preset_names,
                    ));
                });
        }

        egui::CentralPanel::default().show(ctx, |ui| {
            if let Some(error) = &self.startup_error {
                ui.colored_label(egui::Color32::LIGHT_RED, error);
            }
            if let Some(error) = self
                .last_error
                .as_deref()
                .filter(|error| Some(*error) != self.startup_error.as_deref())
            {
                ui.colored_label(egui::Color32::LIGHT_RED, error);
            }

            if let Some(catalog) = self.catalog.as_ref() {
                if let Some(block) = catalog.blocks.get(self.selected_block) {
                    ui::effect_editor::draw(
                        ui,
                        self.selected_block,
                        block,
                        &mut self.block_states[self.selected_block],
                        catalog,
                    )
                    .into_iter()
                    .for_each(|command| commands.push(command));
                }
            }
            ui.add_space(12.0);
            ui::midi_debug::draw(ui, &mut self.debug_log);
        });
        for command in commands {
            self.send_command(command);
        }
    }
}

fn format_bytes(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|byte| format!("{byte:02X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn format_timestamp(time: SystemTime) -> String {
    match time.duration_since(UNIX_EPOCH) {
        Ok(duration) => format!("[{}.{:03}]", duration.as_secs(), duration.subsec_millis()),
        Err(_) => "[timestamp unavailable]".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::{format_bytes, format_timestamp};
    use std::time::{Duration, UNIX_EPOCH};

    #[test]
    fn formats_midi_bytes_as_uppercase_hex() {
        assert_eq!(format_bytes(&[0xF0, 0x21, 0x0A, 0xF7]), "F0 21 0A F7");
    }

    #[test]
    fn formats_debug_timestamps_as_unix_seconds_with_milliseconds() {
        let timestamp = UNIX_EPOCH + Duration::new(1_234, 56_789_000);
        assert_eq!(format_timestamp(timestamp), "[1234.056]");
    }
}

impl App for Gp100App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut Frame) {
        self.poll_midi();
        self.draw_panels(ctx);
        if self.session.is_some() {
            ctx.request_repaint_after(Duration::from_millis(40));
        }
    }
}
