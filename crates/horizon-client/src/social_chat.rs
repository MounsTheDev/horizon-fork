//! Messages between friends: the history each conversation keeps on this computer, and the
//! messages in flight over the relay.
//!
//! The relay already carries short notes between two players (a friend request, its answer).
//! A message is one of those notes with a `msg:` prefix, so a conversation needs no new
//! protocol: the relay is a mailbox, the message arrives when the friend is next online, and
//! the history stays here, in the player's own folder.
//!
//! Everything is plain files: `social/<friend key>.json`, one array of [`Message`]s. A
//! conversation is never sent anywhere but to that friend, and never leaves this computer.

use std::path::{Path, PathBuf};

/// The folder holding every conversation, beside the roster.
const DIR: &str = "social";

/// How many messages a conversation keeps: the oldest go first.
const KEEP: usize = 200;

/// The longest message sent: the relay's line limit is 4096 bytes, and the note carries its own
/// envelope, so a message stays well under it.
pub const MAX_LEN: usize = 400;

/// One line of a conversation.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Message {
    /// Seconds since the epoch, from this computer's clock.
    pub at: u64,
    /// Written by this player.
    pub mine: bool,
    pub text: String,
    /// The name of a file sent with the message, when it carries one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
}

/// The root the conversations live under, given the game folder.
pub fn dir(game_dir: &Path) -> PathBuf {
    game_dir.join(DIR)
}

fn file(game_dir: &Path, key_hex: &str) -> PathBuf {
    dir(game_dir).join(format!("{key_hex}.json"))
}

/// A conversation, oldest first. An unreadable or absent file is an empty conversation, never an
/// error: a chat that cannot load must not stop the page from drawing.
pub fn history(game_dir: &Path, key_hex: &str) -> Vec<Message> {
    let Ok(text) = std::fs::read_to_string(file(game_dir, key_hex)) else {
        return Vec::new();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

/// The conversation of every friend, read once.
pub fn all(game_dir: &Path, keys: &[String]) -> std::collections::HashMap<String, Vec<Message>> {
    keys.iter()
        .map(|key| (key.clone(), history(game_dir, key)))
        .collect()
}

/// Add one line to a conversation, and write the file back. The last [`KEEP`] messages stay.
fn append(game_dir: &Path, key_hex: &str, message: Message) {
    let _ = std::fs::create_dir_all(dir(game_dir));
    let mut messages = history(game_dir, key_hex);
    messages.push(message);
    if messages.len() > KEEP {
        let drop = messages.len() - KEEP;
        messages.drain(..drop);
    }
    if let Ok(text) = serde_json::to_string_pretty(&messages) {
        let _ = std::fs::write(file(game_dir, key_hex), text);
    }
}

/// The last message each conversation showed, so the menu can count what is new.
const SEEN: &str = "seen.json";

fn seen_file(game_dir: &Path) -> PathBuf {
    dir(game_dir).join(SEEN)
}

fn seen(game_dir: &Path) -> std::collections::HashMap<String, u64> {
    std::fs::read_to_string(seen_file(game_dir))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// This conversation is on screen: everything it holds has been read.
pub fn mark_seen(game_dir: &Path, key_hex: &str) {
    let mut marks = seen(game_dir);
    let at = now_unix();
    if marks.get(key_hex).is_some_and(|last| *last >= at) {
        return;
    }
    marks.insert(key_hex.to_owned(), at);
    let _ = std::fs::create_dir_all(dir(game_dir));
    if let Ok(text) = serde_json::to_string_pretty(&marks) {
        let _ = std::fs::write(seen_file(game_dir), text);
    }
}

/// How many messages are waiting to be read, over every conversation. Read from the files, and
/// kept for two seconds: the main menu asks on each frame.
pub fn unread_count(game_dir: &Path) -> usize {
    use std::sync::Mutex;
    use std::sync::OnceLock;
    static CACHE: OnceLock<Mutex<Option<(std::time::Instant, usize)>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(None));
    if let Ok(guard) = cache.lock()
        && let Some((at, count)) = *guard
        && at.elapsed().as_secs_f32() < 2.0
    {
        return count;
    }
    let marks = seen(game_dir);
    let mut total = 0;
    if let Ok(entries) = std::fs::read_dir(dir(game_dir)) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let Some(key) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            if key == "seen" {
                continue;
            }
            let last = marks.get(key).copied().unwrap_or(0);
            total += history(game_dir, key)
                .iter()
                .filter(|message| !message.mine && message.at > last)
                .count();
        }
    }
    if let Ok(mut guard) = cache.lock() {
        *guard = Some((std::time::Instant::now(), total));
    }
    total
}

