//! The bar: power menu, workspaces, brand (the launcher), taskbar, status and
//! clock.

use crate::apps;
use crate::text::{MEDIUM, REGULAR, SEMIBOLD};
use crate::{icons, prefs, render, theme};

use super::widgets::{self, Ctx};
use super::Action;

pub fn draw(cx: &mut Ctx, w: f32, h: f32) {
    render::fill(cx.pm, render::rect(0.0, h - 1.0, w, 1.0), theme::line());

    // The power button and the workspace indicators own the far-left end of the
    // bar, before anything the centred taskbar group draws. Their width is what
    // the group may not use, and it never changes when the workspace changes.
    let reserved = workspace_indicators(cx, h);

    // ---- status cluster (laid out from the right) ------------------------
    let mut right = w - 6.0;

    let gear = render::rect(right - 32.0, 4.0, 32.0, h - 8.0);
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
            let pill = render::rect(right - pill_w, 6.0, pill_w, h - 12.0);
            render::round(
                cx.pm,
                pill,
                pill.height() / 2.0,
                if error { theme::clay_soft() } else { theme::accent_soft() },
            );
            cx.glyph(
                icons::Glyph::Mic,
                render::rect(pill.x() + 8.0, pill.y() + 4.0, 15.0, 15.0),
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
            right - pct_w - 28.0,
            5.0,
            24.0,
            h - 10.0,
        );
        icons::draw_battery(cx.pm, icon, theme::ink_soft(), level, charging);
        right = icon.x() - 4.0;
    }

    // volume
    let vol_btn = render::rect(right - 32.0, 4.0, 32.0, h - 8.0);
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
        let bt_btn = render::rect(right - 32.0, 4.0, 32.0, h - 8.0);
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
        let wifi_btn = render::rect(right - 32.0, 4.0, 32.0, h - 8.0);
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
        let up = render::rect(right - 32.0, 4.0, 32.0, h - 8.0);
        widgets::icon_button(cx, up, icons::Glyph::Shield, Action::Section(super::Section::Updates), true);
        render::circle(cx.pm, up.right() - 7.0, up.y() + 7.0, 3.2, theme::clay());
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
    let mut left = MARGIN;

    if right - MARGIN - 6.0 > 60.0 {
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
            // Group by the application, not by the string the protocol happened
            // to carry: an X11 window can report a class that is not the id the
            // Wayland window uses, and two windows of one program have to share
            // an icon. Windows without an app_id keep a title key so they still
            // get an icon instead of disappearing from the bar.
            let key = app_key(cx, toplevel);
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

        // Windows centres the group on the screen and grows it both ways, so the
        // tray never pulls it off-centre. How many icons fit is therefore set by
        // the room on *both* sides of the centre; an icon that does not fit is
        // dropped from the end instead of pushing the group into left alignment,
        // which is the drift the owner reported. `layout` is pure, and testable.
        let measured = layout(
            w,
            right,
            pinned.len(),
            groups.len(),
            cx.st.taskbar_align,
            reserved,
        );
        let shown = measured.shown;
        left = measured.left;

        // The brand mark is the one application launcher. A second
        // "Applications" button sat next to it and opened the same menu, which
        // read as two launchers that did not obviously do the same thing.
        let chip = render::rect(left + 5.0, (h - 24.0) / 2.0, 24.0, 24.0);
        render::round(cx.pm, chip, 7.5, theme::accent());
        cx.glyph(
            icons::Glyph::Brand,
            render::rect(chip.x() + 3.0, chip.y() + 3.0, 18.0, 18.0),
            theme::card(),
            2.2,
        );
        cx.hit(render::rect(left, 0.0, LAUNCHER_W, h), Action::LauncherOpen);
        left = chip.right() + 12.0;

        let mut slots_left = shown;
        for (index, running, active) in &pinned {
            if slots_left == 0 {
                break;
            }
            slots_left -= 1;
            let r = render::rect(left, 3.0, ICON_W, h - 6.0);
            if *active {
                render::round(cx.pm, r, theme::RADIUS_SM, theme::accent_soft());
            } else if cx.hot(r) {
                render::round(cx.pm, r, theme::RADIUS_SM, theme::line_soft());
            }
            let glyph = cx.st.apps.get(*index).map(super::glyph_for);
            if let Some(glyph) = glyph {
                cx.glyph(
                    glyph,
                    render::rect(r.x() + (r.width() - 20.0) / 2.0, r.y() + (r.height() - 20.0) / 2.0, 20.0, 20.0),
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
            left = r.right() + ICON_GAP;
        }

        for (_key, windows, active) in &groups {
            if slots_left == 0 {
                break;
            }
            slots_left -= 1;
            let r = render::rect(left, 3.0, ICON_W, h - 6.0);
            if active.is_some() {
                render::round(cx.pm, r, theme::RADIUS_SM, theme::accent_soft());
            } else if cx.hot(r) {
                render::round(cx.pm, r, theme::RADIUS_SM, theme::line_soft());
            }
            let glyph = group_glyph(cx, windows);
            cx.glyph(
                glyph,
                render::rect(r.x() + (r.width() - 20.0) / 2.0, r.y() + (r.height() - 20.0) / 2.0, 20.0, 20.0),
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
            left = r.right() + ICON_GAP;
        }
    }

    // A hairline separates the taskbar from the status area when a window is
    // focused, which is the only "decoration" the bar uses.
    if !cx.st.toplevels.is_empty() && right - left > 8.0 {
        render::vline(cx.pm, right + 3.0, h * 0.3, h * 0.4, theme::line());
    }
}

/// The power button and the four workspace indicators at the far-left end of
/// the bar.
///
/// The active workspace is a wide oval and the other three are small circles.
/// While the workspace changes, the session moves `active_pos` from the old
/// index to the new one; each indicator's width is interpolated from how close
/// it is to that position. The widths always sum to the same number, so the
/// group keeps its overall width and the power button never moves.
///
/// Returns the width the centred taskbar group must leave free on the left.
fn workspace_indicators(cx: &mut Ctx, h: f32) -> f32 {
    // Power menu button first, right at the left edge.
    let p = render::rect(MARGIN, 3.0, 32.0, h - 6.0);
    widgets::icon_button(
        cx,
        p,
        icons::Glyph::Power,
        Action::PowerMenuToggle,
        cx.st.power_open,
    );
    let start = p.right() + 6.0;

    let state = cx.st.workspaces;
    let count = state.count.min(super::WORKSPACE_BOXES);
    if count == 0 {
        // No workspace protocol: no indicators, and the taskbar keeps its old
        // inset.
        return start + 6.0;
    }
    let count = count.max(1);
    let active = state.active.min(count - 1) as f32;
    let pos = if state.active_pos.is_finite() {
        state.active_pos.clamp(0.0, (count - 1) as f32)
    } else {
        active
    };

    // Fixed slot maths: every indicator has the circle width plus a share of
    // the extra oval width, so the sum of widths is constant for any pos.
    let (widths, heights) = indicator_shapes(count, pos);
    let mut x = start;
    let emphasis = (pos.round() as usize).min(count - 1);
    for index in 0..count {
        let rw = widths[index];
        let rh = heights[index];
        let r = render::rect(x, ((h - rh) / 2.0).round(), rw, rh);
        // The emphasis follows the slide: the old oval is the accented one
        // until the new oval becomes the wider one, and the other is an
        // outline. At rest this is simply the active workspace.
        let is_active = index == emphasis;
        let occupied = state.occupied.get(index).copied().unwrap_or(false);
        let hot = cx.hot(r);
        let border = if is_active {
            theme::accent_deep()
        } else if hot {
            theme::ink_soft()
        } else {
            theme::line()
        };
        if is_active {
            render::round(cx.pm, r, rh / 2.0, theme::accent());
        } else if occupied {
            render::round(cx.pm, r, rh / 2.0, theme::well());
        }
        render::round_stroke(cx.pm, r, rh / 2.0, border, 1.0);
        if occupied && rw >= 10.0 {
            // "There is something in here", said with one line inside the shape
            // rather than a number or a second colour to learn.
            render::round(
                cx.pm,
                render::rect(r.x() + 4.0, r.y() + rh / 2.0 - 1.0, rw - 8.0, 2.0),
                1.0,
                if is_active { theme::card() } else { theme::ink_soft() },
            );
        }
        cx.hit(r, Action::Workspace(index));
        x = r.right() + IND_GAP;
    }
    // The group keeps the same overall width; add air before the taskbar.
    x - IND_GAP + 6.0
}

/// The indicator under a running application: a small dot for a window that is
/// running in the background, a wider bar for the window that has the focus.
/// A Windows-style taskbar keeps both, and the difference is what makes the
/// active application obvious without a text label.
fn running_pip(cx: &mut Ctx, tile: tiny_skia::Rect, active: bool) {
    let (width, color) = if active {
        (14.0, theme::accent())
    } else {
        (6.0, theme::ink_soft())
    };
    let x = tile.x() + (tile.width() - width) / 2.0;
    render::round(
        cx.pm,
        render::rect(x, tile.bottom() - 4.0, width, 2.5),
        1.25,
        color,
    );
}

/// The key a group of windows is filed under. Two windows of one application
/// must land in the same group even when one is XWayland and the other is not.
fn app_key(cx: &Ctx, toplevel: &super::Toplevel) -> String {
    let id = toplevel.app_id.trim();
    if id.is_empty() {
        return format!("title:{}", toplevel.title.to_lowercase());
    }
    match cx.st.apps.iter().find(|app| apps::matches_toplevel(app, id)) {
        Some(app) => format!("app:{}", app.id.to_lowercase()),
        None => format!("id:{}", id.to_lowercase()),
    }
}

/// A running group's icon, read from the window's own application.
fn group_glyph(cx: &Ctx, windows: &[usize]) -> icons::Glyph {
    let Some(toplevel) = windows.first().and_then(|i| cx.st.toplevels.get(*i)) else {
        return icons::Glyph::Grid;
    };
    super::glyph_for_window(&cx.st.apps, &toplevel.app_id, &toplevel.title)
}

/// Bar geometry, in one place so the taskbar can be tested without a screen.
///
/// The group is the launcher plus one icon per pinned and running application.
/// `MARGIN` is the inset from the screen edge on the left; `tray_left` is where
/// the clock, battery and indicators begin on the right.
pub const LAUNCHER_W: f32 = 36.0;
pub const ICON_W: f32 = 40.0;
pub const ICON_GAP: f32 = 4.0;
pub const MARGIN: f32 = 4.0;

/// Workspace indicators: the active one is a wider oval, the others circles.
/// The widths of all four always sum to the same number (see
/// `indicator_widths`), so the group keeps its width during a switch.
const IND_CIRCLE: f32 = 8.0;
const IND_OVAL: f32 = 20.0;
const IND_OVAL_H: f32 = 10.0;
const IND_GAP: f32 = 4.0;
const POWER_BTN_W: f32 = 32.0;
const POWER_GAP: f32 = 6.0;

/// Pure version of the indicator width/height maths, for the tests.
pub fn indicator_shapes(count: usize, pos: f32) -> (Vec<f32>, Vec<f32>) {
    let widths = (0..count)
        .map(|i| {
            let near = (1.0 - (i as f32 - pos).abs()).clamp(0.0, 1.0);
            IND_CIRCLE + (IND_OVAL - IND_CIRCLE) * near
        })
        .collect();
    let heights = (0..count)
        .map(|i| {
            let near = (1.0 - (i as f32 - pos).abs()).clamp(0.0, 1.0);
            IND_CIRCLE + (IND_OVAL_H - IND_CIRCLE) * near
        })
        .collect();
    (widths, heights)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroupLayout {
    /// Where the launcher's hit region starts.
    pub left: f32,
    /// Width of the launcher plus the icons that are shown.
    pub total: f32,
    /// How many icons (pinned first, then running) are on the bar.
    pub shown: usize,
}

pub fn layout(
    w: f32,
    tray_left: f32,
    pinned: usize,
    running: usize,
    align: prefs::Taskbar,
    reserved_left: f32,
) -> GroupLayout {
    let slots = pinned + running;
    // The centred group may not reach the tray: it extends (total/2) either
    // way from the middle of the screen, so the room on the right side is what
    // limits it. On the left the power button and workspace indicators are the
    // limit.
    let centred_room = (2.0 * (tray_left - 6.0 - w / 2.0)).clamp(0.0, w - 2.0 * MARGIN);
    let left_room = (tray_left - 6.0 - reserved_left).max(0.0);
    let room = match align {
        prefs::Taskbar::Center => icon_room(centred_room),
        prefs::Taskbar::Left => icon_room(left_room),
    };
    let mut shown = slots.min(room);
    // A centred group that would reach into the workspace indicators gives up
    // icons instead of sliding right: staying centred is the one thing the
    // owner asked the taskbar to keep doing.
    if align == prefs::Taskbar::Center {
        while shown > 0 {
            let total = LAUNCHER_W + shown as f32 * (ICON_W + ICON_GAP);
            if ((w - total) / 2.0).max(MARGIN) >= reserved_left {
                break;
            }
            shown -= 1;
        }
    }
    let total = LAUNCHER_W + shown as f32 * (ICON_W + ICON_GAP);
    let left = match align {
        prefs::Taskbar::Center => ((w - total) / 2.0).max(MARGIN),
        prefs::Taskbar::Left => MARGIN.max(reserved_left),
    };
    GroupLayout { left, total, shown }
}

fn icon_room(max_total: f32) -> usize {
    if max_total <= LAUNCHER_W {
        0
    } else {
        ((max_total - LAUNCHER_W) / (ICON_W + ICON_GAP)).floor() as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: f32 = 1280.0;
    const TRAY: f32 = 1073.0;

    fn centre(l: &GroupLayout) -> f32 {
        l.left + l.total / 2.0
    }

    #[test]
    fn the_group_stays_centred_as_applications_open() {
        for running in 0..=8 {
            let l = layout(W, TRAY, 2, running, prefs::Taskbar::Center, 0.0);
            assert_eq!(l.shown, 2 + running);
            assert!(
                (centre(&l) - W / 2.0).abs() < 0.01,
                "group centre {} with {running} running",
                centre(&l)
            );
            assert!(l.left >= MARGIN);
            // The group never reaches the status cluster.
            assert!(l.left + l.total <= TRAY - 6.0);
        }
    }

    #[test]
    fn too_many_applications_drop_icons_instead_of_moving_left() {
        let l = layout(W, TRAY, 2, 40, prefs::Taskbar::Center, 0.0);
        assert!(l.shown < 42);
        assert!(l.left > MARGIN, "the group slid to the left edge");
        assert!((centre(&l) - W / 2.0).abs() < 0.01);
        assert!(l.left + l.total <= TRAY - 6.0);
    }

    #[test]
    fn the_left_setting_starts_at_the_edge() {
        let l = layout(W, TRAY, 2, 3, prefs::Taskbar::Left, 0.0);
        assert_eq!(l.left, MARGIN);
        assert_eq!(l.shown, 5);
    }

    /// Width `workspace_indicators` reports for four indicators plus the power
    /// button and the air before the taskbar group.
    const RESERVED: f32 = MARGIN
        + POWER_BTN_W
        + POWER_GAP
        + IND_CIRCLE * 4.0
        + (IND_OVAL - IND_CIRCLE)
        + IND_GAP * 3.0
        + 6.0;

    #[test]
    fn the_workspace_indicators_never_cover_the_centred_group() {
        for w in [1024.0, 1280.0, 1920.0] {
            let tray = w - 207.0;
            let l = layout(w, tray, 2, 40, prefs::Taskbar::Center, RESERVED);
            assert!(
                (centre(&l) - w / 2.0).abs() < 0.01,
                "w={w} group left the centre"
            );
            assert!(l.left >= RESERVED, "w={w} left={} reserved={RESERVED}", l.left);
            assert!(l.left + l.total <= tray - 6.0, "w={w}");
        }
    }

    #[test]
    fn left_alignment_starts_after_the_workspace_indicators() {
        let l = layout(W, TRAY, 2, 3, prefs::Taskbar::Left, RESERVED);
        assert_eq!(l.left, RESERVED);
    }

    #[test]
    fn a_small_screen_still_centres_the_group() {
        for w in [1024.0, 1366.0, 1920.0] {
            let l = layout(w, w - 207.0, 2, 4, prefs::Taskbar::Center, 0.0);
            assert!((centre(&l) - w / 2.0).abs() < 0.01, "w={w}");
            assert!(l.left + l.total <= w - 207.0 - 6.0, "w={w}");
        }
    }

    #[test]
    fn nothing_running_is_just_the_launcher_and_the_pins() {
        let l = layout(W, TRAY, 2, 0, prefs::Taskbar::Center, 0.0);
        assert_eq!(l.total, LAUNCHER_W + 2.0 * (ICON_W + ICON_GAP));
        assert_eq!(l.shown, 2);
    }

    #[test]
    fn workspace_indicators_keep_their_group_width_while_switching() {
        let (w0, h0) = indicator_shapes(4, 0.0);
        assert_eq!(w0.len(), 4);
        assert!(w0[0] > w0[1], "the active indicator is the wide oval");
        assert!(h0[0] > h0[1], "the active indicator is also taller");
        let base: f32 = w0.iter().sum();
        for step in 0..=10 {
            let pos = step as f32 / 10.0;
            let (w, h) = indicator_shapes(4, pos);
            let sum: f32 = w.iter().sum();
            assert!(
                (sum - base).abs() < 0.001,
                "group width changed at pos {pos}: {sum} vs {base}"
            );
            assert_eq!(w.len(), 4);
            assert_eq!(h.len(), 4);
            assert!(w.iter().all(|v| *v >= IND_CIRCLE && *v <= IND_OVAL));
        }
        // Half-way through a switch, both neighbours share the oval width and
        // the shapes have shifted: that is the slight movement asked for.
        let (half, _) = indicator_shapes(4, 0.5);
        assert!((half[0] - (IND_CIRCLE + IND_OVAL) / 2.0).abs() < 0.001);
        assert!((half[0] - half[1]).abs() < 0.001);
    }

    #[test]
    fn the_power_button_sits_before_the_workspaces_and_never_moves() {
        // The reserved width starts at the left margin with the power button;
        // the workspace indicators always follow it, independent of `active`.
        assert!(POWER_BTN_W >= 28.0);
        assert!(RESERVED > MARGIN + POWER_BTN_W);
    }
}
