//! The friend list, kept on this computer.
//!
//! Each player's identity is an Ed25519 public key ([`horizon_profile`]), shown to players as a
//! Friend Code. A roster entry is one such key with the name the player gave, whether the
//! friendship is agreed yet, and what the friend is doing now. Adding a friend writes a request;
//! the request is sent the next time the two meet over the relay, and either side can accept it
//! from the Friends menu. The file is `friends.json` beside `profile.json`, so a rename of the
//! local player never touches it and a restart keeps every friend.
//!
//! Nothing here reaches the network. The Friends menu fills [`Status`] from the relay's presence
//! answers and asks [`Roster`] to draw the list; the relay client lives in the game.
#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Path, PathBuf};

pub use horizon_profile::{friend_code, parse_friend_code};

/// The file the roster lives in, beside `profile.json`.
pub const FILE: &str = "friends.json";

/// Where a friendship stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Bond {
    /// This player asked; the friend has not answered yet.
    Sent,
    /// The friend asked; this player has not answered yet.
    Received,
    /// Both agreed.
    Friends,
}

/// What a friend is doing right now, as the relay last said.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Status {
    /// The relay has not answered since the roster loaded.
    #[default]
    Unknown,
    /// In a menu, or in a world with no one else.
    Online,
    /// Hosting a world that this player can join: the name is the world's, the code is the
    /// invite code to join it.
    InWorld { world: String, code: Option<String> },
    /// Not connected.
    Offline,
}

impl Status {
    /// The line the Friends menu shows, in the player's language when the game has a table.
    pub fn describe(&self) -> StatusLine {
        match self {
            Status::Unknown => StatusLine::Lookup,
            Status::Online => StatusLine::Online,
            Status::InWorld { world, .. } => StatusLine::InWorld(world.clone()),
            Status::Offline => StatusLine::Offline,
        }
    }

    /// Whether the friend offers a world to join now.
    pub fn joinable(&self) -> Option<&str> {
        match self {
            Status::InWorld { code: Some(code), .. } => Some(code),
            _ => None,
        }
    }
}

/// A status the menu draws as one of its translated lines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StatusLine {
    /// `horizon.friends.status.online`
    Online,
    /// `horizon.friends.status.in_world` with the world's name.
    InWorld(String),
    /// `horizon.friends.status.offline`
    Offline,
    /// `horizon.friends.status.lookup`
    Lookup,
}

/// One person on the list.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Friend {
    /// The friend's public key, 32 bytes, hex in the file.
    pub key: String,
    /// The name the friend gave, at the last sighting.
    pub name: String,
    pub bond: Bond,
    /// When the friendship or request was made, as a Unix time in seconds.
    pub since: u64,
}

impl Friend {
    /// The Friend Code of this person.
    pub fn friend_code(&self) -> String {
        match key_bytes(&self.key) {
            Some(k) => friend_code(&k),
            None => self.key.clone(),
        }
    }

    /// What the list shows for this person: the pseudo they go by, and never a Friend Code.
    /// A person nobody has named yet still gets a label of their own (the start of their code),
    /// so two unnamed friends never read as one row and neither looks missing.
    pub fn code_label(&self) -> String {
        if self.name.is_empty() || looks_like_code(&self.name) {
            let code = self.friend_code();
            let short: String = code.chars().filter(|c| c.is_ascii_alphanumeric()).skip(2).take(6).collect();
            if short.is_empty() {
                "Joueur Horizon".to_owned()
            } else {
                format!("Joueur {short}")
            }
        } else {
            self.name.clone()
        }
    }
    /// Whether this entry still needs a pseudo (a request made from a bare code, before the
    /// relay reported one).
    pub fn needs_name(&self) -> bool {
        self.name.is_empty() || looks_like_code(&self.name)
    }
}

/// Whether `name` is a Friend Code someone typed (or one the old roster stored as a name):
/// `HC` then dash-separated groups of four, at least twice.
pub fn looks_like_code(name: &str) -> bool {
    let name = name.trim();
    if !name.starts_with("HC") || !name.contains('-') {
        return false;
    }
    name.split('-').skip(1).filter(|g| g.len() == 4).count() >= 2
}

/// What the list knows of one friend: the stable entry and the live status.
#[derive(Clone, Debug)]
pub struct Entry {
    pub friend: Friend,
    pub status: Status,
}

