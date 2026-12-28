//! Finds and opens any program in the Start menu. Nothing else can be started,
//! so speech never runs as a command.

use std::collections::BTreeMap;
use std::time::Duration;

use serde::Deserialize;

use crate::store;

const CACHE: &str = "apps_cache.json";
/// What people say → the name in the Start menu.
const ALIASES: &[(&str, &str)] = &[
    ("chrome", "google chrome"),
    ("edge", "microsoft edge"),
    ("kalkulator", "calculator"),
    ("pengaturan", "settings"),
    ("setting", "settings"),
    ("vs code", "visual studio code"),
    ("vscode", "visual studio code"),
    ("ppt", "powerpoint"),
    ("explorer", "file explorer"),
    ("file manager", "file explorer"),
    ("kamera", "camera"),
    ("foto", "photos"),
    ("jam", "clock"),
    ("wa", "whatsapp"),
    ("valo", "valorant"),
    // "Claude" almost always sounds like "cloud".
    ("cloud", "claude"),
    ("cloud desktop", "claude"),
    ("cloud app", "claude"),
    ("claude desktop", "claude"),
    ("claude app", "claude"),
];
/// Entries that aren't programs, or that would be bad to open by mistake.
const SKIP: &[&str] =
    &["uninstall", "documentation", "readme", "read me", "website", "faqs", "release notes", "manuals"];

type Apps = BTreeMap<String, String>;

/// "cloud" → "claude".
pub fn alias(name: &str) -> &str {
    ALIASES.iter().find(|alias| alias.0 == name).map_or(name, |alias| alias.1)
}

fn squash(text: &str) -> String {
    text.to_lowercase().chars().filter(char::is_ascii_alphanumeric).collect()
}

fn scan() -> Apps {
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Found {
        name: String,
        #[serde(rename = "AppID")]
        id: String,
    }
    let script = "[Console]::OutputEncoding=[Text.Encoding]::UTF8; ConvertTo-Json -Compress @(Get-StartApps)";
    let output = crate::quiet_command("powershell").args(["-NoProfile", "-Command", script]).output();
    let found: Vec<Found> = output.ok().and_then(|out| serde_json::from_slice(&out.stdout).ok()).unwrap_or_default();
    let apps: Apps = found
        .into_iter()
        .filter(|app| !SKIP.iter().any(|word| app.name.to_lowercase().contains(word)))
        .map(|app| (app.name, app.id))
        .collect();
    if !apps.is_empty() {
        store::save(CACHE, &apps);
    }
    apps
}

fn installed() -> Apps {
    let age = std::fs::metadata(store::path(CACHE)).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
    if age.is_some_and(|age| age < Duration::from_secs(24 * 3600)) {
        let apps: Apps = store::load(CACHE);
        if !apps.is_empty() {
            return apps;
        }
    }
    scan()
}

/// How alike two words are, 0 to 1, from the letters they share in order.
fn alike(a: &str, b: &str) -> f64 {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut row = vec![0usize; b.len() + 1];
    for x in &a {
        let mut corner = 0;
        for (at, y) in b.iter().enumerate() {
            let above = row[at + 1];
            row[at + 1] = if x == y { corner + 1 } else { above.max(row[at]) };
            corner = above;
        }
    }
    2.0 * row[b.len()] as f64 / (a.len() + b.len()).max(1) as f64
}

fn find<'a>(query: &str, apps: &'a Apps) -> Option<(&'a String, &'a String)> {
    let query = query.to_lowercase().replace('_', " ");
    let query = query.trim();
    let query = alias(query);
    let wanted = squash(query);
    if wanted.is_empty() {
        return None;
    }
    if let Some(exact) = apps.iter().find(|(name, _)| squash(name) == wanted) {
        return Some(exact);
    }
    // Every word that was said is in the name: "riot" → "Riot Client".
    let split = |text: &str| -> Vec<String> {
        text.to_lowercase().split(|c: char| !c.is_ascii_alphanumeric()).map(String::from).collect()
    };
    let words: Vec<String> = query.split_whitespace().map(String::from).collect();
    let partial = apps
        .iter()
        .filter(|(name, _)| {
            let have = split(name);
            words.iter().all(|word| have.contains(word))
        })
        .min_by_key(|(name, _)| name.len());
    partial.or_else(|| {
        apps.iter()
            .map(|app| (alike(&wanted, &squash(app.0)), app))
            .filter(|(score, _)| *score >= 0.8)
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, app)| app)
    })
}

/// Opens the program and returns its real name.
pub fn open(query: &str) -> Option<String> {
    let mut apps = installed();
    if find(query, &apps).is_none() {
        apps = scan(); // it may have just been installed
    }
    let (name, id) = find(query, &apps)?;
    crate::quiet_command("explorer.exe").arg(format!(r"shell:AppsFolder\{id}")).spawn().ok()?;
    Some(name.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_matched_the_way_people_say_them() {
        let apps: Apps = ["Google Chrome", "Riot Client", "Spotify", "Claude", "Notepad"]
            .iter()
            .map(|name| (name.to_string(), name.to_string()))
            .collect();
        let found = |query| find(query, &apps).map(|app| app.0.as_str());
        assert_eq!(found("chrome"), Some("Google Chrome"));
        assert_eq!(found("riot"), Some("Riot Client"));
        assert_eq!(found("cloud"), Some("Claude"));
        assert_eq!(found("spotifi"), Some("Spotify"));
        assert_eq!(found("gitar"), None);
    }
}
