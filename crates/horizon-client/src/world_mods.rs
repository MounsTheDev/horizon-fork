//! The mods one world runs with.
//!
//! Every world keeps its own list in `saves/<world>/flowmc-mods.txt`: `on=<id>` for a mod this
//! world turns on, `off=<id>` for one it leaves out. A world without the file follows the
//! player's global list, which is what everything did before this file existed.
//!
//! The list is read when the world opens and written by the world screen's Mods page.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The file, inside the world's folder.
pub const FILE: &str = "flowmc-mods.txt";

/// Where the list of `world_dir` lives.
pub fn path(world_dir: &Path) -> PathBuf {
    world_dir.join(FILE)
}

/// One world's choice.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Choice {
    pub on: BTreeSet<String>,
    pub off: BTreeSet<String>,
}

impl Choice {
    /// Whether the file said nothing at all.
    pub fn is_empty(&self) -> bool {
        self.on.is_empty() && self.off.is_empty()
    }
}

/// Read `world_dir`'s choice; an absent file is an empty one.
pub fn read(world_dir: &Path) -> Choice {
    let mut choice = Choice::default();
    let Ok(text) = std::fs::read_to_string(path(world_dir)) else {
        return choice;
    };
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((state, id)) = line.split_once('=') else {
            continue;
        };
        let id = id.trim().to_owned();
        if id.is_empty() {
            continue;
        }
        match state.trim() {
            "on" => {
                choice.off.remove(&id);
                choice.on.insert(id);
            }
            "off" => {
                choice.on.remove(&id);
                choice.off.insert(id);
            }
            _ => {}
        }
    }
    choice
}

/// Write it back, with the two sets in a stable order.
pub fn write(world_dir: &Path, choice: &Choice) -> std::io::Result<()> {
    let mut text = String::new();
    text.push_str("# FlowMC: les mods de ce monde\n");
    for id in &choice.on {
        text.push_str(&format!("on={id}\n"));
    }
    for id in &choice.off {
        text.push_str(&format!("off={id}\n"));
    }
    std::fs::write(path(world_dir), text)
}

/// The mods installed in `game_dir`: `horizon-mods/<id>.hmod`, as (id, title).
pub fn installed(game_dir: &Path) -> Vec<(String, String)> {
    let dir = game_dir.join(horizon_mod_package::mod_list::DIR);
    let mut paths: Vec<PathBuf> = std::fs::read_dir(&dir)
        .map(|d| d.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    paths.retain(|p| p.extension().is_some_and(|e| e == "hmod"));
    paths.sort();
    let mut out = Vec::new();
    for path in paths {
        let Ok(bundle) = horizon_mod_package::index::native::Bundle::read(&path) else {
            continue;
        };
        let id = bundle.manifest.id.clone();
        let named = if bundle.manifest.name.trim().is_empty() {
            id.clone()
        } else {
            bundle.manifest.name.clone()
        };
        let title = if bundle.manifest.version.is_empty() {
            named
        } else {
            format!("{named} {}", bundle.manifest.version)
        };
        out.push((id, title));
    }
    out
}

/// Whether `id` runs in this world: its own choice first, the global list otherwise.
pub fn runs(choice: &Choice, global: &BTreeSet<String>, id: &str) -> bool {
    if choice.off.contains(id) {
        return false;
    }
    if choice.on.contains(id) {
        return true;
    }
    global.contains(id)
}

/// Set whether `id` runs in this world, and write the file.
pub fn set(world_dir: &Path, choice: &mut Choice, global: &BTreeSet<String>, id: &str, on: bool) {
    if on == global.contains(id) {
        choice.on.remove(id);
        choice.off.remove(id);
    } else {
        choice.on.insert(id.to_owned());
        choice.off.remove(id);
    }
    if !on {
        // Off is always written, even when the global list has it off already: the world keeps
        // its own answer if the player turns it on later.
        choice.off.insert(id.to_owned());
        choice.on.remove(id);
    }
    let _ = write(world_dir, choice);
}
