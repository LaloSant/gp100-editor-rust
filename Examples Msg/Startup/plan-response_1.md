La captura `sysex_1.txt` resuelve la pregunta principal de `plan.md`: el retraso inicial del editor oficial de Windows **no es espera pasiva**, sino una **sincronización completa dirigida por el host** mediante pares estrictos de solicitud/respuesta (`HOST -> GP100` / `GP100 -> HOST`)[cite: 6].

---

### 1. Estructura general de las tramas

* **Encabezado común:** `F0 21 25 7F 47 50 2D 64` (donde `47 50 2D 64` es `"GP-d"` en ASCII)[cite: 6].
* **Dirección / Tipo de mensaje (byte 8):**
  * `0x11`: Solicitud de lectura del host (`HOST -> GP100`)[cite: 6].
  * `0x12`: Respuesta con datos o ACK de flujo (`GP100 -> HOST` y ACKs `HOST -> GP100` durante transferencias multipaquete)[cite: 6].
* **Codificación de payload:** Todos los datos útiles van divididos en **nibbles** (`0x00`–`0x0F` por byte MIDI, p. ej., `0F 0F` = `0xFF`) para cumplir con el límite de 7 bits de SysEx[cite: 6].

---

### 2. Secuencia de arranque observada en `sysex_1.txt`

| Fase | Timestamp | Solicitud (`HOST -> GP100`) | Respuesta (`GP100 -> HOST`) | Qué transfiere |
| :--- | :--- | :--- | :--- | :--- |
| **1. Handshake** | `14.325` | `... 11 12 00 00 00 F7` | `... 12 12 00 00 00 01 00 F7` | Verificación inicial / estado listo del dispositivo[cite: 6]. |
| **2. Estado global** | `14.376` – `14.414` | `... 11 13 00 00 00 F7` y `... 11 13 02 00 07 F7` | Bloques de 267 B y 36 B (`12 13 ...`) | Configuración global del sistema y controles/ajustes globales[cite: 6]. |
| **3. Slots de IR** | `14.415` – `14.594` | `... 11 12 00 10 02 <00..13> F7` | 64 nibbles de datos (`0F` = vacío) + 8 nibbles finales (CRC) | Los **20 slots de IR de usuario** (`0x00` a `0x13`)[cite: 6]. |
| **4. Volcado de presets** | `14.598` – fin | `... 11 13 01 00 00 01 <preset> F7` | Transferencia multipaquete de **9 chunks** (`00` a `08`) por preset | Todos los presets almacenados en la pedalera (`0x00` hasta `0x11` en este recorte)[cite: 6]. |

*(Nota: En el log USBPcap aparecen paquetes consecutivos divididos en dos líneas cuando un mensaje SysEx cruza dos paquetes USB-MIDI de 64 bytes, como ocurre en `14.425`–`14.428`[cite: 6].)*

---

### 3. Protocolo multipaquete por preset y estado demostrado

Para cada preset `P`, el editor ejecuta una máquina de estados síncrona antes de pedir `P + 1`:
1. **Solicitud (`11 13`):** Host pide el preset `P` (`... 11 13 01 00 00 01 <P> F7`)[cite: 6].
2. **Anuncio (`12 13 ... 01`):** GP-100 responde con metadatos de tamaño (`... 01 01 <P> 0C 1C 01 40 F7`)[cite: 6].
3. **Inicio (`12 13 ... 02`):** Host confirma recepción (`... 02 01 <P> 01 F7`)[cite: 6].
4. **Bucle de 9 chunks (`c = 00..08`):**
   * GP-100 envía fragmento `c`: `... 12 13 01 00 03 01 <P> 00 <c> [datos] F7`[cite: 6].
   * Host envía ACK del fragmento `c`: `... 12 13 01 00 04 01 <P> 00 <c> 01 F7`[cite: 6].
5. **Cierre (`12 13 ... 05`):** GP-100 envía fin de preset (`... 05 01 <P> 00 09 F7`)[cite: 6].

Dentro del **chunk `00`** y los chunks siguientes se confirma de forma directa que se transfiere el estado completo de cada preset:
* **Nombre del preset (16 caracteres ASCII en nibbles):**
  * Preset `0x02` (`14.729`): `05 03 07 04 06 01 07 02 02 00 04 03 06 0C 06 05 06 01 06 0E` $\rightarrow$ **`"Star Clean"`**[cite: 6].
  * Preset `0x03` (`14.788`): `05 03 07 04 06 01 07 02 02 00 05 03 06 0F 06 0C 06 0F` $\rightarrow$ **`"Star Solo"`**[cite: 6].
  * Preset `0x04` (`14.845`): `04 08 06 05 06 01 07 06 07 09 02 00 04 0D 06 05 07 04 06 01 06 0C` $\rightarrow$ **`"Heavy Metal"`**[cite: 6].
* **Orden de la cadena de efectos (9 slots `00`..`08`):**
  * Justo después del nombre aparecen 9 palabras de 32 bits (en nibbles) con los índices de posición `00..08`[cite: 6].
  * En casi todos los presets aparece `00 01 02 03 04 05 06 07 08`, pero en el **preset `0x0B`** (`15.277`) aparece `... 00 ... 01 ... 02 ... 04 ... 03 ... 05 ... 06 ... 07 ... 08`, demostrando que los bloques `03` y `04` están permutados en ese patch[cite: 6].
* **Bloques activos, modelos y parámetros:**
  * Inmediatamente después del orden siguen los estados on/off y los identificadores de modelo de cada bloque (`00 03`, `00 07`, `00 00`, `00 0A`, `00 01`, `00 04`, `00 0B`, `00 0C`), y los chunks `01`–`07` contienen los valores de parámetros (codificados en grupos de nibbles como `04 08 04 02`) más un checksum/hash de 8 nibbles al final del chunk `08`[cite: 6].

---