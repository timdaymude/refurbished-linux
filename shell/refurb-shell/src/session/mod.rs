//! The Wayland session.
//!
//! One client process, one event queue. It owns a top bar (layer shell), two
//! overlays (launcher and quick settings, also layer shell) and up to two
//! ordinary windows (Settings). Frames are rasterised on the CPU
//! into shared memory buffers: no GPU context, no toolkit, no extra processes.

use std::io::{Read, Write};
use std::os::fd::{AsFd, AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::os::raw::{c_char, c_int, c_void};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use tiny_skia::{Pixmap, Rect};
use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::{
    wl_buffer, wl_compositor, wl_keyboard, wl_output, wl_pointer, wl_registry, wl_seat, wl_shm,
    wl_shm_pool, wl_surface,
};
use wayland_client::{delegate_noop, Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum};
use wayland_protocols::wp::cursor_shape::v1::client::{
    wp_cursor_shape_device_v1, wp_cursor_shape_manager_v1,
};
use wayland_protocols::xdg::shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base};
use wayland_protocols_wlr::foreign_toplevel::v1::client::{
    zwlr_foreign_toplevel_handle_v1, zwlr_foreign_toplevel_manager_v1,
};
use wayland_protocols_wlr::layer_shell::v1::client::{zwlr_layer_shell_v1, zwlr_layer_surface_v1};

use crate::apps;
use crate::desktop as desk;
use crate::displays;
use crate::drivers;
use crate::gaming;
use crate::keys::{Key, Keymap, Modifiers};
use crate::prefs;
use crate::system;
use crate::wallpaper;
use crate::ui::{self, Action, App, Focus, Section, SliderKind, Surface, Tool, WindowKind};
use crate::theme;

pub mod ext_workspace;

const BAR_HEIGHT: u32 = theme::BAR_H as u32;

// ---------------------------------------------------------------------------
// libc bits: shared memory files, mapping, poll. Declared directly so the
// shell needs no bindgen, no C toolchain and no extra crate.
// ---------------------------------------------------------------------------

extern "C" {
    fn memfd_create(name: *const c_char, flags: u32) -> c_int;
    fn ftruncate(fd: c_int, len: i64) -> c_int;
    fn mmap(addr: *mut c_void, len: usize, prot: c_int, flags: c_int, fd: c_int, off: i64)
        -> *mut c_void;
    fn munmap(addr: *mut c_void, len: usize) -> c_int;
    fn poll(fds: *mut PollFd, nfds: u64, timeout: c_int) -> c_int;
}

#[repr(C)]
struct PollFd {
    fd: c_int,
    events: i16,
    revents: i16,
}

const POLLIN: i16 = 0x001;
const PROT_READ_WRITE: c_int = 0x1 | 0x2;
const MAP_SHARED: c_int = 0x01;
const MFD_CLOEXEC: u32 = 0x0001;

// ---------------------------------------------------------------------------
// surfaces and buffers
// ---------------------------------------------------------------------------

enum Role {
    Layer(zwlr_layer_surface_v1::ZwlrLayerSurfaceV1),
    Toplevel {
        xdg: xdg_surface::XdgSurface,
        toplevel: xdg_toplevel::XdgToplevel,
    },
}

struct SurfaceEntry {
    id: Surface,
    wl: wl_surface::WlSurface,
    role: Role,
    width: u32,
    height: u32,
    configured: bool,
    buffers: [Option<ShmBuffer>; 2],
    next: usize,
    hits: Vec<(Rect, Action)>,
}

struct ShmBuffer {
    buffer: wl_buffer::WlBuffer,
    _pool: wl_shm_pool::WlShmPool,
    _fd: OwnedFd,
    ptr: *mut u8,
    len: usize,
    width: u32,
    height: u32,
    busy: Arc<AtomicBool>,
}

impl ShmBuffer {
    /// Copy a premultiplied RGBA pixmap into the buffer, converting to the
    /// little-endian ARGB8888 layout that `wl_shm` expects.
    fn write(&self, pm: &Pixmap) {
        let sw = pm.width() as usize;
        let sh = pm.height() as usize;
        let dw = self.width as usize;
        let dh = self.height as usize;
        let src = pm.data();
        for y in 0..sh.min(dh) {
            for x in 0..sw.min(dw) {
                let s = (y * sw + x) * 4;
                let d = (y * dw + x) * 4;
                unsafe {
                    let p = self.ptr.add(d);
                    *p = src[s + 2];
                    *p.add(1) = src[s + 1];
                    *p.add(2) = src[s];
                    *p.add(3) = src[s + 3];
                }
            }
        }
    }
}

impl Drop for ShmBuffer {
    fn drop(&mut self) {
        unsafe {
            munmap(self.ptr as *mut c_void, self.len);
        }
    }
}

/// A screen rectangle being dragged in Settings → Display. Kept in the session
/// rather than the interface because it spans pointer motion events.
#[derive(Clone, Copy)]
struct DisplayDrag {
    index: usize,
    start_pointer: (f64, f64),
    start_position: (i32, i32),
    /// Screen pixels per diagram pixel, taken from the tile that was clicked.
    scale: f32,
    moved: bool,
}

/// The launcher's scrollbar being dragged: its track, the thumb's height and
/// where in the thumb the pointer took hold. Kept in the session for the same
/// reason as `DisplayDrag`: it spans pointer motion events.
#[derive(Clone, Copy)]
struct ScrollDrag {
    track: Rect,
    thumb_h: f32,
    grab: f32,
}

struct TlEntry {
    handle: zwlr_foreign_toplevel_handle_v1::ZwlrForeignToplevelHandleV1,
    title: String,
    app_id: String,
    active: bool,
    closed: bool,
    /// The workspace this window belongs to, as far as the bar's boxes are
    /// concerned. See `refresh_workspaces` for how it is kept up to date.
    desk: usize,
}

enum Msg {
    Wifi(Vec<system::WifiNetwork>),
    Connect(Result<(), String>),
    /// Result of bringing up a profile that was already saved, with its SSID so
    /// a missing passphrase can turn back into a password prompt.
    ConnectSaved(String, Result<(), String>),
    Bluetooth(Vec<system::BtDevice>),
    Log(String),
    Updates(Result<system::UpdateScan, String>),
    /// A recount made without touching the network, used when the Updates panel
    /// opens so a number from an earlier session cannot outlive its updates.
    UpdatesRecount(Result<system::UpdateScan, String>),
    Displays(Vec<displays::Output>),
    /// The saved arrangements for screens that were just plugged in have been
    /// put back, and the outputs have been re-read.
    DisplaysRestored(Vec<displays::Output>, Vec<String>),
    /// An arrangement was applied. `confirm` asks the panel to start its
    /// fifteen-second countdown; a revert does not ask again.
    DisplayApplied {
        result: Result<(), String>,
        outputs: Vec<displays::Output>,
        confirm: bool,
    },
    /// Another process changed the wallpaper configuration file.
    WallpaperChanged,
    /// Cockpit's state, re-read after the panel opened or after a change. The
    /// second field is the line to show: what changed, or why it did not.
    Remote(Result<system::CockpitState, String>, Option<String>),
    /// A machine status snapshot, gathered on a worker thread.
    Status(Box<ui::Status>),
    /// The audio worker read the sink back after writing it, so the panel shows
    /// the level the machine actually has (WirePlumber clamps at 150%) instead
    /// of the position the slider was dragged to.
    VolumeApplied(Result<(f32, bool), String>),
    /// The backlight's real level after the change, or why it did not change.
    BrightnessApplied(Result<f32, String>),
    /// A desktop entry appeared or disappeared. The catalogue is rescanned so
    /// an installed application is in the launcher while the store is still
    /// open, and a removed one leaves it.
    AppsChanged,
    /// A Driver Manager scan finished on its worker thread.
    Drivers(Box<drivers::Report>),
    DriverLog(String),
    DriverDone(Result<String, String>),
    /// A Gaming scan finished on its worker thread.
    Gaming(Box<gaming::Report>),
    GamingLog(String),
    /// One Gaming install finished: the component id and the result.
    GamingDone(String, Result<String, String>),
    /// Sign-in state re-read, with an optional line about what just changed.
    AutoLogin(Result<system::AutoLoginState, String>, Option<String>),
}

/// How the desktop's wallpaper surface is holding the keyboard.
///
/// The desktop needs the keyboard for exactly one thing: typing the new name of
/// an icon. It used to ask for it exclusively and keep it until Enter or Escape,
/// so a click into another window left every keystroke going to a text field
/// hidden behind that window — the owner's "the keyboard stopped working" in
/// Brave and in the file manager's rename dialog.
///
/// The rule now is: the wallpaper holds the keyboard for exactly as long as a
/// name is being typed on it, and it gives it back the moment the compositor
/// says the keyboard has moved (`wl_keyboard::leave`), the pointer presses
/// outside the field, or the rename ends. No timer changes the state under the
/// user: a field that stops accepting text 1.5 s after it opens is the same
/// bug in a different disguise, and on a 2 GB machine it is easy to hit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DeskKeys {
    /// The desktop takes no keyboard at all.
    Off,
    /// Exclusive while a desktop name is being typed. Released by leave, by a
    /// press outside the field, or when the rename ends — never by a clock.
    Held,
}

pub struct Session {
    conn: Connection,
    qh: QueueHandle<Session>,
    /// The registry snapshot maintained by wayland-client. Kept so the screen
    /// list can be re-read on a timer as well as from registry events.
    globals: wayland_client::globals::GlobalList,
    compositor: wl_compositor::WlCompositor,
    shm: wl_shm::WlShm,
    wm_base: xdg_wm_base::XdgWmBase,
    layer_shell: Option<zwlr_layer_shell_v1::ZwlrLayerShellV1>,
    seat: Option<wl_seat::WlSeat>,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    pointer: Option<wl_pointer::WlPointer>,
    /// cursor-shape-v1. The shell draws no pointer of its own, so before this
    /// existed a shape a window had asked for (an I-beam, a resize arrow) could
    /// outlive the window: once it closed, nothing told the compositor to go
    /// back to an arrow, and the wrong cursor stayed on screen.
    cursor_shape: Option<wp_cursor_shape_manager_v1::WpCursorShapeManagerV1>,
    cursor_device: Option<wp_cursor_shape_device_v1::WpCursorShapeDeviceV1>,
    /// The last serial a pointer event carried: set_shape needs one.
    pointer_serial: u32,
    keymap: Keymap,
    modifiers: Modifiers,
    app: App,
    surfaces: Vec<SurfaceEntry>,
    /// Every display the compositor advertised, in registry order. Each one
    /// gets its own wallpaper and its own bar.
    outputs: Vec<wl_output::WlOutput>,
    /// Registry name of every bound output. A monitor that is plugged in or
    /// unplugged while the desktop runs is announced through the registry, and
    /// the name is the only way to match that announcement to a screen.
    output_globals: Vec<(u32, wl_output::WlOutput)>,
    /// Connector name (`HDMI-A-1`) reported by each bound output. wl_output
    /// version 4 carries it; an older compositor leaves this empty and the
    /// shell falls back to registry order.
    output_names: std::collections::HashMap<u32, String>,
    /// Which screen set the wallpaper and bar surfaces were built for, so the
    /// once-a-second output check does not rebuild them for no reason.
    screens_for: Option<(usize, usize)>,
    /// The current mode size of each screen, from wl_output. A layer surface
    /// may be told "choose your own size" (a zero configure), and r17 measured
    /// what that costs: after switching 1280x800 to 1920x1080 the wallpaper
    /// stayed in the corner and the rest of the screen was black. Sizing the
    /// wallpaper surface from the mode we just saw does not depend on the
    /// compositor repeating the size it already sent once.
    output_sizes: std::collections::HashMap<u32, (u32, u32)>,
    /// A rectangle being dragged in Settings → Display.
    display_drag: Option<DisplayDrag>,
    /// Monitors whose saved arrangement was already restored this session, so
    /// reconnecting and refreshing cannot apply the same profile twice.
    displays_restored: Vec<String>,
    /// Put the bar along the bottom edge instead of the top (REFURB_BAR_POSITION=bottom).
    bar_bottom: bool,
    toplevels: Vec<TlEntry>,
    /// The compositor's workspaces, and what the bar's boxes show of them.
    workspaces: ext_workspace::Workspaces,
    /// `workspaces.revision` the bar was last given, so a burst of protocol
    /// events costs one repaint instead of one per event.
    workspaces_seen: u64,
    /// Workspace indicator animation: start position, target position and when
    /// it began. The bar redraws while this is running.
    ws_from: f32,
    ws_to: f32,
    ws_anim: Option<Instant>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    pointer_focus: Option<Surface>,
    pointer_pos: (f64, f64),
    drag: Option<(SliderKind, Rect)>,
    /// The launcher scrollbar under the pointer, between a press and its release.
    launcher_drag: Option<ScrollDrag>,
    last_tick: Instant,
    last_status: Instant,
    /// Surfaces whose contents changed and that still need a frame. Painting is
    /// coalesced, so a burst of pointer events costs one frame, not one frame
    /// per event. Redrawing a full-screen wallpaper on every motion event is
    /// what made the desktop feel sluggish on a 2 GB machine.
    dirty: Vec<Surface>,
    last_paint: Instant,
    /// When the user last moved the volume or brightness slider. A status poll
    /// that lands just after must not snap the control back.
    controls_touched: Option<Instant>,
    /// Whether the quick panel currently holds the keyboard focus.
    quick_keys: bool,
    /// The card height the click map was last built for (the surface itself is
    /// full-screen; see `sync_panels`).
    quick_card_height: u32,
    /// Whether the power menu currently holds the keyboard focus.
    power_keys: bool,
    /// Whether the power confirmation currently holds the keyboard focus.
    dialog_keys: bool,
    /// How the desktop is holding the keyboard, if at all. See `DeskKeys`.
    desk_keys: DeskKeys,
    /// Whether one of the shell's own panels (launcher, quick settings, power
    /// confirmation) currently has an exclusive keyboard grab. Used to notice
    /// the moment it ends, so the keyboard can be handed back explicitly.
    panel_keys: bool,
    /// An application was just started from one of the shell's panels. The
    /// window it opens takes the keyboard by itself, so the panel-close focus
    /// hand-back must keep its hands off or it steals the verdict while the
    /// program is still starting.
    launching: bool,
    /// True between a left press and its release: desktop icons are dragged
    /// only while the button is down.
    pointer_down: bool,
    /// What the bar is showing about Alt+Z dictation, and when it last checked.
    dictation: Option<String>,
    last_dictation: Instant,
    /// Hardware writes are coalesced on these worker threads: a drag produces
    /// hundreds of positions but only the newest one is worth applying.
    volume_tx: Sender<f32>,
    brightness_tx: Sender<f32>,
    ipc: Option<UnixListener>,
    exit: bool,
}

pub fn run() -> Result<(), String> {
    install_panic_log();
    let conn = Connection::connect_to_env()
        .map_err(|e| format!("cannot connect to a Wayland compositor: {e}"))?;
    let (globals, mut queue) =
        registry_queue_init::<Session>(&conn).map_err(|e| format!("registry: {e}"))?;
    let qh = queue.handle();

    let compositor: wl_compositor::WlCompositor = globals
        .bind(&qh, 1..=6, ())
        .map_err(|e| format!("wl_compositor unavailable: {e}"))?;
    let shm: wl_shm::WlShm = globals
        .bind(&qh, 1..=1, ())
        .map_err(|e| format!("wl_shm unavailable: {e}"))?;
    let wm_base: xdg_wm_base::XdgWmBase = globals
        .bind(&qh, 1..=6, ())
        .map_err(|e| format!("xdg_wm_base unavailable: {e}"))?;
    let layer_shell = globals.bind(&qh, 1..=4, ()).ok();
    if layer_shell.is_none() {
        eprintln!("refurb-shell: this compositor does not support wlr-layer-shell; the bar cannot be placed");
    }
    let ftl = globals
        .bind::<zwlr_foreign_toplevel_manager_v1::ZwlrForeignToplevelManagerV1, _, _>(&qh, 1..=3, ())
        .ok();
    // Optional: labwc implements ext-workspace-v1. A compositor without it
    // leaves `count` at zero and the bar draws no workspace boxes, which is
    // the only honest thing to do when the compositor has no workspaces.
    let workspaces = ext_workspace::Workspaces::bind(&globals, &qh);

    // Bind every screen. A layer shell surface is placed on one output (or on
    // whichever the compositor prefers when none is given), so the shell needs
    // a proxy per screen to put a bar on each of them.
    let output_globals: Vec<(u32, wl_output::WlOutput)> = {
        let registry = globals.registry().clone();
        globals
            .contents()
            .clone_list()
            .into_iter()
            .filter(|global| global.interface == "wl_output")
            .map(|global| {
                let output = registry.bind::<wl_output::WlOutput, _, _>(
                    global.name,
                    global.version.min(4),
                    &qh,
                    (),
                );
                (global.name, output)
            })
            .collect()
    };
    let outputs: Vec<wl_output::WlOutput> =
        output_globals.iter().map(|(_, o)| o.clone()).collect();

    let (tx, rx) = mpsc::channel();
    let (volume_tx, brightness_tx) = start_control_workers(&tx);
    let now = Instant::now();
    // The desktop exists before the first frame, so a file already in
    // ~/Desktop is on screen as soon as the wallpaper is.
    let mut app = App::new();
    // Application installs and removals reach the launcher through inotify, not
    // through a reboot and not through a timer.
    {
        let tx = tx.clone();
        crate::apps::watch(move || {
            let _ = tx.send(Msg::AppsChanged);
        });
    }
    // The file manager's "Set as Desktop Wallpaper" writes the same
    // configuration file Settings writes. Watching it means the change lands on
    // every screen at once with the desktop already running, and costs one
    // sleeping thread instead of a polling timer.
    {
        let tx = tx.clone();
        spawn_wallpaper_watch(move || {
            let _ = tx.send(Msg::WallpaperChanged);
        });
    }
    desk::ensure_dir();
    desk::refresh(&mut app.st.desk, true);
    // The taskbar belongs along the bottom edge of every screen, which is what
    // this desktop has been asked for since 0.2. It used to need
    // REFURB_BAR_POSITION=bottom and nothing set it, so every image shipped with
    // the bar at the top. Bottom is the default now; the variable is only an
    // escape hatch for anyone who wants the other edge.
    let bar_bottom = ui::bar_is_bottom();
    // A seat is normally advertised by the registry; bind it through the global
    // list when it has not arrived yet. Done before the globals are moved into
    // the session, which keeps the registry snapshot for later reconciliation.
    let seat = globals.bind::<wl_seat::WlSeat, _, _>(&qh, 1..=7, ()).ok();
    // Optional: labwc implements cursor-shape-v1. On a compositor without it
    // the shell simply never asks for a shape, which is the old behaviour.
    let cursor_shape = globals
        .bind::<wp_cursor_shape_manager_v1::WpCursorShapeManagerV1, _, _>(&qh, 1..=1, ())
        .ok();
    let mut session = Session {
        conn,
        qh: qh.clone(),
        globals,
        compositor,
        shm,
        wm_base,
        layer_shell,
        seat: None,
        keyboard: None,
        pointer: None,
        cursor_shape,
        cursor_device: None,
        pointer_serial: 0,
        keymap: Keymap::fallback(),
        modifiers: Modifiers::default(),
        app,
        surfaces: Vec::new(),
        outputs,
        output_globals,
        output_names: std::collections::HashMap::new(),
        screens_for: None,
        output_sizes: std::collections::HashMap::new(),
        display_drag: None,
        displays_restored: Vec::new(),
        bar_bottom,
        toplevels: Vec::new(),
        workspaces,
        workspaces_seen: 0,
        ws_from: 0.0,
        ws_to: 0.0,
        ws_anim: None,
        tx,
        rx,
        pointer_focus: None,
        pointer_pos: (0.0, 0.0),
        drag: None,
        launcher_drag: None,
        last_tick: now,
        last_status: now,
        dirty: Vec::new(),
        last_paint: now - Duration::from_millis(20),
        controls_touched: None,
        quick_keys: false,
        quick_card_height: 0,
        power_keys: false,
        dialog_keys: false,
                    desk_keys: DeskKeys::Off,
        panel_keys: false,
        launching: false,
        pointer_down: false,
        dictation: None,
        last_dictation: now - Duration::from_secs(5),
        volume_tx,
        brightness_tx,
        ipc: start_ipc(),
        exit: false,
    };

    if let Some(seat) = seat {
        session.attach_seat(seat);
    }
    let _ = ftl;
    // Screens that were already connected at login do not produce a registry
    // event, so the saved arrangement is restored once here as well.
    session.spawn_display_restore();

    // Wallpaper first, then the bar: the desktop must be below everything.
    // The main screen keeps the plain ids and the desktop icons; every other
    // screen gets its own pair, so second and third monitors are not left black
    // and barless.
    session.open_layer(Surface::Desktop);
    session.open_layer(Surface::Bar);
    for index in 0..session.outputs.len() {
        if index == session.primary_index() {
            continue;
        }
        let index = index as u32;
        session.open_layer(Surface::DesktopOn(index));
        session.open_layer(Surface::BarOn(index));
    }
    // REFURB_SHELL_DEBUG=1 explains what the shell put on screen, which is the
    // only way to check multi-monitor placement on a machine with no display.
    if std::env::var_os("REFURB_SHELL_DEBUG").is_some() {
        eprintln!(
            "refurb-shell: {} screen(s) seen by the compositor",
            session.outputs.len()
        );
        for entry in &session.surfaces {
            eprintln!("refurb-shell: surface {:?} {}", entry.id, entry.width);
        }
    }
    session.loop_forever(&mut queue)
}

