//! The application launcher.
//!
//! A centred card over a dimmed desktop: search field, the five shortcuts this
//! image ships, then every installed application in an alphabetical grid that
//! scrolls with the wheel. Typing filters the same catalogue into a list. Web
//! applications Brave installed live in the same grid as local ones, because
//! for the people this system is for they are simply "apps".
//!
//! The catalogue is `crate::apps`: it is the freedesktop desktop entries, so
//! the launcher shows exactly what APT, Flatpak and Brave put on the machine,
//! with nothing hardcoded and nothing that is not installed.

use tiny_skia::Rect;

use crate::apps::{self, App as DesktopApp};
use crate::text::{MEDIUM, REGULAR, SEMIBOLD};
use crate::{icons, render, theme};

use super::widgets::{self, Ctx};
use super::{Action, Focus};

/// Columns in the shortcut row and in the All Applications grid.
pub const COLS: usize = 5;
/// Height of one shortcut tile (icon and one line of name).
const QUICK_H: f32 = 88.0;
/// Height of one grid tile. Smaller than a shortcut so three whole rows fit in
/// the card at 1280×800, which is the common screen on the machines this image
/// is for.
const TILE_H: f32 = 82.0;
const GAP: f32 = 8.0;

/// Where everything sits, in one place: the drawing code and the session's
/// scroll and keyboard handling both ask for this, so a wheel notch and a
/// painted row can never disagree about how many rows are on screen.
pub struct Layout {
    pub card: Rect,
    pub field: Rect,
    pub body: Rect,
    /// The row of five shortcuts (Brave, Files, Settings, Cockpit, Terminal).
    pub quick: Rect,
    /// Top of the "All Applications" heading.
    pub heading: f32,
    /// The scrolling viewport for the grid.
    pub grid: Rect,
}

pub fn layout(w: f32, h: f32) -> Layout {
    let cw = (w - 128.0).clamp(420.0, 800.0);
    let ch = (h - 110.0).clamp(330.0, 560.0);
    let card = render::rect((w - cw) / 2.0, ((h - ch) / 2.0) - 16.0, cw, ch);
    let field = render::rect(card.x() + 18.0, card.y() + 16.0, card.width() - 36.0, 40.0);
    let body = render::rect(
        card.x() + 18.0,
        field.bottom() + 16.0,
        card.width() - 36.0,
        card.bottom() - field.bottom() - 58.0,
    );
    let quick = render::rect(body.x(), body.y(), body.width(), QUICK_H);
    let heading = quick.bottom() + 12.0;
    let grid_top = heading + 16.0 + 8.0;
    // A scrollbar strip on the right is part of the viewport, not of a tile.
    // 14 px, not 8: the owner could not grab a 3 px thumb with a mouse, and a
    // track narrower than the thumb's own width leaves nothing to hit.
    let grid = render::rect(
        body.x(),
        grid_top,
        (body.width() - 14.0).max(0.0),
        (body.bottom() - grid_top).max(0.0),
    );
    Layout {
        card,
        field,
        body,
        quick,
        heading,
        grid,
    }
}

/// How many whole rows of the grid fit in the viewport.
pub fn rows_visible(grid: Rect) -> usize {
    (((grid.height() + GAP) / (TILE_H + GAP)).floor() as usize).max(1)
}

/// Total rows needed for `count` applications.
pub fn rows_total(count: usize) -> usize {
    count.div_ceil(COLS)
}

/// The largest first-row index that still fills the viewport. The session uses
/// the launcher surface's own size, so this is exact for the screen in use.
pub fn max_scroll(w: u32, h: u32, count: usize) -> usize {
    rows_total(count).saturating_sub(rows_visible(layout(w as f32, h as f32).grid))
}

