//! Lilo's tools for the model, over MCP: one JSON message per line.
//!
//! Runs as `lilo.exe --tools`, started by Claude Code or by `api`. The model gets
//! only what is listed here, no terminal and no files, and this process ends
//! with it.

pub mod actions;
pub mod apps;
pub mod browser;
pub mod files;
pub mod hands;
pub mod timer;
pub mod youtube;

use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, LazyLock, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::store;
use crate::tools::hands::{Desk, Hands, Laptop, Step, Trouble, NOT_DONE};
use crate::win::hooks::{self, Takeover};

/// After these a window appears a moment later.
const OPENERS: &[&str] = &[
    "open_app",
    "open_website",
    "youtube_search",
    "google_search",
    "spotify_search",
    "spotify_playlist",
    "open_shortcut",
    "open_folder",
    "open_file",
    "play_video",
    "next_episode",
    "replay_episode",
    "window",
    "close_window",
];

static TAKEOVER: LazyLock<Mutex<Takeover>> = LazyLock::new(|| {
    let chosen = store::settings();
    let keys = [&chosen.talk_key, &chosen.ask_key].iter().filter_map(|key| hooks::code_of(key)).collect();
    Mutex::new(Takeover::new(keys))
});
static ENDING: AtomicBool = AtomicBool::new(false);

fn takeover() -> std::sync::MutexGuard<'static, Takeover> {
    TAKEOVER.lock().unwrap_or_else(|e| e.into_inner())
}

fn taken() -> bool {
    ENDING.load(Ordering::SeqCst) || takeover().taken
}

pub fn listed() -> Vec<Value> {
    let number = |about: &str| json!({"type": "number", "description": about});
    let mut list = vec![
        json!({
            "name": "look_at_screen",
            "description": "Looks at the laptop's screen now. Use it before clicking anything, or when the user asks about what is on the screen. area=[x,y,width,height] enlarges a part when the text is too small. It waits by itself until an app or site that was just opened has appeared.",
            "inputSchema": {"type": "object", "properties": {
                "area": {"type": "array", "items": {"type": "integer"}, "minItems": 4, "maxItems": 4}}},
        }),
        json!({
            "name": "act",
            "description": "Controls the mouse and keyboard, and returns a new picture of the screen. Points x,y are pixels of the last full picture; aim for the MIDDLE of the element. Put steps that are certain into one call, for example click a field, type, Enter. Every step waits for the screen to settle, and the result already has a new picture, so DON'T call look_at_screen after it.",
            "inputSchema": {"type": "object", "required": ["goal", "steps"], "properties": {
                "goal": {"type": "string", "description": "What you are doing, 5 words at most."},
                "steps": {"type": "array", "minItems": 1, "maxItems": 8, "items": {
                    "type": "object", "required": ["do"], "properties": {
                        "do": {"type": "string", "enum": ["click", "double_click", "right_click", "type", "key",
                            "scroll", "drag", "wait"]},
                        "x": {"type": "number"}, "y": {"type": "number"},
                        "x2": number("Where a drag ends"), "y2": {"type": "number"},
                        "text": {"type": "string", "description": "For type; may be several lines"},
                        "keys": {"type": "string", "description":
                            "For key: enter, esc, tab, ctrl+l, ctrl+a, pagedown, ..."},
                        "amount": {"type": "integer", "description":
                            "For scroll: positive is down, negative is up, 1-20"},
                        "seconds": number("For wait")}}}}},
        }),
        json!({
            "name": "ask_permission",
            "description": "Notes something the user has to say yes to first. REQUIRED before deleting anything, sending, posting, buying, or changing an account. After this, end your turn with the question; the user answers with their next words.",
            "inputSchema": {"type": "object", "required": ["what"], "properties": {
                "what": {"type": "string", "description": "What will be done, precisely: what, how many, where, and whether it can be undone. In the user's language."}}},
        }),
        json!({
            "name": "give_up",
            "description": "Call this when you have tried several ways and are still stuck. A smarter model will go on. Not for when the user took over or the action isn't allowed.",
            "inputSchema": {"type": "object", "required": ["reason"], "properties": {
                "reason": {"type": "string", "description": "How far you got, and what stopped you, in the user's language."}}},
        }),
    ];
    list.extend(actions::tools());
    list
}

