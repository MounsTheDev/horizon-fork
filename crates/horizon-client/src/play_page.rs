//! The Play page: one screen for the three ways into a game — the worlds of this folder (and the
//! creation of a new one), the friends who are online with the world they opened, and the saved
//! servers. It replaces the two separate entries the menu had, and it is drawn entirely by
//! `design`, so the layout file can move any of its blocks.

use crate::design;
use crate::hud::{HudAtlas, HudBatch};
use crate::ui::EditBox;
use horizon_protocol::servers::{self, ServerEntry};
use std::path::{Path, PathBuf};

/// The page's three sections.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Worlds,
    Friends,
    Servers,
}

impl Tab {
    fn icon(self) -> &'static str {
        match self {
            Self::Worlds => "blocks",
            Self::Friends => "users",
            Self::Servers => "server",
        }
    }

    fn label(self) -> String {
        match self {
            Self::Worlds => tr("horizon.play.worlds", "Mondes"),
            Self::Friends => tr("horizon.play.friends", "Amis"),
            Self::Servers => tr("horizon.play.servers", "Serveurs"),
        }
    }

    fn subtitle(self) -> String {
        match self {
            Self::Worlds => tr(
                "horizon.play.worlds_sub",
                "Tes mondes, et un monde neuf",
            ),
            Self::Friends => tr(
                "horizon.play.friends_sub",
                "Qui joue, et le rejoindre",
            ),
            Self::Servers => tr(
                "horizon.play.servers_sub",
                "Tes serveurs enregistrés",
            ),
        }
    }
}

/// What the page asks the title screen to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    None,
    /// Back to the main menu.
    Close,
    /// Open this world folder.
    Play(String),
    /// Make this world, then open it: every setting the assistant chose.
    Create(crate::play_create::Answer),
    /// Connect to an address (`friend:<code>` for a shared world).
    Connect(String),
    /// Open the social hub, for a friend's profile or a pseudo search.
    Social,
}

/// Which of the page's three faces is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    List,
    Create,
    AddServer,
}

/// Which field takes the typing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Focus {
    None,
    Search,
    WorldName,
    Seed,
    ServerName,
    ServerAddr,
}

/// A row waiting for its confirmation.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Confirm {
    World(String),
    Server(String),
}

const ROW_H: f32 = 40.0;
const ROW_GAP: f32 = 8.0;
const PITCH: f32 = ROW_H + ROW_GAP;

/// The page's state: the section, the fields, and the data each section lists.
pub struct Play {
    saves: PathBuf,
    pub tab: Tab,
    stage: Stage,
    focus: Focus,
    worlds: Vec<crate::title::WorldEntry>,
    servers: Vec<ServerEntry>,
    search: EditBox,
    /// The new-world assistant: every setting a world is made with.
    form: crate::play_create::Form,
    server_name: EditBox,
    server_addr: EditBox,
    confirm: Option<Confirm>,
    notice: Option<String>,
    scroll: f32,
    selected: Option<usize>,
    /// Worlds opened to the local network: a game the host shared, seen here.
    lan: crate::lan::discovery::Scanner,
}

impl Play {
    /// The page on this folder, on its first section, with its lists read once.
    pub fn open(saves: &Path) -> Play {
        let field = |len: usize| {
            let mut box_ = EditBox::new(0.0, 0.0, 100.0, 18.0);
            box_.edit.max_length = len;
            box_
        };
        let mut play = Play {
            saves: saves.to_path_buf(),
            tab: Tab::Worlds,
            stage: Stage::List,
            focus: Focus::None,
            worlds: Vec::new(),
            servers: Vec::new(),
            search: field(32),
            form: crate::play_create::Form::new(
                &saves.parent().unwrap_or(saves).join("resources"),
            ),
            server_name: field(32),
            server_addr: field(96),
            confirm: None,
            notice: None,
            scroll: 0.0,
            selected: None,
            lan: crate::lan::discovery::Scanner::start(),
        };
        play.refresh();
        play
    }

    /// Read the folder's worlds and its saved servers again.
    pub fn refresh(&mut self) {
        self.worlds = crate::title::list_worlds(&self.saves);
        self.servers = servers::load(&crate::multiplayer::servers_file(&self.saves));
        self.scroll = 0.0;
        self.selected = None;
    }

    /// A row was deleted elsewhere (or a world locked changed): the lists are read again.
    pub fn worlds_changed(&mut self) {
        self.refresh();
    }

    /// The section the page shows, and the stage it is at.
    pub fn opening(&mut self, tab: Tab) {
        self.tab = tab;
        self.stage = Stage::List;
        self.focus = Focus::None;
        self.confirm = None;
        self.refresh();
    }

    /// Whether a field takes the typing, so the title screen keeps the keyboard for it.
    pub fn has_focus(&self) -> bool {
        self.focus != Focus::None
    }

    fn field_mut(&mut self) -> Option<&mut EditBox> {
        match self.focus {
            Focus::None => None,
            Focus::Search => Some(&mut self.search),
            Focus::WorldName => Some(&mut self.form.name),
            Focus::Seed => Some(&mut self.form.seed),
            Focus::ServerName => Some(&mut self.server_name),
            Focus::ServerAddr => Some(&mut self.server_addr),
        }
    }

    /// A character typed, into the focused field.
    pub fn type_text(&mut self, text: &str) {
        if let Some(field) = self.field_mut() {
            field.insert_text(text);
        }
    }

    /// Backspace in the focused field.
    pub fn backspace(&mut self) {
        if let Some(field) = self.field_mut() {
            field.key(
                winit::keyboard::KeyCode::Backspace,
                false,
                false,
            );
        }
    }

    /// EditBox.keyPressed in the focused field; false when the key is the page's.
    pub fn field_key(&mut self, key: winit::keyboard::KeyCode, ctrl: bool, shift: bool) -> bool {
        let Some(field) = self.field_mut() else {
            return false;
        };
        field.key(key, ctrl, shift)
    }

    /// The rows of the open section, filtered by the search field.
    fn world_rows(&self) -> Vec<&crate::title::WorldEntry> {
        let query = self.search.edit.value.trim().to_lowercase();
        self.worlds
            .iter()
            .filter(|w| query.is_empty() || w.name.to_lowercase().contains(&query))
            .collect()
    }

    /// The worlds opened to the network, which the scanner hears.
    fn lan_rows(&self) -> Vec<crate::lan::discovery::LanGame> {
        self.lan.games()
    }

