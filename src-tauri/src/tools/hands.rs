//! Lilo's eyes and hands, together with everything they must not touch.
//!
//! The model names points in the picture it was shown. Every safeguard is
//! checked here, in code, so it holds even when the model misunderstands or is
//! fooled by something on the screen.

use std::sync::LazyLock;
use std::thread::sleep;
use std::time::Duration;

use regex::Regex;
use serde::Deserialize;

use crate::brain::confirm;
use crate::tools::browser::BROWSERS;
use crate::win::screen::{self, Picture, Settle};
use crate::win::{input, windows};

/// How `act` starts when it only looked. The model must not take it for done.
pub const NOT_DONE: &str = "NOT DONE";
/// Per request.
pub const MAX_ACTIONS: usize = 100;

/// The windows of File Explorer and the desktop. Files can be moved and renamed
/// there, but never deleted, so a misheard sentence can't cost any.
const FILE_WINDOWS: &[&str] = &["CabinetWClass", "ExploreWClass", "Progman", "WorkerW"];
const FILE_LISTS: &[&str] = &["DirectUIHWND", "SysListView32", "SysTreeView32", "Edit"];
const NO_DELETING: &str = "Files can't be deleted through Lilo. Tell the user to delete them themselves.";
const UNCONFIRMED: &str =
    "This deletes something and the user hasn't said yes. Call ask_permission, then end your turn with the question.";
const OFF_LIMITS: &[&str] =
    &["cmd", "powershell", "pwsh", "windowsterminal", "wt", "conhost", "openconsole", "regedit", "mmc", "lilo"];
const WIN_KEYS: &[&str] = &["win", "windows", "super", "meta"];
/// With the Windows key these open the Run box and the admin menu, both of
/// which lead to a terminal.
const TO_TERMINAL: &[&str] = &["r", "x"];
const CLOSING: &[&[&str]] = &[&["alt", "f4"], &["ctrl", "q"]];

fn pattern(text: &str) -> Regex {
    Regex::new(text).expect("the pattern is a constant")
}

static SHELL: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r#"(?i)^\W*(?:\S*[\\/])?(cmd|powershell|pwsh|wscript|cscript|mshta|rundll32|regsvr32|reg|wt|bash|schtasks)(?:\.exe)?\s+[-/\\"'\w]*[-/]"#,
    )
});
/// The name of a button or menu item that deletes. English and Indonesian put the
/// word first, and "Deleted items" is only a place; in the other languages it can
/// stand anywhere.
static DELETES: LazyLock<Regex> = LazyLock::new(|| {
    let first = r"delete|hapus|remove|buang|erase|permanently delete|empty (?:the )?(?:recycle|trash|bin)|kosongkan (?:recycle|keranjang|sampah|tempat)|move to (?:the )?(?:trash|bin|recycle)|pindahkan ke (?:sampah|tempat sampah|keranjang)|padam";
    let anywhere = [
        // Spanish, Portuguese, French, Italian, Romanian
        r"[eé]limin\w*|borrar|borra|suprimir|quitar|vaciar|exclu(?:ir|a|i)|apagar|remover|esvaziar|supprime\w*|effacer|efface|retirer|vider|cancella(?:re)?|rimuov\w*|svuota\w*|[sșş]terge\w*",
        // German, Dutch, Swedish, Danish, Norwegian
        r"l[öo]schen?|gel[öo]scht|entfernen|leeren|verwijder\w*|wissen|ta bort|radera|slet|slett|fjern",
        // Polish, Czech, Slovak, Croatian, Slovenian, Hungarian, Finnish, Estonian, Latvian, Lithuanian
        r"usu[nń]\w*|skasuj|smaza\w*|odstrani\w*|odstr[aá]ni\w*|vymaza\w*|izbri[sš]\w*|obri[sš]\w*|t[öo]rl\w*|poista|kustuta|dz[eē]st|i[sš]trinti",
        // Turkish, Vietnamese, Filipino
        r"sil|kald[ıi]r|x[oó][aá]|burahin|tanggalin",
        // Russian, Ukrainian, Bulgarian, Macedonian, Greek
        r"удал\w*|очистить|видал\w*|изтри\w*|избриши|διαγραφ\w*",
    ]
    .join("|");
    // These don't put spaces between words, or have endings of their own.
    let inside = "删除|刪除|移除|清空|清除|削除|消去|삭제|지우기|비우기|ลบ|حذف|مسح|إزالة|हटा|मिटा|डिलीट|מחק|מחיק|הסר";
    pattern(&format!(r"(?i)^\W*(?:{first})\b|\b(?:{anywhere})\b|{inside}"))
});
/// In File Explorer these lose a file as well.
static REPLACES: LazyLock<Regex> = LazyLock::new(|| {
    let first = r"replace|timpa|ganti file|recycle bin|keranjang sampah";
    let anywhere = r"re+mplaz\w*|sustitu\w*|substitu\w*|remplac\w*|ersetzen|sostitui\w*|vervang\w*|ers[aä]tt\w*|erstatt?\w*|zast[aą]p\w*|nahradit|de[gğ]i[sş]tir|замен\w*|замін\w*|papelera|lixeira|reciclagem|corbeille|papierkorb|cestino|prullenbak|papperskorg\w*|kosz|корзин\w*|кошик";
    let inside = "替换|取代|覆盖|回收站|回收筒|資源回收|置き換え|上書き|ごみ箱|바꾸기|덮어쓰기|휴지통|ถังรีไซเคิล|แทนที่|استبدال|سلة|बदलें|रीसायकल";
    pattern(&format!(r"(?i)^\W*(?:{first})\b|\b(?:{anywhere})\b|{inside}"))
});
/// Enter usually means "send" here.
static CHAT_APPS: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"(?i)whatsapp|telegram|discord|slack|messenger|signal|teams|outlook|gmail|instagram|\bline\b|\bmail\b")
});
static SEND: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"(?i)\b(kirim\w*|send|bales\w*|balas\w*|reply|chat|post\w*|submit|komen\w*|bilangin|kabarin|env[ií]a\w*|envoie\w*|envoyer|sende|senden|schicke?|invia\w*|respond[ea]\w*|отправ\w*)\b|发送|發送|发给|送信|送って|보내",
    )
});

