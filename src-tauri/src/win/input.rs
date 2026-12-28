//! Moves the mouse and presses keys through SendInput.

use std::thread::sleep;
use std::time::Duration;

use windows::Win32::Foundation::POINT;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    MapVirtualKeyW, SendInput, VkKeyScanW, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYBD_EVENT_FLAGS,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, MAPVK_VK_TO_VSC, MOUSEEVENTF_ABSOLUTE,
    MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
    MOUSEEVENTF_WHEEL, MOUSEINPUT, MOUSE_EVENT_FLAGS, VIRTUAL_KEY,
};
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

use super::screen;

const MS: fn(u64) -> Duration = Duration::from_millis;

fn send(inputs: &[INPUT]) {
    // SAFETY: the slice is valid and the size is that of its items.
    let sent = unsafe { SendInput(inputs, size_of::<INPUT>() as i32) };
    if sent as usize != inputs.len() {
        log::error!("Windows refused the input");
    }
}

fn mouse(flags: MOUSE_EVENT_FLAGS, x: i32, y: i32, data: i32) -> INPUT {
    let mi = MOUSEINPUT { dx: x, dy: y, mouseData: data as u32, dwFlags: flags, ..Default::default() };
    INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi } }
}

fn key(code: u16, up: bool) -> INPUT {
    // Arrows, Home, media keys and the like need the extended flag.
    let extended = matches!(code, 0x21..=0x28 | 0x2D | 0x2E | 0x5B | 0xAD..=0xB3);
    let mut flags = KEYBD_EVENT_FLAGS(0);
    if extended {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    if up {
        flags |= KEYEVENTF_KEYUP;
    }
    // SAFETY: plain lookup.
    let scan = unsafe { MapVirtualKeyW(code.into(), MAPVK_VK_TO_VSC) } as u16;
    let ki = KEYBDINPUT { wVk: VIRTUAL_KEY(code), wScan: scan, dwFlags: flags, ..Default::default() };
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki } }
}

/// A point from 0 to 1 across the main screen.
pub type Spot = (f64, f64);

pub fn move_to((x, y): Spot) {
    let place = |part: f64| (part * 65535.0).round() as i32;
    send(&[mouse(MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE, place(x), place(y), 0)]);
}

/// Slides there so the user can follow. False when stopped on the way.
pub fn glide(to: Spot, milliseconds: u64, stopped: &dyn Fn() -> bool) -> bool {
    let mut at = POINT::default();
    // SAFETY: writes one POINT.
    let _ = unsafe { GetCursorPos(&mut at) };
    let (width, height) = screen::size();
    let from = (f64::from(at.x) / f64::from(width), f64::from(at.y) / f64::from(height));
    let steps = (milliseconds / 10).max(1);
    for step in 1..=steps {
        if stopped() {
            return false;
        }
        let part = step as f64 / steps as f64;
        let part = part * part * (3.0 - 2.0 * part);
        move_to((from.0 + (to.0 - from.0) * part, from.1 + (to.1 - from.1) * part));
        sleep(MS(10));
    }
    true
}

pub fn click(right: bool, count: u32) {
    for number in 0..count {
        if number > 0 {
            sleep(MS(60));
        }
        hold(right, true);
        sleep(MS(20));
        hold(right, false);
    }
}

pub fn hold(right: bool, down: bool) {
    let flags = match (right, down) {
        (false, true) => MOUSEEVENTF_LEFTDOWN,
        (false, false) => MOUSEEVENTF_LEFTUP,
        (true, true) => MOUSEEVENTF_RIGHTDOWN,
        (true, false) => MOUSEEVENTF_RIGHTUP,
    };
    send(&[mouse(flags, 0, 0, 0)]);
}

/// Positive scrolls down.
pub fn scroll(notches: i32) {
    for _ in 0..notches.abs() {
        send(&[mouse(MOUSEEVENTF_WHEEL, 0, 0, if notches > 0 { -120 } else { 120 })]);
        sleep(MS(15));
    }
}

pub fn code_of(name: &str) -> Option<u16> {
    let name = name.trim().to_lowercase();
    Some(match name.as_str() {
        "enter" | "return" => 0x0D,
        "esc" | "escape" => 0x1B,
        "tab" => 0x09,
        "backspace" => 0x08,
        "delete" | "del" => 0x2E,
        "space" => 0x20,
        "up" => 0x26,
        "down" => 0x28,
        "left" => 0x25,
        "right" => 0x27,
        "home" => 0x24,
        "end" => 0x23,
        "pageup" => 0x21,
        "pagedown" => 0x22,
        "insert" => 0x2D,
        "ctrl" | "control" => 0x11,
        "shift" => 0x10,
        "alt" => 0x12,
        "win" | "windows" | "super" | "meta" => 0x5B,
        _ => {
            if let Some(number) = name.strip_prefix('f').and_then(|n| n.parse::<u16>().ok()) {
                return (1..=12).contains(&number).then_some(0x6F + number);
            }
            let mut letters = name.encode_utf16();
            let (letter, None) = (letters.next()?, letters.next()) else {
                return None;
            };
            // SAFETY: plain lookup.
            let found = unsafe { VkKeyScanW(letter) };
            // Only keys that need no Shift.
            if found == -1 || found >> 8 != 0 {
                return None;
            }
            found as u16
        }
    })
}

/// Presses together and releases in reverse.
pub fn chord(codes: &[u16]) {
    for &code in codes {
        send(&[key(code, false)]);
        sleep(MS(10));
    }
    for &code in codes.iter().rev() {
        send(&[key(code, true)]);
    }
}

pub fn tap(code: u16, times: u32) {
    for _ in 0..times {
        send(&[key(code, false), key(code, true)]);
    }
}

/// Types any letter, whatever the keyboard layout. Stops early when asked to.
pub fn type_text(text: &str, stopped: &dyn Fn() -> bool) {
    for letter in text.chars() {
        if stopped() {
            return;
        }
        for &unit in letter.encode_utf16(&mut [0; 2]).iter() {
            let press = |flags| INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 { ki: KEYBDINPUT { wScan: unit, dwFlags: flags, ..Default::default() } },
            };
            send(&[press(KEYEVENTF_UNICODE), press(KEYEVENTF_UNICODE | KEYEVENTF_KEYUP)]);
        }
        sleep(MS(8));
    }
}