/// The scrollbar's track and thumb for a viewport showing `visible` of `total`
/// rows, starting at `first`. `None` when every row already fits.
///
/// The drawing code and the session both call this, so what the mouse grabs is
/// exactly the strip that is painted, and a drag cannot disagree with the
/// scroll the wheel produces.
pub fn scrollbar(grid: Rect, total: usize, visible: usize, first: usize) -> Option<(Rect, Rect)> {
    if total <= visible {
        return None;
    }
    let track = render::rect(grid.right() + 3.0, grid.y() + 2.0, 11.0, grid.height() - 4.0);
    let thumb_h = (track.height() * visible as f32 / total as f32).max(28.0);
    let last = total - visible;
    let travel = if last > 0 {
        first.min(last) as f32 / last as f32
    } else {
        0.0
    };
    let thumb = render::rect(
        track.x(),
        track.y() + (track.height() - thumb_h) * travel,
        track.width(),
        thumb_h,
    );
    Some((track, thumb))
}

/// The first row the thumb points at when the pointer is at `y`, having taken
/// hold `grab` pixels below the thumb's top edge. A press on the track itself
/// takes hold of the thumb's middle, which is a jump to that place in the list.
pub fn row_at(track: Rect, thumb_h: f32, grab: f32, y: f32, total: usize, visible: usize) -> usize {
    let travel = (track.height() - thumb_h).max(1.0);
    let fraction = ((y - grab - track.y()) / travel).clamp(0.0, 1.0);
    let last = total.saturating_sub(visible);
    (fraction * last as f32).round() as usize
}

pub fn draw(cx: &mut Ctx, w: f32, h: f32) {
    let st = cx.st;
    render::fill(cx.pm, render::rect(0.0, 0.0, w, h), theme::scrim());
    // Clicking the dimmed area (or the card's own background) closes the
    // launcher; child hit regions registered later win over this one.
    cx.hit(render::rect(0.0, 0.0, w, h), Action::LauncherClose);

    let lay = layout(w, h);
    widgets::panel(cx, lay.card);
    cx.hit(lay.card, Action::Nothing);

    // ---- search ----------------------------------------------------------
    widgets::search_field(
        cx,
        lay.field,
        &st.query,
        if st.picking {
            "Search every installed application"
        } else {
            "Search applications, or type a web address"
        },
        st.focus == Focus::Launcher,
    );
    cx.hit(lay.field, Action::Nothing);

    // ---- body ------------------------------------------------------------
    if st.query.is_empty() && !st.picking {
        quick_row(cx, lay.quick);
        applications_grid(cx, &lay);
    } else {
        // The picker and the search list share one layout: the empty query is a
        // match for everything, so an application installed a minute ago is
        // there without restarting anything.
        results_list(cx, lay.body, st.picking);
    }

    // ---- footer ----------------------------------------------------------
    render::hline(
        cx.pm,
        lay.card.x() + 18.0,
        lay.card.bottom() - 34.0,
        lay.card.width() - 36.0,
        theme::line_soft(),
    );
    let hints = if st.picking {
        "Enter  add     type to filter     Esc  close"
    } else {
        "Enter  open     ↑↓  choose     scroll  more     Esc  close"
    };
    cx.t(
        lay.card.x() + 18.0,
        lay.card.bottom() - 32.0,
        28.0,
        hints,
        theme::T_SMALL - 0.5,
        REGULAR,
        theme::ink_faint(),
    );
    let count = if st.picking {
        "Add to desktop".to_string()
    } else {
        format!("{} installed", st.apps.len())
    };
    cx.tr(
        lay.card.right() - 18.0,
        lay.card.bottom() - 32.0,
        28.0,
        &count,
        theme::T_SMALL - 0.5,
        REGULAR,
        theme::ink_faint(),
    );

    if cx.st.launcher_menu.is_some() {
        draw_menu(cx, w, h);
    }
}

/// The shortcuts bar at the top of the card: the pins this image ships. They
/// stay where they always were; everything else is browseable below.
fn quick_row(cx: &mut Ctx, area: Rect) {
    let st = cx.st;
    let pins = st.pinned.clone();
    if pins.is_empty() {
        widgets::empty_state(
            cx,
            area,
            "No pinned applications",
            "Use the launcher to start an application.",
        );
        return;
    }
    let gap = 10.0;
    let tile_w = (area.width() - gap * (COLS as f32 - 1.0)) / COLS as f32;
    for (i, idx) in pins.iter().enumerate().take(COLS) {
        if *idx >= st.apps.len() {
            continue;
        }
        let r = render::rect(
            area.x() + i as f32 * (tile_w + gap),
            area.y(),
            tile_w,
            area.height(),
        );
        let Some(app) = st.apps.get(*idx) else {
            continue;
        };
        tile(cx, r, app, *idx, st.launcher_sel == Some(*idx), true);
    }
}

