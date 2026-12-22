//! Settings: a single window with a section rail, in the shape Windows users
//! expect. Everything here is either a `/sys` read or an explicit user action.

use tiny_skia::{Color, Rect};

use crate::drivers;
use crate::prefs;
use crate::system::PowerAction;
use crate::text::{MEDIUM, REGULAR, SEMIBOLD};
use crate::wallpaper;
use crate::{icons, render, theme};

use super::widgets::{self, Ctx};
use super::{Action, GamingUi, Section, Tool, WindowKind};

pub fn draw(cx: &mut Ctx, w: f32, h: f32) {
    let drag = widgets::titlebar(cx, w, "Settings", icons::Glyph::Gear);
    // A press on the titlebar asks the compositor for an interactive move of
    // this window. The shell draws its own header (server decorations are off
    // for refurb-settings), so this is the only place a window move can start.
    cx.hit(drag, Action::WindowDrag);
    let close = render::rect(w - 38.0, 8.0, 26.0, 26.0);
    widgets::icon_button(cx, close, icons::Glyph::Close, Action::WindowClose(WindowKind::Settings), false);

    let rail = render::rect(20.0, 58.0, 168.0, h - 78.0);
    let pane = render::rect(rail.right() + 14.0, 58.0, w - rail.right() - 34.0, h - 78.0);
    render::round(cx.pm, rail, theme::RADIUS_SM, theme::well());
    render::round_stroke(cx.pm, rail, theme::RADIUS_SM, theme::line(), 1.0);
    render::round(cx.pm, pane, theme::RADIUS_SM, theme::card());
    render::round_stroke(cx.pm, pane, theme::RADIUS_SM, theme::line(), 1.0);

    let mut y = rail.y() + 8.0;
    for section in Section::ALL {
        let r = render::rect(rail.x() + 6.0, y, rail.width() - 12.0, 34.0);
        let active = cx.st.settings.section == section;
        let hot = cx.hot(r) || active;
        if hot {
            render::round(
                cx.pm,
                r,
                theme::RADIUS_SM,
                if active { theme::card() } else { theme::line_soft() },
            );
        }
        icons::draw(
            cx.pm,
            section.glyph(),
            render::rect(r.x() + 9.0, r.y() + 9.0, 16.0, 16.0),
            if active { theme::accent_deep() } else { theme::ink_soft() },
            1.9,
        );
        cx.t(
            r.x() + 32.0,
            r.y(),
            r.height(),
            section.label(),
            theme::T_BODY,
            if active { MEDIUM } else { REGULAR },
            if active { theme::ink() } else { theme::ink_soft() },
        );
        cx.hit(r, Action::Section(section));
        y += 36.0;
    }
    cx.t(
        rail.x() + 12.0,
        rail.bottom() - 30.0,
        20.0,
        "Reawakening OS",
        theme::T_SMALL - 1.0,
        REGULAR,
        theme::ink_faint(),
    );
    cx.t(
        rail.x() + 12.0,
        rail.bottom() - 16.0,
        14.0,
        &format!("shell {}", cx.st.version),
        theme::T_SMALL - 2.0,
        REGULAR,
        theme::ink_faint(),
    );

    match cx.st.settings.section {
        Section::Updates => updates(cx, pane),
        Section::Drivers => drivers(cx, pane),
        Section::Gaming => gaming(cx, pane),
        Section::SignIn => signin(cx, pane),
        Section::Remote => remote(cx, pane),
        Section::Display => display(cx, pane),
        Section::Appearance => appearance(cx, pane),
        Section::Keyboard => keyboard(cx, pane),
        Section::Sound => sound(cx, pane),
        Section::Power => power(cx, pane),
        Section::About => about(cx, pane),
    }
}

pub(crate) fn heading(cx: &mut Ctx, pane: Rect, title: &str, subtitle: &str) -> f32 {
    cx.t(pane.x() + 20.0, pane.y() + 18.0, 26.0, title, theme::T_HEAD, SEMIBOLD, theme::ink());
    cx.t(
        pane.x() + 20.0,
        pane.y() + 44.0,
        theme::T_SMALL * 1.6,
        subtitle,
        theme::T_SMALL,
        REGULAR,
        theme::ink_soft(),
    );
    pane.y() + 74.0
}

pub(crate) fn paragraph(cx: &mut Ctx, pane: Rect, y: &mut f32, text: &str) {
    let max = pane.width() - 40.0;
    let mut line = String::new();
    for word in text.split_whitespace() {
        let candidate = if line.is_empty() {
            word.to_string()
        } else {
            format!("{line} {word}")
        };
        if cx.measure(&candidate, theme::T_BODY, REGULAR) > max && !line.is_empty() {
            cx.t(pane.x() + 20.0, *y, 18.0, &line, theme::T_BODY, REGULAR, theme::ink_soft());
            *y += 19.0;
            line = word.to_string();
        } else {
            line = candidate;
        }
    }
    if !line.is_empty() {
        cx.t(pane.x() + 20.0, *y, 18.0, &line, theme::T_BODY, REGULAR, theme::ink_soft());
        *y += 19.0;
    }
}

