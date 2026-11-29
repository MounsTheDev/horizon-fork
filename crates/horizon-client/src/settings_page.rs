//! The one settings page: every option `options.txt` knows, grouped in a rail of categories and
//! drawn as the dark mockups (glass card, soft pills, one primary button at the foot).
//!
//! The screen is a snapshot of the file: [`SettingsPage::refresh`] copies the values in, and every
//! press answers with [`Ask::Set`] so the game applies it through the same
//! `Settings::with_option` path the control socket uses. Nothing here writes the file itself.
use crate::design::{self, tone, DANGER};
use crate::hud::{HudAtlas, HudBatch};
use crate::options_file::OptionsFile;
use std::path::Path;

/// One titled block of the page: a category of the rail holds several, drawn under their own
/// caption so a list of six controls never reads as one undifferentiated column.
struct Block {
    id: &'static str,
    keys: &'static [&'static str],
}

/// One category of the rail.
struct Group {
    id: &'static str,
    blocks: &'static [Block],
}

/// The categories of the rail, in display order, each cut into named blocks. A key no block names
/// falls to its category's last block, so the page can never lose a setting.
const GROUPS: &[Group] = &[
    Group {
        id: "general",
        blocks: &[
            Block {
                id: "view",
                keys: &["fov", "fovEffectScale", "screenEffectScale", "darknessEffectScale", "vignette"],
            },
            Block {
                id: "camera",
                keys: &["bobView", "damageTiltStrength", "rotateWithMinecart"],
            },
            Block {
                id: "effects",
                keys: &["gamma", "hideLightningFlashes", "glintSpeed", "glintStrength"],
            },
            Block {
                id: "start",
                keys: &[
                    "menuBackgroundBlurriness",
                    "panoramaScrollSpeed",
                    "hideSplashTexts",
                    "darkMojangStudiosBackground",
                    "highContrast",
                    "notificationDisplayTime",
                    "showAutosaveIndicator",
                ],
            },
        ],
    },
    Group {
        id: "graphics",
        blocks: &[
            Block {
                id: "render",
                keys: &[
                    "graphicsPreset",
                    "preferredGraphicsBackend",
                    "renderDistance",
                    "simulationDistance",
                    "maxFps",
                    "enableVsync",
                    "inactivityFpsLimit",
                    "fullscreen",
                    "exclusiveFullscreen",
                    "fullscreenResolution",
                ],
            },
            Block {
                id: "quality",
                keys: &[
                    "mipmapLevels",
                    "maxAnisotropyBit",
                    "textureFiltering",
                    "improvedTransparency",
                    "ao",
                    "biomeBlendRadius",
                    "cutoutLeaves",
                    "entityShadows",
                    "entityDistanceScaling",
                    "chunkSectionFadeInTime",
                ],
            },
            Block {
                id: "effects",
                keys: &["particles", "renderClouds", "cloudRange", "weatherRadius", "prioritizeChunkUpdates"],
            },
            Block {
                id: "debug",
                keys: &["guiScale", "debugGuiScale", "glDebugVerbosity", "overrideWidth", "overrideHeight"],
            },
        ],
    },
    Group {
        id: "audio",
        blocks: &[
            Block {
                id: "out",
                keys: &["micDevice", "soundDevice", "directionalAudio", "musicFrequency", "musicToast"],
            },
            Block { id: "volumes", keys: &[] },
            Block { id: "subtitles", keys: &["showSubtitles"] },
        ],
    },
    Group {
        id: "controls",
        blocks: &[
            Block {
                id: "mouse",
                keys: &[
                    "mouseSensitivity",
                    "mouseWheelSensitivity",
                    "invertXMouse",
                    "invertYMouse",
                    "allowCursorChanges",
                    "discrete_mouse_scroll",
                    "ctrlClickEmulatesRightClick",
                ],
            },
            Block {
                id: "actions",
                keys: &[
                    "toggleCrouch",
                    "toggleSprint",
                    "toggleAttack",
                    "toggleUse",
                    "sprintWindow",
                    "autoJump",
                    "mainHand",
                    "attackIndicator",
                    "quitShortcuts",
                    "macFullscreenMenuVisibility",
                ],
            },
            Block { id: "keys", keys: &[] },
        ],
    },
    Group {
        id: "interface",
        blocks: &[
            Block {
                id: "chat",
                keys: &[
                    "chatVisibility",
                    "chatOpacity",
                    "chatScale",
                    "chatWidth",
                    "chatHeightFocused",
                    "chatHeightUnfocused",
                    "chatLineSpacing",
                    "chatDelay",
                    "textBackgroundOpacity",
                    "backgroundForChatOnly",
                    "chatColors",
                    "chatLinks",
                    "chatLinksPrompt",
                    "saveChatDrafts",
                    "hideMatchedNames",
                    "onlyShowSecureChat",
                ],
            },
            Block { id: "narrator", keys: &["narrator", "narratorHotkey"] },
            Block {
                id: "notify",
                keys: &[
                    "inGameNotification",
                    "hideServerAddress",
                    "realmsNotifications",
                    "allowServerListing",
                    "sharePresence",
                    "autoSuggestions",
                ],
            },
            Block {
                id: "access",
                keys: &[
                    "highContrastBlockOutline",
                    "forceUnicodeFont",
                    "japaneseGlyphVariants",
                    "reducedDebugInfo",
                    "advancedItemTooltips",
                    "operatorItemsTab",
                    "onboardAccessibility",
                    "telemetryOptInExtra",
                    "pauseOnLostFocus",
                ],
            },
        ],
    },
    Group {
        id: "advanced",
        blocks: &[
            Block { id: "packs", keys: &["lang", "resourcePacks", "incompatibleResourcePacks"] },
            Block {
                id: "network",
                keys: &["lastServer", "skipMultiplayerWarning", "syncChunkWrites", "useNativeTransport"],
            },
            Block { id: "misc", keys: &["startedCleanly", "joinedFirstServer", "tutorialStep"] },
        ],
    },
];

/// The devices a row offers: the system's default first, then what the sound system reports.
fn device_choices(key: &str) -> Vec<String> {
    let mut names = vec![String::new()];
    let listed = if key == "micDevice" {
        crate::audio::input_devices()
    } else {
        crate::audio::output_devices()
    };
    names.extend(listed);
    names
}

/// The name a device row shows, the empty name being the system's choice.
fn device_label(value: &str) -> String {
    if value.is_empty() {
        "Système (défaut)".to_owned()
    } else {
        value.to_owned()
    }
}

/// The device after this one, so a press walks the list and comes back to the default.
fn next_device(key: &str, current: &str, backwards: bool) -> String {
    let names = device_choices(key);
    let at = names.iter().position(|name| name == current).unwrap_or(0);
    let len = names.len();
    let next = if backwards {
        (at + len - 1) % len
    } else {
        (at + 1) % len
    };
    names[next].clone()
}

/// The category a key belongs to: the one naming it, the sound volumes in Audio, a key binding in
/// Contrôles, and anything left over in the last category so no setting can fall off the page.
fn cat_of(key: &str) -> usize {
    if key.starts_with("soundCategory_") {
        return 2;
    }
    if key.starts_with("key_key.") {
        return 3;
    }
    GROUPS
        .iter()
        .position(|g| g.blocks.iter().any(|b| b.keys.contains(&key)))
        .unwrap_or(GROUPS.len() - 1)
}

/// The block of its category a key belongs to.
fn block_of(key: &str) -> &'static str {
    if key.starts_with("soundCategory_") {
        return "volumes";
    }
    if key.starts_with("key_key.") {
        return "keys";
    }
    let group = &GROUPS[cat_of(key)];
    group
        .blocks
        .iter()
        .find(|b| b.keys.contains(&key))
        .map_or(group.blocks[group.blocks.len() - 1].id, |b| b.id)
}

/// A block's title, translated; the fallbacks are the French the game ships.
fn block_title(group: &str, block: &str) -> String {
    let key = format!("horizon.settings.block.{group}.{block}");
    let fallback = match (group, block) {
        ("general", "view") => "Vue",
        ("general", "camera") => "Caméra",
        ("general", "effects") => "Effets",
        ("general", "start") => "Menu de démarrage",
        ("graphics", "render") => "Rendu",
        ("graphics", "quality") => "Qualité",
        ("graphics", "effects") => "Effets & météo",
        ("graphics", "debug") => "Interface & debug",
        ("audio", "out") => "Sortie",
        ("audio", "volumes") => "Volumes",
        ("audio", "subtitles") => "Sous-titres",
        ("controls", "mouse") => "Souris",
        ("controls", "actions") => "Actions",
        ("controls", "keys") => "Attribution des touches",
        ("interface", "chat") => "Chat",
        ("interface", "narrator") => "Narration",
        ("interface", "notify") => "Notifications & serveurs",
        ("interface", "access") => "Accessibilité & affichage",
        ("advanced", "packs") => "Ressources & langue",
        ("advanced", "network") => "Réseau",
        _ => "Divers",
    };
    crate::lang::get_or(&key, fallback)
}

/// How a row is edited.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Bool,
    Number,
    Enum,
    Text,
    /// A key binding: a keycap that waits for a press.
    Key,
}

/// One option, as the page holds it.
struct Row {
    key: String,
    label: String,
    value: String,
    cat: usize,
    /// The named block of its category it sits under.
    section: &'static str,
    kind: Kind,
    min: f64,
    max: f64,
    step: f64,
    /// The option's declared type is `"int"`: anything written to it must be a whole number.
    integer: bool,
    choices: Vec<String>,
    /// Another binding holds the same key.
    conflict: bool,
}

/// What a press tells the game.
pub enum Ask {
    None,
    /// Apply `key` to `value`, the way `options-set` does.
    Set(String, String),
    /// Put these keys back to their defaults.
    ResetSection(Vec<String>),
    /// Run `name` from `shaderpacks/`, or none at all.
    Shader(Option<String>),
    /// Open one of the two pack folders.
    OpenPacksFolder(&'static str),
    /// A shader pack's own option changed: the game runs the pack again with it.
    ShaderOptionsChanged,
    /// Leave the page.
    Close,
}

/// One line of the list.
enum Item<'a> {
    /// A block's caption, with its category, its block id and the category's index.
    Block(&'static str, &'static str, usize),
    /// A setting.
    Row(&'a Row),
}

/// The captions' band, above their settings.
const HEAD_H: f32 = 20.0;

/// The settings page: the rail's category, the search, the scroll and the values.
pub struct SettingsPage {
    rows: Vec<Row>,
    cats: Vec<&'static str>,
    cat: usize,
    scroll: f32,
    query: String,
    focus: bool,
    drag: Option<(String, [f32; 4])>,
    /// The language list for the `lang` row, when the game supplies one: each
    /// entry's own name and region, as `pack.mcmeta` gives them.
    languages: Vec<horizon_client_core::lang::LanguageInfo>,
    /// The list's height, as the last layout measured it, for the scroll's bounds.
    view: std::cell::Cell<f32>,
    /// The dropdown a press opened: its row, its anchor, its scroll.
    drop: std::cell::RefCell<Option<Open>>,
    /// The binding waiting for a key: its row's key.
    capturing: Option<String>,
    /// The pack popup, when one is open.
    packs: std::cell::RefCell<Option<Packs>>,
    /// Where the two pack folders are, and the shader pack the game runs.
    game_dir: std::path::PathBuf,
    shader_pack: String,
    /// The pack icons already uploaded into the atlas, at the atlas revision they were.
    icons_sent: std::cell::RefCell<(u64, std::collections::HashSet<String>)>,
    /// A change the game refused, with the moment it arrived: drawn for a few seconds so a press
    /// that cannot be applied says so instead of doing nothing (and never ends the session).
    refused: Option<(String, std::time::Instant)>,
}

/// A dropdown left open: the row it belongs to, the row's rectangle, and the first choice shown.
#[derive(Clone)]
struct Open {
    key: String,
    rect: [f32; 4],
    scroll: usize,
}

impl SettingsPage {
    /// The page on a snapshot of `file`, on the category that holds `key`.
    pub fn open(file: &OptionsFile, key: Option<&str>) -> SettingsPage {
        let mut page = SettingsPage {
            rows: Vec::new(),
            cats: GROUPS.iter().map(|g| g.id).collect(),
            cat: 0,
            scroll: 0.0,
            query: String::new(),
            focus: false,
            drag: None,
            languages: Vec::new(),
            view: std::cell::Cell::new(262.0),
            drop: std::cell::RefCell::new(None),
            capturing: None,
            packs: std::cell::RefCell::new(None),
            game_dir: std::path::PathBuf::new(),
            shader_pack: String::new(),
            icons_sent: std::cell::RefCell::new((0, std::collections::HashSet::new())),
            refused: None,
        };
        page.refresh(file);
        if let Some(key) = key
            && let Some(row) = page.rows.iter().find(|r| r.key == key)
        {
            page.cat = row.cat;
        }
        page
    }

    /// The languages the `lang` row may cycle through, in the order they read.
    pub fn set_languages(&mut self, infos: Vec<horizon_client_core::lang::LanguageInfo>) {
        self.languages = infos;
        self.languages
            .sort_by(|a, b| a.label().to_lowercase().cmp(&b.label().to_lowercase()));
    }

    /// How a language reads in the list: its own name and region (`Français
    /// (Canada)`), not one name for every variant of it.
    fn language_label(&self, code: &str) -> String {
        if let Some(info) = self.languages.iter().find(|i| i.code == code) {
            return info.label();
        }
        language_name(code)
    }

