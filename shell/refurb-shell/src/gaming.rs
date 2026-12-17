//! Optional gaming setup for Settings → Gaming ("Prepare My Computer for Gaming").
//!
//! Nothing here is installed in the default image. The page lists the supported
//! applications and system components, reuses the Driver Manager's graphics
//! facts, and installs only what the user asks for:
//!
//! - Steam, Lutris, Heroic Games Launcher and ProtonUp-Qt come from Flathub as
//!   Flatpak applications, through Flatpak's own system helper. That is the same
//!   authorization path the graphical App Store uses, so no password prompt is
//!   needed for an ordinary application install.
//! - GameMode, MangoHud and Mesa's Vulkan drivers are Debian 13 packages. They
//!   are system components, so they are installed through pkexec with the
//!   account password and a confirmation card that names the package.
//!
//! Installed state is always read from the real system (`flatpak list` or
//! `dpkg-query`), never from the fact that an install command was started.

use crate::drivers;

/// Where a component comes from, and therefore how it is installed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// Debian 13's configured apt archive (system package, administrator
    /// authorization through pkexec).
    Debian,
    /// Flathub, through Flatpak's system helper and its packaged polkit rule
    /// for active local users in the sudo group (same as the App Store).
    Flathub,
}

impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Source::Debian => "Debian 13",
            Source::Flathub => "Flathub",
        }
    }
}

/// The state shown on one row of the Gaming page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallState {
    NotInstalled,
    Installing,
    Installed,
    Failed,
    Unavailable,
}

impl InstallState {
    pub fn label(self) -> &'static str {
        match self {
            InstallState::NotInstalled => "Not installed",
            InstallState::Installing => "Installing…",
            InstallState::Installed => "Installed",
            InstallState::Failed => "Failed",
            InstallState::Unavailable => "Unavailable",
        }
    }
}

/// The fixed component table. Any change here must also be made in
/// /usr/lib/refurb/reawakening-gaming, which validates the same ids.
pub struct ComponentDef {
    pub id: &'static str,
    pub name: &'static str,
    pub detail: &'static str,
    pub source: Source,
    /// Debian package for a system component, Flatpak application id for a
    /// Flathub application.
    pub package: &'static str,
    /// True when Debian 13's archive carries the package. Used only while apt
    /// has no package lists yet (see drivers::apt_lists_ready); gamescope is the
    /// one component Debian 13 does not carry.
    pub debian13: bool,
}

pub const COMPONENTS: [ComponentDef; 8] = [
    ComponentDef {
        id: "steam",
        name: "Steam",
        detail: "Valve's game store and library. From Flathub; includes the 32-bit support it uses.",
        source: Source::Flathub,
        package: "com.valvesoftware.Steam",
        debian13: true,
    },
    ComponentDef {
        id: "lutris",
        name: "Lutris",
        detail: "Game manager for Windows games, emulators and other launchers. From Flathub.",
        source: Source::Flathub,
        package: "net.lutris.Lutris",
        debian13: true,
    },
    ComponentDef {
        id: "heroic",
        name: "Heroic Games Launcher",
        detail: "Launcher for Epic, GOG and Amazon Prime Games. From Flathub.",
        source: Source::Flathub,
        package: "com.heroicgameslauncher.hgl",
        debian13: true,
    },
    ComponentDef {
        id: "protonup-qt",
        name: "ProtonUp-Qt",
        detail: "Installs and manages Proton and Wine versions. From Flathub.",
        source: Source::Flathub,
        package: "net.davidotek.pupgui2",
        debian13: true,
    },
    ComponentDef {
        id: "gamemode",
        name: "GameMode",
        detail: "Switches the CPU governor to performance while a game runs.",
        source: Source::Debian,
        package: "gamemode",
        debian13: true,
    },
    ComponentDef {
        id: "mangohud",
        name: "MangoHud",
        detail: "Framerate, temperature and load overlay for games.",
        source: Source::Debian,
        package: "mangohud",
        debian13: true,
    },
    ComponentDef {
        id: "gamescope",
        name: "Gamescope",
        detail: "Micro-compositor for games (scaling, resolution and framerate limits).",
        source: Source::Debian,
        package: "gamescope",
        debian13: false,
    },
    ComponentDef {
        id: "vulkan",
        name: "Vulkan drivers (Mesa)",
        detail: "Vulkan support for Intel, AMD and software rendering. Many games need it.",
        source: Source::Debian,
        package: "mesa-vulkan-drivers",
        debian13: true,
    },
];

/// Plain-language explanation of 64-bit and 32-bit compatibility. It avoids
/// telling the user that 32-bit support is required for every game.
pub const COMPAT_NOTE: &str = "Reawakening OS is 64-bit, and most modern games are 64-bit. Some gaming apps and older Windows games may need extra 32-bit compatibility. Steam from Flathub brings the 32-bit libraries it uses, so the system itself stays 64-bit.";