fn updates(cx: &mut Ctx, pane: Rect) {
    let st = cx.st;
    let mut y = heading(
        cx,
        pane,
        "Updates",
        "Updates are checked when you ask, never in the background.",
    );
    paragraph(
        cx,
        pane,
        &mut y,
        "Debian security patches install on their own, once a day while the \
         computer is awake: only security, never feature upgrades, and nothing \
         ever restarts the computer. The buttons below are still the full \
         updater for everything else.",
    );
    y += 8.0;

    let (upgrades, security) = (st.status.updates, st.status.updates_security);
    if upgrades > 0 {
        let text = format!(
            "{upgrades} update{} available ({security} security)",
            if upgrades == 1 { "" } else { "s" }
        );
        cx.t(pane.x() + 20.0, y, 20.0, &text, theme::T_BODY, MEDIUM, theme::clay());
        y += 22.0;
        if st.status.updates_kept > 0 {
            let text = format!(
                "{} more need{} a new package and cannot be installed here.",
                st.status.updates_kept,
                if st.status.updates_kept == 1 { "s" } else { "" }
            );
            cx.t(
                pane.x() + 20.0,
                y,
                16.0,
                &text,
                theme::T_SMALL,
                REGULAR,
                theme::ink_soft(),
            );
            y += 18.0;
        }
    } else {
        cx.t(
            pane.x() + 20.0,
            y,
            20.0,
            "No known updates. Run a check to be certain.",
            theme::T_BODY,
            REGULAR,
            theme::ink_soft(),
        );
    }
    y += 30.0;

    widgets::button(
        cx,
        render::rect(pane.x() + 20.0, y, 172.0, 34.0),
        "Check for updates",
        widgets::Style::Secondary,
        Action::UpdateCheck,
    );
    widgets::button(
        cx,
        render::rect(pane.x() + 200.0, y, 172.0, 34.0),
        "Install updates",
        widgets::Style::Primary,
        Action::UpdateInstall,
    );
    y += 48.0;

    // ---- automatic security updates --------------------------------------
    widgets::divider(cx, pane.x() + 20.0, y, pane.width() - 40.0);
    y += 12.0;
    let auto = st.status.security_auto;
    widgets::section_label(cx, pane.x() + 20.0, y, "Automatic security updates");
    y += 18.0;
    widgets::button(
        cx,
        render::rect(pane.x() + 20.0, y, 262.0, 32.0),
        if auto {
            "On · security patches install"
        } else {
            "Off · security patches wait"
        },
        if auto {
            widgets::Style::Primary
        } else {
            widgets::Style::Secondary
        },
        Action::SecurityAutoToggle,
    );
    y += 40.0;
    paragraph(
        cx,
        pane,
        &mut y,
        "unattended-upgrades runs from Debian's own apt-daily timer: no resident \
         process, no wake-up from sleep, and its lock means it never fights an \
         install you started. Only the security archive is enabled, so ordinary \
         feature upgrades still wait for you. Nothing reboots on its own.",
    );
    if st.status.reboot_required {
        y += 6.0;
        cx.t(
            pane.x() + 20.0,
            y,
            20.0,
            "Restart recommended: an installed update needs a fresh boot to finish.",
            theme::T_SMALL,
            MEDIUM,
            theme::clay(),
        );
        y += 24.0;
    }
    y += 6.0;

    if !st.updates_note.is_empty() {
        let log = render::rect(pane.x() + 20.0, y, pane.width() - 40.0, pane.bottom() - y - 20.0);
        render::round(cx.pm, log, theme::RADIUS_SM, theme::well());
        let visible = ((log.height() - 16.0) / 15.0).floor().max(1.0) as usize;
        let start = st.updates_note.len().saturating_sub(visible);
        for (i, line) in st.updates_note[start..].iter().enumerate() {
            let text = cx.ellip(line, theme::T_SMALL - 1.0, REGULAR, log.width() - 20.0);
            cx.t(
                log.x() + 10.0,
                log.y() + 8.0 + i as f32 * 15.0,
                15.0,
                &text,
                theme::T_SMALL - 1.0,
                REGULAR,
                theme::ink_soft(),
            );
        }
    }
}

/// Cockpit without a terminal: what the service is doing, the address another
/// computer uses, and one switch that asks for the account password. The URL
/// is shown as text and can be copied, because typing an IP address on a phone
/// is exactly the step where remote administration used to fail.
fn remote(cx: &mut Ctx, pane: Rect) {
    let st = cx.st;
    let mut y = heading(
        cx,
        pane,
        "Remote administration",
        "Cockpit: administration and a terminal in a browser, here or on another computer.",
    );

    let card = render::rect(pane.x() + 20.0, y, pane.width() - 40.0, 94.0);
    render::round(cx.pm, card, theme::RADIUS_SM, theme::well());
    let label_x = card.x() + 14.0;
    let value_x = card.x() + 186.0;
    let mut row = card.y() + 12.0;
    cx.t(label_x, row, 20.0, "Cockpit service", theme::T_SMALL, REGULAR, theme::ink_faint());
    let (service, service_tone) = if st.remote.socket_active {
        ("Available", theme::ink())
    } else {
        ("Not running", theme::clay())
    };
    cx.t(value_x, row, 20.0, service, theme::T_BODY, MEDIUM, service_tone);
    row += 28.0;
    cx.t(label_x, row, 20.0, "Network access", theme::T_SMALL, REGULAR, theme::ink_faint());
    let (access, access_tone) = if st.remote.enabled {
        ("Allowed on this network", theme::accent_deep())
    } else {
        ("This computer only", theme::ink_soft())
    };
    cx.t(value_x, row, 20.0, access, theme::T_BODY, MEDIUM, access_tone);
    row += 28.0;
    cx.t(label_x, row, 20.0, "Sign in as", theme::T_SMALL, REGULAR, theme::ink_faint());
    let user = if st.remote.user.is_empty() {
        "your account".to_string()
    } else {
        st.remote.user.clone()
    };
    cx.t(value_x, row, 20.0, &user, theme::T_BODY, MEDIUM, theme::ink());
    y = card.bottom() + 16.0;

    if st.remote.enabled {
        if st.remote.urls.is_empty() {
            cx.t(
                pane.x() + 20.0,
                y,
                20.0,
                "No network address yet: connect Wi-Fi or Ethernet first.",
                theme::T_SMALL,
                REGULAR,
                theme::ink_faint(),
            );
            y += 26.0;
        } else {
            widgets::section_label(cx, pane.x() + 20.0, y, "Open from another computer");
            y += 18.0;
            for (i, url) in st.remote.urls.iter().take(3).enumerate() {
                cx.t(pane.x() + 20.0, y, 24.0, url, theme::T_BODY, MEDIUM, theme::ink());
                widgets::button(
                    cx,
                    render::rect(pane.right() - 100.0, y - 3.0, 80.0, 26.0),
                    "Copy",
                    widgets::Style::Ghost,
                    Action::RemoteCopy(i),
                );
                y += 28.0;
            }
        }
        y += 6.0;
    }

    let (label, style) = if st.remote.enabled {
        ("Turn off network access", widgets::Style::Secondary)
    } else {
        ("Allow access from this network", widgets::Style::Primary)
    };
    widgets::button(
        cx,
        render::rect(pane.x() + 20.0, y, 236.0, 34.0),
        label,
        style,
        Action::RemoteToggle,
    );
    widgets::button(
        cx,
        render::rect(pane.x() + 268.0, y, 146.0, 34.0),
        "Open Cockpit",
        widgets::Style::Ghost,
        Action::RemoteOpen,
    );
    widgets::button(
        cx,
        render::rect(pane.x() + 426.0, y, 92.0, 34.0),
        "Refresh",
        widgets::Style::Ghost,
        Action::RemoteRefresh,
    );
    y += 44.0;

    if st.remote.busy {
        cx.t(
            pane.x() + 20.0,
            y,
            16.0,
            "Asking for your password…",
            theme::T_SMALL,
            REGULAR,
            theme::ink_soft(),
        );
        y += 18.0;
    }
    for line in st.remote.note.iter().rev().take(2) {
        cx.t(
            pane.x() + 20.0,
            y,
            16.0,
            line,
            theme::T_SMALL,
            REGULAR,
            theme::clay(),
        );
        y += 18.0;
    }
    y += 6.0;

    paragraph(
        cx,
        pane,
        &mut y,
        "Cockpit logs in with this computer's own account and password, and never with root \
         or a separate web password. The switch needs that password because exposing a login \
         page on the network is an administrator's decision. Do not forward port 9090 from a \
         router: this is for your own network only. The certificate is generated on this \
         machine, so the browser warns once.",
    );
}

