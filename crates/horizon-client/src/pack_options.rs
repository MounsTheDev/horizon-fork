//! A shader pack's own settings, whichever kind it is: a Horizon pack's `[[options]]` from its
//! manifest (`docs/api/shaders.md`), or a `shaders/` pack's options, screens and profiles from
//! its sources and `shaders.properties` (spec 8.1 to 8.3).
//!
//! The settings page draws what this reads and writes what the player changes: a Horizon pack's
//! values go to `shaderpacks/.horizon-options/<id>.txt`, a `shaders/` pack's to the
//! `<pack>.txt` beside it, which is what the engine loads the pack with.

use std::collections::BTreeMap;
use std::path::Path;

use horizon_shaders::{Macros, Pack, Properties, ScreenItem};

use crate::shader_options::ShaderOptions;

/// One place on the page: an option's control, a button to another screen, the profile button.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cell {
    /// An option, by its manifest id or by its `#define` name.
    Option(String),
    /// A screen of the pack's own layout, by name.
    Screen(String),
    /// The button cycling the pack's profiles.
    Profile,
    /// A hole the pack's layout leaves: it holds its place, it draws nothing.
    Empty,
}

/// What a cell's right hand side is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Control {
    Switch { on: bool },
    /// Where the knob sits along the option's values, 0 to 1.
    Slider { at: f32 },
    /// The value between two arrows.
    Stepper,
    /// A button: it opens a screen or turns the profiles.
    Button,
}

/// The options of one pack.
#[derive(Clone, Debug)]
pub enum Sheet {
    /// A Horizon pack: its manifest's `[[options]]`, `[[pages]]` and the player's values.
    Native {
        entry: crate::shader_pack_list::Entry,
        /// The `[[pages]]` entry shown; 0 when it declares none.
        page: usize,
    },
    /// A `shaders/` pack: its options, the screens its `shaders.properties` lays out, and the
    /// names its language files give them.
    Classic(Box<ShaderOptions>),
}

impl Sheet {
    /// The pack at `path` inside `dir`, opened under `name`: a Horizon pack reads its manifest, a
    /// `shaders/` pack its sources and screens. `None` when it cannot be read.
    pub fn read(dir: &Path, file: &str, name: &str, language: &str) -> Option<Sheet> {
        let path = dir.join(file);
        if horizon_shader_api::package::is_pack(&path) {
            let entry = crate::shader_pack_list::scan(dir)
                .into_iter()
                .find(|entry| entry.file == file)?;
            return Some(Sheet::Native { entry, page: 0 });
        }
        let pack = Pack::open(&path).ok()?;
        let options = horizon_shaders::options(&pack);
        let lang = horizon_shaders::Lang::load(&pack, language);
        let chosen = std::fs::read_to_string(dir.join(horizon_shaders::chosen_file(name)))
            .map(|text| horizon_shaders::parse_chosen(&text))
            .unwrap_or_default();
        let pack = pack.with_chosen(chosen.clone());
        let text = pack.read_text("shaders.properties").unwrap_or_default();
        let properties =
            Properties::parse(&text, &horizon_shaders::properties_macros(&pack, &Macros::standard()));
        let screens = horizon_shaders::Screens::parse(&properties, &options);
        Some(Sheet::Classic(Box::new(ShaderOptions::new(
            name.to_owned(),
            options,
            screens,
            lang,
            chosen,
        ))))
    }

    /// The pack's own name for its screen, when it has one.
    pub fn title(&self) -> String {
        match self {
            Sheet::Native { .. } => String::new(),
            Sheet::Classic(options) => options.title().plain(),
        }
    }

    /// How many options the pack declares, on every screen of it.
    pub fn option_count(&self) -> usize {
        match self {
            Sheet::Native { entry, .. } => entry.options.len(),
            Sheet::Classic(options) => options.options.len(),
        }
    }

    /// How many of them the player moved from the pack's own values.
    pub fn changed_count(&self) -> usize {
        match self {
            Sheet::Native { entry, .. } => entry
                .options
                .iter()
                .zip(&entry.values)
                .filter(|(option, value)| **value != option.kind.default_constant())
                .count(),
            Sheet::Classic(options) => options.chosen.len(),
        }
    }

    /// The screens the player can reach from this one: the tabs along the top.
    pub fn crumbs(&self) -> Vec<String> {
        match self {
            Sheet::Native { entry, .. } => entry.pages.iter().map(|page| page.name.clone()).collect(),
            Sheet::Classic(options) => {
                let mut out = vec![crate::lang::get_or("horizon.settings.options_main", "Menu")];
                for screen in &options.path {
                    out.push(screen_name(options, screen));
                }
                out
            }
        }
    }

    /// The screen shown, as an index of `crumbs`.
    pub fn crumb(&self) -> usize {
        match self {
            Sheet::Native { page, .. } => *page,
            Sheet::Classic(options) => options.path.len(),
        }
    }

