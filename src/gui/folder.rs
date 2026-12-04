//! Asking the operating system for a folder.
//!
//! Deliberately no crate for this. The Rust file-dialog crates are fine on
//! macOS, where they wrap the one panel there is, but on Linux they pull in a
//! D-Bus and portal stack that would end up in the build for the sake of a
//! dialog this program opens perhaps twice in its life. Every platform already
//! ships a command that shows its own native picker, and shelling out to it
//! costs one process and no dependencies.
//!
//! The call blocks until the person answers, so it never runs on the thread
//! drawing the window — see `GuiApp::ask_for_folder`.
//!
//! On Linux that command is whichever of a few helpers is installed, and a
//! lean desktop — a Wayland compositor on its own — may have none of them.
//! Then the path is typed into the window instead: the waiting thread hands
//! the question to the window ([`Typing`]) and waits for what is typed, so
//! every caller gets its answer the way it would from a picker.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::mpsc::{self, Sender};
use std::sync::{Mutex, OnceLock};

use eframe::egui;

use super::tagedit::Entry;
use super::GuiApp;

/// What a picker is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    Folder,
    File,
    /// One file or more.
    Files,
}

impl Pick {
    /// Whether a typed path is the kind of thing asked for.
    fn fits(self, path: &Path) -> bool {
        match self {
            Pick::Folder => path.is_dir(),
            Pick::File | Pick::Files => path.is_file(),
        }
    }
}

/// What a picker answered: whether it was answered at all, and the text it
/// printed — a path a line.
struct Reply {
    ok: bool,
    text: String,
}

impl Reply {
    fn of(output: std::io::Result<Output>) -> Self {
        match output {
            Ok(out) => Reply { ok: out.status.success(), text: String::from_utf8_lossy(&out.stdout).into_owned() },
            Err(_) => Reply { ok: false, text: String::new() },
        }
    }
}

/// The Linux helpers, in the order they are tried, with what each is told:
/// zenity on GNOME and most others, kdialog on KDE, yad and qarma where
/// someone chose a lighter one.
fn helpers(pick: Pick, prompt: &str) -> Vec<(&'static str, Vec<String>)> {
    let own = |args: &[&str]| args.iter().map(|a| a.to_string()).collect::<Vec<_>>();
    let titled = |args: &[&str]| {
        let mut all = own(args);
        all.extend(["--title".to_string(), prompt.to_string()]);
        all
    };
    let gtk = match pick {
        Pick::Folder => titled(&["--file-selection", "--directory"]),
        Pick::File => titled(&["--file-selection"]),
        Pick::Files => titled(&["--file-selection", "--multiple", "--separator", "\n"]),
    };
    let yad = match pick {
        Pick::Folder => titled(&["--file", "--directory"]),
        Pick::File => titled(&["--file"]),
        Pick::Files => titled(&["--file", "--multiple", "--separator", "\n"]),
    };
    let kde = match pick {
        Pick::Folder => own(&["--getexistingdirectory", "."]),
        Pick::File => own(&["--getopenfilename", "."]),
        Pick::Files => own(&["--getopenfilename", ".", "--multiple", "--separate-output"]),
    };
    vec![("zenity", gtk.clone()), ("kdialog", kde), ("yad", yad), ("qarma", gtk)]
}

/// The first helper that is there, asked; a cancel in it is a cancel, not a
/// reason to try the next one. With none of them there, the window asks.
fn linux(pick: Pick, prompt: &str) -> Reply {
    for (program, args) in helpers(pick, prompt) {
        match Command::new(program).args(&args).output() {
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            other => return Reply::of(other),
        }
    }
    typed(pick, prompt)
}

/// A path to be typed into the window, because no picker is there: what it
/// is for, what kind of thing it has to be, and where the answer goes —
/// `None` for cancelled.
pub struct Typing {
    pub prompt: String,
    pub pick: Pick,
    reply: Sender<Option<String>>,
}