fn display(cx: &mut Ctx, pane: Rect) {
    super::display::draw(cx, pane);
}

/// Appearance: every picture the desktop can paint, as thumbnails, plus the
/// file manager route for anything not listed and the clock style.
///
/// Both wallpaper routes — this page and "Set as Desktop Wallpaper" in Files —
/// end in the same place: a managed copy under `~/.local/share/reawakening` and
/// one line in `~/.config/reawakening/wallpaper`.
fn appearance(cx: &mut Ctx, pane: Rect) {
    let current = cx.st.wallpaper.clone();
    let mut y = heading(
        cx,
        pane,
        "Appearance",
        "Wallpapers are drawn by the session at every screen's own resolution.",
    );
    // ---- taskbar alignment ------------------------------------------------
    // Same window, same styling: the application group moves, the status
    // cluster on the right stays where it is.
    widgets::section_label(cx, pane.x() + 20.0, y, "Taskbar alignment");
    y += 18.0;
    let mut bx = pane.x() + 20.0;
    for align in prefs::Taskbar::ALL {
        widgets::button(
            cx,
            render::rect(bx, y, 116.0, 28.0),
            align.label(),
            if align == cx.st.taskbar_align {
                widgets::Style::Primary
            } else {
                widgets::Style::Secondary
            },
            Action::TaskbarAlign(align),
        );
        bx += 124.0;
    }
    y += 32.0;
    widgets::divider(cx, pane.x() + 20.0, y, pane.width() - 40.0);
    y += 12.0;

    let entries = &cx.st.wallpapers;
    let gap = 8.0;
    let cols = 4usize;
    let card_w = (pane.width() - 40.0 - gap * (cols as f32 - 1.0)) / cols as f32;
    let thumb_h = (card_w * 0.54).clamp(58.0, 104.0);
    let card_h = thumb_h + 30.0;
    let mut hovered: Option<String> = None;
    for (i, entry) in entries.iter().take(cols * 2).enumerate() {
        let col = i % cols;
        let row = i / cols;
        let card = render::rect(
            pane.x() + 20.0 + col as f32 * (card_w + gap),
            y + row as f32 * (card_h + gap),
            card_w,
            card_h,
        );
        let active = entry.wallpaper == current;
        render::round(cx.pm, card, theme::RADIUS_SM, theme::well());
        let thumb = render::rect(card.x() + 5.0, card.y() + 5.0, card.width() - 10.0, thumb_h);
        if !wallpaper::draw_into(cx.pm, &entry.wallpaper, thumb) {
            render::round(cx.pm, thumb, 4.0, theme::line_soft());
            cx.t(
                thumb.x() + 8.0,
                thumb.y(),
                thumb.height(),
                "not installed",
                theme::T_SMALL,
                REGULAR,
                theme::ink_faint(),
            );
        }
        render::round_stroke(
            cx.pm,
            card,
            theme::RADIUS_SM,
            if active { theme::accent() } else { theme::line() },
            if active { 1.6 } else { 1.0 },
        );
        let label_w = if active { card.width() - 68.0 } else { card.width() - 14.0 };
        let label = cx.ellip(&entry.label, theme::T_SMALL, MEDIUM, label_w);
        cx.t(
            card.x() + 7.0,
            thumb.bottom() + 3.0,
            18.0,
            &label,
            theme::T_SMALL,
            MEDIUM,
            theme::ink(),
        );
        if active {
            widgets::badge_right(
                cx,
                card.right() - 5.0,
                thumb.bottom() + 4.0,
                "In use",
                theme::on_accent(),
                theme::accent(),
            );
        }
        if cx.hot(card) {
            hovered = Some(entry.blurb.clone());
        }
        cx.hit(card, Action::Wallpaper(i));
    }
    let rows = entries.len().min(cols * 2).div_ceil(cols).max(1);
    y += rows as f32 * (card_h + gap) + 2.0;

    if !current.is_builtin() && !current.exists() {
        cx.t(
            pane.x() + 20.0,
            y,
            18.0,
            "The picture you chose is no longer there. Pick another one.",
            theme::T_SMALL,
            MEDIUM,
            theme::clay(),
        );
        y += 20.0;
    } else if entries.len() > cols * 2 {
        cx.t(
            pane.x() + 20.0,
            y,
            18.0,
            &format!(
                "{} more of your own pictures are in Files.",
                entries.len() - cols * 2
            ),
            theme::T_SMALL,
            REGULAR,
            theme::ink_faint(),
        );
        y += 20.0;
    }

    // ---- your own picture -------------------------------------------------
    widgets::button(
        cx,
        render::rect(pane.x() + 20.0, y, 168.0, 30.0),
        "Choose a picture…",
        widgets::Style::Secondary,
        Action::WallpaperBrowse,
    );
    cx.t(
        pane.x() + 198.0,
        y,
        30.0,
        "or right-click a picture in Files → Open With → Set as Desktop Wallpaper",
        theme::T_SMALL - 0.5,
        REGULAR,
        theme::ink_faint(),
    );
    y += 40.0;

    // ---- the clock --------------------------------------------------------
    widgets::divider(cx, pane.x() + 20.0, y, pane.width() - 40.0);
    y += 10.0;
    widgets::section_label(cx, pane.x() + 20.0, y, "Clock");
    y += 17.0;
    // The hovered picture explains itself in one line, in the space the clock
    // row leaves. That is more useful than a fixed caption and costs no room.
    if let Some(blurb) = hovered {
        let line = cx.ellip(&blurb, theme::T_SMALL - 0.5, REGULAR, pane.width() - 40.0);
        cx.t(
            pane.x() + 20.0,
            y - 4.0,
            16.0,
            &line,
            theme::T_SMALL - 0.5,
            REGULAR,
            theme::ink_faint(),
        );
    }
    let mut bx = pane.x() + 20.0;
    for style in prefs::Clock::ALL {
        let w = if style == prefs::Clock::H12 { 138.0 } else { 132.0 };
        widgets::button(
            cx,
            render::rect(bx, y, w, 28.0),
            style.label(),
            if style == cx.st.clock_format {
                widgets::Style::Primary
            } else {
                widgets::Style::Secondary
            },
            Action::ClockFormat(style),
        );
        bx += w + 8.0;
    }
    let sample = prefs::format_time(17, 5, cx.st.clock_format);
    cx.t(
        bx + 4.0,
        y,
        28.0,
        &format!("Example: {sample}"),
        theme::T_SMALL,
        REGULAR,
        theme::ink_faint(),
    );
}

