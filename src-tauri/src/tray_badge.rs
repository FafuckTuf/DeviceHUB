use tauri::image::Image;

/// Crisp 5x7 pixel font for digits 0-9 and '-'.
fn glyph_5x7(ch: char) -> [u8; 7] {
    match ch {
        '0' => [
            0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110,
        ],
        '1' => [
            0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        '2' => [
            0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111,
        ],
        '3' => [
            0b01110, 0b10001, 0b00001, 0b00110, 0b00001, 0b10001, 0b01110,
        ],
        '4' => [
            0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010,
        ],
        '5' => [
            0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110,
        ],
        '6' => [
            0b01110, 0b10000, 0b11110, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        '7' => [
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000,
        ],
        '8' => [
            0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110,
        ],
        '9' => [
            0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100,
        ],
        '-' => [
            0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000,
        ],
        _ => [0; 7],
    }
}

/// Crisp 5x5 pixel font for colorblind-accessible device indicator glyphs ('M' = mouse, 'H' = headset).
fn glyph_5x5_device(ch: char) -> [u8; 5] {
    match ch {
        'M' => [0b10001, 0b11011, 0b10101, 0b10001, 0b10001],
        'H' => [0b10001, 0b10001, 0b11111, 0b10001, 0b10001],
        _ => [0; 5],
    }
}

fn set_px(rgba: &mut [u8], size: usize, x: i32, y: i32, color: [u8; 4]) {
    if x < 0 || y < 0 || x >= size as i32 || y >= size as i32 {
        return;
    }
    let idx = ((y as usize) * size + (x as usize)) * 4;
    rgba[idx..idx + 4].copy_from_slice(&color);
}

fn draw_char(rgba: &mut [u8], size: usize, ch: char, ox: i32, oy: i32, scale: i32, color: [u8; 4]) {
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

fn draw_device_badge(rgba: &mut [u8], size: usize, is_mouse: bool, accent: [u8; 4]) {
    let ch = if is_mouse { 'M' } else { 'H' };
    let glyph = glyph_5x5_device(ch);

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
    const SIZE: usize = 32;
    let mut rgba = vec![0u8; SIZE * SIZE * 4];

    let (text, accent): (String, [u8; 4]) = match percent {
        Some(p) => {
            let p = p.min(100);
            let col = if p <= 20 {
                [255, 55, 85, 255] // red
            } else if p <= 45 {
                [255, 155, 0, 255] // orange
            } else if is_mouse {
                [0, 229, 255, 255] // cyan for mouse
            } else {
                [16, 255, 132, 255] // green for headset
            };
            (p.to_string(), col)
        }
        None => ("--".to_string(), [140, 150, 170, 255]),
    };

    // Draw top 'M' (mouse) or 'H' (headset) micro-glyph so devices are distinguishable without color.
    draw_device_badge(&mut rgba, SIZE, is_mouse, accent);

    let fg = [255, 255, 255, 255];

    // Draw crisp centered digits below the device badge (rows 8..22).
    let chars: Vec<char> = text.chars().collect();
    let (scale, char_w, gap) = if chars.len() >= 3 {
        // "100": 3 chars * 5 * 2 = 30px + 1px gaps -> use scale 2, compact '1'
        (2, 10, 1)
    } else {
        (2, 10, 3)
    };

    let total_w = if chars.len() >= 3 {
        // '1' is narrower (6px) + '0' (10px) + '0' (10px) + 2*1px = 28px
        28
    } else {
        (chars.len() as i32) * char_w + ((chars.len() as i32 - 1).max(0)) * gap
    };

    let mut x = (SIZE as i32 - total_w) / 2;
    let y = 8;

    for (i, ch) in chars.iter().enumerate() {
        let draw_x = if chars.len() >= 3 && i == 0 && *ch == '1' {
            x - 2
        } else {
            x
        };
        draw_char(&mut rgba, SIZE, *ch, draw_x, y, scale, fg);
        if chars.len() >= 3 && i == 0 && *ch == '1' {
            x += 6 + gap;
        } else {
            x += char_w + gap;
        }
    }

    // Bottom status bar (shows charge fill level + device color, rows 25..29).
    let bar_y0 = 25;
    let bar_y1 = 29;
    let fill_w = match percent {
        Some(p) => (((p.min(100) as f32) / 100.0) * 28.0).round() as i32,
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
}