    fn server_rows(&self) -> Vec<&ServerEntry> {
        let query = self.search.edit.value.trim().to_lowercase();
        self.servers
            .iter()
            .filter(|s| {
                query.is_empty()
                    || s.name.to_lowercase().contains(&query)
                    || s.ip.to_lowercase().contains(&query)
            })
            .collect()
    }

    fn friend_rows(&self) -> Vec<(String, String, horizon_roster::Bond, horizon_roster::Status)> {
        crate::social_hub::roster_rows()
    }

    /// How many rows the open section lists: the scroll clamps to it.
    fn row_count(&self) -> usize {
        match self.tab {
            Tab::Worlds => self.world_rows().len(),
            Tab::Friends => self.friend_rows().len(),
            Tab::Servers => self.server_rows().len() + self.lan_rows().len(),
        }
    }
}

/// The page's geometry: the rail on the left, and the content column beside it.
#[derive(Clone, Copy)]
pub struct Frame {
    pub rail: [f32; 4],
    /// The three section pills.
    pub tabs: [[f32; 4]; 3],
    pub back: [f32; 4],
    /// The header's action button (`Créer un monde`, `Ajouter un serveur`).
    pub action: [f32; 4],
    pub search: [f32; 4],
    pub list: [f32; 4],
    /// The two buttons of the create and add-server forms.
    pub cancel: [f32; 4],
    pub confirm: [f32; 4],
    /// The overlay card of the delete confirmation.
    pub card: [f32; 4],
    pub card_left: [f32; 4],
    pub card_right: [f32; 4],
    pub content: f32,
    pub width: f32,
}

pub fn frame(w: f32, h: f32) -> Frame {
    let (w, h) = (w.ceil(), h.ceil());
    let pad = crate::design::space::SIDE;
    let rail_w = crate::design::space::RAIL;
    let rail = crate::ui_layout::rect(
        "play.rail",
        [pad, 30.0, rail_w, 86.0],
    );
    let tw = rail[2] - 10.0;
    let tabs = [
        crate::ui_layout::rect(
            "play.tab.worlds",
            [rail[0] + 5.0, rail[1] + 6.0, tw, crate::design::space::ROW_S],
        ),
        crate::ui_layout::rect(
            "play.tab.friends",
            [rail[0] + 5.0, rail[1] + 32.0, tw, crate::design::space::ROW_S],
        ),
        crate::ui_layout::rect(
            "play.tab.servers",
            [rail[0] + 5.0, rail[1] + 58.0, tw, crate::design::space::ROW_S],
        ),
    ];
    let cx = rail[0] + rail[2] + crate::design::space::GUT;
    let cw = (w - cx - pad).max(120.0);
    let back = crate::ui_layout::rect("play.back", [pad, 6.0, 20.0, 18.0]);
    let action = crate::ui_layout::rect(
        "play.action",
        [cx + cw - 112.0, 6.0, 112.0, crate::design::space::TITLE],
    );
    let search = crate::ui_layout::rect(
        "play.search",
        [cx, 36.0, (cw * 0.52).min(150.0), crate::design::space::ROW_S],
    );
    let list = crate::ui_layout::rect(
        "play.list",
        [cx, 66.0, cw, (h - 66.0 - 22.0).max(48.0)],
    );
    let cancel = crate::ui_layout::rect("play.cancel", [cx, h - 44.0, 70.0, 20.0]);
    let confirm = crate::ui_layout::rect("play.confirm", [cx + 76.0, h - 44.0, 120.0, 20.0]);
    let card_w = (cw * 0.78).min(240.0);
    let card = crate::ui_layout::rect(
        "play.card",
        [
            cx + ((cw - card_w) / 2.0).floor(),
            (h / 2.0 - 46.0).floor(),
            card_w,
            92.0,
        ],
    );
    let half = ((card[2] - 30.0) / 2.0).floor();
    let row_y = card[1] + card[3] - 32.0;
    Frame {
        rail,
        tabs,
        back,
        action,
        search,
        list,
        cancel,
        confirm,
        card,
        card_left: crate::ui_layout::rect("play.card.cancel", [card[0] + 12.0, row_y, half, 20.0]),
        card_right: crate::ui_layout::rect(
            "play.card.ok",
            [card[0] + 18.0 + half, row_y, half, 20.0],
        ),
        content: cx,
        width: cw,
    }
}

impl Frame {
    /// The row `i` of the list, at this scroll.
    fn row(&self, i: usize, scroll: f32) -> [f32; 4] {
        [
            self.list[0],
            self.list[1] - scroll + i as f32 * PITCH,
            self.list[2],
            ROW_H,
        ]
    }

    /// Which row a point falls on, when it is inside the list.
    fn row_at(&self, (x, y): (f32, f32), count: usize, scroll: f32) -> Option<usize> {
        let [lx, ly, lw, lh] = self.list;
        if x < lx || x > lx + lw || y < ly || y > ly + lh {
            return None;
        }
        let i = ((y - (ly - scroll)) / PITCH).floor();
        (i >= 0.0 && (i as usize) < count).then_some(i as usize)
    }

    fn visible(&self, rect: [f32; 4]) -> bool {
        rect[1] + rect[3] > self.list[1] && rect[1] < self.list[1] + self.list[3]
    }
}

fn tr(key: &str, fallback: &str) -> String {
    crate::lang::get_or(key, fallback)
}

fn inside(p: (f32, f32), r: [f32; 4]) -> bool {
    p.0 >= r[0] && p.0 <= r[0] + r[2] && p.1 >= r[1] && p.1 <= r[1] + r[3]
}

fn fit(atlas: &HudAtlas, text: &str, room: f32) -> String {
    design::fit(atlas, text, room)
}

/// A row's head: the first letter of the name on a tinted tile.
fn letter_tile(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    rect: [f32; 4],
    name: &str,
    rgb: u32,
) {
    let size = 28.0;
    let tile = [rect[0] + 6.0, rect[1] + (rect[3] - size) / 2.0, size, size];
    design::rounded(batch, atlas, tile, 7.0, design::tone(0xffffff, 18));
    design::rounded(batch, atlas, tile, 7.0, design::tone(rgb, 46));
    if let Some(initial) = name.chars().next() {
        let text = initial.to_uppercase().to_string();
        let tw = HudBatch::text_width(atlas, &text);
        batch.text(
            atlas,
            &text,
            tile[0] + (size - tw) / 2.0,
            tile[1] + 10.0,
            design::tone(rgb, 240),
            false,
        );
    }
}

