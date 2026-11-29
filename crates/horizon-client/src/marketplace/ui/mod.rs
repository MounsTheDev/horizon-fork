//! The Marketplace's drawing: the catalogue (rail of tabs, search, sorts, category pills and the
//! grid of cards) and — in [`detail`] — one project's own page. Every rect comes from
//! [`super::Frame`] or [`super::DetailFrame`], so a press lands where a pixel was drawn.
pub mod detail;
pub mod pictures;

pub use pictures::skin_sprite;

use crate::design::{self, tone, Tone, ACCENT, DANGER, MUTED, SUCCESS};
use crate::hud::{HudAtlas, HudBatch};
use crate::icon;

use super::{catalog, card_button, Card, Frame, Market, Route, Sort, Source};

/// The screen, one frame.
pub fn draw(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    size: (f32, f32),
    market: &mut Market,
    cursor: (f32, f32),
) {
    match market.route {
        Route::Browse => draw_browse(batch, atlas, size, market, cursor),
        Route::Detail => detail::draw(batch, atlas, size, market, cursor),
    }
}

fn draw_browse(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    size: (f32, f32),
    market: &mut Market,
    cursor: (f32, f32),
) {
    let (w, h) = size;
    let frame = Frame::lay(w, h, market.tab.browsable());
    design::page(batch, atlas, [w, h]);
    design::backdrop(batch, atlas, frame.card);
    design::glow(
        batch,
        atlas,
        [frame.card[0], frame.card[1], frame.card[2], 90.0],
        18.0,
        ACCENT,
        24,
    );

    // The header: the tile, the name, and the line that says what this is.
    design::page_header(
        batch,
        atlas,
        frame.header,
        "store",
        &crate::lang::get_or("horizon.marketplace.title", "Marketplace"),
        &crate::lang::get_or(
            "horizon.marketplace.subtitle",
            "Mods, packs, shaders et skins, tout est gratuit",
        ),
    );
    design::icon_button(batch, atlas, frame.close, "x", Tone::Ghost, inside(cursor, frame.close));

    // The rail of tabs.
    for (i, rect) in frame.tabs.iter().enumerate() {
        let tab = Source::ALL[i];
        let hover = inside(cursor, *rect);
        let active = market.tab == tab;
        design::pill(
            batch,
            atlas,
            *rect,
            &crate::lang::get_or(tab.lang_key(), tab.label()),
            Some(tab.icon()),
            if active { Tone::Primary } else { Tone::Ghost },
            hover,
            true,
        );
        if active {
            // The tab's own light down the rail's left edge.
            design::rounded(
                batch,
                atlas,
                [frame.rail[0] - 1.0, rect[1] + 4.0, 2.0, rect[3] - 8.0],
                1.0,
                tone(ACCENT, 220),
            );
        }
    }

    // The search well and its caret.
    let focused = market.search_focus;
    design::field(batch, atlas, frame.search, focused);
    icon::draw(
        batch,
        atlas,
        "search",
        [frame.search[0] + 8.0, frame.search[1] + 7.0, 9.0, 9.0],
        tone(ACCENT, 150),
    );
    let room = frame.search[2] - 34.0;
    let text = if market.query.is_empty() {
        if market.tab == Source::Installed {
            crate::lang::get_or(
                "horizon.marketplace.search_installed",
                "Rechercher dans tes installations",
            )
        } else {
            crate::lang::tr("horizon.marketplace.search", &[&market.tab.noun()])
        }
    } else {
        market.query.clone()
    };
    let ink = if market.query.is_empty() {
        tone(MUTED, 200)
    } else {
        design::ink()
    };
    batch.text(
        atlas,
        &design::fit(atlas, &text, room),
        frame.search[0] + 23.0,
        frame.search[1] + 7.0,
        ink,
        false,
    );
    if focused {
        let typed = design::fit(atlas, &market.query, room);
        let x = frame.search[0] + 23.0 + HudBatch::text_width(atlas, &typed) + 1.0;
        design::rounded(batch, atlas, [x, frame.search[1] + 6.0, 1.0, 10.0], 0.5, tone(ACCENT, 230));
    }

    // The sorts.
    for (i, rect) in frame.sorts.iter().enumerate().take(if market.tab.browsable() { 4 } else { 0 }) {
        let sort = Sort::ALL[i];
        let enabled = market.tab.browsable() && market.tab != Source::Skins;
        design::pill(
            batch,
            atlas,
            *rect,
            &crate::lang::get_or(sort.lang_key(), sort.label()),
            None,
            if market.sort == sort && enabled { Tone::Primary } else { Tone::Quiet },
            inside(cursor, *rect),
            enabled,
        );
    }

    // The category pills: "Ma version", then "Toutes" and the tab's own categories.
    if market.tab.browsable() {
        design::pill(
            batch,
            atlas,
            frame.chip_mine,
            &crate::lang::get_or("horizon.marketplace.mine", "Ma version"),
            Some("check"),
            if market.mine_only { Tone::Primary } else { Tone::Quiet },
            inside(cursor, frame.chip_mine),
            true,
        );
        for (rect, index) in frame.category_chips(&market.categories) {
            let label = match index {
                None => crate::lang::get_or("horizon.marketplace.all", "Toutes"),
                Some(i) => market
                    .categories
                    .get(i)
                    .map(|(_, label)| label.clone())
                    .unwrap_or_default(),
            };
            let active = match index {
                None => market.category.is_none(),
                Some(i) => market
                    .categories
                    .get(i)
                    .is_some_and(|(id, _)| market.category.as_deref() == Some(id.as_str())),
            };
            design::pill(
                batch,
                atlas,
                rect,
                &label,
                None,
                if active { Tone::Primary } else { Tone::Quiet },
                inside(cursor, rect),
                true,
            );
        }
    }

    // The list.
    let cards = market.visible();
    market.scroll = market.scroll.clamp(0.0, frame.max_scroll(cards.len()));
    let list = frame.list;
    // The cards are drawn whole, then cut to the list's box: `clip_since` works on what is
    // already there, so it is called once the grid is in.
    let before = batch.vertices.len();
    match &market.cards {
        None => loading(batch, atlas, list),
        Some(_) if cards.is_empty() => empty(batch, atlas, market, list),
        Some(_) => {
            let first = frame.grid_first(market.scroll);
            for (rect, card) in frame
                .grid_cards(market.scroll, cards.len())
                .iter()
                .zip(cards.iter().skip(first))
            {
                draw_card(batch, atlas, market, card, *rect, cursor);
            }
        }
    }
    batch.clip_since(before, list[0], list[1], list[0] + list[2], list[1] + list[3]);
    let content = frame.max_scroll(cards.len()) + list[3];
    design::scrollbar(
        batch,
        atlas,
        list[0] + list[2] + 3.0,
        list[1],
        list[1] + list[3],
        content,
        market.scroll,
    );

    // The foot: what the last action did, or how many there are.
    let (text, rgb) = match &market.message {
        Some((text, ok)) => (text.clone(), if *ok { SUCCESS } else { DANGER }),
        None => (
            crate::lang::tr("horizon.marketplace.count", &[&cards.len()]),
            MUTED,
        ),
    };
    let foot_room = frame.foot[2] - 104.0;
    batch.text(
        atlas,
        &design::fit(atlas, &text, foot_room),
        frame.foot[0],
        frame.foot[1] + 2.0,
        tone(rgb, 210),
        false,
    );
    if market.can_more() {
        let more = market.more_rect(&frame);
        design::pill(
            batch,
            atlas,
            more,
            &crate::lang::get_or("horizon.marketplace.more", "Charger plus"),
            Some("chevron-down"),
            Tone::Ghost,
            inside(cursor, more),
            true,
        );
    } else if market.tab == Source::Installed && !market.loaded_updates {
        let check = market.more_rect(&frame);
        design::pill(
            batch,
            atlas,
            check,
            &crate::lang::get_or("horizon.marketplace.check_updates", "Mises à jour"),
            Some("refresh"),
            Tone::Ghost,
            inside(cursor, check),
            true,
        );
    }
}

