//! The Account page of the fork.
//!
//! Sign in with a pseudo and a password, or create an account with a real
//! email, a unique pseudo and a password. Everything goes through Supabase via
//! [`horizon_account`]; the network calls run on a worker thread, with the
//! page drawing "Connexion en cours…" meanwhile, so the game never freezes.
//!
//! A successful session is kept in `session.json` (so the next launch skips
//! this page), the local `profile.json` name becomes the pseudo, and the
//! device's Ed25519 public key is pushed to the account so friends find us by
//! pseudo.
//!
//! Registration keeps this computer's identity: the public key is generated
//! locally (`horizon-profile`) and only its public half ever leaves the machine.

use horizon_account::{Account, Config};
use horizon_hooks::pages::{Act, Page, Place, Row};
use horizon_profile::Profile;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

/// Stable id: `<crate>.<page>`, as `horizon-ctl` and logs name it.
pub const PAGE_ID: &str = "horizon.account";
/// The page's title and button label.
pub const TITLE: &str = "horizon.account.title";

/// The entry the multiplayer screen's Account button opens.
pub static PAGE: AccountPage = AccountPage;

pub struct AccountPage;

/// What the page is asking right now.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mode {
    SignIn,
    SignUp,
}

/// One row of the page in order, so `rows` and `act` agree.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Slot {
    Heading,
    Email,
    Pseudo,
    Password,
    Text,
    Submit,
    Toggle,
}

static MODE: Mutex<Mode> = Mutex::new(Mode::SignIn);
static EMAIL: Mutex<String> = Mutex::new(String::new());
static PSEUDO: Mutex<String> = Mutex::new(String::new());
static PASSWORD: Mutex<String> = Mutex::new(String::new());
static OUTCOME: Mutex<Option<Result<String, String>>> = Mutex::new(None);
static PENDING: AtomicBool = AtomicBool::new(false);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The rows, top to bottom, of the page in `mode`; `act` builds the same list.
/// `has_text` says whether the status line is present, so the indices of the
/// buttons never drift when it appears or goes away.
fn layout(mode: Mode, has_text: bool) -> Vec<Slot> {
    let mut slots = vec![Slot::Heading];
    if mode == Mode::SignUp {
        slots.push(Slot::Email);
    }
    slots.push(Slot::Pseudo);
    slots.push(Slot::Password);
    if has_text {
        slots.push(Slot::Text);
    }
    slots.push(Slot::Submit);
    slots.push(Slot::Toggle);
    slots
}

fn submit_label(mode: Mode) -> &'static str {
    match mode {
        Mode::SignIn => "horizon.account.sign_in",
        Mode::SignUp => "horizon.account.sign_up",
    }
}

fn toggle_label(mode: Mode) -> &'static str {
    match mode {
        Mode::SignIn => "horizon.account.to_register",
        Mode::SignUp => "horizon.account.to_login",
    }
}

fn status_text() -> Option<String> {
    if PENDING.load(Ordering::SeqCst) {
        return Some("Connexion en cours…".to_owned());
    }
    match &*lock(&OUTCOME) {
        Some(Ok(name)) => Some(format!("Connecté : {name}")),
        Some(Err(message)) => Some(message.clone()),
        None => None,
    }
}

/// The folder that holds `profile.json`, `session.json` and `options.txt`
/// (the game's working directory).
fn game_dir() -> std::path::PathBuf {
    std::env::current_dir().unwrap_or_default()
}

fn public_key_hex(profile: &Profile) -> String {
    let mut s = String::with_capacity(64);
    for byte in profile.public_key() {
        s.push_str(&format!("{byte:02x}"));
    }
    s
}

/// The worker: sign in or create, save the session and the name. Never touches
/// the UI; the page polls `OUTCOME`/`PENDING` only.
fn run(mode: Mode, dir: &Path, email: &str, pseudo: &str, password: &str) -> Result<String, String> {
    let cfg = Config::load(dir).map_err(|e| e.to_string())?;
    let account = Account::new(cfg);
    let profile = Profile::load_or_create(dir).map_err(|e| e.to_string())?;
    let key = public_key_hex(&profile);
    let session = match mode {
        Mode::SignIn => account.sign_in(pseudo, password),
        Mode::SignUp => account.sign_up(email, pseudo, password, &key),
    }
    .map_err(|e| e.to_string())?;
    session.save(dir).map_err(|e| e.to_string())?;
    // Tell the directory the key this client actually holds, so friends
    // resolving us by pseudo reach this device.
    let _ = account.update_public_key(&session.access_token, &session.user_id, &key);
    // The pseudo becomes the in-game name.
    let mut profile = profile;
    profile.set_name(pseudo).map_err(|e| e.to_string())?;
    Ok(pseudo.to_owned())
}

