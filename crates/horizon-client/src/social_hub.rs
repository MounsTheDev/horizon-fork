//! Horizon's social hub: the player's friends, the friend requests either way, the player's own
//! identity card and the account it is signed in with.
//!
//! Three tabs, drawn with [`crate::design`] the way the rest of Horizon's menus are:
//!
//! * **Friends**: a search bar, then either the directory results for the pseudo typed there
//!   (a head, the pseudo, and the check that sends a request) or, with the bar empty, the
//!   roster itself (a head, the pseudo, what the friend is doing, and Join when they host a
//!   world).
//! * **Profile**: an identity card — the skin this player wears, the pseudo (editable), the
//!   date of birth kept beside it, the Friend Code and the account.
//! * **Account**: sign in with a pseudo and a password, create an account, or sign out.
//!
//! Two things sit outside the screen: [`tick`], which the title screen calls on every draw to
//! pull presence answers and turn "a friend came online" into a [`Toast`], and
//! [`pending_requests`], the count the main menu badges the Friends button with. The network
//! work (the Supabase directory and the relay) runs on worker threads: the game never waits on
//! either, the hub shows "Recherche…" and picks the answer up on a later draw.

use crate::design;
use crate::hud::{HudAtlas, HudBatch};
use crate::ui::EditBox;
use horizon_account::{Account, Config, Session};
use horizon_friends::presence_client::PresenceClient;
pub use horizon_profile::Profile;
use horizon_roster::{Bond, Roster, RosterError, Status};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The relay a build watches when the player names none (`friendsRelay` in `horizon.txt` or
/// `HORIZON_RELAY` win): the reference relay, when a product ships one, else loopback.
pub const DEFAULT_RELAY: &str = match option_env!("HORIZON_RELAY_DEFAULT") {
    Some(relay) => relay,
    None => "127.0.0.1:7000",
};

/// The file the identity card's own fields live in, beside `profile.json`.
pub const CARD_FILE: &str = "social-card.txt";
/// How long a toast stays up.
const TOAST_FOR: Duration = Duration::from_secs(6);

/// The hub's tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Friends,
    Profile,
    Account,
}

/// Where a directory result stands for this player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FoundState {
    /// The request can go out.
    Addable,
    /// Their request is waiting for this player's answer: the row offers Accept.
    Received,
    /// This player asked already.
    Sent,
    /// Already a friend.
    Friend,
}

/// One row of the directory results, or of the roster.
#[derive(Clone, Debug)]
pub struct Found {
    pub pseudo: String,
    /// The friend's key, hex, as the roster holds it.
    pub key: String,
    pub state: FoundState,
}

/// A player who just came online, shown for a few seconds.
#[derive(Clone, Debug)]
pub struct Toast {
    pub text: String,
    /// An accent-tinted dot on the left (`true`) or a quiet one.
    pub online: bool,
    until: Instant,
}

/// The fields the hub keeps for this game folder; `None` until [`ensure`] ran.
struct Data {
    profile: Option<Profile>,
    roster: Option<Roster>,
    session: Option<Session>,
    /// The date of birth typed into the identity card, as the player wrote it.
    birth: String,
    /// The profile's arms: the mockups' "Slim" rather than "Classique".
    slim: bool,
    /// Which of the skins the client ships the profile wears (0 is the account's own).
    skin: usize,
}

static DATA: Mutex<Option<Data>> = Mutex::new(None);
static DIR: Mutex<Option<PathBuf>> = Mutex::new(None);
static TOASTS: Mutex<Vec<Toast>> = Mutex::new(Vec::new());
static REQUESTS: AtomicUsize = AtomicUsize::new(0);
/// What each friend was doing at the last [`tick`], so only a change makes a toast.
static LAST_ONLINE: Mutex<Option<HashMap<String, bool>>> = Mutex::new(None);

struct Presence {
    client: Option<PresenceClient>,
}
static PRESENCE: OnceLock<Presence> = OnceLock::new();