/// One grid card: the picture on top, the project under it, its Installer in the corner.
fn draw_card(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    market: &Market,
    card: &Card,
    rect: [f32; 4],
    cursor: (f32, f32),
) {
    let hover = inside(cursor, rect);
    design::glass(batch, atlas, rect, 10.0);
    if hover {
        design::rounded(batch, atlas, rect, 10.0, tone(0xffffff, 7));
    }
    let [x, y, w, h] = rect;
    let cover_h = (h - 66.0).max(24.0);
    let cover = [x + 1.0, y + 1.0, w - 2.0, cover_h];
    design::rounded(batch, atlas, cover, 9.0, tone(0x241544, 255));
    design::rounded(
        batch,
        atlas,
        [cover[0], cover[1], cover[2], cover[3] * 0.62],
        9.0,
        tone(0x0f0820, 150),
    );
    // The project's own picture, or its first letter when there is none yet.
    let file = picture_file(card);
    let drawn = match file.as_deref() {
        Some(file) if card.source == Source::Skins => {
            let body_w = (cover_h * 0.42).clamp(20.0, 52.0);
            pictures::draw_body(
                batch,
                atlas,
                file,
                cover[0] + (cover[2] - body_w) / 2.0,
                cover[1] + (cover_h - body_w * 2.0).max(2.0) / 2.0,
                body_w,
            )
        }
        Some(file) => {
            let side = (cover_h - 24.0).min(cover[2] - 24.0).max(16.0);
            pictures::draw_image(
                batch,
                atlas,
                file,
                [
                    cover[0] + (cover[2] - side) / 2.0,
                    cover[1] + (cover_h - side) / 2.0,
                    side,
                    side,
                ],
            )
        }
        None => false,
    };
    if !drawn {
        let initial = card.initial();
        let tw = design::text_big_width(atlas, &initial, 3.0);
        design::text_big(
            batch,
            atlas,
            &initial,
            cover[0] + (cover[2] - tw) / 2.0,
            cover[1] + cover_h / 2.0 - 14.0,
            3.0,
            tone(ACCENT, 160),
            false,
        );
    }
    // Featured, and whether it is already here, in the cover's corners.
    if card.featured {
        icon::draw(
            batch,
            atlas,
            "sparkle",
            [cover[0] + 7.0, cover[1] + 7.0, 10.0, 10.0],
            tone(ACCENT, 230),
        );
    }
    if card.is_installed() {
        let mark = [cover[0] + cover[2] - 24.0, cover[1] + 6.0, 18.0, 18.0];
        design::rounded(batch, atlas, mark, 9.0, tone(SUCCESS, 44));
        icon::draw(
            batch,
            atlas,
            "check",
            [mark[0] + 5.0, mark[1] + 5.0, 8.0, 8.0],
            tone(SUCCESS, 245),
        );
    }
    if card.update_available() {
        let label = crate::lang::get_or("horizon.marketplace.update", "MAJ");
        let width = HudBatch::text_width(atlas, &label) + 12.0;
        design::chip(
            batch,
            atlas,
            [cover[0] + 6.0, cover[1] + cover_h - 20.0, width, 14.0],
            &label,
            ACCENT,
        );
    }
    // The name, its author, then what it costs to know: downloads, and the button.
    let text_x = x + 9.0;
    let room = w - 18.0;
    batch.text(
        atlas,
        &design::fit(atlas, &card.title, room),
        text_x,
        y + cover_h + 8.0,
        design::ink(),
        true,
    );
    let mut line = String::new();
    if !card.author.is_empty() {
        line.push_str(&card.author);
    }
    // In the library, what is actually on disk: its version, then what it is.
    if market.tab == Source::Installed
        && let Some(version) = card.installed_version.as_deref().filter(|v| !v.is_empty())
    {
        line.push_str(version);
    }
    if !card.categories.is_empty() {
        if !line.is_empty() {
            line.push_str(" · ");
        }
        line.push_str(&card.categories[0]);
    }
    if line.is_empty() {
        line.push_str(&source_noun(card.source));
    }
    batch.text(
        atlas,
        &design::fit(atlas, &line, room),
        text_x,
        y + cover_h + 20.0,
        tone(ACCENT, 180),
        false,
    );
    // The foot line: the download count on the left, the button on the right.
    let button = card_button(rect);
    let stat = catalog::downloads_text(card.downloads);
    let stat = design::fit(atlas, &stat, (button[0] - 4.0 - (text_x + 11.0)).max(0.0));
    if !stat.is_empty() {
        icon::draw(
            batch,
            atlas,
            "download",
            [text_x, y + h - 20.0, 8.0, 8.0],
            tone(MUTED, 190),
        );
        batch.text(
            atlas,
            &stat,
            text_x + 11.0,
            y + h - 20.0,
            tone(MUTED, 220),
            false,
        );
    }
    let busy = market.busy.as_deref() == Some(card.id.as_str());
    let (label, glyph, kind, enabled) = if busy {
        (
            crate::lang::get_or("horizon.marketplace.working", "En cours…"),
            "refresh",
            Tone::Quiet,
            false,
        )
    } else if card.blocked {
        (
            crate::lang::get_or("horizon.marketplace.blocked", "Indisponible"),
            "alert",
            Tone::Quiet,
            false,
        )
    } else if card.update_available() {
        (
            crate::lang::get_or("horizon.marketplace.update", "Mettre à jour"),
            "download",
            Tone::Primary,
            true,
        )
    } else if card.is_installed() && card.source == Source::Skins {
        (
            crate::lang::get_or("horizon.marketplace.wear", "Équiper"),
            "check",
            Tone::Quiet,
            false,
        )
    } else if card.is_installed() {
        (
            crate::lang::get_or("horizon.marketplace.installed", "Installé"),
            "check",
            Tone::Quiet,
            false,
        )
    } else if card.source == Source::Skins {
        (
            crate::lang::get_or("horizon.marketplace.download", "Télécharger"),
            "download",
            Tone::Primary,
            true,
        )
    } else {
        (
            crate::lang::get_or("horizon.marketplace.install", "Installer"),
            "download",
            Tone::Primary,
            true,
        )
    };
    design::pill(
        batch,
        atlas,
        button,
        &label,
        Some(glyph),
        kind,
        inside(cursor, button),
        enabled,
    );
}