    /// Copy the file's values in, keeping the scroll and the search.
    /// Show that a change was refused: the row stays as it was, the reason appears under the
    /// title, and the session carries on. Called when the game will not take a value.
    pub fn refuse(&mut self, reason: String) {
        self.refused = Some((reason, std::time::Instant::now()));
    }

    /// The refusal still worth drawing, and how bright: it fades over its last second.
    fn refusal(&self) -> Option<(&str, u8)> {
        let (text, at) = self.refused.as_ref()?;
        let age = at.elapsed().as_secs_f32();
        let life = 6.0;
        if age > life {
            return None;
        }
        let fade = ((life - age) / 1.0).clamp(0.0, 1.0);
        Some((text.as_str(), (fade * 255.0) as u8))
    }

    pub fn refresh(&mut self, file: &OptionsFile) {
        self.rows.clear();
        for key in crate::options_file::keys() {
            let Some(described) = file.describe(key) else {
                continue;
            };
            let kind = match described.get("type").and_then(|t| t.as_str()) {
                Some("bool") => Kind::Bool,
                Some("enum") => Kind::Enum,
                Some("int" | "double") => Kind::Number,
                // The language is a list of the packs' own names, not a free string.
                _ if key == "lang" => Kind::Enum,
                // A binding is a keycap that waits for a press, not a string to walk through.
                _ if key.starts_with("key_key.") => Kind::Key,
                _ => Kind::Text,
            };
            let value = match described.get("value") {
                Some(serde_json::Value::String(s)) => s.clone(),
                Some(serde_json::Value::Number(n)) => n.to_string(),
                Some(serde_json::Value::Bool(b)) => b.to_string(),
                _ => String::new(),
            };
            let choices: Vec<String> = described
                .get("choices")
                .and_then(|c| c.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default();
            let cat = cat_of(key);
            self.rows.push(Row {
                key: key.to_owned(),
                label: label(key),
                value,
                cat,
                section: block_of(key),
                kind,
                min: described.get("min").and_then(|v| v.as_f64()).unwrap_or(0.0),
                max: described.get("max").and_then(|v| v.as_f64()).unwrap_or(1.0),
                integer: described
                    .get("type")
                    .and_then(|v| v.as_str())
                    .is_some_and(|kind| kind == "int"),
                step: described
                    .get("step")
                    .and_then(|v| v.as_f64())
                    .filter(|s| *s > 0.0)
                    .unwrap_or_else(|| {
                        let (lo, hi) = (
                            described.get("min").and_then(|v| v.as_f64()).unwrap_or(0.0),
                            described.get("max").and_then(|v| v.as_f64()).unwrap_or(1.0),
                        );
                        // An integer option steps by one, whatever its range says: a range of
                        // two was being read as "small, so a hundredth", and the drag wrote
                        // "1.49" into a field that only takes whole numbers.
                        if described.get("type").and_then(|v| v.as_str()) == Some("int") {
                            1.0
                        } else if (hi - lo) <= 2.0 {
                            0.01
                        } else {
                            1.0
                        }
                    }),
                choices,
                conflict: false,
            });
        }
        // Two actions on one key: the page says so, in red, rather than hiding it.
        let mut taken: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
        for row in self.rows.iter().filter(|r| r.kind == Kind::Key) {
            if !row.value.is_empty() {
                *taken.entry(row.value.clone()).or_default() += 1;
            }
        }
        for row in self.rows.iter_mut().filter(|r| r.kind == Kind::Key) {
            row.conflict = taken.get(&row.value).copied().unwrap_or(0) > 1;
        }
        self.clamp_scroll();
    }

    /// The category names, as the rail draws them.
    fn cat_title(id: &str) -> String {
        let (key, fallback) = match id {
            "general" => ("horizon.settings.cat.general", "Général"),
            "graphics" => ("horizon.settings.cat.graphics", "Graphismes"),
            "audio" => ("horizon.settings.cat.audio", "Audio"),
            "controls" => ("horizon.settings.cat.controls", "Contrôles"),
            "interface" => ("horizon.settings.cat.interface", "Interface"),
            _ => ("horizon.settings.cat.advanced", "Avancé"),
        };
        crate::lang::get_or(key, fallback)
    }

    /// The rows of the chosen category that match the search, in file order.
    fn shown(&self) -> Vec<&Row> {
        let needle = self.query.trim().to_lowercase();
        self.rows
            .iter()
            .filter(|r| needle.is_empty() || r.label.to_lowercase().contains(&needle))
            .filter(|r| !needle.is_empty() || r.cat == self.cat)
            .collect()
    }

    /// The list's lines, top to bottom, with their offset from the content's top and their
    /// height: a block's caption, then its settings, then the next caption. The drawing and the
    /// presses both walk this list, so a click can never land on the wrong row.
    fn items(&self) -> Vec<(f32, f32, Item<'_>)> {
        let mut out = Vec::new();
        let mut y = 0.0;
        let mut last: Option<(usize, &'static str)> = None;
        for row in self.shown() {
            if last != Some((row.cat, row.section)) {
                out.push((
                    y,
                    HEAD_H,
                    Item::Block(GROUPS[row.cat].id, row.section, row.cat),
                ));
                y += HEAD_H;
                last = Some((row.cat, row.section));
            }
            out.push((y, ROW_STEP, Item::Row(row)));
            y += ROW_STEP;
        }
        out
    }

    /// The list's whole height, captions included.
    fn content(&self) -> f32 {
        self.items().last().map_or(0.0, |(y, h, _)| y + h)
    }

    fn clamp_scroll(&mut self) {
        let max = (self.content() - self.view.get()).max(0.0);
        self.scroll = self.scroll.clamp(0.0, max);
    }

    /// Where the pack folders are, and the shader pack the game runs, for the pack popups.
    pub fn set_pack_dirs(&mut self, game_dir: &Path, shader_pack: &str) {
        self.game_dir = game_dir.to_path_buf();
        self.shader_pack = shader_pack.to_owned();
    }

    /// The rail's items: the six categories, then the two pack popups.
    fn rail(&self) -> Vec<(&'static str, String)> {
        let mut out: Vec<(&'static str, String)> = self
            .cats
            .iter()
            .map(|id| (*id, SettingsPage::cat_title(id)))
            .collect();
        out.push(("shaders", crate::lang::get_or("horizon.settings.shaders", "Packs de shaders")));
        out.push((
            "resourcepacks",
            crate::lang::get_or("horizon.settings.resourcepacks", "Packs de ressources"),
        ));
        out.push(("mods", crate::lang::get_or("horizon.settings.mods", "Mods")));
        out
    }

    /// The pack popup for `kind`: what the folder holds, and what is already running.
    fn scan_packs(&self, kind: PacksKind) -> Packs {
        let mut items = Vec::new();
        match kind {
            PacksKind::Mods => items = self.scan_mods(),
            PacksKind::Resources => {
                let dir = self.game_dir.join("resourcepacks");
                let enabled: Vec<String> = self
                    .rows
                    .iter()
                    .find(|r| r.key == "resourcePacks")
                    .and_then(|r| serde_json::from_str::<Vec<String>>(&r.value).ok())
                    .unwrap_or_default();
                items.push(PackItem {
                    key: "vanilla".to_owned(),
                    name: crate::lang::get_or("pack.vanilla.name", "Default"),
                    detail: crate::lang::get_or("pack.vanilla.description", "The look of the game"),
                    on: true,
                    icon: None,
                    shader: None,
                    file: String::new(),
                });
                if let Ok(entries) = std::fs::read_dir(&dir) {
                    let mut paths: Vec<_> = entries.flatten().map(|e| e.path()).collect();
                    paths.sort();
                    for path in paths {
                        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                            continue;
                        };
                        if name.starts_with('.') || name.starts_with("_") {
                            continue;
                        }
                        let is_dir = path.is_dir();
                        if !is_dir && !path.extension().is_some_and(|e| e == "zip") {
                            continue;
                        }
                        let key = if is_dir {
                            format!("folder/{name}")
                        } else {
                            format!("file/{name}")
                        };
                        let pretty = if is_dir {
                            name.to_owned()
                        } else {
                            name.strip_suffix(".zip").unwrap_or(name).to_owned()
                        };
                        let detail = pack_description(&path).unwrap_or_else(|| {
                            crate::lang::get_or("horizon.settings.pack_default", "Pack de ressources")
                        });
                        let on = enabled.iter().any(|e| e == &key);
                        items.push(PackItem {
                            key,
                            name: pretty_pack(&pretty),
                            detail,
                            on,
                            icon: pack_icon(&path),
                            shader: None,
                            file: name.to_owned(),
                        });
                    }
                }
            }
            PacksKind::Shaders => {
                let dir = self.game_dir.join("shaderpacks");
                items.push(PackItem {
                    key: String::new(),
                    name: crate::lang::get_or("horizon.settings.no_shader", "Aucun shader"),
                    detail: crate::lang::get_or("horizon.settings.no_shader_hint", "L'apparence du jeu, sans post-traitement"),
                    on: self.shader_pack.is_empty(),
                    icon: None,
                    shader: None,
                    file: String::new(),
                });
                for entry in crate::shader_pack_list::scan(&dir) {
                    let path = dir.join(&entry.file);
                    let name_file = entry.file.clone();
                    let kind = match entry.kind {
                        crate::shader_pack_list::Kind::Horizon => "Horizon",
                        crate::shader_pack_list::Kind::Classic => "Classique",
                    };
                    let on = entry.key == self.shader_pack;
                    let mut detail = match pack_size(&path) {
                        Some(size) => format!("{kind} • {size}"),
                        None => kind.to_owned(),
                    };
                    // A Horizon pack that offers options says so on its row.
                    if entry.kind == crate::shader_pack_list::Kind::Horizon && !entry.options.is_empty()
                    {
                        detail = format!("{detail} · {} {}", entry.options.len(), tr("horizon.settings.options_noun", "options"));
                    }
                    items.push(PackItem {
                        key: entry.key.clone(),
                        name: pretty_pack(&entry.title),
                        detail,
                        on,
                        icon: pack_icon(&dir.join(&entry.file)),
                        shader: Some(entry),
                        file: name_file.clone(),
                    });
                }
            }
        }
        Packs {
            kind,
            items,
            scroll: 0.0,
            view: PacksView::List,
            opt_scroll: 0.0,
            drag: None,
            sheet: None,
        }
    }

    /// The mods folder's packages, on when `horizon-mods.txt` names them.
    fn scan_mods(&self) -> Vec<PackItem> {
        let dir = self.game_dir.join(crate::mod_list::DIR);
        let list = crate::mod_list::ModList::load(&self.game_dir);
        let mut files: Vec<std::path::PathBuf> = std::fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                path.extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("hmod"))
            })
            .collect();
        files.sort();
        files
            .into_iter()
            .map(|path| {
                let stem = path
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let (id, name, detail, icon) = match horizon_mod_package::Package::read(&path) {
                    Ok(package) => (
                        package.manifest.id.clone(),
                        package.manifest.name.clone(),
                        package.manifest.version.clone(),
                        package
                            .icon
                            .as_ref()
                            .and_then(|icon| crate::hud::decode_image_bytes(icon.bytes()).ok())
                            .map(|(w, h, pixels)| scale_icon(w, h, &pixels)),
                    ),
                    // A package this build refuses is still listed, so the row says why.
                    Err(error) => (
                        stem.clone(),
                        stem.replace(['_', '-'], " "),
                        error,
                        None,
                    ),
                };
                PackItem {
                    on: list.enabled.contains(&id),
                    key: id,
                    name,
                    detail: format!(
                        "{} • {detail}",
                        crate::lang::get_or("horizon.settings.mods_kind", "Mod Horizon")
                    ),
                    icon,
                    shader: None,
                    file: String::new(),
                }
            })
            .collect()
    }

