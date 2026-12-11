// Copyright (c) 2026 Vikalp Sharma — All Rights Reserved (see LICENSE).

//! Firmware protocol parser matching `MexDex_Firmware.ino` (115200 baud USB CDC).

use serde::{Deserialize, Serialize};
use std::fmt;

/// All 8 single-button gestures emitted by `MexDex_Firmware.ino`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Gesture {
    Click1,
    Click2,
    Click3,
    Click4,
    Click5,
    Hold,
    ClickHold,
    TwoClickHold,
}

impl Gesture {
    /// Ordered list of all gestures shown in the UI and configuration.
    pub const ALL: [Gesture; 8] = [
        Gesture::Click1,
        Gesture::Click2,
        Gesture::Click3,
        Gesture::Click4,
        Gesture::Click5,
        Gesture::Hold,
        Gesture::ClickHold,
        Gesture::TwoClickHold,
    ];

    /// Exact wire token emitted by `Serial.println(...)` in `MexDex_Firmware.ino`.
    pub const fn wire_token(self) -> &'static str {
        match self {
            Gesture::Click1 => "CLICK_1",
            Gesture::Click2 => "CLICK_2",
            Gesture::Click3 => "CLICK_3",
            Gesture::Click4 => "CLICK_4",
            Gesture::Click5 => "CLICK_5",
            Gesture::Hold => "HOLD",
            Gesture::ClickHold => "CLICK_HOLD",
            Gesture::TwoClickHold => "2CLICK_HOLD",
        }
    }

    /// Human-friendly display label.
    pub const fn label(self) -> &'static str {
        match self {
            Gesture::Click1 => "1 Click",
            Gesture::Click2 => "2 Clicks",
            Gesture::Click3 => "3 Clicks",
            Gesture::Click4 => "4 Clicks",
            Gesture::Click5 => "5+ Clicks",
            Gesture::Hold => "Hold (>= 1.7s)",
            Gesture::ClickHold => "1 Click + Hold",
            Gesture::TwoClickHold => "2 Clicks + Hold",
        }
    }

    /// Timing summary matching `MexDex_Firmware.ino` thresholds.
    pub const fn hint(self) -> &'static str {
        match self {
            Gesture::Click1 => "Single tap (< 1700 ms, 350 ms gap)",
            Gesture::Click2 => "Double tap (< 1700 ms, 350 ms gap)",
            Gesture::Click3 => "Triple tap (< 1700 ms, 350 ms gap)",
            Gesture::Click4 => "Quadruple tap (< 1700 ms, 350 ms gap)",
            Gesture::Click5 => "5 or more taps (< 1700 ms, 350 ms gap)",
            Gesture::Hold => "Press and hold >= 1700 ms",
            Gesture::ClickHold => "1 tap then hold >= 1700 ms",
            Gesture::TwoClickHold => "2 taps then hold >= 1700 ms",
        }
    }

    /// Parses a single trimmed line emitted by `MexDex_Firmware.ino`.
    pub fn from_wire(raw: &str) -> Option<Self> {
        match raw.trim() {
            "CLICK_1" => Some(Gesture::Click1),
            "CLICK_2" => Some(Gesture::Click2),
            "CLICK_3" => Some(Gesture::Click3),
            "CLICK_4" => Some(Gesture::Click4),
            "CLICK_5" => Some(Gesture::Click5),
            "HOLD" => Some(Gesture::Hold),
            "CLICK_HOLD" => Some(Gesture::ClickHold),
            "2CLICK_HOLD" => Some(Gesture::TwoClickHold),
            _ => None,
        }
    }
}

impl fmt::Display for Gesture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({})", self.label(), self.wire_token())
    }
}

/// Incremental newline-delimited serial frame decoder.
#[derive(Debug, Default)]
pub struct SerialLineParser {
    buffer: String,
}

/// Decoded item from a serial chunk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SerialEvent {
    Gesture(Gesture),
    Pong(String),
    Unknown(String),
}

impl SerialLineParser {
    pub fn new() -> Self {
        Self::default()
    }

    /// Feeds arbitrary bytes from USB CDC serial and returns completed lines as events.
    pub fn push_bytes(&mut self, chunk: &[u8]) -> Vec<SerialEvent> {
        let text = String::from_utf8_lossy(chunk);
        self.buffer.push_str(&text);

        // Guard against unbounded growth if garbage is received without newlines
        if self.buffer.len() > 8192 {
            let drain_to = self.buffer.len() - 1024;
            self.buffer.drain(..drain_to);
        }

        let mut events = Vec::new();
        while let Some(pos) = self.buffer.find('\n') {
            let line = self.buffer[..pos].trim().to_string();
            self.buffer.drain(..=pos);
            if line.is_empty() {
                continue;
            }
            if let Some(g) = Gesture::from_wire(&line) {
                events.push(SerialEvent::Gesture(g));
            } else if line.starts_with("PONG") {
                events.push(SerialEvent::Pong(line));
            } else {
                events.push(SerialEvent::Unknown(line));
            }
        }
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_eight_firmware_gestures() {
        for g in Gesture::ALL {
            assert_eq!(Gesture::from_wire(g.wire_token()), Some(g));
            let with_crlf = format!("  {}\r\n", g.wire_token());
            assert_eq!(Gesture::from_wire(&with_crlf), Some(g));
        }
        assert_eq!(Gesture::from_wire("CLICK_6"), None);
        assert_eq!(Gesture::from_wire(""), None);
    }

    #[test]
    fn decodes_fragmented_serial_chunks() {
        let mut parser = SerialLineParser::new();
        assert!(parser.push_bytes(b"CLI").is_empty());
        assert!(parser.push_bytes(b"CK_HOLD\r").is_empty());
        let events = parser.push_bytes(b"\n2CLICK_HOLD\nPONG:MEXDEX_V1\r\n");
        assert_eq!(
            events,
            vec![
                SerialEvent::Gesture(Gesture::ClickHold),
                SerialEvent::Gesture(Gesture::TwoClickHold),
                SerialEvent::Pong("PONG:MEXDEX_V1".to_string()),
            ]
        );
    }
}
