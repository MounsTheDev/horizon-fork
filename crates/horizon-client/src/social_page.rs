//! The Social page: the friends on the left, the conversation in the middle, and who you are
//! talking to on the right.
//!
//! Three columns on one grid, every box measured once in [`layout`] and used both to draw and to
//! hit-test. The left column is the roster — its search, its filters and its groups, from the
//! requests waiting for an answer down to the friends who are away. The middle column is the
//! conversation with whoever is selected: its header, its bubbles and the line being written. The
//! right column is the profile of that friend, and the player's own when nobody is selected, with
//! the way into their world and the way out of the friendship.

use std::collections::HashMap;
use std::sync::mpsc::Receiver;
use std::time::Instant;

use horizon_roster::{Bond, Status};
use winit::keyboard::KeyCode;

use crate::design::{self, space};
use crate::hud::{HudAtlas, HudBatch};
use crate::social_chat::{self, Message};

/// The width the roster column takes: a list of names, never a column of whitespace.
const ROSTER_W: f32 = 206.0;
/// The width of the profile column. It only exists on a window wide enough to hold three
/// columns without squeezing any of them: below that the profile folds into the conversation's
/// header, as every chat that has to fit a small window does.
const PROFILE_W: f32 = 196.0;
/// The narrowest the conversation may get before the profile column is dropped.
const CHAT_MIN: f32 = 360.0;
/// The height of the head line: the way out, the page's name, its counters and the code.
const HEAD: f32 = 30.0;
/// The height of the header of the conversation.
const CHAT_HEAD: f32 = 46.0;
/// One friend in the list.
const ROW_H: f32 = 44.0;
/// A friend waiting for an answer carries two buttons under their name, so the row is taller.
const ROW_ASK: f32 = 50.0;
/// The height of one line of a message.
const LINE: f32 = 13.0;
/// How much of the conversation the wheel moves per notch.
const MESSAGE_STEP: f32 = 26.0;
/// The most conversations the empty middle column lists.
const RECENT: usize = 5;
/// What the page asks of the screen holding it.
pub enum Ask {
    None,
    Close,
    /// Join the world a friend is hosting, by invite code.
    Join(String),
}

impl Ask {
    /// Nothing to do: the press or the key stayed on the page.
    pub fn is_none(&self) -> bool {
        matches!(self, Ask::None)
    }
}

/// Where the typing goes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Focus {
    None,
    Search,
    Message,
}

/// Which friends the list shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Filter {
    All,
    Online,
    Requests,
}

impl Filter {
    const ALL: [Self; 3] = [Self::All, Self::Online, Self::Requests];

    fn key(self) -> &'static str {
        match self {
            Self::All => "horizon.social.filter.all",
            Self::Online => "horizon.social.filter.online",
            Self::Requests => "horizon.social.filter.requests",
        }
    }

    fn fallback(self) -> &'static str {
        match self {
            Self::All => "Tous",
            Self::Online => "En ligne",
            Self::Requests => "Demandes",
        }
    }
}

/// What the pointer is over, so a press and a hover can be answered from one place.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Hit {
    Close,
    Search,
    Add,
    Filter(usize),
    Send,
    Attach,
    Join,
    Row(usize),
    Accept(usize),
    Refuse(usize),
    Recent(usize),
    Remove,
    Body,
}

/// A line of the roster: a caption naming a group, or a friend.
enum Item {
    Caption(&'static str, usize),
    Friend(usize),
}

/// One friend as the page reads it: key, name, tie and presence, with the conversation beside it.
#[derive(Clone, Debug)]
struct Row {
    key: String,
    name: String,
    bond: Bond,
    status: Status,
    /// The last line of the conversation, when there is one.
    last: Option<Message>,
    /// The messages from them since the page was opened.
    unread: usize,
}

impl Row {
    /// The line under the name: what they are doing, or what they last wrote.
    fn line(&self) -> String {
        match &self.status {
            Status::InWorld { world, .. } if !world.is_empty() => {
                format!("{} {world}", tr("horizon.social.status.in", "dans"))
            }
            Status::InWorld { .. } => tr("horizon.social.status.in_world", "dans un monde"),
            Status::Online => tr("horizon.social.status.online", "en ligne"),
            Status::Offline => tr("horizon.social.status.offline", "hors ligne"),
            Status::Unknown => tr("horizon.social.status.unknown", "…"),
        }
    }

    /// The colour of the presence dot.
    fn dot(&self) -> u32 {
        match &self.status {
            Status::InWorld { .. } => design::SUCCESS,
            Status::Online => design::ACCENT,
            Status::Offline | Status::Unknown => design::MUTED,
        }
    }

    /// Whether the friend is there right now.
    fn present(&self) -> bool {
        matches!(self.status, Status::Online | Status::InWorld { .. })
    }

