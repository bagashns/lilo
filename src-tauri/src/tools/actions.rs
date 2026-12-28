//! What Lilo can do right away, without touching the screen. The model uses
//! these through `tools`, and short commands that are clear use them directly.
//! There is no free terminal and nothing here deletes a file.

use std::sync::LazyLock;

use regex::Regex;
use serde_json::{json, Value};

use crate::lang::say;
use crate::tools::browser::{self, Opened, BROWSERS};
use crate::tools::youtube::{self, encode};
use crate::win::windows::Arrange;
use crate::win::{self, input, windows};
use crate::{
    brain::{chat, memory},
    store,
    tools::{apps, files, timer},
};

type Answer = Result<String, String>;

const VOLUME_UP: u16 = 0xAF;
const VOLUME_DOWN: u16 = 0xAE;

fn pattern(text: &str) -> Regex {
    Regex::new(text).expect("the pattern is a constant")
}

fn open_app(name: &str) -> Answer {
    apps::open(name).map(|opened| say!("{opened} dibuka.", "Opened {opened}.")).ok_or_else(|| {
        say!("Aplikasi '{name}' nggak ketemu di laptop ini.", "There is no app '{name}' on this laptop.")
    })
}

fn open_website(url: &str) -> Answer {
    let url = url.trim();
    let host = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"));
    if host.is_none_or(|host| host.is_empty() || host.starts_with('/')) || url.contains(char::is_whitespace) {
        return Err(say!("Cuma bisa buka alamat http atau https.", "Only http and https addresses can be opened."));
    }
    Ok(match browser::open(url)? {
        Opened::Found => say!(
            "Udah kebuka, sekarang ada di depan. Halamannya masih yang tadi.",
            "It was open already and is in front now, on the same page as before."
        ),
        Opened::SameTab => say!("{url} dibuka di tab yang sama.", "Opened {url} in the same tab."),
        Opened::NewTab => say!("{url} dibuka.", "Opened {url}."),
    })
}

fn spotify_playlist(name: &str) -> Answer {
    static LINK: LazyLock<Regex> = LazyLock::new(|| pattern(r"(playlist|album|artist|track)[/:]([A-Za-z0-9]+)"));
    let list = store::enabled("playlists");
    let link = list.iter().find(|entry| entry.0 == name).and_then(|entry| LINK.captures(&entry.1));
    let Some(link) = link else {
        return Err(say!("Playlist '{name}' belum ada di daftar.", "There is no playlist '{name}' in the list."));
    };
    win::open(&format!("spotify:{}:{}", &link[1], &link[2]))?;
    Ok(say!(
        "Playlist '{name}' dibuka di Spotify (belum tentu langsung muter).",
        "Opened the playlist '{name}' in Spotify (it may not be playing yet)."
    ))
}

fn open_shortcut(name: &str) -> Answer {
    match store::enabled("shortcuts").into_iter().find(|entry| entry.0 == name) {
        Some((_, url)) => open_website(&url),
        None => Err(say!("Shortcut '{name}' belum ada di daftar.", "There is no website '{name}' in the list.")),
    }
}

fn open_folder(name: &str) -> Answer {
    let Some((_, path)) = store::enabled("folders").into_iter().find(|entry| entry.0 == name) else {
        return Err(say!("Folder '{name}' belum ada di daftar.", "There is no folder '{name}' in the list."));
    };
    // Folders only, so the list can't be used to run a file.
    if !path.starts_with("shell:") && !std::path::Path::new(&path).is_dir() {
        return Err(say!("'{path}' bukan folder.", "'{path}' isn't a folder."));
    }
    win::open(&path)?;
    Ok(say!("Folder {name} dibuka.", "Opened the folder {name}."))
}

fn folders() -> Vec<String> {
    store::enabled("folders").into_iter().map(|entry| entry.1).filter(|path| !path.starts_with("shell:")).collect()
}

