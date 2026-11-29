//! The live layout file: every rectangle a menu draws asks for its place through [`rect`], so the
//! player can move and resize it in the in-game editor (`F2`) and save with `Ctrl+S` — no rebuild.
//!
//! The file is `<game dir>/ui-layout.txt`, one `id x y w h` line per rectangle, `#` starting a
//! comment. It is read at startup and re-read whenever it changes on disk, so a hand edit counts
//! too. A rectangle with no line keeps the place its screen computes.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant, SystemTime};

use horizon_client_render::design;
use horizon_client_render::hud::{HudAtlas, HudBatch};

/// The file's name inside the game directory.
pub const FILE: &str = "ui-layout.txt";

/// A rectangle being dragged: where the drag started, and the rectangle it started from.
struct Grab {
    id: String,
    /// Resizing from the bottom-right corner, rather than moving.
    resize: bool,
    from: (f32, f32),
    orig: [f32; 4],
    /// The rectangle as this frame drew it, so the drag does not fight the screen's own maths.
    live: [f32; 4],
}

struct State {
    path: PathBuf,
    /// The file's modification time when it was last read.
    stamp: Option<SystemTime>,
    /// Every override, by id.
    rects: BTreeMap<String, [f32; 4]>,
    /// The rectangles the last frame drew, in draw order, when the editor is on.
    live: Vec<(String, [f32; 4])>,
    /// The editor is showing.
    on: bool,
    grab: Option<Grab>,
    /// "Saved." for a moment after `Ctrl+S`.
    saved: Option<Instant>,
    /// The header's close button, as the last frame drew it.
    close_btn: [f32; 4],
}

fn state() -> MutexGuard<'static, State> {
    static STATE: OnceLock<Mutex<State>> = OnceLock::new();
    let mutex = STATE.get_or_init(|| {
        Mutex::new(State {
            path: PathBuf::new(),
            stamp: None,
            rects: BTreeMap::new(),
            live: Vec::new(),
            on: false,
            grab: None,
            saved: None,
            close_btn: [0.0; 4],
        })
    });
    // A panic while a menu was being drawn must not take the layout down with it.
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// Point the layout at `dir` (`ui-layout.txt` inside it) and read it, re-reading it when the file
/// changed since the last look. Cheap: one `stat` per frame.
/// Ids no screen draws any more (renamed or removed), pruned from the file on load.
const DEAD: &[&str] = &[
    "title.brand",
    "title.secondary",
    "title.edit_layout",
    "title.account_card",
];

pub fn ensure(dir: &Path) {
    let path = dir.join(FILE);
    let stamp = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
    let mut state = state();
    if state.path == path && state.stamp == stamp {
        return;
    }
    state.path = path.clone();
    state.stamp = stamp;
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let mut rects = BTreeMap::new();
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.split_whitespace();
        let (Some(id), Some(x), Some(y), Some(w), Some(h)) = (
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
        ) else {
            continue;
        };
        if let (Ok(x), Ok(y), Ok(w), Ok(h)) = (
            x.parse::<f32>(),
            y.parse::<f32>(),
            w.parse::<f32>(),
            h.parse::<f32>(),
        ) {
            rects.insert(id.to_string(), [x, y, w, h]);
        }
    }
    // Ids an older build drew and no screen asks for any more: the drags that used to leave the
    // title screen's card stranded in a corner. Dropped on load, so the file heals itself.
    for dead in DEAD {
        rects.remove(*dead);
    }
    state.rects = rects;
}

/// The place of `id`: the layout file's rectangle when it has one, `default` otherwise. While the
/// editor is on, the result is remembered for the frame so the outlines match what was drawn.
pub fn rect(id: &str, default: [f32; 4]) -> [f32; 4] {
    let mut state = state();
    let out = match state.rects.get(id) {
        Some(r) => *r,
        None => default,
    };
    if state.on {
        state.live.push((id.to_string(), out));
    }
    out
}

/// The editor is showing.
pub fn editor_on() -> bool {
    state().on
}

/// Show or hide the editor.
pub fn toggle() {
    let mut state = state();
    state.on = !state.on;
    state.grab = None;
    state.live.clear();
    let on = state.on;
    trace(&state, if on { "editor on" } else { "editor off" });
}

