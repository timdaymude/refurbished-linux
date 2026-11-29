//! Desktop icons.
//!
//! Everything a Windows user expects to be able to put on the desktop lives in
//! `~/Desktop`, the directory the file manager and every save dialog already
//! use. This module reads that directory, remembers where each icon was left,
//! and performs the file operations behind the icon menu. It draws nothing:
//! that is `ui::deskicons`.
//!
//! There is no watcher and no indexer. The session asks `refresh` once every two
//! seconds; it compares a cheap signature (name, size, modification time) and
//! rescans only when something actually changed, which is what makes a USB
//! stick's files appear without polling the disk in a loop.

use std::collections::{HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use crate::apps::{self, App as DesktopApp};

/// Grid geometry. The cell is wide enough for a label at 12 px and tall enough
/// for the icon plus two short lines; five rows fit a 600-pixel-tall screen
/// above the taskbar, and wider screens simply leave more empty space beside
/// the column instead of hiding icons off the bottom.
pub const CELL_W: f32 = 100.0;
pub const CELL_H: f32 = 88.0;
pub const ORIGIN_X: f32 = 20.0;
pub const ORIGIN_Y: f32 = 16.0;
pub const ROWS: i32 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Folder,
    /// A `.desktop` file: an application shortcut.
    App,
    File,
}

#[derive(Clone, Debug)]
pub struct Icon {
    /// What the label says. For a shortcut this is the application's name.
    pub name: String,
    /// The file's own name, which is what rename and delete operate on.
    pub file: String,
    pub path: PathBuf,
    pub kind: Kind,
    /// Parsed shortcut, if this icon is one.
    pub app: Option<DesktopApp>,
    pub col: i32,
    pub row: i32,
}

#[derive(Clone, Debug)]
pub struct Menu {
    /// The icon the menu was opened on; `None` for the desktop itself.
    pub icon: Option<usize>,
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Debug)]
pub struct Press {
    pub icon: usize,
    pub at: (f64, f64),
}

/// One file that was cut or copied on the desktop, waiting for Paste.
///
/// The desktop keeps its own clipboard instead of writing to the X11/Wayland
/// selection: a file manager's selection format and a text editor's are
/// different, and pretending they are the same is how Paste ends up doing
/// nothing in either. Cut and Copy only remember the path; Paste is the moment
/// the disk is touched, so nothing is duplicated unless it was asked for.
#[derive(Clone, Debug)]
pub struct Clipboard {
    pub path: PathBuf,
    pub name: String,
    pub dir: bool,
    pub cut: bool,
}

/// A card that covers the desktop until it is answered.
#[derive(Clone, Debug)]
pub enum Dialog {
    /// "Delete permanently?" for one icon.
    ConfirmDelete { icon: usize },
    /// Name, type, size, location and modification time.
    Properties { icon: usize },
}

/// One row of the properties card.
#[derive(Clone, Debug)]
pub struct Property {
    pub label: &'static str,
    pub value: String,
}

#[derive(Clone, Debug)]
pub struct State {
    pub icons: Vec<Icon>,
    pub selected: Option<usize>,
    pub menu: Option<Menu>,
    /// `(icon, text)` while a name is being typed.
    pub renaming: Option<(usize, String)>,
    /// The part of the old name that typing keeps — normally the extension.
    /// Windows selects the base name and leaves the extension alone, so
    /// `notes.txt` becomes `budget.txt` instead of `notes.txtbudget`.
    pub rename_keep: String,
    /// Whether a character has been typed since the field opened. Until then the
    /// old base name is still "selected" and the first keystroke replaces it.
    pub rename_typed: bool,
    /// A short message shown on the desktop ("Moved to Trash", an error).
    pub notice: Option<(String, Instant)>,
    pub press: Option<Press>,
    pub signature: u64,
    pub last_scan: Instant,
    /// Last click, for double-click detection.
    pub last_click: Option<(usize, Instant)>,
    /// A cut or copied desktop file, waiting for Paste.
    pub clipboard: Option<Clipboard>,
    /// The delete confirmation or properties card, if one is open.
    pub dialog: Option<Dialog>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            icons: Vec::new(),
            selected: None,
            menu: None,
            renaming: None,
            rename_keep: String::new(),
            rename_typed: false,
            notice: None,
            press: None,
            signature: 0,
            last_scan: Instant::now() - Duration::from_secs(10),
            last_click: None,
            clipboard: None,
            dialog: None,
        }
    }
}

impl State {
    pub fn say(&mut self, text: impl Into<String>) {
        self.notice = Some((text.into(), Instant::now()));
    }