/// YouTube's own keys work only while it is in front, so nothing is typed
/// somewhere else.
fn youtube_key(action: &str, seconds: Option<f64>) -> Answer {
    if !windows::title(windows::front()).contains("YouTube") {
        return Ok(say!(
            "Klik dulu jendela YouTube-nya, terus suruh lagi.",
            "Click the YouTube window first, then ask again."
        ));
    }
    let jumps = seconds.map_or(1, |s| (s / 10.0).round().clamp(1.0, 60.0) as u32);
    let (codes, times, text): (&[u16], u32, String) = match action {
        "fullscreen" => (&[0x46], 1, say!("Layar penuh YouTube diganti.", "Switched full screen on YouTube.")),
        "forward" => (&[0x4C], jumps, say!("Maju {} detik.", "Skipped {} seconds ahead.", jumps * 10)),
        "backward" => (&[0x4A], jumps, say!("Mundur {} detik.", "Went back {} seconds.", jumps * 10)),
        "subtitle" => (&[0x43], 1, say!("Subtitle diganti.", "Switched the subtitles.")),
        "faster" => (&[0x10, 0xBE], 1, say!("Video dipercepat.", "The video is faster now.")),
        "slower" => (&[0x10, 0xBC], 1, say!("Video diperlambat.", "The video is slower now.")),
        _ => (&[0x10, 0x4E], 1, say!("Ke video berikutnya.", "On to the next video.")),
    };
    for _ in 0..times {
        input::chord(codes);
    }
    Ok(text)
}

fn media(action: &str, percent: Option<f64>, seconds: Option<f64>) -> Answer {
    let percent = percent.map(|p| p.clamp(0.0, 100.0));
    // One press of a volume key is 2%.
    let presses = percent.map_or(5, |p| (p / 2.0).round() as u32);
    Ok(match action {
        "volume_set" => {
            let percent =
                percent.ok_or_else(|| say!("Volumenya mau berapa persen?", "What percentage should the volume be?"))?;
            input::tap(VOLUME_DOWN, 50); // all the way down first
            input::tap(VOLUME_UP, presses);
            say!("Volume jadi {percent}%.", "The volume is {percent}% now.")
        }
        "volume_up" => {
            input::tap(VOLUME_UP, presses);
            say!("Volumenya udah gue naikin.", "Turned it up.")
        }
        "volume_down" => {
            input::tap(VOLUME_DOWN, presses);
            say!("Volumenya udah gue turunin.", "Turned it down.")
        }
        "play_pause" | "mute" => {
            input::tap(if action == "mute" { 0xAD } else { 0xB3 }, 1);
            say!("Oke, udah.", "Okay, done.")
        }
        "next" => {
            input::tap(0xB0, 1);
            say!("Lanjut ke berikutnya.", "On to the next one.")
        }
        "previous" => {
            input::tap(0xB1, 1);
            say!("Balik ke sebelumnya.", "Back to the previous one.")
        }
        "fullscreen" | "forward" | "backward" | "subtitle" | "faster" | "slower" | "next_video" => {
            youtube_key(action, seconds)?
        }
        other => return Err(say!("Perintah media '{other}' nggak dikenal.", "Unknown media action '{other}'.")),
    })
}

fn close_window(name: &str) -> Answer {
    if matches!(name.trim().to_lowercase().as_str(), "tab" | "tab ini" | "this tab" | "the tab") {
        // Ctrl+W goes to a browser only, so no document gets closed.
        if !BROWSERS.contains(&windows::owner(windows::front()).0.as_str()) {
            return Ok(say!(
                "Yang di depan bukan browser, jadi tab-nya nggak gue tutup.",
                "The window in front isn't a browser, so I didn't close a tab."
            ));
        }
        input::chord(&[0x11, 0x57]);
        return Ok(say!("Tab ditutup.", "Closed the tab."));
    }
    Ok(files::close(name))
}

