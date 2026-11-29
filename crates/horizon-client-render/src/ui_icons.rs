//! The menus' icon set: proper line icons, rasterized once with anti-aliasing.
//!
//! Every icon is described as strokes on a 24x24 grid with a 2-pixel stroke, the grid and weight
//! the Lucide/Feather sets use (ISC/MIT), so the whole interface speaks one visual language. The
//! set is rasterized at 64x64 with 4x4 supersampling into one atlas sheet and drawn scaled, which
//! is what makes them look clean at 8, 12, 16 and 24 pixels instead of the chunky rectangles a
//! hand-rolled procedural glyph gives.
use std::collections::HashMap;

use crate::hud::{HudAtlas, HudBatch, Rect};

/// The sheet's sprite name in the atlas.
pub const SHEET: &str = "horizon/ui-icons";
/// The side of one icon's cell in the sheet, in texels.
pub const CELL: u32 = 64;
/// The sheet's layout: `COLS` icons a row.
pub const COLS: u32 = 8;
/// The sheet's side in texels.
/// The sheet is square: as many cells a side as there are columns, which is what the atlas slot
/// (`hud::slots`) is sized with.
pub const SHEET_SIDE: u32 = CELL * COLS;
const _: () = assert!(NAMES.len() as u32 <= COLS * COLS);
/// Every icon's name, in sheet order.
pub const NAMES: &[&str] = &[
    "search",
    "x",
    "check",
    "plus",
    "play",
    "user",
    "at",
    "calendar",
    "mail",
    "lock",
    "eye",
    "eye_off",
    "globe",
    "refresh",
    "trash",
    "pencil",
    "zap",
    "server",
    "upload",
    "wifi",
    "sparkle",
    "gamepad",
    "user-plus",
    "users",
    "compass",
    "store",
    "settings",
    "power",
    "folder",
    "copy",
    "sword",
    "skull",
    "blocks",
    "alert",
    "home",
    "heart",
    "chevron-right",
    "chevron-left",
    "chevron-down",
    "chevron-up",
    "ellipsis",
    "download",
    "link",
    "shuffle",
    "clock",
    "key",
    "shield",
    "info",
];

/// A point on the 24x24 grid.
pub type P = [f32; 2];

/// One stroke or fill of an icon.
enum Shape {
    /// A polyline.
    Line(Vec<P>),
    /// A full circle, stroked.
    Circle(P, f32),
    /// An arc from `a0` to `a1` degrees, stroked; 0 degrees is +x, 90 is +y (downwards).
    Arc(P, f32, f32, f32),
    /// A rounded rectangle `[x, y, w, h]` with corner radius `r`, stroked.
    Rect([f32; 4], f32),
    /// A closed filled polygon.
    Fill(Vec<P>),
    /// A filled disc.
    Disc(P, f32),
}

/// The stroke width on the 24x24 grid: Lucide's own 2.
const W: f32 = 2.0;

fn at(x: f32, y: f32) -> P {
    [x, y]
}

fn line(points: &[P]) -> Shape {
    Shape::Line(points.to_vec())
}

fn circle(x: f32, y: f32, r: f32) -> Shape {
    Shape::Circle([x, y], r)
}

fn disc(x: f32, y: f32, r: f32) -> Shape {
    Shape::Disc([x, y], r)
}

fn arc(x: f32, y: f32, r: f32, a0: f32, a1: f32) -> Shape {
    Shape::Arc([x, y], r, a0, a1)
}

fn rect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Shape {
    Shape::Rect([x, y, w, h], r)
}

fn fill(points: &[P]) -> Shape {
    Shape::Fill(points.to_vec())
}

/// An ellipse, sampled, so an eye or a meridian reads as a curve.
fn ellipse(x: f32, y: f32, rx: f32, ry: f32) -> Shape {
    let steps = 28;
    let points: Vec<P> = (0..steps)
        .map(|i| {
            let a = i as f32 / steps as f32 * std::f32::consts::TAU;
            at(x + rx * a.cos(), y + ry * a.sin())
        })
        .collect();
    Shape::Line(points)
}

