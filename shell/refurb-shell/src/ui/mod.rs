//! The Reawakening OS interface.
//!
//! One `App` holds all interface state and draws every surface. Surfaces are
//! plain pixel buffers plus a list of hit regions, so the same code renders to
//! a Wayland surface in a live session and to a PNG in a unit test.

pub mod bar;
pub mod deskicons;
pub mod dialog;
pub mod display;
pub mod launcher;
pub mod quick;
pub mod settings;
pub mod widgets;

use std::time::Instant;

use tiny_skia::{Color, Pixmap, Rect};

use crate::apps::{self, App as DesktopApp};
use crate::system::{BtDevice, BtStatus, PowerAction, WifiNetwork, WifiSec};
use crate::text::TextEngine;
use crate::{displays, icons, prefs, render, theme, wallpaper};

pub use widgets::Ctx;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    /// Full-output wallpaper layer, drawn once per output-size change.
    Desktop,
    Bar,
    /// The same wallpaper and bar, on a second or further display. The number is
    /// the index of the output in the order the compositor advertised them.
    DesktopOn(u32),
    BarOn(u32),
    Launcher,
    Quick,
    /// The power menu: small card with Lock, Restart and Shut down.
    PowerMenu,
    /// The power confirmation: a full-screen modal that holds the keyboard.
    Dialog,
    Settings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowKind {
    Settings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Updates,
    Drivers,
    Gaming,
    SignIn,
    Remote,
    Display,
    Appearance,
    Keyboard,
    Sound,
    Power,
    About,
}