/// "All Applications": every installed graphical application, alphabetically,
/// in a grid that scrolls a row at a time. Only the rows on screen are drawn,
/// so the cost of the grid does not grow with the number of installed programs
/// and the frame stays the same on a 2 GB machine.
fn applications_grid(cx: &mut Ctx, lay: &Layout) {
    let count = cx.st.apps.len();
    if count == 0 {
        widgets::empty_state(
            cx,
            lay.grid,
            "No applications installed",
            "Applications installed from the store appear here.",
        );
        return;
    }

    let heading = "All Applications".to_string();
    cx.t(
        lay.body.x(),
        lay.heading,
        16.0,
        &heading,
        theme::T_LABEL,
        SEMIBOLD,
        theme::ink(),
    );

    // Alphabetical, and computed once per catalogue change (see
    // `State::app_order`), so a frame never sorts or rebuilds the list. The
    // fallback is for a catalogue built without `reload_apps` (a headless
    // render); it costs one sort, not one per frame.
    let order: Vec<usize> = if cx.st.app_order.len() == count {
        cx.st.app_order.clone()
    } else {
        apps::alphabetical(&cx.st.apps)
    };

    let area = lay.grid;
    let tile_w = (area.width() - GAP * (COLS as f32 - 1.0)) / COLS as f32;
    let total = rows_total(count);
    let visible = rows_visible(area);
    let first = cx.st.launcher_scroll.min(total.saturating_sub(visible));

    for row in 0..visible {
        let index = first + row;
        if index >= total {
            break;
        }
        for col in 0..COLS {
            let Some(idx) = order.get(index * COLS + col).copied() else {
                break;
            };
            let Some(app) = cx.st.apps.get(idx) else {
                break;
            };
            let r = render::rect(
                area.x() + col as f32 * (tile_w + GAP),
                area.y() + row as f32 * (TILE_H + GAP),
                tile_w,
                TILE_H,
            );
            tile(cx, r, app, idx, cx.st.launcher_sel == Some(idx), false);
        }
    }

    // A thumb, only when there is more than one screenful: it is how the grid
    // says "there is more below" without a sentence. Eleven pixels wide, which
    // is a target a mouse or a touchpad can actually grab; the height is kept
    // above one comfortable click as well. The whole track is a hit region, so
    // the pointer can hold the thumb and drag it; the session does the rest.
    if let Some((track, thumb)) = scrollbar(area, total, visible, first) {
        render::round(cx.pm, track, 5.5, theme::line_soft());
        render::round(cx.pm, thumb, 5.5, theme::ink_faint());
        // The clickable strip is a little wider than the painted one: an 11 px
        // bar is easy to miss by a pixel, and the padding stays outside the
        // grid's tiles, so nothing else loses its click.
        let target = render::rect(
            track.x() - 3.0,
            track.y() - 2.0,
            track.width() + 6.0,
            track.height() + 4.0,
        );
        cx.hit(target, Action::LauncherScrollbar);
    }
}

