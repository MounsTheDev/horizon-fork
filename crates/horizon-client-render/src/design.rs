//! Horizon's modern menu look, in one place: the backdrop every menu shares, the glass panels
//! lists sit in, pill buttons, fields, rows and scroll bars. The colours are the game's dark
//! palette (`docs/design-system.md`, `horizon_theme::DARK`), and the accent is the look the
//! engine was given at startup (`menu_style::install`), so a build that names its own accent
//! keeps it here too.
//!
//! Everything is drawn from flats and quarter arcs over the live panorama, so it needs no
//! texture at all and follows any GUI scale. Screens keep their own geometry: these helpers
//! only paint the surfaces they hand them.
use crate::hud::{HudAtlas, HudBatch};
use crate::menu_style;

/// `#RRGGBB` and an alpha, in the HUD's colour encoding.
#[inline]
pub fn tone(rgb: u32, alpha: u8) -> u32 {
    menu_style::hud_colour(rgb, alpha)
}

/// The dark palette's neutrals.
/// The one spacing scale every Horizon page follows (docs/ui-polish.md): multiples of four, so
/// pages drawn at different times still line up. Nothing outside it belongs in a layout.
pub mod space {
    /// A page's distance to the window's edge.
    pub const SIDE: f32 = 16.0;
    /// A card's inner margin.
    pub const GUT: f32 = 18.0;
    /// Between two blocks.
    pub const GAP: f32 = 8.0;
    /// Between two lines of one block.
    pub const GAP_S: f32 = 4.0;
    /// A main row: a world, a friend, a server.
    pub const ROW: f32 = 40.0;
    /// A secondary row: a result, a pack.
    pub const ROW_M: f32 = 32.0;
    /// A compact row: a setting, a rule.
    pub const ROW_S: f32 = 26.0;
    /// The head line: back button, title, page action.
    pub const TITLE: f32 = 20.0;
    /// A pill or a row's button.
    pub const PILL: f32 = 20.0;
    /// The sections rail, the same width on every page that has one.
    pub const RAIL: f32 = 118.0;
}

pub const PAGE: u32 = 0x08060f;
pub const PLATE_SOFT: u32 = 0x141029;
pub const PLATE: u32 = 0x1b1536;
pub const SURFACE: u32 = 0x120e27;
pub const SURFACE_HI: u32 = 0x191233;
pub const RULE: u32 = 0x2a2148;
pub const EDGE: u32 = 0x3d3069;
pub const INK: u32 = 0xf0ecfa;
pub const INK_SOFT: u32 = 0xb4a9cf;
pub const MUTED: u32 = 0x7d7199;
pub const ACCENT: u32 = 0xb39dff;
/// The deeper violet a main action's face is drawn in, with its hovered version and edge.
pub const PRIMARY: u32 = 0x7c5cff;
pub const PRIMARY_HI: u32 = 0x9a7dff;
pub const PRIMARY_EDGE: u32 = 0xa68bff;
pub const DANGER: u32 = 0xf07a68;
pub const SUCCESS: u32 = 0x45c27a;

/// The look's accent: [`ACCENT`] when the engine was given no look of its own.
pub fn accent() -> u32 {
    match menu_style::get().overlay.accent {
        0xffffff => ACCENT,
        accent => accent,
    }
}

/// The look's ink, opaque: white unless the engine was given another (the theme's `overlay.ink`
/// is a bare `#RRGGBB`, so it goes through [`tone`] like every other colour here).
pub fn ink() -> u32 {
    tone(menu_style::get().overlay.ink, 255)
}

/// The look's softer ink, opaque.
pub fn ink_soft() -> u32 {
    tone(menu_style::get().overlay.ink_soft, 255)
}

/// The look's quiet ink: captions, hints, secondary lines.
pub fn muted() -> u32 {
    tone(MUTED, 215)
}

