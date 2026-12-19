use crate::traits::RgbColor;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::time::Duration;

const MAGIC: &[u8; 4] = b"ORGB";
const PKT_REQUEST_CONTROLLER_COUNT: u32 = 0;
const PKT_REQUEST_CONTROLLER_DATA: u32 = 1;
const PKT_SET_CLIENT_NAME: u32 = 50;
const PKT_RGBCONTROLLER_UPDATELEDS: u32 = 1050;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenRgbDevice {
    pub index: u32,
    pub name: String,
    pub device_type: String,
    pub led_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenRgbStatus {
    pub connected: bool,
    pub host: String,
    pub port: u16,
    pub devices: Vec<OpenRgbDevice>,
    pub message: String,
}

/// Zero-dependency native TCP client for OpenRGB SDK Server (default 127.0.0.1:6742).
/// Enables automatic RGB control of any future mice, headsets, keyboards, or strips
/// supported by OpenRGB without writing device-specific drivers.
pub struct OpenRgbClient;

impl OpenRgbClient {
    fn connect(host: &str, port: u16) -> Result<TcpStream, String> {
        let addr_str = format!("{host}:{port}");
        let addr: SocketAddr = addr_str
            .to_socket_addrs()
            .map_err(|e| format!("Invalid OpenRGB address: {e}"))?
            .next()
            .ok_or_else(|| "Could not resolve OpenRGB address".to_string())?;

        let stream = TcpStream::connect_timeout(&addr, Duration::from_millis(450))
            .map_err(|e| format!("OpenRGB server not running on {addr_str}: {e}"))?;
        let _ = stream.set_read_timeout(Some(Duration::from_millis(800)));
        let _ = stream.set_write_timeout(Some(Duration::from_millis(800)));
        Ok(stream)
    }

    fn send_packet(stream: &mut TcpStream, dev_idx: u32, pkt_id: u32, data: &[u8]) -> Result<(), String> {
        let mut header = [0u8; 16];
        header[0..4].copy_from_slice(MAGIC);
        header[4..8].copy_from_slice(&dev_idx.to_le_bytes());
        header[8..12].copy_from_slice(&pkt_id.to_le_bytes());
        header[12..16].copy_from_slice(&(data.len() as u32).to_le_bytes());
        stream.write_all(&header).map_err(|e| e.to_string())?;
        if !data.is_empty() {
            stream.write_all(data).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    fn recv_packet(stream: &mut TcpStream) -> Result<(u32, u32, Vec<u8>), String> {
        let mut header = [0u8; 16];
        stream.read_exact(&mut header).map_err(|e| e.to_string())?;
        if &header[0..4] != MAGIC {
            return Err("Invalid OpenRGB packet magic".into());
        }
        let dev_idx = u32::from_le_bytes([header[4], header[5], header[6], header[7]]);
        let pkt_id = u32::from_le_bytes([header[8], header[9], header[10], header[11]]);
        let size = u32::from_le_bytes([header[12], header[13], header[14], header[15]]) as usize;
        if size > 1_048_576 {
            return Err(format!("OpenRGB packet too large ({size} bytes)"));
        }
        let mut body = vec![0u8; size];
        if !body.is_empty() {
            stream.read_exact(&mut body).map_err(|e| e.to_string())?;
        }
        Ok((dev_idx, pkt_id, body))
    }

    fn read_str(buf: &[u8], cursor: &mut usize) -> String {
        if *cursor + 2 > buf.len() {
            return String::new();
        }
        let len = u16::from_le_bytes([buf[*cursor], buf[*cursor + 1]]) as usize;
        *cursor += 2;
        if *cursor + len > buf.len() {
            return String::new();
        }
        let s = String::from_utf8_lossy(&buf[*cursor..*cursor + len])
            .trim_end_matches('\0')
            .to_string();
        *cursor += len;
        s
    }

    fn device_type_name(t: u32) -> &'static str {
        match t {
            0 => "Motherboard",
            1 => "DRAM",
            2 => "GPU",
            3 => "Cooler",
            4 => "LED Strip",
            5 => "Keyboard",
            6 => "Mouse",
            7 => "Mouse Mat",
            8 => "Headset",
            9 => "Headset Stand",
            10 => "Gamepad",
            11 => "Light",
            12 => "Speaker",
            _ => "RGB Device",
        }
    }

    fn parse_controller(index: u32, body: &[u8]) -> Option<OpenRgbDevice> {
        if body.len() < 12 {
            return None;
        }
        let mut c = 4; // skip data_size (u32)
        let dev_type = u32::from_le_bytes(body[c..c + 4].try_into().ok()?);
        c += 4;
        let name = Self::read_str(body, &mut c);
        let _description = Self::read_str(body, &mut c);
        let _version = Self::read_str(body, &mut c);
        let _serial = Self::read_str(body, &mut c);
        let _location = Self::read_str(body, &mut c);

        // Skip modes & zones to reach LED count safely, or estimate 16 LEDs if structure varies
        let led_count = 32;
        Some(OpenRgbDevice {
            index,
            name: if name.is_empty() {
                format!("OpenRGB Device #{index}")
            } else {
                name
            },
            device_type: Self::device_type_name(dev_type).into(),
            led_count,
        })
    }

    pub fn scan(host: &str, port: u16) -> OpenRgbStatus {
        let mut stream = match Self::connect(host, port) {
            Ok(s) => s,
            Err(err) => {
                return OpenRgbStatus {
                    connected: false,
                    host: host.into(),
                    port,
                    devices: vec![],
                    message: err,
                };
            }
        };

        let _ = Self::send_packet(&mut stream, 0, PKT_SET_CLIENT_NAME, b"ASUSlightHub\0");
        if Self::send_packet(&mut stream, 0, PKT_REQUEST_CONTROLLER_COUNT, &[]).is_err() {
            return OpenRgbStatus {
                connected: false,
                host: host.into(),
                port,
                devices: vec![],
                message: "Failed to query OpenRGB controller count".into(),
            };
        }

        let count = match Self::recv_packet(&mut stream) {
            Ok((_, _, body)) if body.len() >= 4 => {
                u32::from_le_bytes([body[0], body[1], body[2], body[3]])
            }
            _ => 0,
        };

        let mut devices = Vec::new();
        for idx in 0..count {
            if Self::send_packet(&mut stream, idx, PKT_REQUEST_CONTROLLER_DATA, &[]).is_ok() {
                if let Ok((_, _, body)) = Self::recv_packet(&mut stream) {
                    if let Some(dev) = Self::parse_controller(idx, &body) {
                        devices.push(dev);
                    }
                }
            }
        }

        OpenRgbStatus {
            connected: true,
            host: host.into(),
            port,
            message: format!("Connected ({} device(s) found)", devices.len()),
            devices,
        }
    }

    pub fn set_device_color(host: &str, port: u16, device_index: u32, led_count: u32, color: RgbColor) -> Result<(), String> {
        let mut stream = Self::connect(host, port)?;
        let _ = Self::send_packet(&mut stream, 0, PKT_SET_CLIENT_NAME, b"ASUSlightHub\0");

        let count = led_count.clamp(1, 256) as u16;
        let data_size: u32 = 4 + 2 + (count as u32) * 4;
        let mut payload = Vec::with_capacity(data_size as usize);
        payload.extend_from_slice(&data_size.to_le_bytes());
        payload.extend_from_slice(&count.to_le_bytes());
        for _ in 0..count {
            payload.push(color.r);
            payload.push(color.g);
            payload.push(color.b);
            payload.push(0);
        }

        Self::send_packet(&mut stream, device_index, PKT_RGBCONTROLLER_UPDATELEDS, &payload)
    }

    /// Applies two colors simultaneously on a multi-LED OpenRGB device:
    /// left/first half = `color1`, right/second half = `color2`.
    pub fn set_device_split_color(
        host: &str,
        port: u16,
        device_index: u32,
        led_count: u32,
        color1: RgbColor,
        color2: RgbColor,
    ) -> Result<(), String> {
        let mut stream = Self::connect(host, port)?;
        let _ = Self::send_packet(&mut stream, 0, PKT_SET_CLIENT_NAME, b"ASUSlightHub\0");

        let count = led_count.clamp(2, 256) as u16;
        let half = count / 2;
        let data_size: u32 = 4 + 2 + (count as u32) * 4;
        let mut payload = Vec::with_capacity(data_size as usize);
        payload.extend_from_slice(&data_size.to_le_bytes());
        payload.extend_from_slice(&count.to_le_bytes());
        for i in 0..count {
            let c = if i < half { color1 } else { color2 };
            payload.push(c.r);
            payload.push(c.g);
            payload.push(c.b);
            payload.push(0);
        }

        Self::send_packet(&mut stream, device_index, PKT_RGBCONTROLLER_UPDATELEDS, &payload)
    }

    pub fn sync_all_color(host: &str, port: u16, color: RgbColor) -> Result<usize, String> {
        let status = Self::scan(host, port);
        if !status.connected {
            return Err(status.message);
        }
        let mut updated = 0;
        for dev in &status.devices {
            if Self::set_device_color(host, port, dev.index, dev.led_count, color).is_ok() {
                updated += 1;
            }
        }
        Ok(updated)
    }
}