/// Announce the world this player shares with friends, so their page offers Join; `None` says it
/// closed and the player is back in the menus.
pub fn announce_world(share: Option<(&str, &str)>) {
    // The player hears it too: the world is now open to friends, or private again.
    crate::notify::world_shared(share.is_some());
    let Some(client) = PRESENCE.get().and_then(|p| p.client.as_ref()) else {
        return;
    };
    let shared = share.filter(|(_, code)| !code.is_empty());
    client.set_status(match shared {
        Some((world, code)) => horizon_friends::presence::Presence::InWorld {
            world: if world.is_empty() {
                "Monde".to_owned()
            } else {
                world.to_owned()
            },
            code: Some(code.to_owned()),
        },
        None => horizon_friends::presence::Presence::Online,
    });
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The game folder the hub reads and writes, once the title screen told it.
pub fn remember_dir(dir: &Path) {
    let mut slot = lock(&DIR);
    if slot.is_none() {
        *slot = Some(dir.to_path_buf());
    }
}

/// The folder the hub reads its card, roster and profile from: the game folder.
pub fn game_dir() -> PathBuf {
    lock(&DIR).clone().unwrap_or_else(|| PathBuf::from("."))
}

/// Load the profile, the roster, the session and the card, once per folder.
pub fn ensure(dir: &Path) {
    remember_dir(dir);
    let mut slot = lock(&DATA);
    if slot.is_some() {
        return;
    }
    let card = std::fs::read_to_string(dir.join(CARD_FILE)).unwrap_or_default();
    let key = |name: &str| {
        card.lines().find_map(|line| {
            let (k, v) = line.split_once('=')?;
            (k.trim() == name).then(|| v.trim().to_owned())
        })
    };
    let birth = key("birth").unwrap_or_default();
    let slim = key("model").as_deref() == Some("slim");
    let skin = key("skin").and_then(|n| n.parse().ok()).unwrap_or(0);
    let roster = Roster::load(dir);
    REQUESTS.store(roster.incoming().count(), Ordering::Relaxed);
    let mut profile = Profile::load_or_create(dir).ok();
    let session = Session::load(dir);
    // A signed-in account names the player, on a card written before the account existed too:
    // friends see the pseudo the account server resolves, not the folder's first name.
    if let (Some(profile), Some(session)) = (profile.as_mut(), session.as_ref())
        && profile.name() != session.username
    {
        let _ = profile.set_name(&session.username);
    }
    *slot = Some(Data {
        profile,
        roster: Some(roster),
        session,
        birth,
        slim,
        skin,
    });
    drop(slot);
    start_presence();
    publish_key(dir);
}

/// Publish this folder's profile key under the signed-in account, once per run.
///
/// `public_key_of` is what "add a friend by pseudo" reads, and it answers nothing for an account
/// that never published one — an account created before this build carries no key at all, so the
/// search said nobody held the pseudo. A session already on disk never signs in again, so the
/// publish has to happen beside the read.
pub fn publish_key(dir: &Path) {
    static DONE: AtomicBool = AtomicBool::new(false);
    if DONE.load(Ordering::Relaxed) {
        return;
    }
    let Some(session) = Session::load(dir) else {
        return;
    };
    let key = with_data(|d| d.profile.as_ref().map(|p| hex_key(&p.public_key())));
    let Some(key) = key else {
        return;
    };
    if DONE.swap(true, Ordering::Relaxed) {
        return;
    }
    let dir = dir.to_path_buf();
    let _ = std::thread::Builder::new()
        .name("horizon-key".to_owned())
        .spawn(move || {
            // A fresh token, never a stale one: the publish is a write of our own row.
            let Ok((account, session)) = signed_in(&dir) else {
                return;
            };
            if account
                .public_key_of(&session.access_token, &session.username)
                .ok()
                .flatten()
                .as_deref()
                == Some(key.as_str())
            {
                return;
            }
            let _ = account.update_public_key(&session.access_token, &session.user_id, &key);
        });
}

/// The account signed in while the game was running (the launch gate, or another page): read the
/// session again, so the profile, the friends and the Marketplace know who is playing instead of
/// starting the process as a stranger.
pub fn reload_session(dir: &Path) {
    let session = match Session::load(dir) {
        Some(session) => session,
        None => return,
    };
    remember_dir(dir);
    let mut slot = lock(&DATA);
    let Some(data) = slot.as_mut() else {
        drop(slot);
        // Nothing was read yet: the usual first read takes the session with it.
        ensure(dir);
        return;
    };
    data.session = Some(session.clone());
    // The account names the player: signing in is choosing that identity, and friends look the
    // pseudo up in the account server.
    if let Some(profile) = data.profile.as_mut()
        && profile.name() != session.username
    {
        let _ = profile.set_name(&session.username);
    }
    let roster = data.roster.is_some();
    drop(slot);
    if !roster {
        with_data(|d| d.roster = Some(Roster::load(dir)));
    }
    publish_key(dir);
}

/// How many friend requests wait for an answer.
pub fn waiting_requests() -> usize {
    REQUESTS.load(Ordering::Relaxed)
}

/// This player's own Friend Code (`HC…`), for a friend to type.
pub fn my_friend_code() -> Option<String> {
    with_data(|d| d.profile.as_ref().map(|p| p.friend_code()))
}

/// The roster as another page needs it: the name, the key, the bond and what the player is doing,
/// in the list's own order.
pub fn roster_rows() -> Vec<(String, String, Bond, Status)> {
    with_data(|d| {
        d.roster
            .as_ref()
            .map(|r| {
                r.display_order()
                    .into_iter()
                    .filter_map(|i| {
                        r.entry(i).map(|e| {
                            (
                                e.friend.code_label(),
                                e.friend.key.clone(),
                                e.friend.bond,
                                e.status.clone(),
                            )
                        })
                    })
                    .collect()
            })
            .unwrap_or_default()
    })
}

/// Accept a request from the key, answering over the relay.
pub fn accept_request(key_hex: &str) {
    let Some(bytes) = key_bytes(key_hex) else {
        return;
    };
    if let Some(client) = PRESENCE.get().and_then(|p| p.client.as_ref()) {
        client.send_note(key_hex, "accept");
    }
    with_data(|d| {
        if let Some(roster) = d.roster.as_mut() {
            roster.accept(&bytes);
            let _ = roster.save();
        }
    });
    refresh_watch();
}

/// Refuse a request: the entry leaves the list, and the relay is told nothing the other side
/// would act on.
pub fn refuse_request(key_hex: &str) {
    let Some(bytes) = key_bytes(key_hex) else {
        return;
    };
    with_data(|d| {
        if let Some(roster) = d.roster.as_mut() {
            roster.remove(&bytes);
            let _ = roster.save();
        }
    });
    refresh_watch();
}

/// Add a friend by the key a profile row carries, telling the peer over the relay.
pub fn ask_friend(key_hex: &str, pseudo: &str) -> Result<(), String> {
    let Some(code) = friend_code_of(key_hex) else {
        return Err("Clé de joueur invalide.".to_owned());
    };
    with_data(|d| {
        let own = d
            .profile
            .as_ref()
            .map(Profile::public_key)
            .ok_or_else(|| "Profil local illisible.".to_owned())?;
        let roster = d
            .roster
            .as_mut()
            .ok_or_else(|| "Liste d'amis illisible.".to_owned())?;
        let mut done = roster.add_request(&code, own, now_unix());
        // The pseudo is what the list shows from now on: a code is never a name.
        if let Some(bytes) = key_bytes(key_hex) {
            roster.set_name(&bytes, pseudo);
        }
        if let Err(ref e) = done
            && matches!(e, RosterError::Already(_))
            && let Some(bytes) = key_bytes(key_hex)
        {
            // Already asked, or asked by them: a rename is all that is left to do.
            done = Ok(());
            roster.set_name(&bytes, pseudo);
        }
        done.map(|_| {
            let _ = roster.save();
        })
        .map_err(|e| format!("{e}"))
    })?;
    if let Some(client) = PRESENCE.get().and_then(|p| p.client.as_ref()) {
        client.send_note(key_hex, "request");
    }
    refresh_watch();
    Ok(())
}

/// Drop a friend from the roster: the page's answer to its own "Retirer" button.
pub fn forget_friend(key_hex: &str) {
    let Some(bytes) = key_bytes(key_hex) else {
        return;
    };
    with_data(|d| {
        if let Some(roster) = d.roster.as_mut() {
            roster.remove(&bytes);
            let _ = roster.save();
        }
    });
    refresh_watch();
}

/// Put one note on the wire to a friend, when this copy has a presence connection: a friend
/// request, its answer, or a message from the conversation.
pub fn note_send(key_hex: &str, text: &str) {
    if let Some(client) = PRESENCE.get().and_then(|p| p.client.as_ref()) {
        client.send_note(key_hex, text);
    }
}

/// Ask for a friendship from a pseudo alone, in the background: the page's square button has no
/// key to give, so the account directory is asked first. The answer is the pseudo, or why not.
pub fn ask_pseudo(pseudo: String) -> std::sync::mpsc::Receiver<Result<String, String>> {
    let (tx, rx) = channel();
    let dir = game_dir();
    let _ = std::thread::Builder::new()
        .name("horizon-social-add".to_owned())
        .spawn(move || {
            let answer = match search(&dir, pseudo) {
                Reply::Row(row) => match add_request(&row.key, &row.pseudo) {
                    Reply::Added(name) => Ok(name),
                    Reply::Auth(Err(message)) => Err(message),
                    _ => Err("Réponse inattendue du serveur.".to_owned()),
                },
                Reply::Auth(Err(message)) => Err(message),
                _ => Err("Réponse inattendue du serveur.".to_owned()),
            };
            let _ = tx.send(answer);
        });
    rx
}

/// The signed-in account's name, read from the folder: who this copy is playing as.
pub fn account_name() -> Option<String> {
    Session::load(&game_dir()).map(|session| session.username)
}

fn with_data<T>(f: impl FnOnce(&mut Data) -> T) -> T {
    let mut slot = lock(&DATA);
    f(slot.get_or_insert_with(|| Data {
        profile: None,
        roster: Some(Roster::load(&game_dir())),
        session: None,
        birth: String::new(),
        slim: false,
        skin: 0,
    }))
}

/// The friend count and the requests waiting, for the profile card.
pub fn counts() -> (usize, usize) {
    with_data(|d| {
        let friends = d
            .roster
            .as_ref()
            .map(|r| r.friends().filter(|e| e.friend.bond == Bond::Friends).count())
            .unwrap_or(0);
        let requests = d
            .roster
            .as_ref()
            .map(|r| r.incoming().count())
            .unwrap_or(0);
        (friends, requests)
    })
}

/// How many friend requests wait for an answer; the main menu badges Friends with it.
pub fn pending_requests() -> usize {
    REQUESTS.load(Ordering::Relaxed)
}

/// How many friends are online or in a world, for the main menu's Friends row.
pub fn friends_online() -> usize {
    with_data(|d| {
        d.roster
            .as_ref()
            .map(|r| {
                r.friends()
                    .filter(|e| matches!(e.status, Status::Online | Status::InWorld { .. }))
                    .count()
            })
            .unwrap_or(0)
    })
}

/// The toasts still showing.
pub fn toasts() -> Vec<Toast> {
    let now = Instant::now();
    lock(&TOASTS).retain(|t| t.until > now);
    lock(&TOASTS).clone()
}

fn push_toast(text: String, online: bool) {
    let mut list = lock(&TOASTS);
    if list.iter().any(|t| t.text == text) {
        return;
    }
    list.push(Toast {
        text,
        online,
        until: Instant::now() + TOAST_FOR,
    });
    if list.len() > 4 {
        list.remove(0);
    }
}

// ---------------------------------------------------------------- the relay

/// The relay to reach: `HORIZON_RELAY`, `friendsRelay` in `horizon.txt`, else the default.
fn relay(dir: &Path) -> String {
    if let Ok(relay) = std::env::var("HORIZON_RELAY") {
        if !relay.trim().is_empty() {
            return relay;
        }
    }
    if let Ok(text) = std::fs::read_to_string(dir.join("horizon.txt")) {
        for line in text.lines() {
            if let Some((k, v)) = line.split_once('=')
                && k.trim() == "friendsRelay"
                && !v.trim().is_empty()
            {
                return v.trim().to_owned();
            }
        }
    }
    DEFAULT_RELAY.to_owned()
}

/// Open the presence connection once, and anyone the roster already holds gets watched.
fn start_presence() {
    let dir = game_dir();
    // The seed, not a signature: the relay is told what the player is doing now, and every
    // announcement is signed for that status — a single signature would go stale the moment a
    // world is shared, and the relay would refuse the connection.
    let (key, seed, name) = with_data(|d| {
        let profile = d.profile.as_ref()?;
        Some((
            profile.public_key(),
            profile.signing_key().to_bytes(),
            profile.name().to_owned(),
        ))
    })
    .unwrap_or(([0u8; 32], [0u8; 32], String::new()));
    let watching = watched_keys();
    let client = PresenceClient::start(
        &relay(&dir),
        key,
        seed,
        name,
        horizon_friends::presence::Presence::Online,
        watching,
    )
    .ok();
    let _ = PRESENCE.set(Presence { client });
}

/// The keys of everyone on the roster, hex, as the relay wants them.
fn watched_keys() -> Vec<String> {
    with_data(|d| {
        d.roster
            .as_ref()
            .map(|r| r.friends().map(|e| e.friend.key.clone()).collect())
            .unwrap_or_default()
    })
}

/// Ask the relay about these friends again after the roster changed.
fn refresh_watch() {
    let watched = watched_keys();
    if let Some(client) = PRESENCE.get().and_then(|p| p.client.as_ref()) {
        client.watch(watched);
    }
}

/// Pull the relay's answers into the roster, and announce whoever just came online.
///
/// The title screen calls this on each draw of the main menu, so a friend who opens a world
/// shows up as a toast without the player opening the hub first.
/// A note from the relay, applied to the roster: a request arrives as a friend waiting to be
/// accepted, and an answer turns this side's own request into a friendship.
fn take_note(note: &horizon_friends::wire::NoteEntry) {
    // A message, or a piece of a file, goes straight to its conversation: the roster has
    // nothing to do with it.
    if note.text.starts_with("msg:") || note.text.starts_with("file:") {
        crate::social_chat::receive_note(&game_dir(), &note.from, &note.text);
        return;
    }
    let Some(bytes) = key_bytes(&note.from) else {
        return;
    };
    let now = now_unix();
    let mut changed = false;
    let mut accepted = false;
    let mut name = note.name.clone();
    with_data(|d| {
        let Some(roster) = d.roster.as_mut() else {
            return;
        };
        match note.text.as_str() {
            "request" => changed = roster.note_incoming(&bytes, &note.name, now),
            "accept" => {
                // The friend agreed: this side's request becomes a friendship.
                if roster
                    .friends()
                    .any(|e| e.friend.key == note.from && e.friend.bond == Bond::Sent)
                {
                    changed = roster.accept(&bytes);
                    accepted = changed;
                }
            }
            _ => {}
        }
        if changed {
            let _ = roster.save();
        }
        if let Some(entry) = roster.friends().find(|e| e.friend.key == note.from) {
            name = entry.friend.name.clone();
        }
    });
    if accepted {
        push_toast(format!("{name} a accepté ta demande"), true);
    } else if changed && note.text == "request" {
        push_toast(format!("{name} veut t'ajouter"), true);
    }
    if changed {
        refresh_watch();
        with_data(|d| {
            if let Some(roster) = d.roster.as_ref() {
                REQUESTS.store(roster.incoming().count(), Ordering::Relaxed);
            }
        });
    }
}

pub fn tick() {
    let Some(client) = PRESENCE.get().and_then(|p| p.client.as_ref()) else {
        return;
    };
    // The notes other players left on the relay: a friend request, or its answer.
    for note in client.take_notes() {
        take_note(&note);
    }
    let snapshot = client.snapshot();
    let mut seen = Vec::new();
    let mut came_online = Vec::new();
    with_data(|d| {
        let names: HashMap<String, String> = d
            .roster
            .as_ref()
            .map(|r| {
                r.friends()
                    .map(|e| (e.friend.key.clone(), e.friend.name.clone()))
                    .collect()
            })
            .unwrap_or_default();
        let Some(roster) = d.roster.as_mut() else {
            return;
        };
        for (hex, presence) in &snapshot {
            let Some(bytes) = horizon_friends::presence::key_bytes(hex) else {
                continue;
            };
            let (status, online) = match &presence.status {
                horizon_friends::presence::Presence::Online => (Status::Online, true),
                horizon_friends::presence::Presence::InWorld { world, code } => (
                    Status::InWorld {
                        world: world.clone(),
                        code: code.clone(),
                    },
                    true,
                ),
            };
            // The relay knows the pseudo this player goes by: a request made from a bare code
            // gets its name from it, so the list never shows a code.
            if roster.set_name(&bytes, &presence.name) {
                let _ = roster.save();
            }
            roster.set_status(&bytes, status);
            seen.push(bytes.to_vec());
            came_online.push((hex.clone(), online, presence.status.clone()));
        }
        let watching: Vec<String> = roster.friends().map(|e| e.friend.key.clone()).collect();
        for key in &watching {
            if let Some(bytes) = horizon_friends::presence::key_bytes(key)
                && !seen.iter().any(|s| s.as_slice() == bytes)
            {
                roster.set_status(&bytes, Status::Offline);
            }
        }
        let incoming = roster.incoming().count();
        REQUESTS.store(incoming, Ordering::Relaxed);
        // Anyone who was offline or unknown and is not any more gets a toast.
        let mut last = lock(&LAST_ONLINE);
        let previous = last.get_or_insert_with(HashMap::new);
        for (hex, online, status) in &came_online {
            let before = previous.get(hex).copied().unwrap_or(false);
            if *online && !before {
                let name = names.get(hex).cloned().unwrap_or_else(|| "?".to_owned());
                let text = match status {
                    horizon_friends::presence::Presence::InWorld { world, .. } => {
                        format!("{name} · {world}")
                    }
                    _ => name,
                };
                push_toast(text, true);
            }
            previous.insert(hex.clone(), *online);
        }
    });
}

// ---------------------------------------------------------------- the account

/// A signed-in session with a fresh token, or the reason there is none.
fn signed_in(dir: &Path) -> Result<(Account, Session), String> {
    let config = Config::load(dir).map_err(|e| format!("{e}"))?;
    let account = Account::new(config);
    let session = Session::load(dir).ok_or_else(|| "Connecte-toi d'abord.".to_owned())?;
    if !session.is_expired() {
        return Ok((account, session));
    }
    match account.refresh(&session.refresh_token, &session.username) {
        Ok(fresh) => {
            let _ = fresh.save(dir);
            with_data(|d| d.session = Some(fresh.clone()));
            Ok((account, fresh))
        }
        Err(e) => Err(format!("{e}")),
    }
}

/// What a worker thread answers.
enum Reply {
    Row(Found),
    Auth(Result<String, String>),
    Added(String),
}

/// A hex Ed25519 key as its bytes.
fn key_bytes(hex: &str) -> Option<[u8; 32]> {
    horizon_friends::presence::key_bytes(hex)
}

/// The Friend Code for a hex key from the directory.
fn friend_code_of(hex: &str) -> Option<String> {
    key_bytes(hex).map(|bytes| horizon_profile::friend_code(&bytes))
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
impl std::fmt::Debug for Reply {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Reply")
    }
}

/// One worker thread per request: look a pseudo up, sign in, sign up, or send a request.
fn spawn(job: impl FnOnce() -> Reply + Send + 'static) -> Receiver<Reply> {
    let (tx, rx) = channel();
    std::thread::Builder::new()
        .name("horizon-social".to_owned())
        .spawn(move || {
            let _ = tx.send(job());
        })
        .ok();
    rx
}

/// Look a pseudo up in the account directory and answer with a row the hub can draw.
fn search(dir: &Path, pseudo: String) -> Reply {
    let (account, session) = match signed_in(dir) {
        Ok(pair) => pair,
        Err(message) => return Reply::Auth(Err(message)),
    };
    match account.public_key_of(&session.access_token, &pseudo) {
        Ok(Some(hex)) => {
            let state = with_data(|d| {
                let Some(roster) = d.roster.as_ref() else {
                    return FoundState::Addable;
                };
                match roster.friends().find(|e| e.friend.key == hex) {
                    Some(entry) if entry.friend.bond == Bond::Friends => FoundState::Friend,
                    Some(entry) if entry.friend.bond == Bond::Received => FoundState::Received,
                    Some(_) => FoundState::Sent,
                    None => FoundState::Addable,
                }
            });
            Reply::Row(Found {
                pseudo,
                key: hex,
                state,
            })
        }
        Ok(None) => Reply::Auth(Err(format!("Aucun joueur nommé « {pseudo} »."))),
        Err(e) => Reply::Auth(Err(format!("{e}"))),
    }
}

/// Send a friend request to the key a directory row carries.
fn add_request(key_hex: &str, pseudo: &str) -> Reply {
    let Some(code) = friend_code_of(key_hex) else {
        return Reply::Auth(Err("Clé de joueur invalide.".to_owned()));
    };
    let result = with_data(|d| {
        let own = d.profile.as_ref().map(|p| p.public_key());
        let Some(own) = own else {
            return Err("Profil local illisible.".to_owned());
        };
        let Some(roster) = d.roster.as_mut() else {
            return Err("Liste d'amis illisible.".to_owned());
        };
        roster
            .add_request(&code, own, now_unix())
            .map(|_| {
                let _ = roster.save();
            })
            .map_err(|e| format!("{e}"))
    });
    match result {
        Ok(()) => {
            // The peer is told over the relay; without this the request never left this folder.
            if let Some(client) = PRESENCE.get().and_then(|p| p.client.as_ref()) {
                client.send_note(key_hex, "request");
            }
            refresh_watch();
            Reply::Added(pseudo.to_owned())
        }
        Err(message) => Reply::Auth(Err(message)),
    }
}

// ---------------------------------------------------------------- the screen

/// What the hub asks the title screen to do after a click or a key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    None,
    /// Close the hub.
    Close,
    /// Join this `friend:` address (the friend hosts a world).
    Connect(String),
    /// Put this text on the clipboard.
    Copy(String),
    /// Open the Marketplace on its Skins tab: the gallery of `custom_skins/`, and the store.
    Skins,
}

