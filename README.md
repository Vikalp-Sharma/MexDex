# MexDex

![Version](https://img.shields.io/badge/version-1.1.0-blue?style=for-the-badge)
![Platform](https://img.shields.io/badge/platform-XIAO%20RP2040%20%7C%20Arduino-orange?style=for-the-badge)
[![License](https://img.shields.io/badge/License-All%20Rights%20Reserved-red?style=for-the-badge)](LICENSE)

Single-button multi-gesture **USB CDC Serial Trigger** firmware designed for a single tactile switch wired to `D0` on a **Seeed Studio XIAO RP2040** (or compatible `INPUT_PULLDOWN` MCU). Each gesture is debounced and transmitted at `115200` baud to the MexDex desktop companion.

---

## Supported Gestures

| Input Gesture | Serial Command |
|---|---|
| Single press | `CLICK_1` |
| Double press | `CLICK_2` |
| Triple press | `CLICK_3` |
| Quadruple press | `CLICK_4` |
| Five+ presses | `CLICK_5` |
| Long press (`>= 1.7s`) | `HOLD` |
| Single click then hold (`>= 1.7s`) | `CLICK_HOLD` |
| Double click then hold (`>= 1.7s`) | `2CLICK_HOLD` |

*(If 3+ clicks are followed immediately by a hold, the firmware flushes `CLICK_3`/`4`/`5` before sending `HOLD` so clicks are never silently dropped.)*

---

## Hardware Wiring (XIAO RP2040)

- Connect one side of the momentary push-button to **`3.3V`**
- Connect the other side to **`D0`**
- Internal **`INPUT_PULLDOWN`** holds the pin `LOW` at rest and reads `HIGH` when pressed. *(Classic AVR boards lacking internal pull-down require an external 10kΩ resistor between the input pin and `GND`.)*

---

## Tuning Parameters (`MexDex_Firmware.ino`)

| Constant | Default | Purpose |
|---|---|---|
| `debounceDelay` | `30 ms` | Switch bounce rejection window |
| `multiClickGap` | `350 ms` | Quiet pause after release before emitting clicks |
| `holdTime` | `1700 ms` | Press duration required to fire hold gestures |

---

## Repository Structure

```text
MexDex/
├── MexDex_Firmware.ino   # Debounced click & hold serial state machine
├── README.md             # Documentation
└── LICENSE               # Proprietary All-Rights-Reserved license
```

---

## License

Copyright (c) 2026 Vikalp Sharma. **All Rights Reserved.**  
Strict No-Copy Proprietary License — copying, redistribution, modification, or derivative use is strictly prohibited without prior written permission. See [`LICENSE`](LICENSE).
