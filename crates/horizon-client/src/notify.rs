//! FlowMC's notifications: the social and system news, where they show and what they do.
//!
//! Three places, one list. The pill at the top right says how many there are; a banner under it
//! announces what just happened; the panel, opened with `H`, shows them all and carries the
//! answers (accept a friend, refuse a join, join a world). Nothing opens by itself: the panel
//! only appears when the player asks for it.
//!
//! Everything goes through [`push`], so the pause menu's switch, the per-family mutes and the
//! temporary "do not disturb" hold for all of them at once.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::design;
use crate::hud::{HudAtlas, HudBatch};

/// How long a banner stays, and how many can stack.
const BANNER_FOR: Duration = Duration::from_secs(5);
const BANNERS_MAX: usize = 3;
/// The panel keeps this many, newest first, and shows this many rows at once.
const NOTES_MAX: usize = 40;
const PANEL_ROWS: usize = 6;
/// How often the social sources are read again.
const POLL_EVERY: Duration = Duration::from_millis(700);

/// Which part of the game a notification belongs to; the mutes are per family.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    Social,
    World,
    Account,
    Content,
}

impl Family {
    pub const ALL: [Family; 4] = [
        Family::Social,
        Family::World,
        Family::Account,
        Family::Content,
    ];

    fn index(self) -> usize {
        match self {
            Family::Social => 0,
            Family::World => 1,
            Family::Account => 2,
            Family::Content => 3,
        }
    }
}

/// What a button of a notification does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    AcceptFriend,
    RefuseFriend,
    Join,
    AcceptJoin,
    RefuseJoin,
    Reply,
    Retry,
    SignIn,
    OpenFriends,
    OpenStore,
    See,
    Dismiss,
}

/// A notification, as the sources make them.
#[derive(Clone, Debug)]
pub struct Note {
    /// What the sources say to spot a repeat of the same news.
    pub key: String,
    pub family: Family,
    pub title: String,
    pub body: String,
    /// The icon before the title, from `crate::icon`'s set.
    pub icon: &'static str,
    /// An important one wears the accent.
    pub accent: bool,
    /// The buttons under it, with the value they act on (a friend's key, a world's code).
    pub actions: Vec<(Act, String)>,
    /// When it leaves the list by itself; `None` stays until answered or dismissed.
    pub expires: Option<Instant>,
    /// Whether a banner announces it now.
    pub banner: bool,
}

impl Note {
    pub fn new(key: impl Into<String>, family: Family, title: impl Into<String>) -> Note {
        Note {
            key: key.into(),
            family,
            title: title.into(),
            body: String::new(),
            icon: "sparkle",
            accent: false,
            actions: Vec::new(),
            expires: Some(Instant::now() + BANNER_FOR),
            banner: true,
        }
    }

    pub fn body(mut self, body: impl Into<String>) -> Note {
        self.body = body.into();
        self
    }

    pub fn icon(mut self, icon: &'static str) -> Note {
        self.icon = icon;
        self
    }

    pub fn accent(mut self) -> Note {
        self.accent = true;
        self
    }

    pub fn act(mut self, act: Act, value: impl Into<String>) -> Note {
        self.actions.push((act, value.into()));
        self
    }

    /// A notification with an answer to give stays a minute, then leaves.
    pub fn asked(mut self) -> Note {
        self.expires = Some(Instant::now() + Duration::from_secs(60));
        self
    }

    /// In the list only: no banner (a save, a presence change).
    pub fn quiet(mut self) -> Note {
        self.banner = false;
        self
    }

    /// Stays until the player answers or dismisses it.
    pub fn lasting(mut self) -> Note {
        self.expires = None;
        self
    }
}

/// One button of the panel, as it was drawn: the click finds it back.
#[derive(Clone, Debug)]
struct Hit {
    note: u64,
    act: Act,
    value: String,
    rect: [f32; 4],
}

