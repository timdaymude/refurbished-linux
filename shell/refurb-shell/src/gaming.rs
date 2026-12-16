//! Optional gaming setup for Settings → Gaming ("Prepare My Computer for Gaming").
//!
//! Nothing here is installed in the default image. The page lists the supported
//! components, reuses the Driver Manager's graphics facts, and installs only
//! what the user ticks and confirms, through the `reawakening-gaming` helper
//! (run by pkexec). Package availability is checked against Debian 13's own
//! configured archive and Flathub; components the repositories do not carry are
//! shown as unavailable with the reason instead of being offered.

use crate::drivers;

/// The fixed component table. Any change here must also be made in
/// /usr/lib/refurb/reawakening-gaming, which validates the same ids.
pub struct ComponentDef {
    pub id: &'static str,
    pub name: &'static str,
    pub detail: &'static str,
    pub source: Source,
    pub package: &'static str,
    /// True when Debian 13's archive carries the package. Used only while apt
    /// has no package lists yet (see drivers::apt_lists_ready); gamescope is the
    /// one component Debian 13 does not carry.
    pub debian13: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// Debian 13's configured apt archive (main/contrib/non-free).
    Debian,
    /// Flathub, configured system-wide in the image.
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

pub const COMPONENTS: [ComponentDef; 8] = [
    ComponentDef {
        id: "steam",
        name: "Steam",
        detail: "Valve's game store and library. Turns on 32-bit libraries, which Steam needs.",
        source: Source::Debian,
        package: "steam-installer",
        debian13: true,
    },
    ComponentDef {
        id: "lutris",
        name: "Lutris",
        detail: "Game manager for Windows games, emulators and other launchers.",
        source: Source::Debian,
        package: "lutris",
        debian13: true,
    },
    ComponentDef {
        id: "heroic",
        name: "Heroic Games Launcher",
        detail: "Launcher for Epic, GOG and Amazon Prime Games.",
        source: Source::Flathub,
        package: "com.heroicgameslauncher.hgl",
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
        id: "protonup-qt",
        name: "ProtonUp-Qt",
        detail: "Installs and manages Proton and Wine versions.",
        source: Source::Flathub,
        package: "net.davidotek.pupgui2",
        debian13: true,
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

#[derive(Clone, Debug)]
pub struct Component {
    pub id: &'static str,
    pub name: &'static str,
    pub detail: &'static str,
    pub source: &'static str,
    pub installed: bool,
    pub available: bool,
    /// Why a component cannot be selected, when it cannot.
    pub note: String,
}

#[derive(Clone, Debug)]
pub struct Report {
    pub components: Vec<Component>,
    /// True when Debian's i386 foreign architecture is enabled.
    pub foreign_i386: bool,
    pub acceleration: String,
    pub vulkan: Vec<String>,
    /// Plain-language notes about what this machine can and cannot do.
    pub notes: Vec<String>,
}

/// The application ids Flatpak reports as installed for the whole system, in
/// one call (one `flatpak info` per component made the page slow to open).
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

pub fn foreign_i386() -> bool {
    std::process::Command::new("dpkg")
        .arg("--print-foreign-architectures")
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .map(|out| {
            String::from_utf8_lossy(&out.stdout)
                .lines()
                .any(|l| l.trim() == "i386")
        })
        .unwrap_or(false)
}

fn state_for(def: &ComponentDef, flatpaks: &[String]) -> (bool, bool, String) {
    match def.source {
        Source::Debian => {
            let (installed, available) =
                drivers::apt_package_state_for(def.package, def.debian13);
            let note = if installed {
                String::new()
            } else if available {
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
    let i386 = foreign_i386();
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
    if i386 {
        notes.push("32-bit compatibility libraries: enabled (i386 architecture).".to_string());
    } else {
        notes.push(
            "32-bit compatibility libraries: not enabled. Steam turns them on when it is installed; other 32-bit games need Steam or the i386 architecture enabled."
                .to_string(),
        );
    }
    let flatpaks = installed_flatpaks();
    let mut components = Vec::new();
    for def in COMPONENTS.iter() {
        let (installed, available, note) = state_for(def, &flatpaks);
        components.push(Component {
            id: def.id,
            name: def.name,
            detail: def.detail,
            source: def.source.label(),
            installed,
            available,
            note,
        });
    }
    Report {
        components,
        foreign_i386: i386,
        acceleration: graphics.acceleration,
        vulkan: graphics.vulkan,
        notes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn no_gaming_package_is_in_the_default_package_lists() {
        let list = include_str!(
            "../../../distro/config/package-lists/refurb-desktop.list.chroot"
        );
        for def in COMPONENTS.iter().filter(|c| c.source == Source::Debian) {
            let named = list
                .lines()
                .map(str::trim)
                .any(|line| line == def.package || line.starts_with(&format!("{} ", def.package)));
            assert!(!named, "{} must stay out of the default ISO", def.package);
        }
    }
}