/// The question waiting for the window to take it up. One at a time: the
/// window asks one thing at a time.
static WAITING: Mutex<Option<Typing>> = Mutex::new(None);

/// The window, to be woken when a question arrives — it may be asleep
/// between frames.
static WINDOW: OnceLock<egui::Context> = OnceLock::new();

/// Called once with the window's context, so a question can wake it.
pub fn wake_with(ctx: &egui::Context) {
    let _ = WINDOW.set(ctx.clone());
}

/// Hand the question to the window and wait for its answer. Without a
/// window there is nobody to ask, and that is a cancel.
fn typed(pick: Pick, prompt: &str) -> Reply {
    let Some(window) = WINDOW.get() else {
        return Reply { ok: false, text: String::new() };
    };
    let (tx, rx) = mpsc::channel();
    if let Ok(mut waiting) = WAITING.lock() {
        *waiting = Some(Typing { prompt: prompt.to_string(), pick, reply: tx });
    }
    window.request_repaint();
    match rx.recv() {
        Ok(Some(text)) => Reply { ok: true, text },
        _ => Reply { ok: false, text: String::new() },
    }
}

/// A typed path as the file system takes it: `~` is the home folder,
/// spaces around it are not part of it, nor is a slash at its end — tab
/// leaves one, and the same folder must not be kept twice under two
/// spellings.
fn expanded(text: &str) -> PathBuf {
    let text = text.trim();
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let path = match (text.strip_prefix('~'), home) {
        (Some(rest), Some(home)) if rest.is_empty() || rest.starts_with('/') => {
            home.join(rest.trim_start_matches('/'))
        }
        _ => PathBuf::from(text),
    };
    path.components().collect()
}

/// The home folder written as `~`, the way a path is offered to be typed on.
fn tilded(path: &Path) -> String {
    let text = path.display().to_string();
    match std::env::var_os("HOME").map(PathBuf::from) {
        Some(home) if path.starts_with(&home) => format!("~{}", &text[home.display().to_string().len()..]),
        _ => text,
    }
}

/// What tab makes of a path being typed: the last part filled in as far as
/// everything it could still be agrees, and a `/` after a folder once only
/// one is left. Hidden names only when a dot has been typed; files only
/// where a file is asked for. `None` when nothing matches.
fn completed(text: &str, pick: Pick) -> Option<String> {
    let (dir_part, start) = match text.rfind('/') {
        Some(i) => (&text[..=i], &text[i + 1..]),
        None => ("", text),
    };
    let dir = if dir_part.is_empty() { expanded(".") } else { expanded(dir_part) };
    let mut names: Vec<(String, bool)> = std::fs::read_dir(&dir)
        .ok()?
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let is_dir = e.path().is_dir();
            let wanted = is_dir || pick != Pick::Folder;
            let shown = !name.starts_with('.') || start.starts_with('.');
            (name.starts_with(start) && wanted && shown).then_some((name, is_dir))
        })
        .collect();
    names.sort();
    let first = &names.first()?.0;
    let shared = names.iter().map(|(name, _)| shared_len(first, name)).min().unwrap_or(0);
    let mut out = format!("{dir_part}{}", &first[..shared]);
    if names.len() == 1 && names[0].1 {
        out.push('/');
    }
    Some(out)
}

/// How many bytes at the start of `a` and `b` are the same.
fn shared_len(a: &str, b: &str) -> usize {
    a.char_indices()
        .zip(b.chars())
        .take_while(|((_, x), y)| x == y)
        .last()
        .map_or(0, |((i, x), _)| i + x.len_utf8())
}

/// The window's side of it: the field, and the question it answers.
pub struct PathForm {
    pub entry: Entry,
    typing: Typing,
}

impl PathForm {
    pub fn pick(&self) -> Pick {
        self.typing.pick
    }

    pub fn prompt(&self) -> &str {
        &self.typing.prompt
    }
}