/// The largest file a note-carrying relay can move. The relay queues a bounded number of notes
/// per player, so a file is kept small instead of filling that queue.
pub const MAX_FILE: usize = 32 * 1024;

/// How many file bytes one note carries: base64 makes 4 characters of every 3 bytes, and a
/// relay line holds 4096.
const CHUNK: usize = 900;

/// The folder the received files land in.
pub fn files_dir(game_dir: &Path) -> PathBuf {
    dir(game_dir).join("files")
}

/// A file on its way in: the chunks that arrived, and how many were announced.
struct Partial {
    chunks: Vec<Option<Vec<u8>>>,
}

static ASSEMBLY: std::sync::Mutex<Option<std::collections::HashMap<String, Partial>>> =
    std::sync::Mutex::new(None);

fn assembly() -> std::sync::MutexGuard<'static, Option<std::collections::HashMap<String, Partial>>> {
    ASSEMBLY.lock().unwrap_or_else(|e| e.into_inner())
}

/// A name a file can keep on the other side: no separator, no colon (the note's own one).
fn safe_name(name: &str) -> String {
    let kept: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ' '))
        .take(48)
        .collect();
    if kept.trim().is_empty() {
        "fichier".to_owned()
    } else {
        kept
    }
}

/// Send a file to a friend: kept here, then carried to the other side one note at a time.
pub fn attach(game_dir: &Path, key_hex: &str, path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("Lecture impossible: {e}"))?;
    if bytes.len() > MAX_FILE {
        return Err(format!(
            "Trop lourd ({} Ko, {} Ko au plus).",
            bytes.len() / 1024,
            MAX_FILE / 1024
        ));
    }
    let name = safe_name(
        path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("fichier"),
    );
    append(
        game_dir,
        key_hex,
        Message {
            at: now_unix(),
            mine: true,
            file: Some(name.clone()),
            text: String::new(),
        },
    );
    let total = bytes.len().div_ceil(CHUNK).max(1);
    for (index, chunk) in bytes.chunks(CHUNK).enumerate() {
        let note = format!("file:{name}:{}/{total}:{}", index + 1, encode(chunk));
        crate::social_hub::note_send(key_hex, &note);
    }
    Ok(name)
}