struct State {
    notes: VecDeque<(u64, Note)>,
    next_id: u64,
    /// The notes whose banner is still up.
    banners: Vec<(u64, Instant)>,
    hits: Vec<Hit>,
    pill: [f32; 4],
    enabled: bool,
    muted: [bool; 4],
    dnd_until: Option<Instant>,
    panel: bool,
    scroll: usize,
    last_poll: Instant,
    /// What was already announced, so a restart does not replay it.
    seen: HashSet<String>,
    /// What each friend was doing at the last poll.
    online: HashMap<String, bool>,
    playing: HashMap<String, String>,
    /// Requests already shown, so one request is one notification.
    requests: HashSet<String>,
    dir: Option<PathBuf>,
}

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    static STATE: Mutex<Option<State>> = Mutex::new(None);
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let slot = guard.get_or_insert_with(|| State {
        notes: VecDeque::new(),
        next_id: 1,
        banners: Vec::new(),
        hits: Vec::new(),
        pill: [0.0; 4],
        enabled: true,
        muted: [false; 4],
        dnd_until: None,
        panel: false,
        scroll: 0,
        last_poll: Instant::now(),
        seen: HashSet::new(),
        online: HashMap::new(),
        playing: HashMap::new(),
        requests: HashSet::new(),
        dir: None,
    });
    f(slot)
}

// ---------------------------------------------------------------- the switch

/// Whether anything is announced at all (the pause menu's switch).
pub fn enabled() -> bool {
    with(|s| s.enabled)
}

pub fn set_enabled(on: bool) {
    with(|s| {
        s.enabled = on;
        if !on {
            s.banners.clear();
        }
        persist(s);
    });
}

pub fn toggle_enabled() -> bool {
    let on = !enabled();
    set_enabled(on);
    on
}

/// Whether a family is allowed through.
pub fn muted(family: Family) -> bool {
    with(|s| s.muted[family.index()])
}

pub fn set_muted(family: Family, muted: bool) {
    with(|s| {
        s.muted[family.index()] = muted;
        persist(s);
    });
}

/// Silence everything for `minutes`, without touching the switch.
pub fn set_dnd(minutes: u32) {
    let until = Instant::now() + Duration::from_secs(u64::from(minutes) * 60);
    with(|s| s.dnd_until = Some(until));
}

pub fn dnd() -> bool {
    with(|s| s.dnd_until.is_some_and(|t| t > Instant::now()))
}

// ---------------------------------------------------------------- the list

fn allowed(s: &State, family: Family) -> bool {
    s.enabled && !s.muted[family.index()] && !s.dnd_until.is_some_and(|t| t > Instant::now())
}

/// Add a notification: the one way in. A repeat of something already on the list updates it.
pub fn push(note: Note) {
    with(|s| {
        if !allowed(s, note.family) {
            return;
        }
        if let Some((_, existing)) = s.notes.iter_mut().find(|(_, n)| n.key == note.key) {
            existing.title = note.title;
            existing.body = note.body;
            return;
        }
        if !s.seen.insert(note.key.clone()) && note.expires.is_none() {
            // Announced before and meant to last: nothing new to say.
            return;
        }
        let id = s.next_id;
        s.next_id += 1;
        if note.banner {
            s.banners.push((id, Instant::now() + BANNER_FOR));
            while s.banners.len() > BANNERS_MAX {
                s.banners.remove(0);
            }
        }
        s.notes.push_front((id, note));
        while s.notes.len() > NOTES_MAX {
            s.notes.pop_back();
        }
    });
}

pub fn count() -> usize {
    with(|s| s.notes.len())
}

pub fn panel_open() -> bool {
    with(|s| s.panel)
}

pub fn toggle_panel() {
    with(|s| {
        s.panel = !s.panel;
        s.scroll = 0;
        if s.panel {
            s.banners.clear();
        }
    });
}

pub fn close_panel() {
    with(|s| s.panel = false);
}

fn drop_note(id: u64) {
    with(|s| {
        if let Some(pos) = s.notes.iter().position(|(n, _)| *n == id) {
            s.notes.remove(pos);
        }
        s.banners.retain(|(b, _)| *b != id);
    });
}

/// Scroll the panel by `rows`, positive down.
pub fn scroll(rows: i32) {
    with(|s| {
        let max = s.notes.len().saturating_sub(PANEL_ROWS);
        s.scroll = ((s.scroll as i32 + rows).clamp(0, max as i32)) as usize;
    });
}