    /// Start typing a name over the old one. The base name (everything before
    /// the last dot) is the part that typing replaces, which is what every
    /// desktop has done since Windows 95.
    pub fn begin_rename(&mut self, index: usize, name: String) {
        self.rename_keep = match name.rfind('.') {
            Some(dot) if dot > 0 => name[dot..].to_string(),
            _ => String::new(),
        };
        self.rename_typed = false;
        self.renaming = Some((index, name));
    }

    /// Add a typed character. The first one replaces the old base name; the
    /// extension stays, so a document keeps its `.txt`.
    pub fn rename_char(&mut self, c: char) {
        if c.is_control() {
            return;
        }
        let keep = self.rename_keep.clone();
        let typed = self.rename_typed;
        let Some((_, text)) = &mut self.renaming else {
            return;
        };
        let mut body = if typed {
            text.strip_suffix(&keep).unwrap_or(text).to_string()
        } else {
            String::new()
        };
        if body.chars().count() + keep.chars().count() >= 120 {
            return;
        }
        body.push(c);
        *text = format!("{body}{keep}");
        self.rename_typed = true;
    }

    /// Backspace: on the untouched selection it clears the old base name and
    /// keeps the extension, after that it deletes one character.
    pub fn rename_backspace(&mut self) {
        let keep = self.rename_keep.clone();
        let typed = self.rename_typed;
        let Some((_, text)) = &mut self.renaming else {
            return;
        };
        if !typed {
            *text = keep;
        } else {
            let mut body = text.strip_suffix(&keep).unwrap_or(text).to_string();
            body.pop();
            *text = format!("{body}{keep}");
        }
        self.rename_typed = true;
    }

    /// Forget a message whose five seconds are up. Returns true if the desktop
    /// has to be repainted.
    pub fn expire_notice(&mut self) -> bool {
        match &self.notice {
            Some((_, at)) if at.elapsed() > Duration::from_secs(5) => {
                self.notice = None;
                true
            }
            _ => false,
        }
    }
}

pub fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

/// The desktop directory. `~/Desktop` is deliberately hard-coded rather than
/// read from `user-dirs.dirs`: this image creates it, documents it and shows it
/// in the file manager under that name, so the two can never disagree.
pub fn dir() -> PathBuf {
    home()
        .map(|home| home.join("Desktop"))
        .unwrap_or_else(|| PathBuf::from("Desktop"))
}

pub fn ensure_dir() {
    let _ = std::fs::create_dir_all(dir());
}

fn layout_path() -> PathBuf {
    home()
        .map(|home| home.join(".config/refurb/desktop-layout"))
        .unwrap_or_else(|| PathBuf::from("desktop-layout"))
}

// ---------------------------------------------------------------------------
// arrangement
// ---------------------------------------------------------------------------

pub fn cell_origin(col: i32, row: i32) -> (f32, f32) {
    (
        ORIGIN_X + col as f32 * CELL_W,
        ORIGIN_Y + row as f32 * CELL_H,
    )
}

pub fn cell_at(x: f32, y: f32) -> (i32, i32) {
    (
        ((x - ORIGIN_X) / CELL_W).floor() as i32,
        ((y - ORIGIN_Y) / CELL_H).floor() as i32,
    )
}

/// The cell nearest `(col,row)` that no other icon occupies, clamped into the
/// visible rows so an icon can never be dropped off the bottom of the screen.
pub fn free_cell(icons: &[Icon], col: i32, row: i32, skip: usize) -> Option<(i32, i32)> {
    let mut c = col.max(0);
    let mut r = row.clamp(0, ROWS - 1);
    for _ in 0..500 {
        let taken = icons
            .iter()
            .enumerate()
            .any(|(i, icon)| i != skip && icon.col == c && icon.row == r);
        if !taken {
            return Some((c, r));
        }
        r += 1;
        if r >= ROWS {
            r = 0;
            c += 1;
        }
    }
    None
}

fn first_free(used: &HashSet<(i32, i32)>) -> (i32, i32) {
    for col in 0..200 {
        for row in 0..ROWS {
            if !used.contains(&(col, row)) {
                return (col, row);
            }
        }
    }
    (0, 0)
}

pub fn parse_layout(text: &str) -> HashMap<String, (i32, i32)> {
    let mut map = HashMap::new();
    for line in text.lines() {
        let line = line.trim_end();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split('\t');
        let (Some(name), Some(col), Some(row)) = (parts.next(), parts.next(), parts.next()) else {
            continue;
        };
        if let (Ok(col), Ok(row)) = (col.parse::<i32>(), row.parse::<i32>()) {
            if col >= 0 && row >= 0 && row < ROWS {
                map.insert(name.to_string(), (col, row));
            }
        }
    }
    map
}

