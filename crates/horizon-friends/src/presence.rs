//! Presence over the relay: who is online, and who has a world open to join.
//!
//! A player keeps one *presence connection* to the relay for the whole session. On it the
//! player announces the Ed25519 public key that names them (the Friend Code's own key), plus
//! what they are doing now: in a menu, or hosting a world with an invite code. The relay keeps
//! that answer, keyed by the public key, for as long as the connection lives, and answers a
//! [`ToRelay::Watch`] with the status of every key asked about. So the Friends menu learns a
//! friend's status without either player reaching the other, and the host's own invite code
//! travels with the status: "Rejoindre" is one press and no typing.
//!
//! The relay learns the player's addresses and what they are doing; it never learns a code's
//! secret (that stays between the host and its guests, see `crypto`), and it cannot join a world.
//!
//! Wire shape (one JSON object per line, like the rest of the relay protocol):
//!
//! ```text
//! -> {"op":"presence","v":1,"key":"<64 hex>","sig":"<128 hex>","name":"Alice","status":{...}}
//! <- {"op":"presence_ok"}
//! -> {"op":"watch","keys":["<64 hex>", ...]}
//! <- {"op":"seen","entries":[{"key":"...","name":"...","status":{...}}]}   // absent = offline
//! ```

use serde::{Deserialize, Serialize};

/// What a player says they are doing, seen by their friends.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Presence {
    /// In the menus, or in a world they are not sharing.
    #[default]
    Online,
    /// Hosting a world; guests join with `code`.
    InWorld {
        /// The world's name, as the player named it.
        world: String,
        /// The invite code a guest dials, when the host is sharing one.
        code: Option<String>,
    },
}

/// One person's line in a relay answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seen {
    /// The public key, 64 lowercase hex characters.
    pub key: String,
    /// The name the player gave.
    pub name: String,
    pub status: Presence,
}

/// Encode a public key as the 64 lowercase hex characters the protocol uses.
pub fn key_hex(key: &[u8; 32]) -> String {
    let mut s = String::with_capacity(64);
    for b in key {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

/// Decode those 64 hex characters.
pub fn key_bytes(hex: &str) -> Option<[u8; 32]> {
    if hex.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, chunk) in hex.as_bytes().chunks(2).enumerate() {
        out[i] = u8::from_str_radix(std::str::from_utf8(chunk).ok()?, 16).ok()?;
    }
    Some(out)
}

/// The bytes a presence announcement signs: the key, the name and the status, so the relay
/// (and anyone watching) cannot change what a player says they are doing.
pub fn announce_message(key: &[u8; 32], name: &str, presence: &Presence) -> Vec<u8> {
    let mut msg = Vec::with_capacity(128);
    msg.extend_from_slice(b"horizon-presence-v1\n");
    msg.extend_from_slice(key_hex(key).as_bytes());
    msg.push(b'\n');
    msg.extend_from_slice(name.as_bytes());
    msg.push(b'\n');
    match presence {
        Presence::Online => msg.extend_from_slice(b"online"),
        Presence::InWorld { world, code } => {
            msg.extend_from_slice(b"in_world\n");
            msg.extend_from_slice(world.as_bytes());
            msg.push(b'\n');
            msg.extend_from_slice(code.as_deref().unwrap_or("").as_bytes());
        }
    }
    msg
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_hex_round_trips() {
        let key = [0xab_u8; 32];
        let hex = key_hex(&key);
        assert_eq!(hex.len(), 64);
        assert_eq!(key_bytes(&hex), Some(key));
        assert_eq!(key_bytes("abc"), None);
    }

    #[test]
    fn presence_is_tagged_json() {
        let online = serde_json::to_string(&Presence::Online).unwrap();
        assert_eq!(online, r#"{"state":"online"}"#);
        let in_world = Presence::InWorld { world: "Monde".into(), code: Some("K7QM-3XPD".into()) };
        let json = serde_json::to_string(&in_world).unwrap();
        assert!(json.contains("in_world") && json.contains("Monde"));
        let back: Presence = serde_json::from_str(&json).unwrap();
        assert_eq!(back, in_world);
    }

    #[test]
    fn a_signed_message_covers_the_status() {
        let key = [1u8; 32];
        let a = announce_message(&key, "Alice", &Presence::Online);
        let b = announce_message(&key, "Alice", &Presence::InWorld { world: "x".into(), code: None });
        assert_ne!(a, b);
    }
}
