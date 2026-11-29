//! Horizon: native Rust client for Minecraft Java Edition 26.3 gameplay.
#![forbid(unsafe_code)]

/// Identifies this executable as the game for launcher imports. `main` reads it so the
/// linker keeps it; it carries neither an API version nor a per-build id.
static GAME_IDENTITY: [u8; horizon_mod_package::game_identity::MARK.len()] =
    horizon_mod_package::game_identity::MARK;

fn main() {
    horizon_guest_stack::prepare_main();
    std::hint::black_box(&GAME_IDENTITY);
    // Play with Friends joins through its tunnel, and the tunnel is a hook: without it a
    // `friend:<code>` address is not a server, so a shared world could never be joined.
    #[cfg(feature = "friends")]
    horizon_client::register_friend_hooks();
    horizon_game::main();
}
