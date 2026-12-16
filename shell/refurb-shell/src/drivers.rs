//! Hardware and driver detection for Settings → Drivers and Settings → Gaming.
//!
//! Everything here is read from `/sys`, `/dev`, `/proc` and a few short package
//! queries, on a worker thread, only when the user opens the page or presses
//! Refresh. Nothing runs in the background, nothing is cached on disk, and the
//! report is dropped when the scan result is replaced.
//!
//! The rule for the report is: a device being present does not mean it is
//! broken. A device with its driver bound and working is shown as Working. A
//! device is marked "Needs attention" only when the kernel has no driver bound
//! for it, or when the driver is bound but no interface/card/render node exists
//! — the reliable signs of a missing driver or firmware. Nothing here claims a
//! device is broken just because it is old or because its vendor is unfamiliar.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// How a detected device is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// Driver bound and the device is ready.
    Working,
    /// Hardware found, but no driver, interface, card or render node is ready.
    Attention,
    /// Nothing of this kind was found on this computer.
    Absent,
}

impl State {
    pub fn label(self) -> &'static str {
        match self {
            State::Working => "Working",
            State::Attention => "Needs attention",
            State::Absent => "Not found",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Device {
    pub name: String,
    pub detail: String,
    pub state: State,
    pub note: String,
}

/// A Debian firmware package the page can offer for a device that needs
/// attention. Whether it is installed and whether Debian 13 carries it are
/// checked at scan time, so the page never offers something the archive does
/// not have.
#[derive(Clone, Debug)]
pub struct Offer {
    pub package: String,
    pub title: String,
    pub reason: String,
    pub installed: bool,
    pub available: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Report {
    pub graphics: Vec<Device>,
    pub wifi: Vec<Device>,
    pub bluetooth: Vec<Device>,
    pub audio: Vec<Device>,
    pub acceleration: String,
    pub vulkan: Vec<String>,
    pub offers: Vec<Offer>,
}

impl Report {
    pub fn issues(&self) -> usize {
        self.graphics
            .iter()
            .chain(self.wifi.iter())
            .chain(self.bluetooth.iter())
            .chain(self.audio.iter())
            .filter(|d| d.state == State::Attention)
            .count()
    }

    pub fn offers_to_install(&self) -> usize {
        self.offers
            .iter()
            .filter(|o| !o.installed && o.available)
            .count()
    }
}

/// The graphics facts the Gaming page reuses from the Driver Manager scan.
#[derive(Clone, Debug, Default)]
pub struct GraphicsSummary {
    pub acceleration: String,
    pub vulkan: Vec<String>,
    /// A real GPU (Intel, AMD, NVIDIA) with its hardware driver bound.
    pub hardware: bool,
}

struct Pci {
    class: u32,
    vendor: String,
    device: String,
    driver: Option<String>,
}

fn trim_file(path: &Path) -> Option<String> {
    std::fs::read_to_string(path)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn command_output(prog: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(prog)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    Some(String::from_utf8_lossy(&out.stdout).to_string())
}

pub fn vendor_name(id: &str) -> &'static str {
    match id.to_ascii_lowercase().as_str() {
        "0x8086" => "Intel",
        "0x1002" => "AMD",
        "0x1022" => "AMD",
        "0x10de" => "NVIDIA",
        "0x10ec" => "Realtek",
        "0x168c" => "Qualcomm Atheros",
        "0x14e4" => "Broadcom",
        "0x14c3" => "MediaTek",
        "0x11ab" => "Marvell",
        "0x1234" | "0x1b36" | "0x1af4" => "Virtual machine",
        "0x15ad" => "VMware",
        "0x80ee" => "VirtualBox",
        "0x5333" => "S3 Graphics",
        "0x1a03" => "ASPEED",
        _ => "Unknown",
    }
}

fn pci_devices() -> Vec<Pci> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir("/sys/bus/pci/devices") else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let class = trim_file(&path.join("class"))
            .and_then(|s| u32::from_str_radix(s.trim_start_matches("0x"), 16).ok())
            .unwrap_or(0)
            >> 16;
        let vendor = trim_file(&path.join("vendor")).unwrap_or_default();
        let device = trim_file(&path.join("device")).unwrap_or_default();
        let driver = std::fs::read_link(path.join("driver"))
            .ok()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string()));
        out.push(Pci {
            class,
            vendor,
            device,
            driver,
        });
    }
    out.sort_by(|a, b| (a.class, &a.vendor).cmp(&(b.class, &b.vendor)));
    out
}

