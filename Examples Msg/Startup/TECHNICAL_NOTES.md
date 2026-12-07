# GP-100 startup synchronization notes

These notes record the startup behavior implemented from the three Windows USB-MIDI captures in this directory. They distinguish directly observed message shapes from data that is still not decoded. Keep the captures and their cleaning scripts unchanged.

## What the captures establish

- The captured SysEx manufacturer/device prefix is `F0 21 25 7F 47 50 2D 64`.
- In these messages, host requests use direction byte `11`; device responses use `12`.
- The host performs a handshake, requests system and global settings, and then requests user presets with indexes `00` through `62` (decimal 0 through 98, UI presets P01–P99).
- Each user preset is transferred as a header, nine data chunks, and an end response. Chunks 0–7 contain 192 nibble bytes each; final chunk 8 contains 28 nibble bytes. For each data chunk the host sends an acknowledgement.
- User preset names are present in the first chunk. In the 192 nibble-byte data area, offsets 4–35 contain 16 ASCII characters encoded as high nibble then low nibble; a zero byte terminates the name.
- All 99 names decoded consistently across the three captures. Examples include P01 `It's GP100`, P02 `Blink OD`, P03 `Star Clean`, P04 `Best Solo`, P05 `Heavy Metal`, and P99 `Dreamy Aco`.
- Capture 3 contains a separate effect-order report indicating that the first two effects were swapped. The preset-transfer chunks in captures 2 and 3 matched despite that separate order report. This supports treating live effect order as separate state, not as a value inferred from the preset dump.
- Existing application parsers handle the short standalone effect-order and global-control feedback messages; those reports continue to be processed during startup synchronization.

## Observed transfer sequence

`..` below means the existing eight-byte prefix `F0 21 25 7F 47 50 2D 64`.

1. Host handshake request: `.. 11 12 00 00 00 F7`
   - Device response: `.. 12 12 00 00 00 01 00 F7`
2. System-settings request: `.. 11 13 00 00 00 F7`
   - Device response begins `.. 12 13 00 00 00`.
3. Global-settings request: `.. 11 13 02 00 07 F7`
   - Device response begins `.. 12 13 02 00 07`.
4. Request one user preset: `.. 11 13 01 00 00 01 <index> F7`.
5. Preset header: `.. 12 13 01 00 01 01 <index> 0C 1C 01 40 F7`.
6. Host sends ready: `.. 12 13 01 00 02 01 <index> 01 F7`. The capture shows the device repeating the header before transferring data; the host sends ready again after that repeated header.
7. Device sends chunks 0–7 with 192 nibble bytes each, then chunk 8 with 28 nibble bytes: `.. 12 13 01 00 03 01 <index> 00 <chunk> [chunk data] F7`.
8. Host acknowledges each chunk: `.. 12 13 01 00 04 01 <index> 00 <chunk> 01 F7`.
9. Preset end: `.. 12 13 01 00 05 01 <index> 00 09 F7`.

The app reads all 99 user presets sequentially and displays their decoded names in the User patch list. If a name cannot be decoded, the UI retains its numeric label. Startup synchronization is read-only and has a response timeout; it does not write preset values to the pedal.

## Implementation map

- `src/gp100/startup.rs`: message encoders, response parser, and preset-name decoder.
- `src/app/startup_sync.rs`: non-blocking transfer state machine and timeout.
- `src/app/mod.rs`: starts the transfer after MIDI connection, dispatches acknowledgements/requests, and still applies existing order/global-control reports.
- `src/app/ui/startup_modal.rs`: progress overlay during transfer.
- `src/app/ui/patch_browser.rs`: displays loaded names for User presets.

## Not yet decoded or proven

- The long system/global settings payloads are recognized only as transfer-stage responses; their internal fields are not decoded.
- Full per-effect parameter chunks are not decoded or restored. Earlier AI interpretations of their layouts are unverified. Do not write inferred effect values to the pedal.
- Factory preset names were not established by these user-preset dumps.
- The standalone effect-order report is parsed by existing code, but the startup captures do not establish that it is always sent on every connection.
- Captures show short global-control feedback handled by the existing parser, but do not establish that every global value is always sent during every startup.

## Useful next capture

To establish effect parameter layouts safely, capture host and device MIDI traffic while changing exactly one parameter on the pedal between two otherwise identical dumps. Record the selected preset and effect type, avoid changing multiple controls, and compare the raw MIDI messages (not only the text files that collapse repeated frames). First determine which chunks/bytes change; repeat the experiment for the same control to distinguish value encoding from unrelated counters or checksums. Do not implement parameter writes until the mapping has been reproduced and verified.