impl GuiApp {
    /// Take up a question a picker thread left, if there is one. A folder
    /// asked for from the menu, while the menu is open, gets a field there;
    /// anything else — a picture, a list of stations — is answered with a
    /// cancel and a word on what is missing, as there is no place for a
    /// field where it was asked.
    pub(in crate::gui) fn take_up_typing(&mut self) {
        let Some(typing) = WAITING.lock().ok().and_then(|mut w| w.take()) else {
            return;
        };
        let from_the_menu = self.is_picking() || self.picking_sync_folder();
        if typing.pick == Pick::Folder && from_the_menu && self.menu_open {
            let home = std::env::var_os("HOME").map(PathBuf::from);
            let start = home.map_or_else(|| "/".to_string(), |h| format!("{}/", tilded(&h)));
            self.path_form = Some(PathForm { entry: Entry::new(start), typing });
        } else {
            let _ = typing.reply.send(None);
            self.set_status(tr!("kein dateidialog gefunden – zenity oder kdialog installieren"));
        }
    }

    /// The path typed, handed back if it is what was asked for; if not, the
    /// field stays open and the status says why.
    pub fn answer_path_form(&mut self) {
        let Some(form) = self.path_form.as_ref() else {
            return;
        };
        let path = expanded(form.entry.text());
        if !path.exists() {
            self.set_status(tr!("den pfad gibt es nicht"));
            return;
        }
        if !form.pick().fits(&path) {
            self.set_status(match form.pick() {
                Pick::Folder => tr!("das ist kein ordner"),
                Pick::File | Pick::Files => tr!("das ist keine datei"),
            });
            return;
        }
        if let Some(form) = self.path_form.take() {
            let _ = form.typing.reply.send(Some(path.display().to_string()));
        }
    }

    /// Put the field away, and tell the waiting thread it was cancelled.
    pub fn cancel_path_form(&mut self) {
        if let Some(form) = self.path_form.take() {
            let _ = form.typing.reply.send(None);
        }
    }

    /// Keys while the field is open: it has all of them, as last.fm's
    /// fields do. Tab fills in the path as a shell does.
    pub(in crate::gui) fn handle_path_keys(&mut self, ctx: &egui::Context) {
        use egui::{Key, Modifiers};
        const NONE: Modifiers = Modifiers::NONE;
        let taken = |m: Modifiers, k: Key| -> usize { ctx.input_mut(|i| i.count_and_consume_key(m, k)) };
        let pressed = |m: Modifiers, k: Key| -> bool { ctx.input_mut(|i| i.consume_key(m, k)) };

        if pressed(NONE, Key::Escape) {
            self.cancel_path_form();
            return;
        }
        if pressed(NONE, Key::Enter) {
            self.answer_path_form();
            return;
        }
        let cleared = pressed(Modifiers::COMMAND, Key::Backspace);
        let mark = pressed(Modifiers::COMMAND, Key::A);
        let tabs = taken(NONE, Key::Tab);
        let typed = super::typed(ctx, false);
        let Some(form) = self.path_form.as_mut() else {
            return;
        };
        if cleared {
            form.entry.clear();
        }
        if mark {
            form.entry.mark_all();
        }
        for _ in 0..taken(Modifiers::ALT, Key::Backspace) {
            form.entry.backspace_word();
        }
        for _ in 0..taken(NONE, Key::ArrowLeft) {
            form.entry.left();
        }
        for _ in 0..taken(NONE, Key::ArrowRight) {
            form.entry.right();
        }
        if pressed(NONE, Key::Home) || pressed(NONE, Key::ArrowUp) {
            form.entry.home();
        }
        if pressed(NONE, Key::End) || pressed(NONE, Key::ArrowDown) {
            form.entry.end();
        }
        for _ in 0..taken(NONE, Key::Backspace) {
            form.entry.backspace();
        }
        for _ in 0..taken(NONE, Key::Delete) {
            form.entry.delete();
        }
        if !typed.is_empty() {
            form.entry.insert(&typed);
        }
        if tabs > 0 {
            if let Some(longer) = completed(form.entry.text(), form.pick()) {
                form.entry = Entry::new(longer);
            }
        }
    }
}

