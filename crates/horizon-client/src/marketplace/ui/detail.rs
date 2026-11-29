//! One project's own page: its hero (icon, name, author, stats and the two buttons), its
//! description as the author published it — gallery, Markdown, the newest changelog — and, on the
//! right, what the service says about it and every version it has, each with its own Installer.
use std::cell::RefCell;
use std::rc::Rc;

use crate::design::{self, tone, Tone, ACCENT, DANGER, MUTED, SUCCESS};
use crate::hud::{HudAtlas, HudBatch};
use crate::icon;

use super::super::markdown::{self, Block};
use super::super::{catalog, version_installable, Card, DetailFrame, DetailView, Market, Source, VERSION_H};
use super::pictures;
use super::inside;

/// The page, one frame.
pub fn draw(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    size: (f32, f32),
    market: &mut Market,
    cursor: (f32, f32),
) {
    let (w, h) = size;
    let frame = DetailFrame::lay(w, h);
    design::page(batch, atlas, [w, h]);
    design::backdrop(batch, atlas, frame.card);
    design::glow(
        batch,
        atlas,
        [frame.card[0], frame.card[1], frame.card[2], 90.0],
        18.0,
        ACCENT,
        22,
    );

    // The back arrow and the way back to the list, then the close button every page has.
    design::icon_button(
        batch,
        atlas,
        frame.back,
        "chevron-left",
        Tone::Ghost,
        inside(cursor, frame.back),
    );
    let crumb = format!(
        "Marketplace  ·  {}",
        crate::lang::get_or(market.tab.lang_key(), market.tab.label())
    );
    batch.text(
        atlas,
        &design::fit(atlas, &crumb, frame.card[2] - 120.0),
        frame.back[0] + frame.back[2] + 8.0,
        frame.back[1] + 7.0,
        tone(MUTED, 220),
        false,
    );
    // What the last press did, at the other end of the same bar: "Installed", "Removed".
    if let Some((text, ok)) = &market.message {
        let label = design::fit(atlas, text, frame.card[2] - 200.0);
        let tw = HudBatch::text_width(atlas, &label);
        batch.text(
            atlas,
            &label,
            frame.close[0] - 10.0 - tw,
            frame.back[1] + 7.0,
            tone(if *ok { SUCCESS } else { DANGER }, 230),
            false,
        );
    }
    design::icon_button(batch, atlas, frame.close, "x", Tone::Ghost, inside(cursor, frame.close));

    // The scroll clamps need the content's height, which the lines know.
    let body_room = (frame.body[2] - 30.0).max(40.0);
    let mut body_total = 0.0;
    if let Some(view) = market.detail.as_ref() {
        let (total, _) = body_height(atlas, view, body_room);
        body_total = total;
        let max = (total - frame.body[3] + 6.0).max(0.0);
        let versions = view
            .detail
            .as_ref()
            .map(|d| d.versions.len())
            .unwrap_or(0);
        let vmax = (versions as f32 * (VERSION_H + 6.0) - 6.0 - frame.versions[3]).max(0.0);
        if let Some(view) = market.detail.as_mut() {
            view.scroll = view.scroll.clamp(0.0, max);
            view.version_scroll = view.version_scroll.clamp(0.0, vmax);
        }
    }
    let Some(view) = market.detail.as_ref() else {
        return;
    };

    draw_hero(batch, atlas, &frame, view, market, cursor);
    draw_body(batch, atlas, &frame, view, cursor, body_room, body_total);
    draw_side(batch, atlas, &frame, view, market, cursor);
}