impl Session {
    // -- seat ------------------------------------------------------------

    fn attach_seat(&mut self, seat: wl_seat::WlSeat) {
        // Input objects are created from the seat's Capabilities event, never
        // here: calling get_keyboard() on a seat that has never advertised a
        // keyboard is a protocol error, and a protocol error tears the whole
        // shell down. The compositor always sends capabilities right after the
        // bind, so nothing is missed by leaving it to the event.
        self.seat = Some(seat);
    }

    // -- surfaces --------------------------------------------------------

    fn entry_index(&self, id: Surface) -> Option<usize> {
        self.surfaces.iter().position(|s| s.id == id)
    }

    fn open_layer(&mut self, id: Surface) {
        if self.entry_index(id).is_some() {
            return;
        }
        let Some(shell) = self.layer_shell.clone() else {
            return;
        };
        let wl = self.compositor.create_surface(&self.qh, id);
        let layer = match id {
            // The wallpaper sits below every window and never takes input.
            Surface::Desktop | Surface::DesktopOn(_) => zwlr_layer_shell_v1::Layer::Background,
            Surface::Bar | Surface::BarOn(_) => zwlr_layer_shell_v1::Layer::Top,
            _ => zwlr_layer_shell_v1::Layer::Overlay,
        };
        // Pin each surface to a real screen: without an output the compositor
        // picks one, which leaves every other monitor without a bar. The plain
        // ids follow the main display, which the user chooses in Settings.
        let primary = self.primary_index();
        let output = match id {
            Surface::Desktop | Surface::Bar => self.outputs.get(primary).cloned(),
            Surface::DesktopOn(index) | Surface::BarOn(index) => {
                self.outputs.get(index as usize).cloned()
            }
            _ => None,
        };
        let surface = shell.get_layer_surface(
            &wl,
            output.as_ref(),
            layer,
            format!("refurb-shell-{id:?}"),
            &self.qh,
            id,
        );
        let mut width = 0u32;
        let mut height = BAR_HEIGHT;
        let mut exclusive_keys = false;
        // The wallpaper covers its whole screen, so it is sized from that
        // screen's current mode instead of asking the compositor to pick.
        let desktop_size = output
            .as_ref()
            .and_then(|o| self.output_sizes.get(&o.id().protocol_id()).copied())
            .map(|(w, h)| (w.max(1), h.max(1)))
            .unwrap_or((0, 0));
        match id {
            Surface::Desktop | Surface::DesktopOn(_) => {
                width = desktop_size.0;
                height = desktop_size.1;
                // Anchored to all four edges. The size is the current mode when
                // it is known, so a resolution change cannot leave the
                // wallpaper at the old size in the corner; with no mode yet it
                // is zero and the compositor's configure supplies it.
                surface.set_anchor(
                    zwlr_layer_surface_v1::Anchor::Top
                        | zwlr_layer_surface_v1::Anchor::Bottom
                        | zwlr_layer_surface_v1::Anchor::Left
                        | zwlr_layer_surface_v1::Anchor::Right,
                );
                surface.set_size(desktop_size.0, desktop_size.1);
                // -1: the wallpaper ignores the bar's exclusive zone and covers
                // the whole output behind it.
                surface.set_exclusive_zone(-1);
                surface.set_keyboard_interactivity(
                    zwlr_layer_surface_v1::KeyboardInteractivity::None,
                );
            }
            Surface::Bar | Surface::BarOn(_) => {
                let edge = if self.bar_bottom {
                    zwlr_layer_surface_v1::Anchor::Bottom
                } else {
                    zwlr_layer_surface_v1::Anchor::Top
                };
                surface.set_anchor(
                    edge | zwlr_layer_surface_v1::Anchor::Left
                        | zwlr_layer_surface_v1::Anchor::Right,
                );
                surface.set_size(0, BAR_HEIGHT);
                surface.set_exclusive_zone(BAR_HEIGHT as i32);
                surface.set_keyboard_interactivity(
                    zwlr_layer_surface_v1::KeyboardInteractivity::None,
                );
            }
            Surface::Launcher => {
                surface.set_anchor(
                    zwlr_layer_surface_v1::Anchor::Top
                        | zwlr_layer_surface_v1::Anchor::Bottom
                        | zwlr_layer_surface_v1::Anchor::Left
                        | zwlr_layer_surface_v1::Anchor::Right,
                );
                surface.set_size(0, 0);
                surface.set_exclusive_zone(0);
                surface.set_keyboard_interactivity(
                    zwlr_layer_surface_v1::KeyboardInteractivity::Exclusive,
                );
            }
            Surface::Dialog => {
                // Full output, anchored to every edge, with a transparent
                // backdrop: the card sits in the middle and a click outside it
                // is swallowed here instead of reaching the window behind.
                width = 0;
                height = 0;
                surface.set_anchor(
                    zwlr_layer_surface_v1::Anchor::Top
                        | zwlr_layer_surface_v1::Anchor::Bottom
                        | zwlr_layer_surface_v1::Anchor::Left
                        | zwlr_layer_surface_v1::Anchor::Right,
                );
                surface.set_size(0, 0);
                surface.set_exclusive_zone(0);
                surface.set_keyboard_interactivity(
                    zwlr_layer_surface_v1::KeyboardInteractivity::Exclusive,
                );
                exclusive_keys = true;
            }
            Surface::Quick => {
                // The whole output, with the card drawn in the corner. A small
                // surface never receives a click that lands outside it, so
                // "click anywhere to close" was impossible: the press went to
                // whatever window was underneath and this program never heard
                // about it. Under a full-screen transparent surface those
                // clicks arrive here, and a press that hits no control closes
                // the panel (see on_pointer_button).
                width = 0;
                height = 0;
                surface.set_anchor(
                    zwlr_layer_surface_v1::Anchor::Top
                        | zwlr_layer_surface_v1::Anchor::Bottom
                        | zwlr_layer_surface_v1::Anchor::Left
                        | zwlr_layer_surface_v1::Anchor::Right,
                );
                surface.set_size(0, 0);
                surface.set_exclusive_zone(0);
                // It holds the keyboard while it is open, so Escape closes it.
                // r10 left this at `None`, which is also why the Wi-Fi password
                // field could not be typed into at all: the keys went to the
                // window behind.
                exclusive_keys = true;
                surface.set_keyboard_interactivity(
                    zwlr_layer_surface_v1::KeyboardInteractivity::Exclusive,
                );
            }
            Surface::PowerMenu => {
                // Same full-output transparent overlay as the quick panel: a
                // click outside the small card lands here and closes the menu.
                width = 0;
                height = 0;
                surface.set_anchor(
                    zwlr_layer_surface_v1::Anchor::Top
                        | zwlr_layer_surface_v1::Anchor::Bottom
                        | zwlr_layer_surface_v1::Anchor::Left
                        | zwlr_layer_surface_v1::Anchor::Right,
                );
                surface.set_size(0, 0);
                surface.set_exclusive_zone(0);
                exclusive_keys = true;
                surface.set_keyboard_interactivity(
                    zwlr_layer_surface_v1::KeyboardInteractivity::Exclusive,
                );
            }
            _ => return,
        }
        wl.commit();
        if matches!(id, Surface::Quick) {
            self.quick_keys = exclusive_keys;
        }
        if matches!(id, Surface::PowerMenu) {
            self.power_keys = exclusive_keys;
        }
        if matches!(id, Surface::Dialog) {
            self.dialog_keys = exclusive_keys;
        }
        self.note(format!("open {id:?} size {width}x{height}"));
        self.surfaces.push(SurfaceEntry {
            id,
            wl,
            role: Role::Layer(surface),
            width,
            height,
            configured: false,
            buffers: [None, None],
            next: 0,
            hits: Vec::new(),
        });
        // Build the click map before the first frame exists, so an input event
        // that arrives in the same batch as the one that opened this surface is
        // still matched against the layout the user is about to see.
        if width > 0 && height > 0 {
            self.refresh_hits(id, width, height);
        }
    }

    fn open_window(&mut self, kind: WindowKind) {
        let id = surface_for(kind);
        if self.entry_index(id).is_some() {
            return;
        }
        let wl = self.compositor.create_surface(&self.qh, id);
        let xdg = self.wm_base.get_xdg_surface(&wl, &self.qh, id);
        let toplevel = xdg.get_toplevel(&self.qh, id);
        let (title, app_id) = match kind {
            WindowKind::Settings => ("Settings", "refurb-settings"),
        };
        toplevel.set_title(title.to_string());
        toplevel.set_app_id(app_id.to_string());
        toplevel.set_min_size(600, 400);
        wl.commit();
        self.surfaces.push(SurfaceEntry {
            id,
            wl,
            role: Role::Toplevel { xdg, toplevel },
            width: 960,
            height: 620,
            configured: false,
            buffers: [None, None],
            next: 0,
            hits: Vec::new(),
        });
    }

    fn close_surface(&mut self, id: Surface) {
        let Some(idx) = self.entry_index(id) else {
            return;
        };
        let entry = self.surfaces.remove(idx);
        // A screen surface that goes away (the compositor closed it, or the
        // screen was unplugged) has to be rebuilt even if the screen list is
        // otherwise unchanged.
        if matches!(
            id,
            Surface::Desktop | Surface::Bar | Surface::DesktopOn(_) | Surface::BarOn(_)
        ) {
            self.screens_for = None;
        }
        match entry.role {
            Role::Layer(surface) => {
                surface.destroy();
                entry.wl.destroy();
            }
            Role::Toplevel { xdg, toplevel } => {
                toplevel.destroy();
                xdg.destroy();
                entry.wl.destroy();
            }
        }
    }

    fn sync_panels(&mut self) {
        if self.app.st.launcher_open {
            self.open_layer(Surface::Launcher);
        } else {
            self.close_surface(Surface::Launcher);
        }

        if self.app.st.quick_open {
            match self.entry_index(Surface::Quick) {
                Some(idx) => {
                    // The surface covers the whole output now, so expanding a
                    // section only moves the card's top edge and the compositor
                    // never reconfigures anything. The click map has to follow
                    // it by hand, or a click in the part that only exists after
                    // the expansion is matched against the old map and silently
                    // does nothing - the "quick settings ignores clicks" report.
                    let card_height = ui::quick::height(&self.app.st);
                    if self.quick_card_height != card_height {
                        self.quick_card_height = card_height;
                        let (w, h) = (self.surfaces[idx].width, self.surfaces[idx].height);
                        if w > 0 && h > 0 {
                            self.refresh_hits(Surface::Quick, w, h);
                            self.redraw(Surface::Quick);
                        }
                    }
                    // The panel holds the keyboard while it is open, so Escape
                    // reaches it even when the pointer is over an application.
                    if !self.quick_keys {
                        if let Role::Layer(surface) = &self.surfaces[idx].role {
                            surface.set_keyboard_interactivity(
                                zwlr_layer_surface_v1::KeyboardInteractivity::Exclusive,
                            );
                            self.surfaces[idx].wl.commit();
                        }
                        self.quick_keys = true;
                        self.note("quick panel keyboard focus: true".to_string());
                    }
                    self.redraw(Surface::Quick);
                }
                None => self.open_layer(Surface::Quick),
            }
        } else {
            self.quick_keys = false;
            self.quick_card_height = 0;
            self.close_surface(Surface::Quick);
        }

        if self.app.st.power_open {
            match self.entry_index(Surface::PowerMenu) {
                Some(_) => {
                    self.redraw(Surface::PowerMenu);
                }
                None => self.open_layer(Surface::PowerMenu),
            }
        } else {
            self.power_keys = false;
            self.close_surface(Surface::PowerMenu);
        }

        if self.app.st.confirm.is_some() {
            match self.entry_index(Surface::Dialog) {
                Some(idx) => {
                    // The dialog keeps the keyboard while it is open, so Escape
                    // reaches it even when the pointer is over an application.
                    if !self.dialog_keys {
                        if let Role::Layer(surface) = &self.surfaces[idx].role {
                            surface.set_keyboard_interactivity(
                                zwlr_layer_surface_v1::KeyboardInteractivity::Exclusive,
                            );
                            self.surfaces[idx].wl.commit();
                        }
                        self.dialog_keys = true;
                    }
                    self.redraw(Surface::Dialog);
                }
                None => self.open_layer(Surface::Dialog),
            }
        } else {
            self.dialog_keys = false;
            self.close_surface(Surface::Dialog);
        }

        // An icon can only be renamed if the keyboard reaches the desktop. The
        // wallpaper layer normally takes no keyboard at all, so renaming is the
        // one moment it asks for it, and it gives it back straight afterwards.
        if self.app.st.desk.renaming.is_some() {
            if self.desk_keys == DeskKeys::Off {
                self.set_desk_keyboard(DeskKeys::Held);
            }
        } else if self.desk_keys != DeskKeys::Off {
            self.set_desk_keyboard(DeskKeys::Off);
        }

        // A panel that took the keyboard exclusively hands it back when it
        // closes. labwc does not always re-focus the window it came from (the
        // seat's focus is cleared when the layer surface is destroyed), which
        // is half of the owner's report: the application still looked focused,
        // clicking it changed nothing, and typing went nowhere. Asking for the
        // active window explicitly is one request and always works.
        let panel_keys = self.app.st.launcher_open
            || self.app.st.quick_open
            || self.app.st.power_open
            || self.app.st.confirm.is_some();
        if self.panel_keys && !panel_keys && !self.launching {
            self.refocus_active_toplevel();
        }
        self.launching = false;
        self.panel_keys = panel_keys;

        for kind in [WindowKind::Settings] {
            let id = surface_for(kind);
            let wanted = self.app.st.window == Some(kind);
            let present = self.entry_index(id).is_some();
            if wanted && !present {
                self.open_window(kind);
            } else if !wanted && present {
                self.close_surface(id);
            }
        }
    }

    /// Give the desktop's wallpaper surface the keyboard while a name is being
    /// typed on it, and take it away afterwards.
    ///
    /// `Held` is exclusive: the first character has to land in the field even
    /// though no click has happened since it appeared. It is given back by
    /// `wl_keyboard::leave` (the compositor sends that whenever a window takes
    /// the keyboard), by a press outside the field, or when the rename ends — so
    /// it cannot outlive the field, which is what went wrong in r18.1. See
    /// docs/round-18-2.md.
    fn set_desk_keyboard(&mut self, mode: DeskKeys) {
        if mode == self.desk_keys {
            return;
        }
        let interactivity = match mode {
            DeskKeys::Off => zwlr_layer_surface_v1::KeyboardInteractivity::None,
            DeskKeys::Held => zwlr_layer_surface_v1::KeyboardInteractivity::Exclusive,
        };
        if let Some(idx) = self.entry_index(Surface::Desktop) {
            if let Role::Layer(surface) = &self.surfaces[idx].role {
                surface.set_keyboard_interactivity(interactivity);
                self.surfaces[idx].wl.commit();
            }
        }
        self.desk_keys = mode;
        self.note(format!("desktop keyboard interactivity: {mode:?}"));
    }

    /// Ask the compositor to focus the window it considers active. Used when a
    /// panel that held an exclusive keyboard grab goes away: the keyboard must
    /// not be left pointing at a surface that no longer exists.
    fn refocus_active_toplevel(&mut self) {
        let Some(seat) = self.seat.as_ref() else {
            return;
        };
        if self.app.st.desk.renaming.is_some() {
            return;
        }
        if let Some(entry) = self
            .toplevels
            .iter()
            .find(|entry| entry.active && !entry.closed)
        {
            entry.handle.activate(seat);
            self.note("keyboard handed back to the active window".to_string());
        }
    }

    /// Remember a desktop file for Paste, without touching it yet.
    fn set_clipboard(&mut self, cut: bool) {
        let Some(index) = self.app.st.desk.selected else {
            return;
        };
        let Some(icon) = self.app.st.desk.icons.get(index).cloned() else {
            return;
        };
        self.app.st.desk.clipboard = Some(desk::clipboard_from(&icon, cut));
        self.app.st.desk.say(format!(
            "{} “{}” — right-click the desktop to paste",
            if cut { "Cut" } else { "Copied" },
            icon.file
        ));
    }

    // -- drawing ---------------------------------------------------------

    fn create_buffer(&self, width: u32, height: u32) -> Option<ShmBuffer> {
        let stride = width as i32 * 4;
        let len = stride as usize * height as usize;
        if len == 0 {
            return None;
        }
        unsafe {
            let name = std::ffi::CString::new("refurb-shell").ok()?;
            let fd = memfd_create(name.as_ptr(), MFD_CLOEXEC);
            if fd < 0 {
                return None;
            }
            let owned = OwnedFd::from_raw_fd(fd);
            if ftruncate(owned.as_raw_fd(), len as i64) != 0 {
                return None;
            }
            let ptr = mmap(
                std::ptr::null_mut(),
                len,
                PROT_READ_WRITE,
                MAP_SHARED,
                owned.as_raw_fd(),
                0,
            );
            if ptr as isize == -1 {
                return None;
            }
            let pool = self.shm.create_pool(owned.as_fd(), len as i32, &self.qh, ());
            let busy = Arc::new(AtomicBool::new(false));
            let buffer = pool.create_buffer(
                0,
                width as i32,
                height as i32,
                stride,
                wl_shm::Format::Argb8888,
                &self.qh,
                busy.clone(),
            );
            Some(ShmBuffer {
                buffer,
                _pool: pool,
                _fd: owned,
                ptr: ptr as *mut u8,
                len,
                width,
                height,
                busy,
            })
        }
    }

