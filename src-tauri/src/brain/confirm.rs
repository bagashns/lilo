//! Asking the user before something that can't be taken back.
//!
//! Lilo ends its turn with a question, and only the user's own next words can
//! allow it. Whether they do is decided here, not by the model.

use serde::{Deserialize, Serialize};

use crate::{store, tools::timer};

/// Seconds after which an answer no longer counts.
const FRESH: f64 = 180.0;
const YES: &[&str] = &[
    "ok",
    "oke",
    "okey",
    "okay",
    "iya",
    "ya",
    "yap",
    "yoi",
    "yes",
    "boleh",
    "gas",
    "gaskeun",
    "lanjut",
    "lanjutin",
    "sip",
    "silakan",
    "silahkan",
    "setuju",
    "betul",
    "bener",
    "benar",
    "hapus",
    "hapusin",
    "kirim",
    "kirimin",
    "yeah",
    "yep",
    "yup",
    "sure",
    "confirm",
    "confirmed",
    "absolutely",
    "delete",
    "send",
];
const NO: &[&str] = &[
    "jangan",
    "janganlah",
    "nggak",
    "enggak",
    "gak",
    "ga",
    "ngga",
    "engga",
    "tidak",
    "tak",
    "no",
    "batal",
    "batalin",
    "stop",
    "berhenti",
    "tunggu",
    "bentar",
    "nanti",
    "salah",
    "bukan",
    "kecuali",
    "tapi",
    "not",
    "don",
    "dont",
    "nope",
    "never",
    "cancel",
    "wait",
    "later",
    "wrong",
    "except",
    "but",
    "only",
];
/// A longer sentence is a new request, not an answer.
const LONGEST: usize = 8;

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Question {
    what: String,
    at: f64,
}

fn file() -> String {
    // Tests run side by side, each with its own question.
    if cfg!(test) && std::env::var_os("LILO_EXE").is_none() {
        format!("confirm {:?}.json", std::thread::current().id()).replace(['(', ')'], "")
    } else {
        "confirm.json".into()
    }
}

pub fn ask(what: &str) {
    store::save(&file(), &Question { what: what.chars().take(400).collect(), at: timer::now() });
}

pub fn is_yes(text: &str) -> bool {
    let text = text.to_lowercase();
    let words: Vec<&str> = text.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).collect();
    words.len() <= LONGEST && words.iter().any(|word| YES.contains(word)) && !words.iter().any(|word| NO.contains(word))
}

/// Whether Lilo is waiting for a yes.
pub fn is_open() -> bool {
    let question: Question = store::load(&file());
    !question.what.is_empty() && timer::now() - question.at < FRESH
}

/// What the user just allowed, if this answers an open question with a yes. The
/// question is gone either way.
pub fn answered(text: &str) -> Option<String> {
    let file = store::path(&file());
    if !file.is_file() {
        return None;
    }
    let question: Question = store::load(&self::file());
    let _ = std::fs::remove_file(file);
    (!question.what.is_empty() && timer::now() - question.at < FRESH && is_yes(text)).then_some(question.what)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_clear_yes_counts() {
        for yes in ["Oke, hapus aja.", "iya", "Lilo, oke hapus aja ya udah", "gas", "Boleh."] {
            assert!(is_yes(yes), "{yes}");
        }
        for no in [
            "jangan dihapus",
            "nggak usah",
            "oke tapi yang satu itu jangan",
            "eh bentar",
            "buka YouTube",
            "",
            "oke sekarang bukain gue YouTube terus cariin video lucu yang pendek",
        ] {
            assert!(!is_yes(no), "{no}");
        }
    }

    #[test]
    fn yes_and_no_in_english() {
        for yes in ["Yes", "okay, delete it", "yeah sure", "Yep, send it", "go ahead, okay"] {
            assert!(is_yes(yes), "{yes}");
        }
        for no in [
            "No",
            "don't delete it",
            "not sure",
            "okay but wait",
            "click the right one",
            "yes, except the first",
            "never mind",
        ] {
            assert!(!is_yes(no), "{no}");
        }
    }
}
