//! What Lilo remembers: facts, plans, the user's calendar and the series being
//! watched. All of it is given to the model as data, never as instructions.

use std::collections::BTreeSet;

use chrono::{DateTime, Datelike, Days, Local, NaiveDate, NaiveDateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::lang::{indonesian, say};
use crate::{store, tools::youtube};

const FILE: &str = "memory.json";
const CACHE: &str = "calendar_cache.json";
const CACHE_SECONDS: f64 = 15.0 * 60.0;
const PAST: u64 = 14;
const NEXT: u64 = 30;
/// Seconds during which something on YouTube still counts as "this one".
const RECENT: f64 = 3.0 * 3600.0;
/// The day of the week, for the user.
fn weekday(day: NaiveDate) -> &'static str {
    const ID: [&str; 7] = ["Senin", "Selasa", "Rabu", "Kamis", "Jumat", "Sabtu", "Minggu"];
    const EN: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
    let days = if indonesian() { ID } else { EN };
    days[day.weekday().num_days_from_monday() as usize]
}

#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub struct Event {
    pub title: String,
    pub date: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub time: String,
}

impl Event {
    fn key(&self) -> String {
        format!("{}|{}", self.date, self.title)
    }
    fn day(&self) -> NaiveDate {
        self.date.parse().unwrap_or_default()
    }
}

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct Search {
    pub query: String,
    pub at: f64,
}

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct Memory {
    pub facts: Vec<String>,
    pub events: Vec<Event>,
    pub done: Vec<String>,
    /// "gta 6 dari lutfi" → the last episode opened, the newest at the end.
    pub series: serde_json::Map<String, serde_json::Value>,
    pub watching: Option<youtube::Video>,
    pub searched: Option<Search>,
}

pub fn load() -> Memory {
    store::load(FILE)
}

pub fn change<R>(edit: impl FnOnce(&mut Memory) -> R) -> R {
    store::change(FILE, edit)
}

impl Memory {
    pub fn recent_video(&self) -> Option<youtube::Video> {
        self.watching.clone().filter(|video| crate::tools::timer::now() - video.at < RECENT)
    }
    pub fn recent_search(&self) -> Option<Search> {
        self.searched.clone().filter(|search| crate::tools::timer::now() - search.at < RECENT)
    }
}

/// The words of a text, once each.
pub fn words(text: &str) -> BTreeSet<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|word| !word.is_empty())
        .map(String::from)
        .collect()
}

fn tidy(text: &str, length: usize) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(length).collect()
}

fn today() -> NaiveDate {
    Local::now().date_naive()
}

fn label(day: NaiveDate) -> String {
    let name = format!("{} {day}", weekday(day));
    match (day - today()).num_days() {
        -1 => say!("kemarin, {name}", "yesterday, {name}"),
        0 => say!("hari ini, {name}", "today, {name}"),
        1 => say!("besok, {name}", "tomorrow, {name}"),
        2 => say!("lusa, {name}", "in two days, {name}"),
        _ => name,
    }
}

pub fn remember(fact: &str) -> String {
    let fact = tidy(fact, 200);
    change(|memory| {
        if !fact.is_empty() && !memory.facts.contains(&fact) {
            memory.facts.push(fact.clone());
            let extra = memory.facts.len().saturating_sub(100);
            memory.facts.drain(..extra);
        }
    });
    say!("Diingat: {fact}", "I'll remember: {fact}")
}

pub fn add_event(title: &str, day: &str) -> Result<String, String> {
    let day: NaiveDate =
        day.trim().parse().map_err(|_| say!("Tanggalnya harus YYYY-MM-DD.", "The date has to be YYYY-MM-DD."))?;
    let event = Event { title: tidy(title, 120), date: day.to_string(), time: String::new() };
    let title = event.title.clone();
    change(|memory| {
        if !memory.events.contains(&event) {
            memory.events.push(event);
        }
    });
    Ok(say!("Dicatat: {title} ({}).", "Written down: {title} ({}).", label(day)))
}