    /// Render and commit one surface. Returns false if the frame was dropped
    /// because both buffers were still in use by the compositor.
    fn redraw(&mut self, id: Surface) -> bool {
        let Some(idx) = self.entry_index(id) else {
            return false;
        };
        if !self.surfaces[idx].configured {
            return false;
        }
        let (width, height) = (self.surfaces[idx].width, self.surfaces[idx].height);
        if width == 0 || height == 0 {
            return false;
        }
        let (pm, hits) = self.app.render(id, width, height);
        self.surfaces[idx].hits = hits;

        let slot = [0usize, 1]
            .into_iter()
            .find(|&i| match &self.surfaces[idx].buffers[i] {
                None => true,
                Some(buffer) => !buffer.busy.load(Ordering::Relaxed),
            });
        let Some(slot) = slot else {
            // Both buffers are still held by the compositor. Dropping the paint
            // here left the old frame on screen for good: measured after a
            // resolution change, the wallpaper stayed at 1280x800 on a
            // 1920x1080 output and the rest of the screen was black. Put the
            // surface back in the queue and try again on the next frame.
            self.invalidate(Some(id));
            return false;
        };
        let need_new = match &self.surfaces[idx].buffers[slot] {
            Some(buffer) => buffer.width != width || buffer.height != height,
            None => true,
        };
        let fresh = if need_new {
            self.create_buffer(width, height)
        } else {
            None
        };
        if need_new && fresh.is_none() {
            // The shared-memory buffer could not be allocated. On a 2 GB live
            // session that is what a panel which opens but never paints looks
            // like, and an open panel also holds the keyboard: the keys then go
            // into something invisible and the desktop reads as "typing stopped
            // working". Do not spin here; `pump` retries a surface that has
            // never had a buffer once a second, so a short shortage recovers by
            // itself instead of lasting until some unrelated repaint.
            self.note(format!("no buffer for {id:?} at {width}x{height}"));
            return false;
        }

        let entry = &mut self.surfaces[idx];
        if fresh.is_some() {
            entry.buffers[slot] = fresh;
        }
        let Some(buffer) = &mut entry.buffers[slot] else {
            return false;
        };
        buffer.write(&pm);
        buffer.busy.store(true, Ordering::Relaxed);
        entry.wl.attach(Some(&buffer.buffer), 0, 0);
        entry
            .wl
            .damage(0, 0, width as i32, height as i32);
        entry.wl.commit();
        true
    }

    /// Recompute the click map for a surface without committing a frame.
    ///
    /// A layer surface may not take a buffer of a new size until the compositor
    /// has configured it, which leaves a window where the panel looks expanded
    /// but its hit map still describes the old layout. Rendering only the hit
    /// map costs a few milliseconds and needs no compositor round trip, so
    /// clicks are never matched against a stale layout.
    fn refresh_hits(&mut self, id: Surface, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        if self.entry_index(id).is_none() {
            return;
        }
        let (_, hits) = self.app.render(id, width, height);
        if let Some(idx) = self.entry_index(id) {
            self.surfaces[idx].hits = hits;
        }
    }

    /// Bring the screen list in line with the compositor's registry.
    ///
    /// New outputs are bound and unplugged ones dropped; any change rebuilds the
    /// per-screen wallpaper and bar. Idempotent, so it is safe on a timer.
    fn reconcile_outputs(&mut self) {
        let present: Vec<(u32, u32)> = self
            .globals
            .contents()
            .clone_list()
            .into_iter()
            .filter(|global| global.interface == "wl_output")
            .map(|global| (global.name, global.version))
            .collect();
        if present.len() == self.output_globals.len()
            && present
                .iter()
                .all(|(name, _)| self.output_globals.iter().any(|(n, _)| n == name))
        {
            return;
        }
        self.output_globals
            .retain(|(name, _)| present.iter().any(|(n, _)| n == name));
        for (name, version) in present.iter() {
            if self.output_globals.iter().any(|(n, _)| n == name) {
                continue;
            }
            let registry = self.globals.registry().clone();
            let output =
                registry.bind::<wl_output::WlOutput, _, _>(*name, (*version).min(4), &self.qh, ());
            self.output_globals.push((*name, output));
        }
        self.outputs = self
            .output_globals
            .iter()
            .map(|(_, output)| output.clone())
            .collect();
        self.note(format!(
            "{} screen(s) after reconciling the registry",
            self.outputs.len()
        ));
        self.rebuild_screens();
        self.redraw_visible();
    }

    /// Rebuild the wallpaper and bar of every screen from the registry's
    /// current output list. Only monitors being added or removed reaches this,
    /// so the cost of recreating a handful of layer surfaces is irrelevant.
    fn rebuild_screens(&mut self) {
        // Idempotent. The output list is reconciled once a second, and the
        // first tick arrives while the wallpaper and bar are still waiting for
        // their first configure: destroying and recreating them there meant a
        // configure for the old surface marked the new one as configured, the
        // next frame committed a buffer the compositor had never configured,
        // and labwc dropped the shell with "layer_surface has never been
        // configured". Measured in r17 as a black screen with a working
        // pointer that restarted the shell every two seconds. When the set of
        // screens and the main display have not changed there is nothing to
        // rebuild.
        let wanted = (self.outputs.len(), self.primary_index());
        let built = self.screens_for == Some(wanted)
            && self.surfaces.iter().any(|s| s.id == Surface::Desktop)
            && self.surfaces.iter().any(|s| s.id == Surface::Bar);
        if built {
            return;
        }
        self.screens_for = Some(wanted);
        let stale: Vec<Surface> = self
            .surfaces
            .iter()
            .filter_map(|entry| match entry.id {
                Surface::Desktop
                | Surface::Bar
                | Surface::DesktopOn(_)
                | Surface::BarOn(_) => Some(entry.id),
                _ => None,
            })
            .collect();
        for id in stale {
            self.close_surface(id);
        }
        if self.outputs.is_empty() {
            self.redraw_visible();
            return;
        }
        let primary = self.primary_index();
        self.open_layer(Surface::Desktop);
        self.open_layer(Surface::Bar);
        for index in 0..self.outputs.len() {
            if index == primary {
                continue;
            }
            let index = index as u32;
            self.open_layer(Surface::DesktopOn(index));
            self.open_layer(Surface::BarOn(index));
        }
        self.sync_panels();
        self.redraw_visible();
    }

    /// Repaint the bar on every screen, not just the first one.
    fn redraw_bars(&mut self) {
        self.redraw(Surface::Bar);
        let extra: Vec<u32> = self
            .surfaces
            .iter()
            .filter_map(|entry| match entry.id {
                Surface::BarOn(index) => Some(index),
                _ => None,
            })
            .collect();
        for index in extra {
            self.redraw(Surface::BarOn(index));
        }
    }

    fn redraw_visible(&mut self) {
        self.invalidate(None);
    }

    // -- actions ---------------------------------------------------------

    fn note(&self, message: impl AsRef<str>) {
        if std::env::var_os("REFURB_SHELL_DEBUG").is_none() {
            return;
        }
        use std::io::Write;
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open("/tmp/refurb-debug.log")
        {
            let _ = writeln!(file, "{}", message.as_ref());
        }
    }

