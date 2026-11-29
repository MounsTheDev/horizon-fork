//! The new-world assistant of the Play page: every setting a world is made with, on three
//! panels — the world itself, its game rules, and its data packs.

use crate::design;
use crate::hud::{HudAtlas, HudBatch};
use crate::play_page::Frame;
use crate::ui::EditBox;
use horizon_client_core::gamerules::{GameRules, Value};
use std::path::PathBuf;

fn tr(key: &str, fallback: &str) -> String {
    crate::lang::get_or(key, fallback)
}

/// The mode pills: survival, hardcore and creative.
const MODES: [&str; 3] = ["Survie", "Hardcore", "Créatif"];

/// Which panel the assistant shows.
const PANELS: [(&str, &str); 3] = [("Monde", "globe"), ("Règles de jeu", "scroll"), ("Packs", "box")];

/// A rule of the world, as the registry describes it.
#[derive(Clone)]
pub struct RuleRow {
    pub name: String,
    pub category: String,
    pub short: String,
    pub value: Value,
    pub min: i32,
    pub max: i32,
}

/// The new-world form: what a world is made with, and where its three panels are scrolled.
pub struct Form {
    pub name: EditBox,
    pub seed: EditBox,
    /// Index into [`MODES`].
    pub mode: usize,
    /// Index into the four difficulties.
    pub difficulty: usize,
    /// Index into `save::WorldPreset::ALL`.
    pub preset: usize,
    pub structures: bool,
    pub bonus: bool,
    pub cheats: bool,
    /// The open panel: world, rules, packs.
    pub panel: usize,
    /// Every rule of the registry, with the value the world will be made with.
    pub rules: Vec<RuleRow>,
    /// The category pill the rules panel filters by, or none for all of them.
    pub category: Option<String>,
    pub rule_scroll: f32,
    /// The feature packs the world is made with.
    pub packs: Vec<String>,
    /// Every feature pack the resource folder offers.
    pub all_packs: Vec<String>,
    /// The resource folder the feature packs come from.
    pub resources: PathBuf,
    pub scroll: f32,
}

/// What the assistant answers when it is asked to create.
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub name: String,
    pub seed: String,
    pub creative: bool,
    pub hardcore: bool,
    pub difficulty: usize,
    pub preset: usize,
    pub structures: bool,
    pub bonus: bool,
    pub cheats: bool,
    pub rules: Vec<(String, i32)>,
    pub packs: Vec<String>,
}

impl Form {
    /// A form on `resources`, with its boxes ready and the registry read once.
    pub fn new(resources: &std::path::Path) -> Form {
        let field = |len: usize| {
            let mut box_ = EditBox::new(0.0, 0.0, 100.0, 18.0);
            box_.edit.max_length = len;
            // The page draws the well itself: a second frame inside it would double the bar.
            box_.bordered = false;
            box_
        };
        let mut name = field(48);
        name.set_value(&tr("selectWorld.newWorld", "Nouveau monde"));
        let all_packs = crate::datapack::feature_packs(resources)
            .iter()
            .map(|pack| pack.id.clone())
            .collect::<Vec<String>>();
        let mut form = Form {
            name,
            seed: field(32),
            mode: 0,
            difficulty: 2,
            preset: 0,
            structures: true,
            bonus: false,
            cheats: false,
            panel: 0,
            rules: Vec::new(),
            category: None,
            rule_scroll: 0.0,
            packs: all_packs.clone(),
            all_packs,
            resources: resources.to_path_buf(),
            scroll: 0.0,
        };
        form.read_rules();
        form
    }

    /// The registry's rules, at the value a world made now would carry.
    fn read_rules(&mut self) {
        let rules = GameRules::default();
        self.rules = rules
            .available_rules()
            .map(|rule| RuleRow {
                name: rule.name.clone(),
                category: rule.category.clone(),
                short: rule
                    .name
                    .strip_prefix("minecraft:")
                    .unwrap_or(&rule.name)
                    .to_owned(),
                value: rule.default,
                min: rule.min,
                max: rule.max,
            })
            .collect();
    }