/// What the tool says, a picture if it made one, and whether it failed.
fn call<D: Desk>(hands: &mut Hands<D>, name: &str, given: &Value) -> (String, Option<String>, bool) {
    let result = match name {
        "look_at_screen" => {
            let area = serde_json::from_value(given["area"].clone()).ok();
            hands.view(area).map(|(note, picture)| (note, Some(picture)))
        }
        "act" => match serde_json::from_value::<Vec<Step>>(given["steps"].clone()) {
            Ok(steps) => hands.act(steps).map(|(note, picture)| (note, Some(picture))),
            Err(e) => Err(Trouble::Refused(format!("The steps are written wrongly: {e}"))),
        },
        "ask_permission" => Ok((hands.permission(given["what"].as_str().unwrap_or_default()), None)),
        "give_up" => Ok(("Okay.".into(), None)),
        _ => {
            let before = OPENERS.contains(&name).then(|| hands.desk.look());
            let result = actions::run(name, given);
            if before.is_some() {
                hands.opening = before;
            }
            result.map(|text| (text, None)).map_err(Trouble::Refused)
        }
    };
    match result {
        Ok((text, picture)) => {
            let failed = text.starts_with(NOT_DONE);
            (text, picture, failed)
        }
        Err(Trouble::Refused(why)) => (format!("Failed: {why}"), None, true),
        Err(Trouble::Stopped(why)) => (format!("STOP: {why} Don't go on; say briefly how far you got."), None, true),
    }
}

fn answer<D: Desk>(hands: &mut Hands<D>, method: &str, given: &Value) -> Option<Value> {
    match method {
        "initialize" => Some(json!({
            "protocolVersion": given["protocolVersion"].as_str().unwrap_or("2025-06-18"),
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "lilo", "version": env!("CARGO_PKG_VERSION")},
        })),
        "tools/list" => Some(json!({"tools": listed()})),
        "tools/call" => {
            let name = given["name"].as_str().unwrap_or_default();
            let (text, picture, failed) = call(hands, name, &given["arguments"]);
            log::info!("tool {name} -> {}", text.chars().take(300).collect::<String>().replace('\n', " | "));
            let mut content = vec![json!({"type": "text", "text": text})];
            if let Some(data) = picture {
                content.push(json!({"type": "image", "data": data, "mimeType": "image/jpeg"}));
            }
            Some(json!({"content": content, "isError": failed}))
        }
        "ping" => Some(json!({})),
        _ => None,
    }
}

/// Everything the user said for this task, written by `brain`.
fn said() -> String {
    std::env::var_os("LILO_REQUEST").and_then(|file| std::fs::read_to_string(file).ok()).unwrap_or_default()
}

/// Whether the user said yes to what was asked; `brain` leaves a file then.
fn allowed() -> bool {
    std::env::var_os("LILO_REQUEST").is_some_and(|file| PathBuf::from(file).with_extension("ok").is_file())
}

pub fn serve() {
    crate::win::screen::use_real_pixels();
    let mut hands = Hands::new(Laptop { taken: &taken }, said, allowed);
    let (sender, waiting) = mpsc::channel::<String>();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            let _ = sender.send(line);
        }
        // Claude is gone, which is how Stop works: end typing and dragging
        // cleanly instead of finishing them.
        ENDING.store(true, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(150));
        std::process::exit(0);
    });
    let mut watching = false;
    for line in waiting {
        let Ok(message) = serde_json::from_str::<Value>(&line) else { continue };
        let (Some(id), Some(method)) = (message.get("id"), message["method"].as_str()) else { continue };
        if method == "tools/call" && !watching {
            watching = true;
            hooks::listen(true, |event| takeover().see(event, Instant::now()));
        }
        let mut reply = json!({"jsonrpc": "2.0", "id": id});
        match answer(&mut hands, method, &message["params"]) {
            Some(result) => reply["result"] = result,
            None => reply["error"] = json!({"code": -32601, "message": "Unknown"}),
        }
        let mut output = std::io::stdout().lock();
        let _ = writeln!(output, "{reply}");
        let _ = output.flush();
    }
}