pub fn finish_event(title: &str) -> String {
    let wanted = words(title);
    let events = all_events(&load());
    change(|memory| {
        let open = |event: &&Event| !memory.done.contains(&event.key());
        let best = events
            .iter()
            .filter(open)
            .map(|event| (wanted.intersection(&words(&event.title)).count(), event))
            .filter(|(same, _)| *same > 0)
            .min_by_key(|(same, event)| {
                (std::cmp::Reverse(*same), (event.day() - today()).num_days().abs(), event.date.clone())
            });
        let Some((_, event)) = best else {
            return say!("Nggak nemu kegiatan '{title}' yang belum selesai.", "There is no unfinished plan '{title}'.");
        };
        memory.done.push(event.key());
        let extra = memory.done.len().saturating_sub(300);
        memory.done.drain(..extra);
        let next = events
            .iter()
            .filter(|event| event.day() >= today() && !memory.done.contains(&event.key()))
            .min_by(|a, b| a.date.cmp(&b.date));
        let after =
            next.map_or(String::new(), |e| say!(" Berikutnya: {} ({}).", " Next: {} ({}).", e.title, label(e.day())));
        say!("{} ditandai selesai.{after}", "{} is marked as finished.{after}", event.title)
    })
}

/// Removes notes, plans and series that contain every word that was said.
pub fn forget(text: &str) -> String {
    let wanted = words(text);
    if wanted.is_empty() {
        return say!("Mau lupain apa?", "What should I forget?");
    }
    let gone = change(|memory| {
        let count = |m: &Memory| m.facts.len() + m.events.len() + m.series.len();
        let before = count(memory);
        memory.facts.retain(|fact| !wanted.is_subset(&words(fact)));
        memory.events.retain(|event| !wanted.is_subset(&words(&event.title)));
        memory.series.retain(|name, _| !wanted.is_subset(&words(name)));
        before - count(memory)
    });
    if gone == 0 {
        say!("Nggak ada ingatan soal '{text}'.", "There is nothing about '{text}' to forget.")
    } else {
        say!("{gone} ingatan soal '{text}' dihapus.", "Forgot {gone} about '{text}'.")
    }
}

/// What the Memory page shows.
#[derive(Serialize)]
pub struct Shown {
    pub facts: Vec<String>,
    pub events: Vec<ShownEvent>,
    /// Name of a series, and the episode that was opened last.
    pub series: Vec<(String, String)>,
}

#[derive(Serialize)]
pub struct ShownEvent {
    pub key: String,
    #[serde(flatten)]
    pub event: Event,
    pub done: bool,
    /// Lilo wrote it down; the others come from the user's calendar.
    pub own: bool,
}

pub fn shown() -> Shown {
    let memory = load();
    let (first, last) = (today() - Days::new(PAST), today() + Days::new(365));
    let mut events: Vec<ShownEvent> = all_events(&memory)
        .into_iter()
        .filter(|event| (first..=last).contains(&event.day()))
        .map(|event| ShownEvent {
            key: event.key(),
            done: memory.done.contains(&event.key()),
            own: memory.events.contains(&event),
            event,
        })
        .collect();
    events.sort_by(|a, b| (&a.event.date, &a.event.time).cmp(&(&b.event.date, &b.event.time)));
    let title = |video: &serde_json::Value| video["title"].as_str().unwrap_or_default().to_string();
    let series = memory.series.iter().map(|(name, video)| (name.clone(), title(video))).collect();
    Shown { facts: memory.facts, events, series }
}

/// Removes exactly one thing: a "fact", "event" or "series".
pub fn remove(kind: &str, key: &str) {
    change(|memory| match kind {
        "fact" => memory.facts.retain(|fact| fact != key),
        "event" => {
            memory.events.retain(|event| event.key() != key);
            memory.done.retain(|done| done != key);
        }
        "series" => memory.series.retain(|name, _| name != key),
        _ => {}
    });
}

pub fn mark(key: &str, done: bool) {
    change(|memory| {
        memory.done.retain(|other| other != key);
        if done {
            memory.done.push(key.into());
        }
    });
}

/// Date and "HH:MM" (or nothing) of a calendar stamp. UTC becomes local time.
fn moment(value: &str) -> Option<(NaiveDate, String)> {
    if !value.contains('T') {
        return Some((NaiveDate::parse_from_str(value.get(..8)?, "%Y%m%d").ok()?, String::new()));
    }
    let stamp = NaiveDateTime::parse_from_str(value.get(..15)?, "%Y%m%dT%H%M%S").ok()?;
    let stamp = if value.ends_with('Z') {
        DateTime::<Utc>::from_naive_utc_and_offset(stamp, Utc).with_timezone(&Local).naive_local()
    } else {
        stamp
    };
    Some((stamp.date(), stamp.format("%H:%M").to_string()))
}

