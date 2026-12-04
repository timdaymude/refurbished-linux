//! The Reawakening OS icon set.
//!
//! Drawn as vectors on a 24×24 unit grid with 1.9-unit round strokes, so the
//! whole set is resolution independent, needs no icon theme package and stays
//! sharp on the low-resolution panels that old laptops actually have.

use std::collections::HashMap;
use std::path::PathBuf;

use tiny_skia::{Color, FillRule, Paint, Path, PathBuilder, Pixmap, Shader, Transform};

use crate::render::{circle, circle_stroke, fill_path, rect, round, round_stroke, stroke_path};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    Brand,
    Grid,
    Search,
    Wifi,
    WifiOff,
    Bluetooth,
    Volume,
    VolumeMute,
    Battery,
    Power,
    Globe,
    Envelope,
    Cloud,
    Chat,
    Doc,
    Folder,
    Terminal,
    Gear,
    Download,
    Check,
    Close,
    ChevronRight,
    Lock,
    Refresh,
    Shield,
    Display,
    Moon,
    Restart,
    Plus,
    Minus,
    Apps,
    Dot,
    Mic,
    Store,
    /// A media player: a play triangle inside a screen.
    Play,
    /// A box with a lid: the archive manager.
    Archive,
    /// Two blades and two handles: cut.
    Scissors,
    /// A board with its clip: copy and paste.
    Clipboard,
}

impl Glyph {
    pub const ALL: [Glyph; 38] = [
        Glyph::Brand,
        Glyph::Grid,
        Glyph::Search,
        Glyph::Wifi,
        Glyph::WifiOff,
        Glyph::Bluetooth,
        Glyph::Volume,
        Glyph::VolumeMute,
        Glyph::Battery,
        Glyph::Power,
        Glyph::Globe,
        Glyph::Folder,
        Glyph::Terminal,
        Glyph::Gear,
        Glyph::Download,
        Glyph::Check,
        Glyph::Close,
        Glyph::ChevronRight,
        Glyph::Lock,
        Glyph::Refresh,
        Glyph::Shield,
        Glyph::Display,
        Glyph::Moon,
        Glyph::Restart,
        Glyph::Plus,
        Glyph::Minus,
        Glyph::Apps,
        Glyph::Dot,
        Glyph::Envelope,
        Glyph::Cloud,
        Glyph::Chat,
        Glyph::Doc,
        Glyph::Mic,
        Glyph::Store,
        Glyph::Play,
        Glyph::Archive,
        Glyph::Scissors,
        Glyph::Clipboard,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Glyph::Brand => "brand",
            Glyph::Grid => "grid",
            Glyph::Search => "search",
            Glyph::Wifi => "wifi",
            Glyph::WifiOff => "wifi-off",
            Glyph::Bluetooth => "bluetooth",
            Glyph::Volume => "volume",
            Glyph::VolumeMute => "volume-mute",
            Glyph::Battery => "battery",
            Glyph::Power => "power",
            Glyph::Globe => "globe",
            Glyph::Envelope => "envelope",
            Glyph::Cloud => "cloud",
            Glyph::Chat => "chat",
            Glyph::Doc => "doc",
            Glyph::Folder => "folder",
            Glyph::Terminal => "terminal",
            Glyph::Gear => "gear",
            Glyph::Download => "download",
            Glyph::Check => "check",
            Glyph::Close => "close",
            Glyph::ChevronRight => "chevron-right",
            Glyph::Lock => "lock",
            Glyph::Refresh => "refresh",
            Glyph::Shield => "shield",
            Glyph::Display => "display",
            Glyph::Moon => "moon",
            Glyph::Restart => "restart",
            Glyph::Plus => "plus",
            Glyph::Minus => "minus",
            Glyph::Apps => "apps",
            Glyph::Dot => "dot",
            Glyph::Mic => "microphone",
            Glyph::Store => "store",
            Glyph::Play => "play",
            Glyph::Archive => "archive",
            Glyph::Scissors => "scissors",
            Glyph::Clipboard => "clipboard",
        }
    }
}