/// The hero: what the project is, what it costs (nothing), and the buttons that act on it.
fn draw_hero(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    frame: &DetailFrame,
    view: &DetailView,
    market: &Market,
    cursor: (f32, f32),
) {
    let card = &view.card;
    design::glass(batch, atlas, frame.hero, 12.0);

    // The project's own tile.
    let tile = frame.icon;
    design::rounded(batch, atlas, tile, 14.0, tone(0x21113f, 255));
    design::rounded(
        batch,
        atlas,
        [tile[0] + 1.0, tile[1] + 1.0, tile[2] - 2.0, tile[3] - 2.0],
        13.0,
        tone(0x150a2c, 255),
    );
    let file = if !card.icon.is_empty() && !card.icon.starts_with("http") {
        Some(card.icon.clone())
    } else {
        card.installed.clone()
    };
    let drawn = match file.as_deref() {
        Some(file) if card.source == Source::Skins => {
            pictures::draw_body(batch, atlas, file, tile[0] + 14.0, tile[1] + 6.0, 40.0)
        }
        Some(file) => pictures::draw_image(
            batch,
            atlas,
            file,
            [tile[0] + 6.0, tile[1] + 6.0, tile[2] - 12.0, tile[3] - 12.0],
        ),
        None => false,
    };
    if !drawn {
        let initial = card.initial();
        let tw = design::text_big_width(atlas, &initial, 2.6);
        design::text_big(
            batch,
            atlas,
            &initial,
            tile[0] + (tile[2] - tw) / 2.0,
            tile[1] + tile[3] / 2.0 - 13.0,
            2.6,
            tone(ACCENT, 150),
            false,
        );
    }

    let text_x = tile[0] + tile[2] + 16.0;
    // The hero's text stops where the buttons begin, whichever of them is leftmost.
    let room = (frame.secondary[0] - 12.0 - text_x).max(60.0);
    // The name at twice the font, cut to what the buttons leave.
    let mut title = card.title.clone();
    while !title.is_empty() && design::text_big_width(atlas, &title, 2.0) > room {
        title.truncate(title.len() - 1);
    }
    if title.len() < card.title.len() && title.chars().count() > 2 {
        title.pop();
        title.push('…');
    }
    design::text_big(batch, atlas, &title, text_x, frame.hero[1] + 10.0, 2.0, design::ink(), true);

    // Author, then the category chips, then what the numbers say.
    let mut line = String::new();
    if !card.author.is_empty() {
        line.push_str(&card.author);
    }
    if !card.license.is_empty() {
        if !line.is_empty() {
            line.push_str("  ·  ");
        }
        line.push_str(&card.license);
    }
    if line.is_empty() {
        line.push_str(&super_source(card.source));
    }
    batch.text(
        atlas,
        &design::fit(atlas, &line, room),
        text_x,
        frame.hero[1] + 31.0,
        tone(ACCENT, 190),
        false,
    );

    let mut x = text_x;
    let right = text_x + room;
    for category in card.categories.iter().take(4) {
        let label = category.to_uppercase();
        let width = HudBatch::text_width(atlas, &label) + 12.0;
        if x + width > right {
            break;
        }
        design::chip(
            batch,
            atlas,
            [x, frame.hero[1] + 45.0, width, 13.0],
            &label,
            ACCENT,
        );
        x += width + 5.0;
    }
    // The stats: downloads, followers, the last update.
    let mut stats = Vec::new();
    let downloads = catalog::downloads_text(card.downloads);
    if !downloads.is_empty() {
        stats.push(crate::lang::tr("horizon.marketplace.dl", &[&downloads]));
    }
    // Followers have their own row in the panel: the hero keeps what a glance asks for.
    let date = day(&view.updated_or(card));
    if !date.is_empty() {
        stats.push(crate::lang::tr("horizon.marketplace.updated_short", &[&date]));
    }
    // The version already has its own row in the panel to the right.
    batch.text(
        atlas,
        &design::fit(atlas, &stats.join("  ·  "), room),
        text_x,
        frame.hero[1] + 66.0,
        design::muted(),
        false,
    );

    // The page's own button on the right of the hero.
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
    } else if card.is_installed() && card.source == Source::Skins {
        (
            crate::lang::get_or("horizon.marketplace.wear", "Équiper"),
            "check",
            Tone::Primary,
            true,
        )
    } else if card.is_installed() {
        (
            crate::lang::get_or("horizon.marketplace.remove", "Supprimer"),
            "trash",
            Tone::Danger,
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
        frame.action,
        &label,
        Some(glyph),
        kind,
        inside(cursor, frame.action),
        enabled,
    );
    // And the way to the project's own page, when it has one.
    let page = view
        .detail
        .as_ref()
        .map(|d| d.page_url.clone())
        .unwrap_or_default();
    if !page.is_empty() {
        design::pill(
            batch,
            atlas,
            frame.secondary,
            &crate::lang::get_or("horizon.marketplace.page", "Page du projet"),
            Some("globe"),
            Tone::Ghost,
            inside(cursor, frame.secondary),
            true,
        );
    } else if card.is_installed() && card.source != Source::Skins {
        // No service page: the button says where the file lives instead.
        let file = card.installed.clone().unwrap_or_default();
        let short = file.rsplit('/').next().unwrap_or(&file).to_owned();
        batch.text(
            atlas,
            &design::fit(atlas, &short, frame.secondary[2]),
            frame.secondary[0],
            frame.secondary[1] + 7.0,
            tone(MUTED, 220),
            false,
        );
    }
}

