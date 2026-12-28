//! Conversation mode: the microphone stays open and every pause ends a
//! sentence, so nothing has to be held.
//!
//! Anyone in the room can be heard, so what is said here can't confirm a
//! deletion or send a message. That takes holding the key.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use crate::brain::Reply;
use crate::voice::audio::{self, Cut, Sentences};
use crate::win::mic;
use crate::{
    brain::{chat, confirm},
    history, stats, store,
    voice::words,
    App,
};

/// Without a request for this long it turns itself off. Long enough for a video.
const FORGOTTEN: Duration = Duration::from_secs(30 * 60);
/// The echo canceller needs a moment to learn the room.
const SETTLING: usize = audio::RATE as usize * 6 / 5;

#[derive(Default)]
pub struct Live {
    stop: Option<Arc<AtomicBool>>,
}

impl Live {
    pub fn is_on(&self) -> bool {
        self.stop.as_ref().is_some_and(|stop| !stop.load(Ordering::SeqCst))
    }

    pub fn end(&mut self) {
        if let Some(stop) = self.stop.take() {
            stop.store(true, Ordering::SeqCst);
        }
    }

    pub fn begin(&mut self, app: &Arc<App>) {
        self.end();
        let stop = Arc::new(AtomicBool::new(false));
        self.stop = Some(stop.clone());
        // At once, so the island goes straight from the key to this.
        app.live(true);
        let app = app.clone();
        std::thread::spawn(move || {
            log::info!("conversation mode on");
            let warm = app.clone();
            std::thread::spawn(move || {
                warm.brain.prepare();
                if let Err(e) = warm.ears.warm() {
                    log::error!("ears: {e}");
                }
            });
            let result = listen(&app, &stop);
            // Unless the user ended it, and may have started it again since.
            if !stop.swap(true, Ordering::SeqCst) {
                app.live(false);
            }
            log::info!("conversation mode off");
            if let Err(e) = result {
                log::error!("conversation mode: {e}");
                app.tell(&crate::lang::say!(
                    "Mode ngobrolnya nggak bisa jalan: {e}",
                    "Conversation mode didn't work: {e}"
                ));
            }
        });
    }
}

fn listen(app: &Arc<App>, stop: &Arc<AtomicBool>) -> Result<(), String> {
    let (sender, waiting) = mpsc::channel::<Vec<f32>>();
    // One at a time and in order, while the microphone goes on.
    let worker = app.clone();
    let last = Arc::new(std::sync::Mutex::new(Instant::now()));
    let used = last.clone();
    std::thread::spawn(move || {
        for sentence in waiting {
            match understand(&worker, &sentence) {
                Ok(true) => *used.lock().unwrap_or_else(|e| e.into_inner()) = Instant::now(),
                Ok(false) => {}
                Err(e) => log::error!("conversation mode: {e}"),
            }
            worker.thinking(false);
        }
    });
    let (mut sentences, mut skipped, mut speaking) = (Sentences::default(), 0, false);
    mic::listen(stop, |sound| {
        skipped += sound.len();
        if skipped < SETTLING {
            return;
        }
        if app.holding() {
            // The key is held for something that has to be certain.
            (sentences, speaking) = (Sentences::default(), false);
            app.speaking(false);
            return;
        }
        for cut in sentences.push(sound) {
            speaking = cut == Cut::Began;
            match cut {
                // Now the bars come before whatever the island was showing.
                Cut::Began => app.speaking(true),
                Cut::Ended(sentence) => {
                    app.thinking(true);
                    app.speaking(false);
                    app.quiet();
                    let _ = sender.send(sentence);
                }
            }
        }
        if speaking {
            app.level(audio::level(sound));
        } else if last.lock().unwrap_or_else(|e| e.into_inner()).elapsed() > FORGOTTEN && !app.brain.busy() {
            app.live(false);
            stop.store(true, Ordering::SeqCst);
        }
    })
    .map_err(|e| e.message())
}

/// Whether there was a request in it.
fn understand(app: &Arc<App>, sentence: &[f32]) -> Result<bool, String> {
    if audio::is_quiet(sentence) {
        return Ok(false);
    }
    let (wav, hint) = (audio::wav(sentence), words::hint());
    let raw = app.ears.hear(&wav, &store::settings().language, &hint)?;
    if words::is_echo(&raw, &hint) {
        return Ok(false);
    }
    let heard = words::apply(&raw, true);
    // "Halo" or "oke" alone is what the model makes of a noise.
    if chat::said(&heard.text).is_empty() && !confirm::is_yes(&heard.text) {
        return Ok(false);
    }
    let (app, seconds) = (app.clone(), sentence.len() as f64 / f64::from(audio::RATE));
    std::thread::spawn(move || {
        let reply = app.brain.hear(&heard.text, false);
        if reply == Reply::Ignored {
            return; // not meant for Lilo, so nothing of it is kept
        }
        stats::record(&raw, seconds, true, &heard.fixes);
        let id = history::add(&heard.text, "lilo", seconds, &wav);
        if let Reply::Answer(reply) = reply {
            history::edit(id, |entry| entry.reply = reply);
        }
        app.changed("history");
    });
    Ok(true)
}
