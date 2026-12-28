//! How much was dictated per day. Only numbers, never what was said.

use serde::{Deserialize, Serialize};

use crate::store;

const FILE: &str = "stats.json";

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct DayStats {
    /// Local date, "2026-12-12".
    pub date: String,
    pub words: u32,
    pub seconds: f64,
    pub lilo_words: u32,
    pub dictionary_fixes: u32,
    pub manual_fixes: u32,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Stats {
    days: Vec<DayStats>,
}

impl Stats {
    fn today(&mut self) -> &mut DayStats {
        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        if self.days.last().map(|day| &day.date) != Some(&today) {
            self.days.push(DayStats { date: today, ..Default::default() });
        }
        self.days.last_mut().expect("today was just added")
    }
}

/// Counts one thing said. `to_lilo` means it was a command or question;
/// `fixed` holds the words the Dictionary wrote.
pub fn record(text: &str, seconds: f64, to_lilo: bool, fixed: &[String]) {
    let words = text.split_whitespace().count() as u32;
    if words == 0 {
        return;
    }
    store::change(FILE, |stats: &mut Stats| {
        let day = stats.today();
        day.words += words;
        day.seconds += seconds;
        day.dictionary_fixes += fixed.len() as u32;
        if to_lilo {
            day.lilo_words += words;
        }
    });
}

/// Counts a transcript the user corrected by hand.
pub fn record_correction() {
    store::change(FILE, |stats: &mut Stats| stats.today().manual_fixes += 1);
}

pub fn days() -> Vec<DayStats> {
    store::load::<Stats>(FILE).days
}
