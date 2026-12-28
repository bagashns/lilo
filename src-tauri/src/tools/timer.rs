//! Timers, reminders and the sleep timer. The list is a file, because the tools
//! add to it from their own process; the app watches it.

use chrono::{Days, Local, NaiveDateTime, NaiveTime, TimeDelta};
use serde::{Deserialize, Serialize};

use crate::lang::say;
use crate::store;

const FILE: &str = "timers.json";
/// Seconds after which a missed timer is dropped, and after which a reminder
/// nobody answered goes away.
const LATE: f64 = 12.0 * 3600.0;
const RINGING: f64 = 600.0;

#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub struct Timer {
    pub id: i64,
    pub label: String,
    /// "remind", "pause" or "sleep".
    pub action: String,
    pub due: f64,
    pub total: f64,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub ringing: bool,
}

pub fn load() -> Vec<Timer> {
    store::load(FILE)
}

pub fn now() -> f64 {
    Local::now().timestamp_millis() as f64 / 1000.0
}

fn due(minutes: Option<f64>, at: &str, now: NaiveDateTime) -> Result<NaiveDateTime, String> {
    let at = at.trim().replace('T', " ").replace('.', ":");
    if !at.is_empty() {
        let wrong =
            || say!("Jamnya harus HH:MM atau YYYY-MM-DD HH:MM.", "The time has to be HH:MM or YYYY-MM-DD HH:MM.");
        if at.contains(' ') {
            let when = NaiveDateTime::parse_from_str(&at, "%Y-%m-%d %H:%M").map_err(|_| wrong())?;
            return if when > now { Ok(when) } else { Err(say!("Waktunya sudah lewat.", "That time has passed.")) };
        }
        let when = now.date().and_time(NaiveTime::parse_from_str(&at, "%H:%M").map_err(|_| wrong())?);
        return Ok(if when > now { when } else { when + Days::new(1) });
    }
    match minutes {
        Some(minutes) if minutes > 0.0 && minutes <= 24.0 * 60.0 => {
            Ok(now + TimeDelta::milliseconds((minutes * 60_000.0) as i64))
        }
        _ => Err(say!("Berapa menit lagi?", "In how many minutes?")),
    }
}

pub fn set(label: &str, minutes: Option<f64>, at: &str, action: &str) -> Result<String, String> {
    let (name, what) = match action {
        "" | "remind" => (say!("Waktunya habis", "Time is up"), String::new()),
        "pause" => (say!("Pause video", "Pause the video"), say!("Pause otomatis", "Automatic pause")),
        "sleep" => {
            (say!("Laptop tidur", "Laptop sleeps"), say!("Laptop bakal tidur (sleep)", "The laptop goes to sleep"))
        }
        other => return Err(say!("Aksi timer '{other}' nggak dikenal.", "Unknown timer action '{other}'.")),
    };
    let start = Local::now().naive_local();
    let when = due(minutes, at, start)?;
    let label: String = label.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(120).collect();
    let label = if label.is_empty() { name } else { label };
    let total = (when - start).num_milliseconds() as f64 / 1000.0;
    store::change(FILE, |timers: &mut Vec<Timer>| {
        timers.push(Timer {
            id: Local::now().timestamp_millis(),
            label: label.clone(),
            action: if action.is_empty() { "remind".into() } else { action.into() },
            due: now() + total,
            total: total.round(),
            ringing: false,
        });
    });
    let what = if what.is_empty() { say!("Pengingat '{label}'", "Reminder '{label}'") } else { what };
    let day = if when.date() == start.date() { String::new() } else { when.format(" (%d/%m)").to_string() };
    Ok(say!("{what} jam {}{day}.", "{what} at {}{day}.", when.format("%H:%M")))
}

/// An empty label cancels all of them.
pub fn cancel(label: &str) -> String {
    let needle = label.trim().to_lowercase();
    let gone = store::change(FILE, |timers: &mut Vec<Timer>| {
        let before = timers.len();
        timers.retain(|t| !needle.is_empty() && !t.label.to_lowercase().contains(&needle));
        before - timers.len()
    });
    if gone == 0 {
        say!("Nggak ada timer yang cocok.", "There is no such timer.")
    } else {
        say!("{gone} timer dibatalin.", "Cancelled {gone}.")
    }
}

/// What a button on the island does.
pub fn press(id: i64, action: &str) {
    store::change(FILE, |timers: &mut Vec<Timer>| {
        if action == "cancel" {
            timers.retain(|timer| timer.id != id);
        }
        for timer in timers.iter_mut().filter(|timer| timer.id == id) {
            if action == "add" {
                timer.due += 60.0;
                timer.total += 60.0;
            } else if action == "snooze" {
                (timer.due, timer.total, timer.ringing) = (now() + 300.0, 300.0, false);
            }
        }
    });
}

/// Takes the ones that are due. A reminder stays in the list, ringing.
pub fn take_due(now: f64) -> Vec<Timer> {
    if load().is_empty() {
        return Vec::new();
    }
    store::change(FILE, |timers: &mut Vec<Timer>| {
        let mut due = Vec::new();
        timers.retain_mut(|timer| {
            if timer.ringing {
                return now - timer.due <= RINGING;
            }
            if timer.due > now {
                return true;
            }
            if now - timer.due > LATE {
                return false;
            }
            due.push(timer.clone());
            (timer.due, timer.ringing) = (now, true);
            timer.action == "remind"
        });
        due
    })
}

pub fn context() -> String {
    let mut timers = load();
    if timers.is_empty() {
        return String::new();
    }
    timers.sort_by(|a, b| a.due.total_cmp(&b.due));
    let list: Vec<String> = timers
        .iter()
        .take(8)
        .filter_map(|t| {
            let when = chrono::DateTime::from_timestamp(t.due as i64, 0)?.with_timezone(&Local);
            Some(format!("{} at {} ({})", t.label, when.format("%d/%m %H:%M"), t.action))
        })
        .collect();
    format!("Timers running: {}", list.join("; "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_understood() {
        let now = NaiveDateTime::parse_from_str("2026-12-28 10:00", "%Y-%m-%d %H:%M").unwrap();
        let when = |minutes, at| due(minutes, at, now).map(|w| w.format("%d %H:%M").to_string());
        assert_eq!(when(Some(5.0), ""), Ok("28 10:05".into()));
        assert_eq!(when(None, "13.30"), Ok("28 13:30".into()));
        assert_eq!(when(None, "09:00"), Ok("29 09:00".into()));
        assert!(when(None, "2026-12-27 09:00").is_err());
        assert!(when(None, "").is_err());
    }
}
