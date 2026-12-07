# Valeton GP-100 Editor (Rust)

A native desktop editor for the pedalboard Valeton GP-100. The Rust application uses eGUI for its interface and communicates with the pedal over paired MIDI input/output ports.

NOTE: this is a work in progress. This app doesn't garantee full operability and crashes may occur. (They have happened to me)

## Run

```sh
cargo run
```

Connect the GP-100 over USB, select its paired MIDI device, and choose **Connect**. Use the global controls for Master Volume, BPM, and P-VOL; their initial values are editor defaults until the pedal reports an update. Use the Factory/User patch list to choose F01–F99 or P01–P99. Select a pedal in the bottom pedalboard to edit its effect and parameters. The selected patch updates when the pedal reports a patch change. Use **MIDI DEBUG** below the editor to inspect timestamped transmitted/received bytes in hexadecimal; **Copy text** copies the log.

Run the protocol and catalog tests with:

```sh
cargo test
```

## Supported controls

- MIDI device discovery and paired input/output connection, with a bounded TX/RX diagnostics log
- Factory and user patch selection
- PRE, DST, AMP, NR, CAB, EQ, MOD, DLY, and RVB blocks
- Drag-and-drop pedal reordering in the GUI
- Effect type, block enable, and per-effect parameter controls
- Master Volume (0–99), BPM (40–250), and P-VOL (0–99) controls
- SysEx command encoding for the patch, global-control, and effect operations above
- Startup synchronization reads all 99 User preset dumps and displays decoded preset names
- Startup feedback updates pedal order, block enable, patch selection, and global controls when the pedal reports them

## Limitations

Startup synchronization is read-only and shows a progress modal while reading the User presets. It decodes preset names, but not effect types, effect parameters, or per-preset volume from the preset data. The long system/global-settings responses are recognized but their fields are not decoded. Master Volume, BPM, and P-VOL update only if the pedal sends their standalone feedback reports during startup; this is not guaranteed by the available captures. Global-control write frames mirror the captured response format and still need hardware validation. GUI pedal reordering sends the captured `0x11` order-frame format; verify the pedal accepts app-originated order changes. See [Startup technical notes](Examples%20Msg/Startup/TECHNICAL_NOTES.md) for verified message shapes and unresolved fields.

## Protocol observations

- `0x10` block-state reports identify blocks by ID (PRE=1 through RVB=9) and encode enabled/disabled as `1`/`0`. The app uses these reports to update the corresponding pedal switch.
- Captures show a separate `0x11` message when pedal order changes, while block IDs remain stable. The message maps each block ID to its position; the app inverts that mapping to reflect pedal-side reordering in the UI and sends the corresponding frame after a GUI reorder.
- Captured global-control reports use `00 02 00 03` for Master Volume, `11 00 00 02` for BPM, and `11 00 00 03` for P-VOL. The P-VOL notes also contain BPM (`11 00 00 02`) rows; that duplicated text alone does not establish that the pedal transmitted duplicate packets. A timestamped raw MIDI capture would settle that.
- The available captures show SysEx reports, not evidence of another transport. They do not rule out standard MIDI CC/PC or realtime messages; those would need to be observed in a raw MIDI trace.

## Source layout

- `src/app/` contains application state and UI components.
- `src/app/ui/` contains the header, selected-effect editor, patch browser, pedalboard, and theme.
- `src/gp100/` contains the effect catalog, catalog data, and SysEx protocol.
- `src/midi/` contains MIDI device discovery and connection management.

---

# README (ESPAÑOL)
# Editor para Valeton GP-100 (Rust)

Un editor de escritorio nativo para la pedalera Valeton GP-100. Esta aplicación, desarrollada en Rust, utiliza eGUI para su interfaz y se comunica con el pedal a través de puertos de entrada y salida MIDI vinculados.

NOTA: Este es un proyecto en progreso. Operatibilidad completa no esta garantizada y crashes en la pedalera pueden ocurrir.

## Ejecución

```sh
cargo run
```

