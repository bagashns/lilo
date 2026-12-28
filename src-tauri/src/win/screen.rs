//! Screen capture through GDI: quick, without a recording frame, never on disk.

use std::time::{Duration, Instant};

use base64::Engine;
use image::codecs::jpeg::JpegEncoder;
use image::{imageops, RgbImage};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetBitmapBits, GetDC, ReleaseDC,
    SelectObject, StretchBlt, SRCCOPY,
};
use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};

/// The largest picture sent to the model, about 1,300 tokens.
const VIEW: (u32, u32) = (1280, 800);
const THUMB: (i32, i32) = (160, 100);

/// Without this Windows reports a screen that is already scaled down.
pub fn use_real_pixels() {
    // SAFETY: plain call; it fails harmlessly when already set.
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

pub fn size() -> (i32, i32) {
    // SAFETY: plain lookups.
    unsafe { (GetSystemMetrics(SM_CXSCREEN).max(1), GetSystemMetrics(SM_CYSCREEN).max(1)) }
}

/// The main screen as BGRX bytes, scaled to `width` by `height`.
fn grab(width: i32, height: i32) -> Vec<u8> {
    let full = size();
    let mut pixels = vec![0u8; (width * height * 4) as usize];
    // SAFETY: every handle made here is released here, and the buffer matches
    // the size of the bitmap.
    unsafe {
        let source = GetDC(None);
        let memory = CreateCompatibleDC(Some(source));
        let bitmap = CreateCompatibleBitmap(source, width, height);
        let old = SelectObject(memory, bitmap.into());
        let copied = if (width, height) == full {
            BitBlt(memory, 0, 0, width, height, Some(source), 0, 0, SRCCOPY).is_ok()
        } else {
            StretchBlt(memory, 0, 0, width, height, Some(source), 0, 0, full.0, full.1, SRCCOPY).as_bool()
        };
        if copied {
            GetBitmapBits(bitmap, pixels.len() as i32, pixels.as_mut_ptr().cast());
        } else {
            log::error!("the screen could not be captured");
        }
        SelectObject(memory, old);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(memory);
        ReleaseDC(None, source);
    }
    pixels
}

fn fitted(full: (i32, i32)) -> (u32, u32) {
    let (width, height) = (f64::from(full.0), f64::from(full.1));
    let scale = (f64::from(VIEW.0) / width).min(f64::from(VIEW.1) / height).min(1.0);
    ((width * scale).round() as u32, (height * scale).round() as u32)
}

pub struct Picture {
    /// Base64 JPEG.
    pub data: String,
    /// The size of the full view; points are always given in it.
    pub size: (u32, u32),
}

/// `area` is x, y, width and height in the full view, and comes back enlarged.
pub fn picture(area: Option<[i64; 4]>) -> Picture {
    let full = size();
    let view = fitted(full);
    let raw = grab(full.0, full.1);
    let rgb = raw.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]).collect();
    let mut image = RgbImage::from_raw(full.0 as u32, full.1 as u32, rgb).unwrap_or_default();
    let mut target = view;
    if let Some([x, y, width, height]) = area {
        let scale = f64::from(full.0) / f64::from(view.0);
        let real = |v: i64| (v as f64 * scale) as u32;
        let left = x.clamp(0, i64::from(view.0) - 20);
        let top = y.clamp(0, i64::from(view.1) - 20);
        let width = width.max(20).min(i64::from(view.0) - left);
        let height = height.max(20).min(i64::from(view.1) - top);
        image = imageops::crop_imm(&image, real(left), real(top), real(width), real(height)).to_image();
        target = fitted((image.width() as i32, image.height() as i32));
    }
    if (image.width(), image.height()) != target {
        image = imageops::thumbnail(&image, target.0, target.1);
    }
    let mut jpeg = Vec::new();
    if let Err(e) = JpegEncoder::new_with_quality(&mut jpeg, 85).encode_image(&image) {
        log::error!("screen picture: {e}");
    }
    Picture { data: base64::engine::general_purpose::STANDARD.encode(jpeg), size: view }
}

pub fn thumbnail() -> Vec<u8> {
    grab(THUMB.0, THUMB.1)
}

/// The part of the screen that differs, 0 to 1.
fn changed(before: &[u8], after: &[u8]) -> f64 {
    let different = before.chunks_exact(4).zip(after.chunks_exact(4)).filter(|(a, b)| a != b).count();
    different as f64 / (before.len() / 4).max(1) as f64
}

pub struct Settle {
    /// How long to wait for the first change.
    pub react: Duration,
    /// How much of the screen has to change to count as that.
    pub least: f64,
    pub quiet: Duration,
    pub limit: Duration,
}

impl Settle {
    pub const STEP: Self = Self {
        react: Duration::from_millis(700),
        least: 0.0005,
        quiet: Duration::from_millis(300),
        limit: Duration::from_secs(3),
    };
    /// A window that was just opened takes a while to appear.
    pub const OPENING: Self = Self {
        react: Duration::from_secs(5),
        least: 0.05,
        quiet: Duration::from_millis(600),
        limit: Duration::from_secs(3),
    };
}

/// Waits for the screen to react and then to hold still. It is watched here, so
/// waiting for a page costs no tokens. A playing video never holds still, hence
/// the limit.
pub fn settle(
    before: Option<&[u8]>,
    how: &Settle,
    stopped: &dyn Fn() -> bool,
    look: &mut dyn FnMut() -> Vec<u8>,
) -> bool {
    let pause = Duration::from_millis(60);
    let start = Instant::now();
    if let Some(before) = before {
        while start.elapsed() < how.react && !stopped() && changed(before, &look()) < how.least {
            std::thread::sleep(pause);
        }
    }
    let start = Instant::now();
    let (mut last, mut still) = (look(), start);
    while start.elapsed() < how.limit && !stopped() {
        std::thread::sleep(pause);
        let current = look();
        if changed(&last, &current) > 0.004 {
            still = Instant::now();
        }
        last = current;
        if still.elapsed() >= how.quiet {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_for_the_change_and_then_for_quiet() {
        let start = Instant::now();
        let mut look = || {
            let at = start.elapsed().as_millis();
            vec![
                if at < 200 {
                    0
                } else if at < 350 {
                    1
                } else {
                    2
                };
                400
            ]
        };
        let how = Settle { quiet: Duration::from_millis(150), ..Settle::STEP };
        assert!(settle(Some(&[0; 400]), &how, &|| false, &mut look));
        assert!(start.elapsed() >= Duration::from_millis(480));
    }

    #[test]
    fn a_playing_video_does_not_wait_forever() {
        let mut frame = 0u8;
        let mut look = || {
            frame = frame.wrapping_add(1);
            vec![frame; 400]
        };
        let how = Settle { limit: Duration::from_millis(400), ..Settle::STEP };
        assert!(!settle(None, &how, &|| false, &mut look));
    }
}
