//! Lightweight Screen Sync (Ambilight) desktop color sampler.
//!
//! Captures the primary desktop into a tiny 16×9 32-bit BGRA DIB section via Win32 GDI
//! (only 144 pixels) and extracts saturation-weighted, temporally smoothed left/right
//! ambient colors suitable for driving RGB peripherals.

use crate::traits::RgbColor;

#[cfg_attr(not(windows), allow(dead_code))]
const SAMPLE_WIDTH: usize = 16;
#[cfg_attr(not(windows), allow(dead_code))]
const SAMPLE_HEIGHT: usize = 9;
#[cfg_attr(not(windows), allow(dead_code))]
const SAMPLE_BYTES: usize = SAMPLE_WIDTH * SAMPLE_HEIGHT * 4;

/// Temporal smoothing factor applied per frame (`0.0` = frozen, `1.0` = instant).
const DEFAULT_SMOOTH_ALPHA: f32 = 0.30;
/// Gentle saturation boost applied to chromatic ambient colors.
const SATURATION_BOOST: f32 = 1.25;

/// Stateful Ambilight sampler with exponential smoothing between frames.
#[derive(Debug, Default)]
pub struct ScreenSyncSampler {
    prev_left: Option<RgbColor>,
    prev_right: Option<RgbColor>,
}

impl ScreenSyncSampler {
    /// Creates a new sampler with empty smoothing history.
    pub fn new() -> Self {
        Self {
            prev_left: None,
            prev_right: None,
        }
    }

    /// Captures the desktop, extracts left/right dominant colors, and applies smoothing.
    ///
    /// Returns `None` if screen capture is unavailable on the current platform or fails.
    pub fn sample(&mut self) -> Option<(RgbColor, RgbColor)> {
        let frame = capture_desktop_16x9()?;
        let (raw_left, raw_right) = extract_ambilight_colors(&frame, SAMPLE_WIDTH, SAMPLE_HEIGHT);
        let left = smooth_ambilight(self.prev_left, raw_left, DEFAULT_SMOOTH_ALPHA);
        let right = smooth_ambilight(self.prev_right, raw_right, DEFAULT_SMOOTH_ALPHA);
        self.prev_left = Some(left);
        self.prev_right = Some(right);
        Some((left, right))
    }

    /// Clears stored smoothing state so the next sample snaps immediately.
    pub fn reset(&mut self) {
        self.prev_left = None;
        self.prev_right = None;
    }
}

/// Applies exponential interpolation between the previous and newly sampled color.
pub fn smooth_ambilight(prev: Option<RgbColor>, next: RgbColor, alpha: f32) -> RgbColor {
    match prev {
        Some(p) => RgbColor::lerp(p, next, alpha),
        None => next,
    }
}

/// Boosts HSV saturation for chromatic colors while leaving black, white, and neutral grays alone.
fn boost_saturation(color: RgbColor, factor: f32) -> RgbColor {
    let r = color.r as f32 / 255.0;
    let g = color.g as f32 / 255.0;
    let b = color.b as f32 / 255.0;

    let max_c = r.max(g).max(b);
    let min_c = r.min(g).min(b);
    let delta = max_c - min_c;

    // Skip near-black or near-achromatic colors so dark/white scenes stay natural.
    if max_c < (8.0 / 255.0) || delta < 1e-4 {
        return color;
    }

    let s = delta / max_c;
    if s < 0.08 {
        return color;
    }

    let h = if (max_c - r).abs() < 1e-6 {
        ((g - b) / delta).rem_euclid(6.0)
    } else if (max_c - g).abs() < 1e-6 {
        (b - r) / delta + 2.0
    } else {
        (r - g) / delta + 4.0
    };

    let boosted_s = (s * factor).clamp(0.0, 1.0);
    let c = max_c * boosted_s;
    let x = c * (1.0 - (h.rem_euclid(2.0) - 1.0).abs());
    let m = max_c - c;

    let (nr, ng, nb) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };

    let to_u8 = |v: f32| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    RgbColor::new(to_u8(nr), to_u8(ng), to_u8(nb))
}