/// What comes back from a picker that was cancelled, on each platform, so a
/// cancel reads as "no folder" rather than as an error.
fn parse_reply(status_ok: bool, stdout: &str) -> Option<PathBuf> {
    if !status_ok {
        return None;
    }
    let line = stdout.lines().next()?.trim();
    if line.is_empty() {
        return None;
    }
    let path = PathBuf::from(line);
    path.is_dir().then_some(path)
}

/// Show the platform's own folder picker. `None` means cancelled.
pub fn ask(prompt: &str) -> Option<PathBuf> {
    let output = if cfg!(target_os = "macos") {
        Command::new("osascript")
            .arg("-e")
            .arg(format!(
                "POSIX path of (choose folder with prompt \"{}\")",
                prompt.replace('"', "")
            ))
            .output()
    } else if cfg!(target_os = "windows") {
        Command::new("powershell")
            .args(["-NoProfile", "-Command"])
            .arg(
                "Add-Type -AssemblyName System.Windows.Forms; \
                 $d = New-Object System.Windows.Forms.FolderBrowserDialog; \
                 if ($d.ShowDialog() -eq 'OK') { $d.SelectedPath }",
            )
            .output()
    } else {
        let reply = linux(Pick::Folder, prompt);
        return parse_reply(reply.ok, &reply.text);
    };

    let reply = Reply::of(output);
    parse_reply(reply.ok, &reply.text)
}

/// The same, for one picture file. `None` means cancelled.
///
/// Separate from [`ask`] rather than a flag on it: every platform spells the
/// two panels differently, and a picker that can return either a folder or a
/// file would have to be checked by every caller anyway.
pub fn ask_image(prompt: &str) -> Option<PathBuf> {
    let output = if cfg!(target_os = "macos") {
        Command::new("osascript")
            .arg("-e")
            .arg(format!(
                "POSIX path of (choose file with prompt \"{}\" of type {{\"public.image\"}})",
                prompt.replace('"', "")
            ))
            .output()
    } else if cfg!(target_os = "windows") {
        Command::new("powershell")
            .args(["-NoProfile", "-Command"])
            .arg(format!(
                "Add-Type -AssemblyName System.Windows.Forms; \
                 $d = New-Object System.Windows.Forms.OpenFileDialog; \
                 $d.Filter = '{}|*.jpg;*.jpeg;*.png;*.gif;*.bmp'; \
                 if ($d.ShowDialog() -eq 'OK') {{ $d.FileName }}",
                tr!("Bilder")
            ))
            .output()
    } else {
        let reply = linux(Pick::File, prompt);
        return parse_file_reply(reply.ok, &reply.text);
    };

    let reply = Reply::of(output);
    parse_file_reply(reply.ok, &reply.text)
}

/// Ask for a list of stations, an `.m3u` or a `.pls`. `None` means
/// cancelled. Not filtered by kind: such lists come under many names.
pub fn ask_playlist(prompt: &str) -> Option<PathBuf> {
    let output = if cfg!(target_os = "macos") {
        Command::new("osascript")
            .arg("-e")
            .arg(format!("POSIX path of (choose file with prompt \"{}\")", prompt.replace('"', "")))
            .output()
    } else if cfg!(target_os = "windows") {
        Command::new("powershell")
            .args(["-NoProfile", "-Command"])
            .arg(
                "Add-Type -AssemblyName System.Windows.Forms; \
                 $d = New-Object System.Windows.Forms.OpenFileDialog; \
                 $d.Filter = 'm3u, pls|*.m3u;*.m3u8;*.pls|*|*.*'; \
                 if ($d.ShowDialog() -eq 'OK') { $d.FileName }",
            )
            .output()
    } else {
        let reply = linux(Pick::File, prompt);
        return parse_file_reply(reply.ok, &reply.text);
    };
    let reply = Reply::of(output);
    parse_file_reply(reply.ok, &reply.text)
}