#[derive(Clone, Debug)]
pub struct Component {
    pub id: &'static str,
    pub name: &'static str,
    pub detail: &'static str,
    pub source: Source,
    pub installed: bool,
    pub available: bool,
    /// Why a component cannot be selected, when it cannot.
    pub note: String,
}

#[derive(Clone, Debug)]
pub struct Report {
    pub components: Vec<Component>,
    pub acceleration: String,
    pub vulkan: Vec<String>,
    /// Plain-language notes about what this machine can and cannot do.
    pub notes: Vec<String>,
}

/// The actual state of one component, combining the scan with the install that
/// is running (if any) and the last failure the helper reported.
pub fn state_of(
    comp: &Component,
    installing: Option<&str>,
    failed: &[(String, String)],
) -> InstallState {
    if comp.installed {
        InstallState::Installed
    } else if !comp.available {
        InstallState::Unavailable
    } else if installing == Some(comp.id) {
        InstallState::Installing
    } else if failed.iter().any(|(id, _)| id == comp.id) {
        InstallState::Failed
    } else {
        InstallState::NotInstalled
    }
}

/// The last percentage printed by Flatpak (for example "Installing… 42%"),
/// scaled to 0..1. Returns None for a line without a percentage.
pub fn percent_in(line: &str) -> Option<f32> {
    let pct = line.find('%')?;
    let bytes = line.as_bytes();
    let mut start = pct;
    while start > 0 && (bytes[start - 1].is_ascii_digit() || bytes[start - 1] == b'.') {
        start -= 1;
    }
    if start == pct {
        return None;
    }
    let value: f32 = line[start..pct].parse().ok()?;
    if (0.0..=100.0).contains(&value) {
        Some(value / 100.0)
    } else {
        None
    }
}

