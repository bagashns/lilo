//! What the windows can ask for.

use std::sync::Arc;

use serde::Serialize;
use serde_json::Value;
use tauri::ipc::{Invoke, Response};
use tauri::{AppHandle, Emitter, State, WebviewWindow};

use crate::lang::say;
use crate::store::{List, Pairs, Settings};
use crate::win::hooks;
use crate::{
    activity,
    brain::{self, api, memory},
    history, stats, store,
    tools::timer,
    voice::{self, audio, ears, engine, words},
    win, App,
};

type Shared<'a> = State<'a, Arc<App>>;

pub fn all() -> impl Fn(Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        ask,
        history_list,
        history_edit,
        history_save,
        history_clear,
        recording,
        command_list,
        command_save,
        command_remove,
        lists,
        lists_save,
        stats_days,
        activity_list,
        memory_show,
        memory_add,
        memory_remove,
        memory_mark,
        settings,
        settings_save,
        key_names,
        capture_key,
        microphones,
        engine_state,
        engine_fetch,
        engine_cancel,
        engine_remove,
        providers,
        key_save,
        model_list,
        model_check,
        autostart,
        autostart_save,
        open_data,
        open_link,
        window_ready,
        is_live,
        island_fit,
        island_dismiss,
        timers,
        timer_press
    ]
}

// --- requests and history ---

/// Something typed in Lilo's own window. Lilo can't control that window itself,
/// so this counts as the user's own words.
#[tauri::command]
fn ask(app: Shared, text: String) {
    voice::typed(&app, &text);
}

#[tauri::command]
fn history_list(limit: usize) -> Vec<history::Entry> {
    let mut entries = history::load();
    entries.reverse();
    let mut at = 0;
    // Saved lines are always in reach, however old.
    entries.retain(|entry| {
        at += 1;
        entry.saved || at <= limit
    });
    entries
}

#[tauri::command]
fn history_edit(app: Shared, id: i64, text: String) -> bool {
    let text = text.trim().to_string();
    let done = !text.is_empty() && history::edit(id, |entry| entry.text = text);
    if done {
        stats::record_correction();
        app.changed("history");
    }
    done
}

#[tauri::command]
fn history_save(app: Shared, id: i64) {
    history::edit(id, |entry| entry.saved = !entry.saved);
    app.changed("history");
}

#[tauri::command]
fn history_clear(app: Shared) {
    history::clear();
    activity::clear();
    app.changed("history");
}

#[tauri::command]
fn recording(id: i64) -> Result<Response, String> {
    std::fs::read(history::recording(id)).map(Response::new).map_err(|e| e.to_string())
}

// --- the user's lists ---

const KINDS: [&str; 3] = ["shortcuts", "folders", "playlists"];

#[derive(Serialize)]
struct Command {
    kind: &'static str,
    name: String,
    target: String,
}

#[tauri::command]
fn command_list() -> Vec<Command> {
    let entries = |kind: &'static str| {
        store::load::<List>(&format!("{kind}.json"))
            .into_iter()
            .filter_map(move |(name, target)| Some(Command { kind, name, target: target.as_str()?.to_string() }))
    };
    KINDS.into_iter().flat_map(entries).collect()
}

/// Adds an entry, or changes the one called `old`. The error is a short code
/// the page turns into a message.
#[tauri::command]
fn command_save(app: Shared, kind: String, old: Option<String>, name: String, target: String) -> Result<(), String> {
    let name = name.trim().to_lowercase();
    if name.is_empty() || name.chars().count() > 60 {
        return Err("name".into());
    }
    // `kind` is one of the three once this passes, so it is safe in a file name.
    let target = words::check_target(&kind, &target, |path| std::path::Path::new(path).is_dir())?;
    let old = old.unwrap_or_default();
    store::change(&format!("{kind}.json"), |list: &mut List| {
        if name != old && list.contains_key(&name) {
            return Err("exists".to_string());
        }
        if old.is_empty() || !list.contains_key(&old) {
            list.insert(name, target.into());
            return Ok(());
        }
        // Rebuilt so it keeps its place.
        *list = std::mem::take(list)
            .into_iter()
            .map(|(key, value)| if key == old { (name.clone(), target.clone().into()) } else { (key, value) })
            .collect();
        Ok(())
    })?;
    lists_changed(&app);
    Ok(())
}