    /// The categories of the rules panel, in the registry's order.
    pub fn categories(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for rule in &self.rules {
            if !out.contains(&rule.category) {
                out.push(rule.category.clone());
            }
        }
        out
    }

    /// The rules the open category shows.
    pub fn rows(&self) -> Vec<&RuleRow> {
        self.rules
            .iter()
            .filter(|rule| {
                self.category
                    .as_ref()
                    .is_none_or(|category| &rule.category == category)
            })
            .collect()
    }

    /// The answer a "Créer le monde" press gives.
    pub fn answer(&self) -> Answer {
        Answer {
            name: self.name.edit.value.trim().to_owned(),
            seed: self.seed.edit.value.trim().to_owned(),
            creative: self.mode == 2,
            hardcore: self.mode == 1,
            difficulty: if self.mode == 1 { 3 } else { self.difficulty },
            preset: self.preset,
            structures: self.structures,
            bonus: self.bonus,
            cheats: self.cheats,
            rules: self
                .rules
                .iter()
                .map(|rule| {
                    let value = match rule.value {
                        Value::Bool(b) => i32::from(b),
                        Value::Int(i) => i,
                    };
                    (rule.name.clone(), value)
                })
                .collect(),
            packs: self.packs.clone(),
        }
    }

    /// A rule's value past its own next: booleans flip, numbers step, both wrapping.
    fn bump(&mut self, index: usize) {
        let Some(rule) = self.rules.get_mut(index) else {
            return;
        };
        rule.value = match rule.value {
            Value::Bool(b) => Value::Bool(!b),
            Value::Int(i) => {
                let next = i + 1;
                Value::Int(if next > rule.max { rule.min } else { next })
            }
        };
    }

    /// The wheel over the assistant: its panel scrolls, and the rules one scrolls on its own.
    pub fn wheel(&mut self, delta: f32, f: Frame) -> bool {
        if self.panel == 1 {
            let rows = self.rows().len() as f32;
            let limit = (rows * RULE_ROW - body(f).1).max(0.0);
            self.rule_scroll = (self.rule_scroll - delta * 22.0).clamp(0.0, limit);
            return true;
        }
        let height = self.panel_height();
        let limit = (height - body(f).1).max(0.0);
        self.scroll = (self.scroll - delta * 22.0).clamp(0.0, limit);
        true
    }

    /// How tall the open panel is, for the scroll's clamp and its bar.
    fn panel_height(&self) -> f32 {
        match self.panel {
            1 => self.rows().len() as f32 * RULE_ROW,
            2 => packs_height(self),
            // The world panel is sized to the window: it never needs a scroll of its own.
            _ => 0.0,
        }
    }
}

/// The rows of a scrolled panel start under its category rail.
const RULE_TOP: f32 = 24.0;

/// The room a scrolled panel's rows have: the list, down to the footer's buttons. The form's
/// cards and rows stop here, so nothing is ever drawn under Annuler and Créer le monde.
fn body(f: Frame) -> (f32, f32) {
    let top = f.list[1] + RULE_TOP;
    let bottom = (f.cancel[1] - 6.0).max(top + 24.0);
    (top, bottom - top)
}

/// A row of the rules and packs panels, and the gap under it.
const RULE_ROW: f32 = 22.0;
const ROW: f32 = 24.0;
const GAP: f32 = 4.0;

/// The geometry of every pressable thing in the assistant, drawn and hit-tested the same way.
/// A rect left at zero size is one the window has no room for: neither drawn nor clickable.
struct Layout {
    panels: [[f32; 4]; 3],
    /// The world panel's two cards: the world itself, and how it is played.
    cards: [[f32; 4]; 2],
    /// The name well and the seed well.
    name: [f32; 4],
    seed: [f32; 4],
    /// The game mode pills, the difficulty pills, the world type pills.
    modes: Vec<[f32; 4]>,
    difficulties: Vec<[f32; 4]>,
    presets: Vec<[f32; 4]>,
    /// The three switches: structures, bonus chest, cheats.
    switches: Vec<[f32; 4]>,
    /// The rules panel's category pills, and the value pill of every visible row.
    categories: Vec<[f32; 4]>,
    rule_values: Vec<[f32; 4]>,
    /// The packs panel's toggle of every pack.
    pack_rows: Vec<[f32; 4]>,
    /// The panel's scroll bar track.
    track: [f32; 4],
}

