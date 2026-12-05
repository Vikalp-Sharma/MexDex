<div align="center">

# MexDex

*Single-button multi-click & hold **USB CDC Serial gesture firmware** for **Seeed Studio XIAO RP2040**.*

[![Version](https://img.shields.io/badge/Version-1.1.0-blue?style=for-the-badge)](MexDex_Firmware.ino)
[![Platform](https://img.shields.io/badge/Platform-XIAO%20RP2040%20%7C%20Arduino-orange?style=for-the-badge&logo=arduino&logoColor=white)](MexDex_Firmware.ino)
[![Serial](https://img.shields.io/badge/USB%20Serial-115200%20baud-00979D?style=for-the-badge)](#supported-gestures)
[![License](https://img.shields.io/badge/License-All%20Rights%20Reserved-red?style=for-the-badge)](LICENSE)

[TL;DR](#tldr) • [Supported Gestures](#supported-gestures) • [State Machine](#gesture-state-machine) • [Hardware Wiring](#hardware-wiring) • [Quickstart](#quickstart) • [Tuning Parameters](#tuning-parameters) • [License](#license)

</div>

---

## TL;DR

**MexDex** (`MexDex_Firmware.ino`) turns a single momentary push-button on pin `D0` into **8 distinct debounced desktop triggers** sent over `115200` baud USB Serial.

- **Click & Combo Detection**: Emits `CLICK_1` through `CLICK_5` after the `350 ms` quiet release window.
- **Hold & Click-Hold Combos**: Emits `HOLD`, `CLICK_HOLD`, and `2CLICK_HOLD` when held for `>= 1700 ms`, while flushing pending `CLICK_3`–`CLICK_5` prefixes cleanly before firing `HOLD`.
- **Single-file sketch**: No external Arduino libraries needed — flash straight onto a XIAO RP2040 (`INPUT_PULLDOWN`).

---

## Supported Gestures

| Input Gesture | Hold Threshold | Emitted Serial Line |
| :--- | :--- | :--- |
| Single tap | `< 1700 ms` | `CLICK_1` |
| Double tap | `< 1700 ms` | `CLICK_2` |
| Triple tap | `< 1700 ms` | `CLICK_3` |
| Quadruple tap | `< 1700 ms` | `CLICK_4` |
| 5+ taps | `< 1700 ms` | `CLICK_5` |
| Long press | `>= 1700 ms` | `HOLD` |
| 1 tap then hold | `>= 1700 ms` | `CLICK_HOLD` |
| 2 taps then hold | `>= 1700 ms` | `2CLICK_HOLD` |

> If `>= 3` taps are immediately followed by a long press, MexDex flushes `CLICK_n` first and then emits `HOLD` rather than dropping previous clicks.

---

## Gesture State Machine

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Pressed: "D0 == HIGH (debounced >= 30ms)"
    Pressed --> Released: "Release before 1700ms (clickCount++)"
    Pressed --> HoldFired: "Held >= 1700ms"
    HoldFired --> Idle: "0->HOLD | 1->CLICK_HOLD | 2->2CLICK_HOLD | >=3->CLICK_n + HOLD"
    Released --> Pressed: "Re-pressed within 350ms"
    Released --> Idle: "Quiet >= 350ms -> Emit CLICK_1..5"
```

---

## Hardware Wiring

| XIAO RP2040 Pin | Connection | Mode |
| :--- | :--- | :--- |
| **`3.3V`** | Momentary button terminal A | Power source |
| **`D0`** | Momentary button terminal B | `INPUT_PULLDOWN` (reads `HIGH` on press) |

> **AVR / Non-RP2040 Note**: Classic AVR boards (Uno/Nano) lack internal `INPUT_PULLDOWN`; wire an external `10kΩ` pull-down resistor from the signal pin to `GND` and adjust `buttonPin` accordingly.

---

## Quickstart

```bash
git clone https://github.com/Vikalp-Sharma/MexDex.git
cd MexDex
```

1. Open [`MexDex_Firmware.ino`](MexDex_Firmware.ino) in Arduino IDE (`Tools -> Board -> Seeed XIAO RP2040`).
2. Upload to the board and open Serial Monitor at **`115200` baud** (`No line ending` or newline).
3. Tap or hold the `D0` switch to verify gesture events (`CLICK_1..5`, `HOLD`, `CLICK_HOLD`, `2CLICK_HOLD`).

---

## Tuning Parameters

| Constant (`MexDex_Firmware.ino`) | Default | Purpose |
| :--- | :--- | :--- |
| `debounceDelay` | `30 ms` | Mechanical switch bounce filter |
| `multiClickGap` | `350 ms` | Idle gap after release before dispatching click count |
| `holdTime` | `1700 ms` | Continuous press duration required for hold trigger |

---

## Repository Structure

```text
MexDex/
├── MexDex_Firmware.ino   # Single-file debounced click & hold serial state machine
├── README.md             # Documentation
└── LICENSE               # Proprietary All-Rights-Reserved license
```

---

## License

Copyright (c) 2026 Vikalp Sharma. **All Rights Reserved.**  
Strict No-Copy Proprietary License — copying, redistribution, modification, or derivative use is strictly prohibited without prior written permission. See [`LICENSE`](LICENSE).
