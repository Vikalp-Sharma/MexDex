# ⚡ MexDex Firmware

![Version](https://img.shields.io/badge/version-1.0.0-blue.svg)
![License](https://img.shields.io/badge/license-Proprietary-red.svg)
![Platform](https://img.shields.io/badge/platform-Arduino-lightgrey.svg)
![Hardware](https://img.shields.io/badge/hardware-Xiao%20RP2040-orange.svg)

This is the companion firmware for the **MexDex** app. It allows a Xiao RP2040 (or compatible board) to act as a powerful macro trigger using a single button.

## ✨ Features

- **Multi-Action Triggers**: Distinguish between 1, 2, 3, 4, 5 clicks, holding, click & holding, and 2 clicks & holding, all from a single button.
- **Hardware Integration**: The firmware features precise timing and debouncing to guarantee your clicks are properly registered and relayed to your PC over USB Serial.

## 🚀 Getting Started

1. **Hardware Setup**: Wire a standard pushbutton between `D0` and `3.3V` on your Xiao RP2040.
2. **Flash the Firmware**: Open `MexDex_Firmware.ino` in the Arduino IDE. Make sure your board is set up for the Seeed Studio Xiao RP2040.
3. **Compile & Upload**: Flash the sketch to your board.
4. **Run the App**: Launch the `MexDex` companion app on your Windows PC to configure the actions for each sequence.

## 📜 License

This software is strictly **Proprietary**. Unauthorized copying, modification, or distribution of this software, via any medium, is strictly prohibited. See the [LICENSE](LICENSE) file for more details.
