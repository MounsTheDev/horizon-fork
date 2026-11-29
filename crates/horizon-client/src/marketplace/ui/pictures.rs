//! The pictures the Marketplace draws: project icons and gallery shots from `marketplace-icons/`,
//! and the skins of `custom_skins/`, each patched once into a world-icon slot of the atlas.
//!
//! A slot is handed out by file, in the order the screen asks for one, so two cards of the same
//! list never share a texture. The patch lands on the slot's own 64 texels, and every card
//! resamples the picture to that square before it is drawn.
use std::cell::RefCell;
use std::collections::HashMap;

use crate::hud::{HudAtlas, HudBatch, Rect};

thread_local! {
    /// The atlas revision the slots were filled at, and which file each slot holds, with whether
    /// it could be read at all (a broken picture shows its letter instead, once).
    static FILLED: RefCell<(u64, HashMap<usize, (String, bool)>)> =
        RefCell::new((0, HashMap::new()));
    /// The file each slot was handed to, in the order the list asked for one.
    static SLOTS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Some file of the game folder as a sprite of the atlas, patched in on first use.
pub fn image_sprite(batch: &mut HudBatch, atlas: &HudAtlas, file: &str) -> Option<String> {
    if file.is_empty() {
        return None;
    }
    let slot = slot_for(file);
    let name = format!("horizon/world-icon{slot}");
    let rect = atlas.sprites.get(&name).copied()?;
    FILLED.with(|filled| {
        let mut filled = filled.borrow_mut();
        if filled.0 != atlas.revision {
            filled.0 = atlas.revision;
            filled.1.clear();
        }
        if filled.1.get(&slot).is_none_or(|(held, _)| held != file) {
            // Network pictures are PNG, WebP or JPEG: decoded by their own leading bytes.
            let read = horizon_core::prepared_files::read(&super::super::dir().join(file))
                .ok()
                .and_then(|bytes| crate::hud::decode_image_bytes(&bytes).ok());
            let ok = if let Some((width, height, pixels)) = read {
                batch.patches.push(crate::font::Patch {
                    x: (rect.u0 * atlas.width as f32).round() as u32,
                    y: (rect.v0 * atlas.height as f32).round() as u32,
                    width: 64,
                    height: 64,
                    rgba: to64(width, height, &pixels),
                });
                true
            } else {
                false
            };
            filled.1.insert(slot, (file.to_owned(), ok));
        }
        filled.1.get(&slot).is_some_and(|(_, ok)| *ok)
    })
    .then_some(name)
}

/// A file drawn whole inside `rect`, letterboxed to keep its own shape.
pub fn draw_image(batch: &mut HudBatch, atlas: &HudAtlas, file: &str, rect: [f32; 4]) -> bool {
    let Some(sprite) = image_sprite(batch, atlas, file) else {
        return false;
    };
    let Some(image) = atlas.sprites.get(&sprite).copied() else {
        return false;
    };
    let start = batch.vertices.len();
    batch.rect_uv(rect[0], rect[1], rect[2], rect[3], image, u32::MAX);
    batch.blend_since(start, crate::hud::Blend::Linear);
    true
}

/// A skin drawn as a body (head, torso, arms and legs), `width` wide and twice as tall.
pub fn draw_body(batch: &mut HudBatch, atlas: &HudAtlas, file: &str, x: f32, y: f32, width: f32) -> bool {
    let Some(sprite) = skin_sprite(batch, atlas, file) else {
        return false;
    };
    crate::social_hub::body_from_sprite(batch, atlas, &sprite, x, y, width, false);
    true
}

/// A skin's face, the 8×8 head front of its 64×64 texture, in `rect`.
pub fn draw_face(batch: &mut HudBatch, atlas: &HudAtlas, file: &str, rect: [f32; 4]) -> bool {
    let Some(sprite) = image_sprite(batch, atlas, file) else {
        return false;
    };
    let Some(image) = atlas.sprites.get(&sprite).copied() else {
        return false;
    };
    let du = (image.u1 - image.u0) / 64.0;
    let dv = (image.v1 - image.v0) / 64.0;
    let face = Rect {
        u0: image.u0 + du * 8.0,
        v0: image.v0 + dv * 8.0,
        u1: image.u0 + du * 16.0,
        v1: image.v0 + dv * 16.0,
        w: image.w,
        h: image.h,
    };
    let start = batch.vertices.len();
    batch.rect_uv(rect[0], rect[1], rect[2], rect[3], face, u32::MAX);
    batch.blend_since(start, crate::hud::Blend::Linear);
    true
}

/// A `custom_skins/` file patched into a world-icon slot, as the sprite a body view draws from.
/// The social hub draws the player's own skin from the same patches.
pub fn skin_sprite(batch: &mut HudBatch, atlas: &HudAtlas, file: &str) -> Option<String> {
    image_sprite(batch, atlas, file)
}

/// The slot a picture lives in, handed out in the order the list asks for one: two cards in the
/// same list never share a slot, which a hash of their ids could not promise.
fn slot_for(file: &str) -> usize {
    // Two slots are left to a world's own icon on the other screens.
    const ROOM: usize = crate::hud::WORLD_ICON_SLOTS - 2;
    SLOTS.with(|slots| {
        let mut slots = slots.borrow_mut();
        if let Some(i) = slots.iter().position(|held| held == file) {
            return i;
        }
        if slots.len() >= ROOM {
            slots.remove(0);
        }
        slots.push(file.to_owned());
        slots.len() - 1
    })
}

/// A `width`×`height` picture as the 64×64 an atlas slot holds: nearest texel, the way
/// `skins::resample_64` does for skins. Icons come in every size (a registry icon is 128×128).
fn to64(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let (w, h) = (width as usize, height as usize);
    if w == 0 || h == 0 || rgba.len() < w * h * 4 {
        return vec![0; 64 * 64 * 4];
    }
    let mut out = vec![0u8; 64 * 64 * 4];
    for y in 0..64 {
        for x in 0..64 {
            let (sx, sy) = (x * w / 64, y * h / 64);
            let s = (sy * w + sx) * 4;
            let d = (y * 64 + x) * 4;
            out[d..d + 4].copy_from_slice(&rgba[s..s + 4]);
        }
    }
    out
}