#[tauri::command]
fn command_remove(app: Shared, kind: String, name: String) -> Result<(), String> {
    if !KINDS.contains(&kind.as_str()) {
        return Err("kind".into());
    }
    store::change(&format!("{kind}.json"), |list: &mut List| list.shift_remove(&name));
    lists_changed(&app);
    Ok(())
}

#[derive(Serialize)]
struct Lists {
    dictionary: Pairs,
    snippets: Pairs,
    disabled: Vec<String>,
    idle: bool,
}

#[tauri::command]
fn lists() -> Lists {
    Lists {
        dictionary: store::load("dictionary.json"),
        snippets: store::load("snippets.json"),
        disabled: store::load("disabled.json"),
        idle: store::settings().idle_island,
    }
}

#[tauri::command]
fn lists_save(app: Shared, key: String, value: Value) -> Result<(), String> {
    let wrong = |e: serde_json::Error| e.to_string();
    match key.as_str() {
        "dictionary" | "snippets" => {
            store::save(&format!("{key}.json"), &serde_json::from_value::<Pairs>(value).map_err(wrong)?);
        }
        "disabled" => store::save("disabled.json", &serde_json::from_value::<Vec<String>>(value).map_err(wrong)?),
        "idle" => {
            let on = serde_json::from_value(value).map_err(wrong)?;
            store::change("settings.json", |s: &mut Settings| s.idle_island = on);
        }
        _ => return Err("key".into()),
    }
    lists_changed(&app);
    Ok(())
}

/// The waiting Claude was given the old lists.
fn lists_changed(app: &Arc<App>) {
    app.changed("lists");
    let app = app.clone();
    std::thread::spawn(move || app.brain.refresh());
}

// --- activity ---

#[tauri::command]
fn stats_days() -> Vec<stats::DayStats> {
    stats::days()
}

#[tauri::command]
fn activity_list() -> Vec<activity::Task> {
    activity::load()
}

// --- memory ---

/// May read the user's calendar from the internet.
#[tauri::command(async)]
fn memory_show() -> memory::Shown {
    memory::shown()
}

#[tauri::command]
fn memory_add(app: Shared, text: String, day: String) -> Result<(), String> {
    if text.trim().is_empty() {
        return Ok(());
    }
    if day.is_empty() {
        memory::remember(&text);
    } else {
        memory::add_event(&text, &day)?;
    }
    app.changed("memory");
    Ok(())
}

#[tauri::command]
fn memory_remove(app: Shared, kind: String, key: String) {
    memory::remove(&kind, &key);
    app.changed("memory");
}

#[tauri::command]
fn memory_mark(app: Shared, key: String, done: bool) {
    memory::mark(&key, done);
    app.changed("memory");
}

// --- settings ---

#[tauri::command]
fn settings() -> Settings {
    store::settings()
}

/// Takes only the settings that changed.
#[tauri::command]
fn settings_save(app: Shared, change: serde_json::Map<String, Value>) -> Result<Settings, String> {
    let (old, next) = store::change("settings.json", |saved: &mut Settings| {
        let old = saved.clone();
        let before = saved.clone();
        let mut all = serde_json::to_value(&*saved).map_err(|e| e.to_string())?;
        for (name, value) in change {
            all[name] = value;
        }
        let mut next: Settings = serde_json::from_value(all).map_err(|e| e.to_string())?;
        // The two keys trade places instead of becoming the same one.
        if next.talk_key == next.ask_key {
            if next.talk_key == old.talk_key {
                next.talk_key = old.ask_key;
            } else {
                next.ask_key = old.talk_key;
            }
        }
        *saved = next.clone();
        Ok::<_, String>((before, next))
    })?;
    app.use_new_keys();
    app.changed("settings");
    if (&old.brain, &old.models, &old.instructions) != (&next.brain, &next.models, &next.instructions) {
        brain_changed(&app);
    }
    Ok(next)
}

/// The waiting model was started with the old settings.
fn brain_changed(app: &Arc<App>) {
    let app = app.clone();
    std::thread::spawn(move || app.brain.refresh());
}

// --- models ---