/// The world panel's proportions, from its top: the caption of a group, the row under it, and
/// the step to the next group. Both cards are laid out on this one rhythm so their sections
/// line up across the gap.
const CARD_PAD: f32 = 10.0;
const CAPTION: f32 = 12.0;
const WELL_H: f32 = 20.0;
const PILL_H: f32 = 18.0;
const SMALL_H: f32 = 16.0;
const ROW_GAP: f32 = 4.0;
const CARD_H: f32 = 182.0;

fn layout(form: &Form, f: Frame) -> Layout {
    let mut l = Layout {
        panels: [[0.0; 4]; 3],
        cards: [[0.0; 4]; 2],
        name: [0.0; 4],
        seed: [0.0; 4],
        modes: Vec::new(),
        difficulties: Vec::new(),
        presets: Vec::new(),
        switches: Vec::new(),
        categories: Vec::new(),
        rule_values: Vec::new(),
        pack_rows: Vec::new(),
        track: [0.0; 4],
    };
    // The three panel pills, under the header.
    let pill_w = ((f.width - 12.0) / 3.0).floor();
    for (i, rect) in l.panels.iter_mut().enumerate() {
        *rect = [
            f.content + i as f32 * (pill_w + 6.0),
            f.list[1] - 26.0,
            pill_w,
            18.0,
        ];
    }
    let top = f.list[1];
    let w = f.width;
    // Nothing may reach the footer's buttons: the cards end above them whatever the window.
    let room = (f.cancel[1] - ROW_GAP - top).max(24.0);
    let card_h = CARD_H.min(room);
    let gap = 8.0;
    let left_w = ((w - gap) / 2.0).floor();
    let right_x = f.content + left_w + gap;
    let right_w = w - left_w - gap;
    l.cards = [
        [f.content, top, left_w, card_h],
        [right_x, top, right_w, card_h],
    ];
    // A pill whose row falls past the card is left empty rather than drawn over the footer.
    let fits = |y: f32, h: f32| y + h <= top + card_h;
    let inner_l = left_w - CARD_PAD * 2.0;
    let inner_r = right_w - CARD_PAD * 2.0;
    let (lx, rx) = (f.content + CARD_PAD, right_x + CARD_PAD);
    // Left card: the world's own name and seed, then what the generator spawns.
    let mut y = top + CARD_PAD + CAPTION;
    l.name = [lx, y, inner_l, WELL_H];
    y += WELL_H + 8.0 + CAPTION;
    l.seed = [lx, y, inner_l, WELL_H];
    y += WELL_H + 14.0;
    for i in 0..3 {
        let row = [lx, y + i as f32 * (PILL_H + ROW_GAP), inner_l, PILL_H];
        l.switches.push(if fits(row[1], row[3]) {
            row
        } else {
            [0.0; 4]
        });
    }
    // Right card: the game mode, how hard it is, and the shape of the world.
    let mode_w = ((inner_r - ROW_GAP * 2.0) / 3.0).floor();
    // Two rows of two: four pills across the card would shorten "Peaceful" to "Peace…".
    let diff_w = ((inner_r - ROW_GAP) / 2.0).floor();
    let preset_w = ((inner_r - ROW_GAP - 2.0) / 2.0).floor();
    let mut y = top + CARD_PAD + CAPTION;
    for i in 0..3 {
        let row = [rx + i as f32 * (mode_w + ROW_GAP), y, mode_w, PILL_H];
        l.modes.push(if fits(row[1], row[3]) {
            row
        } else {
            [0.0; 4]
        });
    }
    y += PILL_H + 8.0 + CAPTION;
    for i in 0..4 {
        let rect = [
            rx + (i % 2) as f32 * (diff_w + ROW_GAP),
            y + (i / 2) as f32 * (SMALL_H + ROW_GAP),
            diff_w,
            SMALL_H,
        ];
        l.difficulties.push(if fits(rect[1], rect[3]) {
            rect
        } else {
            [0.0; 4]
        });
    }
    y += SMALL_H * 2.0 + ROW_GAP + 8.0 + CAPTION;
    // Five presets: two pairs, the fifth across its own row so no lone half-column is left.
    for i in 0..5 {
        let (row, span) = (i / 2, i % 2);
        let rect = if i == 4 {
            [rx, y + row as f32 * (SMALL_H + ROW_GAP), inner_r, SMALL_H]
        } else {
            [
                rx + span as f32 * (preset_w + ROW_GAP),
                y + row as f32 * (SMALL_H + ROW_GAP),
                preset_w,
                SMALL_H,
            ]
        };
        l.presets.push(if fits(rect[1], rect[3]) {
            rect
        } else {
            [0.0; 4]
        });
    }
    l.track = [f.content + w + 4.0, top, 2.0, f.list[3]];
    if form.panel == 0 {
        return l;
    }
    // The rules panel: a category rail across the top, then one row per rule.
    let cats = form.categories();
    let mut x = f.content;
    for _category in cats {
        // A pill wide enough for the longest category name ("spawning", "updates").
        let width = 62.0;
        if x + width > f.content + w {
            break;
        }
        l.categories.push([x, top, width, 16.0]);
        x += width + 4.0;
    }
    let row_w = (w - 70.0).max(60.0);
    for (i, _) in form.rows().iter().enumerate() {
        let y = top + RULE_TOP + i as f32 * RULE_ROW - form.rule_scroll;
        l.rule_values.push([f.content + row_w + 4.0, y + 1.0, 62.0, 16.0]);
    }
    // The packs panel: one toggle per feature pack, then the drop hint.
    for (i, _) in form.all_packs.iter().enumerate() {
        l.pack_rows.push([
            f.content,
            top + i as f32 * (ROW + GAP) - form.scroll,
            w,
            ROW,
        ]);
    }
    l
}