#[derive(Default)]
struct ColorAccum {
    sum_r: f32,
    sum_g: f32,
    sum_b: f32,
    sum_w: f32,
}

impl ColorAccum {
    fn push(&mut self, r: u8, g: u8, b: u8) {
        let rf = r as f32 / 255.0;
        let gf = g as f32 / 255.0;
        let bf = b as f32 / 255.0;

        let max_c = rf.max(gf).max(bf);
        if max_c <= 0.0 {
            return;
        }
        let min_c = rf.min(gf).min(bf);
        let sat = (max_c - min_c) / max_c;

        // Emphasize bright, saturated pixels so dull backgrounds do not wash out RGB LEDs.
        let weight = max_c * (0.15 + sat * sat * 2.5);
        self.sum_r += r as f32 * weight;
        self.sum_g += g as f32 * weight;
        self.sum_b += b as f32 * weight;
        self.sum_w += weight;
    }

    fn finish(&self) -> RgbColor {
        if self.sum_w <= 1e-6 {
            return RgbColor::new(0, 0, 0);
        }
        let avg = RgbColor::new(
            (self.sum_r / self.sum_w).round().clamp(0.0, 255.0) as u8,
            (self.sum_g / self.sum_w).round().clamp(0.0, 255.0) as u8,
            (self.sum_b / self.sum_w).round().clamp(0.0, 255.0) as u8,
        );
        boost_saturation(avg, SATURATION_BOOST)
    }
}

/// Extracts saturation-weighted `(left, right)` ambient colors from a tightly packed BGRA frame.
///
/// Short buffers are handled safely without panicking by stopping at the last complete pixel.
pub fn extract_ambilight_colors(bgra: &[u8], width: usize, height: usize) -> (RgbColor, RgbColor) {
    if width == 0 || height == 0 {
        return (RgbColor::new(0, 0, 0), RgbColor::new(0, 0, 0));
    }

    let max_pixels = width.saturating_mul(height);
    let mid_x = width / 2;
    let mut left = ColorAccum::default();
    let mut right = ColorAccum::default();

    for (idx, px) in bgra.as_chunks::<4>().0.iter().take(max_pixels).enumerate() {
        let b = px[0];
        let g = px[1];
        let r = px[2];
        let x = idx % width;
        if x < mid_x {
            left.push(r, g, b);
        } else {
            right.push(r, g, b);
        }
    }

    let right_color = right.finish();
    let left_color = if mid_x == 0 {
        right_color
    } else {
        left.finish()
    };

    (left_color, right_color)
}