/// One thing to do, as the model writes it.
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Step {
    #[serde(rename = "do")]
    pub kind: String,
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub x2: Option<f64>,
    pub y2: Option<f64>,
    pub text: Option<String>,
    pub keys: Option<String>,
    pub amount: Option<f64>,
    pub seconds: Option<f64>,
}

#[derive(Debug, PartialEq)]
pub enum Trouble {
    /// The user took over or said no. Nothing more may be done.
    Stopped(String),
    /// This step can't be done; the model may try something else.
    Refused(String),
}

fn refuse<T>(why: impl Into<String>) -> Result<T, Trouble> {
    Err(Trouble::Refused(why.into()))
}

#[derive(Clone, Default, Debug)]
pub struct Front {
    pub id: isize,
    pub class: String,
    pub app: String,
    pub admin: bool,
    pub title: String,
}

#[derive(Clone, Default, Debug)]
pub struct Under {
    pub part: String,
    pub class: String,
    pub app: String,
    pub admin: bool,
}

/// The laptop. Tests use a pretend one.
pub trait Desk {
    fn stopped(&self) -> bool;
    fn look(&self) -> Vec<u8>;
    fn wait(&self, before: Option<&[u8]>, how: &Settle);
    fn picture(&self, area: Option<[i64; 4]>) -> Picture;
    fn front(&self) -> Front;
    fn under(&self, spot: input::Spot) -> Under;
    fn password(&self) -> bool;
    /// The name of the button or item at a point, if it has one.
    fn name_at(&self, spot: input::Spot) -> String;
    /// The name of what the keyboard is on, and whether that is a menu.
    fn focused(&self) -> (String, bool);
    fn pause(&self, time: Duration);
    fn click(&self, spot: input::Spot, right: bool, count: u32);
    fn drag(&self, from: input::Spot, to: input::Spot);
    fn scroll(&self, spot: input::Spot, notches: i32);
    fn type_text(&self, text: &str);
    fn press(&self, codes: &[u16]);
}

pub struct Laptop {
    pub taken: &'static (dyn Fn() -> bool + Sync),
}