/// `text` broken into at most `max` lines of `room` pixels, cut with an ellipsis on the last.
pub fn wrap_lines(atlas: &HudAtlas, text: &str, room: f32, max: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    for word in text.split(' ') {
        let candidate = if current.is_empty() {
            word.to_owned()
        } else {
            format!("{current} {word}")
        };
        if HudBatch::text_width(atlas, &candidate) <= room || current.is_empty() {
            current = candidate;
        } else {
            lines.push(current);
            current = word.to_owned();
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    if lines.len() > max {
        lines.truncate(max);
        if let Some(last) = lines.last_mut() {
            *last = fit(atlas, last, room);
        }
    }
    lines
}

/// A rectangle with rounded corners, drawn from flats and quarter arcs.
pub fn rounded(batch: &mut HudBatch, atlas: &HudAtlas, [x, y, w, h]: [f32; 4], r: f32, color: u32) {
    use std::f32::consts::{FRAC_PI_2, PI};
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let r = r.min(w / 2.0).min(h / 2.0);
    if r <= 0.5 {
        batch.fill(atlas, x, y, w, h, color);
        return;
    }
    batch.fill(atlas, x + r, y, w - 2.0 * r, h, color);
    batch.fill(atlas, x, y + r, r, h - 2.0 * r, color);
    batch.fill(atlas, x + w - r, y + r, r, h - 2.0 * r, color);
    batch.fill_arc(atlas, [x + r, y + r], [0.0, r], [-FRAC_PI_2, 0.0], color);
    batch.fill_arc(atlas, [x + w - r, y + r], [0.0, r], [0.0, FRAC_PI_2], color);
    batch.fill_arc(atlas, [x + w - r, y + h - r], [0.0, r], [FRAC_PI_2, PI], color);
    batch.fill_arc(atlas, [x + r, y + h - r], [0.0, r], [PI, PI + FRAC_PI_2], color);
}


/// A rounded plate shaded top to bottom: the mock's cards are never flat, the light comes from
/// above. `top` and `bottom` are already-toned colours; the seam is invisible because both
/// slices share the same width and radius.
pub fn gradient_plate(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    [x, y, w, h]: [f32; 4],
    r: f32,
    top: u32,
    bottom: u32,
) {
    if w <= 1.0 || h <= 1.0 {
        return;
    }
    rounded(batch, atlas, [x, y, w, h], r, bottom);
    let upper = (h * 0.56).max(2.0);
    rounded(batch, atlas, [x, y, w, upper], r, top);
}

/// The one-pixel light line a card catches along its top edge.
pub fn top_light(batch: &mut HudBatch, atlas: &HudAtlas, [x, y, w, h]: [f32; 4], r: f32) {
    if w <= 2.0 * r + 2.0 || h < 2.0 {
        return;
    }
    rounded(
        batch,
        atlas,
        [x + r, y + 1.0, w - 2.0 * r, 1.0],
        0.5,
        tone(0xffffff, 26),
    );
}

/// A rounded box with a one-pixel edge: the edge colour, then the fill inside it.
pub fn boxed(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    [x, y, w, h]: [f32; 4],
    r: f32,
    fill: u32,
    edge: u32,
) {
    rounded(batch, atlas, [x, y, w, h], r, edge);
    if w > 2.0 && h > 2.0 {
        rounded(
            batch,
            atlas,
            [x + 1.0, y + 1.0, w - 2.0, h - 2.0],
            (r - 1.0).max(0.0),
            fill,
        );
    }
}

/// A soft halo behind a hovered control: concentric rounded rectangles fading outward.
pub fn glow(batch: &mut HudBatch, atlas: &HudAtlas, rect: [f32; 4], r: f32, rgb: u32, peak: u8) {
    for (i, grow) in [10.0f32, 6.0, 3.0].into_iter().enumerate() {
        let alpha = (peak as f32 * (1.0 - i as f32 * 0.3)).max(0.0) as u8;
        rounded(
            batch,
            atlas,
            [rect[0] - grow, rect[1] - grow, rect[2] + 2.0 * grow, rect[3] + 2.0 * grow],
            r + grow,
            tone(rgb, alpha),
        );
    }
}

/// The backdrop of every menu: the dark page, a violet wash from the top, the signature glow
/// behind the middle of the screen and a vignette that pulls the eye to the content.
pub fn backdrop(batch: &mut HudBatch, atlas: &HudAtlas, [x, y, w, h]: [f32; 4]) {
    backdrop_with(batch, atlas, [x, y, w, h], 232);
}

/// The title screen's backdrop: the same look, lighter, so the panorama still shows through.
pub fn backdrop_home(batch: &mut HudBatch, atlas: &HudAtlas, [x, y, w, h]: [f32; 4]) {
    backdrop_with(batch, atlas, [x, y, w, h], 148);
}

/// The same backdrop at a chosen veil, for a menu drawn over a running world.
pub fn backdrop_over(batch: &mut HudBatch, atlas: &HudAtlas, rect: [f32; 4], veil: u8) {
    backdrop_with(batch, atlas, rect, veil);
}

fn backdrop_with(batch: &mut HudBatch, atlas: &HudAtlas, [x, y, w, h]: [f32; 4], veil: u8) {
    // The page, so text keeps its contrast over the panorama.
    batch.fill(atlas, x, y, w, h, tone(PAGE, veil));
    // A violet wash, densest at the top of the screen and gone by the middle.
    batch.fill_gradient(
        atlas,
        (x, y, w, h * 0.75),
        tone(0x1c1938, 130),
        tone(PAGE, 0),
    );
    // The signature glow behind the content, and the same colour over the whole window so the
    // page reads violet rather than grey. Both fade to nothing on every side: a layer that
    // starts at a visible strength, or a rectangle working as one, leaves a seam.
    bloom(batch, atlas, [x, y + h * 0.06, w, h * 0.72], accent(), 16, 0);
    bloom(batch, atlas, [x, y - h * 0.18, w, h * 0.66], accent(), 24, 0);
    // The vignette: only the bottom edge falls away, and it starts from nothing.
    batch.fill_gradient(
        atlas,
        (x, y + h * 0.72, w, h * 0.28),
        tone(0x000000, 0),
        tone(0x000000, 120),
    );
}

/// A soft band with no visible edge, anywhere: a rectangle whose centre reaches `peak` and whose
/// four sides fade back to `edge`, interpolated across both axes by the GPU. Every wash a page
/// draws uses it, so no layer ever starts or stops at a visible strength and no rectangle's
/// border shows up as a seam.
pub fn bloom(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    [x, y, w, h]: [f32; 4],
    rgb: u32,
    peak: u8,
    edge: u8,
) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let (cx, cy) = (x + w * 0.5, y + h * 0.5);
    let (e, p) = (tone(rgb, edge), tone(rgb, peak));
    let (tl, tr, br, bl) = ([x, y], [x + w, y], [x + w, y + h], [x, y + h]);
    let c = [cx, cy];
    // Four quarters, each with the centre at its bright corner: the shared centre vertex makes
    // one continuous halo out of them.
    batch.quad_colors(atlas, [tl, tr, c, c], [e, e, p, p]);
    batch.quad_colors(atlas, [tl, c, c, bl], [e, p, p, e]);
    batch.quad_colors(atlas, [c, c, br, bl], [p, p, e, e]);
    batch.quad_colors(atlas, [c, tr, br, c], [p, e, e, p]);
}

/// A vertical wash over `h` that reaches `peak` halfway down: a band with feathered ends only,
/// for the full-width gradient behind a page.
pub fn wash(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    (x, y, w, h): (f32, f32, f32, f32),
    rgb: u32,
    peak: u8,
    edge: u8,
) {
    if h <= 0.0 {
        return;
    }
    let mid = (y + h * 0.5).round();
    batch.fill_gradient(atlas, (x, y, w, mid - y), tone(rgb, edge), tone(rgb, peak));
    batch.fill_gradient(atlas, (x, mid, w, y + h - mid), tone(rgb, peak), tone(rgb, edge));
}

/// A panel of dark glass: what a list, a dialog or a group of settings sits in.
pub fn panel(batch: &mut HudBatch, atlas: &HudAtlas, rect: [f32; 4], r: f32) {
    boxed(batch, atlas, rect, r, tone(SURFACE, 236), tone(EDGE, 220));
}

/// A panel that floats above the page (a dialog, the details card): a little lighter, with a
/// soft shadow under it.
pub fn floating_panel(batch: &mut HudBatch, atlas: &HudAtlas, [x, y, w, h]: [f32; 4], r: f32) {
    // Shadow: a stack of rounded rectangles under the panel.
    for (grow, alpha) in [(9.0f32, 16u8), (6.0, 22), (3.0, 28)] {
        rounded(
            batch,
            atlas,
            [x - grow, y - grow + 3.0, w + 2.0 * grow, h + 2.0 * grow],
            r + grow,
            tone(0x000000, alpha),
        );
    }
    boxed(batch, atlas, [x, y, w, h], r, tone(SURFACE_HI, 245), tone(EDGE, 255));
}

/// How a row of a list looks right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowState {
    /// Nothing on it.
    Idle,
    /// Under the pointer.
    Hover,
    /// The list's selection: an accent rail and an accent-tinted plate.
    Selected,
}