impl Section {
    pub const ALL: [Section; 11] = [
        Section::Updates,
        Section::Drivers,
        Section::Gaming,
        Section::SignIn,
        Section::Remote,
        Section::Display,
        Section::Appearance,
        Section::Keyboard,
        Section::Sound,
        Section::Power,
        Section::About,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Section::Updates => "Updates",
            Section::Drivers => "Drivers",
            Section::Gaming => "Gaming",
            Section::SignIn => "Sign in",
            Section::Remote => "Remote",
            Section::Display => "Display",
            Section::Appearance => "Appearance",
            Section::Keyboard => "Keyboard",
            Section::Sound => "Sound",
            Section::Power => "Power",
            Section::About => "About",
        }
    }

    pub fn glyph(self) -> icons::Glyph {
        match self {
            Section::Updates => icons::Glyph::Refresh,
            Section::Drivers => icons::Glyph::Gear,
            Section::Gaming => icons::Glyph::Play,
            Section::SignIn => icons::Glyph::Lock,
            Section::Remote => icons::Glyph::Globe,
            Section::Display => icons::Glyph::Display,
            Section::Appearance => icons::Glyph::Moon,
            Section::Keyboard => icons::Glyph::Apps,
            Section::Sound => icons::Glyph::Volume,
            Section::Power => icons::Glyph::Power,
            Section::About => icons::Glyph::Shield,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    None,
    Launcher,
    WifiPassword,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SliderKind {
    Volume,
    Brightness,
}

/// A window known to the compositor, used by the taskbar.
#[derive(Clone, Debug)]
pub struct Toplevel {
    pub handle: usize,
    pub title: String,
    pub app_id: String,
    pub active: bool,
}

/// The launcher's right-click menu: which application it is for, and where the
/// pointer asked for it.
#[derive(Clone, Copy, Debug)]
pub struct LauncherMenu {
    pub app: usize,
    pub x: f32,
    pub y: f32,
}

/// A part of the system that an established program handles better than this
/// shell can: the full NetworkManager, BlueZ and PipeWire interfaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    WifiSettings,
    BluetoothDevices,
    SoundSettings,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Nothing,
    LauncherOpen,
    LauncherClose,
    LauncherChar(char),
    LauncherBackspace,
    Launch(usize),
    /// Put this installed application's shortcut on the desktop (the launcher
    /// picker and the launcher's right-click menu both use this).
    LauncherAdd(usize),
    /// Open the launcher's right-click menu for an application.
    LauncherMenu(usize),
    LauncherMenuClose,
    /// Scroll the All Applications grid by this many rows (negative is up).
    LauncherScroll(i32),
    /// A press on the launcher's scrollbar: the session takes hold of the thumb
    /// and follows the pointer until the button is released.
    LauncherScrollbar,
    /// Move the keyboard selection through the grid or the search results:
    /// -1 / +1 is one application, -5 / +5 is a whole row of the grid.
    LauncherMove(i32),
    /// Pin this application to the taskbar, or unpin it if it is already there.
    LauncherPin(usize),
    /// A taskbar icon: focus the running window, or start the application.
    LaunchPinned(usize),
    /// A click on a desktop icon (selects it, or opens it on a double click).
    DeskIcon(usize),
    /// Right-click on a desktop icon.
    DeskMenu(usize),
    /// Right-click on an empty part of the desktop.
    DeskMenuEmpty,
    DeskMenuClose,
    DeskMenuShortcuts,
    DeskOpen,
    DeskRename,
    DeskDelete,
    /// Put the selected desktop file on the desktop clipboard, for a move or a
    /// copy; Paste is what actually touches the files.
    DeskCut,
    DeskCopy,
    /// Duplicate (or move) the clipboard item into the desktop.
    DeskPaste,
    /// Remove the file for good, after the confirmation card.
    DeskDeleteForever,
    /// Show size, type, location and modification time for an icon.
    DeskProperties,
    /// Close the desktop's properties or delete card without doing anything.
    DeskDialogClose,
    /// Carry out the permanent delete the card is asking about.
    DeskDeleteConfirm,
    DeskNewFolder,
    /// Create an empty "New Text Document.txt" on the desktop and start its
    /// rename, as the Windows desktop does.
    DeskNewText,
    DeskRefresh,
    DeskRenameChar(char),
    DeskRenameBackspace,
    DeskRenameCommit,
    DeskRenameCancel,
    ActivateToplevel(usize),
    /// A click on one of the bar's workspace boxes: show that workspace.
    Workspace(usize),
    SearchWeb,
    QuickToggle,
    QuickClose,
    /// Answer the power confirmation without a power action.
    DialogCancel,
    /// Carry out the power action the confirmation is asking about.
    DialogConfirm,
    /// Move the keyboard focus between Cancel and the destructive button.
    DialogFocus(bool),
    WifiPower,
    WifiList,
    WifiRescan,
    WifiPick(usize),
    WifiPasswordChar(char),
    WifiPasswordBackspace,
    WifiPasswordSubmit,
    /// Give the password field the keyboard focus (a click on the field).
    WifiPasswordFocus,
    WifiForget,
    BtPower,
    BtList,
    BtRescan,
    BtPick(usize),
    BtToggleDevice(usize),
    VolumeSet(f32),
    BrightnessSet(f32),
    MuteToggle,
    WindowOpen(WindowKind),
    WindowClose(WindowKind),
    /// A press on the Settings titlebar: ask the compositor to move the window.
    WindowDrag,
    /// Open or close the small power menu at the far-left of the bar.
    PowerMenuToggle,
    PowerMenuClose,
    /// Hand a job to a proven program instead of drawing it here.
    OpenTool(Tool),
    Section(Section),
    UpdateCheck,
    UpdateInstall,
    /// Allow or refuse Cockpit access from the local network (asks for the
    /// account password through the polkit agent).
    RemoteToggle,
    /// Re-read the socket state, the LAN address and the URL.
    RemoteRefresh,
    /// Copy one of the addresses in `remote.urls` to the clipboard.
    RemoteCopy(usize),
    /// Open this computer's own Cockpit page in Brave.
    RemoteOpen,
    /// Choose a picture by index in the catalogue the panel is showing.
    Wallpaper(usize),
    /// Open the user's pictures in the file manager, where the same picture can
    /// be set with a right click.
    WallpaperBrowse,
    /// Switch the bar clock between 24-hour and 12-hour.
    ClockFormat(prefs::Clock),
    /// Centre the taskbar's applications, or line them up on the left.
    TaskbarAlign(prefs::Taskbar),
    /// Choose which key acts as Super (takes effect at the next sign-in).
    SuperKey(prefs::SuperKey),
    /// Turn automatic Debian security updates on or off.
    SecurityAutoToggle,
    /// Scan this computer's hardware and drivers again (Settings → Drivers).
    DriversScan,
    /// Ask to install one of the offered firmware packages (its index).
    DriverPrepare(usize),
    /// Install the firmware package the confirmation card is showing.
    DriverInstall,
    /// Close the installation card without installing anything.
    DriverCancel,
    /// Scan the gaming apps, system components and graphics facts again.
    GamingRefresh,
    /// Install (or retry) the component at this index. A Flathub application
    /// starts at once without a password; a Debian system component opens the
    /// confirmation card first.
    GamingInstall(usize),
    /// Install the Debian system component the confirmation card is showing.
    GamingConfirmInstall,
    /// Close the gaming confirmation card.
    GamingConfirmCancel,
    /// Turn automatic sign-in off (asks for the password) or back on.
    AutoLoginToggle,
    /// Select one display's row in Settings → Display.
    DisplaySelect(usize),
    /// Switch one display on or off (staged, then applied).
    DisplayToggle(usize),
    /// Pick a mode for the selected display, by index in its mode list.
    DisplayMode(usize),
    /// Make a display the one that carries the desktop icons.
    DisplayMain(usize),
    /// Show a large number on every screen for a few seconds.
    DisplayIdentify,
    /// Mirror the selected display on the main one, or stop mirroring it.
    DisplayMirror,
    /// Start dragging a display's rectangle in the arrangement diagram.
    DisplayGrab(usize),
    /// Apply the staged arrangement, then ask for confirmation.
    DisplayApply,
    /// Keep the arrangement before the countdown runs out.
    DisplayKeep,
    /// Put the previous arrangement back now.
    DisplayRevert,
    /// Re-read the outputs from the compositor.
    DisplayRefresh,
    Power(PowerAction),
    Lock,
    Quit,
}

#[derive(Clone, Debug, Default)]
pub struct Status {
    pub wifi: Option<crate::system::WifiStatus>,
    pub wifi_enabled: bool,
    pub wifi_present: bool,
    pub bt: BtStatus,
    pub volume: f32,
    pub muted: bool,
    pub battery: Option<(f32, bool)>,
    pub brightness: Option<f32>,
    /// True only when a backlight can actually be changed on this machine.
    pub backlight: bool,
    /// Packages an upgrade would install, and how many come from the security
    /// archive. Kept apart: the panel used to print the security count twice.
    pub updates: u32,
    pub updates_security: u32,
    /// Packages APT will not upgrade without a new package (held back).
    pub updates_kept: u32,
    /// Whether Debian security updates install on their own (unattended-upgrades).
    pub security_auto: bool,
    /// A package update left a marker asking for a restart to finish.
    pub reboot_required: bool,
    pub hostname: String,
    pub mem_total_mb: u64,
    pub mem_available_mb: u64,
    pub cpu: String,
}

#[derive(Clone, Debug, Default)]
pub struct WifiUi {
    pub open: bool,
    pub networks: Vec<WifiNetwork>,
    pub pending: Option<String>,
    /// Security method of `pending`, from the scan that listed it.
    pub pending_security: WifiSec,
    pub password: String,
    pub error: Option<String>,
    pub scanning: bool,
}

#[derive(Clone, Debug, Default)]
pub struct BtUi {
    pub open: bool,
    pub devices: Vec<BtDevice>,
    pub scanning: bool,
}

/// A display change that has been applied and is waiting for the user to say
/// it is usable. If the countdown runs out, `baseline` goes back on.
#[derive(Clone, Debug)]
pub struct DisplayPending {
    pub deadline: Instant,
    pub reason: String,
}

#[derive(Clone, Debug, Default)]
pub struct DisplayUi {
    pub outputs: Vec<displays::Output>,
    pub selected: usize,
    /// Connector name of the display that carries the desktop icons.
    pub main_name: String,
    /// EDID identity of that display, which is what the profile file stores.
    pub main_identity: Option<String>,
    /// Index of the main display in `outputs`.
    pub primary: usize,
    /// Index of a display mirrored on the main one, if any.
    pub mirrored: Option<usize>,
    /// Until this moment every screen shows its own number.
    pub identify_until: Option<Instant>,
    pub pending: Option<DisplayPending>,
    /// The arrangement that worked before the pending change, as `wlr-randr`
    /// arguments. Reverting is one apply of this list.
    pub baseline: Vec<displays::Setup>,
    pub note: Vec<String>,
    pub loading: bool,
}

impl DisplayUi {
    pub fn load() -> DisplayUi {
        let profiles = displays::profiles_path()
            .map(|path| displays::Profiles::load(&path))
            .unwrap_or_default();
        DisplayUi {
            main_identity: profiles.main.clone(),
            ..DisplayUi::default()
        }
    }
}


/// What the session knows about Cockpit, read from `refurb-cockpit state` when
/// the panel opens and after every change. The shell and the terminal command
/// therefore agree on what "enabled" means.
#[derive(Clone, Debug, Default)]
pub struct RemoteUi {
    pub socket_active: bool,
    /// True when the local network may reach port 9090.
    pub enabled: bool,
    /// `https://<address>:9090` for every usable network address.
    pub urls: Vec<String>,
    /// The account Cockpit will ask to log in as.
    pub user: String,
    /// The result of the last change, or the reason it failed.
    pub note: Vec<String>,
    pub busy: bool,
}

/// Settings → Drivers: the last scan and the installation card.
#[derive(Clone, Debug, Default)]
pub struct DriversUi {
    pub loading: bool,
    pub report: Option<crate::drivers::Report>,
    pub confirm: Option<usize>,
    pub installing: bool,
    pub log: Vec<String>,
    pub note: Vec<String>,
    pub reboot: bool,
}

/// Settings → Gaming: the scan, the component being installed and the
/// confirmation card for a system component.
#[derive(Clone, Debug, Default)]
pub struct GamingUi {
    pub loading: bool,
    pub report: Option<crate::gaming::Report>,
    /// Id of the component being installed right now, if any.
    pub installing: Option<String>,
    /// Id of the Debian system component whose confirmation card is open.
    pub confirm: Option<String>,
    pub log: Vec<String>,
    /// Last progress percentage reported by Flatpak, 0..1.
    pub progress: Option<f32>,
    /// Last failure message for a component, kept until Retry succeeds.
    pub failed: Vec<(String, String)>,
    pub note: Vec<String>,
}

/// Settings → Sign in: whether automatic sign-in is on and who it signs in.
#[derive(Clone, Debug, Default)]
pub struct AutoLoginUi {
    pub loaded: bool,
    pub live: bool,
    pub enabled: bool,
    pub user: String,
    pub greeter: bool,
    pub busy: bool,
    pub note: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct SettingsUi {
    pub section: Section,
}

impl Default for Section {
    fn default() -> Self {
        Section::Updates
    }
}

/// Whether the taskbar sits along the bottom edge of the screen.
///
/// The session anchors the bar and the quick panel draws itself beside it, so
/// both have to read this the same way.
pub fn bar_is_bottom() -> bool {
    std::env::var("REFURB_BAR_POSITION")
        .map(|value| !value.trim().eq_ignore_ascii_case("top"))
        .unwrap_or(true)
}

/// How many workspace boxes the bar draws. The compositor is configured with
/// exactly this many desktops (see labwc `rc.xml`), and the owner asked for
/// four always-visible boxes rather than a list that grows with the session.
pub const WORKSPACE_BOXES: usize = 4;

/// The compositor's workspaces, as the bar draws them.
///
/// `count` is what the compositor reported; zero means it has no workspace
/// protocol and the bar draws nothing at all.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WorkspaceState {
    pub count: usize,
    pub active: usize,
    /// One flag per box: the workspace has at least one window. Derived from
    /// the windows the shell sees; see `Session::refresh_workspaces`.
    pub occupied: [bool; WORKSPACE_BOXES],
    /// Where the active indicator is drawn, in workspace-index space. The
    /// session animates it between whole numbers when the workspace changes,
    /// so the old oval shrinks while the new one widens.
    pub active_pos: f32,
}

#[derive(Clone, Debug)]
pub struct State {
    pub view: Surface,
    pub launcher_open: bool,
    /// True while the launcher is being used to choose an application for the
    /// desktop instead of launching it. One picker, not a second menu system.
    pub picking: bool,
    /// The launcher's open right-click menu, if any.
    pub launcher_menu: Option<LauncherMenu>,
    pub quick_open: bool,
    /// True while the small power menu is open.
    pub power_open: bool,
    /// The power action waiting for confirmation, if the dialog is open.
    pub confirm: Option<PowerAction>,
    /// True when the destructive button has the keyboard focus. Cancel is the
    /// default, so a stray Enter can never power the machine off.
    pub confirm_danger: bool,
    pub window: Option<WindowKind>,
    pub query: String,
    /// First row of the All Applications grid that is on screen. Row steps, not
    /// pixels: the grid never repaints a partly scrolled row, and a notch of a
    /// wheel is one row.
    pub launcher_scroll: usize,
    /// The application the keyboard is on, as an index into `apps`.
    pub launcher_sel: Option<usize>,
    pub focus: Focus,
    pub status: Status,
    pub apps: Vec<DesktopApp>,
    /// `apps` in the order the launcher's All Applications grid shows them
    /// (alphabetical by visible name), computed once per catalogue change so no
    /// frame ever sorts or rebuilds the list.
    pub app_order: Vec<usize>,
    pub pinned: Vec<usize>,
    /// Applications that stay on the taskbar while they are closed.
    pub taskbar: Vec<usize>,
    pub web: Vec<usize>,
    pub toplevels: Vec<Toplevel>,
    /// The bar's workspace boxes, filled in by the session.
    pub workspaces: WorkspaceState,
    pub wifi: WifiUi,
    pub bt: BtUi,
    pub settings: SettingsUi,
    pub drivers: DriversUi,
    pub gaming: GamingUi,
    pub autologin: AutoLoginUi,
    pub remote: RemoteUi,
    pub display: DisplayUi,
    pub clock: String,
    pub clock_format: prefs::Clock,
    /// Centre or left-align the launcher, pins and running windows.
    pub taskbar_align: prefs::Taskbar,
    /// Which key is Super; applied by the session at the next sign-in.
    pub super_key: prefs::SuperKey,
    pub weekday: String,
    pub today: String,
    pub hover: Option<(f32, f32)>,
    pub drag: Option<SliderKind>,
    pub slider_volume: Rect,
    pub slider_brightness: Rect,
    pub updates_note: Vec<String>,
    pub version: String,
    /// The wallpaper the session is painting; see `crate::wallpaper`.
    pub wallpaper: wallpaper::Wallpaper,
    /// Everything the Appearance page offers, built once when the panel opens
    /// (and after a change), so a repaint never walks the filesystem.
    pub wallpapers: Vec<wallpaper::Entry>,
    /// The files and shortcuts on `~/Desktop` and where they were left.
    pub desk: crate::desktop::State,
    /// "starting", "listening" or an error, while Alt+Z dictation is active.
    pub dictation: Option<String>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            view: Surface::Bar,
            launcher_open: false,
            picking: false,
            launcher_menu: None,
            quick_open: false,
            power_open: false,
            confirm: None,
            confirm_danger: false,
            window: None,
            query: String::new(),
            launcher_scroll: 0,
            launcher_sel: None,
            focus: Focus::None,
            status: Status::default(),
            apps: Vec::new(),
            app_order: Vec::new(),
            pinned: Vec::new(),
            taskbar: Vec::new(),
            web: Vec::new(),
            toplevels: Vec::new(),
            workspaces: WorkspaceState::default(),
            wifi: WifiUi::default(),
            bt: BtUi::default(),
            settings: SettingsUi::default(),
            drivers: DriversUi::default(),
            gaming: GamingUi::default(),
            autologin: AutoLoginUi::default(),
            remote: RemoteUi::default(),
            display: DisplayUi::default(),
            clock: "--:--".into(),
            clock_format: prefs::Clock::default(),
            taskbar_align: prefs::Taskbar::default(),
            super_key: prefs::SuperKey::default(),
            weekday: String::new(),
            today: String::new(),
            hover: None,
            drag: None,
            slider_volume: render::rect(0.0, 0.0, 0.0, 0.0),
            slider_brightness: render::rect(0.0, 0.0, 0.0, 0.0),
            updates_note: Vec::new(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            wallpaper: wallpaper::default_wallpaper(),
            wallpapers: Vec::new(),
            desk: crate::desktop::State::default(),
            dictation: None,
        }
    }
}

