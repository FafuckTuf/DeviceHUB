use crate::traits::RgbColor;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

const MAGIC: &[u8; 4] = b"ORGB";
const PKT_REQUEST_CONTROLLER_COUNT: u32 = 0;
const PKT_REQUEST_CONTROLLER_DATA: u32 = 1;
const PKT_REQUEST_PROTOCOL_VERSION: u32 = 40;
const PKT_SET_CLIENT_NAME: u32 = 50;
const PKT_RGBCONTROLLER_UPDATELEDS: u32 = 1050;

/// Maximum OpenRGB SDK protocol version implemented by this client.
/// Negotiates down automatically for older servers (0..=4).
const CLIENT_PROTOCOL_VERSION: u32 = 4;
const MAX_PACKET_SIZE: usize = 1_048_576;
const MAX_UPDATE_LEDS: u32 = 1024;
const MAX_CONTROLLERS: u32 = 256;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OpenRgbDevice {
    pub index: u32,
    pub name: String,
    pub device_type: String,
    pub led_count: u32,
    #[serde(default)]
    pub zone_led_counts: Vec<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenRgbStatus {
    pub connected: bool,
    pub host: String,
    pub port: u16,
    pub devices: Vec<OpenRgbDevice>,
    pub message: String,
}

struct ByteReader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> ByteReader<'a> {
    fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    fn take(&mut self, n: usize, ctx: &str) -> Result<&'a [u8], String> {
        let end = self
            .pos
            .checked_add(n)
            .ok_or_else(|| format!("OpenRGB buffer overflow reading {ctx}"))?;
        if end > self.buf.len() {
            return Err(format!(
                "Truncated OpenRGB controller data reading {ctx} (need {n} bytes at offset {}, len {})",
                self.pos,
                self.buf.len()
            ));
        }
        let slice = &self.buf[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    fn skip(&mut self, n: usize, ctx: &str) -> Result<(), String> {
        let _ = self.take(n, ctx)?;
        Ok(())
    }

    fn read_u16(&mut self, ctx: &str) -> Result<u16, String> {
        let b = self.take(2, ctx)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    fn read_u32(&mut self, ctx: &str) -> Result<u32, String> {
        let b = self.take(4, ctx)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn read_i32(&mut self, ctx: &str) -> Result<i32, String> {
        let b = self.take(4, ctx)?;
        Ok(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn read_string(&mut self, ctx: &str) -> Result<String, String> {
        let len = self.read_u16(ctx)? as usize;
        let bytes = self.take(len, ctx)?;
        Ok(String::from_utf8_lossy(bytes)
            .trim_end_matches('\0')
            .to_string())
    }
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

/// Parses an OpenRGB `REQUEST_CONTROLLER_DATA` binary payload for protocol versions 0..=4 (plus v5 zone flags).
fn parse_controller_data(payload: &[u8], protocol_version: u32) -> Result<OpenRgbDevice, String> {
    let mut r = ByteReader::new(payload);

    let _data_size = r.read_u32("data_size")?;
    let dev_type = r.read_u32("device_type")?;
    let name = r.read_string("name")?;
    if protocol_version >= 1 {
        let _vendor = r.read_string("vendor")?;
    }
    let _description = r.read_string("description")?;
    let _version = r.read_string("version")?;
    let _serial = r.read_string("serial")?;
    let _location = r.read_string("location")?;

    // Modes
    let num_modes = r.read_u16("num_modes")?;
    let _active_mode = r.read_i32("active_mode")?;
    for i in 0..num_modes {
        let _mode_name = r.read_string("mode.name")?;
        let _mode_value = r.read_i32("mode.value")?;
        let _mode_flags = r.read_u32("mode.flags")?;
        let _mode_speed_min = r.read_u32("mode.speed_min")?;
        let _mode_speed_max = r.read_u32("mode.speed_max")?;
        if protocol_version >= 3 {
            let _mode_brightness_min = r.read_u32("mode.brightness_min")?;
            let _mode_brightness_max = r.read_u32("mode.brightness_max")?;
        }
        let _mode_colors_min = r.read_u32("mode.colors_min")?;
        let _mode_colors_max = r.read_u32("mode.colors_max")?;
        let _mode_speed = r.read_u32("mode.speed")?;
        if protocol_version >= 3 {
            let _mode_brightness = r.read_u32("mode.brightness")?;
        }
        let _mode_direction = r.read_u32("mode.direction")?;
        let _mode_color_mode = r.read_u32("mode.color_mode")?;
        let mode_num_colors = r.read_u16("mode.num_colors")? as usize;
        let color_bytes = mode_num_colors
            .checked_mul(4)
            .ok_or_else(|| format!("OpenRGB mode[{i}] color count overflow"))?;
        r.skip(color_bytes, "mode.colors")?;
    }

    // Zones
    let num_zones = r.read_u16("num_zones")?;
    let mut zone_led_counts = Vec::with_capacity(num_zones as usize);
    for _ in 0..num_zones {
        let _zone_name = r.read_string("zone.name")?;
        let _zone_type = r.read_i32("zone.type")?;
        let _zone_leds_min = r.read_u32("zone.leds_min")?;
        let _zone_leds_max = r.read_u32("zone.leds_max")?;
        let zone_leds_count = r.read_u32("zone.leds_count")?;
        let zone_matrix_len = r.read_u16("zone.matrix_len")? as usize;
        if zone_matrix_len > 0 {
            r.skip(zone_matrix_len, "zone.matrix_map")?;
        }
        if protocol_version >= 4 {
            let num_segments = r.read_u16("zone.num_segments")?;
            for _ in 0..num_segments {
                let _seg_name = r.read_string("segment.name")?;
                let _seg_type = r.read_i32("segment.type")?;
                let _seg_start_idx = r.read_u32("segment.start_idx")?;
                let _seg_leds_count = r.read_u32("segment.leds_count")?;
            }
        }
        if protocol_version >= 5 {
            let _zone_flags = r.read_u32("zone.flags")?;
        }
        zone_led_counts.push(zone_leds_count);
    }

    // LEDs
    let num_leds = r.read_u16("num_leds")?;
    for _ in 0..num_leds {
        let _led_name = r.read_string("led.name")?;
        let _led_value = r.read_u32("led.value")?;
    }

    // Colors
    let num_colors = r.read_u16("num_colors")? as usize;
    let color_bytes = num_colors
        .checked_mul(4)
        .ok_or_else(|| "OpenRGB device color count overflow".to_string())?;
    r.skip(color_bytes, "colors")?;

    let zone_sum: u32 = zone_led_counts
        .iter()
        .copied()
        .fold(0u32, u32::saturating_add);
    let led_count = if num_leds > 0 {
        num_leds as u32
    } else {
        zone_sum
    };

    Ok(OpenRgbDevice {
        index: 0,
        name: if name.is_empty() {
            "OpenRGB Device".into()
        } else {
            name
        },
        device_type: device_type_name(dev_type).into(),
        led_count,
        zone_led_counts,
    })
}

/// Chooses the split LED index for dual-color mode.
/// When the device has 2+ zones, splits on the zone boundary closest to the midpoint;
/// otherwise splits evenly in half.
fn compute_split_point(led_count: u32, zone_led_counts: &[u32]) -> u16 {
    let total = led_count.clamp(2, MAX_UPDATE_LEDS);
    let target = total / 2;

    if zone_led_counts.len() >= 2 {
        let mut cumulative: u32 = 0;
        let mut best_boundary: Option<u32> = None;
        let mut best_dist: u32 = u32::MAX;

        for &z_leds in &zone_led_counts[..zone_led_counts.len() - 1] {
            cumulative = cumulative.saturating_add(z_leds);
            if cumulative >= 1 && cumulative < total {
                let dist = cumulative.abs_diff(target);
                if dist < best_dist {
                    best_dist = dist;
                    best_boundary = Some(cumulative);
                }
            }
        }
        if let Some(boundary) = best_boundary {
            return boundary as u16;
        }
    }

    target.max(1) as u16
}

fn build_update_leds_payload(
    count: u16,
    split: u16,
    color1: RgbColor,
    color2: RgbColor,
) -> Vec<u8> {
    let data_size: u32 = 4 + 2 + (count as u32) * 4;
    let mut payload = Vec::with_capacity(data_size as usize);
    payload.extend_from_slice(&data_size.to_le_bytes());
    payload.extend_from_slice(&count.to_le_bytes());
    for i in 0..count {
        let c = if i < split { color1 } else { color2 };
        payload.push(c.r);
        payload.push(c.g);
        payload.push(c.b);
        payload.push(0);
    }
    payload
}

fn build_single_or_split_payload(
    led_count: u32,
    zone_led_counts: &[u32],
    color1: RgbColor,
    color2: RgbColor,
) -> Result<Vec<u8>, String> {
    if led_count == 0 {
        return Err("Device reports 0 LEDs".into());
    }
    if led_count == 1 {
        return Ok(build_update_leds_payload(1, 1, color1, color1));
    }
    let count = led_count.min(MAX_UPDATE_LEDS) as u16;
    let split = compute_split_point(u32::from(count), zone_led_counts);
    Ok(build_update_leds_payload(count, split, color1, color2))
}

/// Zero-dependency native TCP client for OpenRGB SDK Server (default 127.0.0.1:6742).
/// Enables automatic RGB control of any future mice, headsets, keyboards, or strips
/// supported by OpenRGB without writing device-specific drivers.
pub struct OpenRgbClient;

impl OpenRgbClient {
    fn connect(host: &str, port: u16) -> Result<TcpStream, String> {
        let addr_str = format!("{host}:{port}");
        let addrs = addr_str
            .to_socket_addrs()
            .map_err(|e| format!("Invalid OpenRGB address: {e}"))?;

        let mut saw_addr = false;
        let mut last_err = None;
        let mut connected_stream = None;
        for addr in addrs {
            saw_addr = true;
            match TcpStream::connect_timeout(&addr, Duration::from_millis(450)) {
                Ok(stream) => {
                    connected_stream = Some(stream);
                    break;
                }
                Err(e) => {
                    last_err = Some(e);
                }
            }
        }

        if !saw_addr {
            return Err("Could not resolve OpenRGB address".to_string());
        }

        let stream = connected_stream.ok_or_else(|| {
            let err = last_err
                .map(|e| e.to_string())
                .unwrap_or_else(|| "Unknown connection error".to_string());
            format!("OpenRGB server not running on {addr_str}: {err}")
        })?;
        let _ = stream.set_read_timeout(Some(Duration::from_millis(800)));
        let _ = stream.set_write_timeout(Some(Duration::from_millis(800)));
        Ok(stream)
    }

    fn negotiate_protocol(stream: &mut TcpStream) -> u32 {
        let req = CLIENT_PROTOCOL_VERSION.to_le_bytes();
        if let Err(e) = Self::send_packet(stream, 0, PKT_REQUEST_PROTOCOL_VERSION, &req) {
            log::warn!("OpenRGB protocol version request failed, falling back to v0: {e}");
            return 0;
        }

        let _ = stream.set_read_timeout(Some(Duration::from_millis(300)));
        let negotiated = match Self::recv_packet(stream) {
            Ok((_, pkt_id, body)) if pkt_id == PKT_REQUEST_PROTOCOL_VERSION && body.len() >= 4 => {
                let server_ver = u32::from_le_bytes([body[0], body[1], body[2], body[3]]);
                server_ver.min(CLIENT_PROTOCOL_VERSION)
            }
            Ok((_, pkt_id, _)) => {
                log::warn!("Unexpected OpenRGB response pkt_id={pkt_id} during version negotiation; using v0");
                0
            }
            Err(e) => {
                log::warn!("OpenRGB server did not reply to protocol negotiation ({e}); assuming legacy v0");
                0
            }
        };
        let _ = stream.set_read_timeout(Some(Duration::from_millis(800)));
        negotiated
    }

    fn connect_and_handshake(host: &str, port: u16) -> Result<(TcpStream, u32), String> {
        let mut stream = Self::connect(host, port)?;
        let proto = Self::negotiate_protocol(&mut stream);
        if let Err(e) = Self::send_packet(&mut stream, 0, PKT_SET_CLIENT_NAME, b"DeviceHUB\0") {
            log::warn!("OpenRGB SET_CLIENT_NAME failed: {e}");
        }
        Ok((stream, proto))
    }

    fn send_packet(
        stream: &mut TcpStream,
        dev_idx: u32,
        pkt_id: u32,
        data: &[u8],
    ) -> Result<(), String> {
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
        if size > MAX_PACKET_SIZE {
            return Err(format!("OpenRGB packet too large ({size} bytes)"));
        }
        let mut body = vec![0u8; size];
        if !body.is_empty() {
            stream.read_exact(&mut body).map_err(|e| e.to_string())?;
        }
        Ok((dev_idx, pkt_id, body))
    }

    fn fetch_controller(
        stream: &mut TcpStream,
        idx: u32,
        proto: u32,
    ) -> Result<OpenRgbDevice, String> {
        let req_bytes = proto.to_le_bytes();
        let req: &[u8] = if proto >= 1 { &req_bytes } else { &[] };
        Self::send_packet(stream, idx, PKT_REQUEST_CONTROLLER_DATA, req)?;
        let (_, pkt_id, body) = Self::recv_packet(stream)?;
        if pkt_id != PKT_REQUEST_CONTROLLER_DATA {
            return Err(format!(
                "Unexpected OpenRGB packet id {pkt_id} for controller #{idx}"
            ));
        }
        let mut dev = parse_controller_data(&body, proto)?;
        dev.index = idx;
        if dev.name == "OpenRGB Device" {
            dev.name = format!("OpenRGB Device #{idx}");
        }
        Ok(dev)
    }

    fn scan_on_stream(stream: &mut TcpStream, host: &str, port: u16, proto: u32) -> OpenRgbStatus {
        if Self::send_packet(stream, 0, PKT_REQUEST_CONTROLLER_COUNT, &[]).is_err() {
            return OpenRgbStatus {
                connected: false,
                host: host.into(),
                port,
                devices: vec![],
                message: "Failed to query OpenRGB controller count".into(),
            };
        }

        let mut raw_count = None;
        for _ in 0..4 {
            match Self::recv_packet(stream) {
                Ok((_, pkt_id, body)) if pkt_id == PKT_REQUEST_CONTROLLER_COUNT => {
                    if body.len() >= 4 {
                        raw_count = Some(u32::from_le_bytes([body[0], body[1], body[2], body[3]]));
                    }
                    break;
                }
                Ok((_, pkt_id, _)) => {
                    log::debug!(
                        "OpenRGB skipping unexpected pkt_id={pkt_id} while waiting for controller count"
                    );
                }
                Err(_) => break,
            }
        }

        let Some(raw_count) = raw_count else {
            log::warn!("OpenRGB failed to read controller count");
            return OpenRgbStatus {
                connected: false,
                host: host.into(),
                port,
                devices: vec![],
                message: "Failed to read OpenRGB controller count".into(),
            };
        };

        if raw_count > MAX_CONTROLLERS {
            log::warn!(
                "OpenRGB reported {raw_count} controllers; capping scan at {MAX_CONTROLLERS}"
            );
        }
        let count = raw_count.min(MAX_CONTROLLERS);

        let mut devices = Vec::new();
        for idx in 0..count {
            match Self::fetch_controller(stream, idx, proto) {
                Ok(dev) => devices.push(dev),
                Err(e) => log::warn!("Skipping OpenRGB controller #{idx}: {e}"),
            }
        }

        OpenRgbStatus {
            connected: true,
            host: host.into(),
            port,
            message: format!("Connected v{proto} ({} device(s) found)", devices.len()),
            devices,
        }
    }

    pub fn scan(host: &str, port: u16) -> OpenRgbStatus {
        let (mut stream, proto) = match Self::connect_and_handshake(host, port) {
            Ok(pair) => pair,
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
        Self::scan_on_stream(&mut stream, host, port, proto)
    }

    pub fn set_device_color(
        host: &str,
        port: u16,
        device_index: u32,
        led_count: u32,
        color: RgbColor,
    ) -> Result<(), String> {
        if led_count == 0 {
            return Err("Device reports 0 LEDs".into());
        }
        let (mut stream, _proto) = Self::connect_and_handshake(host, port)?;
        let count = led_count.min(MAX_UPDATE_LEDS) as u16;
        let payload = build_update_leds_payload(count, count, color, color);
        Self::send_packet(
            &mut stream,
            device_index,
            PKT_RGBCONTROLLER_UPDATELEDS,
            &payload,
        )
    }

    /// Applies two colors simultaneously on a multi-LED OpenRGB device, splitting along
    /// explicit `zone_led_counts` boundaries when 2+ zones are present (or evenly in half otherwise).
    pub fn set_device_split_color_with_zones(
        host: &str,
        port: u16,
        device_index: u32,
        led_count: u32,
        zone_led_counts: &[u32],
        color1: RgbColor,
        color2: RgbColor,
    ) -> Result<(), String> {
        let payload = build_single_or_split_payload(led_count, zone_led_counts, color1, color2)?;
        let (mut stream, _proto) = Self::connect_and_handshake(host, port)?;
        Self::send_packet(
            &mut stream,
            device_index,
            PKT_RGBCONTROLLER_UPDATELEDS,
            &payload,
        )
    }

    /// Applies two colors simultaneously on a multi-LED OpenRGB device.
    /// Fetches real controller LED/zone metadata over the same connection to split along
    /// zone boundaries when available, falling back to half of `led_count`.
    pub fn set_device_split_color(
        host: &str,
        port: u16,
        device_index: u32,
        led_count: u32,
        color1: RgbColor,
        color2: RgbColor,
    ) -> Result<(), String> {
        let (mut stream, proto) = Self::connect_and_handshake(host, port)?;
        let (effective_leds, zones) = match Self::fetch_controller(&mut stream, device_index, proto)
        {
            Ok(dev) if dev.led_count > 0 => (dev.led_count, dev.zone_led_counts),
            Ok(dev) => (led_count, dev.zone_led_counts),
            Err(e) => {
                log::warn!("OpenRGB could not fetch zones for device #{device_index} ({e}); splitting evenly");
                (led_count, Vec::new())
            }
        };

        let payload = build_single_or_split_payload(effective_leds, &zones, color1, color2)?;
        Self::send_packet(
            &mut stream,
            device_index,
            PKT_RGBCONTROLLER_UPDATELEDS,
            &payload,
        )
    }

    pub fn sync_all_color(host: &str, port: u16, color: RgbColor) -> Result<usize, String> {
        let (mut stream, proto) = Self::connect_and_handshake(host, port)?;
        let status = Self::scan_on_stream(&mut stream, host, port, proto);
        if !status.connected {
            return Err(status.message);
        }
        let mut updated = 0;
        for dev in &status.devices {
            if dev.led_count == 0 {
                continue;
            }
            let count = dev.led_count.min(MAX_UPDATE_LEDS) as u16;
            let payload = build_update_leds_payload(count, count, color, color);
            if Self::send_packet(
                &mut stream,
                dev.index,
                PKT_RGBCONTROLLER_UPDATELEDS,
                &payload,
            )
            .is_ok()
            {
                updated += 1;
            }
        }
        Ok(updated)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn push_str(out: &mut Vec<u8>, s: &str) {
        let bytes = s.as_bytes();
        let len = (bytes.len() + 1) as u16;
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(bytes);
        out.push(0);
    }

    fn push_mode(out: &mut Vec<u8>, name: &str, proto: u32, num_colors: u16) {
        push_str(out, name);
        out.extend_from_slice(&0i32.to_le_bytes()); // value
        out.extend_from_slice(&0u32.to_le_bytes()); // flags
        out.extend_from_slice(&0u32.to_le_bytes()); // speed_min
        out.extend_from_slice(&10u32.to_le_bytes()); // speed_max
        if proto >= 3 {
            out.extend_from_slice(&0u32.to_le_bytes()); // brightness_min
            out.extend_from_slice(&100u32.to_le_bytes()); // brightness_max
        }
        out.extend_from_slice(&0u32.to_le_bytes()); // colors_min
        out.extend_from_slice(&4u32.to_le_bytes()); // colors_max
        out.extend_from_slice(&5u32.to_le_bytes()); // speed
        if proto >= 3 {
            out.extend_from_slice(&100u32.to_le_bytes()); // brightness
        }
        out.extend_from_slice(&0u32.to_le_bytes()); // direction
        out.extend_from_slice(&1u32.to_le_bytes()); // color_mode
        out.extend_from_slice(&num_colors.to_le_bytes());
        for _ in 0..num_colors {
            out.extend_from_slice(&[255, 0, 128, 0]);
        }
    }

    fn push_zone(
        out: &mut Vec<u8>,
        name: &str,
        zone_type: i32,
        leds_count: u32,
        matrix_map: Option<&[u8]>,
        segments: &[(&str, i32, u32, u32)],
        proto: u32,
    ) {
        push_str(out, name);
        out.extend_from_slice(&zone_type.to_le_bytes());
        out.extend_from_slice(&leds_count.to_le_bytes()); // leds_min
        out.extend_from_slice(&leds_count.to_le_bytes()); // leds_max
        out.extend_from_slice(&leds_count.to_le_bytes()); // leds_count
        if let Some(m) = matrix_map {
            out.extend_from_slice(&(m.len() as u16).to_le_bytes());
            out.extend_from_slice(m);
        } else {
            out.extend_from_slice(&0u16.to_le_bytes());
        }
        if proto >= 4 {
            out.extend_from_slice(&(segments.len() as u16).to_le_bytes());
            for &(s_name, s_type, start_idx, s_count) in segments {
                push_str(out, s_name);
                out.extend_from_slice(&s_type.to_le_bytes());
                out.extend_from_slice(&start_idx.to_le_bytes());
                out.extend_from_slice(&s_count.to_le_bytes());
            }
        }
        if proto >= 5 {
            out.extend_from_slice(&0u32.to_le_bytes()); // flags
        }
    }

    type FixtureZone<'a> = (
        &'a str,
        i32,
        u32,
        Option<&'a [u8]>,
        Vec<(&'a str, i32, u32, u32)>,
    );

    fn build_controller_fixture(
        proto: u32,
        dev_type: u32,
        name: &str,
        vendor: &str,
        zones: &[FixtureZone<'_>],
        explicit_num_leds: u16,
    ) -> Vec<u8> {
        let mut body = Vec::new();
        body.extend_from_slice(&0u32.to_le_bytes()); // placeholder data_size
        body.extend_from_slice(&dev_type.to_le_bytes());
        push_str(&mut body, name);
        if proto >= 1 {
            push_str(&mut body, vendor);
        }
        push_str(&mut body, "Test Desc");
        push_str(&mut body, "1.0");
        push_str(&mut body, "SN-001");
        push_str(&mut body, "HID: \\\\.\\test");

        // 2 modes
        body.extend_from_slice(&2u16.to_le_bytes());
        body.extend_from_slice(&0i32.to_le_bytes()); // active_mode
        push_mode(&mut body, "Direct", proto, 0);
        push_mode(&mut body, "Breathing", proto, 2);

        // Zones
        body.extend_from_slice(&(zones.len() as u16).to_le_bytes());
        for (z_name, z_type, z_count, matrix, segs) in zones {
            push_zone(&mut body, z_name, *z_type, *z_count, *matrix, segs, proto);
        }

        // LEDs
        body.extend_from_slice(&explicit_num_leds.to_le_bytes());
        for i in 0..explicit_num_leds {
            push_str(&mut body, &format!("LED {i}"));
            body.extend_from_slice(&(i as u32).to_le_bytes());
        }

        // Colors
        body.extend_from_slice(&explicit_num_leds.to_le_bytes());
        for _ in 0..explicit_num_leds {
            body.extend_from_slice(&[0, 229, 255, 0]);
        }

        let size = body.len() as u32;
        body[0..4].copy_from_slice(&size.to_le_bytes());
        body
    }

    #[test]
    fn parses_12_led_single_zone_mouse_v3() {
        let fixture = build_controller_fixture(
            3,
            6, // Mouse
            "Test Gaming Mouse",
            "Attack Shark",
            &[("Body", 1, 12, None, vec![])],
            12,
        );

        let dev = parse_controller_data(&fixture, 3).expect("should parse v3 mouse fixture");
        assert_eq!(dev.name, "Test Gaming Mouse");
        assert_eq!(dev.device_type, "Mouse");
        assert_eq!(dev.led_count, 12);
        assert_eq!(dev.zone_led_counts, vec![12]);
    }

    #[test]
    fn parses_64_led_two_zone_keyboard_v4() {
        let mut matrix = Vec::new();
        matrix.extend_from_slice(&2u32.to_le_bytes()); // height
        matrix.extend_from_slice(&2u32.to_le_bytes()); // width
        for v in [0u32, 1, 2, 3] {
            matrix.extend_from_slice(&v.to_le_bytes());
        }

        let fixture = build_controller_fixture(
            4,
            5, // Keyboard
            "Compact 64 Keyboard",
            "ASUS",
            &[
                ("Main Keys", 2, 48, Some(&matrix), vec![]),
                (
                    "Underglow Strip",
                    1,
                    16,
                    None,
                    vec![("Left", 1, 0, 8), ("Right", 1, 8, 8)],
                ),
            ],
            64,
        );

        let dev = parse_controller_data(&fixture, 4).expect("should parse v4 keyboard fixture");
        assert_eq!(dev.name, "Compact 64 Keyboard");
        assert_eq!(dev.device_type, "Keyboard");
        assert_eq!(dev.led_count, 64);
        assert_eq!(dev.zone_led_counts, vec![48, 16]);
    }

    #[test]
    fn falls_back_to_zone_sum_when_num_leds_is_zero_v0() {
        let fixture = build_controller_fixture(
            0,
            4, // LED Strip
            "Legacy Strip",
            "",
            &[
                ("Zone A", 1, 10, None, vec![]),
                ("Zone B", 1, 14, None, vec![]),
            ],
            0,
        );

        let dev = parse_controller_data(&fixture, 0).expect("should parse v0 fixture");
        assert_eq!(dev.device_type, "LED Strip");
        assert_eq!(dev.led_count, 24);
        assert_eq!(dev.zone_led_counts, vec![10, 14]);
    }

    #[test]
    fn rejects_truncated_buffer() {
        let fixture = build_controller_fixture(
            4,
            6,
            "Short Mouse",
            "Vendor",
            &[("Main", 1, 12, None, vec![])],
            12,
        );

        assert!(parse_controller_data(&[], 4).is_err());
        assert!(parse_controller_data(&fixture[..10], 4).is_err());
        assert!(parse_controller_data(&fixture[..fixture.len() - 5], 4).is_err());
    }

    #[test]
    fn split_point_prefers_zone_boundaries() {
        assert_eq!(compute_split_point(64, &[48, 16]), 48);
        assert_eq!(compute_split_point(64, &[20, 44]), 20);
        assert_eq!(compute_split_point(64, &[16, 16, 32]), 32);
        assert_eq!(compute_split_point(12, &[12]), 6);
        assert_eq!(compute_split_point(12, &[]), 6);
    }

    #[test]
    fn builds_expected_split_update_payload() {
        let c1 = RgbColor::new(255, 0, 0);
        let c2 = RgbColor::new(0, 0, 255);
        let payload = build_update_leds_payload(4, 1, c1, c2);
        assert_eq!(payload.len(), 4 + 2 + 4 * 4);
        assert_eq!(&payload[6..10], &[255, 0, 0, 0]); // LED 0 = c1
        assert_eq!(&payload[10..14], &[0, 0, 255, 0]); // LED 1 = c2
        assert_eq!(&payload[14..18], &[0, 0, 255, 0]); // LED 2 = c2
        assert_eq!(&payload[18..22], &[0, 0, 255, 0]); // LED 3 = c2
    }

    #[test]
    fn single_or_split_payload_rejects_zero_and_handles_one_led() {
        let c1 = RgbColor::new(10, 20, 30);
        let c2 = RgbColor::new(40, 50, 60);

        assert!(build_single_or_split_payload(0, &[], c1, c2).is_err());

        let single = build_single_or_split_payload(1, &[1], c1, c2).expect("1 LED valid");
        assert_eq!(single.len(), 4 + 2 + 4);
        assert_eq!(&single[4..6], &1u16.to_le_bytes());
        assert_eq!(&single[6..10], &[10, 20, 30, 0]);
    }
}