impl Play {
    /// The whole page: the rail, the header, then the open section.
    pub fn draw(
        &mut self,
        atlas: &HudAtlas,
        batch: &mut HudBatch,
        cursor: (f32, f32),
        (w, h): (f32, f32),
    ) {
        let f = frame(w, h);
        // The roster's news, once a frame: this page reads friend requests as they arrive.
        crate::social_hub::tick();
        // The page's own night, not the world behind a translucent wash: the play menu is a
        // page of its own, drawn on the same backdrop as the other ones.
        design::page(batch, atlas, [w, h]);
        // The rail: the way back, the page's name, then the three sections.
        design::icon_button(
            batch,
            atlas,
            f.back,
            "chevron-left",
            design::Tone::Ghost,
            inside(cursor, f.back),
        );
        let title = tr("horizon.play.title", "Jouer");
        design::text_big(
            batch,
            atlas,
            &title,
            f.back[0] + f.back[2] + 6.0,
            f.back[1] + 5.0,
            1.5,
            design::tone(design::INK, 250),
            false,
        );
        design::glass(batch, atlas, [f.rail[0], f.rail[1], f.rail[2], f.rail[3]], 12.0);
        let tabs = [Tab::Worlds, Tab::Friends, Tab::Servers];
        for (i, tab) in tabs.into_iter().enumerate() {
            let rect = f.tabs[i];
            let open = self.tab == tab && self.stage == Stage::List;
            let hovered = inside(cursor, rect);
            design::pill(
                batch,
                atlas,
                rect,
                &tab.label(),
                Some(tab.icon()),
                if open {
                    design::Tone::Primary
                } else {
                    design::Tone::Ghost
                },
                hovered,
                true,
            );
            // The friends with something waiting wear their count beside the label.
            if tab == Tab::Friends {
                let waiting = crate::social_hub::waiting_requests();
                if waiting > 0 {
                    let label = waiting.to_string();
                    let cw = HudBatch::text_width(atlas, &label) + 10.0;
                    design::chip(
                        batch,
                        atlas,
                        [rect[0] + rect[2] - cw - 3.0, rect[1] + 4.0, cw, 11.0],
                        &label,
                        design::DANGER,
                    );
                }
            }
        }
        // No friend code at the rail's foot: players are found by pseudo, and only a shared
        // world has a code, shown by the screen that shares it.
        match self.stage {
            Stage::Create => self.draw_create(atlas, batch, cursor, f),
            Stage::AddServer => self.draw_add_server(atlas, batch, cursor, f),
            Stage::List => match self.tab {
                Tab::Worlds => self.draw_worlds(atlas, batch, cursor, f),
                Tab::Friends => self.draw_friends(atlas, batch, cursor, f),
                Tab::Servers => self.draw_servers(atlas, batch, cursor, f),
            },
        }
        if let Some(notice) = self.notice.clone() {
            batch.text(
                atlas,
                &fit(atlas, &notice, f.width),
                f.content,
                h - 16.0,
                design::tone(design::SUCCESS, 230),
                false,
            );
        }
        if self.confirm.is_some() {
            self.draw_confirm(atlas, batch, cursor, f, w, h);
        }
    }

    /// The header every section shares: its icon, its title, its subtitle and its one action.
    fn draw_head(
        &self,
        atlas: &HudAtlas,
        batch: &mut HudBatch,
        cursor: (f32, f32),
        f: Frame,
        action: Option<(&str, &str)>,
    ) {
        let (tone, _) = (design::tone(design::INK, 250), 0);
        crate::icon::draw(
            batch,
            atlas,
            self.tab.icon(),
            [f.content, f.back[1] + 3.0, 12.0, 12.0],
            design::tone(design::ACCENT, 240),
        );
        design::text_big(
            batch,
            atlas,
            &self.tab.label(),
            f.content + 17.0,
            f.back[1] + 1.0,
            1.5,
            tone,
            false,
        );
        batch.text(
            atlas,
            &fit(
                atlas,
                &self.tab.subtitle(),
                f.action[0] - f.content - 22.0,
            ),
            f.content + 17.0,
            f.back[1] + 17.0,
            design::tone(0x9a86ff, 130),
            false,
        );
        if let Some((label, icon)) = action {
            design::pill(
                batch,
                atlas,
                f.action,
                label,
                Some(icon),
                design::Tone::Primary,
                inside(cursor, f.action),
                true,
            );
        }
    }

    /// The search field under the header, when the section has one.
    fn draw_search(&mut self, atlas: &HudAtlas, batch: &mut HudBatch, cursor: (f32, f32), f: Frame) {
        let focused = self.focus == Focus::Search;
        design::field(batch, atlas, f.search, focused);
        crate::icon::draw(
            batch,
            atlas,
            "search",
            [f.search[0] + 6.0, f.search[1] + 5.5, 8.0, 8.0],
            design::tone(design::ACCENT, if focused { 240 } else { 140 }),
        );
        self.search.x = f.search[0] + 18.0;
        self.search.y = f.search[1] + (f.search[3] - 8.0) / 2.0;
        self.search.width = f.search[2] - 24.0;
        self.search.height = f.search[3];
        self.search.focused = focused;
        if self.search.edit.value.is_empty() {
            batch.text(
                atlas,
                &fit(
                    atlas,
                    &tr("horizon.play.search", "Rechercher…"),
                    f.search[2] - 26.0,
                ),
                f.search[0] + 18.0,
                f.search[1] + (f.search[3] - 8.0) / 2.0,
                design::tone(0x9a86ff, 105),
                false,
            );
        } else {
            self.search.draw(batch, atlas, None);
            let clear = [f.search[0] + f.search[2] - 16.0, f.search[1] + 2.0, 14.0, 14.0];
            let hovering = inside(cursor, clear);
            crate::icon::draw(
                batch,
                atlas,
                "x",
                [clear[0] + 3.0, clear[1] + 3.0, 8.0, 8.0],
                design::tone(0x9a86ff, if hovering { 240 } else { 120 }),
            );
        }
    }

    /// Say something in the page's foot: the reason a connection ended, a refusal.
    pub fn notice(&mut self, text: String) {
        self.notice = Some(text);
    }

