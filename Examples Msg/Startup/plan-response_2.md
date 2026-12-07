### Especificación técnica del protocolo SysEx (Hallazgos de `sysex_1`)

#### 1. Formato de trama y transporte
* **Encabezado estándar (8 bytes):** `F0 21 25 7F 47 50 2D 64` (`"GP-d"` en ASCII) y cierre `F7`.
* **Byte de dirección / clase (offset `0x08`):**
  * `0x11`: Solicitud (`HOST -> GP-100`).
  * `0x12`: Respuesta con datos o ACK de control de flujo (`GP-100 -> HOST` y ACKs `HOST -> GP-100`).
* **Codificación de datos (Nibble-packing):** Todos los payloads de datos van divididos en nibbles de 4 bits (`0x00`–`0x0F` por byte MIDI, big-endian por byte: `hi_nibble`, `lo_nibble`). Ejemplo: `0x0F 0x0F` = `0xFF`; `'S'` (`0x53`) = `0x05 0x03`.
* **Segmentación USB-MIDI:** En capturas USBPcap, los mensajes SysEx largos se fragmentan en paquetes USB-MIDI de 64 bytes (con CIN `0x04` para continuación y `0x05`/`0x06`/`0x07` para cierre). Al reensamblar en el parser, se debe concatenar desde `F0` hasta `F7` ignorando los headers de paquete USB de 1 byte.

---

#### 2. Secuencia de inicialización del host (Síncrona / Bloqueante)
El retraso inicial del editor oficial corresponde a una descarga secuencial dirigida por el host (el GP-100 nunca envía este volcado de forma espontánea; responde 1 a 1 a cada petición):

1. **Handshake inicial:**
   * **TX:** `F0 21 25 7F 47 50 2D 64 11 12 00 00 00 F7`
   * **RX:** `F0 21 25 7F 47 50 2D 64 12 12 00 00 00 01 00 F7` (confirmación de dispositivo listo).
2. **Lectura de configuración global:**
   * **TX:** `F0 21 25 7F 47 50 2D 64 11 13 00 00 00 F7` $\rightarrow$ **RX:** bloque `12 13 00 00 00 ...` (267 bytes totales; parámetros globales del sistema).
   * **TX:** `F0 21 25 7F 47 50 2D 64 11 13 02 00 07 F7` $\rightarrow$ **RX:** bloque `12 13 02 00 07 ...` (36 bytes totales; asignaciones/controles globales).
3. **Lectura de los 20 slots de IR de usuario (`idx = 0x00 .. 0x13`):**
   * **TX:** `F0 21 25 7F 47 50 2D 64 11 12 00 10 02 <idx> F7`
   * **RX:** `F0 21 25 7F 47 50 2D 64 12 12 00 10 02 <idx> [64 nibbles de nombre/estado] [8 nibbles de checksum] F7`
   * Los slots vacíos devuelven `0F` repetido en los 64 nibbles de datos (equivale a `0xFF` $\times$ 32 bytes).
4. **Volcado completo de presets (`P = 0x00 .. N`):**
   * El host solicita cada preset de forma secuencial (`0x00`, `0x01`, `0x02`...). No pide `P + 1` hasta completar la máquina de estados de `P`.

---

#### 3. Máquina de estados multipaquete por preset (`cmd = 13 01`)
Para leer un preset específico `P` (1 byte, ej. `0x00` a `0xC5`), se ejecuta un intercambio de **9 chunks** (`c = 0x00 .. 0x08`):

| Paso | Dirección | Trama SysEx | Función |
| :--- | :--- | :--- | :--- |
| **1. Request** | `HOST -> GP` | `... 11 13 01 00 00 01 <P> F7` | Solicita el preset `P`. |
| **2. Header** | `GP -> HOST` | `... 12 13 01 00 01 01 <P> 0C 1C 01 40 F7` | Metadatos de tamaño/estructura del preset `P`. |
| **3. Ready** | `HOST -> GP` | `... 12 13 01 00 02 01 <P> 01 F7` | Host listo para recibir chunks. |
| **4. Data Chunk** | `GP -> HOST` | `... 12 13 01 00 03 01 <P> 00 <c> [payload] F7` | Envía el fragmento `c` (`0x00` a `0x08`). |
| **5. Chunk ACK** | `HOST -> GP` | `... 12 13 01 00 04 01 <P> 00 <c> 01 F7` | Host confirma recepción de `c` y pide el siguiente. |
| **6. End** | `GP -> HOST` | `... 12 13 01 00 05 01 <P> 00 09 F7` | Indica fin de transmisión (`09` = total de chunks). |

