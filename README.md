<div align="center">

# MexDex

*Single-button multi-click & hold hardware deck (**Seeed Studio XIAO RP2040 / Arduino**) paired with cross-platform **Rust** desktop & Android apps.*

[![Version](https://img.shields.io/badge/Version-1.2.0-blue?style=for-the-badge)](MexDex_Firmware.ino)
[![Rust](https://img.shields.io/badge/App-100%25%20Rust%20(%20Linux%20%7C%20Windows%20%7C%20Android%20)-orange?style=for-the-badge&logo=rust)](Cargo.toml)
[![Serial](https://img.shields.io/badge/USB%20Serial-115200%20baud-00979D?style=for-the-badge)](#supported-gestures)
[![License](https://img.shields.io/badge/License-All%20Rights%20Reserved-red?style=for-the-badge)](LICENSE)

[TL;DR](#tldr) • [Supported Gestures](#supported-gestures) • [Available Actions](#available-actions) • [Hardware Wiring](#hardware-wiring) • [Single Installers](#single-installers) • [Building from Source](#building-from-source) • [License](#license)

</div>

---

## TL;DR

**MexDex** turns a single momentary push-button on pin `D0` (`MexDex_Firmware.ino`) into **8 distinct debounced USB CDC triggers** (`115200` baud), controlled across **Linux**, **Windows**, and **Android** by native Rust apps (`crates/mexdex-core`, `crates/mexdex-ui`, `crates/mexdex-desktop`, `crates/mexdex-android`):

- **Open Websites & URLs**, **Launch Applications**, **Capture Webcam/Phone Selfies**, fire **Keyboard Shortcuts**, **Press a Key**, **Press a Key Multiple Times**, **Type Text**, run **Shell Commands**, or chain **Multi-Step Macros**.
- **Single-File Installers** for all 3 OSes (`dist/MexDex-Linux-x86_64-Installer.sh` + `.deb`/`.rpm`, `dist/MexDex-Setup-x86_64.exe`, `dist/MexDex-Android-v1.2.0.apk`).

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

- `PING` -> `PONG:MEXDEX_V1` & `VERSION` -> `VERSION:1.2.0` host handshake supported non-blockingly over USB Serial.

---

## Available Actions

Each of the 8 gestures can be mapped individually in the Rust app UI:

1. **Open Website / URL**: Auto-normalizes `https://` and opens in default browser.
2. **Open Application**: Launches desktop binaries/apps or Android package intents.
3. **Take Selfie / Camera Capture**: Captures image cleanly on Linux (`ffmpeg`/`v4l2`), Windows, or Android front/rear camera.
4. **Keyboard Shortcut**: Multi-modifier chords (e.g. `Ctrl+Alt+T`, `Super+L`, `Ctrl+Shift+S`).
5. **Press Single Key**: Injects global keystroke (Linux `/dev/uinput` Wayland/X11, Windows `SendInput`, Android Accessibility).
6. **Press Key Multiple Times**: Repeatable key bursts with configurable repeat count and interval ms.
7. **Type Text / Macro**: Types arbitrary text snippets or chains any sequence of the above actions.

---

## Hardware Wiring

| XIAO RP2040 Pin | Connection | Mode |
| :--- | :--- | :--- |
| **`3.3V`** | Momentary button terminal A | Power source |
| **`D0`** | Momentary button terminal B | `INPUT_PULLDOWN` (reads `HIGH` on press) |

> Classic AVR boards (Uno/Nano) without `INPUT_PULLDOWN` automatically fall back to pin `2` (`INPUT`) with an external `10kΩ` pull-down resistor to `GND`.

---

## Single Installers

Download the single installer for your platform from **GitHub Releases**:

- **Linux (`x86_64`)**: `MexDex-Linux-x86_64-Installer.sh` (installs binary, SVG icon, app menu launcher & `Desktop/MexDex.desktop` shortcut; or `.deb` / `.rpm`)
- **Windows (`x86_64`)**: `MexDex-Setup-x86_64.exe` (installs `mexdex.exe`, embedded `mexdex.ico` icon, Start Menu & `Desktop\MexDex.lnk` shortcuts)
- **Android (`ARM64` + `ARMv7`)**: `MexDex-Android-v1.2.0.apk`

---

## Building from Source

```bash
./scripts/build-all.sh
```

Builds and tests the Rust workspace (`cargo test --workspace --exclude mexdex-android`), compiles native Linux + Windows (`x86_64-pc-windows-gnu` + NSIS) + Android (`cargo-ndk` + `aapt2` + `d8` + `apksigner`) packages into `dist/`.

---

## License

Copyright (c) 2026 Vikalp Sharma. **All Rights Reserved.**  
Strict No-Copy Proprietary License — see [`LICENSE`](LICENSE).