/// A line in `ui-layout.log`, beside the layout file: the editor's own record, so a key that never
/// arrives and a screen that draws nothing can be told apart without a rebuild.
fn trace(state: &State, what: &str) {
    use std::io::Write;
    let Some(dir) = state.path.parent() else {
        return;
    };
    let line = format!(
        "{:?} {what}  {:?}\n",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs()),
        state.live.len()
    );
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("ui-layout.log"))
    {
        let _ = file.write_all(line.as_bytes());
    }
}

/// Close the editor if it is showing; true when it was.
pub fn close() -> bool {
    let mut state = state();
    let was = state.on;
    state.on = false;
    state.grab = None;
    was
}

/// Start a frame: the editor's list of drawn rectangles is per frame.
pub fn begin_frame() {
    let mut state = state();
    if state.on {
        state.live.clear();
    }
}

/// Write the file. Every rectangle the editor has touched is in the file; the ones left alone are
/// written too, so the file is a complete picture of the screen the player tuned.
pub fn save() -> Option<PathBuf> {
    let mut state = state();
    if state.path.as_os_str().is_empty() {
        return None;
    }
    // The current frame's rectangles become the file, together with the untouched overrides of
    // screens that are not showing.
    let live = state.live.clone();
    for (id, r) in live {
        state.rects.insert(id, r);
    }
    let mut text = String::from("# Horizon's menus: id x y w h (# starts a comment).\n");
    text.push_str("# Dragged in the game's layout editor: F2 shows it, Ctrl+S saves, Ctrl+R resets.\n");
    for (id, [x, y, w, h]) in &state.rects {
        text.push_str(&format!("{id} {x:.1} {y:.1} {w:.1} {h:.1}\n"));
    }
    let path = state.path.clone();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(&path, text);
    state.saved = Some(Instant::now());
    trace(&state, "saved");
    // The file on disk is now ours: do not reload over it.
    state.stamp = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
    Some(path)
}

/// Forget every override and write the empty file back.
pub fn reset() {
    let mut state = state();
    state.rects.clear();
    state.live.clear();
    state.grab = None;
    let path = state.path.clone();
    if path.as_os_str().is_empty() {
        return;
    }
    let _ = std::fs::write(&path, "# Reset: every rectangle is back to where its screen puts it.\n");
    state.stamp = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
    state.saved = Some(Instant::now());
}

/// The corner handle of a rectangle, as a square the pointer can grab.
fn handle(r: [f32; 4]) -> [f32; 4] {
    [r[0] + r[2] - 5.0, r[1] + r[3] - 5.0, 10.0, 10.0]
}

fn inside([x, y, w, h]: [f32; 4], (px, py): (f32, f32)) -> bool {
    px >= x && px < x + w && py >= y && py < y + h
}

/// A press while the editor is showing: grab the handle under the pointer, or the topmost
/// rectangle under it. True when the editor took the press.
pub fn press((x, y): (f32, f32)) -> bool {
    let mut state = state();
    if !state.on {
        return false;
    }
    // The header's close button.
    if inside(state.close_btn, (x, y)) {
        state.on = false;
        state.grab = None;
        return true;
    }
    // The last drawn rectangle is on top.
    let hit = state
        .live
        .iter()
        .rev()
        .find(|(_, r)| inside(handle(*r), (x, y)))
        .map(|(id, r)| (id.clone(), *r, true))
        .or_else(|| {
            state
                .live
                .iter()
                .rev()
                .find(|(_, r)| inside(*r, (x, y)))
                .map(|(id, r)| (id.clone(), *r, false))
        });
    let Some((id, live, resize)) = hit else {
        return false;
    };
    let orig = state.rects.get(&id).copied().unwrap_or(live);
    state.grab = Some(Grab {
        id,
        resize,
        from: (x, y),
        orig,
        live,
    });
    true
}

/// The pointer was released: the drag is over.
pub fn release() {
    state().grab = None;
}

/// Nudge the grabbed rectangle by whole units (the arrow keys), then keep it.
pub fn nudge(dx: f32, dy: f32) -> bool {
    let mut state = state();
    let Some(grab) = state.grab.as_ref() else {
        return false;
    };
    let id = grab.id.clone();
    let mut r = state.rects.get(&id).copied().unwrap_or(grab.live);
    r[0] += dx;
    r[1] += dy;
    state.rects.insert(id, r);
    true
}