/// The description pane: gallery, Markdown, and the newest version's changelog.
fn draw_body(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    frame: &DetailFrame,
    view: &DetailView,
    cursor: (f32, f32),
    room: f32,
    total_height: f32,
) {
    let body = frame.body;
    design::glass(batch, atlas, body, 10.0);
    let clip = batch.vertices.len();

    let mut y = body[1] + 10.0 - view.scroll;
    // A skin's own body, or the project's first gallery shot.
    if view.card.source == Source::Skins {
        let file = view
            .card
            .installed
            .clone()
            .or_else(|| view.detail.as_ref().and_then(|d| d.gallery_files.first().cloned()));
        let width = 84.0;
        if let Some(file) = file.as_deref() {
            let x = body[0] + (body[2] - width) / 2.0;
            pictures::draw_body(batch, atlas, file, x, y + 8.0, width);
        }
        y += width * 2.0 + 20.0;
    } else {
        let gallery = view
            .detail
            .as_ref()
            .map(|d| d.gallery_files.clone())
            .unwrap_or_default();
        if let Some(first) = gallery.first() {
            let height = (body[2] * 0.34).clamp(80.0, 168.0);
            let shot = [body[0] + 10.0, y, body[2] - 20.0, height];
            design::rounded(batch, atlas, shot, 8.0, tone(0x0b0518, 255));
            // The picture keeps its own proportions inside the shot.
            let aspect = 16.0 / 9.0;
            let width = (height * aspect).min(shot[2]);
            let ox = shot[0] + (shot[2] - width) / 2.0;
            pictures::draw_image(batch, atlas, first, [ox, shot[1], width, height]);
            // The next shots, small, over the first one's bottom-right.
            for (i, file) in gallery.iter().skip(1).take(2).enumerate() {
                let small = [
                    shot[0] + shot[2] - (i as f32 + 1.0) * 76.0,
                    shot[1] + shot[3] - 40.0,
                    70.0,
                    34.0,
                ];
                design::rounded(batch, atlas, small, 4.0, tone(0x000000, 170));
                pictures::draw_image(
                    batch,
                    atlas,
                    file,
                    [small[0] + 1.0, small[1] + 1.0, small[2] - 2.0, small[3] - 2.0],
                );
            }
            y += height + 12.0;
        }
    }

    let lines = body_lines(atlas, view, room);
    for line in lines.iter() {
        let height = line.height;
        if y + height > body[1] && y < body[1] + body[3] {
            draw_line(batch, atlas, line, body[0] + 10.0, y, room);
        }
        y += height;
    }

    // What the pane showed, cut to its box; `clip_since` works on what is already there.
    batch.clip_since(clip, body[0], body[1], body[0] + body[2], body[1] + body[3]);

    // The description's own scroll bar, just inside the pane's right edge.
    let _ = cursor;
    design::scrollbar(
        batch,
        atlas,
        body[0] + body[2] - 7.0,
        body[1] + 4.0,
        body[1] + body[3] - 4.0,
        total_height.max(body[3]),
        view.scroll,
    );
}