    /// The popup's answer to a press: a row's toggle, the footer, the close.
    fn click_packs(&mut self, x: f32, y: f32, w: f32, h: f32, right: bool) -> Ask {
        let Some(packs) = self.packs.borrow().clone() else {
            return Ask::None;
        };
        if matches!(packs.view, PacksView::Options { .. }) {
            return self.click_pack_options(x, y, w, h, right);
        }
        let l = Packs::lay(&packs, w, h);
        let cursor = (x, y);
        if !inside(cursor, l.panel) {
            self.packs.borrow_mut().take();
            return Ask::None;
        }
        if inside(cursor, l.close) {
            self.packs.borrow_mut().take();
            return Ask::None;
        }
        if inside(cursor, l.open_folder) {
            return match packs.kind {
                PacksKind::Shaders => Ask::OpenPacksFolder("shaderpacks"),
                PacksKind::Resources => Ask::OpenPacksFolder("resourcepacks"),
                PacksKind::Mods => Ask::OpenPacksFolder(crate::mod_list::DIR),
            };
        }
        if inside(cursor, l.done) {
            self.packs.borrow_mut().take();
            return Ask::None;
        }
        let index = ((y - l.list[1] + packs.scroll) / PACK_ROW).floor() as usize;
        // The gear on a pack's row: its own settings, without turning the pack on or off.
        let gear = packs
            .items
            .get(index)
            .filter(|item| packs.kind == PacksKind::Shaders && !item.file.is_empty())
            .map(|_| {
                [
                    l.list[0] + l.list[2] - 58.0,
                    l.list[1] + index as f32 * PACK_ROW - packs.scroll + 12.0,
                    18.0,
                    18.0,
                ]
            });
        if let Some(gear) = gear
            && inside(cursor, gear)
        {
            let sheet = self.open_pack_sheet(index);
            if let Some(open) = self.packs.borrow_mut().as_mut() {
                open.view = PacksView::Options { pack: index };
                open.opt_scroll = 0.0;
                open.drag = None;
                open.sheet = sheet;
            }
            return Ask::None;
        }
        let Some(item) = packs.items.get(index) else {
            return Ask::None;
        };
        // A mod's row writes `horizon-mods.txt`: what the next start loads, and what the Mods
        // page reads too. A mod is not a pack: there is no order and no "none".
        if packs.kind == PacksKind::Mods {
            let mut list = crate::mod_list::ModList::load(&self.game_dir);
            if item.on {
                list.enabled.remove(&item.key);
            } else {
                list.enabled.insert(item.key.clone());
            }
            list.save(&self.game_dir);
            if let Some(open) = self.packs.borrow_mut().as_mut()
                && let Some(row) = open.items.get_mut(index)
            {
                row.on = !item.on;
            }
            return Ask::None;
        }
        // "Aucun shader" turns them all off; a running pack turns off; one off turns on.
        if packs.kind == PacksKind::Shaders {
            let any_on = packs.items.iter().any(|p| p.on);
            let turn_on = !item.on && !item.key.is_empty();
            self.packs.borrow_mut().take();
            if turn_on {
                return Ask::Shader(Some(item.key.clone()));
            }
            if any_on {
                return Ask::Shader(None);
            }
            return Ask::None;
        }
        // Resources: rebuild the ordered list, `vanilla` always first, from the row's own value.
        let mut list: Vec<String> = Vec::new();
        list.push("vanilla".to_owned());
        let current: Vec<String> = self
            .rows
            .iter()
            .find(|r| r.key == "resourcePacks")
            .and_then(|r| serde_json::from_str::<Vec<String>>(&r.value).ok())
            .unwrap_or_default();
        for key in current {
            if key == "vanilla" {
                continue;
            }
            if key != item.key
                && packs.items.iter().any(|p| p.key == key)
            {
                list.push(key);
            }
        }
        if !item.on {
            list.push(item.key.clone());
        }
        self.packs.borrow_mut().take();
        Ask::Set(
            "resourcePacks".to_owned(),
            serde_json::to_string(&list).unwrap_or_else(|_| "[]".to_owned()),
        )
    }

    /// The page's geometry, shared by the drawing and the presses.
    fn layout(&self, w: f32, h: f32) -> Lay {
        let side = crate::design::space::SIDE;
        let card = [side, side, w - side * 2.0, h - side * 2.0];
        let close = [card[0] + card[2] - 22.0, card[1] + 9.0, 14.0, 14.0];
        let search = [
            card[0] + 136.0,
            card[1] + 9.0,
            card[2] - 168.0,
            crate::design::space::ROW_S,
        ];
        let rail_x = card[0] + 11.0;
        let rail_w = crate::design::space::RAIL;
        let mut items = Vec::new();
        let mut y = card[1] + 34.0;
        for _ in 0..self.cats.len() + 3 {
            // A rail item on the compact row, one gap between rows: the same rhythm as Jouer's
            // tabs and Amis' list.
            items.push([rail_x, y, rail_w, crate::design::space::ROW_S]);
            y += crate::design::space::ROW_S + crate::design::space::GAP_S;
        }
        let list_top = card[1] + 34.0;
        let list = [
            rail_x + rail_w + 12.0,
            list_top,
            card[2] - rail_w - 34.0,
            card[3] - 56.0,
        ];
        self.view.set(list[3]);
        let reset = [list[0], card[1] + card[3] - 26.0, 66.0, 18.0];
        let done = [reset[0] + reset[2] + 8.0, reset[1], 66.0, 18.0];
        Lay {
            card,
            close,
            search,
            items,
            list,
            reset,
            done,
        }
    }

    /// Draw the page; `cursor` lights the pill and the row under the pointer.
    pub fn draw(
        &self,
        atlas: &HudAtlas,
        batch: &mut HudBatch,
        cursor: (f32, f32),
        w: f32,
        h: f32,
    ) {
        let l = self.layout(w, h);
        design::page(batch, atlas, [w, h]);
        design::glass(batch, atlas, l.card, 12.0);

        // The header: the title, the search, the close cross.
        design::text_big(
            batch,
            atlas,
            &crate::lang::get_or("horizon.settings.title", "Paramètres"),
            l.card[0] + 14.0,
            l.card[1] + 12.0,
            2.0,
            design::ink(),
            false,
        );
        if let Some((reason, alpha)) = self.refusal() {
            let room = (l.search[0] - l.card[0] - 28.0).max(60.0);
            batch.text(
                atlas,
                &fit(atlas, reason, room),
                l.card[0] + 14.0,
                l.card[1] + 32.0,
                tone(design::DANGER, alpha),
                false,
            );
        }
        design::field(batch, atlas, l.search, self.focus);
        crate::icon::draw(
            batch,
            atlas,
            "search",
            [l.search[0] + 6.0, l.search[1] + 5.0, 8.0, 8.0],
            tone(0x9a86ff, 150),
        );
        let text = if self.query.is_empty() {
            crate::lang::get_or("horizon.settings.search", "Rechercher un réglage…")
        } else {
            self.query.clone()
        };
        batch.text(
            atlas,
            &fit(atlas, &text, l.search[2] - 22.0),
            l.search[0] + 18.0,
            l.search[1] + 5.0,
            if self.query.is_empty() {
                tone(0x9a86ff, 100)
            } else {
                design::ink()
            },
            false,
        );
        design::icon_button(
            batch,
            atlas,
            l.close,
            "x",
            design::Tone::Ghost,
            inside(cursor, l.close),
        );

        // The rail: one pill per category, then the two pack popups, the chosen one filled.
        let rail = self.rail();
        for (i, item) in l.items.iter().enumerate() {
            let Some((id, label)) = rail.get(i) else {
                continue;
            };
            let chosen = i == self.cat;
            let glyph = match *id {
                "shaders" => Some("sparkle"),
                "resourcepacks" => Some("folder"),
                "mods" => Some("blocks"),
                _ => None,
            };
            design::pill(
                batch,
                atlas,
                *item,
                &fit(atlas, label, item[2] - if glyph.is_some() { 26.0 } else { 12.0 }),
                glyph,
                if chosen {
                    design::Tone::Primary
                } else {
                    design::Tone::Quiet
                },
                inside(cursor, *item),
                true,
            );
        }

        // The list, in its own clipped window: a caption per block, then its settings.
        let items = self.items();
        let rows = items.iter().filter(|(_, _, i)| matches!(i, Item::Row(_))).count();
        let first = batch.vertices.len();
        if rows == 0 {
            design::caption(
                batch,
                atlas,
                &crate::lang::get_or("horizon.settings.none", "Aucun réglage ne correspond"),
                l.list[0] + 6.0,
                l.list[1] + 10.0,
            );
        }
        for (offset, height, item) in &items {
            let y = l.list[1] + offset - self.scroll;
            if y + height < l.list[1] || y > l.list[1] + l.list[3] {
                continue;
            }
            match item {
                Item::Block(group, block, cat) => {
                    let caption = block_title(GROUPS[*cat].id, block);
                    design::caption(
                        batch,
                        atlas,
                        &caption,
                        l.list[0] + 3.0,
                        y + 7.0,
                    );
                    let cw = HudBatch::text_width(atlas, &caption);
                    design::rounded(
                        batch,
                        atlas,
                        [l.list[0] + cw + 10.0, y + 10.0, l.list[2] - cw - 34.0, 1.0],
                        0.5,
                        tone(0xffffff, 18),
                    );
                    // The block's own reset, for the groups of bindings above all.
                    let reset = [l.list[0] + l.list[2] - 14.0, y + 2.0, 12.0, 12.0];
                    let hot = inside(cursor, reset);
                    crate::icon::draw(
                        batch,
                        atlas,
                        "refresh",
                        [reset[0] + 1.0, reset[1] + 1.0, 10.0, 10.0],
                        tone(0x9a86ff, if hot { 235 } else { 90 }),
                    );
                    let _ = group;
                }
                Item::Row(row) => {
                    let rect = [l.list[0], y, l.list[2], height - 2.0];
                    let hover = inside(cursor, rect);
                    design::glass_row(batch, atlas, rect, 5.0, hover);
                    let capture = self.capturing.as_deref() == Some(row.key.as_str());
                    if capture {
                        design::rounded(batch, atlas, rect, 5.0, tone(0x9a86ff, 40));
                    }
                    batch.text(
                        atlas,
                        &fit(atlas, &row.label, rect[2] - 118.0),
                        rect[0] + 9.0,
                        rect[1] + 7.0,
                        if hover { design::ink() } else { tone(design::INK, 225) },
                        false,
                    );
                    if row.conflict {
                        crate::icon::draw(
                            batch,
                            atlas,
                            "alert",
                            [rect[0] + 3.0, rect[1] + 7.0, 8.0, 8.0],
                            tone(DANGER, 220),
                        );
                    }
                    self.draw_widget(atlas, batch, row, rect, cursor, capture);
                }
            }
        }
        batch.clip_since(
            first,
            l.list[0],
            l.list[1],
            l.list[0] + l.list[2],
            l.list[1] + l.list[3],
        );

        // The dropdown a press opened, over the rows.
        if let Some(open) = self.drop.borrow().clone()
            && let Some(row) = self.rows.iter().find(|r| r.key == open.key)
        {
            let choices = self.choices_for(row);
            if !choices.is_empty() {
                let (panel, shown) = self.drop_panel(&l, &open, choices.len());
                let at = self.chosen(row, &choices);
                design::glass(batch, atlas, panel, 9.0);
                let first = batch.vertices.len();
                let start = open.scroll.min(choices.len().saturating_sub(1));
                for (i, choice) in choices.iter().enumerate().skip(start).take(shown) {
                    let item = [
                        panel[0] + 4.0,
                        panel[1] + 4.0 + (i - start) as f32 * 14.0,
                        panel[2] - 8.0,
                        13.0,
                    ];
                    if inside(cursor, item) {
                        design::rounded(batch, atlas, item, 5.0, tone(0xffffff, 18));
                    }
                    if i == at {
                        crate::icon::draw(
                            batch,
                            atlas,
                            "check",
                            [item[0] + 3.0, item[1] + 3.0, 7.0, 7.0],
                            tone(0x9a86ff, 255),
                        );
                    }
                    let text = if row.key == "lang" {
                        self.language_label(choice)
                    } else {
                        enum_label(&row.key, choice)
                    };
                    batch.text(
                        atlas,
                        &fit(atlas, &text, item[2] - 24.0),
                        item[0] + 14.0,
                        item[1] + 3.0,
                        if i == at { design::ink() } else { tone(design::INK, 225) },
                        false,
                    );
                }
                batch.clip_since(
                    first,
                    panel[0],
                    panel[1],
                    panel[0] + panel[2],
                    panel[1] + panel[3],
                );
                if choices.len() > shown {
                    let track = [panel[0] + panel[2] - 4.0, panel[1] + 4.0, 2.0, panel[3] - 8.0];
                    design::rounded(batch, atlas, track, 1.0, tone(0xffffff, 16));
                    let len = (shown as f32 / choices.len() as f32) * track[3];
                    let pos = start as f32 / (choices.len() - shown) as f32;
                    design::rounded(
                        batch,
                        atlas,
                        [track[0], track[1] + pos * (track[3] - len), 2.0, len],
                        1.0,
                        tone(0x9a86ff, 190),
                    );
                }
            }
        }

        // The scrollbar, when the list is longer than its window.
        let total = self.content();
        if total > l.list[3] {
            let track = [l.list[0] + l.list[2] + 4.0, l.list[1], 3.0, l.list[3]];
            design::rounded(batch, atlas, track, 1.5, tone(0xffffff, 16));
            let len = (l.list[3] / total * l.list[3]).max(12.0);
            let pos = (self.scroll / (total - l.list[3])).clamp(0.0, 1.0);
            design::rounded(
                batch,
                atlas,
                [track[0], track[1] + pos * (l.list[3] - len), 3.0, len],
                1.5,
                tone(0x9a86ff, 190),
            );
        }

        // The footer: reset, and the one button that leaves the page.
        design::pill(
            batch,
            atlas,
            l.reset,
            &crate::lang::get_or("horizon.settings.reset", "Réinitialiser"),
            Some("refresh"),
            design::Tone::Ghost,
            inside(cursor, l.reset),
            true,
        );
        design::pill(
            batch,
            atlas,
            l.done,
            &crate::lang::get_or("horizon.settings.done", "Terminé"),
            Some("check"),
            design::Tone::Primary,
            inside(cursor, l.done),
            true,
        );
        // The number of settings the search keeps, spelled out: a bare figure beside the
        // buttons read as a leftover.
        let count = crate::lang::get_or("horizon.settings.count", "%s réglages")
            .replace("%s", &rows.to_string());
        let cw = HudBatch::text_width(atlas, &count);
        batch.text(
            atlas,
            &count,
            l.done[0] + l.done[2] + 8.0,
            l.done[1] + 4.0,
            tone(design::MUTED, 200),
            false,
        );
        let _ = cw;

        // The pack popup, over everything. The borrow ends on the clone: `draw_packs` reads the
        // page's other cells, and a `Ref` held across it is what panicked ("already borrowed").
        let open = self.packs.borrow().clone();
        if let Some(mut packs) = open {
            self.draw_packs(atlas, batch, cursor, w, h, &mut packs);
            // The clamped scroll goes back to the popup the presses read.
            if let Some(open) = self.packs.borrow_mut().as_mut() {
                open.scroll = packs.scroll;
            }
        }
    }


