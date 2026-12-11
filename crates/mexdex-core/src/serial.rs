// Copyright (c) 2026 Vikalp Sharma — All Rights Reserved (see LICENSE).

//! Desktop USB CDC Serial discovery & streaming listener (115200 baud).

#[cfg(not(target_os = "android"))]
use crate::protocol::{SerialEvent, SerialLineParser};
#[cfg(not(target_os = "android"))]
use std::io::{Read, Write};
#[cfg(not(target_os = "android"))]
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct DetectedPort {
    pub name: String,
    pub label: String,
    pub is_likely_mexdex: bool,
}

#[cfg(not(target_os = "android"))]
pub fn list_serial_ports() -> Vec<DetectedPort> {
    let Ok(ports) = serialport::available_ports() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for p in ports {
        let (label, likely) = match &p.port_type {
            serialport::SerialPortType::UsbPort(info) => {
                let prod = info.product.clone().unwrap_or_default();
                let mfg = info.manufacturer.clone().unwrap_or_default();
                // Seeed XIAO RP2040 VID=0x2886, Arduino=0x2341, RP2040=0x2E8A
                let likely = matches!(info.vid, 0x2886 | 0x2341 | 0x2E8A | 0x1A86 | 0x10C4);
                let text = if !prod.is_empty() {
                    format!("{} ({prod})", p.port_name)
                } else if !mfg.is_empty() {
                    format!("{} ({mfg})", p.port_name)
                } else {
                    format!("{} (USB {:04X}:{:04X})", p.port_name, info.vid, info.pid)
                };
                (text, likely)
            }
            _ => (p.port_name.clone(), p.port_name.contains("ACM") || p.port_name.contains("COM")),
        };
        out.push(DetectedPort {
            name: p.port_name,
            label,
            is_likely_mexdex: likely,
        });
    }
    out.sort_by_key(|d| (!d.is_likely_mexdex, d.name.clone()));
    out
}

#[cfg(not(target_os = "android"))]
pub fn read_serial_session<FStatus, FEvent, FKeepGoing>(
    port_name: &str,
    baud: u32,
    mut on_status: FStatus,
    mut on_event: FEvent,
    mut keep_going: FKeepGoing,
) where
    FStatus: FnMut(bool, &str),
    FEvent: FnMut(SerialEvent),
    FKeepGoing: FnMut() -> bool,
{
    let builder = serialport::new(port_name, baud).timeout(Duration::from_millis(80));
    match builder.open() {
        Ok(mut port) => {
            let _ = port.write_data_terminal_ready(true);
            let _ = port.write_all(b"PING\n");
            on_status(true, &format!("Connected to {port_name} @ {baud} baud"));

            let mut parser = SerialLineParser::new();
            let mut buf = [0u8; 512];
            while keep_going() {
                match port.read(&mut buf) {
                    Ok(n) if n > 0 => {
                        for ev in parser.push_bytes(&buf[..n]) {
                            on_event(ev);
                        }
                    }
                    Ok(_) => {}
                    Err(ref e) if e.kind() == std::io::ErrorKind::TimedOut => {}
                    Err(e) => {
                        on_status(false, &format!("Serial disconnected: {e}"));
                        break;
                    }
                }
            }
        }
        Err(e) => {
            on_status(false, &format!("Cannot open {port_name}: {e}"));
        }
    }
}
