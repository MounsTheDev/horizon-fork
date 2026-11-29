//! Presence over a live relay: two clients on loopback announce themselves, watch each other,
//! and the relay tells each the other's status — the "friend online in a world" the Friends
//! menu shows. No guest joins here; the tunnel tests cover joining.
use ed25519_dalek::{Signer, SigningKey};
use horizon_friends::{
    presence::{Presence, Seen, announce_message, key_hex},
    presence_client::PresenceClient,
};
use horizon_relay::{Config, Relay, limits::Rates};
use std::time::{Duration, Instant};

fn common() -> Config {
    Config {
        rates: Rates {
            join_per_min: 600.0,
            join_burst: 100.0,
            ..Rates::default()
        },
        ..Config::default()
    }
}

/// A real Ed25519 key pair, so the relay's signature check accepts the announcement.
fn signing(seed: u8) -> SigningKey {
    let mut s = [0u8; 32];
    s[0] = seed;
    s[31] = seed.wrapping_mul(7).wrapping_add(3);
    SigningKey::from_bytes(&s)
}

fn public(key: &SigningKey) -> [u8; 32] {
    key.verifying_key().to_bytes()
}

fn sign(key: &SigningKey, name: &str, status: &Presence) -> [u8; 64] {
    key.sign(&announce_message(&public(key), name, status)).to_bytes()
}

fn start(
    relay: &str,
    key: &SigningKey,
    name: &str,
    status: Presence,
    watching: Vec<String>,
) -> PresenceClient {
    PresenceClient::start(
        relay,
        public(key),
        sign(key, name, &status),
        name.to_owned(),
        status,
        watching,
    )
    .unwrap()
}

fn wait_until(label: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !done() {
        assert!(Instant::now() < deadline, "timed out waiting for the relay: {label}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn friends_see_each_others_status() {
    let (relay, address, _thread) = Relay::spawn_local(common()).unwrap();
    let relay = address.to_string();
    let alice = signing(1);
    let bob = signing(2);
    let (alice_h, bob_h) = (key_hex(&public(&alice)), key_hex(&public(&bob)));

    let a = start(&relay, &alice, "Alice", Presence::Online, vec![bob_h.clone()]);
    let b = start(&relay, &bob, "Bob", Presence::Online, vec![alice_h.clone()]);

    wait_until("each sees the other", || {
        b.status_of(&alice_h).is_some() && a.status_of(&bob_h).is_some()
    });

    // Alice opens a world; Bob's watch answers update to it, with the invite code.
    a.set_status(Presence::InWorld {
        world: "Monde".into(),
        code: Some("K7QM-3XPD".into()),
    });
    wait_until("Alice's world reaches Bob", || {
        matches!(
            b.status_of(&alice_h),
            Some(Seen { status: Presence::InWorld { ref world, code: Some(ref c) }, .. })
                if world == "Monde" && c == "K7QM-3XPD"
        )
    });

    // Alice leaves: the relay forgets her, and Bob sees nothing for her key.
    a.stop();
    drop(a);
    wait_until("Alice is forgotten", || b.status_of(&alice_h).is_none());
    drop(b);
}

/// An announcement signed by a different key than the one it names is refused: no friend can
/// pose as another player.
#[test]
fn a_forged_announcement_is_refused() {
    let (relay, address, _thread) = Relay::spawn_local(common()).unwrap();
    let relay = address.to_string();
    let (alice, bob) = (signing(1), signing(2));
    let bob_h = key_hex(&public(&bob));

    // Names Bob's key, signed with Alice's.
    let forged = PresenceClient::start(
        &relay,
        public(&bob),
        sign(&alice, "Bob", &Presence::Online),
        "Bob".into(),
        Presence::Online,
        vec![],
    )
    .unwrap();

    let watcher = signing(9);
    let w = start(&relay, &watcher, "Eve", Presence::Online, vec![bob_h.clone()]);
    std::thread::sleep(Duration::from_millis(600));
    assert!(
        w.status_of(&bob_h).is_none(),
        "a forged Bob must never appear online"
    );
    drop(forged);
    drop(w);
    let _ = relay;
}
