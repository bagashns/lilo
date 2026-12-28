//! What to do with a transcript: whom it is for, and the user's own words.

use crate::store::{self, Pairs};

/// "Lilo" and how the speech model tends to mishear it.
const NAMES: &[&str] = &["lilo", "lilu", "lillo", "lilow", "lylo", "liilo"];
/// Words allowed before the name, as in "halo Lilo".
const GREETINGS: &[&str] = &["halo", "hallo", "hai", "hei", "hey", "hi", "oke", "ok", "eh"];

/// Whether the sentence is for Lilo. The name has to come first, so one that
/// only mentions Lilo is still typed.
pub fn calls_lilo(text: &str) -> bool {
    let lowered = text.to_lowercase();
    let mut words = lowered
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .skip_while(|word| GREETINGS.contains(word));
    match words.next() {
        Some("li") => words.next() == Some("lo"),
        Some(word) => NAMES.contains(&word),
        None => false,
    }
}

pub struct Heard {
    pub text: String,
    /// A snippet was used, so the text must stay exactly as written.
    pub expanded: bool,
    /// What the Dictionary wrote.
    pub fixes: Vec<String>,
}

/// Applies the Dictionary and then Snippets. `asked` is set by the key that
/// always goes to Lilo.
pub fn apply(text: &str, asked: bool) -> Heard {
    let digits = write_digits(text);
    let text = digits.as_str();
    let dictionary: Pairs = store::load("dictionary.json");
    let fixes = dictionary
        .iter()
        .filter(|pair| replace_words(text, std::slice::from_ref(*pair)) != text)
        .map(|pair| pair.1.clone())
        .collect();
    let text = replace_words(text, &dictionary);
    match expand_snippet(&text, &store::load::<Pairs>("snippets.json"), asked) {
        Some(expanded) => Heard { text: expanded, expanded: true, fixes },
        None => Heard { text, expanded: false, fixes },
    }
}

/// A number read out digit by digit, like a student or phone number, written as
/// digits. Shorter runs may be plain counting, so they stay words.
pub fn write_digits(text: &str) -> String {
    const LEAST: usize = 5;
    let bare = |word: &str| word.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    let digit = |word: &str| {
        let word = bare(word);
        let names = ["nol", "satu", "dua", "tiga", "empat", "lima", "enam", "tujuh", "delapan", "sembilan"];
        if word == "kosong" {
            return Some('0');
        }
        let at = names.iter().position(|name| *name == word);
        at.and_then(|at| char::from_digit(at as u32, 10))
            .or_else(|| word.chars().next().filter(|c| word.len() == 1 && c.is_ascii_digit()))
    };
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut written: Vec<String> = Vec::new();
    let mut at = 0;
    while at < words.len() {
        let run: String = words[at..].iter().map_while(|word| digit(word)).collect();
        if run.len() < LEAST {
            written.push(words[at].into());
            at += 1;
            continue;
        }
        at += run.len();
        let last = words[at - 1];
        let end = &last[last.trim_end_matches(|c: char| !c.is_alphanumeric()).len()..];
        // "X satu dua ..." is one number that starts with a letter.
        let letter = written.last().map(|word| bare(word)).filter(|w| w.len() == 1 && w.is_ascii());
        let letter = letter.filter(|w| w.chars().all(|c| c.is_ascii_alphabetic()));
        if letter.is_some() {
            written.pop();
        }
        written.push(format!("{}{run}{end}", letter.unwrap_or_default().to_uppercase()));
    }
    written.join(" ")
}

/// Whether the model only repeated the names it was given, which it does when
/// there was nothing to hear.
pub fn is_echo(text: &str, hint: &str) -> bool {
    let (text, hint) = (normalize(text), normalize(hint));
    text.split(' ').count() > 3 && (hint.contains(&text) || text.contains(&hint))
}

/// Names and terms the speech model should recognise.
pub fn hint() -> String {
    let mut words = vec!["Lilo".to_string()];
    for (_, correct) in store::load::<Pairs>("dictionary.json") {
        if !words.contains(&correct) {
            words.push(correct);
        }
    }
    words.join(", ").chars().take(300).collect()
}

/// Tidies what was typed for a new command, or names what is wrong with it.
/// `is_dir` is passed in so the rules can be tested without a disk.
pub fn check_target(kind: &str, target: &str, is_dir: impl Fn(&str) -> bool) -> Result<String, &'static str> {
    // Explorer's "Copy as path" adds quotes.
    let target = target.trim().trim_matches('"').trim();
    let has = |prefix: &str| target.to_lowercase().starts_with(prefix);
    match kind {
        "shortcuts" if target.is_empty() || target.contains(char::is_whitespace) => Err("url"),
        "shortcuts" if has("https://") || has("http://") => Ok(target.to_string()),
        "shortcuts" if target.contains('.') && !target.contains(':') => Ok(format!("https://{target}")),
        "shortcuts" => Err("url"),
        // Folders only, so the list can never be used to run a file.
        "folders" if has("shell:") || is_dir(target) => Ok(target.to_string()),
        "folders" => Err("folder"),
        "playlists" if has("spotify:") || has("https://open.spotify.com/") => Ok(target.to_string()),
        "playlists" => Err("spotify"),
        _ => Err("kind"),
    }
}

/// Lowercase letters and digits only, one space between words.
fn normalize(text: &str) -> String {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}

/// Words people put around a request: "Lilo, coba study mode dong".
const FILLERS: &[&str] =
    &["buka", "bukain", "coba", "tolong", "dong", "ya", "deh", "aktifin", "nyalain", "jalanin", "mulai", "masuk"];