#[derive(Serialize)]
struct Provider {
    id: &'static str,
    name: &'static str,
    /// Page to get a key from; empty when none is needed.
    keys: &'static str,
    /// The address can be changed.
    own_url: bool,
    url: &'static str,
    fast: &'static str,
    smart: &'static str,
    ears: &'static str,
    has_key: bool,
}

#[derive(Serialize)]
struct Providers {
    list: Vec<Provider>,
    /// Whether Claude Code is on this laptop.
    claude_code: bool,
}

/// Says whether there is a key, never what it is.
#[tauri::command(async)]
fn providers() -> Providers {
    let list = api::PROVIDERS.iter().map(|p| Provider {
        id: p.id,
        name: p.name,
        keys: p.keys,
        own_url: matches!(p.id, "custom" | "ollama"),
        url: p.url,
        fast: p.fast,
        smart: p.smart,
        ears: p.ears,
        has_key: api::key(p.id).is_some(),
    });
    Providers { list: list.collect(), claude_code: brain::has_claude() }
}

/// An empty key forgets it.
#[tauri::command(async)]
fn key_save(app: Shared, provider: String, key: String) -> Result<(), String> {
    let known = api::provider(&provider).ok_or("provider")?;
    let key = key.trim();
    if key.chars().any(|c| c.is_whitespace() || c.is_control()) || !key.is_ascii() || key.len() > 2000 {
        return Err(say!(
            "Kuncinya kayaknya salah salin, ada spasi atau huruf aneh di dalamnya.",
            "That doesn't look like a key; there are spaces or odd characters in it."
        ));
    }
    win::secrets::save(known.id, key)?;
    app.changed("settings");
    brain_changed(&app);
    if key.is_empty() && api::key(known.id).is_some() {
        return Err("This key is in the .env file of your data folder. Remove it there.".into());
    }
    Ok(())
}

#[tauri::command(async)]
fn model_list(provider: String) -> Result<Vec<String>, String> {
    api::place(&store::settings(), &provider)?.models()
}

/// Really asks the model something, which uses a few tokens. What it can do is
/// remembered.
#[tauri::command(async)]
fn model_check(app: Shared, provider: String) -> Result<api::Check, String> {
    let chosen = store::settings();
    let mut found = api::link(&chosen, &provider, true)?.check()?;
    let smart = api::link(&chosen, &provider, false)?;
    if smart.model != api::link(&chosen, &provider, true)?.model {
        let other = smart.check().map_err(|e| format!("{}: {e}", smart.model))?;
        found = api::Check { tools: found.tools && other.tools, sees: found.sees && other.sees };
    }
    store::change("settings.json", |saved: &mut Settings| {
        saved.models.entry(provider).or_default().sees = found.sees;
    });
    app.changed("settings");
    brain_changed(&app);
    Ok(found)
}

#[tauri::command]
fn key_names() -> Vec<(&'static str, &'static str)> {
    hooks::KEYS.iter().map(|key| (key.0, key.2)).collect()
}

#[tauri::command(async)]
fn capture_key(app: Shared) -> Option<String> {
    app.capture_key()
}

#[tauri::command(async)]
fn microphones() -> Vec<String> {
    audio::microphones()
}

#[derive(Serialize)]
struct VoiceModel {
    id: &'static str,
    name: &'static str,
    /// Bytes to download.
    size: u64,
    languages: &'static [&'static str],
    /// Percent of words it gets wrong, by language.
    errors: std::collections::BTreeMap<&'static str, f32>,
    /// Seconds for a sentence.
    seconds: f32,
    /// Timed on this laptop, not a guess.
    timed: bool,
    /// It is on this laptop.
    ready: bool,
    /// Lilo downloaded it, so it can be removed.
    removable: bool,
}

#[derive(Serialize)]
struct EngineState {
    models: Vec<VoiceModel>,
    /// Lilo can hear, with the chosen model or through a provider.
    hears: bool,
    loaded: bool,
    /// The model being downloaded.
    fetching: Option<&'static str>,
}