impl Desk for Laptop {
    fn stopped(&self) -> bool {
        (self.taken)()
    }
    fn look(&self) -> Vec<u8> {
        screen::thumbnail()
    }
    fn wait(&self, before: Option<&[u8]>, how: &Settle) {
        screen::settle(before, how, self.taken, &mut screen::thumbnail);
    }
    fn picture(&self, area: Option<[i64; 4]>) -> Picture {
        screen::picture(area)
    }
    fn front(&self) -> Front {
        let window = windows::front();
        let (app, admin) = windows::owner(window);
        Front { id: window.0 as isize, class: windows::class(window), app, admin, title: windows::title(window) }
    }
    fn under(&self, spot: input::Spot) -> Under {
        let Some((part, window)) = windows::under(spot) else {
            return Under::default();
        };
        let (app, admin) = windows::owner(window);
        Under { part: windows::class(part), class: windows::class(window), app, admin }
    }
    fn password(&self) -> bool {
        windows::in_password_field()
    }
    fn name_at(&self, spot: input::Spot) -> String {
        windows::name_at(spot)
    }
    fn focused(&self) -> (String, bool) {
        windows::focused()
    }
    fn pause(&self, time: Duration) {
        sleep(time);
    }
    fn click(&self, spot: input::Spot, right: bool, count: u32) {
        if input::glide(spot, 120, self.taken) {
            sleep(Duration::from_millis(30));
            input::click(right, count);
        }
    }
    fn drag(&self, from: input::Spot, to: input::Spot) {
        if input::glide(from, 120, self.taken) {
            input::hold(false, true);
            input::glide(to, 350, self.taken);
            input::hold(false, false);
        }
    }
    fn scroll(&self, spot: input::Spot, notches: i32) {
        if input::glide(spot, 120, self.taken) {
            input::scroll(notches);
        }
    }
    fn type_text(&self, text: &str) {
        input::type_text(text, self.taken);
    }
    fn press(&self, codes: &[u16]) {
        input::chord(codes);
    }
}

/// "ctrl+l" → the key names and codes. Dangerous ones are refused.
fn chord(keys: &str) -> Result<(Vec<String>, Vec<u16>), Trouble> {
    let names: Vec<String> = keys.split('+').map(|k| k.trim().to_lowercase()).filter(|k| !k.is_empty()).collect();
    let has = |name: &str| names.iter().any(|n| n == name);
    if names.is_empty() {
        return refuse("No keys were given.");
    }
    if WIN_KEYS.iter().any(|key| has(key)) && TO_TERMINAL.iter().any(|key| has(key)) {
        return refuse("Win+R and Win+X are off limits; open apps with open_app.");
    }
    if CLOSING.iter().any(|keys| keys.iter().all(|key| has(key))) {
        return refuse("To close an app or a tab, use close_window.");
    }
    let mut codes = Vec::new();
    for name in &names {
        match input::code_of(name) {
            Some(code) => codes.push(code),
            None => return refuse(format!("Unknown key '{name}'.")),
        }
    }
    Ok((names, codes))
}

/// Several lines become type, Enter, type, ... so every Enter is still checked.
fn lines(step: Step) -> Vec<Step> {
    let text = step.text.clone().unwrap_or_default().replace("\r\n", "\n").replace('\r', "\n");
    if step.kind != "type" || !text.contains('\n') {
        return vec![step];
    }
    let mut parts = Vec::new();
    for (number, line) in text.split('\n').enumerate() {
        if number > 0 {
            parts.push(Step { kind: "key".into(), keys: Some("enter".into()), ..Step::default() });
        }
        if !line.is_empty() {
            parts.push(Step { kind: "type".into(), text: Some(line.into()), ..Step::default() });
        }
    }
    parts
}

/// Whether these keys delete what is selected. Ctrl+D does so in File Explorer.
fn deletes(keys: &[String], in_files: bool) -> bool {
    let has = |name: &str| keys.iter().any(|key| key == name);
    has("delete") || has("del") || (in_files && has("ctrl") && has("d"))
}

pub struct Hands<D: Desk> {
    pub desk: D,
    /// Everything the user said for this task.
    said: Box<dyn Fn() -> String>,
    /// The screen just before something was opened.
    pub opening: Option<Vec<u8>>,
    /// The window in front in the last picture the model saw.
    pub seen: Option<isize>,
    size: (u32, u32),
    actions: usize,
    /// Whether the user said yes to what Lilo asked before.
    allowed: Box<dyn Fn() -> bool>,
    /// A question was asked, so nothing more happens until it is answered.
    asked: bool,
    ended: bool,
}

impl<D: Desk> Hands<D> {
    pub fn new(desk: D, said: impl Fn() -> String + 'static, allowed: impl Fn() -> bool + 'static) -> Self {
        Self {
            desk,
            said: Box::new(said),
            opening: None,
            seen: None,
            size: (1, 1),
            actions: 0,
            allowed: Box::new(allowed),
            asked: false,
            ended: false,
        }
    }

