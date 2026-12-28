//! Opens YouTube videos directly and follows a series from one to the next.

use std::sync::LazyLock;
use std::time::Duration;

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::brain::memory::{self, words, Search};
use crate::lang::say;
use crate::tools::browser;
use crate::win::windows;

#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub struct Video {
    pub title: String,
    pub id: String,
    pub channel: String,
    pub channel_id: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub published: String,
    /// When it was opened, in seconds.
    pub at: f64,
}

fn pattern(text: &str) -> Regex {
    Regex::new(text).expect("the pattern is a constant")
}

pub fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            b' ' => "+".into(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

pub fn fetch(url: &str) -> Result<String, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(8))).build().into();
    agent
        .get(url)
        .header("User-Agent", "Mozilla/5.0 (compatible; lilo/1.0)")
        .header("Accept-Language", "id,en;q=0.8")
        // Skips YouTube's cookie page.
        .header("Cookie", "SOCS=CAI")
        .call()
        .and_then(|reply| reply.into_body().into_with_config().limit(20 << 20).read_to_string())
        .map_err(|e| say!("Internetnya bermasalah: {e}", "There is a problem with the internet: {e}"))
}

fn show(video: &Video) -> Result<(), String> {
    browser::open(&format!("https://www.youtube.com/watch?v={}", video.id)).map(|_| ())
}

/// Opens it and notes it as the one being watched.
fn watch(mut video: Video) -> Result<(), String> {
    video.at = crate::tools::timer::now();
    show(&video)?;
    memory::change(|memory| {
        memory.searched = None; // that search found its video
        memory.watching = Some(video);
    });
    Ok(())
}

pub fn note_search(query: &str) {
    let search = Search { query: query.into(), at: crate::tools::timer::now() };
    memory::change(|memory| memory.searched = Some(search));
}

fn collect(node: &Value, found: &mut Vec<Video>) {
    match node {
        Value::Array(items) => items.iter().for_each(|item| collect(item, found)),
        Value::Object(fields) => {
            let Some(video) = fields.get("videoRenderer") else {
                return fields.values().for_each(|value| collect(value, found));
            };
            let owner = &video["ownerText"]["runs"][0];
            let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
            let title = video["title"]["runs"].as_array().into_iter().flatten().map(|run| text(&run["text"]));
            let video = Video {
                title: title.collect(),
                id: text(&video["videoId"]),
                channel: text(&owner["text"]),
                channel_id: text(&owner["navigationEndpoint"]["browseEndpoint"]["browseId"]),
                ..Video::default()
            };
            if !video.id.is_empty() && !video.channel_id.is_empty() {
                found.push(video);
            }
        }
        _ => {}
    }
}

fn search(query: &str) -> Result<Vec<Video>, String> {
    static DATA: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?s)var ytInitialData = (\{.*?\});</script>"));
    let page = fetch(&format!("https://www.youtube.com/results?search_query={}", encode(query)))?;
    let mut found = Vec::new();
    if let Some(data) = DATA.captures(&page).and_then(|c| serde_json::from_str(&c[1]).ok()) {
        collect(&data, &mut found);
    }
    Ok(found)
}

