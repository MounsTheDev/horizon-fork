//! Small vector icons for Horizon's menus, drawn from the HUD batch's own primitives: the mockups
//! ask for search magnifiers, locks, globes and so on, and the game ships no such atlas. Every
//! shape is an outline of a 16 x 16 box, so an icon of any size stays crisp.

use crate::hud::{HudAtlas, HudBatch};

/// A thick line between two points, as the quad around it.
fn line(batch: &mut HudBatch, atlas: &HudAtlas, a: [f32; 2], b: [f32; 2], t: f32, color: u32) {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = (dx * dx + dy * dy).sqrt().max(0.001);
    let (nx, ny) = (-dy / len * t / 2.0, dx / len * t / 2.0);
    batch.fill_quad(
        atlas,
        [
            [a[0] + nx, a[1] + ny],
            [b[0] + nx, b[1] + ny],
            [b[0] - nx, b[1] - ny],
            [a[0] - nx, a[1] - ny],
        ],
        color,
    );
}

/// A ring segment, from `from` to `to` (radians, clockwise from 3 o'clock).
fn ring(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    c: [f32; 2],
    r: f32,
    t: f32,
    from: f32,
    to: f32,
    color: u32,
) {
    let steps = ((to - from).abs() / 0.18).ceil().max(1.0) as usize;
    let mut prev = [c[0] + r * from.cos(), c[1] + r * from.sin()];
    for i in 1..=steps {
        let a = from + (to - from) * i as f32 / steps as f32;
        let next = [c[0] + r * a.cos(), c[1] + r * a.sin()];
        line(batch, atlas, prev, next, t, color);
        prev = next;
    }
}

/// A filled disc of `r`.
fn disc(batch: &mut HudBatch, atlas: &HudAtlas, c: [f32; 2], r: f32, color: u32) {
    batch.fill_disc(atlas, c, r, color);
}

/// A rounded rectangle outline of thickness `t`.
fn outline(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    [x, y, w, h]: [f32; 4],
    t: f32,
    color: u32,
) {
    batch.fill(atlas, x, y, w, t, color);
    batch.fill(atlas, x, y + h - t, w, t, color);
    batch.fill(atlas, x, y, t, h, color);
    batch.fill(atlas, x + w - t, y, t, h, color);
}

/// A triangle with two corners at `a` and `b` and the third at `c`.
fn triangle(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    a: [f32; 2],
    b: [f32; 2],
    c: [f32; 2],
    color: u32,
) {
    batch.fill_quad(atlas, [a, b, c, c], color);
}