/// The end of the frame: follow the pointer for a live drag, then outline every rectangle the
/// screen drew and the editor's own header.
pub fn end_frame(
    atlas: &HudAtlas,
    batch: &mut HudBatch,
    cursor: (f32, f32),
    w: f32,
    h: f32,
) {
    let mut state = state();
    if !state.on {
        return;
    }
    if let Some(grab) = &state.grab {
        let dx = cursor.0 - grab.from.0;
        let dy = cursor.1 - grab.from.1;
        let mut r = grab.orig;
        if grab.resize {
            r[2] = (grab.orig[2] + dx).max(8.0);
            r[3] = (grab.orig[3] + dy).max(8.0);
        } else {
            r[0] = grab.orig[0] + dx;
            r[1] = grab.orig[1] + dy;
        }
        let id = grab.id.clone();
        state.rects.insert(id, r);
    }
    let dim = design::tone(design::ACCENT, 110);
    let hot = design::tone(design::ACCENT, 255);
    let grabbed = state.grab.as_ref().map(|g| g.id.clone());
    let under = state
        .live
        .iter()
        .rev()
        .find(|(_, r)| inside(*r, cursor))
        .map(|(id, _)| id.clone());
    for (id, drawn) in state.live.clone() {
        let r = state.rects.get(&id).copied().unwrap_or(drawn);
        let loud = grabbed.as_deref() == Some(id.as_str()) || under.as_deref() == Some(id.as_str());
        let ink = if loud { hot } else { dim };
        outline(batch, atlas, r, ink);
        design::rounded(batch, atlas, handle(r), 2.0, ink);
        if loud {
            batch.text(
                atlas,
                &format!("{}  {:.0},{:.0}  {:.0}×{:.0}", id, r[0], r[1], r[2], r[3]),
                r[0],
                (r[1] - 9.0).max(20.0),
                hot,
                true,
            );
        }
    }
    // The header, and the name of the rectangle under the pointer.
    let bar = [0.0, 0.0, w, 18.0];
    design::rounded(batch, atlas, bar, 0.0, design::tone(design::PRIMARY, 235));
    let hint = "LIVE LAYOUT  ·  drag to move, corner to resize  ·  Ctrl+S save  ·  Ctrl+R reset  ·  F2 close";
    batch.text(atlas, hint, 6.0, 5.0, design::tone(0xffffff, 255), false);
    let close = [w - 66.0, 2.0, 62.0, 14.0];
    state.close_btn = close;
    design::rounded(batch, atlas, close, 6.0, design::tone(design::DANGER, 235));
    batch.text(
        atlas,
        "Fermer",
        close[0] + 8.0,
        close[1] + 3.0,
        design::tone(0xffffff, 255),
        false,
    );
    if let Some(id) = under {
        let text = format!("{id}   {}", state.path.display());
        let tw = HudBatch::text_width(atlas, &text) + 10.0;
        design::rounded(
            batch,
            atlas,
            [w - tw - 4.0, h - 22.0, tw, 16.0],
            6.0,
            design::tone(design::PLATE, 235),
        );
        batch.text(atlas, &text, w - tw + 1.0, h - 18.0, design::ink(), false);
    }
    if state.saved.is_some_and(|t| t.elapsed() < Duration::from_millis(1400)) {
        let text = "Enregistré dans ui-layout.txt";
        let tw = HudBatch::text_width(atlas, text) + 16.0;
        design::rounded(
            batch,
            atlas,
            [(w - tw) / 2.0, h - 44.0, tw, 18.0],
            8.0,
            design::tone(design::SUCCESS, 235),
        );
        batch.text(
            atlas,
            text,
            (w - tw) / 2.0 + 8.0,
            h - 40.0,
            design::tone(0xffffff, 255),
            false,
        );
    }
}

/// A one-pixel rectangle outline.
fn outline(batch: &mut HudBatch, atlas: &HudAtlas, [x, y, w, h]: [f32; 4], color: u32) {
    batch.fill(atlas, x, y, w, 1.0, color);
    batch.fill(atlas, x, y + h - 1.0, w, 1.0, color);
    batch.fill(atlas, x, y, 1.0, h, color);
    batch.fill(atlas, x + w - 1.0, y, 1.0, h, color);
}