/// Candidate channel ids: the exact handle first, then the search results.
fn channels(name: &str) -> Result<Vec<String>, String> {
    static OWN: LazyLock<Regex> = LazyLock::new(|| pattern(r#""externalId":"(UC[\w-]{22})""#));
    static LISTED: LazyLock<Regex> = LazyLock::new(|| pattern(r#""channelRenderer":\{"channelId":"(UC[\w-]{22})""#));
    let handle: String =
        name.trim_start_matches('@').chars().filter(|c| c.is_alphanumeric() || "_.-".contains(*c)).collect();
    let mut found: Vec<String> = Vec::new();
    if let Ok(page) = fetch(&format!("https://www.youtube.com/@{}", encode(&handle))) {
        found.extend(OWN.captures(&page).map(|c| c[1].to_string()));
    }
    let url = format!("https://www.youtube.com/results?sp=EgIQAg%253D%253D&search_query={}", encode(name));
    match fetch(&url) {
        Ok(page) => {
            for channel in LISTED.captures_iter(&page).map(|c| c[1].to_string()) {
                if !found.contains(&channel) {
                    found.push(channel);
                }
            }
        }
        Err(e) if found.is_empty() => return Err(e),
        Err(_) => {}
    }
    found.truncate(6);
    Ok(found)
}

fn unescape(text: &str) -> String {
    text.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&")
}

fn parse_feed(feed: &str, channel_id: &str) -> Vec<Video> {
    let mut found: Vec<Video> = feed
        .split("<entry>")
        .skip(1)
        // Shorts aren't episodes, nor what "the newest video" means.
        .filter(|entry| !entry.contains("/shorts/"))
        .map(|entry| {
            let inside = |tag: &str| {
                let from = entry.find(&format!("<{tag}>")).map(|at| at + tag.len() + 2)?;
                let to = entry[from..].find("</")? + from;
                Some(unescape(&entry[from..to]))
            };
            Video {
                title: inside("title").unwrap_or_default(),
                id: inside("yt:videoId").unwrap_or_default(),
                published: inside("published").unwrap_or_default(),
                channel_id: channel_id.into(),
                ..Video::default()
            }
        })
        .collect();
    found.sort_by(|a, b| a.published.cmp(&b.published));
    found
}

/// The channel's latest videos (about 15), oldest first.
fn uploads(channel_id: &str) -> Result<Vec<Video>, String> {
    let feed = fetch(&format!("https://www.youtube.com/feeds/videos.xml?channel_id={channel_id}"))?;
    Ok(parse_feed(&feed, channel_id))
}

/// Straight to the top video, or to a channel's newest one.
pub fn play(query: &str, latest_channel: &str) -> Result<String, String> {
    if !latest_channel.is_empty() {
        // The first candidate can be an empty channel of the same name.
        for id in channels(latest_channel)? {
            if let Some(newest) = uploads(&id).unwrap_or_default().pop() {
                let title = newest.title.clone();
                watch(Video { channel: latest_channel.into(), ..newest })?;
                return Ok(say!("Membuka: {title}", "Opening: {title}"));
            }
        }
        return Ok(say!(
            "Nggak nemu video terbaru dari '{latest_channel}'.",
            "Found no newest video by '{latest_channel}'."
        ));
    }
    if query.trim().is_empty() {
        return Err(say!("Video apa?", "Which video?"));
    }
    let Some(first) = search(query)?.into_iter().next() else {
        return Ok(say!("Nggak nemu video '{query}'.", "Found no video '{query}'."));
    };
    let message = say!("Membuka: {} ({})", "Opening: {} ({})", first.title, first.channel);
    watch(first)?;
    Ok(message)
}

/// The top result of the search that was just made, if there was one.
pub fn play_searched() -> Option<Result<String, String>> {
    memory::load().recent_search().map(|search| play(&search.query, ""))
}

fn number(title: &str) -> Option<u32> {
    static NUMBER: LazyLock<Regex> = LazyLock::new(|| pattern(r"#\s*(\d+)"));
    NUMBER.captures(title)?[1].parse().ok()
}

/// The series in a numbered title: "KABUR! - GTA VI #4" → "GTA VI".
fn keyword_of(title: &str) -> String {
    static BREAK: LazyLock<Regex> = LazyLock::new(|| pattern(r"\s[-–|]\s|[|:]"));
    let head = title.split('#').next().unwrap_or_default();
    BREAK.split(head).last().unwrap_or_default().trim().to_string()
}

fn matches(title: &str, keyword: &str) -> bool {
    static SIX: LazyLock<Regex> = LazyLock::new(|| pattern(r"\bgta\s*(?:vi|6)\b"));
    let plain = |text: &str| words(&SIX.replace_all(&text.to_lowercase(), "gta 6"));
    plain(keyword).is_subset(&plain(title))
}

fn series_name(channel: &str, keyword: &str) -> String {
    format!("{} dari {}", keyword.to_lowercase().trim(), channel.to_lowercase().trim())
}

/// The title of the YouTube page in front, if one is open.
fn on_screen() -> Option<String> {
    static TITLE: LazyLock<Regex> = LazyLock::new(|| pattern(r"^(?:\(\d+\) )?(.+) - YouTube\b"));
    windows::opened().iter().find_map(|open| TITLE.captures(&open.title).map(|c| c[1].to_string()))
}

/// "Next episode" without a name: what is on screen, then what was opened last,
/// then an older series. It asks instead of guessing.
pub fn continue_watching() -> Result<String, String> {
    let memory = memory::load();
    let (mut watching, mut searched) = (memory.recent_video(), memory.recent_search());
    let known: Vec<(String, Video)> = memory
        .series
        .iter()
        .filter_map(|(name, video)| Some((name.clone(), serde_json::from_value(video.clone()).ok()?)))
        .collect();
    let same = |a: &str, b: &str| words(a) == words(b);
    if let Some(screen) = on_screen().filter(|s| !searched.as_ref().is_some_and(|q| same(s, &q.query))) {
        let mut video = watching.iter().chain(known.iter().map(|k| &k.1)).find(|v| same(&v.title, &screen)).cloned();
        if video.is_none() {
            // Clicked in the browser: find out whose it is.
            video = search(&screen)?.into_iter().find(|v| same(&v.title, &screen));
        }
        let Some(video) = video else {
            return Ok(say!(
                "Gue nggak tau lanjutannya '{screen}'. Sebut seri dan channelnya ya.",
                "I don't know what comes after '{screen}'. Tell me the series and the channel."
            ));
        };
        if !video.channel.is_empty() {
            let noted = Video { at: crate::tools::timer::now(), ..video.clone() };
            memory::change(|memory| memory.watching = Some(noted));
        }
        (watching, searched) = (Some(video), None);
    }
    if let Some(search) = searched {
        return Ok(say!(
            "Episode selanjutnya dari apa? Terakhir lu nyari '{}'. Sebut seri dan channelnya ya.",
            "The next episode of what? You last searched for '{}'. Tell me the series and the channel.",
            search.query
        ));
    }
    for (name, last) in known.iter().rev() {
        let Some((keyword, channel)) = name.rsplit_once(" dari ") else { continue };
        let fits = |v: &Video| v.channel_id == last.channel_id && matches(&v.title, keyword);
        if watching.as_ref().is_none_or(fits) {
            return next_episode(channel, keyword, "");
        }
    }
    let Some(video) = watching else {
        return Ok(say!(
            "Belum ada seri yang lu tonton. Sebut seri dan channelnya ya.",
            "You aren't following a series yet. Tell me the series and the channel."
        ));
    };
    let keyword = keyword_of(&video.title);
    if number(&video.title).is_none() || keyword.is_empty() {
        return Ok(say!(
            "'{}' nggak ada nomor episodenya, jadi gue nggak tau lanjutannya. Sebut judul yang lu mau ya.",
            "'{}' has no episode number, so I don't know what comes next. Tell me the title you want.",
            video.title
        ));
    }
    next_episode(&video.channel, &keyword, "")
}

pub fn next_episode(channel: &str, keyword: &str, episode: &str) -> Result<String, String> {
    let memory = memory::load();
    let name = series_name(channel, keyword);
    let mut series: Option<Video> =
        memory.series.get(&name).and_then(|video| serde_json::from_value(video.clone()).ok());
    // When this series was watched last, go on from there.
    if let Some(watching) = memory.watching.filter(|v| matches(&v.title, keyword)) {
        let ours = match &series {
            Some(last) => watching.channel_id == last.channel_id,
            None => !words(channel).is_disjoint(&words(&watching.channel)),
        };
        if ours {
            let published = series.as_ref().map(|last| last.published.clone()).unwrap_or_default();
            series = Some(Video { published, ..watching });
        }
    }
    let candidates = match &series {
        Some(last) => vec![last.channel_id.clone()],
        None => channels(channel)?,
    };
    let Some(mut channel_id) = candidates.first().cloned() else {
        return Ok(say!("Channel '{channel}' nggak ketemu.", "The channel '{channel}' was not found."));
    };
    // The first channel that really has this series.
    let mut recent = Vec::new();
    for candidate in candidates {
        recent = uploads(&candidate)?;
        recent.retain(|video| matches(&video.title, keyword));
        if !recent.is_empty() {
            channel_id = candidate;
            break;
        }
    }
    let find = |extra: &str, wanted: &dyn Fn(&str) -> bool| -> Result<Option<Video>, String> {
        if let Some(video) = recent.iter().find(|video| wanted(&video.title)) {
            return Ok(Some(video.clone()));
        }
        let fits = |v: &Video| v.channel_id == channel_id && matches(&v.title, keyword) && wanted(&v.title);
        Ok(search(&format!("{channel} {keyword} {extra}"))?.into_iter().find(fits))
    };
    let numbered = |n: u32| find(&format!("#{n}"), &|title| number(title) == Some(n));

    let asked: String = episode.chars().filter(char::is_ascii_digit).collect();
    let mut note = String::new();
    let video = if let Ok(asked) = asked.parse::<u32>() {
        match numbered(asked)? {
            Some(video) => video,
            None => {
                return Ok(say!(
                    "Episode {asked} dari '{keyword}' nggak ketemu di {channel}.",
                    "Episode {asked} of '{keyword}' was not found on {channel}."
                ))
            }
        }
    } else if let Some(last) = &series {
        let next = match number(&last.title) {
            Some(n) => match numbered(n + 1)? {
                Some(video) => Some(video),
                None => find("final", &|title| words(title).contains("final"))?,
            },
            // No numbers, or already at the finale: go by the upload date.
            None => recent.iter().find(|v| !last.published.is_empty() && v.published > last.published).cloned(),
        };
        match next.filter(|video| video.id != last.id) {
            Some(video) => video,
            None => {
                return Ok(say!(
                    "Belum ada episode baru setelah '{}'.",
                    "There is no new episode after '{}' yet.",
                    last.title
                ))
            }
        }
    } else if let Some(first) = numbered(1)? {
        first
    } else if let Some(oldest) = recent.first() {
        note = say!(
            " (paling awal yang ketemu; bisa minta 'mulai dari episode ...')",
            " (the earliest I found; you can ask to start from an episode)"
        );
        oldest.clone()
    } else {
        return Ok(say!("Belum nemu video '{keyword}' dari {channel}.", "Found no video '{keyword}' by {channel}."));
    };
    let video = Video { channel: channel.into(), channel_id, at: crate::tools::timer::now(), ..video };
    let title = video.title.clone();
    watch(video.clone())?;
    memory::change(|memory| {
        memory.series.shift_remove(&name); // the last one opened goes to the end
        memory.series.insert(name, serde_json::json!(video));
    });
    Ok(say!("Membuka: {title}{note}", "Opening: {title}{note}"))
}

pub fn replay_episode(channel: &str, keyword: &str) -> Result<String, String> {
    let memory = memory::load();
    let last = memory.series.get(&series_name(channel, keyword));
    let Some(last) = last.and_then(|video| serde_json::from_value::<Video>(video.clone()).ok()) else {
        return Ok(say!(
            "Belum ada episode yang pernah dibuka buat seri itu.",
            "No episode of that series has been opened yet."
        ));
    };
    let title = last.title.clone();
    watch(Video { channel: channel.into(), ..last })?;
    Ok(say!("Membuka lagi: {title}", "Opening again: {title}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_are_understood() {
        assert_eq!(keyword_of("KABUR! - GTA VI #4"), "GTA VI");
        assert_eq!(number("KABUR! - GTA VI # 12"), Some(12));
        assert!(matches("KABUR! - GTA VI #4", "gta 6"));
        assert!(!matches("KABUR! - Resident Evil #4", "gta 6"));
    }

    #[test]
    fn a_feed_is_read_oldest_first_without_shorts() {
        let entry = |id: &str, title: &str, day: &str, link: &str| {
            format!("<entry><yt:videoId>{id}</yt:videoId><title>{title}</title><link href=\"{link}\"/><published>{day}</published></entry>")
        };
        let feed = [
            entry("b", "Baru &amp; seru", "2026-12-02", "/watch?v=b"),
            entry("s", "Pendek", "2026-12-03", "/shorts/s"),
            entry("a", "Lama", "2026-12-01", "/watch?v=a"),
        ]
        .concat();
        let titles: Vec<String> = parse_feed(&feed, "UC").into_iter().map(|v| v.title).collect();
        assert_eq!(titles, ["Lama", "Baru & seru"]);
    }

    #[test]
    fn search_results_keep_their_order() {
        let video = |id: &str| {
            serde_json::json!({"videoRenderer": {"videoId": id, "title": {"runs": [{"text": "A"}, {"text": "B"}]},
                "ownerText": {"runs": [{"text": "C", "navigationEndpoint": {"browseEndpoint": {"browseId": "UC"}}}]}}})
        };
        let mut found = Vec::new();
        collect(&serde_json::json!({"x": [video("1"), {"y": video("2")}]}), &mut found);
        assert_eq!(found.iter().map(|v| v.id.as_str()).collect::<Vec<_>>(), ["1", "2"]);
        assert_eq!(found[0].title, "AB");
    }
}
