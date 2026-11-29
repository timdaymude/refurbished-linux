//! The bar: brand (the launcher), taskbar, status and clock.

use crate::apps;
use crate::text::{MEDIUM, REGULAR, SEMIBOLD};
use crate::{icons, prefs, render, theme};

use super::widgets::{self, Ctx};
use super::Action;

pub fn draw(cx: &mut Ctx, w: f32, h: f32) {
    render::fill(cx.pm, render::rect(0.0, h - 1.0, w, 1.0), theme::line());

    // ---- status cluster (laid out from the right) ------------------------
    let mut right = w - 6.0;

    let gear = render::rect(right - 28.0, 3.0, 28.0, h - 6.0);
    widgets::icon_button(cx, gear, icons::Glyph::Gear, Action::QuickToggle, cx.st.quick_open);
    right = gear.x() - 4.0;

    // clock
    let clock_w = cx.measure(&cx.st.clock, theme::T_BAR + 0.5, SEMIBOLD);
    cx.tr(
        right,
        0.0,
        h,
        &cx.st.clock,
        theme::T_BAR + 0.5,
        SEMIBOLD,
        theme::ink(),
    );
    right -= clock_w + 10.0;

    // Dictation is either running or it is not: show it in the bar, where the
    // user is already looking, instead of a separate floating window that could
    // steal the focus from the field the text is going into.
    if let Some(state) = &cx.st.dictation {
        let error = state.starts_with("error");
        let label = match state.as_str() {
            "starting" => "Starting…".to_string(),
            "listening" => "Listening".to_string(),
            other => other
                .trim_start_matches("error:")
                .trim_start_matches("error")
                .trim()
                .to_string(),
        };
        let label = if label.is_empty() {
            "Dictation".to_string()
        } else {
            label
        };
        let shown = cx.ellip(&label, theme::T_BAR, MEDIUM, 190.0);
        let tw = cx.measure(&shown, theme::T_BAR, MEDIUM);
        let pill_w = tw + 30.0;
        if right - pill_w > 64.0 {
            let pill = render::rect(right - pill_w, 5.0, pill_w, h - 10.0);
            render::round(
                cx.pm,
                pill,
                pill.height() / 2.0,
                if error { theme::clay_soft() } else { theme::accent_soft() },
            );
            cx.glyph(
                icons::Glyph::Mic,
                render::rect(pill.x() + 8.0, pill.y() + 4.0, 14.0, 14.0),
                if error { theme::clay() } else { theme::accent_deep() },
                2.0,
            );
            cx.t(
                pill.x() + 26.0,
                pill.y(),
                pill.height(),
                &shown,
                theme::T_BAR,
                MEDIUM,
                if error { theme::clay() } else { theme::accent_deep() },
            );
            right = pill.x() - 6.0;
        }
    }

    // battery
    if let Some((level, charging)) = cx.st.status.battery {
        let pct = format!("{}%", (level * 100.0).round() as i32);
        let pct_w = cx.measure(&pct, theme::T_BAR, REGULAR);
        cx.tr(right, 0.0, h, &pct, theme::T_BAR, REGULAR, theme::ink_soft());
        let icon = render::rect(
            right - pct_w - 26.0,
            3.0,
            24.0,
            h - 6.0,
        );
        icons::draw_battery(cx.pm, icon, theme::ink_soft(), level, charging);
        right = icon.x() - 4.0;
    }

    // volume
    let vol_btn = render::rect(right - 28.0, 3.0, 28.0, h - 6.0);
    widgets::icon_button(
        cx,
        vol_btn,
        if cx.st.status.muted || cx.st.status.volume <= 0.001 {
            icons::Glyph::VolumeMute
        } else {
            icons::Glyph::Volume
        },
        Action::QuickToggle,
        false,
    );
    right = vol_btn.x() - 2.0;

    // bluetooth
    if cx.st.status.bt.available {
        let bt_btn = render::rect(right - 28.0, 3.0, 28.0, h - 6.0);
        widgets::icon_button(
            cx,
            bt_btn,
            icons::Glyph::Bluetooth,
            Action::BtList,
            cx.st.status.bt.connected.is_some(),
        );
        right = bt_btn.x() - 2.0;
    }

    // wi-fi
    if cx.st.status.wifi_present {
        let wifi_btn = render::rect(right - 28.0, 3.0, 28.0, h - 6.0);
        widgets::icon_button(
            cx,
            wifi_btn,
            if cx.st.status.wifi_enabled {
                icons::Glyph::Wifi
            } else {
                icons::Glyph::WifiOff
            },
            Action::WifiList,
            cx.st.status.wifi.is_some(),
        );
        right = wifi_btn.x() - 2.0;
    }

    // pending updates
    if cx.st.status.updates > 0 {
        let up = render::rect(right - 28.0, 3.0, 28.0, h - 6.0);
        widgets::icon_button(cx, up, icons::Glyph::Shield, Action::Section(super::Section::Updates), true);
        render::circle(cx.pm, up.right() - 7.0, up.y() + 6.0, 3.2, theme::clay());
        right = up.x() - 2.0;
    }

    // ---- taskbar ---------------------------------------------------------
    // The launcher, the pinned applications and one compact icon per running
    // application are a single group. Settings → Appearance says whether that
    // group sits in the middle of the screen (the default, as on Windows 11) or
    // starts at the left edge like older Windows. The status cluster above
    // always stays right.
    //
    // Running applications are icons, not 150-pixel text tabs. Drawing a titled
    // chip per window pulled the whole group sideways every time a program
    // opened, which is exactly the behaviour the owner reported. One icon per
    // application also means a second Brave window focuses the same icon
    // instead of adding a duplicate.
    let group_left = 4.0;
    let icon_w = 34.0;
    let icon_gap = 4.0;
    let launcher_w = 33.0;
    let space = (right - group_left - 6.0).max(0.0);
    let mut left = group_left;

    if space > 60.0 {
        // Pinned applications keep their place whether or not they are running;
        // the tint and the pip are the running state.
        let pinned: Vec<(usize, bool, bool)> = cx
            .st
            .taskbar
            .iter()
            .map(|&index| {
                let app = cx.st.apps.get(index);
                let running = app
                    .map(|app| {
                        cx.st
                            .toplevels
                            .iter()
                            .any(|t| apps::matches_toplevel(app, &t.app_id))
                    })
                    .unwrap_or(false);
                let active = app
                    .map(|app| {
                        cx.st
                            .toplevels
                            .iter()
                            .any(|t| t.active && apps::matches_toplevel(app, &t.app_id))
                    })
                    .unwrap_or(false);
                (index, running, active)
            })
            .collect();

        // Everything else, grouped by application. A window that belongs to a
        // pinned application is already represented above, so it never adds a
        // second icon. `active` holds the focused window of the group, which is
        // the one a click should raise.
        let mut groups: Vec<(String, Vec<usize>, Option<usize>)> = Vec::new();
        for (index, toplevel) in cx.st.toplevels.iter().enumerate() {
            let pinned_window = cx.st.taskbar.iter().any(|&pin| {
                cx.st
                    .apps
                    .get(pin)
                    .map(|app| apps::matches_toplevel(app, &toplevel.app_id))
                    .unwrap_or(false)
            });
            if pinned_window {
                continue;
            }
            // Windows without an app_id (some X11 clients) still get their own
            // icon instead of disappearing from the bar.
            let key = if toplevel.app_id.trim().is_empty() {
                format!("title:{}", toplevel.title.to_lowercase())
            } else {
                toplevel.app_id.trim().to_lowercase()
            };
            if let Some(group) = groups.iter_mut().find(|group| group.0 == key) {
                group.1.push(index);
                if toplevel.active {
                    group.2 = Some(index);
                }
            } else {
                let active = if toplevel.active { Some(index) } else { None };
                groups.push((key, vec![index], active));
            }
        }

        // Measure the whole group before drawing any of it: centring needs the
        // total width. Icons that cannot fit are dropped from the end rather
        // than pushing the launcher off the screen.
        let room = if space > launcher_w {
            ((space - launcher_w) / (icon_w + icon_gap)).floor() as usize
        } else {
            0
        };
        let slots = pinned.len() + groups.len();
        let shown = slots.min(room);
        let total = launcher_w + shown as f32 * (icon_w + icon_gap);
        // Windows centres the group on the screen, not in the space left of
        // the tray. Centring inside `space` put it about half a tray-width to
        // the left of true centre. If the group would reach the status cluster
        // it slides left just far enough to keep the two apart.
        let offset = match cx.st.taskbar_align {
            prefs::Taskbar::Center => {
                let ideal = (w - total) / 2.0 - group_left;
                ideal.clamp(0.0, (space - total).max(0.0))
            }
            prefs::Taskbar::Left => 0.0,
        };
        left = group_left + offset;

        // The brand mark is the one application launcher. A second
        // "Applications" button sat next to it and opened the same menu, which
        // read as two launchers that did not obviously do the same thing.
        let chip = render::rect(left + 5.0, (h - 21.0) / 2.0, 21.0, 21.0);
        render::round(cx.pm, chip, 6.5, theme::accent());
        cx.glyph(
            icons::Glyph::Brand,
            render::rect(chip.x() + 3.0, chip.y() + 3.0, 15.0, 15.0),
            theme::card(),
            2.2,
        );
        cx.hit(render::rect(left, 0.0, launcher_w, h), Action::LauncherOpen);
        left = chip.right() + 12.0;

        let mut slots_left = shown;
        for (index, running, active) in &pinned {
            if slots_left == 0 {
                break;
            }
            slots_left -= 1;
            let r = render::rect(left, 4.0, icon_w, h - 8.0);
            if *active {
                render::round(cx.pm, r, theme::RADIUS_SM, theme::accent_soft());
            } else if cx.hot(r) {
                render::round(cx.pm, r, theme::RADIUS_SM, theme::line_soft());
            }
            let glyph = cx.st.apps.get(*index).map(super::glyph_for);
            if let Some(glyph) = glyph {
                cx.glyph(
                    glyph,
                    render::rect(r.x() + 9.0, r.y() + 6.0, 16.0, 16.0),
                    if *active {
                        theme::accent_deep()
                    } else {
                        theme::ink()
                    },
                    1.9,
                );
            }
            if *running {
                running_pip(cx, r, *active);
            }
            cx.hit(r, Action::LaunchPinned(*index));
            left = r.right() + icon_gap;
        }

        for (app_id, windows, active) in &groups {
            if slots_left == 0 {
                break;
            }
            slots_left -= 1;
            let r = render::rect(left, 4.0, icon_w, h - 8.0);
            if active.is_some() {
                render::round(cx.pm, r, theme::RADIUS_SM, theme::accent_soft());
            } else if cx.hot(r) {
                render::round(cx.pm, r, theme::RADIUS_SM, theme::line_soft());
            }
            let glyph = glyph_for_app_id(cx, app_id);
            cx.glyph(
                glyph,
                render::rect(r.x() + 9.0, r.y() + 6.0, 16.0, 16.0),
                if active.is_some() {
                    theme::accent_deep()
                } else {
                    theme::ink()
                },
                1.9,
            );
            running_pip(cx, r, active.is_some());
            let target = (*active).unwrap_or(windows[0]);
            cx.hit(r, Action::ActivateToplevel(target));
            left = r.right() + icon_gap;
        }
    }

    // A hairline separates the taskbar from the status area when a window is
    // focused, which is the only "decoration" the bar uses.
    if !cx.st.toplevels.is_empty() && right - left > 8.0 {
        render::vline(cx.pm, right + 3.0, h * 0.3, h * 0.4, theme::line());
    }
}