pub fn layout_text(icons: &[Icon]) -> String {
    let mut out = String::from("# Reawakening OS desktop layout: name<TAB>column<TAB>row\n");
    for icon in icons {
        out.push_str(&format!("{}\t{}\t{}\n", icon.file, icon.col, icon.row));
    }
    out
}

pub fn save_layout(icons: &[Icon]) {
    let path = layout_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(path, layout_text(icons));
}

/// Move a saved arrangement from an old file name to a new one, so renaming an
/// icon does not also move it to the first free cell.
fn move_layout(old: &str, new: &str) {
    let path = layout_path();
    let Ok(text) = std::fs::read_to_string(&path) else {
        return;
    };
    let mut map = parse_layout(&text);
    if let Some(cell) = map.remove(old) {
        map.insert(new.to_string(), cell);
    }
    let mut lines: Vec<(String, (i32, i32))> = map.into_iter().collect();
    lines.sort_by(|a, b| a.1.cmp(&b.1));
    let mut out = String::from("# Reawakening OS desktop layout: name<TAB>column<TAB>row\n");
    for (name, (col, row)) in lines {
        out.push_str(&format!("{name}\t{col}\t{row}\n"));
    }
    let _ = std::fs::write(path, out);
}

// ---------------------------------------------------------------------------
// scanning
// ---------------------------------------------------------------------------

/// Hash of everything that would change what the desktop shows. A directory
/// read with a few `stat` calls, twice a second at most; no inotify dependency
/// and no index.
pub fn signature() -> u64 {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};

    let mut rows: Vec<(String, u64, u64)> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir()) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            let mtime = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            rows.push((name, meta.len(), mtime));
        }
    }
    rows.sort();
    let mut hasher = DefaultHasher::new();
    rows.hash(&mut hasher);
    hasher.finish()
}

pub fn scan() -> Vec<Icon> {
    let saved = std::fs::read_to_string(layout_path())
        .map(|text| parse_layout(&text))
        .unwrap_or_default();
    let mut icons: Vec<Icon> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir()) {
        for entry in entries.flatten() {
            let file = entry.file_name().to_string_lossy().to_string();
            if file.starts_with('.') {
                continue;
            }
            let path = entry.path();
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            let app = if path.extension().and_then(|e| e.to_str()) == Some("desktop") {
                std::fs::read_to_string(&path)
                    .ok()
                    .and_then(|text| {
                        let stem = path
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or(&file);
                        apps::parse_desktop(stem, &text)
                    })
            } else {
                None
            };
            let kind = if meta.is_dir() {
                Kind::Folder
            } else if app.is_some() {
                Kind::App
            } else {
                Kind::File
            };
            let name = app
                .as_ref()
                .map(|app| app.name.clone())
                .unwrap_or_else(|| file.clone());
            icons.push(Icon {
                name,
                file,
                path,
                kind,
                app,
                col: 0,
                row: 0,
            });
        }
    }
    // Folders first, then by name, which is how every file manager presents a
    // mixed list and what makes the new icon appear where a person looks.
    icons.sort_by(|a, b| {
        let folder_a = (a.kind != Kind::Folder) as u8;
        let folder_b = (b.kind != Kind::Folder) as u8;
        folder_a
            .cmp(&folder_b)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    let mut used: HashSet<(i32, i32)> = HashSet::new();
    let mut chosen: Vec<Option<(i32, i32)>> = vec![None; icons.len()];
    for (i, icon) in icons.iter().enumerate() {
        if let Some(&(col, row)) = saved.get(&icon.file) {
            if used.insert((col, row)) {
                chosen[i] = Some((col, row));
            }
        }
    }
    for cell in chosen.iter_mut() {
        if cell.is_none() {
            let at = first_free(&used);
            used.insert(at);
            *cell = Some(at);
        }
    }
    for (icon, cell) in icons.iter_mut().zip(chosen) {
        if let Some((col, row)) = cell {
            icon.col = col;
            icon.row = row;
        }
    }
    icons
}

/// Rescan when the directory changed. Returns true when the icons were
/// replaced, so the caller knows to repaint.
pub fn refresh(st: &mut State, force: bool) -> bool {
    let now = Instant::now();
    if !force && now.duration_since(st.last_scan) < Duration::from_millis(2000) {
        return false;
    }
    st.last_scan = now;
    let signature = signature();
    if !force && signature == st.signature {
        return false;
    }
    st.signature = signature;
    let selected = st.selected.and_then(|i| st.icons.get(i)).map(|i| i.file.clone());
    st.icons = scan();
    st.selected = selected.and_then(|file| st.icons.iter().position(|icon| icon.file == file));
    // Indices in an open menu or rename box point into the old list.
    st.menu = None;
    st.renaming = None;
    st.rename_typed = false;
    st.press = None;
    st.dialog = None;
    true
}

// ---------------------------------------------------------------------------
// operations
// ---------------------------------------------------------------------------

fn program(name: &str) -> bool {
    std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).any(|dir| dir.join(name).is_file()))
        .unwrap_or(false)
}

