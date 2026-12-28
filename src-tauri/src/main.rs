//! Lilo: a voice assistant that uses your Windows laptop for you.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod activity;
mod brain;
mod commands;
mod history;
mod lang;
mod stats;
mod store;
mod tools;
mod voice;
mod win;

use std::os::windows::process::CommandExt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, WindowEvent};

use brain::{api, Brain, Card};
use tools::timer;
use voice::ears::Ears;
use win::hooks::{self, Event, Mode, TalkKeys};

/// How many bars the island draws while listening.
const BARS: usize = 11;

/// A program that runs without flashing a console window.
pub fn quiet_command(program: impl AsRef<std::ffi::OsStr>) -> std::process::Command {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut command = std::process::Command::new(program);
    command.creation_flags(CREATE_NO_WINDOW);
    command
}

pub struct App {
    handle: AppHandle,
    pub ears: Ears,
    pub brain: Brain,
    keys: Mutex<TalkKeys>,
    /// Waiting for the user to press the key they want to use.
    capture: Mutex<Option<mpsc::Sender<Option<String>>>>,
    levels: Mutex<(Vec<f32>, Instant)>,
    /// A talk key is down, so conversation mode doesn't listen.
    held: AtomicBool,
    live: AtomicBool,
    speaking: AtomicBool,
}

impl App {
    fn new(handle: AppHandle) -> Self {
        let island = handle.clone();
        let show = Arc::new(move |card: Card| {
            let _ = island.emit("card", card);
        });
        Self {
            brain: Brain::new(show, Arc::new(api::start)),
            ears: Ears::default(),
            keys: Mutex::new(talk_keys()),
            capture: Mutex::default(),
            levels: Mutex::new((vec![0.0; BARS], Instant::now())),
            held: AtomicBool::new(false),
            live: AtomicBool::new(false),
            speaking: AtomicBool::new(false),
            handle,
        }
    }

    /// "recording", "working", or nothing.
    pub fn phase(&self, phase: &str) {
        if phase == "recording" {
            self.quiet();
        }
        let _ = self.handle.emit("phase", phase);
    }

    pub fn hold(&self, held: bool) {
        self.held.store(held, Ordering::SeqCst);
    }

    pub fn holding(&self) -> bool {
        self.held.load(Ordering::SeqCst)
    }

    /// Tells the island whether the microphone stays open.
    pub fn live(&self, on: bool) {
        self.live.store(on, Ordering::SeqCst);
        self.speaking(false);
        let _ = self.handle.emit("live", on);
    }

    /// Someone is talking in conversation mode.
    pub fn speaking(&self, on: bool) {
        if self.speaking.swap(on, Ordering::SeqCst) != on {
            let _ = self.handle.emit("speaking", on);
        }
    }

    /// Conversation mode is turning a sentence into text.
    pub fn thinking(&self, on: bool) {
        let _ = self.handle.emit("thinking", on);
    }

    /// Lays the bars on the island flat.
    pub fn quiet(&self) {
        let mut levels = self.levels.lock().unwrap_or_else(|e| e.into_inner());
        levels.0.fill(0.0);
        let _ = self.handle.emit("levels", &levels.0);
    }

    pub fn is_live(&self) -> bool {
        self.live.load(Ordering::SeqCst)
    }

    /// Something the user should read that didn't come from the brain.
    pub fn tell(&self, text: &str) {
        let _ = self.handle.emit("card", Card { heard: "Lilo".into(), text: text.into(), done: true, answer: true });
    }

    pub fn level(&self, level: f32) {
        let mut levels = self.levels.lock().unwrap_or_else(|e| e.into_inner());
        if levels.1.elapsed() < Duration::from_millis(45) {
            return;
        }
        levels.0.rotate_left(1);
        levels.0[BARS - 1] = level;
        levels.1 = Instant::now();
        let _ = self.handle.emit("levels", &levels.0);
    }

    /// Tells the windows which data to read again.
    pub fn changed(&self, what: &str) {
        let _ = self.handle.emit("changed", what);
    }