/// Ask for one or more audio files. An empty list means cancelled.
///
/// Several at once, because music arrives by the album — and the panel is the
/// only way in for anyone who would rather not drag things about.
pub fn ask_audio() -> Vec<PathBuf> {
    let output = if cfg!(target_os = "macos") {
        Command::new("osascript")
            .arg("-e")
            .arg(format!(
                "set chosen to choose file with prompt \"{}\" \
                 of type {{\"public.audio\"}} with multiple selections allowed
\
                 set out to \"\"
\
                 repeat with one in chosen
\
                 set out to out & POSIX path of one & linefeed
\
                 end repeat
\
                 return out",
                tr!("Musik hinzufügen")
            ))
            .output()
    } else if cfg!(target_os = "windows") {
        Command::new("powershell")
            .args(["-NoProfile", "-Command"])
            .arg(format!(
                "Add-Type -AssemblyName System.Windows.Forms; \
                 $d = New-Object System.Windows.Forms.OpenFileDialog; \
                 $d.Multiselect = $true; \
                 $d.Filter = '{}|*.mp3;*.flac;*.ogg;*.oga;*.opus;*.wav'; \
                 if ($d.ShowDialog() -eq 'OK') {{ $d.FileNames }}",
                tr!("Musik")
            ))
            .output()
    } else {
        let reply = linux(Pick::Files, tr!("Musik hinzufügen"));
        return parse_files_reply(reply.ok, &reply.text);
    };

    let reply = Reply::of(output);
    parse_files_reply(reply.ok, &reply.text)
}

fn parse_files_reply(status_ok: bool, stdout: &str) -> Vec<PathBuf> {
    if !status_ok {
        return Vec::new();
    }
    stdout
        .lines()
        .map(|line| line.trim())
        .filter(|line| !line.is_empty())
        .map(PathBuf::from)
        .filter(|path| path.is_file())
        .collect()
}