pub fn open(icon: &Icon) -> Result<(), String> {
    match icon.kind {
        Kind::App => {
            if !trusted_shortcut(&icon.path) {
                return Err(format!(
                    "“{}” is not a trusted shortcut. A desktop shortcut must belong to you, be writable only by you, and be marked executable.",
                    icon.name
                ));
            }
            let app = icon
                .app
                .clone()
                .ok_or_else(|| "This shortcut has no launch command.".to_string())?;
            app.launch()
                .map_err(|e| format!("Could not start {}: {e}", app.name))
        }
        Kind::Folder => {
            let path = icon.path.to_string_lossy().to_string();
            crate::system::spawn("pcmanfm", &[&path]);
            Ok(())
        }
        Kind::File => {
            if !program("xdg-open") {
                return Err("No program is installed to open this file.".into());
            }
            let path = icon.path.to_string_lossy().to_string();
            crate::system::spawn("xdg-open", &[&path]);
            Ok(())
        }
    }
}

extern "C" {
    fn getuid() -> u32;
}

/// A desktop shortcut runs a command, so it is only launched when it is the
/// user's own file: owned by the account, not writable by anybody else, marked
/// executable, and a regular file rather than a symlink that could point into a
/// temporary download directory. This is the difference between "double-click
/// opens Brave" and "double-click runs whatever a web page dropped here".
pub fn trusted_shortcut(path: &Path) -> bool {
    let Ok(link) = std::fs::symlink_metadata(path) else {
        return false;
    };
    if link.file_type().is_symlink() {
        return false;
    }
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }
    use std::os::unix::fs::MetadataExt;
    meta.uid() == unsafe { getuid() } && meta.mode() & 0o022 == 0 && meta.mode() & 0o100 != 0
}

fn valid_name(name: &str) -> bool {
    let name = name.trim();
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.starts_with('.')
        && !name.contains('/')
        && !name.chars().any(char::is_control)
}

pub fn rename(icon: &Icon, new_name: &str) -> Result<(), String> {
    let new_name = new_name.trim();
    if !valid_name(new_name) {
        return Err("A name cannot be empty, start with a dot, or contain “/”.".into());
    }
    if new_name == icon.file {
        return Ok(());
    }
    let Some(parent) = icon.path.parent() else {
        return Err("This item has no folder.".into());
    };
    let target = parent.join(new_name);
    if target.exists() {
        return Err(format!("“{new_name}” already exists here."));
    }
    std::fs::rename(&icon.path, &target).map_err(|e| format!("Could not rename: {e}"))?;
    move_layout(&icon.file, new_name);
    Ok(())
}

fn timestamp() -> String {
    std::process::Command::new("date")
        .arg("+%Y-%m-%dT%H:%M:%S")
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
        .unwrap_or_default()
}

/// Percent-encoding for a trash `Path=` entry: everything except unreserved
/// characters and the path separator.
pub fn encode_path(path: &str) -> String {
    let mut out = String::new();
    for byte in path.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

fn unique_name(dir: &Path, name: &str) -> String {
    if !dir.join(name).exists() {
        return name.to_string();
    }
    let path = Path::new(name);
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| name.to_string());
    let extension = path
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    for n in 2..1000 {
        let candidate = format!("{stem} {n}{extension}");
        if !dir.join(&candidate).exists() {
            return candidate;
        }
    }
    format!("{stem}-{}", std::process::id())
}