#[cfg(windows)]
mod platform {
    use super::{SAMPLE_BYTES, SAMPLE_HEIGHT, SAMPLE_WIDTH};
    use std::ffi::c_void;
    use std::mem::size_of;
    use std::ptr::null_mut;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC,
        SelectObject, SetStretchBltMode, StretchBlt, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
        COLORONCOLOR, DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ, SRCCOPY,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};

    /// RAII guard for a desktop `HDC` obtained via `GetDC(HWND::default())`.
    struct ScreenDcGuard(HDC);

    impl Drop for ScreenDcGuard {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                // SAFETY: `self.0` was acquired from `GetDC(HWND::default())` and is released once.
                unsafe {
                    let _ = ReleaseDC(HWND::default(), self.0);
                }
            }
        }
    }

    /// RAII guard for a memory `HDC` created via `CreateCompatibleDC`.
    struct MemDcGuard(HDC);

    impl Drop for MemDcGuard {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                // SAFETY: `self.0` is an owned memory DC created by `CreateCompatibleDC`
                // and any selected DIB is restored before this guard drops.
                unsafe {
                    let _ = DeleteDC(self.0);
                }
            }
        }
    }

    /// RAII guard that restores the previous object and deletes a created `HBITMAP`.
    struct DibGuard {
        mem_dc: HDC,
        bmp: HBITMAP,
        old_obj: HGDIOBJ,
    }

    impl Drop for DibGuard {
        fn drop(&mut self) {
            if !self.old_obj.is_invalid() {
                // SAFETY: `self.mem_dc` is still valid when `DibGuard` drops (declared after
                // `MemDcGuard`), and `self.old_obj` was returned by `SelectObject`.
                unsafe {
                    let _ = SelectObject(self.mem_dc, self.old_obj);
                }
            }
            if !self.bmp.is_invalid() {
                // SAFETY: `self.bmp` has just been deselected from `self.mem_dc` and is owned here.
                unsafe {
                    let _ = DeleteObject(self.bmp);
                }
            }
        }
    }

    pub fn capture_desktop_16x9() -> Option<[u8; SAMPLE_BYTES]> {
        // SAFETY: `GetSystemMetrics` has no preconditions and returns the primary screen size.
        let src_w = unsafe { GetSystemMetrics(SM_CXSCREEN) };
        // SAFETY: `GetSystemMetrics` has no preconditions and returns the primary screen size.
        let src_h = unsafe { GetSystemMetrics(SM_CYSCREEN) };
        if src_w <= 0 || src_h <= 0 {
            return None;
        }

        // SAFETY: Requesting the primary desktop device context.
        let screen_dc = ScreenDcGuard(unsafe { GetDC(HWND::default()) });
        if screen_dc.0.is_invalid() {
            return None;
        }

        // SAFETY: `screen_dc.0` is a valid device context.
        let mem_dc = MemDcGuard(unsafe { CreateCompatibleDC(screen_dc.0) });
        if mem_dc.0.is_invalid() {
            return None;
        }

        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: SAMPLE_WIDTH as i32,
                // Negative height requests a top-down 32-bit BGRA DIB section.
                biHeight: -(SAMPLE_HEIGHT as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut bits: *mut c_void = null_mut();
        // SAFETY: `mem_dc.0` is valid, `bmi` describes a 16×9 32bpp uncompressed DIB,
        // and `bits` receives the backing pixel pointer owned by the returned `HBITMAP`.
        let bmp =
            unsafe { CreateDIBSection(mem_dc.0, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) }.ok()?;
        if bmp.is_invalid() || bits.is_null() {
            if !bmp.is_invalid() {
                // SAFETY: `bmp` was created above and never selected into a DC.
                unsafe {
                    let _ = DeleteObject(bmp);
                }
            }
            return None;
        }

        // SAFETY: `bmp` is a valid uncompressed DIB compatible with `mem_dc.0`.
        let old_obj = unsafe { SelectObject(mem_dc.0, bmp) };
        let _dib_guard = DibGuard {
            mem_dc: mem_dc.0,
            bmp,
            old_obj,
        };

        // SAFETY: `mem_dc.0` is a valid memory DC; `COLORONCOLOR` performs fast nearest downscale.
        unsafe {
            let _ = SetStretchBltMode(mem_dc.0, COLORONCOLOR);
        }

        // SAFETY: Both `mem_dc.0` (16×9 DIB selected) and `screen_dc.0` (`src_w`×`src_h`) are valid.
        let ok = unsafe {
            StretchBlt(
                mem_dc.0,
                0,
                0,
                SAMPLE_WIDTH as i32,
                SAMPLE_HEIGHT as i32,
                screen_dc.0,
                0,
                0,
                src_w,
                src_h,
                SRCCOPY,
            )
        };
        if !ok.as_bool() {
            return None;
        }

        let mut out = [0u8; SAMPLE_BYTES];
        // SAFETY: `CreateDIBSection` guarantees `bits` points to at least
        // `SAMPLE_WIDTH * SAMPLE_HEIGHT * 4 == SAMPLE_BYTES` initialized bytes while
        // `_dib_guard` keeps the `HBITMAP` alive.
        let pixels = unsafe { std::slice::from_raw_parts(bits.cast::<u8>(), SAMPLE_BYTES) };
        out.copy_from_slice(pixels);

        Some(out)
    }
}

