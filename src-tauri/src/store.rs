//! Private data in `~/.lilo`, as JSON files that are never left half written.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use serde::{de::DeserializeOwned, Deserialize, Serialize};

static LOCK: Mutex<()> = Mutex::new(());

/// Tests never see the user's own files.
#[cfg(test)]
pub fn home() -> PathBuf {
    let folder = std::env::temp_dir().join(format!("lilo-test-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&folder);
    folder
}

#[cfg(not(test))]
pub fn home() -> PathBuf {
    let folder = std::env::var_os("LILO_HOME").map_or_else(
        || {
            let user = std::env::var_os("USERPROFILE").unwrap_or_default();
            PathBuf::from(user).join(".lilo")
        },
        PathBuf::from,
    );
    let _ = std::fs::create_dir_all(&folder);
    folder
}

pub fn path(name: &str) -> PathBuf {
    home().join(name)
}

fn guard() -> MutexGuard<'static, ()> {
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

fn read<T: DeserializeOwned + Default>(name: &str) -> T {
    let file = path(name);
    let Ok(text) = std::fs::read_to_string(&file) else {
        return T::default();
    };
    serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap_or_else(|e| {
        // Set aside, not overwritten, so it can still be repaired by hand.
        log::error!("{name} could not be read: {e}");
        let _ = std::fs::rename(&file, file.with_extension("rusak.json"));
        T::default()
    })
}

fn write<T: Serialize + ?Sized>(name: &str, value: &T) -> std::io::Result<()> {
    let file = path(name);
    let temporary = path(&format!("{name}.tmp"));
    std::fs::write(&temporary, serde_json::to_vec_pretty(value)?)?;
    std::fs::rename(&temporary, &file)
}

/// The file's content, or the default when it isn't there.
pub fn load<T: DeserializeOwned + Default>(name: &str) -> T {
    let _guard = guard();
    read(name)
}

pub fn save<T: Serialize + ?Sized>(name: &str, value: &T) {
    let _guard = guard();
    if let Err(e) = write(name, value) {
        log::error!("{name} was not saved: {e}");
    }
}

/// Reads, changes and saves without another writer in between.
pub fn change<T, R>(name: &str, edit: impl FnOnce(&mut T) -> R) -> R
where
    T: DeserializeOwned + Serialize + Default,
{
    let _guard = guard();
    let mut value: T = read(name);
    let result = edit(&mut value);
    if let Err(e) = write(name, &value) {
        log::error!("{name} was not saved: {e}");
    }
    result
}

pub type Pairs = Vec<(String, String)>;
/// Name → target, in the order they were added.
pub type List = serde_json::Map<String, serde_json::Value>;

/// The models chosen at one provider. The key is kept by Windows, see `secrets`.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Models {
    /// Only for a provider without a fixed address.
    pub url: String,
    pub fast: String,
    /// Takes over when the fast one is stuck.
    pub smart: String,
    /// Whether they understand pictures.
    pub sees: bool,
}

impl Default for Models {
    fn default() -> Self {
        Self { url: String::new(), fast: String::new(), smart: String::new(), sees: true }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Settings {
    /// Hold to dictate; sentences that call Lilo go to Lilo.
    pub talk_key: String,
    /// Always for Lilo.
    pub ask_key: String,
    pub language: String,
    pub microphone: String,
    pub theme: String,
    pub idle_island: bool,
    pub start_hidden: bool,
    pub tidy: bool,
    pub unload_minutes: u64,
    /// Folder holding `models` and `bin`, once found or downloaded.
    pub engine_folder: String,
    /// The one of `engine::MODELS` that listens on this laptop.
    pub voice_model: String,
    /// "claude_code" or one of `api::PROVIDERS`; empty until chosen.
    pub brain: String,
    pub models: std::collections::BTreeMap<String, Models>,
    /// How Lilo should talk and what it should keep in mind, in the user's words.
    pub instructions: String,
    /// "local" or a provider that turns speech into text.
    pub ears: String,
    /// Empty for the provider's usual one.
    pub ears_model: String,
    /// Which provider tidies dictation, or "brain" for the assistant's.
    pub tidy_with: String,
    /// Empty for the usual one.
    pub tidy_model: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            talk_key: "right_shift".into(),
            ask_key: "right_ctrl".into(),
            language: crate::lang::usual(),
            microphone: String::new(),
            theme: "system".into(),
            idle_island: true,
            start_hidden: false,
            tidy: true,
            unload_minutes: 10,
            engine_folder: String::new(),
            voice_model: "qwen3-asr-1.7b".into(),
            brain: String::new(),
            models: std::collections::BTreeMap::new(),
            instructions: String::new(),
            ears: "local".into(),
            ears_model: String::new(),
            tidy_with: "groq".into(),
            tidy_model: String::new(),
        }
    }
}

pub fn settings() -> Settings {
    load("settings.json")
}

/// A private value from `~/.lilo/.env`.
pub fn secret(name: &str) -> Option<String> {
    let text = std::fs::read_to_string(path(".env")).ok()?;
    text.trim_start_matches('\u{feff}').lines().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        let value = value.trim().trim_matches(['"', '\'']);
        (key.trim() == name && !value.is_empty()).then(|| value.to_string())
    })
}

/// Entries of a command list the user hasn't switched off.
pub fn enabled(kind: &str) -> Vec<(String, String)> {
    let off: Vec<String> = load("disabled.json");
    load::<List>(&format!("{kind}.json"))
        .into_iter()
        .filter_map(|(name, target)| {
            let target = target.as_str()?.to_string();
            (!target.is_empty() && !off.contains(&format!("{kind}:{name}"))).then_some((name, target))
        })
        .collect()
}
