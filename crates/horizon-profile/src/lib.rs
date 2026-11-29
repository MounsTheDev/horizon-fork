//! The player's own identity, kept on this computer and nowhere else.
//!
//! A fork of Horizon plays without a Microsoft, Xbox Live or Mojang account. What it needs
//! instead is a stable name, a random UUID v4 and an Ed25519 key pair, made on first launch and
//! kept in `profile.json` in the game folder. The name can be changed at any time, by the
//! launcher or the Friends menu. The key pair turns the public key into the player's Friend Code
//! (`friendcode`), which is what a friend adds to reach this player without a directory server
//! in the middle. Nothing here talks to a network.
//!
//! ```
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! use horizon_profile::Profile;
//! let dir = std::env::temp_dir().join("horizon-profile-doc");
//! let profile = Profile::load_or_create(&dir)?;
//! assert!(!profile.name().is_empty());
//! assert!(profile.friend_code().starts_with("HC"));
//! # Ok(()) }
//! ```
#![forbid(unsafe_code)]

use ed25519_dalek::{SigningKey, VerifyingKey};
use rand_core::{OsRng, RngCore};
use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Path, PathBuf};

/// The file the profile lives in, beside `options.txt`.
pub const FILE: &str = "profile.json";
/// What a new profile is called before the player changes it.
const DEFAULT_NAME: &str = "Player";
/// The most characters a name may have (vanilla's own limit is 16).
pub const MAX_NAME: usize = 16;

/// The player's identity on this computer.
#[derive(Clone)]
pub struct Profile {
    data: Data,
    /// The file it was read from, so [`Profile::save`] writes it back there.
    path: PathBuf,
}

/// The on-disk shape. The key pair is the 32-byte Ed25519 seed; the public key is derived.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Data {
    /// The name players see. Free to change at any time.
    name: String,
    /// A random UUID v4, as canonical text with dashes.
    uuid: String,
    /// The Ed25519 seed, hex. Its public key is this profile's Friend Code.
    secret_key: String,
}

/// Why a profile could not be read or made.
#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    /// A `profile.json` that isn't a profile.
    Malformed(String),
    /// A name that isn't valid for this game.
    BadName(String),
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Io(e) => write!(f, "{e}"),
            Error::Malformed(m) => write!(f, "profile.json is not a profile: {m}"),
            Error::BadName(n) => write!(f, "not a valid player name: {n:?}"),
        }
    }
}
impl std::error::Error for Error {}
impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::Io(e)
    }
}

impl Profile {
    /// The profile in `dir`, made and saved there when there is none. A malformed file is
    /// replaced with a fresh profile rather than blocking the game; the broken file is kept
    /// beside it as `profile.json.bad` so nothing a player typed is lost silently.
    pub fn load_or_create(dir: &Path) -> Result<Self, Error> {
        let path = dir.join(FILE);
        match Self::load(dir) {
            Ok(profile) => Ok(profile),
            Err(Error::Io(e)) if e.kind() == io::ErrorKind::NotFound => {
                let profile = Self {
                    data: Data::fresh(default_name()),
                    path,
                };
                profile.save()?;
                Ok(profile)
            }
            Err(Error::Malformed(_)) => {
                let _ = std::fs::rename(&path, dir.join("profile.json.bad"));
                let profile = Self {
                    data: Data::fresh(default_name()),
                    path,
                };
                profile.save()?;
                Ok(profile)
            }
            Err(e) => Err(e),
        }
    }

    /// The profile in `dir`, or [`Error::Io`] with `NotFound` when there is none.
    pub fn load(dir: &Path) -> Result<Self, Error> {
        let path = dir.join(FILE);
        let text = std::fs::read_to_string(&path)?;
        let data: Data =
            serde_json::from_str(&text).map_err(|e| Error::Malformed(e.to_string()))?;
        data.check()?;
        Ok(Self { data, path })
    }