fn without_fillers(said: &str) -> String {
    let mut words: Vec<&str> = said.split(' ').collect();
    while words.first().is_some_and(|word| FILLERS.contains(word)) {
        words.remove(0);
    }
    while words.last().is_some_and(|word| FILLERS.contains(word)) {
        words.pop();
    }
    words.join(" ")
}

/// A snippet replaces the whole utterance, keeping a leading call to Lilo.
/// `asked` is set by the shortcut that always goes to Lilo. A request to Lilo
/// may have small words around the phrase; dictation must match exactly.
fn expand_snippet(text: &str, snippets: &[(String, String)], asked: bool) -> Option<String> {
    let said = normalize(text);
    let (name, rest) = match said.find("lilo ") {
        Some(at) if at == 0 || said[..at].split_whitespace().count() == 1 => ("Lilo, ", &said[at + "lilo ".len()..]),
        _ => ("", said.as_str()),
    };
    let find = |said: &str| snippets.iter().find(|(phrase, _)| !phrase.trim().is_empty() && normalize(phrase) == said);
    find(rest)
        .or_else(|| (asked || !name.is_empty()).then(|| without_fillers(rest)).and_then(|bare| find(&bare)))
        .map(|(_, action)| format!("{name}{action}"))
}

/// Replaces whole words or phrases, ignoring case.
fn replace_words(text: &str, dictionary: &[(String, String)]) -> String {
    let mut chars: Vec<char> = text.chars().collect();
    let lower = |c: char| c.to_lowercase().next().unwrap_or(c);
    for (heard, correct) in dictionary {
        let needle: Vec<char> = heard.trim().chars().map(lower).collect();
        if needle.is_empty() {
            continue;
        }
        let mut at = 0;
        while at + needle.len() <= chars.len() {
            let end = at + needle.len();
            let whole =
                (at == 0 || !chars[at - 1].is_alphanumeric()) && chars.get(end).is_none_or(|c| !c.is_alphanumeric());
            if whole && chars[at..end].iter().map(|&c| lower(c)).eq(needle.iter().copied()) {
                let correct: Vec<char> = correct.chars().collect();
                let length = correct.len();
                chars.splice(at..end, correct);
                at += length.max(1);
            } else {
                at += 1;
            }
        }
    }
    chars.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(items: &[(&str, &str)]) -> Vec<(String, String)> {
        items.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
    }

    #[test]
    fn long_numbers_are_written_as_digits() {
        for (said, written) in [
            ("NIM X satu dua nol tiga empat nol lima enam nol tujuh.", "NIM X1203405607."),
            ("nomornya kosong delapan satu dua, tiga empat ya", "nomornya 081234 ya"),
            ("satu dua tiga, tes", "satu dua tiga, tes"),
            ("gue punya dua kucing", "gue punya dua kucing"),
        ] {
            assert_eq!(write_digits(said), written);
        }
    }

    #[test]
    fn a_repeated_hint_is_noticed() {
        let hint = "Lilo, Nusantara, beranda, enaknya, Coba";
        assert!(is_echo("Lilo, Nusantara, beranda, enaknya, Coba", hint));
        assert!(!is_echo("Lilo, coba buka beranda", hint));
        assert!(!is_echo("Nusantara.", hint));
    }

    #[test]
    fn hears_its_name() {
        for said in ["Lilo, tolong buka YouTube.", "Halo Lilo, apa kabar?", "Oke, Lilu putar", "Li lo buka spotify"] {
            assert!(calls_lilo(said), "{said}");
        }
        for said in ["halo nama gue Bagas", "kemarin gue cerita soal Lilo", "lo di mana", "li ini apa", ""] {
            assert!(!calls_lilo(said), "{said}");
        }
    }

    #[test]
    fn new_commands_are_checked() {
        let none = |_: &str| false;
        assert_eq!(check_target("shortcuts", "github.com/x", none), Ok("https://github.com/x".to_string()));
        assert_eq!(check_target("shortcuts", "file:///c:/x.exe", none), Err("url"));
        assert_eq!(check_target("folders", "C:\\x.exe", none), Err("folder"));
        assert_eq!(check_target("folders", "\"D:\\Kuliah\"", |p| p == "D:\\Kuliah"), Ok("D:\\Kuliah".to_string()));
        assert_eq!(check_target("playlists", "youtube.com", none), Err("spotify"));
    }

    #[test]
    fn dictionary_replaces_whole_words_only() {
        let words = list(&[("spot a fly", "Spotify"), ("i p b", "IPB")]);
        assert_eq!(replace_words("Open Spot a Fly, kelas i p b.", &words), "Open Spotify, kelas IPB.");
        assert_eq!(replace_words("spot a flyer", &words), "spot a flyer");
    }

    #[test]
    fn snippet_replaces_the_whole_utterance() {
        let snippets = list(&[("mode belajar", "buka kelas IPB dan Spotify")]);
        assert_eq!(
            expand_snippet("Lilo, mode belajar.", &snippets, false).as_deref(),
            Some("Lilo, buka kelas IPB dan Spotify")
        );
        assert_eq!(expand_snippet("Mode belajar", &snippets, false).as_deref(), Some("buka kelas IPB dan Spotify"));
        assert_eq!(expand_snippet("gimana mode belajar", &snippets, false), None);
        assert_eq!(
            expand_snippet("Lilo, coba mode belajar dong.", &snippets, false).as_deref(),
            Some("Lilo, buka kelas IPB dan Spotify")
        );
        assert_eq!(expand_snippet("coba mode belajar", &snippets, true).as_deref(), Some("buka kelas IPB dan Spotify"));
        // Dictation is left alone.
        assert_eq!(expand_snippet("coba mode belajar", &snippets, false), None);
    }
}