/// Keyboard: which key is Super. The choice is applied by the session launcher
/// as an XKB option before labwc starts, so the shortcuts themselves stay the
/// ones labwc already has.
fn keyboard(cx: &mut Ctx, pane: Rect) {
    let st = cx.st;
    let mut y = heading(
        cx,
        pane,
        "Keyboard",
        "The Windows key is Super for the launcher and the window shortcuts.",
    );
    widgets::section_label(cx, pane.x() + 20.0, y, "Super key");
    y += 18.0;
    let mut bx = pane.x() + 20.0;
    for key in prefs::SuperKey::ALL {
        widgets::button(
            cx,
            render::rect(bx, y, 156.0, 30.0),
            key.label(),
            if key == st.super_key {
                widgets::Style::Primary
            } else {
                widgets::Style::Secondary
            },
            Action::SuperKey(key),
        );
        bx += 164.0;
    }
    y += 44.0;

    if st.super_key == prefs::SuperKey::RightAlt {
        let warn = render::rect(pane.x() + 20.0, y, pane.width() - 40.0, 54.0);
        render::round(cx.pm, warn, theme::RADIUS_SM, theme::clay_soft());
        cx.t(
            warn.x() + 12.0,
            warn.y() + 6.0,
            20.0,
            "Right Alt also types AltGr characters on many keyboards.",
            theme::T_SMALL,
            MEDIUM,
            theme::clay(),
        );
        cx.t(
            warn.x() + 12.0,
            warn.y() + 26.0,
            20.0,
            "Characters such as @ or € on a German layout may stop working.",
            theme::T_SMALL,
            REGULAR,
            theme::ink_soft(),
        );
        y += 64.0;
    }

    paragraph(
        cx,
        pane,
        &mut y,
        "Only Right Alt is remapped. Left Alt keeps its normal behaviour, so \
         Alt+Tab, Alt+F4 and Alt+Z dictation are unchanged.",
    );
    y += 8.0;
    paragraph(
        cx,
        pane,
        &mut y,
        "The XKB keyboard map is built when the desktop session starts, so sign \
         out and back in after choosing here. The setting itself is remembered \
         across reboots.",
    );
}

fn sound(cx: &mut Ctx, pane: Rect) {
    let st = cx.st;
    let mut y = heading(cx, pane, "Sound", "PipeWire with WirePlumber: output, volume and mute.");
    let row = render::rect(pane.x() + 20.0, y, pane.width() - 40.0, 34.0);
    widgets::slider(
        cx,
        render::rect(row.x(), row.y(), row.width() - 56.0, 34.0),
        icons::Glyph::Volume,
        st.status.volume / crate::system::VOLUME_MAX,
        super::SliderKind::Volume,
        Action::VolumeSet,
    );
    cx.tr(
        row.right(),
        row.y(),
        34.0,
        &format!("{}%", (st.status.volume * 100.0).round() as i32),
        theme::T_BODY,
        MEDIUM,
        theme::ink(),
    );
    y += 48.0;
    widgets::button(
        cx,
        render::rect(pane.x() + 20.0, y, 120.0, 32.0),
        if st.status.muted { "Unmute" } else { "Mute" },
        widgets::Style::Secondary,
        Action::MuteToggle,
    );
    // PipeWire's own mixer for everything this row does not cover: per-app
    // streams, input devices, and Bluetooth headset profiles.
    widgets::button(
        cx,
        render::rect(pane.x() + 152.0, y, 214.0, 32.0),
        "Outputs, inputs and apps…",
        widgets::Style::Ghost,
        Action::OpenTool(Tool::SoundSettings),
    );
    y += 52.0;
    paragraph(
        cx,
        pane,
        &mut y,
        "Volume keys are handled by the shell, not by a daemon, and the default \
         output is whatever PipeWire selects. Bluetooth headsets appear as a \
         normal output device once paired.",
    );
}

fn power(cx: &mut Ctx, pane: Rect) {
    let st = cx.st;
    let mut y = heading(cx, pane, "Power", "Battery, suspend and shutdown.");
    if let Some((level, charging)) = st.status.battery {
        let icon = render::rect(pane.x() + 20.0, y + 2.0, 46.0, 20.0);
        icons::draw_battery(cx.pm, icon, theme::ink(), level, charging);
        let status = if charging { "Charging" } else { "On battery" };
        cx.t(
            pane.x() + 78.0,
            y,
            26.0,
            &format!("{}% · {status}", (level * 100.0).round() as i32),
            theme::T_BODY,
            MEDIUM,
            theme::ink(),
        );
        y += 36.0;
    } else {
        cx.t(
            pane.x() + 20.0,
            y,
            24.0,
            "Desktop computer · mains power",
            theme::T_BODY,
            MEDIUM,
            theme::ink(),
        );
        y += 36.0;
    }
    paragraph(
        cx,
        pane,
        &mut y,
        "Closing the lid suspends the machine. Lock the screen from quick \
         settings when you step away; the session stays exactly where you left it.",
    );
    y += 12.0;
    let bw = 132.0;
    widgets::button(
        cx,
        render::rect(pane.x() + 20.0, y, bw, 32.0),
        "Suspend",
        widgets::Style::Secondary,
        Action::Power(PowerAction::Suspend),
    );
    widgets::button(
        cx,
        render::rect(pane.x() + 20.0 + bw + 10.0, y, bw, 32.0),
        "Restart",
        widgets::Style::Secondary,
        Action::Power(PowerAction::Restart),
    );
    widgets::button(
        cx,
        render::rect(pane.x() + 20.0 + (bw + 10.0) * 2.0, y, bw, 32.0),
        "Shut down",
        widgets::Style::Danger,
        Action::Power(PowerAction::ShutDown),
    );
}

