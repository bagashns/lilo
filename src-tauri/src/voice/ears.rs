//! Turns speech into text on this laptop, with one of the models in `engine`, or
//! at a provider when the user chose one.
//!
//! The server for the model starts when someone begins to talk and stops when it has been
//! idle, so the memory is only used when needed. It listens on 127.0.0.1 only.

use std::io::Read;
use std::net::TcpListener;
use std::process::{Child, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::voice::engine::{self, Runner};
use crate::{brain::api, store};

const START_LIMIT: Duration = Duration::from_secs(120);

struct Server {
    process: Child,
    model: &'static str,
    /// Where to send recordings.
    address: String,
    key: String,
    used: Instant,
    /// It has done one recording; the first takes longer.
    warm: bool,
}

#[derive(Default)]
pub struct Ears {
    server: Mutex<Option<Server>>,
}

pub fn token() -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("Windows always has random bytes");
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn agent(seconds: u64) -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(seconds))).proxy(None).build().into()
}

/// A recording as a form, which every provider takes the same way. Returns its
/// type and bytes.
pub fn form(model: &str, wav: &[u8], language: &str, hint: &str) -> (String, Vec<u8>) {
    let edge = token();
    let mut body = Vec::new();
    for (name, value) in
        [("model", model), ("response_format", "json"), ("language", language), ("prompt", hint), ("temperature", "0")]
    {
        if !value.is_empty() {
            let part = format!("--{edge}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n");
            body.extend(part.bytes());
        }
    }
    let head = format!(
        "--{edge}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.wav\"\r\n\
         Content-Type: audio/wav\r\n\r\n"
    );
    body.extend(head.bytes());
    body.extend(wav);
    body.extend(format!("\r\n--{edge}--\r\n").bytes());
    (format!("multipart/form-data; boundary={edge}"), body)
}

/// The provider that listens, or nothing when this laptop does.
fn elsewhere() -> Option<Result<api::Link, String>> {
    let chosen = store::settings();
    let provider = api::provider(&chosen.ears).filter(|provider| !provider.ears.is_empty())?;
    let own = chosen.ears_model.trim();
    let model = if own.is_empty() { provider.ears } else { own }.to_string();
    Some(api::place(&chosen, provider.id).map(|link| api::Link { model, ..link }))
}

/// Whether Lilo can hear, wherever that happens.
pub fn ready() -> bool {
    elsewhere().map_or_else(|| engine::find(engine::chosen()).is_some(), |link| link.is_ok())
}

fn one_line(text: &str) -> String {
    text.lines().map(str::trim).filter(|line| !line.is_empty()).collect::<Vec<_>>().join(" ")
}

/// Runs the Parakeet program on one recording. It only takes files, so there is
/// one for as long as that lasts.
fn parakeet(model: &engine::Model, wav: &[u8]) -> Result<String, String> {
    let engine = engine::find(model).ok_or("The voice model isn't here yet. Get it in Settings, Model.")?;
    let file = std::env::temp_dir().join(format!("lilo-{}.wav", token()));
    std::fs::write(&file, wav).map_err(|e| format!("Transcription failed: {e}"))?;
    let threads = std::thread::available_parallelism().map_or(4, |n| (n.get() / 2).clamp(2, 8));
    let output = crate::quiet_command(&engine.server)
        .arg("--model")
        .arg(&engine.model)
        .args(["--no-prints", "--threads", &threads.to_string(), "--file"])
        .arg(&file)
        .stdin(Stdio::null())
        .output();
    let _ = std::fs::remove_file(&file);
    let output = output.map_err(|e| format!("The voice model didn't start: {e}"))?;
    if !output.status.success() {
        let _ = std::fs::write(store::path("ears.log"), &output.stderr);
        return Err("The voice model stopped by itself; see ears.log.".into());
    }
    Ok(one_line(&String::from_utf8_lossy(&output.stdout)))
}

impl Ears {
    /// Gets ready while the user is still talking.
    pub fn warm(&self) -> Result<(), String> {
        if let Some(link) = elsewhere() {
            return link.map(|_| ());
        }
        // Parakeet has nothing to keep ready.
        if engine::chosen().runner == Runner::Parakeet {
            Ok(())
        } else {
            self.start().map(|_| ())
        }
    }