/// Move an item to the freedesktop trash. A delete that cannot be undone from
/// the file manager's Trash is a delete nobody should be able to trigger by
/// accident from a right-click menu.
pub fn trash(icon: &Icon) -> Result<(), String> {
    let home = home().ok_or_else(|| "There is no home directory.".to_string())?;
    let files = home.join(".local/share/Trash/files");
    let info = home.join(".local/share/Trash/info");
    std::fs::create_dir_all(&files).map_err(|e| format!("Could not open the Trash: {e}"))?;
    std::fs::create_dir_all(&info).map_err(|e| format!("Could not open the Trash: {e}"))?;
    let name = unique_name(&files, &icon.file);
    let target = files.join(&name);
    std::fs::rename(&icon.path, &target).map_err(|e| format!("Could not move to Trash: {e}"))?;
    let absolute = icon
        .path
        .canonicalize()
        .unwrap_or_else(|_| icon.path.clone());
    let body = format!(
        "[Trash Info]\nPath={}\nDeletionDate={}\n",
        encode_path(&absolute.to_string_lossy()),
        timestamp()
    );
    let _ = std::fs::write(info.join(format!("{name}.trashinfo")), body);
    Ok(())
}

pub fn new_folder() -> Result<String, String> {
    ensure_dir();
    let dir = dir();
    for n in 1..200 {
        let name = if n == 1 {
            "New Folder".to_string()
        } else {
            format!("New Folder {n}")
        };
        let path = dir.join(&name);
        if !path.exists() {
            std::fs::create_dir(&path).map_err(|e| format!("Could not create the folder: {e}"))?;
            return Ok(name);
        }
    }
    Err("Could not find a free name for a new folder.".into())
}

/// Create an empty text file on the desktop, named the way Windows names one.
/// The name never overwrites an existing file: the next free `(2)`, `(3)` is
/// used instead. The caller starts the rename, so the name can be typed over
/// immediately.
pub fn new_text_file() -> Result<String, String> {
    ensure_dir();
    let dir = dir();
    for n in 1..200 {
        let name = if n == 1 {
            "New Text Document.txt".to_string()
        } else {
            format!("New Text Document ({n}).txt")
        };
        let path = dir.join(&name);
        if path.exists() {
            continue;
        }
        std::fs::write(&path, "").map_err(|e| format!("Could not create the file: {e}"))?;
        return Ok(name);
    }
    Err("Could not find a free name for a new text document.".into())
}

// ---------------------------------------------------------------------------
// moving files around the desktop
// ---------------------------------------------------------------------------

pub fn clipboard_from(icon: &Icon, cut: bool) -> Clipboard {
    Clipboard {
        path: icon.path.clone(),
        name: icon.file.clone(),
        dir: icon.kind == Kind::Folder,
        cut,
    }
}

/// Copy `from` to `to`, following the shape of what is being copied: a folder
/// is recreated with its contents, a symlink stays a symlink (so a link into
/// another folder does not silently become a duplicate of its target).
fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    let meta = std::fs::symlink_metadata(from)?;
    if meta.file_type().is_symlink() {
        let target = std::fs::read_link(from)?;
        std::os::unix::fs::symlink(target, to)
    } else if meta.is_dir() {
        std::fs::create_dir_all(to)?;
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            copy_tree(&entry.path(), &to.join(entry.file_name()))?;
        }
        Ok(())
    } else {
        std::fs::copy(from, to).map(|_| ())
    }
}

fn remove_tree(path: &Path) -> io::Result<()> {
    let meta = std::fs::symlink_metadata(path)?;
    if meta.is_dir() {
        std::fs::remove_dir_all(path)
    } else {
        std::fs::remove_file(path)
    }
}

/// Paste the clipboard into the desktop. Never overwrites: the same
/// `name (2)` rule the archive helper uses applies here, so a second copy of
/// "notes.txt" is "notes 2.txt".
///
/// A cut is a move, and a move into the folder the file is already in is not a
/// move at all, so that case is reported instead of creating a duplicate.
pub fn paste(clip: &Clipboard) -> Result<String, String> {
    ensure_dir();
    paste_into(&dir(), clip)
}

/// The same paste, with the destination named, so the collision rules can be
/// tested without touching the real desktop.
pub fn paste_into(dest: &Path, clip: &Clipboard) -> Result<String, String> {
    if clip.cut && clip.path.parent() == Some(dest) {
        return Err(format!("“{}” is already on the desktop.", clip.name));
    }
    let name = unique_name(dest, &clip.name);
    let target = dest.join(&name);
    if clip.cut {
        // A rename is instant and keeps the file's timestamps; across filesystems
        // it fails with EXDEV, which is what the copy-then-remove fallback is for.
        std::fs::rename(&clip.path, &target)
            .or_else(|_| copy_tree(&clip.path, &target).and_then(|()| remove_tree(&clip.path)))
            .map_err(|e| format!("Could not move “{}”: {e}", clip.name))?;
    } else {
        copy_tree(&clip.path, &target)
            .map_err(|e| format!("Could not copy “{}”: {e}", clip.name))?;
    }
    Ok(name)
}