fn arrange_window(action: &str, name: &str) -> Answer {
    let how = match action {
        "minimize" => Arrange::Minimize,
        "maximize" => Arrange::Maximize,
        "restore" => Arrange::Restore,
        "front" => Arrange::Front,
        other => return Err(say!("Aksi jendela '{other}' nggak dikenal.", "Unknown window action '{other}'.")),
    };
    files::arrange(name, how)
}

/// Runs one action by name with what the model filled in.
pub fn run(name: &str, given: &Value) -> Answer {
    let text = |key: &str| match &given[key] {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    };
    let number = |key: &str| match &given[key] {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.trim().trim_end_matches('%').trim().parse().ok(),
        _ => None,
    };
    match name {
        "open_app" => open_app(&text("name")),
        "open_website" => open_website(&text("url")),
        "youtube_search" => {
            let query = text("query");
            youtube::note_search(&query);
            browser::open(&format!("https://www.youtube.com/results?search_query={}", encode(&query)))?;
            Ok(say!("Hasil pencarian YouTube '{query}' dibuka.", "Opened the YouTube results for '{query}'."))
        }
        "google_search" => {
            let query = text("query");
            browser::open(&format!("https://www.google.com/search?q={}", encode(&query)))?;
            Ok(say!("Pencarian Google '{query}' dibuka.", "Opened a Google search for '{query}'."))
        }
        "spotify_search" => {
            let query = text("query");
            win::open(&format!("spotify:search:{}", encode(&query).replace('+', "%20")))?;
            Ok(say!("Pencarian Spotify '{query}' dibuka.", "Opened a Spotify search for '{query}'."))
        }
        "spotify_playlist" => spotify_playlist(&text("name")),
        "open_shortcut" => open_shortcut(&text("name")),
        "open_folder" => open_folder(&text("name")),
        "open_file" => files::open(&text("name"), &folders()),
        "close_window" => close_window(&text("name")),
        "window" => arrange_window(&text("action"), &text("name")),
        "media" => media(&text("action"), number("percent"), number("seconds")),
        "set_timer" => timer::set(&text("label"), number("minutes"), &text("at"), &text("action")),
        "cancel_timer" => Ok(timer::cancel(&text("label"))),
        "remember" => Ok(memory::remember(&text("fact"))),
        "add_event" => memory::add_event(&text("title"), &text("day")),
        "finish_event" => Ok(memory::finish_event(&text("title"))),
        "forget" => Ok(memory::forget(&text("text"))),
        "play_video" => youtube::play(&text("query"), &text("latest_channel")),
        "next_episode" => youtube::next_episode(&text("channel"), &text("keyword"), &text("episode")),
        "replay_episode" => youtube::replay_episode(&text("channel"), &text("keyword")),
        other => Err(say!("Alat '{other}' nggak ada.", "There is no tool '{other}'.")),
    }
}

/// `fields` are (name, what it is, required).
fn tool(name: &str, description: &str, fields: &[(&str, &str, bool)]) -> Value {
    let properties: serde_json::Map<String, Value> = fields
        .iter()
        .map(|(name, about, _)| (name.to_string(), json!({"type": "string", "description": about})))
        .collect();
    let required: Vec<&str> = fields.iter().filter(|field| field.2).map(|field| field.0).collect();
    json!({"name": name, "description": description,
           "inputSchema": {"type": "object", "properties": properties, "required": required}})
}