fn about(cx: &mut Ctx, pane: Rect) {
    let st = cx.st;
    let mut y = heading(cx, pane, "About", "Reawakening OS · built on Debian 13 (trixie)");
    let rows: [(&str, String); 5] = [
        ("Computer", st.status.hostname.clone()),
        ("Processor", st.status.cpu.clone()),
        (
            "Memory",
            format!(
                "{} MB total · {} MB available",
                st.status.mem_total_mb, st.status.mem_available_mb
            ),
        ),
        (
            "Desktop",
            format!("Reawakening shell {} · labwc (Wayland) · CPU rendering", st.version),
        ),
        ("Browser", "Brave (default)".to_string()),
    ];
    for (label, value) in rows {
        cx.t(
            pane.x() + 20.0,
            y,
            20.0,
            label,
            theme::T_SMALL,
            REGULAR,
            theme::ink_faint(),
        );
        cx.t(
            pane.x() + 120.0,
            y,
            20.0,
            &value,
            theme::T_BODY,
            MEDIUM,
            theme::ink(),
        );
        y += 26.0;
    }
    y += 10.0;
    paragraph(
        cx,
        pane,
        &mut y,
        "Reawakening OS is free software, licensed under the GPL-3.0. It keeps \
         the essentials only: no indexing, no telemetry, no cloud sync and no \
         background catalogue. Administration is available through Cockpit when \
         you open it, and through the terminal.",
    );
}
/// One hardware row: name, status badge and one line with the driver detail
/// and the plain-language explanation. Returns the height it used.
fn device_row(cx: &mut Ctx, x: f32, y: f32, w: f32, dev: &drivers::Device) -> f32 {
    let mut line = dev.detail.clone();
    if !dev.note.is_empty() {
        if !line.is_empty() {
            line.push_str(" — ");
        }
        line.push_str(&dev.note);
    }
    let shown = cx.ellip(&line, theme::T_SMALL - 1.0, REGULAR, w - 128.0);
    cx.t(x, y, 18.0, &dev.name, theme::T_BODY, MEDIUM, theme::ink());
    let (fg, bg) = match dev.state {
        drivers::State::Working => (theme::accent_deep(), theme::accent_soft()),
        drivers::State::Attention => (theme::clay(), theme::clay_soft()),
        drivers::State::Absent => (theme::ink_faint(), theme::well()),
    };
    widgets::badge_right(cx, x + w, y, dev.state.label(), fg, bg);
    cx.t(x, y + 16.0, 16.0, &shown, theme::T_SMALL - 1.0, REGULAR, theme::ink_soft());
    36.0
}

/// A scrolling tail of an installer log, drawn in a well like the Updates log.
fn log_box(cx: &mut Ctx, pane: Rect, y: f32, lines: &[String]) {
    let log = render::rect(pane.x() + 20.0, y, pane.width() - 40.0, pane.bottom() - y - 16.0);
    if log.height() < 30.0 {
        return;
    }
    render::round(cx.pm, log, theme::RADIUS_SM, theme::well());
    let visible = ((log.height() - 16.0) / 15.0).floor().max(1.0) as usize;
    let start = lines.len().saturating_sub(visible);
    for (i, line) in lines[start..].iter().enumerate() {
        let text = cx.ellip(line, theme::T_SMALL - 1.0, REGULAR, log.width() - 20.0);
        cx.t(
            log.x() + 10.0,
            log.y() + 8.0 + i as f32 * 15.0,
            15.0,
            &text,
            theme::T_SMALL - 1.0,
            REGULAR,
            theme::ink_soft(),
        );
    }
}

/// Settings → Drivers. The scan runs when this page opens or Refresh is
/// pressed; nothing is checked in the background. A firmware package is only
/// installed after the confirmation card, through `refurb-drivers` and the
/// account password.
fn drivers(cx: &mut Ctx, pane: Rect) {
    let st = cx.st;
    let mut y = heading(
        cx,
        pane,
        "Drivers",
        "Hardware and drivers on this computer. Checked only when you open this page or press Refresh.",
    );
    widgets::button(
        cx,
        render::rect(pane.right() - 112.0, pane.y() + 16.0, 92.0, 28.0),
        if st.drivers.loading { "Scanning…" } else { "Scan again" },
        widgets::Style::Secondary,
        Action::DriversScan,
    );
    let ui = &st.drivers;

    // ---- confirmation card: nothing is installed until "Install now" ------
    if let Some(index) = ui.confirm {
        let Some(offer) = ui.report.as_ref().and_then(|r| r.offers.get(index)) else {
            return;
        };
        let mut y = pane.y() + 74.0;
        widgets::section_label(cx, pane.x() + 20.0, y, "Confirm installation");
        y += 26.0;
        cx.t(
            pane.x() + 20.0,
            y,
            24.0,
            &format!("Install {}?", offer.title),
            theme::T_TITLE,
            SEMIBOLD,
            theme::ink(),
        );
        y += 30.0;
        cx.t(
            pane.x() + 20.0,
            y,
            20.0,
            &format!("Package: {}", offer.package),
            theme::T_BODY,
            MEDIUM,
            theme::accent_deep(),
        );
        y += 24.0;
        let why = format!("Needed because: {}", offer.reason);
        let why = cx.ellip(&why, theme::T_SMALL, REGULAR, pane.width() - 40.0);
        cx.t(pane.x() + 20.0, y, 18.0, &why, theme::T_SMALL, REGULAR, theme::ink_soft());
        y += 26.0;
        paragraph(
            cx,
            pane,
            &mut y,
            &format!(
                "This installs the Debian 13 firmware package “{}” from Debian's official repository. It needs the internet and your account password. Nothing else is installed and no other setting is changed.",
                offer.package
            ),
        );
        y += 8.0;
        paragraph(
            cx,
            pane,
            &mut y,
            "Firmware is loaded when the kernel driver starts, so a restart is needed before it can help.",
        );
        y += 16.0;
        widgets::button(
            cx,
            render::rect(pane.x() + 20.0, y, 132.0, 34.0),
            "Install now",
            widgets::Style::Primary,
            Action::DriverInstall,
        );
        widgets::button(
            cx,
            render::rect(pane.x() + 162.0, y, 96.0, 34.0),
            "Cancel",
            widgets::Style::Secondary,
            Action::DriverCancel,
        );
        return;
    }

    if ui.installing {
        widgets::section_label(cx, pane.x() + 20.0, y, "Installing");
        y += 20.0;
        cx.t(
            pane.x() + 20.0,
            y,
            18.0,
            "Your password may be asked for in a separate dialog. Nothing changes until it is accepted.",
            theme::T_SMALL,
            REGULAR,
            theme::ink_soft(),
        );
        y += 24.0;
        log_box(cx, pane, y, &ui.log);
        return;
    }

    let Some(report) = ui.report.as_ref() else {
        cx.t(
            pane.x() + 20.0,
            y,
            22.0,
            "Scanning hardware…",
            theme::T_BODY,
            REGULAR,
            theme::ink_soft(),
        );
        return;
    };
    if ui.loading {
        cx.t(
            pane.x() + 20.0,
            y,
            16.0,
            "Scanning hardware…",
            theme::T_SMALL,
            REGULAR,
            theme::ink_faint(),
        );
        y += 20.0;
    }

    widgets::section_label(cx, pane.x() + 20.0, y, "Graphics");
    y += 17.0;
    for dev in &report.graphics {
        y += device_row(cx, pane.x() + 20.0, y, pane.width() - 40.0, dev);
    }
    let accel = cx.ellip(
        &format!("Graphics acceleration: {}", report.acceleration),
        theme::T_SMALL - 1.0,
        REGULAR,
        pane.width() - 40.0,
    );
    cx.t(pane.x() + 20.0, y, 15.0, &accel, theme::T_SMALL - 1.0, REGULAR, theme::ink_soft());
    y += 15.0;
    let vulkan_text = if report.vulkan.is_empty() {
        "not installed (Mesa Vulkan drivers are not installed)".to_string()
    } else {
        report.vulkan.join(", ")
    };
    let vulkan = cx.ellip(
        &format!("Vulkan drivers: {vulkan_text}"),
        theme::T_SMALL - 1.0,
        REGULAR,
        pane.width() - 40.0,
    );
    cx.t(pane.x() + 20.0, y, 15.0, &vulkan, theme::T_SMALL - 1.0, REGULAR, theme::ink_soft());
    y += 18.0;

    for (title, list) in [
        ("Wi-Fi", &report.wifi),
        ("Bluetooth", &report.bluetooth),
        ("Audio", &report.audio),
    ] {
        if y > pane.bottom() - 96.0 {
            break;
        }
        widgets::section_label(cx, pane.x() + 20.0, y, title);
        y += 17.0;
        for dev in list.iter() {
            y += device_row(cx, pane.x() + 20.0, y, pane.width() - 40.0, dev);
        }
    }

    if y < pane.bottom() - 60.0 {
        widgets::section_label(cx, pane.x() + 20.0, y, "Missing firmware or drivers");
        y += 17.0;
        if report.issues() == 0 {
            cx.t(
                pane.x() + 20.0,
                y,
                16.0,
                "No missing drivers or firmware were detected.",
                theme::T_SMALL,
                MEDIUM,
                theme::accent_deep(),
            );
        } else {
            let installable = report.offers.iter().filter(|o| !o.installed && o.available).count();
            if installable == 0 {
                let line = if report.offers.iter().any(|o| o.installed) {
                    "The matching firmware package is already installed. Debian 13's kernel may not support this device yet."
                } else {
                    "No Debian 13 firmware package matches this device. Its driver may not be in Debian's kernel."
                };
                let shown = cx.ellip(line, theme::T_SMALL - 1.0, REGULAR, pane.width() - 40.0);
                cx.t(pane.x() + 20.0, y, 16.0, &shown, theme::T_SMALL - 1.0, REGULAR, theme::ink_soft());
            } else {
                for (i, offer) in report.offers.iter().enumerate() {
                    if y > pane.bottom() - 36.0 {
                        break;
                    }
                    if offer.installed && !report.offers.iter().any(|o| !o.installed && o.available) {
                        continue;
                    }
                    let line = format!("{} · {}", offer.package, offer.reason);
                    let shown = cx.ellip(&line, theme::T_SMALL - 1.0, REGULAR, pane.width() - 190.0);
                    cx.t(pane.x() + 20.0, y, 17.0, &offer.title, theme::T_SMALL, MEDIUM, theme::ink());
                    cx.t(pane.x() + 20.0, y + 15.0, 15.0, &shown, theme::T_SMALL - 1.0, REGULAR, theme::ink_soft());
                    if offer.installed {
                        widgets::badge_right(cx, pane.right() - 20.0, y + 1.0, "Installed", theme::ink_soft(), theme::well());
                    } else if offer.available {
                        widgets::button(
                            cx,
                            render::rect(pane.right() - 132.0, y - 2.0, 112.0, 26.0),
                            "Install…",
                            widgets::Style::Primary,
                            Action::DriverPrepare(i),
                        );
                    } else {
                        widgets::badge_right(cx, pane.right() - 20.0, y + 1.0, "Not available", theme::ink_faint(), theme::well());
                    }
                    y += 34.0;
                }
            }
        }
    }

    if !ui.note.is_empty() {
        let color = if ui.reboot { theme::clay() } else { theme::accent_deep() };
        let note_y = pane.bottom() - 20.0 - (ui.note.len() as f32 - 1.0) * 16.0;
        for (i, line) in ui.note.iter().enumerate() {
            let shown = cx.ellip(line, theme::T_SMALL, MEDIUM, pane.width() - 40.0);
            cx.t(pane.x() + 20.0, note_y + i as f32 * 16.0, 16.0, &shown, theme::T_SMALL, MEDIUM, color);
        }
    }
}