/// Delete for good, after the confirmation card. Only items that are actually
/// on the desktop can be removed: the menu that offers this only exists there,
/// and a stale index must never be able to reach anywhere else.
pub fn delete_forever(icon: &Icon) -> Result<(), String> {
    delete_in(&dir(), icon)
}

pub fn delete_in(dir: &Path, icon: &Icon) -> Result<(), String> {
    if icon.path.parent() != Some(dir) {
        return Err("Only items on the desktop can be deleted from here.".into());
    }
    remove_tree(&icon.path).map_err(|e| format!("Could not delete “{}”: {e}", icon.name))
}

fn format_size(bytes: u64) -> String {
    const K: f64 = 1024.0;
    let b = bytes as f64;
    if b < K {
        format!("{bytes} bytes")
    } else if b < K * K {
        format!("{:.1} KB", b / K)
    } else if b < K * K * K {
        format!("{:.1} MB", b / (K * K))
    } else {
        format!("{:.1} GB", b / (K * K * K))
    }
}

/// What the properties card shows. Everything comes from the filesystem at the
/// moment the card opens; nothing is cached, so it is never out of date.
pub fn properties(icon: &Icon) -> Vec<Property> {
    let meta = std::fs::symlink_metadata(&icon.path).ok();
    let kind = if meta.as_ref().map(|m| m.is_dir()).unwrap_or(false) {
        "Folder".to_string()
    } else if icon.kind == Kind::App {
        "Application shortcut".to_string()
    } else {
        match icon.path.extension().and_then(|e| e.to_str()) {
            Some(ext) if !ext.is_empty() => format!("{} file", ext.to_uppercase()),
            _ => "File".to_string(),
        }
    };
    let size = match &meta {
        Some(m) if m.is_file() => format_size(m.len()),
        Some(_) => "—".to_string(),
        None => "—".to_string(),
    };
    // `date -r` is in every image this desktop ships and knows the local time
    // zone, which a hand-rolled conversion would get wrong twice a year.
    let modified = std::process::Command::new("date")
        .arg("-r")
        .arg(&icon.path)
        .arg("+%Y-%m-%d %H:%M")
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
        .unwrap_or_else(|| "—".to_string());
    let location = icon
        .path
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    let permissions = meta
        .as_ref()
        .map(|m| {
            use std::os::unix::fs::PermissionsExt;
            format!("{:04o}", m.permissions().mode() & 0o7777)
        })
        .unwrap_or_default();
    vec![
        Property {
            label: "Name",
            value: icon.name.clone(),
        },
        Property {
            label: "Type",
            value: kind,
        },
        Property {
            label: "Size",
            value: size,
        },
        Property {
            label: "Modified",
            value: modified,
        },
        Property {
            label: "Location",
            value: location,
        },
        Property {
            label: "Permissions",
            value: permissions,
        },
    ]
}

/// Put a copy of an installed application's desktop file on the desktop. The
/// copy is the user's own file, mode 0755, which is exactly what
/// `trusted_shortcut` asks for: the trust comes from the system directory the
/// file was copied out of, not from the fact that it sits on the desktop.
/// The label of a shortcut for `app` already on the desktop, if there is one.
/// `dir` is explicit so the lookup can be tested without touching $HOME.
///
/// The comparison is on the copied entry's `Exec`, not its file name: the copy
/// on the desktop is named after the application ("Brave.desktop"), while the
/// installed entry's id is `brave-browser`, so ids never match. Two copies of
/// the same entry always share the same Exec line.
pub fn shortcut_in_dir(dir: &Path, exec: &str) -> Option<String> {
    let exec = exec.trim();
    if exec.is_empty() {
        return None;
    }
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        if let Some(parsed) = apps::parse_desktop(stem, &text) {
            if parsed.exec.trim() == exec {
                return Some(parsed.name);
            }
        }
    }
    None
}

/// Whether this application already has a shortcut on the desktop. Adding the
/// same application twice used to make "Brave 2.desktop"; one shortcut per
/// application is what people expect from a menu that says "Add to Desktop".
pub fn existing_shortcut(app: &DesktopApp) -> Option<String> {
    shortcut_in_dir(&dir(), &app.exec)
}