/// The plate a list row sits on. `rect` is the row's whole hitbox.
pub fn row(batch: &mut HudBatch, atlas: &HudAtlas, rect: [f32; 4], radius: f32, state: RowState) {
    match state {
        RowState::Idle => {}
        RowState::Hover => {
            boxed(
                batch,
                atlas,
                rect,
                radius,
                tone(0xffffff, 10),
                tone(0x3b3f52, 200),
            );
        }
        RowState::Selected => {
            boxed(
                batch,
                atlas,
                rect,
                radius,
                tone(accent(), 26),
                tone(accent(), 190),
            );
            // The accent rail at the left edge of the row.
            rounded(
                batch,
                atlas,
                [rect[0] + 2.0, rect[1] + 4.0, 3.0, rect[3] - 8.0],
                2.0,
                tone(accent(), 255),
            );
        }
    }
}

/// The inside of a list: the panel, and the space its rows live in.
pub fn list_panel(batch: &mut HudBatch, atlas: &HudAtlas, top: f32, bottom: f32) {
    panel(batch, atlas, [2.0, top - 2.0, batch.width - 4.0, bottom - top + 4.0], 10.0);
}

/// A one-pixel rule between rows.
pub fn divider(batch: &mut HudBatch, atlas: &HudAtlas, x: f32, y: f32, w: f32) {
    batch.fill(atlas, x, y, w, 1.0, tone(RULE, 255));
}

