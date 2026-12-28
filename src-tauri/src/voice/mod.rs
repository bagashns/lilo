//! From holding the key to the text arriving: typed, or done by Lilo.

pub mod accuracy;
pub mod audio;
pub mod ears;
pub mod engine;
pub mod live;
pub mod tidy;
pub mod words;

use std::sync::{mpsc, Arc};

use crate::brain::Reply;
use crate::voice::live::Live;
use crate::win::clipboard;
use crate::win::hooks::{Mode, Talk};
use crate::{history, stats, store, App};

/// Does all the slow work on one thread, so the keyboard hook never waits.
pub fn start(app: Arc<App>) -> mpsc::Sender<Talk> {
    let (sender, jobs) = mpsc::channel();
    std::thread::spawn(move || {
        // The microphone stream has to stay on this thread.
        let (mut recording, mut mode, mut live) = (None, Mode::Dictate, Live::default());
        for job in jobs {
            let result = match job {
                Talk::Start(wanted) => {
                    mode = wanted;
                    app.hold(true);
                    begin(&app).map(|started| recording = Some(started))
                }
                Talk::Cancel => {
                    recording = None;
                    app.hold(false);
                    app.phase("");
                    Ok(())
                }
                Talk::Live => {
                    recording = None;
                    app.hold(false);
                    if live.is_on() {
                        live.end();
                        app.live(false);
                    } else {
                        live.begin(&app);
                    }
                    app.phase("");
                    Ok(())
                }
                Talk::Stop => {
                    let samples = recording.take().map(audio::Recording::finish);
                    app.hold(false);
                    samples.map_or(Ok(()), |samples| finish(&app, samples, mode))
                }
            };
            if let Err(e) = result {
                log::error!("voice: {e}");
                app.hold(false);
                app.phase("");
                app.tell(&e);
            }
        }
    });
    sender
}

fn begin(app: &Arc<App>) -> Result<audio::Recording, String> {
    let levels = app.clone();
    let recording = audio::Recording::start(&store::settings().microphone, Arc::new(move |level| levels.level(level)))?;
    app.phase("recording");
    // Both are loaded while the user is still talking.
    let warm = app.clone();
    std::thread::spawn(move || {
        warm.brain.prepare();
        if let Err(e) = warm.ears.warm() {
            log::error!("ears: {e}");
        }
    });
    Ok(recording)
}

fn finish(app: &Arc<App>, samples: Vec<f32>, mode: Mode) -> Result<(), String> {
    if audio::is_quiet(&samples) {
        app.phase("");
        return Ok(());
    }
    app.phase("working");
    let settings = store::settings();
    let wav = audio::wav(&samples);
    let hint = words::hint();
    let mut raw = app.ears.hear(&wav, &settings.language, &hint)?;
    if words::is_echo(&raw, &hint) {
        raw = app.ears.hear(&wav, &settings.language, "")?;
    }
    if raw.is_empty() {
        app.phase("");
        return Ok(());
    }
    deliver(app, &raw, samples.len() as f64 / f64::from(audio::RATE), &wav, mode, settings.tidy);
    Ok(())
}

/// Does something that was typed instead of said.
pub fn typed(app: &Arc<App>, text: &str) {
    let text = words::apply(text, true).text;
    ask(app, &text, history::add(&text, "lilo", 0.0, &[]));
}

/// Lets Lilo do it, and notes the answer in the history.
fn ask(app: &Arc<App>, text: &str, id: i64) {
    app.changed("history");
    let (app, text) = (app.clone(), text.to_string());
    std::thread::spawn(move || {
        if let Reply::Answer(reply) = app.brain.hear(&text, true) {
            history::edit(id, |entry| entry.reply = reply);
            app.changed("history");
        }
    });
}

pub fn deliver(app: &Arc<App>, raw: &str, seconds: f64, wav: &[u8], mode: Mode, tidy_up: bool) {
    let heard = words::apply(raw, mode == Mode::Ask);
    let for_lilo = mode == Mode::Ask || words::calls_lilo(&heard.text);
    // As it was heard, before a snippet makes it longer.
    stats::record(raw, seconds, for_lilo, &heard.fixes);
    if for_lilo {
        let id = history::add(&heard.text, "lilo", seconds, wav);
        app.phase("");
        ask(app, &heard.text, id);
        return;
    }
    let text = if tidy_up && !heard.expanded { tidy::tidy(&heard.text) } else { heard.text };
    app.phase("");
    clipboard::paste(&text);
    history::add(&text, "dictation", seconds, wav);
    app.changed("history");
}