    /// A new profile, not yet saved.
    pub fn new(name: &str) -> Result<Self, Error> {
        validate_name(name)?;
        Ok(Self {
            data: Data::fresh(name.to_owned()),
            path: PathBuf::from(FILE),
        })
    }

    /// A profile whose Ed25519 seed is `seed`, for tests that need a known key. Not for
    /// anything else: a real profile's key comes from the OS random generator.
    #[doc(hidden)]
    pub fn from_seed_for_tests(name: &str, seed: [u8; 32]) -> Self {
        let signing = SigningKey::from_bytes(&seed);
        Self {
            data: Data {
                name: name.to_owned(),
                uuid: new_uuid_v4(&mut OsRng),
                secret_key: hex(&signing.to_bytes()),
            },
            path: PathBuf::from(FILE),
        }
    }

    /// Write the profile to its file, creating the folder if needed.
    pub fn save(&self) -> Result<(), Error> {
        if let Some(dir) = self.path.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir)?;
        }
        let text = serde_json::to_string_pretty(&self.data).map_err(|e| Error::Io(io::Error::other(e)))?;
        std::fs::write(&self.path, text + "\n")?;
        Ok(())
    }

    /// The name players see.
    pub fn name(&self) -> &str {
        &self.data.name
    }

    /// Change the name and save. The UUID and the key pair stay: a friend who added this
    /// player keeps reaching the same identity after a rename.
    pub fn set_name(&mut self, name: &str) -> Result<(), Error> {
        validate_name(name)?;
        self.data.name = name.to_owned();
        self.save()
    }

    /// The profile's random UUID v4, canonical text.
    pub fn uuid(&self) -> &str {
        &self.data.uuid
    }

    /// The same UUID as the 128-bit number the protocol uses.
    pub fn uuid_u128(&self) -> Option<u128> {
        parse_uuid(self.data.uuid.as_str())
    }

    /// The public key, 32 bytes.
    pub fn public_key(&self) -> [u8; 32] {
        self.signing_key().verifying_key().to_bytes()
    }

    /// The Friend Code: the public key as `HC` followed by 26 Crockford base32 symbols in
    /// groups of 4 (`HC7K-QM3X-PD...`). Share it, and a friend adds this player by it.
    pub fn friend_code(&self) -> String {
        friend_code(&self.public_key())
    }

    /// The Ed25519 signing key, for signing a handshake or an invite.
    pub fn signing_key(&self) -> SigningKey {
        let seed = self.seed();
        SigningKey::from_bytes(&seed)
    }

    /// The verifying key of the same pair.
    pub fn verifying_key(&self) -> VerifyingKey {
        self.signing_key().verifying_key()
    }

    /// Sign `message` with this profile's key.
    pub fn sign(&self, message: &[u8]) -> [u8; 64] {
        use ed25519_dalek::Signer;
        self.signing_key().sign(message).to_bytes()
    }

    fn seed(&self) -> [u8; 32] {
        let mut seed = [0u8; 32];
        for (i, byte) in seed.iter_mut().enumerate() {
            let pair = &self.data.secret_key[i * 2..i * 2 + 2];
            *byte = u8::from_str_radix(pair, 16).unwrap_or(0);
        }
        seed
    }
}

impl Data {
    fn fresh(name: String) -> Self {
        let mut rng = OsRng;
        let mut seed = [0u8; 32];
        rng.fill_bytes(&mut seed);
        // Canonicalise through the key type so a saved profile always holds a real key.
        let signing = SigningKey::from_bytes(&seed);
        Self {
            name,
            uuid: new_uuid_v4(&mut rng),
            secret_key: hex(&signing.to_bytes()),
        }
    }

    fn check(&self) -> Result<(), Error> {
        if self.secret_key.len() != 64 || hex_decode_32(&self.secret_key).is_none() {
            return Err(Error::Malformed("secret_key is not 64 hex characters".into()));
        }
        if parse_uuid(&self.uuid).is_none() {
            return Err(Error::Malformed("uuid is not a UUID".into()));
        }
        if self.name.trim().is_empty() || self.name.chars().count() > MAX_NAME {
            return Err(Error::Malformed("name is empty or too long".into()));
        }
        Ok(())
    }
}