/// A field's well: dark, rounded, and ringed in the accent while focused.
pub fn field(batch: &mut HudBatch, atlas: &HudAtlas, [x, y, w, h]: [f32; 4], focused: bool) {
    if focused {
        glow(batch, atlas, [x, y, w, h], 7.0, accent(), 26);
    }
    let edge = if focused {
        tone(accent(), 255)
    } else {
        tone(EDGE, 225)
    };
    boxed(batch, atlas, [x, y, w, h], 10.0, tone(0x140d28, 240), edge);
    if focused {
        rounded(batch, atlas, [x + 8.0, y + 1.0, (w - 16.0).max(2.0), 1.0], 0.5, tone(0xffffff, 30));
    }
}

/// How a button looks right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonState {
    Normal,
    Hover,
    Disabled,
}

/// The face of a button: a glass pill, the accent face for the one main action, the accent ring
/// while hovered or focused.
pub fn button(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    [x, y, w, h]: [f32; 4],
    state: ButtonState,
    primary: bool,
) {
    let r = (h / 2.0).min(12.0).max(4.0);
    let hover = state == ButtonState::Hover;
    if hover {
        glow(batch, atlas, [x, y, w, h], r, accent(), 30);
    }
    if primary {
        // The main action: a deeper violet face, so its white label keeps its contrast and the
        // accent stays the one colour that means "this is the button".
        let (top, bottom, edge) = match state {
            ButtonState::Normal => (tone(PRIMARY_HI, 255), tone(PRIMARY, 255), tone(PRIMARY_EDGE, 255)),
            ButtonState::Hover => (tone(0xb9a4ff, 255), tone(PRIMARY_HI, 255), tone(0xc4b1ff, 255)),
            ButtonState::Disabled => (tone(PLATE, 230), tone(PLATE, 230), tone(EDGE, 210)),
        };
        rounded(batch, atlas, [x, y, w, h], r, edge);
        gradient_plate(
            batch,
            atlas,
            [x + 1.0, y + 1.0, w - 2.0, h - 2.0],
            (r - 1.0).max(0.0),
            top,
            bottom,
        );
        if state != ButtonState::Disabled {
            rounded(batch, atlas, [x + r, y + 1.5, (w - 2.0 * r).max(2.0), 1.0], 0.5, tone(0xffffff, 70));
        }
        return;
    }
    let (fill, edge) = match state {
        ButtonState::Normal => (tone(PLATE_SOFT, 235), tone(EDGE, 235)),
        ButtonState::Hover => (tone(PLATE, 245), tone(accent(), 235)),
        ButtonState::Disabled => (tone(0x15161d, 200), tone(0x262833, 180)),
    };
    boxed(batch, atlas, [x, y, w, h], r, fill, edge);
}