/// Which field takes the typing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Focus {
    None,
    Search,
    Pseudo,
    Password,
    Email,
}

/// The social hub's screen: its tab, its fields, its rows and the worker it waits on.
pub struct Hub {
    dir: PathBuf,
    /// The open tab.
    pub tab: Tab,
    focus: Focus,
    search: EditBox,
    pseudo: EditBox,
    password: EditBox,
    email: EditBox,
    /// The directory's answer, when there is one.
    results: Vec<Found>,
    /// Whether the search changed a row's state since it came back.
    feedback: String,
    good: bool,
    busy: bool,
    /// Whether the account form creates an account instead of signing in.
    signup: bool,
    worker: Option<Receiver<Reply>>,
    /// The profile's model: the mockups' "Slim" arms rather than "Classique".
    model_slim: bool,
    /// Which of the skins the client ships the profile wears (0 is the account's own).
    skin_pick: usize,
    /// The skin picker, while it is open: every skin this player owns.
    skins: Option<SkinPicker>,
    /// The file picker, while it is open: a skin to import from this computer.
    importer: Option<crate::file_picker::Picker>,
}

/// The skins this player owns, in `custom_skins/`, and where its grid is scrolled to.
pub struct SkinPicker {
    files: Vec<String>,
    scroll: f32,
}

impl Hub {
    /// A hub on `dir`, on the tab asked for.
    pub fn open(dir: &Path, tab: Tab) -> Hub {
        ensure(dir);
        let (slim, skin) = with_data(|d| (d.slim, d.skin));
        tick();
        let mut search = EditBox::new(0.0, 0.0, 100.0, 20.0);
        search.edit.max_length = 32;
        // The bar's own rounded well is drawn beside it (`draw_friends`), so the box adds no
        // second frame: its text sits where the placeholder would.
        search.bordered = false;
        let mut pseudo_box = EditBox::new(0.0, 0.0, 100.0, 20.0);
        pseudo_box.edit.max_length = horizon_profile::MAX_NAME;
        let mut password_box = EditBox::new(0.0, 0.0, 100.0, 20.0);
        password_box.edit.max_length = 64;
        let mut email_box = EditBox::new(0.0, 0.0, 100.0, 20.0);
        email_box.edit.max_length = 96;
        Hub {
            dir: dir.to_path_buf(),
            tab,
            focus: Focus::None,
            search,
            pseudo: pseudo_box,
            password: password_box,
            email: email_box,
            results: Vec::new(),
            feedback: String::new(),
            good: false,
            busy: false,
            signup: false,
            worker: None,
            model_slim: slim,
            skin_pick: skin,
            skins: None,
            importer: None,
        }
    }

    /// Enter, Space or Escape while the hub is up: Enter submits the search or the account form.
    pub fn key(&mut self, key: winit::keyboard::KeyCode, (w, _h): (f32, f32)) -> Ask {
        use winit::keyboard::KeyCode;
        if let Some(picker) = self.importer.as_mut() {
            match picker.key(key) {
                crate::file_picker::Answer::Pending => return Ask::None,
                crate::file_picker::Answer::Cancel => {
                    self.importer = None;
                    return Ask::None;
                }
                crate::file_picker::Answer::Chosen(path) => {
                    self.importer = None;
                    self.import_skin(&path);
                    return Ask::None;
                }
            }
        }
        match key {
            KeyCode::Enter | KeyCode::NumpadEnter => {
                match (self.tab, self.focus) {
                    (Tab::Friends, _) if !self.search.edit.value.trim().is_empty() => self.search_now(),
                    (Tab::Account, _) => self.submit_account(),
                    _ => {}
                }
                Ask::None
            }
            KeyCode::Escape => {
                if self.skins.take().is_some() {
                    return Ask::None;
                }
                // A box keeps Escape first: it drops the focus, the second press leaves.
                if self.focus != Focus::None {
                    self.focus = Focus::None;
                    return Ask::None;
                }
                Ask::Close
            }
            _ => {
                let _ = w;
                Ask::None
            }
        }
    }

    /// Whether a field is focused, so the title screen keeps the keyboard for it.
    pub fn has_fields(&self) -> bool {
        true
    }

    /// Whether any field takes the typing.
    pub fn has_focus(&self) -> bool {
        self.focus != Focus::None || self.importer.is_some()
    }

    fn field(&mut self, focus: Focus) -> Option<&mut EditBox> {
        match focus {
            Focus::None => None,
            Focus::Search => Some(&mut self.search),
            Focus::Pseudo => Some(&mut self.pseudo),
            Focus::Password => Some(&mut self.password),
            Focus::Email => Some(&mut self.email),
        }
    }

    /// EditBox.insertText at the caret.
    pub fn type_text(&mut self, text: &str) {
        if let Some(field) = self.field(self.focus) {
            field.insert_text(text);
        }
    }

    /// DeleteWord: Backspace in the focused field.
    pub fn backspace(&mut self) {
        if let Some(field) = self.field(self.focus) {
            field.key(winit::keyboard::KeyCode::Backspace, false, false);
        }
    }

    /// EditBox.keyPressed in the focused field; false when the key is the screen's.
    pub fn field_key(&mut self, key: winit::keyboard::KeyCode, ctrl: bool, shift: bool) -> bool {
        if let Some(field) = self.field(self.focus) {
            return field.key(key, ctrl, shift);
        }
        false
    }

    /// Ctrl+A/C/V/X in the focused field.
    pub fn shortcut(&mut self, shortcut: crate::clipboard::EditShortcut, board: &mut dyn crate::clipboard::Clipboard) {
        if let Some(field) = self.field(self.focus) {
            field.shortcut(shortcut, board);
        }
    }

    /// The box the pointer presses put the caret under, for `press_field`.
    pub fn focused_rect(&self, (w, _h): (f32, f32)) -> Option<[f32; 4]> {
        let field = self.field_rect(self.focus, w)?;
        Some(field)
    }

    /// Where a field sits on screen.
    fn field_rect(&self, focus: Focus, w: f32) -> Option<[f32; 4]> {
        match (self.tab, focus) {
            (Tab::Friends, Focus::Search) => Some([16.0, 76.0, w - 32.0, 24.0]),
            (Tab::Account, Focus::Pseudo) => Some([(w / 2.0).floor() - 110.0, 130.0, 220.0, 22.0]),
            (Tab::Account, Focus::Password) => Some([(w / 2.0).floor() - 110.0, 168.0, 220.0, 22.0]),
            (Tab::Account, Focus::Email) => Some([(w / 2.0).floor() - 110.0, 206.0, 220.0, 22.0]),
            _ => None,
        }
    }

    /// Pick up whatever the worker answered. Called on each draw.
    fn poll(&mut self) {
        let Some(rx) = &self.worker else {
            return;
        };
        match rx.try_recv() {
            Ok(Reply::Row(row)) => {
                self.busy = false;
                self.worker = None;
                self.feedback.clear();
                self.results = vec![row];
            }
            Ok(Reply::Added(pseudo)) => {
                self.busy = false;
                self.worker = None;
                self.good = true;
                self.feedback = format!("Demande envoyée à {pseudo}.");
                for row in &mut self.results {
                    if row.pseudo == pseudo {
                        row.state = FoundState::Sent;
                    }
                }
            }
            Ok(Reply::Auth(Ok(message))) => {
                self.busy = false;
                self.worker = None;
                self.good = true;
                self.feedback = message;
            }
            Ok(Reply::Auth(Err(message))) => {
                self.busy = false;
                self.worker = None;
                self.good = false;
                self.feedback = message;
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                self.busy = false;
                self.worker = None;
            }
        }
    }

    /// Run the directory search for what the bar holds.
    fn search_now(&mut self) {
        let pseudo = self.search.edit.value.trim().to_owned();
        if pseudo.is_empty() || self.busy {
            return;
        }
        self.busy = true;
        self.feedback = "Recherche…".to_owned();
        let dir = self.dir.clone();
        self.worker = Some(spawn(move || search(&dir, pseudo)));
    }