/// Draw the assistant: the panel pills, the open panel, and its switch.
pub fn draw(
    form: &mut Form,
    atlas: &HudAtlas,
    batch: &mut HudBatch,
    cursor: (f32, f32),
    f: Frame,
    focus_name: bool,
    focus_seed: bool,
) {
    let l = layout(form, f);
    for (i, rect) in l.panels.iter().enumerate() {
        design::pill(
            batch,
            atlas,
            *rect,
            &tr(
                ["horizon.play.panel_world", "horizon.play.panel_rules", "horizon.play.panel_packs"]
                    [i],
                PANELS[i].0,
            ),
            Some(PANELS[i].1),
            if form.panel == i {
                design::Tone::Primary
            } else {
                design::Tone::Quiet
            },
            inside(cursor, *rect),
            true,
        );
    }
    match form.panel {
        1 => draw_rules(form, atlas, batch, cursor, f, &l),
        2 => draw_packs(form, atlas, batch, cursor, f, &l),
        _ => draw_world(form, atlas, batch, cursor, &l, focus_name, focus_seed),
    }
}

fn draw_world(
    form: &mut Form,
    atlas: &HudAtlas,
    batch: &mut HudBatch,
    cursor: (f32, f32),
    l: &Layout,
    focus_name: bool,
    focus_seed: bool,
) {
    // Two cards: the world as the generator makes it, and the way it is played.
    for card in l.cards.iter().filter(|card| card[3] > 0.0) {
        design::glass(batch, atlas, *card, 10.0);
    }
    // The world's own name, and the seed it starts from.
    if l.switches[0][1] > 0.0 || l.name[0] > 0.0 {
        design::caption(
            batch,
            atlas,
            &tr("horizon.play.name", "Nom du monde"),
            l.name[0],
            l.name[1] - 12.0,
        );
        well(batch, atlas, l.name, focus_name);
        form.name.x = l.name[0] + 5.0;
        form.name.y = l.name[1] + 5.0;
        form.name.width = l.name[2] - 10.0;
        form.name.height = l.name[3];
        form.name.focused = focus_name;
        form.name.draw(batch, atlas, None);
    }
    if l.seed[3] > 0.0 {
        design::caption(
            batch,
            atlas,
            &tr("horizon.play.seed", "Graine (facultative)"),
            l.seed[0],
            l.seed[1] - 12.0,
        );
        well(batch, atlas, l.seed, focus_seed);
        form.seed.x = l.seed[0] + 5.0;
        form.seed.y = l.seed[1] + 5.0;
        form.seed.width = l.seed[2] - 10.0;
        form.seed.height = l.seed[3];
        form.seed.focused = focus_seed;
        if form.seed.edit.value.is_empty() {
            batch.text(
                atlas,
                &tr("horizon.play.seed_hint", "Vide : une graine au hasard"),
                l.seed[0] + 5.0,
                l.seed[1] + 5.0,
                design::tone(design::MUTED, 140),
                false,
            );
        } else {
            form.seed.draw(batch, atlas, None);
        }
    }
    // What the generator spawns: structures, a bonus chest, and the commands.
    if let Some(first) = l.switches.iter().find(|rect| rect[3] > 0.0) {
        design::caption(
            batch,
            atlas,
            &tr("horizon.play.options", "Options"),
            first[0],
            first[1] - 12.0,
        );
    }
    let toggles = [
        (
            tr("horizon.play.structures", "Structures"),
            form.structures,
            "check",
        ),
        (
            tr("horizon.play.bonus", "Coffre bonus"),
            form.bonus,
            "gift",
        ),
        (
            tr("horizon.play.cheats", "Commandes"),
            form.cheats,
            "terminal",
        ),
    ];
    for (i, rect) in l.switches.iter().enumerate() {
        let Some((label, on, icon)) = toggles.get(i) else {
            break;
        };
        if rect[3] <= 0.0 {
            continue;
        }
        design::pill(
            batch,
            atlas,
            *rect,
            label,
            Some(if *on { *icon } else { "x" }),
            if *on {
                design::Tone::Primary
            } else {
                design::Tone::Quiet
            },
            inside(cursor, *rect),
            true,
        );
    }
    // How it is played: the mode, how hard it is, and the shape of the world.
    if let Some(first) = l.modes.iter().find(|rect| rect[3] > 0.0) {
        design::caption(
            batch,
            atlas,
            &tr("horizon.play.mode", "Mode de jeu"),
            first[0],
            first[1] - 12.0,
        );
    }
    for (i, rect) in l.modes.iter().enumerate() {
        if rect[3] <= 0.0 {
            continue;
        }
        design::pill(
            batch,
            atlas,
            *rect,
            &mode_label(i),
            None,
            if form.mode == i {
                design::Tone::Primary
            } else {
                design::Tone::Quiet
            },
            inside(cursor, *rect),
            true,
        );
    }
    // A hardcore world is locked to Hard: the pills say so and take no press.
    let hard = form.mode == 1;
    if let Some(first) = l.difficulties.iter().find(|rect| rect[3] > 0.0) {
        design::caption(
            batch,
            atlas,
            &tr("horizon.play.difficulty", "Difficulté"),
            first[0],
            first[1] - 12.0,
        );
    }
    for (i, rect) in l.difficulties.iter().enumerate() {
        if rect[3] <= 0.0 {
            continue;
        }
        let on = if hard { i == 3 } else { form.difficulty == i };
        design::pill(
            batch,
            atlas,
            *rect,
            &difficulty_label(i),
            None,
            if on {
                design::Tone::Primary
            } else {
                design::Tone::Quiet
            },
            inside(cursor, *rect),
            !hard || i == 3,
        );
    }
    if let Some(first) = l.presets.iter().find(|rect| rect[3] > 0.0) {
        design::caption(
            batch,
            atlas,
            &tr("horizon.play.type", "Type de monde"),
            first[0],
            first[1] - 12.0,
        );
    }
    for (i, rect) in l.presets.iter().enumerate() {
        if rect[3] <= 0.0 {
            continue;
        }
        design::pill(
            batch,
            atlas,
            *rect,
            &preset_label(i),
            None,
            if form.preset == i {
                design::Tone::Primary
            } else {
                design::Tone::Quiet
            },
            inside(cursor, *rect),
            true,
        );
    }
    // Why the difficulty pills are not pressable, on the caption's own line.
    if let (true, Some(first)) = (hard, l.difficulties.first()) {
        let note = crate::lang::get_or("horizon.play.hardcore_note", "Verrouillée en Difficile");
        let cap = crate::lang::get_or("horizon.play.difficulty", "Difficulté").to_uppercase();
        let cap_w = HudBatch::text_width(atlas, &cap);
        let room = (l.cards[1][2] - 20.0 - cap_w - 12.0).max(0.0);
        if first[3] > 0.0 && room > 12.0 {
            batch.text(
                atlas,
                &design::fit(atlas, &note, room),
                first[0] + cap_w + 8.0,
                first[1] - 12.0,
                design::tone(design::DANGER, 210),
                false,
            );
        }
    }
}