fn tile(cx: &mut Ctx, r: Rect, app: &DesktopApp, idx: usize, selected: bool, quick: bool) {
    let hot = cx.hot(r) || selected;
    let is_hero = app.name.eq_ignore_ascii_case("brave");
    let base = if app.is_web() { theme::accent_soft() } else { theme::well() };
    render::round(
        cx.pm,
        r,
        theme::RADIUS,
        if hot { theme::mix(base, theme::accent(), 0.12) } else { base },
    );
    if hot {
        render::round_stroke(
            cx.pm,
            r,
            theme::RADIUS,
            theme::accent(),
            if selected { 2.0 } else { 1.0 },
        );
    }
    let side = if quick { 40.0 } else { 38.0 };
    let icon_sq = render::rect(
        r.x() + (r.width() - side) / 2.0,
        r.y() + if quick { 10.0 } else { 7.0 },
        side,
        side,
    );
    // The application's own picture when the machine has one (a Flatpak from
    // the store, a web application Brave installed), otherwise the Reawakening
    // glyph on its chip, exactly as before.
    if !cx.app_picture(&app.icon, icon_sq) {
        let (bg, fg) = if is_hero && quick {
            (theme::accent(), theme::card())
        } else if app.is_web() {
            (theme::card(), theme::accent_deep())
        } else {
            (theme::mix(theme::well(), theme::ink_faint(), 0.12), theme::ink())
        };
        render::round(cx.pm, icon_sq, 10.0, bg);
        icons::draw(
            cx.pm,
            super::glyph_for(app),
            render::rect(icon_sq.x() + 9.0, icon_sq.y() + 9.0, side - 18.0, side - 18.0),
            fg,
            1.9,
        );
    }
    let label_w = r.width() - 10.0;
    let label = cx.ellip(&app.name, theme::T_SMALL, MEDIUM, label_w);
    cx.tc(
        r.x() + 5.0,
        label_w,
        icon_sq.bottom() + 5.0,
        18.0,
        &label,
        theme::T_SMALL,
        MEDIUM,
        theme::ink(),
    );
    cx.hit(r, Action::Launch(idx));
}

fn results_list(cx: &mut Ctx, area: Rect, picking: bool) {
    let st = cx.st;
    let results = apps::search(&st.apps, &st.query);
    if results.is_empty() {
        widgets::empty_state(
            cx,
            area,
            &format!("Nothing installed matches “{}”", st.query),
            "Try a different name, or search the web.",
        );
        let btn = render::rect(
            area.x() + area.width() / 2.0 - 90.0,
            area.y() + area.height() * 0.68,
            180.0,
            32.0,
        );
        widgets::button(cx, btn, "Search the web", widgets::Style::Primary, Action::SearchWeb);
        return;
    }

    let row_h = 42.0;
    let max_rows = ((area.height() - 42.0) / row_h).floor().max(1.0) as usize;
    for (i, idx) in results.iter().take(max_rows).enumerate() {
        let Some(app) = st.apps.get(*idx) else {
            continue;
        };
        let r = render::rect(area.x(), area.y() + i as f32 * row_h, area.width(), row_h - 2.0);
        let action = if picking {
            Action::LauncherAdd(*idx)
        } else {
            Action::Launch(*idx)
        };
        widgets::list_row(
            cx,
            r,
            super::glyph_for(app),
            &app.name,
            &app.comment,
            st.launcher_sel == Some(*idx),
            action,
        );
    }

    if picking {
        return;
    }

    // Always offer the web as the last resort, Windows-style.
    let y = area.bottom() - 40.0;
    let r = render::rect(area.x(), y, area.width(), 38.0);
    let hot = cx.hot(r);
    if hot {
        render::round(cx.pm, r, theme::RADIUS_SM, theme::line_soft());
    }
    let q = cx.ellip(&st.query, theme::T_BODY, REGULAR, area.width() - 200.0);
    let label = format!("Search the web for “{q}”");
    cx.t(r.x() + 34.0, r.y(), r.height(), &label, theme::T_BODY, MEDIUM, theme::accent_deep());
    icons::draw(
        cx.pm,
        icons::Glyph::Globe,
        render::rect(r.x() + 9.0, r.y() + 11.0, 16.0, 16.0),
        theme::accent_deep(),
        1.9,
    );
    cx.hit(r, Action::SearchWeb);
}

