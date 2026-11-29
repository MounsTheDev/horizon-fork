//! The Friends page: this player's own pseudo and Friend Code, a field to add a friend, and the
//! roster as a native dark list with each friend's live status and a Join button the moment they
//! open a world.
//!
//! It registers as a page at [`Place::Title`] (`PAGE` below), so the game draws it with vanilla's
//! own widgets, tooltips, narration and controller focus: the title screen's Friends icon opens
//! it, and so does the Friends button the server list carries. The page keeps no state of its own
//! beyond statics: the engine may rebuild the rows at any draw, and the engine keeps each mixed
//! field's text while the page is open, telling the page every change through [`Page::act`].
//!
//! Presence: [`FriendsUiHooks::started`] starts one [`PresenceClient`] on the game folder's relay
//! (from `friendsRelay` in horizon.txt, `HORIZON_RELAY` or the built-in default), announcing the
//! player's own key and status and watching every friend. The page reads the answers from it,
//! and one press of Join dials the friend's invite code through the ordinary `friend:` address.
#![forbid(unsafe_code)]

use horizon_hooks::pages::{self, Act, Page, Place, Row};
use horizon_hooks::{Hooks, Started};
use horizon_profile::Profile;
use horizon_roster::{Bond, Roster, Status};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// The page id, unique as `horizon-ctl` and the logs need it.
pub const PAGE_ID: &str = "horizon.friends";
/// The page title (a translation key).
pub const TITLE: &str = "horizon.friends.title";
/// The relay a build uses when the player names none: the reference relay, when a product
/// ships one, else loopback (a player running `horizon-relay` at home). A build that ships a
/// real relay overrides this at build time with `HORIZON_RELAY_DEFAULT`.
pub const DEFAULT_RELAY: &str = match option_env!("HORIZON_RELAY_DEFAULT") {
    Some(relay) => relay,
    None => "127.0.0.1:7000",
};

/// How long the Copy button shows "Copied!".
const COPIED_FOR: Duration = Duration::from_secs(2);

/// The rows' ids: the page's own numbering, stable across draws so an act lands on the row the
/// player pressed even after the list changed underneath.
mod row {
    /// The pseudo line: a value with a Rename button, or an editable field while renaming.
    pub const NAME: usize = 1;
    /// The add-friend bar: an editable field with an Add button (by pseudo).
    pub const ADD: usize = 4;
    /// Where the friend rows start; friend `i` of the display order is `FRIENDS + i`.
    pub const FRIENDS: usize = 9;
}

/// The colours the list shows a status in (RGBA, as `horizon_hud::rgba` packs them).
const IN_WORLD: u32 = rgb(85, 255, 85);
const ONLINE: u32 = rgb(150, 230, 150);
const OFFLINE: u32 = rgb(160, 160, 160);
const LOOKUP: u32 = rgb(120, 120, 120);

/// An RGBA colour as the HUD atlas packs it (`a << 24 | b << 16 | g << 8 | r`).
const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    0xFF00_0000 | ((b as u32) << 16) | ((g as u32) << 8) | (r as u32)
}

/// What the page keeps while the game runs.
#[derive(Default)]
struct State {
    /// The game folder; set from [`Hooks::started`].
    dir: Option<PathBuf>,
    profile: Option<Profile>,
    roster: Option<Roster>,
    /// The code the add field holds, as the engine last reported it.
    add_text: String,
    /// Whether the pseudo line is an editable field, and its draft text.
    renaming: bool,
    name_draft: String,
    /// The result of the last add attempt, shown under the add bar.
    feedback: String,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);
/// The presence client once the game has started.
static PRESENCE: OnceLock<PresenceHandle> = OnceLock::new();

struct PresenceHandle {
    client: Option<horizon_friends::presence_client::PresenceClient>,
}

fn with_state<T>(f: impl FnOnce(&mut State) -> T) -> T {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let state = guard.get_or_insert_with(State::default);
    f(state)
}

/// The game folder the page reads and writes, or the working directory.
fn game_dir() -> PathBuf {
    with_state(|s| s.dir.clone()).unwrap_or_else(|| std::env::current_dir().unwrap_or_default())
}

/// Load the profile and the roster from `dir`, once.
fn ensure_loaded() {
    let dir = game_dir();
    with_state(|s| {
        if s.profile.is_none() {
            s.profile = Profile::load_or_create(&dir).ok();
        }
        if s.roster.is_none() {
            s.roster = Some(Roster::load(&dir));
        }
    });
}

/// The relay to reach: `friendsRelay` in horizon.txt, `HORIZON_RELAY`, else [`DEFAULT_RELAY`].
fn relay() -> String {
    if let Ok(relay) = std::env::var("HORIZON_RELAY") {
        if !relay.trim().is_empty() {
            return relay;
        }
    }
    // horizon.txt is the game's own settings file; a friend may put `friendsRelay=<host:port>`.
    let dir = game_dir();
    if let Some(list) = horizon_client_settings(&dir, "friendsRelay") {
        if !list.trim().is_empty() {
            return list;
        }
    }
    DEFAULT_RELAY.to_owned()
}