/// A mode pill's label.
fn mode_label(i: usize) -> String {
    let keys = [
        "horizon.play.mode.survival",
        "horizon.play.mode.hardcore",
        "horizon.play.mode.creative",
    ];
    tr(keys[i], MODES[i])
}

/// A difficulty pill's label.
fn difficulty_label(i: usize) -> String {
    let keys = [
        "horizon.play.diff.peaceful",
        "horizon.play.diff.easy",
        "horizon.play.diff.normal",
        "horizon.play.diff.hard",
    ];
    let falls = ["Paisible", "Facile", "Normal", "Difficile"];
    tr(keys[i], falls[i])
}

/// A world type pill's label.
fn preset_label(i: usize) -> String {
    let preset = crate::save::WorldPreset::ALL[i];
    let name = preset.id().trim_start_matches("minecraft:");
    let falls = [
        "Par défaut",
        "Superflat",
        "Grands biomes",
        "Amplifié",
        "Biome unique",
    ];
    tr(&format!("horizon.play.type.{name}"), falls[i])
}

fn draw_rules(
    form: &Form,
    atlas: &HudAtlas,
    batch: &mut HudBatch,
    cursor: (f32, f32),
    f: Frame,
    l: &Layout,
) {
    let names = form.categories();
    for (i, rect) in l.categories.iter().enumerate() {
        let Some(name) = names.get(i) else {
            break;
        };
        let short = name.trim_start_matches("minecraft:");
        design::pill(
            batch,
            atlas,
            *rect,
            &tr(&format!("horizon.rules.cat.{short}"), &title_case(short)),
            None,
            if form.category.as_deref() == Some(name.as_str()) {
                design::Tone::Primary
            } else {
                design::Tone::Quiet
            },
            inside(cursor, *rect),
            true,
        );
    }
    let rows = form.rows();
    let (body_top, body_h) = body(f);
    let before = batch.vertices.len();
    for (i, rule) in rows.iter().enumerate() {
        let Some(rect) = l.rule_values.get(i) else {
            break;
        };
        if rect[1] + rect[3] < body_top || rect[1] > body_top + body_h {
            continue;
        }
        batch.text(
            atlas,
            &design::fit(atlas, &rule.short, f.list[2] - 76.0),
            f.content,
            rect[1] + 4.0,
            design::ink(),
            false,
        );
        let value = match rule.value {
            Value::Bool(true) => tr("options.on", "Oui"),
            Value::Bool(false) => tr("options.off", "Non"),
            Value::Int(i) => i.to_string(),
        };
        design::pill(
            batch,
            atlas,
            *rect,
            &value,
            None,
            if matches!(rule.value, Value::Bool(false)) || rule.value == Value::Int(0) {
                design::Tone::Quiet
            } else {
                design::Tone::Primary
            },
            inside(cursor, *rect),
            true,
        );
    }
    batch.clip_since(
        before,
        f.list[0] - 2.0,
        body_top,
        f.list[0] + f.list[2] + 2.0,
        body_top + body_h,
    );
    design::scrollbar(
        batch,
        atlas,
        l.track[0],
        body_top,
        body_top + body_h,
        rows.len() as f32 * RULE_ROW,
        form.rule_scroll,
    );
}