    /// A pack's own settings: the options its manifest or its sources declare, on the screens its
    /// pages or its `shaders.properties` lay out.
    fn draw_pack_options(
        &self,
        atlas: &HudAtlas,
        batch: &mut HudBatch,
        cursor: (f32, f32),
        packs: &mut Packs,
        l: &PacksLay,
    ) {
        // The scroll settles first: what follows only reads the sheet.
        let content = packs.options_content();
        packs.opt_scroll = packs.opt_scroll.clamp(0.0, (content - l.list[3]).max(0.0));
        let Some(sheet) = packs.sheet.as_ref() else {
            return;
        };
        let name = packs.shown().map_or_else(String::new, |item| item.name.clone());
        design::icon_button(
            batch,
            atlas,
            l.back,
            "chevron-left",
            design::Tone::Ghost,
            inside(cursor, l.back),
        );
        design::text_big(
            batch,
            atlas,
            &design::fit(atlas, &name, l.panel[2] - 200.0),
            l.panel[0] + 36.0,
            l.panel[1] + 10.0,
            1.5,
            design::ink(),
            false,
        );
        design::icon_button(
            batch,
            atlas,
            l.close,
            "x",
            design::Tone::Ghost,
            inside(cursor, l.close),
        );
        // What is on the screen, and how much of the pack's settings the player moved.
        let mut subtitle = format!(
            "{} {}",
            sheet.option_count(),
            tr("horizon.settings.options_noun", "options")
        );
        if let Some(screen) = sheet.crumbs().get(sheet.crumb()).filter(|s| !s.is_empty()) {
            subtitle.push_str(" · ");
            subtitle.push_str(screen);
        }
        let changed = sheet.changed_count();
        if changed > 0 {
            subtitle.push_str(&format!(
                " · {changed} {}",
                tr("horizon.settings.options_changed", "modifiées")
            ));
        }
        subtitle.push_str(" · ");
        subtitle.push_str(&tr(
            "horizon.settings.options_hint",
            "clic droit : valeur par défaut",
        ));
        batch.text(
            atlas,
            &design::fit(atlas, &subtitle, l.panel[2] - 60.0),
            l.panel[0] + 36.0,
            l.panel[1] + 27.0,
            design::tone(design::MUTED, 235),
            false,
        );
        for (index, rect) in l.tabs.iter().enumerate() {
            let Some(label) = sheet.crumbs().get(index).cloned() else {
                continue;
            };
            let hot = inside(cursor, *rect);
            if index == sheet.crumb() {
                design::chip(batch, atlas, *rect, &label, design::PRIMARY);
            } else {
                design::pill(
                    batch,
                    atlas,
                    *rect,
                    &design::fit(atlas, &label, rect[2] - 10.0),
                    None,
                    if hot {
                        design::Tone::Primary
                    } else {
                        design::Tone::Quiet
                    },
                    hot,
                    true,
                );
            }
        }

        // The cells, scrolled and clipped to the card's middle band.
        let cells = sheet.cells();
        let first = batch.vertices.len();
        for (cell, rect) in pack_cells(l.list, &cells, sheet.columns(), OPT_ROW, packs.opt_scroll) {
            if rect[1] + rect[3] < l.list[1] || rect[1] > l.list[1] + l.list[3] {
                continue;
            }
            if cell == crate::pack_options::Cell::Empty {
                continue;
            }
            let hot = inside(cursor, rect);
            design::glass_row(batch, atlas, rect, 8.0, hot);
            let (label, detail) = (sheet.label(&cell), sheet.detail(&cell));
            let (control, value) = match &cell {
                crate::pack_options::Cell::Option(name) => sheet.control(name),
                crate::pack_options::Cell::Screen(_)
                | crate::pack_options::Cell::Profile
                | crate::pack_options::Cell::Empty => {
                    (crate::pack_options::Control::Button, String::new())
                }
            };
            let button = control == crate::pack_options::Control::Button;
            let changed = matches!(&cell, crate::pack_options::Cell::Option(_))
                && sheet.modified(match &cell {
                    crate::pack_options::Cell::Option(name) => name.as_str(),
                    _ => "",
                });
            let ctrl_w = if button {
                0.0
            } else {
                (rect[2] * 0.42).clamp(80.0, 150.0)
            };
            let ctrl_x = rect[0] + rect[2] - ctrl_w - 8.0;
            let room = if button {
                rect[2] - 34.0
            } else {
                (ctrl_x - rect[0] - 14.0).max(20.0)
            };
            // A dot in front of an option the player moved: what a reset would undo.
            if changed {
                design::rounded(
                    batch,
                    atlas,
                    [rect[0] + 6.0, rect[1] + 9.5, 3.0, 3.0],
                    1.5,
                    design::tone(design::ACCENT, 255),
                );
            }
            batch.text(
                atlas,
                &design::fit(atlas, &label, room),
                rect[0] + 13.0,
                rect[1] + 6.0,
                design::tone(design::INK, 250),
                false,
            );
            if !detail.is_empty() {
                batch.text(
                    atlas,
                    &design::fit(atlas, &detail, room),
                    rect[0] + 13.0,
                    rect[1] + 19.0,
                    design::tone(design::MUTED, 205),
                    false,
                );
            }
            match control {
                crate::pack_options::Control::Button => {
                    crate::icon::draw(
                        batch,
                        atlas,
                        "chevron-right",
                        [rect[0] + rect[2] - 20.0, rect[1] + rect[3] / 2.0 - 5.0, 10.0, 10.0],
                        design::tone(design::ACCENT, if hot { 255 } else { 200 }),
                    );
                }
                crate::pack_options::Control::Switch { on } => {
                    let track = [rect[0] + rect[2] - 30.0, rect[1] + 16.0, 24.0, 12.0];
                    design::rounded(
                        batch,
                        atlas,
                        track,
                        6.0,
                        if on {
                            design::tone(design::PRIMARY, 255)
                        } else {
                            design::tone(0xffffff, 26)
                        },
                    );
                    design::rounded(
                        batch,
                        atlas,
                        [
                            track[0] + if on { 13.0 } else { 1.5 },
                            track[1] + 1.5,
                            9.0,
                            9.0,
                        ],
                        4.5,
                        if on {
                            design::tone(0xffffff, 250)
                        } else {
                            design::tone(0x9a86ff, 170)
                        },
                    );
                }
                crate::pack_options::Control::Slider { at } => {
                    let track = [ctrl_x, rect[1] + 19.0, (ctrl_w - 40.0).max(8.0), 3.0];
                    design::rounded(batch, atlas, track, 1.5, design::tone(0xffffff, 30));
                    design::rounded(
                        batch,
                        atlas,
                        [track[0], track[1], track[2] * at, 3.0],
                        1.5,
                        design::tone(design::PRIMARY, 230),
                    );
                    design::rounded(
                        batch,
                        atlas,
                        [track[0] + track[2] * at - 2.5, track[1] - 2.0, 5.0, 7.0],
                        2.0,
                        if hot {
                            design::tone(0xffffff, 250)
                        } else {
                            design::tone(0xc9bfff, 240)
                        },
                    );
                    let width = HudBatch::text_width(atlas, &value);
                    batch.text(
                        atlas,
                        &design::fit(atlas, &value, 40.0),
                        rect[0] + rect[2] - 6.0 - width.min(40.0),
                        rect[1] + 15.0,
                        design::tone(design::INK_SOFT, 245),
                        false,
                    );
                }
                crate::pack_options::Control::Stepper => {
                    // The value between two arrows, fitted to the room between them.
                    let arrow_l = [ctrl_x, rect[1] + 12.0, 14.0, 18.0];
                    let arrow_r = [rect[0] + rect[2] - 22.0, rect[1] + 12.0, 14.0, 18.0];
                    let value_w = (arrow_r[0] - arrow_l[0] - 18.0).max(24.0);
                    let text = design::fit(atlas, &value, value_w);
                    let width = HudBatch::text_width(atlas, &text);
                    batch.text(
                        atlas,
                        &text,
                        arrow_l[0] + 14.0 + (value_w - width) / 2.0,
                        rect[1] + 16.0,
                        design::tone(design::INK, 250),
                        false,
                    );
                    crate::icon::draw(
                        batch,
                        atlas,
                        "chevron-left",
                        [arrow_l[0] + 2.0, arrow_l[1] + 4.0, 10.0, 10.0],
                        design::tone(design::ACCENT, 210),
                    );
                    crate::icon::draw(
                        batch,
                        atlas,
                        "chevron-right",
                        [arrow_r[0] + 2.0, arrow_r[1] + 4.0, 10.0, 10.0],
                        design::tone(design::ACCENT, 210),
                    );
                }
            }
        }
        batch.clip_since(first, l.list[0], l.list[1], l.list[0] + l.list[2], l.list[1] + l.list[3]);
        for (step, alpha) in [(0.0, 60), (5.0, 34), (10.0, 14)] {
            batch.fill(
                atlas,
                l.list[0],
                l.list[1] + l.list[3] - 15.0 + step,
                l.list[2],
                5.0,
                design::tone(0x0e0719, alpha),
            );
        }
        if content > l.list[3] {
            design::scrollbar(
                batch,
                atlas,
                l.list[0] + l.list[2] + 1.0,
                l.list[1],
                l.list[1] + l.list[3],
                content,
                packs.opt_scroll,
            );
        }
        if cells.is_empty() {
            let text = tr(
                "horizon.settings.options_empty",
                "Ce pack ne déclare aucune option sur cette page.",
            );
            batch.text(
                atlas,
                &design::fit(atlas, &text, l.panel[2] - 60.0),
                l.list[0] + 6.0,
                l.list[1] + 12.0,
                design::tone(design::MUTED, 235),
                false,
            );
        }
        // The footer: every option back to its own value, and done.
        design::pill(
            batch,
            atlas,
            l.open_folder,
            &tr("horizon.settings.reset_options", "Réinitialiser"),
            Some("refresh"),
            design::Tone::Ghost,
            inside(cursor, l.open_folder),
            true,
        );
        design::pill(
            batch,
            atlas,
            l.done,
            &crate::lang::get_or("horizon.settings.done", "Terminé"),
            Some("check"),
            design::Tone::Primary,
            inside(cursor, l.done),
            true,
        );
    }

    /// The settings sheet of the pack at `index`: its manifest's options, or the screens its
    /// sources and `shaders.properties` lay out.
    fn open_pack_sheet(&self, index: usize) -> Option<crate::pack_options::Sheet> {
        let packs = self.packs.borrow().clone()?;
        let item = packs.items.get(index)?;
        let language = self
            .rows
            .iter()
            .find(|row| row.key == "lang")
            .map(|row| row.value.clone())
            .unwrap_or_else(|| "en_us".to_owned());
        let dir = self.game_dir.join(crate::shader_pack_list::DIR);
        let sheet = crate::pack_options::Sheet::read(&dir, &item.file, &item.file, &language);
        if sheet.is_none() {
            log::warn!("shader pack {}: options could not be read", item.file);
        }
        sheet
    }

    /// A pack option's values, written where the game reads them.
    fn save_pack_options(&self, packs: &Packs) {
        if let Some(sheet) = &packs.sheet {
            sheet.save(&self.game_dir.join(crate::shader_pack_list::DIR));
        }
    }

    /// A pack's own settings: one control's press.
    fn click_pack_options(&mut self, x: f32, y: f32, w: f32, h: f32, right: bool) -> Ask {
        let Some(packs) = self.packs.borrow().clone() else {
            return Ask::None;
        };
        let l = packs.lay(w, h);
        let cursor = (x, y);
        if inside(cursor, l.close) || inside(cursor, l.done) {
            self.packs.borrow_mut().take();
            return Ask::None;
        }
        if inside(cursor, l.back) {
            // A pack's own screen closes first: the arrow leaves the pack from its first one.
            let mut changed = false;
            if let Some(open) = self.packs.borrow_mut().as_mut() {
                let up = open.sheet.as_mut().is_some_and(|sheet| sheet.up());
                if up {
                    open.opt_scroll = 0.0;
                } else {
                    open.view = PacksView::List;
                    open.opt_scroll = 0.0;
                    open.sheet = None;
                }
                open.drag = None;
                changed = up;
            }
            let _ = changed;
            return Ask::None;
        }
        if inside(cursor, l.open_folder) {
            if let Some(open) = self.packs.borrow_mut().as_mut()
                && let Some(sheet) = open.sheet.as_mut()
            {
                sheet.reset();
            }
            let open = self.packs.borrow().clone();
            if let Some(open) = open {
                self.save_pack_options(&open);
            }
            return Ask::ShaderOptionsChanged;
        }
        for (index, rect) in l.tabs.iter().enumerate() {
            if inside(cursor, *rect) {
                if let Some(open) = self.packs.borrow_mut().as_mut()
                    && let Some(sheet) = open.sheet.as_mut()
                {
                    sheet.go(index);
                    open.opt_scroll = 0.0;
                }
                return Ask::None;
            }
        }
        let (cells, columns) = match packs.sheet.as_ref() {
            Some(sheet) => (sheet.cells(), sheet.columns()),
            None => return Ask::None,
        };
        for (cell, rect) in pack_cells(l.list, &cells, columns, OPT_ROW, packs.opt_scroll) {
            if !inside(cursor, rect) || cell == crate::pack_options::Cell::Empty {
                continue;
            }
            return self.press_cell(cell, rect, x, right);
        }
        Ask::None
    }