/// The strokes of `name`, on the 24x24 grid.
fn shapes(name: &str) -> Vec<Shape> {
    match name {
        "search" => vec![circle(10.8, 10.8, 6.8), line(&[at(15.8, 15.8), at(20.8, 20.8)])],
        "x" => vec![
            line(&[at(5.8, 5.8), at(18.2, 18.2)]),
            line(&[at(18.2, 5.8), at(5.8, 18.2)]),
        ],
        "check" => vec![line(&[at(4.6, 12.6), at(9.6, 17.6), at(19.4, 6.8)])],
        "plus" => vec![
            line(&[at(12.0, 4.8), at(12.0, 19.2)]),
            line(&[at(4.8, 12.0), at(19.2, 12.0)]),
        ],
        "play" => vec![fill(&[at(7.4, 4.4), at(19.2, 12.0), at(7.4, 19.6)])],
        "user" => vec![circle(12.0, 8.2, 4.0), arc(12.0, 20.8, 6.6, 180.0, 360.0)],
        "at" => vec![circle(12.0, 12.0, 4.0), arc(12.0, 12.0, 8.6, -50.0, 230.0)],
        "calendar" => vec![
            rect(3.6, 5.4, 16.8, 15.2, 2.4),
            line(&[at(3.6, 10.4), at(20.4, 10.4)]),
            line(&[at(8.2, 3.0), at(8.2, 7.4)]),
            line(&[at(15.8, 3.0), at(15.8, 7.4)]),
        ],
        "mail" => vec![
            rect(3.2, 5.4, 17.6, 13.2, 2.4),
            line(&[at(3.8, 7.4), at(12.0, 13.2), at(20.2, 7.4)]),
        ],
        "lock" => vec![
            rect(4.6, 10.8, 14.8, 9.6, 2.4),
            arc(12.0, 10.8, 4.4, 180.0, 360.0),
        ],
        "eye" => vec![ellipse(12.0, 12.0, 9.2, 5.6), circle(12.0, 12.0, 2.8)],
        "eye_off" => vec![
            ellipse(12.0, 12.0, 9.2, 5.6),
            circle(12.0, 12.0, 2.8),
            line(&[at(4.2, 4.2), at(19.8, 19.8)]),
        ],
        "globe" => vec![
            circle(12.0, 12.0, 9.0),
            line(&[at(3.0, 12.0), at(21.0, 12.0)]),
            ellipse(12.0, 12.0, 4.2, 9.0),
        ],
        "refresh" => vec![
            arc(12.0, 12.0, 8.4, 20.0, 300.0),
            fill(&[at(17.6, 2.6), at(20.6, 7.4), at(15.0, 7.0)]),
        ],
        "trash" => vec![
            line(&[at(3.8, 6.4), at(20.2, 6.4)]),
            line(&[at(9.4, 6.4), at(9.4, 3.4), at(14.6, 3.4), at(14.6, 6.4)]),
            rect(5.9, 6.4, 12.2, 14.2, 2.2),
        ],
        "pencil" => vec![
            fill(&[
                at(20.4, 3.6),
                at(20.9, 6.6),
                at(9.4, 18.1),
                at(6.0, 14.7),
                at(17.5, 3.2),
            ]),
            line(&[at(6.0, 14.7), at(3.4, 20.6), at(9.4, 18.1)]),
            line(&[at(16.4, 4.4), at(19.9, 7.9)]),
        ],
        "zap" => vec![fill(&[
            at(13.4, 2.2),
            at(4.4, 13.6),
            at(10.8, 13.6),
            at(10.4, 21.8),
            at(19.6, 10.4),
            at(13.2, 10.4),
        ])],
        "server" => vec![
            rect(3.4, 4.0, 17.2, 7.0, 2.0),
            rect(3.4, 13.0, 17.2, 7.0, 2.0),
            disc(7.2, 7.5, 1.0),
            disc(7.2, 16.5, 1.0),
        ],
        "upload" => vec![
            line(&[at(12.0, 16.6), at(12.0, 4.0)]),
            line(&[at(6.8, 9.2), at(12.0, 4.0), at(17.2, 9.2)]),
            line(&[at(4.0, 19.4), at(20.0, 19.4)]),
        ],
        "download" => vec![
            line(&[at(12.0, 3.6), at(12.0, 16.2)]),
            line(&[at(6.8, 11.0), at(12.0, 16.2), at(17.2, 11.0)]),
            line(&[at(4.0, 19.6), at(20.0, 19.6)]),
        ],
        "wifi" => vec![
            arc(12.0, 18.4, 3.6, 220.0, 320.0),
            arc(12.0, 18.4, 7.6, 220.0, 320.0),
            arc(12.0, 18.4, 11.6, 220.0, 320.0),
            disc(12.0, 19.2, 1.2),
        ],
        "sparkle" => vec![fill(&[
            at(12.0, 2.2),
            at(14.4, 9.6),
            at(21.8, 12.0),
            at(14.4, 14.4),
            at(12.0, 21.8),
            at(9.6, 14.4),
            at(2.2, 12.0),
            at(9.6, 9.6),
        ])],
        "gamepad" => vec![
            rect(3.0, 7.0, 18.0, 10.0, 4.0),
            line(&[at(8.2, 9.8), at(8.2, 14.2)]),
            line(&[at(6.0, 12.0), at(10.4, 12.0)]),
            disc(16.2, 10.8, 1.1),
            disc(18.6, 13.4, 1.1),
        ],
        "user-plus" => vec![
            circle(9.6, 8.2, 3.9),
            arc(9.6, 20.8, 6.4, 180.0, 360.0),
            line(&[at(19.0, 7.6), at(19.0, 13.6)]),
            line(&[at(16.0, 10.6), at(22.0, 10.6)]),
        ],
        "users" => vec![
            circle(9.2, 8.2, 3.7),
            arc(9.2, 20.6, 6.2, 180.0, 360.0),
            circle(17.6, 9.4, 3.0),
            arc(17.6, 20.6, 4.6, 200.0, 340.0),
        ],
        "compass" => vec![
            circle(12.0, 12.0, 9.0),
            fill(&[at(15.9, 8.1), at(13.9, 13.9), at(8.1, 15.9), at(10.1, 10.1)]),
        ],
        "store" => vec![
            line(&[at(3.4, 9.2), at(5.2, 3.8), at(18.8, 3.8), at(20.6, 9.2)]),
            line(&[at(3.4, 9.2), at(20.6, 9.2)]),
            line(&[at(5.6, 9.2), at(5.6, 20.4), at(18.4, 20.4), at(18.4, 9.2)]),
            line(&[at(9.8, 20.4), at(9.8, 13.8), at(14.2, 13.8), at(14.2, 20.4)]),
        ],
        "settings" => {
            let mut out = vec![circle(12.0, 12.0, 3.4)];
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0 + 0.39;
                out.push(line(&[
                    at(12.0 + 5.4 * a.cos(), 12.0 + 5.4 * a.sin()),
                    at(12.0 + 8.2 * a.cos(), 12.0 + 8.2 * a.sin()),
                ]));
            }
            out
        }
        "power" => vec![
            arc(12.0, 12.8, 7.6, -55.0, 235.0),
            line(&[at(12.0, 3.2), at(12.0, 12.4)]),
        ],
        "folder" => vec![line(&[
            at(3.2, 19.6),
            at(3.2, 5.6),
            at(9.4, 5.6),
            at(11.6, 9.0),
            at(20.8, 9.0),
            at(20.8, 19.6),
            at(3.2, 19.6),
        ])],
        "copy" => vec![
            rect(8.6, 8.6, 12.0, 12.0, 2.2),
            line(&[
                at(5.6, 15.4),
                at(4.4, 15.4),
                at(4.4, 4.4),
                at(15.4, 4.4),
                at(15.4, 5.6),
            ]),
        ],
        "sword" => vec![
            fill(&[
                at(20.0, 3.2),
                at(20.8, 6.4),
                at(9.6, 17.6),
                at(6.2, 14.2),
                at(17.4, 3.0),
            ]),
            line(&[at(6.2, 14.2), at(3.4, 20.6), at(9.6, 17.6)]),
        ],
        "skull" => vec![
            circle(12.0, 10.4, 7.6),
            line(&[at(9.4, 17.6), at(9.4, 21.0)]),
            line(&[at(14.6, 17.6), at(14.6, 21.0)]),
            circle(9.6, 10.0, 1.3),
            circle(14.4, 10.0, 1.3),
        ],
        "blocks" => vec![
            rect(3.2, 3.2, 7.6, 7.6, 1.6),
            rect(13.2, 3.2, 7.6, 7.6, 1.6),
            rect(3.2, 13.2, 7.6, 7.6, 1.6),
            rect(13.2, 13.2, 7.6, 7.6, 1.6),
        ],
        "alert" => vec![
            line(&[at(12.0, 3.4), at(21.6, 20.2), at(2.4, 20.2), at(12.0, 3.4)]),
            line(&[at(12.0, 9.4), at(12.0, 14.2)]),
            disc(12.0, 17.0, 1.0),
        ],
        "home" => vec![
            line(&[at(3.4, 10.4), at(12.0, 3.4), at(20.6, 10.4)]),
            line(&[
                at(5.6, 8.8),
                at(5.6, 20.6),
                at(18.4, 20.6),
                at(18.4, 8.8),
            ]),
            line(&[
                at(10.0, 20.6),
                at(10.0, 14.2),
                at(14.0, 14.2),
                at(14.0, 20.6),
            ]),
        ],
        "heart" => vec![
            disc(7.7, 9.6, 4.7),
            disc(16.3, 9.6, 4.7),
            fill(&[at(3.2, 10.8), at(20.8, 10.8), at(12.0, 20.9)]),
        ],
        "chevron-right" => vec![line(&[at(9.2, 4.8), at(16.4, 12.0), at(9.2, 19.2)])],
        "chevron-left" => vec![line(&[at(14.8, 4.8), at(7.6, 12.0), at(14.8, 19.2)])],
        "chevron-down" => vec![line(&[at(4.8, 9.2), at(12.0, 16.4), at(19.2, 9.2)])],
        "chevron-up" => vec![line(&[at(4.8, 14.8), at(12.0, 7.6), at(19.2, 14.8)])],
        "ellipsis" => vec![
            disc(5.6, 12.0, 1.4),
            disc(12.0, 12.0, 1.4),
            disc(18.4, 12.0, 1.4),
        ],
        "link" => vec![
            line(&[at(9.6, 14.4), at(14.4, 9.6)]),
            arc(8.0, 16.0, 4.0, 90.0, 270.0),
            arc(16.0, 8.0, 4.0, 270.0, 450.0),
        ],
        "shuffle" => vec![
            line(&[at(3.4, 6.4), at(8.4, 6.4), at(16.0, 17.6), at(20.4, 17.6)]),
            line(&[at(3.4, 17.6), at(8.4, 17.6), at(16.0, 6.4), at(20.4, 6.4)]),
            fill(&[at(20.6, 4.4), at(20.6, 8.4), at(17.4, 6.4)]),
            fill(&[at(20.6, 15.6), at(20.6, 19.6), at(17.4, 17.6)]),
        ],
        "clock" => vec![circle(12.0, 12.0, 9.0), line(&[at(12.0, 6.8), at(12.0, 12.4), at(16.2, 14.6)])],
        "key" => vec![
            circle(8.2, 15.8, 4.4),
            line(&[at(11.4, 12.6), at(20.0, 4.0)]),
            line(&[at(16.2, 5.2), at(19.0, 8.0)]),
            line(&[at(13.4, 8.0), at(15.8, 10.4)]),
        ],
        "shield" => vec![
            line(&[
                at(12.0, 2.6),
                at(20.4, 6.0),
                at(20.4, 12.0),
                at(12.0, 21.4),
                at(3.6, 12.0),
                at(3.6, 6.0),
                at(12.0, 2.6),
            ]),
            line(&[at(8.8, 12.0), at(11.2, 14.6), at(15.4, 9.6)]),
        ],
        "info" => vec![
            circle(12.0, 12.0, 9.0),
            line(&[at(12.0, 11.0), at(12.0, 16.6)]),
            disc(12.0, 7.8, 1.0),
        ],
        _ => Vec::new(),
    }
}