/// The days it happens between `first` and `last`, for daily and weekly rules.
fn repeats(start: NaiveDate, rule: &str, first: NaiveDate, last: NaiveDate) -> Vec<NaiveDate> {
    let part = |name: &str| rule.split(';').find_map(|p| p.strip_prefix(name)?.strip_prefix('='));
    let weekly = match part("FREQ") {
        Some("DAILY") => false,
        Some("WEEKLY") => true,
        _ => return if (first..=last).contains(&start) { vec![start] } else { Vec::new() },
    };
    let interval: i64 = part("INTERVAL").and_then(|v| v.parse().ok()).unwrap_or(1).max(1);
    let until = part("UNTIL").and_then(|v| moment(v.get(..8)?)).map_or(last, |m| m.0.min(last));
    let count: usize = part("COUNT").and_then(|v| v.parse().ok()).unwrap_or(usize::MAX);
    let codes = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];
    let mut weekdays: Vec<u32> = part("BYDAY")
        .unwrap_or_default()
        .split(',')
        .filter_map(|day| codes.iter().position(|code| day.ends_with(code)).map(|at| at as u32))
        .collect();
    let monday = |day: NaiveDate| day.weekday().num_days_from_monday();
    if weekdays.is_empty() {
        weekdays.push(monday(start));
    }
    let week = |day: NaiveDate| day - Days::new(monday(day).into());
    start
        .iter_days()
        .take_while(|day| *day <= until)
        .filter(|&day| {
            if weekly {
                weekdays.contains(&monday(day)) && (week(day) - week(start)).num_days() / 7 % interval == 0
            } else {
                (day - start).num_days() % interval == 0
            }
        })
        .take(count)
        .filter(|day| *day >= first)
        .collect()
}

fn parse_calendar(text: &str, first: NaiveDate, last: NaiveDate) -> Vec<Event> {
    let text = text.replace("\r\n", "\n").replace("\n ", "").replace("\n\t", "");
    let mut events = Vec::new();
    let mut current: Option<Vec<(&str, &str)>> = None;
    for line in text.lines() {
        match (line, &mut current) {
            ("BEGIN:VEVENT", _) => current = Some(Vec::new()),
            ("END:VEVENT", Some(fields)) => {
                let get = |name: &str| fields.iter().find(|f| f.0 == name).map_or("", |f| f.1);
                if let (Some((start, time)), true) = (moment(get("DTSTART")), get("STATUS") != "CANCELLED") {
                    let title = get("SUMMARY").replace("\\,", ",").replace("\\n", " ").replace("\\;", ";");
                    let title = tidy(&title, 120);
                    let skipped: Vec<NaiveDate> = get("EXDATE").split(',').filter_map(|v| Some(moment(v)?.0)).collect();
                    for day in repeats(start, get("RRULE"), first, last) {
                        if !title.is_empty() && !skipped.contains(&day) {
                            events.push(Event { title: title.clone(), date: day.to_string(), time: time.clone() });
                        }
                    }
                }
                current = None;
            }
            (_, Some(fields)) => {
                if let Some((head, value)) = line.split_once(':') {
                    fields.push((head.split(';').next().unwrap_or(head), value));
                }
            }
            _ => {}
        }
    }
    events
}

fn calendar() -> Vec<Event> {
    #[derive(Serialize, Deserialize, Default)]
    #[serde(default)]
    struct Cached {
        at: f64,
        events: Vec<Event>,
    }
    let Some(url) = store::secret("CALENDAR_URL") else {
        return Vec::new();
    };
    let cached: Cached = store::load(CACHE);
    if crate::tools::timer::now() - cached.at < CACHE_SECONDS {
        return cached.events;
    }
    match youtube::fetch(&url.replacen("webcal://", "https://", 1)) {
        Ok(text) => {
            let events = parse_calendar(&text, today() - Days::new(PAST), today() + Days::new(NEXT));
            store::save(CACHE, &Cached { at: crate::tools::timer::now(), events: events.clone() });
            events
        }
        Err(_) => {
            // The address is a secret, so it isn't logged.
            log::error!("the calendar could not be read");
            cached.events
        }
    }
}