fn parse_file_reply(status_ok: bool, stdout: &str) -> Option<PathBuf> {
    if !status_ok {
        return None;
    }
    let line = stdout.lines().next()?.trim();
    if line.is_empty() {
        return None;
    }
    let path = PathBuf::from(line);
    path.is_file().then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Several files come back as several lines, and anything that is not a
    /// file is not one.
    #[test]
    fn a_list_of_files_comes_back_as_a_list() {
        let dir = std::env::temp_dir().join("kessler-files-test");
        std::fs::create_dir_all(&dir).unwrap();
        let one = dir.join("one.mp3");
        let two = dir.join("two.mp3");
        std::fs::write(&one, b"x").unwrap();
        std::fs::write(&two, b"x").unwrap();

        let text = format!("{}\n{}\n", one.display(), two.display());
        assert_eq!(parse_files_reply(true, &text), vec![one.clone(), two]);

        assert!(parse_files_reply(false, &text).is_empty());
        assert!(parse_files_reply(true, "").is_empty());
        let text = format!("{}\n{}\n{}\n", one.display(), dir.display(), "/nope.mp3");
        assert_eq!(parse_files_reply(true, &text), vec![one]);
    }

    /// The file picker's answer is checked the same way, the other way round.
    #[test]
    fn a_chosen_file_is_a_file_and_not_a_folder() {
        let dir = std::env::temp_dir().join("kessler-file-test");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("cover.jpg");
        std::fs::write(&file, b"x").unwrap();

        assert_eq!(parse_file_reply(true, &format!("{}\n", file.display())), Some(file));
        assert_eq!(parse_file_reply(true, &format!("{}\n", dir.display())), None);
        assert_eq!(parse_file_reply(false, "/tmp/x"), None);
        assert_eq!(parse_file_reply(true, "abgebrochen"), None);
    }

    #[test]
    fn a_cancelled_picker_is_not_a_folder() {
        assert_eq!(parse_reply(false, "/tmp\n"), None);
        assert_eq!(parse_reply(true, ""), None);
        assert_eq!(parse_reply(true, "\n"), None);
        assert_eq!(parse_reply(true, "   \n"), None);
    }

    #[test]
    fn a_chosen_folder_comes_back_trimmed() {
        let dir = std::env::temp_dir().join("kessler-folder-test");
        std::fs::create_dir_all(&dir).unwrap();
        let text = format!("{}\n", dir.display());
        assert_eq!(parse_reply(true, &text), Some(dir.clone()));
        assert_eq!(parse_reply(true, &format!("  {}  \n", dir.display())), Some(dir));
    }

    /// A helper that is missing prints its complaint somewhere, and that must
    /// never be taken for a path.
    #[test]
    fn a_message_is_not_a_folder() {
        assert_eq!(parse_reply(true, "command not found: zenity"), None);
        assert_eq!(parse_reply(true, "/this/does/not/exist"), None);
    }

    /// `~` is the home folder, at the start and only there.
    #[test]
    fn a_tilde_is_home() {
        let home = PathBuf::from(std::env::var_os("HOME").unwrap());
        assert_eq!(expanded("~"), home);
        assert_eq!(expanded(" ~/Musik "), home.join("Musik"));
        assert_eq!(expanded("~/Musik/"), home.join("Musik"));
        assert_eq!(expanded("~felix"), PathBuf::from("~felix"));
        assert_eq!(expanded("/a/~/b"), PathBuf::from("/a/~/b"));
        assert_eq!(tilded(&home.join("Musik")), "~/Musik");
    }

    /// Tab fills in as far as the names agree, and a slash once only one
    /// folder is left; files only where a file is wanted, hidden names only
    /// after a dot.
    #[test]
    fn tab_fills_in_the_path() {
        let dir = std::env::temp_dir().join("kessler-tab-test");
        let _ = std::fs::remove_dir_all(&dir);
        for one in ["Musik", "Musicals", "Mitschnitte", ".versteckt"] {
            std::fs::create_dir_all(dir.join(one)).unwrap();
        }
        std::fs::write(dir.join("Musikliste.m3u"), b"x").unwrap();
        let at = |rest: &str| format!("{}/{rest}", dir.display());

        assert_eq!(completed(&at("Mu"), Pick::Folder), Some(at("Musi")));
        assert_eq!(completed(&at("Musik"), Pick::Folder), Some(at("Musik/")));
        assert_eq!(completed(&at("Musik"), Pick::File), Some(at("Musik")));
        assert_eq!(completed(&at("Mi"), Pick::Folder), Some(at("Mitschnitte/")));
        assert_eq!(completed(&at("x"), Pick::Folder), None);
        assert_eq!(completed(&at(""), Pick::Folder), Some(at("M")));
        assert_eq!(completed(&at("."), Pick::Folder), Some(at(".versteckt/")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The helper with the most users first, and each told what is wanted.
    #[test]
    fn the_helpers_are_tried_in_order() {
        let tried = helpers(Pick::Folder, "wählen");
        let names: Vec<_> = tried.iter().map(|(name, _)| *name).collect();
        assert_eq!(names, ["zenity", "kdialog", "yad", "qarma"]);
        assert!(tried[0].1.contains(&"--directory".to_string()));
        assert!(tried[0].1.contains(&"wählen".to_string()));
        assert_eq!(tried[1].1[0], "--getexistingdirectory");
    }

    #[test]
    fn shared_starts_are_measured_in_bytes() {
        assert_eq!(shared_len("Musik", "Musicals"), 4);
        assert_eq!(shared_len("Mädchen", "Märchen"), 3);
        assert_eq!(shared_len("a", "b"), 0);
    }

    /// A file is not a folder, however it arrived.
    #[test]
    fn a_file_is_refused() {
        let file = std::env::temp_dir().join("kessler-folder-test-file");
        std::fs::write(&file, b"x").unwrap();
        assert_eq!(parse_reply(true, &format!("{}\n", file.display())), None);
        let _ = std::fs::remove_file(&file);
    }
}
