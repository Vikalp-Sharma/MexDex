/*
  Copyright (c) 2026 Vikalp Sharma
  All Rights Reserved — Strict No-Copy Proprietary License (see LICENSE).
*/

/*
  MexDex Firmware (Xiao RP2040 / Arduino with INPUT_PULLDOWN)
  -------------------------------------------------------------
  Single-button multi-gesture serial trigger:

    1 click            -> CLICK_1
    2 clicks           -> CLICK_2
    3 clicks           -> CLICK_3
    4 clicks           -> CLICK_4
    5+ clicks          -> CLICK_5
    Hold >= 1.7s       -> HOLD
    1 click + Hold     -> CLICK_HOLD
    2 clicks + Hold    -> 2CLICK_HOLD

  Wiring (Seeed Studio XIAO RP2040):
  - Tactile button connected between D0 and 3.3V
  - Uses internal INPUT_PULLDOWN (drives HIGH when pressed)
  - Note: Classic AVR boards without INPUT_PULLDOWN require INPUT + an
    external 10k ohm pull-down resistor to GND.

  Protocol:
  - Emits newline-terminated gesture strings over USB CDC Serial at 115200 baud.
*/

#if defined(D0)
  const uint8_t buttonPin = D0;
#else
  const uint8_t buttonPin = 2;
#endif

// Timing thresholds (milliseconds)
const unsigned long debounceDelay = 30;
const unsigned long multiClickGap = 350;
const unsigned long holdTime      = 1700;

// Debounce & serial command state
bool lastReading = LOW;
bool stableState = LOW;
unsigned long lastDebounceTime = 0;
String hostCmd;

// Click / hold state
uint8_t clickCount = 0;
unsigned long lastClickTime = 0;
unsigned long pressStartTime = 0;
bool shortcutPending = false;
bool holdSent = false;

void sendSignal(const char* signal) {
  Serial.println(signal);
}

void handleHostSerial() {
  while (Serial.available() > 0) {
    char c = static_cast<char>(Serial.read());
    if (c == '\n' || c == '\r') {
      hostCmd.trim();
      if (hostCmd.equalsIgnoreCase("PING")) {
        Serial.println("PONG:MEXDEX_V1");
      } else if (hostCmd.equalsIgnoreCase("VERSION")) {
        Serial.println("VERSION:1.2.0");
      }
      hostCmd = "";
    } else if (hostCmd.length() < 32) {
      hostCmd += c;
    }
  }
}

void emitClickSequence(uint8_t count) {
  if (count == 1) {
    sendSignal("CLICK_1");
  } else if (count == 2) {
    sendSignal("CLICK_2");
  } else if (count == 3) {
    sendSignal("CLICK_3");
  } else if (count == 4) {
    sendSignal("CLICK_4");
  } else if (count >= 5) {
    sendSignal("CLICK_5");
  }
}

void setup() {
#if defined(INPUT_PULLDOWN)
  pinMode(buttonPin, INPUT_PULLDOWN);
#else
  pinMode(buttonPin, INPUT);
#endif
  Serial.begin(115200);
}

void loop() {
  handleHostSerial();
  bool reading = (digitalRead(buttonPin) == HIGH);

  if (reading != lastReading) {
    lastDebounceTime = millis();
  }

  if ((millis() - lastDebounceTime) > debounceDelay) {
    if (reading != stableState) {
      stableState = reading;

      if (stableState == HIGH) {
        pressStartTime = millis();
        holdSent = false;
      } else {
        if (!holdSent) {
          if (clickCount < 255) {
            clickCount++;
          }
          lastClickTime = millis();
          shortcutPending = true;
        }
      }
    }
  }

  lastReading = reading;

  // Hold detection: trigger once input remains HIGH for holdTime
  if (stableState == HIGH && !holdSent && (millis() - pressStartTime >= holdTime)) {
    if (clickCount == 0) {
      sendSignal("HOLD");
    } else if (clickCount == 1) {
      sendSignal("CLICK_HOLD");
    } else if (clickCount == 2) {
      sendSignal("2CLICK_HOLD");
    } else {
      // Flush prior multi-click sequence before signaling HOLD so clicks aren't lost
      emitClickSequence(clickCount);
      sendSignal("HOLD");
    }

    holdSent = true;
    clickCount = 0;
    shortcutPending = false;
  }

  // Emit click count only once released, quiet (reading == LOW), and gap elapsed
  if (shortcutPending && stableState == LOW && reading == LOW &&
      (millis() - lastClickTime > multiClickGap)) {
    emitClickSequence(clickCount);
    clickCount = 0;
    shortcutPending = false;
  }
}