/// The roster: every friend, pending or agreed.
#[derive(Clone, Debug, Default)]
pub struct Roster {
    /// The friends, friends first, then requests.
    entries: Vec<Entry>,
    /// Where the roster lives; set when loaded from (or targeted at) a folder.
    path: Option<PathBuf>,
}

/// The on-disk shape: the persistent fields only, the live status always starts Unknown.
#[derive(Default, Serialize, Deserialize)]
struct Disk {
    #[serde(default)]
    friends: Vec<Friend>,
}

/// Why an add or a change was refused.
#[derive(Debug, PartialEq, Eq)]
pub enum RosterError {
    /// The text is not a Friend Code.
    BadCode,
    /// This player's own code.
    SelfAdd,
    /// Already on the list, with what it is.
    Already(Bond),
}

impl std::fmt::Display for RosterError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RosterError::BadCode => write!(f, "not a Friend Code"),
            RosterError::SelfAdd => write!(f, "that is your own Friend Code"),
            RosterError::Already(Bond::Friends) => write!(f, "already a friend"),
            RosterError::Already(_) => write!(f, "a request is already open"),
        }
    }
}
impl std::error::Error for RosterError {}

impl Roster {
    /// The roster in `dir`, empty when there is no file. A file that can't be parsed is kept
    /// aside as `friends.json.bad` and the roster starts empty: a friend list never stops the game.
    pub fn load(dir: &Path) -> Self {
        let path = dir.join(FILE);
        let disk = match std::fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str::<Disk>(&text).unwrap_or_else(|_| {
                let _ = std::fs::rename(&path, dir.join("friends.json.bad"));
                Disk::default()
            }),
            Err(_) => Disk::default(),
        };
        let entries = disk
            .friends
            .into_iter()
            .map(|friend| Entry { friend, status: Status::Unknown })
            .collect();
        Self { entries, path: Some(path) }
    }

    /// An empty roster that saves to `dir`.
    pub fn empty_in(dir: &Path) -> Self {
        Self {
            entries: Vec::new(),
            path: Some(dir.join(FILE)),
        }
    }

    /// Write the roster, creating the folder if needed.
    pub fn save(&self) -> io::Result<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir)?;
        }
        let disk = Disk {
            friends: self.entries.iter().map(|e| e.friend.clone()).collect(),
        };
        let text =
            serde_json::to_string_pretty(&disk).map_err(|e| io::Error::other(e))?;
        std::fs::write(path, text + "\n")
    }

    /// Ask to be a friend of whoever `code` names. A repeat of a code already on the list
    /// changes nothing and reports what it already is.
    pub fn add_request(
        &mut self,
        code: &str,
        own_key: [u8; 32],
        now: u64,
    ) -> Result<(), RosterError> {
        let key = parse_friend_code(code).ok_or(RosterError::BadCode)?;
        if key == own_key {
            return Err(RosterError::SelfAdd);
        }
        if let Some(i) = self.index_of(&key) {
            return Err(RosterError::Already(self.entries[i].friend.bond));
        }
        self.entries.push(Entry {
            friend: Friend {
                key: hex(&key),
                // A request made from a code has no pseudo yet: the relay reports one, and the
                // list says "Joueur Horizon" until then. A code is never shown as a name.
                name: String::new(),
                bond: Bond::Sent,
                since: now,
            },
            status: Status::Unknown,
        });
        Ok(())
    }

    /// Add a friend this player already decided on (from a NameMC-style id or a save import).
    pub fn add_friend(&mut self, key: &[u8; 32], name: &str, now: u64) {
        if let Some(i) = self.index_of(key) {
            self.entries[i].friend.bond = Bond::Friends;
            return;
        }
        self.entries.push(Entry {
            friend: Friend {
                key: hex(key),
                name: name.to_owned(),
                bond: Bond::Friends,
                since: now,
            },
            status: Status::Unknown,
        });
    }

    /// A friend's request arrived over the relay: record it if it is new. Returns whether the
    /// list changed.
    pub fn note_incoming(&mut self, key: &[u8; 32], name: &str, now: u64) -> bool {
        if let Some(i) = self.index_of(key) {
            let mut changed = false;
            // Two players who asked for each other have both agreed: the request that was sent
            // becomes the friendship, so neither side is left holding an unanswered request.
            if self.entries[i].friend.bond == Bond::Sent {
                self.entries[i].friend.bond = Bond::Friends;
                changed = true;
            }
            // A name the friend chose replaces the code placeholder.
            if !name.is_empty() && self.entries[i].friend.name != name {
                self.entries[i].friend.name = name.to_owned();
                changed = true;
            }
            return changed;
        }
        self.entries.push(Entry {
            friend: Friend {
                key: hex(key),
                name: if name.is_empty() { friend_code(key) } else { name.to_owned() },
                bond: Bond::Received,
                since: now,
            },
            status: Status::Offline,
        });
        true
    }

    /// Agree to a request, from either side.
    pub fn accept(&mut self, key: &[u8; 32]) -> bool {
        match self.index_of(key) {
            Some(i) => {
                self.entries[i].friend.bond = Bond::Friends;
                true
            }
            None => false,
        }
    }

    /// Remove a friend or a request.
    pub fn remove(&mut self, key: &[u8; 32]) -> bool {
        match self.index_of(key) {
            Some(i) => {
                self.entries.remove(i);
                true
            }
            None => false,
        }
    }

    /// Replace a friend's live status from a relay answer.
    /// Give an entry the pseudo its player goes by: the directory answer, or the name the relay
    /// announced. Returns whether the list changed.
    pub fn set_name(&mut self, key: &[u8; 32], name: &str) -> bool {
        let name = name.trim();
        if name.is_empty() || looks_like_code(name) {
            return false;
        }
        let Some(i) = self.index_of(key) else {
            return false;
        };
        if self.entries[i].friend.name == name {
            return false;
        }
        name.clone_into(&mut self.entries[i].friend.name);
        true
    }

    pub fn set_status(&mut self, key: &[u8; 32], status: Status) -> bool {
        match self.index_of(key) {
            Some(i) => {
                let changed = self.entries[i].status != status;
                self.entries[i].status = status;
                changed
            }
            None => false,
        }
    }

    /// Everyone the list shows, friends first in name order, then requests.
    pub fn display_order(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.entries.len()).collect();
        order.sort_by(|&a, &b| {
            let rank = |bond: Bond| match bond {
                Bond::Friends => 0,
                Bond::Received => 1,
                Bond::Sent => 2,
            };
            rank(self.entries[a].friend.bond)
                .cmp(&rank(self.entries[b].friend.bond))
                .then_with(|| {
                    self.entries[a].friend.name.to_lowercase().cmp(&self.entries[b].friend.name.to_lowercase())
                })
        });
        order
    }

    /// The people whose code or name matches `query` (case-insensitive).
    pub fn search(&self, query: &str) -> Vec<usize> {
        let q = query.trim();
        if q.is_empty() {
            return Vec::new();
        }
        let as_code = parse_friend_code(q);
        let lower = q.to_lowercase();
        (0..self.entries.len())
            .filter(|&i| {
                if let Some(code) = as_code {
                    if key_bytes(&self.entries[i].friend.key) == Some(code) {
                        return true;
                    }
                }
                self.entries[i].friend.name.to_lowercase().contains(&lower)
            })
            .collect()
    }

    /// The agreed friends only.
    pub fn friends(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(|e| e.friend.bond == Bond::Friends)
    }

    /// Requests waiting on this player.
    pub fn incoming(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(|e| e.friend.bond == Bond::Received)
    }

    /// A friend's key living on the list (whose key may be this player's, checked elsewhere).
    pub fn is_friend(&self, key: &[u8; 32]) -> bool {
        self.index_of(key).is_some_and(|i| self.entries[i].friend.bond == Bond::Friends)
    }

    pub fn entry(&self, i: usize) -> Option<&Entry> {
        self.entries.get(i)
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    fn index_of(&self, key: &[u8; 32]) -> Option<usize> {
        let target = hex(key);
        self.entries
            .iter()
            .position(|e| e.friend.key.eq_ignore_ascii_case(&target))
    }
}