fn has_render_node() -> bool {
    std::fs::read_dir("/dev/dri")
        .map(|entries| {
            entries.flatten().any(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with("renderD")
            })
        })
        .unwrap_or(false)
}

/// Human label for one Vulkan ICD JSON file name.
pub fn vulkan_label(file_name: &str) -> String {
    let f = file_name.to_ascii_lowercase();
    if f.contains("intel") {
        "Intel (Mesa anv)".to_string()
    } else if f.contains("radeon") || f.contains("amd") {
        "AMD (Mesa radv)".to_string()
    } else if f.starts_with("nv_") || f.contains("nouveau") {
        "NVIDIA (nouveau)".to_string()
    } else if f.contains("lvp") || f.contains("lavapipe") {
        "Software (llvmpipe)".to_string()
    } else if f.contains("virtio") {
        "Virtio GPU".to_string()
    } else if f.contains("bv") || f.contains("broadcom") {
        "Broadcom (V3D)".to_string()
    } else {
        file_name.trim_end_matches(".json").to_string()
    }
}

/// Vulkan drivers whose ICD JSON is installed on this machine.
pub fn vulkan_icds() -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir("/usr/share/vulkan/icd.d")
        .map(|entries| {
            entries
                .flatten()
                .map(|e| e.file_name().to_string_lossy().to_string())
                .filter(|name| name.ends_with(".json"))
                .map(|name| vulkan_label(&name))
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out.dedup();
    out
}

const HARDWARE_DRIVERS: [&str; 7] = ["i915", "xe", "amdgpu", "radeon", "nouveau", "nvidia", "vmwgfx"];
const VIRTUAL_DRIVERS: [&str; 8] = [
    "bochs-drm",
    "virtio_gpu",
    "qxl",
    "vmwgfx",
    "vkms",
    "simpledrm",
    "efifb",
    "vesafb",
];

fn is_real_gpu_vendor(vendor: &str) -> bool {
    matches!(
        vendor.to_ascii_lowercase().as_str(),
        "0x8086" | "0x1002" | "0x10de"
    )
}

fn firmware_for_wifi(vendor: &str) -> Option<(&'static str, &'static str)> {
    match vendor.to_ascii_lowercase().as_str() {
        "0x8086" => Some(("firmware-iwlwifi", "Intel Wi-Fi firmware")),
        "0x10ec" => Some(("firmware-realtek", "Realtek firmware")),
        "0x168c" => Some(("firmware-atheros", "Qualcomm Atheros Wi-Fi firmware")),
        "0x14e4" => Some(("firmware-brcm80211", "Broadcom Wi-Fi firmware")),
        "0x14c3" => Some(("firmware-mediatek", "MediaTek Wi-Fi firmware")),
        "0x11ab" => Some(("firmware-misc-nonfree", "Marvell firmware")),
        _ => None,
    }
}

fn firmware_for_gpu(vendor: &str) -> Option<(&'static str, &'static str)> {
    match vendor.to_ascii_lowercase().as_str() {
        "0x8086" => Some(("firmware-intel-graphics", "Intel graphics firmware")),
        "0x1002" => Some(("firmware-amd-graphics", "AMD graphics firmware")),
        _ => None,
    }
}

/// Whether a Debian package is installed and whether the configured Debian 13
/// archive has a candidate for it.
/// True when apt has package lists to answer questions from. The image is
/// slim (no lists stored in the squashfs) and neither the live session nor a
/// newly installed system has any until something runs `apt-get update`, which
/// the install helpers do themselves. Without lists `apt-cache` knows no
/// candidates, and that must not be reported to the user as "not available".
pub fn apt_lists_ready() -> bool {
    std::fs::read_dir("/var/lib/apt/lists")
        .map(|entries| {
            entries.flatten().any(|entry| {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                !(name == "lock"
                    || name == "partial"
                    || name == "auxfiles"
                    || name.starts_with('.'))
            })
        })
        .unwrap_or(false)
}

/// Whether a package is installed and whether it can be installed. When apt has
/// no lists yet, `known_available` is used: it is the answer this release
/// checked against Debian 13's archive (and the helper runs `apt-get update`
/// before installing, so the install itself still asks the real archive).
pub fn apt_package_state_for(pkg: &str, known_available: bool) -> (bool, bool) {
    let installed = command_output("dpkg-query", &["-W", "-f=${Status}", pkg])
        .map(|s| s.contains("install ok installed"))
        .unwrap_or(false);
    let available = if apt_lists_ready() {
        command_output("apt-cache", &["policy", pkg])
            .map(|s| {
                s.lines().any(|line| {
                    let t = line.trim();
                    t.starts_with("Candidate:") && !t.contains("(none)")
                })
            })
            .unwrap_or(false)
    } else {
        known_available
    };
    (installed, available)
}

/// Installed and available state for a package this release knows is in
/// Debian 13 (every firmware package the Driver Manager offers is shipped in
/// the r19.4 image itself, so it exists in the archive).
pub fn apt_package_state(pkg: &str) -> (bool, bool) {
    apt_package_state_for(pkg, true)
}

fn push_offer(offers: &mut Vec<Offer>, package: &str, title: &str, reason: &str) {
    if offers.iter().any(|o| o.package == package) {
        return;
    }
    let (installed, available) = apt_package_state(package);
    offers.push(Offer {
        package: package.to_string(),
        title: title.to_string(),
        reason: reason.to_string(),
        installed,
        available,
    });
}

fn graphics_report(
    pci: &[Pci],
    render: bool,
    vulkan: &[String],
) -> (Vec<Device>, GraphicsSummary) {
    let gpus: Vec<&Pci> = pci.iter().filter(|p| p.class == 0x03).collect();
    let mut devices = Vec::new();
    let mut hardware = false;
    for gpu in &gpus {
        let vendor = vendor_name(&gpu.vendor);
        let real = is_real_gpu_vendor(&gpu.vendor);
        let detail = format!(
            "{}:{} · driver: {}",
            gpu.vendor,
            gpu.device,
            gpu.driver.as_deref().unwrap_or("none")
        );
        let (state, note) = match gpu.driver.as_deref() {
            Some(d) if HARDWARE_DRIVERS.contains(&d) => {
                if render {
                    hardware = true;
                    (State::Working, "The graphics driver is loaded and a render device is present. Hardware acceleration is available.".to_string())
                } else {
                    (State::Attention, format!("The {d} driver is loaded, but no render device (/dev/dri/renderD*) exists yet.")) 
                }
            }
            Some(d) if VIRTUAL_DRIVERS.contains(&d) => (
                State::Working,
                format!("Virtual display driver ({d}). Software rendering is expected here; this is not a driver problem."),
            ),
            Some(d) => (
                State::Working,
                format!("Driver {d} is loaded. Hardware acceleration could not be confirmed from this device."),
            ),
            None => {
                if real {
                    (
                        State::Attention,
                        "No graphics driver is loaded. The desktop may be using software rendering.".to_string(),
                    )
                } else {
                    (
                        State::Working,
                        "A display adapter is present with no separate driver; this is normal for a virtual or basic display.".to_string(),
                    )
                }
            }
        };
        devices.push(Device {
            name: format!("{vendor} graphics"),
            detail,
            state,
            note,
        });
    }
    if gpus.is_empty() {
        devices.push(Device {
            name: "Graphics adapter".to_string(),
            detail: String::new(),
            state: State::Absent,
            note: "No graphics adapter was found. The desktop uses software rendering.".to_string(),
        });
    }
    let acceleration = if hardware && render {
        "Hardware acceleration is available.".to_string()
    } else if render {
        "Software rendering (no hardware GPU acceleration detected).".to_string()
    } else {
        "No render device found; the desktop uses software rendering.".to_string()
    };
    let summary = GraphicsSummary {
        acceleration,
        vulkan: vulkan.to_vec(),
        hardware,
    };
    (devices, summary)
}

fn wifi_report(pci: &[Pci], offers: &mut Vec<Offer>) -> Vec<Device> {
    let mut devices = Vec::new();
    let ifaces: Vec<String> = std::fs::read_dir("/sys/class/net")
        .map(|entries| {
            entries
                .flatten()
                .filter(|e| {
                    let p = e.path();
                    p.join("wireless").exists() || p.join("phy80211").exists()
                })
                .map(|e| e.file_name().to_string_lossy().to_string())
                .collect()
        })
        .unwrap_or_default();
    let wifi_pci: Vec<&Pci> = pci.iter().filter(|p| p.class == 0x0280).collect();
    for dev in &wifi_pci {
        let vendor = vendor_name(&dev.vendor);
        let detail = format!(
            "{}:{} · driver: {}",
            dev.vendor,
            dev.device,
            dev.driver.as_deref().unwrap_or("none")
        );
        let (state, note) = match dev.driver.as_deref() {
            None => (
                State::Attention,
                "No driver is loaded for this Wi-Fi device. Its driver or firmware may be missing.".to_string(),
            ),
            Some(driver) if ifaces.is_empty() => (
                State::Attention,
                format!("The {driver} driver is loaded, but no wireless interface is ready. Firmware may be missing."),
            ),
            Some(driver) => (
                State::Working,
                format!("The {driver} driver is loaded and {} is ready.", ifaces.join(", ")),
            ),
        };
        devices.push(Device {
            name: format!("{vendor} Wi-Fi"),
            detail,
            state,
            note,
        });
        if state == State::Attention {
            if let Some((pkg, title)) = firmware_for_wifi(&dev.vendor) {
                push_offer(
                    offers,
                    pkg,
                    title,
                    &format!("Wi-Fi ({vendor}) has no working interface."),
                );
            }
        }
    }
    if wifi_pci.is_empty() {
        if let Some(first) = ifaces.first() {
            devices.push(Device {
                name: "Wi-Fi adapter".to_string(),
                detail: format!("interface: {first}"),
                state: State::Working,
                note: format!("{} is ready.", ifaces.join(", ")),
            });
        } else {
            devices.push(Device {
                name: "Wi-Fi hardware".to_string(),
                detail: String::new(),
                state: State::Absent,
                note: "No Wi-Fi hardware was found on this computer.".to_string(),
            });
        }
    }
    devices
}

fn usb_bluetooth() -> Vec<String> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir("/sys/bus/usb/devices") else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let class = trim_file(&path.join("bInterfaceClass")).unwrap_or_default();
        let sub = trim_file(&path.join("bInterfaceSubClass")).unwrap_or_default();
        if class.eq_ignore_ascii_case("e0") && sub.eq_ignore_ascii_case("01") {
            let vendor = trim_file(&path.join("idVendor")).unwrap_or_default();
            let product = trim_file(&path.join("idProduct")).unwrap_or_default();
            out.push(format!("{vendor}:{product}"));
        }
    }
    out
}

