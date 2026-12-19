use crate::traits::TrayDeviceKind;
use tauri::image::Image;

/// Crisp 5x7 pixel font for ASCII digits `0`-`9` and `-`.
fn glyph_5x7(ch: u8) -> [u8; 7] {
    match ch {
        b'0' => [
            0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110,
        ],
        b'1' => [
            0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        b'2' => [
            0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111,
        ],
        b'3' => [
            0b01110, 0b10001, 0b00001, 0b00110, 0b00001, 0b10001, 0b01110,
        ],
        b'4' => [
            0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010,
        ],
        b'5' => [
            0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110,
        ],
        b'6' => [
            0b01110, 0b10000, 0b11110, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        b'7' => [
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000,
        ],
        b'8' => [
            0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110,
        ],
        b'9' => [
            0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100,
        ],
        b'-' => [
            0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000,
        ],
        _ => [0; 7],
    }
}

/// Crisp 5x5 pixel font for colorblind-accessible device indicator glyphs ('M' = mouse, 'H' = headset).
fn glyph_5x5_device(kind: TrayDeviceKind) -> [u8; 5] {
    match kind {
        TrayDeviceKind::Mouse => [0b10001, 0b11011, 0b10101, 0b10001, 0b10001],
        TrayDeviceKind::Headset => [0b10001, 0b10001, 0b11111, 0b10001, 0b10001],
    }
}

fn format_percent_bytes(percent: Option<u8>) -> ([u8; 3], usize) {
    match percent {
        None => ([b'-', b'-', 0], 2),
        Some(p) => {
            let p = p.min(100);
            if p == 100 {
                (*b"100", 3)
            } else if p >= 10 {
                ([b'0' + (p / 10), b'0' + (p % 10), 0], 2)
            } else {
                ([b'0' + p, 0, 0], 1)
            }
        }
    }
}

fn set_px(rgba: &mut [u8], size: usize, x: i32, y: i32, color: [u8; 4]) {
    if x < 0 || y < 0 || x >= size as i32 || y >= size as i32 {
        return;
    }
    let idx = ((y as usize) * size + (x as usize)) * 4;
    rgba[idx..idx + 4].copy_from_slice(&color);
}

fn draw_char(rgba: &mut [u8], size: usize, ch: u8, ox: i32, oy: i32, scale: i32, color: [u8; 4]) {
    let g = glyph_5x7(ch);
    for (row, &bits) in g.iter().enumerate() {
        for col in 0..5 {
            if (bits >> (4 - col)) & 1 != 0 {
                for dy in 0..scale {
                    for dx in 0..scale {
                        set_px(
                            rgba,
                            size,
                            ox + col * scale + dx,
                            oy + (row as i32) * scale + dy,
                            color,
                        );
                    }
                }
            }
        }
    }
}

fn draw_device_badge(rgba: &mut [u8], size: usize, kind: TrayDeviceKind, accent: [u8; 4]) {
    let glyph = glyph_5x5_device(kind);

    // Subtle dark backing pill centered at top so 'M' / 'H' remains readable on light & dark taskbars.
    let pill_x0 = 11;
    let pill_x1 = 20; // inclusive -> 10px wide
    let pill_y0 = 0;
    let pill_y1 = 6; // inclusive -> 7px tall
    let pill_bg = [14, 18, 28, 220];
    for yy in pill_y0..=pill_y1 {
        for xx in pill_x0..=pill_x1 {
            // Softly round the outer corners.
            let is_corner = (yy == pill_y0 || yy == pill_y1) && (xx == pill_x0 || xx == pill_x1);
            if !is_corner {
                set_px(rgba, size, xx, yy, pill_bg);
            }
        }
    }

    let ox = 13;
    let oy = 1;
    for (row, &bits) in glyph.iter().enumerate() {
        for col in 0..5 {
            if (bits >> (4 - col)) & 1 != 0 {
                set_px(rgba, size, ox + col, oy + row as i32, accent);
            }
        }
    }
}

/// Renders a crisp 32x32 transparent RGBA Windows Taskbar Tray icon showing a battery number
/// (e.g. "90", "100", "--"), a top `M`/`H` device glyph for colorblind clarity, and a colored
/// bottom accent bar (green/orange/red, cyan for mouse).
pub fn render_battery_tray_icon(percent: Option<u8>, is_mouse: bool) -> Image<'static> {
    let kind = if is_mouse {
        TrayDeviceKind::Mouse
    } else {
        TrayDeviceKind::Headset
    };
    render_battery_badge(percent, kind)
}

/// Type-safe variant of [`render_battery_tray_icon`] using [`TrayDeviceKind`].
pub fn render_battery_badge(percent: Option<u8>, kind: TrayDeviceKind) -> Image<'static> {
    const SIZE: usize = 32;
    let mut rgba = vec![0u8; SIZE * SIZE * 4];

    let accent: [u8; 4] = match percent {
        Some(p) => {
            let p = p.min(100);
            if p <= 20 {
                [255, 55, 85, 255] // red
            } else if p <= 45 {
                [255, 155, 0, 255] // orange
            } else {
                match kind {
                    TrayDeviceKind::Mouse => [0, 229, 255, 255], // cyan for mouse
                    TrayDeviceKind::Headset => [16, 255, 132, 255], // green for headset
                }
            }
        }
        None => [140, 150, 170, 255],
    };

    // Draw top 'M' (mouse) or 'H' (headset) micro-glyph so devices are distinguishable without color.
    draw_device_badge(&mut rgba, SIZE, kind, accent);

    let fg = [255, 255, 255, 255];

    // Format digits onto the stack with zero heap allocations and draw below the badge (rows 8..22).
    let (digits, len) = format_percent_bytes(percent);
    let (scale, char_w, gap) = if len >= 3 {
        // "100": 3 chars * 5 * 2 = 30px + 1px gaps -> use scale 2, compact '1'
        (2, 10, 1)
    } else {
        (2, 10, 3)
    };

    let total_w = if len >= 3 {
        // '1' is narrower (6px) + '0' (10px) + '0' (10px) + 2*1px = 28px
        28
    } else {
        (len as i32) * char_w + ((len as i32 - 1).max(0)) * gap
    };

    let mut x = (SIZE as i32 - total_w) / 2;
    let y = 8;

    for (i, &ch) in digits[..len].iter().enumerate() {
        let draw_x = if len >= 3 && i == 0 && ch == b'1' {
            x - 2
        } else {
            x
        };
        draw_char(&mut rgba, SIZE, ch, draw_x, y, scale, fg);
        if len >= 3 && i == 0 && ch == b'1' {
            x += 6 + gap;
        } else {
            x += char_w + gap;
        }
    }

    // Bottom status bar (shows charge fill level + device color, rows 25..29).
    let bar_y0 = 25;
    let bar_y1 = 29;
    let fill_w: i32 = match percent {
        Some(p) => ((u32::from(p.min(100)) * 28 + 50) / 100) as i32,
        None => 28,
    };
    for yy in bar_y0..bar_y1 {
        for xx in 2..30 {
            let col = if xx - 2 < fill_w {
                accent
            } else {
                [60, 66, 82, 200]
            };
            set_px(&mut rgba, SIZE, xx, yy, col);
        }
    }

    Image::new_owned(rgba, SIZE as u32, SIZE as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_valid_32x32_rgba_buffers() {
        for pct in [None, Some(0), Some(15), Some(42), Some(85), Some(100)] {
            for is_mouse in [false, true] {
                let img = render_battery_tray_icon(pct, is_mouse);
                assert_eq!(img.width(), 32);
                assert_eq!(img.height(), 32);
                assert_eq!(img.rgba().len(), 32 * 32 * 4);
                assert!(
                    img.rgba().as_chunks::<4>().0.iter().any(|px| px[3] > 0),
                    "expected visible pixels for {pct:?} mouse={is_mouse}"
                );
            }
        }
    }

    #[test]
    fn mouse_and_headset_icons_differ_even_with_same_accent_color() {
        // At 15% both mouse and headset share the red low-battery accent, so they must still
        // differ solely via the 'M' vs 'H' glyph.
        let mouse_low = render_battery_tray_icon(Some(15), true);
        let headset_low = render_battery_tray_icon(Some(15), false);
        assert_ne!(mouse_low.rgba(), headset_low.rgba());

        let mouse_high = render_battery_tray_icon(Some(85), true);
        let headset_high = render_battery_tray_icon(Some(85), false);
        assert_ne!(mouse_high.rgba(), headset_high.rgba());

        let mouse_none = render_battery_tray_icon(None, true);
        let headset_none = render_battery_tray_icon(None, false);
        assert_ne!(mouse_none.rgba(), headset_none.rgba());
    }

    #[test]
    fn format_percent_bytes_handles_all_ranges() {
        assert_eq!(format_percent_bytes(None), ([b'-', b'-', 0], 2));
        assert_eq!(format_percent_bytes(Some(0)), ([b'0', 0, 0], 1));
        assert_eq!(format_percent_bytes(Some(9)), ([b'9', 0, 0], 1));
        assert_eq!(format_percent_bytes(Some(10)), ([b'1', b'0', 0], 2));
        assert_eq!(format_percent_bytes(Some(99)), ([b'9', b'9', 0], 2));
        assert_eq!(format_percent_bytes(Some(100)), (*b"100", 3));
        assert_eq!(format_percent_bytes(Some(255)), (*b"100", 3));
    }

    #[test]
    fn badge_wrapper_matches_typed_api() {
        assert_eq!(
            render_battery_tray_icon(Some(73), true).rgba(),
            render_battery_badge(Some(73), TrayDeviceKind::Mouse).rgba()
        );
        assert_eq!(
            render_battery_tray_icon(Some(73), false).rgba(),
            render_battery_badge(Some(73), TrayDeviceKind::Headset).rgba()
        );
    }
}