fn key_bytes(hex_key: &str) -> Option<[u8; 32]> {
    if hex_key.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, chunk) in hex_key.as_bytes().chunks(2).enumerate() {
        out[i] = u8::from_str_radix(std::str::from_utf8(chunk).ok()?, 16).ok()?;
    }
    Some(out)
}

fn hex(bytes: &[u8; 32]) -> String {
    let mut s = String::with_capacity(64);
    for b in bytes {
        s.push_str(&format!("{b:02x}"));
    }
    s
}
#[cfg(test)]
mod tests {
    use super::*;

    fn dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("horizon-roster-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn keys(n: u8) -> [u8; 32] {
        [n; 32]
    }

    /// A profile whose key is derived from `n`, so the code and the key in a test agree.
    fn profile_of(n: u8) -> horizon_profile::Profile {
        let mut seed = [0u8; 32];
        seed[0] = n;
        seed[31] = n ^ 0x5a;
        horizon_profile::Profile::from_seed_for_tests(&format!("Gen{n}"), seed)
    }

    fn code_of(n: u8) -> String {
        profile_of(n).friend_code()
    }

    #[test]
    fn adding_a_code_makes_a_request_and_round_trips() {
        let d = dir("add");
        let mut r = Roster::empty_in(&d);
        r.add_request(&code_of(1), keys(0), 1000).unwrap();
        assert_eq!(r.entries[0].friend.bond, Bond::Sent);
        r.save().unwrap();
        let again = Roster::load(&d);
        assert_eq!(again.len(), 1);
        assert_eq!(again.entries[0].friend.bond, Bond::Sent);
        assert_eq!(again.entries[0].status, Status::Unknown);
    }