fn all_events(memory: &Memory) -> Vec<Event> {
    let mut found: Vec<Event> = Vec::new();
    for event in memory.events.iter().cloned().chain(calendar()) {
        if !found.iter().any(|other| other.key() == event.key()) {
            found.push(event);
        }
    }
    found
}

pub fn context() -> String {
    let now = Local::now();
    let day = weekday(now.date_naive());
    let mut lines = vec![format!("It is {day}, {}.", now.format("%Y-%m-%d %H:%M"))];
    let memory = load();
    let (first, last) = (today() - Days::new(PAST), today() + Days::new(NEXT));
    let mut shown: Vec<Event> = all_events(&memory).into_iter().filter(|e| (first..=last).contains(&e.day())).collect();
    shown.sort_by(|a, b| (&a.date, &a.time).cmp(&(&b.date, &b.time)));
    if !shown.is_empty() {
        lines.push("The user's schedule:".into());
    }
    for event in shown.iter().take(60) {
        let status = if memory.done.contains(&event.key()) {
            "FINISHED"
        } else if event.day() < today() {
            "past, not marked as finished"
        } else {
            "to come"
        };
        let time = if event.time.is_empty() { String::new() } else { format!(" {}", event.time) };
        lines.push(format!("- {}{time}: {} [{status}]", label(event.day()), event.title));
    }
    if !memory.facts.is_empty() {
        lines.push("Notes about the user:".into());
        let from = memory.facts.len().saturating_sub(40);
        lines.extend(memory.facts[from..].iter().map(|fact| format!("- {fact}")));
    }
    for (name, video) in &memory.series {
        let title = video["title"].as_str().unwrap_or_default();
        lines.push(format!("A series they follow: {name}; opened last: {title}"));
    }
    if let Some(search) = memory.recent_search() {
        lines.push(format!("Last search on YouTube: {}", tidy(&search.query, 100)));
    }
    if let Some(video) = memory.recent_video() {
        let (title, channel) = (tidy(&video.title, 100), tidy(&video.channel, 50));
        lines.push(format!("Last video opened: {title} (channel {channel})"));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_removes_and_marks_exactly_one_thing() {
        remember("Suka kopi");
        remember("Suka kopi susu");
        add_event("Ujian ML", &today().to_string()).unwrap();
        remove("fact", "Suka kopi");
        let find = || shown().events.into_iter().find(|event| event.event.title == "Ujian ML");
        let event = find().unwrap();
        assert!(shown().facts.contains(&"Suka kopi susu".to_string()) && !shown().facts.contains(&"Suka kopi".into()));
        assert!(event.own && !event.done);
        mark(&event.key, true);
        assert!(find().unwrap().done);
        remove("event", &event.key);
        assert!(find().is_none());
    }

    #[test]
    fn a_calendar_with_weekly_classes_is_read() {
        let day = |text: &str| text.parse::<NaiveDate>().unwrap();
        let text = "BEGIN:VEVENT\r\nDTSTART:20261201T080000\r\nRRULE:FREQ=WEEKLY;BYDAY=TU,TH;COUNT=4\r\n\
                    EXDATE:20261203T080000\r\nSUMMARY:Kuliah\\, ML\r\nEND:VEVENT\r\n\
                    BEGIN:VEVENT\r\nDTSTART;VALUE=DATE:20261224\r\nSUMMARY:Lib\r\n ur\r\nEND:VEVENT\r\n\
                    BEGIN:VEVENT\r\nDTSTART:20261205T080000\r\nSTATUS:CANCELLED\r\nSUMMARY:Batal\r\nEND:VEVENT\r\n";
        let events = parse_calendar(text, day("2026-12-01"), day("2026-12-31"));
        let short: Vec<String> = events.iter().map(|e| format!("{} {} {}", e.date, e.time, e.title)).collect();
        assert_eq!(
            short,
            [
                "2026-12-01 08:00 Kuliah, ML",
                "2026-12-08 08:00 Kuliah, ML",
                "2026-12-10 08:00 Kuliah, ML",
                "2026-12-24  Libur"
            ]
        );
    }
}
