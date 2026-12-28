//! The speech models that run on this laptop and the programs that run them:
//! which there are, where they are, and fetching or removing them.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use sha2::{Digest, Sha256};

use super::accuracy::{self, Errors};
use crate::store;

/// A program that turns speech into text over HTTP.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Runner {
    /// llama.cpp, on the graphics card.
    Llama,
    /// whisper.cpp, on the processor.
    Whisper,
    /// A program that comes with whisper.cpp. It has no server, so it starts anew
    /// for every recording.
    Parakeet,
}

struct Package {
    url: &'static str,
    hash: &'static str,
    size: u64,
    folder: &'static str,
    program: &'static str,
}

impl Runner {
    fn package(self) -> Package {
        match self {
            Self::Llama => Package {
                url:
                    "https://github.com/ggml-org/llama.cpp/releases/download/b13735/llama-b13735-bin-win-vulkan-x64.zip",
                hash: "846bee5b71f06f9b371939bba1d1abcda13944891eb5d7abe24ca66ba386514e",
                size: 31_000_000,
                folder: "bin/llama",
                program: "bin/llama/llama-server.exe",
            },
            Self::Whisper => Package {
                url: "https://github.com/ggml-org/whisper.cpp/releases/download/b5907/whisper-bin-x64.zip",
                hash: "ecca07b277d943e9b9f4712856a144b857271a6b333104e511e1988e80db582b",
                size: 9_168_428,
                folder: "bin/whisper",
                program: "bin/whisper/Release/whisper-server.exe",
            },
            Self::Parakeet => Package { program: "bin/whisper/Release/parakeet-cli.exe", ..Self::Whisper.package() },
        }
    }
}

pub struct File {
    from: &'static str,
    name: &'static str,
    hash: &'static str,
    size: u64,
}

pub struct Model {
    pub id: &'static str,
    pub name: &'static str,
    pub runner: Runner,
    /// The model first, and for llama.cpp then the part that listens.
    pub files: &'static [File],
    /// The languages it knows, as codes.
    pub languages: &'static [&'static str],
    pub errors: Errors,
    /// Seconds for a sentence on an ordinary laptop. A guess from the size of the
    /// model, until Lilo has timed it on this one.
    pub seconds: f32,
}

const QWEN: &[&str] = &[
    "ar", "cs", "da", "de", "el", "en", "es", "fa", "fi", "fil", "fr", "hi", "hu", "id", "it", "ja", "ko", "mk", "ms",
    "nl", "pl", "pt", "ro", "ru", "sv", "th", "tr", "vi", "yue", "zh",
];
const WHISPER: &[&str] = &[
    "af", "am", "ar", "as", "az", "ba", "be", "bg", "bn", "bo", "br", "bs", "ca", "cs", "cy", "da", "de", "el", "en",
    "es", "et", "eu", "fa", "fi", "fo", "fr", "gl", "gu", "ha", "haw", "he", "hi", "hr", "ht", "hu", "hy", "id", "is",
    "it", "ja", "jw", "ka", "kk", "km", "kn", "ko", "la", "lb", "ln", "lo", "lt", "lv", "mg", "mi", "mk", "ml", "mn",
    "mr", "ms", "mt", "my", "ne", "nl", "nn", "no", "oc", "pa", "pl", "ps", "pt", "ro", "ru", "sa", "sd", "si", "sk",
    "sl", "sn", "so", "sq", "sr", "su", "sv", "sw", "ta", "te", "tg", "th", "tk", "tl", "tr", "tt", "uk", "ur", "uz",
    "vi", "yi", "yo", "yue", "zh",
];

const PARAKEET: &[&str] = &[
    "bg", "cs", "da", "de", "el", "en", "es", "et", "fi", "fr", "hr", "hu", "it", "lt", "lv", "mt", "nl", "pl", "pt",
    "ro", "ru", "sk", "sl", "sv", "uk",
];

