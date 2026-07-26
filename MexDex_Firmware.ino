/*
  Copyright (c) 2026 MexDex
  All Rights Reserved

  This software and associated documentation files (the "Software") are strictly proprietary and confidential.
  UNAUTHORIZED COPYING, REPRODUCTION, MODIFICATION, OR DISTRIBUTION OF THIS SOFTWARE, VIA ANY MEDIUM, IS STRICTLY PROHIBITED.
  You may not:
  1. Copy, modify, or distribute the Software.
  2. Reverse engineer, decompile, or disassemble the Software.
  3. Use the Software for any commercial purpose without explicit written permission.
  4. Remove or alter any proprietary notices or labels on the Software.

  THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.
*/

/*
  Xiao RP2040 - USB HID Keyboard Shortcut Trigger
  ------------------------------------------------
  One button multi-action control:

    1 click           -> CLICK_1
    2 clicks          -> CLICK_2
    3 clicks          -> CLICK_3
    4 clicks          -> CLICK_4
    5 clicks          -> CLICK_5
    Hold for 1.7 secs -> HOLD
    Click then Hold   -> CLICK_HOLD

  Wiring:
  - Button between D0 and 3.3V
  - Pin uses INPUT_PULLDOWN, so the button should drive HIGH when pressed

  Notes:
  - The shortcut is sent after a short pause so the board can detect
    whether you meant 1, 2, 3, 4, or 5 clicks.
*/

const uint8_t buttonPin = D0;

// Tuning values
const unsigned long debounceDelay = 30;     // ms
const unsigned long multiClickGap = 350;    // ms after last click before sending shortcut
const unsigned long holdTime = 1700;        // ms hold for HOLD / CLICK_HOLD

// Debounce state
bool lastReading = LOW;
bool stableState = LOW;
unsigned long lastDebounceTime = 0;

// Click / hold state
uint8_t clickCount = 0;
unsigned long lastClickTime = 0;
unsigned long pressStartTime = 0;
bool shortcutPending = false;
bool holdSent = false;

void sendSignal(const char* signal) {
  Serial.println(signal);
}

void setup() {
  pinMode(buttonPin, INPUT_PULLDOWN);
  Serial.begin(115200);
}

void loop() {
  bool reading = digitalRead(buttonPin);

  // Debounce raw input changes
  if (reading != lastReading) {
    lastDebounceTime = millis();
  }

  if ((millis() - lastDebounceTime) > debounceDelay) {
    if (reading != stableState) {
      stableState = reading;

      // Button pressed
      if (stableState == HIGH) {
        pressStartTime = millis();
        holdSent = false;
      }

      // Button released
      if (stableState == LOW) {
        // Only count as a click if it wasn't a long hold
        if (!holdSent) {
          clickCount++;
          lastClickTime = millis();
          shortcutPending = true;
        }
      }
    }
  }

  lastReading = reading;

  // Hold detection: if button stays pressed for holdTime (1.7s)
  if (stableState == HIGH && !holdSent && (millis() - pressStartTime >= holdTime)) {
    
    // If there were no prior clicks, it's a standard HOLD
    if (clickCount == 0) {
      sendSignal("HOLD");
    } 
    // If they clicked once before holding, it's a CLICK_HOLD
    else if (clickCount == 1) {
      sendSignal("CLICK_HOLD");
    }
    // If they clicked twice before holding, it's a 2CLICK_HOLD
    else if (clickCount == 2) {
      sendSignal("2CLICK_HOLD");
    }

    holdSent = true;

    // Cancel any click sequence
    clickCount = 0;
    shortcutPending = false;
  }

  // After user stops clicking and the button is RELEASED, send the signal
  if (shortcutPending && stableState == LOW && (millis() - lastClickTime > multiClickGap)) {
    if (clickCount == 1) {
      sendSignal("CLICK_1");
    } else if (clickCount == 2) {
      sendSignal("CLICK_2");
    } else if (clickCount == 3) {
      sendSignal("CLICK_3");
    } else if (clickCount == 4) {
      sendSignal("CLICK_4");
    } else if (clickCount >= 5) {
      sendSignal("CLICK_5");
    }

    // Reset for next action
    clickCount = 0;
    shortcutPending = false;
  }
}
