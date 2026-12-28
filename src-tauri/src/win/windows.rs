//! Which window is in front or under a point, and whose it is.

use std::ffi::c_void;

use windows::core::{Interface, BOOL, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{
    OpenProcess, OpenProcessToken, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation8, IUIAutomation, IUIAutomation2, UIA_MenuControlTypeId, UIA_MenuItemControlTypeId,
};
use windows::Win32::UI::WindowsAndMessaging::{
    ChildWindowFromPointEx, EnumWindows, GetClassNameW, GetForegroundWindow, GetSystemMetrics, GetTopWindow, GetWindow,
    GetWindowLongW, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, LoadImageW,
    PostMessageW, SendMessageW, SetForegroundWindow, SetWindowPos, ShowWindow, ShowWindowAsync, CWP_SKIPINVISIBLE,
    CWP_SKIPTRANSPARENT, GWL_EXSTYLE, GW_HWNDNEXT, ICON_BIG, IMAGE_ICON, LR_SHARED, SM_CXICON, SM_CYICON,
    SWP_NOACTIVATE, SWP_NOZORDER, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, WM_CLOSE, WM_SETICON, WS_EX_TOOLWINDOW,
    WS_EX_TRANSPARENT,
};

use super::{input, screen};

pub fn class(window: HWND) -> String {
    let mut name = [0u16; 256];
    // SAFETY: the buffer's length is passed along with it.
    let length = unsafe { GetClassNameW(window, &mut name) }.max(0) as usize;
    String::from_utf16_lossy(&name[..length])
}

pub fn title(window: HWND) -> String {
    let mut text = [0u16; 512];
    // SAFETY: the buffer's length is passed along with it.
    let length = unsafe { GetWindowTextW(window, &mut text) }.max(0) as usize;
    String::from_utf16_lossy(&text[..length])
}

/// The program's file name in lower case without `.exe`, and whether it runs as
/// administrator. A program that can't be looked at counts as one.
pub fn owner(window: HWND) -> (String, bool) {
    // SAFETY: the handles opened here are closed here, and every buffer is
    // passed with its own length.
    unsafe {
        let mut id = 0;
        GetWindowThreadProcessId(window, Some(&mut id));
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id) else {
            return (String::new(), true);
        };
        let mut path = [0u16; 1024];
        let mut length = path.len() as u32;
        let named = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut length);
        let path = String::from_utf16_lossy(&path[..if named.is_ok() { length as usize } else { 0 }]);
        let mut admin = true;
        let mut token = HANDLE::default();
        if OpenProcessToken(process, TOKEN_QUERY, &mut token).is_ok() {
            let mut raised = TOKEN_ELEVATION::default();
            let mut used = 0;
            let size = size_of::<TOKEN_ELEVATION>() as u32;
            let data = Some((&raw mut raised).cast::<c_void>());
            if GetTokenInformation(token, TokenElevation, data, size, &mut used).is_ok() {
                admin = raised.TokenIsElevated != 0;
            }
            let _ = CloseHandle(token);
        }
        let _ = CloseHandle(process);
        let name = path.rsplit('\\').next().unwrap_or_default().to_lowercase();
        (name.trim_end_matches(".exe").to_string(), admin)
    }
}

pub fn front() -> HWND {
    // SAFETY: plain lookup.
    unsafe { GetForegroundWindow() }
}

/// Visible to the user, not just to Windows.
fn shown(window: HWND) -> bool {
    let mut hidden = 0u32;
    // SAFETY: writes one u32.
    unsafe {
        let _ = DwmGetWindowAttribute(window, DWMWA_CLOAKED, (&raw mut hidden).cast(), 4);
        hidden == 0 && IsWindowVisible(window).as_bool()
    }
}

/// The part and the window a click at this point would reach. Overlays that let
/// clicks through are skipped.
pub fn under((x, y): (f64, f64)) -> Option<(HWND, HWND)> {
    let (width, height) = screen::size();
    let at = POINT { x: (x * f64::from(width)) as i32, y: (y * f64::from(height)) as i32 };
    // SAFETY: walks windows with plain lookups; one that disappears meanwhile
    // only makes a call fail.
    unsafe {
        let mut window = GetTopWindow(None).ok();
        while let Some(candidate) = window {
            let mut area = RECT::default();
            let _ = GetWindowRect(candidate, &mut area);
            let inside = area.left <= at.x && at.x < area.right && area.top <= at.y && at.y < area.bottom;
            let through = GetWindowLongW(candidate, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT.0 != 0;
            if inside && !through && shown(candidate) {
                break;
            }
            window = GetWindow(candidate, GW_HWNDNEXT).ok();
        }
        let window = window?;
        let mut part = window;
        loop {
            let mut local = at;
            let _ = ScreenToClient(part, &mut local);
            let child = ChildWindowFromPointEx(part, local, CWP_SKIPINVISIBLE | CWP_SKIPTRANSPARENT);
            if child.is_invalid() || child == part {
                return Some((part, window));
            }
            part = child;
        }
    }
}

pub struct Open {
    pub window: HWND,
    pub app: String,
    pub title: String,
}

/// The windows on screen, front to back.
pub fn opened() -> Vec<Open> {
    unsafe extern "system" fn each(window: HWND, list: LPARAM) -> BOOL {
        // SAFETY: `list` is the vector below, alive for the whole enumeration.
        let list = unsafe { &mut *(list.0 as *mut Vec<Open>) };
        let title = title(window);
        if !title.is_empty() && shown(window) {
            list.push(Open { window, app: owner(window).0, title });
        }
        true.into()
    }
    let mut found: Vec<Open> = Vec::new();
    // SAFETY: the callback only runs during this call.
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&raw mut found as isize)) };
    found
}

