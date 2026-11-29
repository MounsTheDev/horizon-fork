//! The Play Multiplayer page, drawn as the dark mockup: a header with the filter, a glass panel
//! of server rows, and a two-row footer of actions. Every rectangle goes through the live layout
//! editor (`F2`), so the page can be nudged without a rebuild.
use super::{Icons, Ping, ServerEntry};
use crate::design::{self, tone, ACCENT, DANGER, INK, MUTED, SUCCESS};
use crate::hud::{HudAtlas, HudBatch};

/// The row pitch of the server list.
pub(super) const ROW_H: f32 = 48.0;
const ROW_GAP: f32 = 8.0;
/// The section heading above a group of rows.
const SECTION_H: f32 = 18.0;
/// The scan line at the bottom of the panel.
const SCAN_H: f32 = 16.0;

/// Every rectangle of the page, so a draw and a press agree.
pub(super) struct Frame {
    pub col_w: f32,
    pub head: [f32; 4],
    pub search: [f32; 4],
    pub panel: [f32; 4],
    pub join: [f32; 4],
    pub direct: [f32; 4],
    pub add: [f32; 4],
    pub edit: [f32; 4],
    pub remove: [f32; 4],
    pub refresh: [f32; 4],
    pub close: [f32; 4],
}

fn slot(id: &str, r: [f32; 4]) -> [f32; 4] {
    crate::ui_layout::rect(id, r)
}

/// The page's geometry: a centred column, its footer pinned to the bottom.
pub(super) fn frame(w: f32, h: f32) -> Frame {
    let col_w = (w - 20.0).min(448.0).floor();
    let col_x = ((w - col_w) / 2.0).floor();
    let head = slot("mp.head", [col_x + 2.0, 8.0, col_w - 4.0, 30.0]);
    let sw = (col_w * 0.44).min(190.0).floor();
    let search = slot("mp.search", [col_x + col_w - sw - 24.0, 12.0, sw, 20.0]);
    // The footer: Rejoindre / Connexion directe / Ajouter, then the three management buttons.
    let row1 = 24.0;
    let row2 = 20.0;
    let foot_bottom = h - 8.0;
    let gap = 4.0;
    let join_y = foot_bottom - row1 - gap - row2;
    let pad = 3.0;
    let third = ((col_w - pad * 2.0 - 8.0) / 3.0).floor();
    let join = slot("mp.join", [col_x + pad, join_y, third, row1]);
    let direct = slot("mp.direct", [col_x + pad + third + 4.0, join_y, third, row1]);
    let add = slot(
        "mp.add",
        [col_x + pad + (third + 4.0) * 2.0, join_y, third, row1],
    );
    let edit = slot(
        "mp.edit",
        [col_x + pad, join_y + row1 + gap, third, row2],
    );
    let remove = slot(
        "mp.delete",
        [col_x + pad + third + 4.0, join_y + row1 + gap, third, row2],
    );
    let refresh = slot(
        "mp.refresh",
        [
            col_x + pad + (third + 4.0) * 2.0,
            join_y + row1 + gap,
            third,
            row2,
        ],
    );
    let panel_top = head[1] + head[3] + 6.0;
    let panel = slot(
        "mp.panel",
        [
            col_x,
            panel_top,
            col_w,
            (join_y - 6.0 - panel_top).max(60.0),
        ],
    );
    Frame {
        col_w,
        head,
        search,
        panel,
        join,
        direct,
        add,
        edit,
        remove,
        refresh,
        close: slot("mp.close", [col_x + col_w - 18.0, 10.0, 18.0, 14.0]),
    }
}

/// The bottom of the rows' window: the scan line keeps its own band.
pub(super) fn list_bottom(f: &Frame) -> f32 {
    f.panel[1] + f.panel[3] - SCAN_H - 8.0
}

/// A row of the list: a world a friend hosts on the network, or a saved server.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Item {
    Lan(usize),
    Saved(usize),
}

