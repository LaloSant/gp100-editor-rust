# Investigating GP-100 startup synchronization

## Question

The original Windows editor's loading delay may include a device handshake or state synchronization, but the delay alone cannot establish that it retrieves pedal order, preset names, or complete effect settings. The current Rust app opens MIDI input/output and listens for incoming messages; it does not send a startup query.

## Proposed test

1. Capture bidirectional USB-MIDI traffic from before launching/connecting the original editor through the end of its loading screen. Record the device identity, direction, timestamps, and raw SysEx/MIDI bytes.
2. Repeat a baseline connection without changing the preset or pedalboard. Compare host-to-device requests with device-to-host responses and identify whether traffic is a one-time snapshot, a request/reply exchange, or only local loading.
3. In separate captures, change one item at a time (preset, pedal order, block enable/type/parameter). Compare those messages with startup traffic and the already-known `0x10`/`0x11` reports.
4. Report which state is demonstrably transferred. Do not implement startup queries or new parsers until captures establish the message shapes and direction.

## Safety and scope

- Do not change project code or send experimental MIDI commands in this investigation.
- Do not run the original editor and this editor concurrently against the same MIDI ports; the original app may have exclusive access.
- Start with a no-edit connection capture and preserve the current preset before any follow-up control tests.
- Prefer a raw, bidirectional USB capture (for example USBPcap with Wireshark); the Rust app's MIDI DEBUG cannot observe traffic while the original editor owns the device.