    fn check(&mut self) -> Result<(), Trouble> {
        if self.ended || self.desk.stopped() {
            self.ended = true;
            return Err(Trouble::Stopped("The user took over the mouse or keyboard.".into()));
        }
        Ok(())
    }

    /// A note about the screen and its picture, once it holds still.
    pub fn view(&mut self, area: Option<[i64; 4]>) -> Result<(String, String), Trouble> {
        self.check()?;
        match self.opening.take() {
            Some(before) => self.desk.wait(Some(&before), &Settle::OPENING),
            None => self.desk.wait(None, &Settle::STEP),
        }
        let picture = self.desk.picture(area);
        self.size = picture.size;
        let window = self.desk.front();
        self.seen = Some(window.id);
        let about = if area.is_some() {
            "This is an enlarged part; points to click are still those of the full picture.".to_string()
        } else {
            format!("The picture is {}x{}.", self.size.0, self.size.1)
        };
        Ok((format!("Window in front: {}. {about}", window.app), picture.data))
    }

    fn guard_spot(&self, kind: &str, spot: input::Spot) -> Result<(), Trouble> {
        let under = self.desk.under(spot);
        if OFF_LIMITS.contains(&under.app.as_str()) {
            return refuse("Lilo isn't allowed to control that app.");
        }
        if under.admin {
            return refuse("That runs as administrator, so the user has to do it.");
        }
        if kind == "scroll" {
            return Ok(());
        }
        let name = self.desk.name_at(spot);
        if under.app == "explorer" {
            // A button that won't say what it does could be the bin.
            let listed = FILE_LISTS.contains(&under.part.as_str()) || under.class == "Shell_TrayWnd";
            let unknown = name.trim().is_empty() && !listed;
            if unknown || DELETES.is_match(&name) || REPLACES.is_match(&name) {
                return refuse(NO_DELETING);
            }
        } else if DELETES.is_match(&name) && !(self.allowed)() {
            return refuse(UNCONFIRMED);
        }
        Ok(())
    }

    fn guard_typing(&self, text: &str, keys: &[String]) -> Result<(), Trouble> {
        let window = self.desk.front();
        if Some(window.id) != self.seen {
            return refuse("Another window came to the front, so nothing was typed. Look at the picture first.");
        }
        if OFF_LIMITS.contains(&window.app.as_str()) {
            return refuse("Lilo isn't allowed to control that app.");
        }
        if window.admin {
            return refuse("That runs as administrator, so the user has to do it.");
        }
        let has = |name: &str| keys.iter().any(|key| key == name);
        if has("ctrl") && has("w") && !BROWSERS.contains(&window.app.as_str()) {
            return refuse("To close an app, use close_window.");
        }
        let in_files = window.app == "explorer" || FILE_WINDOWS.contains(&window.class.as_str());
        if deletes(keys, in_files) {
            if in_files {
                return refuse(NO_DELETING);
            }
            if !(self.allowed)() {
                return refuse(UNCONFIRMED);
            }
        }
        let (name, menu) = self.desk.focused();
        if in_files && menu {
            // In a menu a letter picks an item, and D is Delete.
            let steps = ["up", "down", "left", "right", "esc", "escape", "tab"];
            let picks = !text.is_empty() || keys.iter().any(|key| !steps.contains(&key.as_str()));
            let enter = text.is_empty() && keys.iter().all(|key| key == "enter" || key == "return");
            if picks && (!enter || name.is_empty() || DELETES.is_match(&name)) {
                return refuse("Choose from the menu by clicking, not with letters. Files can't be deleted.");
            }
        }
        let presses = keys.iter().any(|key| matches!(key.as_str(), "enter" | "return" | "space"));
        if presses && DELETES.is_match(&name) && !(self.allowed)() {
            return refuse(UNCONFIRMED);
        }
        let letters = !text.is_empty() || keys.iter().any(|key| key.chars().count() == 1);
        if letters && self.desk.password() {
            return refuse("That is a password field; let the user fill it in.");
        }
        if SHELL.is_match(text) {
            return refuse("That looks like a terminal command, so it wasn't typed.");
        }
        let enter = keys.iter().any(|key| key == "enter" || key == "return");
        if enter
            && !(self.allowed)()
            && CHAT_APPS.is_match(&format!("{} {}", window.app, window.title))
            && !SEND.is_match(&(self.said)())
        {
            return refuse(
                "Enter in a messaging app sends, and the user hasn't asked to send. Call ask_permission and name the message and who gets it.",
            );
        }
        Ok(())
    }