const QWEN_LARGE: &str = "https://huggingface.co/ggml-org/Qwen3-ASR-1.7B-GGUF/resolve/main";
const QWEN_SMALL: &str = "https://huggingface.co/ggml-org/Qwen3-ASR-0.6B-GGUF/resolve/main";
const PARAKEETS: &str = "https://huggingface.co/ggml-org/parakeet-GGUF/resolve/main";
const WHISPERS: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main";

/// The first one is what a new user starts with.
pub const MODELS: &[Model] = &[
    Model {
        id: "qwen3-asr-1.7b",
        name: "Qwen3-ASR 1.7B",
        runner: Runner::Llama,
        files: &[
            File {
                from: QWEN_LARGE,
                name: "Qwen3-ASR-1.7B-Q8_0.gguf",
                hash: "cd5f5ce9d7c9c03ff47d54d7f2726e63a39e61e3001640c5d08b6e4d3aed1e6d",
                size: 2_165_035_232,
            },
            File {
                from: QWEN_LARGE,
                name: "mmproj-Qwen3-ASR-1.7B-Q8_0.gguf",
                hash: "24eaf9a96fa94fe36ed0c1de68d44cccdb3f2229ee614e5b1b5bab951bc37883",
                size: 355_709_376,
            },
        ],
        languages: QWEN,
        errors: accuracy::QWEN_LARGE,
        seconds: 1.5,
    },
    Model {
        id: "qwen3-asr-0.6b",
        name: "Qwen3-ASR 0.6B",
        runner: Runner::Llama,
        files: &[
            File {
                from: QWEN_SMALL,
                name: "Qwen3-ASR-0.6B-Q8_0.gguf",
                hash: "05c9e10cecb37f6fc0cac0e786195dba82f12c15021f0b8a09473dbf3b6f090d",
                size: 804_749_536,
            },
            File {
                from: QWEN_SMALL,
                name: "mmproj-Qwen3-ASR-0.6B-Q8_0.gguf",
                hash: "3b5e371a03e7d14bc1b5a66f38ff3c5eec3a99b3f96deb72b3814da9adafb16d",
                size: 214_392_544,
            },
        ],
        languages: QWEN,
        errors: accuracy::QWEN_SMALL,
        seconds: 0.7,
    },
    Model {
        id: "parakeet-v3",
        name: "Parakeet v3",
        runner: Runner::Parakeet,
        files: &[File {
            from: PARAKEETS,
            name: "ggml-parakeet-tdt-0.6b-v3-q8_0.bin",
            hash: "4d64e9e96c2792186d072fde0034df0ad670cf680a2f53069052ead827fd600e",
            size: 668_757_119,
        }],
        languages: PARAKEET,
        errors: accuracy::PARAKEET,
        seconds: 2.5,
    },
    Model {
        id: "whisper-large",
        name: "Whisper Large v3",
        runner: Runner::Whisper,
        files: &[File {
            from: WHISPERS,
            name: "ggml-large-v3-q5_0.bin",
            hash: "d75795ecff3f83b5faa89d1900604ad8c780abd5739fae406de19f23ecd98ad1",
            size: 1_081_140_203,
        }],
        languages: WHISPER,
        errors: accuracy::WHISPER_LARGE,
        seconds: 14.0,
    },
    Model {
        id: "whisper-medium",
        name: "Whisper Medium",
        runner: Runner::Whisper,
        files: &[File {
            from: WHISPERS,
            name: "ggml-medium-q5_0.bin",
            hash: "19fea4b380c3a618ec4723c3eef2eb785ffba0d0538cf43f8f235e7b3b34220f",
            size: 539_212_467,
        }],
        languages: WHISPER,
        errors: accuracy::WHISPER_MEDIUM,
        seconds: 6.5,
    },
    Model {
        id: "whisper-base",
        name: "Whisper Base",
        runner: Runner::Whisper,
        files: &[File {
            from: WHISPERS,
            name: "ggml-base-q5_1.bin",
            hash: "422f1ae452ade6f30a004d7e5c6a43195e4433bc370bf23fac9cc591f01a8898",
            size: 59_707_625,
        }],
        languages: WHISPER,
        errors: accuracy::WHISPER_BASE,
        seconds: 0.8,
    },
    Model {
        id: "whisper-tiny",
        name: "Whisper Tiny",
        runner: Runner::Whisper,
        files: &[File {
            from: WHISPERS,
            name: "ggml-tiny-q5_1.bin",
            hash: "818710568da3ca15689e31a743197b520007872ff9576237bda97bd1b469c3d7",
            size: 32_152_673,
        }],
        languages: WHISPER,
        errors: accuracy::WHISPER_TINY,
        seconds: 0.5,
    },
    Model {
        id: "whisper-turbo",
        name: "Whisper Large v3 Turbo",
        runner: Runner::Whisper,
        files: &[File {
            from: WHISPERS,
            name: "ggml-large-v3-turbo-q5_0.bin",
            hash: "394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2",
            size: 574_041_195,
        }],
        languages: WHISPER,
        errors: accuracy::WHISPER_LARGE,
        seconds: 11.0,
    },
    Model {
        id: "whisper-small",
        name: "Whisper Small",
        runner: Runner::Whisper,
        files: &[File {
            from: WHISPERS,
            name: "ggml-small-q5_1.bin",
            hash: "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb",
            size: 190_085_487,
        }],
        languages: WHISPER,
        errors: accuracy::WHISPER_SMALL,
        seconds: 2.1,
    },
    Model {
        id: "whisper-small-en",
        name: "Whisper Small, English only",
        runner: Runner::Whisper,
        files: &[File {
            from: WHISPERS,
            name: "ggml-small.en-q5_1.bin",
            hash: "bfdff4894dcb76bbf647d56263ea2a96645423f1669176f4844a1bf8e478ad30",
            size: 190_098_681,
        }],
        languages: &["en"],
        errors: accuracy::WHISPER_SMALL_ENGLISH,
        seconds: 2.1,
    },
];