    /// The worlds of this folder: the list, its search, and "Créer un monde".
    fn draw_worlds(&mut self, atlas: &HudAtlas, batch: &mut HudBatch, cursor: (f32, f32), f: Frame) {
        self.draw_head(
            atlas,
            batch,
            cursor,
            f,
            Some((
                &tr("horizon.play.create", "Créer un monde"),
                "plus",
            )),
        );
        self.draw_search(atlas, batch, cursor, f);
        let rows: Vec<(String, String, String, bool)> = self
            .world_rows()
            .iter()
            .map(|w| {
                (
                    w.name.clone(),
                    w.folder.clone(),
                    world_subtitle(w),
                    crate::title::WorldEntry::can_play(w),
                )
            })
            .collect();
        let count = rows.len();
        let empty = tr(
            "horizon.play.no_world",
            "Aucun monde pour l'instant : crées-en un.",
        );
        let first = batch.vertices.len();
        for (i, (name, folder, sub, playable)) in rows.iter().enumerate() {
            let rect = f.row(i, self.scroll);
            if !f.visible(rect) {
                continue;
            }
            let hovered = inside(cursor, rect) || self.selected == Some(i);
            design::glass_row(batch, atlas, rect, 9.0, hovered);
            letter_tile(batch, atlas, rect, name, design::ACCENT);
            let room = rect[2] - 40.0 - 96.0;
            batch.text(
                atlas,
                &fit(atlas, name, room),
                rect[0] + 40.0,
                rect[1] + 7.0,
                design::tone(design::INK, 245),
                true,
            );
            batch.text(
                atlas,
                &fit(atlas, sub, room),
                rect[0] + 40.0,
                rect[1] + 20.0,
                design::tone(design::MUTED, 225),
                false,
            );
            let pill = [rect[0] + rect[2] - 90.0, rect[1] + 11.0, 58.0, 18.0];
            design::pill(
                batch,
                atlas,
                pill,
                &tr("horizon.play.play", "Jouer"),
                Some("play"),
                design::Tone::Primary,
                inside(cursor, pill),
                *playable,
            );
            let delete = [rect[0] + rect[2] - 28.0, rect[1] + 11.0, 18.0, 18.0];
            design::icon_button(
                batch,
                atlas,
                delete,
                "trash",
                design::Tone::Danger,
                inside(cursor, delete),
            );
            let _ = folder;
        }
        batch.clip_since(
            first,
            f.list[0],
            f.list[1],
            f.list[0] + f.list[2],
            f.list[1] + f.list[3],
        );
        if count == 0 {
            self.empty_state(atlas, batch, f, &empty);
        }
        let more = count as f32 * PITCH - f.list[3];
        self.footer(atlas, batch, f, count, more);
    }

    /// Who is online, in which world, and the way in.
    fn draw_friends(&mut self, atlas: &HudAtlas, batch: &mut HudBatch, cursor: (f32, f32), f: Frame) {
        self.draw_head(
            atlas,
            batch,
            cursor,
            f,
            Some((&tr("horizon.play.add_friend", "Ajouter un ami"), "user-plus")),
        );
        self.draw_search(atlas, batch, cursor, f);
        let rows = self.friend_rows();
        let count = rows.len();
        let first = batch.vertices.len();
        for (i, (name, key, bond, status)) in rows.iter().enumerate() {
            let rect = f.row(i, self.scroll);
            if !f.visible(rect) {
                continue;
            }
            design::glass_row(batch, atlas, rect, 9.0, inside(cursor, rect));
            let colour = match (bond, &status) {
                (horizon_roster::Bond::Received, _) => design::DANGER,
                (_, horizon_roster::Status::InWorld { .. }) => design::SUCCESS,
                (_, horizon_roster::Status::Online) => design::ACCENT,
                _ => design::MUTED,
            };
            letter_tile(batch, atlas, rect, name, colour);
            let reserved = match bond {
                horizon_roster::Bond::Received => 100.0,
                horizon_roster::Bond::Friends => 76.0,
                horizon_roster::Bond::Sent => 78.0,
            };
            let room = rect[2] - 40.0 - reserved;
            batch.text(
                atlas,
                &fit(atlas, name, room),
                rect[0] + 40.0,
                rect[1] + 7.0,
                design::tone(design::INK, 245),
                true,
            );
            let (line, ink) = match &status {
                horizon_roster::Status::InWorld { world, .. } => (
                    format!("{} · {world}", tr("horizon.friends.status.in_world", "En jeu")),
                    design::tone(design::SUCCESS, 235),
                ),
                horizon_roster::Status::Online => (
                    tr("horizon.friends.status.online", "En ligne"),
                    design::tone(design::ACCENT, 235),
                ),
                horizon_roster::Status::Offline => (
                    tr("horizon.friends.status.offline", "Hors ligne"),
                    design::tone(design::MUTED, 220),
                ),
                // The relay has not said yet: name the bond instead of an ellipsis, so a
                // request that is still pending never reads as an empty line.
                horizon_roster::Status::Unknown => (
                    match bond {
                        horizon_roster::Bond::Sent => {
                            tr("horizon.friends.state.sent", "Demande envoyée")
                        }
                        horizon_roster::Bond::Received => {
                            tr("horizon.friends.state.received", "Demande reçue")
                        }
                        horizon_roster::Bond::Friends => {
                            tr("horizon.friends.status.offline", "Hors ligne")
                        }
                    },
                    design::tone(design::MUTED, 200),
                ),
            };
            batch.text(
                atlas,
                &fit(atlas, &line, room),
                rect[0] + 40.0,
                rect[1] + 20.0,
                ink,
                false,
            );
            match bond {
                horizon_roster::Bond::Received => {
                    let accept = [rect[0] + rect[2] - 84.0, rect[1] + 11.0, 56.0, 18.0];
                    design::pill(
                        batch,
                        atlas,
                        accept,
                        &tr("horizon.friends.accept", "Accepter"),
                        Some("check"),
                        design::Tone::Primary,
                        inside(cursor, accept),
                        true,
                    );
                    let refuse = [rect[0] + rect[2] - 24.0, rect[1] + 11.0, 18.0, 18.0];
                    design::icon_button(
                        batch,
                        atlas,
                        refuse,
                        "x",
                        design::Tone::Danger,
                        inside(cursor, refuse),
                    );
                }
                horizon_roster::Bond::Sent => {
                    design::chip(
                        batch,
                        atlas,
                        [rect[0] + rect[2] - 72.0, rect[1] + 14.0, 64.0, 12.0],
                        &tr("horizon.friends.pending", "En attente"),
                        design::MUTED,
                    );
                }
                horizon_roster::Bond::Friends => {
                    let code = status.joinable();
                    let join = [rect[0] + rect[2] - 70.0, rect[1] + 11.0, 62.0, 18.0];
                    design::pill(
                        batch,
                        atlas,
                        join,
                        &tr("horizon.friends.join", "Rejoindre"),
                        Some("play"),
                        design::Tone::Primary,
                        inside(cursor, join),
                        code.is_some(),
                    );
                }
            }
            let _ = key;
        }
        batch.clip_since(
            first,
            f.list[0],
            f.list[1],
            f.list[0] + f.list[2],
            f.list[1] + f.list[3],
        );
        if count == 0 {
            let text = tr(
                "horizon.play.no_friend",
                "Personne ? Cherche un pseudo avec « Ajouter un ami ».",
            );
            self.empty_state(atlas, batch, f, &text);
        }
        let online = rows
            .iter()
            .filter(|row| !matches!(row.3, horizon_roster::Status::Offline | horizon_roster::Status::Unknown))
            .count();
        let mut more = count as f32 * PITCH - f.list[3];
        if more > 0.0 && count == online {
            more = 0.0;
        }
        let friends = if count == 1 {
            tr("horizon.play.friends_one", "ami")
        } else {
            tr("horizon.play.friends_total", "amis")
        };
        let label = format!(
            "{count} {friends} · {online} {}",
            tr("horizon.friends.status.online", "en ligne"),
        );
        batch.text(
            atlas,
            &label,
            f.list[0],
            f.list[1] + f.list[3] + 6.0,
            design::tone(design::MUTED, 210),
            false,
        );
    }