// ---------------------------------------------------------------- the answers

/// What the game does with an answer the panel gave, once the frame is drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pending {
    /// Join a world a friend offers.
    Connect(String),
    /// Open a screen of the game.
    Friends,
    Options,
    Store,
}

static PENDING: Mutex<Vec<Pending>> = Mutex::new(Vec::new());

pub fn take_pending() -> Option<Pending> {
    let mut guard = PENDING.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_empty() {
        None
    } else {
        Some(guard.remove(0))
    }
}

fn pending(action: Pending) {
    let mut guard = PENDING.lock().unwrap_or_else(|e| e.into_inner());
    if guard.len() < 8 {
        guard.push(action);
    }
}

fn run(id: u64, act: Act, value: &str) {
    match act {
        Act::AcceptFriend => {
            crate::social_hub::accept_request(value);
            drop_note(id);
        }
        Act::RefuseFriend => {
            crate::social_hub::refuse_request(value);
            drop_note(id);
        }
        Act::Join => {
            pending(Pending::Connect(value.to_owned()));
            drop_note(id);
        }
        Act::AcceptJoin => {
            pending(Pending::Friends);
            drop_note(id);
        }
        Act::Reply | Act::OpenFriends => {
            pending(Pending::Friends);
            drop_note(id);
        }
        Act::Retry | Act::SignIn => {
            pending(Pending::Options);
            drop_note(id);
        }
        Act::OpenStore => {
            pending(Pending::Store);
            drop_note(id);
        }
        Act::RefuseJoin | Act::See | Act::Dismiss => drop_note(id),
    }
}

/// A click at `(x, y)` in GUI pixels: the pill opens the panel, the panel's buttons answer.
/// Returns whether the click was ours.
pub fn click(x: f32, y: f32) -> bool {
    let (panel, pill, hit) = with(|s| {
        let inside =
            |r: [f32; 4]| x >= r[0] && x < r[0] + r[2] && y >= r[1] && y < r[1] + r[3];
        let hit = s.hits.iter().find(|h| inside(h.rect)).cloned();
        (s.panel, s.pill, hit)
    });
    if let Some(hit) = hit {
        run(hit.note, hit.act, &hit.value);
        return true;
    }
    if panel {
        close_panel();
        return true;
    }
    if x >= pill[0] && x < pill[0] + pill[2] && y >= pill[1] && y < pill[1] + pill[3] {
        toggle_panel();
        return true;
    }
    false
}

/// A key while the panel is open: Enter answers the first button it finds, Escape closes it.
pub fn key(key: winit::keyboard::KeyCode) -> bool {
    if !panel_open() {
        return false;
    }
    use winit::keyboard::KeyCode;
    match key {
        KeyCode::Escape => {
            close_panel();
            true
        }
        KeyCode::ArrowDown => {
            scroll(1);
            true
        }
        KeyCode::ArrowUp => {
            scroll(-1);
            true
        }
        KeyCode::Enter => {
            let first = with(|s| {
                s.notes
                    .iter()
                    .find(|(_, n)| !n.actions.is_empty())
                    .map(|(id, n)| (*id, n.actions[0].0, n.actions[0].1.clone()))
            });
            if let Some((id, act, value)) = first {
                run(id, act, &value);
            }
            true
        }
        _ => false,
    }
}

// ---------------------------------------------------------------- the sources

