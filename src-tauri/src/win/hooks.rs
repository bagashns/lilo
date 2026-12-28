//! Listens to the real keyboard and mouse.
//!
//! Windows marks input made by programs, so the user's own movements can be told
//! apart from Lilo's without guessing.

use std::collections::HashSet;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HINSTANCE, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, SetWindowsHookExW, KBDLLHOOKSTRUCT, LLKHF_INJECTED, LLMHF_INJECTED,
    MSG, MSLLHOOKSTRUCT, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_KEYDOWN, WM_MOUSEMOVE, WM_SYSKEYDOWN,
};

pub enum Event {
    Key {
        code: u32,
        down: bool,
    },
    Move {
        x: i32,
        y: i32,
    },
    /// A mouse button or the wheel.
    Press,
}

type Sink = Box<dyn Fn(Event) + Send + Sync>;
static SINK: OnceLock<Sink> = OnceLock::new();

/// Starts listening, once per process. `sink` runs on the hook's own thread and
/// has to be quick: Windows drops a hook that takes too long.
pub fn listen(mouse: bool, sink: impl Fn(Event) + Send + Sync + 'static) {
    if SINK.set(Box::new(sink)).is_err() {
        return;
    }
    let (ready, started) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        // SAFETY: the callbacks are plain functions that live as long as the
        // program, and this thread pumps messages for them.
        unsafe {
            let module = GetModuleHandleW(None).ok().map(|m| HINSTANCE(m.0));
            if let Err(e) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard), module, 0) {
                log::error!("hook keyboard: {e}");
            }
            if mouse {
                if let Err(e) = SetWindowsHookExW(WH_MOUSE_LL, Some(pointer), module, 0) {
                    log::error!("hook mouse: {e}");
                }
            }
            let _ = ready.send(());
            let mut message = MSG::default();
            while GetMessageW(&mut message, None, 0, 0).as_bool() {
                DispatchMessageW(&message);
            }
        }
    });
    let _ = started.recv_timeout(Duration::from_secs(3));
}

unsafe extern "system" fn keyboard(code: i32, kind: WPARAM, data: LPARAM) -> LRESULT {
    if code == 0 {
        // SAFETY: Windows passes a valid KBDLLHOOKSTRUCT for this hook.
        let info = unsafe { &*(data.0 as *const KBDLLHOOKSTRUCT) };
        if !info.flags.contains(LLKHF_INJECTED) {
            let down = kind.0 as u32 == WM_KEYDOWN || kind.0 as u32 == WM_SYSKEYDOWN;
            if let Some(sink) = SINK.get() {
                sink(Event::Key { code: info.vkCode, down });
            }
        }
    }
    unsafe { CallNextHookEx(None, code, kind, data) }
}

unsafe extern "system" fn pointer(code: i32, kind: WPARAM, data: LPARAM) -> LRESULT {
    if code == 0 {
        // SAFETY: Windows passes a valid MSLLHOOKSTRUCT for this hook.
        let info = unsafe { &*(data.0 as *const MSLLHOOKSTRUCT) };
        if info.flags & LLMHF_INJECTED == 0 {
            if let Some(sink) = SINK.get() {
                sink(if kind.0 as u32 == WM_MOUSEMOVE {
                    Event::Move { x: info.pt.x, y: info.pt.y }
                } else {
                    Event::Press
                });
            }
        }
    }
    unsafe { CallNextHookEx(None, code, kind, data) }
}

/// Keys that can be held to talk: ones that don't type anything by themselves.
pub const KEYS: &[(&str, u32, &str)] = &[
    ("right_shift", 0xA1, "Right Shift"),
    ("left_shift", 0xA0, "Left Shift"),
    ("right_ctrl", 0xA3, "Right Ctrl"),
    ("left_ctrl", 0xA2, "Left Ctrl"),
    ("right_alt", 0xA5, "Right Alt"),
    ("left_alt", 0xA4, "Left Alt"),
    ("caps_lock", 0x14, "Caps Lock"),
    ("scroll_lock", 0x91, "Scroll Lock"),
    ("pause", 0x13, "Pause"),
    ("insert", 0x2D, "Insert"),
    ("menu", 0x5D, "Menu"),
    ("f1", 0x70, "F1"),
    ("f2", 0x71, "F2"),
    ("f3", 0x72, "F3"),
    ("f4", 0x73, "F4"),
    ("f5", 0x74, "F5"),
    ("f6", 0x75, "F6"),
    ("f7", 0x76, "F7"),
    ("f8", 0x77, "F8"),
    ("f9", 0x78, "F9"),
    ("f10", 0x79, "F10"),
    ("f11", 0x7A, "F11"),
    ("f12", 0x7B, "F12"),
];

pub fn code_of(name: &str) -> Option<u32> {
    KEYS.iter().find(|key| key.0 == name).map(|key| key.1)
}

pub fn name_of(code: u32) -> Option<&'static str> {
    KEYS.iter().find(|key| key.1 == code).map(|key| key.0)
}

/// Notices when the user takes the mouse or keyboard while Lilo works. The talk
/// keys and a small nudge don't count.
pub struct Takeover {
    talk: Vec<u32>,
    start: Option<(i32, i32, Instant)>,
    pub taken: bool,
}

impl Takeover {
    /// Pixels within half a second.
    const NUDGE: i32 = 12;

    pub fn new(talk: Vec<u32>) -> Self {
        Self { talk, start: None, taken: false }
    }