/// What the model is offered, with the user's own lists filled in.
pub fn tools() -> Vec<Value> {
    let mut media = tool(
        "media",
        "Controls the song or video that is playing, and the laptop's volume. play_pause pauses or continues. volume_up/volume_down change it by percent ('turn it down 50%' = volume_down 50). volume_set sets it to that number ('volume to 50%' = volume_set 50). fullscreen puts a YouTube video on the whole screen, or back. Also only for YouTube: forward/backward (seconds), subtitle, faster, slower, next_video.",
        &[("action", "What to do", true)],
    );
    let fields = &mut media["inputSchema"]["properties"];
    fields["action"]["enum"] = json!([
        "play_pause",
        "next",
        "previous",
        "volume_up",
        "volume_down",
        "mute",
        "volume_set",
        "fullscreen",
        "forward",
        "backward",
        "subtitle",
        "faster",
        "slower",
        "next_video"
    ]);
    fields["seconds"] = json!({"type": "integer", "description": "For forward/backward."});
    fields["percent"] = json!({"type": "integer", "description": "0-100, only if a number was said."});
    let mut timer = tool(
        "set_timer",
        "A timer or reminder. action: remind (makes a sound), pause (pauses the video later), sleep (the laptop goes to sleep; also for 'turn the laptop off later'). Give minutes OR at.",
        &[
            ("action", "The kind", true),
            ("label", "What to remind of", false),
            ("minutes", "In how many minutes", false),
            ("at", "HH:MM or YYYY-MM-DD HH:MM", false),
        ],
    );
    timer["inputSchema"]["properties"]["action"]["enum"] = json!(["remind", "pause", "sleep"]);
    let mut window = tool(
        "window",
        "Arranges the window of an app that is open: minimize (hide), maximize, restore (back to its normal size), front (bring forward). Works for Lilo's own window too. DON'T click minimize or maximize buttons with act.",
        &[
            ("action", "What to do", true),
            ("name", "The app's name; empty = the one in front, 'all' = all windows", false),
        ],
    );
    window["inputSchema"]["properties"]["action"]["enum"] = json!(["minimize", "maximize", "restore", "front"]);
    let mut list = vec![
        tool(
            "open_app",
            "Opens any app or game installed on the laptop, by its name, such as Steam, WhatsApp, VALORANT, Task Manager. Always try this first for 'open <name of an app>'; use the web version only if asked for the web or if the app isn't found.",
            &[("name", "The app's name", true)],
        ),
        tool("open_website", "Opens a web address.", &[("url", "For example https://www.youtube.com", true)]),
        tool(
            "youtube_search",
            "Shows YouTube search results. These are only the RESULTS: look at the screen, choose, and click the video. If YouTube is already open, better use its page with act.",
            &[("query", "What to search for", true)],
        ),
        tool("google_search", "Searches for something on Google.", &[("query", "What to search for", true)]),
        tool(
            "spotify_search",
            "Searches for a song, artist or playlist in Spotify. It opens Spotify by itself, so don't call open_app too.",
            &[("query", "What to search for", true)],
        ),
        media,
        timer,
        tool("cancel_timer", "Cancels a timer; an empty label means all.", &[("label", "Label", false)]),
        tool(
            "close_window",
            "Closes an app (give its name), or 'tab' for a browser tab.",
            &[("name", "The app's name, or tab", true)],
        ),
        window,
        tool(
            "remember",
            "Stores one fact or preference the user asked you to remember.",
            &[("fact", "A short sentence, in the user's language", true)],
        ),
        tool(
            "add_event",
            "Writes down an appointment, exam, assignment or plan on a certain day. One call for each.",
            &[("title", "What is planned", true), ("day", "The date, YYYY-MM-DD", true)],
        ),
        tool(
            "finish_event",
            "Marks a plan as finished, when the user says it is.",
            &[("title", "What was planned", true)],
        ),
        tool(
            "forget",
            "Removes something from memory when the user asks you to forget it.",
            &[("text", "The keywords", true)],
        ),
        tool(
            "play_video",
            "Plays a YouTube video right away WITHOUT looking at the choices. ONLY when the user names a clear title or channel. If they want you to find or choose one, search on the YouTube page, look at the screen, and click the best match.",
            &[
                ("query", "The title or subject they asked for", false),
                ("latest_channel", "The channel's name, ONLY when they want its newest video", false),
            ],
        ),
        tool(
            "next_episode",
            "Opens the next episode of a series on a YouTube channel; Lilo remembers where they were. Take the series and channel from what was said or the recent conversation, not just any old series.",
            &[
                ("channel", "The channel's name", true),
                ("keyword", "The series, for example GTA 6", true),
                ("episode", "The episode number, ONLY if the user said it", false),
            ],
        ),
        tool(
            "replay_episode",
            "Opens the last episode again (they fell asleep, or want to see it again).",
            &[("channel", "The channel's name", true), ("keyword", "The series", true)],
        ),
    ];
    let mut own = |kind: &str, name: &str, about: &str| {
        let names: Vec<String> = store::enabled(kind).into_iter().map(|entry| entry.0).collect();
        if !names.is_empty() {
            let mut entry = tool(name, about, &[("name", "Choose one", true)]);
            entry["inputSchema"]["properties"]["name"]["enum"] = json!(names);
            list.push(entry);
        }
        !names.is_empty()
    };
    own(
        "shortcuts",
        "open_shortcut",
        "Opens one of the user's own sites. Prefer this over searching on Google. A site that is already open is only brought forward, on the page it was.",
    );
    own(
        "playlists",
        "spotify_playlist",
        "Opens one of the user's playlists. It opens Spotify by itself, so don't call open_app too.",
    );
    if own("folders", "open_folder", "Opens a folder on the laptop.") {
        list.push(tool(
            "open_file",
            "Finds and opens a file (PDF, document, picture, video) in the user's folders.",
            &[("name", "Words from its name, for example 'pdf machine learning chapter 3'", true)],
        ));
    }
    list
}