fn arc_path(cx: f32, cy: f32, r: f32, a0: f32, a1: f32) -> Option<Path> {
    if r <= 0.0 {
        return None;
    }
    let (a0, a1) = (a0.to_radians(), a1.to_radians());
    let total = a1 - a0;
    if total.abs() < 0.0001 {
        return None;
    }
    // Cubic segments of at most 90 degrees, the standard kappa approximation
    // (the same construction `circle_path` uses for full circles).
    let segs = (total.abs() / std::f32::consts::FRAC_PI_2).ceil().max(1.0) as usize;
    let step = total / segs as f32;
    let handle = 4.0 / 3.0 * (step / 4.0).tan() * r;
    let mut pb = PathBuilder::new();
    pb.move_to(cx + r * a0.cos(), cy + r * a0.sin());
    for i in 0..segs {
        let s = a0 + step * i as f32;
        let e = s + step;
        let (cs, sn) = (s.cos(), s.sin());
        let (ce, sn2) = (e.cos(), e.sin());
        pb.cubic_to(
            cx + r * cs - handle * sn,
            cy + r * sn + handle * cs,
            cx + r * ce + handle * sn2,
            cy + r * sn2 - handle * ce,
            cx + r * ce,
            cy + r * sn2,
        );
    }
    pb.finish()
}

fn poly(points: &[(f32, f32)], close: bool) -> Option<Path> {
    if points.len() < 2 {
        return None;
    }
    let mut pb = PathBuilder::new();
    pb.move_to(points[0].0, points[0].1);
    for p in &points[1..] {
        pb.line_to(p.0, p.1);
    }
    if close {
        pb.close();
    }
    pb.finish()
}

fn scissors(pm: &mut Pixmap, path: Option<Path>, color: Color, w: f32) {
    if let Some(p) = path {
        stroke_path(pm, &p, color, w);
    }
}

fn brush(pm: &mut Pixmap, path: Option<Path>, color: Color) {
    if let Some(p) = path {
        fill_path(pm, &p, color);
    }
}

