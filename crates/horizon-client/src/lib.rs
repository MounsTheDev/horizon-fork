//! Gameplay and startup, above the reusable client library.
// No `#![recursion_limit]` or other inner attribute horizon-mixins doesn't know here: the
// launcher's horizon-mixins then rejects every native mod targeting this crate (#8169).
#![forbid(unsafe_code)]
extern crate self as horizon_client;
pub use horizon_client_lib::carrier_store;
pub use horizon_client_lib::*;
#[doc(hidden)]
pub mod entry;

// The game's allocator lives in the library, not the executable: the prebuilt game (arismoko/horizon#589) is this crate as a
// dylib, and the allocator must be the one its code and the mods' executable share. The Windows and macOS archives
// build with `system-allocator`: their loaders bind each library to std's own allocator, which everything then
// shares (arismoko/horizon#2394, arismoko/horizon#3877).
#[cfg(not(feature = "system-allocator"))]
#[global_allocator]
static ALLOCATOR: horizon_threads::GameAllocator = horizon_threads::GAME_ALLOCATOR;
/// Register Play with Friends' game hooks, so a `friend:<code>` address is read as an invite code
/// and joins through the tunnel. The shipped executable gets this from `horizon-official`; this
/// one registers the single hook it needs, before the game starts, or joining a friend's shared
/// world would be refused as an address that is not a server.
///
/// It lives here, in this crate's root, and not in `horizon-client-lib`'s: that crate has no
/// `friends` feature, so a `#[cfg(feature = "friends")]` there is never true and the function is
/// never compiled — which is exactly how `Rejoindre` came to be refused after a build.
#[cfg(feature = "friends")]
pub fn register_friend_hooks() {
    if horizon_hooks::register(&horizon_friends::game::HOOKS).is_err() {
        log::warn!("FlowMC: the Play with Friends hook was registered too late");
    }
}

pub mod game;
pub mod embedded;
pub mod notify;
pub mod world_mods;
pub mod orb_limits;