    pub fn see(&mut self, event: Event, now: Instant) {
        match event {
            Event::Key { code, down } => self.taken |= down && !self.talk.contains(&code),
            Event::Press => self.taken = true,
            Event::Move { x, y } => match self.start {
                Some((left, top, at)) if now - at <= Duration::from_millis(500) => {
                    self.taken |= (x - left).abs() + (y - top).abs() > Self::NUDGE;
                }
                _ => self.start = Some((x, y, now)),
            },
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    /// Typed, unless the sentence calls Lilo.
    Dictate,
    Ask,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Talk {
    Start(Mode),
    Stop,
    Cancel,
    /// The Lilo key was only tapped: conversation mode goes on or off.
    Live,
}

/// Hold to talk. A tap of the dictation key starts and the next one stops; a tap
/// of the Lilo key turns conversation mode on or off.
#[derive(Default)]
pub struct TalkKeys {
    keys: Vec<(u32, Mode)>,
    held: HashSet<u32>,
    /// The key that started the recording, when, and whether it was only tapped.
    active: Option<(u32, Instant, bool)>,
}

impl TalkKeys {
    const TAP: Duration = Duration::from_millis(300);
    const ESCAPE: u32 = 0x1B;

    pub fn new(keys: Vec<(u32, Mode)>) -> Self {
        Self { keys, ..Self::default() }
    }

    pub fn see(&mut self, code: u32, down: bool, now: Instant) -> Option<Talk> {
        if code == Self::ESCAPE && down && self.active.take().is_some() {
            return Some(Talk::Cancel);
        }
        let Some(&(_, mode)) = self.keys.iter().find(|key| key.0 == code) else {
            // Shift and a letter is typing, not talking.
            if down && self.active.is_some_and(|(key, _, tapped)| !tapped && self.held.contains(&key)) {
                self.active = None;
                return Some(Talk::Cancel);
            }
            return None;
        };
        if down {
            // Windows repeats a key that is held.
            if !self.held.insert(code) {
                return None;
            }
            return match self.active {
                None => {
                    self.active = Some((code, now, false));
                    Some(Talk::Start(mode))
                }
                Some((_, _, true)) => {
                    self.active = None;
                    Some(Talk::Stop)
                }
                Some(_) => None,
            };
        }
        self.held.remove(&code);
        match self.active {
            Some((key, since, false)) if key == code => {
                if now - since < Self::TAP && mode == Mode::Ask {
                    self.active = None;
                    Some(Talk::Live)
                } else if now - since < Self::TAP {
                    self.active = Some((key, since, true));
                    None
                } else {
                    self.active = None;
                    Some(Talk::Stop)
                }
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHIFT: u32 = 0xA1;
    const CTRL: u32 = 0xA3;
    const A: u32 = 0x41;

    /// Feeds (key, down, milliseconds since the last one) and collects the results.
    fn play(steps: &[(u32, bool, u64)]) -> Vec<Talk> {
        let mut keys = TalkKeys::new(vec![(SHIFT, Mode::Dictate), (CTRL, Mode::Ask)]);
        let mut now = Instant::now();
        steps
            .iter()
            .filter_map(|&(code, down, wait)| {
                now += Duration::from_millis(wait);
                keys.see(code, down, now)
            })
            .collect()
    }

    #[test]
    fn hold_to_talk() {
        let heard = play(&[(SHIFT, true, 0), (SHIFT, true, 500), (SHIFT, false, 900)]);
        assert_eq!(heard, [Talk::Start(Mode::Dictate), Talk::Stop]);
    }

    #[test]
    fn a_tap_locks_until_the_next_tap() {
        let heard = play(&[(SHIFT, true, 0), (SHIFT, false, 100), (SHIFT, true, 3000), (SHIFT, false, 100)]);
        assert_eq!(heard, [Talk::Start(Mode::Dictate), Talk::Stop]);
    }

    #[test]
    fn a_tap_of_the_lilo_key_is_for_conversation_mode() {
        let ask = Talk::Start(Mode::Ask);
        assert_eq!(play(&[(CTRL, true, 0), (CTRL, false, 100), (0x1B, true, 900)]), [ask, Talk::Live]);
        assert_eq!(play(&[(CTRL, true, 0), (CTRL, false, 900)]), [ask, Talk::Stop]);
    }

    #[test]
    fn shift_for_a_capital_is_not_talking_but_typing_while_locked_is_fine() {
        assert_eq!(
            play(&[(SHIFT, true, 0), (A, true, 100), (SHIFT, false, 100)]),
            [Talk::Start(Mode::Dictate), Talk::Cancel]
        );
        assert_eq!(
            play(&[(SHIFT, true, 0), (SHIFT, false, 100), (A, true, 900), (0x1B, true, 900)]),
            [Talk::Start(Mode::Dictate), Talk::Cancel]
        );
    }

    #[test]
    fn only_a_real_grab_is_a_takeover() {
        let now = Instant::now();
        let mut watch = Takeover::new(vec![CTRL]);
        watch.see(Event::Key { code: CTRL, down: true }, now);
        watch.see(Event::Key { code: A, down: false }, now);
        watch.see(Event::Move { x: 100, y: 100 }, now);
        watch.see(Event::Move { x: 104, y: 103 }, now);
        assert!(!watch.taken);
        watch.see(Event::Move { x: 130, y: 103 }, now);
        assert!(watch.taken);
        let mut watch = Takeover::new(vec![CTRL]);
        watch.see(Event::Key { code: A, down: true }, now);
        assert!(watch.taken);
    }
}