/// Read the social sources again and turn what changed into notifications.
pub fn poll(dir: &Path) {
    let due = with(|s| {
        if s.dir.as_deref() != Some(dir) {
            s.dir = Some(dir.to_path_buf());
            load(s);
        }
        if s.last_poll.elapsed() < POLL_EVERY {
            return false;
        }
        s.last_poll = Instant::now();
        true
    });
    if !due {
        return;
    }
    // A development build shows one of each kind, so the pill, the banners and the panel can be
    // seen without waiting for a friend.
    demo();
    let rows = crate::social_hub::roster_rows();
    let unread = crate::social_chat::unread_count(dir);
    // Built first, pushed after: `push` takes the lock again, and it is not reentrant.
    let mut fresh: Vec<Note> = Vec::new();
    with(|s| {
        let mut still_waiting = HashSet::new();
        for (label, key, bond, status) in &rows {
            if matches!(bond, horizon_roster::Bond::Received) {
                still_waiting.insert(key.clone());
                if s.requests.insert(key.clone()) {
                    fresh.push(
                        Note::new(
                            format!("friend-request:{key}"),
                            Family::Social,
                            crate::lang::tr(
                                "horizon.notify.request",
                                &[label as &dyn std::fmt::Display],
                            ),
                        )
                        .body(crate::lang::get_or(
                            "horizon.notify.request_body",
                            "Accepter l'ajoute à votre liste d'amis",
                        ))
                        .icon("user-plus")
                        .accent()
                        .asked()
                        .act(Act::AcceptFriend, key.clone())
                        .act(Act::RefuseFriend, key.clone()),
                    );
                }
            }
            let offline = matches!(status, horizon_roster::Status::Offline);
            let before = s.online.insert(key.clone(), !offline);
            if let Some(before) = before
                && before == offline
            {
                let text = if offline {
                    crate::lang::tr("horizon.notify.offline", &[label as &dyn std::fmt::Display])
                } else {
                    crate::lang::tr("horizon.notify.online", &[label as &dyn std::fmt::Display])
                };
                fresh.push(
                    Note::new(
                        format!("friend-presence:{key}:{offline}"),
                        Family::Social,
                        text,
                    )
                    .icon("users")
                    .quiet(),
                );
            }
            let world = match status {
                horizon_roster::Status::InWorld { world, .. } => world.clone(),
                _ => String::new(),
            };
            let before = s.playing.insert(key.clone(), world.clone());
            if let Some(code) = status.joinable()
                && before.as_deref() != Some(world.as_str())
            {
                fresh.push(
                    Note::new(
                        format!("friend-world:{key}:{code}"),
                        Family::Social,
                        crate::lang::tr(
                            "horizon.notify.playing",
                            &[label as &dyn std::fmt::Display, &world as &dyn std::fmt::Display],
                        ),
                    )
                    .body(crate::lang::get_or(
                        "horizon.notify.playing_body",
                        "Vous pouvez le rejoindre maintenant",
                    ))
                    .icon("globe")
                    .accent()
                    .act(Act::Join, code.to_owned())
                    .act(Act::Dismiss, String::new()),
                );
            }
        }
        s.requests.retain(|k| still_waiting.contains(k));
        let live: HashSet<String> = rows.iter().map(|r| r.1.clone()).collect();
        s.online.retain(|k, _| live.contains(k));
        s.playing.retain(|k, _| live.contains(k));
    });
    for note in fresh {
        push(note);
    }
    if unread > 0 {
        push(
            Note::new(
                format!("messages:{unread}"),
                Family::Social,
                crate::lang::tr(
                    "horizon.notify.messages",
                    &[&unread as &dyn std::fmt::Display],
                ),
            )
            .body(crate::lang::get_or(
                "horizon.notify.messages_body",
                "Ouvrez vos messages pour répondre",
            ))
            .icon("mail")
            .quiet()
            .act(Act::Reply, String::new()),
        );
    }
}

/// The player's world was saved, or could not be.
pub fn world_saved(ok: bool, detail: &str) {
    if ok {
        push(
            Note::new(
                "world-saved",
                Family::World,
                crate::lang::get_or("horizon.notify.saved", "Monde sauvegardé"),
            )
            .body(detail.to_owned())
            .icon("check")
            .quiet(),
        );
    } else {
        push(
            Note::new(
                "world-save-failed",
                Family::World,
                crate::lang::get_or("horizon.notify.save_failed", "Sauvegarde impossible"),
            )
            .body(detail.to_owned())
            .icon("alert")
            .accent()
            .lasting(),
        );
    }
}

