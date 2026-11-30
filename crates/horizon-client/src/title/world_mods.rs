//! The Mods page of a world: every mod installed in the game, and whether *this* world runs it.
//!
//! The list is `horizon-mods/` read at draw time and the world's own `flowmc-mods.txt`
//! ([`crate::world_mods`]). A click on a row writes the file; the world reads it when it opens.
use super::*;

/// One row's height and the gap under it.
pub(super) const ROW_H: f32 = 22.0;
const ROW_GAP: f32 = 4.0;
pub(super) const ROW_STEP: f32 = ROW_H + ROW_GAP;
/// How many rows the card shows at once.
pub(super) const ROWS: usize = 9;

/// Where the page sits.
pub(super) struct Frame {
    pub back: [f32; 4],
    pub card: [f32; 4],
    pub rows: [f32; 4],
}

impl Frame {
    pub fn row(&self, i: usize) -> [f32; 4] {
        [
            self.card[0] + 10.0,
            self.rows[1] + i as f32 * ROW_STEP,
            self.card[2] - 20.0,
            ROW_H,
        ]
    }
}

pub(super) fn frame(w: f32, h: f32) -> Frame {
    let (w, h) = (w.ceil(), h.ceil());
    let m = 12.0;
    let back = crate::ui_layout::rect("worldmods.back", [m, 10.0, 20.0, 20.0]);
    let card = crate::ui_layout::rect(
        "worldmods.card",
        [m, 40.0, w - m * 2.0, h - 40.0 - m],
    );
    let rows = [card[0] + 10.0, card[1] + 34.0, card[2] - 20.0, ROWS as f32 * ROW_STEP];
    Frame { back, card, rows }
}

impl Title {
    /// The world's choice, and every mod installed in the game folder.
    fn world_mods(&self) -> (crate::world_mods::Choice, Vec<(String, String)>) {
        let Mode::WorldMods { world, .. } = &self.mode else {
            return (Default::default(), Vec::new());
        };
        let dir = self.saves.join(&world.folder);
        let game = self.saves.parent().unwrap_or(&self.saves);
        (crate::world_mods::read(&dir), crate::world_mods::installed(game))
    }

    /// Draw the page: the world's name, then one row per mod.
    pub(super) fn draw_world_mods(
        &self,
        atlas: &HudAtlas,
        batch: &mut HudBatch,
        (w, h): (f32, f32),
        cursor: (f32, f32),
    ) {
        let f = frame(w, h);
        crate::design::page(batch, atlas, [w, h]);
        let (choice, installed) = self.world_mods();
        let global = std::collections::BTreeSet::new();
        crate::design::text_big(
            batch,
            atlas,
            &lang::get_or("horizon.worldmods.title", "Mods de ce monde"),
            f.card[0] + 10.0,
            f.card[1] + 10.0,
            1.5,
            crate::design::ink(),
            false,
        );
        let Mode::WorldMods { world, .. } = &self.mode else {
            return;
        };
        batch.text(
            atlas,
            &crate::crate::design::fit(atlas, &world.name, f.card[2] - 20.0),
            f.card[0] + 10.0,
            f.card[1] + 24.0,
            crate::design::muted(),
            false,
        );
        if installed.is_empty() {
            batch.text(
                atlas,
                &lang::get_or(
                    "horizon.worldmods.empty",
                    "Aucun mod installé : déposez un .hmod dans horizon-mods/",
                ),
                f.rows[0],
                f.rows[1] + 4.0,
                crate::design::ink_soft(),
                false,
            );
            return;
        }
        for (i, (id, title)) in installed.iter().take(ROWS).enumerate() {
            let row = f.row(i);
            let on = crate::world_mods::runs(&choice, &global, id);
            let hot = cursor.0 >= row[0] && cursor.0 < row[0] + row[2] && cursor.1 >= row[1]
                && cursor.1 < row[1] + row[3];
            crate::design::glass_row(batch, atlas, row, 8.0, hot);
            batch.text(
                atlas,
                &crate::crate::design::fit(atlas, title, row[2] - 60.0),
                row[0] + 8.0,
                row[1] + (row[3] - 8.0) / 2.0,
                crate::design::ink(),
                true,
            );
            // The state, right aligned: a lavender pill when on, quiet text when off.
            let word = if on {
                lang::get_or("horizon.worldmods.on", "Activé")
            } else {
                lang::get_or("horizon.worldmods.off", "Désactivé")
            };
            let width = HudBatch::text_width(atlas, &word) + 12.0;
            let pill = [row[0] + row[2] - width - 6.0, row[1] + 5.0, width, 12.0];
            crate::design::rounded(
                batch,
                atlas,
                pill,
                6.0,
                crate::design::tone(
                    if on { crate::design::ACCENT } else { crate::design::EDGE },
                    if on { 60 } else { 140 },
                ),
            );
            batch.text(
                atlas,
                &word,
                pill[0] + 6.0,
                pill[1] + 2.0,
                if on { crate::design::ink() } else { crate::design::muted() },
                false,
            );
        }
        if installed.len() > ROWS {
            batch.text(
                atlas,
                &format!("+{}", installed.len() - ROWS),
                f.card[0] + 10.0,
                f.rows[1] + ROWS as f32 * ROW_STEP + 2.0,
                crate::design::muted(),
                false,
            );
        }
        batch.text(
            atlas,
            &lang::get_or(
                "horizon.worldmods.hint",
                "Clic pour activer ou désactiver · Échap pour revenir",
            ),
            f.card[0] + 10.0,
            f.card[1] + f.card[3] - 14.0,
            crate::design::muted(),
            false,
        );
    }

    /// A click at `(x, y)`: a row flips its mod, anywhere else does nothing (Back is a button).
    pub(super) fn press_world_mods(&mut self, x: f32, y: f32, (w, h): (f32, f32)) -> bool {
        let f = frame(w, h);
        let (choice, installed) = self.world_mods();
        let Mode::WorldMods { world, .. } = &self.mode else {
            return false;
        };
        let dir = self.saves.join(&world.folder);
        let global = std::collections::BTreeSet::new();
        for (i, (id, _)) in installed.iter().take(ROWS).enumerate() {
            let row = f.row(i);
            if x >= row[0] && x < row[0] + row[2] && y >= row[1] && y < row[1] + row[3] {
                let mut choice = choice.clone();
                let on = crate::world_mods::runs(&choice, &global, id);
                crate::world_mods::set(&dir, &mut choice, &global, id, !on);
                return true;
            }
        }
        false
    }
}