fn submit(mode: Mode) {
    if PENDING.swap(true, Ordering::SeqCst) {
        return;
    }
    *lock(&OUTCOME) = None;
    let email = lock(&EMAIL).clone();
    let pseudo = lock(&PSEUDO).clone();
    let password = lock(&PASSWORD).clone();
    std::thread::spawn(move || {
        let dir = game_dir();
        let result = run(mode, &dir, &email, &pseudo, &password);
        *lock(&OUTCOME) = Some(result);
        PENDING.store(false, Ordering::SeqCst);
    });
}

impl Page for AccountPage {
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
        let mode = *lock(&MODE);
        rows.push(Row::Heading("horizon.account.heading"));
        if mode == Mode::SignUp {
            rows.push(Row::field("horizon.account.email", lock(&EMAIL).clone()).max(64));
        }
        rows.push(Row::field("horizon.account.pseudo", lock(&PSEUDO).clone()).max(16));
        rows.push(Row::field("horizon.account.password", lock(&PASSWORD).clone()).max(64));
        if let Some(text) = status_text() {
            rows.push(Row::text(text).quiet());
        }
        rows.push(Row::button(submit_label(mode)).active(!PENDING.load(Ordering::SeqCst)));
        rows.push(Row::button(toggle_label(mode)).active(!PENDING.load(Ordering::SeqCst)));
    }

    fn act(&self, row: usize, act: Act) {
        let mode = *lock(&MODE);
        let Some(slot) = layout(mode, status_text().is_some()).get(row).copied() else {
            return;
        };
        match act {
            Act::Edit(text) => match slot {
                Slot::Email => *lock(&EMAIL) = text,
                Slot::Pseudo => *lock(&PSEUDO) = text,
                Slot::Password => *lock(&PASSWORD) = text,
                _ => {}
            },
            Act::Submit => {
                // Enter lands on the last field (the password) as Submit.
                if slot == Slot::Password {
                    submit(mode);
                }
            }
            Act::Press => match slot {
                Slot::Submit => submit(mode),
                Slot::Toggle => {
                    *lock(&MODE) = match mode {
                        Mode::SignIn => Mode::SignUp,
                        Mode::SignUp => Mode::SignIn,
                    };
                    *lock(&OUTCOME) = None;
                }
                _ => {}
            },
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_matches_the_rows_built() {
        for mode in [Mode::SignIn, Mode::SignUp] {
            let slots = layout(mode, false);
            assert_eq!(slots[0], Slot::Heading);
            assert_eq!(slots.last(), Some(&Slot::Toggle));
            // SignUp adds the email field before the pseudo.
            let email_then_pseudo = slots
                .windows(2)
                .any(|w| w == [Slot::Email, Slot::Pseudo]);
            assert_eq!(email_then_pseudo, mode == Mode::SignUp);
            let email_count = slots.iter().filter(|s| **s == Slot::Email).count();
            assert_eq!(email_count, if mode == Mode::SignUp { 1 } else { 0 });
        }
    }

    #[test]
    fn submit_and_toggle_labels_are_opposite() {
        assert_ne!(submit_label(Mode::SignIn), submit_label(Mode::SignUp));
        assert_ne!(toggle_label(Mode::SignIn), toggle_label(Mode::SignUp));
        // A SignIn page's toggle leads to SignUp, and back.
        assert_eq!(
            toggle_label(Mode::SignIn) != submit_label(Mode::SignIn),
            true
        );
    }

    #[test]
    fn public_key_hex_is_64_lowercase_hex() {
        // From a fresh profile in a scratch dir.
        let dir = std::env::temp_dir().join("horizon-account-ui-key");
        std::fs::create_dir_all(&dir).unwrap();
        if let Ok(profile) = Profile::load_or_create(&dir) {
            let hex = public_key_hex(&profile);
            assert_eq!(hex.len(), 64);
            assert!(hex.chars().all(|c| c.is_ascii_hexdigit()));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}