/// A `key=value` line from `horizon.txt`, when the game keeps one.
fn horizon_client_settings(dir: &std::path::Path, key: &str) -> Option<String> {
    let text = std::fs::read_to_string(dir.join("horizon.txt")).ok()?;
    text.lines().find_map(|line| {
        let (k, v) = line.split_once('=')?;
        (k.trim() == key).then(|| v.trim().to_owned())
    })
}

/// Start the presence connection for the loaded profile and roster.
fn start_presence() {
    let (key, sig, name, watching) = with_state(|s| {
        let profile = s.profile.as_ref()?;
        let key = profile.public_key();
        let message = horizon_friends::presence::announce_message(
            &key,
            profile.name(),
            &horizon_friends::presence::Presence::Online,
        );
        let sig = profile.sign(&message);
        let watching = s
            .roster
            .as_ref()
            .map(|r| r.friends().map(|f| f.friend.key.clone()).collect::<Vec<_>>())
            .unwrap_or_default();
        Some((key, sig, profile.name().to_owned(), watching))
    })
    .unwrap_or(([0u8; 32], [0u8; 64], String::new(), Vec::new()));

    let relay = relay();
    let client = horizon_friends::presence_client::PresenceClient::start(
        &relay,
        key,
        sig,
        name,
        horizon_friends::presence::Presence::Online,
        watching,
    )
    .ok();
    let _ = PRESENCE.set(PresenceHandle { client });
}

/// Tell the relay what this player is doing (in a world with guests, or in the menus).
pub fn publish_status(presence: horizon_friends::presence::Presence) {
    if let Some(handle) = PRESENCE.get() {
        if let Some(client) = &handle.client {
            client.set_status(presence);
        }
    }
}

/// Ask the relay about these friends again (after the list changed).
fn refresh_watch() {
    let watching = with_state(|s| {
        s.roster
            .as_ref()
            .map(|r| r.friends().map(|f| f.friend.key.clone()).collect::<Vec<_>>())
            .unwrap_or_default()
    });
    if let Some(handle) = PRESENCE.get() {
        if let Some(client) = &handle.client {
            client.watch(watching);
        }
    }
}

/// The Friends page.
pub struct FriendsPage;