/// What the service says, and every version the project published.
fn draw_side(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    frame: &DetailFrame,
    view: &DetailView,
    market: &Market,
    cursor: (f32, f32),
) {
    let side = frame.side;
    design::glass(batch, atlas, side, 10.0);
    let card = &view.card;
    design::caption(
        batch,
        atlas,
        &crate::lang::get_or("horizon.marketplace.details", "Détails"),
        side[0] + 10.0,
        side[1] + 8.0,
    );
    let detail = view.detail.as_ref();
    let license = detail
        .map(|d| d.license.clone())
        .filter(|l| !l.is_empty())
        .unwrap_or_else(|| card.license.clone());
    let size = detail
        .and_then(|d| d.latest_version())
        .and_then(|v| v.file())
        .map(|f| catalog::size_text(f.size))
        .unwrap_or_default();
    let game_versions = detail
        .map(|d| d.game_versions.clone())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| card.versions.clone());
    let rows: [(&str, String); 7] = [
        (
            &crate::lang::get_or("horizon.marketplace.version", "Version"),
            view.latest(),
        ),
        (
            &crate::lang::get_or("horizon.marketplace.license", "Licence"),
            dash(&license),
        ),
        (
            &crate::lang::get_or("horizon.marketplace.published", "Publié"),
            dash(&day(&card.published)),
        ),
        (
            &crate::lang::get_or("horizon.marketplace.updated", "Mis à jour"),
            dash(&day(&view.updated_or(card))),
        ),
        (
            &crate::lang::get_or("horizon.marketplace.downloads", "Téléchargements"),
            dash(&catalog::downloads_text(card.downloads)),
        ),
        (
            &crate::lang::get_or("horizon.marketplace.followers", "Suivis"),
            dash(&catalog::downloads_text(card.follows)),
        ),
        (
            &crate::lang::get_or("horizon.marketplace.size", "Taille"),
            dash(&size),
        ),
    ];
    let mut y = side[1] + 22.0;
    // Only the rows the space above the version list can hold.
    let fits = ((frame.versions[1] - y - 12.0) / 15.0).floor().max(0.0) as usize;
    let shown = fits.min(rows.len());
    for (label, value) in rows.into_iter().take(shown) {
        batch.text(
            atlas,
            &design::fit(atlas, label, side[2] / 2.0),
            side[0] + 10.0,
            y,
            tone(MUTED, 210),
            false,
        );
        let value = design::fit(atlas, &value, side[2] / 2.0 - 12.0);
        let tw = HudBatch::text_width(atlas, &value);
        batch.text(
            atlas,
            &value,
            side[0] + side[2] - 10.0 - tw,
            y,
            design::ink_soft(),
            false,
        );
        y += 15.0;
    }
    // The game versions it names, on their own line, when a line still fits.
    if !game_versions.is_empty() && y + 13.0 <= frame.versions[1] - 6.0 {
        let mut versions = game_versions.clone();
        versions.truncate(4);
        let mut text = versions.join(", ");
        if game_versions.len() > 4 {
            text.push_str(&format!(" +{}", game_versions.len() - 4));
        }
        batch.text(
            atlas,
            &design::fit(
                atlas,
                &crate::lang::tr("horizon.marketplace.game", &[&text]),
                side[2] - 20.0,
            ),
            side[0] + 10.0,
            y + 1.0,
            tone(ACCENT, 170),
            false,
        );
    }

    // Every version, newest first, each with its own Installer.
    design::divider(batch, atlas, side[0] + 10.0, frame.versions[1] - 16.0, side[2] - 20.0);
    let Some(detail) = detail else {
        let wait = if view.error.is_some() {
            crate::lang::get_or("horizon.marketplace.page_failed", "Page indisponible hors ligne")
        } else {
            crate::lang::get_or("horizon.marketplace.loading", "Chargement du catalogue…")
        };
        batch.text(
            atlas,
            &design::fit(atlas, &wait, side[2] - 20.0),
            side[0] + 10.0,
            frame.versions[1],
            tone(MUTED, 220),
            false,
        );
        return;
    };
    design::caption(
        batch,
        atlas,
        &format!(
            "{} ({})",
            crate::lang::get_or("horizon.marketplace.versions", "Versions"),
            detail.versions.len()
        ),
        side[0] + 10.0,
        frame.versions[1] - 12.0,
    );
    let clip = batch.vertices.len();
    let first = (view.version_scroll / (VERSION_H + 6.0)).floor().max(0.0) as usize;
    for (i, version) in detail
        .versions
        .iter()
        .enumerate()
        .skip(first)
        .take(frame.version_rows())
    {
        let (rect, button) = frame.version_row(i, view.version_scroll);
        if rect[1] + rect[3] < frame.versions[1]
            || rect[1] > frame.versions[1] + frame.versions[3]
        {
            continue;
        }
        let hover = inside(cursor, rect);
        design::glass_row(batch, atlas, rect, 7.0, hover);
        let installed = card.installed_version.as_deref() == Some(version.name.as_str());
        let name_room = rect[2] - 20.0;
        batch.text(
            atlas,
            &design::fit(atlas, &version.name, name_room),
            rect[0] + 8.0,
            rect[1] + 5.0,
            design::ink(),
            true,
        );
        // The release channel, then the date and the game versions it names.
        let channel = version.channel.to_lowercase();
        if channel != "release" {
            let label = if channel == "beta" { "BETA" } else { "ALPHA" };
            let width = HudBatch::text_width(atlas, label) + 10.0;
            design::chip(
                batch,
                atlas,
                [rect[0] + rect[2] - width - 7.0, rect[1] + 5.0, width, 12.0],
                label,
                if channel == "beta" { ACCENT } else { DANGER },
            );
        }
        let mut meta = day(&version.date);
        if let Some(game) = version.game_versions.first() {
            meta.push_str(&format!("  ·  {game}"));
        }
        let meta_room = button[0] - rect[0] - 14.0;
        batch.text(
            atlas,
            &design::fit(atlas, &meta, meta_room.max(24.0)),
            rect[0] + 8.0,
            rect[1] + 20.0,
            design::muted(),
            false,
        );
        if installed {
            let label = crate::lang::get_or("horizon.marketplace.installed", "Installé");
            let width = HudBatch::text_width(atlas, label.as_str()) + 26.0;
            let mark = [button[0] + button[2] - width, button[1], width, 16.0];
            design::rounded(batch, atlas, mark, 8.0, tone(SUCCESS, 34));
            icon::draw(
                batch,
                atlas,
                "check",
                [mark[0] + 6.0, mark[1] + 4.0, 8.0, 8.0],
                tone(SUCCESS, 240),
            );
            batch.text(
                atlas,
                label.as_str(),
                mark[0] + 18.0,
                mark[1] + 4.0,
                tone(SUCCESS, 230),
                false,
            );
        } else if version_installable(card, version) {
            design::pill(
                batch,
                atlas,
                button,
                &crate::lang::get_or("horizon.marketplace.install", "Installer"),
                None,
                if hover { Tone::Primary } else { Tone::Ghost },
                inside(cursor, button),
                market.busy.is_none(),
            );
        }
    }

    // The rows, cut to the window they scroll in.
    batch.clip_since(
        clip,
        frame.versions[0],
        frame.versions[1],
        frame.versions[0] + frame.versions[2],
        frame.versions[1] + frame.versions[3],
    );
    let content = detail.versions.len() as f32 * (VERSION_H + 6.0);
    design::scrollbar(
        batch,
        atlas,
        frame.versions[0] + frame.versions[2] - 5.0,
        frame.versions[1],
        frame.versions[1] + frame.versions[3],
        content,
        view.version_scroll,
    );
}