/// A world was shared with friends, or closed to them.
pub fn world_shared(open: bool) {
    let (key, text) = if open {
        (
            "world-shared",
            crate::lang::get_or("horizon.notify.shared", "Votre monde est ouvert aux amis"),
        )
    } else {
        (
            "world-private",
            crate::lang::get_or("horizon.notify.unshared", "Votre monde est de nouveau privé"),
        )
    };
    push(Note::new(key, Family::World, text).icon("globe"));
}

/// A pack, a mod or a controller: the content news.
pub fn pack_installed(name: &str, ok: bool) {
    let note = if ok {
        Note::new(
            format!("pack:{name}"),
            Family::Content,
            crate::lang::tr("horizon.notify.pack", &[&name as &dyn std::fmt::Display]),
        )
        .icon("folder")
        .quiet()
    } else {
        Note::new(
            format!("pack-failed:{name}"),
            Family::Content,
            crate::lang::tr(
                "horizon.notify.pack_failed",
                &[&name as &dyn std::fmt::Display],
            ),
        )
        .icon("alert")
        .accent()
        .lasting()
    };
    push(note);
}

/// The account's connection came back, or went.
pub fn account_state(online: bool) {
    if online {
        push(
            Note::new(
                "account-online",
                Family::Account,
                crate::lang::get_or("horizon.notify.account_ok", "Connexion au compte rétablie"),
            )
            .icon("check")
            .quiet(),
        );
    } else {
        push(
            Note::new(
                "account-offline",
                Family::Account,
                crate::lang::get_or(
                    "horizon.notify.account_lost",
                    "Serveur du compte injoignable — mode hors ligne",
                ),
            )
            .body(crate::lang::get_or(
                "horizon.notify.account_lost_body",
                "Les amis et la boutique sont indisponibles",
            ))
            .icon("alert")
            .accent()
            .lasting()
            .act(Act::Retry, String::new()),
        );
    }
}

// ---------------------------------------------------------------- persistence

fn file(dir: &Path) -> PathBuf {
    dir.join("notifications.txt")
}

fn persist(s: &State) {
    let Some(dir) = &s.dir else {
        return;
    };
    let mut text = format!("enabled={}\n", s.enabled);
    for family in Family::ALL {
        text.push_str(&format!(
            "mute.{}={}\n",
            family.index(),
            s.muted[family.index()]
        ));
    }
    let _ = std::fs::create_dir_all(dir);
    let _ = std::fs::write(file(dir), text);
}

fn load(s: &mut State) {
    let Some(dir) = s.dir.clone() else {
        return;
    };
    let Ok(text) = std::fs::read_to_string(file(&dir)) else {
        return;
    };
    for line in text.lines() {
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let (k, v) = (k.trim(), v.trim());
        if k == "enabled" {
            s.enabled = v != "false";
        } else if let Some(index) = k.strip_prefix("mute.")
            && let Ok(index) = index.parse::<usize>()
            && index < 4
        {
            s.muted[index] = v == "true";
        }
    }
}

// ---------------------------------------------------------------- drawing

/// The pill's place: top right, clear of the hotbar and of the debug overlay.
fn pill_rect(w: f32) -> [f32; 4] {
    [w - 84.0, 6.0, 76.0, 18.0]
}