pub fn model(id: &str) -> Option<&'static Model> {
    MODELS.iter().find(|model| model.id == id)
}

/// The one the user chose.
pub fn chosen() -> &'static Model {
    model(&store::settings().voice_model).unwrap_or(&MODELS[0])
}

impl Model {
    /// With the program that runs it, whether or not that is here already.
    pub fn size(&self) -> u64 {
        self.runner.package().size + self.files.iter().map(|file| file.size).sum::<u64>()
    }

    /// The code to ask for, or nothing to let it find out by itself.
    pub fn language<'a>(&self, code: &'a str) -> &'a str {
        // The same language under two names.
        let other = match code {
            "fil" => "tl",
            "tl" => "fil",
            _ => code,
        };
        [code, other].into_iter().find(|code| self.languages.contains(code)).unwrap_or_default()
    }
}

const SPEEDS: &str = "speeds.json";
/// Longer recordings say nothing about a sentence.
const SENTENCE: f32 = 15.0;
type Speeds = std::collections::BTreeMap<String, Vec<f32>>;

/// Notes how long a model took for `spoken` seconds of speech.
pub fn time(model: &Model, spoken: f32, seconds: f32) {
    if spoken <= SENTENCE {
        store::change(SPEEDS, |speeds: &mut Speeds| {
            let times = speeds.entry(model.id.into()).or_default();
            times.push(seconds);
            let extra = times.len().saturating_sub(9);
            times.drain(..extra);
        });
    }
}

/// What each model that was used really takes here: the middle one of the last
/// few times, so that one slow moment doesn't count.
pub fn speeds() -> std::collections::BTreeMap<String, f32> {
    let middle = |mut times: Vec<f32>| {
        times.sort_by(f32::total_cmp);
        times.get(times.len() / 2).copied()
    };
    store::load::<Speeds>(SPEEDS).into_iter().filter_map(|(id, times)| Some((id, middle(times)?))).collect()
}

/// Everything a model needs, found on this laptop.
pub struct Engine {
    pub server: PathBuf,
    pub model: PathBuf,
    pub listener: Option<PathBuf>,
}