fn draw_packs(
    form: &Form,
    atlas: &HudAtlas,
    batch: &mut HudBatch,
    cursor: (f32, f32),
    f: Frame,
    l: &Layout,
) {
    let (body_top, body_h) = body(f);
    let before = batch.vertices.len();
    if form.all_packs.is_empty() {
        batch.text(
            atlas,
            &tr(
                "horizon.play.no_packs",
                "Aucun pack de données dans ce dossier : la partie se crée avec les règles de base",
            ),
            f.content,
            body_top,
            design::muted(),
            false,
        );
    }
    for (i, rect) in l.pack_rows.iter().enumerate() {
        let Some(id) = form.all_packs.get(i) else {
            break;
        };
        if rect[1] + rect[3] > body_top + body_h {
            break;
        }
        let on = form.packs.contains(id);
        let hover = inside(cursor, *rect);
        design::glass_row(batch, atlas, *rect, 7.0, hover);
        crate::icon::draw(
            batch,
            atlas,
            if on { "check" } else { "box" },
            [rect[0] + 6.0, rect[1] + 7.0, 10.0, 10.0],
            design::tone(if on { design::SUCCESS } else { design::MUTED }, 230),
        );
        batch.text(
            atlas,
            &design::fit(atlas, &short_id(id), rect[2] - 34.0),
            rect[0] + 22.0,
            rect[1] + 8.0,
            design::ink(),
            false,
        );
    }
    batch.clip_since(
        before,
        f.list[0] - 2.0,
        body_top,
        f.list[0] + f.list[2] + 2.0,
        body_top + body_h,
    );
    let y = body_top
        - form.scroll
        + form.all_packs.len() as f32 * (ROW + GAP)
        + if form.all_packs.is_empty() { 12.0 } else { 6.0 };
    if y + 10.0 < body_top + body_h && y >= body_top {
        batch.text(
            atlas,
            &tr(
                "horizon.play.drop_pack",
                "Glisse un .zip de pack de données sur la fenêtre pour l'ajouter",
            ),
            f.content,
            y,
            design::muted(),
            false,
        );
    }
    design::scrollbar(
        batch,
        atlas,
        l.track[0],
        body_top,
        body_top + body_h,
        packs_height(form),
        form.scroll,
    );
}

