//! The solo page, drawn as the mockups have it: a header with the compass tile, the search and a
//! back cross, one glass card of world rows, and a two-row footer card of actions. The geometry
//! lives here so the presses and the pixels can never disagree.
use super::*;

/// A row: the plate, then its gap.
pub(super) const ROW_H: f32 = 40.0;
const ROW_GAP: f32 = 6.0;
pub(super) const ROW_STEP: f32 = ROW_H + ROW_GAP;

/// Where everything of the page sits.
pub(super) struct Frame {
    pub back: [f32; 4],
    pub tile: [f32; 4],
    pub search: [f32; 4],
    pub card: [f32; 4],
    /// The rows' window, inside the card under its caption band.
    pub rows_top: f32,
    pub rows_bottom: f32,
    pub row_x: f32,
    pub row_w: f32,
    pub foot: [f32; 4],
    pub play: [f32; 4],
    pub create: [f32; 4],
    pub edit: [f32; 4],
    pub delete: [f32; 4],
    pub recreate: [f32; 4],
    pub mods: [f32; 4],
}

impl Frame {
    /// The row at `i`, scrolled by `offset`.
    pub fn row(&self, i: usize, offset: f32) -> [f32; 4] {
        [
            self.row_x,
            self.rows_top + i as f32 * ROW_STEP - offset,
            self.row_w,
            ROW_H,
        ]
    }
}

/// The page's boxes: a margin of 12, a 36-pixel header, a card that takes the rest above a
/// 62-pixel footer card.
pub(super) fn frame(w: f32, h: f32) -> Frame {
    let (w, h) = (w.ceil(), h.ceil());
    let m = 12.0;
    let back = crate::ui_layout::rect("solo.back", [m, 10.0, 20.0, 20.0]);
    let tile = crate::ui_layout::rect("solo.tile", [m + 26.0, 8.0, 22.0, 22.0]);
    let search = crate::ui_layout::rect("solo.search", [w - m - 152.0, 10.0, 152.0, 20.0]);
    let head_bottom = 36.0;
    let foot_h = 62.0;
    let card = crate::ui_layout::rect(
        "solo.card",
        [
            m,
            head_bottom + 6.0,
            w - m * 2.0,
            h - head_bottom - foot_h - 24.0,
        ],
    );
    let foot = crate::ui_layout::rect("solo.foot", [m, h - foot_h - m, w - m * 2.0, foot_h]);
    let half = ((foot[2] - 18.0) / 2.0).floor();
    let third = ((foot[2] - 30.0) / 4.0).floor();
    let play = crate::ui_layout::rect("solo.play", [foot[0] + 6.0, foot[1] + 6.0, half, 20.0]);
    let create = crate::ui_layout::rect(
        "solo.create",
        [play[0] + half + 6.0, play[1], half, 20.0],
    );
    let edit = crate::ui_layout::rect("solo.edit", [foot[0] + 6.0, play[1] + 26.0, third, 16.0]);
    let delete = crate::ui_layout::rect("solo.delete", [edit[0] + third + 6.0, edit[1], third, 16.0]);
    let recreate = crate::ui_layout::rect(
        "solo.recreate",
        [delete[0] + third + 6.0, edit[1], third, 16.0],
    );
    let mods = crate::ui_layout::rect(
        "solo.mods",
        [recreate[0] + third + 6.0, edit[1], third, 16.0],
    );
    Frame {
        back,
        tile,
        search,
        card,
        rows_top: card[1] + 26.0,
        rows_bottom: card[1] + card[3] - 22.0,
        row_x: card[0] + 7.0,
        row_w: card[2] - 14.0,
        foot,
        play,
        create,
        edit,
        delete,
        recreate,
        mods,
    }
}

/// How a world is played, as the row's badge says it.
fn mode_label(world: &WorldEntry) -> (String, u32) {
    if world.hardcore {
        (
            crate::lang::get_or("horizon.solo.hardcore", "Hardcore"),
            0xf07a68,
        )
    } else {
        match world.game_mode {
            1 => (crate::lang::get_or("gameMode.creative", "Creative"), 0xffc75a),
            2 => (crate::lang::get_or("gameMode.adventure", "Adventure"), 0x6fb3ff),
            3 => (crate::lang::get_or("gameMode.spectator", "Spectator"), 0x9aa0b4),
            _ => (crate::lang::get_or("gameMode.survival", "Survival"), 0x45c27a),
        }
    }
}