    /// One cell of a pack's settings pressed: a switch flips, a slider takes the pointer's place,
    /// a stepper steps, a button opens what it names.
    fn press_cell(
        &mut self,
        cell: crate::pack_options::Cell,
        rect: [f32; 4],
        x: f32,
        right: bool,
    ) -> Ask {
        use crate::pack_options::{Cell, Control};
        let ctrl_w = (rect[2] * 0.42).clamp(80.0, 150.0);
        let ctrl_x = rect[0] + rect[2] - ctrl_w - 8.0;
        let mut drag = None;
        let mut changed = false;
        {
            let mut packs = self.packs.borrow_mut();
            let Some(open) = packs.as_mut() else {
                return Ask::None;
            };
            let Some(sheet) = open.sheet.as_mut() else {
                return Ask::None;
            };
            match &cell {
                Cell::Empty => {}
                Cell::Screen(screen) => sheet.open_screen(&screen.clone()),
                Cell::Profile => sheet.next_profile(),
                Cell::Option(name) => {
                    let (control, _) = sheet.control(name);
                    // A right press on any option puts it back to the pack's own value.
                    if right {
                        sheet.reset_option(name);
                    } else {
                        match control {
                            Control::Switch { .. } => sheet.cycle(name, false),
                            Control::Stepper => {
                                let back = x < ctrl_x + 22.0;
                                sheet.cycle(name, back);
                            }
                            Control::Slider { .. } => {
                                let track = [ctrl_x, rect[1] + 19.0, (ctrl_w - 40.0).max(8.0), 3.0];
                                let at = ((x - track[0]) / track[2]).clamp(0.0, 1.0);
                                sheet.set_position(name, at);
                                drag = Some((name.clone(), track));
                            }
                            Control::Button => {}
                        }
                    }
                    changed = true;
                }
            }
            open.drag = drag;
            if matches!(cell, Cell::Screen(_) | Cell::Profile) {
                open.opt_scroll = 0.0;
            }
        }
        let open = self.packs.borrow().clone();
        if let Some(open) = open {
            self.save_pack_options(&open);
        }
        if changed {
            Ask::ShaderOptionsChanged
        } else {
            Ask::None
        }
    }

    /// A pack popup: a glass card of packs, each with its icon, its name, its toggle.
    fn draw_packs(
        &self,
        atlas: &HudAtlas,
        batch: &mut HudBatch,
        cursor: (f32, f32),
        w: f32,
        h: f32,
        packs: &mut Packs,
    ) {
        // A veil over the settings behind it.
        batch.fill(atlas, 0.0, 0.0, w, h, 0x90140a26);
        let l = Packs::lay(packs, w, h);
        design::rounded(batch, atlas, l.panel, 12.0, design::tone(0x0e0719, 255));
        design::glass(batch, atlas, l.panel, 12.0);
        if matches!(packs.view, PacksView::Options { .. }) {
            self.draw_pack_options(atlas, batch, cursor, packs, &l);
            return;
        }
        let title = match packs.kind {
            PacksKind::Shaders => crate::lang::get_or("horizon.settings.shaders", "Packs de shaders"),
            PacksKind::Resources => {
                crate::lang::get_or("horizon.settings.resourcepacks", "Packs de ressources")
            }
            PacksKind::Mods => crate::lang::get_or("horizon.settings.mods", "Mods"),
        };
        design::text_big(
            batch,
            atlas,
            &title,
            l.panel[0] + 14.0,
            l.panel[1] + 10.0,
            1.5,
            design::ink(),
            false,
        );
        // What is in the list, and what is running: the two things a pack page must say.
        let folder = match packs.kind {
            PacksKind::Shaders => "shaderpacks",
            PacksKind::Resources => "resourcepacks",
            PacksKind::Mods => crate::mod_list::DIR,
        };
        let noun = match packs.kind {
            PacksKind::Mods => tr("horizon.settings.mods_noun", "mods"),
            _ => tr("horizon.settings.packs_count", "packs"),
        };
        let mut subtitle = format!("{} {} · {folder}/", packs.items.len(), noun);
        if let Some(active) = packs.items.iter().find(|item| item.on && !item.key.is_empty()) {
            subtitle = format!("{subtitle} · {} {}", tr("horizon.settings.active", "actif :"), active.name);
        }
        batch.text(
            atlas,
            &design::fit(atlas, &subtitle, l.panel[2] - 60.0),
            l.panel[0] + 14.0,
            l.panel[1] + 27.0,
            design::tone(design::MUTED, 235),
            false,
        );
        if packs.kind == PacksKind::Mods {
            let note = tr(
                "horizon.settings.mods_note",
                "Un mod coché est chargé au prochain démarrage du jeu.",
            );
            batch.text(
                atlas,
                &design::fit(atlas, &note, l.panel[2] - 60.0),
                l.panel[0] + 14.0,
                l.panel[1] + 37.0,
                design::tone(design::PRIMARY, 235),
                false,
            );
        }
        design::icon_button(
            batch,
            atlas,
            l.close,
            "x",
            design::Tone::Ghost,
            inside(cursor, l.close),
        );

        // The list, clipped to the card's middle band.
        let first = batch.vertices.len();
        packs.scroll = packs.scroll.clamp(0.0, (packs.content() - l.list[3]).max(0.0));
        for (index, item) in packs.items.iter().enumerate() {
            let y = l.list[1] + index as f32 * PACK_ROW - packs.scroll;
            if y + PACK_ROW < l.list[1] || y > l.list[1] + l.list[3] {
                continue;
            }
            let rect = [l.list[0], y, l.list[2], PACK_ROW - 4.0];
            let hot = inside(cursor, rect);
            if item.on {
                design::rounded(batch, atlas, rect, 8.0, design::tone(design::PRIMARY, 70));
                design::rounded(
                    batch,
                    atlas,
                    [rect[0], rect[1] + 7.0, 3.0, rect[3] - 14.0],
                    1.5,
                    design::tone(design::ACCENT, 255),
                );
            } else if hot {
                design::glass_row(batch, atlas, rect, 8.0, true);
            } else {
                design::glass_row(batch, atlas, rect, 8.0, false);
            }
            // The pack's own icon, at a size a player can recognise.
            let tile = [rect[0] + 8.0, rect[1] + 5.0, 26.0, 26.0];
            design::rounded(batch, atlas, tile, 6.0, design::tone(0x0a0518, 255));
            if item.key.is_empty() {
                batch.fill_gradient(
                    atlas,
                    (tile[0], tile[1], 26.0, 26.0),
                    design::tone(pack_tint(&item.name), 70),
                    design::tone(0x120a20, 255),
                );
                crate::icon::draw(
                    batch,
                    atlas,
                    "sparkle",
                    [tile[0] + 7.0, tile[1] + 7.0, 12.0, 12.0],
                    design::tone(design::INK, 220),
                );
            } else if !self.pack_icon_patch(atlas, batch, packs, index, tile[0], tile[1]) {
                let rgb = pack_tint(&item.name);
                batch.fill_gradient(
                    atlas,
                    (tile[0], tile[1], 26.0, 26.0),
                    design::tone(rgb, 90),
                    design::tone(0x120a20, 255),
                );
                // No icon of its own: the pack's initials, which say more than a generic glyph.
                let initials: String = item
                    .name
                    .split(|c: char| c == '-' || c == '_' || c == ' ')
                    .filter(|word| !word.is_empty())
                    .take(2)
                    .filter_map(|word| word.chars().next())
                    .collect::<String>()
                    .to_uppercase();
                let initials = if initials.is_empty() {
                    match packs.kind {
                        PacksKind::Shaders => "S".to_owned(),
                        PacksKind::Resources => "R".to_owned(),
                        PacksKind::Mods => "M".to_owned(),
                    }
                } else {
                    initials
                };
                let width = HudBatch::text_width(atlas, &initials);
                batch.text(
                    atlas,
                    &initials,
                    tile[0] + (tile[2] - width) / 2.0,
                    tile[1] + 9.0,
                    design::tone(rgb, 240),
                    false,
                );
            }
            let text_x = rect[0] + 42.0;
            let room = (rect[2] - 42.0 - 100.0).max(20.0);
            batch.text(
                atlas,
                &design::fit(atlas, &item.name, room),
                text_x,
                rect[1] + 6.0,
                if item.on {
                    design::tone(design::INK, 255)
                } else {
                    design::tone(design::INK_SOFT, 245)
                },
                false,
            );
            batch.text(
                atlas,
                &design::fit(atlas, &item.detail, room),
                text_x,
                rect[1] + 18.0,
                design::tone(design::MUTED, 210),
                false,
            );
            // A shader pack offers its own settings screen here: a Horizon pack's manifest
            // options, or a `shaders/` pack's screens.
            let offers = packs.kind == PacksKind::Shaders && !item.file.is_empty();
            if offers {
                let button = [rect[0] + rect[2] - 58.0, rect[1] + 12.0, 18.0, 18.0];
                design::icon_button(
                    batch,
                    atlas,
                    button,
                    "settings",
                    if inside(cursor, button) {
                        design::Tone::Primary
                    } else {
                        design::Tone::Quiet
                    },
                    inside(cursor, button),
                );
            }
            if item.on {
                let label = tr("horizon.settings.on", "Actif");
                let width = HudBatch::text_width(atlas, &label) + 12.0;
                let right = if offers { rect[0] + rect[2] - 64.0 } else { rect[0] + rect[2] - 40.0 };
                design::chip(
                    batch,
                    atlas,
                    [right - width, rect[1] + 11.0, width, 15.0],
                    &label,
                    design::PRIMARY,
                );
            }
            // The switch.
            let track = [rect[0] + rect[2] - 32.0, rect[1] + 13.0, 24.0, 12.0];
            design::rounded(
                batch,
                atlas,
                track,
                6.0,
                if item.on {
                    design::tone(design::PRIMARY, 255)
                } else {
                    design::tone(0xffffff, 26)
                },
            );
            design::rounded(
                batch,
                atlas,
                [
                    track[0] + if item.on { 13.0 } else { 1.5 },
                    track[1] + 1.5,
                    9.0,
                    9.0,
                ],
                4.5,
                if item.on {
                    design::tone(0xffffff, 250)
                } else {
                    design::tone(0x9a86ff, 170)
                },
            );
        }
        batch.clip_since(first, l.list[0], l.list[1], l.list[0] + l.list[2], l.list[1] + l.list[3]);
        if packs.content() > l.list[3] {
            for (step, alpha) in [(0.0, 60), (5.0, 34), (10.0, 14)] {
                batch.fill(
                    atlas,
                    l.list[0],
                    l.list[1] + l.list[3] - 15.0 + step,
                    l.list[2],
                    5.0,
                    design::tone(0x0e0719, alpha),
                );
            }
            design::scrollbar(
                batch,
                atlas,
                l.list[0] + l.list[2] + 1.0,
                l.list[1],
                l.list[1] + l.list[3],
                packs.content(),
                packs.scroll,
            );
        }
        if packs.items.is_empty() {
            let text = match packs.kind {
                PacksKind::Mods => tr(
                    "horizon.settings.empty_mods",
                    "Ce dossier est vide : dépose un mod dedans, puis rouvre cette page.",
                ),
                _ => tr(
                    "horizon.settings.packs_empty",
                    "Ce dossier est vide : dépose un pack dedans, puis rouvre cette page.",
                ),
            };
            let lines = design::wrap_lines(atlas, &text, l.panel[2] - 60.0, 3);
            let mut ty = l.list[1] + 12.0;
            for line in lines {
                batch.text(
                    atlas,
                    &line,
                    l.list[0] + 6.0,
                    ty,
                    design::tone(design::MUTED, 235),
                    false,
                );
                ty += 12.0;
            }
        }

        // The footer: open the folder, and done.
        design::pill(
            batch,
            atlas,
            l.open_folder,
            &crate::lang::get_or("horizon.settings.open_folder", "Ouvrir le dossier"),
            Some("folder"),
            design::Tone::Ghost,
            inside(cursor, l.open_folder),
            true,
        );
        design::pill(
            batch,
            atlas,
            l.done,
            &crate::lang::get_or("horizon.settings.done", "Terminé"),
            Some("check"),
            design::Tone::Primary,
            inside(cursor, l.done),
            true,
        );
    }

    /// Upload a pack's icon into a free world-icon slot, once per atlas revision.
    fn pack_icon_patch(
        &self,
        atlas: &HudAtlas,
        batch: &mut HudBatch,
        packs: &Packs,
        index: usize,
        x: f32,
        y: f32,
    ) -> bool {
        let Some(item) = packs.items.get(index) else {
            return false;
        };
        let Some(pixels) = &item.icon else {
            return false;
        };
        let slot = index % crate::hud::WORLD_ICON_SLOTS;
        let name = format!("horizon/world-icon{slot}");
        let Some(rect) = atlas.sprites.get(&name) else {
            return false;
        };
        let mut sent = self.icons_sent.borrow_mut();
        if sent.0 != atlas.revision {
            sent.0 = atlas.revision;
            sent.1.clear();
        }
        let sent_key = format!("{name}:{}", item.key);
        if !sent.1.contains(&sent_key) {
            batch.patches.push(crate::font::Patch {
                x: (rect.u0 * atlas.width as f32).round() as u32,
                y: (rect.v0 * atlas.height as f32).round() as u32,
                width: 64,
                height: 64,
                rgba: pixels.clone(),
            });
            sent.1.insert(sent_key);
        }
        let start = batch.vertices.len();
        batch.sprite_scaled(atlas, &name, x, y, 18.0, 18.0, u32::MAX);
        // A 64-pixel icon at 18: sampled smoothly, not blockily.
        batch.blend_since(start, crate::hud::Blend::Linear);
        true
    }