/// The colour a button's label is drawn in.
pub fn button_ink(state: ButtonState, primary: bool) -> u32 {
    match (state, primary) {
        (ButtonState::Disabled, _) => tone(MUTED, 255),
        _ => tone(INK, 255),
    }
}

/// A small pill of text (a badge, a count, a status).
pub fn badge(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    [x, y, w, h]: [f32; 4],
    rgb: u32,
    text: &str,
    color: u32,
) {
    boxed(batch, atlas, [x, y, w, h], h / 2.0, tone(0x000000, 90), tone(rgb, 200));
    let tw = HudBatch::text_width(atlas, text);
    batch.text(atlas, text, x + (w - tw) / 2.0, y + (h - 8.0) / 2.0, color, true);
}

/// The thumb of a list's scroll bar, as a thin rounded rail in the accent.
pub fn scrollbar(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    x: f32,
    top: f32,
    bottom: f32,
    content: f32,
    scroll: f32,
) {
    let height = bottom - top;
    if content <= height || height <= 0.0 {
        return;
    }
    // The track.
    rounded(
        batch,
        atlas,
        [x + 2.0, top + 2.0, 2.0, height - 4.0],
        1.0,
        tone(0xffffff, 14),
    );
    // A short track still needs a thumb that fits inside it.
    let longest = (height - 8.0).max(6.0);
    let bar = (height * height / content).clamp(longest.min(32.0), longest).floor();
    let max = (content - height).max(1.0);
    let y = top + ((scroll / max) * (height - bar)).floor();
    rounded(
        batch,
        atlas,
        [x + 1.0, y + 2.0, 4.0, (bar - 4.0).max(8.0)],
        2.0,
        tone(accent(), 210),
    );
}

/// The panel of a tooltip: dark glass, a one-pixel edge, rounded.
pub fn tooltip(batch: &mut HudBatch, atlas: &HudAtlas, [x, y, w, h]: [f32; 4]) {
    // `tooltip_box` hands the lines' rect; the panel reaches 4 pixels past them on every side.
    let rect = [x - 4.0, y - 4.0, w + 8.0, h + 8.0];
    for (grow, alpha) in [(5.0f32, 18u8), (2.0, 26)] {
        rounded(
            batch,
            atlas,
            [rect[0] - grow, rect[1] - grow, rect[2] + 2.0 * grow, rect[3] + 2.0 * grow],
            6.0 + grow,
            tone(0x000000, alpha),
        );
    }
    boxed(batch, atlas, rect, 6.0, tone(0x101219, 248), tone(EDGE, 255));
}

/// A section's small caption: muted, upper-case, spaced out.
pub fn caption(batch: &mut HudBatch, atlas: &HudAtlas, text: &str, x: f32, y: f32) {
    let text = text.to_uppercase();
    batch.text(atlas, &text, x, y, tone(MUTED, 255), false);
}

/// The status colour of a row's detail: its rgb from [`SUCCESS`], [`DANGER`], the accent or muted.
pub fn status_ink(rgb: u32) -> u32 {
    tone(rgb, 255)
}

// ---------------------------------------------------------------------------------------------
// The mockups' chrome: the violet page, glass cards, scaled titles, chips, tiles and fields.
// ---------------------------------------------------------------------------------------------