/// The indicator under a running application: a small dot for a window that is
/// running in the background, a wider bar for the window that has the focus.
/// A Windows-style taskbar keeps both, and the difference is what makes the
/// active application obvious without a text label.
fn running_pip(cx: &mut Ctx, tile: tiny_skia::Rect, active: bool) {
    let (width, color) = if active {
        (12.0, theme::accent())
    } else {
        (5.0, theme::ink_soft())
    };
    let x = tile.x() + (tile.width() - width) / 2.0;
    render::round(
        cx.pm,
        render::rect(x, tile.bottom() - 3.5, width, 2.5),
        1.25,
        color,
    );
}

/// A running window's icon. Pinned applications have a catalogue entry to read
/// it from; anything else is matched by its app_id, so a second copy of an
/// application looks the same as the first.
fn glyph_for_app_id(cx: &Ctx, app_id: &str) -> icons::Glyph {
    let id = app_id.trim().to_lowercase();
    if let Some(app) = cx
        .st
        .apps
        .iter()
        .find(|app| apps::matches_toplevel(app, &id))
    {
        return super::glyph_for(app);
    }
    if id.contains("brave") || id.contains("chromium") || id.contains("firefox") {
        icons::Glyph::Globe
    } else if id.contains("foot") || id.contains("terminal") || id.contains("konsole") {
        icons::Glyph::Terminal
    } else if id.contains("pcmanfm") || id.contains("file") || id.contains("nautilus") {
        icons::Glyph::Folder
    } else if id.contains("mousepad") || id.contains("editor") {
        icons::Glyph::Doc
    } else if id.contains("jellyfin") {
        icons::Glyph::Display
    } else if id.contains("settings") || id.contains("control") {
        icons::Glyph::Gear
    } else {
        icons::Glyph::Apps
    }
}
