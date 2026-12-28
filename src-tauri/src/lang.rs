//! Which language Lilo itself speaks: Indonesian to those who chose that, and
//! English to everyone else. The model answers in whatever the user speaks.

use crate::store;

/// Text for the user in both languages, filled in like `format!`.
macro_rules! say {
    ($id:literal, $en:literal $(, $value:expr)* $(,)?) => {
        if $crate::lang::indonesian() { format!($id $(, $value)*) } else { format!($en $(, $value)*) }
    };
}
pub(crate) use say;

pub fn indonesian() -> bool {
    match store::settings().language.as_str() {
        "" => windows().starts_with("id"),
        language => language == "id",
    }
}

/// The language of Windows, such as "en-US".
fn windows() -> String {
    let mut name = [0u16; 85];
    // SAFETY: Windows writes at most as much as fits.
    let length = unsafe { ::windows::Win32::Globalization::GetUserDefaultLocaleName(&mut name) };
    String::from_utf16_lossy(&name[..(length.max(1) as usize) - 1])
}

/// What a new user starts with: the language of Windows, when it can be heard.
pub fn usual() -> String {
    // Tests are written for Indonesian unless they say otherwise.
    if cfg!(test) {
        return "id".into();
    }
    let code = windows().split('-').next().unwrap_or_default().to_lowercase();
    let known = crate::voice::engine::MODELS[0].languages.contains(&code.as_str());
    if known {
        code
    } else {
        String::new()
    }
}

/// How the model should talk to this user.
pub fn style() -> &'static str {
    if indonesian() {
        "LANGUAGE: answer in casual Indonesian with 'gue' and 'lu', unless the user speaks another language to you."
    } else {
        "LANGUAGE: answer in the language of the user's latest request."
    }
}