/// The rows in drawing order: the friends' worlds, then the saved servers.
pub(super) fn items(lan: usize, saved: usize, query: &str, names: &[&str], motds: &[&str]) -> Vec<Item> {
    let needle = query.trim().to_lowercase();
    let hit = |a: &str, b: &str| {
        needle.is_empty()
            || a.to_lowercase().contains(&needle)
            || b.to_lowercase().contains(&needle)
    };
    let mut out = Vec::new();
    for k in 0..lan {
        if hit(names.get(k).copied().unwrap_or(""), motds.get(k).copied().unwrap_or("")) {
            out.push(Item::Lan(k));
        }
    }
    for k in 0..saved {
        if hit(names.get(lan + k).copied().unwrap_or(""), motds.get(lan + k).copied().unwrap_or("")) {
            out.push(Item::Saved(k));
        }
    }
    out
}

/// How tall the rows are, headings and the scan line included.
pub(super) fn content_height(rows: usize, lan: usize, saved: usize) -> f32 {
    let mut height = 0.0;
    if lan > 0 {
        height += SECTION_H;
    }
    if saved > 0 {
        height += SECTION_H;
    }
    height + rows as f32 * (ROW_H + ROW_GAP) + SCAN_H
}

/// Where each row sits, from the panel's top edge and the scroll.
fn row_tops(frame: &Frame, lan: usize, saved: usize, rows: &[Item]) -> Vec<(Item, f32)> {
    let mut y = frame.panel[1] + 6.0;
    let mut out = Vec::new();
    let mut section_done = (lan == 0, saved == 0);
    for item in rows {
        match item {
            Item::Lan(_) if !section_done.0 => {
                section_done.0 = true;
                y += SECTION_H;
            }
            Item::Saved(_) if !section_done.1 => {
                section_done.1 = true;
                y += SECTION_H;
            }
            _ => {}
        }
        out.push((*item, y));
        y += ROW_H + ROW_GAP;
    }
    out
}


/// Which row of the panel a point is over, and where on it.
#[derive(Clone, Copy, Debug)]
pub(super) struct RowHit {
    pub item: Item,
    pub up: bool,
    pub down: bool,
}

pub(super) fn row_hit(
    cursor: (f32, f32),
    frame: Frame,
    lan: usize,
    saved: usize,
    rows: &[Item],
    scroll: f32,
) -> Option<RowHit> {
    if !inside(cursor, frame.panel) {
        return None;
    }
    let tops = row_tops(&frame, lan, saved, rows);
    let panel = frame.panel;
    for (index, (item, y)) in tops.iter().enumerate() {
        let rect = [panel[0] + 6.0, *y - scroll, panel[2] - 12.0, ROW_H];
        // The panel clips its rows: a row the pointer reaches outside the panel is no row.
        let top = rect[1].max(panel[1]);
        if cursor.1 >= top && cursor.1 <= rect[1] + ROW_H && inside_x(cursor, rect) {
            let arrows = arrows_rect(rect);
            return Some(RowHit {
                item: *item,
                up: index > 0 && inside(cursor, [arrows[0], arrows[1], arrows[2], 8.0]),
                down: index + 1 < rows.len()
                    && inside(cursor, [arrows[0], arrows[1] + 9.0, arrows[2], 8.0]),
            });
        }
    }
    None
}

/// The two arrows' column: the row's right end, in a lane the text never enters (`RIGHT_LANE`).
fn arrows_rect(row: [f32; 4]) -> [f32; 4] {
    [
        row[0] + row[2] - 16.0,
        row[1] + row[3] / 2.0 - 9.0,
        12.0,
        18.0,
    ]
}

/// The pixels the arrows' lane takes at the row's right end, always: the right column keeps its
/// place whether the arrows show or not, so a hover never moves a badge.
pub(super) const RIGHT_LANE: f32 = 18.0;

fn inside(p: (f32, f32), r: [f32; 4]) -> bool {
    p.0 >= r[0] && p.0 < r[0] + r[2] && p.1 >= r[1] && p.1 < r[1] + r[3]
}

fn inside_x(p: (f32, f32), r: [f32; 4]) -> bool {
    p.0 >= r[0] && p.0 < r[0] + r[2]
}

