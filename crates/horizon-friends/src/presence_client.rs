//! The client half of presence: one connection to the relay for the whole session, on which the
//! player announces themselves and watches their friends (see [`crate::presence`]).
//!
//! It runs on its own thread. The game thread says what it is doing with
//! [`PresenceClient::set_status`] and which keys it cares about with
//! [`PresenceClient::watch`], and reads the answers from [`PresenceClient::poll`]. A dropped
//! connection is retried with a short back-off, so a relay restart costs a few seconds of status,
//! never the game.

use crate::presence::{Presence, Seen, announce_message, key_hex};
use crate::wire::{self, FromRelay, ToRelay, VERSION};
use std::collections::HashMap;
use std::io::Write;
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The key the player announces (their profile's public key) and what they tell the relay.
#[derive(Clone)]
struct Shared {
    key: [u8; 32],
    /// The profile's Ed25519 secret seed, so every announcement can be signed for what it says:
    /// the status changes (a world is opened, then closed), and a signature made for the old one
    /// no longer verifies.
    seed: [u8; 32],
    name: String,
    status: Presence,
    /// The public keys to ask about.
    watching: Vec<String>,
    /// The statuses last heard, by key.
    seen: HashMap<String, Seen>,
    /// Notes to send once the connection is up: a friend request, or the answer to one.
    outbox: Vec<(String, String)>,
    /// Notes the relay handed over, taken by the game.
    notes: Vec<wire::NoteEntry>,
    /// Bumped on every change, so the thread resends only when something moved.
    revision: u64,
}

/// A live presence connection to a relay.
pub struct PresenceClient {
    shared: Arc<Mutex<Shared>>,
    stop: Arc<AtomicBool>,
    /// The stream the background thread reads, so [`PresenceClient::stop`] can shut it down and
    /// the relay forgets this player at once, without waiting for a timeout.
    stream: Arc<Mutex<Option<TcpStream>>>,
}

impl PresenceClient {
    /// Connect to `relay` (`host:port`) and announce `key`, `name` and `status`, signed with
    /// `seed` (the profile's Ed25519 secret seed). The connection is kept open on a
    /// background thread; joining one later is the relay's job (see `guest`).
    pub fn start(
        relay: &str,
        key: [u8; 32],
        seed: [u8; 32],
        name: String,
        status: Presence,
        watching: Vec<String>,
    ) -> std::io::Result<Self> {
        // The address is resolved here, so a bad relay name fails at start, not on the thread.
        let addrs: Vec<_> = relay.to_socket_addrs()?.collect();
        if addrs.is_empty() {
            return Err(std::io::Error::new(std::io::ErrorKind::NotFound, "no address for the relay"));
        }
        let shared = Arc::new(Mutex::new(Shared {
            key,
            seed,
            name,
            status,
            watching,
            seen: HashMap::new(),
            outbox: Vec::new(),
            notes: Vec::new(),
            revision: 0,
        }));
        let stop = Arc::new(AtomicBool::new(false));
        let stream = Arc::new(Mutex::new(None));
        let s = shared.clone();
        let st = stop.clone();
        let io = stream.clone();
        let address = addrs[0];
        std::thread::Builder::new()
            .name("horizon-presence".into())
            .spawn(move || run(address, &s, &st, &io))?;
        Ok(Self { shared, stop, stream })
    }

    /// Tell the relay what this player is doing now.
    pub fn set_status(&self, status: Presence) {
        let mut s = self.shared.lock().unwrap_or_else(|e| e.into_inner());
        if s.status != status {
            s.status = status;
            s.revision += 1;
        }
    }

    /// Ask about these keys (hex) from now on: a friend list.
    pub fn watch(&self, keys: Vec<String>) {
        let mut s = self.shared.lock().unwrap_or_else(|e| e.into_inner());
        if s.watching != keys {
            s.watching = keys;
            s.revision += 1;
        }
    }

    /// What the relay last said a key is doing; None when they are offline or unknown.
    pub fn status_of(&self, key: &str) -> Option<Seen> {
        self.shared
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .seen
            .get(key)
            .cloned()
    }

    /// Leave a note for `to` (a public key as hex): a friend request, or `accept`. Queueing it
    /// here means a note written while the relay is away still leaves when it comes back.
    pub fn send_note(&self, to: &str, text: &str) {
        let mut s = self.shared.lock().unwrap_or_else(|e| e.into_inner());
        if s.outbox.len() < 32 {
            s.outbox.push((to.to_owned(), text.to_owned()));
        }
    }

    /// The notes other players left for this one since the last call.
    pub fn take_notes(&self) -> Vec<wire::NoteEntry> {
        let mut s = self.shared.lock().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut s.notes)
    }

    /// Every status heard so far.
    pub fn snapshot(&self) -> HashMap<String, Seen> {
        self.shared.lock().unwrap_or_else(|e| e.into_inner()).seen.clone()
    }

    /// Stop the thread and close the connection; the relay forgets this player at once.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(stream) = self.stream.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = stream.shutdown(std::net::Shutdown::Both);
        }
    }
}

impl Drop for PresenceClient {
    fn drop(&mut self) {
        self.stop();
    }
}