    #[test]
    fn self_add_refused() {
        let mut r = Roster::empty_in(&dir("self"));
        let p = horizon_profile::Profile::new("Gen1").unwrap();
        let key = p.public_key();
        assert_eq!(r.add_request(&p.friend_code(), key, 1).map(|_| ()), Err(RosterError::SelfAdd));
    }

    #[test]
    fn bad_code_refused() {
        let mut r = Roster::empty_in(&dir("bad"));
        assert_eq!(r.add_request("not-a-code", keys(0), 1).map(|_| ()), Err(RosterError::BadCode));
        assert_eq!(r.add_request("HC0000-", keys(0), 1).map(|_| ()), Err(RosterError::BadCode));
    }

    #[test]
    fn requests_accept_and_remove() {
        let mut r = Roster::empty_in(&dir("acc"));
        r.add_request(&code_of(5), keys(0), 1).unwrap();
        let key = profile_of(5).public_key();
        assert!(r.accept(&key));
        assert_eq!(r.entries[0].friend.bond, Bond::Friends);
        assert!(r.remove(&key));
        assert!(r.is_empty());
    }

    #[test]
    fn searching_finds_by_name_and_code() {
        let mut r = Roster::empty_in(&dir("search"));
        let p = horizon_profile::Profile::new("Alice").unwrap();
        let key = p.public_key();
        r.note_incoming(&key, "Alice", 1);
        r.accept(&key);
        assert_eq!(r.search("ali").len(), 1);
        assert_eq!(r.search(&p.friend_code()).len(), 1);
        assert_eq!(r.search("zzz").len(), 0);
    }

    #[test]
    fn status_updates_are_seen_and_saved_on_friends_only() {
        let mut r = Roster::empty_in(&dir("status"));
        let p = horizon_profile::Profile::new("Alice").unwrap();
        let key = p.public_key();
        r.note_incoming(&key, "Alice", 1);
        r.accept(&key);
        assert!(r.set_status(&key, Status::InWorld { world: "Monde".into(), code: Some("K7QM-3XPD".into()) }));
        assert_eq!(r.entries[0].status.describe(), StatusLine::InWorld("Monde".into()));
        assert_eq!(r.entries[0].status.joinable(), Some("K7QM-3XPD"));
        // Friends first, then requests.
        r.add_request(&code_of(6), keys(2), 2).unwrap();
        let order = r.display_order();
        assert_eq!(r.entries[order[0]].friend.bond, Bond::Friends);
        assert_eq!(r.entries[order[1]].friend.bond, Bond::Sent);
        // The live status is not persisted: a reload starts Unknown.
        r.save().unwrap();
        let again = Roster::load(&dir("status"));
        assert!(again.entries.iter().all(|e| e.status == Status::Unknown));
    }

    #[test]
    fn incoming_sets_name_and_bond() {
        let mut r = Roster::empty_in(&dir("incoming"));
        let p = horizon_profile::Profile::new("Bob").unwrap();
        let key = p.public_key();
        assert!(r.note_incoming(&key, "Bob", 5));
        assert_eq!(r.entries[0].friend.bond, Bond::Received);
        assert!(r.is_friend(&key) == false);
        r.accept(&key);
        assert!(r.is_friend(&key));
    }
}