/// Draw the pill, the banners and the panel. Clicks come through [`click`].
pub fn draw(batch: &mut HudBatch, atlas: &HudAtlas, w: f32, h: f32, cursor: (f32, f32)) {
    let (enabled, panel, notes, banners, scroll) = with(|s| {
        let now = Instant::now();
        s.banners.retain(|(_, until)| *until > now);
        s.notes
            .retain(|(_, n)| n.expires.map_or(true, |t| t > now));
        s.hits.clear();
        let notes: Vec<(u64, Note)> = s.notes.iter().cloned().collect();
        (s.enabled, s.panel, notes, s.banners.clone(), s.scroll)
    });
    if !enabled {
        return;
    }
    let pill = pill_rect(w);
    with(|s| s.pill = pill);
    let hovered = cursor.0 >= pill[0]
        && cursor.0 < pill[0] + pill[2]
        && cursor.1 >= pill[1]
        && cursor.1 < pill[1] + pill[3];
    let total = notes.len();
    design::glass(batch, atlas, pill, 9.0);
    crate::icon::draw(
        batch,
        atlas,
        "users",
        [pill[0] + 6.0, pill[1] + 5.0, 9.0, 9.0],
        if total > 0 {
            design::tone(design::ACCENT, 255)
        } else {
            design::muted()
        },
    );
    batch.text(
        atlas,
        &format!("{total}"),
        pill[0] + 20.0,
        pill[1] + 5.0,
        if total > 0 {
            design::ink()
        } else {
            design::muted()
        },
        true,
    );
    let hint = crate::lang::get_or("horizon.notify.hint", "H");
    let hw = HudBatch::text_width(atlas, &hint);
    batch.text(
        atlas,
        &hint,
        pill[0] + pill[2] - hw - 6.0,
        pill[1] + 5.0,
        design::tone(design::ACCENT, if hovered { 255 } else { 175 }),
        false,
    );

    // The banners, newest first, under the pill.
    let mut y = pill[1] + pill[3] + 4.0;
    for (id, _) in banners.iter().rev() {
        let Some((_, note)) = notes.iter().find(|(n, _)| n == id) else {
            continue;
        };
        let bw = (w * 0.34).clamp(150.0, 260.0);
        let rect = [w - bw - 8.0, y, bw, 24.0];
        design::glass_row(batch, atlas, rect, 8.0, false);
        crate::icon::draw(
            batch,
            atlas,
            note.icon,
            [rect[0] + 7.0, rect[1] + 7.0, 9.0, 9.0],
            if note.accent {
                design::tone(design::ACCENT, 255)
            } else {
                design::ink_soft()
            },
        );
        batch.text(
            atlas,
            &design::fit(atlas, &note.title, rect[2] - 26.0),
            rect[0] + 21.0,
            rect[1] + 4.0,
            design::ink(),
            true,
        );
        if !note.body.is_empty() {
            batch.text(
                atlas,
                &design::fit(atlas, &note.body, rect[2] - 26.0),
                rect[0] + 21.0,
                rect[1] + 14.0,
                design::muted(),
                false,
            );
        }
        y += 28.0;
    }

    if !panel {
        return;
    }
    // The panel: the whole list, newest first, with its answers.
    let pw = 340.0_f32.min(w - 24.0);
    let rows = PANEL_ROWS.min(notes.len().max(1));
    let ph = 48.0 + rows as f32 * 40.0;
    let card = [((w - pw) / 2.0).floor(), ((h - ph) / 2.0).floor(), pw, ph];
    design::floating_panel(batch, atlas, card, 14.0);
    design::text_big(
        batch,
        atlas,
        &crate::lang::get_or("horizon.notify.title", "Notifications"),
        card[0] + 16.0,
        card[1] + 12.0,
        1.4,
        design::ink(),
        false,
    );
    batch.text(
        atlas,
        &crate::lang::get_or("horizon.notify.close_hint", "Échap pour fermer"),
        card[0] + 16.0,
        card[1] + 31.0,
        design::muted(),
        false,
    );
    if notes.is_empty() {
        batch.text(
            atlas,
            &crate::lang::get_or("horizon.notify.empty", "Rien pour l'instant."),
            card[0] + 16.0,
            card[1] + 50.0,
            design::ink_soft(),
            false,
        );
        return;
    }
    let mut row_y = card[1] + 46.0;
    let mut hits = Vec::new();
    for (id, note) in notes.iter().skip(scroll).take(PANEL_ROWS) {
        let row = [card[0] + 10.0, row_y, pw - 20.0, 36.0];
        design::glass_row(batch, atlas, row, 10.0, false);
        crate::icon::draw(
            batch,
            atlas,
            note.icon,
            [row[0] + 8.0, row[1] + 6.0, 9.0, 9.0],
            if note.accent {
                design::tone(design::ACCENT, 255)
            } else {
                design::ink_soft()
            },
        );
        batch.text(
            atlas,
            &design::fit(atlas, &note.title, row[2] - 150.0),
            row[0] + 22.0,
            row[1] + 5.0,
            design::ink(),
            true,
        );
        if !note.body.is_empty() {
            batch.text(
                atlas,
                &design::fit(atlas, &note.body, row[2] - 30.0),
                row[0] + 22.0,
                row[1] + 17.0,
                design::muted(),
                false,
            );
        }
        // Its buttons, from the right.
        let mut bx = row[0] + row[2] - 8.0;
        for (act, value) in note.actions.iter().rev() {
            let label = act_label(*act);
            let bw = HudBatch::text_width(atlas, &label) + 14.0;
            bx -= bw + 4.0;
            let rect = [bx, row[1] + 9.0, bw, 18.0];
            let hot = cursor.0 >= rect[0]
                && cursor.0 < rect[0] + rect[2]
                && cursor.1 >= rect[1]
                && cursor.1 < rect[1] + rect[3];
            let main = matches!(act, Act::AcceptFriend | Act::AcceptJoin | Act::Join);
            design::button(
                batch,
                atlas,
                rect,
                if hot {
                    design::ButtonState::Hover
                } else {
                    design::ButtonState::Normal
                },
                main,
            );
            let lw = HudBatch::text_width(atlas, &label);
            batch.text(
                atlas,
                &label,
                rect[0] + (rect[2] - lw) / 2.0,
                rect[1] + 5.0,
                if main { design::ink() } else { design::ink_soft() },
                false,
            );
            hits.push(Hit {
                note: *id,
                act: *act,
                value: value.clone(),
                rect,
            });
        }
        row_y += 40.0;
    }
    with(|s| s.hits = hits);
}