#[tauri::command]
fn engine_state(app: Shared) -> EngineState {
    let speeds = engine::speeds();
    let models = engine::MODELS.iter().map(|model| VoiceModel {
        id: model.id,
        name: model.name,
        size: model.size(),
        languages: model.languages,
        errors: model.errors.iter().copied().collect(),
        seconds: speeds.get(model.id).copied().unwrap_or(model.seconds),
        timed: speeds.contains_key(model.id),
        ready: engine::find(model).is_some(),
        removable: engine::removable(model),
    });
    EngineState {
        models: models.collect(),
        hears: ears::ready(),
        loaded: app.ears.loaded(),
        fetching: engine::fetching(),
    }
}

#[tauri::command(async)]
fn engine_fetch(handle: AppHandle, app: Shared, id: String) -> Result<(), String> {
    let model = engine::model(&id).ok_or("model")?;
    let arrived = engine::fetch(model, &|part| {
        let _ = handle.emit("engine", part);
    })?;
    if arrived {
        // Whoever downloads a model wants to use it.
        store::change("settings.json", |saved: &mut Settings| saved.voice_model = id);
    }
    app.changed("settings");
    Ok(())
}

#[tauri::command]
fn engine_cancel() {
    engine::cancel();
}

#[tauri::command(async)]
fn engine_remove(app: Shared, id: String) -> Result<(), String> {
    let model = engine::model(&id).ok_or("model")?;
    // Windows doesn't let go of a file that is in use.
    app.ears.close();
    engine::remove(model)?;
    // Lilo goes on hearing with another one, if there is any.
    if let Some(other) = engine::MODELS.iter().find(|other| engine::find(other).is_some()) {
        store::change("settings.json", |saved: &mut Settings| {
            if saved.voice_model == id {
                saved.voice_model = other.id.into();
            }
        });
    }
    app.changed("settings");
    Ok(())
}

const RUN: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

fn start_command() -> String {
    format!("\"{}\" --hidden", std::env::current_exe().unwrap_or_default().display())
}

#[tauri::command(async)]
fn autostart() -> bool {
    let output = crate::quiet_command("reg").args(["query", RUN, "/v", "Lilo"]).output();
    output.is_ok_and(|out| String::from_utf8_lossy(&out.stdout).contains(&start_command()))
}

#[tauri::command(async)]
fn autostart_save(on: bool) -> bool {
    let mut command = crate::quiet_command("reg");
    if on {
        command.args(["add", RUN, "/v", "Lilo", "/t", "REG_SZ", "/d", &start_command(), "/f"]);
    } else {
        command.args(["delete", RUN, "/v", "Lilo", "/f"]);
    }
    let _ = command.output();
    autostart()
}

#[tauri::command]
fn open_data() -> Result<(), String> {
    win::open(&store::home().to_string_lossy())
}

#[tauri::command]
fn open_link(url: String) -> Result<(), String> {
    if url.starts_with("https://") {
        win::open(&url)
    } else {
        Err("url".into())
    }
}

/// The page is drawn, so the window can appear without a white flash.
#[tauri::command]
fn window_ready(handle: AppHandle) {
    if !crate::starts_hidden() {
        crate::show_window(&handle);
    }
}

// --- island ---

/// Makes the window as large as what the island draws, centred at the top, so
/// it never covers clicks beside it. No size hides it.
#[tauri::command]
fn island_fit(window: WebviewWindow, width: f64, height: f64) -> tauri::Result<()> {
    if width < 1.0 || height < 1.0 {
        return window.hide();
    }
    if let Some(monitor) = window.primary_monitor()? {
        let real = |size: f64| (size * monitor.scale_factor()).round() as i32;
        let left = monitor.position().x + (monitor.size().width as i32 - real(width)) / 2;
        // Size and place in one go; in two, the island visibly jumps sideways.
        win::windows::place(
            ::windows::Win32::Foundation::HWND(window.hwnd()?.0),
            (left, monitor.position().y),
            (real(width), real(height)),
        );
    }
    window.show()
}

#[tauri::command]
fn island_dismiss(app: Shared) {
    app.brain.stop();
}

#[tauri::command]
fn is_live(app: Shared) -> bool {
    app.is_live()
}

#[tauri::command]
fn timers() -> Vec<timer::Timer> {
    timer::load()
}

#[tauri::command]
fn timer_press(handle: AppHandle, id: i64, action: String) {
    timer::press(id, &action);
    let _ = handle.emit("timers", timer::load());
}