fn capture_desktop_16x9() -> Option<[u8; SAMPLE_BYTES]> {
    #[cfg(windows)]
    {
        platform::capture_desktop_16x9()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_frame(
        width: usize,
        height: usize,
        pixel_fn: impl Fn(usize, usize) -> (u8, u8, u8),
    ) -> Vec<u8> {
        let mut buf = Vec::with_capacity(width * height * 4);
        for y in 0..height {
            for x in 0..width {
                let (r, g, b) = pixel_fn(x, y);
                buf.extend_from_slice(&[b, g, r, 255]);
            }
        }
        buf
    }

    #[test]
    fn extract_split_red_and_blue_frame() {
        let frame = make_frame(4, 2, |x, _| if x < 2 { (255, 0, 0) } else { (0, 0, 255) });
        let (left, right) = extract_ambilight_colors(&frame, 4, 2);
        assert_eq!(left, RgbColor::new(255, 0, 0));
        assert_eq!(right, RgbColor::new(0, 0, 255));
    }

    #[test]
    fn extract_dark_frame_is_black() {
        let frame = make_frame(16, 9, |_, _| (0, 0, 0));
        let (left, right) = extract_ambilight_colors(&frame, 16, 9);
        assert_eq!(left, RgbColor::new(0, 0, 0));
        assert_eq!(right, RgbColor::new(0, 0, 0));
    }

    #[test]
    fn extract_weights_saturated_higher_than_gray() {
        let frame = make_frame(4, 4, |x, y| {
            if x < 2 {
                // Mostly neutral gray with a small vivid green accent.
                if x == 0 && y == 0 {
                    (0, 255, 0)
                } else {
                    (128, 128, 128)
                }
            } else {
                // Pure neutral white should remain white (no weird tint).
                (255, 255, 255)
            }
        });
        let (left, right) = extract_ambilight_colors(&frame, 4, 4);
        assert!(
            left.g > left.r.saturating_add(40) && left.g > left.b.saturating_add(40),
            "expected green to dominate gray, got {left:?}"
        );
        assert_eq!(right, RgbColor::new(255, 255, 255));
    }

    #[test]
    fn extract_handles_short_and_empty_buffers() {
        let (l, r) = extract_ambilight_colors(&[], 16, 9);
        assert_eq!((l, r), (RgbColor::new(0, 0, 0), RgbColor::new(0, 0, 0)));

        let (l2, r2) = extract_ambilight_colors(&[0, 255, 0, 255, 12], 4, 2);
        assert_eq!(l2, RgbColor::new(0, 255, 0));
        assert_eq!(r2, RgbColor::new(0, 0, 0));

        let (l3, r3) = extract_ambilight_colors(&[255, 0, 0, 255], 0, 9);
        assert_eq!((l3, r3), (RgbColor::new(0, 0, 0), RgbColor::new(0, 0, 0)));
    }

    #[test]
    fn smooth_ambilight_initial_and_blend() {
        let next = RgbColor::new(200, 100, 0);
        assert_eq!(smooth_ambilight(None, next, 0.25), next);

        let blended = smooth_ambilight(Some(RgbColor::new(0, 0, 0)), next, 0.5);
        assert_eq!(blended, RgbColor::new(100, 50, 0));

        assert_eq!(
            smooth_ambilight(Some(RgbColor::new(10, 20, 30)), next, 0.0),
            RgbColor::new(10, 20, 30)
        );
        assert_eq!(
            smooth_ambilight(Some(RgbColor::new(10, 20, 30)), next, 1.0),
            next
        );
    }

    #[test]
    fn sampler_reset_clears_history() {
        let mut sampler = ScreenSyncSampler::new();
        sampler.prev_left = Some(RgbColor::new(255, 0, 0));
        sampler.prev_right = Some(RgbColor::new(0, 0, 255));
        sampler.reset();
        assert_eq!(sampler.prev_left, None);
        assert_eq!(sampler.prev_right, None);
    }
}