    fn dispatch(&mut self, action: Action) {
        self.note(format!("dispatch {action:?}"));
        // One failed action must never take the desktop down with it: the shell
        // owns the bar and every window, so a panic here looked like "the
        // desktop crashed" until the supervisor restarted it.
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.on_action(action.clone());
        }));
        if outcome.is_err() {
            eprintln!("refurb-shell: recovered from a failed action: {action:?}");
        }
        self.sync_panels();
        self.invalidate(None);
    }

    /// True while the quick panel is asking for something that must be typed.
    fn editing_secret(&self) -> bool {
        self.app.st.quick_open && self.app.st.wifi.pending.is_some()
    }

    /// Mark a surface (or every surface) for the next frame.
    fn invalidate(&mut self, id: Option<Surface>) {
        match id {
            Some(surface) => {
                if self.entry_index(surface).is_some() && !self.dirty.contains(&surface) {
                    self.dirty.push(surface);
                }
            }
            None => {
                for entry in &self.surfaces {
                    if !self.dirty.contains(&entry.id) {
                        self.dirty.push(entry.id);
                    }
                }
            }
        }
    }

    /// Paint the surfaces that changed, at most once per frame interval.
    fn flush_dirty(&mut self) {
        if self.dirty.is_empty() {
            return;
        }
        let now = Instant::now();
        if now.duration_since(self.last_paint) < Duration::from_millis(14) {
            // Too soon: `poll_timeout` wakes the loop when the frame is due.
            return;
        }
        self.last_paint = now;
        let ids = std::mem::take(&mut self.dirty);
        for id in ids {
            self.redraw(id);
        }
    }

    fn on_action(&mut self, action: Action) {
        match action {
            Action::Nothing => {}
            Action::LauncherOpen => {
                self.app.st.launcher_open = true;
                self.app.st.picking = false;
                self.app.st.launcher_menu = None;
                self.app.st.quick_open = false;
                self.app.st.power_open = false;
                self.app.st.focus = Focus::Launcher;
                self.app.st.query.clear();
                self.app.st.launcher_scroll = 0;
                self.app.st.launcher_sel = None;
                // Opening the launcher is a cheap, on-demand rescan: whatever
                // was installed while the shell was not watching a directory
                // (or before this session started) is there when the list is
                // looked at. This is not a timer; inotify still carries the
                // live case.
                self.app.reload_apps();
            }
            Action::LauncherClose => {
                self.app.st.launcher_open = false;
                self.app.st.picking = false;
                self.app.st.launcher_menu = None;
                self.app.st.focus = Focus::None;
            }
            Action::LauncherChar(c) => {
                if self.app.st.query.chars().count() < 64 {
                    self.app.st.query.push(c);
                }
                // A new query is a new list; the keyboard starts at its top.
                self.app.st.launcher_sel = None;
                self.app.st.launcher_scroll = 0;
            }
            Action::LauncherBackspace => {
                self.app.st.query.pop();
                self.app.st.launcher_sel = None;
                self.app.st.launcher_scroll = 0;
            }
            Action::LauncherScroll(delta) => {
                // Only the All Applications grid scrolls; the search list is
                // short by nature and the picker has no grid. The clamp comes
                // from the launcher's own layout, so a wheel notch can never
                // scroll the grid past its last row.
                if self.app.st.query.is_empty() && !self.app.st.picking {
                    let (w, h) = self.launcher_size();
                    let max = ui::launcher::max_scroll(w, h, self.app.st.apps.len()) as i32;
                    let next = self.app.st.launcher_scroll as i32 + delta;
                    self.app.st.launcher_scroll = next.clamp(0, max) as usize;
                }
            }
            Action::LauncherScrollbar => {}
            Action::LauncherMove(delta) => {
                let order = self.app.launcher_order();
                if order.is_empty() {
                    self.app.st.launcher_sel = None;
                } else {
                    let current = self
                        .app
                        .st
                        .launcher_sel
                        .and_then(|app| order.iter().position(|index| *index == app));
                    let last = order.len() as isize - 1;
                    let next = match current {
                        Some(position) => (position as isize + delta as isize).clamp(0, last),
                        // First press with nothing selected starts at the near
                        // edge, the way a list should.
                        None if delta < 0 => last,
                        None => 0,
                    };
                    self.app.st.launcher_sel = Some(order[next as usize]);
                    self.reveal_launcher_selection();
                }
            }
            Action::LauncherPin(index) => {
                let Some(app) = self.app.st.apps.get(index).cloned() else {
                    return;
                };
                let pinned = self.app.st.taskbar.contains(&index);
                let pins = prefs::taskbar_pinned();
                let unpins = prefs::taskbar_unpinned();
                let (pins, unpins) = if pinned {
                    prefs::unpinned_after(&pins, &unpins, &app.id)
                } else {
                    prefs::pinned_after(&pins, &unpins, &app.id)
                };
                if let Err(error) = prefs::set_taskbar_pinned(&pins)
                    .and_then(|_| prefs::set_taskbar_unpinned(&unpins))
                {
                    eprintln!("refurb-shell: could not change the taskbar pins: {error}");
                    return;
                }
                self.app.st.launcher_menu = None;
                // The bar reads `st.taskbar`; recomputing the catalogue puts
                // the new pin on the bar in the same frame.
                self.app.reload_apps();
            }
            Action::Launch(i) => {
                self.launching = true;
                if let Some(app) = self.app.st.apps.get(i) {
                    if let Err(e) = app.launch() {
                        eprintln!("refurb-shell: could not launch {}: {e}", app.name);
                    }
                }
                self.app.st.launcher_open = false;
                self.app.st.picking = false;
                self.app.st.launcher_menu = None;
                self.app.st.focus = Focus::None;
            }
            Action::LauncherAdd(i) => self.add_shortcut(i),
            Action::LauncherMenu(i) => {
                self.app.st.launcher_menu = Some(crate::ui::LauncherMenu {
                    app: i,
                    x: self.pointer_pos.0 as f32,
                    y: self.pointer_pos.1 as f32,
                });
            }
            Action::LauncherMenuClose => self.app.st.launcher_menu = None,
            Action::SearchWeb => {
                let query = self.app.st.query.trim().to_string();
                if !query.is_empty() {
                    let url = format!(
                        "https://search.brave.com/search?q={}",
                        url_encode(&query)
                    );
                    system::spawn("brave-browser", &["--new-window", &url]);
                }
                self.launching = true;
                self.app.st.launcher_open = false;
                self.app.st.focus = Focus::None;
            }
            Action::Workspace(index) => {
                // The highlight moves when the compositor answers with the new
                // state, not when the click happens.
                self.workspaces.activate(index);
            }
            Action::ActivateToplevel(i) => {
                if let (Some(entry), Some(seat)) = (self.toplevels.get(i), self.seat.as_ref()) {
                    entry.handle.activate(seat);
                }
            }
            Action::LaunchPinned(index) => self.launch_pinned(index),
            Action::DeskIcon(index) => self.desk_press(index),
            Action::DeskMenu(index) => {
                self.app.st.desk.selected = Some(index);
                self.app.st.desk.menu = Some(desk::Menu {
                    icon: Some(index),
                    x: self.pointer_pos.0 as f32,
                    y: self.pointer_pos.1 as f32,
                });
            }
            Action::DeskMenuEmpty => {
                self.app.st.desk.selected = None;
                self.app.st.desk.menu = Some(desk::Menu {
                    icon: None,
                    x: self.pointer_pos.0 as f32,
                    y: self.pointer_pos.1 as f32,
                });
            }
            Action::DeskMenuClose => self.app.st.desk.menu = None,
            // "Add Application Shortcut" opens the launcher in its picker
            // mode. The picker is the same catalogue the launcher already
            // searches, so every installed application — APT or Flatpak, and
            // anything installed a moment ago — is reachable, without a second
            // application list to keep in step.
            Action::DeskMenuShortcuts => {
                self.app.st.desk.menu = None;
                self.app.st.picking = true;
                self.app.st.launcher_open = true;
                self.app.st.launcher_menu = None;
                self.app.st.quick_open = false;
                self.app.st.power_open = false;
                self.app.st.focus = Focus::Launcher;
                self.app.st.query.clear();
                self.app.st.launcher_scroll = 0;
                self.app.st.launcher_sel = None;
                self.app.reload_apps();
            }
            Action::DeskOpen => {
                self.app.st.desk.menu = None;
                self.open_desktop_icon();
            }
            Action::DeskRename => {
                if let Some(index) = self.app.st.desk.selected {
                    if let Some(icon) = self.app.st.desk.icons.get(index) {
                        self.app.st.desk.begin_rename(index, icon.file.clone());
                    }
                }
                self.app.st.desk.menu = None;
            }
            Action::DeskRenameChar(c) => self.app.st.desk.rename_char(c),
            Action::DeskRenameBackspace => self.app.st.desk.rename_backspace(),
            Action::DeskRenameCommit => self.commit_rename(),
            Action::DeskRenameCancel => self.app.st.desk.renaming = None,
            Action::DeskDelete => {
                self.app.st.desk.menu = None;
                if let Some(index) = self.app.st.desk.selected {
                    if let Some(icon) = self.app.st.desk.icons.get(index).cloned() {
                        match desk::trash(&icon) {
                            Ok(()) => {
                                self.app.st.desk.say(format!("{} moved to Trash", icon.name));
                                desk::refresh(&mut self.app.st.desk, true);
                            }
                            Err(error) => self.app.st.desk.say(error),
                        }
                    }
                }
            }
            Action::DeskCut => {
                self.app.st.desk.menu = None;
                self.set_clipboard(true);
            }
            Action::DeskCopy => {
                self.app.st.desk.menu = None;
                self.set_clipboard(false);
            }
            Action::DeskPaste => {
                self.app.st.desk.menu = None;
                if let Some(clip) = self.app.st.desk.clipboard.clone() {
                    match desk::paste(&clip) {
                        Ok(name) => {
                            // A cut is a move: once pasted it is no longer "on
                            // the clipboard", which is what makes a second
                            // Paste a no-op instead of a second copy.
                            if clip.cut {
                                self.app.st.desk.clipboard = None;
                            }
                            desk::refresh(&mut self.app.st.desk, true);
                            self.app.st.desk.selected = self
                                .app
                                .st
                                .desk
                                .icons
                                .iter()
                                .position(|icon| icon.file == name);
                            self.app.st.desk.say(format!("Pasted {name}"));
                        }
                        Err(error) => self.app.st.desk.say(error),
                    }
                }
            }
            Action::DeskDeleteForever => {
                self.app.st.desk.menu = None;
                if let Some(index) = self.app.st.desk.selected {
                    self.app.st.desk.dialog = Some(desk::Dialog::ConfirmDelete { icon: index });
                }
            }
            Action::DeskDeleteConfirm => {
                let Some(dialog) = self.app.st.desk.dialog.take() else {
                    return;
                };
                let desk::Dialog::ConfirmDelete { icon } = dialog else {
                    return;
                };
                if let Some(icon) = self.app.st.desk.icons.get(icon).cloned() {
                    match desk::delete_forever(&icon) {
                        Ok(()) => {
                            self.app.st.desk.say(format!("Deleted {}", icon.name));
                            desk::refresh(&mut self.app.st.desk, true);
                        }
                        Err(error) => self.app.st.desk.say(error),
                    }
                }
            }
            Action::DeskProperties => {
                self.app.st.desk.menu = None;
                if let Some(index) = self.app.st.desk.selected {
                    self.app.st.desk.dialog = Some(desk::Dialog::Properties { icon: index });
                }
            }
            Action::DeskDialogClose => self.app.st.desk.dialog = None,
            Action::DeskNewFolder => {
                self.app.st.desk.menu = None;
                match desk::new_folder() {
                    Ok(name) => {
                        desk::refresh(&mut self.app.st.desk, true);
                        self.app.st.desk.selected = self
                            .app
                            .st
                            .desk
                            .icons
                            .iter()
                            .position(|icon| icon.file == name);
                        self.app.st.desk.say(format!("Created {name}"));
                    }
                    Err(error) => self.app.st.desk.say(error),
                }
            }
            // Same as New Folder, except the file is created empty and the
            // name is selected for typing at once: a new document with a
            // default name nobody wants is only half the Windows behaviour.
            Action::DeskNewText => {
                self.app.st.desk.menu = None;
                match desk::new_text_file() {
                    Ok(name) => {
                        desk::refresh(&mut self.app.st.desk, true);
                        let index = self
                            .app
                            .st
                            .desk
                            .icons
                            .iter()
                            .position(|icon| icon.file == name);
                        self.app.st.desk.selected = index;
                        if let Some(index) = index {
                            self.app.st.desk.begin_rename(index, name);
                        }
                    }
                    Err(error) => self.app.st.desk.say(error),
                }
            }
            Action::DeskRefresh => {
                self.app.st.desk.menu = None;
                desk::refresh(&mut self.app.st.desk, true);
                self.app.st.desk.say("Desktop refreshed");
            }
            Action::PowerMenuToggle => {
                self.app.st.power_open = !self.app.st.power_open;
                if self.app.st.power_open {
                    self.app.st.quick_open = false;
                    self.app.st.launcher_open = false;
                }
            }
            Action::PowerMenuClose => self.app.st.power_open = false,
            // The actual move is started in on_pointer_button, where the
            // button-press serial is available; nothing to do in dispatch.
            Action::WindowDrag => {}
            Action::QuickToggle => {
                self.app.st.power_open = false;
                self.app.st.quick_open = !self.app.st.quick_open;
                if !self.app.st.quick_open {
                    self.app.st.wifi.open = false;
                    self.app.st.bt.open = false;
                    self.app.st.wifi.pending = None;
                    if self.app.st.focus == Focus::WifiPassword {
                        self.app.st.focus = Focus::None;
                    }
                }
                if self.app.st.quick_open {
                    self.spawn_wifi_scan();
                }
            }
            Action::QuickClose => {
                self.app.st.quick_open = false;
                self.app.st.wifi.open = false;
                self.app.st.bt.open = false;
                self.app.st.wifi.pending = None;
                if self.app.st.focus == Focus::WifiPassword {
                    self.app.st.focus = Focus::None;
                }
            }
            Action::WifiList => {
                self.app.st.power_open = false;
                self.app.st.quick_open = true;
                self.app.st.wifi.open = !self.app.st.wifi.open;
                self.app.st.bt.open = false;
                if self.app.st.wifi.open {
                    self.spawn_wifi_scan();
                }
            }
            Action::WifiPower => {
                let on = !self.app.st.status.wifi_enabled;
                self.app.st.status.wifi_enabled = on;
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    system::set_wifi_enabled(on);
                    std::thread::sleep(Duration::from_millis(400));
                    let _ = tx.send(Msg::Status(Box::new(ui::read_status())));
                });
            }
            Action::WifiRescan => self.spawn_wifi_scan(),
            Action::WifiPick(i) => {
                let Some(net) = self.app.st.wifi.networks.get(i).cloned() else {
                    return;
                };
                if net.active {
                    system::disconnect_wifi();
                    self.app.refresh_status();
                    return;
                }
                let sec = net.sec();
                if sec.needs_password() {
                    // A profile saved earlier may already hold the secret, so a
                    // known network joins without asking again.
                    if system::saved_wifi(&net.ssid).is_some() {
                        let ssid = net.ssid.clone();
                        let tx = self.tx.clone();
                        std::thread::spawn(move || {
                            let result = system::connect_saved_wifi(&ssid);
                            let _ = tx.send(Msg::ConnectSaved(ssid, result));
                        });
                        return;
                    }
                    self.app.st.wifi.pending = Some(net.ssid);
                    self.app.st.wifi.pending_security = sec;
                    self.app.st.wifi.password.clear();
                    self.app.st.wifi.error = None;
                    self.app.st.focus = Focus::WifiPassword;
                } else {
                    let ssid = net.ssid.clone();
                    let tx = self.tx.clone();
                    std::thread::spawn(move || {
                        let result = system::connect_wifi(&ssid, sec, None);
                        let _ = tx.send(Msg::Connect(result));
                    });
                }
            }
            Action::WifiPasswordChar(c) => {
                // Control characters would corrupt the passphrase silently.
                if c.is_control() {
                    return;
                }
                if self.app.st.wifi.password.chars().count() < 64 {
                    self.app.st.wifi.password.push(c);
                }
            }
            Action::WifiPasswordBackspace => {
                self.app.st.wifi.password.pop();
            }
            Action::WifiPasswordFocus => {
                if self.app.st.wifi.pending.is_some() {
                    self.app.st.focus = Focus::WifiPassword;
                }
            }
            Action::WifiPasswordSubmit => {
                let Some(ssid) = self.app.st.wifi.pending.clone() else {
                    return;
                };
                let password = self.app.st.wifi.password.clone();
                let sec = self.app.st.wifi.pending_security;
                self.app.st.wifi.error = None;
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    let result = system::connect_wifi(&ssid, sec, Some(&password));
                    let _ = tx.send(Msg::Connect(result));
                });
            }
            Action::WifiForget => {}
            Action::BtPower => {
                let on = !self.app.st.status.bt.powered;
                self.app.st.status.bt.powered = on;
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    system::set_bluetooth_powered(on);
                    std::thread::sleep(Duration::from_millis(400));
                    let _ = tx.send(Msg::Status(Box::new(ui::read_status())));
                });
            }
            Action::BtList => {
                self.app.st.quick_open = true;
                self.app.st.bt.open = !self.app.st.bt.open;
                self.app.st.wifi.open = false;
                if self.app.st.bt.open {
                    self.spawn_bt_refresh();
                }
            }
            Action::BtRescan => {
                self.app.st.bt.scanning = true;
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    system::bt_scan_blocking(6);
                    let devices = system::bt_devices();
                    let _ = tx.send(Msg::Bluetooth(devices));
                });
            }
            Action::BtPick(_) => {}
            Action::BtToggleDevice(i) => {
                if let Some(device) = self.app.st.bt.devices.get(i).cloned() {
                    if device.connected {
                        system::bt_disconnect(&device.mac);
                    } else {
                        system::bt_pair_and_connect(&device.mac);
                    }
                }
                self.spawn_bt_refresh();
            }
            Action::VolumeSet(fraction) => {
                if !fraction.is_finite() {
                    return;
                }
                // The sliders report a 0..1 position on their track; the track
                // covers the whole 0..160% range, so the last third of it is
                // amplification.
                let level = fraction.clamp(0.0, 1.0) * system::VOLUME_MAX;
                self.app.st.status.volume = level;
                self.app.st.status.muted = false;
                self.controls_touched = Some(Instant::now());
                let _ = self.volume_tx.send(level);
            }
            Action::BrightnessSet(level) => {
                if !level.is_finite() {
                    return;
                }
                let level = level.clamp(0.02, 1.0);
                self.app.st.status.brightness = Some(level);
                self.controls_touched = Some(Instant::now());
                let _ = self.brightness_tx.send(level);
            }
            Action::MuteToggle => {
                let muted = !self.app.st.status.muted;
                system::set_muted(muted);
                self.app.st.status.muted = muted;
                self.controls_touched = Some(Instant::now());
            }
            Action::WindowOpen(kind) => {
                self.app.st.window = Some(kind);
                self.app.st.quick_open = false;
                self.app.st.power_open = false;
                self.app.st.launcher_open = false;
                match kind {
                    WindowKind::Settings => {
                        // Reopening Settings refreshes the page that is showing,
                        // so an application installed or removed elsewhere (the
                        // App Store, or a terminal) is reflected immediately.
                        self.spawn_displays();
                        match self.app.st.settings.section {
                            Section::Remote => self.spawn_remote(),
                            Section::Updates => self.spawn_update_recount(),
                            Section::Drivers => self.spawn_drivers(),
                            Section::Gaming => self.spawn_gaming(),
                            Section::SignIn => self.spawn_autologin(),
                            _ => {}
                        }
                    }
                }
            }
            Action::WindowClose(kind) => {
                if self.app.st.window == Some(kind) {
                    self.app.st.window = None;
                }
                self.app.st.focus = Focus::None;
            }
            // The custom panel is the quick path; the full interface is the
            // program that already implements it. Launched as a child, so a
            // crash in it cannot affect the desktop.
            Action::OpenTool(tool) => {
                self.app.st.quick_open = false;
                self.app.st.launcher_open = false;
                let opened = match tool {
                    Tool::WifiSettings => system::open_wifi_settings(),
                    Tool::BluetoothDevices => system::open_bluetooth_settings(),
                    Tool::SoundSettings => system::open_sound_settings(),
                };
                if !opened {
                    eprintln!(
                        "refurb-shell: no program installed for {tool:?} \
                         (iwgtk, blueman-manager, pavucontrol)"
                    );
                }
            }
            Action::Section(section) => {
                self.app.st.settings.section = section;
                self.app.st.window = Some(WindowKind::Settings);
                self.app.st.quick_open = false;
                self.app.st.power_open = false;
                if section == Section::Display {
                    self.spawn_displays();
                }
                if section == Section::Remote {
                    self.spawn_remote();
                }
                if section == Section::Updates {
                    self.spawn_update_recount();
                }
                if section == Section::Drivers {
                    self.spawn_drivers();
                }
                if section == Section::Gaming {
                    self.spawn_gaming();
                }
                if section == Section::SignIn {
                    self.spawn_autologin();
                }
            }
            Action::Wallpaper(index) => {
                // The pixels are already decoded and cached, so the repaint at
                // the end of dispatch() is one blit per screen. Persisting the
                // choice is what makes it survive the next login.
                let Some(wall) = self
                    .app
                    .st
                    .wallpapers
                    .get(index)
                    .map(|entry| entry.wallpaper.clone())
                else {
                    return;
                };
                if let Err(e) = wallpaper::activate(&wall) {
                    eprintln!("refurb-shell: could not remember the wallpaper choice: {e}");
                }
                self.app.st.wallpaper = wall;
                self.app.reload_wallpapers();
                self.invalidate(None);
            }
            Action::WallpaperBrowse => {
                // The right-click route lives in the file manager; opening the
                // folder is the shortest path to it, and it is the same
                // wallpaper system underneath, not a second implementation.
                let dir = std::env::var_os("HOME")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from("/"))
                    .join("Pictures");
                let _ = std::fs::create_dir_all(&dir);
                let shown = dir.to_string_lossy().to_string();
                system::spawn("pcmanfm", &[shown.as_str()]);
            }
            Action::ClockFormat(format) => {
                if let Err(e) = prefs::set_clock(format) {
                    eprintln!("refurb-shell: could not remember the clock style: {e}");
                }
                self.app.set_clock_format(format);
                self.redraw_bars();
                self.invalidate(Some(Surface::Settings));
            }
            Action::TaskbarAlign(align) => {
                if let Err(e) = prefs::set_taskbar(align) {
                    eprintln!("refurb-shell: could not remember the taskbar alignment: {e}");
                }
                self.app.st.taskbar_align = align;
                self.redraw_bars();
                self.invalidate(Some(Surface::Settings));
            }
            Action::SuperKey(key) => {
                // Only the preference changes here. refurb-session reads it and
                // exports the XKB option before labwc starts, which is why the
                // panel says to sign out.
                if let Err(e) = prefs::set_super_key(key) {
                    eprintln!("refurb-shell: could not remember the Super key: {e}");
                }
                self.app.st.super_key = key;
                self.invalidate(Some(Surface::Settings));
            }
            Action::SecurityAutoToggle => {
                let wanted = !self.app.st.status.security_auto;
                match system::set_security_auto(wanted) {
                    Ok(()) => {
                        self.app.st.status.security_auto = wanted;
                        self.app.st.updates_note.push(if wanted {
                            "Automatic security updates are on.".to_string()
                        } else {
                            "Automatic security updates are off.".to_string()
                        });
                    }
                    Err(e) => self.app.st.updates_note.push(e),
                }
                self.invalidate(Some(Surface::Settings));
            }
            Action::DriversScan => self.spawn_drivers(),
            Action::DriverPrepare(index) => {
                let ok = self
                    .app
                    .st
                    .drivers
                    .report
                    .as_ref()
                    .and_then(|r| r.offers.get(index))
                    .map(|o| !o.installed && o.available)
                    .unwrap_or(false);
                if ok {
                    let ui = &mut self.app.st.drivers;
                    ui.confirm = Some(index);
                    ui.note.clear();
                    ui.log.clear();
                    ui.reboot = false;
                }
                self.invalidate(Some(Surface::Settings));
            }
            Action::DriverCancel => {
                self.app.st.drivers.confirm = None;
                self.invalidate(Some(Surface::Settings));
            }
            Action::DriverInstall => {
                let Some(index) = self.app.st.drivers.confirm else {
                    return;
                };
                let Some(pkg) = self
                    .app
                    .st
                    .drivers
                    .report
                    .as_ref()
                    .and_then(|r| r.offers.get(index))
                    .filter(|o| !o.installed && o.available)
                    .map(|o| o.package.clone())
                else {
                    return;
                };
                {
                    let ui = &mut self.app.st.drivers;
                    ui.installing = true;
                    ui.confirm = None;
                    ui.log.clear();
                    ui.note.clear();
                    ui.reboot = false;
                }
                self.invalidate(Some(Surface::Settings));
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    use std::io::{BufRead, BufReader};
                    let child = std::process::Command::new("sh")
                        .args([
                            "-c",
                            "exec /usr/bin/pkexec /usr/lib/refurb/refurb-drivers --install \"$1\" 2>&1",
                            "refurb-drivers",
                            &pkg,
                        ])
                        .stdin(std::process::Stdio::null())
                        .stdout(std::process::Stdio::piped())
                        .stderr(std::process::Stdio::null())
                        .spawn();
                    let done = match child {
                        Ok(mut child) => {
                            if let Some(out) = child.stdout.take() {
                                for line in BufReader::new(out).lines().map_while(Result::ok) {
                                    let _ = tx.send(Msg::DriverLog(line));
                                }
                            }
                            match child.wait().ok().and_then(|s| s.code()) {
                                Some(0) => Ok(format!("Installed {pkg}.")),
                                Some(126) => Err(
                                    "The password dialog was cancelled. Nothing was installed."
                                        .to_string(),
                                ),
                                Some(127) => Err(
                                    "Not allowed or the password was not accepted. Nothing was installed."
                                        .to_string(),
                                ),
                                _ => Err(format!(
                                    "Installing {pkg} failed. Read the log above for the reason."
                                )),
                            }
                        }
                        Err(e) => Err(format!("Could not start the installer: {e}")),
                    };
                    let _ = tx.send(Msg::DriverDone(done));
                });
            }
            Action::GamingRefresh => self.spawn_gaming(),
            Action::GamingInstall(index) => {
                if self.app.st.gaming.installing.is_some() {
                    return;
                }
                let comp = self
                    .app
                    .st
                    .gaming
                    .report
                    .as_ref()
                    .and_then(|r| r.components.get(index))
                    .cloned();
                let Some(comp) = comp else {
                    return;
                };
                if comp.installed || !comp.available {
                    return;
                }
                if comp.source == gaming::Source::Debian {
                    // A system component changes the machine for every account,
                    // so it opens the confirmation card before pkexec runs.
                    self.app.st.gaming.confirm = Some(comp.id.to_string());
                    self.app.st.gaming.note.clear();
                    self.invalidate(Some(Surface::Settings));
                    return;
                }
                // A Flathub application installs at once through Flatpak's
                // system helper, the same password-free path as the App Store.
                self.start_gaming_install(comp.id, comp.source);
            }
            Action::GamingConfirmInstall => {
                let Some(id) = self.app.st.gaming.confirm.take() else {
                    return;
                };
                let ok = self.app.st.gaming.installing.is_none()
                    && self
                        .app
                        .st
                        .gaming
                        .report
                        .as_ref()
                        .and_then(|r| r.components.iter().find(|c| c.id == id.as_str()))
                        .map(|c| {
                            c.source == gaming::Source::Debian && c.available && !c.installed
                        })
                        .unwrap_or(false);
                if ok {
                    self.start_gaming_install(&id, gaming::Source::Debian);
                }
            }
            Action::GamingConfirmCancel => {
                self.app.st.gaming.confirm = None;
                self.invalidate(Some(Surface::Settings));
            }
            Action::AutoLoginToggle => {
                let ui = &self.app.st.autologin;
                if ui.busy {
                    return;
                }
                if !ui.loaded {
                    self.spawn_autologin();
                    return;
                }
                if ui.live {
                    self.app.st.autologin.note =
                        vec!["The live USB always signs in automatically.".to_string()];
                    self.invalidate(Some(Surface::Settings));
                    return;
                }
                let enable = !ui.enabled;
                let busy_ui = &mut self.app.st.autologin;
                busy_ui.busy = true;
                busy_ui.note.clear();
                self.invalidate(Some(Surface::Settings));
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    let note = match system::set_autologin(enable) {
                        Ok(msg) => Some(msg),
                        Err(e) => Some(e),
                    };
                    let state = system::autologin_state();
                    let _ = tx.send(Msg::AutoLogin(state, note));
                });
            }
            Action::DisplaySelect(index) => {
                if index < self.app.st.display.outputs.len() {
                    self.app.st.display.selected = index;
                    self.invalidate(Some(Surface::Settings));
                }
            }
            Action::DisplayToggle(index) => {
                let Some(out) = self.app.st.display.outputs.get(index).cloned() else {
                    return;
                };
                let enable = !out.enabled;
                let others: Vec<(i32, i32, u32, u32)> = self
                    .app
                    .st
                    .display
                    .outputs
                    .iter()
                    .enumerate()
                    .filter(|(i, o)| *i != index && o.enabled)
                    .map(|(_, o)| o.rect())
                    .collect();
                if let Some(out) = self.app.st.display.outputs.get_mut(index) {
                    out.enabled = enable;
                    if enable && out.position == (0, 0) && !others.is_empty() {
                        out.position = displays::auto_position(&others, out.size());
                    }
                }
                self.app.st.display.selected = index;
                self.invalidate(Some(Surface::Settings));
            }
            Action::DisplayMode(i) => {
                let selected = self.app.st.display.selected;
                if let Some(out) = self.app.st.display.outputs.get_mut(selected) {
                    if i < out.modes.len() {
                        for (j, mode) in out.modes.iter_mut().enumerate() {
                            mode.current = j == i;
                        }
                        // Switching a dark screen's mode is a request to use it.
                        out.enabled = true;
                    }
                }
                self.invalidate(Some(Surface::Settings));
            }
            Action::DisplayMain(index) => {
                let Some(out) = self.app.st.display.outputs.get(index).cloned() else {
                    return;
                };
                self.app.st.display.main_name = out.name.clone();
                self.app.st.display.main_identity = Some(out.identity());
                self.app.st.display.primary = index;
                if self.app.st.display.mirrored == Some(index) {
                    self.app.st.display.mirrored = None;
                }
                // The desktop icons move with the main display, which is the
                // only thing "primary" means to a window manager that places
                // new windows where the user is working.
                self.rebuild_screens();
                self.save_main_display();
                self.invalidate(Some(Surface::Settings));
            }
            Action::DisplayMirror => {
                let selected = self.app.st.display.selected;
                if selected == self.app.st.display.primary {
                    return;
                }
                self.app.st.display.mirrored = if self.app.st.display.mirrored == Some(selected) {
                    None
                } else {
                    Some(selected)
                };
                self.invalidate(Some(Surface::Settings));
            }
            Action::DisplayIdentify => {
                self.app.st.display.identify_until = Some(Instant::now() + Duration::from_secs(6));
                self.invalidate(None);
            }
            // Handled with the pointer press, which is where the drag starts.
            Action::DisplayGrab(_) => {}
            Action::DisplayApply => {
                if self.app.st.display.outputs.is_empty() {
                    return;
                }
                let setups = self.staged_display_setups();
                self.app.st.display.note.clear();
                self.display_apply(setups, true);
            }
            Action::DisplayKeep => {
                self.save_display_profiles();
                self.app.st.display.pending = None;
                self.app.st.display.note =
                    vec!["Arrangement saved. It comes back when these screens are connected again.".to_string()];
                self.invalidate(Some(Surface::Settings));
            }
            Action::DisplayRevert => {
                let baseline = self.app.st.display.baseline.clone();
                self.app.st.display.pending = None;
                self.app.st.display.note = vec!["Reverted to the previous arrangement.".to_string()];
                if baseline.is_empty() {
                    self.spawn_displays();
                } else {
                    self.display_apply(baseline, false);
                }
            }
            Action::DisplayRefresh => {
                self.app.st.display.loading = true;
                self.spawn_displays();
            }
            Action::UpdateCheck => self.spawn_update(false),
            Action::UpdateInstall => self.spawn_update(true),
            Action::RemoteRefresh => self.spawn_remote(),
            Action::RemoteOpen => {
                if !system::open_cockpit() {
                    self.app.st.remote.note = vec!["No browser is installed.".to_string()];
                }
            }
            Action::RemoteCopy(index) => {
                let url = self.app.st.remote.urls.get(index).cloned();
                if let Some(url) = url {
                    let note = if system::copy_text(&url) {
                        format!("Copied {url}")
                    } else {
                        format!("Could not copy. The address is {url}")
                    };
                    self.app.st.remote.note = vec![note];
                }
            }
            Action::RemoteToggle => {
                let enable = !self.app.st.remote.enabled;
                self.app.st.remote.busy = true;
                self.app.st.remote.note.clear();
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    let changed = system::set_cockpit_remote(enable);
                    let state = system::cockpit_state();
                    let note = match changed {
                        Ok(()) if enable => {
                            Some("Network access is allowed now.".to_string())
                        }
                        Ok(()) => Some("Network access is off again.".to_string()),
                        Err(error) => Some(error),
                    };
                    let _ = tx.send(Msg::Remote(state, note));
                });
            }
            Action::Power(action) => {
                // Nothing happens to the power state until the dialog has been
                // answered. This is what stops the power key and the quick
                // panel's own buttons from shutting the machine down at once.
                self.app.st.confirm = Some(action);
                self.app.st.confirm_danger = false;
                self.app.st.quick_open = false;
                self.app.st.power_open = false;
                self.app.st.launcher_open = false;
                self.app.st.wifi.open = false;
                self.app.st.bt.open = false;
                self.app.st.wifi.pending = None;
                self.app.st.focus = Focus::None;
            }
            Action::DialogCancel => {
                self.app.st.confirm = None;
                self.app.st.confirm_danger = false;
            }
            Action::DialogFocus(danger) => self.app.st.confirm_danger = danger,
            Action::DialogConfirm => {
                let Some(action) = self.app.st.confirm else {
                    return;
                };
                self.app.st.confirm = None;
                self.app.st.confirm_danger = false;
                system::power(action);
            }
            Action::Lock => {
                self.app.st.quick_open = false;
                self.app.st.power_open = false;
                self.app.st.launcher_open = false;
                system::lock_screen();
            }
            Action::Quit => self.exit = true,
        }
    }

    // -- desktop ---------------------------------------------------------

    /// A taskbar icon focuses its running window, or starts the application.
    /// Put an installed application's own desktop entry on the desktop. The
    /// entry is copied, not synthesised, so a Flatpak keeps its `flatpak run`
    /// command line and an APT application keeps its Exec line exactly as the
    /// launcher sees it.
    fn add_shortcut(&mut self, index: usize) {
        let Some(app) = self.app.st.apps.get(index).cloned() else {
            return;
        };
        self.app.st.launcher_menu = None;
        self.app.st.launcher_open = false;
        self.app.st.picking = false;
        self.app.st.focus = Focus::None;
        if desk::existing_shortcut(&app).is_some() {
            self.app.st
                .desk
                .say(format!("{} is already on the desktop", app.name));
            return;
        }
        match desk::install_shortcut(&app) {
            Ok(name) => {
                desk::refresh(&mut self.app.st.desk, true);
                self.app.st.desk.say(format!("Added {name} to the desktop"));
            }
            Err(error) => self.app.st.desk.say(error),
        }
    }

    /// The launcher surface's size, which is the whole screen. The fallback
    /// only matters where there is no session surface (a headless render).
    fn launcher_size(&self) -> (u32, u32) {
        self.entry_index(Surface::Launcher)
            .and_then(|index| self.surfaces.get(index))
            .map(|surface| (surface.width.max(1), surface.height.max(1)))
            .unwrap_or((1280, 800))
    }

    /// Scroll the grid until the selected application is on screen, so the
    /// arrow keys can walk the whole catalogue without touching the wheel.
    fn reveal_launcher_selection(&mut self) {
        let Some(selected) = self.app.st.launcher_sel else {
            return;
        };
        if !self.app.st.query.is_empty() || self.app.st.picking {
            return;
        }
        let Some(position) = self
            .app
            .launcher_order()
            .iter()
            .position(|index| *index == selected)
        else {
            return;
        };
        let (w, h) = self.launcher_size();
        let lay = ui::launcher::layout(w as f32, h as f32);
        let visible = ui::launcher::rows_visible(lay.grid);
        let row = position / ui::launcher::COLS;
        let scroll = &mut self.app.st.launcher_scroll;
        if row < *scroll {
            *scroll = row;
        } else if row >= *scroll + visible {
            *scroll = row + 1 - visible;
        }
        let max = ui::launcher::max_scroll(w, h, self.app.st.apps.len());
        *scroll = (*scroll).min(max);
    }

    fn launch_pinned(&mut self, index: usize) {
        let Some(app) = self.app.st.apps.get(index).cloned() else {
            return;
        };
        if let Some(position) = self
            .app
            .st
            .toplevels
            .iter()
            .position(|toplevel| apps::matches_toplevel(&app, &toplevel.app_id))
        {
            if let (Some(entry), Some(seat)) = (self.toplevels.get(position), self.seat.as_ref()) {
                entry.handle.activate(seat);
            }
            return;
        }
        if let Err(error) = app.launch() {
            eprintln!("refurb-shell: could not launch {}: {error}", app.name);
        }
    }

    fn open_desktop_icon(&mut self) {
        let Some(index) = self.app.st.desk.selected else {
            return;
        };
        let Some(icon) = self.app.st.desk.icons.get(index).cloned() else {
            return;
        };
        self.app.st.desk.menu = None;
        if let Err(error) = desk::open(&icon) {
            self.app.st.desk.say(error);
        }
    }

    fn commit_rename(&mut self) {
        let Some((index, name)) = self.app.st.desk.renaming.take() else {
            return;
        };
        let Some(icon) = self.app.st.desk.icons.get(index).cloned() else {
            return;
        };
        match desk::rename(&icon, &name) {
            Ok(()) => {
                desk::refresh(&mut self.app.st.desk, true);
                self.app.st.desk.say(format!("Renamed to {name}"));
            }
            Err(error) => {
                self.app.st.desk.say(error);
                // Keep what was typed so it can be corrected, but do not treat
                // the next character as replacing the whole name again.
                self.app.st.desk.begin_rename(index, name);
                self.app.st.desk.rename_typed = true;
            }
        }
    }

    /// A left press on an icon: select it, start a drag, or open it when this
    /// is the second press of a double click.
    fn desk_press(&mut self, index: usize) {
        if self.app.st.desk.renaming.is_some() {
            self.commit_rename();
            return;
        }
        let now = Instant::now();
        let double = self
            .app
            .st
            .desk
            .last_click
            .map(|(last, at)| last == index && now.duration_since(at) < Duration::from_millis(420))
            .unwrap_or(false);
        self.app.st.desk.last_click = Some((index, now));
        self.app.st.desk.selected = Some(index);
        self.app.st.desk.menu = None;
        if double {
            self.open_desktop_icon();
            return;
        }
        self.app.st.desk.press = Some(desk::Press {
            icon: index,
            at: self.pointer_pos,
        });
    }

    // -- background work -------------------------------------------------

    /// Read the machine on a worker thread. `nmcli` and `bluetoothctl` take
    /// hundreds of milliseconds each; doing that on the event loop froze the
    /// whole interface every 30 seconds.
    fn spawn_status_refresh(&mut self) {
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let status = ui::read_status();
            let _ = tx.send(Msg::Status(Box::new(status)));
        });
    }

    fn spawn_wifi_scan(&mut self) {
        self.app.st.wifi.scanning = true;
        self.app.st.wifi.error = None;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let networks = system::scan_wifi();
            let _ = tx.send(Msg::Wifi(networks));
        });
    }

    fn spawn_bt_refresh(&mut self) {
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let devices = system::bt_devices();
            let _ = tx.send(Msg::Bluetooth(devices));
        });
    }

    fn spawn_displays(&mut self) {
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let displays = system::displays();
            let _ = tx.send(Msg::Displays(displays));
        });
    }

    /// Settings → Drivers: scan on a worker thread. The scan runs only here,
    /// when the page opens or Refresh is pressed; nothing scans in the background.
    fn spawn_drivers(&mut self) {
        self.app.st.drivers.loading = true;
        self.invalidate(Some(Surface::Settings));
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let report = drivers::scan();
            let _ = tx.send(Msg::Drivers(Box::new(report)));
        });
    }

    /// Settings → Gaming: the same on-demand scan for the component list.
    fn spawn_gaming(&mut self) {
        self.app.st.gaming.loading = true;
        self.invalidate(Some(Surface::Settings));
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let report = gaming::scan();
            let _ = tx.send(Msg::Gaming(Box::new(report)));
        });
    }

    /// Start installing one Gaming component on a worker thread.
    ///
    /// Flathub applications call the helper directly: Flatpak's packaged polkit
    /// rule authorizes active local users in the sudo group, which is the
    /// password-free path the App Store already uses. Debian system components
    /// run the helper through pkexec, so the account password is asked for in
    /// the separate polkit dialog. Output is streamed back line by line,
    /// including Flatpak's carriage-return progress updates.
    fn start_gaming_install(&mut self, id: &str, source: gaming::Source) {
        if self.app.st.gaming.installing.is_some() {
            return;
        }
        let name = gaming::COMPONENTS
            .iter()
            .find(|c| c.id == id)
            .map(|c| c.name)
            .unwrap_or("component");
        {
            let ui = &mut self.app.st.gaming;
            ui.installing = Some(id.to_string());
            ui.confirm = None;
            ui.failed.retain(|(failed_id, _)| failed_id != id);
            ui.note.clear();
            ui.log.clear();
            ui.progress = None;
        }
        self.invalidate(Some(Surface::Settings));
        let tx = self.tx.clone();
        let id = id.to_string();
        std::thread::spawn(move || {
            use std::io::Read;
            let id_arg = id.as_str();
            let script = if source == gaming::Source::Flathub {
                "exec /usr/lib/refurb/reawakening-gaming --app-install \"$1\" 2>&1"
            } else {
                "exec /usr/bin/pkexec /usr/lib/refurb/reawakening-gaming --install \"$1\" 2>&1"
            };
            let mut cmd = std::process::Command::new("sh");
            cmd.args(["-c", script, "reawakening-gaming", id_arg]);
            cmd.stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::null());
            let done = match cmd.spawn() {
                Ok(mut child) => {
                    let mut last_error: Option<String> = None;
                    let mut last_line: Option<String> = None;
                    if let Some(mut out) = child.stdout.take() {
                        let mut buf = [0u8; 1024];
                        let mut pending: Vec<u8> = Vec::new();
                        loop {
                            match out.read(&mut buf) {
                                Ok(0) => break,
                                Ok(n) => {
                                    for &b in &buf[..n] {
                                        if b == b'\n' || b == b'\r' {
                                            if pending.is_empty() {
                                                continue;
                                            }
                                            let line = String::from_utf8_lossy(&pending)
                                                .trim()
                                                .to_string();
                                            pending.clear();
                                            if line.is_empty() {
                                                continue;
                                            }
                                            let low = line.to_ascii_lowercase();
                                            if low.contains("could not")
                                                || low.contains("error")
                                                || low.contains("failed")
                                            {
                                                last_error = Some(line.clone());
                                            }
                                            last_line = Some(line.clone());
                                            let _ = tx.send(Msg::GamingLog(line));
                                        } else {
                                            pending.push(b);
                                        }
                                    }
                                }
                                Err(_) => break,
                            }
                        }
                        if !pending.is_empty() {
                            let line = String::from_utf8_lossy(&pending).trim().to_string();
                            if !line.is_empty() {
                                let _ = tx.send(Msg::GamingLog(line.clone()));
                                last_line = Some(line);
                            }
                        }
                    }
                    match child.wait().ok().and_then(|s| s.code()) {
                        Some(0) => {
                            let is_app = gaming::component_def(&id)
                                .map(|def| def.is_app)
                                .unwrap_or(true);
                            if is_app {
                                Ok(format!(
                                    "{name} is installed. It is now in the application launcher."
                                ))
                            } else {
                                Ok(format!("{name} is installed."))
                            }
                        }
                        Some(126) if source == gaming::Source::Debian => Err(
                            "The password dialog was cancelled. Nothing was installed."
                                .to_string(),
                        ),
                        Some(127) if source == gaming::Source::Debian => Err(
                            "The password was not accepted or permission was refused. Nothing was installed."
                                .to_string(),
                        ),
                        _ => Err(last_error
                            .or(last_line)
                            .unwrap_or_else(|| {
                                "The installer stopped before it finished. Check the internet connection and try again."
                                    .to_string()
                            })),
                    }
                }
                Err(e) => Err(format!("Could not start the installer: {e}")),
            };
            let _ = tx.send(Msg::GamingDone(id, done));
        });
    }

    /// Settings → Sign in: read the state without asking for a password.
    fn spawn_autologin(&mut self) {
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let state = system::autologin_state();
            let _ = tx.send(Msg::AutoLogin(state, None));
        });
    }

    // -- displays ---------------------------------------------------------

    /// Index of the screen that carries the desktop icons. Matched by connector
    /// name from the compositor's own `wl_output.name` event; registry order is
    /// the fallback on a compositor that does not send it.
    fn primary_index(&self) -> usize {
        let main = &self.app.st.display.main_name;
        if !main.is_empty() {
            if let Some(index) = self.outputs.iter().position(|out| {
                self.output_name(out).map(|name| name == main).unwrap_or(false)
            }) {
                return index;
            }
            if let Some(index) = self
                .app
                .st
                .display
                .outputs
                .iter()
                .position(|out| &out.name == main)
            {
                if index < self.outputs.len() {
                    return index;
                }
            }
        }
        0
    }

    fn output_name(&self, output: &wl_output::WlOutput) -> Option<&String> {
        self.output_names.get(&output.id().protocol_id())
    }

    /// Put a fresh output list into the interface, choose the main display and
    /// remember the arrangement that is live right now as the revert target.
    fn prime_displays(&mut self, outputs: Vec<displays::Output>) {
        let ui = &mut self.app.st.display;
        ui.outputs = outputs;
        ui.loading = false;
        if ui.outputs.is_empty() {
            ui.selected = 0;
            ui.primary = 0;
            ui.baseline.clear();
            self.invalidate(Some(Surface::Settings));
            return;
        }
        if ui.selected >= ui.outputs.len() {
            ui.selected = 0;
        }
        let main = if !ui.main_name.is_empty() {
            ui.outputs.iter().position(|o| o.name == ui.main_name)
        } else {
            None
        };
        let by_identity = ui.main_identity.as_ref().and_then(|id| {
            ui.outputs.iter().position(|o| &o.identity() == id)
        });
        let primary = main.or(by_identity).unwrap_or(0);
        ui.primary = primary;
        ui.main_name = ui.outputs[primary].name.clone();
        if ui.main_identity.is_none() {
            ui.main_identity = Some(ui.outputs[primary].identity());
        }
        if ui.mirrored.map(|i| i >= ui.outputs.len()).unwrap_or(false) {
            ui.mirrored = None;
        }
        if ui.pending.is_none() {
            let setups = Self::setups_from(&ui.outputs, &ui.main_name, None);
            ui.baseline = setups;
        }
        self.invalidate(Some(Surface::Settings));
    }

    fn setups_from(
        outputs: &[displays::Output],
        main_name: &str,
        mirrored: Option<usize>,
    ) -> Vec<displays::Setup> {
        displays::setups(outputs, main_name, mirrored)
    }

    /// What Apply would send: the main display first (a mirror source must
    /// exist before the copy), then everything else.
    fn staged_display_setups(&self) -> Vec<displays::Setup> {
        let ui = &self.app.st.display;
        Self::setups_from(&ui.outputs, &ui.main_name, ui.mirrored)
    }

    /// Apply on a worker thread: `wlr-randr` talks to the compositor and must
    /// never stall the frame loop. `confirm` starts the fifteen-second
    /// countdown; a revert or a startup restore does not.
    fn display_apply(&mut self, setups: Vec<displays::Setup>, confirm: bool) {
        if setups.is_empty() {
            self.app.st.display.loading = false;
            return;
        }
        self.app.st.display.loading = true;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = displays::apply(&setups);
            // Read back what the compositor actually did, which is the only
            // truth worth showing in the panel.
            let outputs = system::displays();
            let _ = tx.send(Msg::DisplayApplied {
                result,
                outputs,
                confirm,
            });
        });
    }

    /// Store the arrangement (and which screen is main) so reconnecting the
    /// same monitor puts it back.
    fn save_display_profiles(&mut self) {
        let Some(path) = displays::profiles_path() else {
            return;
        };
        let mut profiles = displays::Profiles::load(&path);
        let main_identity = self.app.st.display.main_identity.clone();
        profiles.main = main_identity.clone();
        for (index, out) in self.app.st.display.outputs.iter().enumerate() {
            let mut profile = displays::Profile::from_output(out);
            profile.enabled = out.enabled;
            if self.app.st.display.mirrored == Some(index) {
                profile.same_as = main_identity.clone();
                profile.enabled = true;
            } else if out.name == self.app.st.display.main_name {
                profile.same_as = None;
            }
            profiles.put(profile);
        }
        if let Err(e) = profiles.save(&path) {
            eprintln!("refurb-shell: could not save the display arrangement: {e}");
        }
    }

    fn save_main_display(&mut self) {
        let Some(path) = displays::profiles_path() else {
            return;
        };
        let mut profiles = displays::Profiles::load(&path);
        profiles.main = self.app.st.display.main_identity.clone();
        if let Err(e) = profiles.save(&path) {
            eprintln!("refurb-shell: could not save the main display: {e}");
        }
    }

    /// Restore the saved arrangement for whichever screens have just arrived.
    /// One shot per screen per session: no timer, no watcher, no daemon.
    fn spawn_display_restore(&mut self) {
        let tx = self.tx.clone();
        let already = self.displays_restored.clone();
        std::thread::spawn(move || {
            let outputs = system::displays();
            let profiles = displays::profiles_path()
                .map(|path| displays::Profiles::load(&path))
                .unwrap_or_default();
            let mut setups: Vec<displays::Setup> = Vec::new();
            let mut applied: Vec<String> = Vec::new();
            for out in &outputs {
                let identity = out.identity();
                if already.contains(&identity) {
                    continue;
                }
                let Some(profile) = profiles.get(&identity) else {
                    continue;
                };
                let source = profile
                    .same_as
                    .as_ref()
                    .and_then(|id| outputs.iter().find(|o| &o.identity() == id));
                let mut setup = profile.setup(out, source.is_some());
                if let Some(source) = source {
                    setup.same_as = Some(source.name.clone());
                }
                setups.push(setup);
                applied.push(identity);
            }
            // A screen nobody has arranged yet is switched on to the right of
            // what is already there instead of staying dark. Plugging in a
            // television therefore needs no dialog and no Settings visit.
            let mut others: Vec<(i32, i32, u32, u32)> = outputs
                .iter()
                .filter(|o| o.enabled)
                .map(|o| o.rect())
                .collect();
            for out in outputs.iter().filter(|o| !o.enabled) {
                let identity = out.identity();
                if profiles.get(&identity).is_some() || already.contains(&identity) {
                    continue;
                }
                let mode = out
                    .modes
                    .iter()
                    .find(|m| m.preferred)
                    .or_else(|| out.modes.first())
                    .cloned();
                let position = displays::auto_position(&others, out.size());
                others.push((position.0, position.1, out.size().0, out.size().1));
                setups.push(displays::Setup {
                    name: out.name.clone(),
                    enabled: true,
                    mode,
                    position: Some(position),
                    scale: Some(1.0),
                    transform: Some("normal".to_string()),
                    same_as: None,
                });
                applied.push(identity);
            }
            if !setups.is_empty() {
                if let Err(e) = displays::apply(&setups) {
                    eprintln!("refurb-shell: could not restore a display arrangement: {e}");
                }
            }
            let outputs = if setups.is_empty() {
                outputs
            } else {
                system::displays()
            };
            let _ = tx.send(Msg::DisplaysRestored(outputs, applied));
        });
    }

    /// Read Cockpit's state on a worker thread: `systemctl` and `ip` are
    /// subprocesses and must never run inside the event loop.
    fn spawn_remote(&mut self) {
        self.app.st.remote.busy = true;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Remote(system::cockpit_state(), None));
        });
    }

    /// Put a scan's numbers on the panel. One place, so the bar, the panel and
    /// the cache file cannot disagree about what "available" means.
    fn apply_update_scan(&mut self, scan: system::UpdateScan) {
        self.app.st.status.updates = scan.upgrades;
        self.app.st.status.updates_security = scan.security;
        self.app.st.status.updates_kept = scan.kept_back;
    }

    /// Recount what is pending without refreshing the lists: no network, no
    /// password, a fraction of a second.
    fn spawn_update_recount(&mut self) {
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Msg::UpdatesRecount(system::count_upgrades()));
        });
    }

    fn spawn_update(&mut self, install: bool) {
        self.app.st.updates_note.clear();
        self.app
            .st
            .updates_note
            .push(if install {
                "Installing updates…".to_string()
            } else {
                "Checking for updates…".to_string()
            });
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            if install {
                use std::io::{BufRead, BufReader};
                let child = std::process::Command::new("sudo")
                    .args(["-n", "/usr/lib/refurb/refurb-update", "--install"])
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::piped())
                    .stderr(std::process::Stdio::piped())
                    .spawn();
                match child {
                    Ok(mut child) => {
                        if let Some(out) = child.stdout.take() {
                            for line in BufReader::new(out).lines().map_while(Result::ok) {
                                let _ = tx.send(Msg::Log(line));
                            }
                        }
                        let ok = child.wait().map(|s| s.success()).unwrap_or(false);
                        let _ = tx.send(Msg::Updates(if ok {
                            // Count again after installing: "0 updates" is a
                            // result, not an assumption.
                            Ok(system::count_upgrades().unwrap_or_default())
                        } else {
                            Err("Update installation failed.".into())
                        }));
                    }
                    Err(e) => {
                        let _ = tx.send(Msg::Updates(Err(format!("Could not start updater: {e}"))));
                    }
                }
            } else {
                let result = system::run_update_check();
                let _ = tx.send(Msg::Updates(result));
            }
        });
    }

    fn on_msg(&mut self, msg: Msg) {
        match msg {
            Msg::Wifi(networks) => {
                self.app.st.wifi.networks = networks;
                self.app.st.wifi.scanning = false;
            }
            Msg::Connect(result) => match result {
                Ok(()) => {
                    self.app.st.wifi.pending = None;
                    self.app.st.wifi.password.clear();
                    self.app.st.wifi.error = None;
                    self.app.st.wifi.open = false;
                    self.app.st.focus = Focus::None;
                    self.spawn_status_refresh();
                }
                Err(error) => {
                    // Keep the dialog open, keep the focus and keep what was
                    // typed: a typo must be correctable, not a dead end.
                    self.app.st.wifi.error = Some(error);
                    self.app.st.focus = Focus::WifiPassword;
                }
            },
            Msg::ConnectSaved(ssid, result) => match result {
                Ok(()) => {
                    self.app.st.wifi.pending = None;
                    self.app.st.wifi.error = None;
                    self.app.st.wifi.open = false;
                    self.app.st.focus = Focus::None;
                    self.spawn_status_refresh();
                }
                Err(error) if system::wants_password(&error) => {
                    // The saved profile exists but has no usable secret: ask for
                    // one instead of showing a NetworkManager internal error.
                    let sec = self
                        .app
                        .st
                        .wifi
                        .networks
                        .iter()
                        .find(|net| net.ssid == ssid)
                        .map(|net| net.sec())
                        .unwrap_or(system::WifiSec::WpaPsk);
                    self.app.st.wifi.pending = Some(ssid);
                    self.app.st.wifi.pending_security = sec;
                    self.app.st.wifi.password.clear();
                    self.app.st.wifi.error = None;
                    self.app.st.focus = Focus::WifiPassword;
                }
                Err(error) => {
                    self.app.st.wifi.error = Some(error);
                    self.app.st.focus = Focus::None;
                }
            },
            Msg::Bluetooth(devices) => {
                self.app.st.bt.devices = devices;
                self.app.st.bt.scanning = false;
            }
            Msg::AppsChanged => {
                self.app.reload_apps();
                // Every surface may show the catalogue: repaint them all.
                for entry in &self.surfaces {
                    if !self.dirty.contains(&entry.id) {
                        self.dirty.push(entry.id);
                    }
                }
            }
            Msg::Log(line) => {
                if self.app.st.updates_note.len() < 60 {
                    self.app.st.updates_note.push(line);
                }
            }
            Msg::Updates(result) => match result {
                Ok(scan) => {
                    self.apply_update_scan(scan);
                    let mut note = format!(
                        "{} package updates available ({} security).",
                        scan.upgrades, scan.security
                    );
                    if scan.kept_back > 0 {
                        note.push_str(&format!(
                            " {} held back by APT.",
                            scan.kept_back
                        ));
                    }
                    self.app.st.updates_note.push(note);
                    self.spawn_status_refresh();
                }
                Err(error) => self.app.st.updates_note.push(error),
            },
            Msg::UpdatesRecount(result) => {
                if let Ok(scan) = result {
                    self.apply_update_scan(scan);
                }
            }
            Msg::Displays(outputs) => self.prime_displays(outputs),
            Msg::DisplaysRestored(outputs, applied) => {
                for identity in applied {
                    if !self.displays_restored.contains(&identity) {
                        self.displays_restored.push(identity);
                    }
                }
                self.prime_displays(outputs);
                self.note(format!(
                    "restored {} saved display arrangement(s)",
                    self.displays_restored.len()
                ));
            }
            Msg::DisplayApplied {
                result,
                outputs,
                confirm,
            } => {
                self.prime_displays(outputs);
                match result {
                    Ok(()) => {
                        if confirm {
                            self.app.st.display.pending = Some(ui::DisplayPending {
                                deadline: Instant::now() + Duration::from_secs(15),
                                reason: "Press Keep if the arrangement works. Otherwise it goes back."
                                    .to_string(),
                            });
                            self.app.st.display.note.clear();
                        } else {
                            self.app.st.display.pending = None;
                        }
                    }
                    Err(error) => {
                        self.app.st.display.pending = None;
                        self.app.st.display.note = vec![format!("Could not apply: {error}")];
                    }
                }
                self.invalidate(Some(Surface::Settings));
            }
            Msg::WallpaperChanged => {
                self.app.st.wallpaper = wallpaper::restore();
                self.app.reload_wallpapers();
                self.invalidate(None);
            }
            Msg::Remote(result, note) => {
                self.app.st.remote.busy = false;
                match result {
                    Ok(state) => {
                        self.app.st.remote.socket_active = state.socket_active;
                        self.app.st.remote.enabled = state.remote;
                        self.app.st.remote.urls = state.urls;
                        self.app.st.remote.user = state.user;
                        if let Some(note) = note {
                            self.app.st.remote.note = vec![note];
                        }
                    }
                    Err(error) => {
                        self.app.st.remote.note = vec![error];
                    }
                }
            }
            Msg::Drivers(report) => {
                let ui = &mut self.app.st.drivers;
                ui.loading = false;
                ui.report = Some(*report);
                self.invalidate(Some(Surface::Settings));
            }
            Msg::DriverLog(line) => {
                let ui = &mut self.app.st.drivers;
                if ui.log.len() >= 200 {
                    ui.log.remove(0);
                }
                ui.log.push(line);
                self.invalidate(Some(Surface::Settings));
            }
            Msg::DriverDone(result) => {
                {
                    let ui = &mut self.app.st.drivers;
                    ui.installing = false;
                    match result {
                        Ok(msg) => {
                            ui.note = vec![
                                msg,
                                "Restart the computer so the new firmware loads.".to_string(),
                            ];
                            ui.reboot = true;
                        }
                        Err(e) => ui.note = vec![e],
                    }
                }
                self.invalidate(Some(Surface::Settings));
                self.spawn_drivers();
            }
            Msg::Gaming(report) => {
                let ui = &mut self.app.st.gaming;
                ui.loading = false;
                // A component installed elsewhere or removed elsewhere is
                // reflected by this scan. Drop failures that no longer apply
                // because the component is now installed or unavailable.
                ui.failed.retain(|(id, _)| {
                    report
                        .components
                        .iter()
                        .any(|c| c.id == id.as_str() && !c.installed && c.available)
                });
                ui.report = Some(*report);
                self.invalidate(Some(Surface::Settings));
            }
            Msg::GamingLog(line) => {
                let ui = &mut self.app.st.gaming;
                if let Some(progress) = gaming::percent_in(&line) {
                    ui.progress = Some(progress);
                }
                if ui.log.len() >= 200 {
                    ui.log.remove(0);
                }
                ui.log.push(line);
                self.invalidate(Some(Surface::Settings));
            }
            Msg::GamingDone(id, result) => {
                let success = result.is_ok();
                {
                    let ui = &mut self.app.st.gaming;
                    if ui.installing.as_deref() == Some(id.as_str()) {
                        ui.installing = None;
                    }
                    ui.progress = None;
                    ui.confirm = None;
                    ui.failed.retain(|(failed_id, _)| failed_id != &id);
                    match result {
                        Ok(msg) => {
                            ui.note = vec![msg];
                        }
                        Err(e) => {
                            ui.note.clear();
                            ui.failed.push((id, e));
                        }
                    }
                }
                if success {
                    // The launcher's own watcher also sees the new desktop
                    // entry; rescan here so the entry is present immediately.
                    self.app.reload_apps();
                }
                self.invalidate(Some(Surface::Settings));
                // Always rescan: Installed is read from the real Flatpak or
                // package state, never from the install command's exit code.
                self.spawn_gaming();
            }
            Msg::AutoLogin(result, note) => {
                let ui = &mut self.app.st.autologin;
                ui.busy = false;
                ui.loaded = true;
                if let Ok(state) = result {
                    ui.live = state.live;
                    ui.enabled = state.enabled;
                    ui.user = state.user;
                    ui.greeter = state.greeter;
                }
                if let Some(note) = note {
                    ui.note = vec![note];
                }
                self.invalidate(Some(Surface::Settings));
            }
            Msg::Status(status) => {
                // A poll that lands while a slider is being dragged must not
                // pull the control back to a level the user has already left.
                let keep = self.drag.is_some()
                    || self
                        .controls_touched
                        .map(|when| when.elapsed() < Duration::from_millis(1500))
                        .unwrap_or(false);
                self.app.apply_status(*status, keep);
                // A security update that needs a restart leaves Debian's marker
                // behind. Say so once, briefly; the recommendation stays in
                // Settings → Updates and nothing restarts on its own.
                if self.app.st.status.reboot_required {
                    system::reboot_notice_once();
                }
            }
            Msg::VolumeApplied(result) => match result {
                Ok((level, muted)) => {
                    // The value just read back is the truth; only a drag in
                    // progress is allowed to keep the pointer's position.
                    if self.drag.is_none() {
                        self.app.st.status.volume = level;
                        self.app.st.status.muted = muted;
                    }
                }
                Err(error) => self.note(error),
            },
            Msg::BrightnessApplied(result) => match result {
                Ok(actual) => {
                    // Show what the hardware did, not what was requested.
                    if self.drag.is_none() {
                        self.app.st.status.brightness = Some(actual);
                        self.app.st.status.backlight = true;
                    }
                }
                Err(error) => {
                    // Never leave a control that lies about the panel.
                    eprintln!("refurb-shell: brightness: {error}");
                    self.app.st.status.backlight = false;
                }
            },
        }
        self.sync_panels();
        self.redraw_visible();
    }

    // -- input -----------------------------------------------------------

    fn on_key(&mut self, key: Key) {
        // A properties or delete card on the desktop answers Escape. It holds
        // no keyboard grab of its own, so Escape here only matters when the
        // desktop is the surface with the keyboard.
        if self.app.st.desk.dialog.is_some() {
            if key == Key::Escape {
                self.dispatch(Action::DeskDialogClose);
            }
            return;
        }
        // A desktop icon being renamed owns the keyboard until Enter or Escape.
        if self.app.st.desk.renaming.is_some() {
            match key {
                Key::Char(c) => self.dispatch(Action::DeskRenameChar(c)),
                Key::Backspace => self.dispatch(Action::DeskRenameBackspace),
                Key::Enter => self.dispatch(Action::DeskRenameCommit),
                Key::Escape => self.dispatch(Action::DeskRenameCancel),
                _ => {}
            }
            return;
        }
        // The confirmation is modal: while it is open, Escape cancels and the
        // arrow keys or Tab move between the two buttons. Focus starts on
        // Cancel, so Enter without a deliberate move never powers off.
        if self.app.st.confirm.is_some() {
            match key {
                Key::Escape => self.dispatch(Action::DialogCancel),
                Key::Tab | Key::Left | Key::Right | Key::Up | Key::Down => {
                    let next = !self.app.st.confirm_danger;
                    self.dispatch(Action::DialogFocus(next));
                }
                Key::Enter => {
                    if self.app.st.confirm_danger {
                        self.dispatch(Action::DialogConfirm);
                    } else {
                        self.dispatch(Action::DialogCancel);
                    }
                }
                _ => {}
            }
            return;
        }
        if self.app.st.quick_open && self.app.st.wifi.pending.is_some() {
            match key {
                Key::Char(c) => self.dispatch(Action::WifiPasswordChar(c)),
                Key::Backspace => self.dispatch(Action::WifiPasswordBackspace),
                Key::Enter => self.dispatch(Action::WifiPasswordSubmit),
                Key::Escape => {
                    self.app.st.wifi.pending = None;
                    self.app.st.wifi.password.clear();
                    self.app.st.focus = Focus::None;
                    self.sync_panels();
                    self.redraw(Surface::Quick);
                }
                _ => {}
            }
            return;
        }
        if self.app.st.launcher_open {
            // Escape closes an open right-click menu first, then the launcher.
            if key == Key::Escape && self.app.st.launcher_menu.is_some() {
                self.dispatch(Action::LauncherMenuClose);
                return;
            }
            match key {
                Key::Char(c) => self.dispatch(Action::LauncherChar(c)),
                Key::Backspace => self.dispatch(Action::LauncherBackspace),
                Key::Down => {
                    let step = if self.app.st.query.is_empty() && !self.app.st.picking {
                        ui::launcher::COLS as i32
                    } else {
                        1
                    };
                    self.dispatch(Action::LauncherMove(step));
                }
                Key::Up => {
                    let step = if self.app.st.query.is_empty() && !self.app.st.picking {
                        ui::launcher::COLS as i32
                    } else {
                        1
                    };
                    self.dispatch(Action::LauncherMove(-step));
                }
                Key::Right => self.dispatch(Action::LauncherMove(1)),
                Key::Left => self.dispatch(Action::LauncherMove(-1)),
                Key::Enter => {
                    // The selected application, or the best match when nothing
                    // has been chosen with the arrows yet.
                    let order = self.app.launcher_order();
                    let first = self
                        .app
                        .st
                        .launcher_sel
                        .filter(|chosen| order.contains(chosen))
                        .or_else(|| order.first().copied());
                    match first {
                        Some(index) if self.app.st.picking => {
                            self.dispatch(Action::LauncherAdd(index))
                        }
                        Some(index) => self.dispatch(Action::Launch(index)),
                        None if self.app.st.picking => {}
                        None => self.dispatch(Action::SearchWeb),
                    }
                }
                Key::Escape => self.dispatch(Action::LauncherClose),
                _ => {}
            }
            return;
        }
        if self.app.st.quick_open {
            if key == Key::Escape {
                self.dispatch(Action::QuickClose);
            }
            return;
        }
        if self.app.st.power_open {
            if key == Key::Escape {
                self.dispatch(Action::PowerMenuClose);
            }
            return;
        }
        match self.app.st.window {
            Some(WindowKind::Settings) => {
                if key == Key::Escape {
                    self.dispatch(Action::WindowClose(WindowKind::Settings));
                }
            }
            None => {}
        }
    }

    fn on_pointer_button(&mut self, pressed: bool, button: u32, serial: u32) {
        const LEFT: u32 = 0x110;
        const RIGHT: u32 = 0x111;
        if !pressed {
            self.pointer_down = false;
            self.launcher_drag = None;
            if self.app.st.desk.press.take().is_some() {
                // Dropping an icon is the moment its position becomes the one
                // the next session opens with.
                desk::save_layout(&self.app.st.desk.icons);
            }
            if let Some(drag) = self.display_drag.take() {
                // Dropping a screen rectangle is the moment its position becomes
                // the one Apply will use. Snapping happens here, not during the
                // drag, so the rectangle follows the pointer exactly and then
                // settles onto a neighbour's edge.
                let outputs = &self.app.st.display.outputs;
                let size = outputs.get(drag.index).map(|o| o.size()).unwrap_or((1920, 1080));
                let others: Vec<(i32, i32, u32, u32)> = outputs
                    .iter()
                    .enumerate()
                    .filter(|(i, o)| *i != drag.index && o.enabled)
                    .map(|(_, o)| o.rect())
                    .collect();
                let position = outputs
                    .get(drag.index)
                    .map(|o| o.position)
                    .unwrap_or((0, 0));
                let snapped = displays::snap_position(
                    position,
                    size,
                    &others,
                    (14.0 / drag.scale.max(0.02)) as i32,
                );
                if let Some(out) = self.app.st.display.outputs.get_mut(drag.index) {
                    out.position = snapped;
                }
                self.invalidate(Some(Surface::Settings));
            }
            self.drag = None;
            return;
        }
        let Some(surface) = self.pointer_focus else {
            return;
        };
        let Some(idx) = self.entry_index(surface) else {
            return;
        };
        let hits = self.surfaces[idx].hits.clone();
        let (x, y) = (self.pointer_pos.0 as f32, self.pointer_pos.1 as f32);
        let found = hits
            .iter()
            .rev()
            .find(|(rect, _)| crate::render::contains(*rect, x, y))
            .map(|(rect, action)| (*rect, action.clone()));

        // A right click opens the icon menu, or the desktop's own menu on the
        // empty wallpaper. There is no other right-click behaviour in the shell.
        if button == RIGHT {
            self.pointer_down = false;
            // Right-clicking an application in the launcher offers "Open" and
            // "Add to Desktop". It is the same catalogue and the same shortcut
            // installer as the desktop's own menu.
            if matches!(surface, Surface::Launcher) {
                match found {
                    Some((_, Action::Launch(index))) => {
                        self.dispatch(Action::LauncherMenu(index))
                    }
                    _ => self.dispatch(Action::LauncherMenuClose),
                }
                return;
            }
            if !matches!(surface, Surface::Desktop) {
                return;
            }
            match found {
                Some((_, Action::DeskIcon(index))) => self.dispatch(Action::DeskMenu(index)),
                _ => self.dispatch(Action::DeskMenuEmpty),
            }
            return;
        }
        if button != LEFT {
            return;
        }
        self.pointer_down = true;

        let Some((rect, action)) = found else {
            // A press on the empty part of the desktop finishes a rename: the
            // user has clearly gone somewhere else with the pointer.
            if self.app.st.desk.renaming.is_some() {
                self.dispatch(Action::DeskRenameCommit);
            }
            // A press on the empty part of a shell surface is "outside" as far
            // as the quick panel is concerned.
            if self.app.st.desk.menu.is_some() {
                self.dispatch(Action::DeskMenuClose);
            }
            if self.app.st.quick_open {
                self.dispatch(Action::QuickClose);
            }
            self.note(format!("press at {x},{y} hit nothing on {surface:?}"));
            return;
        };
        // Clicking the desktop, the bar or a window dismisses the quick panel.
        // The three controls that open it are exempt, because those toggle it.
        if self.app.st.quick_open
            && !matches!(surface, Surface::Quick)
            && !matches!(
                action,
                Action::QuickToggle | Action::WifiList | Action::BtList
            )
        {
            self.dispatch(Action::QuickClose);
        }
        self.note(format!("press at {x},{y} on {surface:?} -> {action:?} rect {rect:?}"));
        // A screen rectangle in Settings → Display: select it and remember where
        // the drag started. The tile's own width gives the diagram's scale, so
        // the same code works at any window size.
        if let Action::DisplayGrab(index) = action {
            if let Some(out) = self.app.st.display.outputs.get(index).cloned() {
                let (w, _) = out.size();
                self.display_drag = Some(DisplayDrag {
                    index,
                    start_pointer: (x as f64, y as f64),
                    start_position: out.position,
                    scale: (rect.width() / w.max(1) as f32).max(0.001),
                    moved: false,
                });
                self.dispatch(Action::DisplaySelect(index));
                return;
            }
        }
        // A press on the Settings titlebar asks the compositor to move the
        // window interactively. xdg_toplevel.move needs the seat and the
        // button-press serial; labwc then follows the pointer until release.
        if matches!(action, Action::WindowDrag) {
            if let Some(idx) = self.entry_index(Surface::Settings) {
                if let Role::Toplevel { toplevel, .. } = &self.surfaces[idx].role {
                    if let Some(seat) = self.seat.clone() {
                        // wayland-scanner renames the xdg_toplevel.move request
                        // because `move` is a Rust keyword.
                        toplevel._move(&seat, serial);
                        self.note("settings window: interactive move started".to_string());
                    }
                }
            }
            return;
        }
        // Sliders carry their own track rect, so the value is taken from the
        // click position and the drag continues from there.
        match action {
            Action::VolumeSet(_) => {
                if let Some(value) = fraction(rect, x) {
                    self.drag = Some((SliderKind::Volume, rect));
                    self.dispatch(Action::VolumeSet(value));
                }
            }
            Action::BrightnessSet(_) => {
                if let Some(value) = fraction(rect, x) {
                    self.drag = Some((SliderKind::Brightness, rect));
                    self.dispatch(Action::BrightnessSet(value));
                }
            }
            Action::LauncherScrollbar => {
                // Take hold of the thumb where the pointer touched it, or of its
                // middle when the press landed on the track, and move the grid
                // there at once. The rest of the drag is pointer motion (see
                // `on_pointer_motion`) and ends with the release.
                let (w, h) = self.launcher_size();
                let lay = ui::launcher::layout(w as f32, h as f32);
                let total = ui::launcher::rows_total(self.app.st.apps.len());
                let visible = ui::launcher::rows_visible(lay.grid);
                let first = self.app.st.launcher_scroll;
                if let Some((track, thumb)) = ui::launcher::scrollbar(lay.grid, total, visible, first) {
                    let grab = if y >= thumb.y() && y <= thumb.bottom() {
                        y - thumb.y()
                    } else {
                        thumb.height() / 2.0
                    };
                    self.launcher_drag = Some(ScrollDrag {
                        track,
                        thumb_h: thumb.height(),
                        grab,
                    });
                    self.app.st.launcher_scroll =
                        ui::launcher::row_at(track, thumb.height(), grab, y, total, visible);
                    // A press on the track jumps the list at once: it has to be
                    // painted, or the click looks like it did nothing.
                    self.invalidate(Some(Surface::Launcher));
                }
            }
            other => {
                let _ = serial;
                self.dispatch(other);
                // Apply the effect of the click before the next input event in
                // this batch is handled. Expanding a section changes the panel's
                // height, and a click that arrives in the same batch must be
                // matched against the expanded layout instead of the old one.
                self.sync_panels();
            }
        }
    }

    /// Ask for the plain arrow. Only ever applied to the shell's own surfaces
    /// (enter) or when the window that owned the pointer is gone, so a text
    /// field still gets its I-beam and a window edge still gets its resize
    /// arrow: those are shapes a client asks for while it is there.
    fn show_arrow_cursor(&mut self, serial: u32) {
        if serial == 0 {
            return;
        }
        let (Some(manager), Some(pointer)) = (self.cursor_shape.as_ref(), self.pointer.as_ref())
        else {
            return;
        };
        if self.cursor_device.is_none() {
            self.cursor_device = Some(manager.get_pointer(pointer, &self.qh, ()));
        }
        if let Some(device) = self.cursor_device.as_ref() {
            device.set_shape(serial, wp_cursor_shape_device_v1::Shape::Default);
        }
    }

    fn on_pointer_motion(&mut self, position: (f64, f64)) {
        self.pointer_pos = position;
        if let Some(drag) = self.display_drag {
            let dx = ((position.0 - drag.start_pointer.0) / drag.scale.max(0.001) as f64).round()
                as i32;
            let dy = ((position.1 - drag.start_pointer.1) / drag.scale.max(0.001) as f64).round()
                as i32;
            let next = (drag.start_position.0 + dx, drag.start_position.1 + dy);
            if let Some(out) = self.app.st.display.outputs.get_mut(drag.index) {
                if out.position != next {
                    out.position = next;
                    if let Some(active) = self.display_drag.as_mut() {
                        active.moved = true;
                    }
                    self.invalidate(Some(Surface::Settings));
                }
            }
            return;
        }
        // Dragging a desktop icon moves it to the nearest free cell; the icon
        // never leaves the visible grid, so it cannot be lost off-screen.
        if self.pointer_down {
            if let Some(press) = self.app.st.desk.press.clone() {
                let (mut col, mut row) = desk::cell_at(
                    position.0 as f32 - desk::CELL_W / 2.0,
                    position.1 as f32 - desk::CELL_H / 2.0,
                );
                row = row.clamp(0, desk::ROWS - 1);
                col = col.max(0);
                let current = self
                    .app
                    .st
                    .desk
                    .icons
                    .get(press.icon)
                    .map(|icon| (icon.col, icon.row));
                if current != Some((col, row)) {
                    if let Some((c, r)) =
                        desk::free_cell(&self.app.st.desk.icons, col, row, press.icon)
                    {
                        if let Some(icon) = self.app.st.desk.icons.get_mut(press.icon) {
                            icon.col = c;
                            icon.row = r;
                        }
                        self.invalidate(Some(Surface::Desktop));
                    }
                }
                return;
            }
        }
        // Dragging the launcher's scrollbar: the thumb follows the pointer and
        // the grid moves with it, in whole rows, until the button is released.
        if let Some(drag) = self.launcher_drag {
            let (w, h) = self.launcher_size();
            let lay = ui::launcher::layout(w as f32, h as f32);
            let total = ui::launcher::rows_total(self.app.st.apps.len());
            let visible = ui::launcher::rows_visible(lay.grid);
            let row = ui::launcher::row_at(
                drag.track,
                drag.thumb_h,
                drag.grab,
                position.1 as f32,
                total,
                visible,
            );
            if row != self.app.st.launcher_scroll {
                self.app.st.launcher_scroll = row;
                self.invalidate(Some(Surface::Launcher));
            }
            return;
        }
        if let Some((kind, rect)) = self.drag {
            if let Some(value) = fraction(rect, position.0 as f32) {
                match kind {
                    SliderKind::Volume => self.dispatch(Action::VolumeSet(value)),
                    SliderKind::Brightness => self.dispatch(Action::BrightnessSet(value)),
                }
            }
            return;
        }
        self.app.st.hover = Some((position.0 as f32, position.1 as f32));
        if let Some(surface) = self.pointer_focus {
            // The wallpaper has nothing to hover. Repainting a full-screen
            // surface for every motion event is pure CPU burn on the machines
            // this image targets, and it made open applications feel slow.
            if !matches!(surface, Surface::Desktop | Surface::DesktopOn(_)) {
                self.invalidate(Some(surface));
            }
        }
    }

    fn sync_toplevels(&mut self) {
        self.toplevels.retain(|entry| !entry.closed);
        self.refresh_workspaces();
        self.app.st.toplevels = self
            .toplevels
            .iter()
            .enumerate()
            .map(|(index, entry)| ui::Toplevel {
                handle: index,
                title: if entry.title.is_empty() {
                    entry.app_id.clone()
                } else {
                    entry.title.clone()
                },
                app_id: entry.app_id.clone(),
                active: entry.active,
            })
            .collect();
        self.redraw_bars();
    }

    /// Put the compositor's workspace state where the bar draws it.
    ///
    /// ext-workspace says which workspace is active but not which ones hold
    /// windows, so occupancy comes from the windows the shell already tracks: a
    /// window is filed under the workspace that was showing when it appeared or
    /// when it was last focused. Opening and closing are therefore exact.
    /// Moving a window with SendToDesktop is re-filed the next time it gets
    /// focus on its new workspace; until then its old box can still look
    /// occupied. That is the one thing this cannot see, and it is said in the
    /// manual rather than hidden behind a number that would be wrong.
    fn refresh_workspaces(&mut self) -> bool {
        self.workspaces_seen = self.workspaces.revision;
        let count = self.workspaces.count();
        let active = self.workspaces.active();
        let mut occupied = [false; ui::WORKSPACE_BOXES];
        for entry in &self.toplevels {
            if !entry.closed && entry.desk < occupied.len() {
                occupied[entry.desk] = true;
            }
        }
        let old = self.app.st.workspaces;
        if old.count == count && old.active == active && old.occupied == occupied {
            return false;
        }
        let mut next = ui::WorkspaceState {
            count,
            active,
            occupied,
            active_pos: old.active_pos,
        };
        let max = count.max(1).saturating_sub(1) as f32;
        let target = (active.min(count.saturating_sub(1))) as f32;
        if old.active != active || old.count != count {
            // Start the indicator slide from wherever the old oval was.
            self.ws_from = old.active_pos.clamp(0.0, max.max(old.active_pos));
            self.ws_to = target;
            self.ws_anim = Some(Instant::now());
        } else {
            next.active_pos = old.active_pos;
        }
        self.app.st.workspaces = next;
        true
    }

    /// Advance the workspace indicator slide. Runs while `ws_anim` is set; the
    /// bar is repainted on every step so the old oval shrinks and the new one
    /// widens while the group keeps its overall width.
    fn step_workspace_animation(&mut self, now: Instant) {
        let Some(start) = self.ws_anim else {
            return;
        };
        let elapsed = now.duration_since(start);
        let total = 160.0_f32;
        let t = (elapsed.as_secs_f32() * 1000.0 / total).clamp(0.0, 1.0);
        let eased = t * t * (3.0 - 2.0 * t);
        let pos = self.ws_from + (self.ws_to - self.ws_from) * eased;
        let pos = if t >= 1.0 { self.ws_to } else { pos };
        self.app.st.workspaces.active_pos = pos;
        if t >= 1.0 {
            self.ws_anim = None;
        }
        self.redraw_bars();
    }

    // -- event loop ------------------------------------------------------

    fn poll_ipc(&mut self) {
        let Some(listener) = &self.ipc else {
            return;
        };
        let Ok((mut stream, _)) = listener.accept() else {
            return;
        };
        let mut buffer = [0u8; 64];
        let n = stream.read(&mut buffer).unwrap_or(0);
        if n == 0 {
            return;
        }
        let command = String::from_utf8_lossy(&buffer[..n]).trim().to_string();
        // The confirmation is modal for the compositor's shortcuts too: while it
        // is open, Super+Space and friends must not open a panel on top of it.
        if self.app.st.confirm.is_some() && !matches!(command.as_str(), "power" | "quit") {
            return;
        }
        match command.as_str() {
            "launcher" => {
                if self.app.st.launcher_open {
                    self.dispatch(Action::LauncherClose);
                } else {
                    self.dispatch(Action::LauncherOpen);
                }
            }
            "quick" => self.dispatch(Action::QuickToggle),
            "settings" => self.dispatch(Action::WindowOpen(WindowKind::Settings)),
            // Open Settings straight on the Display page. Useful with three
            // screens and no obvious "which one is which".
            "display" => {
                self.app.st.settings.section = Section::Display;
                self.dispatch(Action::WindowOpen(WindowKind::Settings));
                self.spawn_displays();
            }
            // Open Settings straight on the wallpaper and clock page. Used by
            // the file manager's "Set as Desktop Wallpaper" application when
            // it is started without a picture.
            "appearance" => {
                self.app.st.settings.section = Section::Appearance;
                self.dispatch(Action::WindowOpen(WindowKind::Settings));
                self.app.reload_wallpapers();
            }
            // Put a large number on every screen for a few seconds.
            "identify" => self.dispatch(Action::DisplayIdentify),
            "lock" => self.dispatch(Action::Lock),
            // The machine's own power key (labwc keybind): the dialog answers
            // this, not logind, so a short press can never lose open work.
            "power" => self.dispatch(Action::Power(system::PowerAction::ShutDown)),
            "quit" => self.dispatch(Action::Quit),
            other => eprintln!("refurb-shell: unknown command {other:?}"),
        }
    }

    fn pump(&mut self) {
        self.poll_ipc();
        while let Ok(msg) = self.rx.try_recv() {
            self.on_msg(msg);
        }
        // The workspace boxes repaint when the compositor's state really
        // changed. Two integers are compared when nothing happened.
        if self.workspaces.revision != self.workspaces_seen && self.refresh_workspaces() {
            self.redraw_bars();
        }
        self.step_workspace_animation(Instant::now());
        // A grab that outlives its reason is a dead keyboard: if nothing is
        // being renamed, the desktop must not be holding keyboard interactivity
        // for a moment longer than the state that justified it.
        if self.app.st.desk.renaming.is_none() {
            self.set_desk_keyboard(DeskKeys::Off);
        }
        let now = Instant::now();
        if now.duration_since(self.last_tick) >= Duration::from_secs(1) {
            self.last_tick = now;
            let previous = self.app.st.clock.clone();
            self.app.tick();
            if self.app.st.clock != previous {
                self.redraw_bars();
            }
            // Monitors can appear or disappear at any time. Registry events are
            // the primary signal, but on the r8 test image a second GPU's output
            // never produced one, so the list is also reconciled against the
            // registry snapshot once a second. Comparing a handful of globals
            // costs nothing when nothing changed.
            self.reconcile_outputs();

            // A display change that has not been confirmed inside fifteen
            // seconds goes back to the arrangement that worked. This is the
            // safety net for a resolution the monitor cannot show.
            if let Some(pending) = self.app.st.display.pending.clone() {
                if Instant::now() >= pending.deadline {
                    self.app.st.display.pending = None;
                    self.app.st.display.note = vec![
                        "No confirmation: the previous display arrangement is back.".to_string(),
                    ];
                    let baseline = self.app.st.display.baseline.clone();
                    if !baseline.is_empty() {
                        self.display_apply(baseline, false);
                    }
                } else {
                    // The countdown itself is on screen, so it has to be redrawn
                    // once a second while it runs.
                    if self.entry_index(Surface::Settings).is_some() {
                        self.invalidate(Some(Surface::Settings));
                    }
                }
            }
            if let Some(until) = self.app.st.display.identify_until {
                if Instant::now() >= until {
                    self.app.st.display.identify_until = None;
                    self.invalidate(None);
                }
            }

            // A surface that has never had a buffer stays blank for as long as
            // nothing else repaints it, and a blank launcher still takes the
            // keyboard. Retry those once a second: it costs nothing when every
            // surface has a frame, and it heals as soon as memory is available.
            let blank: Vec<Surface> = self
                .surfaces
                .iter()
                .filter(|entry| entry.configured && entry.buffers.iter().all(|b| b.is_none()))
                .map(|entry| entry.id)
                .collect();
            for id in blank {
                if self.redraw(id) {
                    self.note(format!("first frame for {id:?} on a retry"));
                }
            }
        }
        // `refresh` compares a cheap directory signature and rescans only when
        // a file was added, changed or removed.
        if desk::refresh(&mut self.app.st.desk, false) {
            self.invalidate(Some(Surface::Desktop));
        }
        if self.app.st.desk.expire_notice() {
            self.invalidate(Some(Surface::Desktop));
        }
        if now.duration_since(self.last_dictation) >= Duration::from_millis(900) {
            self.last_dictation = now;
            let state = dictation_state();
            if state != self.dictation {
                self.dictation = state.clone();
                self.app.st.dictation = state;
                self.redraw_bars();
            }
        }
        if now.duration_since(self.last_status) >= Duration::from_secs(30) {
            self.last_status = now;
            self.spawn_status_refresh();
        }
    }

    fn poll_timeout(&self) -> c_int {
        let now = Instant::now();
        let mut wait = Duration::from_secs(1);
        if self.ws_anim.is_some() {
            // Keep the indicator slide moving at frame rate.
            wait = wait.min(Duration::from_millis(14));
        }
        if !self.dirty.is_empty() {
            // A frame is owed: wake up when the frame interval has elapsed.
            let due = self.last_paint + Duration::from_millis(14);
            wait = wait.min(due.saturating_duration_since(now));
        }
        wait.as_millis().min(1000) as c_int
    }

    fn loop_forever(&mut self, queue: &mut EventQueue<Session>) -> Result<(), String> {
        let raw = self.conn_fd();
        loop {
            self.pump();
            self.flush_dirty();
            if self.exit {
                break;
            }
            queue
                .flush()
                .map_err(|e| format!("lost connection to the compositor: {e}"))?;
            if let Some(guard) = queue.prepare_read() {
                let ipc_fd = self
                    .ipc
                    .as_ref()
                    .map(|listener| listener.as_raw_fd())
                    .unwrap_or(-1);
                let mut fds = [
                    PollFd {
                        fd: raw,
                        events: POLLIN,
                        revents: 0,
                    },
                    PollFd {
                        fd: ipc_fd,
                        events: POLLIN,
                        revents: 0,
                    },
                ];
                let timeout = self.poll_timeout();
                let ready = unsafe { poll(fds.as_mut_ptr(), 2, timeout) };
                if ready > 0 && fds[0].revents & POLLIN != 0 {
                    let _ = guard.read();
                }
            }
            queue
                .dispatch_pending(self)
                .map_err(|e| format!("dispatch: {e}"))?;
        }
        Ok(())
    }

    fn conn_fd(&self) -> c_int {
        // The Wayland socket; kept as a raw descriptor for poll(2).
        self.conn.backend().poll_fd().as_raw_fd()
    }
}