    /// Notes what Lilo wants to do. The user answers with their next words.
    pub fn permission(&mut self, what: &str) -> String {
        if (self.allowed)() {
            return "The user has said yes, so do it. Only what was named.".into();
        }
        log::info!("asks permission: {what}");
        confirm::ask(what);
        self.asked = true;
        "Not yet. END this turn now with one question to the user, in their language, that says exactly what will be done, such as 'Shall I delete the 12 lines on this chart?'. Do nothing else."
            .into()
    }

    fn point(&self, x: Option<f64>, y: Option<f64>) -> Result<input::Spot, Trouble> {
        let (Some(x), Some(y)) = (x, y) else {
            return refuse("No point was given.");
        };
        let (width, height) = (f64::from(self.size.0), f64::from(self.size.1));
        if !(0.0..=width).contains(&x) || !(0.0..=height).contains(&y) {
            return refuse(format!("The point {x},{y} is outside the picture of {width}x{height}."));
        }
        Ok((x / width, y / height))
    }

    fn perform(&mut self, step: &Step) -> Result<(), Trouble> {
        let kind = step.kind.as_str();
        if kind == "wait" {
            let seconds = step.seconds.unwrap_or(1.0).clamp(0.1, 5.0);
            self.desk.pause(Duration::from_secs_f64(seconds));
            return Ok(());
        }
        if self.actions >= MAX_ACTIONS {
            return refuse(format!(
                "The limit of {MAX_ACTIONS} actions for one request is used up. Stop and say how far you got."
            ));
        }
        let before = self.desk.look();
        match kind {
            "click" | "double_click" | "right_click" => {
                let spot = self.point(step.x, step.y)?;
                let right = kind == "right_click";
                let count = if kind == "double_click" { 2 } else { 1 };
                self.guard_spot("click", spot)?;
                self.desk.click(spot, right, count);
            }
            "drag" => {
                let (from, to) = (self.point(step.x, step.y)?, self.point(step.x2, step.y2)?);
                self.guard_spot("drag", from)?;
                self.guard_spot("drag", to)?;
                self.desk.drag(from, to);
            }
            "scroll" => {
                let spot = if step.x.is_some() { self.point(step.x, step.y)? } else { (0.5, 0.5) };
                self.guard_spot("scroll", spot)?;
                self.desk.scroll(spot, step.amount.unwrap_or(5.0).clamp(-20.0, 20.0) as i32);
            }
            "type" => {
                let text = step.text.clone().unwrap_or_default();
                self.guard_typing(&text, &[])?;
                self.desk.type_text(&text);
            }
            "key" => {
                let (names, codes) = chord(step.keys.as_deref().unwrap_or_default())?;
                self.guard_typing("", &names)?;
                self.desk.press(&codes);
            }
            other => return refuse(format!("Unknown action '{other}'.")),
        }
        self.actions += 1;
        self.check()?;
        self.desk.wait(Some(&before), &Settle::STEP);
        Ok(())
    }