    /// Loads the chosen model, unless it already is. Returns its address and key.
    fn start(&self) -> Result<(String, String), String> {
        let model = engine::chosen();
        let mut slot = self.server.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(server) = slot.as_mut() {
            if server.model == model.id && matches!(server.process.try_wait(), Ok(None)) {
                server.used = Instant::now();
                return Ok((server.address.clone(), server.key.clone()));
            }
        }
        if let Some(mut old) = slot.take() {
            let _ = old.process.kill();
            let _ = old.process.wait();
        }
        let engine = engine::find(model).ok_or("The voice model isn't here yet. Get it in Settings, Model.")?;
        let free = || TcpListener::bind("127.0.0.1:0")?.local_addr();
        let port = free().map_err(|e| e.to_string())?.port();
        let key = token();
        let began = Instant::now();
        let errors = std::fs::File::create(store::path("ears.log")).map_or(Stdio::null(), Stdio::from);
        let mut command = crate::quiet_command(&engine.server);
        command.arg("-m").arg(&engine.model).args(["--host", "127.0.0.1", "--port", &port.to_string()]);
        let mut root = format!("http://127.0.0.1:{port}");
        match model.runner {
            Runner::Llama => {
                command.args(["--api-key", &key, "-ngl", "99", "-c", "8192", "-np", "1", "--no-webui"]);
                if let Some(listener) = &engine.listener {
                    command.arg("--mmproj").arg(listener);
                }
            }
            Runner::Parakeet => return Err("This model has no server.".into()),
            Runner::Whisper => {
                // It takes no key, so the key is part of the address instead.
                root += &format!("/{key}");
                let threads = std::thread::available_parallelism().map_or(4, |n| (n.get() / 2).clamp(2, 8));
                command.args(["--request-path", &format!("/{key}"), "--inference-path", "/v1/audio/transcriptions"]);
                command.args(["--suppress-nst", "--language", "auto", "--threads", &threads.to_string()]);
            }
        }
        let process = command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(errors)
            .spawn()
            .map_err(|e| format!("The voice model didn't start: {e}"))?;
        crate::win::tie(&process);
        let address = format!("{root}/v1/audio/transcriptions");
        let mut server =
            Server { process, model: model.id, address: address.clone(), key: key.clone(), used: began, warm: false };
        let health = format!("{root}/health");
        while began.elapsed() < START_LIMIT {
            if !matches!(server.process.try_wait(), Ok(None)) {
                return Err("The voice model stopped by itself; see ears.log.".into());
            }
            if agent(1).get(&health).call().is_ok() {
                log::info!("voice model ready, {:.1} s", began.elapsed().as_secs_f32());
                server.used = Instant::now();
                *slot = Some(server);
                return Ok((address, key));
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let _ = server.process.kill();
        Err("The voice model took too long to load.".into())
    }

    pub fn hear(&self, wav: &[u8], language: &str, hint: &str) -> Result<String, String> {
        let began = Instant::now();
        if let Some(link) = elsewhere() {
            let text = link?.hear(wav, language, hint)?;
            log::info!("transcribed in {:.1} s by a service", began.elapsed().as_secs_f32());
            return Ok(text);
        }
        let model = engine::chosen();
        // 16-bit sound, one channel.
        let spoken = wav.len() as f32 / 2.0 / crate::voice::audio::RATE as f32;
        if model.runner == Runner::Parakeet {
            let text = parakeet(model, wav)?;
            engine::time(model, spoken, began.elapsed().as_secs_f32());
            log::info!("transcribed in {:.1} s", began.elapsed().as_secs_f32());
            return Ok(text);
        }
        let (address, key) = self.start()?;
        let mut language = model.language(language);
        if language.is_empty() && model.runner == Runner::Whisper {
            language = if model.languages.len() == 1 { model.languages[0] } else { "auto" };
        }
        let (kind, body) = form("asr", wav, language, hint);
        let began = Instant::now();
        let mut reply = String::new();
        agent(120)
            .post(address)
            .header("Content-Type", kind)
            .header("Authorization", format!("Bearer {key}"))
            .send(&body[..])
            .map_err(|e| format!("Transcription failed: {e}"))?
            .into_body()
            .into_reader()
            .read_to_string(&mut reply)
            .map_err(|e| format!("Transcription failed: {e}"))?;
        if let Some(server) = self.server.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            server.used = Instant::now();
            if std::mem::replace(&mut server.warm, true) {
                engine::time(model, spoken, began.elapsed().as_secs_f32());
            }
        }
        log::info!("transcribed in {:.1} s", began.elapsed().as_secs_f32());
        let reply: serde_json::Value = serde_json::from_str(&reply).map_err(|e| e.to_string())?;
        // Whisper puts every phrase on its own line.
        Ok(one_line(reply["text"].as_str().unwrap_or_default()))
    }

    /// Frees the memory after a while without use. Runs forever.
    pub fn rest(&self) {
        loop {
            std::thread::sleep(Duration::from_secs(5));
            let limit = Duration::from_secs(store::settings().unload_minutes.max(1) * 60);
            let idle = self
                .server
                .try_lock()
                .is_ok_and(|slot| slot.as_ref().is_some_and(|server| server.used.elapsed() > limit));
            if idle {
                self.close();
            }
        }
    }

    pub fn loaded(&self) -> bool {
        self.server.try_lock().is_ok_and(|slot| slot.is_some())
    }

    pub fn close(&self) {
        if let Some(mut server) = self.server.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = server.process.kill();
            let _ = server.process.wait();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `LILO_ENGINE` is the folder with `models` and `bin`, `LILO_WAV` a file.
    /// Run with `cargo test hears_a_file -- --ignored --nocapture`.
    #[test]
    #[ignore = "needs the voice model and a recording"]
    fn hears_a_file() {
        store::change("settings.json", |s: &mut store::Settings| {
            s.engine_folder = std::env::var("LILO_ENGINE").unwrap();
        });
        let ears = Ears::default();
        for file in std::env::var("LILO_WAV").unwrap().split(';') {
            println!("{}", ears.hear(&std::fs::read(file).unwrap(), "id", "Lilo").unwrap());
        }
        ears.close();
    }
}
