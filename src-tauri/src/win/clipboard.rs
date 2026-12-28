//! Puts text into the program being used without losing the clipboard.

use std::thread::sleep;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;

use super::input;

const TEXT: u32 = 13;

struct Clipboard;

impl Clipboard {
    fn open() -> Option<Self> {
        for _ in 0..25 {
            // SAFETY: closed again when the value is dropped.
            if unsafe { OpenClipboard(None) }.is_ok() {
                return Some(Self);
            }
            sleep(Duration::from_millis(20));
        }
        None
    }

    /// A copied picture or file must not be replaced.
    fn holds_other_things(&self) -> bool {
        let mut kind = 0;
        loop {
            // SAFETY: plain enumeration while the clipboard is open.
            kind = unsafe { EnumClipboardFormats(kind) };
            match kind {
                0 => return false,
                2 | 8 | 14 | 15 | 17 => return true,
                _ => {}
            }
        }
    }

    fn read(&self) -> Option<String> {
        // SAFETY: the memory is locked while it is read, and only within its size.
        unsafe {
            let memory = HGLOBAL(GetClipboardData(TEXT).ok()?.0);
            let start = GlobalLock(memory).cast::<u16>();
            if start.is_null() {
                return None;
            }
            let units = std::slice::from_raw_parts(start, GlobalSize(memory) / 2);
            let end = units.iter().position(|&unit| unit == 0).unwrap_or(units.len());
            let text = String::from_utf16_lossy(&units[..end]);
            let _ = GlobalUnlock(memory);
            Some(text)
        }
    }

    fn write(&self, text: Option<&str>) {
        // SAFETY: the memory is as large as what is copied into it, and belongs
        // to Windows once handed over.
        unsafe {
            let _ = EmptyClipboard();
            let Some(text) = text else { return };
            let units: Vec<u16> = text.encode_utf16().chain([0]).collect();
            let Ok(memory) = GlobalAlloc(GMEM_MOVEABLE, units.len() * 2) else { return };
            let start = GlobalLock(memory).cast::<u16>();
            if !start.is_null() {
                std::ptr::copy_nonoverlapping(units.as_ptr(), start, units.len());
                let _ = GlobalUnlock(memory);
                let _ = SetClipboardData(TEXT, Some(HANDLE(memory.0)));
            }
        }
    }
}

impl Drop for Clipboard {
    fn drop(&mut self) {
        // SAFETY: opened in `open`.
        let _ = unsafe { CloseClipboard() };
    }
}

/// Shift or Ctrl still held would change what Ctrl+V means.
fn wait_for_release() {
    let start = Instant::now();
    // SAFETY: plain lookup.
    let held = || [0x10, 0x11, 0x12, 0x5B].iter().any(|&key| unsafe { GetAsyncKeyState(key) } < 0);
    while held() && start.elapsed() < Duration::from_millis(1500) {
        sleep(Duration::from_millis(20));
    }
}

pub fn paste(text: &str) {
    wait_for_release();
    let before = match Clipboard::open() {
        Some(board) if !board.holds_other_things() => {
            let before = board.read();
            board.write(Some(text));
            before
        }
        _ => return input::type_text(text, &|| false),
    };
    sleep(Duration::from_millis(30));
    input::chord(&[0x11, 0x56]);
    // The program needs a moment to take it.
    sleep(Duration::from_millis(400));
    if let Some(board) = Clipboard::open() {
        if board.read().as_deref() == Some(text) {
            board.write(before.as_deref());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pastes into whatever is in front, so put a text field there first.
    #[test]
    #[ignore = "types into the window in front"]
    fn pastes_and_puts_the_clipboard_back() {
        Clipboard::open().unwrap().write(Some("isi lama"));
        paste("Halo dari Lilo: é, “kutip”, 😀");
        assert_eq!(Clipboard::open().unwrap().read().as_deref(), Some("isi lama"));
    }
}