/// Read everything the interface shows about the machine. Slow: it launches
/// `nmcli`, `bluetoothctl` and `wpctl`, so the session calls it from a worker
/// thread and never from the event loop.
pub fn read_status() -> Status {
    use crate::system;
    let mut status = Status::default();
    status.wifi_present = system::network_manager_present();
    status.wifi_enabled = system::wifi_enabled();
    status.wifi = system::wifi_status();
    status.bt = system::bt_status();
    let (vol, muted) = system::volume();
    status.volume = vol;
    status.muted = muted;
    status.battery = system::battery();
    status.brightness = system::brightness();
    status.backlight = system::brightness_available();
    let (total, security, kept) = system::cached_update_counts();
    status.updates = total;
    status.updates_security = security;
    status.updates_kept = kept;
    status.security_auto = system::security_auto();
    status.reboot_required = system::reboot_required();
    status.hostname = system::hostname();
    if let Some(m) = system::memory() {
        status.mem_total_mb = m.total_mb;
        status.mem_available_mb = m.available_mb;
    }
    status.cpu = system::cpu_model();
    status
}

pub struct App {
    pub st: State,
    pub text: TextEngine,
    /// The applications' own icons, kept between frames.
    pub icons: icons::IconCache,
}

impl App {
    pub fn new() -> Self {
        let mut app = Self {
            st: State::default(),
            text: TextEngine::new(),
            icons: icons::IconCache::new(),
        };
        app.st.wallpaper = wallpaper::restore();
        app.st.wallpapers = wallpaper::catalog();
        app.st.clock_format = prefs::clock();
        app.st.taskbar_align = prefs::taskbar();
        app.st.super_key = prefs::super_key();
        app.st.display = DisplayUi::load();
        app.tick();
        app.reload_apps();
        app.refresh_status();
        app.tick();
        app
    }