    /// Sign in or create the account the fields hold.
    fn submit_account(&mut self) {
        if self.busy {
            return;
        }
        let pseudo = self.pseudo.edit.value.trim().to_owned();
        let password = self.password.edit.value.clone();
        let email = self.email.edit.value.trim().to_owned();
        if pseudo.is_empty() || password.is_empty() || (self.tab == Tab::Account && self.signup() && email.is_empty()) {
            self.good = false;
            self.feedback = "Remplis tous les champs.".to_owned();
            return;
        }
        self.busy = true;
        self.feedback = "Connexion…".to_owned();
        let dir = self.dir.clone();
        let signup = self.signup();
        self.worker = Some(spawn(move || {
            match Config::load(&dir) {
                Ok(config) => {
                    let account = Account::new(config);
                    let key = with_data(|d| d.profile.as_ref().map(|p| hex_key(&p.public_key())))
                        .unwrap_or_default();
                    let result = if signup {
                        account.sign_up(&email, &pseudo, &password, &key)
                    } else {
                        account.sign_in(&pseudo, &password)
                    };
                    match result {
                        Ok(session) => {
                            let _ = session.save(&dir);
                            with_data(|d| {
                                d.session = Some(session.clone());
                                if let Some(profile) = d.profile.as_mut() {
                                    let _ = profile.set_name(&pseudo);
                                }
                            });
                            if let Ok(config) = Config::load(&dir) {
                                let account = Account::new(config);
                                let _ =
                                    account.update_public_key(&session.access_token, &session.user_id, &key);
                            }
                            Reply::Auth(Ok(if signup {
                                format!("Compte créé : {pseudo}")
                            } else {
                                format!("Connecté : {pseudo}")
                            }))
                        }
                        Err(e) => Reply::Auth(Err(format!("{e}"))),
                    }
                }
                Err(e) => Reply::Auth(Err(format!("{e}"))),
            }
        }));
    }

    /// Whether the account form is the create-account one.
    fn signup(&self) -> bool {
        self.signup
    }

    /// Save the profile card's appearance: the arms and the skin, with the date of birth beside
    /// them. The identity itself is read-only on this page, as the mockup locks it.
    fn save_card(&mut self) {
        with_data(|d| {
            d.slim = self.model_slim;
            d.skin = self.skin_pick;
            let card = format!(
                "birth={}\nmodel={}\nskin={}\n",
                d.birth,
                if d.slim { "slim" } else { "classic" },
                d.skin
            );
            let _ = std::fs::write(self.dir.join(CARD_FILE), card);
        });
        self.good = true;
        self.feedback = "Profil enregistré.".to_owned();
    }

    /// The account's own line: signed in as whom, or not at all.
    pub fn signed_in_as(&self) -> Option<String> {
        with_data(|d| d.session.as_ref().map(|s| s.username.clone()))
    }
}

/// The file in the game folder that keeps the address the account was made with, and the ones
/// signed in since. `horizon-account` never returns it: the account server keeps it private.
const EMAIL_FILE: &str = "account-email.txt";

/// The e-mail of the account: what the gate typed at sign-up or sign-in, kept locally.
pub fn account_email() -> Option<String> {
    let text = std::fs::read_to_string(game_dir().join(EMAIL_FILE)).ok()?;
    let email = text.trim().to_owned();
    (!email.is_empty()).then_some(email)
}

/// Keep the address a sign-up or a sign-in used, so the profile can show it.
pub fn save_email(email: &str) {
    let email = email.trim();
    if email.is_empty() {
        return;
    }
    let _ = std::fs::write(game_dir().join(EMAIL_FILE), format!("{email}\n"));
}

/// The date of birth typed at account creation, kept on the card beside the skin.
pub fn save_birth(birth: &str) {
    let birth = birth.trim();
    if birth.is_empty() {
        return;
    }
    let dir = game_dir();
    let card = std::fs::read_to_string(dir.join(CARD_FILE)).unwrap_or_default();
    let mut lines: Vec<String> = card
        .lines()
        .filter(|line| !line.trim_start().starts_with("birth="))
        .map(str::to_owned)
        .collect();
    lines.push(format!("birth={birth}"));
    let _ = std::fs::write(dir.join(CARD_FILE), lines.join("\n") + "\n");
    with_data(|d| birth.clone_into(&mut d.birth));
}

/// The hex form of a key, as the account directory stores it.
pub fn hex_key(key: &[u8; 32]) -> String {
    key.iter().map(|b| format!("{b:02x}")).collect()
}

// ---------------------------------------------------------------- drawing

fn tr(key: &str, fallback: &str) -> String {
    crate::lang::get_or(key, fallback)
}

fn inside((x, y): (f32, f32), [rx, ry, rw, rh]: [f32; 4]) -> bool {
    x >= rx && x < rx + rw && y >= ry && y < ry + rh
}

/// A player's face, cropped from the skin the atlas holds: the 8×8 head at (8, 8) of 64×64.
fn face(batch: &mut HudBatch, atlas: &HudAtlas, skin: &str, x: f32, y: f32, size: f32) {
    let Some(mut r) = atlas.sprite_or_missing(skin) else {
        design::rounded(batch, atlas, [x, y, size, size], size / 4.0, design::tone(design::EDGE, 255));
        return;
    };
    let (du, dv) = (r.u1 - r.u0, r.v1 - r.v0);
    r.u0 += du * (8.0 / 64.0);
    r.u1 = r.u0 + du * (8.0 / 64.0);
    r.v0 += dv * (8.0 / 64.0);
    r.v1 = r.v0 + dv * (8.0 / 64.0);
    batch.rect_uv(x, y, size, size, r, u32::MAX);
}

/// The default skin for a hex key, which is what a player without a skin of their own wears.
fn skin_of(key_hex: &str) -> String {
    let uuid = key_bytes(key_hex)
        .map(|bytes| {
            let mut first = [0u8; 16];
            first.copy_from_slice(&bytes[..16]);
            u128::from_be_bytes(first)
        })
        .unwrap_or(0);
    crate::tab_list::default_skin(uuid).to_owned()
}

/// This player's uuid, when the hub knows a profile: what the Marketplace's skins are worn by.
pub fn local_uuid() -> Option<u128> {
    with_data(|d| d.profile.as_ref().and_then(|p| p.uuid_u128()))
}

/// The player's own skin: the one worn in game, else the default for their key.
fn own_skin() -> String {
    if let Some(sprite) = crate::worn_skin::worn_sprite() {
        // Its slot is patched at draw time, so the preview is the skin the world shows.
        return sprite;
    }
    skin_of(&with_data(|d| {
        d.profile
            .as_ref()
            .map(|p| hex_key(&p.public_key()))
            .unwrap_or_default()
    }))
}

/// The hub's content column: centred and narrow, as the mockups' `max-w-2xl` page.
#[derive(Clone, Copy)]
struct Column {
    x: f32,
    w: f32,
}

fn column(w: f32) -> Column {
    let cw = (w - 28.0).min(358.0);
    Column {
        x: ((w - cw) / 2.0).floor(),
        w: cw,
    }
}

/// Take the layout file's place for `id` when it has one: every rectangle below can be dragged in
/// the live layout editor (F2) and saved with Ctrl+S, no rebuild.
fn slot(id: &str, r: [f32; 4]) -> [f32; 4] {
    crate::ui_layout::rect(id, r)
}

/// The way out, top right of every page of the hub.
fn close_rect(col: Column) -> [f32; 4] {
    slot("social.close", [col.x + col.w - 24.0, 10.0, 24.0, 18.0])
}

/// The account chip, top left of the friends page.
fn account_chip(col: Column) -> [f32; 4] {
    slot("social.chip.account", [col.x, 10.0, 80.0, 18.0])
}

/// The centred search bar of the friends page (the mockup's `max-w-md`).
fn search_rect(col: Column) -> [f32; 4] {
    let sw = (col.w - 30.0).min(290.0);
    slot(
        "social.friends.search",
        [col.x + (col.w - sw) / 2.0, 44.0, sw, 22.0],
    )
}

/// The little clear button inside the search bar.
fn clear_rect(bar: [f32; 4]) -> [f32; 4] {
    [bar[0] + bar[2] - 22.0, bar[1] + 4.0, 14.0, 14.0]
}

/// Where the search results or the roster start, and the pitch of their rows.
fn rows_top(col: Column) -> f32 {
    search_rect(col)[1] + search_rect(col)[3] + 40.0
}

const ROW_H: f32 = 40.0;
const ROW_GAP: f32 = 8.0;

/// The list panel: every row is inside it.
fn list_rect(col: Column, h: f32) -> [f32; 4] {
    let top = rows_top(col) - 8.0;
    slot("social.friends.list", [col.x, top, col.w, h - 10.0 - top])
}

/// The two cards of the profile page: the skin on the left, the facts on the right.
fn skin_card(col: Column, h: f32) -> [f32; 4] {
    let lw = (col.w * 0.38).floor().max(112.0);
    slot("social.profile.skin_card", [col.x, 52.0, lw, h - 64.0])
}

fn info_card(col: Column, h: f32) -> [f32; 4] {
    let lw = (col.w * 0.38).floor().max(112.0);
    slot(
        "social.profile.info_card",
        [col.x + lw + 12.0, 52.0, col.w - lw - 12.0, h - 64.0],
    )
}

/// The account page's card.
fn account_card(col: Column, h: f32) -> [f32; 4] {
    slot("social.account.card", [col.x, 48.0, col.w, h - 60.0])
}

/// Where the account tab's controls sit, from its card, so draw and press agree.
struct AccountForm {
    email: Option<[f32; 4]>,
    pseudo: [f32; 4],
    password: [f32; 4],
    submit: [f32; 4],
    toggle: [f32; 4],
    sign_out: [f32; 4],
}

fn account_form(card: [f32; 4], signup: bool) -> AccountForm {
    let cx = card[0] + card[2] / 2.0;
    let mut y = card[1] + 52.0;
    let email = if signup {
        let r = slot("social.account.email", [cx - 100.0, y + 12.0, 200.0, 22.0]);
        y += 36.0;
        Some(r)
    } else {
        None
    };
    let pseudo = slot("social.account.pseudo", [cx - 100.0, y + 12.0, 200.0, 22.0]);
    y += 36.0;
    let password = slot("social.account.password", [cx - 100.0, y + 12.0, 200.0, 22.0]);
    y += 42.0;
    AccountForm {
        email,
        pseudo,
        password,
        submit: slot("social.account.submit", [cx - 80.0, y, 160.0, 22.0]),
        toggle: slot("social.account.toggle", [cx - 90.0, y + 28.0, 180.0, 18.0]),
        sign_out: slot(
            "social.account.sign_out",
            [cx - 60.0, card[1] + 92.0, 120.0, 20.0],
        ),
    }
}

/// One texel region of a 64 x 64 skin, drawn into `at`.
fn skin_part(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    skin: &str,
    at: [f32; 4],
    tex: [f32; 4],
) {
    let Some(mut r) = atlas.sprite_or_missing(skin) else {
        return;
    };
    let (du, dv) = (r.u1 - r.u0, r.v1 - r.v0);
    r.u0 += du * (tex[0] / 64.0);
    r.u1 = r.u0 + du * (tex[2] / 64.0);
    r.v0 += dv * (tex[1] / 64.0);
    r.v1 = r.v0 + dv * (tex[3] / 64.0);
    batch.rect_uv(at[0], at[1], at[2], at[3], r, u32::MAX);
}

/// The whole player, seen from the front, `width` wide (a 16 x 32 figure).
/// The front view of a 64x64 skin sprite: head, body, arms and legs, at `width` pixels wide.
/// Used by the profile's preview, the skin picker and the store's cards.
pub fn body_from_sprite(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    skin: &str,
    x: f32,
    y: f32,
    width: f32,
    slim: bool,
) {
    body(batch, atlas, skin, x, y, width, if slim { 3.0 } else { 4.0 });
}