    /// The saved servers, and the form that adds one.
    fn draw_servers(&mut self, atlas: &HudAtlas, batch: &mut HudBatch, cursor: (f32, f32), f: Frame) {
        self.draw_head(
            atlas,
            batch,
            cursor,
            f,
            Some((
                &tr("horizon.play.add_server", "Ajouter un serveur"),
                "plus",
            )),
        );
        self.draw_search(atlas, batch, cursor, f);
        let rows: Vec<(String, String)> = self
            .server_rows()
            .iter()
            .map(|s| (s.name.clone(), s.ip.clone()))
            .collect();
        let saved = rows.len();
        let found = self.lan_rows();
        let count = saved + found.len();
        let first = batch.vertices.len();
        for (i, (name, ip)) in rows.iter().enumerate() {
            let rect = f.row(i, self.scroll);
            if !f.visible(rect) {
                continue;
            }
            design::glass_row(batch, atlas, rect, 9.0, inside(cursor, rect));
            letter_tile(batch, atlas, rect, name, design::ACCENT);
            let room = rect[2] - 40.0 - 96.0;
            batch.text(
                atlas,
                &fit(atlas, name, room),
                rect[0] + 40.0,
                rect[1] + 7.0,
                design::tone(design::INK, 245),
                true,
            );
            batch.text(
                atlas,
                &fit(atlas, ip, room),
                rect[0] + 40.0,
                rect[1] + 20.0,
                design::tone(design::MUTED, 225),
                false,
            );
            let join = [rect[0] + rect[2] - 86.0, rect[1] + 11.0, 56.0, 18.0];
            design::pill(
                batch,
                atlas,
                join,
                &tr("horizon.play.join", "Rejoindre"),
                Some("play"),
                design::Tone::Primary,
                inside(cursor, join),
                true,
            );
            let delete = [rect[0] + rect[2] - 24.0, rect[1] + 11.0, 18.0, 18.0];
            design::icon_button(
                batch,
                atlas,
                delete,
                "trash",
                design::Tone::Danger,
                inside(cursor, delete),
            );
        }
        // The worlds opened on this network, from the scanner's announcements.
        for (k, game) in found.iter().enumerate() {
            let rect = f.row(saved + k, self.scroll);
            if !f.visible(rect) {
                continue;
            }
            design::glass_row(batch, atlas, rect, 9.0, inside(cursor, rect));
            letter_tile(batch, atlas, rect, &game.motd, design::SUCCESS);
            let room = rect[2] - 40.0 - 78.0;
            batch.text(
                atlas,
                &fit(atlas, &game.motd, room),
                rect[0] + 40.0,
                rect[1] + 7.0,
                design::tone(design::INK, 245),
                true,
            );
            batch.text(
                atlas,
                &fit(
                    atlas,
                    &format!(
                        "{} · {}",
                        tr("horizon.play.on_network", "Sur ton réseau"),
                        game.address
                    ),
                    room,
                ),
                rect[0] + 40.0,
                rect[1] + 20.0,
                design::tone(design::SUCCESS, 210),
                false,
            );
            let join = [rect[0] + rect[2] - 70.0, rect[1] + 11.0, 62.0, 18.0];
            design::pill(
                batch,
                atlas,
                join,
                &tr("horizon.play.join", "Rejoindre"),
                Some("play"),
                design::Tone::Primary,
                inside(cursor, join),
                true,
            );
        }
        batch.clip_since(
            first,
            f.list[0],
            f.list[1],
            f.list[0] + f.list[2],
            f.list[1] + f.list[3],
        );
        if count == 0 {
            let text = tr(
                "horizon.play.no_server",
                "Aucun serveur enregistré : ajoute-en un par son adresse.",
            );
            self.empty_state(atlas, batch, f, &text);
        }
        let more = count as f32 * PITCH - f.list[3];
        self.footer(atlas, batch, f, count, more);
    }

    /// The footer every list shares: how many there are, and how much is out of sight.
    fn footer(
        &self,
        atlas: &HudAtlas,
        batch: &mut HudBatch,
        f: Frame,
        count: usize,
        more: f32,
    ) {
        let (unit, one) = match self.tab {
            Tab::Worlds => (
                tr("horizon.play.worlds_total", "mondes"),
                tr("horizon.play.worlds_one", "monde"),
            ),
            Tab::Friends => (
                tr("horizon.play.friends_total", "amis"),
                tr("horizon.play.friends_one", "ami"),
            ),
            Tab::Servers => (
                tr("horizon.play.servers_total", "serveurs"),
                tr("horizon.play.servers_one", "serveur"),
            ),
        };
        let label = if count == 1 {
            format!("{count} {one}")
        } else {
            format!("{count} {unit}")
        };
        batch.text(
            atlas,
            &label,
            f.list[0],
            f.list[1] + f.list[3] + 6.0,
            design::tone(design::MUTED, 210),
            false,
        );
        if more > 0.0 {
            let hint = format!("+{}", (more / PITCH).ceil() as usize);
            let hw = HudBatch::text_width(atlas, &hint);
            batch.text(
                atlas,
                &hint,
                f.list[0] + f.list[2] - hw,
                f.list[1] + f.list[3] + 6.0,
                design::tone(0x9a86ff, 150),
                false,
            );
        }
    }