/// The five signal bars of the mockup: how many light up follows the ping.
fn ping_bars(batch: &mut HudBatch, atlas: &HudAtlas, x: f32, y: f32, ms: Option<u128>) {
    let (lit, rgb) = match ms {
        Some(0..=40) => (5, SUCCESS),
        Some(41..=80) => (4, SUCCESS),
        Some(81..=150) => (3, 0xffb84d),
        Some(_) => (2, DANGER),
        None => (0, MUTED),
    };
    for i in 0..5u32 {
        let bar_h = 2.0 + i as f32;
        let color = if i < lit {
            tone(rgb, 255)
        } else {
            tone(0xffffff, 26)
        };
        batch.fill(
            atlas,
            x + i as f32 * 3.0,
            y - bar_h,
            2.0,
            bar_h,
            color,
        );
    }
}

/// A count with its maximum, the maximum dimmer: the mockup's `12/20`.
fn players_line(batch: &mut HudBatch, atlas: &HudAtlas, x: f32, y: f32, online: i64, max: i64, rgb: u32) -> f32 {
    let left = online.to_string();
    let right = format!("/{max}");
    batch.text(atlas, &left, x, y, tone(rgb, 235), false);
    let w = HudBatch::text_width(atlas, &left);
    batch.text(atlas, &right, x + w, y, tone(0x9a86ff, 120), false);
    w + HudBatch::text_width(atlas, &right)
}