    /// Opens the screen `index` of `crumbs`; the first one is the pack's own.
    pub fn go(&mut self, index: usize) {
        match self {
            Sheet::Native { entry, page } => {
                if index < entry.pages.len() {
                    *page = index;
                }
            }
            Sheet::Classic(options) => options.path.truncate(index),
        }
    }

    /// Opens the screen `id` names, when the pack has it.
    pub fn open_screen(&mut self, id: &str) {
        match self {
            Sheet::Native { entry, page } => {
                if let Some(index) = entry.pages.iter().position(|screen| screen.id == id) {
                    *page = index;
                }
            }
            Sheet::Classic(options) => options.path.push(id.to_owned()),
        }
    }

    /// The screen above this one, when there is one.
    pub fn up(&mut self) -> bool {
        match self {
            Sheet::Native { .. } => false,
            Sheet::Classic(options) => options.path.pop().is_some(),
        }
    }

    /// The cells of the screen shown, in the pack's order.
    pub fn cells(&self) -> Vec<Cell> {
        match self {
            Sheet::Native { entry, page } => {
                let (slots, _) = crate::shader_pack_list::slots(entry, *page);
                slots
                    .iter()
                    .filter_map(|slot| match slot {
                        crate::shader_pack_list::Slot::Option(i) => {
                            entry.options.get(*i).map(|option| Cell::Option(option.id.clone()))
                        }
                        crate::shader_pack_list::Slot::Page(i) => {
                            entry.pages.get(*i).map(|p| Cell::Screen(p.id.clone()))
                        }
                    })
                    .collect()
            }
            Sheet::Classic(options) => options
                .items()
                .iter()
                .filter_map(|item| match item {
                    ScreenItem::Option(name) => Some(Cell::Option(name.clone())),
                    ScreenItem::Screen(screen) => Some(Cell::Screen(screen.clone())),
                    ScreenItem::Profile => Some(Cell::Profile),
                    ScreenItem::Empty => Some(Cell::Empty),
                })
                .collect(),
        }
    }

    /// How many cells sit a row.
    pub fn columns(&self) -> u8 {
        match self {
            Sheet::Native { entry, page } => {
                crate::shader_pack_list::slots(entry, *page).1.max(1)
            }
            Sheet::Classic(options) => options
                .screens
                .screen(options.screen())
                .map_or(2, |(_, columns)| columns.clamp(1, 2) as u8),
        }
    }

    /// What a cell says its name is.
    pub fn label(&self, cell: &Cell) -> String {
        match (self, cell) {
            (Sheet::Native { entry, .. }, Cell::Option(id)) => entry
                .options
                .iter()
                .find(|option| option.id == *id)
                .map(|option| option.name.clone())
                .unwrap_or_else(|| id.clone()),
            (Sheet::Native { entry, .. }, Cell::Screen(id)) => entry
                .pages
                .iter()
                .find(|page| page.id == *id)
                .map(|page| page.name.clone())
                .unwrap_or_else(|| id.clone()),
            (Sheet::Native { .. }, Cell::Profile | Cell::Empty) => String::new(),
            (Sheet::Classic(_), Cell::Empty) => String::new(),
            (Sheet::Classic(options), Cell::Option(name)) => options.option_name(name).plain(),
            (Sheet::Classic(options), Cell::Screen(screen)) => options.screen_label(screen).plain(),
            (Sheet::Classic(options), Cell::Profile) => options.profile_label().plain(),
        }
    }

    /// What the pack says of a cell, under its name.
    pub fn detail(&self, cell: &Cell) -> String {
        match (self, cell) {
            (Sheet::Native { entry, .. }, Cell::Option(id)) => entry
                .options
                .iter()
                .find(|option| option.id == *id)
                .map(|option| option.description.clone())
                .unwrap_or_default(),
            (Sheet::Native { entry, .. }, Cell::Screen(id)) => entry
                .pages
                .iter()
                .find(|page| page.id == *id)
                .map(|page| page.description.clone())
                .unwrap_or_default(),
            (Sheet::Native { .. }, Cell::Profile | Cell::Empty) => String::new(),
            (Sheet::Classic(_), Cell::Empty) => String::new(),
            (Sheet::Classic(options), Cell::Option(name)) => first_line(options, &format!("option.{name}")),
            (Sheet::Classic(options), Cell::Screen(screen)) => {
                first_line(options, &format!("screen.{screen}"))
            }
            (Sheet::Classic(options), Cell::Profile) => first_line(options, "profile.comment"),
        }
    }