const NUMBERS: [&str; 11] =
    ["satu", "dua", "tiga", "empat", "lima", "enam", "tujuh", "delapan", "sembilan", "sepuluh", "sebelas"];

/// "one" to "nineteen", and then the tens.
const ENGLISH: [&str; 19] = [
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
];
const TENS: [&str; 8] = ["twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];

/// "25", "lima", "dua puluh lima", "lima belas" or "twenty five".
fn spoken_number(text: &str) -> Option<u32> {
    if let Ok(number) = text.parse() {
        return Some(number);
    }
    let one = |word: &str| NUMBERS.iter().position(|n| *n == word).map(|at| at as u32 + 1);
    let small = |word: &str| ENGLISH.iter().position(|n| *n == word).map(|at| at as u32 + 1);
    let ten = |word: &str| TENS.iter().position(|n| *n == word).map(|at| (at as u32 + 2) * 10);
    match text.split_whitespace().collect::<Vec<_>>()[..] {
        ["a" | "an"] => Some(1),
        [word] => one(word).or_else(|| small(word)).or_else(|| ten(word)),
        [word, "belas"] => Some(one(word)? + 10),
        [tens, "puluh"] => Some(one(tens)? * 10),
        [tens, "puluh", word] => Some(one(tens)? * 10 + one(word)?),
        [tens, word] => Some(ten(tens)? + small(word).filter(|n| *n < 10)?),
        _ => None,
    }
}

fn quick_timer(phrase: &str) -> Option<Answer> {
    static ASKS: LazyLock<[Regex; 4]> = LazyLock::new(|| {
        let amount = r"(\d+|\w+ puluh(?: \w+)?|\w+ belas|\w+) (menit|jam)";
        let number = r"(\d+|an?|\w+(?: (?:one|two|three|four|five|six|seven|eight|nine))?) (minute|hour)s?";
        [
            pattern(&format!(r"^remind me in {number}(?: (?:to |about |that )?(.+))?$")),
            pattern(&format!(
                r"^(?:set |start )?(?:an? |the )?(?:timer|alarm) (?:for |of )?{number}(?: (?:to |for )?(.+))?$"
            )),
            pattern(&format!(
                r"^(?:ingetin|ingatin|ingatkan)(?: (?:gue|gua|gw|aku|saya))? {amount} lagi(?: (?:harus |buat |untuk )?(.+))?$"
            )),
            pattern(&format!(
                r"^(?:pasang |bikin |bikinin |buat |buatin )?(?:timer|alarm) {amount}(?: lagi)?(?: (?:buat |untuk )?(.+))?$"
            )),
        ]
    });
    let found = ASKS.iter().find_map(|ask| ask.captures(phrase))?;
    let minutes = spoken_number(&found[1])? * if matches!(&found[2], "jam" | "hour") { 60 } else { 1 };
    let label = found.get(3).map_or("", |label| label.as_str());
    (minutes > 0 && minutes <= 24 * 60).then(|| timer::set(label, Some(minutes.into()), "", "remind"))
}

/// Words that show "buka ..." isn't naming a program, site or folder.
const NOT_A_NAME: &[&str] = &[
    "episode", "lagu", "video", "playlist", "file", "tab", "terus", "dan", "lalu", "sama", "di", "yang", "pdf", "song",
    "and", "then", "in", "on", "with", "a", "new",
];

fn quick_open(phrase: &str) -> Option<Answer> {
    static ASK: LazyLock<Regex> = LazyLock::new(|| {
        pattern(r"^(?:buka|bukain|open|launch|start) (?:(?:up|the|my) )?(?:(folder|pdf|file) )?(.+)$")
    });
    let found = ASK.captures(phrase)?;
    let (kind, name) = (found.get(1).map_or("", |kind| kind.as_str()), &found[2]);
    let words: Vec<&str> = name.split_whitespace().collect();
    if kind == "pdf" || kind == "file" {
        let (query, folders) = (format!("{kind} {name}"), folders());
        let there = !words.contains(&"terus") && !files::find(&query, &folders).is_empty();
        return there.then(|| files::open(&query, &folders));
    }
    if words.len() > 3 || words.iter().any(|word| NOT_A_NAME.contains(word)) {
        return None;
    }
    let listed = |kind: &str| store::enabled(kind).iter().any(|entry| entry.0 == name);
    if kind == "folder" {
        return listed("folders").then(|| open_folder(name));
    }
    if listed("shortcuts") {
        return Some(open_shortcut(name));
    }
    open_app(name).ok().map(Ok)
}

/// These need the conversation, or a choice by the model.
const VAGUE: &[&str] = &[
    "tadi",
    "itu",
    "ini",
    "selanjutnya",
    "berikutnya",
    "sebelumnya",
    "lain",
    "episode",
    "apa",
    "terserah",
    "bebas",
    "lucu",
    "bagus",
    "seru",
    "laptop",
    "file",
];

fn quick_video(phrase: &str) -> Option<Answer> {
    static NEXT: LazyLock<Regex> = LazyLock::new(|| {
        pattern(
            r"^(?:(?:buka|lanjut|lanjutin|putar|puter|play) )?(?:ke )?(?:episode(?:nya)? (?:selanjutnya|berikutnya)|next episode(?:nya)?)$",
        )
    });
    static ENTER: LazyLock<Regex> = LazyLock::new(|| {
        pattern(
            r"^(?:bisa )?(?:masuk|masukin|buka|bukain|klik|nonton)(?: ke)? video(?:nya)?(?: (?:yang )?(?:pertama|paling atas|teratas))?(?: (?:bisa|ga|gak|nggak|tadi|itu|langsung))*$",
        )
    });
    static PLAY: LazyLock<Regex> = LazyLock::new(|| {
        pattern(
            r"^(?:buka|bukain|nonton|tonton|tontonin|puter|puterin|putar) video(?:nya)? (?:yang )?(.+?)(?: lah| deh| dong)?$",
        )
    });
    static NEWEST: LazyLock<Regex> = LazyLock::new(|| pattern(r"^(.+?) (?:yang )?(?:paling )?(?:terbaru|baru)$"));
    if NEXT.is_match(phrase) {
        return Some(youtube::continue_watching());
    }
    if ENTER.is_match(phrase) {
        return youtube::play_searched();
    }
    let found = PLAY.captures(phrase)?;
    let name = &found[1];
    if asks_for_several(phrase) || name.split_whitespace().any(|word| VAGUE.contains(&word)) {
        return None;
    }
    let result = match NEWEST.captures(name) {
        Some(channel) => youtube::play("", &channel[1]),
        None => {
            let words: Vec<&str> = name.split_whitespace().filter(|word| *word != "yang").collect();
            youtube::play(&words.join(" "), "")
        }
    };
    result.ok().filter(|text| !text.starts_with("Nggak nemu") && !text.starts_with("Found no")).map(Ok)
}

/// Does a short, clear command at once; `None` means the model has to.
pub fn quick(text: &str) -> Option<Answer> {
    static FULL: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)\b(full ?screen|layar penuh)"));
    static KEYS: LazyLock<Vec<(Regex, &str)>> = LazyLock::new(|| {
        [
            (r"^(?:maju|majuin)(?: video(?:nya)?)?(?: (\d+) detik)?$", "forward"),
            (r"^(?:mundur|mundurin)(?: video(?:nya)?)?(?: (\d+) detik)?$", "backward"),
            (r"^(?:nyalain |matiin )?subtitle(?:nya)?$", "subtitle"),
            (r"^(?:skip|go|jump) (?:ahead|forward)(?: (\d+) seconds?)?$", "forward"),
            (r"^(?:go|jump|skip) back(?: (\d+) seconds?)?$", "backward"),
            (r"^(?:turn (?:on|off) (?:the )?)?(?:subtitles?|captions?)(?: (?:on|off))?$", "subtitle"),
            (r"^(?:next|skip (?:this|the)) video$", "next_video"),
            (r"^percepat(?: video(?:nya)?)?$", "faster"),
            (r"^perlambat(?: video(?:nya)?)?$", "slower"),
            (r"^(?:skip video|video selanjutnya|video berikutnya)$", "next_video"),
        ]
        .map(|(text, action)| (pattern(text), action))
        .into()
    });
    static ARRANGE: LazyLock<Regex> = LazyLock::new(|| {
        pattern(
            r"^(minimi[sz]e|minimais|minimalkan|minimalin|maximi[sz]e|maksimalkan)(?: (?:app|aplikasi|jendela|the|my|window))?( [\w ]{2,30})?$",
        )
    });
    static CLOSE: LazyLock<Regex> = LazyLock::new(|| pattern(r"^(?:tutup|close) (?:(?:the|my) )?(.{3,30})$"));
    if FULL.is_match(text) && text.split_whitespace().count() <= 6 {
        return Some(youtube_key("fullscreen", None));
    }
    let phrase = chat::said(text);
    if let Some(done) = quick_timer(&phrase).or_else(|| quick_video(&phrase)).or_else(|| quick_open(&phrase)) {
        return Some(done);
    }
    for (ask, action) in KEYS.iter() {
        if let Some(found) = ask.captures(&phrase) {
            let seconds = found.get(1).and_then(|seconds| seconds.as_str().parse().ok());
            return Some(youtube_key(action, seconds));
        }
    }
    if let Some(found) = ARRANGE.captures(&phrase) {
        // "Lilo" is dropped from the phrase, so its own window is left to the model.
        if chat::names_lilo_later(text) {
            return None;
        }
        let action = if found[1].starts_with("mini") { "minimize" } else { "maximize" };
        let name = found.get(2).map_or("", |name| name.as_str().trim());
        let name = name.strip_suffix("nya").unwrap_or(name).trim();
        return arrange_window(action, name).ok().map(Ok);
    }
    let name = CLOSE.captures(&phrase)?[1].to_string();
    (matches!(name.as_str(), "tab" | "tab ini" | "this tab" | "the tab") || !files::matching(&name).is_empty())
        .then(|| close_window(&name))
}

