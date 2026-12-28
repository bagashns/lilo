//! Opens documents and media from the folders the user listed, and closes
//! windows. Programs and scripts are never opened from here.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::lang::say;
use crate::tools::apps;
use crate::win::windows::Arrange;
use crate::win::{self, windows};

const DOCUMENTS: &[&str] = &[
    "pdf", "doc", "docx", "ppt", "pptx", "xls", "xlsx", "csv", "txt", "md", "ipynb", "png", "jpg", "jpeg", "gif",
    "mp3", "mp4", "mkv", "wav",
];
const KINDS: &[(&str, &[&str])] = &[
    ("pdf", &["pdf"]),
    ("ppt", &["ppt", "pptx"]),
    ("powerpoint", &["ppt", "pptx"]),
    ("word", &["doc", "docx"]),
    ("excel", &["xls", "xlsx", "csv"]),
];
const NOISE: &[&str] = &["file", "berkas", "dokumen", "yang", "tentang", "buka"];
const SKIP: &[&str] = &["node_modules", "__pycache__", "venv", "target", "dist", "build"];
const MOST: usize = 30_000;
/// Never closed by voice. Explorer is also the desktop and the taskbar; its
/// folder windows can be closed, see `closable`.
const PROTECTED: &[&str] = &["explorer", "lilo", "textinputhost"];

/// "bab3" and "bab 3" are the same.
fn words(text: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut last = ' ';
    for c in text.to_lowercase().chars() {
        if c.is_alphanumeric() {
            let joins = last.is_alphanumeric() && last.is_ascii_digit() == c.is_ascii_digit();
            match found.last_mut() {
                Some(word) if joins => word.push(c),
                _ => found.push(c.into()),
            }
        }
        last = c;
    }
    found
}

fn walk(folder: &Path, seen: &mut usize, each: &mut dyn FnMut(PathBuf)) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        if *seen > MOST {
            return;
        }
        let name = entry.file_name().to_string_lossy().to_lowercase();
        let Ok(kind) = entry.file_type() else { continue };
        if kind.is_dir() {
            if !name.starts_with('.') && !SKIP.contains(&name.as_str()) {
                walk(&entry.path(), seen, each);
            }
        } else {
            *seen += 1;
            each(entry.path());
        }
    }
}

/// The best matches first.
pub fn find(name: &str, folders: &[String]) -> Vec<PathBuf> {
    let mut wanted: Vec<String> = words(name).into_iter().filter(|word| !NOISE.contains(&word.as_str())).collect();
    let mut kinds = DOCUMENTS;
    wanted.retain(|word| match KINDS.iter().find(|kind| kind.0 == word) {
        Some(kind) => {
            kinds = kind.1;
            false
        }
        None => true,
    });
    if wanted.is_empty() {
        return Vec::new();
    }
    let (mut found, mut seen): (Vec<(usize, SystemTime, PathBuf)>, usize) = (Vec::new(), 0);
    for root in folders {
        let root = Path::new(root);
        walk(root, &mut seen, &mut |path| {
            let kind = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
            if !kinds.contains(&kind.as_str()) {
                return;
            }
            let have = words(&path.file_stem().unwrap_or_default().to_string_lossy());
            let above = root.parent().unwrap_or(root);
            let around = path.parent().and_then(|p| p.strip_prefix(above).ok()).unwrap_or(Path::new(""));
            let around = words(&around.to_string_lossy());
            // A number has to be in the file's own name, not just the folder's.
            let fits = |word: &String| {
                have.contains(word) || (around.contains(word) && !word.chars().all(|c| c.is_ascii_digit()))
            };
            if wanted.iter().all(fits) {
                let score = wanted.iter().filter(|word| have.contains(word)).count();
                let changed = path.metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
                found.push((score, changed, path));
            }
        });
    }
    found.sort_by_key(|file| std::cmp::Reverse((file.0, file.1)));
    found.dedup_by(|a, b| a.2 == b.2);
    found.into_iter().map(|file| file.2).collect()
}