    pub fn use_new_keys(&self) {
        *self.keys.lock().unwrap_or_else(|e| e.into_inner()) = talk_keys();
    }

    /// The next key that is pressed, if it can be used for talking.
    pub fn capture_key(&self) -> Option<String> {
        let (sender, answer) = mpsc::channel();
        *self.capture.lock().unwrap_or_else(|e| e.into_inner()) = Some(sender);
        let key = answer.recv_timeout(Duration::from_secs(10)).ok().flatten();
        *self.capture.lock().unwrap_or_else(|e| e.into_inner()) = None;
        key
    }

    fn key(&self, code: u32, down: bool, voice: &mpsc::Sender<hooks::Talk>) {
        let mut capture = self.capture.lock().unwrap_or_else(|e| e.into_inner());
        if capture.is_some() {
            let name = hooks::name_of(code).map(String::from);
            if down && (name.is_some() || code == 0x1B) {
                if let Some(sender) = capture.take() {
                    let _ = sender.send(name);
                }
            }
            return;
        }
        drop(capture);
        let talk = self.keys.lock().unwrap_or_else(|e| e.into_inner()).see(code, down, Instant::now());
        if let Some(talk) = talk {
            let _ = voice.send(talk);
        }
    }
}

fn talk_keys() -> TalkKeys {
    let chosen = store::settings();
    let keys = [(&chosen.talk_key, Mode::Dictate), (&chosen.ask_key, Mode::Ask)];
    TalkKeys::new(keys.iter().filter_map(|(key, mode)| Some((hooks::code_of(key)?, *mode))).collect())
}

/// Whether Lilo was started to wait in the tray.
pub fn starts_hidden() -> bool {
    store::settings().start_hidden || std::env::args().any(|word| word == "--hidden" || word == "--ask")
}