    pub fn reload_apps(&mut self) {
        self.st.apps = apps::scan();
        self.st.app_order = apps::alphabetical(&self.st.apps);
        self.st.pinned = apps::pinned(&self.st.apps);
        // The bar's list is the image's own pins plus the user's, which the
        // launcher writes from its right-click menu. One list serves both.
        self.st.taskbar = apps::taskbar_with(
            &self.st.apps,
            &prefs::taskbar_pinned(),
            &prefs::taskbar_unpinned(),
        );
        self.st.web = self
            .st
            .apps
            .iter()
            .enumerate()
            .filter(|(_, a)| a.is_web())
            .map(|(i, _)| i)
            .collect();
    }

    /// Values that change slowly. Called at session start and on a 30s timer.
    pub fn refresh_status(&mut self) {
        let status = read_status();
        self.apply_status(status, false);
    }

    /// Replace the machine status without clobbering a control the user is
    /// moving right now. A poll that lands mid-drag used to snap the slider
    /// back to the level it read before the drag started, which is one of the
    /// reasons the volume and brightness sliders were unusable.
    pub fn apply_status(&mut self, status: Status, keep_controls: bool) {
        let volume = self.st.status.volume;
        let muted = self.st.status.muted;
        let brightness = self.st.status.brightness;
        let backlight = self.st.status.backlight;
        self.st.status = status;
        if keep_controls {
            self.st.status.volume = volume;
            self.st.status.muted = muted;
            if brightness.is_some() {
                self.st.status.brightness = brightness;
                self.st.status.backlight = true;
            } else {
                self.st.status.backlight = backlight;
            }
        }
    }

    /// Clock text; cheap enough to call every second.
    pub fn tick(&mut self) {
        let (clock, weekday, today) = crackers_clock(self.st.clock_format);
        if self.st.clock != clock {
            self.st.clock = clock;
            self.st.weekday = weekday;
            self.st.today = today;
        }
    }

    /// Change the clock style and repaint the bar with it immediately.
    pub fn set_clock_format(&mut self, format: prefs::Clock) {
        self.st.clock_format = format;
        let (clock, weekday, today) = crackers_clock(format);
        self.st.clock = clock;
        self.st.weekday = weekday;
        self.st.today = today;
    }

    /// Rebuild the wallpaper list (built-ins plus the user's own pictures).
    pub fn reload_wallpapers(&mut self) {
        self.st.wallpapers = wallpaper::catalog();
    }

    /// The applications the launcher's keyboard selection walks through, in
    /// the order they are drawn: the whole catalogue in the alphabetical grid
    /// (`apps::scan` sorts it), or the ranked search results once something has
    /// been typed. The picker walks the same list so Enter adds what the
    /// highlight is on.
    pub fn launcher_order(&self) -> Vec<usize> {
        if self.st.query.is_empty() && !self.st.picking {
            if self.st.app_order.len() == self.st.apps.len() {
                self.st.app_order.clone()
            } else {
                apps::alphabetical(&self.st.apps)
            }
        } else {
            apps::search(&self.st.apps, &self.st.query)
        }
    }