/// The whole page: header, filter, the scrolling panel, the footer of actions.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_list(
    atlas: &HudAtlas,
    batch: &mut HudBatch,
    servers: &[ServerEntry],
    pings: &std::collections::HashMap<String, Ping>,
    icons: &Icons,
    games: &[crate::lan::discovery::LanGame],
    selected: Option<usize>,
    query: &str,
    search_focus: bool,
    scroll: f32,
    cursor: (f32, f32),
    hide_address: bool,
) {
    let (w, h) = (batch.width, batch.height);
    let f = frame(w.ceil(), h.ceil());
    design::page(batch, atlas, [w, h]);

    design::page_header(
        batch,
        atlas,
        f.head,
        "globe",
        &crate::lang::get_or("multiplayer.title", "Play Multiplayer"),
        &crate::lang::get_or(
            "horizon.mp.subtitle",
            "Pick a server, or join a game on your network",
        ),
    );

    // The filter, top right of the header.
    crate::design::field(batch, atlas, f.search, search_focus);
    crate::icon::draw(
        batch,
        atlas,
        "search",
        [f.search[0] + 6.0, f.search[1] + 6.0, 8.0, 8.0],
        tone(ACCENT, if search_focus { 255 } else { 140 }),
    );
    if query.is_empty() {
        batch.text(
            atlas,
            &crate::lang::get_or("horizon.mp.filter", "Filter servers…"),
            f.search[0] + 18.0,
            f.search[1] + (f.search[3] - 8.0) / 2.0,
            tone(0x9a86ff, 110),
            false,
        );
    } else {
        batch.text(
            atlas,
            &fit(atlas, query, f.search[2] - 26.0),
            f.search[0] + 18.0,
            f.search[1] + (f.search[3] - 8.0) / 2.0,
            design::ink(),
            false,
        );
    }
    design::icon_button(
        batch,
        atlas,
        f.close,
        "x",
        design::Tone::Ghost,
        inside(cursor, f.close),
    );

    // The panel, and its rows clipped to it.
    design::glass(batch, atlas, f.panel, 12.0);
    let names: Vec<&str> = games
        .iter()
        .map(|g| g.motd.as_str())
        .chain(servers.iter().map(|s| s.name.as_str()))
        .collect();
    let motds: Vec<&str> = games
        .iter()
        .map(|g| g.address.as_str())
        .chain(servers.iter().map(|s| s.ip.as_str()))
        .collect();
    let rows = items(games.len(), servers.len(), query, &names, &motds);
    let first = batch.vertices.len();
    let mut section_lan = games.is_empty();
    let mut section_saved = servers.is_empty();
    let mut y = f.panel[1] + 6.0 - scroll;
    for (index, item) in rows.iter().enumerate() {
        match item {
            Item::Lan(_) if !section_lan => {
                section_lan = true;
                heading(
                    batch,
                    atlas,
                    &f,
                    y,
                    &crate::lang::get_or("horizon.mp.friends_worlds", "Friends' worlds"),
                    &crate::lang::get_or("horizon.mp.online", "online"),
                    SUCCESS,
                    games.len() as u32,
                );
                y += SECTION_H;
            }
            Item::Saved(_) if !section_saved => {
                section_saved = true;
                heading(
                    batch,
                    atlas,
                    &f,
                    y,
                    &crate::lang::get_or("horizon.mp.saved", "Saved servers"),
                    "",
                    ACCENT,
                    servers.len() as u32,
                );
                y += SECTION_H;
            }
            _ => {}
        }
        let rect = [f.panel[0] + 6.0, y, f.panel[2] - 12.0, ROW_H];
        if rect[1] + ROW_H >= f.panel[1] + 4.0 && rect[1] <= list_bottom(&f) {
            match *item {
                Item::Lan(k) => {
                    let game = &games[k];
                    let is_selected = selected == Some(servers.len() + k);
                    design::glass_row(batch, atlas, rect, 10.0, inside(cursor, rect));
                    if is_selected {
                        design::rounded(batch, atlas, rect, 10.0, tone(SUCCESS, 40));
                    }
                    let tile = [rect[0] + 7.0, rect[1] + 6.0, 36.0, 36.0];
                    design::rounded(batch, atlas, tile, 11.0, tone(SUCCESS, 40));
                    batch.sprite_scaled(
                        atlas,
                        "gui/sprites/server_list/lan",
                        tile[0] + 9.0,
                        tile[1] + 9.0,
                        16.0,
                        16.0,
                        u32::MAX,
                    );
                    let join = [rect[0] + rect[2] - 62.0, rect[1] + 14.0, 54.0, 20.0];
                    // The text column stops short of the Join pill.
                    let room = (join[0] - (rect[0] + 51.0) - 10.0).max(24.0);
                    batch.text(
                        atlas,
                        &fit(atlas, &game.motd, room),
                        rect[0] + 51.0,
                        rect[1] + 9.0,
                        tone(INK, 245),
                        true,
                    );
                    design::chip(
                        batch,
                        atlas,
                        [rect[0] + 51.0, rect[1] + 23.0, 52.0, 12.0],
                        &crate::lang::get_or("lanServer.title", "LAN world"),
                        SUCCESS,
                    );
                    let address = if hide_address {
                        crate::lang::get_or("selectServer.hiddenAddress", "(Hidden)")
                    } else {
                        game.address.clone()
                    };
                    batch.text(
                        atlas,
                        &fit(atlas, &address, 96.0),
                        rect[0] + 109.0,
                        rect[1] + 25.0,
                        tone(0x9a86ff, 120),
                        false,
                    );
                    design::pill(
                        batch,
                        atlas,
                        join,
                        &crate::lang::get_or("horizon.friends.join", "Join"),
                        Some("play"),
                        design::Tone::Primary,
                        inside(cursor, join),
                        true,
                    );
                }
                Item::Saved(k) => {
                    let server = &servers[k];
                    let is_selected = selected == Some(k);
                    design::glass_row(batch, atlas, rect, 10.0, inside(cursor, rect));
                    if is_selected {
                        design::rounded(batch, atlas, rect, 10.0, tone(ACCENT, 36));
                    }
                    let tile = [rect[0] + 7.0, rect[1] + 6.0, 36.0, 36.0];
                    design::rounded(batch, atlas, tile, 11.0, tone(0x090412, 240));
                    let icon = icons.lock().ok();
                    super::draw_server_icon(
                        atlas,
                        batch,
                        icon.as_ref().and_then(|m| m.get(&server.ip)).map(|p| p.as_slice()),
                        index,
                        tile[0] + 1.0,
                        tile[1] + 1.0,
                    );
                    drop(icon);
                    let ping = pings.get(&server.ip);
                    let (motd, players, ms, incompatible) = match ping {
                        Some(Ping::Ok {
                            motd, players, ms, ..
                        }) => (motd.clone(), *players, Some(*ms), None),
                        Some(Ping::Incompatible {
                            motd,
                            players,
                            version,
                            ..
                        }) => (
                            motd.clone(),
                            *players,
                            None,
                            Some(version.resolve_legacy().plain()),
                        ),
                        Some(Ping::Failed(_)) => (
                            crate::text::Text::literal(crate::lang::get_or(
                                "multiplayer.status.cannot_connect",
                                "Can't connect to server",
                            )),
                            None,
                            None,
                            None,
                        ),
                        _ => (
                            crate::text::Text::literal(crate::lang::get_or(
                                "multiplayer.status.pinging",
                                "Pinging…",
                            )),
                            None,
                            None,
                            None,
                        ),
                    };
                    // The right column: the address chip over the ping, both right-aligned and
                    // fitted, so no text ever runs past the row.
                    let right = rect[0] + rect[2] - RIGHT_LANE;
                    let ip = fit(atlas, &server.ip, 96.0);
                    let ip_w = HudBatch::text_width(atlas, &ip) + 8.0;
                    design::chip(
                        batch,
                        atlas,
                        [right - ip_w, rect[1] + 8.0, ip_w, 11.0],
                        &ip,
                        ACCENT,
                    );
                    let text_x = rect[0] + 51.0;
                    let room = (right - 104.0 - text_x).max(24.0);
                    batch.text(
                        atlas,
                        &fit(atlas, &server.name, room),
                        text_x,
                        rect[1] + 8.0,
                        tone(INK, 245),
                        true,
                    );
                    let motd = motd.resolve_legacy();
                    batch.text_styled(
                        atlas,
                        &atlas.font.split(&motd, room)[0],
                        text_x,
                        rect[1] + 21.0,
                        tone(0xc9bdf5, 235),
                        false,
                    );
                    let ms_label = match (ms, &incompatible) {
                        (Some(ms), _) => format!("{ms} ms"),
                        (None, Some(version)) => version.clone(),
                        _ => "—".to_owned(),
                    };
                    let ms_label = fit(atlas, &ms_label, 56.0);
                    let mw = HudBatch::text_width(atlas, &ms_label);
                    ping_bars(batch, atlas, right - mw - 18.0, rect[1] + 33.0, ms);
                    batch.text(
                        atlas,
                        &ms_label,
                        right - mw,
                        rect[1] + 33.0,
                        tone(0x9a86ff, 120),
                        false,
                    );
                    let players_at = rect[1] + 33.0;
                    match players {
                        Some((online, max)) => {
                            let pw = players_line(batch, atlas, 0.0, 0.0, online, max, ACCENT) + 8.0;
                            players_line(
                                batch,
                                atlas,
                                right - mw - 26.0 - pw,
                                players_at,
                                online,
                                max,
                                ACCENT,
                            );
                        }
                        None => {
                            if !incompatible.is_some() {
                                let unknown =
                                    crate::lang::get_or("multiplayer.status.unknown", "???");
                                let uw = HudBatch::text_width(atlas, &unknown);
                                batch.text(
                                    atlas,
                                    &unknown,
                                    right - mw - 26.0 - uw,
                                    players_at,
                                    tone(MUTED, 200),
                                    false,
                                );
                            }
                        }
                    }
                    // The two arrows, in their own lane, over a faint rail so the lane reads as
                    // a control and never covers the address chip.
                    let arrows = arrows_rect(rect);
                    design::rounded(
                        batch,
                        atlas,
                        [arrows[0], arrows[1] + 1.0, arrows[2], arrows[3] - 2.0],
                        5.0,
                        tone(0xffffff, 10),
                    );
                    crate::icon::draw(
                        batch,
                        atlas,
                        "chevron-up",
                        [arrows[0] + 2.0, arrows[1] - 1.0, 8.0, 8.0],
                        tone(ACCENT, if inside(cursor, rect) { 230 } else { 120 }),
                    );
                    crate::icon::draw(
                        batch,
                        atlas,
                        "chevron-down",
                        [arrows[0] + 2.0, arrows[1] + 10.0, 8.0, 8.0],
                        tone(ACCENT, if inside(cursor, rect) { 230 } else { 120 }),
                    );
                }
            }
        }
        y += ROW_H + ROW_GAP;
    }
    // The empty state, and the LAN scan line, at the bottom of the panel.
    if rows.is_empty() {
        let card = [
            f.panel[0] + 10.0,
            f.panel[1] + 16.0,
            f.panel[2] - 20.0,
            40.0,
        ];
        design::glass(batch, atlas, card, 10.0);
        let text = crate::lang::get_or(
            "horizon.mp.empty",
            "No server or friend's world found.",
        );
        let tw = HudBatch::text_width(atlas, &text);
        batch.text(
            atlas,
            &text,
            card[0] + (card[2] - tw) / 2.0,
            card[1] + 10.0,
            tone(0x9a86ff, 170),
            false,
        );
        let hint = crate::lang::get_or("horizon.mp.empty_hint", "Add one with the button below.");
        let hw = HudBatch::text_width(atlas, &hint);
        batch.text(
            atlas,
            &hint,
            card[0] + (card[2] - hw) / 2.0,
            card[1] + 22.0,
            tone(0x9a86ff, 100),
            false,
        );
    }
    let scan_y = f.panel[1] + f.panel[3] - SCAN_H - 4.0;
    design::divider(batch, atlas, f.panel[0] + 10.0, scan_y - 3.0, f.panel[2] - 20.0);
    let scan = crate::lang::get_or(
        "lanServer.scanning",
        "Scanning for games on your local network",
    );
    let sw = HudBatch::text_width(atlas, &scan);
    let sx = f.panel[0] + (f.panel[2] - sw) / 2.0;
    batch.fill_disc(
        atlas,
        [sx - 8.0, scan_y + 4.0],
        2.0,
        tone(ACCENT, 200),
    );
    batch.text(atlas, &scan, sx, scan_y, tone(0x9a86ff, 120), false);
    let first_row = if rows.is_empty() { batch.vertices.len() } else { first };
    batch.clip_since(
        first_row,
        f.panel[0],
        f.panel[1],
        f.panel[0] + f.panel[2],
        list_bottom(&f),
    );

    // The footer: the primary actions over the management ones.
    design::glass(batch, atlas, [f.join[0] - 3.0, f.join[1] - 3.0, f.col_w - 0.0, 3.0 + ROW_H + 19.0], 12.0);
    let saved = selected.is_some_and(|i| i < servers.len());
    let any = selected.is_some();
    design::pill(
        batch,
        atlas,
        f.join,
        &crate::lang::get_or("selectServer.select", "Join Server"),
        Some("play"),
        design::Tone::Primary,
        inside(cursor, f.join),
        any,
    );
    design::pill(
        batch,
        atlas,
        f.direct,
        &crate::lang::get_or("horizon.mp.direct", "Direct Connection"),
        Some("zap"),
        design::Tone::Ghost,
        inside(cursor, f.direct),
        true,
    );
    design::pill(
        batch,
        atlas,
        f.add,
        &crate::lang::get_or("selectServer.add", "Add Server"),
        Some("plus"),
        design::Tone::Ghost,
        inside(cursor, f.add),
        true,
    );
    design::pill(
        batch,
        atlas,
        f.edit,
        &crate::lang::get_or("selectServer.edit", "Edit"),
        Some("pencil"),
        design::Tone::Quiet,
        inside(cursor, f.edit),
        saved,
    );
    design::pill(
        batch,
        atlas,
        f.remove,
        &crate::lang::get_or("selectServer.delete", "Delete"),
        Some("trash"),
        design::Tone::Danger,
        inside(cursor, f.remove),
        saved,
    );
    design::pill(
        batch,
        atlas,
        f.refresh,
        &crate::lang::get_or("selectServer.refresh", "Refresh"),
        Some("refresh"),
        design::Tone::Quiet,
        inside(cursor, f.refresh),
        true,
    );
}

