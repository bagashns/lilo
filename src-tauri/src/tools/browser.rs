//! Opens websites, going on in the tab that already shows them instead of
//! piling up new ones.

use std::thread::sleep;
use std::time::Duration;

use crate::win::{self, input, windows};

pub const BROWSERS: &[&str] = &["chrome", "msedge", "firefox", "brave", "opera", "vivaldi"];

/// "https://www.youtube.com/results?x" → ("youtube", "results?x").
fn parts(url: &str) -> Option<(String, &str)> {
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let mut labels: Vec<&str> = host.split('.').collect();
    labels.pop()?;
    // "co.id" and "ac.id" are two labels long.
    if labels.len() > 1 && labels.last().is_some_and(|label| label.len() <= 3) {
        labels.pop();
    }
    Some((labels.pop()?.to_lowercase(), path))
}

/// Whether a browser window's title says it is showing this site.
fn shows(title: &str, site: &str) -> bool {
    title.split(['-', '|', '·', '—', '–', '•']).any(|part| {
        let part: String = part.chars().filter(|c| c.is_alphanumeric()).collect();
        part.to_lowercase().trim_start_matches(|c: char| c.is_ascii_digit()) == site
    })
}

/// Types the address into the window's current tab.
fn go(window: &windows::Open, url: &str) -> bool {
    input::chord(&[0x11, 0x4C]); // Ctrl+L
    sleep(Duration::from_millis(120));
    if windows::front() != window.window {
        return false;
    }
    input::type_text(url, &|| windows::front() != window.window);
    // Removes what the browser added by itself.
    input::tap(0x2E, 1);
    input::tap(0x0D, 1);
    true
}

pub enum Opened {
    /// The site was already there and is now in front.
    Found,
    SameTab,
    NewTab,
}

pub fn open(url: &str) -> Result<Opened, String> {
    if let Some((site, path)) = parts(url) {
        let already = windows::opened()
            .into_iter()
            .find(|open| BROWSERS.contains(&open.app.as_str()) && shows(&open.title, &site));
        if let Some(window) = already {
            // Another page of a site could throw away something half written, so
            // only searching and watching stay in the tab.
            let stays = matches!(site.as_str(), "youtube" | "google");
            if (path.is_empty() || stays) && windows::focus(window.window) {
                if path.is_empty() {
                    return Ok(Opened::Found);
                }
                if go(&window, url) {
                    return Ok(Opened::SameTab);
                }
            }
        }
    }
    win::open(url)?;
    Ok(Opened::NewTab)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sites_are_recognised_by_title() {
        assert_eq!(parts("https://www.youtube.com/results?q=a"), Some(("youtube".into(), "results?q=a")));
        assert_eq!(parts("https://newlms.ipb.ac.id"), Some(("ipb".into(), "")));
        assert_eq!(parts("https://github.com/"), Some(("github".into(), "")));
        assert!(shows("(3) lagu santai - YouTube - Google Chrome", "youtube"));
        assert!(shows("YouTube - Google Chrome", "youtube"));
        assert!(!shows("Belajar GitHub dari nol - YouTube - Google Chrome", "github"));
        // Every Chrome title ends in the browser's own name.
        assert!(!shows("lagu - YouTube - Google Chrome", "google"));
    }
}