    /// The world this friend is hosting, when it can be joined.
    fn invite(&self) -> Option<String> {
        match &self.status {
            Status::InWorld { code: Some(code), .. } if !code.is_empty() => Some(code.clone()),
            _ => None,
        }
    }
}

/// The boxes of one frame, computed once, used both to draw and to hit.
struct Layout {
    /// Whether the window is wide enough for three columns.
    wide: bool,
    /// The header: the way out, the counters and the player's own code.
    close: [f32; 4],
    code: [f32; 4],
    /// The roster column.
    roster: [f32; 4],
    search: [f32; 4],
    add: [f32; 4],
    filters: [[f32; 4]; 3],
    list: [f32; 4],
    account: [f32; 4],
    /// The conversation.
    chat: [f32; 4],
    head: [f32; 4],
    avatar: [f32; 4],
    join: [f32; 4],
    /// The way out of a friendship, in the conversation's header when there is no profile
    /// column to hold it.
    trash: [f32; 4],
    body: [f32; 4],
    input: [f32; 4],
    attach: [f32; 4],
    send: [f32; 4],
    /// The profile column, and the button at its foot. Empty when the window is narrow.
    profile: [f32; 4],
    portrait: [f32; 4],
    remove: [f32; 4],
}

fn layout((w, h): (f32, f32)) -> Layout {
    let side = space::SIDE;
    let top = side + HEAD + space::GAP;
    let bottom = (h - side).max(top + 90.0);
    let height = bottom - top;
    let field = space::ROW_M;
    // The profile column is a luxury: it takes its 196 pixels only when the conversation still
    // gets a readable width beside it.
    let with_profile = w - side * 2.0 - ROSTER_W - PROFILE_W - space::GUT * 2.0 >= CHAT_MIN;
    let profile_w = if with_profile { PROFILE_W } else { 0.0 };
    let roster_x = side;
    let chat_x = roster_x + ROSTER_W + space::GUT;
    let chat_right = w - side - profile_w - if with_profile { space::GUT } else { 0.0 };
    let chat_w = (chat_right - chat_x).max(120.0);
    // The roster's own insets, shared by its field, its filters and its rows.
    let inner = roster_x + 10.0;
    let inner_w = ROSTER_W - 20.0;
    let filters_y = top + 8.0 + field + space::GAP;
    let list_top = filters_y + 18.0 + space::GAP;
    let filter_w = [40.0, 58.0, 66.0];
    let mut filters = [[0.0; 4]; 3];
    let mut x = inner;
    for (i, part) in filters.iter_mut().enumerate() {
        *part = [x, filters_y, filter_w[i], 18.0];
        x += filter_w[i] + 6.0;
    }
    let composer = bottom - 10.0 - field - 8.0;
    let send_w = 74.0;
    let head_bottom = top + CHAT_HEAD + space::GAP;
    Layout {
        wide: with_profile,
        close: [side, side, 24.0, 24.0],
        code: [w - side - 150.0, side + 2.0, 150.0, 20.0],
        roster: [roster_x, top, ROSTER_W, height],
        search: [inner, top + 8.0, inner_w - 24.0 - space::GAP, field],
        add: [inner + inner_w - 24.0, top + 8.0, 24.0, field],
        filters,
        list: [inner - 2.0, list_top, inner_w + 4.0, (bottom - 40.0 - list_top).max(50.0)],
        account: [inner, bottom - 32.0, inner_w, 24.0],
        chat: [chat_x, top, chat_w, height],
        head: [chat_x, top, chat_w, CHAT_HEAD],
        avatar: [chat_x + 10.0, top + 7.0, 32.0, 32.0],
        join: [chat_x + chat_w - 10.0 - 74.0, top + 10.0, 74.0, 24.0],
        trash: [chat_x + chat_w - 10.0 - 74.0 - space::GAP - 24.0, top + 7.0, 24.0, 24.0],
        body: [chat_x + 10.0, head_bottom, chat_w - 20.0, (composer - space::GAP) - head_bottom],
        input: [
            chat_x + 10.0,
            composer,
            (chat_w - 20.0 - send_w - 24.0 - space::GAP * 2.0).max(60.0),
            field,
        ],
        attach: [chat_x + chat_w - 10.0 - send_w - space::GAP - 24.0, composer, 24.0, field],
        send: [chat_x + chat_w - 10.0 - send_w, composer, send_w, field],
        profile: [w - side - PROFILE_W, top, profile_w, height],
        portrait: [w - side - PROFILE_W + (PROFILE_W - 56.0) / 2.0, top + 18.0, 56.0, 56.0],
        remove: [w - side - PROFILE_W + 10.0, bottom - 10.0 - 24.0, PROFILE_W - 20.0, 24.0],
    }
}

/// The height of one line of the roster.
fn item_height(item: &Item, rows: &[Row]) -> f32 {
    match item {
        Item::Caption(..) => 18.0,
        Item::Friend(index) => match rows.get(*index) {
            Some(row) if row.bond == Bond::Received => ROW_ASK,
            _ => ROW_H,
        },
    }
}

/// The whole roster's height, captions included.
fn items_height(items: &[Item], rows: &[Row]) -> f32 {
    items.iter().map(|item| item_height(item, rows)).sum()
}

fn inside([x, y, w, h]: [f32; 4], px: f32, py: f32) -> bool {
    px >= x && px <= x + w && py >= y && py <= y + h
}

/// A caret, blinking at the end of a line of text.
fn caret(batch: &mut HudBatch, atlas: &HudAtlas, x: f32, y: f32, h: f32, colour: u32) {
    batch.fill(atlas, x, y, 1.5, h, colour);
}

/// The day a message was written, as `jj/mm/aaaa`, in UTC.
fn day_of(at: u64) -> String {
    let days = (at / 86_400) as i64;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { yoe + era * 400 + 1 } else { yoe + era * 400 };
    format!("{day:02}/{month:02}/{year}")
}

/// A counted noun that agrees with its number: one friend, two friends.
fn plural(count: usize, one: &str, many: &str) -> String {
    if count == 1 {
        tr(&format!("horizon.social.{one}"), one)
    } else {
        tr(&format!("horizon.social.{many}"), many)
    }
}

fn tr(key: &str, fallback: &str) -> String {
    crate::lang::get_or(key, fallback)
}

/// The tint a pseudo's tile takes, so two names never share one at a glance.
fn tint(name: &str) -> u32 {
    let seed = name.bytes().fold(0u32, |a, b| a.wrapping_add(b as u32));
    [design::ACCENT, design::SUCCESS, 0x6fa8ff, 0xf0b45a, 0xe07ad0][(seed as usize) % 5]
}

/// A pseudo's tile: its initial on a tinted square, the same shape everywhere it appears.
fn tile(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    rect: [f32; 4],
    name: &str,
    big: bool,
) {
    let rgb = tint(name);
    design::rounded(batch, atlas, rect, rect[2] * 0.26, design::tone(rgb, 64));
    design::rounded(
        batch,
        atlas,
        [rect[0] + 1.0, rect[1] + 1.0, rect[2] - 2.0, rect[3] - 2.0],
        rect[2] * 0.24,
        design::tone(rgb, 26),
    );
    let initial = name.chars().next().unwrap_or('?').to_uppercase().to_string();
    if big {
        let width = design::text_big_width(atlas, &initial, 2.0);
        design::text_big(
            batch,
            atlas,
            &initial,
            rect[0] + (rect[2] - width) / 2.0,
            rect[1] + rect[3] / 2.0 - 11.0,
            2.0,
            design::tone(design::INK, 255),
            false,
        );
    } else {
        let width = HudBatch::text_width(atlas, &initial);
        batch.text(
            atlas,
            &initial,
            rect[0] + (rect[2] - width) / 2.0,
            rect[1] + rect[3] / 2.0 - 4.5,
            design::tone(design::INK, 255),
            false,
        );
    }
}

/// A presence dot, with a dark ring so it reads on any fill.
fn presence(batch: &mut HudBatch, atlas: &HudAtlas, x: f32, y: f32, rgb: u32) {
    design::rounded(batch, atlas, [x - 1.5, y - 1.5, 8.0, 8.0], 4.0, design::tone(0x0b0614, 255));
    design::rounded(batch, atlas, [x, y, 5.0, 5.0], 2.5, design::tone(rgb, 255));
}

/// One message of a conversation, measured once: its lines, its attachment, its hour and the
/// box it takes.
struct Bubble {
    lines: Vec<String>,
    file: Option<String>,
    clock: String,
    mine: bool,
    width: f32,
    height: f32,
}

/// The room a bubble keeps around its text.
const BUBBLE_PAD: f32 = 9.0;
/// The gap between two messages.
const BUBBLE_GAP: f32 = 4.0;

/// The page itself.
pub struct Page {
    search: String,
    draft: String,
    focus: Focus,
    filter: Filter,
    selected: Option<String>,
    /// Every conversation, by friend key.
    chat: HashMap<String, Vec<Message>>,
    /// When each conversation was last read, so a new line can wear a badge.
    read_at: HashMap<String, u64>,
    loaded: Instant,
    blink: Instant,
    notice: Option<(String, Instant)>,
    /// How far the conversation is scrolled, in pixels, from its newest line.
    scroll: f32,
    /// The most that scroll may go, measured on the last frame drawn.
    scroll_max: f32,
    list_scroll: f32,
    /// The conversations the middle column lists while nobody is selected.
    recent: Vec<String>,
    /// The file picker, while the page is choosing a file to send.
    picker: Option<crate::file_picker::Picker>,
    hover: Option<Hit>,
    adding: Option<Receiver<Result<String, String>>>,
    /// When the "retirer l'ami" button was first pressed: the second press does it.
    confirm_remove: Option<Instant>,
}

impl Page {
    pub fn new() -> Self {
        Self {
            search: String::new(),
            draft: String::new(),
            focus: Focus::None,
            filter: Filter::All,
            selected: None,
            chat: HashMap::new(),
            read_at: HashMap::new(),
            loaded: Instant::now(),
            blink: Instant::now(),
            notice: None,
            scroll: 0.0,
            scroll_max: 0.0,
            list_scroll: 0.0,
            recent: Vec::new(),
            picker: None,
            hover: None,
            adding: None,
            confirm_remove: None,
        }
    }

    /// The box the caret lives in, while a field has the focus: the game scrolls to it.
    pub fn focused_rect(&self, size: (f32, f32)) -> Option<[f32; 4]> {
        let lay = layout(size);
        match self.focus {
            Focus::Search => Some(lay.search),
            Focus::Message => Some(lay.input),
            Focus::None => None,
        }
    }

    /// A file dropped on the window: it goes to the friend being written to.
    pub fn drop_file(&mut self, path: &std::path::Path) -> bool {
        let Some(key) = self.selected.clone() else {
            self.note(tr(
                "horizon.social.note.pick_first",
                "Choisis d'abord un ami : le fichier lui sera envoyé.",
            ));
            return false;
        };
        match social_chat::attach(&crate::social_hub::game_dir(), &key, path) {
            Ok(name) => {
                self.note(format!(
                    "{} {name}",
                    tr("horizon.social.note.sent", "Envoyé :")
                ));
                self.scroll = 0.0;
                self.read_now(&key);
                self.refresh();
            }
            Err(message) => self.note(message),
        }
        true
    }

    /// The page takes the keyboard while a field has the focus.
    pub fn has_focus(&self) -> bool {
        self.focus != Focus::None || self.picker.is_some()
    }