pub fn show_window(handle: &AppHandle) {
    if let Some(window) = handle.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// `Lilo.exe --ask "..."` hands a request to the Lilo that is running.
fn asked(words: &[String]) -> Option<String> {
    let at = words.iter().position(|word| word == "--ask")?;
    let text = words.get(at + 1)?.trim();
    (!text.is_empty()).then(|| text.to_string())
}

fn ask(handle: &AppHandle, text: String) {
    let app = handle.state::<Arc<App>>().inner().clone();
    std::thread::spawn(move || app.brain.hear(&text, true));
}

/// Writes to `~/.lilo/lilo.log`, starting over when it gets long.
struct Log(Mutex<std::fs::File>);

impl log::Log for Log {
    fn enabled(&self, about: &log::Metadata) -> bool {
        about.level() <= if about.target().starts_with("lilo") { log::Level::Info } else { log::Level::Error }
    }
    fn log(&self, record: &log::Record) {
        use std::io::Write;
        if self.enabled(record.metadata()) {
            let time = chrono::Local::now().format("%Y-%m-%d %H:%M:%S%.3f");
            let mut file = self.0.lock().unwrap_or_else(|e| e.into_inner());
            let _ = writeln!(file, "{time} {} {}", record.level(), record.args());
        }
    }
    fn flush(&self) {}
}

fn start_log() {
    let path = store::path("lilo.log");
    if std::fs::metadata(&path).is_ok_and(|file| file.len() > 2_000_000) {
        let _ = std::fs::rename(&path, store::path("lilo.old.log"));
    }
    if let Ok(file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = log::set_boxed_logger(Box::new(Log(Mutex::new(file))));
        log::set_max_level(log::LevelFilter::Info);
    }
}

/// Watches the timers, which the tools add to from their own process.
fn watch_timers(app: &Arc<App>) {
    let app = app.clone();
    std::thread::spawn(move || {
        let mut shown = None;
        loop {
            for timer in timer::take_due(timer::now()) {
                match timer.action.as_str() {
                    "pause" => win::input::tap(0xB3, 1),
                    "sleep" => {
                        std::thread::spawn(|| {
                            if !win::ask(
                                "Lilo",
                                &lang::say!(
                                    "Laptop tidur dalam 30 detik.\n\nBatalin?",
                                    "The laptop goes to sleep in 30 seconds.\n\nCancel?"
                                ),
                                30,
                            ) {
                                win::sleep();
                            }
                        });
                    }
                    _ => win::beep(),
                }
            }
            let timers = timer::load();
            if shown.as_ref() != Some(&timers) {
                let _ = app.handle.emit("timers", &timers);
                shown = Some(timers);
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    });
}

/// The main window stays hidden until its page is drawn, see `window_ready`.
fn open_windows(handle: &AppHandle) -> tauri::Result<()> {
    let main = WebviewWindowBuilder::new(handle, "main", WebviewUrl::App("index.html".into()))
        .title("Lilo")
        .inner_size(1120.0, 740.0)
        .min_inner_size(760.0, 520.0)
        .decorations(false)
        .visible(false)
        .build()?;
    win::windows::use_large_icon(windows::Win32::Foundation::HWND(main.hwnd()?.0));
    WebviewWindowBuilder::new(handle, "island", WebviewUrl::App("island.html".into()))
        .title("Lilo island")
        .inner_size(80.0, 20.0)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .focusable(false)
        // Seen by the eye, but left out of the pictures sent to Claude.
        .content_protected(true)
        .visible(false)
        .build()?;
    Ok(())
}

fn tray(handle: &AppHandle) -> tauri::Result<()> {
    let item = |id: &str, text: &str| MenuItem::with_id(handle, id, text, true, None::<&str>);
    let menu = Menu::with_items(
        handle,
        &[&item("open", "Open Lilo")?, &item("stop", "Stop what Lilo is doing")?, &item("quit", "Quit")?],
    )?;
    let mut tray = TrayIconBuilder::new().tooltip("Lilo").menu(&menu).show_menu_on_left_click(false);
    if let Some(icon) = handle.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.on_menu_event(|handle, event| match event.id().as_ref() {
        "open" => show_window(handle),
        "stop" => {
            handle.state::<Arc<App>>().brain.stop();
        }
        _ => handle.exit(0),
    })
    .on_tray_icon_event(|tray, event| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
            show_window(tray.app_handle());
        }
    })
    .build(handle)?;
    Ok(())
}

fn setup(handle: &AppHandle) -> tauri::Result<()> {
    let app = Arc::new(App::new(handle.clone()));
    handle.manage(app.clone());
    open_windows(handle)?;
    tray(handle)?;
    let voice = voice::start(app.clone());
    // Lets a development build be tried without a hand on the key.
    if cfg!(debug_assertions) && std::env::var_os("LILO_LIVE").is_some() {
        let _ = voice.send(hooks::Talk::Live);
    }
    let keys = app.clone();
    hooks::listen(false, move |event| {
        if let Event::Key { code, down } = event {
            keys.key(code, down, &voice);
        }
    });
    watch_timers(&app);
    let (ears, brain) = (app.clone(), app.clone());
    std::thread::spawn(move || ears.ears.rest());
    std::thread::spawn(move || brain.brain.rest());
    if let Some(text) = asked(&std::env::args().collect::<Vec<_>>()) {
        ask(handle, text);
    }
    Ok(())
}

fn main() {
    start_log();
    if std::env::args().any(|word| word == "--tools") {
        return tools::serve();
    }
    let built = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|handle, words, _| match asked(&words) {
            Some(text) => ask(handle, text),
            None => show_window(handle),
        }))
        .invoke_handler(commands::all())
        .setup(|app| Ok(setup(app.handle())?))
        // Closing the window keeps Lilo in the tray.
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                if window.label() == "main" {
                    let _ = window.hide();
                }
            }
        })
        .build(tauri::generate_context!());
    match built {
        Ok(app) => app.run(|handle, event| {
            if let RunEvent::Exit = event {
                let app = handle.state::<Arc<App>>();
                app.brain.close();
                app.ears.close();
            }
        }),
        Err(e) => {
            log::error!("Lilo can't be opened: {e}");
            win::tell(&lang::say!("Lilo nggak bisa dibuka: {e}", "Lilo can't be opened: {e}"));
        }
    }
}
