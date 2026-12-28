//! Everything that talks to Windows directly.

use crate::lang::say;
pub mod clipboard;
pub mod hooks;
pub mod input;
pub mod mic;
pub mod screen;
pub mod secrets;
pub mod windows;

use std::os::windows::io::AsRawHandle;
use std::sync::LazyLock;

use ::windows::core::HSTRING;
use ::windows::Win32::Foundation::HANDLE;
use ::windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK,
};
use ::windows::Win32::UI::Shell::ShellExecuteW;
use ::windows::Win32::UI::WindowsAndMessaging::{
    MessageBoxW, MB_DEFBUTTON2, MB_ICONINFORMATION, MB_ICONWARNING, MB_SETFOREGROUND, MB_SYSTEMMODAL, MB_TOPMOST,
    MB_YESNO, MESSAGEBOX_RESULT, MESSAGEBOX_STYLE, SW_SHOWNORMAL,
};

/// Makes a helper program end together with Lilo, even when Lilo is killed. What
/// the helper itself opens, like a browser, stays.
pub fn tie(child: &std::process::Child) {
    static JOB: LazyLock<isize> = LazyLock::new(|| {
        // SAFETY: the handle is kept until the program ends, on purpose.
        unsafe {
            let Ok(job) = CreateJobObjectW(None, None) else { return 0 };
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limits.BasicLimitInformation.LimitFlags =
                JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK;
            let size = size_of_val(&limits) as u32;
            let _ = SetInformationJobObject(job, JobObjectExtendedLimitInformation, (&raw const limits).cast(), size);
            job.0 as isize
        }
    });
    // SAFETY: both handles are alive.
    let tied = unsafe { AssignProcessToJobObject(HANDLE(*JOB as *mut _), HANDLE(child.as_raw_handle())) };
    if let Err(e) = tied {
        log::error!("helper not tied to Lilo: {e}");
    }
}

/// Opens an address, folder or document the way a double-click would.
pub fn open(target: &str) -> Result<(), String> {
    // SAFETY: plain call; the strings live until it returns.
    let result =
        unsafe { ShellExecuteW(None, &HSTRING::from("open"), &HSTRING::from(target), None, None, SW_SHOWNORMAL) };
    if result.0 as usize > 32 {
        Ok(())
    } else {
        Err(say!("'{target}' nggak bisa dibuka.", "'{target}' can't be opened."))
    }
}

#[link(name = "user32")]
extern "system" {
    fn MessageBoxTimeoutW(
        window: *const core::ffi::c_void,
        text: *const u16,
        title: *const u16,
        style: u32,
        language: u16,
        milliseconds: u32,
    ) -> i32;
}

/// A Yes/No box in front of everything. No answer within a minute means no.
pub fn ask(title: &str, question: &str, seconds: u32) -> bool {
    let style = MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2 | MB_SYSTEMMODAL | MB_SETFOREGROUND | MB_TOPMOST;
    let (text, name) = (HSTRING::from(question), HSTRING::from(title));
    // SAFETY: both strings are null-terminated and outlive the call.
    unsafe { MessageBoxTimeoutW(std::ptr::null(), text.as_ptr(), name.as_ptr(), style.0, 0, seconds * 1000) == 6 }
}

/// A plain message, for when there is no window to show it in.
pub fn tell(text: &str) {
    // SAFETY: both strings outlive the call.
    let _: MESSAGEBOX_RESULT =
        unsafe { MessageBoxW(None, &HSTRING::from(text), &HSTRING::from("Lilo"), MESSAGEBOX_STYLE(0)) };
}

pub fn beep() {
    // SAFETY: plain call.
    let _ = unsafe { ::windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONINFORMATION) };
}

pub fn sleep() {
    // SAFETY: plain call.
    unsafe { ::windows::Win32::System::Power::SetSuspendState(false, false, false) };
}