fn bluetooth_report() -> Vec<Device> {
    let mut devices = Vec::new();
    let adapters: Vec<String> = std::fs::read_dir("/sys/class/bluetooth")
        .map(|entries| {
            entries
                .flatten()
                .map(|e| e.file_name().to_string_lossy().to_string())
                .filter(|name| name.starts_with("hci"))
                .collect()
        })
        .unwrap_or_default();
    if !adapters.is_empty() {
        devices.push(Device {
            name: "Bluetooth adapter".to_string(),
            detail: adapters.join(", "),
            state: State::Working,
            note: format!("{} is ready.", adapters.join(", ")),
        });
        return devices;
    }
    let usb = usb_bluetooth();
    if !usb.is_empty() {
        devices.push(Device {
            name: "Bluetooth hardware".to_string(),
            detail: format!("USB {}", usb.join(", ")),
            state: State::Attention,
            note: "Bluetooth hardware is present, but no Bluetooth adapter is ready. Its firmware may be missing."
                .to_string(),
        });
    } else {
        devices.push(Device {
            name: "Bluetooth hardware".to_string(),
            detail: String::new(),
            state: State::Absent,
            note: "No Bluetooth hardware was found on this computer.".to_string(),
        });
    }
    devices
}

fn audio_report(pci: &[Pci], offers: &mut Vec<Offer>) -> Vec<Device> {
    let mut devices = Vec::new();
    let cards_text = std::fs::read_to_string("/proc/asound/cards").unwrap_or_default();
    let cards: Vec<String> = std::fs::read_dir("/sys/class/sound")
        .map(|entries| {
            entries
                .flatten()
                .map(|e| e.file_name().to_string_lossy().to_string())
                .filter(|name| {
                    name.starts_with("card")
                        && name.len() > 4
                        && name[4..].chars().all(|c| c.is_ascii_digit())
                })
                .map(|name| {
                    let id = trim_file(&PathBuf::from("/sys/class/sound").join(&name).join("id"))
                        .unwrap_or_default();
                    if id.is_empty() {
                        name
                    } else {
                        id
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    for card in &cards {
        let detail = cards_text
            .lines()
            .find(|line| line.contains(&format!("[{card}")))
            .map(|line| line.trim().to_string())
            .unwrap_or_default();
        devices.push(Device {
            name: format!("Audio: {card}"),
            detail,
            state: State::Working,
            note: "The sound card is ready.".to_string(),
        });
    }
    let audio_pci: Vec<&Pci> = pci
        .iter()
        .filter(|p| p.class == 0x0403 || p.class == 0x0401)
        .collect();
    if cards.is_empty() && !audio_pci.is_empty() {
        let vendor = vendor_name(&audio_pci[0].vendor);
        devices.push(Device {
            name: format!("{vendor} audio"),
            detail: format!(
                "{}:{} · driver: {}",
                audio_pci[0].vendor,
                audio_pci[0].device,
                audio_pci[0].driver.as_deref().unwrap_or("none")
            ),
            state: State::Attention,
            note: "Audio hardware is present, but no sound card is ready. Its firmware or driver may be missing."
                .to_string(),
        });
        if audio_pci[0].vendor.eq_ignore_ascii_case("0x8086") {
            push_offer(
                offers,
                "firmware-sof-signed",
                "Intel Sound Open Firmware",
                "Intel audio has no ready sound card.",
            );
            push_offer(
                offers,
                "firmware-intel-sound",
                "Intel audio firmware (older laptops)",
                "Intel audio has no ready sound card.",
            );
        }
    }
    if cards.is_empty() && audio_pci.is_empty() {
        devices.push(Device {
            name: "Audio hardware".to_string(),
            detail: String::new(),
            state: State::Absent,
            note: "No audio hardware was found on this computer.".to_string(),
        });
    }
    devices
}

/// Scan this computer once. Called on a worker thread.
pub fn scan() -> Report {
    let pci = pci_devices();
    let render = has_render_node();
    let vulkan = vulkan_icds();
    let mut offers = Vec::new();
    let (mut graphics, summary) = graphics_report(&pci, render, &vulkan);
    // Missing graphics firmware is only offered when a real GPU has no working
    // driver: a virtual adapter or a working driver never triggers a package.
    for dev in &mut graphics {
        if dev.state != State::Attention {
            continue;
        }
        let vendor = if dev.name.starts_with("Intel") {
            "0x8086"
        } else if dev.name.starts_with("AMD") {
            "0x1002"
        } else {
            ""
        };
        if let Some((pkg, title)) = firmware_for_gpu(vendor) {
            push_offer(&mut offers, pkg, title, &format!("{} has no working driver.", dev.name));
        }
    }
    let wifi = wifi_report(&pci, &mut offers);
    let bluetooth = bluetooth_report();
    let audio = audio_report(&pci, &mut offers);
    Report {
        graphics,
        wifi,
        bluetooth,
        audio,
        acceleration: summary.acceleration,
        vulkan,
        offers,
    }
}

/// The graphics part alone, for the Gaming page.
pub fn graphics_summary() -> GraphicsSummary {
    let pci = pci_devices();
    let render = has_render_node();
    let vulkan = vulkan_icds();
    graphics_report(&pci, render, &vulkan).1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vendors_and_package_maps_are_stable() {
        assert_eq!(vendor_name("0x8086"), "Intel");
        assert_eq!(vendor_name("0x10DE"), "NVIDIA");
        assert_eq!(vendor_name("0x1234"), "Virtual machine");
        assert_eq!(firmware_for_wifi("0x8086").map(|f| f.0), Some("firmware-iwlwifi"));
        assert_eq!(firmware_for_wifi("0x14e4").map(|f| f.0), Some("firmware-brcm80211"));
        assert_eq!(firmware_for_wifi("0xffff"), None);
        assert_eq!(firmware_for_gpu("0x8086").map(|f| f.0), Some("firmware-intel-graphics"));
        assert_eq!(firmware_for_gpu("0x10de"), None);
    }

    #[test]
    fn vulkan_drivers_get_readable_names() {
        assert_eq!(vulkan_label("intel_icd.x86_64.json"), "Intel (Mesa anv)");
        assert_eq!(vulkan_label("radeon_icd.x86_64.json"), "AMD (Mesa radv)");
        assert_eq!(vulkan_label("nv_icd.x86_64.json"), "NVIDIA (nouveau)");
        assert_eq!(vulkan_label("lvp_icd.x86_64.json"), "Software (llvmpipe)");
        assert_eq!(vulkan_label("virtio_icd.x86_64.json"), "Virtio GPU");
        assert_eq!(vulkan_label("other.json"), "other");
    }

    #[test]
    fn a_virtual_gpu_is_working_not_broken() {
        let pci = vec![Pci {
            class: 0x03,
            vendor: "0x1234".into(),
            device: "0x1111".into(),
            driver: Some("bochs-drm".into()),
        }];
        let (devices, summary) = graphics_report(&pci, true, &[]);
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0].state, State::Working);
        assert!(!summary.hardware);
        assert!(summary.acceleration.contains("Software rendering"));
    }

    #[test]
    fn a_real_gpu_with_no_driver_needs_attention() {
        let pci = vec![Pci {
            class: 0x03,
            vendor: "0x8086".into(),
            device: "0x9a49".into(),
            driver: None,
        }];
        let (devices, summary) = graphics_report(&pci, true, &[]);
        assert_eq!(devices[0].state, State::Attention);
        assert!(!summary.hardware);
        assert!(devices[0].note.contains("No graphics driver"));
    }

    #[test]
    fn a_real_gpu_with_its_driver_is_hardware_accelerated() {
        let pci = vec![Pci {
            class: 0x03,
            vendor: "0x1002".into(),
            device: "0x15bf".into(),
            driver: Some("amdgpu".into()),
        }];
        let (devices, summary) = graphics_report(&pci, true, &["AMD (Mesa radv)".into()]);
        assert_eq!(devices[0].state, State::Working);
        assert!(summary.hardware);
        assert_eq!(summary.vulkan, vec!["AMD (Mesa radv)".to_string()]);
        assert!(summary.acceleration.starts_with("Hardware acceleration"));
    }

    #[test]
    fn no_gpu_is_reported_as_absent() {
        let (devices, summary) = graphics_report(&[], false, &[]);
        assert_eq!(devices[0].state, State::Absent);
        assert!(!summary.hardware);
        assert!(summary.acceleration.contains("software rendering"));
    }
}