    pub fn type_text(&mut self, text: &str) {
        let max = match self.focus {
            Focus::Search => 24,
            Focus::Message => social_chat::MAX_LEN,
            Focus::None => return,
        };
        for ch in text.chars() {
            if ch == '\n' || ch == '\r' || ch == '\t' {
                continue;
            }
            let field = match self.focus {
                Focus::Search => &mut self.search,
                Focus::Message => &mut self.draft,
                Focus::None => return,
            };
            if field.chars().count() >= max {
                break;
            }
            field.push(ch);
        }
        self.blink = Instant::now();
    }

    pub fn backspace(&mut self) {
        match self.focus {
            Focus::Search => {
                self.search.pop();
            }
            Focus::Message => {
                self.draft.pop();
            }
            Focus::None => return,
        }
        self.blink = Instant::now();
    }

    /// A key the page keeps for itself: Enter sends, Escape steps back one level.
    pub fn key(&mut self, key: KeyCode, shift: bool) -> Ask {
        if let Some(picker) = self.picker.as_mut() {
            match picker.key(key) {
                crate::file_picker::Answer::Pending => return Ask::None,
                crate::file_picker::Answer::Cancel => {
                    self.picker = None;
                    return Ask::None;
                }
                crate::file_picker::Answer::Chosen(path) => {
                    self.picker = None;
                    self.drop_file(&path);
                    return Ask::None;
                }
            }
        }
        match key {
            KeyCode::Escape => {
                if self.confirm_remove.take().is_some() {
                    return Ask::None;
                }
                match self.focus {
                    Focus::None => return Ask::Close,
                    _ => {
                        self.focus = Focus::None;
                        return Ask::None;
                    }
                }
            }
            KeyCode::Enter | KeyCode::NumpadEnter => {
                if self.focus == Focus::Message {
                    if !shift {
                        self.send();
                    }
                    return Ask::None;
                }
                if self.focus == Focus::Search {
                    self.add_typed();
                    return Ask::None;
                }
                if let Some(code) = self.friend().and_then(|row| row.invite()) {
                    return Ask::Join(code);
                }
                Ask::None
            }
            KeyCode::Tab => {
                self.focus = match self.focus {
                    Focus::Search => Focus::Message,
                    _ => Focus::Search,
                };
                Ask::None
            }
            _ => Ask::None,
        }
    }

    /// One friend of the roster, with the conversation that goes with it.
    fn build_row(&self, (name, key, bond, status): (String, String, Bond, Status)) -> Row {
        let messages = self.chat.get(&key);
        let last = messages.and_then(|list| list.last()).cloned();
        let read = self.read_at.get(&key).copied().unwrap_or(0);
        let unread = messages
            .map(|list| {
                list.iter()
                    .filter(|message| !message.mine && message.at > read)
                    .count()
            })
            .unwrap_or(0);
        Row {
            key,
            name,
            bond,
            status,
            last,
            unread,
        }
    }