/// The application ids Flatpak reports as installed, in one call. This reads
/// the real installation (system and per-user), so an application installed or
/// removed in the App Store or with `flatpak` is recognized on the next scan.
fn installed_flatpaks() -> Vec<String> {
    std::process::Command::new("flatpak")
        .args(["list", "--app", "--columns=application"])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .map(|out| {
            String::from_utf8_lossy(&out.stdout)
                .lines()
                .map(|l| l.trim().to_string())
                .filter(|l| !l.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

fn state_for(def: &ComponentDef, flatpaks: &[String]) -> (bool, bool, String) {
    match def.source {
        Source::Debian => {
            let (installed, available) =
                drivers::apt_package_state_for(def.package, def.debian13);
            let note = if installed || available {
                String::new()
            } else {
                "Not available in Debian 13's repositories.".to_string()
            };
            (installed, available, note)
        }
        Source::Flathub => {
            // Flathub is an online store, so availability is not claimed from
            // an offline list. The installer fetches the app; installs need the
            // internet.
            let installed = flatpaks.iter().any(|app| app == def.package);
            let note = if installed {
                String::new()
            } else {
                "From Flathub; needs the internet when you install it.".to_string()
            };
            (installed, true, note)
        }
    }
}

/// Scan once on a worker thread.
pub fn scan() -> Report {
    let graphics = drivers::graphics_summary();
    let mut notes = Vec::new();
    if graphics.hardware {
        notes.push(format!("Graphics acceleration: {}", graphics.acceleration));
    } else {
        notes.push(
            "No hardware GPU acceleration was found. Most 3D games will be slow or will not start on this computer."
                .to_string(),
        );
    }
    if graphics.vulkan.is_empty() {
        notes.push(
            "Vulkan support is not installed. Many Windows and Steam games need it; the Vulkan drivers (Mesa) option adds it."
                .to_string(),
        );
    } else {
        notes.push(format!(
            "Vulkan drivers installed: {}.",
            graphics.vulkan.join(", ")
        ));
    }
    notes.push(COMPAT_NOTE.to_string());
    let flatpaks = installed_flatpaks();
    let mut components = Vec::new();
    for def in COMPONENTS.iter() {
        let (installed, available, note) = state_for(def, &flatpaks);
        components.push(Component {
            id: def.id,
            name: def.name,
            detail: def.detail,
            source: def.source,
            installed,
            available,
            note,
        });
    }
    Report {
        components,
        acceleration: graphics.acceleration,
        vulkan: graphics.vulkan,
        notes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn component(id: &str) -> Component {
        let def = COMPONENTS.iter().find(|c| c.id == id).expect("component");
        Component {
            id: def.id,
            name: def.name,
            detail: def.detail,
            source: def.source,
            installed: false,
            available: true,
            note: String::new(),
        }
    }

    #[test]
    fn every_component_id_is_unique_and_in_the_helper_list() {
        let mut ids: Vec<&str> = COMPONENTS.iter().map(|c| c.id).collect();
        let count = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), count);
        let helper = include_str!(
            "../../../distro/config/includes.chroot/usr/lib/refurb/reawakening-gaming"
        );
        for id in COMPONENTS.iter().map(|c| c.id) {
            assert!(
                helper.contains(&format!("{id})")),
                "reawakening-gaming does not handle component id {id}"
            );
        }
    }

    #[test]
    fn gaming_apps_use_flathub_and_system_components_stay_debian() {
        for id in ["steam", "lutris", "heroic", "protonup-qt"] {
            let def = COMPONENTS.iter().find(|c| c.id == id).unwrap();
            assert_eq!(def.source, Source::Flathub, "{id} must come from Flathub");
        }
        assert_eq!(
            COMPONENTS.iter().find(|c| c.id == "steam").unwrap().package,
            "com.valvesoftware.Steam"
        );
        assert_eq!(
            COMPONENTS.iter().find(|c| c.id == "lutris").unwrap().package,
            "net.lutris.Lutris"
        );
        for id in ["gamemode", "mangohud", "gamescope", "vulkan"] {
            let def = COMPONENTS.iter().find(|c| c.id == id).unwrap();
            assert_eq!(def.source, Source::Debian, "{id} stays a Debian component");
        }
        assert!(!COMPONENTS
            .iter()
            .find(|c| c.id == "gamescope")
            .unwrap()
            .debian13);
    }

    #[test]
    fn the_helper_installs_apps_as_flatpak_and_never_enables_i386() {
        let helper = include_str!(
            "../../../distro/config/includes.chroot/usr/lib/refurb/reawakening-gaming"
        );
        for needle in [
            "--app-install",
            "com.valvesoftware.Steam",
            "net.lutris.Lutris",
            "com.heroicgameslauncher.hgl",
            "net.davidotek.pupgui2",
            "flatpak install -y --system --noninteractive flathub",
            "mesa-vulkan-drivers",
        ] {
            assert!(helper.contains(needle), "helper is missing {needle}");
        }
        assert!(
            !helper.contains("dpkg --add-architecture i386"),
            "Flatpak Steam must not enable i386 system-wide"
        );
        assert!(
            !helper.contains("steam-installer") && !helper.contains("--install steam"),
            "Steam must not use the Debian package path"
        );
    }

    #[test]
    fn no_gaming_package_is_in_the_default_package_lists() {
        let list = include_str!(
            "../../../distro/config/package-lists/refurb-desktop.list.chroot"
        );
        for def in COMPONENTS.iter() {
            let named = list
                .lines()
                .map(str::trim)
                .any(|line| line == def.package || line.starts_with(&format!("{} ", def.package)));
            assert!(!named, "{} must stay out of the default ISO", def.package);
        }
        for old in ["steam-installer", "lutris", "protonup-qt"] {
            let named = list
                .lines()
                .map(str::trim)
                .any(|line| line == old || line.starts_with(&format!("{old} ")));
            assert!(!named, "{old} must stay out of the default ISO");
        }
    }

    #[test]
    fn compatibility_note_is_accurate_and_does_not_require_32_bit_for_every_game() {
        assert!(COMPAT_NOTE.contains("64-bit"));
        assert!(COMPAT_NOTE.contains("most modern games are 64-bit"));
        assert!(COMPAT_NOTE.contains("Some gaming apps and older Windows games"));
        assert!(COMPAT_NOTE.contains("Steam from Flathub"));
        assert!(!COMPAT_NOTE.contains("Steam turns them on"));
        assert!(!COMPAT_NOTE.to_ascii_lowercase().contains("every game"));
    }

    #[test]
    fn states_come_from_the_actual_scan_and_the_running_install() {
        let mut steam = component("steam");
        assert_eq!(
            state_of(&steam, None, &[]),
            InstallState::NotInstalled
        );
        assert_eq!(
            state_of(&steam, Some("steam"), &[]),
            InstallState::Installing
        );
        assert_eq!(
            state_of(&steam, None, &[("steam".into(), "no network".into())]),
            InstallState::Failed
        );
        steam.installed = true;
        assert_eq!(state_of(&steam, None, &[]), InstallState::Installed);
        // An installed component wins over an old failure entry.
        assert_eq!(
            state_of(&steam, None, &[("steam".into(), "old error".into())]),
            InstallState::Installed
        );
        let mut gamescope = component("gamescope");
        gamescope.available = false;
        assert_eq!(
            state_of(&gamescope, None, &[]),
            InstallState::Unavailable
        );
    }

    #[test]
    fn progress_percentages_are_read_from_flatpak_lines() {
        assert_eq!(percent_in("Downloading… 42%"), Some(0.42));
        assert_eq!(percent_in("Installing… 100%"), Some(1.0));
        assert_eq!(percent_in("Downloading 12.5%"), Some(0.125));
        assert_eq!(percent_in("No percentage here"), None);
        assert_eq!(percent_in("999%"), None);
    }
}