impl DetailView {
    /// The date the service last touched the project, else what the card said.
    fn updated_or<'a>(&'a self, card: &'a Card) -> String {
        self.detail
            .as_ref()
            .map(|d| d.updated.clone())
            .filter(|d| !d.is_empty())
            .unwrap_or_else(|| card.updated.clone())
    }
}

/// Where the project comes from, when it names no author and no licence.
fn super_source(source: Source) -> String {
    let fallback = match source {
        Source::Mods => "Registre Horizon",
        Source::Packs => "Modrinth · pack de ressources",
        Source::Shaders => "Modrinth · shaders",
        Source::Skins => "MineSkin",
        Source::Installed => "Installé",
    };
    let key = match source {
        Source::Mods => "horizon.marketplace.from.mods",
        Source::Packs => "horizon.marketplace.from.packs",
        Source::Shaders => "horizon.marketplace.from.shaders",
        Source::Skins => "horizon.marketplace.from.skins",
        Source::Installed => "horizon.marketplace.from.installed",
    };
    crate::lang::get_or(key, fallback)
}

fn dash(text: &str) -> String {
    if text.trim().is_empty() {
        "—".to_owned()
    } else {
        text.to_owned()
    }
}

/// `2026-11-21T10:20:30Z` → `2026-11-21`, and a plain date as it is.
fn day(stamp: &str) -> String {
    // Only a real timestamp is cut: "MIT" keeps its T.
    match stamp.split_once('T') {
        Some((head, _))
            if head.len() == 10 && head.as_bytes().first().is_some_and(u8::is_ascii_digit) =>
        {
            head.to_owned()
        }
        _ => stamp.to_owned(),
    }
}