/// Small wrapped explanatory line for the Gaming page.
fn small_note(cx: &mut Ctx, pane: Rect, y: &mut f32, text: &str, color: Color) {
    let max = pane.width() - 40.0;
    let px = theme::T_SMALL - 1.0;
    let mut line = String::new();
    for word in text.split_whitespace() {
        let candidate = if line.is_empty() {
            word.to_string()
        } else {
            format!("{line} {word}")
        };
        if cx.measure(&candidate, px, REGULAR) > max && !line.is_empty() {
            cx.t(pane.x() + 20.0, *y, 15.0, &line, px, REGULAR, color);
            *y += 15.0;
            line = word.to_string();
        } else {
            line = candidate;
        }
    }
    if !line.is_empty() {
        cx.t(pane.x() + 20.0, *y, 15.0, &line, px, REGULAR, color);
        *y += 15.0;
    }
}

/// One component row with its own state and button. The status comes from the
/// actual scan plus the install that is running (see `gaming::state_of`).
fn gaming_row(
    cx: &mut Ctx,
    pane: Rect,
    y: f32,
    index: usize,
    comp: &crate::gaming::Component,
    ui: &GamingUi,
) {
    let row = render::rect(pane.x() + 20.0, y, pane.width() - 40.0, 34.0);
    let state = crate::gaming::state_of(comp, ui.installing.as_deref(), &ui.failed);
    let dim = state == crate::gaming::InstallState::Unavailable;
    cx.t(
        row.x(),
        y,
        34.0,
        comp.name,
        theme::T_BODY,
        MEDIUM,
        if dim { theme::ink_faint() } else { theme::ink() },
    );
    let detail_x = row.x() + 188.0;
    let action_zone = 166.0;
    let avail_w = (row.right() - action_zone - detail_x).max(100.0);
    let text = if dim { comp.note.as_str() } else { comp.detail };
    let shown = cx.ellip(text, theme::T_SMALL - 1.0, REGULAR, avail_w);
    cx.t(
        detail_x,
        y,
        34.0,
        &shown,
        theme::T_SMALL - 1.0,
        REGULAR,
        if dim { theme::clay() } else { theme::ink_faint() },
    );

    let busy_elsewhere = ui.loading || ui.installing.is_some();
    match state {
        crate::gaming::InstallState::Installed => {
            widgets::badge_right(
                cx,
                row.right(),
                y + 8.5,
                "Installed",
                theme::accent_deep(),
                theme::accent_soft(),
            );
        }
        crate::gaming::InstallState::Unavailable => {
            widgets::badge_right(
                cx,
                row.right(),
                y + 8.5,
                "Unavailable",
                theme::ink_faint(),
                theme::well(),
            );
        }
        crate::gaming::InstallState::Installing => {
            widgets::badge_right(
                cx,
                row.right(),
                y + 8.5,
                "Installing…",
                theme::accent_deep(),
                theme::accent_soft(),
            );
        }
        crate::gaming::InstallState::Failed => {
            if busy_elsewhere {
                widgets::badge_right(
                    cx,
                    row.right(),
                    y + 8.5,
                    "Failed",
                    theme::clay(),
                    theme::clay_soft(),
                );
            } else {
                widgets::badge_right(
                    cx,
                    row.right() - 88.0,
                    y + 8.5,
                    "Failed",
                    theme::clay(),
                    theme::clay_soft(),
                );
                widgets::button(
                    cx,
                    render::rect(row.right() - 80.0, y + 4.0, 80.0, 26.0),
                    "Retry",
                    widgets::Style::Secondary,
                    Action::GamingInstall(index),
                );
            }
        }
        crate::gaming::InstallState::NotInstalled => {
            if busy_elsewhere {
                let label = if ui.loading { "Checking…" } else { "Not installed" };
                widgets::badge_right(
                    cx,
                    row.right(),
                    y + 8.5,
                    label,
                    theme::ink_soft(),
                    theme::well(),
                );
            } else {
                // Flathub fallback applications install at once through
                // Flatpak's own authorization; Debian packages open the
                // confirmation card first. The ellipsis says a dialog follows.
                let (label, w) = if comp.source == crate::gaming::Source::Flathub {
                    ("Install", 82.0)
                } else {
                    ("Install…", 92.0)
                };
                widgets::button(
                    cx,
                    render::rect(row.right() - w, y + 4.0, w, 26.0),
                    label,
                    widgets::Style::Primary,
                    Action::GamingInstall(index),
                );
            }
        }
    }
}