fn body(batch: &mut HudBatch, atlas: &HudAtlas, skin: &str, x: f32, y: f32, width: f32, arms: f32) {
    let u = width / 16.0;
    let at = |px: f32, py: f32, pw: f32, ph: f32| [x + px * u, y + py * u, pw * u, ph * u];
    skin_part(batch, atlas, skin, at(4.0, 0.0, 8.0, 8.0), [8.0, 8.0, 8.0, 8.0]);
    skin_part(batch, atlas, skin, at(4.0, 8.0, 8.0, 12.0), [20.0, 20.0, 8.0, 12.0]);
    skin_part(batch, atlas, skin, at(4.0 - arms, 8.0, arms, 12.0), [44.0, 20.0, 4.0, 12.0]);
    skin_part(batch, atlas, skin, at(12.0, 8.0, arms, 12.0), [36.0, 52.0, 4.0, 12.0]);
    skin_part(batch, atlas, skin, at(4.0, 20.0, 4.0, 12.0), [4.0, 20.0, 4.0, 12.0]);
    skin_part(batch, atlas, skin, at(8.0, 20.0, 4.0, 12.0), [20.0, 52.0, 4.0, 12.0]);
}



// ---------------------------------------------------------------- the skin picker

/// The columns of the picker's grid, and the height of a tile with its gap under it.
const SKIN_COLS: usize = 4;
const SKIN_STEP: f32 = 76.0;
const SKIN_GRID_H: f32 = 160.0;

/// The PNGs of `custom_skins/`, by name: the store downloads them here and the picker lists them.
fn skin_files() -> Vec<String> {
    let dir = game_dir().join(crate::marketplace::CUSTOM_SKINS);
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<String> = entries
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            let name = path.file_name()?.to_str()?.to_owned();
            let png = path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("png"));
            png.then_some(name)
        })
        .collect();
    files.sort();
    files
}

/// Copy a dropped picture into `custom_skins/` as a skin: a PNG, 64x64 or the 64x32 a few skins
/// still ship, which the atlas patch resamples anyway.
/// Bring one image into `custom_skins/`, as a skin the client can wear.
///
/// A skin is 64x64, or 64x32 for the old layout; anything else square is resampled down, so a
/// big export from a skin editor still works. The answer says why a refused file was refused:
/// a drop that does nothing is the worst possible answer.
fn skin_import(path: &std::path::Path) -> Result<String, String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp") {
        return Err(format!(
            "« {} » n'est pas une image : il faut un .png (64x64).",
            path.file_name().and_then(|n| n.to_str()).unwrap_or("?")
        ));
    }
    let (width, height, pixels) = crate::hud::decode(path)
        .map_err(|e| format!("Image illisible : {e}"))?;
    if width == 0 || height == 0 {
        return Err("Image vide.".to_owned());
    }
    let dir = game_dir().join(crate::marketplace::CUSTOM_SKINS);
    std::fs::create_dir_all(&dir).map_err(|e| format!("Dossier impossible : {e}"))?;
    let stem = path
        .file_stem()
        .and_then(|n| n.to_str())
        .unwrap_or("skin")
        .to_owned();
    // The name always ends in .png, and a taken name is numbered instead of overwritten.
    let mut name = format!("{stem}.png");
    let mut count = 2;
    while dir.join(&name).exists() {
        name = format!("{stem} ({count}).png");
        count += 1;
    }
    if (width, height) == (64, 64) || (width, height) == (64, 32) {
        std::fs::copy(path, dir.join(&name)).map_err(|e| format!("Copie impossible : {e}"))?;
    } else {
        // Any other size: squared and shrunk to the 64x64 a skin is.
        let squared = crate::worn_skin::resample_64(width, height, &pixels);
        write_png(&dir.join(&name), 64, 64, &squared)
            .map_err(|e| format!("Écriture impossible : {e}"))?;
    }
    Ok(name)
}