pub fn snippets() -> store::Pairs {
    let mut list: store::Pairs = store::load("snippets.json");
    list.retain(|(phrase, action)| !phrase.trim().is_empty() && !action.trim().is_empty());
    list
}

/// Whether there may be more to do after the first action worked. Only Indonesian
/// and English can be judged here; anything else is left to the model.
pub fn may_need_more(text: &str) -> bool {
    !matches!(store::settings().language.as_str(), "id" | "en") || asks_for_several(text)
}

fn asks_for_several(text: &str) -> bool {
    static NAME: LazyLock<Regex> =
        LazyLock::new(|| pattern(r"(?i)^\W*(?:(?:halo|hai|hei|hey|hi|hello|oke|okay|ok)\W+)?lilo\b\W*"));
    static SEVERAL: LazyLock<Regex> = LazyLock::new(|| {
        pattern(
            r"(?i)\b(dan|terus|trus|lalu|sama|plus|sekalian|abis|habis|kemudian|and|then|also|after)\b|[,.;!?]\s+\w",
        )
    });
    static COMMANDS: LazyLock<Regex> = LazyLock::new(|| {
        pattern(
            r"(?i)\b(?:buka|bukain|nonton|cari|cariin|puter|puterin|putar|setel|tutup|pasang|ingetin|ingatkan|catat|catet|hapus|pause|naikin|kecilin|gedein|matiin|nyalain|tidurin|volume|timer|open|close|play|find|search|remind|write|delete|turn|set)",
        )
    });
    let request = NAME.replace(text, "").to_lowercase();
    SEVERAL.is_match(&request)
        || COMMANDS.find_iter(&request).count() > 1
        || snippets().iter().any(|(phrase, _)| request.contains(&phrase.to_lowercase()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spoken_numbers() {
        for (text, number) in [("25", 25), ("lima", 5), ("dua puluh lima", 25), ("lima belas", 15), ("tiga puluh", 30)]
        {
            assert_eq!(spoken_number(text), Some(number), "{text}");
        }
        assert_eq!(spoken_number("beberapa"), None);
        for (text, number) in [("a", 1), ("seven", 7), ("fifteen", 15), ("twenty", 20), ("twenty five", 25)] {
            assert_eq!(spoken_number(text), Some(number), "{text}");
        }
        assert_eq!(spoken_number("some"), None);
    }

    #[test]
    fn several_things_at_once_are_left_to_the_model() {
        for one in ["Lilo, open Chrome", "remind me in five minutes"] {
            assert!(!asks_for_several(one), "{one}");
        }
        for more in
            ["open YouTube and play some jazz", "Okay Lilo, close this then open Word", "buka Chrome terus cari resep"]
        {
            assert!(asks_for_several(more), "{more}");
        }
    }

    #[test]
    fn unclear_commands_are_left_to_the_model() {
        for said in [
            "buka youtube terus cari lagu",
            "buka video yang tadi",
            "buka video lucu",
            "tutup mata gue bentar ya nanti",
        ] {
            assert!(quick(said).is_none(), "{said}");
        }
        assert!(may_need_more("Lilo, buka Spotify terus puterin lagu"));
        assert!(!may_need_more("Lilo, volume 60"));
    }

    #[test]
    fn only_web_addresses_are_opened() {
        for bad in ["file:///c:/x.exe", "javascript:x", "https://", "calc.exe", "https://a b"] {
            assert!(open_website(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn every_offered_tool_exists() {
        for tool in tools() {
            let name = tool["name"].as_str().unwrap();
            // An unknown name is the only thing that gives this message.
            if ["set_timer", "add_event", "play_video"].contains(&name) {
                assert!(!run(name, &json!({"action": "x"})).unwrap_err().contains("nggak ada"));
            }
        }
        assert!(run("press", &json!({})).unwrap_err().contains("nggak ada"));
    }
}