    pub fn render(&mut self, surface: Surface, w: u32, h: u32) -> (Pixmap, Vec<(Rect, Action)>) {
        let mut pm = match Pixmap::new(w.max(1), h.max(1)) {
            Some(p) => p,
            None => return (Pixmap::new(1, 1).expect("1x1"), Vec::new()),
        };
        let mut st = std::mem::take(&mut self.st);
        st.view = surface;
        match surface {
            Surface::Desktop | Surface::DesktopOn(_) => paint_desktop_background(&mut pm),
            Surface::Bar | Surface::BarOn(_) => pm.fill(theme::panel()),
            Surface::Launcher | Surface::Quick | Surface::PowerMenu | Surface::Dialog => {
                pm.fill(Color::TRANSPARENT)
            }
            Surface::Settings => pm.fill(theme::card()),
        }

        let mut hits: Vec<(Rect, Action)> = Vec::new();
        {
            let mut cx = Ctx {
                st: &st,
                text: &mut self.text,
                pm: &mut pm,
                hits: &mut hits,
                hover: st.hover,
                icons: &mut self.icons,
            };
            match surface {
                // The wallpaper is painted by the fill above. The primary
                // screen also carries the desktop icons; a second screen gets
                // the same wallpaper and no second set of files.
                Surface::Desktop => {
                    deskicons::draw(&mut cx, w as f32, h as f32);
                    identify(&mut cx, w as f32, h as f32);
                }
                Surface::DesktopOn(index) => {
                    identify(&mut cx, w as f32, h as f32);
                    let _ = index;
                }
                Surface::Bar | Surface::BarOn(_) => bar::draw(&mut cx, w as f32, h as f32),
                Surface::Launcher => launcher::draw(&mut cx, w as f32, h as f32),
                Surface::Quick => quick::draw(&mut cx, w as f32, h as f32),
                Surface::PowerMenu => quick::draw_power_menu(&mut cx, w as f32, h as f32),
                Surface::Dialog => dialog::draw(&mut cx, w as f32, h as f32),
                Surface::Settings => settings::draw(&mut cx, w as f32, h as f32),
            }
        }
        self.st = st;
        (pm, hits)
    }