/// Record a panic where the session log can see it. The supervisor already
/// captures stderr; without this a crash inside the shell only looked like
/// "the desktop disappeared and came back".
fn install_panic_log() {
    std::panic::set_hook(Box::new(|info| {
        let backtrace = std::backtrace::Backtrace::force_capture();
        eprintln!("refurb-shell: panic: {info}\n{backtrace}");
    }));
}

/// Hardware controls run on their own threads, one value at a time.
///
/// A slider drag produces a position for every pointer motion event. Applying
/// each one launched a process, so the writes raced, arrived out of order and
/// the sink often ended on an older value than the one under the pointer. The
/// workers below keep only the newest requested value, so the UI stays
/// instant and the hardware ends exactly where the user let go.
fn start_control_workers(tx: &Sender<Msg>) -> (Sender<f32>, Sender<f32>) {
    let (volume_tx, volume_rx) = mpsc::channel::<f32>();
    let volume_msgs = tx.clone();
    std::thread::spawn(move || {
        while let Ok(mut level) = volume_rx.recv() {
            while let Ok(newer) = volume_rx.try_recv() {
                level = newer;
            }
            let ok = std::panic::catch_unwind(|| system::set_volume(level)).unwrap_or(false);
            let applied = if ok {
                Ok(system::volume())
            } else {
                Err("the audio sink refused the new volume".to_string())
            };
            let _ = volume_msgs.send(Msg::VolumeApplied(applied));
        }
    });

    let (brightness_tx, brightness_rx) = mpsc::channel::<f32>();
    let brightness_msgs = tx.clone();
    std::thread::spawn(move || {
        while let Ok(mut level) = brightness_rx.recv() {
            while let Ok(newer) = brightness_rx.try_recv() {
                level = newer;
            }
            let result = std::panic::catch_unwind(|| system::set_brightness(level))
                .unwrap_or_else(|_| Err("the brightness change failed".to_string()));
            let _ = brightness_msgs.send(Msg::BrightnessApplied(result));
        }
    });

    (volume_tx, brightness_tx)
}