/// The page behind one of Horizon's full menus: the "Tokyo violet" night. Deep indigo at the
/// top, a violet horizon low on the screen, near-black at the feet, and one cool bloom off the
/// top right. Every layer fades away on all four sides, so the page is one continuous field of
/// colour with no seam however the window is sized.
pub fn page(batch: &mut HudBatch, atlas: &HudAtlas, [w, h]: [f32; 2]) {
    // The base: indigo above, near-black below, the GPU interpolating the one quad.
    batch.fill_gradient(atlas, (0.0, 0.0, w, h), tone(0x1d1140, 255), tone(0x06030c, 255));
    // The horizon: the city's light coming up low on the screen.
    bloom(batch, atlas, [-w * 0.15, h * 0.30, w * 1.30, h * 0.90], 0x5b21b6, 96, 0);
    // A cooler glow off the top right so the violet never reads as flat.
    bloom(batch, atlas, [w * 0.10, -h * 0.55, w * 1.10, h * 1.15], 0x2f6bff, 34, 0);
    // And the deep violet above, which every page keeps at the top.
    bloom(batch, atlas, [-w * 0.2, -h * 0.55, w * 1.4, h * 0.95], 0x35137a, 110, 0);
    // The feet: the page settles into black at the very bottom, from nothing.
    bloom(batch, atlas, [-w * 0.2, h * 0.55, w * 1.4, h * 0.85], 0x05020a, 170, 0);
}

/// Text at `scale` times the font's size, drawn from `x, y` as its top left. Returns its width.
pub fn text_big(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    text: &str,
    x: f32,
    y: f32,
    scale: f32,
    color: u32,
    shadow: bool,
) -> f32 {
    let start = batch.vertices.len();
    batch.text(atlas, text, x, y, color, shadow);
    batch.scale_since(start, x, y, scale, scale);
    HudBatch::text_width(atlas, text) * scale
}

/// The width `text_big` would take.
/// `text`, cut to `room` pixels with a trailing ellipsis: the one way a label is made to fit a
/// box, so no page runs text past its card.
pub fn fit(atlas: &HudAtlas, text: &str, room: f32) -> String {
    if room <= 6.0 {
        return String::new();
    }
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

pub fn text_big_width(atlas: &HudAtlas, text: &str, scale: f32) -> f32 {
    HudBatch::text_width(atlas, text) * scale
}

/// A glass card: `110822` at 85%, a hairline light edge, and a soft black shadow below.
pub fn glass(batch: &mut HudBatch, atlas: &HudAtlas, [x, y, w, h]: [f32; 4], r: f32) {
    // The drop shadow, then the edge, then the shaded face: light from above, never flat.
    rounded(batch, atlas, [x + 1.0, y + 3.0, w, h], r, tone(0x000000, 110));
    rounded(batch, atlas, [x, y, w, h], r, tone(0xa68bff, 30));
    gradient_plate(
        batch,
        atlas,
        [x + 1.0, y + 1.0, w - 2.0, h - 2.0],
        (r - 1.0).max(0.0),
        tone(0x1a1233, 238),
        tone(0x0c0719, 240),
    );
    top_light(batch, atlas, [x + 1.0, y + 1.0, w - 2.0, h - 2.0], (r - 1.0).max(0.0));
}

/// A glass row inside a card: a little lighter than the page, brighter while hovered.
pub fn glass_row(batch: &mut HudBatch, atlas: &HudAtlas, [x, y, w, h]: [f32; 4], r: f32, hovered: bool) {
    let (fill, edge) = if hovered {
        (tone(0x261a4a, 245), tone(ACCENT, 150))
    } else {
        (tone(0x140e2a, 225), tone(0xa68bff, 26))
    };
    rounded(batch, atlas, [x + 1.0, y + 2.0, w, h], r, tone(0x000000, 70));
    rounded(batch, atlas, [x, y, w, h], r, edge);
    rounded(batch, atlas, [x + 1.0, y + 1.0, w - 2.0, h - 2.0], (r - 1.0).max(0.0), fill);
}

/// A button of the mockups: `primary` is the violet one, `ghost` the dark one, `danger` the red.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Primary,
    Ghost,
    Danger,
    Quiet,
}