/// A section heading: a coloured dot, the label in small caps, and a count chip.
fn heading(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    f: &Frame,
    y: f32,
    label: &str,
    _suffix: &str,
    rgb: u32,
    count: u32,
) {
    let x = f.panel[0] + 10.0;
    batch.fill_disc(atlas, [x + 2.0, y + 7.0], 2.0, tone(rgb, 230));
    let count_text = count.to_string();
    let cw = HudBatch::text_width(atlas, &count_text) + 12.0;
    let room = (f.panel[2] - 20.0 - cw - 12.0).max(20.0);
    batch.text(
        atlas,
        &fit(atlas, &label.to_uppercase(), room),
        x + 9.0,
        y + 3.0,
        tone(0x9a86ff, 160),
        false,
    );
    design::chip(
        batch,
        atlas,
        [f.panel[0] + f.panel[2] - 10.0 - cw, y + 2.0, cw, 11.0],
        &count_text,
        rgb,
    );
}

/// `text`, cut to `room` pixels with a trailing ellipsis.
fn fit(atlas: &HudAtlas, text: &str, room: f32) -> String {
    if room <= 0.0 {
        return String::new();
    }
    if HudBatch::text_width(atlas, text) <= room {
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

/// The geometry of the page's modal card: Add/Edit Server, Direct Connection, Join a Friend.
/// `fields` is how many text fields it holds, `packs` whether the resource pack cycle row is in
/// it. Every caller draws and hit-tests from the same numbers.
pub(super) struct Modal {
    pub card: [f32; 4],
    pub title_y: f32,
    pub label_y: Vec<f32>,
    pub box_y: Vec<f32>,
    pub packs: [f32; 4],
    pub primary: [f32; 4],
    pub cancel: [f32; 4],
}

/// A field's label, its box, and the room between one field and the next.
const FIELD_PITCH: f32 = 38.0;
const FIELD_GAP: f32 = 12.0;
const FIELD_H: f32 = 20.0;
const BUTTON_H: f32 = 20.0;

pub(super) fn modal(w: f32, h: f32, fields: Fields, packs: bool) -> Modal {
    let (w, h) = (w.ceil(), h.ceil());
    // The card's inner width holds the 200-wide boxes the fields draw.
    let card_w = 232.0;
    let n = fields.count();
    let packs_h = if packs { 36.0 } else { 0.0 };
    let inner = 34.0 + n as f32 * FIELD_PITCH + packs_h + 6.0 + BUTTON_H + 4.0 + BUTTON_H + 10.0;
    let card_x = ((w - card_w) / 2.0).floor();
    let card_y = ((h - inner) / 2.0).floor().max(6.0);
    let mut label_y = Vec::new();
    let mut box_y = Vec::new();
    let mut y = card_y + 32.0;
    for _ in 0..n {
        label_y.push(y);
        box_y.push(y + FIELD_GAP);
        y += FIELD_PITCH;
    }
    let packs_rect = [((w / 2.0).floor() - 100.0), y + 12.0, 200.0, 18.0];
    let primary_y = if packs {
        packs_rect[1] + 18.0 + 8.0
    } else {
        y + 4.0
    };
    Modal {
        card: [card_x, card_y, card_w, inner],
        title_y: card_y + 12.0,
        label_y,
        box_y,
        packs: packs_rect,
        primary: [((w / 2.0).floor() - 100.0), primary_y, 200.0, BUTTON_H],
        cancel: [
            ((w / 2.0).floor() - 100.0),
            primary_y + BUTTON_H + 4.0,
            200.0,
            BUTTON_H,
        ],
    }
}

/// How many fields a modal holds.
#[derive(Clone, Copy)]
pub(super) enum Fields {
    One,
    Two,
}

impl Fields {
    fn count(self) -> usize {
        match self {
            Fields::One => 1,
            Fields::Two => 2,
        }
    }
}
