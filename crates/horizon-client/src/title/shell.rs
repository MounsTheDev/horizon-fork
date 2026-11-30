//! The main menu's shell: the rail of sections on the left, and the page it opens on the right.
//!
//! Every section of the game (Jouer, Amis, Boutique, Paramètres) hangs off this rail, so the
//! player always sees where they are and how to leave. The geometry lives here alone, shared by
//! the buttons ([`super::preset_buttons`]) and the drawing ([`super::draw`]).

/// The rail's width, in GUI pixels.
pub const RAIL_W: f32 = 140.0;
/// One section's height, and the gap under it.
pub const ITEM_H: f32 = 30.0;
pub const ITEM_GAP: f32 = 6.0;
/// The page's distance to the window's edge.
pub const SIDE: f32 = 12.0;
/// The brand mark's room above the sections.
pub const BRAND_H: f32 = 34.0;

/// Where the shell puts its parts.
pub struct Shell {
    /// The rail's plate.
    pub rail: [f32; 4],
    /// One rect per section, top to bottom.
    pub items: Vec<[f32; 4]>,
    /// The account strip at the rail's foot.
    pub account: [f32; 4],
    /// The way out, under the account strip.
    pub quit: [f32; 4],
    /// The page the sections open: the rest of the window.
    pub page: [f32; 4],
}

/// The shell of a `w` by `h` window holding `sections` sections.
pub fn layout(w: f32, h: f32, sections: usize) -> Shell {
    let rail = [SIDE, SIDE, RAIL_W, h - SIDE * 2.0];
    let mut items = Vec::with_capacity(sections);
    let mut y = rail[1] + BRAND_H;
    for _ in 0..sections {
        items.push([rail[0] + 8.0, y, RAIL_W - 16.0, ITEM_H]);
        y += ITEM_H + ITEM_GAP;
    }
    let quit = [rail[0] + 8.0, rail[1] + rail[3] - 8.0 - ITEM_H, RAIL_W - 16.0, ITEM_H];
    let account = [rail[0] + 8.0, quit[1] - 40.0, RAIL_W - 16.0, 34.0];
    let page = [
        rail[0] + rail[2] + 10.0,
        SIDE,
        w - (rail[0] + rail[2] + 10.0) - SIDE,
        h - SIDE * 2.0,
    ];
    Shell {
        rail,
        items,
        account,
        quit,
        page,
    }
}

/// Which section of the rail is the one showing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Play,
    Friends,
    Store,
    Settings,
}

impl Section {
    /// The rail's order, which is also its keyboard order.
    pub const ALL: [Section; 4] = [
        Section::Play,
        Section::Friends,
        Section::Store,
        Section::Settings,
    ];

    /// The lang key of its label, the icon it shows and the button id it is clicked as.
    pub fn rows(self) -> (&'static str, &'static str, usize) {
        match self {
            Section::Play => ("horizon.title.play", "play", 30),
            Section::Friends => ("gui.friends.open", "users", 31),
            Section::Store => ("horizon.title.marketplace", "store", 32),
            Section::Settings => ("horizon.settings.title", "settings", 33),
        }
    }
}