/// Draw a glyph scaled into `r`. `stroke` is in 24-grid units (1.9 is the
/// house weight, 2.4 for emphasis).
pub fn draw(pm: &mut Pixmap, g: Glyph, r: tiny_skia::Rect, color: Color, stroke: f32) {
    let s = r.width().min(r.height()) / 24.0;
    if s <= 0.0 {
        return;
    }
    let ox = r.x() + (r.width() - 24.0 * s) / 2.0;
    let oy = r.y() + (r.height() - 24.0 * s) / 2.0;
    let x = |u: f32| ox + u * s;
    let y = |v: f32| oy + v * s;
    let sw = stroke * s;
    // A sub-rect of the icon grid, handy for multi-part glyphs.
    let sub = |a: f32, b: f32, w: f32, h: f32| rect(x(a), y(b), w * s, h * s);

    match g {
        Glyph::Brand => {
            // Reawakening: a sun coming up over a horizon, in the same strokes
            // as the rest of the set. It has to read at 15 px in the bar and at
            // 190 px on the desktop, so it is three shapes and no detail.
            let w = sw * 1.2;
            scissors(pm, arc_path(x(12.0), y(16.2), 6.2 * s, 180.0, 360.0), color, w);
            scissors(pm, poly(&[(x(3.8), y(16.2)), (x(20.2), y(16.2))], false), color, w);
            scissors(pm, poly(&[(x(12.0), y(4.0)), (x(12.0), y(7.0))], false), color, w * 0.85);
            scissors(pm, poly(&[(x(6.1), y(7.4)), (x(8.1), y(9.4))], false), color, w * 0.85);
            scissors(pm, poly(&[(x(17.9), y(7.4)), (x(15.9), y(9.4))], false), color, w * 0.85);
            scissors(pm, poly(&[(x(8.4), y(19.2)), (x(15.6), y(19.2))], false), color, w * 0.6);
        }
        Glyph::Store => {
            // A shopping bag with a download arrow: the application store.
            // Bag body, then the handle above it, then the arrow. Three
            // strokes, so it still reads at 15 px in the bar.
            round_stroke(pm, sub(4.4, 8.1, 15.2, 12.2), 3.0 * s, color, sw * 0.85);
            scissors(pm, arc_path(x(12.0), y(8.1), 3.4 * s, 180.0, 360.0), color, sw * 0.8);
            scissors(pm, poly(&[(x(12.0), y(11.7)), (x(12.0), y(15.9))], false), color, sw * 0.75);
            scissors(
                pm,
                poly(&[(x(10.1), y(14.0)), (x(12.0), y(15.9)), (x(13.9), y(14.0))], false),
                color,
                sw * 0.75,
            );
        }
        Glyph::Grid | Glyph::Apps => {
            for (a, b) in [(3.5, 3.5), (13.5, 3.5), (3.5, 13.5), (13.5, 13.5)] {
                round(pm, sub(a, b, 7.0, 7.0), 2.0 * s, color);
            }
        }
        Glyph::Search => {
            circle_stroke(pm, x(10.5), y(10.5), 6.0 * s, color, sw);
            scissors(pm, poly(&[(x(15.0), y(15.0)), (x(20.0), y(20.0))], false), color, sw);
        }
        Glyph::Wifi => {
            scissors(pm, arc_path(x(12.0), y(19.0), 9.0 * s, 205.0, 335.0), color, sw);
            scissors(pm, arc_path(x(12.0), y(19.0), 5.6 * s, 205.0, 335.0), color, sw);
            brush(pm, arc_path(x(12.0), y(19.0), 2.2 * s, 0.0, 360.0), color);
        }
        Glyph::WifiOff => {
            scissors(pm, arc_path(x(12.0), y(19.0), 9.0 * s, 205.0, 335.0), color, sw);
            brush(pm, arc_path(x(12.0), y(19.0), 2.2 * s, 0.0, 360.0), color);
            scissors(pm, poly(&[(x(4.0), y(4.0)), (x(20.0), y(20.0))], false), color, sw);
        }
        Glyph::Bluetooth => {
            // The rune: a vertical spine plus two diagonals meeting it at the
            // top and bottom, drawn as three separate strokes.
            scissors(
                pm,
                poly(&[(x(12.0), y(2.8)), (x(12.0), y(21.2))], false),
                color,
                sw * 0.95,
            );
            scissors(
                pm,
                poly(&[(x(12.0), y(2.8)), (x(17.2), y(7.2)), (x(7.2), y(15.2))], false),
                color,
                sw * 0.95,
            );
            scissors(
                pm,
                poly(&[(x(12.0), y(21.2)), (x(17.2), y(16.8)), (x(7.2), y(8.8))], false),
                color,
                sw * 0.95,
            );
        }
        Glyph::Volume | Glyph::VolumeMute => {
            let mut pb = PathBuilder::new();
            pb.move_to(x(3.5), y(9.5));
            pb.line_to(x(7.0), y(9.5));
            pb.line_to(x(11.5), y(5.0));
            pb.line_to(x(11.5), y(19.0));
            pb.line_to(x(7.0), y(14.5));
            pb.line_to(x(3.5), y(14.5));
            pb.close();
            brush(pm, pb.finish(), color);
            if g == Glyph::Volume {
                scissors(pm, arc_path(x(13.0), y(12.0), 4.2 * s, -58.0, 58.0), color, sw * 0.9);
                scissors(pm, arc_path(x(13.0), y(12.0), 7.4 * s, -52.0, 52.0), color, sw * 0.9);
            } else {
                scissors(
                    pm,
                    poly(&[(x(15.0), y(9.5)), (x(20.5), y(15.0))], false),
                    color,
                    sw * 0.9,
                );
                scissors(
                    pm,
                    poly(&[(x(20.5), y(9.5)), (x(15.0), y(15.0))], false),
                    color,
                    sw * 0.9,
                );
            }
        }
        Glyph::Battery => {
            round_stroke(pm, sub(2.5, 8.0, 17.0, 8.5), 2.2 * s, color, sw * 0.85);
            round(pm, sub(20.6, 10.5, 1.9, 3.5), 0.8 * s, color);
        }
        Glyph::Power => {
            scissors(pm, arc_path(x(12.0), y(13.0), 7.6 * s, 300.0, 600.0), color, sw);
            scissors(pm, poly(&[(x(12.0), y(3.2)), (x(12.0), y(11.5))], false), color, sw);
        }
        Glyph::Globe => {
            circle_stroke(pm, x(12.0), y(12.0), 8.2 * s, color, sw * 0.9);
            scissors(pm, poly(&[(x(3.8), y(12.0)), (x(20.2), y(12.0))], false), color, sw * 0.8);
            scissors(pm, arc_path(x(12.0), y(12.0), 8.2 * s, -42.0, 42.0), color, sw * 0.5);
            scissors(pm, arc_path(x(12.0), y(12.0), 8.2 * s, 138.0, 222.0), color, sw * 0.5);
            // Upper meridian, the line that makes it read as a globe.
            scissors(pm, arc_path(x(12.0), y(12.0), 4.4 * s, 0.0, 360.0), color, sw * 0.5);
        }
        Glyph::Envelope => {
            round_stroke(pm, sub(2.8, 5.6, 18.4, 12.8), 2.2 * s, color, sw * 0.9);
            scissors(
                pm,
                poly(&[(x(3.6), y(7.4)), (x(12.0), y(13.4)), (x(20.4), y(7.4))], false),
                color,
                sw * 0.9,
            );
        }
        Glyph::Cloud => {
            scissors(pm, poly(&[(x(5.4), y(17.8)), (x(18.6), y(17.8))], false), color, sw * 0.9);
            scissors(pm, arc_path(x(9.6), y(13.4), 4.4 * s, 90.0, 270.0), color, sw * 0.9);
            scissors(pm, arc_path(x(13.4), y(10.6), 4.8 * s, 180.0, 360.0), color, sw * 0.9);
            scissors(pm, arc_path(x(16.0), y(13.4), 4.4 * s, 270.0, 450.0), color, sw * 0.9);
        }
        Glyph::Chat => {
            round_stroke(pm, sub(2.8, 4.6, 18.4, 12.6), 4.6 * s, color, sw * 0.9);
            scissors(
                pm,
                poly(&[(x(7.8), y(17.0)), (x(7.8), y(20.8)), (x(12.2), y(17.0))], false),
                color,
                sw * 0.9,
            );
        }
        Glyph::Doc => {
            round_stroke(pm, sub(5.2, 2.8, 13.6, 18.4), 2.4 * s, color, sw * 0.9);
            for (from, to) in [(8.4, 15.6), (12.0, 15.6), (15.6, 12.6)] {
                scissors(
                    pm,
                    poly(&[(x(8.6), y(from)), (x(to), y(from))], false),
                    color,
                    sw * 0.7,
                );
            }
        }
        Glyph::Folder => {
            let mut pb = PathBuilder::new();
            pb.move_to(x(3.0), y(19.0));
            pb.line_to(x(3.0), y(6.5));
            pb.quad_to(x(3.0), y(5.5), x(4.2), y(5.5));
            pb.line_to(x(9.2), y(5.5));
            pb.line_to(x(11.4), y(8.2));
            pb.line_to(x(19.8), y(8.2));
            pb.quad_to(x(21.0), y(8.2), x(21.0), y(9.4));
            pb.line_to(x(21.0), y(18.0));
            pb.quad_to(x(21.0), y(19.0), x(19.8), y(19.0));
            pb.close();
            scissors(pm, pb.finish(), color, sw * 0.9);
        }
        Glyph::Terminal => {
            round_stroke(pm, sub(2.5, 4.5, 19.0, 15.0), 2.6 * s, color, sw * 0.85);
            scissors(
                pm,
                poly(&[(x(6.5), y(9.5)), (x(9.8), y(12.3)), (x(6.5), y(15.0))], false),
                color,
                sw * 0.85,
            );
            scissors(pm, poly(&[(x(12.0), y(15.2)), (x(16.5), y(15.2))], false), color, sw * 0.85);
        }
        Glyph::Gear => {
            circle_stroke(pm, x(12.0), y(12.0), 7.4 * s, color, sw * 0.85);
            circle_stroke(pm, x(12.0), y(12.0), 3.2 * s, color, sw * 0.85);
            for i in 0..8 {
                let a = (i as f32) * 45.0_f32.to_radians();
                let (c, si) = (a.cos(), a.sin());
                scissors(
                    pm,
                    poly(
                        &[
                            (x(12.0 + c * 6.4), y(12.0 + si * 6.4)),
                            (x(12.0 + c * 9.4), y(12.0 + si * 9.4)),
                        ],
                        false,
                    ),
                    color,
                    sw * 0.85,
                );
            }
        }
        Glyph::Download => {
            scissors(pm, poly(&[(x(12.0), y(3.5)), (x(12.0), y(15.0))], false), color, sw);
            scissors(
                pm,
                poly(&[(x(6.5), y(10.0)), (x(12.0), y(15.5)), (x(17.5), y(10.0))], false),
                color,
                sw,
            );
            scissors(pm, poly(&[(x(4.5), y(20.0)), (x(19.5), y(20.0))], false), color, sw);
        }
        Glyph::Check => {
            scissors(
                pm,
                poly(&[(x(4.5), y(12.5)), (x(9.8), y(18.0)), (x(19.5), y(6.0))], false),
                color,
                sw * 1.1,
            );
        }
        Glyph::Close => {
            scissors(pm, poly(&[(x(6.0), y(6.0)), (x(18.0), y(18.0))], false), color, sw);
            scissors(pm, poly(&[(x(18.0), y(6.0)), (x(6.0), y(18.0))], false), color, sw);
        }
        Glyph::ChevronRight => {
            scissors(
                pm,
                poly(&[(x(9.0), y(4.5)), (x(16.5), y(12.0)), (x(9.0), y(19.5))], false),
                color,
                sw,
            );
        }
        Glyph::Lock => {
            round_stroke(pm, sub(4.8, 10.5, 14.4, 9.6), 2.2 * s, color, sw * 0.85);
            scissors(pm, arc_path(x(12.0), y(10.6), 4.3 * s, 180.0, 360.0), color, sw * 0.85);
        }
        Glyph::Refresh | Glyph::Restart => {
            scissors(pm, arc_path(x(12.0), y(12.0), 7.6 * s, -50.0, 215.0), color, sw);
            let mut pb = PathBuilder::new();
            pb.move_to(x(16.6), y(2.6));
            pb.line_to(x(20.4), y(7.6));
            pb.line_to(x(14.6), y(8.4));
            pb.close();
            brush(pm, pb.finish(), color);
        }
        Glyph::Shield => {
            let mut pb = PathBuilder::new();
            pb.move_to(x(12.0), y(2.6));
            pb.line_to(x(20.0), y(6.0));
            pb.line_to(x(20.0), y(12.0));
            pb.quad_to(x(20.0), y(18.4), x(12.0), y(21.6));
            pb.quad_to(x(4.0), y(18.4), x(4.0), y(12.0));
            pb.line_to(x(4.0), y(6.0));
            pb.close();
            scissors(pm, pb.finish(), color, sw * 0.85);
        }
        Glyph::Display => {
            round_stroke(pm, sub(2.5, 4.0, 19.0, 12.5), 2.2 * s, color, sw * 0.85);
            scissors(
                pm,
                poly(&[(x(9.0), y(20.0)), (x(15.0), y(20.0))], false),
                color,
                sw * 0.85,
            );
            scissors(
                pm,
                poly(&[(x(12.0), y(16.5)), (x(12.0), y(20.0))], false),
                color,
                sw * 0.85,
            );
        }
        Glyph::Moon => {
            // A crescent built from two quadratics: the outer edge bulges to
            // the left, the inner edge follows it less far.
            let mut pb = PathBuilder::new();
            pb.move_to(x(12.0), y(3.2));
            pb.quad_to(x(1.6), y(12.0), x(12.0), y(20.8));
            pb.quad_to(x(8.6), y(12.0), x(12.0), y(3.2));
            pb.close();
            brush(pm, pb.finish(), color);
        }
        Glyph::Plus => {
            scissors(pm, poly(&[(x(12.0), y(5.0)), (x(12.0), y(19.0))], false), color, sw);
            scissors(pm, poly(&[(x(5.0), y(12.0)), (x(19.0), y(12.0))], false), color, sw);
        }
        Glyph::Minus => {
            scissors(pm, poly(&[(x(5.0), y(12.0)), (x(19.0), y(12.0))], false), color, sw);
        }
        Glyph::Dot => {
            circle(pm, x(12.0), y(12.0), 3.4 * s, color);
        }
        Glyph::Play => {
            // A screen with a play triangle in it: a media player, which is
            // what a video player should look like in the taskbar.
            round_stroke(pm, sub(2.6, 4.4, 18.8, 15.2), 2.4 * s, color, sw * 0.85);
            let mut pb = PathBuilder::new();
            pb.move_to(x(10.2), y(8.4));
            pb.line_to(x(16.4), y(12.0));
            pb.line_to(x(10.2), y(15.6));
            pb.close();
            brush(pm, pb.finish(), color);
        }
        Glyph::Archive => {
            // A box with a lid and a handle: an archive, not a folder.
            round_stroke(pm, sub(3.4, 9.0, 17.2, 11.4), 2.0 * s, color, sw * 0.85);
            scissors(pm, poly(&[(x(2.6), y(9.0)), (x(21.4), y(9.0))], false), color, sw);
            scissors(pm, poly(&[(x(8.2), y(6.2)), (x(15.8), y(6.2))], false), color, sw * 0.8);
            scissors(pm, poly(&[(x(12.0), y(2.8)), (x(12.0), y(6.2))], false), color, sw * 0.8);
        }
        Glyph::Scissors => {
            circle_stroke(pm, x(7.0), y(17.6), 2.6 * s, color, sw * 0.85);
            circle_stroke(pm, x(17.0), y(17.6), 2.6 * s, color, sw * 0.85);
            scissors(
                pm,
                poly(&[(x(8.6), y(15.8)), (x(18.4), y(4.2))], false),
                color,
                sw * 0.85,
            );
            scissors(
                pm,
                poly(&[(x(15.4), y(15.8)), (x(5.6), y(4.2))], false),
                color,
                sw * 0.85,
            );
        }
        Glyph::Clipboard => {
            round_stroke(pm, sub(4.6, 4.0, 14.8, 17.4), 2.2 * s, color, sw * 0.85);
            round(pm, sub(8.4, 2.0, 7.2, 4.6), 1.6 * s, color);
            for line in [(9.6, 16.0), (13.0, 16.0), (16.4, 14.4)] {
                scissors(
                    pm,
                    poly(&[(x(8.0), y(line.0)), (x(line.1), y(line.0))], false),
                    color,
                    sw * 0.7,
                );
            }
        }
        Glyph::Mic => {
            // Capsule, cradle and stand: the shape that says "microphone" in
            // the taskbar at 14 px without a filled body.
            round_stroke(pm, sub(8.6, 2.6, 6.8, 11.4), 3.4 * s, color, sw * 0.85);
            scissors(
                pm,
                arc_path(x(12.0), y(10.4), 5.4 * s, 0.0, 180.0),
                color,
                sw * 0.85,
            );
            scissors(
                pm,
                poly(&[(x(12.0), y(15.8)), (x(12.0), y(20.0))], false),
                color,
                sw * 0.85,
            );
            scissors(
                pm,
                poly(&[(x(8.4), y(20.0)), (x(15.6), y(20.0))], false),
                color,
                sw * 0.85,
            );
        }
    }
}