    /// The friends the list holds: what the search asks for and what the filter keeps.
    fn rows(&self) -> Vec<Row> {
        let needle = self.search.trim().to_lowercase();
        let mut rows: Vec<Row> = crate::social_hub::roster_rows()
            .into_iter()
            .map(|entry| self.build_row(entry))
            .filter(|row| self.filter.keeps(row))
            .filter(|row| needle.is_empty() || row.name.to_lowercase().contains(&needle))
            .collect();
        rows.sort_by(|a, b| {
            let rank = |bond: Bond| match bond {
                Bond::Received => 0,
                Bond::Friends => 1,
                Bond::Sent => 2,
            };
            rank(a.bond)
                .cmp(&rank(b.bond))
                .then_with(|| b.present().cmp(&a.present()))
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        rows
    }

    /// The roster as it is drawn: a caption per group, then its friends.
    fn items(&self, rows: &[Row]) -> Vec<Item> {
        let mut items = Vec::with_capacity(rows.len() + 3);
        for (caption, bond) in [
            ("horizon.social.group.requests", Bond::Received),
            ("horizon.social.group.friends", Bond::Friends),
            ("horizon.social.group.sent", Bond::Sent),
        ] {
            let group: Vec<usize> = rows
                .iter()
                .enumerate()
                .filter(|(_, row)| row.bond == bond)
                .map(|(index, _)| index)
                .collect();
            if group.is_empty() {
                continue;
            }
            items.push(Item::Caption(caption, group.len()));
            items.extend(group.iter().map(|index| Item::Friend(*index)));
        }
        items
    }

    /// The friend the page is looking at. A filter never hides the one already open: the middle
    /// and right columns follow the selection, not the search.
    fn friend(&self) -> Option<Row> {
        let key = self.selected.as_ref()?;
        crate::social_hub::roster_rows()
            .into_iter()
            .find(|(_, row_key, _, _)| row_key == key)
            .map(|entry| self.build_row(entry))
    }

    /// Reload the conversations: on a change of friend, and once a second so a line the relay
    /// just delivered shows up without leaving the page.
    fn refresh(&mut self) {
        let keys: Vec<String> = crate::social_hub::roster_rows()
            .into_iter()
            .map(|(_, key, _, _)| key)
            .collect();
        self.chat = social_chat::all(&crate::social_hub::game_dir(), &keys);
        // A conversation met for the first time counts as read: the badges are for what arrives
        // while the page is open, the menu keeps the count of everything else.
        for key in &keys {
            self.read_at.entry(key.clone()).or_insert_with(|| {
                self.chat
                    .get(key)
                    .and_then(|list| list.last())
                    .map(|message| message.at)
                    .unwrap_or(0)
            });
        }
        self.loaded = Instant::now();
    }

    /// Mark a conversation read, up to its newest line.
    fn read_now(&mut self, key: &str) {
        let at = self
            .chat
            .get(key)
            .and_then(|list| list.last())
            .map(|message| message.at)
            .unwrap_or(0);
        let seen = self.read_at.entry(key.to_owned()).or_insert(0);
        *seen = (*seen).max(at);
        social_chat::mark_seen(&crate::social_hub::game_dir(), key);
    }

    fn send(&mut self) {
        let Some(key) = self.selected.clone() else {
            self.note(tr(
                "horizon.social.note.pick_friend",
                "Choisis un ami dans la liste.",
            ));
            return;
        };
        if self.draft.trim().is_empty() {
            return;
        }
        if social_chat::send(&crate::social_hub::game_dir(), &key, &self.draft) {
            self.draft.clear();
            self.scroll = 0.0;
            self.read_now(&key);
            self.refresh();
        }
        self.blink = Instant::now();
    }

    fn add_typed(&mut self) {
        let pseudo = self.search.trim().to_owned();
        if pseudo.is_empty() {
            self.focus = Focus::Search;
            self.note(tr(
                "horizon.social.note.type_pseudo",
                "Tape un pseudo, puis Entrée.",
            ));
            return;
        }
        if crate::social_hub::my_friend_code().is_none() {
            self.note(tr(
                "horizon.social.note.no_code",
                "Ton code n'est pas encore prêt.",
            ));
            return;
        }
        self.adding = Some(crate::social_hub::ask_pseudo(pseudo.clone()));
        self.note(format!(
            "{} « {pseudo} »…",
            tr("horizon.social.note.searching", "Recherche de")
        ));
    }

    fn note(&mut self, text: impl Into<String>) {
        self.notice = Some((text.into(), Instant::now()));
    }

    /// What just happened, said under the header for six seconds.
    fn notice_line(&self) -> Option<(&str, u8)> {
        let (text, at) = self.notice.as_ref()?;
        let age = at.elapsed().as_secs_f32();
        if age > 6.0 {
            return None;
        }
        let fade = if age > 5.0 { ((6.0 - age) * 255.0) as u8 } else { 255 };
        Some((text.as_str(), fade))
    }

    fn pump(&mut self) {
        let Some(rx) = self.adding.as_ref() else {
            return;
        };
        let answer = match rx.try_recv() {
            Ok(answer) => Some(answer),
            Err(std::sync::mpsc::TryRecvError::Empty) => None,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => Some(Err(tr(
                "horizon.social.note.search_failed",
                "La recherche a échoué.",
            ))),
        };
        let Some(answer) = answer else {
            return;
        };
        self.adding = None;
        match answer {
            Ok(name) => {
                self.search.clear();
                self.note(format!(
                    "{} {name}.",
                    tr("horizon.social.note.request_sent", "Demande envoyée à")
                ));
            }
            Err(message) => self.note(message),
        }
        self.refresh();
    }

    /// The two small buttons a waiting request carries, inside its row.
    fn accept_rect(rect: [f32; 4]) -> [f32; 4] {
        [rect[0] + 44.0, rect[1] + 24.0, 54.0, 18.0]
    }

    fn refuse_rect(rect: [f32; 4]) -> [f32; 4] {
        [rect[0] + 44.0 + 58.0, rect[1] + 24.0, 54.0, 18.0]
    }

    /// The hit under the pointer, from the boxes that will be drawn this frame.
    fn hit(&self, lay: &Layout, rows: &[Row], (x, y): (f32, f32)) -> Option<Hit> {
        if inside(lay.close, x, y) {
            return Some(Hit::Close);
        }
        if inside(lay.add, x, y) {
            return Some(Hit::Add);
        }
        if inside(lay.search, x, y) {
            return Some(Hit::Search);
        }
        for (i, rect) in lay.filters.iter().enumerate() {
            if inside(*rect, x, y) {
                return Some(Hit::Filter(i));
            }
        }
        if inside(lay.list, x, y) {
            let offset = y - lay.list[1] + self.list_scroll;
            let mut top = 0.0;
            for item in self.items(rows) {
                let height = item_height(&item, rows);
                if offset >= top && offset < top + height {
                    let Item::Friend(index) = item else {
                        return Some(Hit::Body);
                    };
                    let rect = [
                        lay.list[0],
                        lay.list[1] - self.list_scroll + top + 1.0,
                        lay.list[2],
                        height - space::GAP_S,
                    ];
                    let row = rows.get(index)?;
                    if row.bond == Bond::Received {
                        if inside(Self::accept_rect(rect), x, y) {
                            return Some(Hit::Accept(index));
                        }
                        if inside(Self::refuse_rect(rect), x, y) {
                            return Some(Hit::Refuse(index));
                        }
                    }
                    return Some(Hit::Row(index));
                }
                top += height;
            }
            return Some(Hit::Body);
        }
        if self.selected.is_some() {
            if inside(lay.join, x, y) && self.friend().is_some_and(|row| row.invite().is_some()) {
                return Some(Hit::Join);
            }
            if inside(lay.send, x, y) {
                return Some(Hit::Send);
            }
            if inside(lay.attach, x, y) {
                return Some(Hit::Attach);
            }
            if (!lay.wide && inside(lay.trash, x, y)) || inside(lay.remove, x, y) {
                return Some(Hit::Remove);
            }
            if inside(lay.input, x, y) {
                return Some(Hit::Body);
            }
        } else if inside(lay.chat, x, y) {
            // The conversations listed while nobody is selected.
            let first = lay.chat[1] + 46.0;
            if y >= first {
                let index = ((y - first) / 40.0) as usize;
                if index < self.recent.len().min(RECENT) {
                    return Some(Hit::Recent(index));
                }
            }
        }
        Some(Hit::Body)
    }

    /// The wheel walks back the column it is over: the roster, or the conversation.
    pub fn wheel(&mut self, delta: f32, cursor: (f32, f32), size: (f32, f32)) {
        if let Some(picker) = self.picker.as_mut() {
            picker.wheel(delta, size);
            return;
        }
        let lay = layout(size);
        if inside(lay.list, cursor.0 as f32, cursor.1 as f32) {
            let rows = self.rows();
            let content = items_height(&self.items(&rows), &rows);
            let max = (content - lay.list[3]).max(0.0);
            self.list_scroll = (self.list_scroll - delta * 3.0 * ROW_H).clamp(0.0, max);
            return;
        }
        self.scroll = (self.scroll + delta * MESSAGE_STEP).clamp(0.0, self.scroll_max);
    }

    pub fn click(&mut self, at: (f32, f32), size: (f32, f32)) -> Ask {
        if let Some(picker) = self.picker.as_mut() {
            match picker.click(at, size) {
                crate::file_picker::Answer::Pending => {}
                crate::file_picker::Answer::Cancel => self.picker = None,
                crate::file_picker::Answer::Chosen(path) => {
                    self.picker = None;
                    self.drop_file(&path);
                }
            }
            return Ask::None;
        }
        let (x, y) = at;
        let lay = layout(size);
        let rows = self.rows();
        match self.hit(&lay, &rows, (x, y)).unwrap_or(Hit::Body) {
            Hit::Close => Ask::Close,
            Hit::Search => {
                self.focus = Focus::Search;
                Ask::None
            }
            Hit::Add => {
                self.focus = Focus::Search;
                self.add_typed();
                Ask::None
            }
            Hit::Filter(i) => {
                self.filter = Filter::ALL[i.min(Filter::ALL.len() - 1)];
                self.list_scroll = 0.0;
                Ask::None
            }
            Hit::Send => {
                self.send();
                Ask::None
            }
            Hit::Attach => {
                // The engine ships no file dialog, so the page brings its own.
                self.picker = Some(crate::file_picker::Picker::new(
                    &tr("horizon.social.attach", "Joindre un fichier"),
                    None,
                ));
                Ask::None
            }
            Hit::Join => match self.friend().and_then(|row| row.invite()) {
                Some(code) => Ask::Join(code),
                None => {
                    self.note(tr(
                        "horizon.social.note.no_world",
                        "Cet ami n'héberge pas de monde.",
                    ));
                    Ask::None
                }
            },
            Hit::Accept(index) => {
                if let Some(row) = rows.get(index) {
                    let name = row.name.clone();
                    let key = row.key.clone();
                    crate::social_hub::accept_request(&key);
                    self.note(format!(
                        "{} {name}.",
                        tr("horizon.social.note.now_friends", "Vous êtes amis :")
                    ));
                    self.refresh();
                }
                Ask::None
            }
            Hit::Refuse(index) => {
                if let Some(row) = rows.get(index) {
                    let name = row.name.clone();
                    let key = row.key.clone();
                    crate::social_hub::refuse_request(&key);
                    self.note(format!(
                        "{} {name}.",
                        tr("horizon.social.note.refused", "Demande refusée :")
                    ));
                    self.refresh();
                }
                Ask::None
            }
            Hit::Remove => {
                let Some(row) = self.friend() else {
                    return Ask::None;
                };
                let name = row.name.clone();
                let key = row.key.clone();
                // A friendship is not lost to a slip of the pointer: the second press does it.
                match self.confirm_remove {
                    Some(at) if at.elapsed().as_secs_f32() < 5.0 => {
                        crate::social_hub::forget_friend(&key);
                        self.confirm_remove = None;
                        self.selected = None;
                        self.draft.clear();
                        self.note(format!(
                            "{} {name}.",
                            tr("horizon.social.note.removed", "Retiré de tes amis :")
                        ));
                        self.refresh();
                    }
                    _ => {
                        self.confirm_remove = Some(Instant::now());
                        self.note(format!(
                            "{} {name} ?",
                            tr("horizon.social.note.confirm_remove", "Clique encore pour retirer")
                        ));
                    }
                }
                Ask::None
            }
            Hit::Row(index) => {
                let Some(row) = rows.get(index).cloned() else {
                    return Ask::None;
                };
                self.open(row.key);
                Ask::None
            }
            Hit::Recent(index) => {
                if let Some(key) = self.recent.get(index).cloned() {
                    self.open(key);
                }
                Ask::None
            }
            Hit::Body => {
                if inside(lay.input, x, y) && self.selected.is_some() {
                    self.focus = Focus::Message;
                }
                Ask::None
            }
        }
    }

    /// Select a friend and open their conversation, read up to its newest line.
    fn open(&mut self, key: String) {
        self.selected = Some(key.clone());
        self.focus = Focus::Message;
        self.scroll = 0.0;
        self.confirm_remove = None;
        self.chat = social_chat::all(&crate::social_hub::game_dir(), std::slice::from_ref(&key));
        self.read_now(&key);
        self.blink = Instant::now();
    }
}

impl Filter {
    /// Whether a friend belongs in the list as it is filtered.
    fn keeps(&self, row: &Row) -> bool {
        match self {
            Self::All => true,
            Self::Online => row.bond == Bond::Friends && row.present(),
            Self::Requests => row.bond == Bond::Received,
        }
    }
}

impl Page {
    pub fn draw(
        &mut self,
        atlas: &HudAtlas,
        batch: &mut HudBatch,
        cursor: (f32, f32),
        window: (f32, f32),
    ) {
        self.paint(atlas, batch, cursor, window);
        if let Some(picker) = self.picker.as_mut() {
            picker.draw(atlas, batch, cursor, window);
        }
    }

    /// The page itself, in canvas coordinates.
    fn paint(
        &mut self,
        atlas: &HudAtlas,
        batch: &mut HudBatch,
        cursor: (f32, f32),
        size: (f32, f32),
    ) {
        let (w, h) = size;
        crate::social_hub::tick();
        self.pump();
        if self.loaded.elapsed().as_secs_f32() > 1.0 {
            self.refresh();
        }
        if self.confirm_remove.is_some_and(|at| at.elapsed().as_secs_f32() > 5.0) {
            self.confirm_remove = None;
        }
        let lay = layout(size);
        let rows = self.rows();
        self.hover = Some(self.hit(&lay, &rows, cursor).unwrap_or(Hit::Body));

        design::page(batch, atlas, [w, h]);
        self.draw_header(atlas, batch, &lay, w);
        self.draw_roster(atlas, batch, &rows, size);
        match self.friend() {
            Some(friend) => {
                self.draw_chat(atlas, batch, &friend, size);
                if lay.wide {
                    self.draw_profile(atlas, batch, &lay, Some(&friend), self.confirm_remove.is_some());
                }
            }
            None => {
                self.draw_recent(atlas, batch, size);
                if lay.wide {
                    self.draw_profile(atlas, batch, &lay, None, false);
                }
            }
        }
    }

    /// The header band: the way out, the page's name, the counters, and the player's own code.
    fn draw_header(&self, atlas: &HudAtlas, batch: &mut HudBatch, lay: &Layout, w: f32) {
        design::icon_button(
            batch,
            atlas,
            lay.close,
            "chevron-left",
            design::Tone::Ghost,
            self.hover == Some(Hit::Close),
        );
        let title_x = lay.close[0] + lay.close[2] + space::GUT;
        design::text_big(
            batch,
            atlas,
            &tr("horizon.social.title", "Social"),
            title_x,
            space::SIDE + 2.0,
            1.6,
            design::tone(design::INK, 255),
            true,
        );
        let mut x = title_x + design::text_big_width(atlas, &tr("horizon.social.title", "Social"), 1.6) + 22.0;
        let (friends, waiting) = crate::social_hub::counts();
        let online = crate::social_hub::friends_online();
        let counters = [
            (
                format!("{online} {}", tr("horizon.social.online", "en ligne")),
                design::SUCCESS,
                true,
            ),
            (
                format!("{friends} {}", plural(friends, "friend", "friends")),
                design::ACCENT,
                true,
            ),
            (
                format!("{waiting} {}", plural(waiting, "request", "requests")),
                design::DANGER,
                waiting > 0,
            ),
        ];
        for (label, rgb, lit) in counters {
            let width = HudBatch::text_width(atlas, &label) + 18.0;
            if x + width > lay.code[0] - 12.0 {
                break;
            }
            design::chip(
                batch,
                atlas,
                [x, space::SIDE + 8.0, width, 18.0],
                &label,
                if lit { rgb } else { design::MUTED },
            );
            x += width + space::GAP_S;
        }
        // What just happened, said before the player's own code.
        if let Some((text, alpha)) = self.notice_line() {
            let room = (lay.code[0] - 12.0 - x).max(0.0);
            if room > 60.0 {
                let line = design::fit(atlas, text, room);
                let width = HudBatch::text_width(atlas, &line);
                batch.text(
                    atlas,
                    &line,
                    lay.code[0] - 12.0 - width,
                    space::SIDE + 10.0,
                    design::tone(design::ACCENT, alpha),
                    false,
                );
            }
        }
        // The friend code pill that used to sit here is gone: players add each
        // other by name, so the `HC…` code is no longer shown.
        batch.fill(
            atlas,
            space::SIDE,
            space::SIDE + HEAD + 2.0,
            (w - space::SIDE * 2.0).max(0.0),
            1.0,
            design::tone(0xffffff, 12),
        );
    }

    /// The roster: its search, its filters, its groups, and the account it speaks as.
    fn draw_roster(
        &mut self,
        atlas: &HudAtlas,
        batch: &mut HudBatch,
        rows: &[Row],
        size: (f32, f32),
    ) {
        let lay = layout(size);
        design::glass(batch, atlas, lay.roster, 10.0);
        // The search field, and the square button that asks about a pseudo.
        design::field(batch, atlas, lay.search, self.focus == Focus::Search);
        let placeholder = tr("horizon.social.search_field", "Chercher un pseudo");
        let shown = if self.search.is_empty() {
            design::fit(atlas, &placeholder, lay.search[2] - 16.0)
        } else {
            design::fit(atlas, &self.search, lay.search[2] - 16.0)
        };
        batch.text(
            atlas,
            &shown,
            lay.search[0] + 8.0,
            lay.search[1] + (lay.search[3] - 9.0) / 2.0,
            design::tone(
                if self.search.is_empty() { design::MUTED } else { design::INK },
                255,
            ),
            false,
        );
        if self.focus == Focus::Search && self.blink.elapsed().as_millis() % 1000 < 500 {
            caret(
                batch,
                atlas,
                lay.search[0] + 9.0 + HudBatch::text_width(atlas, &shown),
                lay.search[1] + 7.0,
                lay.search[3] - 14.0,
                design::tone(design::ACCENT, 255),
            );
        }
        let adding = self.adding.is_some();
        let add_hover = self.hover == Some(Hit::Add);
        design::icon_button(
            batch,
            atlas,
            lay.add,
            if adding { "refresh" } else { "user-plus" },
            if add_hover || adding {
                design::Tone::Primary
            } else {
                design::Tone::Ghost
            },
            add_hover,
        );
        // The filters: everyone, those who are here, and those waiting for an answer.
        for (i, filter) in Filter::ALL.iter().enumerate() {
            let rect = lay.filters[i];
            let open = self.filter == *filter;
            design::pill(
                batch,
                atlas,
                rect,
                &tr(filter.key(), filter.fallback()),
                None,
                if open {
                    design::Tone::Primary
                } else {
                    design::Tone::Quiet
                },
                self.hover == Some(Hit::Filter(i)),
                true,
            );
        }
        // The list, walked past its scroll offset.
        let items = self.items(rows);
        let start = batch.vertices.len();
        if items.is_empty() {
            let text = if !self.search.trim().is_empty() {
                tr(
                    "horizon.social.empty.search",
                    "Aucun ami ne porte ce pseudo.",
                )
            } else if self.filter != Filter::All {
                tr("horizon.social.empty.filter", "Personne dans ce filtre.")
            } else {
                tr(
                    "horizon.social.empty.friends",
                    "Aucun ami pour l'instant : tape un pseudo et ajoute-le.",
                )
            };
            let lines = design::wrap_lines(atlas, &text, lay.list[2] - 20.0, 4);
            let mut y = lay.list[1] + 16.0;
            for line in lines {
                batch.text(
                    atlas,
                    &line,
                    lay.list[0] + 10.0,
                    y,
                    design::tone(design::MUTED, 255),
                    false,
                );
                y += 12.0;
            }
        }
        let bottom = lay.list[1] + lay.list[3];
        let mut y = lay.list[1] - self.list_scroll;
        for item in &items {
            let height = item_height(item, rows);
            if y + height > lay.list[1] && y < bottom {
                match item {
                    Item::Caption(key, count) => {
                        let label = format!("{} · {count}", tr(key, "").to_uppercase());
                        batch.text(
                            atlas,
                            &label,
                            lay.list[0] + 6.0,
                            y + 8.0,
                            design::tone(design::MUTED, 210),
                            false,
                        );
                        batch.fill(
                            atlas,
                            lay.list[0] + 6.0,
                            y + height - 4.0,
                            lay.list[2] - 12.0,
                            1.0,
                            design::tone(0xffffff, 12),
                        );
                    }
                    Item::Friend(index) => {
                        let Some(row) = rows.get(*index) else {
                            continue;
                        };
                        let rect = [lay.list[0], y + 1.0, lay.list[2], height - space::GAP_S];
                        let chosen = self.selected.as_ref() == Some(&row.key);
                        let hovered = self.hover == Some(Hit::Row(*index));
                        if chosen {
                            design::rounded(batch, atlas, rect, 7.0, design::tone(design::PRIMARY, 90));
                            design::rounded(
                                batch,
                                atlas,
                                [rect[0], rect[1] + 6.0, 2.0, rect[3] - 12.0],
                                1.0,
                                design::tone(design::ACCENT, 255),
                            );
                        } else if hovered {
                            design::glass_row(batch, atlas, rect, 7.0, true);
                        }
                        let avatar = [rect[0] + 7.0, rect[1] + 7.0, 26.0, 26.0];
                        tile(batch, atlas, avatar, &row.name, false);
                        let text_x = rect[0] + 40.0;
                        let right = if row.unread > 0 && row.bond == Bond::Friends {
                            30.0
                        } else if row.bond == Bond::Sent {
                            46.0
                        } else {
                            6.0
                        };
                        let room = rect[2] - 40.0 - right;
                        batch.text(
                            atlas,
                            &design::fit(atlas, &row.name, room),
                            text_x,
                            rect[1] + 7.0,
                            design::tone(design::INK, 255),
                            false,
                        );
                        match row.bond {
                            Bond::Received => {
                                presence(
                                    batch,
                                    atlas,
                                    rect[0] + rect[2] - 12.0,
                                    rect[1] + 10.0,
                                    row.dot(),
                                );
                                design::pill(
                                    batch,
                                    atlas,
                                    Self::accept_rect(rect),
                                    &tr("horizon.social.accept", "Accepter"),
                                    None,
                                    design::Tone::Primary,
                                    self.hover == Some(Hit::Accept(*index)),
                                    true,
                                );
                                design::pill(
                                    batch,
                                    atlas,
                                    Self::refuse_rect(rect),
                                    &tr("horizon.social.refuse", "Refuser"),
                                    None,
                                    design::Tone::Quiet,
                                    self.hover == Some(Hit::Refuse(*index)),
                                    true,
                                );
                            }
                            _ => {
                                // Under the name: what they last wrote, else what they are doing.
                                let second = match &row.last {
                                    Some(message) => {
                                        let body = message
                                            .file
                                            .clone()
                                            .unwrap_or_else(|| message.text.clone());
                                        if message.mine {
                                            format!("{} {body}", tr("horizon.social.you", "toi :"))
                                        } else {
                                            body
                                        }
                                    }
                                    None => row.line(),
                                };
                                presence(
                                    batch,
                                    atlas,
                                    text_x,
                                    rect[1] + 24.0,
                                    row.dot(),
                                );
                                batch.text(
                                    atlas,
                                    &design::fit(atlas, &second, room - 10.0),
                                    text_x + 10.0,
                                    rect[1] + 21.0,
                                    design::tone(design::INK_SOFT, 200),
                                    false,
                                );
                                if row.bond == Bond::Sent {
                                    batch.text(
                                        atlas,
                                        &tr("horizon.social.asked", "demandé"),
                                        rect[0] + rect[2] - 46.0,
                                        rect[1] + 16.0,
                                        design::tone(design::MUTED, 220),
                                        false,
                                    );
                                }
                                if row.unread > 0 && row.bond == Bond::Friends {
                                    let label = row.unread.min(99).to_string();
                                    let width = HudBatch::text_width(atlas, &label) + 10.0;
                                    design::chip(
                                        batch,
                                        atlas,
                                        [rect[0] + rect[2] - width - 6.0, rect[1] + 13.0, width, 15.0],
                                        &label,
                                        design::PRIMARY,
                                    );
                                }
                            }
                        }
                    }
                }
            }
            y += height;
        }
        batch.clip_since(
            start,
            lay.list[0],
            lay.list[1],
            lay.list[0] + lay.list[2],
            lay.list[1] + lay.list[3],
        );
        let content = items_height(&items, rows);
        if content > lay.list[3] {
            design::scrollbar(
                batch,
                atlas,
                lay.list[0] + lay.list[2] + 3.0,
                lay.list[1],
                lay.list[1] + lay.list[3],
                content,
                self.list_scroll,
            );
        }
        // The account this page speaks as: a card of its own at the foot of the column.
        design::rounded(
            batch,
            atlas,
            [
                lay.account[0] - 6.0,
                lay.account[1] - 3.0,
                lay.account[2] + 12.0,
                lay.account[3] + 6.0,
            ],
            8.0,
            design::tone(0xffffff, 10),
        );
        let me = crate::social_hub::account_name().unwrap_or_else(|| "?".to_owned());
        let avatar = [lay.account[0], lay.account[1] + 1.0, 24.0, 24.0];
        tile(batch, atlas, avatar, &me, false);
        batch.text(
            atlas,
            &design::fit(atlas, &me, lay.account[2] - 96.0),
            lay.account[0] + 32.0,
            lay.account[1] + 3.0,
            design::tone(design::INK, 255),
            false,
        );
        presence(
            batch,
            atlas,
            lay.account[0] + 32.0,
            lay.account[1] + 16.0,
            design::SUCCESS,
        );
        batch.text(
            atlas,
            &tr("horizon.social.connected", "Connecté"),
            lay.account[0] + 44.0,
            lay.account[1] + 13.0,
            design::tone(design::MUTED, 255),
            false,
        );
    }

    /// The middle column while nobody is selected: the conversations that moved lately.
    fn draw_recent(&mut self, atlas: &HudAtlas, batch: &mut HudBatch, size: (f32, f32)) {
        let lay = layout(size);
        design::glass(batch, atlas, lay.chat, 10.0);
        let mut recent: Vec<(u64, String, String, String)> = Vec::new();
        for (name, key, _, _) in crate::social_hub::roster_rows() {
            if let Some(last) = self.chat.get(&key).and_then(|list| list.last()) {
                recent.push((last.at, key, name, last.text.clone()));
            }
        }
        recent.sort_by(|a, b| b.0.cmp(&a.0));
        recent.truncate(RECENT);
        self.recent = recent.iter().map(|(_, key, ..)| key.clone()).collect();
        let label = tr(
            "horizon.social.recent",
            "Reprendre une conversation",
        );
        design::caption(batch, atlas, &label, lay.chat[0] + 16.0, lay.chat[1] + 16.0);
        if recent.is_empty() {
            let cx = lay.chat[0] + lay.chat[2] / 2.0;
            let cy = lay.chat[1] + lay.chat[3] / 2.0;
            crate::icon::draw(
                batch,
                atlas,
                "mail",
                [cx - 12.0, cy - 34.0, 24.0, 24.0],
                design::tone(design::MUTED, 130),
            );
            let text = tr(
                "horizon.social.empty.pick",
                "Choisis un ami à gauche pour lui écrire.",
            );
            let width = HudBatch::text_width(atlas, &text);
            batch.text(
                atlas,
                &text,
                cx - width / 2.0,
                cy,
                design::tone(design::MUTED, 255),
                false,
            );
            return;
        }
        batch.fill(
            atlas,
            lay.chat[0] + 16.0,
            lay.chat[1] + 32.0,
            lay.chat[2] - 32.0,
            1.0,
            design::tone(0xffffff, 12),
        );
        let mut y = lay.chat[1] + 46.0;
        for (index, (at, _, name, text)) in recent.iter().enumerate() {
            let rect = [lay.chat[0] + 12.0, y, lay.chat[2] - 24.0, 36.0];
            let hovered = self.hover == Some(Hit::Recent(index));
            design::glass_row(batch, atlas, rect, 8.0, hovered);
            let avatar = [rect[0] + 6.0, rect[1] + 6.0, 24.0, 24.0];
            tile(batch, atlas, avatar, name, false);
            batch.text(
                atlas,
                &design::fit(atlas, name, rect[2] - 150.0),
                rect[0] + 38.0,
                rect[1] + 7.0,
                design::tone(design::INK, 255),
                false,
            );
            batch.text(
                atlas,
                &design::fit(atlas, text, rect[2] - 60.0),
                rect[0] + 38.0,
                rect[1] + 20.0,
                design::tone(design::MUTED, 255),
                false,
            );
            let clock = social_chat::clock(*at);
            batch.text(
                atlas,
                &clock,
                rect[0] + rect[2] - 8.0 - HudBatch::text_width(atlas, &clock),
                rect[1] + 12.0,
                design::tone(design::MUTED, 220),
                false,
            );
            y += 40.0;
        }
    }
}

impl Page {
    /// The middle column with a friend selected: who it is, what was said, and the line being
    /// written.
    fn draw_chat(&mut self, atlas: &HudAtlas, batch: &mut HudBatch, friend: &Row, size: (f32, f32)) {
        let lay = layout(size);
        design::glass(batch, atlas, lay.chat, 10.0);
        tile(batch, atlas, lay.avatar, &friend.name, false);
        let name_x = lay.avatar[0] + lay.avatar[2] + 10.0;
        let invite = friend.invite();
        let mut room = if invite.is_some() { lay.join[0] } else { lay.trash[0] } - 8.0 - name_x;
        if !lay.wide {
            room -= 24.0;
        }
        design::text_big(
            batch,
            atlas,
            &design::fit(atlas, &friend.name, room),
            name_x,
            lay.head[1] + 8.0,
            1.3,
            design::tone(design::INK, 255),
            false,
        );
        // What they are doing, and — with no profile column to say it — what the conversation
        // holds. One muted line, cut to the room it has, never wrapped.
        let mut line = if matches!(friend.status, Status::Unknown) {
            String::new()
        } else {
            friend.line()
        };
        if !lay.wide {
            let history = social_chat::history(&crate::social_hub::game_dir(), &friend.key);
            let since = history
                .first()
                .map(|message| day_of(message.at))
                .unwrap_or_default();
            if !since.is_empty() {
                let stat = format!(
                    "{} {} · {} {since}",
                    history.len(),
                    tr("horizon.social.messages", "messages"),
                    tr("horizon.social.since", "depuis"),
                );
                line = if line.is_empty() { stat } else { format!("{line} · {stat}") };
            }
        }
        let dot_x = name_x;
        if !line.is_empty() {
            presence(batch, atlas, dot_x, lay.head[1] + 26.0, friend.dot());
        }
        batch.text(
            atlas,
            &design::fit(atlas, &line, room - 10.0),
            if line.is_empty() { name_x } else { name_x + 10.0 },
            lay.head[1] + 23.0,
            design::tone(design::MUTED, 255),
            false,
        );
        if invite.is_some() {
            design::pill(
                batch,
                atlas,
                lay.join,
                &tr("horizon.social.join", "Rejoindre"),
                Some("play"),
                design::Tone::Primary,
                self.hover == Some(Hit::Join),
                true,
            );
        }
        if !lay.wide {
            design::icon_button(
                batch,
                atlas,
                lay.trash,
                "trash",
                design::Tone::Ghost,
                self.hover == Some(Hit::Remove),
            );
        }
        batch.fill(
            atlas,
            lay.chat[0] + 10.0,
            lay.body[1] - space::GAP,
            lay.chat[2] - 20.0,
            1.0,
            design::tone(0xffffff, 12),
        );
        // The conversation, newest first, as far back as the wheel has walked.
        let messages: &[Message] = self.chat.get(&friend.key).map(Vec::as_slice).unwrap_or(&[]);
        let start = batch.vertices.len();
        if messages.is_empty() {
            let text = tr(
                "horizon.social.empty.messages",
                "Aucun message pour l'instant : écris le premier.",
            );
            let width = HudBatch::text_width(atlas, &text);
            let [bx, by, bw, bh] = lay.body;
            batch.text(
                atlas,
                &text,
                bx + (bw - width) / 2.0,
                by + bh / 2.0,
                design::tone(design::MUTED, 255),
                false,
            );
        } else {
            let max = (lay.body[2] * 0.78).max(60.0);
            let room = max - BUBBLE_PAD * 2.0;
            let mut bubbles: Vec<Bubble> = Vec::with_capacity(messages.len());
            for message in messages {
                let mut lines = design::wrap_lines(atlas, &message.text, room, 12);
                if lines.is_empty() {
                    lines.push(String::new());
                }
                let clock = social_chat::clock(message.at);
                let clock_w = HudBatch::text_width(atlas, &clock);
                let widest = lines
                    .iter()
                    .map(|line| HudBatch::text_width(atlas, line))
                    .fold(0.0f32, f32::max);
                let last = lines
                    .last()
                    .map(|line| HudBatch::text_width(atlas, line))
                    .unwrap_or(0.0);
                let mut width = (widest + BUBBLE_PAD * 2.0)
                    .max(last + clock_w + BUBBLE_PAD * 2.0 + 10.0)
                    .max(40.0);
                if let Some(file) = &message.file {
                    let name = HudBatch::text_width(atlas, file).min(room - 22.0);
                    width = width.max(name + 22.0 + clock_w + 8.0);
                }
                let height = 6.0
                    + lines.len() as f32 * LINE
                    + if message.file.is_some() { LINE } else { 0.0 }
                    + 5.0;
                bubbles.push(Bubble {
                    lines,
                    file: message.file.clone(),
                    clock,
                    mine: message.mine,
                    width,
                    height,
                });
            }
            // The conversation is glued to the bottom: the newest message sits above the line
            // being written, and the wheel walks the whole of it in pixels.
            let total: f32 = bubbles.iter().map(|bubble| bubble.height + BUBBLE_GAP).sum::<f32>()
                - BUBBLE_GAP;
            let view = lay.body[3];
            self.scroll_max = (total - view).max(0.0);
            self.scroll = self.scroll.clamp(0.0, self.scroll_max);
            let mut y = lay.body[1] + view + self.scroll;
            for bubble in bubbles.iter().rev() {
                let rect = if bubble.mine {
                    [lay.body[0] + lay.body[2] - bubble.width, y - bubble.height, bubble.width, bubble.height]
                } else {
                    [lay.body[0], y - bubble.height, bubble.width, bubble.height]
                };
                y -= bubble.height + BUBBLE_GAP;
                if rect[1] > lay.body[1] + view {
                    continue;
                }
                if rect[1] + rect[3] < lay.body[1] {
                    break;
                }
                let fill = if bubble.mine {
                    design::tone(design::PRIMARY, 170)
                } else {
                    design::tone(0xffffff, 18)
                };
                design::rounded(batch, atlas, rect, 7.0, fill);
                let mut ty = rect[1] + 6.0;
                for line in &bubble.lines {
                    batch.text(
                        atlas,
                        line,
                        rect[0] + BUBBLE_PAD,
                        ty,
                        design::tone(design::INK, 255),
                        false,
                    );
                    ty += LINE;
                }
                if let Some(file) = &bubble.file {
                    crate::icon::draw(
                        batch,
                        atlas,
                        "folder",
                        [rect[0] + BUBBLE_PAD - 1.0, ty + 1.5, 9.0, 9.0],
                        design::tone(design::INK, 210),
                    );
                    batch.text(
                        atlas,
                        &design::fit(
                            atlas,
                            file,
                            bubble.width
                                - BUBBLE_PAD * 2.0
                                - 16.0
                                - HudBatch::text_width(atlas, &bubble.clock)
                                - 6.0,
                        ),
                        rect[0] + BUBBLE_PAD + 13.0,
                        ty,
                        design::tone(design::INK, 220),
                        false,
                    );
                    ty += LINE;
                }
                // The hour sits at the end of the last line, level with the text it dates.
                batch.text(
                    atlas,
                    &bubble.clock,
                    rect[0] + rect[2] - BUBBLE_PAD - HudBatch::text_width(atlas, &bubble.clock),
                    ty - LINE + 3.0,
                    design::tone(design::INK, 190),
                    false,
                );
            }
        }
        batch.clip_since(
            start,
            lay.body[0],
            lay.body[1],
            lay.body[0] + lay.body[2],
            lay.body[1] + lay.body[3],
        );
        // The top of the conversation fades, so a message leaving it is not cut in half.
        for (step, alpha) in [(0.0, 130), (5.0, 90), (10.0, 52), (15.0, 24), (20.0, 8)] {
            batch.fill(
                atlas,
                lay.body[0],
                lay.body[1] + step,
                lay.body[2],
                5.0,
                design::tone(0x0d061a, alpha),
            );
        }
        if self.scroll_max > 0.0 {
            design::scrollbar(
                batch,
                atlas,
                lay.body[0] + lay.body[2] + 3.0,
                lay.body[1],
                lay.body[1] + lay.body[3],
                self.scroll_max + lay.body[3],
                self.scroll,
            );
        }
        // The line being written, and the two ways to send it.
        design::field(batch, atlas, lay.input, self.focus == Focus::Message);
        let placeholder = format!(
            "{} {}…",
            tr("horizon.social.write", "Écrire à"),
            friend.name
        );
        let shown = if self.draft.is_empty() {
            design::fit(atlas, &placeholder, lay.input[2] - 16.0)
        } else {
            design::fit(atlas, &self.draft, lay.input[2] - 16.0)
        };
        batch.text(
            atlas,
            &shown,
            lay.input[0] + 8.0,
            lay.input[1] + (lay.input[3] - 9.0) / 2.0,
            design::tone(
                if self.draft.is_empty() { design::MUTED } else { design::INK },
                255,
            ),
            false,
        );
        if self.focus == Focus::Message && self.blink.elapsed().as_millis() % 1000 < 500 {
            caret(
                batch,
                atlas,
                lay.input[0] + 9.0 + HudBatch::text_width(atlas, &shown),
                lay.input[1] + 7.0,
                lay.input[3] - 14.0,
                design::tone(design::ACCENT, 255),
            );
        }
        let count = self.draft.chars().count();
        if count > social_chat::MAX_LEN * 4 / 5 {
            let label = format!("{count}/{}", social_chat::MAX_LEN);
            batch.text(
                atlas,
                &label,
                lay.input[0] + lay.input[2] - 8.0 - HudBatch::text_width(atlas, &label),
                lay.input[1] + (lay.input[3] - 9.0) / 2.0,
                design::tone(design::DANGER, 230),
                false,
            );
        }
        design::icon_button(
            batch,
            atlas,
            lay.attach,
            "folder",
            design::Tone::Ghost,
            self.hover == Some(Hit::Attach),
        );
        design::pill(
            batch,
            atlas,
            lay.send,
            &tr("horizon.social.send", "Envoyer"),
            Some("upload"),
            design::Tone::Primary,
            self.hover == Some(Hit::Send),
            true,
        );
    }

    /// The right column: the friend being written to, or — with nobody selected — the player.
    fn draw_profile(
        &self,
        atlas: &HudAtlas,
        batch: &mut HudBatch,
        lay: &Layout,
        friend: Option<&Row>,
        armed: bool,
    ) {
        design::glass(batch, atlas, lay.profile, 10.0);
        let [px, py, pw, _] = lay.profile;
        let (name, status, dot) = match friend {
            Some(row) => (row.name.clone(), row.line(), row.dot()),
            None => (
                crate::social_hub::account_name().unwrap_or_else(|| "?".to_owned()),
                tr("horizon.social.connected", "Connecté"),
                design::SUCCESS,
            ),
        };
        tile(batch, atlas, lay.portrait, &name, true);
        let big = design::fit(atlas, &name, pw - 24.0);
        let width = design::text_big_width(atlas, &big, 1.4);
        design::text_big(
            batch,
            atlas,
            &big,
            px + (pw - width) / 2.0,
            py + 94.0,
            1.4,
            design::tone(design::INK, 255),
            false,
        );
        let line = design::fit(atlas, &status, pw - 24.0);
        let width = HudBatch::text_width(atlas, &line);
        presence(batch, atlas, (px + pw / 2.0 - width / 2.0) - 12.0, py + 120.0, dot);
        batch.text(
            atlas,
            &line,
            px + (pw - width) / 2.0,
            py + 117.0,
            design::tone(design::MUTED, 255),
            false,
        );
        batch.fill(
            atlas,
            px + 12.0,
            py + 138.0,
            pw - 24.0,
            1.0,
            design::tone(0xffffff, 14),
        );
        // The figures that describe this conversation, one line each.
        let mut stats: Vec<(String, String)> = Vec::new();
        match friend {
            Some(row) => {
                let history = crate::social_chat::history(&crate::social_hub::game_dir(), &row.key);
                let since = history
                    .first()
                    .map(|message| day_of(message.at))
                    .unwrap_or_else(|| "—".to_owned());
                stats.push((tr("horizon.social.messages", "Messages"), history.len().to_string()));
                stats.push((tr("horizon.social.since", "Depuis"), since));
                match &row.status {
                    Status::InWorld { world, .. } if !world.is_empty() => {
                        stats.push((tr("horizon.social.world", "Monde"), world.clone()));
                    }
                    _ => {}
                }
            }
            None => {
                let (friends, waiting) = crate::social_hub::counts();
                let online = crate::social_hub::friends_online();
                stats.push((tr("horizon.social.friends", "Amis"), friends.to_string()));
                stats.push((tr("horizon.social.online_stat", "En ligne"), online.to_string()));
                stats.push((tr("horizon.social.requests", "Demandes"), waiting.to_string()));
                let code = crate::social_hub::my_friend_code().unwrap_or_else(|| "—".to_owned());
                stats.push((tr("horizon.social.your_code", "Ton code"), code));
            }
        }
        let mut y = py + 148.0;
        for (label, value) in &stats {
            batch.text(
                atlas,
                &design::fit(atlas, label, pw - 100.0),
                px + 12.0,
                y,
                design::tone(design::MUTED, 255),
                false,
            );
            let value = design::fit(atlas, value, pw - 100.0);
            batch.text(
                atlas,
                &value,
                px + pw - 12.0 - HudBatch::text_width(atlas, &value),
                y,
                design::tone(design::INK, 255),
                false,
            );
            batch.fill(
                atlas,
                px + 12.0,
                y + 17.0,
                pw - 24.0,
                1.0,
                design::tone(0xffffff, 10),
            );
            y += 24.0;
        }
        // A word about what the column is for, so it never looks empty.
        let hint = match friend {
            Some(row) if row.bond == Bond::Sent => tr(
                "horizon.social.hint.sent",
                "Demande envoyée : en attente de sa réponse.",
            ),
            Some(row) if row.bond == Bond::Received => tr(
                "horizon.social.hint.received",
                "Cette personne veut t'ajouter. Accepte ou refuse à gauche.",
            ),
            Some(_) => tr(
                "horizon.social.hint.friend",
                "Tes messages sont privés : passe par le relais, jamais par un monde.",
            ),
            None => tr(
                "horizon.social.hint.self",
                "Ton code est fait pour être partagé : un ami le tape et vous êtes liés.",
            ),
        };
        let lines = design::wrap_lines(atlas, &hint, pw - 24.0, 5);
        let mut ty = y + 8.0;
        for line in lines {
            batch.text(
                atlas,
                &line,
                px + 12.0,
                ty,
                design::tone(design::MUTED, 220),
                false,
            );
            ty += 13.0;
        }
        if friend.is_some() {
            design::pill(
                batch,
                atlas,
                [px + 12.0, lay.remove[1] - 38.0, pw - 24.0, 28.0],
                &if armed {
                    tr("horizon.social.remove_confirm", "Clique encore pour retirer")
                } else {
                    tr("horizon.social.remove", "Retirer de mes amis")
                },
                Some("trash"),
                design::Tone::Danger,
                self.hover == Some(Hit::Remove),
                true,
            );
        }
    }
}