/// `148.4 Mo`: a world's weight, one decimal above ten units.
fn human_size(bytes: u64) -> String {
    let mo = bytes as f64 / (1024.0 * 1024.0);
    if mo >= 1024.0 {
        format!("{:.1} Go", mo / 1024.0)
    } else if mo >= 100.0 {
        format!("{mo:.0} Mo")
    } else if mo >= 0.1 {
        format!("{mo:.1} Mo")
    } else {
        format!("{:.0} Ko", bytes as f64 / 1024.0)
    }
}

impl Title {
    /// The solo page, drawn from the mockup: the header, the list card and the footer card.
    pub(super) fn draw_solo_page(
        &self,
        atlas: &HudAtlas,
        batch: &mut HudBatch,
        cursor: (f32, f32),
        (w, h): (f32, f32),
        worlds: &[WorldEntry],
        selected: Option<usize>,
    ) {
        let f = frame(w, h);
        crate::design::backdrop_home(batch, atlas, [0.0, 0.0, w, h]);

        // The header: back, the compass tile, the title and its subtitle, the search.
        crate::design::icon_button(
            batch,
            atlas,
            f.back,
            "chevron-left",
            crate::design::Tone::Ghost,
            inside(cursor, f.back),
        );
        crate::design::rounded(batch, atlas, f.tile, 8.0, crate::design::tone(0x160b2b, 255));
        crate::design::rounded(batch, atlas, f.tile, 8.0, crate::design::tone(0x9a86ff, 60));
        crate::icon::draw(
            batch,
            atlas,
            "compass",
            [f.tile[0] + 4.0, f.tile[1] + 4.0, 14.0, 14.0],
            crate::design::tone(0x9a86ff, 255),
        );
        crate::design::text_big(
            batch,
            atlas,
            &crate::lang::get_or("horizon.solo.title", "Jouer en Solo"),
            f.tile[0] + f.tile[2] + 8.0,
            f.tile[1] + 1.0,
            2.0,
            crate::design::tone(crate::design::INK, 245),
            false,
        );
        batch.text(
            atlas,
            &fit(
                atlas,
                &crate::lang::get_or(
                    "horizon.solo.subtitle",
                    "Sélectionne une sauvegarde locale ou crée un nouveau monde",
                ),
                f.search[0] - f.tile[0] - f.tile[2] - 20.0,
            ),
            f.tile[0] + f.tile[2] + 8.0,
            f.tile[1] + 15.0,
            crate::design::tone(0x9a86ff, 150),
            false,
        );
        crate::design::field(batch, atlas, f.search, self.search_focused);
        crate::icon::draw(
            batch,
            atlas,
            "search",
            [f.search[0] + 6.0, f.search[1] + 6.0, 8.0, 8.0],
            crate::design::tone(0x9a86ff, 150),
        );
        let query = if self.search.is_empty() {
            fit(
                atlas,
                &crate::lang::get_or("horizon.solo.search", "Rechercher un monde…"),
                f.search[2] - 26.0,
            )
        } else {
            fit(atlas, &self.search, f.search[2] - 26.0)
        };
        batch.text(
            atlas,
            &query,
            f.search[0] + 18.0,
            f.search[1] + 6.0,
            if self.search.is_empty() {
                crate::design::tone(0x9a86ff, 100)
            } else {
                crate::design::ink()
            },
            false,
        );
        if self.search_focused {
            self.caret
                .borrow_mut()
                .draw(batch, atlas, (SEARCH, &self.search, 50), f.search, true, self.started);
        }

        // The list card: its caption band, its count, its rows.
        crate::design::glass(batch, atlas, f.card, 12.0);
        crate::design::caption(
            batch,
            atlas,
            &crate::lang::get_or("horizon.solo.saved", "MONDES SAUVEGARDÉS"),
            f.card[0] + 10.0,
            f.card[1] + 8.0,
        );
        let shown: Vec<(usize, &WorldEntry)> = self.visible_worlds(worlds).collect();
        let count = shown.len().to_string();
        let chip = [f.card[0] + f.card[2] - 32.0, f.card[1] + 6.0, 22.0, 11.0];
        crate::design::badge(
            batch,
            atlas,
            chip,
            crate::design::ACCENT,
            &count,
            crate::design::tone(0x14121f, 255),
        );

        let mut scroll = self.scroll.get();
        scroll.clamp(f.rows_top, f.rows_bottom, shown.len() as f32 * ROW_STEP);
        self.scroll.set(scroll);
        let offset = scroll.amount.trunc();
        let first = batch.vertices.len();
        let hovered = self.world_row_at(worlds, cursor, (w, h)).map(|(r, _)| r);
        if shown.is_empty() {
            batch.fill_disc(
                atlas,
                [f.card[0] + f.card[2] / 2.0, f.rows_top + 30.0],
                12.0,
                crate::design::tone(0x160b2b, 255),
            );
            crate::icon::draw(
                batch,
                atlas,
                "folder",
                [f.card[0] + f.card[2] / 2.0 - 6.0, f.rows_top + 24.0, 12.0, 12.0],
                crate::design::tone(0x9a86ff, 160),
            );
            let text = crate::lang::get_or("horizon.solo.empty", "Aucun monde trouvé.");
            let tw = HudBatch::text_width(atlas, &text);
            batch.text(
                atlas,
                &fit(atlas, &text, f.card[2] - 24.0),
                f.card[0] + (f.card[2] - tw) / 2.0,
                f.rows_top + 48.0,
                crate::design::tone(crate::design::INK_SOFT, 230),
                false,
            );
            let hint = crate::lang::get_or(
                "horizon.solo.empty_hint",
                "Crée ton premier monde avec le bouton ci-dessous.",
            );
            let hw = HudBatch::text_width(atlas, &hint);
            batch.text(
                atlas,
                &fit(atlas, &hint, f.card[2] - 24.0),
                f.card[0] + (f.card[2] - hw) / 2.0,
                f.rows_top + 60.0,
                crate::design::tone(0x9a86ff, 110),
                false,
            );
        }
        let mut slot = 0;
        for (row, (i, world)) in shown.iter().enumerate() {
            let rect = f.row(row, offset);
            if rect[1] + ROW_H < f.rows_top || rect[1] > f.rows_bottom {
                slot = (slot + 1) % crate::hud::WORLD_ICON_SLOTS;
                continue;
            }
            let is_selected = selected == Some(*i);
            let is_hovered = hovered == Some(row);
            crate::widgets::record_as(&world.name, rect, true, crate::widgets::Kind::Row);
            crate::widgets::target_as(rect, crate::widgets::Kind::Row);
            let state = if is_selected {
                crate::design::RowState::Selected
            } else if is_hovered {
                crate::design::RowState::Hover
            } else {
                crate::design::RowState::Idle
            };
            crate::design::row(batch, atlas, rect, 12.0, state);
            if is_selected {
                // The mockup's accent bar, at the row's left edge.
                crate::design::rounded(
                    batch,
                    atlas,
                    [rect[0] + 2.0, rect[1] + 9.0, 2.5, rect[3] - 18.0],
                    1.5,
                    crate::design::tone(crate::design::ACCENT, 255),
                );
            }

            // One grid for every row: a 26-pixel thumbnail, a text column that stops before
            // the right column, and a right column that never moves.
            let thumb = [rect[0] + 9.0, rect[1] + 7.0, 26.0, 26.0];
            crate::design::rounded(batch, atlas, thumb, 8.0, crate::design::tone(0x100a1e, 255));
            let drew = self.icon_sized(
                atlas,
                batch,
                world,
                slot,
                thumb[0] + 1.0,
                thumb[1] + 1.0,
                24.0,
            );
            if !drew {
                // A world with no `icon.png` yet: a violet placeholder, never a black square.
                batch.fill_gradient(
                    atlas,
                    (thumb[0] + 1.0, thumb[1] + 1.0, 24.0, 24.0),
                    crate::design::tone(0x2b1355, 255),
                    crate::design::tone(0x150b28, 255),
                );
                crate::icon::draw(
                    batch,
                    atlas,
                    "blocks",
                    [thumb[0] + 7.0, thumb[1] + 7.0, 14.0, 14.0],
                    crate::design::tone(0x9a86ff, 130),
                );
            }
            crate::design::rounded(batch, atlas, thumb, 8.0, crate::design::tone(0xffffff, 20));
            slot = (slot + 1) % crate::hud::WORLD_ICON_SLOTS;
            if is_hovered {
                crate::design::rounded(batch, atlas, thumb, 8.0, crate::design::tone(0x090412, 150));
                crate::icon::draw(
                    batch,
                    atlas,
                    "play",
                    [thumb[0] + 8.0, thumb[1] + 8.0, 10.0, 10.0],
                    crate::design::tone(0xffffff, 245),
                );
            }

            // The columns: text on the left, its own width; the weight and the tag on the right.
            let right_w = 92.0;
            let right_x = rect[0] + rect[2] - 10.0 - right_w;
            let text_x = rect[0] + 44.0;
            let room = (right_x - text_x - 8.0).max(40.0);
            let line1 = rect[1] + 7.0;
            let line2 = rect[1] + 18.0;
            let line3 = rect[1] + 28.0;

            let name = fit(atlas, &world.name, (room - 30.0).max(24.0));
            batch.text(
                atlas,
                &name,
                text_x,
                line1,
                crate::design::tone(crate::design::INK, 245),
                true,
            );

            // The mode: one badge grid for all of them, centred on the name's line.
            let (label, rgb) = mode_label(world);
            let badge_h = 13.0;
            let badge_y = line1 - 2.5;
            let bx = text_x + HudBatch::text_width(atlas, &name) + 7.0;
            let glyph = if world.hardcore {
                Some("skull")
            } else if world.game_mode == 0 {
                Some("heart")
            } else {
                None
            };
            let rgb = if world.hardcore { 0xf07a68 } else { rgb };
            match glyph {
                Some(glyph) => {
                    let tile = [bx, badge_y, badge_h, badge_h];
                    crate::design::rounded(batch, atlas, tile, 4.0, crate::design::tone(rgb, 34));
                    crate::design::rounded(batch, atlas, tile, 4.0, crate::design::tone(rgb, 90));
                    crate::icon::draw(
                        batch,
                        atlas,
                        glyph,
                        [tile[0] + 2.5, tile[1] + 2.5, 8.0, 8.0],
                        crate::design::tone(rgb, 255),
                    );
                }
                None => {
                    let label = fit(atlas, &label, room - 24.0);
                    let w = HudBatch::text_width(atlas, &label) + 12.0;
                    let tile = [bx.min(text_x + room - w), badge_y, w, badge_h];
                    crate::design::rounded(batch, atlas, tile, 4.0, crate::design::tone(rgb, 34));
                    crate::design::rounded(batch, atlas, tile, 4.0, crate::design::tone(rgb, 90));
                    batch.text(
                        atlas,
                        &label,
                        tile[0] + 6.0,
                        tile[1] + 2.5,
                        crate::design::tone(rgb, 245),
                        false,
                    );
                }
            }

            let date: chrono::DateTime<chrono::Local> = world.modified.into();
            let line = format!("{} ({})", world.folder, date.format("%d/%m/%Y %H:%M"));
            batch.text(
                atlas,
                &fit(atlas, &line, room),
                text_x,
                line2,
                crate::design::tone(crate::design::MUTED, 215),
                false,
            );
            let cheats = if world.commands {
                crate::lang::get_or("horizon.solo.cheats", "Commandes activées")
            } else {
                crate::lang::get_or("horizon.solo.no_cheats", "Sans commandes")
            };
            let details = format!(
                "{} {} • {}",
                crate::lang::get_or("horizon.solo.version", "Version"),
                world.version,
                cheats
            );
            batch.text(
                atlas,
                &fit(atlas, &details, room),
                text_x,
                line3,
                crate::design::tone(0x9a86ff, 125),
                false,
            );

            // The right column, right-aligned inside its own width so nothing can drift.
            let size = human_size(world.size);
            let sw = HudBatch::text_width(atlas, &size);
            batch.text(
                atlas,
                &size,
                right_x + right_w - sw,
                line1,
                crate::design::tone(crate::design::INK_SOFT, 235),
                false,
            );
            let tag = if world.experimental {
                crate::lang::get_or("horizon.solo.experimental", "Expérimental")
            } else if world.locked {
                crate::lang::get_or("horizon.solo.locked", "En cours d'utilisation")
            } else {
                crate::lang::get_or("horizon.solo.local", "Sauvegarde locale")
            };
            let tag = fit(atlas, &tag, right_w);
            let tw = HudBatch::text_width(atlas, &tag);
            batch.text(
                atlas,
                &tag,
                right_x + right_w - tw,
                line3 - 1.0,
                crate::design::tone(0x9a86ff, 115),
                false,
            );
        }
        batch.clip_since(
            first,
            f.card[0],
            f.rows_top,
            f.card[0] + f.card[2],
            f.rows_bottom,
        );
        // The scrollbar, in the card's right gutter.
        if shown.len() as f32 * ROW_STEP > f.rows_bottom - f.rows_top {
            crate::ui::scrollbar(
                batch,
                atlas,
                f.card[0] + f.card[2] - 5.0,
                f.rows_top,
                f.rows_bottom,
                shown.len() as f32 * ROW_STEP,
                scroll.amount,
            );
        }

        // The card's own foot: what the list holds, so the panel never ends on empty glass.
        let total: u64 = shown.iter().map(|(_, w)| w.size).sum();
        let count = shown.len().to_string();
        let weight = human_size(total);
        let summary = crate::lang::tr("horizon.solo.summary", &[&count, &weight]);
        crate::design::rounded(
            batch,
            atlas,
            [f.card[0] + 10.0, f.card[1] + f.card[3] - 20.0, f.card[2] - 20.0, 1.0],
            0.5,
            crate::design::tone(0xffffff, 14),
        );
        batch.text(
            atlas,
            &fit(atlas, &summary, f.card[2] - 24.0),
            f.card[0] + 11.0,
            f.card[1] + f.card[3] - 15.0,
            crate::design::tone(crate::design::MUTED, 190),
            false,
        );

        // The footer card: play and create on top, then edit, delete and recreate.
        crate::design::glass(batch, atlas, f.foot, 12.0);
        let world = selected.and_then(|i| worlds.get(i));
        let play_label = if world.is_some_and(|w| w.corrupted) {
            crate::lang::get_or("recover_world.button", "Attempt to Recover")
        } else if world.is_some_and(|w| w.file_fixing) {
            crate::lang::get_or("selectWorld.upgrade_and_play", "Upgrade and Play")
        } else {
            crate::lang::get_or("horizon.solo.play", "Jouer dans le monde sélectionné")
        };
        crate::design::pill(
            batch,
            atlas,
            f.play,
            &fit(atlas, &play_label, f.play[2] - 34.0),
            Some("play"),
            crate::design::Tone::Primary,
            inside(cursor, f.play),
            world.is_some_and(WorldEntry::can_play),
        );
        crate::design::pill(
            batch,
            atlas,
            f.create,
            &fit(
                atlas,
                &crate::lang::get_or("selectWorld.create", "Créer un nouveau monde"),
                f.create[2] - 34.0,
            ),
            Some("plus"),
            crate::design::Tone::Quiet,
            inside(cursor, f.create),
            true,
        );
        let editable = world.is_some_and(WorldEntry::can_edit);
        crate::design::pill(
            batch,
            atlas,
            f.edit,
            &fit(
                atlas,
                &crate::lang::get_or("selectWorld.edit", "Modifier"),
                f.edit[2] - 30.0,
            ),
            Some("pencil"),
            crate::design::Tone::Ghost,
            inside(cursor, f.edit),
            editable,
        );
        crate::design::pill(
            batch,
            atlas,
            f.delete,
            &fit(
                atlas,
                &crate::lang::get_or("selectWorld.delete", "Supprimer"),
                f.delete[2] - 30.0,
            ),
            Some("trash"),
            crate::design::Tone::Danger,
            inside(cursor, f.delete),
            selected.is_some(),
        );
        crate::design::pill(
            batch,
            atlas,
            f.recreate,
            &fit(
                atlas,
                &crate::lang::get_or("selectWorld.recreate", "Recréer"),
                f.recreate[2] - 30.0,
            ),
            Some("copy"),
            crate::design::Tone::Ghost,
            inside(cursor, f.recreate),
            editable,
        );
    }
}

/// `text`, cut to `room` pixels with a trailing ellipsis.
fn fit(atlas: &HudAtlas, text: &str, room: f32) -> String {
    if HudBatch::text_width(atlas, text) <= room || room <= 8.0 {
        return text.to_owned();
    }
    let mut out = String::new();
    for ch in text.chars() {
        let mut next = out.clone();
        next.push(ch);
        next.push('…');
        if HudBatch::text_width(atlas, &next) > room {
            break;
        }
        out.push(ch);
    }
    out.push('…');
    out
}

fn inside(p: (f32, f32), r: [f32; 4]) -> bool {
    p.0 >= r[0] && p.0 < r[0] + r[2] && p.1 >= r[1] && p.1 < r[1] + r[3]
}