    /// Colour a surface with the desktop background (used by the preview tool).
    pub fn render_on_desktop(
        &mut self,
        surface: Surface,
        w: u32,
        h: u32,
    ) -> (Pixmap, Vec<(Rect, Action)>) {
        let (overlay, hits) = self.render(surface, w, h);
        if matches!(surface, Surface::Bar | Surface::BarOn(_)) {
            return (overlay, hits);
        }
        let mut base = desktop_background(w, h);
        base.draw_pixmap(
            0,
            0,
            overlay.as_ref(),
            &tiny_skia::PixmapPaint::default(),
            tiny_skia::Transform::identity(),
            None,
        );
        (base, hits)
    }
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

/// Icon used for an application in the launcher, taskbar and lists.
///
/// The shell deliberately does not read `.desktop` icon names: an icon theme
/// would add a dependency, a cache and a few hundred files to keep updated.
/// Known applications map onto the hand-drawn Reawakening set instead.
pub fn glyph_for(app: &DesktopApp) -> icons::Glyph {
    if app.is_web() {
        // Web shortcuts are told apart by what they are for, not by the fact
        // that they are web pages: four identical globes in the launcher made
        // the Microsoft tiles impossible to scan.
        let t = format!("{} {} {}", app.id.to_lowercase(), app.name.to_lowercase(), app.exec.to_lowercase());
        let has = |k: &str| t.contains(k);
        if has("outlook") || has("mail") {
            return icons::Glyph::Envelope;
        }
        if has("onedrive") || has("drive") || has("cloud") {
            return icons::Glyph::Cloud;
        }
        if has("teams") || has("chat") || has("meet") {
            return icons::Glyph::Chat;
        }
        if has("office") || has("365") || has("word") || has("excel") || has("powerpoint") {
            return icons::Glyph::Doc;
        }
        return icons::Glyph::Globe;
    }
    let t = format!(
        "{} {} {} {}",
        app.id.to_lowercase(),
        app.name.to_lowercase(),
        app.exec.to_lowercase(),
        app.icon.to_lowercase()
    );
    glyph_for_keywords(&t)
}

/// Icon for a window the compositor reported.
///
/// The taskbar used to have its own, much shorter table, so a running program
/// whose desktop entry this catalogue *did* know about (foot, Mousepad,
/// Jellyfin Media Player, xarchiver) still drew the same grey four-square
/// placeholder. One lookup now serves both: the window's app_id is matched to a
/// desktop entry — including the X11 `StartupWMClass` — and that entry's name,
/// command and icon name are used exactly as if it had been launched from the
/// launcher. Only a window with no entry at all falls back to its own id and
/// title.
pub fn glyph_for_window(apps: &[DesktopApp], app_id: &str, title: &str) -> icons::Glyph {
    let id = app_id.trim();
    if !id.is_empty() {
        if let Some(app) = apps.iter().find(|app| apps::matches_toplevel(app, id)) {
            return glyph_for(app);
        }
    }
    let text = format!("{id} {title}").to_lowercase();
    glyph_for_keywords(&text)
}

/// The keyword table every application goes through. Each program this image
/// ships has a row, so the generic grid is left for a program nobody has
/// described — not for the terminal, the editor or the media player.
fn glyph_for_keywords(text: &str) -> icons::Glyph {
    let has = |k: &str| text.contains(k);
    if has("cockpit") {
        icons::Glyph::Shield
    } else if has("brave") || has("chrom") || has("firefox") || has("browser") {
        icons::Glyph::Globe
    } else if has("file") || has("folder") || has("pcmanfm") || has("nautilus") {
        icons::Glyph::Folder
    } else if has("setting") || has("control centre") || has("control center") {
        icons::Glyph::Gear
    } else if has("terminal") || has("console") || has("foot") || has("btop") || has("konsole") {
        icons::Glyph::Terminal
    } else if has("install") || has("calamares") {
        // The live desktop's installer shortcut and the launcher's installer
        // entry: a download arrow reads as "put this on the disk".
        icons::Glyph::Download
    } else if has("store") || has("software") {
        // The application store: dde-store's desktop entry and package name.
        icons::Glyph::Store
    } else if has("mousepad") || has("editor") || has("text") || has("writer") {
        icons::Glyph::Doc
    } else if has("jellyfin")
        || has("player")
        || has("media")
        || has("video")
        || has("vlc")
        || has("mpv")
    {
        icons::Glyph::Play
    } else if has("archiv") || has("xarchiver") || has("file-roller") {
        icons::Glyph::Archive
    } else if has("volume") || has("audio") || has("sound") || has("pavucontrol") {
        icons::Glyph::Volume
    } else if has("bluetooth") || has("blueman") {
        icons::Glyph::Bluetooth
    } else if has("network") || has("nm-connection") || has("wi-fi") || has("wifi") {
        icons::Glyph::Wifi
    } else if has("wallpaper") || has("display") || has("monitor") || has("screen") {
        icons::Glyph::Display
    } else {
        icons::Glyph::Grid
    }
}

/// The desktop background: the shipped wallpaper, or the drawn fallback below.
pub fn desktop_background(w: u32, h: u32) -> Pixmap {
    let mut pm = Pixmap::new(w.max(1), h.max(1)).expect("surface size");
    paint_desktop_background(&mut pm);
    pm
}

/// Paint the wallpaper into an existing pixmap. The live session uses this so
/// the background layer surface allocates exactly one buffer at output size.
pub fn paint_desktop_background(pm: &mut Pixmap) {
    let (w, h) = (pm.width(), pm.height());
    // The shipped wallpaper, decoded once and cropped to this output's own
    // aspect ratio. Every screen is painted with the same picture at its own
    // size, so a second monitor is neither stretched nor left blank.
    if wallpaper::paint(pm) {
        return;
    }
    // Fallback for a machine without the images (a preview build, or a system
    // where the backgrounds were removed): one diagonal paper gradient plus a
    // soft accent glow, about a millisecond to draw at any resolution.
    render::fill_gradient(
        pm,
        render::rect(0.0, 0.0, w as f32, h as f32),
        theme::paper(),
        theme::mix(theme::paper(), theme::accent_soft(), 0.85),
    );
    render::circle(
        pm,
        w as f32 * 0.78,
        h as f32 * 0.12,
        w.min(h) as f32 * 0.55,
        Color::from_rgba8(0x2C, 0x3F, 0x3B, 0x55),
    );
    let mark = (w.min(h) as f32 * 0.22).clamp(60.0, 190.0);
    let area = render::rect(w as f32 - mark - 60.0, h as f32 - mark - 70.0, mark, mark);
    icons::draw(
        pm,
        icons::Glyph::Brand,
        area,
        theme::mix(theme::paper(), theme::accent(), 0.22),
        1.9,
    );
}

/// A large number on every screen, so "which one is display 2?" is answered by
/// looking at the screens instead of by unplugging one.
fn identify(cx: &mut Ctx, w: f32, h: f32) {
    let surface = cx.st.view;
    let Some(until) = cx.st.display.identify_until else {
        return;
    };
    if Instant::now() >= until {
        return;
    }
    let index = match surface {
        Surface::Desktop => cx.st.display.primary,
        Surface::DesktopOn(index) => index as usize,
        _ => 0,
    };
    let number = format!("{}", index + 1);
    let name = cx
        .st
        .display
        .outputs
        .get(index)
        .map(|o| o.name.clone())
        .unwrap_or_default();
    let band = render::rect(0.0, h * 0.32, w, h * 0.30);
    render::fill(cx.pm, band, Color::from_rgba8(0x0C, 0x0D, 0x10, 0xC8));
    let px = (h * 0.19).clamp(46.0, 190.0);
    cx.tc(
        0.0,
        w,
        band.y() + 2.0,
        band.height() * 0.66,
        &number,
        px,
        crate::text::SEMIBOLD,
        theme::accent(),
    );
    cx.tc(
        0.0,
        w,
        band.bottom() - 46.0,
        30.0,
        &format!("Display {number} · {name}"),
        theme::T_LABEL,
        crate::text::MEDIUM,
        theme::ink(),
    );
}

/// Local wall clock without pulling in a date/time crate: `localtime_r` is in
/// the C library that every Rust binary already links against.
fn crackers_clock(format: prefs::Clock) -> (String, String, String) {
    #[repr(C)]
    struct Tm {
        tm_sec: i32,
        tm_min: i32,
        tm_hour: i32,
        tm_mday: i32,
        tm_mon: i32,
        tm_year: i32,
        tm_wday: i32,
        tm_yday: i32,
        tm_isdst: i32,
        tm_gmtoff: i64,
        tm_zone: *const i8,
    }
    extern "C" {
        fn time(t: *mut i64) -> i64;
        fn localtime_r(t: *const i64, tm: *mut Tm) -> *mut Tm;
    }
    let mut now: i64 = 0;
    let mut tm = Tm {
        tm_sec: 0,
        tm_min: 0,
        tm_hour: 0,
        tm_mday: 1,
        tm_mon: 0,
        tm_year: 70,
        tm_wday: 0,
        tm_yday: 0,
        tm_isdst: 0,
        tm_gmtoff: 0,
        tm_zone: std::ptr::null(),
    };
    unsafe {
        time(&mut now);
        localtime_r(&now, &mut tm);
    }
    const DAYS: [&str; 7] = [
        "Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday",
    ];
    const MONTHS: [&str; 12] = [
        "January", "February", "March", "April", "May", "June", "July", "August", "September",
        "October", "November", "December",
    ];
    let clock = prefs::format_time(tm.tm_hour as u32, tm.tm_min as u32, format);
    let weekday = DAYS.get(tm.tm_wday as usize % 7).unwrap_or(&"").to_string();
    let today = format!(
        "{} {}",
        DAYS.get(tm.tm_wday as usize % 7).unwrap_or(&""),
        MONTHS.get(tm.tm_mon as usize % 12).unwrap_or(&"January")
    );
    let _ = tm.tm_mday;
    (clock, weekday, today)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_is_formatted_in_both_styles() {
        let (c, wd, _) = crackers_clock(prefs::Clock::H24);
        assert_eq!(c.len(), 5, "HH:MM");
        assert!(c.contains(':'));
        assert!(!wd.is_empty());
        let (c, _, _) = crackers_clock(prefs::Clock::H12);
        assert!(c.contains("AM") || c.contains("PM"), "{c} is not a 12-hour clock");
    }

    #[test]
    fn the_desktop_draws_icons_and_registers_them() {
        let mut app = App::new();
        app.st.desk.icons = vec![crate::desktop::Icon {
            name: "Brave".into(),
            file: "Brave.desktop".into(),
            path: std::path::PathBuf::from("/home/x/Desktop/Brave.desktop"),
            kind: crate::desktop::Kind::App,
            app: None,
            col: 0,
            row: 0,
        }];
        let (pm, hits) = app.render(Surface::Desktop, 800, 600);
        let painted = pm.pixels().iter().filter(|p| p.alpha() > 0).count();
        assert!(painted > 10_000, "the wallpaper itself should be painted");
        assert!(
            hits.iter().any(|(_, action)| matches!(action, Action::DeskIcon(0))),
            "an icon must be clickable"
        );
    }

    #[test]
    fn common_applications_get_their_own_icon() {
        let mk = |id: &str, name: &str, exec: &str| DesktopApp {
            id: id.into(),
            name: name.into(),
            exec: exec.into(),
            ..Default::default()
        };
        // The programs this image actually ships, with the window ids the
        // compositor sees. Every one of them has to be recognisable in the
        // taskbar; sharing one grey placeholder was the report.
        let catalogue = vec![
            mk("brave-browser", "Brave", "brave-browser"),
            mk("refurb-files", "Files", "pcmanfm"),
            mk("foot", "Foot", "foot"),
            mk("org.xfce.mousepad", "Text Editor", "mousepad"),
            mk(
                "com.github.iwalton3.jellyfin-media-player",
                "Jellyfin Media Player",
                "jellyfinmediaplayer",
            ),
            mk("xarchiver", "Xarchiver", "xarchiver"),
            mk("refurb-settings", "Settings", "refurb-shell --send settings"),
        ];
        let glyph = |id: &str| glyph_for_window(&catalogue, id, "");
        assert_eq!(glyph("brave-browser"), icons::Glyph::Globe);
        assert_eq!(glyph("pcmanfm"), icons::Glyph::Folder);
        assert_eq!(glyph("foot"), icons::Glyph::Terminal);
        assert_eq!(glyph("mousepad"), icons::Glyph::Doc);
        assert_eq!(
            glyph("com.github.iwalton3.jellyfin-media-player"),
            icons::Glyph::Play
        );
        assert_eq!(glyph("xarchiver"), icons::Glyph::Archive);
        assert_eq!(glyph("refurb-settings"), icons::Glyph::Gear);
        // A window nobody has described still gets the generic one, but the
        // icon is chosen from its own id first, not handed out to everybody.
        assert_eq!(glyph("some-unknown-client"), icons::Glyph::Grid);
        assert_eq!(
            glyph_for_window(&catalogue, "some-unknown-client", "Archive Manager"),
            icons::Glyph::Archive
        );
    }

    #[test]
    fn the_delete_card_asks_before_deleting() {
        let mut app = App::new();
        app.st.desk.icons = vec![crate::desktop::Icon {
            name: "notes.txt".into(),
            file: "notes.txt".into(),
            path: std::path::PathBuf::from("/home/x/Desktop/notes.txt"),
            kind: crate::desktop::Kind::File,
            app: None,
            col: 0,
            row: 0,
        }];
        app.st.desk.dialog = Some(crate::desktop::Dialog::ConfirmDelete { icon: 0 });
        let (_, hits) = app.render(Surface::Desktop, 1024, 700);
        let actions: Vec<&Action> = hits.iter().map(|(_, action)| action).collect();
        assert!(
            actions.iter().any(|a| matches!(a, Action::DeskDeleteConfirm)),
            "the card must offer the delete"
        );
        assert!(
            actions.iter().any(|a| matches!(a, Action::DeskDialogClose)),
            "and a way to cancel it"
        );
        // Nothing deletes on the click that opened the card.
        assert!(!actions.iter().any(|a| matches!(a, Action::DeskDeleteForever)));
    }

    #[test]
    fn every_surface_renders_non_empty() {
        let mut app = App::new();
        app.st.apps = vec![
            DesktopApp {
                id: "brave-browser".into(),
                name: "Brave".into(),
                comment: "Private web browser".into(),
                exec: "brave-browser %U".into(),
                pin: Some(1),
                ..Default::default()
            },
            DesktopApp {
                id: "files".into(),
                name: "Files".into(),
                comment: "Browse your documents".into(),
                exec: "pcmanfm".into(),
                pin: Some(2),
                ..Default::default()
            },
        ];
        app.st.pinned = apps::pinned(&app.st.apps);
        for surface in [
            Surface::Bar,
            Surface::Desktop,
            Surface::Launcher,
            Surface::Quick,
            Surface::PowerMenu,
            Surface::Settings,
        ] {
            let (pm, _) = app.render(surface, 1024, 700);
            let painted = pm.pixels().iter().filter(|p| p.alpha() > 0).count();
            assert!(painted > 1000, "{surface:?} rendered almost nothing");
        }
    }

    #[test]
    fn the_bar_has_a_power_button_and_four_workspace_indicators() {
        let mut app = App::new();
        app.st.workspaces = WorkspaceState {
            count: 4,
            active: 1,
            occupied: [true, false, true, false],
            active_pos: 1.0,
        };
        let (_, hits) = app.render(Surface::Bar, 1280, crate::theme::BAR_H as u32);
        let power = hits
            .iter()
            .find(|(_, a)| matches!(a, Action::PowerMenuToggle))
            .expect("the power button is on the bar");
        let workspaces: Vec<_> = hits
            .iter()
            .filter(|(_, a)| matches!(a, Action::Workspace(_)))
            .collect();
        assert_eq!(workspaces.len(), 4, "four workspace indicators");
        assert!(
            power.0.x() < workspaces[0].0.x(),
            "the power button sits before the workspace indicators"
        );
        // The indicators keep the same group width when the active one moves.
        let left = workspaces[0].0.x();
        let right = workspaces[3].0.right();
        app.st.workspaces.active = 3;
        app.st.workspaces.active_pos = 3.0;
        let (_, hits) = app.render(Surface::Bar, 1280, crate::theme::BAR_H as u32);
        let workspaces: Vec<_> = hits
            .iter()
            .filter(|(_, a)| matches!(a, Action::Workspace(_)))
            .collect();
        assert_eq!(workspaces.len(), 4);
        assert!((workspaces[0].0.x() - left).abs() < 0.01);
        assert!((workspaces[3].0.right() - right).abs() < 0.01);
        // The power button did not move either.
        let power_after = hits
            .iter()
            .find(|(_, a)| matches!(a, Action::PowerMenuToggle))
            .unwrap();
        assert_eq!(power_after.0, power.0);
    }

    #[test]
    fn the_power_menu_offers_lock_restart_and_shut_down() {
        let mut app = App::new();
        app.st.power_open = true;
        let (_, hits) = app.render(Surface::PowerMenu, 1280, 800);
        assert!(hits.iter().any(|(_, a)| matches!(a, Action::Lock)));
        assert!(hits
            .iter()
            .any(|(_, a)| matches!(a, Action::Power(crate::system::PowerAction::Restart))));
        assert!(hits
            .iter()
            .any(|(_, a)| matches!(a, Action::Power(crate::system::PowerAction::ShutDown))));
        assert!(hits.iter().any(|(_, a)| matches!(a, Action::PowerMenuClose)));
    }

    #[test]
    fn the_settings_titlebar_is_the_window_drag_area() {
        let mut app = App::new();
        let (_, hits) = app.render(Surface::Settings, 960, 620);
        assert!(hits.iter().any(|(_, a)| matches!(a, Action::WindowDrag)));
        assert!(hits
            .iter()
            .any(|(_, a)| matches!(a, Action::WindowClose(WindowKind::Settings))));
    }

    #[test]
    fn the_new_pages_confirm_ask_first_and_sign_in_is_locked_on_the_live_usb() {
        let mut app = App::new();
        // Drivers: an offered firmware package has an Install button, and the
        // real install only exists inside the confirmation card.
        app.st.settings.section = Section::Drivers;
        app.st.drivers.report = Some(crate::drivers::Report {
            graphics: vec![],
            wifi: vec![crate::drivers::Device {
                name: "Intel Wi-Fi 6".into(),
                detail: "8086:2723".into(),
                state: crate::drivers::State::Attention,
                note: "No driver is loaded.".into(),
            }],
            bluetooth: vec![],
            audio: vec![],
            acceleration: "software rendering".into(),
            vulkan: vec![],
            offers: vec![crate::drivers::Offer {
                package: "firmware-iwlwifi".into(),
                title: "Intel Wi-Fi firmware".into(),
                reason: "Wi-Fi has no driver".into(),
                installed: false,
                available: true,
            }],
        });
        let (_, hits) = app.render(Surface::Settings, 960, 620);
        assert!(
            hits.iter().any(|(_, a)| matches!(a, Action::DriverPrepare(0))),
            "the page offers the matching package"
        );
        assert!(
            !hits.iter().any(|(_, a)| matches!(a, Action::DriverInstall)),
            "nothing installs before the confirmation card is shown"
        );
        app.st.drivers.confirm = Some(0);
        let (_, hits) = app.render(Surface::Settings, 960, 620);
        assert!(hits.iter().any(|(_, a)| matches!(a, Action::DriverInstall)));
        assert!(hits.iter().any(|(_, a)| matches!(a, Action::DriverCancel)));

        // Gaming: each row has its own Install action. A Flathub application
        // starts without a confirmation card; a Debian system component only
        // installs from the confirmation card. Installed and unavailable rows
        // never offer an install action, and an install in progress hides the
        // other buttons.
        app.st.settings.section = Section::Gaming;
        app.st.gaming.report = Some(crate::gaming::Report {
            components: vec![
                crate::gaming::Component {
                    id: "steam",
                    name: "Steam",
                    detail: "Valve's game store".into(),
                    source: crate::gaming::Source::Flathub,
                    installed: false,
                    available: true,
                    note: String::new(),
                },
                crate::gaming::Component {
                    id: "gamemode",
                    name: "GameMode",
                    detail: "Tunes the CPU governor for games".into(),
                    source: crate::gaming::Source::Debian,
                    installed: false,
                    available: true,
                    note: String::new(),
                },
                crate::gaming::Component {
                    id: "gamescope",
                    name: "Gamescope",
                    detail: "Micro-compositor".into(),
                    source: crate::gaming::Source::Debian,
                    installed: false,
                    available: false,
                    note: "Not available in Debian 13's repositories.".into(),
                },
            ],
            acceleration: "software rendering".into(),
            vulkan: vec![],
            notes: vec![],
        });
        let (_, hits) = app.render(Surface::Settings, 960, 620);
        assert!(hits.iter().any(|(_, a)| matches!(a, Action::GamingInstall(0))));
        assert!(hits.iter().any(|(_, a)| matches!(a, Action::GamingInstall(1))));
        assert!(!hits.iter().any(|(_, a)| matches!(a, Action::GamingInstall(2))));
        assert!(!hits.iter().any(|(_, a)| matches!(a, Action::GamingConfirmInstall)));
        // Installing one component hides the other Install buttons.
        app.st.gaming.installing = Some("steam".into());
        let (_, hits) = app.render(Surface::Settings, 960, 620);
        assert!(!hits.iter().any(|(_, a)| matches!(a, Action::GamingInstall(_))));
        // A failed install offers Retry on its own row.
        app.st.gaming.installing = None;
        app.st.gaming.failed = vec![("steam".into(), "No internet".into())];
        let (_, hits) = app.render(Surface::Settings, 960, 620);
        assert!(hits.iter().any(|(_, a)| matches!(a, Action::GamingInstall(0))));
        // A Debian system component opens the confirmation card first.
        app.st.gaming.confirm = Some("gamemode".into());
        let (_, hits) = app.render(Surface::Settings, 960, 620);
        assert!(hits.iter().any(|(_, a)| matches!(a, Action::GamingConfirmInstall)));
        assert!(hits.iter().any(|(_, a)| matches!(a, Action::GamingConfirmCancel)));
        assert!(!hits.iter().any(|(_, a)| matches!(a, Action::GamingInstall(_))));
        // Installed rows show their state instead of an Install button.
        app.st.gaming.confirm = None;
        app.st.gaming.failed.clear();
        if let Some(report) = app.st.gaming.report.as_mut() {
            report.components[0].installed = true;
        }
        let (_, hits) = app.render(Surface::Settings, 960, 620);
        assert!(!hits.iter().any(|(_, a)| matches!(a, Action::GamingInstall(0))));
        assert!(hits.iter().any(|(_, a)| matches!(a, Action::GamingInstall(1))));

        // Sign in: the live USB checkbox cannot be toggled; an installed
        // system with the greeter can.
        app.st.settings.section = Section::SignIn;
        app.st.autologin.loaded = true;
        app.st.autologin.user = "refurb".into();
        app.st.autologin.enabled = true;
        app.st.autologin.greeter = true;
        app.st.autologin.live = true;
        let (_, hits) = app.render(Surface::Settings, 960, 620);
        assert!(
            !hits.iter().any(|(_, a)| matches!(a, Action::AutoLoginToggle)),
            "the live USB must always sign in automatically"
        );
        app.st.autologin.live = false;
        let (_, hits) = app.render(Surface::Settings, 960, 620);
        assert!(hits.iter().any(|(_, a)| matches!(a, Action::AutoLoginToggle)));
    }
}