/// Battery with a fill level (0..=1) and optional charging bolt.
pub fn draw_battery(pm: &mut Pixmap, r: tiny_skia::Rect, color: Color, level: f32, charging: bool) {
    let s = r.width().min(r.height()) / 24.0;
    if s <= 0.0 {
        return;
    }
    let ox = r.x() + (r.width() - 24.0 * s) / 2.0;
    let oy = r.y() + (r.height() - 24.0 * s) / 2.0;
    let body = rect(ox + 2.5 * s, oy + 8.0 * s, 17.0 * s, 8.5 * s);
    let fill_color = if level <= 0.15 { crate::theme::clay() } else { color };
    round_stroke(pm, body, 2.2 * s, color, 1.7 * s);
    round(pm, rect(ox + 20.6 * s, oy + 10.5 * s, 1.9 * s, 3.5 * s), 0.8 * s, color);
    let inner_w = (body.width() - 3.4 * s) * level.clamp(0.02, 1.0);
    round(
        pm,
        rect(body.x() + 1.7 * s, body.y() + 1.7 * s, inner_w, body.height() - 3.4 * s),
        1.0 * s,
        fill_color,
    );
    if charging {
        let mut pb = PathBuilder::new();
        pb.move_to(ox + 12.6 * s, oy + 9.0 * s);
        pb.line_to(ox + 8.6 * s, oy + 13.6 * s);
        pb.line_to(ox + 12.0 * s, oy + 13.6 * s);
        pb.line_to(ox + 10.6 * s, oy + 17.6 * s);
        pb.line_to(ox + 15.6 * s, oy + 12.2 * s);
        pb.line_to(ox + 12.2 * s, oy + 12.2 * s);
        pb.close();
        if let Some(p) = pb.finish() {
            let mut paint = Paint::default();
            paint.shader = Shader::SolidColor(crate::theme::card());
            paint.anti_alias = true;
            pm.fill_path(&p, &paint, FillRule::Winding, Transform::identity(), None);
        }
    }
}