// ---------------------------------------------------------------------------------------------
// The description's lines: a cached, wrapped, styled view of the project's Markdown.
// ---------------------------------------------------------------------------------------------

/// How one line of a description is drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Look {
    H1,
    H2,
    H3,
    Text,
    Bullet,
    Quote,
    Code,
    Rule,
    Space,
}

/// One wrapped line, at its own height.
struct Line {
    text: String,
    look: Look,
    height: f32,
}

thread_local! {
    /// The last description laid out, so a page is parsed and wrapped once per width.
    static LINES: RefCell<Option<(u64, f32, Rc<Vec<Line>>)>> = const { RefCell::new(None) };
}

/// The description's lines, and the height the whole content takes.
fn body_height(atlas: &HudAtlas, view: &DetailView, room: f32) -> (f32, Rc<Vec<Line>>) {
    let lines = body_lines(atlas, view, room);
    let extra = match view.card.source {
        Source::Skins => 84.0 * 2.0 + 20.0,
        _ => {
            let gallery = view
                .detail
                .as_ref()
                .map(|d| d.gallery_files.len())
                .unwrap_or(0);
            if gallery > 0 {
                (room * 0.34).clamp(80.0, 168.0) + 12.0
            } else {
                0.0
            }
        }
    };
    let total = 20.0 + extra + lines.iter().map(|l| l.height).sum::<f32>();
    (total, lines)
}