    /// The control at the right of a row.
    fn draw_widget(
        &self,
        atlas: &HudAtlas,
        batch: &mut HudBatch,
        row: &Row,
        rect: [f32; 4],
        cursor: (f32, f32),
        capture: bool,
    ) {
        let area = widget_rect(rect);
        match row.kind {
            Kind::Bool => {
                let on = row.value == "true";
                let track = [area[0], rect[1] + 6.0, 16.0, 9.0];
                design::rounded(
                    batch,
                    atlas,
                    track,
                    4.0,
                    if on {
                        tone(design::PRIMARY, 255)
                    } else {
                        tone(0xffffff, 22)
                    },
                );
                let knob = [
                    track[0] + if on { 8.0 } else { 1.0 },
                    track[1] + 1.0,
                    7.0,
                    7.0,
                ];
                if inside(cursor, rect) {
                    design::rounded(batch, atlas, knob, 3.0, tone(0xffffff, 250));
                } else {
                    design::rounded(batch, atlas, knob, 3.0, tone(0xffffff, 235));
                }
            }
            Kind::Enum => {
                let choices = self.choices_for(row);
                let at = self.chosen(row, &choices);
                let text = match choices.get(at) {
                    Some(choice) if row.key == "lang" => self.language_label(choice),
                    Some(choice) => enum_label(&row.key, choice),
                    None => row.value.clone(),
                };
                let pill = [area[0], rect[1] + 3.0, 96.0, 16.0];
                design::pill(
                    batch,
                    atlas,
                    pill,
                    &fit(atlas, &text, 74.0),
                    None,
                    design::Tone::Quiet,
                    inside(cursor, rect),
                    true,
                );
                crate::icon::draw(
                    batch,
                    atlas,
                    if self.drop.borrow().as_ref().is_some_and(|d| d.key == row.key) {
                        "chevron-up"
                    } else {
                        "chevron-down"
                    },
                    [pill[0] + pill[2] - 13.0, pill[1] + 5.0, 8.0, 8.0],
                    tone(0x9a86ff, 190),
                );
            }
            Kind::Number => {
                let track = [area[0], rect[1] + 9.0, 60.0, 3.0];
                design::rounded(batch, atlas, track, 1.5, tone(0xffffff, 30));
                let span = (row.max - row.min).max(f64::EPSILON);
                let at = ((row.value.parse::<f64>().unwrap_or(row.min) - row.min) / span)
                    .clamp(0.0, 1.0) as f32;
                design::rounded(
                    batch,
                    atlas,
                    [track[0], track[1], track[2] * at, 3.0],
                    1.5,
                    tone(0x9a86ff, 220),
                );
                let knob_x = track[0] + track[2] * at - 2.5;
                design::rounded(
                    batch,
                    atlas,
                    [knob_x, track[1] - 2.0, 5.0, 7.0],
                    2.0,
                    if inside(cursor, rect) {
                        tone(0xffffff, 250)
                    } else {
                        tone(0xc9bfff, 240)
                    },
                );
                let shown = number_text(row);
                let sw = HudBatch::text_width(atlas, &shown);
                batch.text(
                    atlas,
                    &shown,
                    track[0] + track[2] + 6.0,
                    rect[1] + 7.0,
                    design::ink(),
                    false,
                );
                let _ = sw;
            }
            Kind::Key => {
                // A keycap: a small square of key, the layout's letter inside it, and an edge
                // that lights under the pointer. A press on it waits for the next key.
                let label = if capture {
                    crate::lang::get_or("horizon.settings.press_key", "Touche…")
                } else {
                    key_cap(&row.value)
                };
                let text_w = HudBatch::text_width(atlas, &label);
                let cap_w = (text_w + 12.0).max(22.0).min(96.0);
                let cap = [
                    rect[0] + rect[2] - cap_w - 6.0,
                    rect[1] + 3.0,
                    cap_w,
                    16.0,
                ];
                let hot = inside(cursor, cap) || capture;
                let rgb = if row.conflict {
                    DANGER
                } else if hot {
                    design::ACCENT
                } else {
                    design::EDGE
                };
                design::rounded(batch, atlas, cap, 4.0, tone(0x090412, 255));
                design::rounded(batch, atlas, cap, 4.0, tone(rgb, if hot { 90 } else { 55 }));
                // The key's top light: the relief that says "this is a key".
                design::rounded(
                    batch,
                    atlas,
                    [cap[0] + 2.0, cap[1] + 1.0, cap[2] - 4.0, 1.0],
                    0.5,
                    tone(0xffffff, 26),
                );
                batch.text(
                    atlas,
                    &fit(atlas, &label, cap[2] - 8.0),
                    cap[0] + (cap[2] - text_w.min(cap[2] - 8.0)) / 2.0,
                    cap[1] + 4.0,
                    if row.conflict {
                        tone(DANGER, 240)
                    } else if hot {
                        design::ink()
                    } else {
                        tone(design::INK_SOFT, 235)
                    },
                    false,
                );
            }
            Kind::Text => {
                let shown = if row.key == "soundDevice" || row.key == "micDevice" {
                    device_label(&row.value)
                } else if row.key == "resourcePacks" || row.key == "incompatibleResourcePacks" {
                    pack_count(&row.value)
                } else if row.key == "lang" {
                    self.language_label(&row.value)
                } else {
                    row.value.clone()
                };
                batch.text(
                    atlas,
                    &fit(atlas, &shown, 96.0),
                    area[0],
                    rect[1] + 7.0,
                    tone(design::MUTED, 235),
                    false,
                );
            }
        }
    }

    /// The choices a row offers: the language list for `lang`, the file's own otherwise.
    fn choices_for(&self, row: &Row) -> Vec<String> {
        if row.key == "lang" && !self.languages.is_empty() {
            self.languages.iter().map(|i| i.code.clone()).collect()
        } else {
            row.choices.clone()
        }
    }

    /// Whether a row opens a dropdown instead of cycling on a press.
    fn is_dropdown(&self, row: &Row) -> bool {
        (row.kind == Kind::Enum && self.choices_for(row).len() > 3)
            || (row.key == "lang" && !self.languages.is_empty())
    }

    /// The chosen choice's index, for the language list compared by code.
    fn chosen(&self, row: &Row, choices: &[String]) -> usize {
        if row.key == "lang" {
            choices.iter().position(|c| c == &row.value).unwrap_or(0)
        } else {
            row.value.parse::<usize>().unwrap_or(0).min(choices.len().saturating_sub(1))
        }
    }

    /// The panel a row's dropdown opens, and how many choices it shows.
    fn drop_panel(&self, l: &Lay, open: &Open, count: usize) -> ([f32; 4], usize) {
        let shown = count.clamp(1, 8);
        let h = shown as f32 * 14.0 + 8.0;
        let w = 136.0;
        let x = (l.list[0] + l.list[2] - w).max(l.list[0]);
        let mut y = open.rect[1] + open.rect[3] + 2.0;
        if y + h > l.list[1] + l.list[3] {
            y = (open.rect[1] - h - 2.0).max(l.list[1]);
        }
        ([x, y, w, h], shown)
    }

    /// A press: the close cross, the rail, the search, a row's widget, the footer.
    pub fn click(&mut self, x: f32, y: f32, w: f32, h: f32, right: bool) -> Ask {
        let l = self.layout(w, h);
        let cursor = (x, y);
        if inside(cursor, l.close) {
            if self.packs.borrow().is_some() {
                self.packs.borrow_mut().take();
                return Ask::None;
            }
            return Ask::Close;
        }
        // The pack popup takes every press while it is up.
        if self.packs.borrow().is_some() {
            return self.click_packs(x, y, w, h, right);
        }
        if inside(cursor, l.search) {
            self.focus = true;
            return Ask::None;
        }
        // A binding waiting for a key gives up on any press.
        if self.capturing.take().is_some() {
            return Ask::None;
        }
        // An open dropdown takes the press before anything under it.
        let open_dropdown = self.drop.borrow().clone();
        if let Some(open) = open_dropdown {
            let mut chosen = None;
            let mut same_row = false;
            if let Some(row) = self.rows.iter().find(|r| r.key == open.key) {
                let choices = self.choices_for(row);
                let (panel, shown) = self.drop_panel(&l, &open, choices.len());
                if inside(cursor, panel) {
                    for (i, choice) in choices.iter().enumerate().skip(open.scroll).take(shown) {
                        let item = [
                            panel[0] + 4.0,
                            panel[1] + 4.0 + (i - open.scroll) as f32 * 14.0,
                            panel[2] - 8.0,
                            13.0,
                        ];
                        if inside(cursor, item) {
                            chosen = Some((row.key.clone(), choice.clone()));
                        }
                    }
                } else if inside(cursor, open.rect) {
                    same_row = true;
                }
            }
            self.drop.borrow_mut().take();
            if let Some((key, value)) = chosen {
                return Ask::Set(key, value);
            }
            if same_row {
                return Ask::None;
            }
        }
        self.focus = false;
        for (i, item) in l.items.iter().enumerate() {
            if !inside(cursor, *item) {
                continue;
            }
            // The two last pills open a popup instead of switching category.
            match i {
                n if n == self.cats.len() => {
                    *self.packs.borrow_mut() = Some(self.scan_packs(PacksKind::Shaders));
                    return Ask::None;
                }
                n if n == self.cats.len() + 1 => {
                    *self.packs.borrow_mut() = Some(self.scan_packs(PacksKind::Resources));
                    return Ask::None;
                }
                n if n == self.cats.len() + 2 => {
                    *self.packs.borrow_mut() = Some(self.scan_packs(PacksKind::Mods));
                    return Ask::None;
                }
                n => {
                    self.cat = n;
                    self.scroll = 0.0;
                    self.query.clear();
                    return Ask::None;
                }
            }
        }
        if inside(cursor, l.reset) {
            return Ask::Set(String::from("\u{1}reset"), String::new());
        }
        if inside(cursor, l.done) {
            return Ask::Close;
        }
        if !inside(cursor, l.list) {
            return Ask::None;
        }
        let at = y - l.list[1] + self.scroll;
        let items = self.items();
        let mut hit: Option<(f32, f32, &Item)> = None;
        for (offset, height, item) in &items {
            if at >= *offset && at < offset + height {
                hit = Some((*offset, *height, item));
                break;
            }
        }
        let Some((offset, height, item)) = hit else {
            return Ask::None;
        };
        match item {
            Item::Block(_, block, cat) => {
                // The caption's own reset: only the settings under it.
                let reset = [l.list[0] + l.list[2] - 14.0, l.list[1] + offset - self.scroll + 2.0, 12.0, 12.0];
                if inside(cursor, reset) {
                    let keys: Vec<String> = self
                        .rows
                        .iter()
                        .filter(|r| r.cat == *cat && r.section == *block)
                        .map(|r| r.key.clone())
                        .collect();
                    return Ask::ResetSection(keys);
                }
                Ask::None
            }
            Item::Row(row) => {
                let rect = [l.list[0], l.list[1] + offset - self.scroll, l.list[2], height - 2.0];
                let key = row.key.clone();
                if row.kind == Kind::Key {
                    // A keycap waits for the next key pressed.
                    self.capturing = Some(key);
                    return Ask::None;
                }
                if key == "soundDevice" || key == "micDevice" {
                    // The devices the system reports are the choices: a press walks them.
                    return Ask::Set(key.clone(), next_device(&key, &row.value, right));
                }
                // A row with many choices opens the list; the press lands on a choice, not on
                // "next".
                if self.is_dropdown(row) {
                    *self.drop.borrow_mut() = Some(Open {
                        key,
                        rect,
                        scroll: 0,
                    });
                    return Ask::None;
                }
                let mut start_drag = None;
                let value = match row.kind {
                    Kind::Key => return Ask::None,
                    Kind::Bool => {
                        if row.value == "true" {
                            "false".to_owned()
                        } else {
                            "true".to_owned()
                        }
                    }
                    Kind::Enum => {
                        let n = row.choices.len().max(1);
                        let at = row.value.parse::<usize>().unwrap_or(0);
                        let next = if right {
                            (at + n - 1) % n
                        } else {
                            (at + 1) % n
                        };
                        row.choices
                            .get(next)
                            .cloned()
                            .unwrap_or_else(|| row.value.clone())
                    }
                    Kind::Number => {
                        let area = widget_rect(rect);
                        let at = ((x - area[0]) / 60.0).clamp(0.0, 1.0) as f64;
                        let raw = row.min + at * (row.max - row.min);
                        let snapped = (raw / row.step).round() * row.step;
                        let value = snapped.clamp(row.min, row.max);
                        start_drag = Some((key.clone(), area));
                        if row.step >= 1.0 {
                            format!("{}", value.round() as i64)
                        } else {
                            format!("{value:.2}")
                        }
                    }
                    Kind::Text => {
                        if key == "lang" && !self.languages.is_empty() {
                            let at = self
                                .languages
                                .iter()
                                .position(|c| c.code == row.value)
                                .unwrap_or(0);
                            let next = if right {
                                (at + self.languages.len() - 1) % self.languages.len()
                            } else {
                                (at + 1) % self.languages.len()
                            };
                            self.languages[next].code.clone()
                        } else {
                            return Ask::None;
                        }
                    }
                };
                if let Some(drag) = start_drag {
                    self.drag = Some(drag);
                }
                Ask::Set(key, value)
            }
        }
    }