fn act_label(act: Act) -> String {
    let (key, fallback) = match act {
        Act::AcceptFriend | Act::AcceptJoin => ("horizon.notify.accept", "Accepter"),
        Act::RefuseFriend | Act::RefuseJoin | Act::Dismiss => ("horizon.notify.refuse", "Refuser"),
        Act::Join => ("horizon.notify.join", "Rejoindre"),
        Act::Reply => ("horizon.notify.reply", "Répondre"),
        Act::Retry => ("horizon.notify.retry", "Réessayer"),
        Act::SignIn => ("horizon.notify.signin", "Se connecter"),
        Act::OpenFriends => ("horizon.notify.friends", "Amis"),
        Act::OpenStore => ("horizon.notify.store", "Boutique"),
        Act::See => ("horizon.notify.see", "Voir"),
    };
    crate::lang::get_or(key, fallback)
}

/// The sample set a development build shows with `FLOWMC_NOTIFY_DEMO=1`: one of each kind, so the
/// pill, the banners and the panel can be seen without waiting for a friend.
pub fn demo() {
    if std::env::var("FLOWMC_NOTIFY_DEMO").is_err() {
        return;
    }
    push(
        Note::new(
            "demo-request",
            Family::Social,
            "Nyx vous a envoyé une demande d'ami",
        )
        .body("Accepter l'ajoute à votre liste d'amis")
        .icon("user-plus")
        .accent()
        .asked()
        .act(Act::AcceptFriend, "demo")
        .act(Act::RefuseFriend, "demo"),
    );
    push(
        Note::new("demo-online", Family::Social, "Nyx est connecté")
            .icon("users")
            .quiet(),
    );
    push(
        Note::new("demo-world", Family::Social, "Nyx joue à Skyblock")
            .body("Vous pouvez le rejoindre maintenant")
            .icon("globe")
            .accent()
            .act(Act::Join, "demo")
            .act(Act::Dismiss, String::new()),
    );
    push(
        Note::new("demo-save", Family::World, "Monde sauvegardé")
            .body("flowtest")
            .icon("check")
            .quiet(),
    );
    push(
        Note::new(
            "demo-account",
            Family::Account,
            "Serveur du compte injoignable — mode hors ligne",
        )
        .body("Les amis et la boutique sont indisponibles")
        .icon("alert")
        .accent()
        .lasting()
        .act(Act::Retry, String::new()),
    );
    push(
        Note::new("demo-pack", Family::Content, "Pack de ressources installé")
            .body("Amethyst UI")
            .icon("folder")
            .quiet(),
    );
}