/// The file a card draws: its own cached picture, or an installed skin's texture.
fn picture_file(card: &Card) -> Option<String> {
    if !card.icon.is_empty() && !card.icon.starts_with("http") {
        return Some(card.icon.clone());
    }
    card.installed.clone()
}

/// What the card is, when it names no author and no category.
fn source_noun(source: Source) -> String {
    source.noun()
}

/// The list has not answered yet.
fn loading(batch: &mut HudBatch, atlas: &HudAtlas, list: [f32; 4]) {
    design::rounded(batch, atlas, [list[0], list[1], list[2], 40.0], 10.0, tone(0xffffff, 8));
    let wait = crate::lang::get_or("horizon.marketplace.loading", "Chargement du catalogue…");
    batch.text(atlas, &wait, list[0] + 12.0, list[1] + 16.0, design::muted(), false);
}

/// Nothing matches: what to do about it.
fn empty(batch: &mut HudBatch, atlas: &HudAtlas, market: &Market, list: [f32; 4]) {
    let (title, body) = if market.query.trim().is_empty() {
        (
            crate::lang::tr("horizon.marketplace.empty", &[&market.tab.noun()]),
            crate::lang::get_or(
                "horizon.marketplace.empty_hint",
                "Vérifie ta connexion : le catalogue vient d'Internet.",
            ),
        )
    } else {
        (
            crate::lang::get("horizon.marketplace.none"),
            crate::lang::get_or(
                "horizon.marketplace.none_hint",
                "Essaie un autre mot, ou change de catégorie.",
            ),
        )
    };
    let y = list[1] + 8.0;
    design::rounded(batch, atlas, [list[0], y, list[2], 46.0], 10.0, tone(0xffffff, 7));
    icon::draw(
        batch,
        atlas,
        "search",
        [list[0] + 10.0, y + 10.0, 10.0, 10.0],
        tone(ACCENT, 120),
    );
    let title = design::fit(atlas, &title, list[2] - 46.0);
    let tw = HudBatch::text_width(atlas, &title);
    batch.text(
        atlas,
        &title,
        list[0] + 26.0 + ((list[2] - 36.0 - tw) / 2.0).max(0.0),
        y + 11.0,
        design::ink_soft(),
        false,
    );
    batch.text(
        atlas,
        &design::fit(atlas, &body, list[2] - 26.0),
        list[0] + 10.0,
        y + 27.0,
        design::muted(),
        false,
    );
}

fn inside(cursor: (f32, f32), rect: [f32; 4]) -> bool {
    cursor.0 >= rect[0]
        && cursor.0 < rect[0] + rect[2]
        && cursor.1 >= rect[1]
        && cursor.1 < rect[1] + rect[3]
}