    /// A drag on a slider keeps setting the value under the pointer.
    pub fn drag(&mut self, x: f32) -> Ask {
        // A pack's own slider moves while the button is held, and its file is written as it goes.
        if let Some((name, track)) = self.packs.borrow().as_ref().and_then(|packs| packs.drag.clone()) {
            let at = ((x - track[0]) / track[2].max(1.0)).clamp(0.0, 1.0);
            {
                let mut packs = self.packs.borrow_mut();
                let Some(open) = packs.as_mut() else {
                    return Ask::None;
                };
                let Some(sheet) = open.sheet.as_mut() else {
                    return Ask::None;
                };
                sheet.set_position(&name, at);
            }
            let open = self.packs.borrow().clone();
            if let Some(open) = open {
                self.save_pack_options(&open);
            }
            return Ask::ShaderOptionsChanged;
        }
        let Some((key, area)) = self.drag.clone() else {
            return Ask::None;
        };
        let Some(row) = self.rows.iter().find(|r| r.key == key) else {
            return Ask::None;
        };
        let at = ((x - area[0]) / 60.0).clamp(0.0, 1.0) as f64;
        let raw = row.min + at * (row.max - row.min);
        let snapped = (raw / row.step).round() * row.step;
        let value = snapped.clamp(row.min, row.max);
        if row.integer || row.step >= 1.0 {
            Ask::Set(key, format!("{}", value.round() as i64))
        } else {
            Ask::Set(key, format!("{value:.2}"))
        }
    }

    pub fn release(&mut self) {
        self.drag = None;
        if let Some(packs) = self.packs.borrow_mut().as_mut() {
            packs.drag = None;
        }
    }

    /// Whether a binding is waiting for a key, so every press goes to it.
    pub fn capturing(&self) -> bool {
        self.capturing.is_some()
    }

    /// Whether a pack popup is up.
    pub fn packs_open(&self) -> bool {
        self.packs.borrow().is_some()
    }

    pub fn wheel(&mut self, amount: f32) {
        // A pack popup scrolls its own list, or the options it shows.
        if let Some(packs) = self.packs.borrow_mut().as_mut() {
            if matches!(packs.view, PacksView::Options { .. }) {
                packs.opt_scroll = (packs.opt_scroll - amount * 16.0).max(0.0);
            } else {
                packs.scroll -= amount * 18.0;
                packs.scroll = packs.scroll.max(0.0);
            }
            return;
        }
        // An open dropdown scrolls its own choices.
        let open_dropdown = self.drop.borrow().clone();
        if let Some(open) = open_dropdown
            && let Some(row) = self.rows.iter().find(|r| r.key == open.key)
        {
            let count = self.choices_for(row).len();
            let max = count.saturating_sub(8) as i32;
            let step = if amount > 0.0 { 1 } else { -1 };
            let next = (open.scroll as i32 + step).clamp(0, max) as usize;
            if let Some(open) = self.drop.borrow_mut().as_mut() {
                open.scroll = next;
            }
            return;
        }
        self.scroll -= amount * 14.0;
        self.clamp_scroll();
    }

    /// The keyboard: text in the search, Backspace, Escape to leave.
    pub fn key(&mut self, key: winit::keyboard::KeyCode) -> Ask {
        use winit::keyboard::KeyCode;
        // A keycap waiting for a press takes it: Escape gives up, Suppr unbinds, anything else
        // becomes the action's key.
        if let Some(binding) = self.capturing.clone() {
            match key {
                KeyCode::Escape => {
                    self.capturing = None;
                    return Ask::None;
                }
                KeyCode::Backspace | KeyCode::Delete => {
                    self.capturing = None;
                    return Ask::Set(binding, "key.keyboard.unknown".to_owned());
                }
                _ => {
                    match crate::keybinds::key_name(key) {
                        Some(name) => {
                            self.capturing = None;
                            return Ask::Set(binding, name.to_owned());
                        }
                        // The log says whether the press arrived at all: a keycap that stays
                        // waiting while the player presses a key is either a key this table
                        // does not know or an event that never reached the page.
                        None => log::info!("Horizon: the keycap got {key:?}, which has no name"),
                    }
                    return Ask::None;
                }
            }
        }
        if self.packs_open() && key == KeyCode::Escape {
            self.packs.borrow_mut().take();
            return Ask::None;
        }
        match key {
            KeyCode::Escape => {
                if self.drop.borrow().is_some() {
                    self.drop.borrow_mut().take();
                    Ask::None
                } else {
                    Ask::Close
                }
            }
            KeyCode::Backspace => {
                if self.focus && !self.query.is_empty() {
                    self.query.pop();
                    self.scroll = 0.0;
                }
                Ask::None
            }
            KeyCode::ArrowDown => {
                self.scroll += ROW_STEP;
                self.clamp_scroll();
                Ask::None
            }
            KeyCode::ArrowUp => {
                self.scroll -= ROW_STEP;
                self.clamp_scroll();
                Ask::None
            }
            _ => Ask::None,
        }
    }

    pub fn type_text(&mut self, text: &str) {
        if self.focus {
            self.query.push_str(text);
            self.scroll = 0.0;
        }
    }

    /// Whether the search box takes the keyboard.
    pub fn typing(&self) -> bool {
        self.focus
    }

    /// The search box's place on screen, for the caret.
    pub fn focused_rect(&self, w: f32, h: f32) -> Option<[f32; 4]> {
        self.focus.then(|| self.layout(w, h).search)
    }
}

/// Which pack folder a popup lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PacksKind {
    Shaders,
    Resources,
    Mods,
}

/// One pack in a popup: what it is called, what it says of itself, and whether it is running.
#[derive(Clone)]
struct PackItem {
    /// The key the game enables it by (`file/x.zip`, `folder/x`, a Horizon pack's id).
    key: String,
    name: String,
    detail: String,
    on: bool,
    /// Its `pack.png` / `shaders.png`, decoded once when the popup opens.
    icon: Option<Vec<u8>>,
    /// A Horizon shader pack: its manifest, and the values the game runs it with.
    shader: Option<crate::shader_pack_list::Entry>,
    /// Its folder or file name in `shaderpacks`, for the pack's own options.
    file: String,
}

/// What a pack page shows: its list, or one pack's own options.
#[derive(Clone, Copy, Debug, PartialEq)]
enum PacksView {
    List,
    Options {
        /// The pack's index in `Packs::items`.
        pack: usize,
    },
}

/// A pack popup: its kind, its packs, its scroll, and the pack whose options it shows.
#[derive(Clone)]
struct Packs {
    kind: PacksKind,
    items: Vec<PackItem>,
    scroll: f32,
    view: PacksView,
    /// The options screen's own scroll.
    opt_scroll: f32,
    /// A slider of the options screen under the pointer: its option, and its track.
    drag: Option<(String, [f32; 4])>,
    /// The options of the pack shown: its manifest's, or its sources'.
    sheet: Option<crate::pack_options::Sheet>,
}

impl Packs {
    /// The pack whose options are shown, when one is.
    fn shown(&self) -> Option<&PackItem> {
        match self.view {
            PacksView::Options { pack, .. } => self.items.get(pack),
            PacksView::List => None,
        }
    }

    /// The pack whose options are shown, to change one of them.
    fn shown_mut(&mut self) -> Option<&mut PackItem> {
        match self.view {
            PacksView::Options { pack, .. } => self.items.get_mut(pack),
            PacksView::List => None,
        }
    }

    /// How many screens the pack's options have, as the tabs along the top count them.
    fn screens(&self) -> usize {
        self.sheet.as_ref().map_or(0, |sheet| sheet.crumbs().len())
    }

    /// The height of the options screen's list, scrolled as it is.
    fn options_content(&self) -> f32 {
        let Some(sheet) = &self.sheet else {
            return 0.0;
        };
        let rows = sheet.cells().len().div_ceil(usize::from(sheet.columns().max(1)));
        rows as f32 * OPT_ROW
    }
}

/// A pack popup's boxes.
struct PacksLay {
    panel: [f32; 4],
    close: [f32; 4],
    /// The arrow back to the list, and one tab per options page of the pack shown.
    back: [f32; 4],
    tabs: Vec<[f32; 4]>,
    list: [f32; 4],
    open_folder: [f32; 4],
    done: [f32; 4],
}

const PACK_ROW: f32 = 40.0;
/// A row of a pack's options: its name, its description, its control.
const OPT_ROW: f32 = 44.0;

impl Packs {
    fn lay(&self, w: f32, h: f32) -> PacksLay {
        // The packs get the whole window: eight shaders and their icons do not fit in a modal,
        // and a name cut after twelve letters says nothing.
        let side = crate::design::space::SIDE;
        let panel = [side, side, w - side * 2.0, h - side * 2.0];
        let close = [panel[0] + panel[2] - 30.0, panel[1] + 10.0, 18.0, 18.0];
        let back = [panel[0] + 10.0, panel[1] + 10.0, 18.0, 18.0];
        // A pack's options add their pages' tabs under the title.
        let tabs_count = self.screens();
        let options = matches!(self.view, PacksView::Options { .. });
        let tabs_h = if options && tabs_count > 1 { 24.0 } else { 0.0 };
        let head = 44.0 + tabs_h;
        let mut tabs = Vec::new();
        if tabs_h > 0.0 {
            let width = ((panel[2] - 20.0 - 6.0 * (tabs_count as f32 - 1.0)) / tabs_count as f32)
                .clamp(40.0, 150.0);
            for i in 0..tabs_count {
                let x = panel[0] + 10.0 + i as f32 * (width + 6.0);
                tabs.push([x, panel[1] + 38.0, width, 18.0]);
            }
        }
        // The list holds whole rows only: a row cut in half by the footer reads as a bug.
        let row = if options { OPT_ROW } else { PACK_ROW };
        let rows_room = ((panel[3] - head - 40.0) / row).floor().max(1.0);
        let list = [
            panel[0] + 10.0,
            panel[1] + head,
            panel[2] - 20.0 - 6.0,
            rows_room * row,
        ];
        let foot = panel[1] + panel[3] - 32.0;
        let open_folder = [panel[0] + 10.0, foot, 124.0, 24.0];
        let done = [panel[0] + panel[2] - 10.0 - 100.0, foot, 100.0, 24.0];
        PacksLay {
            panel,
            close,
            back,
            tabs,
            list,
            open_folder,
            done,
        }
    }

    fn content(&self) -> f32 {
        self.items.len() as f32 * PACK_ROW
    }
}

/// The page's boxes.
struct Lay {
    card: [f32; 4],
    close: [f32; 4],
    search: [f32; 4],
    items: Vec<[f32; 4]>,
    list: [f32; 4],
    reset: [f32; 4],
    done: [f32; 4],
}

const ROW_H: f32 = 22.0;
const ROW_STEP: f32 = 24.0;

/// Where the control of a row sits.
fn widget_rect(rect: [f32; 4]) -> [f32; 4] {
    [rect[0] + rect[2] - 100.0, rect[1], 96.0, rect[3]]
}

/// `text`, cut to `room` pixels with a trailing ellipsis.
fn fit(atlas: &HudAtlas, text: &str, room: f32) -> String {
    if HudBatch::text_width(atlas, text) <= room {
        return text.to_owned();
    }
    let mut out = String::new();
    for ch in text.chars() {
        let mut next = out.clone();
        next.push(ch);
        next.push('…');
        if HudBatch::text_width(atlas, &next) > room {
            break;
        }
        out.push(ch);
    }
    out.push('…');
    out
}

fn inside(p: (f32, f32), r: [f32; 4]) -> bool {
    p.0 >= r[0] && p.0 < r[0] + r[2] && p.1 >= r[1] && p.1 < r[1] + r[3]
}

/// The name of a setting: the game's own translation, else its key spelled out.
fn label(key: &str) -> String {
    // A binding is named by the action it runs: `key_key.use` is "Utiliser l'objet".
    if let Some(action) = key.strip_prefix("key_key.")
        && !action.starts_with("key.")
    {
        let named = crate::lang::get(&format!("key.{action}"));
        if !named.is_empty() {
            return named;
        }
    }
    if let Some(source) = key.strip_prefix("soundCategory_") {
        let named = crate::lang::get(&format!("soundCategory.{source}"));
        return if !named.is_empty() && named != format!("soundCategory.{source}") {
            named
        } else {
            // The language may not be loaded yet (the title screen before its
            // resources arrive): name the sources ourselves rather than show
            // the raw `soundCategory_music` key.
            match source {
                "master" => "Général".to_owned(),
                "music" => "Musique".to_owned(),
                "record" => "Disques".to_owned(),
                "weather" => "Météo".to_owned(),
                "block" => "Blocs".to_owned(),
                "hostile" => "Créatures hostiles".to_owned(),
                "neutral" => "Créatures neutres".to_owned(),
                "player" => "Joueur".to_owned(),
                "ambient" => "Ambiance".to_owned(),
                "voice" => "Voix".to_owned(),
                "ui" => "Interface".to_owned(),
                other => prettify(other),
            }
        };
    }
    let vanilla = format!("options.{key}");
    let translated = crate::lang::get(&vanilla);
    if !translated.is_empty() && translated != vanilla {
        return translated;
    }
    let mine = format!("horizon.options.{key}");
    let own = crate::lang::get(&mine);
    if !own.is_empty() && own != mine {
        return own;
    }
    match key {
        "musicFrequency" => "Fréquence de la musique".to_owned(),
        "maxFps" => "Fréquence d'images max".to_owned(),
        "renderDistance" => "Distance de rendu".to_owned(),
        "simulationDistance" => "Distance de simulation".to_owned(),
        "guiScale" => "Échelle de l'interface".to_owned(),
        "lang" => "Langue".to_owned(),
        "soundDevice" => "Sortie audio".to_owned(),
        "micDevice" => "Micro d'entrée".to_owned(),
        "resourcePacks" => "Packs de ressources".to_owned(),
        other => prettify(other),
    }
}