fn surface_for(kind: WindowKind) -> Surface {
    match kind {
        WindowKind::Settings => Surface::Settings,
    }
}

/// What the Alt+Z dictation helper says it is doing. The helper writes one
/// line and removes the file when it exits; an error is shown for six seconds
/// so a missing microphone is visible without becoming a permanent badge.
fn dictation_state() -> Option<String> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let path = dir.join("refurb-dictate.state");
    let meta = std::fs::metadata(&path).ok()?;
    let text = std::fs::read_to_string(&path).ok()?.trim().to_string();
    if text.is_empty() {
        return None;
    }
    if text.starts_with("error") {
        let stale = meta
            .modified()
            .ok()
            .and_then(|when| when.elapsed().ok())
            .map(|age| age.as_secs() > 6)
            .unwrap_or(false);
        if stale {
            return None;
        }
    }
    Some(text)
}

fn fraction(rect: Rect, x: f32) -> Option<f32> {
    if rect.width() <= 1.0 {
        return None;
    }
    Some(((x - rect.x()) / rect.width()).clamp(0.0, 1.0))
}

fn url_encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.as_bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*byte as char)
            }
            b' ' => out.push('+'),
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

// ---------------------------------------------------------------------------
// IPC: a single socket in XDG_RUNTIME_DIR lets the compositor's keybindings
// (and `refurb-shell --send`) drive the same actions as the interface.
// ---------------------------------------------------------------------------