fn gaming_group(
    cx: &mut Ctx,
    pane: Rect,
    mut y: f32,
    report: &crate::gaming::Report,
    ui: &GamingUi,
    source: crate::gaming::Source,
) -> f32 {
    for (index, comp) in report.components.iter().enumerate() {
        if comp.source == source {
            gaming_row(cx, pane, y, index, comp, ui);
            y += 34.0;
        }
    }
    y
}

/// Settings → Gaming ("Prepare My Computer for Gaming"). Debian 13 packages
/// (Steam, Lutris, GameMode, MangoHud, Vulkan drivers) open a confirmation card
/// and install through the fixed pkexec helper; Flathub fallback applications
/// (Heroic Games Launcher, ProtonUp-Qt) install one click at a time through
/// Flatpak's system helper, without a password. Every row shows its real state:
/// Not installed, Installing, Installed, Failed or Unavailable.
fn gaming(cx: &mut Ctx, pane: Rect) {
    let st = cx.st;
    let mut y = heading(
        cx,
        pane,
        "Gaming",
        "Optional apps and system components. Nothing is installed unless you choose it.",
    );
    widgets::button(
        cx,
        render::rect(pane.right() - 112.0, pane.y() + 16.0, 92.0, 28.0),
        if st.gaming.loading { "Checking…" } else { "Check again" },
        widgets::Style::Secondary,
        Action::GamingRefresh,
    );
    let ui = &st.gaming;
    let Some(report) = ui.report.as_ref() else {
        cx.t(
            pane.x() + 20.0,
            y,
            22.0,
            "Checking this computer for gaming…",
            theme::T_BODY,
            REGULAR,
            theme::ink_soft(),
        );
        return;
    };

    // ---- confirmation card: every Debian package reaches this first ----
    if let Some(id) = ui.confirm.as_deref() {
        let Some(comp) = report.components.iter().find(|c| c.id == id) else {
            return;
        };
        let Some(def) = crate::gaming::COMPONENTS.iter().find(|d| d.id == id) else {
            return;
        };
        widgets::section_label(
            cx,
            pane.x() + 20.0,
            y,
            if def.is_app {
                "Confirm application"
            } else {
                "Confirm system component"
            },
        );
        y += 24.0;
        cx.t(
            pane.x() + 20.0,
            y,
            24.0,
            &format!("Install {}?", comp.name),
            theme::T_TITLE,
            SEMIBOLD,
            theme::ink(),
        );
        y += 30.0;
        cx.t(
            pane.x() + 20.0,
            y,
            20.0,
            &format!("Package: {} (Debian 13)", def.package),
            theme::T_BODY,
            MEDIUM,
            theme::accent_deep(),
        );
        y += 28.0;
        let lead = if def.is_app {
            format!(
                "This installs {} from Debian 13. It adds the application for every account on this computer, so administrator rights are required: your account password is asked for in a separate dialog. Only {} and the packages it needs are installed; no other gaming option is changed.",
                comp.name, comp.name
            )
        } else {
            format!(
                "This is a Debian 13 system component. It adds {} for every account on this computer, so administrator rights are required: your account password is asked for in a separate dialog. Only this component and the packages it needs are installed; no other gaming option is changed.",
                comp.name
            )
        };
        paragraph(cx, pane, &mut y, &lead);
        y += 8.0;
        let bits = if def.needs_i386 {
            "Steam needs 32-bit libraries. Installing it turns on the 32-bit (i386) package architecture for the whole system and installs the libraries Steam requires. The rest of the system and the other gaming options stay 64-bit."
        } else {
            "The system stays 64-bit. This component does not turn on the 32-bit architecture. Heroic Games Launcher and ProtonUp-Qt are Flatpak applications and install without a password."
        };
        paragraph(cx, pane, &mut y, bits);
        let by = (y + 14.0).min(pane.bottom() - 46.0);
        widgets::button(
            cx,
            render::rect(pane.x() + 20.0, by, 132.0, 34.0),
            "Install now",
            widgets::Style::Primary,
            Action::GamingConfirmInstall,
        );
        widgets::button(
            cx,
            render::rect(pane.x() + 162.0, by, 96.0, 34.0),
            "Cancel",
            widgets::Style::Secondary,
            Action::GamingConfirmCancel,
        );
        return;
    }

    for note in &report.notes {
        let warn = note.contains("No hardware")
            || note.starts_with("Vulkan support is not installed");
        small_note(
            cx,
            pane,
            &mut y,
            note,
            if warn { theme::clay() } else { theme::ink_soft() },
        );
    }
    y += 4.0;

    widgets::section_label(
        cx,
        pane.x() + 20.0,
        y,
        "Debian 13 packages (administrator password)",
    );
    y += 20.0;
    y = gaming_group(
        cx,
        pane,
        y,
        report,
        ui,
        crate::gaming::Source::Debian,
    );
    y += 8.0;
    widgets::section_label(
        cx,
        pane.x() + 20.0,
        y,
        "Flathub fallback apps (no password needed)",
    );
    y += 20.0;
    y = gaming_group(
        cx,
        pane,
        y,
        report,
        ui,
        crate::gaming::Source::Flathub,
    );

    // ---- footer: install activity or the result of the last action ----
    if let Some(id) = ui.installing.as_deref() {
        let name = report
            .components
            .iter()
            .find(|c| c.id == id)
            .map(|c| c.name)
            .unwrap_or("component");
        let base = pane.bottom() - 46.0;
        let pct = ui
            .progress
            .map(|p| format!(" {}%", (p * 100.0).round() as i32))
            .unwrap_or_default();
        cx.t(
            pane.x() + 20.0,
            base,
            16.0,
            &format!("Installing {name}…{pct}"),
            theme::T_SMALL,
            MEDIUM,
            theme::accent_deep(),
        );
        let last = ui
            .log
            .iter()
            .rev()
            .find(|l| !l.trim().is_empty())
            .cloned()
            .unwrap_or_else(|| "Starting…".to_string());
        let shown = cx.ellip(&last, theme::T_SMALL - 1.0, REGULAR, pane.width() - 40.0);
        cx.t(
            pane.x() + 20.0,
            base + 17.0,
            15.0,
            &shown,
            theme::T_SMALL - 1.0,
            REGULAR,
            theme::ink_soft(),
        );
        if let Some(progress) = ui.progress {
            let bar = render::rect(pane.x() + 20.0, base + 36.0, pane.width() - 40.0, 4.0);
            render::round(cx.pm, bar, 2.0, theme::well());
            let filled = render::rect(
                bar.x(),
                bar.y(),
                (bar.width() * progress.clamp(0.0, 1.0)).max(2.0),
                bar.height(),
            );
            render::round(cx.pm, filled, 2.0, theme::accent());
        }
    } else {
        let mut fy = (y + 4.0).max(pane.bottom() - 40.0).min(pane.bottom() - 16.0);
        for line in &ui.note {
            if fy + 15.0 <= pane.bottom() - 4.0 {
                small_note(cx, pane, &mut fy, line, theme::accent_deep());
            }
        }
        if let Some((id, message)) = ui.failed.last() {
            let name = report
                .components
                .iter()
                .find(|c| c.id == id)
                .map(|c| c.name)
                .unwrap_or(id.as_str());
            let text = format!("{name} was not installed: {message}");
            if fy + 15.0 <= pane.bottom() - 4.0 {
                small_note(cx, pane, &mut fy, &text, theme::clay());
            }
        }
    }
}