/// A raw settings key spelled out for a reader: `allowCursorChanges` ->
/// `Allow cursor changes`, `soundCategory_music` -> `Sound category music`.
fn prettify(key: &str) -> String {
    let mut out = String::new();
    let mut up = true;
    for ch in key.chars() {
        if ch == '_' || ch == '.' || ch == '-' {
            out.push(' ');
            up = false;
            continue;
        }
        if up {
            out.extend(ch.to_uppercase());
            up = false;
        } else if ch.is_uppercase() {
            out.push(' ');
            out.extend(ch.to_lowercase());
        } else {
            out.push(ch);
        }
    }
    out
}

/// A number as the row shows it: integers plain, fractions at two decimals.
fn number_text(row: &Row) -> String {
    if row.step >= 1.0 {
        let n = row.value.parse::<f64>().unwrap_or(row.min).round();
        format!("{}", n as i64)
    } else if let Ok(v) = row.value.parse::<f64>() {
        // A percentage reads better than `0.35` for the options that are units.
        if (row.max - row.min - 1.0).abs() < 1e-6 {
            format!("{}%", (v * 100.0).round() as i64)
        } else {
            format!("{v:.2}")
        }
    } else {
        row.value.clone()
    }
}

/// An enum's name: the game's `options.<key>.<choice>` when it has one.
fn enum_label(key: &str, choice: &str) -> String {
    let full = format!("options.{key}.{choice}");
    let text = crate::lang::get(&full);
    if !text.is_empty() && text != full {
        return text;
    }
    match choice {
        "true" => "Oui".to_owned(),
        "false" => "Non".to_owned(),
        "fast" => "Rapide".to_owned(),
        "fancy" => "Détaillé".to_owned(),
        "fabulous" => "Fabuleux".to_owned(),
        "custom" => "Personnalisé".to_owned(),
        "default" => "Par défaut".to_owned(),
        "left" => "Gauche".to_owned(),
        "right" => "Droite".to_owned(),
        "off" | "none" => "Aucun".to_owned(),
        "all" => "Tous".to_owned(),
        "limited" => "Limité".to_owned(),
        "minimized" => "Fenêtre réduite".to_owned(),
        "afk" => "Inactivité".to_owned(),
        "never" => "Jamais".to_owned(),
        "pause" => "En pause".to_owned(),
        "pause_and_toast" => "En pause, avec avis".to_owned(),
        "DEFAULT" => "Normale".to_owned(),
        "FREQUENT" => "Fréquente".to_owned(),
        "CONSTANT" => "Constante".to_owned(),
        "false_fast" => "Rapides".to_owned(),
        "linear" => "Linéaire".to_owned(),
        "nearest" => "Au plus proche".to_owned(),
        "mipmap_linear" => "Linéaire avec mipmaps".to_owned(),
        "quality" => "Qualité".to_owned(),
        "balanced" => "Équilibré".to_owned(),
        "performance" => "Performance".to_owned(),
        "smooth" => "Fluide".to_owned(),
        "vanilla" => "Vanilla".to_owned(),
        // Never a raw identifier: `some_choice` reads as "Some choice".
        other => {
            let mut out = String::new();
            for (i, part) in other.split(['_', '-']).enumerate() {
                if part.is_empty() {
                    continue;
                }
                if i > 0 {
                    out.push(' ');
                }
                let mut chars = part.chars();
                if let Some(first) = chars.next() {
                    out.extend(first.to_uppercase());
                    out.push_str(chars.as_str());
                }
            }
            if out.is_empty() {
                other.to_owned()
            } else {
                out
            }
        }
    }
}

/// Any picture as the 64x64 an atlas slot holds: a mod's `icon.png` may be up to 512x512.
fn scale_icon(width: u32, height: u32, pixels: &[u8]) -> Vec<u8> {
    let (w, h) = (width as usize, height as usize);
    if (w, h) == (64, 64) {
        return pixels.to_vec();
    }
    if w == 0 || h == 0 || pixels.len() < w * h * 4 {
        return vec![0; 64 * 64 * 4];
    }
    let mut out = vec![0u8; 64 * 64 * 4];
    for y in 0..64 {
        for x in 0..64 {
            let (sx, sy) = (x * w / 64, y * h / 64);
            let s = (sy * w + sx) * 4;
            let d = (y * 64 + x) * 4;
            out[d..d + 4].copy_from_slice(&pixels[s..s + 4]);
        }
    }
    out
}

/// A pack's own 64x64 icon: `pack.png` in its folder or inside its `.zip`, or `shaders.png` for a
/// shader pack.
///
/// Two things kept every icon a placeholder before: a pack shipped as a `.zip` (the usual form)
/// was refused outright because the path is not a directory, and only an icon of exactly 64x64
/// was accepted, while most packs ship 128x128 or 256x256. Both are handled here.
fn pack_icon(path: &Path) -> Option<Vec<u8>> {
    for name in [
        "pack.png",
        "shaders.png",
        "icon.png",
        "logo.png",
        "preview.png",
        "thumbnail.png",
        "shaders/icon.png",
        "shaders/preview.png",
    ] {
        if let Some(pixels) = pack_icon_named(path, name) {
            return Some(pixels);
        }
    }
    // A pack that names none of them still ships a picture at its root more often than not.
    if path.is_dir() {
        let mut found: Vec<std::path::PathBuf> = std::fs::read_dir(path)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|entry| {
                entry
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
            })
            .collect();
        found.sort();
        for entry in found {
            let Some(name) = entry.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if let Some(pixels) = pack_icon_named(path, name) {
                return Some(pixels);
            }
        }
    }
    None
}

/// The 64x64 pixels of the icon `name`, read from a pack's folder or from inside its archive.
fn pack_icon_named(path: &Path, name: &str) -> Option<Vec<u8>> {
    let data = if path.is_dir() {
        std::fs::read(path.join(name)).ok()?
    } else {
        let file = std::fs::File::open(path).ok()?;
        let mut archive = zip::ZipArchive::new(file).ok()?;
        // The icon sits at the archive's root, but a pack zipped one folder deep is common too.
        let found = archive
            .file_names()
            .filter_map(Result::ok)
            .map(std::borrow::Cow::into_owned)
            .find(|entry| entry == name || entry.rsplit('/').next() == Some(name))?;
        let mut entry = archive.by_name(&found).ok()?;
        let mut buf = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buf).ok()?;
        buf
    };
    let (w, h, pixels) = crate::hud::decode_bytes(&data).ok()?;
    if w == 0 || h == 0 {
        return None;
    }
    // The atlas slot is 64x64: a larger square icon is resampled, one that is not square cannot
    // be shown without distorting it, so it falls back to the page's own glyph.
    (w == h).then(|| crate::worn_skin::resample_64(w, h, &pixels))
}

/// A binding's keycap text: the layout's letter, or the key's own name.
fn key_cap(value: &str) -> String {
    if value.is_empty() || value == "key.keyboard.unknown" {
        return "—".to_owned();
    }
    let shown = crate::keybinds::display_name(value).plain();
    if shown.is_empty() || shown == value {
        // `key.keyboard.page.up` reads better than the raw name.
        value
            .trim_start_matches("key.keyboard.")
            .trim_start_matches("key.mouse.")
            .replace('.', " ")
    } else {
        shown
    }
}

/// A language string, with the page's own words as the fallback.
fn tr(key: &str, fallback: &str) -> String {
    crate::lang::get_or(key, fallback)
}

/// A pack's name as a player would say it: no extension, no repeated vendor word, and the
/// words of a file name given the capitals of a title.
///
/// `bsl-shaders-BSL_v10.1.8.zip` becomes `BSL Shaders v10.1.8`, and
/// `complementary-reimagined-ComplementaryReimagined_r5.10.zip` becomes
/// `Complementary Reimagined r5.10`.
fn pretty_pack(name: &str) -> String {
    let stem = name
        .strip_suffix(".zip")
        .or_else(|| name.strip_suffix(".ZIP"))
        .unwrap_or(name);
    let mut words: Vec<String> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for raw in stem.split(['-', '_', ' ']).filter(|w| !w.is_empty()) {
        let lower = raw.to_lowercase();
        // "complementary reimagined ComplementaryReimagined": the third word is the first two
        // run together, and says nothing new.
        let glued = seen.join("");
        if seen.contains(&lower) || (!glued.is_empty() && lower == glued) {
            continue;
        }
        seen.push(lower.clone());
        let shown = if raw.len() <= 4 && raw.chars().all(|c| c.is_ascii_lowercase()) {
            raw.to_uppercase()
        } else if raw.chars().any(|c| c.is_ascii_digit()) {
            raw.to_owned()
        } else {
            let mut chars = raw.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().chain(chars).collect(),
                None => String::new(),
            }
        };
        words.push(shown);
    }
    if words.is_empty() {
        return stem.to_owned();
    }
    words.join(" ")
}

/// How big a pack is, when the file system says.
fn pack_size(path: &Path) -> Option<String> {
    // A folder's files, at every depth: what it holds, not the size of its own entry.
    fn walk(path: &Path) -> u64 {
        let Ok(meta) = std::fs::metadata(path) else {
            return 0;
        };
        if !meta.is_dir() {
            return meta.len();
        }
        std::fs::read_dir(path)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| walk(&entry.path()))
            .sum()
    }
    let len = walk(path);
    if len == 0 {
        return None;
    }
    let mb = len as f64 / (1024.0 * 1024.0);
    Some(if mb >= 1.0 {
        format!("{mb:.1} MB")
    } else {
        format!("{:.0} KB", len as f64 / 1024.0)
    })
}

/// What a pack says of itself in its `pack.mcmeta`, from its folder or from inside its archive.
fn pack_description(path: &Path) -> Option<String> {
    let data = if path.is_dir() {
        std::fs::read(path.join("pack.mcmeta")).ok()?
    } else {
        let file = std::fs::File::open(path).ok()?;
        let mut archive = zip::ZipArchive::new(file).ok()?;
        let found = archive
            .file_names()
            .filter_map(Result::ok)
            .map(std::borrow::Cow::into_owned)
            .find(|entry| entry == "pack.mcmeta" || entry.ends_with("/pack.mcmeta"))?;
        let mut entry = archive.by_name(&found).ok()?;
        let mut buf = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut buf).ok()?;
        buf
    };
    let value: serde_json::Value = serde_json::from_slice(&data).ok()?;
    let desc = &value["pack"]["description"];
    let text = match desc {
        serde_json::Value::String(s) => s.clone(),
        _ => desc["text"].as_str()?.to_owned(),
    };
    let text = plain_text(text.trim());
    (!text.is_empty()).then_some(text)
}

/// A pack's own words, less the symbols the game's font has no glyph for: a description that
/// says "The dark side!◼" must not print a box.
fn plain_text(text: &str) -> String {
    text.chars()
        .filter(|c| {
            (*c as u32) < 0x2000
                || matches!(
                    c,
                    '\u{2013}' | '\u{2014}' | '\u{2018}' | '\u{2019}' | '\u{201c}' | '\u{201d}'
                        | '\u{2022}' | '\u{2026}'
                )
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The colour a pack's tile takes when it ships no icon, so two packs never look alike.
fn pack_tint(name: &str) -> u32 {
    let seed = name
        .bytes()
        .fold(0u32, |sum, byte| sum.wrapping_add(byte as u32));
    [0x9a86ff, 0x6fa8ff, 0x45c27a, 0xf0b45a, 0xe07ad0][(seed as usize) % 5]
}


/// Where the slots of a pack's options page sit: `columns` a row, `OPT_ROW` tall each, scrolled
/// by `scroll` from the top of `band`.
fn pack_cells<T: Clone>(
    band: [f32; 4],
    slots: &[T],
    columns: u8,
    row: f32,
    scroll: f32,
) -> Vec<(T, [f32; 4])> {
    let columns = usize::from(columns.max(1));
    let gap = 8.0;
    let width = (band[2] - gap * (columns as f32 - 1.0)) / columns as f32;
    slots
        .iter()
        .enumerate()
        .map(|(index, slot)| {
            let (column, line) = (index % columns, index / columns);
            let rect = [
                band[0] + column as f32 * (width + gap),
                band[1] + line as f32 * row - scroll,
                width,
                row - 4.0,
            ];
            (slot.clone(), rect)
        })
        .collect()
}

/// The number of packs a `resourcePacks` list holds.
fn pack_count(value: &str) -> String {
    let n = serde_json::from_str::<Vec<String>>(value)
        .map(|list| list.len())
        .unwrap_or(0);
    format!("{n} pack(s)")
}

/// The French name of a language code, when the file names one.
fn language_name(code: &str) -> String {
    match code.split('_').next().unwrap_or(code) {
        "fr" => "Français".to_owned(),
        "en" => "English (US)".to_owned(),
        other => other.to_owned(),
    }
}

/// The language codes the game ships, for the `lang` row: `lang/`'s file names.
pub fn installed_languages(resources: &Path) -> Vec<String> {
    let dir = resources.join("assets/minecraft/lang");
    let mut out: Vec<String> = std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .filter_map(|e| {
                    let name = e.file_name().to_string_lossy().into_owned();
                    Some(name.strip_suffix(".json")?.to_owned())
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out.dedup();
    out
}

/// The colour a validating row turns when it refuses a value.
pub const REFUSED: u32 = DANGER;