Conecta el GP-100 mediante USB, selecciona el dispositivo MIDI correspondiente y pulsa **Connect** (Conectar). Usa los controles globales para Master Volume, BPM y P-VOL; sus valores iniciales son valores predeterminados del editor hasta que el pedal informa una actualización. Utiliza la lista Factory/User para elegir entre F01–F99 o P01–P99. Selecciona un pedal en la pedalera inferior para editar su efecto y sus parámetros. El *patch* seleccionado se actualiza cuando el pedal notifica un cambio. Usa **MIDI DEBUG** debajo del editor para revisar los bytes enviados y recibidos con marca de tiempo en hexadecimal; **Copy text** copia el registro.

Ejecuta las pruebas del protocolo y del catálogo mediante:

```sh
cargo test
```

## Controles compatibles

- Detección de dispositivos MIDI y conexión de entrada/salida.
- Selección de *patches* de fábrica y usuario.
- Bloques: PRE, DST, AMP, NR, CAB, EQ, MOD, DLY y RVB.
- Reordenación de pedales con arrastrar y soltar en la interfaz.
- Controles para el tipo de efecto, activación/desactivación de bloques y parámetros específicos de cada efecto.
- Controles Master Volume (0–99), BPM (40–250) y P-VOL (0–99).
- Codificación SysEx para las operaciones de *patches*, controles globales y efectos mencionadas anteriormente.
- La sincronización al iniciar lee los 99 *patches* de usuario y muestra sus nombres decodificados.
- La respuesta del pedal actualiza el orden, la activación de bloques, el *patch* seleccionado y los controles globales cuando el pedal envía esos datos.

## Limitaciones

La sincronización al iniciar es de solo lectura y muestra el progreso mientras lee los *patches* de usuario. Decodifica los nombres de los *patches*, pero no los tipos de efecto, sus parámetros ni el volumen individual de cada *patch*. Se reconocen las respuestas largas de configuración del sistema y controles globales, pero sus campos aún no se decodifican. Master Volume, BPM y P-VOL solo se actualizan si el pedal envía sus informes de respuesta independientes durante el inicio; las capturas disponibles no garantizan que esto ocurra siempre. Los mensajes de escritura de los controles globales replican el formato observado y aún deben validarse con el hardware. Al reordenar pedales desde la interfaz, se envía el formato `0x11` capturado; verifica que el pedal acepte esos cambios. Consulta las [notas técnicas de inicio](Examples%20Msg/Startup/TECHNICAL_NOTES.md) para ver los mensajes verificados y los campos aún desconocidos.

## Observaciones del protocolo

- Los informes `0x10` identifican los bloques por ID (PRE=1 hasta RVB=9) y codifican activado/desactivado como `1`/`0`. La aplicación actualiza el interruptor correspondiente.
- Las capturas muestran un mensaje `0x11` separado cuando cambia el orden de los pedales, mientras los IDs de bloque permanecen estables. El mensaje asigna una posición a cada ID de bloque; la aplicación invierte esa correspondencia para reflejar los cambios hechos desde el pedal y envía el mensaje correspondiente al reordenar desde la interfaz.
- Los informes de controles globales capturados usan `00 02 00 03` para Master Volume, `11 00 00 02` para BPM y `11 00 00 03` para P-VOL. Las notas de P-VOL también incluyen filas de BPM (`11 00 00 02`); ese texto duplicado por sí solo no demuestra que el pedal haya transmitido paquetes repetidos. Una captura MIDI sin procesar y con marcas de tiempo permitiría confirmarlo.
- Las capturas disponibles muestran informes SysEx, no evidencia de otro transporte. No descartan mensajes MIDI CC/PC estándar o en tiempo real; sería necesario observarlos en una captura MIDI sin procesar.

## Estructura del código

- `src/app/` contiene el estado de la aplicación y sus componentes de interfaz.
- `src/app/ui/` contiene la cabecera, el editor de efectos, el navegador de *patches*, la pedalera y el tema.
- `src/gp100/` contiene el catálogo de efectos, sus datos y el protocolo SysEx.
- `src/midi/` contiene la detección y conexión de dispositivos MIDI.