/// A valid player name, or [`Error::BadName`].
pub fn validate_name(name: &str) -> Result<(), Error> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.chars().count() > MAX_NAME {
        return Err(Error::BadName(name.to_owned()));
    }
    if trimmed != name {
        return Err(Error::BadName(name.to_owned()));
    }
    // Vanilla's `StringUtil.isValidPlayerName`: letters, digits and a few symbols.
    let ok = name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'));
    if ok { Ok(()) } else { Err(Error::BadName(name.to_owned())) }
}

/// `Player` and a few digits, so two first launches differ and vanilla's `"Player" + n` is not
/// what every player is called.
fn default_name() -> String {
    let mut rng = OsRng;
    let n = rng.next_u32() % 100_000;
    format!("{DEFAULT_NAME}{n:05}")
}

/// A random UUID v4 in canonical text (`xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx`).
pub fn new_uuid_v4(rng: &mut impl RngCore) -> String {
    let mut b = [0u8; 16];
    rng.fill_bytes(&mut b);
    b[6] = (b[6] & 0x0f) | 0x40; // version 4
    b[8] = (b[8] & 0x3f) | 0x80; // RFC 4122 variant
    let u = u128::from_be_bytes(b);
    format!(
        "{:08x}-{:04x}-{:04x}-{:04x}-{:012x}",
        u >> 96,
        (u >> 80) & 0xffff,
        (u >> 64) & 0xffff,
        (u >> 48) & 0xffff,
        u & 0xffff_ffff_ffff
    )
}

/// A UUID with or without dashes as its 128-bit number.
pub fn parse_uuid(text: &str) -> Option<u128> {
    let hex: String = text.chars().filter(|c| *c != '-').collect();
    (hex.len() == 32).then(|| u128::from_str_radix(&hex, 16).ok()).flatten()
}

/// Crockford base32, as invite codes use it: digits and letters without I, L, O and U.
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// The Friend Code of a public key: `HC` then the key's 52 Crockford symbols (256 bits in 51
/// symbols and 1 bit of padding), in groups of four: `HC7KQM-3XPD-…`. Short enough to read out
/// and long enough to name a 256-bit key without a directory.
pub fn friend_code(public_key: &[u8; 32]) -> String {
    let mut text = String::with_capacity(60);
    text.push_str("HC");
    let mut acc: u32 = 0;
    let mut acc_bits = 0u32;
    let mut count = 0u32;
    let push = |text: &mut String, v: usize, count: &mut u32| {
        if *count > 0 && *count % 4 == 0 {
            text.push('-');
        }
        text.push(char::from(ALPHABET[v]));
        *count += 1;
    };
    for &byte in public_key {
        acc = (acc << 8) | u32::from(byte);
        acc_bits += 8;
        while acc_bits >= 5 {
            acc_bits -= 5;
            push(&mut text, ((acc >> acc_bits) & 31) as usize, &mut count);
        }
    }
    // 256 = 51*5 + 1: one more symbol carries the last bit.
    if acc_bits > 0 {
        push(&mut text, ((acc << (5 - acc_bits)) & 31) as usize, &mut count);
    }
    text
}

/// The public key a Friend Code names, as a player may type it (any case, dashes and spaces
/// ignored, `O` for `0`, `I` and `L` for `1`).
pub fn parse_friend_code(text: &str) -> Option<[u8; 32]> {
    let cleaned: String = text
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .map(|c| c.to_ascii_uppercase())
        .collect();
    let body = cleaned.strip_prefix("HC").unwrap_or(cleaned.as_str());
    let symbols: Vec<u32> = body
        .chars()
        .map(|c| {
            let c = match c {
                'O' => '0',
                'I' | 'L' => '1',
                c => c,
            };
            ALPHABET.iter().position(|&a| char::from(a) == c).map(|i| i as u32)
        })
        .collect::<Option<Vec<u32>>>()?;
    // 51 symbols make 255 bits; the 52nd carries the last bit and 4 bits of padding.
    if symbols.len() != 52 {
        return None;
    }
    let mut out = [0u8; 32];
    let mut acc: u32 = 0;
    let mut acc_bits = 0u32;
    let mut written = 0usize;
    for v in symbols {
        acc = (acc << 5) | v;
        acc_bits += 5;
        if acc_bits >= 8 {
            acc_bits -= 8;
            if written < 32 {
                out[written] = ((acc >> acc_bits) & 0xff) as u8;
                written += 1;
            }
        }
    }
    (written == 32).then_some(out)
}

