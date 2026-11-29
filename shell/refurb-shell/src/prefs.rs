//! Small user preferences that belong to the desktop itself: how the clock is
//! written, and nothing else yet.
//!
//! They live in one line each under `~/.config/reawakening/`, so they survive a
//! reboot without a daemon, a GSettings schema or a cache, and they can be read
//! by hand.

use std::io;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clock {
    /// 24-hour. `17:05`.
    H24,
    /// 12-hour with AM/PM. `5:05 PM`.
    H12,
}

/// A new account gets the clock most people read: 12-hour with AM/PM. The
/// choice is only a default for a missing preference file; a saved `24` (from
/// Settings or from an earlier release) is still read back unchanged.
impl Default for Clock {
    fn default() -> Self {
        Clock::H12
    }
}

impl Clock {
    pub const ALL: [Clock; 2] = [Clock::H24, Clock::H12];

    pub fn id(self) -> &'static str {
        match self {
            Clock::H24 => "24",
            Clock::H12 => "12",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Clock::H24 => "24-hour (17:05)",
            Clock::H12 => "12-hour (5:05 PM)",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Clock::H24 => "24-hour",
            Clock::H12 => "12-hour",
        }
    }

    pub fn from_text(text: &str) -> Clock {
        match text.trim() {
            "12" | "12h" | "12-hour" => Clock::H12,
            "24" | "24h" | "24-hour" => Clock::H24,
            // A missing or unreadable preference is a new account, not a
            // request for 24-hour time.
            _ => Clock::default(),
        }
    }
}

/// Where the taskbar's application group sits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Taskbar {
    /// Launcher, pinned and running applications in the middle of the screen.
    #[default]
    Center,
    /// The same group, starting after the launcher at the left edge.
    Left,
}

impl Taskbar {
    pub const ALL: [Taskbar; 2] = [Taskbar::Center, Taskbar::Left];

    pub fn id(self) -> &'static str {
        match self {
            Taskbar::Center => "center",
            Taskbar::Left => "left",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Taskbar::Center => "Center",
            Taskbar::Left => "Left",
        }
    }

    pub fn from_text(text: &str) -> Taskbar {
        match text.trim() {
            "left" | "Left" => Taskbar::Left,
            _ => Taskbar::Center,
        }
    }
}

/// Which key acts as the Windows/Super modifier for the desktop's shortcuts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SuperKey {
    /// The Windows key, as on every other desktop.
    #[default]
    Windows,
    /// Right Alt, for keyboards without a Windows key.
    RightAlt,
}

impl SuperKey {
    pub const ALL: [SuperKey; 2] = [SuperKey::Windows, SuperKey::RightAlt];

    pub fn id(self) -> &'static str {
        match self {
            SuperKey::Windows => "win",
            SuperKey::RightAlt => "ralt",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            SuperKey::Windows => "Windows key",
            SuperKey::RightAlt => "Right Alt",
        }
    }

    pub fn from_text(text: &str) -> SuperKey {
        match text.trim() {
            "ralt" | "right-alt" | "RightAlt" => SuperKey::RightAlt,
            _ => SuperKey::Windows,
        }
    }
}

fn config_dir() -> Option<PathBuf> {
    match std::env::var_os("XDG_CONFIG_HOME") {
        Some(dir) if !dir.is_empty() => Some(PathBuf::from(dir)),
        _ => Some(PathBuf::from(std::env::var_os("HOME")?).join(".config")),
    }
}

fn clock_path() -> Option<PathBuf> {
    Some(config_dir()?.join("reawakening/clock"))
}

pub fn clock() -> Clock {
    clock_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|text| Clock::from_text(&text))
        .unwrap_or_default()
}

pub fn set_clock(clock: Clock) -> io::Result<()> {
    let Some(path) = clock_path() else {
        return Ok(());
    };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, format!("{}\n", clock.id()))
}

fn pref_path(name: &str) -> Option<PathBuf> {
    Some(config_dir()?.join("reawakening").join(name))
}

fn read_pref(name: &str) -> Option<String> {
    std::fs::read_to_string(pref_path(name)?).ok()
}

fn write_pref(name: &str, value: &str) -> io::Result<()> {
    let Some(path) = pref_path(name) else {
        return Ok(());
    };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, format!("{value}\n"))
}

pub fn taskbar() -> Taskbar {
    read_pref("taskbar")
        .map(|text| Taskbar::from_text(&text))
        .unwrap_or_default()
}

pub fn set_taskbar(alignment: Taskbar) -> io::Result<()> {
    write_pref("taskbar", alignment.id())
}

/// The Super-key choice is read by the session launcher before labwc starts,
/// which is the only moment an XKB option can be applied.
pub fn super_key() -> SuperKey {
    read_pref("super_key")
        .map(|text| SuperKey::from_text(&text))
        .unwrap_or_default()
}

pub fn set_super_key(key: SuperKey) -> io::Result<()> {
    write_pref("super_key", key.id())
}

/// Format a wall-clock time in the chosen style. Kept separate from the system
/// call so the two formats can be tested without changing the machine's clock.
pub fn format_time(hour: u32, minute: u32, clock: Clock) -> String {
    match clock {
        Clock::H24 => format!("{:02}:{:02}", hour % 24, minute % 60),
        Clock::H12 => {
            let suffix = if hour % 24 < 12 { "AM" } else { "PM" };
            let mut h = hour % 12;
            if h == 0 {
                h = 12;
            }
            format!("{}:{:02} {}", h, minute % 60, suffix)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_clock_styles_read_correctly() {
        assert_eq!(format_time(0, 5, Clock::H24), "00:05");
        assert_eq!(format_time(17, 5, Clock::H24), "17:05");
        assert_eq!(format_time(0, 5, Clock::H12), "12:05 AM");
        assert_eq!(format_time(9, 30, Clock::H12), "9:30 AM");
        assert_eq!(format_time(12, 0, Clock::H12), "12:00 PM");
        assert_eq!(format_time(23, 59, Clock::H12), "11:59 PM");
    }

    #[test]
    fn the_saved_choice_is_read_back() {
        assert_eq!(Clock::from_text("12\n"), Clock::H12);
        assert_eq!(Clock::from_text("24"), Clock::H24);
        // An unreadable file is treated as no choice at all, and a new account
        // now starts in 12-hour time.
        assert_eq!(Clock::from_text("nonsense"), Clock::H12);
        assert_eq!(Clock::default(), Clock::H12);
    }

    #[test]
    fn the_taskbar_is_centred_unless_left_is_saved() {
        assert_eq!(Taskbar::default(), Taskbar::Center);
        assert_eq!(Taskbar::from_text("left\n"), Taskbar::Left);
        assert_eq!(Taskbar::from_text("center"), Taskbar::Center);
        // Anything unreadable keeps the Windows-like centred default.
        assert_eq!(Taskbar::from_text("nonsense"), Taskbar::Center);
    }

    #[test]
    fn the_windows_key_stays_the_super_key_by_default() {
        assert_eq!(SuperKey::default(), SuperKey::Windows);
        assert_eq!(SuperKey::from_text("ralt\n"), SuperKey::RightAlt);
        assert_eq!(SuperKey::from_text("win"), SuperKey::Windows);
        assert_eq!(SuperKey::from_text(""), SuperKey::Windows);
    }
}