    /// A quiet line in the middle of an empty list.
    fn empty_state(
        &self,
        atlas: &HudAtlas,
        batch: &mut HudBatch,
        f: Frame,
        text: &str,
    ) {
        let lines = design::wrap_lines(atlas, text, f.list[2] - 24.0, 3);
        let top = f.list[1] + f.list[3] / 2.0 - lines.len() as f32 * 5.0;
        for (i, line) in lines.iter().enumerate() {
            let tw = HudBatch::text_width(atlas, line);
            batch.text(
                atlas,
                line,
                f.list[0] + (f.list[2] - tw) / 2.0,
                top + i as f32 * 10.0,
                design::tone(design::MUTED, 200),
                false,
            );
        }
    }
}

fn mode_label(world: &crate::title::WorldEntry) -> String {
    match world.game_mode {
        1 => tr("selectWorld.gameMode.creative", "Créatif"),
        2 => tr("selectWorld.gameMode.adventure", "Aventure"),
        3 => tr("selectWorld.gameMode.spectator", "Spectateur"),
        _ => tr("selectWorld.gameMode.survival", "Survie"),
    }
}

/// A world's second line: what is known of it, and nothing empty. A world created a minute ago
/// has no version and no weight yet, so it says so instead of "Survie ·  · 0 Ko".
fn world_subtitle(world: &crate::title::WorldEntry) -> String {
    let size = if world.size == 0 {
        None
    } else {
        Some(human_size(world.size))
    };
    let version = if world.version.is_empty() {
        None
    } else {
        Some(world.version.clone())
    };
    match (version, size) {
        (Some(version), Some(size)) => format!("{} · {version} · {size}", mode_label(world)),
        (Some(version), None) => format!("{} · {version}", mode_label(world)),
        (None, Some(size)) => format!(
            "{} · {} · {size}",
            mode_label(world),
            tr("horizon.play.brand_new", "Monde neuf")
        ),
        (None, None) => format!(
            "{} · {}",
            mode_label(world),
            tr("horizon.play.brand_new", "Monde neuf")
        ),
    }
}

fn human_size(bytes: u64) -> String {
    if bytes >= 1_048_576 {
        format!("{:.1} Mo", bytes as f64 / 1_048_576.0)
    } else {
        format!("{} Ko", (bytes / 1024).max(1))
    }
}

impl Play {
    /// The new-world form: a name, a seed, the mode, the difficulty and two switches — the
    /// choices a world actually takes, on one page instead of three tabs.
    fn draw_create(&mut self, atlas: &HudAtlas, batch: &mut HudBatch, cursor: (f32, f32), f: Frame) {
        design::text_big(
            batch,
            atlas,
            &tr("horizon.play.new_world", "Nouveau monde"),
            f.content,
            f.back[1] + 1.0,
            1.5,
            design::tone(design::INK, 250),
            false,
        );
        batch.text(
            atlas,
            &tr(
                "horizon.play.new_world_sub",
                "Tout se règle ici : le monde, ses règles, ses packs",
            ),
            f.content,
            f.back[1] + 17.0,
            design::tone(0x9a86ff, 130),
            false,
        );
        crate::play_create::draw(
            &mut self.form,
            atlas,
            batch,
            cursor,
            f,
            self.focus == Focus::WorldName,
            self.focus == Focus::Seed,
        );
        // The two ways out.
        design::pill(
            batch,
            atlas,
            f.cancel,
            &tr("gui.cancel", "Annuler"),
            None,
            design::Tone::Quiet,
            inside(cursor, f.cancel),
            true,
        );
        design::pill(
            batch,
            atlas,
            f.confirm,
            &tr("selectWorld.create", "Créer le monde"),
            Some("plus"),
            design::Tone::Primary,
            inside(cursor, f.confirm),
            !self.form.name.edit.value.trim().is_empty(),
        );
    }

    /// The add-server form: a name and an address, both saved to `servers.dat`.
    fn draw_add_server(
        &mut self,
        atlas: &HudAtlas,
        batch: &mut HudBatch,
        cursor: (f32, f32),
        f: Frame,
    ) {
        let y0 = f.list[1];
        design::text_big(
            batch,
            atlas,
            &tr("horizon.play.new_server", "Nouveau serveur"),
            f.content,
            f.back[1] + 2.0,
            1.5,
            design::tone(design::INK, 250),
            false,
        );
        batch.text(
            atlas,
            &tr(
                "horizon.play.new_server_sub",
                "Le nom que tu lui donnes, et son adresse",
            ),
            f.content,
            f.back[1] + 13.0,
            design::tone(0x9a86ff, 130),
            false,
        );
        design::caption(batch, atlas, &tr("horizon.play.server_name", "Nom"), f.content, y0);
        let name = [f.content, y0 + 10.0, f.width, 18.0];
        self.field_box(batch, atlas, self.focus == Focus::ServerName, name, Focus::ServerName);
        design::caption(
            batch,
            atlas,
            &tr("horizon.play.server_addr", "Adresse"),
            f.content,
            y0 + 32.0,
        );
        let addr = [f.content, y0 + 42.0, f.width, 18.0];
        self.field_box(batch, atlas, self.focus == Focus::ServerAddr, addr, Focus::ServerAddr);
        batch.text(
            atlas,
            &tr(
                "horizon.play.server_hint",
                "Exemple : play.monserveur.net:25565",
            ),
            f.content,
            y0 + 66.0,
            design::tone(design::MUTED, 200),
            false,
        );
        design::pill(
            batch,
            atlas,
            f.cancel,
            &tr("gui.cancel", "Annuler"),
            None,
            design::Tone::Quiet,
            inside(cursor, f.cancel),
            true,
        );
        design::pill(
            batch,
            atlas,
            f.confirm,
            &tr("horizon.play.save_server", "Ajouter"),
            Some("plus"),
            design::Tone::Primary,
            inside(cursor, f.confirm),
            !self.server_addr.edit.value.trim().is_empty(),
        );
    }

    /// One captioned field: the box, its value, and the caret when it takes the typing.
    fn field_box(
        &mut self,
        batch: &mut HudBatch,
        atlas: &HudAtlas,
        focused: bool,
        rect: [f32; 4],
        which: Focus,
    ) {
        design::field(batch, atlas, rect, focused);
        let box_ = match which {
            Focus::WorldName => &mut self.form.name,
            Focus::Seed => &mut self.form.seed,
            Focus::ServerName => &mut self.server_name,
            Focus::ServerAddr => &mut self.server_addr,
            _ => return,
        };
        box_.x = rect[0] + 6.0;
        box_.y = rect[1] + (rect[3] - 8.0) / 2.0;
        box_.width = rect[2] - 12.0;
        box_.height = rect[3];
        box_.focused = focused;
        // The frame is `design::field`'s: the widget draws its own too, and a second bar
        // shifted by a few pixels was exactly the doubled field players saw.
        box_.bordered = false;
        box_.draw(batch, atlas, None);
    }