/// The distance from `p` to the segment `a`-`b`.
fn segment_distance(p: P, a: P, b: P) -> f32 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = dx * dx + dy * dy;
    let t = if len <= f32::EPSILON {
        0.0
    } else {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len).clamp(0.0, 1.0)
    };
    let (qx, qy) = (a[0] + dx * t, a[1] + dy * t);
    ((p[0] - qx).powi(2) + (p[1] - qy).powi(2)).sqrt()
}

/// The signed distance to a rounded rectangle's outline.
fn rounded_rect_distance(p: P, [x, y, w, h]: [f32; 4], r: f32) -> f32 {
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    let (hx, hy) = ((w / 2.0 - r).max(0.0), (h / 2.0 - r).max(0.0));
    let qx = (p[0] - cx).abs() - hx;
    let qy = (p[1] - cy).abs() - hy;
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    outside + qx.max(qy).min(0.0) - r
}

/// Whether `p` is inside the polygon.
fn in_polygon(p: P, points: &[P]) -> bool {
    let mut inside = false;
    let mut j = points.len().wrapping_sub(1);
    for i in 0..points.len() {
        let (a, b) = (points[i], points[j]);
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Whether the point is inside the shape's stroke (or its fill).
fn inside(shape: &Shape, p: P) -> bool {
    match shape {
        Shape::Line(points) => points
            .windows(2)
            .any(|w| segment_distance(p, w[0], w[1]) <= W / 2.0),
        Shape::Fill(points) => in_polygon(p, points),
        Shape::Disc(c, r) => ((p[0] - c[0]).powi(2) + (p[1] - c[1]).powi(2)).sqrt() <= *r,
        Shape::Circle(c, r) => {
            let d = ((p[0] - c[0]).powi(2) + (p[1] - c[1]).powi(2)).sqrt();
            (d - r).abs() <= W / 2.0
        }
        Shape::Rect(rect, r) => rounded_rect_distance(p, *rect, *r).abs() <= W / 2.0,
        Shape::Arc(c, r, a0, a1) => {
            let (dx, dy) = (p[0] - c[0], p[1] - c[1]);
            let d = (dx * dx + dy * dy).sqrt();
            let mut angle = dy.atan2(dx).to_degrees();
            while angle < *a0 {
                angle += 360.0;
            }
            if angle <= *a1 {
                (d - r).abs() <= W / 2.0
            } else {
                let ends: Vec<P> = [*a0, *a1]
                    .iter()
                    .map(|a| {
                        let a = a.to_radians();
                        at(c[0] + r * a.cos(), c[1] + r * a.sin())
                    })
                    .collect();
                segment_distance(p, ends[0], ends[1]) <= W / 2.0
                    || ends.iter().any(|e| {
                        ((p[0] - e[0]).powi(2) + (p[1] - e[1]).powi(2)).sqrt() <= W / 2.0
                    })
            }
        }
    }
}

/// One icon's alpha mask, `CELL` by `CELL`, from 4x4 supersamples per pixel.
fn mask(name: &str) -> Vec<u8> {
    let shapes = shapes(name);
    let mut out = vec![0u8; (CELL * CELL) as usize];
    if shapes.is_empty() {
        return out;
    }
    let scale = CELL as f32 / 24.0;
    let samples = 4;
    for y in 0..CELL {
        for x in 0..CELL {
            let mut hits = 0;
            for sy in 0..samples {
                for sx in 0..samples {
                    let p = at(
                        (x as f32 + (sx as f32 + 0.5) / samples as f32) / scale,
                        (y as f32 + (sy as f32 + 0.5) / samples as f32) / scale,
                    );
                    if shapes.iter().any(|s| inside(s, p)) {
                        hits += 1;
                    }
                }
            }
            out[(y * CELL + x) as usize] = (hits * 255 / (samples * samples)) as u8;
        }
    }
    out
}

/// The whole sheet: white with the masks' coverage in alpha, laid out `COLS` a row.
pub fn sheet() -> (u32, Vec<u8>) {
    let side = SHEET_SIDE;
    let mut pixels = vec![0u8; (side * side * 4) as usize];
    for (i, name) in NAMES.iter().enumerate() {
        let col = i as u32 % COLS;
        let row = i as u32 / COLS;
        let mask = mask(name);
        for y in 0..CELL {
            for x in 0..CELL {
                let alpha = mask[(y * CELL + x) as usize];
                if alpha == 0 {
                    continue;
                }
                let px = col * CELL + x;
                let py = row * CELL + y;
                let at = ((py * side + px) * 4) as usize;
                pixels[at] = 255;
                pixels[at + 1] = 255;
                pixels[at + 2] = 255;
                pixels[at + 3] = alpha;
            }
        }
    }
    (side, pixels)
}

/// The atlas rectangle of an icon, from the sheet's own rectangle.
fn icon_rect(atlas: &HudAtlas, name: &str) -> Option<Rect> {
    let index = NAMES.iter().position(|n| *n == name)?;
    let base = atlas.sprites.get(SHEET)?;
    let cell_u = (base.u1 - base.u0) * CELL as f32 / SHEET_SIDE as f32;
    let cell_v = (base.v1 - base.v0) * CELL as f32 / SHEET_SIDE as f32;
    let col = (index as u32 % COLS) as f32;
    let row = (index as u32 / COLS) as f32;
    Some(Rect {
        u0: base.u0 + col * cell_u,
        v0: base.v0 + row * cell_v,
        u1: base.u0 + (col + 1.0) * cell_u,
        v1: base.v0 + (row + 1.0) * cell_v,
        w: CELL,
        h: CELL,
    })
}

/// Upload the sheet into the atlas once per atlas revision.
/// Draw `name` into `rect`, tinted `color`. `false` when the set has no such icon.
///
/// The sheet is not patched into the atlas at run time: [`crate::hud::HudAtlas`] rasterizes it into
/// its own pixels when it is built, so a renderer made again gets it with the rest of the atlas.
pub fn draw(batch: &mut HudBatch, atlas: &HudAtlas, name: &str, rect: [f32; 4], color: u32) -> bool {
    let Some(icon) = icon_rect(atlas, name) else {
        return false;
    };
    let start = batch.vertices.len();
    batch.rect_uv(rect[0], rect[1], rect[2], rect[3], icon, color);
    // Drawn far smaller than the sheet: sample it linearly or the strokes break up.
    batch.blend_since(start, crate::hud::Blend::Linear);
    true
}

/// Where each icon's cell sits in the sheet, for tests.
pub fn cell_of(name: &str) -> Option<(u32, u32)> {
    let index = NAMES.iter().position(|n| *n == name)? as u32;
    Some((index % COLS, index / COLS))
}

/// The names the set holds, as a lookup table.
pub fn names() -> HashMap<&'static str, usize> {
    NAMES.iter().enumerate().map(|(i, n)| (*n, i)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_has_strokes_and_a_cell_in_the_sheet() {
        for name in NAMES {
            let shapes = shapes(name);
            assert!(!shapes.is_empty(), "{name} has no strokes");
            let mask = mask(name);
            let filled = mask.iter().filter(|a| **a > 8).count();
            assert!(filled > 20, "{name} draws {filled} pixels");
        }
        // The sheet has room for every icon: `COLS` columns and as many rows as columns.
        assert_eq!(SHEET_SIDE, CELL * COLS);
        assert!(NAMES.len() as u32 <= COLS * COLS);
    }

    #[test]
    fn the_sheet_is_white_with_coverage_in_alpha() {
        let (side, pixels) = sheet();
        assert_eq!(side, SHEET_SIDE);
        assert_eq!(pixels.len(), (side * side * 4) as usize);
        assert!(pixels.chunks(4).any(|p| p[3] == 255));
        assert!(pixels.chunks(4).all(|p| p[3] == 0 || (p[0] == 255 && p[1] == 255 && p[2] == 255)));
        // Every icon lands in its own cell, with coverage: no icon is silently left out of the
        // sheet, which is how the first out-of-bounds index slipped through.
        for (i, name) in NAMES.iter().enumerate() {
            let col = i as u32 % COLS;
            let row = i as u32 / COLS;
            let mut lit = 0;
            for y in 0..CELL {
                for x in 0..CELL {
                    let px = col * CELL + x;
                    let py = row * CELL + y;
                    if pixels[((py * side + px) * 4 + 3) as usize] != 0 {
                        lit += 1;
                    }
                }
            }
            assert!(lit > 20, "{name} is blank in its cell ({lit} pixels)");
        }
    }
}