/// The button's colours (fill, edge, ink) for a state.
fn button_colors(kind: Tone, hovered: bool, enabled: bool) -> (u32, u32, u32) {
    if !enabled {
        return (tone(0x0d061a, 220), tone(0xffffff, 12), tone(0x8b8f9c, 90));
    }
    match kind {
        Tone::Primary => (
            tone(if hovered { 0x2b1654 } else { 0x1f103d }, 255),
            tone(if hovered { 0x8c7df2 } else { 0x6d5cd8 }, 140),
            tone(0xffffff, 255),
        ),
        Tone::Ghost => (
            tone(if hovered { 0x211040 } else { 0x160b2b }, 255),
            tone(0xffffff, 20),
            tone(if hovered { 0xffffff } else { 0xd8d2f5 }, 255),
        ),
        Tone::Danger => (
            tone(if hovered { 0x3d0f14 } else { 0x1a0c18 }, 255),
            tone(if hovered { 0xd45b52 } else { 0x7d2b2b }, 140),
            tone(if hovered { 0xffb0a8 } else { 0xf07a68 }, 255),
        ),
        Tone::Quiet => (tone(0x0e071c, 200), tone(0xffffff, 10), tone(0x8b8f9c, 255)),
    }
}

/// A pill button with an optional icon before its label, centred in `rect`.
pub fn pill(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    rect: [f32; 4],
    label: &str,
    icon: Option<&str>,
    kind: Tone,
    hovered: bool,
    enabled: bool,
) {
    let (fill, edge, ink) = button_colors(kind, hovered, enabled);
    let r = (rect[3] / 2.0).min(10.0);
    rounded(batch, atlas, [rect[0] + 1.0, rect[1] + 2.0, rect[2], rect[3]], r, tone(0x000000, 80));
    rounded(batch, atlas, rect, r, edge);
    rounded(
        batch,
        atlas,
        [rect[0] + 1.0, rect[1] + 1.0, rect[2] - 2.0, rect[3] - 2.0],
        (r - 1.0).max(0.0),
        fill,
    );
    let icon_w = if icon.is_some() { 9.0 } else { 0.0 };
    let label = fit(atlas, label, rect[2] - icon_w - 14.0);
    let text_w = HudBatch::text_width(atlas, &label);
    let gap = if icon.is_some() { 5.0 } else { 0.0 };
    let total = icon_w + gap + text_w;
    let x0 = rect[0] + (rect[2] - total) / 2.0;
    let y0 = rect[1] + (rect[3] - 8.0) / 2.0;
    if let Some(name) = icon {
        crate::icon::draw(batch, atlas, name, [x0, y0 - 0.5, 9.0, 9.0], ink);
    }
    batch.text(atlas, &label, x0 + icon_w + gap, y0, ink, false);
}

/// An icon-only square button (the mockups' `x` and trash buttons).
pub fn icon_button(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    rect: [f32; 4],
    icon: &str,
    kind: Tone,
    hovered: bool,
) {
    let (fill, edge, ink) = button_colors(kind, hovered, true);
    let r = (rect[3] / 2.0).min(9.0);
    rounded(batch, atlas, rect, r, edge);
    rounded(
        batch,
        atlas,
        [rect[0] + 1.0, rect[1] + 1.0, rect[2] - 2.0, rect[3] - 2.0],
        (r - 1.0).max(0.0),
        fill,
    );
    let s = (rect[3] - 10.0).max(7.0);
    crate::icon::draw(
        batch,
        atlas,
        icon,
        [rect[0] + (rect[2] - s) / 2.0, rect[1] + (rect[3] - s) / 2.0, s, s],
        ink,
    );
}