/// The packs panel's full height: every row, then the hint.
fn packs_height(form: &Form) -> f32 {
    form.all_packs.len() as f32 * (ROW + GAP) + 26.0
}

/// A pack's id without its namespace, and with spaces for underscores.
fn short_id(id: &str) -> String {
    let name = id.rsplit('/').next().unwrap_or(id);
    let name = name.strip_suffix(".zip").unwrap_or(name);
    name.replace('_', " ")
}

/// A category's name as a pill shows it.
fn title_case(name: &str) -> String {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// The rounded well a text field sits in: `design::field` with the focused edge.
fn well(batch: &mut HudBatch, atlas: &HudAtlas, rect: [f32; 4], focused: bool) {
    if focused {
        design::rounded(
            batch,
            atlas,
            [rect[0] - 1.0, rect[1] - 1.0, rect[2] + 2.0, rect[3] + 2.0],
            7.0,
            design::tone(design::ACCENT, 80),
        );
    }
    design::rounded(
        batch,
        atlas,
        rect,
        6.0,
        design::tone(0xffffff, if focused { 30 } else { 16 }),
    );
    design::rounded(
        batch,
        atlas,
        [rect[0] + 1.0, rect[1] + 1.0, rect[2] - 2.0, rect[3] - 2.0],
        5.0,
        design::tone(0x0b0614, 255),
    );
}

fn inside(cursor: (f32, f32), rect: [f32; 4]) -> bool {
    cursor.0 >= rect[0]
        && cursor.0 <= rect[0] + rect[2]
        && cursor.1 >= rect[1]
        && cursor.1 <= rect[1] + rect[3]
}

/// What a press on the assistant changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    None,
    /// The name well, or the seed one.
    Name,
    Seed,
    /// Nothing pressable: the form swallows the press.
    Swallow,
}