fn run(
    address: std::net::SocketAddr,
    shared: &Arc<Mutex<Shared>>,
    stop: &Arc<AtomicBool>,
    io: &Arc<Mutex<Option<TcpStream>>>,
) {
    let mut backoff = Duration::from_millis(500);
    while !stop.load(Ordering::Relaxed) {
        if let Ok(stream) = TcpStream::connect_timeout(&address, Duration::from_secs(5)) {
            let _ = stream.set_nodelay(true);
            // Short reads let stop() take effect within a quarter of a second.
            let _ = stream.set_read_timeout(Some(Duration::from_millis(250)));
            // Hand a clone to the client so stop() can shut it down and the relay forgets this
            // player at once; the clone is cleared when this connection ends.
            if let Ok(clone) = stream.try_clone() {
                *io.lock().unwrap_or_else(|e| e.into_inner()) = Some(clone);
            }
            let ok = session(&stream, shared, stop).is_ok();
            *io.lock().unwrap_or_else(|e| e.into_inner()) = None;
            if ok {
                backoff = Duration::from_millis(500);
            }
        }
        // Wait for the next attempt, giving up the moment the client is stopped.
        let until = std::time::Instant::now() + backoff;
        while std::time::Instant::now() < until {
            if stop.load(Ordering::Relaxed) {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        backoff = (backoff * 2).min(Duration::from_secs(10));
    }
}

/// The Ed25519 signature over `message`, from the profile's secret seed.
fn signing(seed: &[u8; 32], message: &[u8]) -> [u8; 64] {
    use ed25519_dalek::Signer;
    ed25519_dalek::SigningKey::from_bytes(seed)
        .sign(message)
        .to_bytes()
}

fn session(stream: &TcpStream, shared: &Arc<Mutex<Shared>>, stop: &Arc<AtomicBool>) -> std::io::Result<()> {
    let mut writer = stream.try_clone()?;
    let mut reader = stream.try_clone()?;
    let mut last_revision = u64::MAX;
    // Watching repeats on a timer: a friend who announces *after* this player's first watch
    // must still be seen. One watch is a snapshot, not a subscription.
    let mut next_watch = std::time::Instant::now();
    loop {
        if stop.load(Ordering::Relaxed) {
            return Ok(());
        }
        let (snapshot, revision) = {
            let s = shared.lock().unwrap_or_else(|e| e.into_inner());
            (s.clone(), s.revision)
        };
        let due = std::time::Instant::now() >= next_watch;
        let announced = revision != last_revision;
        // Announce when something moved; watch when due, or right after an announcement so the
        // answer reflects the new status and, on connect, the current roster.
        if announced {
            // Signed for the status being announced now: the relay verifies exactly this.
            let signed = announce_message(&snapshot.key, &snapshot.name, &snapshot.status);
            let signature = signing(&snapshot.seed, &signed);
            let message = ToRelay::Presence {
                v: VERSION,
                key: key_hex(&snapshot.key),
                sig: signature.iter().map(|b| format!("{b:02x}")).collect(),
                name: snapshot.name.clone(),
                status: snapshot.status.clone(),
            };
            wire::send(&mut writer, &message)?;
            last_revision = revision;
        }
        // Queued notes leave on their own, before the watch that would bring the answer back.
        if !snapshot.outbox.is_empty() {
            let sending = {
                let mut s = shared.lock().unwrap_or_else(|e| e.into_inner());
                std::mem::take(&mut s.outbox)
            };
            for (to, text) in sending {
                wire::send(&mut writer, &ToRelay::Note { v: VERSION, to, text })?;
            }
        }
        if due || announced {
            // Sent even with no friends watched: the empty watch is the keepalive that stops the
            // relay's first-line timeout from closing an idle presence connection.
            wire::send(
                &mut writer,
                &ToRelay::Watch { v: VERSION, keys: snapshot.watching.clone() },
            )?;
            next_watch = std::time::Instant::now() + std::time::Duration::from_millis(500);
        }
        match wire::read_line(&mut reader) {
            Ok(Some(line)) => {
                if let Ok(FromRelay::Notes { entries }) = serde_json::from_slice::<FromRelay>(&line) {
                    let mut s = shared.lock().unwrap_or_else(|e| e.into_inner());
                    s.notes.extend(entries);
                    // A relay that keeps talking and a game that never reads cannot grow it.
                    if s.notes.len() > 64 {
                        let cut = s.notes.len() - 64;
                        s.notes.drain(..cut);
                    }
                }
                if let Ok(FromRelay::Seen { entries }) = serde_json::from_slice::<FromRelay>(&line) {
                    let mut s = shared.lock().unwrap_or_else(|e| e.into_inner());
                    // A watch answer is the whole truth for the keys asked: a friend left out
                    // is offline, so drop stale entries rather than keeping them forever.
                    let asked: std::collections::HashSet<String> = s.watching.iter().cloned().collect();
                    let seen_keys: std::collections::HashSet<String> =
                        entries.iter().map(|e| e.key.clone()).collect();
                    s.seen.retain(|k, _| !asked.contains(k) || seen_keys.contains(k));
                    for entry in entries {
                        s.seen.insert(entry.key.clone(), entry);
                    }
                }
                let _ = writer.flush();
            }
            Ok(None) => return Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock
                || e.kind() == std::io::ErrorKind::TimedOut => {}
            Err(_) => return Ok(()),
        }
    }
}