    /// Several steps in a row, up to the first one that fails.
    pub fn act(&mut self, steps: Vec<Step>) -> Result<(String, String), Trouble> {
        self.check()?;
        if self.asked && !(self.allowed)() {
            return refuse("The user hasn't answered yet. End your turn with the question.");
        }
        if self.opening.is_some() || self.seen.is_none() {
            // Guessed points and typing could land in someone's document.
            let (note, picture) = self.view(None)?;
            let note = format!(
                "{NOT_DONE}: your steps were NOT carried out, because the screen has just changed. Look at this picture, then call act again. {note}"
            );
            return Ok((note, picture));
        }
        let steps: Vec<Step> = steps.into_iter().flat_map(lines).take(MAX_ACTIONS).collect();
        let mut notes = Vec::new();
        for (number, step) in steps.iter().enumerate() {
            self.check()?;
            let name = format!("{}. {}", number + 1, step.kind);
            match self.perform(step) {
                Ok(()) => notes.push(format!("{name}: ok")),
                Err(Trouble::Refused(why)) => {
                    notes.push(format!("{name}: FAILED, {why} The steps after it were not carried out."));
                    break;
                }
                Err(stop) => return Err(stop),
            }
        }
        let (note, picture) = self.view(None)?;
        notes.push(note);
        Ok((notes.join("\n"), picture))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use super::*;

    #[derive(Default)]
    struct Fake {
        front: RefCell<Front>,
        under: RefCell<Under>,
        done: RefCell<Vec<String>>,
        taken: Cell<bool>,
        password: Cell<bool>,
        name: RefCell<String>,
        focused: RefCell<(String, bool)>,
    }

    impl Fake {
        fn note(&self, what: String) {
            self.done.borrow_mut().push(what);
        }
    }

    impl Desk for Fake {
        fn stopped(&self) -> bool {
            self.taken.get()
        }
        fn look(&self) -> Vec<u8> {
            Vec::new()
        }
        fn wait(&self, _: Option<&[u8]>, _: &Settle) {}
        fn picture(&self, _: Option<[i64; 4]>) -> Picture {
            Picture { data: "gambar".into(), size: (1280, 800) }
        }
        fn front(&self) -> Front {
            self.front.borrow().clone()
        }
        fn under(&self, _: input::Spot) -> Under {
            self.under.borrow().clone()
        }
        fn password(&self) -> bool {
            self.password.get()
        }
        fn name_at(&self, _: input::Spot) -> String {
            self.name.borrow().clone()
        }
        fn focused(&self) -> (String, bool) {
            self.focused.borrow().clone()
        }
        fn pause(&self, _: Duration) {}
        fn click(&self, spot: input::Spot, right: bool, count: u32) {
            self.note(format!("click {} {} {right} {count}", spot.0, spot.1));
        }
        fn drag(&self, _: input::Spot, _: input::Spot) {
            self.note("drag".into());
        }
        fn scroll(&self, _: input::Spot, notches: i32) {
            self.note(format!("scroll {notches}"));
        }
        fn type_text(&self, text: &str) {
            self.note(format!("type {text}"));
        }
        fn press(&self, codes: &[u16]) {
            self.note(format!("press {codes:?}"));
        }
    }

    fn make(said: &'static str, app: &str, class: &str) -> Hands<Fake> {
        let desk = Fake::default();
        *desk.front.borrow_mut() = Front { id: 1, app: app.into(), class: class.into(), ..Front::default() };
        *desk.under.borrow_mut() = Under { app: app.into(), class: class.into(), ..Under::default() };
        let mut hands = Hands::new(desk, move || said.to_string(), || false);
        hands.view(None).unwrap();
        hands
    }

    fn step(json: &str) -> Step {
        serde_json::from_str(json).unwrap()
    }

    fn act(hands: &mut Hands<Fake>, steps: &[&str]) -> String {
        hands.act(steps.iter().map(|s| step(s)).collect()).unwrap().0
    }

    const CLICK: &str = r#"{"do":"click","x":640,"y":200}"#;

    #[test]
    fn points_come_from_the_picture_the_model_saw() {
        let mut hands = make("", "chrome", "Chrome");
        act(&mut hands, &[CLICK]);
        assert_eq!(*hands.desk.done.borrow(), ["click 0.5 0.25 false 1"]);
        assert!(act(&mut hands, &[r#"{"do":"click","x":5000,"y":1}"#]).contains("FAILED"));
    }

    #[test]
    fn a_failed_step_stops_the_rest() {
        let mut hands = make("", "chrome", "Chrome");
        let notes = act(&mut hands, &[CLICK, r#"{"do":"key","keys":"win+r"}"#, CLICK]);
        assert!(notes.contains("2. key: FAILED"));
        assert_eq!(hands.desk.done.borrow().len(), 1);
    }

    #[test]
    fn nothing_is_done_before_a_new_window_was_seen() {
        let mut hands = make("", "chrome", "Chrome");
        hands.opening = Some(Vec::new());
        assert!(act(&mut hands, &[CLICK]).contains("NOT DONE"));
        assert!(hands.desk.done.borrow().is_empty());
        act(&mut hands, &[CLICK]);
        assert_eq!(hands.desk.done.borrow().len(), 1);
    }

    #[test]
    fn typing_stops_when_another_window_came_to_the_front() {
        let mut hands = make("", "notepad", "Notepad");
        hands.desk.front.borrow_mut().id = 2;
        assert!(act(&mut hands, &[r#"{"do":"type","text":"halo"}"#]).contains("FAILED"));
        assert!(hands.desk.done.borrow().is_empty());
    }

    #[test]
    fn taking_over_ends_all_control() {
        let mut hands = make("", "chrome", "Chrome");
        hands.desk.taken.set(true);
        assert!(matches!(hands.act(vec![step(CLICK)]), Err(Trouble::Stopped(_))));
        hands.desk.taken.set(false);
        assert!(matches!(hands.act(vec![step(CLICK)]), Err(Trouble::Stopped(_))));
        assert!(hands.desk.done.borrow().is_empty());
    }

    #[test]
    fn risky_input_is_refused() {
        for risky in [
            r#"{"do":"key","keys":"win+r"}"#,
            r#"{"do":"key","keys":"alt+f4"}"#,
            r#"{"do":"key","keys":"win+x"}"#,
            r#"{"do":"type","text":"cmd /c del x"}"#,
            r#"{"do":"type","text":"powershell -c ls"}"#,
        ] {
            let mut hands = make("", "chrome", "Chrome");
            assert!(act(&mut hands, &[risky]).contains("FAILED"), "{risky}");
            assert!(hands.desk.done.borrow().is_empty(), "{risky}");
        }
        let mut hands = make("", "chrome", "Chrome");
        assert!(act(&mut hands, &[r#"{"do":"type","text":"tutorial powershell"}"#]).contains("ok"));
    }

    #[test]
    fn passwords_admin_programs_and_terminals_are_left_alone() {
        let mut hands = make("", "chrome", "Chrome");
        hands.desk.password.set(true);
        assert!(act(&mut hands, &[r#"{"do":"type","text":"x"}"#]).contains("password"));
        for app in ["windowsterminal", "lilo"] {
            let mut hands = make("", app, "x");
            assert!(act(&mut hands, &[CLICK]).contains("FAILED"));
        }
        let mut hands = make("", "taskmgr", "x");
        hands.desk.under.borrow_mut().admin = true;
        assert!(act(&mut hands, &[CLICK]).contains("admin"));
    }

    #[test]
    fn the_windows_key_and_closing_a_tab_are_fine() {
        let mut hands = make("", "chrome", "Chrome");
        for keys in ["win", "win+d", "ctrl+w"] {
            assert!(act(&mut hands, &[&format!(r#"{{"do":"key","keys":"{keys}"}}"#)]).contains("ok"), "{keys}");
        }
        let mut hands = make("", "winword", "x");
        assert!(act(&mut hands, &[r#"{"do":"key","keys":"ctrl+w"}"#]).contains("FAILED"));
    }

    const EXPLORER: &str = "CabinetWClass";

    #[test]
    fn files_can_be_moved_and_renamed_but_never_deleted() {
        // (part, name of what is there, step, allowed)
        for (part, name, wanted, fine) in [
            ("DirectUIHWND", "foto.jpg", r#"{"do":"click","x":5,"y":5}"#, true),
            ("DirectUIHWND", "foto.jpg", r#"{"do":"right_click","x":5,"y":5}"#, true),
            ("DirectUIHWND", "foto.jpg", r#"{"do":"drag","x":5,"y":5,"x2":9,"y2":9}"#, true),
            ("DirectUIHWND", "", r#"{"do":"click","x":5,"y":5}"#, true),
            ("x", "Rename", r#"{"do":"click","x":5,"y":5}"#, true),
            ("x", "", r#"{"do":"key","keys":"f2"}"#, true),
            ("x", "", r#"{"do":"key","keys":"ctrl+x"}"#, true),
            ("x", "", r#"{"do":"type","text":"liburan"}"#, true),
            ("x", "Delete (Del)", r#"{"do":"click","x":5,"y":5}"#, false),
            ("x", "Hapus", r#"{"do":"click","x":5,"y":5}"#, false),
            ("x", "Replace the file in the destination", r#"{"do":"click","x":5,"y":5}"#, false),
            ("DirectUIHWND", "Recycle Bin", r#"{"do":"drag","x":5,"y":5,"x2":9,"y2":9}"#, false),
            ("x", "", r#"{"do":"click","x":5,"y":5}"#, false),
            ("x", "", r#"{"do":"key","keys":"delete"}"#, false),
            ("x", "", r#"{"do":"key","keys":"shift+delete"}"#, false),
            ("x", "", r#"{"do":"key","keys":"ctrl+d"}"#, false),
        ] {
            let mut hands = make("hapus semua gambar gue", "explorer", EXPLORER);
            hands.allowed = Box::new(|| true); // a yes doesn't unlock this
            hands.desk.under.borrow_mut().part = part.into();
            *hands.desk.name.borrow_mut() = name.into();
            assert_eq!(!act(&mut hands, &[wanted]).contains("FAILED"), fine, "{part} {name} {wanted}");
            assert_eq!(hands.desk.done.borrow().len(), usize::from(fine), "{part} {name} {wanted}");
        }
    }

    #[test]
    fn delete_is_known_in_the_languages_of_the_world() {
        for name in [
            "Delete",
            "Hapus",
            "Eliminar",
            "Borrar mensaje",
            "Excluir",
            "Apagar",
            "Supprimer",
            "Vider la corbeille",
            "Löschen",
            "Nachricht löschen",
            "Entfernen",
            "Elimina",
            "Cancella chat",
            "Verwijderen",
            "Usuń",
            "Smazat",
            "Törlés",
            "Sil",
            "Xóa",
            "Ta bort",
            "Slet",
            "Poista",
            "Удалить",
            "Удалить у всех",
            "Видалити",
            "Διαγραφή",
            "删除",
            "确认删除",
            "刪除",
            "削除",
            "メッセージを削除",
            "삭제",
            "ลบ",
            "حذف",
            "मिटाएं",
            "हटाएं",
            "מחק",
        ] {
            assert!(DELETES.is_match(name), "{name}");
        }
        for name in [
            "Cancel",
            "Cancelar",
            "Annuler",
            "Abbrechen",
            "Annulla",
            "Deleted items",
            "Save",
            "Speichern",
            "Search",
            "Buscar",
            "Silent mode",
            "Silver",
            "Tom",
            "Play",
            "Pause",
            "Kirim",
            "Batal",
            "取消",
            "保存",
            "キャンセル",
            "저장",
            "ยกเลิก",
            "إلغاء",
            "Отмена",
            "Selesai",
            "Slack",
            "Kosong",
        ] {
            assert!(!DELETES.is_match(name), "{name}");
        }
        for name in
            ["Reemplazar el archivo", "Datei im Ziel ersetzen", "Papierkorb", "替换目标中的文件", "ごみ箱", "Корзина"]
        {
            assert!(REPLACES.is_match(name), "{name}");
        }
    }

    #[test]
    fn a_menu_letter_cannot_pick_delete() {
        for (focus, wanted, fine) in [
            ("Open", r#"{"do":"type","text":"d"}"#, false),
            ("Open", r#"{"do":"key","keys":"d"}"#, false),
            ("Delete", r#"{"do":"key","keys":"enter"}"#, false),
            ("Rename", r#"{"do":"key","keys":"enter"}"#, true),
            ("Open", r#"{"do":"key","keys":"down"}"#, true),
        ] {
            let mut hands = make("", "explorer", EXPLORER);
            *hands.desk.focused.borrow_mut() = (focus.into(), true);
            assert_eq!(!act(&mut hands, &[wanted]).contains("FAILED"), fine, "{focus} {wanted}");
        }
    }

    #[test]
    fn deleting_elsewhere_needs_a_yes() {
        let delete = r#"{"do":"key","keys":"delete"}"#;
        let mut hands = make("hapus semuanya", "chrome", "Chrome");
        assert!(act(&mut hands, &[delete]).contains("ask_permission"));
        *hands.desk.name.borrow_mut() = "Hapus gambar".into();
        assert!(act(&mut hands, &[CLICK]).contains("ask_permission"));
        assert!(hands.desk.done.borrow().is_empty());
        // After asking, nothing else happens until there is an answer.
        assert!(hands.permission("Hapus 3 garis").contains("END"));
        assert!(matches!(hands.act(vec![step(CLICK)]), Err(Trouble::Refused(_))));
        hands.allowed = Box::new(|| true);
        assert!(!act(&mut hands, &[CLICK, delete]).contains("FAILED"));
        assert_eq!(hands.desk.done.borrow().len(), 2);
    }

    #[test]
    fn sending_a_message_needs_the_users_own_words() {
        let message = r#"{"do":"type","text":"halo\napa kabar"}"#;
        let mut hands = make("ketik halo di WhatsApp", "whatsapp", "x");
        assert!(act(&mut hands, &[message]).contains("FAILED"));
        assert_eq!(*hands.desk.done.borrow(), ["type halo"]);
        let mut hands = make("kirim", "whatsapp", "x");
        act(&mut hands, &[message]);
        assert_eq!(*hands.desk.done.borrow(), ["type halo", "press [13]", "type apa kabar"]);
    }

    #[test]
    fn actions_are_limited() {
        let mut hands = make("", "chrome", "Chrome");
        hands.actions = MAX_ACTIONS;
        assert!(act(&mut hands, &[CLICK]).contains("limit"));
    }
}