fn hex(bytes: &[u8; 32]) -> String {
    let mut s = String::with_capacity(64);
    for b in bytes {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

fn hex_decode_32(text: &str) -> Option<[u8; 32]> {
    if text.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, chunk) in text.as_bytes().chunks(2).enumerate() {
        let pair = std::str::from_utf8(chunk).ok()?;
        out[i] = u8::from_str_radix(pair, 16).ok()?;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("horizon-profile-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn first_launch_makes_a_profile_with_uuid_v4_and_a_key_pair() {
        let d = dir("fresh");
        let p = Profile::load_or_create(&d).unwrap();
        assert!(p.name().starts_with("Player"));
        // Version 4 (the third group starts with 4) and RFC 4122 variant (fourth group 8..b).
        let groups: Vec<&str> = p.uuid().split('-').collect();
        assert_eq!(groups.len(), 5);
        assert!(groups[2].starts_with('4'), "{}", p.uuid());
        assert!(matches!(groups[3].as_bytes()[0], b'8' | b'9' | b'a' | b'b'));
        assert!(d.join(FILE).exists());
    }

    #[test]
    fn a_second_launch_keeps_the_same_identity() {
        let d = dir("stable");
        let a = Profile::load_or_create(&d).unwrap();
        let b = Profile::load_or_create(&d).unwrap();
        assert_eq!(a.uuid(), b.uuid());
        assert_eq!(a.friend_code(), b.friend_code());
    }

    #[test]
    fn the_friend_code_round_trips_through_its_text() {
        let p = Profile::new("Alice").unwrap();
        let code = p.friend_code();
        assert!(code.starts_with("HC"));
        assert_eq!(parse_friend_code(&code), Some(p.public_key()));
        // Any case and stray separators are accepted, as a player may copy them.
        let messy = code.to_lowercase().replace('-', " ");
        assert_eq!(parse_friend_code(&messy), Some(p.public_key()));
    }

    #[test]
    fn a_rename_keeps_uuid_and_keys() {
        let d = dir("rename");
        let mut p = Profile::load_or_create(&d).unwrap();
        let (uuid, key) = (p.uuid().to_owned(), p.public_key());
        p.set_name("Alice").unwrap();
        let again = Profile::load(&d).unwrap();
        assert_eq!(again.name(), "Alice");
        assert_eq!(again.uuid(), uuid);
        assert_eq!(again.public_key(), key);
    }

    #[test]
    fn a_signature_verifies_against_the_public_key() {
        use ed25519_dalek::Verifier;
        let p = Profile::new("Bob").unwrap();
        let sig = ed25519_dalek::Signature::from_bytes(&p.sign(b"hello"));
        assert!(p.verifying_key().verify(b"hello", &sig).is_ok());
        assert!(p.verifying_key().verify(b"other", &sig).is_err());
    }

    #[test]
    fn bad_names_are_refused() {
        assert!(validate_name("").is_err());
        assert!(validate_name("has space").is_err());
        assert!(validate_name("seventeen_chars!").is_err());
        assert!(validate_name("Good_Name-1").is_ok());
    }

    #[test]
    fn a_broken_file_is_replaced_and_kept_aside() {
        let d = dir("broken");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join(FILE), "{ not json").unwrap();
        let p = Profile::load_or_create(&d).unwrap();
        assert!(d.join("profile.json.bad").exists());
        assert!(!p.name().is_empty());
    }
}
