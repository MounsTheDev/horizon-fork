//! The skin this player wears: a PNG of `custom_skins/`, worn by the player's own model, patched
//! into a reserved atlas slot at draw time instead of shipped as a resource pack.
//!
//! Wearing a skin used to build `resourcepacks/horizon-custom-skin`: the pack showed up in the
//! Resource Packs screen, only applied after a reload of every pack, and never left this computer,
//! so friends never saw it. The skin is now the player's own: the card in the game folder names
//! the file, the atlas carries it in a slot nothing else hands out, and the model wears that slot.

use crate::hud::{HudAtlas, HudBatch};
use std::path::{Path, PathBuf};

/// The card file in the game folder that names the worn skin (`skin=<file>`).
pub use crate::social_hub::CARD_FILE;

/// The slot the worn skin lives in: the two slots `marketplace::ui::slot_for` leaves out of its
/// own rotation, so a card's picture never overwrites the skin the player wears.
pub const LOCAL_SLOT: usize = crate::hud::WORLD_ICON_SLOTS - 2;
/// The slot a skin another player announced over the network lives in.
pub const PEER_SLOT: usize = crate::hud::WORLD_ICON_SLOTS - 1;

/// The sprite name of the slot the worn skin is patched into.
pub fn sprite() -> String {
    format!("horizon/world-icon{LOCAL_SLOT}")
}

/// The sprite name of the slot a peer's skin is patched into.
pub fn peer_sprite() -> String {
    format!("horizon/world-icon{PEER_SLOT}")
}

/// The game folder the card and `custom_skins/` live in.
fn dir() -> PathBuf {
    crate::social_hub::game_dir()
}

/// The line of the card naming `name`, as written.
fn card_line(dir: &Path, name: &str) -> Option<String> {
    let card = std::fs::read_to_string(dir.join(CARD_FILE)).ok()?;
    card.lines().find_map(|line| {
        let (k, v) = line.split_once('=')?;
        (k.trim() == name).then(|| v.trim().to_owned())
    })
}

/// The file of the skin this player wears, relative to the game folder, when there is one and it
/// is really on disk.
pub fn worn() -> Option<String> {
    let file = card_line(&dir(), "skin")?;
    if file.is_empty() || !dir().join(&file).is_file() {
        return None;
    }
    Some(file)
}

/// Wear `file` (relative to the game folder), or `None` to go back to the default skin. The other
/// lines of the card are kept as they are.
pub fn set_worn(file: Option<&str>) {
    let dir = dir();
    let card = std::fs::read_to_string(dir.join(CARD_FILE)).unwrap_or_default();
    let mut lines: Vec<String> = card
        .lines()
        .filter(|line| !line.trim_start().starts_with("skin="))
        .map(str::to_owned)
        .collect();
    if let Some(file) = file {
        lines.push(format!("skin={file}"));
    }
    let _ = std::fs::write(dir.join(CARD_FILE), lines.join("\n") + "\n");
}

/// The sprite the local player's model wears, when a skin is on.
pub fn worn_sprite() -> Option<String> {
    worn().map(|_| sprite())
}

/// Patch the worn skin into its slot, once per atlas and per file. Returns whether the player
/// wears a skin (the slot holds the last patch even when the picture is uploaded a frame later).
pub fn wear(batch: &mut HudBatch, atlas: &HudAtlas) -> bool {
    use std::cell::RefCell;
    thread_local! {
        /// The atlas revision and file the slot was filled with.
        static FILLED: RefCell<(u64, String)> = const { RefCell::new((0, String::new())) };
    }
    let Some(file) = worn() else {
        return false;
    };
    let name = sprite();
    let Some(rect) = atlas.sprites.get(&name).copied() else {
        return true;
    };
    FILLED.with(|filled| {
        let mut filled = filled.borrow_mut();
        if filled.0 == atlas.revision && filled.1 == file {
            return;
        }
        let Ok((width, height, pixels)) = crate::hud::decode(&dir().join(&file)) else {
            return;
        };
        batch.patches.push(crate::font::Patch {
            x: (rect.u0 * atlas.width as f32).round() as u32,
            y: (rect.v0 * atlas.height as f32).round() as u32,
            width: 64,
            height: 64,
            rgba: resample_64(width, height, &pixels),
        });
        filled.0 = atlas.revision;
        filled.1 = file.clone();
    });
    true
}

/// A `width`x`height` skin as the 64x64 an atlas slot holds: nearest texel, like
/// `skins::resample_64`.
pub fn resample_64(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let (w, h) = (width as usize, height as usize);
    if w == 0 || h == 0 || rgba.len() < w * h * 4 {
        return vec![0; 64 * 64 * 4];
    }
    let mut out = vec![0u8; 64 * 64 * 4];
    for y in 0..64 {
        let sy = y * h / 64;
        for x in 0..64 {
            let sx = x * w / 64;
            let src = (sy * w + sx) * 4;
            let dst = (y * 64 + x) * 4;
            out[dst..dst + 4].copy_from_slice(&rgba[src..src + 4]);
        }
    }
    out
}

/// Delete the resource pack worn skins used to build, and forget it in `options.txt`: a skin is
/// no longer a pack, and the leftover folder showed up in Resource Packs on every installation
/// that wore one before.
pub fn forget_pack(game_dir: &Path) {
    let pack = game_dir.join("resourcepacks").join("horizon-custom-skin");
    if pack.is_dir() {
        let _ = std::fs::remove_dir_all(&pack);
    }
    let options = game_dir.join("options.txt");
    let Ok(text) = std::fs::read_to_string(&options) else {
        return;
    };
    let mut changed = false;
    let kept: Vec<String> = text
        .lines()
        .map(|line| {
            if let Some(list) = line.strip_prefix("resourcePacks:") {
                let holds = list
                    .split(['[', ']', ',', '"'])
                    .any(|id| id.trim() == "file/horizon-custom-skin");
                if holds {
                    changed = true;
                    let rest: Vec<&str> = list
                        .split(['[', ']', ',', '"'])
                        .map(str::trim)
                        .filter(|id| !id.is_empty() && *id != "file/horizon-custom-skin")
                        .collect();
                    let rebuilt = rest
                        .iter()
                        .map(|id| format!("\"{id}\""))
                        .collect::<Vec<_>>()
                        .join(",");
                    return format!("resourcePacks:[{rebuilt}]");
                }
            }
            line.to_owned()
        })
        .collect();
    if changed {
        let _ = std::fs::write(&options, kept.join("\n") + "\n");
    }
}