    /// The delete confirmation, over the page.
    fn draw_confirm(
        &self,
        atlas: &HudAtlas,
        batch: &mut HudBatch,
        cursor: (f32, f32),
        f: Frame,
        w: f32,
        h: f32,
    ) {
        let Some(confirm) = &self.confirm else {
            return;
        };
        let name = match confirm {
            Confirm::World(folder) => self
                .worlds
                .iter()
                .find(|w| &w.folder == folder)
                .map(|w| w.name.clone())
                .unwrap_or_else(|| folder.clone()),
            Confirm::Server(ip) => self
                .servers
                .iter()
                .find(|s| &s.ip == ip)
                .map(|s| s.name.clone())
                .unwrap_or_else(|| ip.clone()),
        };
        design::backdrop_over(batch, atlas, [0.0, 0.0, w, h], 150);
        design::floating_panel(batch, atlas, f.card, 12.0);
        let title = tr("horizon.play.delete_title", "Supprimer ?");
        let tw = HudBatch::text_width(atlas, &title);
        batch.text(
            atlas,
            &title,
            f.card[0] + (f.card[2] - tw) / 2.0,
            f.card[1] + 12.0,
            design::tone(design::INK, 250),
            true,
        );
        let lines = design::wrap_lines(atlas, &name, f.card[2] - 24.0, 2);
        for (i, line) in lines.iter().enumerate() {
            let lw = HudBatch::text_width(atlas, line);
            batch.text(
                atlas,
                line,
                f.card[0] + (f.card[2] - lw) / 2.0,
                f.card[1] + 28.0 + i as f32 * 10.0,
                design::tone(design::MUTED, 225),
                false,
            );
        }
        design::pill(
            batch,
            atlas,
            f.card_left,
            &tr("gui.cancel", "Annuler"),
            None,
            design::Tone::Quiet,
            inside(cursor, f.card_left),
            true,
        );
        design::pill(
            batch,
            atlas,
            f.card_right,
            &tr("horizon.play.delete", "Supprimer"),
            Some("trash"),
            design::Tone::Danger,
            inside(cursor, f.card_right),
            true,
        );
    }
}

/// The new-world form's boxes, in one place so the presses and the drawing agree.
impl Play {
    /// A left press, answered with what the page wants the title screen to do.
    pub fn click(&mut self, x: f32, y: f32, (w, h): (f32, f32)) -> Ask {
        let f = frame(w, h);
        let cursor = (x, y);
        // The confirmation is modal: it takes both of its buttons, and nothing else.
        if self.confirm.is_some() {
            if inside(cursor, f.card_left) {
                self.confirm = None;
            } else if inside(cursor, f.card_right) {
                self.apply_delete();
            }
            return Ask::None;
        }
        if inside(cursor, f.back) {
            return Ask::Close;
        }
        for (i, tab) in [Tab::Worlds, Tab::Friends, Tab::Servers].into_iter().enumerate() {
            if inside(cursor, f.tabs[i]) {
                if self.tab != tab || self.stage != Stage::List {
                    self.opening(tab);
                }
                return Ask::None;
            }
        }
        match self.stage {
            Stage::Create => return self.click_create(cursor, f),
            Stage::AddServer => return self.click_add_server(cursor, f),
            Stage::List => {}
        }
        // The header's one action.
        if inside(cursor, f.action) {
            match self.tab {
                Tab::Worlds => {
                    self.stage = Stage::Create;
                    self.focus = Focus::WorldName;
                    self.notice = None;
                }
                Tab::Servers => {
                    self.stage = Stage::AddServer;
                    self.focus = Focus::ServerName;
                    self.notice = None;
                }
                Tab::Friends => return Ask::Social,
            }
            return Ask::None;
        }
        // The search, its clear button, or nothing.
        if inside(cursor, f.search) {
            let clear = [f.search[0] + f.search[2] - 16.0, f.search[1] + 2.0, 14.0, 14.0];
            if inside(cursor, clear) && !self.search.edit.value.is_empty() {
                self.search.set_value("");
            }
            self.focus = Focus::Search;
            return Ask::None;
        }
        self.focus = Focus::None;
        let count = self.row_count();
        let Some(index) = f.row_at(cursor, count, self.scroll) else {
            return Ask::None;
        };
        self.selected = Some(index);
        let rect = f.row(index, self.scroll);
        match self.tab {
            Tab::Worlds => {
                let rows: Vec<(String, bool)> = self
                    .world_rows()
                    .iter()
                    .map(|w| (w.folder.clone(), crate::title::WorldEntry::can_play(w)))
                    .collect();
                let Some((folder, playable)) = rows.get(index).cloned() else {
                    return Ask::None;
                };
                let delete = [rect[0] + rect[2] - 28.0, rect[1] + 11.0, 18.0, 18.0];
                if inside(cursor, delete) {
                    self.confirm = Some(Confirm::World(folder));
                    return Ask::None;
                }
                if playable {
                    return Ask::Play(folder);
                }
                self.notice = Some(tr(
                    "horizon.play.locked",
                    "Ce monde est ouvert ailleurs, ou abîmé.",
                ));
            }
            Tab::Friends => {
                let rows = self.friend_rows();
                let Some((_, key, bond, status)) = rows.get(index).cloned() else {
                    return Ask::None;
                };
                match bond {
                    horizon_roster::Bond::Received => {
                        let accept = [rect[0] + rect[2] - 84.0, rect[1] + 11.0, 56.0, 18.0];
                        let refuse = [rect[0] + rect[2] - 24.0, rect[1] + 11.0, 18.0, 18.0];
                        if inside(cursor, accept) {
                            crate::social_hub::accept_request(&key);
                            self.notice = Some(tr("horizon.play.accepted", "Ami ajouté."));
                        } else if inside(cursor, refuse) {
                            crate::social_hub::refuse_request(&key);
                            self.notice = Some(tr("horizon.play.refused", "Demande refusée."));
                        }
                    }
                    horizon_roster::Bond::Friends => {
                        let join = [rect[0] + rect[2] - 70.0, rect[1] + 11.0, 62.0, 18.0];
                        if inside(cursor, join)
                            && let Some(code) = status.joinable()
                        {
                            return Ask::Connect(format!("friend:{code}"));
                        }
                    }
                    horizon_roster::Bond::Sent => {}
                }
                let _ = bond;
            }
            Tab::Servers => {
                let saved: Vec<String> = self.server_rows().iter().map(|s| s.ip.clone()).collect();
                if let Some(ip) = saved.get(index).cloned() {
                    let delete = [rect[0] + rect[2] - 24.0, rect[1] + 11.0, 18.0, 18.0];
                    if inside(cursor, delete) {
                        self.confirm = Some(Confirm::Server(ip));
                        return Ask::None;
                    }
                    return Ask::Connect(ip);
                }
                // A world opened on the network: the scanner's own address joins it.
                let found = self.lan_rows();
                if let Some(game) = found.get(index - saved.len()) {
                    return Ask::Connect(game.address.clone());
                }
                return Ask::None;
            }
        }
        Ask::None
    }