impl Page for FriendsPage {
    fn id(&self) -> &'static str {
        PAGE_ID
    }

    fn title(&self) -> &'static str {
        TITLE
    }

    fn place(&self) -> Place {
        Place::Title
    }

    fn rows(&self, rows: &mut Vec<Row>) {
        ensure_loaded();
        pull_presence();

        let (name, add_text, renaming, name_draft, feedback) = with_state(|s| {
            let name = s.profile.as_ref().map(|p| p.name().to_owned()).unwrap_or_default();
            (
                name,
                s.add_text.clone(),
                s.renaming,
                s.name_draft.clone(),
                s.feedback.clone(),
            )
        });

        rows.push(Row::Heading("horizon.friends.profile"));
        if renaming {
            let can_save = !name_draft.trim().is_empty();
            rows.push(
                Row::field_button("horizon.friends.name_field", name_draft, "horizon.friends.save")
                    .active(can_save),
            );
        } else {
            rows.push(Row::value(name, Some("horizon.friends.rename")));
        }

        rows.push(Row::Space(1));
        rows.push(Row::Heading("horizon.friends.add"));
        let can_add = !add_text.trim().is_empty();
        rows.push(
            Row::field_button("horizon.friends.add_field", add_text, "horizon.friends.add_button")
                .active(can_add),
        );
        rows.push(Row::text(feedback).quiet());

        rows.push(Row::Space(2));
        rows.push(Row::Heading("horizon.friends.list"));
        rows.push(Row::ListBox);

        let entries = with_state(|s| {
            s.roster
                .as_ref()
                .map(|r| {
                    r.friends()
                        .map(|e| {
                            (
                                e.friend.name.clone(),
                                e.friend.bond,
                                e.status.clone(),
                            )
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        });
        if entries.is_empty() {
            rows.push(Row::text("horizon.friends.empty").quiet());
        } else {
            for (name, bond, status) in entries {
                let (key, color) = status_line(&status);
                let mut r = Row::list_row(name, key, color);
                if let Some(world) = in_world(&status) {
                    r = r.in_world(world);
                }
                r = match bond {
                    Bond::Friends => {
                        r.action("horizon.friends.join", status.joinable().is_some())
                    }
                    Bond::Received => r.action("horizon.friends.accept", true),
                    Bond::Sent => r.action("horizon.friends.pending", false),
                };
                rows.push(r.removable(true));
            }
        }
    }

    fn act(&self, row: usize, act: Act) {
        ensure_loaded();
        match act {
            Act::Edit(text) => {
                with_state(|s| {
                    if row == row::NAME {
                        s.name_draft = text;
                    } else if row == row::ADD {
                        s.add_text = text;
                    }
                });
            }
            Act::Submit => {
                // Only the add field submits on Enter; the pseudo's Save is its button.
                if row == row::ADD {
                    add_friend();
                }
            }
            Act::Press | Act::PressBack => {
                if row == row::NAME {
                    toggle_or_save_name(matches!(act, Act::Press));
                } else if row == row::ADD {
                    add_friend();
                } else if row >= row::FRIENDS {
                    let index = row - row::FRIENDS;
                    if matches!(act, Act::PressBack) {
                        remove_friend(index);
                    } else {
                        friend_join_or_accept(index);
                    }
                }
            }
            _ => {}
        }
    }

    fn back(&self) -> &'static str {
        "gui.done"
    }
}

/// Pull the latest presence answers into the roster so the list shows live statuses.
fn pull_presence() {
    let Some(client) = PRESENCE.get().and_then(|h| h.client.as_ref()) else {
        return;
    };
    let snapshot = client.snapshot();
    with_state(|s| {
        let Some(roster) = &mut s.roster else {
            return;
        };
        let mut seen = Vec::new();
        for (hex, presence) in &snapshot {
            if let Some(bytes) = horizon_friends::presence::key_bytes(hex) {
                let status = match &presence.status {
                    horizon_friends::presence::Presence::Online => Status::Online,
                    horizon_friends::presence::Presence::InWorld { world, code } => Status::InWorld {
                        world: world.clone(),
                        code: code.clone(),
                    },
                };
                roster.set_status(&bytes, status);
                seen.push(bytes);
            }
        }
        // Anyone we watch but the relay no longer reports is offline.
        let watching: Vec<String> = roster.friends().map(|e| e.friend.key.clone()).collect();
        for key in &watching {
            if let Some(bytes) = horizon_friends::presence::key_bytes(key) {
                if !seen.contains(&bytes) {
                    roster.set_status(&bytes, Status::Offline);
                }
            }
        }
        let _ = seen;
    });
}

/// The status key the list shows, and its colour.
fn status_line(status: &Status) -> (&'static str, u32) {
    match status {
        Status::InWorld { .. } => ("horizon.friends.status.in_world", IN_WORLD),
        Status::Online => ("horizon.friends.status.online", ONLINE),
        Status::Offline => ("horizon.friends.status.offline", OFFLINE),
        Status::Unknown => ("horizon.friends.status.lookup", LOOKUP),
    }
}

/// The world a friend is in, when they host one.
fn in_world(status: &Status) -> Option<String> {
    match status {
        Status::InWorld { world, .. } => Some(world.clone()),
        _ => None,
    }
}

/// The Friend Code shown on its line: the first two groups and the last, on one line, e.g.
/// `HCMHMZ-35N4-…-NJ50`. The full code is always what Copy puts on the clipboard.
fn short_code(code: &str) -> String {
    let parts: Vec<&str> = code.split('-').filter(|p| !p.is_empty()).collect();
    if parts.len() <= 3 {
        return code.to_owned();
    }
    format!(
        "{}-{}-…-{}",
        parts[0],
        parts[1],
        parts[parts.len() - 1]
    )
}

/// Press on the pseudo line: start renaming (prefilled with the current pseudo) or save it.
fn toggle_or_save_name(pressed: bool) {
    if !pressed {
        return;
    }
    with_state(|s| {
        if !s.renaming {
            s.name_draft = s.profile.as_ref().map(|p| p.name().to_owned()).unwrap_or_default();
            s.renaming = true;
        } else {
            let draft = s.name_draft.trim().to_owned();
            if let Some(profile) = s.profile.as_mut() {
                if profile.set_name(&draft).is_ok() {
                    s.renaming = false;
                }
            }
        }
    });
}

fn add_friend() {
    let text = with_state(|s| s.add_text.clone());
    let text = text.trim().to_owned();
    if text.is_empty() {
        return;
    }
    // A pasted Friend Code still works; otherwise the pseudo is resolved in the
    // Supabase directory to the key that player's device registered.
    let code = if horizon_profile::parse_friend_code(&text).is_some() {
        text
    } else {
        match resolve_pseudo(&text) {
            Ok(code) => code,
            Err(message) => {
                with_state(|s| s.feedback = message);
                return;
            }
        }
    };
    let result = with_state(|s| {
        let Some(profile) = s.profile.clone() else {
            return Err(horizon_roster::RosterError::BadCode);
        };
        let own = profile.public_key();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let Some(roster) = s.roster.as_mut() else {
            return Err(horizon_roster::RosterError::BadCode);
        };
        let result = roster.add_request(&code, own, now).map(|_| ());
        if result.is_ok() {
            let _ = roster.save();
            s.add_text.clear();
            s.feedback.clear();
        }
        result
    });
    if let Err(error) = result {
        with_state(|s| s.feedback = format!("{error}"));
    } else {
        refresh_watch();
    }
}

/// Resolve a pseudo to a Friend Code through the account directory: the
/// `public_key_of` RPC returns the key that player's device registered.
fn resolve_pseudo(pseudo: &str) -> Result<String, String> {
    use horizon_account::{Account, Config, Session};
    let dir = game_dir();
    let config = Config::load(&dir)
        .map_err(|_| "Serveur de comptes indisponible (supabase.toml manquant).".to_owned())?;
    let session = Session::load(&dir)
        .ok_or_else(|| "Connecte-toi d'abord à ton compte Horizon.".to_owned())?;
    let account = Account::new(config);
    match account.public_key_of(&session.access_token, pseudo) {
        Ok(Some(hex)) => {
            let key = horizon_friends::presence::key_bytes(&hex)
                .ok_or_else(|| "Clé publique illisible dans l'annuaire.".to_owned())?;
            Ok(horizon_profile::friend_code(&key))
        }
        Ok(None) => Err(format!("Aucun joueur nommé « {pseudo} ».")),
        Err(error) => Err(format!("Recherche impossible : {error}")),
    }
}

/// Join or accept the friend at display index `index`.
fn friend_join_or_accept(index: usize) {
    let target = with_state(|s| {
        s.roster.as_ref().and_then(|r| {
            r.friends().nth(index).map(|e| {
                (
                    e.friend.key.clone(),
                    e.friend.bond,
                    e.status.joinable().map(str::to_owned),
                )
            })
        })
    });
    let Some((key, bond, join_code)) = target else {
        return;
    };
    match bond {
        Bond::Friends => {
            if let Some(code) = join_code {
                // Join through the ordinary `friend:` address, as Direct Connection does.
                pages::connect(format!("friend:{code}"));
            }
        }
        Bond::Received => {
            if let Some(bytes) = horizon_friends::presence::key_bytes(&key) {
                with_state(|s| {
                    if let Some(roster) = &mut s.roster {
                        roster.accept(&bytes);
                        let _ = roster.save();
                    }
                });
                refresh_watch();
            }
        }
        Bond::Sent => {}
    }
}

/// Remove the friend at display index `index`.
fn remove_friend(index: usize) {
    let key = with_state(|s| {
        s.roster
            .as_ref()
            .and_then(|r| r.friends().nth(index).map(|e| e.friend.key.clone()))
    });
    if let Some(bytes) = key
        .as_deref()
        .and_then(horizon_friends::presence::key_bytes)
    {
        with_state(|s| {
            if let Some(roster) = &mut s.roster {
                roster.remove(&bytes);
                let _ = roster.save();
            }
        });
        refresh_watch();
    }
}

fn copy_to_clipboard(text: &str) {
    // The game's own clipboard is a build-time dependency of the engine, not of a page crate;
    // the OS clipboard through the platform tools is enough here and needs no feature.
    #[cfg(windows)]
    {
        use std::io::Write;
        if let Ok(mut child) = std::process::Command::new("cmd")
            .args(["/C", "clip"])
            .stdin(std::process::Stdio::piped())
            .spawn()
        {
            if let Some(stdin) = child.stdin.as_mut() {
                let _ = stdin.write_all(text.as_bytes());
            }
            let _ = child.wait();
            return;
        }
    }
    let _ = text;
}

/// The hooks crate the game registers: loads the profile and roster and starts presence once the
/// game has started, and publishes `En partie` while a world is shared.
pub struct FriendsUiHooks;

impl Hooks for FriendsUiHooks {
    fn started(&self, game: &Started<'_>) {
        with_state(|s| {
            s.dir = Some(game.game_dir.to_path_buf());
            s.profile = Profile::load_or_create(game.game_dir).ok();
            s.roster = Some(Roster::load(game.game_dir));
        });
        start_presence();
    }

    /// The world is shared with friends: the friends see "En partie sur …".
    fn sharing(&self, shared: Option<(&str, &str)>) {
        match shared {
            Some((world, code)) => publish_status(horizon_friends::presence::Presence::InWorld {
                world: world.to_owned(),
                code: Some(code.to_owned()),
            }),
            None => publish_status(horizon_friends::presence::Presence::Online),
        }
    }
}

/// The page to register.
pub static PAGE: FriendsPage = FriendsPage;
/// The hooks to register.
pub static HOOKS: FriendsUiHooks = FriendsUiHooks;
