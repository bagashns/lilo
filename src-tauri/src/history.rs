//! What was said, newest last, with the recordings behind it.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::store;

const FILE: &str = "history.json";
/// Sentences kept, and how many of the newest keep their recording.
const KEEP: usize = 2000;
const RECORDINGS: usize = 100;

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct Entry {
    /// Milliseconds since 1970, so it also says when.
    pub id: i64,
    pub text: String,
    /// "dictation" or "lilo".
    pub kind: String,
    pub reply: String,
    pub seconds: f64,
    pub saved: bool,
}

pub fn recordings() -> PathBuf {
    let folder = store::path("recordings");
    let _ = std::fs::create_dir_all(&folder);
    folder
}

pub fn recording(id: i64) -> PathBuf {
    recordings().join(format!("{id}.wav"))
}

pub fn load() -> Vec<Entry> {
    store::load(FILE)
}

/// Drops the recordings of entries that are neither recent nor saved.
fn sweep(entries: &[Entry], newest: usize) {
    let keep: Vec<String> = entries
        .iter()
        .enumerate()
        .filter(|(at, entry)| entry.saved || at + newest >= entries.len())
        .map(|(_, entry)| format!("{}.wav", entry.id))
        .collect();
    for file in std::fs::read_dir(recordings()).into_iter().flatten().flatten() {
        if !keep.iter().any(|name| file.file_name() == name.as_str()) {
            let _ = std::fs::remove_file(file.path());
        }
    }
}

pub fn add(text: &str, kind: &str, seconds: f64, wav: &[u8]) -> i64 {
    store::change(FILE, |entries: &mut Vec<Entry>| {
        let now = chrono::Local::now().timestamp_millis();
        let id = entries.last().map_or(now, |last| now.max(last.id + 1));
        entries.push(Entry { id, text: text.into(), kind: kind.into(), seconds, ..Entry::default() });
        // What was typed has no recording.
        if !wav.is_empty() {
            if let Err(e) = std::fs::write(recording(id), wav) {
                log::error!("recording not saved: {e}");
            }
        }
        let extra = entries.len().saturating_sub(KEEP);
        let mut at = 0;
        entries.retain(|entry| {
            at += 1;
            entry.saved || at > extra
        });
        sweep(entries, RECORDINGS);
        id
    })
}

pub fn edit(id: i64, change: impl FnOnce(&mut Entry)) -> bool {
    store::change(FILE, |entries: &mut Vec<Entry>| {
        entries.iter_mut().find(|entry| entry.id == id).map(change).is_some()
    })
}

/// Everything but the saved lines.
pub fn clear() {
    store::change(FILE, |entries: &mut Vec<Entry>| {
        entries.retain(|entry| entry.saved);
        sweep(entries, 0);
    });
}