/// The pictures an installed application brings with it.
///
/// The drawn set above is the fallback and the look of the shell itself, but a
/// grid that lists *every* application needs the programs' own icons: a Flatpak
/// from the store and a web application Brave installed both ship a PNG in
/// `hicolor` (or point `Icon=` straight at a file). Those are read here once,
/// scaled on the CPU and kept in a small cache — no icon-theme dependency, no
/// cache daemon, and nothing is loaded for an application that is never drawn.
pub struct IconCache {
    /// Keyed by the `Icon=` value and the pixel size it was scaled to, because
    /// a launcher tile and a list row want different sizes and scaling a
    /// pixmap at paint time is both slower and, in tiny-skia, surprising.
    images: HashMap<(String, u32), Option<Pixmap>>,
}

impl Default for IconCache {
    fn default() -> Self {
        Self::new()
    }
}

impl IconCache {
    pub fn new() -> Self {
        Self {
            images: HashMap::new(),
        }
    }

    /// The picture for a desktop entry's `Icon=` value, or `None` when the
    /// machine has no picture for it (the caller draws its glyph instead).
    /// `None` is cached too: a miss must not become a filesystem search per
    /// frame.
    pub fn get(&mut self, icon: &str, px: u32) -> Option<&Pixmap> {
        let key = (icon.to_string(), px.clamp(8, 128));
        if !self.images.contains_key(&key) {
            // An unbounded cache would grow with every store page the user
            // browsed. 128 entries is several screens of icons; past that the
            // next frame reloads only what it shows.
            if self.images.len() > 128 {
                self.images.clear();
            }
            let picture = icon_path(icon).and_then(|path| load_icon(&path, key.1));
            self.images.insert(key.clone(), picture);
        }
        self.images.get(&key).and_then(|image| image.as_ref())
    }
}