/// A count chip: small, rounded, tinted.
pub fn chip(batch: &mut HudBatch, atlas: &HudAtlas, [x, y, w, h]: [f32; 4], label: &str, rgb: u32) {
    rounded(batch, atlas, [x, y, w, h], h / 2.0, tone(rgb, 40));
    rounded(
        batch,
        atlas,
        [x + 1.0, y + 1.0, w - 2.0, h - 2.0],
        (h - 2.0) / 2.0,
        tone(rgb, 26),
    );
    let label = fit(atlas, label, w - 8.0);
    let tw = HudBatch::text_width(atlas, &label);
    batch.text(
        atlas,
        &label,
        x + (w - tw) / 2.0,
        y + (h - 8.0) / 2.0,
        tone(rgb, 255),
        false,
    );
}

/// The header of a mockup page: a rounded icon tile, the title, the subtitle. Returns its height.
pub fn page_header(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    [x, y, w, _h]: [f32; 4],
    icon: &str,
    title: &str,
    subtitle: &str,
) -> f32 {
    let tile = [x, y, 26.0, 26.0];
    rounded(batch, atlas, tile, 9.0, tone(0x160b2b, 255));
    rounded(batch, atlas, [tile[0] + 1.0, tile[1] + 1.0, tile[2] - 2.0, tile[3] - 2.0], 8.0, tone(0x1c0f36, 255));
    rounded(batch, atlas, tile, 9.0, tone(0x9a86ff, 60));
    crate::icon::draw(batch, atlas, icon, [x + 7.0, y + 7.0, 12.0, 12.0], tone(0x9a86ff, 255));
    // The title and the subtitle stop at the header's right edge (`w`), never under the filter
    // field beside them.
    let room = (w - 34.0).max(12.0);
    let mut shown = title.to_owned();
    while !shown.is_empty() && text_big_width(atlas, &shown, 2.0) > room {
        shown.truncate(shown.len() - 1);
    }
    text_big(batch, atlas, &shown, x + 34.0, y + 1.0, 2.0, tone(INK, 255), false);
    let sub_y = y + 19.0;
    batch.text(atlas, &fit(atlas, subtitle, room), x + 34.0, sub_y, tone(0x9a86ff, 140), false);
    32.0
}

/// A read-only field of the profile: a caption, then the value in a dark rounded box with an icon.
pub fn read_field(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    [x, y, w, h]: [f32; 4],
    caption_text: &str,
    icon: &str,
    value: &str,
) {
    caption(batch, atlas, caption_text, x + 1.0, y);
    let box_ = [x, y + 11.0, w, h];
    rounded(batch, atlas, box_, 6.0, tone(0xffffff, 14));
    rounded(
        batch,
        atlas,
        [box_[0] + 1.0, box_[1] + 1.0, box_[2] - 2.0, box_[3] - 2.0],
        5.0,
        tone(0x090412, 190),
    );
    if !icon.is_empty() {
        crate::icon::draw(batch, atlas, icon, [x + 6.0, box_[1] + (box_[3] - 9.0) / 2.0, 9.0, 9.0], tone(0x9a86ff, 110));
    }
    let tx = if icon.is_empty() { x + 7.0 } else { x + 19.0 };
    let room = w - (tx - x) - 6.0;
    let mut shown = String::new();
    for ch in value.chars() {
        let mut next = shown.clone();
        next.push(ch);
        if HudBatch::text_width(atlas, &next) > room {
            break;
        }
        shown = next;
    }
    batch.text(atlas, &shown, tx, box_[1] + (box_[3] - 8.0) / 2.0, tone(INK_SOFT, 255), false);
}

/// A small statistics tile: a caption over a value.
pub fn stat_tile(batch: &mut HudBatch, atlas: &HudAtlas, [x, y, w, h]: [f32; 4], caption_text: &str, value: &str) {
    rounded(batch, atlas, [x, y, w, h], 6.0, tone(0xffffff, 12));
    rounded(
        batch,
        atlas,
        [x + 1.0, y + 1.0, w - 2.0, h - 2.0],
        5.0,
        tone(0x090412, 200),
    );
    let cw = HudBatch::text_width(atlas, caption_text);
    batch.text(atlas, caption_text, x + (w - cw) / 2.0, y + 5.0, tone(0x9a86ff, 110), false);
    let vw = text_big_width(atlas, value, 1.35);
    text_big(batch, atlas, value, x + (w - vw) / 2.0, y + h - 13.0, 1.35, tone(INK, 235), false);
}