/// The launcher's right-click menu: open the application, pin it to (or unpin
/// it from) the taskbar, or put a shortcut on the desktop. The pin is the
/// taskbar's own list — the same one the bar draws — so this adds no second
/// pinning system. The shortcut is the application's own desktop entry, so a
/// Flatpak launches through `flatpak run`, not a guessed binary.
fn draw_menu(cx: &mut Ctx, w: f32, h: f32) {
    let Some(menu) = cx.st.launcher_menu else {
        return;
    };
    let Some(app) = cx.st.apps.get(menu.app) else {
        return;
    };
    // A press anywhere outside the menu closes it; the menu's own rows are
    // registered afterwards and win over this region.
    cx.hit(render::rect(0.0, 0.0, w, h), Action::LauncherMenuClose);

    let pinned = cx.st.taskbar.contains(&menu.app);
    let pin_label = if pinned {
        "Unpin from Taskbar"
    } else {
        "Pin to Taskbar"
    };
    let items = [
        ("Open".to_string(), icons::Glyph::ChevronRight, Action::Launch(menu.app)),
        (
            pin_label.to_string(),
            if pinned { icons::Glyph::Minus } else { icons::Glyph::Plus },
            Action::LauncherPin(menu.app),
        ),
        (
            "Add to Desktop".to_string(),
            icons::Glyph::Plus,
            Action::LauncherAdd(menu.app),
        ),
    ];
    let row_h = 32.0;
    let pad = 6.0;
    let header = 22.0;
    let mut width = 200.0f32;
    for (label, _, _) in &items {
        width = width.max(cx.measure(label, theme::T_SMALL, MEDIUM) + 62.0);
    }
    width = width.max(cx.measure(&app.name, theme::T_SMALL, MEDIUM) + 24.0);
    let width = width.min(w - 16.0);
    let height = pad * 2.0 + header + row_h * items.len() as f32;
    let x = menu.x.min(w - width - 8.0).max(8.0);
    let y = menu.y.min(h - height - 8.0).max(8.0);
    let card = render::rect(x, y, width, height);
    widgets::panel(cx, card);
    cx.hit(card, Action::Nothing);
    let title = cx.ellip(&app.name, theme::T_SMALL, MEDIUM, card.width() - 20.0);
    cx.t(
        card.x() + 10.0,
        card.y() + pad,
        header,
        &title,
        theme::T_SMALL,
        MEDIUM,
        theme::ink_faint(),
    );

    for (i, (label, glyph, action)) in items.iter().enumerate() {
        let row = render::rect(
            card.x() + pad,
            card.y() + pad + header + i as f32 * row_h,
            card.width() - pad * 2.0,
            row_h - 2.0,
        );
        let hot = cx.hot(row);
        if hot {
            render::round(cx.pm, row, theme::RADIUS_SM, theme::accent_soft());
        }
        icons::draw(
            cx.pm,
            *glyph,
            render::rect(row.x() + 9.0, row.y() + 8.0, 15.0, 15.0),
            if hot { theme::accent_deep() } else { theme::ink_soft() },
            1.9,
        );
        let shown = cx.ellip(label, theme::T_SMALL, MEDIUM, row.width() - 42.0);
        cx.t(
            row.x() + 32.0,
            row.y(),
            row.height(),
            &shown,
            theme::T_SMALL,
            MEDIUM,
            theme::ink(),
        );
        cx.hit(row, action.clone());
    }
}