pub fn open(name: &str, folders: &[String]) -> Result<String, String> {
    let found = find(name, folders);
    let Some(first) = found.first() else {
        return Ok(say!(
            "File '{name}' nggak ketemu di folder yang terdaftar.",
            "There is no file '{name}' in the listed folders."
        ));
    };
    win::open(&first.to_string_lossy())?;
    let title = |path: &PathBuf| path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let mut message = format!("Membuka {}.", title(first));
    if found.len() > 1 {
        let others: Vec<String> = found[1..].iter().take(3).map(title).collect();
        message += &format!(" Ada juga: {}.", others.join(", "));
    }
    Ok(message)
}

fn closable(app: &str, class: &str) -> bool {
    !PROTECTED.contains(&app) || (app == "explorer" && matches!(class, "CabinetWClass" | "ExploreWClass"))
}

/// What people call File Explorer.
fn is_explorer(name: &str) -> bool {
    matches!(name, "explorer" | "fileexplorer" | "filemanager" | "windowsexplorer" | "folder" | "foldernya")
}

fn plain(text: &str) -> String {
    text.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Whether a window is the one the user named. `folder` says it is one of File
/// Explorer's.
fn is_called(app: &str, title: &str, wanted: &str, folder: bool) -> bool {
    if folder {
        // "Unduhan - File Explorer": all of them, or the one folder.
        let name = title.rsplit_once(" - ").map_or(title, |parts| parts.0);
        return is_explorer(wanted) || plain(name) == wanted;
    }
    let ending = plain(title.rsplit(" - ").next().unwrap_or_default()) == wanted;
    // This one program shows Settings, Calculator and others, so only the title
    // tells which it is.
    ending || (app != "applicationframehost" && plain(app).contains(wanted))
}

fn named(name: &str, allowed: impl Fn(&windows::Open) -> bool) -> Vec<windows::Open> {
    let wanted = plain(apps::alias(name.trim().to_lowercase().as_str()));
    if wanted.chars().count() < 3 {
        return Vec::new();
    }
    let fits =
        |open: &windows::Open| allowed(open) && is_called(&open.app, &open.title, &wanted, open.app == "explorer");
    windows::opened().into_iter().filter(fits).collect()
}

pub fn matching(name: &str) -> Vec<windows::Open> {
    named(name, |open| closable(&open.app, &windows::class(open.window)))
}

/// Windows that may be moved out of the way: also Lilo's own, but not the
/// island or the desktop.
fn arrangeable(app: &str, class: &str, title: &str) -> bool {
    if app == "lilo" {
        title == "Lilo"
    } else {
        closable(app, class)
    }
}

/// Minimizes, maximizes, restores or brings forward. No name means the window
/// in front, and "semua" all of them.
pub fn arrange(name: &str, how: Arrange) -> Result<String, String> {
    let allowed = |open: &windows::Open| {
        windows::is_ordinary(open.window) && arrangeable(&open.app, &windows::class(open.window), &open.title)
    };
    let name = name.trim();
    let found: Vec<windows::Open> = match name.to_lowercase().as_str() {
        "" | "this" | "this window" | "this app" | "ini" | "jendela ini" | "aplikasi ini" | "app ini" => {
            windows::opened()
                .into_iter()
                .filter(|open| allowed(open) && !windows::is_minimized(open.window))
                .take(1)
                .collect()
        }
        "semua" | "semuanya" | "all" | "everything" | "all windows" | "all apps" | "semua jendela"
        | "semua aplikasi" => windows::opened().into_iter().filter(allowed).collect(),
        _ => named(name, allowed),
    };
    let Some(first) = found.first() else {
        return Err(say!("Nggak ada jendela '{name}' yang kebuka.", "No window '{name}' is open."));
    };
    let shown = if found.len() > 1 && !name.is_empty() {
        name.to_string()
    } else {
        first.title.rsplit(" - ").next().unwrap_or(name).chars().take(60).collect()
    };
    // The last one ends up in front, so go from back to front.
    for open in found.iter().rev() {
        windows::arrange(open.window, how);
    }
    std::thread::sleep(std::time::Duration::from_millis(350));
    if how == Arrange::Minimize && !found.iter().any(|open| windows::is_minimized(open.window)) {
        return Err(say!(
            "{shown} nggak mau dikecilin, mungkin jalan sebagai admin.",
            "{shown} can't be minimized; it may be running as administrator."
        ));
    }
    Ok(match how {
        Arrange::Minimize => say!("{shown} udah gue minimize.", "Minimized {shown}."),
        Arrange::Maximize => say!("{shown} udah gue besarin.", "Maximized {shown}."),
        Arrange::Restore | Arrange::Front => say!("{shown} udah ada di depan.", "{shown} is in front now."),
    })
}

pub fn close(name: &str) -> String {
    let found = matching(name);
    if found.is_empty() {
        return say!("Nggak ada jendela '{name}' yang kebuka.", "No window '{name}' is open.");
    }
    for open in found {
        windows::close(open.window);
    }
    say!("{name} ditutup.", "Closed {name}.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_can_be_closed_but_not_the_desktop() {
        assert!(closable("explorer", "CabinetWClass"));
        assert!(!closable("explorer", "Progman"));
        assert!(!closable("explorer", "Shell_TrayWnd"));
        assert!(!closable("lilo", "x"));
        assert!(closable("chrome", "x"));
    }

    #[test]
    fn windows_are_found_by_what_people_call_them() {
        assert!(is_called("applicationframehost", "Settings", "settings", false));
        assert!(!is_called("applicationframehost", "Settings", "app", false));
        assert!(is_called("chrome", "YouTube - Google Chrome", "chrome", false));
        assert!(is_called("explorer", "Unduhan - File Explorer", "unduhan", true));
        assert!(arrangeable("lilo", "x", "Lilo") && !arrangeable("lilo", "x", "Lilo island"));
        assert!(!arrangeable("lilo", "x", "io.github.bagashns.lilo-siw"));
        assert!(!arrangeable("explorer", "Shell_TrayWnd", ""));
    }

    #[test]
    #[ignore = "opens and closes a folder window"]
    fn a_real_folder_window_closes() {
        let folder = std::env::temp_dir().join(format!("lilo tutup {}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let name = folder.file_name().unwrap().to_string_lossy().into_owned();
        win::open(&folder.to_string_lossy()).unwrap();
        let wait = || std::thread::sleep(std::time::Duration::from_millis(2500));
        wait();
        assert_eq!(matching(&name).len(), 1);
        assert!(!matching("file explorer").is_empty());
        let window = matching(&name)[0].window;
        for (how, minimized) in [(Arrange::Minimize, true), (Arrange::Restore, false), (Arrange::Maximize, false)] {
            println!("{}", arrange(&name, how).unwrap());
            assert_eq!(windows::is_minimized(window), minimized, "{how:?}");
        }
        println!("{}", arrange("", Arrange::Minimize).unwrap());
        assert!(windows::is_minimized(window), "the one in front");
        close(&name);
        wait();
        assert!(matching(&name).is_empty());
        std::fs::remove_dir(folder).unwrap();
    }

    #[test]
    fn files_are_found_by_the_words_in_their_name() {
        let root = std::env::temp_dir().join(format!("lilo-files-{}", std::process::id()));
        let folder = root.join("Machine Learning");
        std::fs::create_dir_all(&folder).unwrap();
        for name in ["Bab3.pdf", "Bab 4.pdf", "bab 3.exe"] {
            std::fs::write(folder.join(name), "").unwrap();
        }
        let found = find("pdf machine learning bab 3", &[folder.to_string_lossy().into_owned()]);
        assert_eq!(found, [folder.join("Bab3.pdf")]);
        std::fs::remove_dir_all(root).unwrap();
    }
}