/// Looks for a file in the chosen folder, in `~/.lilo`, and next to the program
/// or above it, where a build from source has them.
fn locate(name: &str) -> Option<PathBuf> {
    let program = std::env::current_exe().unwrap_or_default();
    let places = [PathBuf::from(store::settings().engine_folder), store::home()];
    places
        .iter()
        .map(PathBuf::as_path)
        .chain(program.ancestors().skip(1))
        .filter(|folder| !folder.as_os_str().is_empty())
        .map(|folder| folder.join(name))
        .find(|file| file.is_file())
}

pub fn find(model: &Model) -> Option<Engine> {
    let mut files = model.files.iter().map(|file| locate(&format!("models/{}", file.name)));
    let first = files.next()??;
    let listener = match files.next() {
        Some(found) => Some(found?),
        None => None,
    };
    Some(Engine { server: locate(model.runner.package().program)?, model: first, listener })
}

/// Whether Lilo downloaded it, so that it may also remove it.
pub fn removable(model: &Model) -> bool {
    model.files.iter().any(|file| store::home().join("models").join(file.name).is_file())
}

pub fn remove(model: &Model) -> Result<(), String> {
    for file in model.files {
        let path = store::home().join("models").join(file.name);
        if path.is_file() {
            std::fs::remove_file(&path).map_err(|e| format!("It couldn't be removed: {e}"))?;
        }
    }
    Ok(())
}

/// The model being downloaded.
static FETCHING: Mutex<Option<&'static str>> = Mutex::new(None);
static STOP: AtomicBool = AtomicBool::new(false);

fn slot() -> std::sync::MutexGuard<'static, Option<&'static str>> {
    FETCHING.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn fetching() -> Option<&'static str> {
    *slot()
}

pub fn cancel() {
    STOP.store(true, Ordering::SeqCst);
}

/// Downloads whatever is missing into `~/.lilo`, one model at a time. `progress`
/// gets 0 to 1. Returns false when the user cancelled it.
pub fn fetch(model: &'static Model, progress: &dyn Fn(f64)) -> Result<bool, String> {
    {
        let mut slot = slot();
        if slot.is_some() {
            return Err("Another model is being downloaded.".into());
        }
        *slot = Some(model.id);
    }
    STOP.store(false, Ordering::SeqCst);
    let result = fetch_all(model, progress);
    *slot() = None;
    if STOP.load(Ordering::SeqCst) {
        Ok(false)
    } else {
        result.map(|()| true)
    }
}

fn fetch_all(model: &Model, progress: &dyn Fn(f64)) -> Result<(), String> {
    let home = store::home();
    let package = model.runner.package();
    let total = model.size() as f64;
    let mut before = 0;
    if locate(package.program).is_none() {
        let folder = home.join(package.folder);
        let zip = folder.with_extension("zip");
        download(package.url, &zip, package.hash, &|bytes| progress(bytes as f64 / total))?;
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        // Windows ships a tar that also reads zip files.
        let status = crate::quiet_command(r"C:\Windows\System32\tar.exe")
            .arg("-xf")
            .arg(&zip)
            .arg("-C")
            .arg(&folder)
            .status()
            .map_err(|e| e.to_string())?;
        let _ = std::fs::remove_file(&zip);
        if !status.success() || !home.join(package.program).is_file() {
            return Err("The program that runs the model couldn't be unpacked.".into());
        }
    }
    before += package.size;
    for file in model.files {
        let name = format!("models/{}", file.name);
        if locate(&name).is_none() {
            let url = format!("{}/{}", file.from, file.name);
            download(&url, &home.join(&name), file.hash, &|bytes| progress((before + bytes) as f64 / total))?;
        }
        before += file.size;
    }
    progress(1.0);
    Ok(())
}