/// Handle a press on the assistant.
pub fn click(form: &mut Form, cursor: (f32, f32), f: Frame) -> Hit {
    let l = layout(form, f);
    for (i, rect) in l.panels.iter().enumerate() {
        if inside(cursor, *rect) {
            form.panel = i;
            form.scroll = 0.0;
            return Hit::Swallow;
        }
    }
    match form.panel {
        1 => {
            let names = form.categories();
            for (i, rect) in l.categories.iter().enumerate() {
                if !inside(cursor, *rect) {
                    continue;
                }
                let Some(name) = names.get(i) else {
                    return Hit::Swallow;
                };
                form.category = if form.category.as_deref() == Some(name.as_str()) {
                    None
                } else {
                    Some(name.clone())
                };
                form.rule_scroll = 0.0;
                return Hit::Swallow;
            }
            // A value pill bumps its rule; the visible row order is the filtered one, so the
            // index into the whole list has to be found by name.
            for (i, rect) in l.rule_values.iter().enumerate() {
                if !inside(cursor, *rect) {
                    continue;
                }
                let Some(name) = form.rows().get(i).map(|rule| rule.name.clone()) else {
                    return Hit::Swallow;
                };
                if let Some(index) = form.rules.iter().position(|rule| rule.name == name) {
                    form.bump(index);
                }
                return Hit::Swallow;
            }
            Hit::Swallow
        }
        2 => {
            for (i, rect) in l.pack_rows.iter().enumerate() {
                if !inside(cursor, *rect) {
                    continue;
                }
                let Some(id) = form.all_packs.get(i).cloned() else {
                    return Hit::Swallow;
                };
                if let Some(index) = form.packs.iter().position(|pack| *pack == id) {
                    form.packs.remove(index);
                } else {
                    form.packs.push(id);
                }
                return Hit::Swallow;
            }
            Hit::Swallow
        }
        _ => {
            if l.name[3] > 0.0 && inside(cursor, l.name) {
                return Hit::Name;
            }
            if l.seed[3] > 0.0 && inside(cursor, l.seed) {
                return Hit::Seed;
            }
            for (i, rect) in l.modes.iter().enumerate() {
                if rect[3] > 0.0 && inside(cursor, *rect) {
                    form.mode = i;
                    return Hit::Swallow;
                }
            }
            let hard = form.mode == 1;
            for (i, rect) in l.difficulties.iter().enumerate() {
                if rect[3] > 0.0 && inside(cursor, *rect) && !hard {
                    form.difficulty = i;
                    return Hit::Swallow;
                }
            }
            for (i, rect) in l.presets.iter().enumerate() {
                if rect[3] > 0.0 && inside(cursor, *rect) {
                    form.preset = i;
                    return Hit::Swallow;
                }
            }
            for (i, rect) in l.switches.iter().enumerate() {
                if rect[3] <= 0.0 || !inside(cursor, *rect) {
                    continue;
                }
                match i {
                    0 => form.structures = !form.structures,
                    1 => form.bonus = !form.bonus,
                    _ => form.cheats = !form.cheats,
                }
                return Hit::Swallow;
            }
            Hit::Swallow
        }
    }
}