/// Write 64x64 RGBA as a PNG, so a resampled skin is a normal skin file.
fn write_png(path: &std::path::Path, width: u32, height: u32, rgba: &[u8]) -> Result<(), String> {
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let writer = std::io::BufWriter::new(file);
    let mut encoder = png::Encoder::new(writer, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(rgba).map_err(|e| e.to_string())?;
    Ok(())
}

/// The picker's panel: centred, most of the screen, whatever the GUI scale.
fn skin_panel(w: f32, h: f32) -> [f32; 4] {
    let pw = (w * 0.72).clamp(220.0, 460.0);
    let ph = (h * 0.74).clamp(160.0, 360.0);
    [(w - pw) / 2.0, (h - ph) / 2.0, pw, ph]
}

fn skin_close(panel: [f32; 4]) -> [f32; 4] {
    [panel[0] + panel[2] - 24.0, panel[1] + 8.0, 16.0, 16.0]
}

fn skin_default_tile(panel: [f32; 4]) -> [f32; 4] {
    [panel[0] + 14.0, panel[1] + 40.0, 64.0, 76.0]
}

/// The grid's box under the panel's header.
fn skin_grid(panel: [f32; 4]) -> [f32; 4] {
    [
        panel[0] + 14.0 + 72.0,
        panel[1] + 40.0,
        panel[2] - 28.0 - 72.0,
        SKIN_GRID_H,
    ]
}

/// The tile of every file, in rows of [`SKIN_COLS`], scrolled.
fn skin_tiles(panel: [f32; 4], scroll: f32, count: usize) -> Vec<[f32; 4]> {
    let grid = skin_grid(panel);
    let gap = 6.0;
    let width = ((grid[2] - gap * (SKIN_COLS as f32 - 1.0)) / SKIN_COLS as f32).max(48.0);
    (0..count)
        .map(|i| {
            let row = i / SKIN_COLS;
            let col = i % SKIN_COLS;
            [
                grid[0] + col as f32 * (width + gap),
                grid[1] + row as f32 * SKIN_STEP - scroll,
                width,
                SKIN_STEP - gap,
            ]
        })
        .collect()
}

/// The import zone along the panel's foot.
fn skin_drop(panel: [f32; 4]) -> [f32; 4] {
    [panel[0] + 14.0, panel[1] + panel[3] - 28.0, panel[2] - 28.0, 20.0]
}

impl Hub {
    /// Read `custom_skins/` and open the picker over the profile.
    fn open_skins(&mut self) {
        self.skins = Some(SkinPicker {
            files: skin_files(),
            scroll: 0.0,
        });
    }

    /// A PNG dropped on the window while the picker is open: import it and wear it. False when
    /// the picker is closed, so the drop goes on to the world's data packs.
    pub fn drop_skin(&mut self, path: &std::path::Path) -> bool {
        // A drop counts on the profile tab whether or not the picker is open: a player who
        // drops a PNG there means their skin, and silence was the wrong answer.
        if self.tab != Tab::Profile && self.skins.is_none() {
            return false;
        }
        self.import_skin(path);
        true
    }

    /// Import one image as a skin and wear it, or say why it was refused.
    fn import_skin(&mut self, path: &std::path::Path) {
        match skin_import(path) {
            Ok(name) => {
                if let Some(picker) = self.skins.as_mut() {
                    picker.files = skin_files();
                }
                let file = format!("{}/{name}", crate::marketplace::CUSTOM_SKINS);
                crate::worn_skin::set_worn(Some(&file));
                self.good = true;
                self.feedback = tr("horizon.profile.skin_imported", "Skin importé et porté.");
            }
            Err(reason) => {
                self.good = false;
                self.feedback = reason;
            }
        }
    }

    /// The picker's own presses: a tile wears that skin, the footer's drop hint stays, the
    /// backdrop closes.
    fn click_skins(&mut self, cursor: (f32, f32), w: f32, h: f32) -> bool {
        let Some(picker) = self.skins.as_mut() else {
            return false;
        };
        let panel = skin_panel(w, h);
        if !inside(cursor, panel) {
            self.skins = None;
            return true;
        }
        if inside(cursor, skin_close(panel)) {
            self.skins = None;
            return true;
        }
        if inside(cursor, skin_default_tile(panel)) {
            crate::worn_skin::set_worn(None);
            self.good = true;
            self.feedback = tr("horizon.profile.skin_default", "Skin par défaut.");
            return true;
        }
        for (i, rect) in skin_tiles(panel, picker.scroll, picker.files.len())
            .into_iter()
            .enumerate()
        {
            if !inside(cursor, rect) {
                continue;
            }
            let Some(file) = picker.files.get(i).cloned() else {
                return true;
            };
            let file = format!("{}/{file}", crate::marketplace::CUSTOM_SKINS);
            crate::worn_skin::set_worn(Some(&file));
            self.good = true;
            self.feedback = tr("horizon.profile.skin_worn", "Skin équipé.");
            return true;
        }
        // The foot of the panel opens this computer's folders: the import a drop zone only
        // hinted at.
        if inside(cursor, skin_drop(panel)) {
            self.importer = Some(crate::file_picker::Picker::new(
                "Choisir un skin (PNG 64x64)",
                Some("png"),
            ));
            return true;
        }
        // The grid scrolls with the pointer over it, not only with the wheel.
        true
    }

    /// The picker's wheel: its own grid scrolls, and nothing else moves.
    pub fn wheel_skins(&mut self, delta: f32, w: f32, h: f32) -> bool {
        if let Some(picker) = self.importer.as_mut() {
            picker.wheel(delta, (w, h));
            return true;
        }
        let Some(picker) = self.skins.as_mut() else {
            return false;
        };
        let rows = picker.files.len().div_ceil(SKIN_COLS) as f32;
        let panel = skin_panel(w, h);
        let limit = (rows * SKIN_STEP - SKIN_GRID_H).max(0.0);
        let _ = panel;
        picker.scroll = (picker.scroll - delta * 22.0).clamp(0.0, limit);
        true
    }

    /// The picker over the profile: a big grid of the skins this player owns, the default skin
    /// first, and a footer that imports a PNG dropped on the window.
    fn draw_skins(&mut self, atlas: &HudAtlas, batch: &mut HudBatch, cursor: (f32, f32), w: f32, h: f32) {
        let Some(picker) = self.skins.as_ref() else {
            return;
        };
        let panel = skin_panel(w, h);
        design::backdrop_home(batch, atlas, [0.0, 0.0, w, h]);
        design::glass(batch, atlas, panel, 14.0);
        design::text_big(
            batch,
            atlas,
            &tr("horizon.profile.pick_skin", "Choisir un skin"),
            panel[0] + 14.0,
            panel[1] + 10.0,
            1.35,
            design::tone(design::INK, 250),
            false,
        );
        batch.text(
            atlas,
            &tr(
                "horizon.profile.pick_skin_sub",
                "Tous les skins que tu possèdes, et ceux téléchargés dans le magasin",
            ),
            panel[0] + 14.0,
            panel[1] + 26.0,
            design::tone(0x9a86ff, 140),
            false,
        );
        let close = skin_close(panel);
        design::icon_button(batch, atlas, close, "x", design::Tone::Quiet, inside(cursor, close));

        let worn = crate::worn_skin::worn();
        // The default skin, then the files.
        let default = skin_default_tile(panel);
        let is_default = worn.is_none();
        design::rounded(batch, atlas, default, 9.0, design::tone(0xffffff, if is_default { 22 } else { 10 }));
        let uuid = local_uuid().unwrap_or(0);
        body(
            batch,
            atlas,
            crate::tab_list::default_skin(uuid),
            default[0] + default[2] * 0.3,
            default[1] + 8.0,
            default[2] * 0.4,
            4.0,
        );
        batch.text(
            atlas,
            &tr("horizon.profile.skin_none", "Par défaut"),
            default[0] + 6.0,
            default[1] + default[3] - 14.0,
            design::tone(design::INK, 230),
            false,
        );
        let files = picker.files.clone();
        for (i, rect) in skin_tiles(panel, picker.scroll, files.len()).into_iter().enumerate() {
            let Some(name) = files.get(i) else {
                break;
            };
            let file = format!("{}/{name}", crate::marketplace::CUSTOM_SKINS);
            let chosen = worn.as_deref() == Some(file.as_str());
            let hover = inside(cursor, rect);
            design::rounded(
                batch,
                atlas,
                rect,
                9.0,
                design::tone(0xffffff, if chosen { 26 } else if hover { 16 } else { 8 }),
            );
            if let Some(sprite) = crate::marketplace::ui::skin_sprite(batch, atlas, &file) {
                body(
                    batch,
                    atlas,
                    &sprite,
                    rect[0] + rect[2] * 0.3,
                    rect[1] + 8.0,
                    rect[2] * 0.4,
                    4.0,
                );
            }
            if chosen {
                crate::icon::draw(
                    batch,
                    atlas,
                    "check",
                    [rect[0] + rect[2] - 15.0, rect[1] + 4.0, 9.0, 9.0],
                    design::tone(design::SUCCESS, 240),
                );
            }
            let label = name.trim_end_matches(".png");
            batch.text(
                atlas,
                &design::fit(atlas, label, rect[2] - 12.0),
                rect[0] + 6.0,
                rect[1] + rect[3] - 14.0,
                design::tone(design::INK, if chosen { 250 } else { 210 }),
                false,
            );
        }
        if files.is_empty() {
            batch.text(
                atlas,
                &tr(
                    "horizon.profile.no_skin",
                    "Aucun skin pour l'instant : télécharge-en un dans le magasin.",
                ),
                panel[0] + 14.0,
                skin_grid(panel)[1] + 6.0,
                design::muted(),
                false,
            );
        }
        // The import: a drop zone, not a file dialog this engine does not have.
        let zone = skin_drop(panel);
        design::rounded(batch, atlas, zone, 9.0, design::tone(0xffffff, 8));
        design::rounded(
            batch,
            atlas,
            [zone[0], zone[1], zone[2], 1.0],
            0.5,
            design::tone(0x9a86ff, 60),
        );
        crate::icon::draw(
            batch,
            atlas,
            "upload",
            [zone[0] + 10.0, zone[1] + 6.0, 10.0, 10.0],
            design::tone(design::ACCENT, 230),
        );
        batch.text(
            atlas,
            &tr(
                "horizon.profile.drop_skin",
                "Importer une image…  (clique ici, ou glisse un PNG)",
            ),
            zone[0] + 26.0,
            zone[1] + 7.0,
            design::tone(design::INK_SOFT, 220),
            false,
        );
    }
}

impl Hub {
    /// Draw the hub. The title screen hands it the pointer and the whole screen.
    pub fn draw(
        &mut self,
        atlas: &HudAtlas,
        batch: &mut HudBatch,
        cursor: (f32, f32),
        w: f32,
        h: f32,
    ) {
        self.poll();
        if self.importer.is_some() {
            design::page(batch, atlas, [w, h]);
            if let Some(picker) = self.importer.as_mut() {
                picker.draw(atlas, batch, cursor, (w, h));
            }
            return;
        }
        design::page(batch, atlas, [w, h]);
        // The worn skin goes into its slot before the preview reads it.
        crate::worn_skin::wear(batch, atlas);
        let col = column(w);
        // The way out, and the way to the account, on every page.
        let close = close_rect(col);
        design::icon_button(
            batch,
            atlas,
            close,
            "x",
            design::Tone::Ghost,
            inside(cursor, close),
        );
        match self.tab {
            Tab::Friends => self.draw_friends(atlas, batch, cursor, col, h),
            Tab::Account => {
                let back = account_chip(col);
                design::pill(
                    batch,
                    atlas,
                    back,
                    &tr("gui.back", "Retour"),
                    Some("user"),
                    design::Tone::Ghost,
                    inside(cursor, back),
                    true,
                );
                self.draw_account(atlas, batch, cursor, col, h);
            }
            Tab::Profile => self.draw_profile(atlas, batch, cursor, col, h),
        }
        if self.skins.is_some() {
            self.draw_skins(atlas, batch, cursor, w, h);
        }
        draw_toasts(atlas, batch, w);
    }

    /// The Friends page: the search bar, the section title with its count, then the rows.
    fn draw_friends(
        &mut self,
        atlas: &HudAtlas,
        batch: &mut HudBatch,
        cursor: (f32, f32),
        col: Column,
        h: f32,
    ) {
        let bar = search_rect(col);
        let focused = self.focus == Focus::Search;
        if focused {
            design::rounded(
                batch,
                atlas,
                [bar[0] - 1.0, bar[1] - 1.0, bar[2] + 2.0, bar[3] + 2.0],
                9.0,
                design::tone(design::ACCENT, 70),
            );
        }
        design::rounded(
            batch,
            atlas,
            bar,
            8.0,
            design::tone(0xffffff, if focused { 44 } else { 20 }),
        );
        design::rounded(
            batch,
            atlas,
            [bar[0] + 1.0, bar[1] + 1.0, bar[2] - 2.0, bar[3] - 2.0],
            7.0,
            design::tone(0x110822, 240),
        );
        crate::icon::draw(
            batch,
            atlas,
            "search",
            [bar[0] + 7.0, bar[1] + 6.5, 9.0, 9.0],
            design::tone(design::ACCENT, if focused { 255 } else { 150 }),
        );
        self.search.x = bar[0] + 20.0;
        self.search.y = bar[1] + (bar[3] - 8.0) / 2.0;
        self.search.width = bar[2] - 44.0;
        self.search.height = bar[3];
        self.search.focused = focused;
        if self.search.edit.value.is_empty() {
            batch.text(
                atlas,
                &tr(
                    "horizon.social.search_hint",
                    "Rechercher un joueur ou un ami…",
                ),
                bar[0] + 20.0,
                bar[1] + (bar[3] - 8.0) / 2.0,
                design::tone(0x9a86ff, 110),
                false,
            );
        } else {
            self.search.draw(batch, atlas, None);
            let clear = clear_rect(bar);
            design::icon_button(
                batch,
                atlas,
                clear,
                "x",
                design::Tone::Quiet,
                inside(cursor, clear),
            );
        }

        let searching = !self.search.edit.value.trim().is_empty();
        let head_y = bar[1] + bar[3] + 14.0;
        let title = if searching {
            tr("horizon.social.research", "Recherche :")
        } else {
            tr("horizon.social.your_friends", "Vos amis :")
        };
        let tw = design::text_big(
            batch,
            atlas,
            &title,
            col.x + 2.0,
            head_y,
            1.6,
            design::tone(design::INK, 245),
            false,
        );
        let count = if searching {
            self.results.len()
        } else {
            with_data(|d| d.roster.as_ref().map(|r| r.friends().count()).unwrap_or(0))
        };
        let label = count.to_string();
        let chip_w = HudBatch::text_width(atlas, &label) + 14.0;
        design::chip(
            batch,
            atlas,
            [col.x + 6.0 + tw, head_y + 2.0, chip_w, 12.0],
            &label,
            design::ACCENT,
        );

        let list = list_rect(col, h);
        let top = list[1] + 8.0;
        let bottom = list[1] + list[3];
        let fit = (((bottom - top) / (ROW_H + ROW_GAP)).floor().max(1.0)) as usize;

        if searching {
            if self.results.is_empty() {
                let text = if self.busy {
                    tr("horizon.social.searching", "Recherche…")
                } else {
                    tr("horizon.social.no_result", "Aucun joueur trouvé.")
                };
                self.empty_state(atlas, batch, col, list, &text);
                return;
            }
            let rows = self.results.clone();
            for (i, found) in rows.iter().enumerate().take(fit) {
                let rect = [list[0], top + i as f32 * (ROW_H + ROW_GAP), list[2], ROW_H];
                design::glass_row(batch, atlas, rect, 8.0, inside(cursor, rect));
                self.head_tile(atlas, batch, &skin_of(&found.key), rect, true);
                batch.text(
                    atlas,
                    &found.pseudo,
                    rect[0] + 40.0,
                    rect[1] + 9.0,
                    design::tone(design::INK, 245),
                    true,
                );
                batch.text(
                    atlas,
                    &tr("horizon.social.result", "Joueur Horizon"),
                    rect[0] + 40.0,
                    rect[1] + 21.0,
                    design::tone(0x9a86ff, 120),
                    false,
                );
                let action = [rect[0] + rect[2] - 78.0, rect[1] + 7.0, 70.0, 20.0];
                match found.state {
                    FoundState::Addable => design::pill(
                        batch,
                        atlas,
                        action,
                        &tr("horizon.social.add_button", "Ajouter"),
                        Some("user-plus"),
                        design::Tone::Primary,
                        inside(cursor, action),
                        !self.busy,
                    ),
                    FoundState::Received => design::pill(
                        batch,
                        atlas,
                        action,
                        &tr("horizon.friends.accept", "Accepter"),
                        Some("check"),
                        design::Tone::Primary,
                        inside(cursor, action),
                        !self.busy,
                    ),
                    FoundState::Sent => design::pill(
                        batch,
                        atlas,
                        action,
                        &tr("horizon.social.sent", "Envoyée"),
                        Some("check"),
                        design::Tone::Quiet,
                        false,
                        false,
                    ),
                    FoundState::Friend => design::pill(
                        batch,
                        atlas,
                        action,
                        &tr("horizon.social.added", "Ajouté"),
                        Some("check"),
                        design::Tone::Quiet,
                        false,
                        false,
                    ),
                }
            }
            return;
        }

        let rows = with_data(|d| {
            d.roster
                .as_ref()
                .map(|r| {
                    r.display_order()
                        .into_iter()
                        .filter_map(|i| {
                            r.entry(i).map(|e| {
                                (
                                    e.friend.name.clone(),
                                    e.friend.key.clone(),
                                    e.friend.bond,
                                    e.status.clone(),
                                )
                            })
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        });
        if rows.is_empty() {
            let text = tr("horizon.social.empty", "Tu n'as aucun ami dans ta liste.");
            self.empty_state(atlas, batch, col, list, &text);
            return;
        }
        for (i, (name, key, bond, status)) in rows.iter().enumerate().take(fit) {
            let rect = [list[0], top + i as f32 * (ROW_H + ROW_GAP), list[2], ROW_H];
            design::glass_row(batch, atlas, rect, 8.0, inside(cursor, rect));
            let online = matches!(status, Status::Online | Status::InWorld { .. });
            self.head_tile(atlas, batch, &skin_of(key), rect, online);
            let room = rect[2] - 40.0 - 78.0;
            batch.text(
                atlas,
                &fit_text(atlas, name, room),
                rect[0] + 40.0,
                rect[1] + 8.0,
                design::tone(design::INK, 245),
                true,
            );
            let (line, ink) = match status {
                Status::InWorld { world, .. } => (
                    format!(
                        "{} · {}",
                        tr("horizon.friends.status.in_world", "En jeu"),
                        world
                    ),
                    design::tone(design::ACCENT, 220),
                ),
                Status::Online => (
                    tr("horizon.friends.status.online", "En ligne"),
                    design::tone(design::SUCCESS, 235),
                ),
                Status::Offline => (
                    tr("horizon.friends.status.offline", "Hors ligne"),
                    design::tone(design::MUTED, 220),
                ),
                Status::Unknown => (
                    tr("horizon.friends.status.lookup", "…"),
                    design::tone(design::MUTED, 200),
                ),
            };
            batch.text(
                atlas,
                &fit_text(atlas, &line, room),
                rect[0] + 40.0,
                rect[1] + 21.0,
                ink,
                false,
            );
            let remove = [rect[0] + rect[2] - 100.0, rect[1] + 7.0, 22.0, 20.0];
            match bond {
                Bond::Received => {
                    let accept = [rect[0] + rect[2] - 78.0, rect[1] + 7.0, 70.0, 20.0];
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
                }
                Bond::Sent => {
                    design::pill(
                        batch,
                        atlas,
                        [rect[0] + rect[2] - 78.0, rect[1] + 7.0, 70.0, 20.0],
                        &tr("horizon.friends.pending", "En attente"),
                        None,
                        design::Tone::Quiet,
                        false,
                        false,
                    );
                }
                Bond::Friends => {
                    if status.joinable().is_some() {
                        let join = [rect[0] + rect[2] - 78.0, rect[1] + 7.0, 70.0, 20.0];
                        design::pill(
                            batch,
                            atlas,
                            join,
                            &tr("horizon.friends.join", "Rejoindre"),
                            Some("play"),
                            design::Tone::Primary,
                            inside(cursor, join),
                            true,
                        );
                    }
                    design::icon_button(
                        batch,
                        atlas,
                        remove,
                        "x",
                        design::Tone::Danger,
                        inside(cursor, remove),
                    );
                }
            }
        }
        if rows.len() > fit {
            let more = format!("+{}", rows.len() - fit);
            batch.text(
                atlas,
                &more,
                list[0] + list[2] - HudBatch::text_width(atlas, &more) - 4.0,
                bottom - 8.0,
                design::tone(design::MUTED, 200),
                false,
            );
        }
        let _ = col;
    }

    /// The head of a row: the skin's face in a rounded tile, with the online dot on its corner.
    fn head_tile(
        &self,
        atlas: &HudAtlas,
        batch: &mut HudBatch,
        skin: &str,
        row: [f32; 4],
        online: bool,
    ) {
        let size = 26.0;
        let tile = [row[0] + 6.0, row[1] + (row[3] - size) / 2.0, size, size];
        design::rounded(batch, atlas, tile, 6.0, design::tone(0xffffff, 30));
        face(batch, atlas, skin, tile[0] + 1.0, tile[1] + 1.0, size - 2.0);
        let dot = if online {
            design::tone(design::SUCCESS, 255)
        } else {
            design::tone(0xffb84d, 255)
        };
        batch.fill_disc(
            atlas,
            [tile[0] + size - 2.0, tile[1] + size - 2.0],
            4.0,
            design::tone(0x120924, 255),
        );
        batch.fill_disc(
            atlas,
            [tile[0] + size - 2.0, tile[1] + size - 2.0],
            2.8,
            dot,
        );
    }

    /// The empty state of a list: a quiet card in the middle of the panel.
    fn empty_state(
        &self,
        atlas: &HudAtlas,
        batch: &mut HudBatch,
        col: Column,
        list: [f32; 4],
        text: &str,
    ) {
        let card = [col.x + 6.0, list[1] + 10.0, col.w - 12.0, 46.0];
        design::glass(batch, atlas, card, 8.0);
        let shown = fit_text(atlas, text, card[2] - 12.0);
        let tw = HudBatch::text_width(atlas, &shown);
        batch.text(
            atlas,
            &shown,
            card[0] + (card[2] - tw) / 2.0,
            card[1] + 12.0,
            design::tone(0x9a86ff, 150),
            false,
        );
        crate::icon::draw(
            batch,
            atlas,
            "user",
            [card[0] + (card[2] - 12.0) / 2.0, card[1] + 26.0, 12.0, 12.0],
            design::tone(0x9a86ff, 90),
        );
    }

    /// The profile page of the mockup: the whole skin on the left, the identity on the right.
    fn draw_profile(
        &mut self,
        atlas: &HudAtlas,
        batch: &mut HudBatch,
        cursor: (f32, f32),
        col: Column,
        h: f32,
    ) {
        design::page_header(
            batch,
            atlas,
            [col.x, 8.0, col.w, 30.0],
            "user",
            &tr("horizon.profile.title", "Mon Profil"),
            &tr(
                "horizon.profile.subtitle",
                "Ton apparence et les informations de ton compte",
            ),
        );
        let left = skin_card(col, h);
        let right = info_card(col, h);
        design::glass(batch, atlas, left, 12.0);
        design::glass(batch, atlas, right, 12.0);

        // The left card: a caption band, the model switch on its own line, then the figure.
        design::caption(
            batch,
            atlas,
            &tr("horizon.profile.preview", "Aperçu du skin"),
            left[0] + 12.0,
            left[1] + 12.0,
        );
        let (classic, slim) = model_rects(left);
        design::pill(
            batch,
            atlas,
            classic,
            &tr("horizon.profile.classic", "Classique"),
            None,
            if self.model_slim {
                design::Tone::Quiet
            } else {
                design::Tone::Primary
            },
            inside(cursor, classic),
            true,
        );
        design::pill(
            batch,
            atlas,
            slim,
            &tr("horizon.profile.slim", "Slim"),
            None,
            if self.model_slim {
                design::Tone::Primary
            } else {
                design::Tone::Quiet
            },
            inside(cursor, slim),
            true,
        );
        let change = change_rect(left);
        let floor = change[1] - 16.0;
        let top = classic[1] + classic[3] + 8.0;
        let figure_w = (left[2] - 44.0).clamp(26.0, 52.0);
        let figure_h = figure_w * 2.0;
        let fx = left[0] + (left[2] - figure_w) / 2.0;
        let fy = (top + ((floor - top) - figure_h) / 2.0).max(top);
        batch.fill_disc(
            atlas,
            [fx + figure_w / 2.0, fy + figure_h / 2.0],
            figure_h * 0.42,
            design::tone(design::ACCENT, 26),
        );
        let skin = self.skin_name();
        body(
            batch,
            atlas,
            &skin,
            fx,
            fy,
            figure_w,
            if self.model_slim { 3.0 } else { 4.0 },
        );
        design::rounded(
            batch,
            atlas,
            [
                fx + figure_w * 0.15,
                fy + figure_h + 4.0,
                figure_w * 0.7,
                3.0,
            ],
            2.0,
            design::tone(design::ACCENT, 60),
        );
        design::pill(
            batch,
            atlas,
            change,
            &tr("horizon.profile.change_skin", "Changer de skin"),
            Some("upload"),
            design::Tone::Primary,
            inside(cursor, change),
            true,
        );
        let label = fit_text(atlas, &self.skin_label(), left[2] - 20.0);
        let lw = HudBatch::text_width(atlas, &label);
        batch.text(
            atlas,
            &label,
            left[0] + (left[2] - lw) / 2.0,
            change[1] + change[3] + 5.0,
            design::tone(0x9a86ff, 120),
            false,
        );

        // The right card: a title band, then one caption and value per row, widely spaced.
        let ix = right[0] + 12.0;
        let iw = right[2] - 24.0;
        design::text_big(
            batch,
            atlas,
            &tr("horizon.profile.info", "Informations du joueur"),
            ix,
            right[1] + 11.0,
            1.2,
            design::tone(design::INK, 245),
            false,
        );
        crate::icon::draw(
            batch,
            atlas,
            "lock",
            [right[0] + right[2] - 22.0, right[1] + 11.0, 10.0, 10.0],
            design::tone(0x9a86ff, 130),
        );
        batch.text(
            atlas,
            &tr(
                "horizon.profile.locked",
                "Ces paramètres sont verrouillés sur ton compte",
            ),
            ix,
            right[1] + 26.0,
            design::tone(0x9a86ff, 110),
            false,
        );
        design::divider(batch, atlas, ix, right[1] + 38.0, iw);

        // Three lines and nothing else: who this player is. No bio, no member-since, no friend
        // count and no identifier — the mockup keeps the card to the facts of the account.
        let (pseudo, birth) = with_data(|d| {
            (
                d.profile
                    .as_ref()
                    .map(|p| p.name().to_owned())
                    .unwrap_or_default(),
                d.birth.clone(),
            )
        });
        let dash = || "—".to_owned();
        let email = account_email().unwrap_or_else(dash);
        let pseudo = if pseudo.is_empty() { dash() } else { pseudo };
        let birth = if birth.is_empty() { dash() } else { birth };
        let mut y = right[1] + 48.0;
        for (label, icon, value) in [
            (tr("horizon.profile.pseudo", "Pseudo en jeu"), "at", pseudo),
            (
                tr("horizon.profile.birth", "Date de naissance"),
                "calendar",
                birth,
            ),
            (
                tr("horizon.profile.email", "Adresse e-mail"),
                "mail",
                email,
            ),
        ] {
            if y + 34.0 > right[1] + right[3] - 6.0 {
                break;
            }
            design::read_field(batch, atlas, [ix, y, iw, 18.0], &label, icon, &value);
            y += 34.0;
        }
        let signed = self.signed_in_as();
        batch.text(
            atlas,
            &match &signed {
                Some(pseudo) => format!(
                    "{} {pseudo}",
                    tr("horizon.profile.signed_in", "Connecté en tant que")
                ),
                None => tr("horizon.profile.signed_out", "Aucun compte connecté"),
            },
            ix,
            right[1] + right[3] - 18.0,
            design::tone(0x9a86ff, 120),
            false,
        );
    }

    /// The Classic / Slim switch, and the change-skin button, of the profile's left card.


    /// The account page: sign in, create an account, or sign out.
    fn draw_account(
        &mut self,
        atlas: &HudAtlas,
        batch: &mut HudBatch,
        cursor: (f32, f32),
        col: Column,
        h: f32,
    ) {
        let card = account_card(col, h);
        design::glass(batch, atlas, card, 12.0);
        let form = account_form(card, self.signup);
        let cx = card[0] + card[2] / 2.0;
        let signed = self.signed_in_as();
        let heading = match (&signed, self.signup) {
            (Some(user), _) => format!("{} {user}", tr("horizon.social.signed_in", "Connecté :")),
            (None, true) => tr("horizon.social.sign_up", "Créer un compte"),
            (None, false) => tr("horizon.social.sign_in", "Se connecter"),
        };
        let hw = design::text_big_width(atlas, &heading, 1.3);
        design::text_big(
            batch,
            atlas,
            &heading,
            cx - hw / 2.0,
            card[1] + 16.0,
            1.3,
            design::tone(design::INK, 245),
            false,
        );
        design::divider(batch, atlas, card[0] + 12.0, card[1] + 32.0, card[2] - 24.0);
        if signed.is_some() {
            design::pill(
                batch,
                atlas,
                form.sign_out,
                &tr("horizon.social.sign_out", "Se déconnecter"),
                None,
                design::Tone::Danger,
                inside(cursor, form.sign_out),
                true,
            );
        } else {
            if let Some(email) = form.email {
                self.draw_field(
                    atlas,
                    batch,
                    Focus::Email,
                    &tr("horizon.social.email", "Adresse e-mail"),
                    "mail",
                    email,
                );
            }
            self.draw_field(
                atlas,
                batch,
                Focus::Pseudo,
                &tr("horizon.social.pseudo_field", "Pseudo"),
                "at",
                form.pseudo,
            );
            self.draw_field(
                atlas,
                batch,
                Focus::Password,
                &tr("horizon.social.password", "Mot de passe"),
                "lock",
                form.password,
            );
            design::pill(
                batch,
                atlas,
                form.submit,
                &if self.signup {
                    tr("horizon.social.create", "Créer mon compte")
                } else {
                    tr("horizon.social.connect", "Connexion")
                },
                Some(if self.signup { "user-plus" } else { "play" }),
                design::Tone::Primary,
                inside(cursor, form.submit),
                !self.busy,
            );
            design::pill(
                batch,
                atlas,
                form.toggle,
                &if self.signup {
                    tr("horizon.social.have_account", "J'ai déjà un compte")
                } else {
                    tr("horizon.social.no_account", "Créer un compte")
                },
                None,
                design::Tone::Quiet,
                inside(cursor, form.toggle),
                true,
            );
        }
        if !self.feedback.is_empty() {
            let ink = if self.good {
                design::tone(design::SUCCESS, 235)
            } else {
                design::tone(design::DANGER, 235)
            };
            let fw = HudBatch::text_width(atlas, &self.feedback);
            batch.text(
                atlas,
                &self.feedback,
                cx - fw / 2.0,
                form.toggle[1] + 24.0,
                ink,
                false,
            );
        }
    }

    /// A captioned field of the account form, with its icon.
    fn draw_field(
        &mut self,
        atlas: &HudAtlas,
        batch: &mut HudBatch,
        focus: Focus,
        label: &str,
        icon: &str,
        rect: [f32; 4],
    ) {
        design::caption(batch, atlas, label, rect[0] + 1.0, rect[1] - 12.0);
        let focused = self.focus == focus;
        design::rounded(
            batch,
            atlas,
            rect,
            7.0,
            design::tone(0xffffff, if focused { 44 } else { 16 }),
        );
        design::rounded(
            batch,
            atlas,
            [rect[0] + 1.0, rect[1] + 1.0, rect[2] - 2.0, rect[3] - 2.0],
            6.0,
            design::tone(0x090412, 200),
        );
        crate::icon::draw(
            batch,
            atlas,
            icon,
            [rect[0] + 7.0, rect[1] + (rect[3] - 9.0) / 2.0, 9.0, 9.0],
            design::tone(0x9a86ff, if focused { 220 } else { 100 }),
        );
        if let Some(field) = self.field(focus) {
            field.x = rect[0] + 20.0;
            field.y = rect[1] + (rect[3] - 8.0) / 2.0;
            field.width = rect[2] - 28.0;
            field.height = rect[3];
            field.focused = focused;
            if focus == Focus::Password {
                let shown: String = field.edit.value.chars().map(|_| '*').collect();
                if shown.is_empty() {
                    batch.text(
                        atlas,
                        &tr("horizon.social.password_hint", "Mot de passe"),
                        field.x,
                        field.y,
                        design::tone(0x9a86ff, 100),
                        false,
                    );
                } else {
                    batch.text(atlas, &shown, field.x, field.y, design::ink(), false);
                }
            } else {
                field.draw(batch, atlas, None);
            }
        }
    }

    /// The skin the profile shows: the player's own, or the one picked here.
    fn skin_name(&self) -> String {
        match self.skin_pick {
            0 => own_skin(),
            n => crate::tab_list::default_skin(n as u128 * 7919).to_owned(),
        }
    }

    /// The line under the skin button: which skin is on.
    fn skin_label(&self) -> String {
        match self.skin_pick {
            0 => tr("horizon.profile.skin_default", "Skin actuel : celui du compte"),
            n => format!("Skin actuel : #{}", n + 1),
        }
    }
}

/// The two pills of the skin model, under the card's caption.
fn model_rects(left: [f32; 4]) -> ([f32; 4], [f32; 4]) {
    let w = ((left[2] - 26.0) / 2.0).floor();
    let y = left[1] + 24.0;
    (
        [left[0] + 12.0, y, w, 14.0],
        [left[0] + 14.0 + w, y, w, 14.0],
    )
}

/// The change-skin button, at the foot of the left card.
fn change_rect(left: [f32; 4]) -> [f32; 4] {
    [left[0] + 10.0, left[1] + left[3] - 42.0, left[2] - 20.0, 18.0]
}

/// `text`, cut to `room` pixels with a trailing ellipsis.
fn fit_text(atlas: &HudAtlas, text: &str, room: f32) -> String {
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

/// The toasts, top right: a friend who just came online, a world to join.
pub fn draw_toasts(atlas: &HudAtlas, batch: &mut HudBatch, w: f32) {
    let list = toasts();
    for (i, toast) in list.iter().enumerate() {
        let text = toast.text.clone();
        let tw = HudBatch::text_width(atlas, &text);
        let rect = [w - tw - 54.0, 12.0 + i as f32 * 26.0, tw + 42.0, 22.0];
        design::boxed(
            batch,
            atlas,
            rect,
            11.0,
            design::tone(design::PLATE, 245),
            design::tone(design::EDGE, 245),
        );
        batch.fill_disc(
            atlas,
            [rect[0] + 12.0, rect[1] + 11.0],
            3.5,
            design::tone(if toast.online { design::SUCCESS } else { design::MUTED }, 255),
        );
        batch.text(atlas, &text, rect[0] + 22.0, rect[1] + 7.0, design::ink(), false);
    }
}

// ---------------------------------------------------------------- input

impl Hub {
    /// A left press. The title screen passes the logical screen size.
    pub fn click(&mut self, x: f32, y: f32, (w, h): (f32, f32)) -> Ask {
        let cursor = (x, y);
        if let Some(picker) = self.importer.as_mut() {
            match picker.click(cursor, (w, h)) {
                crate::file_picker::Answer::Pending => {}
                crate::file_picker::Answer::Cancel => self.importer = None,
                crate::file_picker::Answer::Chosen(path) => {
                    self.importer = None;
                    self.import_skin(&path);
                }
            }
            return Ask::None;
        }
        if self.skins.is_some() {
            self.click_skins(cursor, w, h);
            return Ask::None;
        }
        let col = column(w);
        if inside(cursor, close_rect(col)) {
            return Ask::Close;
        }
        if self.tab == Tab::Account {
            if inside(cursor, account_chip(col)) {
                self.tab = Tab::Friends;
                self.focus = Focus::None;
                return Ask::None;
            }
            return self.click_account(cursor, col, h);
        }
        match self.tab {
            Tab::Profile => self.click_profile(cursor, col, h),
            _ => self.click_friends(cursor, col, h),
        }
    }

    fn click_friends(&mut self, cursor: (f32, f32), col: Column, h: f32) -> Ask {
        let bar = search_rect(col);
        if inside(cursor, clear_rect(bar)) && !self.search.edit.value.is_empty() {
            self.search.set_value("");
            self.results.clear();
            self.feedback.clear();
            return Ask::None;
        }
        if inside(cursor, bar) {
            self.focus = Focus::Search;
            return Ask::None;
        }
        let list = list_rect(col, h);
        let top = list[1] + 8.0;
        let bottom = list[1] + list[3];
        if cursor.1 < top || cursor.1 > bottom {
            self.focus = Focus::None;
            return Ask::None;
        }
        let index = ((cursor.1 - top) / (ROW_H + ROW_GAP)).floor().max(0.0) as usize;
        let rect = [list[0], top + index as f32 * (ROW_H + ROW_GAP), list[2], ROW_H];
        if !inside(cursor, rect) {
            return Ask::None;
        }
        let searching = !self.search.edit.value.trim().is_empty();
        if searching {
            let add = [rect[0] + rect[2] - 78.0, rect[1] + 7.0, 70.0, 20.0];
            if inside(cursor, add)
                && let Some(found) = self.results.get(index).cloned()
                && !self.busy
            {
                match found.state {
                    FoundState::Addable => {
                        let key = found.key.clone();
                        let pseudo = found.pseudo.clone();
                        self.busy = true;
                        self.feedback = "Envoi de la demande…".to_owned();
                        self.worker = Some(spawn(move || add_request(&key, &pseudo)));
                    }
                    // They asked first: the same pill is the answer.
                    FoundState::Received => {
                        let key = found.key.clone();
                        accept_request(&key);
                        self.feedback = format!("{} est maintenant ton ami.", found.pseudo);
                        self.good = true;
                        for row in &mut self.results {
                            if row.key == found.key {
                                row.state = FoundState::Friend;
                            }
                        }
                    }
                    FoundState::Sent | FoundState::Friend => {}
                }
            }
            return Ask::None;
        }
        let rows = with_data(|d| {
            d.roster
                .as_ref()
                .map(|r| {
                    r.display_order()
                        .into_iter()
                        .filter_map(|i| {
                            r.entry(i).map(|e| {
                                (
                                    horizon_friends::presence::key_bytes(&e.friend.key),
                                    e.friend.bond,
                                    e.status.joinable().map(|c| c.to_owned()),
                                )
                            })
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        });
        let Some((Some(key), bond, joinable)) = rows.get(index).cloned() else {
            return Ask::None;
        };
        match bond {
            Bond::Received => {
                let accept = [rect[0] + rect[2] - 78.0, rect[1] + 7.0, 70.0, 20.0];
                if inside(cursor, accept) {
                    if let Some(client) = PRESENCE.get().and_then(|p| p.client.as_ref()) {
                        // The answer travels back over the relay, so the other side's pending
                        // request becomes a friendship without a second round trip by hand.
                        client.send_note(&hex_key(&key), "accept");
                    }
                    with_data(|d| {
                        if let Some(roster) = d.roster.as_mut() {
                            roster.accept(&key);
                            let _ = roster.save();
                        }
                    });
                    refresh_watch();
                    self.good = true;
                    self.feedback = "Ami ajouté.".to_owned();
                }
            }
            Bond::Friends => {
                let remove = [rect[0] + rect[2] - 100.0, rect[1] + 7.0, 22.0, 20.0];
                if inside(cursor, remove) {
                    with_data(|d| {
                        if let Some(roster) = d.roster.as_mut() {
                            roster.remove(&key);
                            let _ = roster.save();
                        }
                    });
                    refresh_watch();
                } else if let Some(code) = joinable
                    && inside(
                        cursor,
                        [rect[0] + rect[2] - 78.0, rect[1] + 7.0, 70.0, 20.0],
                    )
                {
                    return Ask::Connect(format!("friend:{code}"));
                }
            }
            Bond::Sent => {}
        }
        Ask::None
    }

    fn click_profile(&mut self, cursor: (f32, f32), col: Column, h: f32) -> Ask {
        let left = skin_card(col, h);
        let (classic, slim) = model_rects(left);
        if inside(cursor, classic) {
            self.model_slim = false;
            self.save_card();
            return Ask::None;
        }
        if inside(cursor, slim) {
            self.model_slim = true;
            self.save_card();
            return Ask::None;
        }
        let change = change_rect(left);
        if inside(cursor, change) {
            // The picker: every skin this player owns, and a way to import one.
            self.open_skins();
            return Ask::None;
        }
        // The whole skin, copied like the mockup's Friend Code does not: nothing else on the card
        // takes a press.
        Ask::None
    }

    fn click_account(&mut self, cursor: (f32, f32), col: Column, h: f32) -> Ask {
        let form = account_form(account_card(col, h), self.signup);
        if self.signed_in_as().is_some() {
            if inside(cursor, form.sign_out) {
                Session::clear(&self.dir);
                with_data(|d| d.session = None);
                self.good = true;
                self.feedback = "Déconnecté.".to_owned();
            }
            return Ask::None;
        }
        if form.email.is_some_and(|r| inside(cursor, r)) {
            self.focus = Focus::Email;
            return Ask::None;
        }
        if inside(cursor, form.pseudo) {
            self.focus = Focus::Pseudo;
            return Ask::None;
        }
        if inside(cursor, form.password) {
            self.focus = Focus::Password;
            return Ask::None;
        }
        if inside(cursor, form.submit) && !self.busy {
            self.submit_account();
            return Ask::None;
        }
        if inside(cursor, form.toggle) {
            self.signup = !self.signup;
            self.feedback.clear();
            return Ask::None;
        }
        Ask::None
    }
}