/// Saves to a side file first; it only gets its name when the checksum matches.
fn download(url: &str, target: &Path, hash: &str, progress: &dyn Fn(u64)) -> Result<(), String> {
    let failed = |e: &dyn std::fmt::Display| format!("Download failed: {e}");
    if let Some(folder) = target.parent() {
        std::fs::create_dir_all(folder).map_err(|e| failed(&e))?;
    }
    let part = target.with_extension("part");
    let mut body = ureq::get(url).call().map_err(|e| failed(&e))?.into_body().into_reader();
    let mut file = std::fs::File::create(&part).map_err(|e| failed(&e))?;
    let (mut hasher, mut buffer, mut bytes, mut told) = (Sha256::new(), vec![0; 1 << 20], 0u64, 0u64);
    loop {
        let read = body.read(&mut buffer).map_err(|e| failed(&e))?;
        if read == 0 {
            break;
        }
        if STOP.load(Ordering::SeqCst) {
            drop(file);
            let _ = std::fs::remove_file(&part);
            return Err("Cancelled.".into());
        }
        hasher.update(&buffer[..read]);
        file.write_all(&buffer[..read]).map_err(|e| failed(&e))?;
        bytes += read as u64;
        if bytes - told > 4 << 20 {
            told = bytes;
            progress(bytes);
        }
    }
    drop(file);
    let found: String = hasher.finalize().iter().map(|byte| format!("{byte:02x}")).collect();
    if found != hash {
        let _ = std::fs::remove_file(&part);
        return Err("Download failed: the checksum doesn't match.".into());
    }
    std::fs::rename(&part, target).map_err(|e| failed(&e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_model_can_be_told_apart_and_checked() {
        let mut seen = std::collections::HashSet::new();
        for model in MODELS {
            assert!(seen.insert(model.id));
            assert!(model.languages.contains(&"en") && !model.files.is_empty());
            assert!(model.errors.iter().all(|(code, wrong)| model.languages.contains(code) && *wrong > 0.0));
            assert_eq!(model.files.len(), if model.runner == Runner::Llama { 2 } else { 1 });
            assert!(model.seconds > 0.0);
            for file in model.files {
                assert!(file.hash.len() == 64 && seen.insert(file.name));
            }
        }
        assert_eq!(MODELS[0].id, store::Settings::default().voice_model);
    }

    #[test]
    fn a_language_it_does_not_know_is_left_to_the_model() {
        let english = model("whisper-small-en").unwrap();
        assert_eq!((english.language("en"), english.language("id"), english.language("")), ("en", "", ""));
        assert_eq!((MODELS[0].language("zh"), MODELS[0].language("tl")), ("zh", "fil"));
    }

    #[test]
    fn only_a_complete_model_is_found_and_only_a_downloaded_one_is_removed() {
        let model = model("whisper-small").unwrap();
        assert!(find(model).is_none() && !removable(model));
        let home = store::home();
        for name in [model.runner.package().program, "models/ggml-small-q5_1.bin"] {
            let file = home.join(name);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, "x").unwrap();
        }
        let engine = find(model).unwrap();
        assert!(engine.listener.is_none() && engine.model.ends_with("ggml-small-q5_1.bin"));
        remove(model).unwrap();
        assert!(find(model).is_none() && !removable(model));
    }

    #[test]
    fn a_model_is_timed_by_its_usual_sentence() {
        let model = model("whisper-tiny").unwrap();
        for (spoken, seconds) in [(3.0, 0.5), (3.0, 9.0), (4.0, 0.6), (300.0, 40.0)] {
            time(model, spoken, seconds);
        }
        assert_eq!(speeds()[model.id], 0.6);
    }

    /// Downloads `LILO_MODEL` into `LILO_KEEP` and hears `LILO_WAV` with it.
    #[test]
    #[ignore = "downloads a voice model"]
    fn a_model_arrives_and_hears() {
        let model = model(&std::env::var("LILO_MODEL").unwrap()).unwrap();
        store::change("settings.json", |s: &mut store::Settings| {
            s.voice_model = model.id.into();
            s.engine_folder = std::env::var("LILO_KEEP").unwrap();
        });
        if find(model).is_none() {
            assert!(fetch(model, &|_| {}).unwrap());
        }
        let ears = crate::voice::ears::Ears::default();
        for line in std::env::var("LILO_WAV").unwrap().split(';') {
            let (language, file) = line.split_once('=').unwrap();
            let start = std::time::Instant::now();
            let text = ears.hear(&std::fs::read(file).unwrap(), language, "Lilo").unwrap();
            println!("{} [{language}] {:.1} dtk: {text}", model.id, start.elapsed().as_secs_f32());
        }
        ears.close();
    }
}