/// Watch the wallpaper configuration file. The file manager's action and this
/// shell both write it, so whichever route the user takes, every screen repaints
/// without polling anything.
fn spawn_wallpaper_watch(notify: impl Fn() + Send + 'static) {
    std::thread::spawn(move || {
        let Ok(mut inotify) = inotify::Inotify::init() else {
            return;
        };
        let Some(path) = wallpaper::config_file() else {
            return;
        };
        let Some(dir) = path.parent() else {
            return;
        };
        let _ = std::fs::create_dir_all(dir);
        if inotify
            .watches()
            .add(
                dir,
                inotify::WatchMask::CREATE
                    | inotify::WatchMask::CLOSE_WRITE
                    | inotify::WatchMask::MOVED_TO,
            )
            .is_err()
        {
            return;
        }
        let mut buffer = [0u8; 2048];
        loop {
            match inotify.read_events_blocking(&mut buffer) {
                Ok(mut events) => {
                    let touched = events.any(|event| {
                        event
                            .name
                            .as_ref()
                            .map(|name| name.to_string_lossy() == "wallpaper")
                            .unwrap_or(false)
                    });
                    if touched {
                        notify();
                    }
                }
                Err(_) => return,
            }
        }
    });
}

fn ipc_path() -> PathBuf {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    dir.join("refurb-shell.sock")
}