    /// The control an option takes, and its value as the pack shows it.
    pub fn control(&self, name: &str) -> (Control, String) {
        match self {
            Sheet::Native { entry, .. } => {
                let Some(index) = entry.options.iter().position(|option| option.id == name) else {
                    return (Control::Button, String::new());
                };
                let option = &entry.options[index];
                let value = entry.values.get(index).copied().unwrap_or(0.0);
                let control = match option.kind {
                    horizon_shader_api::OptionKind::Bool { .. } => {
                        Control::Switch { on: value != 0.0 }
                    }
                    horizon_shader_api::OptionKind::Float { .. }
                    | horizon_shader_api::OptionKind::Int { .. } => Control::Slider {
                        at: entry
                            .slider_position(index)
                            .filter(|at| at.is_finite())
                            .unwrap_or(0.0),
                    },
                    horizon_shader_api::OptionKind::Choice { .. } => Control::Stepper,
                };
                (control, crate::shader_pack_list::show_value(&option.kind, value))
            }
            Sheet::Classic(options) => {
                let Some(option) = options.options.get(name) else {
                    return (Control::Button, String::new());
                };
                let control = if option.switch {
                    Control::Switch {
                        on: options.value(name) == Some("true"),
                    }
                } else if let Some(at) = options.slider_position(name) {
                    Control::Slider { at }
                } else {
                    Control::Stepper
                };
                (control, options.value_text(name).plain())
            }
        }
    }

    /// Whether the player moved this option from the pack's own value.
    pub fn modified(&self, name: &str) -> bool {
        match self {
            Sheet::Native { entry, .. } => entry
                .options
                .iter()
                .position(|option| option.id == name)
                .is_some_and(|index| {
                    entry
                        .values
                        .get(index)
                        .is_some_and(|value| *value != entry.options[index].kind.default_constant())
                }),
            Sheet::Classic(options) => options.chosen.contains_key(name),
        }
    }

    /// The option's next value, the one before with `back`, wrapping around.
    pub fn cycle(&mut self, name: &str, back: bool) {
        match self {
            Sheet::Native { entry, .. } => {
                if let Some(index) = entry.options.iter().position(|option| option.id == name) {
                    entry.step_option(index, back, false);
                }
            }
            Sheet::Classic(options) => options.cycle(name, back),
        }
    }

    /// The option at the value nearest `at` along its values, 0 to 1.
    pub fn set_position(&mut self, name: &str, at: f32) -> bool {
        match self {
            Sheet::Native { entry, .. } => entry
                .options
                .iter()
                .position(|option| option.id == name)
                .is_some_and(|index| entry.set_slider_position(index, at)),
            Sheet::Classic(options) => {
                options.set_position(name, at);
                true
            }
        }
    }

    /// One option back to the pack's own value.
    pub fn reset_option(&mut self, name: &str) {
        match self {
            Sheet::Native { entry, .. } => {
                if let Some(index) = entry.options.iter().position(|option| option.id == name) {
                    entry.step_option(index, false, true);
                }
            }
            Sheet::Classic(options) => options.reset_option(name),
        }
    }

    /// Every option back to the pack's own values.
    pub fn reset(&mut self) {
        match self {
            Sheet::Native { entry, .. } => entry.reset_options(),
            Sheet::Classic(options) => options.reset(),
        }
    }

    /// The profiles' next set of values.
    pub fn next_profile(&mut self) {
        if let Sheet::Classic(options) = self {
            options.next_profile();
        }
    }

    /// The values as the engine reads them, in `dir`.
    pub fn save(&self, dir: &Path) {
        match self {
            Sheet::Native { entry, .. } => entry.save_values(dir),
            Sheet::Classic(options) => {
                let file = dir.join(horizon_shaders::chosen_file(&options.pack));
                let written = if options.chosen.is_empty() {
                    std::fs::remove_file(&file).or_else(|e| match e.kind() {
                        std::io::ErrorKind::NotFound => Ok(()),
                        _ => Err(e),
                    })
                } else {
                    std::fs::write(&file, horizon_shaders::chosen_text(&options.chosen))
                };
                if let Err(e) = written {
                    log::warn!("shader pack options of {}: {e}", options.pack);
                }
            }
        }
    }
}

/// A screen's name in the pack's language, or its key.
fn screen_name(options: &ShaderOptions, screen: &str) -> String {
    let key = format!("screen.{screen}");
    options.lang.get(&key).map_or_else(
        || {
            if screen.is_empty() {
                crate::lang::get_or("horizon.settings.options_main", "Menu")
            } else {
                screen.to_owned()
            }
        },
        str::to_owned,
    )
}

/// The first line of what the pack says of `key`, its line breaks being tooltips' own.
fn first_line(options: &ShaderOptions, key: &str) -> String {
    options
        .comment(key)
        .map(|text| text.plain())
        .map(|text| text.lines().next().unwrap_or_default().trim().to_owned())
        .unwrap_or_default()
}

/// The values a pack's file holds, for the callers that compare them.
pub fn chosen(dir: &Path, name: &str) -> BTreeMap<String, String> {
    std::fs::read_to_string(dir.join(horizon_shaders::chosen_file(name)))
        .map(|text| horizon_shaders::parse_chosen(&text))
        .unwrap_or_default()
}