/// A note from the relay that belongs to the conversation: a message, or one piece of a file.
pub fn receive_note(game_dir: &Path, key_hex: &str, text: &str) -> bool {
    if let Some(message) = from_wire(text) {
        return receive(game_dir, key_hex, &format!("msg:{message}"));
    }
    let Some(rest) = text.strip_prefix("file:") else {
        return false;
    };
    let mut parts = rest.splitn(3, ':');
    let (Some(name), Some(count), Some(payload)) = (parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    let mut numbers = count.split('/');
    let (Some(index), Some(total)) = (numbers.next(), numbers.next()) else {
        return false;
    };
    let (Ok(index), Ok(total)) = (index.parse::<usize>(), total.parse::<usize>()) else {
        return false;
    };
    if total == 0 || index == 0 || index > total {
        return false;
    }
    let Some(bytes) = decode(payload) else {
        return false;
    };
    let name = safe_name(name);
    let slot = format!("{key_hex}/{name}");
    let complete = {
        let mut guard = assembly();
        let map = guard.get_or_insert_with(std::collections::HashMap::new);
        let entry = map.entry(slot.clone()).or_insert_with(|| Partial {
            chunks: vec![None; total],
        });
        if entry.chunks.len() != total {
            entry.chunks = vec![None; total];
        }
        entry.chunks[index - 1] = Some(bytes);
        if entry.chunks.iter().all(|chunk| chunk.is_some()) {
            let mut whole = Vec::new();
            for chunk in entry.chunks.iter().flatten() {
                whole.extend_from_slice(chunk);
            }
            map.remove(&slot);
            Some(whole)
        } else {
            None
        }
    };
    let Some(whole) = complete else {
        return false;
    };
    if whole.len() > MAX_FILE {
        return false;
    }
    let _ = std::fs::create_dir_all(files_dir(game_dir));
    let mut target = files_dir(game_dir).join(&name);
    // A name already taken keeps both files: the second one is numbered.
    let mut count = 2;
    while target.exists() {
        let stem = name.rsplit_once('.').map(|(stem, ext)| (stem.to_owned(), format!(".{ext}")));
        target = match stem {
            Some((stem, ext)) => files_dir(game_dir).join(format!("{stem} ({count}){ext}")),
            None => files_dir(game_dir).join(format!("{name} ({count})")),
        };
        count += 1;
    }
    let stored = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(&name)
        .to_owned();
    let _ = std::fs::write(&target, &whole);
    append(
        game_dir,
        key_hex,
        Message {
            at: now_unix(),
            mine: false,
            text: String::new(),
            file: Some(stored),
        },
    );
    true
}

/// Base64, so a file survives the relay's text lines.
fn encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let packed = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(TABLE[(packed >> 18) as usize & 63] as char);
        out.push(TABLE[(packed >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            TABLE[(packed >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[packed as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

fn decode(text: &str) -> Option<Vec<u8>> {
    let value = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => (c - b'A') as u32,
            b'a'..=b'z' => (c - b'a') as u32 + 26,
            b'0'..=b'9' => (c - b'0') as u32 + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        })
    };
    let bytes: Vec<u8> = text
        .bytes()
        .filter(|c| *c != b'=' && *c != b'\n')
        .collect();
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    for group in bytes.chunks(4) {
        let mut packed = 0u32;
        for (i, byte) in group.iter().enumerate() {
            packed |= value(*byte)? << (18 - 6 * i);
        }
        out.push((packed >> 16) as u8);
        if group.len() > 2 {
            out.push((packed >> 8) as u8);
        }
        if group.len() > 3 {
            out.push(packed as u8);
        }
    }
    Some(out)
}

/// The message as the relay carries it: a note with this prefix.
pub fn wire_text(text: &str) -> String {
    let mut kept: String = text.chars().take(MAX_LEN).collect();
    // A newline would end the relay's line early.
    kept.retain(|c| c != '\n' && c != '\r');
    format!("msg:{kept}")
}

/// The message in a note, when the note is one.
pub fn from_wire(text: &str) -> Option<&str> {
    text.strip_prefix("msg:")
}

/// Send a message to a friend: kept here first, so the page shows it at once, then handed to the
/// relay, which delivers it when the friend is next seen.
pub fn send(game_dir: &Path, key_hex: &str, text: &str) -> bool {
    let text = text.trim();
    if text.is_empty() {
        return false;
    }
    let at = now_unix();
    let trimmed: String = text.chars().take(MAX_LEN).collect();
    append(
        game_dir,
        key_hex,
        Message {
            at,
            mine: true,
            text: trimmed.clone(),
            file: None,
        },
    );
    crate::social_hub::note_send(key_hex, &wire_text(&trimmed));
    true
}

/// Keep a message a friend sent, from the note the relay delivered.
pub fn receive(game_dir: &Path, key_hex: &str, text: &str) -> bool {
    let Some(message) = from_wire(text) else {
        return false;
    };
    if message.is_empty() {
        return false;
    }
    append(
        game_dir,
        key_hex,
        Message {
            at: now_unix(),
            mine: false,
            text: message.to_owned(),
            file: None,
        },
    );
    true
}

/// The clock the rest of the menu uses.
fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// A message's hour, as the conversation shows it: `18:42`, from the local clock.
pub fn clock(at: u64) -> String {
    let since_midnight = at % 86_400;
    let hours = since_midnight / 3_600;
    let minutes = (since_midnight % 3_600) / 60;
    // The offset the system reports, so the hour is the player's, not UTC's.
    let offset = local_offset_seconds();
    let shifted = (since_midnight as i64 + offset).rem_euclid(86_400) as u64;
    let (hours, minutes) = if offset == 0 {
        (hours, minutes)
    } else {
        (shifted / 3_600, (shifted % 3_600) / 60)
    };
    format!("{hours:02}:{minutes:02}")
}

/// The system's offset from UTC in seconds, or 0 when it cannot be read.
fn local_offset_seconds() -> i64 {
    // `date +%z` is the one offset source this crate already relies on elsewhere; reading the
    // file the system keeps would need a dependency for one number.
    let Ok(out) = std::process::Command::new("date").arg("+%z").output() else {
        return 0;
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let text = text.trim();
    let (sign, rest) = match text.split_at(1.min(text.len())) {
        ("-", rest) => (-1, rest),
        (_, rest) => (1, rest),
    };
    if rest.len() < 4 {
        return 0;
    }
    let hours: i64 = rest[..2].parse().unwrap_or(0);
    let minutes: i64 = rest[2..4].parse().unwrap_or(0);
    sign * (hours * 3_600 + minutes * 60)
}