/// Where an `Icon=` name lives on this system. Absolute paths (how Brave and
/// some hand-made entries write it) are used as-is; names are looked up in the
/// shared icon directories, in the sizes a launcher tile can actually use.
fn icon_path(icon: &str) -> Option<PathBuf> {
    let icon = icon.trim();
    if icon.is_empty() || icon.ends_with(".svg") {
        // SVG would need a whole renderer; the drawn glyph stands in.
        return None;
    }
    if icon.starts_with('/') {
        let path = PathBuf::from(icon);
        return path.is_file().then_some(path);
    }
    if icon.ends_with(".png") {
        let path = PathBuf::from(icon);
        return path.is_file().then_some(path);
    }
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Some(home) = std::env::var_os("HOME") {
        let home = PathBuf::from(home);
        roots.push(home.join(".local/share/icons"));
        roots.push(home.join(".local/share/flatpak/exports/share/icons"));
    }
    if let Some(data) = std::env::var_os("XDG_DATA_HOME") {
        roots.push(PathBuf::from(data).join("icons"));
    }
    roots.push(PathBuf::from("/var/lib/flatpak/exports/share/icons"));
    roots.push(PathBuf::from("/usr/share/icons"));
    roots.push(PathBuf::from("/usr/share/pixmaps"));
    for root in roots {
        // A bare file in the root covers `/usr/share/pixmaps` and Flatpak's
        // exports layout.
        let plain = root.join(format!("{icon}.png"));
        if plain.is_file() {
            return Some(plain);
        }
        for size in ["512x512", "256x256", "128x128", "64x64", "48x48", "32x32"] {
            let large = root.join("hicolor").join(size).join("apps").join(format!("{icon}.png"));
            if large.is_file() {
                return Some(large);
            }
        }
    }
    None
}

fn load_icon(path: &std::path::Path, px: u32) -> Option<Pixmap> {
    let image = image::ImageReader::open(path).ok()?.decode().ok()?;
    // Scaled once, here, to the size the caller is about to draw it at: the
    // picture is then blitted 1:1. At 40 px a cached icon is 6 KB, so a screen
    // of them costs less than a wallpaper row.
    let image = image.thumbnail(px, px).to_rgba8();
    let (w, h) = image.dimensions();
    let size = tiny_skia::IntSize::from_wh(w, h)?;
    let mut data = Vec::with_capacity((w * h * 4) as usize);
    // tiny-skia stores premultiplied RGBA; the decoder gives straight alpha.
    for pixel in image.pixels() {
        let a = pixel[3] as u32;
        data.push(((pixel[0] as u32 * a + 127) / 255) as u8);
        data.push(((pixel[1] as u32 * a + 127) / 255) as u8);
        data.push(((pixel[2] as u32 * a + 127) / 255) as u8);
        data.push(pixel[3]);
    }
    Pixmap::from_vec(data, size)
}