    /// The new-world form's presses.
    fn click_create(&mut self, cursor: (f32, f32), f: Frame) -> Ask {
        if inside(cursor, f.cancel) {
            self.stage = Stage::List;
            self.focus = Focus::None;
            return Ask::None;
        }
        let making = !self.form.name.edit.value.trim().is_empty();
        if inside(cursor, f.confirm) && making {
            return Ask::Create(self.form.answer());
        }
        match crate::play_create::click(&mut self.form, cursor, f) {
            crate::play_create::Hit::Name => self.focus = Focus::WorldName,
            crate::play_create::Hit::Seed => self.focus = Focus::Seed,
            crate::play_create::Hit::Swallow => self.focus = Focus::None,
            crate::play_create::Hit::None => {}
        }
        Ask::None
    }

}

impl Play {
    /// The add-server form's presses.
    fn click_add_server(&mut self, cursor: (f32, f32), f: Frame) -> Ask {
        let y0 = f.list[1];
        let name = [f.content, y0 + 10.0, f.width, 18.0];
        let addr = [f.content, y0 + 42.0, f.width, 18.0];
        if inside(cursor, name) {
            self.focus = Focus::ServerName;
        } else if inside(cursor, addr) {
            self.focus = Focus::ServerAddr;
        } else if inside(cursor, f.cancel) {
            self.stage = Stage::List;
            self.focus = Focus::None;
        } else if inside(cursor, f.confirm) {
            self.save_server();
            self.stage = Stage::List;
            self.focus = Focus::None;
        } else {
            self.focus = Focus::None;
        }
        Ask::None
    }

    /// Add the typed server to `servers.dat`, then show it.
    fn save_server(&mut self) {
        let ip = self.server_addr.edit.value.trim().to_owned();
        if ip.is_empty() {
            return;
        }
        let name = self.server_name.edit.value.trim().to_owned();
        let name = if name.is_empty() { ip.clone() } else { name };
        let mut list = servers::load(&crate::multiplayer::servers_file(&self.saves));
        if let Some(existing) = list.iter_mut().find(|s| s.ip == ip) {
            existing.name = name;
        } else {
            list.push(ServerEntry::new(&name, &ip));
        }
        let file = crate::multiplayer::servers_file(&self.saves);
        let _guard = servers::lock();
        if servers::save(&file, &list).is_ok() {
            self.notice = Some(tr("horizon.play.server_saved", "Serveur enregistré."));
        }
        self.server_name.set_value("");
        self.server_addr.set_value("");
        self.refresh();
    }

    /// Carry out the confirmation: the world's folder, or the server's row, goes.
    fn apply_delete(&mut self) {
        match self.confirm.take() {
            Some(Confirm::World(folder)) => {
                let path = self.saves.join(&folder);
                match std::fs::remove_dir_all(&path) {
                    Ok(()) => {
                        self.notice = Some(tr("horizon.play.world_deleted", "Monde supprimé."));
                    }
                    Err(e) => {
                        self.notice = Some(format!(
                            "{} {e}",
                            tr("horizon.play.delete_failed", "Suppression impossible :")
                        ));
                    }
                }
                self.refresh();
            }
            Some(Confirm::Server(ip)) => {
                let file = crate::multiplayer::servers_file(&self.saves);
                let mut list = servers::load(&file);
                list.retain(|s| s.ip != ip);
                let _guard = servers::lock();
                let _ = servers::save(&file, &list);
                self.notice = Some(tr("horizon.play.server_deleted", "Serveur supprimé."));
                self.refresh();
            }
            None => {}
        }
    }

    /// The wheel scrolls the open list.
    pub fn wheel(&mut self, amount: f32, (w, h): (f32, f32)) {
        let f = frame(w, h);
        if self.stage == Stage::Create {
            self.form.wheel(-amount, f);
            return;
        }
        self.scroll_by(-amount * 24.0, h);
    }

    /// Up and down move the list, as they do in the world selector.
    pub fn arrow(&mut self, up: bool, h: f32) {
        self.scroll_by(if up { -PITCH } else { PITCH }, h);
    }

    fn scroll_by(&mut self, delta: f32, h: f32) {
        let f = frame(520.0, h);
        let content = self.row_count() as f32 * PITCH - f.list[3];
        let max = content.max(0.0);
        self.scroll = (self.scroll + delta).clamp(0.0, max);
    }

    /// The keyboard, when the page has it: Enter is the form's main action, Escape the way out.
    pub fn key(&mut self, key: winit::keyboard::KeyCode, (w, h): (f32, f32)) -> Ask {
        use winit::keyboard::KeyCode;
        match key {
            KeyCode::Enter | KeyCode::NumpadEnter => match self.stage {
                Stage::Create => {
                    if self.form.name.edit.value.trim().is_empty() {
                        return Ask::None;
                    }
                    Ask::Create(self.form.answer())
                }
                Stage::AddServer => {
                    self.save_server();
                    self.stage = Stage::List;
                    Ask::None
                }
                Stage::List => {
                    let f = frame(w, h);
                    let _ = f;
                    Ask::None
                }
            },
            KeyCode::Escape => {
                if self.focus != Focus::None {
                    self.focus = Focus::None;
                    return Ask::None;
                }
                if self.stage != Stage::List {
                    self.stage = Stage::List;
                    return Ask::None;
                }
                Ask::Close
            }
            _ => Ask::None,
        }
    }
}

/// A folder name made from a world's name, as `FileUtil` does: letters, digits and dashes.
fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if (c.is_whitespace() || c == '-' || c == '_') && !out.ends_with('-') && !out.is_empty()
        {
            out.push('-');
        }
    }
    let trimmed = out.trim_matches('-').to_owned();
    if trimmed.is_empty() {
        "monde".to_owned()
    } else {
        trimmed
    }
}