fn start_ipc() -> Option<UnixListener> {
    let path = ipc_path();
    let _ = std::fs::remove_file(&path);
    let listener = UnixListener::bind(&path).ok()?;
    listener.set_nonblocking(true).ok()?;
    // Only the session user may talk to the shell.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    Some(listener)
}

/// Send a command to a running shell. Used by labwc keybindings.
pub fn send_command(command: &str) -> Result<(), String> {
    let path = ipc_path();
    let mut stream = UnixStream::connect(&path)
        .map_err(|e| format!("cannot reach the running shell ({e})"))?;
    stream
        .write_all(command.as_bytes())
        .map_err(|e| format!("cannot send command: {e}"))?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Dispatch implementations
// ---------------------------------------------------------------------------

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Session {
    fn event(
        session: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        // Monitors can be plugged in or unplugged while the desktop is running.
        // The shell used to bind every screen once at startup and ignore these
        // events, so a second monitor attached later stayed black and the bar
        // never appeared on it. Both directions rebuild the per-screen surfaces
        // from the registry's current output list.
        match event {
            wl_registry::Event::Global {
                name,
                interface,
                version,
            } => {
                if interface != "wl_output" {
                    return;
                }
                if session.output_globals.iter().any(|(n, _)| *n == name) {
                    return;
                }
                let output =
                    registry.bind::<wl_output::WlOutput, _, _>(name, version.min(4), qh, ());
                session.output_globals.push((name, output.clone()));
                session.outputs.push(output);
                session.note(format!(
                    "screen connected (global {name}); {} screen(s)",
                    session.outputs.len()
                ));
                session.rebuild_screens();
                // A screen that just arrived gets its saved arrangement back,
                // or a sensible default next to the existing ones.
                session.spawn_display_restore();
                session.spawn_displays();
            }
            wl_registry::Event::GlobalRemove { name } => {
                let Some(pos) = session.output_globals.iter().position(|(n, _)| *n == name) else {
                    return;
                };
                session.output_globals.remove(pos);
                if pos < session.outputs.len() {
                    session.outputs.remove(pos);
                }
                session.note(format!(
                    "screen disconnected (global {name}); {} screen(s)",
                    session.outputs.len()
                ));
                session.rebuild_screens();
                session.spawn_displays();
            }
            _ => {}
        }
    }
}

delegate_noop!(Session: ignore wl_compositor::WlCompositor);
delegate_noop!(Session: ignore wp_cursor_shape_manager_v1::WpCursorShapeManagerV1);
delegate_noop!(Session: ignore wp_cursor_shape_device_v1::WpCursorShapeDeviceV1);
delegate_noop!(Session: ignore wl_shm::WlShm);
delegate_noop!(Session: ignore wl_shm_pool::WlShmPool);

impl Dispatch<wl_output::WlOutput, ()> for Session {
    fn event(
        session: &mut Self,
        output: &wl_output::WlOutput,
        event: wl_output::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // wl_output version 4 carries the connector name. Matching it to the
        // name `wlr-randr` prints is what lets "main display" mean the screen
        // the user pointed at rather than whichever came first.
        match event {
            wl_output::Event::Name { name } => {
                let id = output.id().protocol_id();
                if session.output_names.get(&id) != Some(&name) {
                    session.output_names.insert(id, name);
                    if session.primary_index() != session.app.st.display.primary {
                        session.rebuild_screens();
                    }
                }
            }
            // A resolution change leaves the frame drawn for the previous size.
            // Repainting every surface is enough: the wallpaper reads its size
            // from the pixmap it is about to fill, and layer surfaces get the
            // new size from their configure. Recreating the surfaces here was
            // tried and removed - it churned layer surfaces while windows were
            // open, which is not worth the flicker for a rare event.
            wl_output::Event::Mode {
                flags,
                width,
                height,
                ..
            } => {
                if let wayland_client::WEnum::Value(flags) = flags {
                    if flags.contains(wl_output::Mode::Current) {
                        let id = output.id().protocol_id();
                        session
                            .output_sizes
                            .insert(id, (width.max(1) as u32, height.max(1) as u32));
                        session.invalidate(None);
                    }
                }
            }
            wl_output::Event::Geometry { .. } | wl_output::Event::Scale { .. } => {
                session.invalidate(None);
            }
            _ => {}
        }
    }
}
delegate_noop!(Session: ignore zwlr_layer_shell_v1::ZwlrLayerShellV1);

impl Dispatch<wl_buffer::WlBuffer, Arc<AtomicBool>> for Session {
    fn event(
        _: &mut Self,
        _: &wl_buffer::WlBuffer,
        event: wl_buffer::Event,
        data: &Arc<AtomicBool>,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_buffer::Event::Release = event {
            data.store(false, Ordering::Relaxed);
        }
    }
}

impl Dispatch<wl_surface::WlSurface, Surface> for Session {
    fn event(
        _: &mut Self,
        _: &wl_surface::WlSurface,
        _: wl_surface::Event,
        _: &Surface,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<xdg_wm_base::XdgWmBase, ()> for Session {
    fn event(
        _: &mut Self,
        proxy: &xdg_wm_base::XdgWmBase,
        event: xdg_wm_base::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_wm_base::Event::Ping { serial } = event {
            proxy.pong(serial);
        }
    }
}

impl Dispatch<xdg_surface::XdgSurface, Surface> for Session {
    fn event(
        session: &mut Self,
        proxy: &xdg_surface::XdgSurface,
        event: xdg_surface::Event,
        id: &Surface,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial } = event {
            proxy.ack_configure(serial);
            if let Some(index) = session.entry_index(*id) {
                session.surfaces[index].configured = true;
            }
            session.redraw(*id);
        }
    }
}

impl Dispatch<xdg_toplevel::XdgToplevel, Surface> for Session {
    fn event(
        session: &mut Self,
        _: &xdg_toplevel::XdgToplevel,
        event: xdg_toplevel::Event,
        id: &Surface,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            xdg_toplevel::Event::Configure { width, height, .. } => {
                if let Some(index) = session.entry_index(*id) {
                    if width > 0 && height > 0 {
                        session.surfaces[index].width = width as u32;
                        session.surfaces[index].height = height as u32;
                    }
                }
            }
            xdg_toplevel::Event::Close => {
                session.app.st.window = None;
                session.sync_panels();
                session.redraw_visible();
            }
            _ => {}
        }
    }
}

impl Dispatch<zwlr_layer_surface_v1::ZwlrLayerSurfaceV1, Surface> for Session {
    fn event(
        session: &mut Self,
        proxy: &zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
        event: zwlr_layer_surface_v1::Event,
        id: &Surface,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwlr_layer_surface_v1::Event::Configure {
                serial,
                width,
                height,
            } => {
                proxy.ack_configure(serial);
                if let Some(index) = session.entry_index(*id) {
                    if width > 0 {
                        session.surfaces[index].width = width;
                    }
                    if height > 0 {
                        session.surfaces[index].height = height;
                    }
                    session.surfaces[index].configured = true;
                }
                // A new size needs a new buffer, and the two cached buffers
                // may still be in flight. Queue it as well so a busy frame is
                // retried rather than frozen at the previous resolution.
                session.invalidate(Some(*id));
                session.redraw(*id);
            }
            zwlr_layer_surface_v1::Event::Closed => {
                session.close_surface(*id);
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for Session {
    fn event(
        session: &mut Self,
        seat: &wl_seat::WlSeat,
        event: wl_seat::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_seat::Event::Capabilities { capabilities } = event {
            let WEnum::Value(capabilities) = capabilities else {
                return;
            };
            // Create input objects only for advertised capabilities, and
            // release them when a capability disappears (an undocked laptop
            // loses its keyboard; a touch-only device never has one). Creating
            // them eagerly is a protocol error, so is keeping them alive after
            // the capability is gone.
            if capabilities.contains(wl_seat::Capability::Keyboard) {
                if session.keyboard.is_none() {
                    session.keyboard = Some(seat.get_keyboard(qh, ()));
                }
            } else if let Some(keyboard) = session.keyboard.take() {
                if keyboard.version() >= 3 {
                    keyboard.release();
                }
            }
            if capabilities.contains(wl_seat::Capability::Pointer) {
                if session.pointer.is_none() {
                    session.pointer = Some(seat.get_pointer(qh, ()));
                }
            } else if let Some(pointer) = session.pointer.take() {
                if pointer.version() >= 3 {
                    pointer.release();
                }
            }
        }
    }
}

impl Dispatch<wl_keyboard::WlKeyboard, ()> for Session {
    fn event(
        session: &mut Self,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_keyboard::Event::Keymap { format, fd, size } => {
                if matches!(format, WEnum::Value(wl_keyboard::KeymapFormat::XkbV1)) {
                    use std::io::Read;
                    let mut file = std::fs::File::from(fd);
                    // Read the descriptor to its end instead of trusting the
                    // announced size. A short read used to leave an empty
                    // string, libxkbcommon then failed to parse it and every
                    // machine silently got the built-in US layout - which is
                    // invisible on a US image and wrong on any other layout.
                    let mut raw = Vec::new();
                    let _ = file.read_to_end(&mut raw);
                    if size > 0 && raw.len() > size as usize {
                        raw.truncate(size as usize);
                    }
                    if !raw.is_empty() {
                        let text = String::from_utf8_lossy(&raw);
                        let text = match text.find('\0') {
                            Some(end) => &text[..end],
                            None => &text[..],
                        };
                        session.keymap = Keymap::from_keymap_string(text);
                    }
                    if !session.keymap.uses_xkb() {
                        eprintln!(
                            "refurb-shell: could not load the compositor keymap ({} bytes, {} announced); using the built-in US layout",
                            raw.len(),
                            size
                        );
                    }
                }
            }
            wl_keyboard::Event::Modifiers {
                mods_depressed,
                mods_latched,
                mods_locked,
                group,
                ..
            } => {
                session.modifiers = Modifiers {
                    depressed: mods_depressed,
                    latched: mods_latched,
                    locked: mods_locked,
                    group,
                };
                session.keymap.update_modifiers(&session.modifiers);
            }
            wl_keyboard::Event::Leave { .. } => {
                // The keyboard moved to a window, so a rename on the desktop is
                // over. Leaving the field open would keep a text box on the
                // wallpaper that swallows every keystroke meant for the window
                // in front of it - the exact bug the owner hit in Brave and in
                // the file manager's rename dialog.
                if session.app.st.desk.renaming.is_some() {
                    session.dispatch(Action::DeskRenameCommit);
                    if session.app.st.desk.renaming.is_some() {
                        // An invalid name (or a file that vanished) must not
                        // keep the desktop's keyboard interactivity alive.
                        session.app.st.desk.renaming = None;
                        session.sync_panels();
                    }
                }
            }
            wl_keyboard::Event::Key { key, state, .. } => {
                if matches!(state, WEnum::Value(wl_keyboard::KeyState::Pressed)) {
                    let shift = session.modifiers.shift();
                    if let Some(translated) = session.keymap.translate(key, shift) {
                        session.on_key(translated);
                    }
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_pointer::WlPointer, ()> for Session {
    fn event(
        session: &mut Self,
        _: &wl_pointer::WlPointer,
        event: wl_pointer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_pointer::Event::Enter {
                serial,
                surface,
                surface_x,
                surface_y,
                ..
            } => {
                session.pointer_serial = serial;
                // Entering the shell's own surfaces is the moment to put the
                // arrow back: whatever shape the window we left had asked for
                // ends here.
                session.show_arrow_cursor(serial);
                session.pointer_focus = surface.data::<Surface>().copied();
                session.on_pointer_motion((surface_x, surface_y));
            }
            wl_pointer::Event::Leave { .. } => {
                session.pointer_focus = None;
                session.app.st.hover = None;
                // A drag that ends with the pointer outside the surface used to
                // leave the shell thinking it was still dragging, and the next
                // poll then fought the slider.
                session.drag = None;
                session.launcher_drag = None;
                session.redraw_visible();
            }
            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => session.on_pointer_motion((surface_x, surface_y)),
            wl_pointer::Event::Button {
                serial,
                button,
                state,
                ..
            } if button == 0x110 || button == 0x111 => {
                session.pointer_serial = serial;
                // (The click serial is the freshest one for a later set_shape.)
                let _ = serial;
                // BTN_LEFT and BTN_RIGHT. The right button is only used for the
                // desktop's context menu.
                let pressed = matches!(state, WEnum::Value(wl_pointer::ButtonState::Pressed));
                session.on_pointer_button(pressed, button, serial);
            }
            wl_pointer::Event::Axis { axis, value, .. } => {
                if matches!(axis, WEnum::Value(wl_pointer::Axis::VerticalScroll)) && value != 0.0 {
                    // The launcher's All Applications grid is the one surface
                    // with more content than screen; the other panels fit, so
                    // a wheel over them does nothing.
                    if session.app.st.launcher_open
                        && session.app.st.query.is_empty()
                        && !session.app.st.picking
                    {
                        // One notch is one row. Compositors disagree about the
                        // magnitude of a notch, not its sign.
                        let rows = if value > 0.0 { 1 } else { -1 };
                        session.dispatch(Action::LauncherScroll(rows));
                    }
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<zwlr_foreign_toplevel_manager_v1::ZwlrForeignToplevelManagerV1, ()> for Session {
    fn event(
        session: &mut Self,
        _: &zwlr_foreign_toplevel_manager_v1::ZwlrForeignToplevelManagerV1,
        event: zwlr_foreign_toplevel_manager_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zwlr_foreign_toplevel_manager_v1::Event::Toplevel { toplevel } = event {
            // A window is opened on the workspace that is showing; that is the
            // only honest guess (and the right one) for which box it fills.
            let desk = session.workspaces.active();
            session.toplevels.push(TlEntry {
                handle: toplevel,
                title: String::new(),
                app_id: String::new(),
                active: false,
                closed: false,
                desk,
            });
        }
    }

    wayland_client::event_created_child!(Session, zwlr_foreign_toplevel_manager_v1::ZwlrForeignToplevelManagerV1, [
        zwlr_foreign_toplevel_manager_v1::EVT_TOPLEVEL_OPCODE => (zwlr_foreign_toplevel_handle_v1::ZwlrForeignToplevelHandleV1, ())
    ]);
}

impl Dispatch<zwlr_foreign_toplevel_handle_v1::ZwlrForeignToplevelHandleV1, ()> for Session {
    fn event(
        session: &mut Self,
        proxy: &zwlr_foreign_toplevel_handle_v1::ZwlrForeignToplevelHandleV1,
        event: zwlr_foreign_toplevel_handle_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let id = proxy.id().protocol_id();
        let mut sync = false;
        let mut closed = false;
        let desk_now = session.workspaces.active();
        {
            let Some(entry) = session
                .toplevels
                .iter_mut()
                .find(|entry| entry.handle.id().protocol_id() == id)
            else {
                return;
            };
            match event {
                zwlr_foreign_toplevel_handle_v1::Event::Title { title } => entry.title = title,
                zwlr_foreign_toplevel_handle_v1::Event::AppId { app_id } => entry.app_id = app_id,
                zwlr_foreign_toplevel_handle_v1::Event::State { state } => {
                    let active = state.contains(&2u8);
                    // Focus only ever lands on a window of the workspace that
                    // is showing, so this is also the moment a window moved
                    // with SendToDesktop finds its new box.
                    if active && !entry.active {
                        entry.desk = desk_now;
                    }
                    entry.active = active;
                }
                zwlr_foreign_toplevel_handle_v1::Event::Closed => {
                    entry.closed = true;
                    closed = true;
                    // A closed window is removed from the taskbar immediately.
                    // Waiting for a later `Done` left the entry of a destroyed
                    // window in the bar until something else happened.
                    sync = true;
                }
                zwlr_foreign_toplevel_handle_v1::Event::Done => sync = true,
                _ => {}
            }
        }
        if sync {
            session.sync_toplevels();
        }
        // The moment a store window closes is the moment its install finished.
        // Rescan here as well as in the watcher, so a changed catalogue still
        // reaches the launcher on a filesystem that reports no inotify events.
        if closed {
            // The window under the pointer is gone; without this the shape it
            // asked for last (an I-beam, a resize arrow) stayed on screen.
            let serial = session.pointer_serial;
            session.show_arrow_cursor(serial);
            session.app.reload_apps();
            for entry in &session.surfaces {
                if !session.dirty.contains(&entry.id) {
                    session.dirty.push(entry.id);
                }
            }
        }
    }
}