/// Draw `name` in `rect` (a square box: the smaller side is the glyph's size) in `color`.
///
/// Unknown names draw nothing, so a typo leaves a gap rather than panicking in a menu.
pub fn draw(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    name: &str,
    [x, y, w, h]: [f32; 4],
    color: u32,
) {
    let size = w.min(h);
    if size <= 1.0 {
        return;
    }
    // The rasterized set (ui_icons) first: anti-aliased lines at any size, one quad each.
    if crate::ui_icons::draw(batch, atlas, name, [x, y, w, h], color) {
        return;
    }
    // A 16 x 16 box scaled to `size`, with a thickness that follows it.
    let u = size / 16.0;
    let at = |px: f32, py: f32| [x + (w - size) / 2.0 + px * u, y + (h - size) / 2.0 + py * u];
    let t = (u * 1.6).max(1.0);
    let c = at(8.0, 8.0);
    match name {
        "search" => {
            ring(batch, atlas, at(7.0, 7.0), 5.0 * u, t, 0.0, std::f32::consts::TAU, color);
            line(batch, atlas, at(10.6, 10.6), at(14.0, 14.0), t, color);
        }
        "x" => {
            line(batch, atlas, at(4.0, 4.0), at(12.0, 12.0), t, color);
            line(batch, atlas, at(12.0, 4.0), at(4.0, 12.0), t, color);
        }
        "check" => {
            line(batch, atlas, at(3.0, 8.5), at(6.5, 12.0), t, color);
            line(batch, atlas, at(6.5, 12.0), at(13.0, 4.0), t, color);
        }
        "plus" => {
            line(batch, atlas, at(8.0, 3.0), at(8.0, 13.0), t, color);
            line(batch, atlas, at(3.0, 8.0), at(13.0, 8.0), t, color);
        }
        "play" => triangle(batch, atlas, at(4.5, 3.0), at(4.5, 13.0), at(13.0, 8.0), color),
        "user" => {
            disc(batch, atlas, at(8.0, 5.5), 3.0 * u, color);
            ring(batch, atlas, at(8.0, 14.5), 5.4 * u, t, std::f32::consts::PI + 0.35, 0.35 * 0.0 + 2.0 * std::f32::consts::PI - 0.35, color);
        }
        "at" => {
            ring(batch, atlas, at(8.0, 8.0), 4.6 * u, t, 0.0, std::f32::consts::TAU, color);
            line(batch, atlas, at(12.0, 12.5), at(12.0, 8.0), t, color);
        }
        "calendar" => {
            let r = [x + 2.5 * u, y + 4.0 * u, 11.0 * u, 9.0 * u];
            outline(batch, atlas, r, t, color);
            batch.fill(atlas, r[0], r[1] + 3.0 * u, r[2], t, color);
            line(batch, atlas, at(6.0, 2.0), at(6.0, 4.5), t, color);
            line(batch, atlas, at(10.0, 2.0), at(10.0, 4.5), t, color);
        }
        "mail" => {
            let r = [x + 2.0 * u, y + 4.5 * u, 12.0 * u, 8.0 * u];
            outline(batch, atlas, r, t, color);
            line(batch, atlas, at(2.4, 5.0), at(8.0, 9.5), t, color);
            line(batch, atlas, at(13.6, 5.0), at(8.0, 9.5), t, color);
        }
        "lock" => {
            let r = [x + 3.0 * u, y + 7.0 * u, 10.0 * u, 7.5 * u];
            outline(batch, atlas, r, t, color);
            ring(batch, atlas, at(8.0, 7.0), 3.0 * u, t, std::f32::consts::PI, std::f32::consts::TAU, color);
        }
        "globe" => {
            ring(batch, atlas, c, 6.2 * u, t, 0.0, std::f32::consts::TAU, color);
            line(batch, atlas, at(1.8, 8.0), at(14.2, 8.0), t * 0.8, color);
            ring(batch, atlas, c, 6.2 * u, t * 1.4, -1.2, 1.2, color);
            ring(batch, atlas, c, 6.2 * u, t * 1.4, std::f32::consts::PI - 1.2, std::f32::consts::PI + 1.2, color);
        }
        "refresh" => {
            ring(
                batch,
                atlas,
                c,
                5.4 * u,
                t,
                -0.6,
                2.0 * std::f32::consts::PI - 0.9,
                color,
            );
            triangle(batch, atlas, at(10.0, 1.6), at(14.0, 4.4), at(10.0, 6.2), color);
        }
        "trash" => {
            line(batch, atlas, at(3.0, 4.5), at(13.0, 4.5), t, color);
            line(batch, atlas, at(6.5, 2.4), at(9.5, 2.4), t, color);
            outline(batch, atlas, [x + 4.2 * u, y + 5.5 * u, 7.6 * u, 8.0 * u], t, color);
            line(batch, atlas, at(7.0, 7.5), at(7.0, 11.5), t * 0.7, color);
            line(batch, atlas, at(9.0, 7.5), at(9.0, 11.5), t * 0.7, color);
        }
        "pencil" => {
            line(batch, atlas, at(11.5, 3.0), at(13.0, 4.5), t, color);
            line(batch, atlas, at(3.0, 13.0), at(11.0, 5.0), t * 1.5, color);
            line(batch, atlas, at(3.0, 13.0), at(5.0, 12.4), t * 0.8, color);
        }
        "zap" => {
            line(batch, atlas, at(9.0, 2.0), at(5.0, 9.0), t * 1.6, color);
            line(batch, atlas, at(5.0, 9.0), at(8.2, 9.0), t * 1.6, color);
            line(batch, atlas, at(8.2, 9.0), at(6.6, 14.0), t * 1.6, color);
        }
        "server" => {
            outline(batch, atlas, [x + 2.0 * u, y + 3.0 * u, 12.0 * u, 4.4 * u], t, color);
            outline(batch, atlas, [x + 2.0 * u, y + 9.0 * u, 12.0 * u, 4.4 * u], t, color);
            disc(batch, atlas, at(11.6, 5.2), 0.9 * u, color);
            disc(batch, atlas, at(11.6, 11.2), 0.9 * u, color);
        }
        "upload" => {
            line(batch, atlas, at(8.0, 12.0), at(8.0, 3.5), t, color);
            line(batch, atlas, at(4.5, 7.0), at(8.0, 3.5), t, color);
            line(batch, atlas, at(11.5, 7.0), at(8.0, 3.5), t, color);
            line(batch, atlas, at(3.0, 13.5), at(13.0, 13.5), t, color);
        }
        "wifi" => {
            ring(batch, atlas, at(8.0, 13.0), 3.0 * u, t, -2.2, -0.94, color);
            ring(batch, atlas, at(8.0, 14.5), 6.0 * u, t, -2.0, -1.14, color);
            disc(batch, atlas, at(8.0, 12.6), 1.1 * u, color);
        }
        "sparkle" => {
            line(batch, atlas, at(8.0, 2.0), at(8.0, 9.5), t * 1.4, color);
            line(batch, atlas, at(4.2, 5.8), at(11.8, 5.8), t * 1.4, color);
            disc(batch, atlas, at(11.6, 11.6), 1.4 * u, color);
        }
        "gamepad" => {
            outline(batch, atlas, [x + 1.5 * u, y + 5.0 * u, 13.0 * u, 7.0 * u], t, color);
            line(batch, atlas, at(4.0, 8.5), at(7.0, 8.5), t * 0.8, color);
            line(batch, atlas, at(5.5, 7.0), at(5.5, 10.0), t * 0.8, color);
            disc(batch, atlas, at(11.0, 9.8), 1.0 * u, color);
        }
        "user-plus" => {
            disc(batch, atlas, at(6.0, 5.5), 2.8 * u, color);
            ring(batch, atlas, at(6.0, 14.0), 5.0 * u, t, std::f32::consts::PI + 0.3, std::f32::consts::TAU - 0.3, color);
            line(batch, atlas, at(12.5, 5.5), at(12.5, 10.5), t, color);
            line(batch, atlas, at(10.0, 8.0), at(15.0, 8.0), t, color);
        }
        "eye" => {
            ring(batch, atlas, at(8.0, 8.0), 6.0 * u, t, 0.0, std::f32::consts::TAU, color);
            disc(batch, atlas, at(8.0, 8.0), 2.0 * u, color);
        }
        "eye_off" => {
            ring(batch, atlas, at(8.0, 8.0), 6.0 * u, t, 0.0, std::f32::consts::TAU, color);
            disc(batch, atlas, at(8.0, 8.0), 2.0 * u, color);
            line(batch, atlas, at(3.0, 2.5), at(13.0, 13.5), t, color);
        }
        // The main menu and the solo page: navigation chevrons, the shop, the players, a cog,
        // a power symbol, a folder, a copy, the three game modes and a warning triangle.
        "chevron-down" => {
            line(batch, atlas, at(4.0, 6.0), at(8.0, 10.5), t, color);
            line(batch, atlas, at(8.0, 10.5), at(12.0, 6.0), t, color);
        }
        "chevron-up" => {
            line(batch, atlas, at(4.0, 10.0), at(8.0, 5.5), t, color);
            line(batch, atlas, at(8.0, 5.5), at(12.0, 10.0), t, color);
        }
        // The survival heart of the world rows: two lobes and a point, filled.
        "heart" => {
            disc(batch, atlas, at(4.6, 5.2), 2.6 * u, color);
            disc(batch, atlas, at(11.4, 5.2), 2.6 * u, color);
            let cx = at(8.0, 0.0)[0];
            for row in 0..=6 {
                let f = row as f32 / 6.0;
                let half = 5.4 * (1.0 - f * 0.92) * u;
                let row_y = at(0.0, 6.4 + f * 6.4)[1];
                batch.fill(atlas, cx - half, row_y, half * 2.0, 1.4 * u, color);
            }
        }
        "chevron-right" => {
            line(batch, atlas, at(6.0, 4.0), at(11.0, 8.0), t, color);
            line(batch, atlas, at(11.0, 8.0), at(6.0, 12.0), t, color);
        }
        "chevron-left" => {
            line(batch, atlas, at(10.0, 4.0), at(5.0, 8.0), t, color);
            line(batch, atlas, at(5.0, 8.0), at(10.0, 12.0), t, color);
        }
        "compass" => {
            ring(batch, atlas, c, 6.5 * u, t, 0.0, std::f32::consts::TAU, color);
            line(batch, atlas, at(10.5, 5.5), at(8.5, 8.5), t, color);
            line(batch, atlas, at(8.5, 8.5), at(5.5, 10.5), t, color);
        }
        "store" => {
            outline(batch, atlas, [x + 3.0 * u, y + 6.0 * u, 10.0 * u, 8.0 * u], t, color);
            line(batch, atlas, at(3.0, 6.0), at(5.0, 3.0), t, color);
            line(batch, atlas, at(5.0, 3.0), at(11.0, 3.0), t, color);
            line(batch, atlas, at(11.0, 3.0), at(13.0, 6.0), t, color);
            line(batch, atlas, at(8.0, 9.0), at(8.0, 12.0), t, color);
        }
        "users" => {
            disc(batch, atlas, at(6.0, 6.0), 2.4 * u, color);
            ring(
                batch,
                atlas,
                at(6.0, 13.5),
                4.6 * u,
                t,
                std::f32::consts::PI + 0.25,
                std::f32::consts::TAU - 0.25,
                color,
            );
            disc(batch, atlas, at(12.0, 6.5), 1.9 * u, color);
            ring(
                batch,
                atlas,
                at(12.6, 13.0),
                3.4 * u,
                t,
                std::f32::consts::PI + 0.4,
                std::f32::consts::TAU - 0.6,
                color,
            );
        }
        "settings" => {
            ring(batch, atlas, c, 5.0 * u, t, 0.0, std::f32::consts::TAU, color);
            for i in 0..6 {
                let a = i as f32 * std::f32::consts::TAU / 6.0;
                let (s, co) = a.sin_cos();
                line(
                    batch,
                    atlas,
                    [c[0] + co * 5.0 * u, c[1] + s * 5.0 * u],
                    [c[0] + co * 7.5 * u, c[1] + s * 7.5 * u],
                    t,
                    color,
                );
            }
            disc(batch, atlas, c, 1.6 * u, color);
        }
        "power" => {
            ring(
                batch,
                atlas,
                c,
                5.6 * u,
                t,
                -std::f32::consts::FRAC_PI_2 + 0.5,
                std::f32::consts::TAU - std::f32::consts::FRAC_PI_2 - 0.5,
                color,
            );
            line(batch, atlas, at(8.0, 2.0), at(8.0, 8.0), t, color);
        }
        "folder" => {
            line(batch, atlas, at(2.0, 4.5), at(6.5, 4.5), t, color);
            line(batch, atlas, at(6.5, 4.5), at(8.0, 6.5), t, color);
            outline(batch, atlas, [x + 2.0 * u, y + 6.0 * u, 12.0 * u, 7.0 * u], t, color);
        }
        "copy" => {
            outline(batch, atlas, [x + 2.0 * u, y + 2.0 * u, 8.0 * u, 9.0 * u], t, color);
            outline(batch, atlas, [x + 6.0 * u, y + 6.0 * u, 8.0 * u, 8.0 * u], t, color);
        }
        "sword" => {
            line(batch, atlas, at(4.0, 12.0), at(12.0, 4.0), t * 1.2, color);
            line(batch, atlas, at(3.0, 9.0), at(7.0, 13.0), t, color);
            line(batch, atlas, at(2.5, 13.5), at(5.0, 11.0), t, color);
        }
        "skull" => {
            disc(batch, atlas, at(8.0, 7.0), 4.6 * u, color);
            line(batch, atlas, at(6.0, 11.5), at(10.0, 11.5), t, color);
        }
        "blocks" => {
            outline(batch, atlas, [x + 2.5 * u, y + 2.5 * u, 5.0 * u, 5.0 * u], t, color);
            outline(batch, atlas, [x + 8.5 * u, y + 2.5 * u, 5.0 * u, 5.0 * u], t, color);
            outline(batch, atlas, [x + 2.5 * u, y + 8.5 * u, 5.0 * u, 5.0 * u], t, color);
            outline(batch, atlas, [x + 8.5 * u, y + 8.5 * u, 5.0 * u, 5.0 * u], t, color);
        }
        "alert" => {
            line(batch, atlas, at(8.0, 2.5), at(14.0, 13.5), t, color);
            line(batch, atlas, at(14.0, 13.5), at(2.0, 13.5), t, color);
            line(batch, atlas, at(2.0, 13.5), at(8.0, 2.5), t, color);
            line(batch, atlas, at(8.0, 6.5), at(8.0, 9.5), t, color);
            disc(batch, atlas, at(8.0, 11.5), 0.6 * u, color);
        }
        "home" => {
            line(batch, atlas, at(2.5, 7.5), at(8.0, 2.5), t, color);
            line(batch, atlas, at(8.0, 2.5), at(13.5, 7.5), t, color);
            line(batch, atlas, at(4.0, 7.5), at(4.0, 13.0), t, color);
            line(batch, atlas, at(12.0, 7.5), at(12.0, 13.0), t, color);
            line(batch, atlas, at(4.0, 13.0), at(12.0, 13.0), t, color);
        }
        _ => {}
    }
}

/// The size of the box an icon wants beside text of `scale`.
pub fn box_of(scale: f32) -> f32 {
    8.0 * scale
}