/// Settings → Sign in. One checkbox. Turning automatic sign-in off asks for the
/// account password through pkexec; a cancelled dialog or wrong password
/// leaves it on. The live USB always signs in automatically.
fn signin(cx: &mut Ctx, pane: Rect) {
    let st = cx.st;
    let mut y = heading(cx, pane, "Sign in", "How this computer starts your desktop.");
    let ui = &st.autologin;
    if !ui.loaded {
        cx.t(
            pane.x() + 20.0,
            y,
            22.0,
            "Reading the sign-in setting…",
            theme::T_BODY,
            REGULAR,
            theme::ink_soft(),
        );
        return;
    }
    let card = render::rect(pane.x() + 20.0, y, pane.width() - 40.0, 78.0);
    render::round(cx.pm, card, theme::RADIUS_SM, theme::well());
    cx.t(card.x() + 14.0, card.y() + 10.0, 20.0, "Account", theme::T_SMALL, REGULAR, theme::ink_faint());
    let user = if ui.user.is_empty() {
        "your account".to_string()
    } else {
        ui.user.clone()
    };
    cx.t(card.x() + 120.0, card.y() + 10.0, 20.0, &user, theme::T_BODY, MEDIUM, theme::ink());
    cx.t(card.x() + 14.0, card.y() + 38.0, 20.0, "Automatic sign-in", theme::T_SMALL, REGULAR, theme::ink_faint());
    let (state_text, state_tone) = if ui.enabled {
        ("On (default)", theme::accent_deep())
    } else {
        ("Off — sign-in screen at start", theme::clay())
    };
    cx.t(card.x() + 158.0, card.y() + 38.0, 20.0, state_text, theme::T_BODY, MEDIUM, state_tone);
    y = card.bottom() + 16.0;

    let label = if ui.live {
        "Sign in automatically when the computer starts (live USB: always on)"
    } else {
        "Sign in automatically when the computer starts"
    };
    let can_toggle = !ui.live && !ui.busy && (!ui.enabled || ui.greeter);
    let row = render::rect(pane.x() + 20.0, y, pane.width() - 40.0, 34.0);
    widgets::checkbox(cx, row, ui.enabled, label, Action::AutoLoginToggle, can_toggle);
    y += 46.0;

    if ui.busy {
        cx.t(
            pane.x() + 20.0,
            y,
            18.0,
            "Asking for your password…",
            theme::T_SMALL,
            REGULAR,
            theme::ink_soft(),
        );
        y += 22.0;
    }
    if ui.live {
        paragraph(
            cx,
            pane,
            &mut y,
            "This is the live USB. It always signs in automatically; this setting becomes available after Reawakening OS is installed.",
        );
        y += 8.0;
    } else if !ui.enabled {
        paragraph(
            cx,
            pane,
            &mut y,
            "Automatic sign-in is off. At the next start the computer shows the sign-in screen; type your account name and password there to reach the desktop. Tick the box again to turn automatic sign-in back on.",
        );
        y += 8.0;
    } else if !ui.greeter {
        paragraph(
            cx,
            pane,
            &mut y,
            "The graphical sign-in screen is not available on this image, so automatic sign-in stays on. Install Reawakening OS to change it here.",
        );
        y += 8.0;
    }
    paragraph(
        cx,
        pane,
        &mut y,
        "Turning automatic sign-in off asks for your account password in a separate dialog. If the password is wrong or the dialog is cancelled, automatic sign-in stays on. Turning it back on asks for the password too, because it changes how the computer starts.",
    );
    y += 8.0;
    paragraph(
        cx,
        pane,
        &mut y,
        "This is the only preference here that asks for a password. Wallpapers, themes, display, keyboard, sound and the other personal settings stay password-free, and the Software store works as before.",
    );
    if !ui.note.is_empty() {
        y += 8.0;
        for line in &ui.note {
            let color = if line.contains("off") || line.contains("on again") {
                theme::accent_deep()
            } else {
                theme::clay()
            };
            let shown = cx.ellip(line, theme::T_SMALL, MEDIUM, pane.width() - 40.0);
            cx.t(pane.x() + 20.0, y, 16.0, &shown, theme::T_SMALL, MEDIUM, color);
            y += 17.0;
        }
    }
}