/// Human-readable application count used by the footer of other panels.
pub fn describe(app: &DesktopApp) -> String {
    if let Some(url) = &app.web {
        format!("Web application · {url}")
    } else {
        format!("{} · {}", app.name, app.command_line())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(id: &str, name: &str) -> DesktopApp {
        DesktopApp {
            id: id.into(),
            name: name.into(),
            exec: name.to_lowercase(),
            comment: String::new(),
            ..Default::default()
        }
    }

    #[test]
    fn the_grid_is_alphabetical_and_shows_every_application() {
        let mut app_state = crate::ui::App::new();
        app_state.st.apps = vec![
            app("a", "Zebra"),
            app("b", "Brave"),
            app("c", "Mousepad"),
            app("d", "VLC media player"),
        ];
        app_state.st.pinned = vec![1];
        app_state.st.launcher_open = true;
        let (_, hits) = app_state.render(crate::ui::Surface::Launcher, 1280, 800);
        // Every application is clickable, whatever its name.
        for index in 0..4 {
            assert!(
                hits.iter().any(|(_, a)| matches!(a, Action::Launch(i) if *i == index)),
                "application {index} must be in the grid"
            );
        }
        // The five shortcuts keep their places at the top of the card.
        let lay = layout(1280.0, 800.0);
        let quick_hits: Vec<_> = hits
            .iter()
            .filter(|(rect, action)| {
                matches!(action, Action::Launch(_))
                    && rect.y() >= lay.quick.y()
                    && rect.bottom() <= lay.quick.bottom() + 1.0
            })
            .collect();
        assert_eq!(quick_hits.len(), 1, "one pinned application in the shortcut row");
        // The grid starts below the heading, inside the card.
        let grid_hits = hits.iter().filter(|(rect, action)| {
            matches!(action, Action::Launch(_)) && rect.y() >= lay.grid.y()
        });
        assert!(grid_hits.count() >= 4);
        assert!(lay.grid.bottom() <= lay.card.bottom());
    }

    #[test]
    fn a_typed_query_filters_the_catalogue_instead_of_the_grid() {
        let mut state = crate::ui::App::new();
        state.st.apps = vec![app("a", "Zebra"), app("b", "Brave"), app("c", "Mousepad")];
        state.st.app_order = apps::alphabetical(&state.st.apps);
        state.st.launcher_open = true;
        state.st.query = "mou".into();
        let (_, hits) = state.render(crate::ui::Surface::Launcher, 1280, 800);
        let launched: Vec<usize> = hits
            .iter()
            .filter_map(|(_, action)| match action {
                Action::Launch(index) => Some(*index),
                _ => None,
            })
            .collect();
        assert_eq!(launched, vec![2], "only the match; the web row is SearchWeb");
        assert!(hits.iter().any(|(_, action)| matches!(action, Action::SearchWeb)));
        // The keyboard selection is what Enter uses, and it walks the results.
        let order = state.launcher_order();
        assert_eq!(order, vec![2]);
    }

    #[test]
    fn the_right_click_menu_offers_the_taskbar_pin() {
        let mut state = crate::ui::App::new();
        state.st.apps = vec![app("a", "Zebra"), app("b", "VLC media player")];
        state.st.app_order = apps::alphabetical(&state.st.apps);
        state.st.taskbar = vec![1];
        state.st.launcher_open = true;
        state.st.launcher_menu = Some(crate::ui::LauncherMenu {
            app: 1,
            x: 400.0,
            y: 300.0,
        });
        let (_, hits) = state.render(crate::ui::Surface::Launcher, 1280, 800);
        assert!(
            hits.iter().any(|(_, action)| matches!(action, Action::LauncherPin(1))),
            "a pinned application must offer the same toggle (it reads Unpin)"
        );
        assert!(hits
            .iter()
            .any(|(_, action)| matches!(action, Action::LauncherAdd(1))));
    }

    #[test]
    fn an_installed_icon_is_painted_inside_its_own_tile() {
        // A 32×32 picture, the way a Flatpak or a Brave web application ships
        // one. It must land in the tile's icon box, not somewhere else on the
        // screen: tiny-skia scales a pixmap about its own origin, so a scaled
        // blit used to paint these hundreds of pixels away.
        let dir = std::env::temp_dir().join(format!("refurb-icon-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("red.png");
        let mut picture = image::RgbaImage::new(32, 32);
        for pixel in picture.pixels_mut() {
            *pixel = image::Rgba([220, 40, 40, 255]);
        }
        picture.save(&path).unwrap();

        let mut state = crate::ui::App::new();
        let mut red = app("red", "Red App");
        red.icon = path.to_string_lossy().to_string();
        state.st.apps = vec![red];
        state.st.app_order = apps::alphabetical(&state.st.apps);
        state.st.launcher_open = true;
        let (pm, hits) = state.render(crate::ui::Surface::Launcher, 1280, 800);
        let (tile, _) = hits
            .iter()
            .filter(|(_, action)| matches!(action, Action::Launch(0)))
            .next_back()
            .expect("the application must have a tile");
        let x = (tile.x() + tile.width() / 2.0) as u32;
        let y = (tile.y() + 7.0 + 19.0) as u32;
        let pixel = pm.pixel(x, y).expect("inside the pixmap");
        assert!(
            pixel.red() > 150 && pixel.green() < 100,
            "the icon should be red inside its tile, got {pixel:?}"
        );
        // Nothing was painted over the top-left corner of the screen, where a
        // mis-scaled picture used to end up.
        let corner = pm.pixel(4, 4).expect("inside the pixmap");
        assert!(corner.alpha() > 0, "the scrim is drawn there, not an icon");
        assert!(
            corner.red() < 150,
            "no application icon belongs in the corner of the screen"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_scrollbar_thumb_follows_the_fraction_of_the_list_on_screen() {
        let lay = layout(1280.0, 800.0);
        let visible = rows_visible(lay.grid);
        let total = 40;
        // Nothing to drag when every row fits.
        assert!(scrollbar(lay.grid, visible, visible, 0).is_none());

        let (track, thumb) = scrollbar(lay.grid, total, visible, 0).expect("a list longer than the grid");
        assert!(track.width() > 6.0, "the track is wide enough to grab");
        assert!(thumb.height() >= 28.0, "the thumb is at least one comfortable click");
        assert_eq!(thumb.y(), track.y(), "at the top of the list the thumb is at the top");
        assert!(thumb.bottom() <= track.bottom() + 0.5);

        let last = total - visible;
        let (_, at_end) = scrollbar(lay.grid, total, visible, last).unwrap();
        assert!(
            (at_end.bottom() - track.bottom()).abs() < 0.5,
            "at the last row the thumb sits at the bottom"
        );
    }

    #[test]
    fn a_press_on_the_scrollbar_is_a_scrollbar_press() {
        // The painted strip and the clickable strip are the same rectangle: a
        // press anywhere on the track must reach the session, not the card.
        let mut state = crate::ui::App::new();
        state.st.apps = (0..25).map(|i| app("a", &format!("App {i:02}"))).collect();
        state.st.app_order = apps::alphabetical(&state.st.apps);
        state.st.launcher_open = true;
        let (_, hits) = state.render(crate::ui::Surface::Launcher, 1280, 800);
        let lay = layout(1280.0, 800.0);
        let (track, _) = scrollbar(lay.grid, rows_total(25), rows_visible(lay.grid), 0)
            .expect("25 applications do not fit");
        eprintln!("track {track:?} grid {:?}", lay.grid);
        let resolve = |x: f32, y: f32| {
            hits.iter()
                .rev()
                .find(|(r, _)| crate::render::contains(*r, x, y))
                .map(|(_, a)| a.clone())
        };
        let x = track.x() + track.width() / 2.0;
        assert_eq!(
            resolve(x, track.y() + 12.0),
            Some(Action::LauncherScrollbar)
        );
        assert_eq!(
            resolve(x, track.bottom() - 12.0),
            Some(Action::LauncherScrollbar)
        );
        // The wheel and the arrow keys are untouched: the grid is still a tile.
        assert!(matches!(
            resolve(lay.grid.x() + 40.0, lay.grid.y() + 40.0),
            Some(Action::Launch(_))
        ));
    }

    #[test]
    fn a_drag_maps_the_pointer_back_to_a_row_of_the_list() {
        let lay = layout(1280.0, 800.0);
        let visible = rows_visible(lay.grid);
        let total = 40;
        let last = total - visible;
        let (track, thumb) = scrollbar(lay.grid, total, visible, 0).unwrap();
        // Grabbing the thumb where it is and dragging to the bottom reaches the
        // last row; dragging back to the top returns to the first.
        assert_eq!(row_at(track, thumb.height(), 0.0, track.y(), total, visible), 0);
        assert_eq!(
            row_at(track, thumb.height(), 0.0, track.bottom(), total, visible),
            last
        );
        // A press below the thumb takes hold of its middle, so the thumb lands
        // centred on the pointer instead of jumping by its own height.
        let middle = thumb.height() / 2.0;
        let row = row_at(track, thumb.height(), middle, track.y() + track.height() / 2.0, total, visible);
        assert_eq!(row, (last + 1) / 2, "halfway down the track is halfway down the list");
    }

    #[test]
    fn scrolling_past_the_last_row_is_not_possible() {
        // 40 applications over 3 visible rows: 8 rows in all.
        assert_eq!(max_scroll(1280, 800, 40), rows_total(40) - rows_visible(layout(1280.0, 800.0).grid));
        assert_eq!(max_scroll(1280, 800, 3), 0);
        assert_eq!(max_scroll(1280, 800, 0), 0);
        assert!(rows_visible(layout(1280.0, 800.0).grid) >= 2);
    }
}