pub fn install_shortcut(app: &DesktopApp) -> Result<String, String> {
    let source = apps::desktop_file(&app.id)
        .ok_or_else(|| format!("No shortcut file is installed for {}.", app.name))?;
    ensure_dir();
    let dir = dir();
    let base: String = app
        .name
        .chars()
        .map(|c| if c == '/' || c.is_control() { '-' } else { c })
        .collect();
    let base = if base.trim().is_empty() {
        app.id.clone()
    } else {
        base.trim().to_string()
    };
    let mut name = format!("{base}.desktop");
    if dir.join(&name).exists() {
        for n in 2..200 {
            let candidate = format!("{base} {n}.desktop");
            if !dir.join(&candidate).exists() {
                name = candidate;
                break;
            }
        }
    }
    let target = dir.join(&name);
    std::fs::copy(&source, &target).map_err(|e| format!("Could not copy the shortcut: {e}"))?;
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o755));
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_round_trips() {
        let icons = vec![
            Icon {
                name: "Files".into(),
                file: "Files.desktop".into(),
                path: PathBuf::from("/home/x/Desktop/Files.desktop"),
                kind: Kind::App,
                app: None,
                col: 0,
                row: 2,
            },
            Icon {
                name: "notes.txt".into(),
                file: "notes.txt".into(),
                path: PathBuf::from("/home/x/Desktop/notes.txt"),
                kind: Kind::File,
                app: None,
                col: 1,
                row: 0,
            },
        ];
        let parsed = parse_layout(&layout_text(&icons));
        assert_eq!(parsed.get("Files.desktop"), Some(&(0, 2)));
        assert_eq!(parsed.get("notes.txt"), Some(&(1, 0)));
    }

    #[test]
    fn layout_ignores_junk_and_out_of_range_rows() {
        let parsed = parse_layout("keep\t2\t3\nrow\t2\t9\nno-cell\n\n");
        assert_eq!(parsed.get("keep"), Some(&(2, 3)));
        assert_eq!(parsed.get("row"), None);
    }

    #[test]
    fn cells_do_not_overlap() {
        let icons = vec![Icon {
            name: "a".into(),
            file: "a".into(),
            path: PathBuf::new(),
            kind: Kind::File,
            app: None,
            col: 0,
            row: 0,
        }];
        // The dragged icon itself may stay where it is; anything else has to
        // move to the next free cell.
        assert_eq!(free_cell(&icons, 0, 0, 0), Some((0, 0)));
        assert_eq!(free_cell(&icons, 0, 0, 1), Some((0, 1)));
    }

    #[test]
    fn cell_at_is_the_inverse_of_cell_origin() {
        let (x, y) = cell_origin(3, 2);
        assert_eq!(cell_at(x + 4.0, y + 4.0), (3, 2));
        assert_eq!(cell_at(0.0, 0.0), (-1, -1));
    }

    #[test]
    fn names_are_validated() {
        assert!(valid_name("Holiday photos"));
        assert!(!valid_name(""));
        assert!(!valid_name(" .. "));
        assert!(!valid_name(".hidden"));
        assert!(!valid_name("a/b"));
    }

    #[test]
    fn trash_paths_are_encoded() {
        assert_eq!(
            encode_path("/home/refurb/Desktop/a b.txt"),
            "/home/refurb/Desktop/a%20b.txt"
        );
        assert_eq!(encode_path("/home/u/x#1"), "/home/u/x%231");
    }

    #[test]
    fn unique_names_do_not_collide() {
        let dir = std::env::temp_dir().join(format!("refurb-desktop-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(unique_name(&dir, "a.txt"), "a.txt");
        std::fs::write(dir.join("a.txt"), b"x").unwrap();
        assert_eq!(unique_name(&dir, "a.txt"), "a 2.txt");
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "refurb-desktop-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn typing_a_new_name_replaces_the_old_base_name() {
        let mut st = State::default();
        st.begin_rename(0, "notes.txt".into());
        for c in "budget".chars() {
            st.rename_char(c);
        }
        assert_eq!(st.renaming.as_ref().unwrap().1, "budget.txt");
        // A folder has no extension, so the whole name is replaced.
        let mut st = State::default();
        st.begin_rename(0, "Documents".into());
        for c in "Docs2".chars() {
            st.rename_char(c);
        }
        assert_eq!(st.renaming.as_ref().unwrap().1, "Docs2");
    }

    #[test]
    fn backspace_clears_the_selection_before_deleting_characters() {
        let mut st = State::default();
        st.begin_rename(0, "notes.txt".into());
        st.rename_backspace();
        assert_eq!(st.renaming.as_ref().unwrap().1, ".txt");
        // At the start of the name there is nothing left to delete, and the
        // extension is never eaten by accident.
        st.rename_backspace();
        assert_eq!(st.renaming.as_ref().unwrap().1, ".txt");
        st.rename_char('a');
        assert_eq!(st.renaming.as_ref().unwrap().1, "a.txt");
    }

    #[test]
    fn a_copied_file_is_pasted_next_to_the_original_without_overwriting() {
        let base = scratch("copy");
        let desktop = base.join("desktop");
        std::fs::create_dir_all(&desktop).unwrap();
        let file = base.join("notes.txt");
        std::fs::write(&file, b"hello").unwrap();
        let clip = Clipboard {
            path: file.clone(),
            name: "notes.txt".into(),
            dir: false,
            cut: false,
        };
        assert_eq!(paste_into(&desktop, &clip).unwrap(), "notes.txt");
        // The second copy must not replace the first one.
        assert_eq!(paste_into(&desktop, &clip).unwrap(), "notes 2.txt");
        assert_eq!(
            std::fs::read_to_string(desktop.join("notes.txt")).unwrap(),
            "hello"
        );
        assert!(file.exists(), "a copy leaves the original where it was");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_cut_file_is_moved_once_and_then_the_clipboard_is_spent() {
        let base = scratch("cut");
        let desktop = base.join("desktop");
        std::fs::create_dir_all(&desktop).unwrap();
        let file = base.join("old.txt");
        std::fs::write(&file, b"x").unwrap();
        let clip = Clipboard {
            path: file.clone(),
            name: "old.txt".into(),
            dir: false,
            cut: true,
        };
        assert_eq!(paste_into(&desktop, &clip).unwrap(), "old.txt");
        assert!(!file.exists(), "a move removes the original");
        // Pasting the same cut twice would be a second move of a file that is
        // no longer there: report it instead of duplicating anything.
        assert!(paste_into(&desktop, &clip).is_err());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_folder_is_copied_with_its_contents() {
        let base = scratch("folder");
        let desktop = base.join("desktop");
        std::fs::create_dir_all(&desktop).unwrap();
        let folder = base.join("Photos");
        std::fs::create_dir_all(folder.join("2024")).unwrap();
        std::fs::write(folder.join("2024/a.jpg"), b"jpeg").unwrap();
        let clip = Clipboard {
            path: folder.clone(),
            name: "Photos".into(),
            dir: true,
            cut: false,
        };
        assert_eq!(paste_into(&desktop, &clip).unwrap(), "Photos");
        assert!(desktop.join("Photos/2024/a.jpg").is_file());
        assert_eq!(paste_into(&desktop, &clip).unwrap(), "Photos 2");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn permanent_delete_only_touches_the_desktop_it_was_told_about() {
        let base = scratch("delete");
        let desktop = base.join("desktop");
        std::fs::create_dir_all(&desktop).unwrap();
        let inside = desktop.join("gone.txt");
        std::fs::write(&inside, b"x").unwrap();
        let icon = Icon {
            name: "gone.txt".into(),
            file: "gone.txt".into(),
            path: inside.clone(),
            kind: Kind::File,
            app: None,
            col: 0,
            row: 0,
        };
        delete_in(&desktop, &icon).unwrap();
        assert!(!inside.exists());
        // A stale index pointing somewhere else must be refused.
        let outside = base.join("keep.txt");
        std::fs::write(&outside, b"x").unwrap();
        let stranger = Icon {
            path: outside.clone(),
            file: "keep.txt".into(),
            name: "keep.txt".into(),
            kind: Kind::File,
            app: None,
            col: 0,
            row: 0,
        };
        assert!(delete_in(&desktop, &stranger).is_err());
        assert!(outside.exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_shortcut_is_found_by_its_desktop_id() {
        let dir = std::env::temp_dir().join(format!("refurb-shortcut-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("Brave.desktop"),
            "[Desktop Entry]\nType=Application\nName=Brave\nExec=brave-browser %U\n",
        )
        .unwrap();
        // The installed entry's id is brave-browser; the copy is named Brave.
        // The Exec line is what identifies it, which is why an id comparison
        // used to create a second "Brave 2.desktop".
        assert_eq!(
            shortcut_in_dir(&dir, "brave-browser %U").as_deref(),
            Some("Brave")
        );
        assert_eq!(shortcut_in_dir(&dir, "flatpak run org.videolan.VLC"), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_untrusted_shortcut_is_not_trusted() {
        let dir = std::env::temp_dir().join(format!("refurb-trust-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("evil.desktop");
        std::fs::write(&path, b"[Desktop Entry]\nType=Application\nName=x\nExec=x\n").unwrap();
        use std::os::unix::fs::PermissionsExt;
        // World-writable: exactly the case a downloaded shortcut would be in.
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o777)).unwrap();
        assert!(!trusted_shortcut(&path));
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(trusted_shortcut(&path));
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert!(!trusted_shortcut(&path), "not executable");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