/// Brings a window to the front. False when Windows doesn't allow it.
pub fn focus(window: HWND) -> bool {
    // SAFETY: plain calls on a window that may be gone, in which case they fail.
    unsafe {
        if IsIconic(window).as_bool() {
            let _ = ShowWindow(window, SW_RESTORE);
        }
        for _ in 0..3 {
            if front() == window {
                return true;
            }
            // Windows only lets the program that made the last input do this.
            input::tap(0x87, 1); // F24, which nothing listens to
            let _ = SetForegroundWindow(window);
            std::thread::sleep(std::time::Duration::from_millis(120));
        }
        front() == window
    }
}

/// Moves and resizes a window in one step, without bringing it to the front.
pub fn place(window: HWND, (x, y): (i32, i32), (width, height): (i32, i32)) {
    // SAFETY: plain call.
    let _ = unsafe { SetWindowPos(window, None, x, y, width, height, SWP_NOZORDER | SWP_NOACTIVATE) };
}

/// Gives a window the program's own large icon. Without one the taskbar takes it
/// from a cache that can still hold the icon of an older version.
pub fn use_large_icon(window: HWND) {
    // The number tauri-build gives the icon inside the exe.
    const ICON: PCWSTR = PCWSTR(32512 as *const u16);
    // SAFETY: plain calls; Windows keeps a shared icon until the program ends.
    unsafe {
        let Ok(module) = GetModuleHandleW(None) else { return };
        let (width, height) = (GetSystemMetrics(SM_CXICON), GetSystemMetrics(SM_CYICON));
        match LoadImageW(Some(module.into()), ICON, IMAGE_ICON, width, height, LR_SHARED) {
            Ok(icon) => {
                SendMessageW(window, WM_SETICON, Some(WPARAM(ICON_BIG as usize)), Some(LPARAM(icon.0 as isize)));
            }
            Err(e) => log::error!("taskbar icon: {e}"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Arrange {
    Minimize,
    Maximize,
    /// Back to its normal size.
    Restore,
    Front,
}

pub fn is_minimized(window: HWND) -> bool {
    // SAFETY: plain lookup.
    unsafe { IsIconic(window).as_bool() }
}

/// One the user can see and use, not a helper some program keeps around.
pub fn is_ordinary(window: HWND) -> bool {
    let mut area = RECT::default();
    // SAFETY: plain lookups.
    unsafe {
        let _ = GetWindowRect(window, &mut area);
        let tool = GetWindowLongW(window, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0;
        !tool && (is_minimized(window) || (area.right - area.left > 60 && area.bottom - area.top > 60))
    }
}

pub fn arrange(window: HWND, how: Arrange) {
    let command = match how {
        Arrange::Minimize => SW_MINIMIZE,
        Arrange::Maximize => SW_MAXIMIZE,
        Arrange::Restore => SW_RESTORE,
        Arrange::Front => {
            focus(window);
            return;
        }
    };
    // SAFETY: plain call. It doesn't wait for a program that hangs.
    let _ = unsafe { ShowWindowAsync(window, command) };
    if how != Arrange::Minimize {
        std::thread::sleep(std::time::Duration::from_millis(150));
        focus(window);
    }
}

/// The same as clicking its X, so the program can still ask to save.
pub fn close(window: HWND) {
    // SAFETY: plain message.
    let _ = unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) };
}

/// Runs `ask` with Windows' accessibility service, which knows the names of
/// buttons and fields.
fn accessible<T>(ask: impl FnOnce(&IUIAutomation) -> Option<T>) -> Option<T> {
    thread_local! {
        static AUTOMATION: Option<IUIAutomation> = {
            // SAFETY: COM is started for this thread before it is used.
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                let made: Option<IUIAutomation> = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).ok();
                // A program that hangs mustn't hold Lilo up.
                if let Some(timed) = made.as_ref().and_then(|a| a.cast::<IUIAutomation2>().ok()) {
                    let _ = timed.SetConnectionTimeout(1500);
                    let _ = timed.SetTransactionTimeout(1500);
                }
                made
            }
        };
    }
    AUTOMATION.with(|automation| automation.as_ref().and_then(ask))
}

/// Whether the field being typed into is a password.
pub fn in_password_field() -> bool {
    // SAFETY: plain COM calls on a live object.
    accessible(|a| unsafe { a.GetFocusedElement().ok()?.CurrentIsPassword().ok() }).is_some_and(|yes| yes.as_bool())
}

/// The name of the button, link or item at a point from 0 to 1.
pub fn name_at((x, y): (f64, f64)) -> String {
    let (width, height) = screen::size();
    let at = POINT { x: (x * f64::from(width)) as i32, y: (y * f64::from(height)) as i32 };
    // SAFETY: plain COM calls on a live object.
    accessible(|a| unsafe { a.ElementFromPoint(at).ok()?.CurrentName().ok() })
        .map(|n| n.to_string())
        .unwrap_or_default()
}

/// The name of what the keyboard is on, and whether that is a menu.
pub fn focused() -> (String, bool) {
    // SAFETY: plain COM calls on a live object.
    accessible(|a| unsafe {
        let element = a.GetFocusedElement().ok()?;
        let kind = element.CurrentControlType().ok()?;
        let menu = kind == UIA_MenuItemControlTypeId || kind == UIA_MenuControlTypeId;
        Some((element.CurrentName().ok()?.to_string(), menu))
    })
    .unwrap_or_default()
}