fn body_lines(atlas: &HudAtlas, view: &DetailView, room: f32) -> Rc<Vec<Line>> {
    // A published page can be very long: the layout draws a die-shape, not a novel.
    let mut body: String = view
        .detail
        .as_ref()
        .map(|d| d.body.chars().take(12_000).collect())
        .unwrap_or_default();
    // A skin's own page: what it is and how to wear it.
    if body.trim().is_empty() && view.card.source == Source::Skins {
        body = format!(
            "# {}\n\n{}\n",
            view.card.title,
            crate::lang::get_or(
                "horizon.marketplace.skin_note",
                "Skin de la galerie MineSkin. Télécharge-le pour l'ajouter à tes skins, puis choisis Équiper pour le porter en jeu.",
            )
        );
    }
    let changelog = view
        .detail
        .as_ref()
        .and_then(|d| d.latest_version())
        .map(|v| (v.name.clone(), v.changelog.clone()))
        .unwrap_or_default();
    let key = hash(&format!(
        "{}\u{1}{}\u{1}{}\u{1}{}",
        view.card.id, body, changelog.0, changelog.1
    ));
    if let Some((cached_key, cached_room, lines)) = LINES.with(|c| c.borrow().clone())
        && cached_key == key
        && (cached_room - room).abs() < 0.5
    {
        return lines;
    }
    let mut blocks = markdown::parse(&body);
    if !changelog.1.trim().is_empty() {
        blocks.push(Block::Space);
        blocks.push(Block::Heading(
            format!(
                "{} {}",
                crate::lang::get_or("horizon.marketplace.changelog", "Nouveautés de"),
                changelog.0
            ),
            2,
        ));
        blocks.extend(markdown::parse(&changelog.1));
    }
    if blocks.is_empty() {
        blocks.push(Block::Paragraph(crate::lang::get_or(
            "horizon.marketplace.no_description",
            "Ce projet n'a pas publié de description.",
        )));
    }
    let mut lines: Vec<Line> = Vec::new();
    for block in blocks {
        match block {
            Block::Heading(text, level) => {
                let (look, scale, height) = match level {
                    1 => (Look::H1, 1.5, 20.0),
                    2 => (Look::H2, 1.2, 17.0),
                    _ => (Look::H3, 1.0, 14.0),
                };
                let lines_room = room - 4.0;
                for part in design::wrap_lines(atlas, &text, lines_room / scale, 6) {
                    lines.push(Line { text: part, look, height });
                }
            }
            Block::Paragraph(text) => {
                for part in design::wrap_lines(atlas, &text, room, 400) {
                    lines.push(Line { text: part, look: Look::Text, height: 11.0 });
                }
            }
            Block::Bullet(text, depth) => {
                let indent = 10.0 + depth as f32 * 10.0;
                for (i, part) in design::wrap_lines(atlas, &text, room - indent, 20).into_iter().enumerate() {
                    lines.push(Line {
                        text: if i == 0 { part } else { format!("  {part}") },
                        look: Look::Bullet,
                        height: 11.0,
                    });
                }
            }
            Block::Quote(text) => {
                for part in design::wrap_lines(atlas, &text, room - 12.0, 20) {
                    lines.push(Line { text: part, look: Look::Quote, height: 11.0 });
                }
            }
            Block::Code(text) => {
                for code in text.lines() {
                    for part in design::wrap_lines(atlas, code, room - 12.0, 4) {
                        lines.push(Line { text: part, look: Look::Code, height: 10.0 });
                    }
                }
            }
            Block::Rule => lines.push(Line {
                text: String::new(),
                look: Look::Rule,
                height: 10.0,
            }),
            Block::Space => {
                if !matches!(lines.last(), Some(Line { look: Look::Space, .. })) {
                    lines.push(Line { text: String::new(), look: Look::Space, height: 6.0 });
                }
            }
        }
        if lines.len() > 600 {
            break;
        }
    }
    let lines = Rc::new(lines);
    LINES.with(|c| *c.borrow_mut() = Some((key, room, lines.clone())));
    lines
}

/// One description line at `(x, y)`.
fn draw_line(batch: &mut HudBatch, atlas: &HudAtlas, line: &Line, x: f32, y: f32, room: f32) {
    match line.look {
        Look::H1 => {
            design::text_big(batch, atlas, &line.text, x, y, 1.5, design::ink(), false);
        }
        Look::H2 => {
            design::text_big(batch, atlas, &line.text, x, y + 1.0, 1.2, design::ink(), false);
        }
        Look::H3 => {
            batch.text(atlas, &line.text, x, y + 2.0, tone(ACCENT, 225), true);
        }
        Look::Text => {
            batch.text(atlas, &line.text, x, y, design::ink_soft(), false);
        }
        Look::Bullet => {
            design::rounded(batch, atlas, [x + 2.0, y + 4.0, 3.0, 3.0], 1.5, tone(ACCENT, 210));
            batch.text(atlas, &line.text, x + 10.0, y, design::ink_soft(), false);
        }
        Look::Quote => {
            design::rounded(batch, atlas, [x, y, 2.0, line.height - 1.0], 1.0, tone(ACCENT, 120));
            batch.text(atlas, &line.text, x + 8.0, y, design::muted(), false);
        }
        Look::Code => {
            design::rounded(
                batch,
                atlas,
                [x - 2.0, y, room + 4.0, line.height],
                3.0,
                tone(0xffffff, 7),
            );
            batch.text(atlas, &line.text, x + 4.0, y + 1.0, tone(0xcfd2dd, 240), false);
        }
        Look::Rule => {
            design::divider(batch, atlas, x, y + 4.0, room);
        }
        Look::Space => {}
    }
}

/// FNV-1a of a description, for the layout cache's key.
fn hash(text: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x1000_0000_01b3);
    }
    hash
}