---

#### 4. Estructura interna del payload de preset (Decodificada de los chunks)
Al concatenar los payloads útiles de los chunks `0x00` a `0x08` (descartando los 15 bytes de cabecera `F0 ... 00 <c>` y el `F7` final de cada chunk):

* **Nombre del preset (Chunk `0x00`, primeros 32 nibbles = 16 bytes ASCII):**
  * Codificado en 16 caracteres ASCII (2 nibbles por carácter, rellenado con `0x00` o `0x20` hasta completar 16 bytes).
  * Verificado en captura:
    * `P = 0x02`: `05 03 07 04 06 01 07 02 02 00 04 03 06 0C 06 05 06 01 06 0E ...` $\rightarrow$ `"Star Clean"`
    * `P = 0x03`: `05 03 07 04 06 01 07 02 02 00 05 03 06 0F 06 0C 06 0F ...` $\rightarrow$ `"Star Solo"`
    * `P = 0x04`: `04 08 06 05 06 01 07 06 07 09 02 00 04 0D 06 05 07 04 06 01 06 0C ...` $\rightarrow$ `"Heavy Metal"`
* **Orden de la cadena de efectos (Chunk `0x00`, inmediatamente después del nombre):**
  * Son **9 registros de 8 nibbles (32 bits cada uno)** que definen el orden de los 9 slots de efectos (`0x00` a `0x08`).
  * Cada slot sigue el patrón de 8 nibbles: `00 00 00 00 00 00 00 <slot_id>`.
  * Por defecto aparece la secuencia `00, 01, 02, 03, 04, 05, 06, 07, 08`.
  * En `P = 0x0B` aparece `00, 01, 02, 04, 03, 05, 06, 07, 08` (los slots `03` y `04` están intercambiados), confirmando que el orden de la cadena se guarda explícitamente como un arreglo de 9 índices de slot en esta posición.
* **Estado On/Off e IDs de modelo por bloque (Final del Chunk `0x00`):**
  * A continuación del arreglo de orden siguen los campos de activación y los IDs de modelo asignados a cada uno de los 9 bloques (valores observados de 4 nibbles como `00 03`, `00 07`, `00 00`, `00 0A`, `00 01`, `00 04`, `00 0B`, `00 0C`).
* **Parámetros continuos / floats (Chunks `0x01` a `0x07`):**
  * Contienen los valores de los knobs/parámetros de cada efecto en bloques de 8 nibbles (32 bits IEEE-754 o punto fijo en nibbles, p. ej. `04 08 04 02 00 00 00 00`).
* **Integridad / Checksum (Final del Chunk `0x08`):**
  * Los últimos 8 nibbles (4 bytes) antes del `F7` del chunk `0x08` varían por preset y actúan como firma/CRC del bloque completo del patch.

---

#### 5. Implicaciones directas para la implementación en Rust
1. **No es necesario replicar el volcado de los ~200 presets al arrancar** si solo se quiere operar en tiempo real: basta con enviar el handshake (`11 12 00 00 00`) y leer únicamente el preset activo o los presets bajo demanda usando la secuencia de 9 chunks (`11 13 01 00 00 01 <P>`).
2. **Interrupciones por hardware:** Si el usuario mueve un control o cambia de preset en la pedalera durante una lectura multipaquete, el GP-100 intercala mensajes asíncronos (como el cambio de preset `0x10`/`0x11` o cambios de parámetro), por lo que el parser de recepción en Rust debe filtrar por cabecera de comando (`12 13 01 00 03` para chunks vs. mensajes de notificación en vivo) en lugar de asumir que toda trama entrante pertenece al chunk en curso.

---