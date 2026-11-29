//! A file picker inside the game.
//!
//! The engine has no native dialog (no GTK, no portal call), so a player who wants to bring a
//! file into the game needs one written here: a small browser of the folders on this computer,
//! in the menu's own style, that answers with a path.
//!
//! It is deliberately plain: a list of folders then files, a title, and two buttons. A folder
//! opens on a press, a file is chosen on a press, `Entrée` takes the selected file and `Échap`
//! gives up. Nothing on this path touches the disk while drawing beyond reading one folder.

use std::path::{Path, PathBuf};

use winit::keyboard::KeyCode;

use crate::design;
use crate::hud::{HudAtlas, HudBatch};

/// One line of the list.
struct Entry {
    name: String,
    path: PathBuf,
    dir: bool,
}

/// What a press or a key asks of whoever opened the picker.
pub enum Answer {
    /// Still open.
    Pending,
    /// The player gave up.
    Cancel,
    /// This file was chosen.
    Chosen(PathBuf),
}

/// The picker's state.
pub struct Picker {
    title: String,
    /// The extension a file must have to be shown, lower case, without the dot.
    filter: Option<&'static str>,
    dir: PathBuf,
    entries: Vec<Entry>,
    scroll: f32,
    selected: Option<usize>,
    message: Option<String>,
}

/// Whether a point is inside a box.
fn inside((x, y): (f32, f32), [bx, by, bw, bh]: [f32; 4]) -> bool {
    x >= bx && x <= bx + bw && y >= by && y <= by + bh
}

/// The folder the picker opens on: the player's pictures, else the home folder.
fn start_dir() -> PathBuf {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    if let Some(home) = &home {
        for candidate in ["Pictures", "Images", "Downloads", "Téléchargements"] {
            let path = home.join(candidate);
            if path.is_dir() {
                return path;
            }
        }
        return home.clone();
    }
    PathBuf::from("/")
}

impl Picker {
    pub fn new(title: &str, filter: Option<&'static str>) -> Self {
        let dir = start_dir();
        let mut picker = Self {
            title: title.to_owned(),
            filter,
            entries: Vec::new(),
            dir: dir.clone(),
            scroll: 0.0,
            selected: None,
            message: None,
        };
        picker.reload();
        picker
    }

    /// The folder and what it holds: folders first, then the files this picker accepts.
    fn reload(&mut self) {
        let mut dirs: Vec<Entry> = Vec::new();
        let mut files: Vec<Entry> = Vec::new();
        if let Ok(read) = std::fs::read_dir(&self.dir) {
            for entry in read.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with('.') {
                    continue;
                }
                let path = entry.path();
                let dir = path.is_dir();
                if !dir {
                    let wanted = self.filter.is_some_and(|filter| {
                        path.extension()
                            .and_then(|e| e.to_str())
                            .is_some_and(|e| e.eq_ignore_ascii_case(filter))
                    });
                    if self.filter.is_some() && !wanted {
                        continue;
                    }
                }
                let entry = Entry { name, path, dir };
                if dir {
                    dirs.push(entry);
                } else {
                    files.push(entry);
                }
            }
        }
        dirs.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        files.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        self.entries = dirs;
        self.entries.append(&mut files);
        self.scroll = 0.0;
        self.selected = None;
    }

    /// The panel: most of the screen, centred.
    fn panel(&self, (w, h): (f32, f32)) -> [f32; 4] {
        let pw = (w * 0.62).clamp(320.0, 720.0);
        let ph = (h * 0.74).clamp(240.0, 560.0);
        [(w - pw) / 2.0, (h - ph) / 2.0, pw, ph]
    }

    fn list(&self, (w, h): (f32, f32)) -> [f32; 4] {
        let p = self.panel((w, h));
        [p[0] + 10.0, p[1] + 34.0, p[2] - 20.0, p[3] - 34.0 - 34.0]
    }

    fn buttons(&self, (w, h): (f32, f32)) -> ([f32; 4], [f32; 4]) {
        let p = self.panel((w, h));
        let y = p[1] + p[3] - 28.0;
        (
            [p[0] + p[2] - 176.0, y, 76.0, 20.0],
            [p[0] + p[2] - 92.0, y, 76.0, 20.0],
        )
    }

    /// The folder line, which goes up one level on a press.
    fn up_button(&self, (w, h): (f32, f32)) -> [f32; 4] {
        let p = self.panel((w, h));
        [p[0] + 10.0, p[1] + p[3] - 28.0, 22.0, 20.0]
    }

    fn row_height() -> f32 {
        18.0
    }

    fn visible(&self, (w, h): (f32, f32)) -> usize {
        (self.list((w, h))[3] / Self::row_height()).floor().max(1.0) as usize
    }

    pub fn wheel(&mut self, delta: f32, size: (f32, f32)) {
        let room = self.visible(size) as f32;
        let max = (self.entries.len() as f32 - room).max(0.0);
        self.scroll = (self.scroll - delta).clamp(0.0, max);
    }

    pub fn key(&mut self, key: KeyCode) -> Answer {
        match key {
            KeyCode::Escape => Answer::Cancel,
            KeyCode::Enter | KeyCode::NumpadEnter => match self.chosen() {
                Some(path) => Answer::Chosen(path),
                None => Answer::Pending,
            },
            KeyCode::ArrowUp => {
                let at = self.selected.unwrap_or(0).saturating_sub(1);
                self.selected = Some(at);
                self.keep_visible();
                Answer::Pending
            }
            KeyCode::ArrowDown => {
                let last = self.entries.len().saturating_sub(1);
                let at = self.selected.map(|at| (at + 1).min(last)).unwrap_or(0);
                self.selected = Some(at);
                self.keep_visible();
                Answer::Pending
            }
            KeyCode::Backspace => {
                self.go_up();
                Answer::Pending
            }
            _ => Answer::Pending,
        }
    }

    fn keep_visible(&mut self) {
        let Some(at) = self.selected else {
            return;
        };
        let at = at as f32;
        if at < self.scroll {
            self.scroll = at;
        }
        self.scroll = self.scroll.min(at);
    }

    fn go_up(&mut self) {
        if let Some(parent) = self.dir.parent() {
            self.dir = parent.to_path_buf();
            self.reload();
        }
    }

    fn chosen(&self) -> Option<PathBuf> {
        let entry = self.entries.get(self.selected?)?;
        if entry.dir {
            return None;
        }
        Some(entry.path.clone())
    }

    pub fn click(&mut self, at: (f32, f32), size: (f32, f32)) -> Answer {
        let (x, y) = at;
        let panel = self.panel(size);
        if !inside(at, panel) {
            return Answer::Cancel;
        }
        let (cancel, choose) = self.buttons(size);
        if inside(at, cancel) {
            return Answer::Cancel;
        }
        if inside(at, choose) {
            return match self.chosen() {
                Some(path) => Answer::Chosen(path),
                None => {
                    self.message = Some("Choisis un fichier dans la liste.".to_owned());
                    Answer::Pending
                }
            };
        }
        if inside(at, self.up_button(size)) {
            self.go_up();
            return Answer::Pending;
        }
        let list = self.list(size);
        if inside(at, list) {
            let row = ((y - list[1]) / Self::row_height()) as usize;
            let index = row + self.scroll as usize;
            let Some(entry) = self.entries.get(index) else {
                return Answer::Pending;
            };
            let (path, dir) = (entry.path.clone(), entry.dir);
            if dir {
                self.dir = path;
                self.reload();
                return Answer::Pending;
            }
            self.selected = Some(index);
            return Answer::Chosen(path);
        }
        Answer::Pending
    }

    pub fn draw(&mut self, atlas: &HudAtlas, batch: &mut HudBatch, cursor: (f32, f32), size: (f32, f32)) {
        let (w, h) = size;
        // The page behind is dimmed, so the picker reads as the thing in front.
        batch.fill(atlas, 0.0, 0.0, w, h, design::tone(0x05030a, 190));
        let panel = self.panel(size);
        design::glass(batch, atlas, panel, 10.0);
        design::text_big(
            batch,
            atlas,
            &self.title,
            panel[0] + 12.0,
            panel[1] + 9.0,
            1.2,
            design::tone(design::INK, 255),
            false,
        );
        let where_ = self.dir.to_string_lossy().to_string();
        let shown = design::fit(atlas, &where_, panel[2] - 120.0);
        let width = HudBatch::text_width(atlas, &shown);
        batch.text(
            atlas,
            &shown,
            panel[0] + panel[2] - 12.0 - width,
            panel[1] + 12.0,
            design::tone(design::MUTED, 255),
            false,
        );

        let list = self.list(size);
        batch.fill(atlas, list[0], list[1], list[2], list[3], design::tone(0x0a0616, 160));
        let row = Self::row_height();
        let visible = self.visible(size);
        for (offset, index) in (self.scroll as usize..self.entries.len())
            .take(visible)
            .enumerate()
        {
            let entry = &self.entries[index];
            let y = list[1] + offset as f32 * row;
            let rect = [list[0], y, list[2], row - 1.0];
            let hovered = inside(cursor, rect);
            if hovered || self.selected == Some(index) {
                batch.fill(
                    atlas,
                    rect[0],
                    rect[1],
                    rect[2],
                    rect[3],
                    design::tone(if self.selected == Some(index) {
                        design::PRIMARY
                    } else {
                        0x1b1230
                    }, 170),
                );
            }
            crate::icon::draw(
                batch,
                atlas,
                if entry.dir { "folder" } else { "upload" },
                [rect[0] + 4.0, y + 4.0, 9.0, 9.0],
                design::tone(if entry.dir { design::ACCENT } else { design::MUTED }, 230),
            );
            let name = design::fit(atlas, &entry.name, rect[2] - 26.0);
            batch.text(
                atlas,
                &name,
                rect[0] + 18.0,
                y + 5.0,
                design::tone(
                    if entry.dir { design::INK } else { design::INK_SOFT },
                    255,
                ),
                false,
            );
        }
        if self.entries.is_empty() {
            let text = match self.filter {
                Some(filter) => format!("Aucun fichier .{filter} ici."),
                None => "Dossier vide.".to_owned(),
            };
            batch.text(
                atlas,
                &text,
                list[0] + 8.0,
                list[1] + 8.0,
                design::tone(design::MUTED, 255),
                false,
            );
        }

        let (cancel, choose) = self.buttons(size);
        design::pill(
            batch,
            atlas,
            cancel,
            "Annuler",
            None,
            design::Tone::Ghost,
            inside(cursor, cancel),
            true,
        );
        design::pill(
            batch,
            atlas,
            choose,
            "Choisir",
            None,
            design::Tone::Primary,
            inside(cursor, choose),
            self.selected.is_some(),
        );
        let up = self.up_button(size);
        design::icon_button(
            batch,
            atlas,
            up,
            "folder",
            design::Tone::Ghost,
            inside(cursor, up),
        );
        if let Some(message) = &self.message {
            batch.text(
                atlas,
                &design::fit(atlas, message, panel[2] - 220.0),
                up[0] + up[2] + 8.0,
                up[1] + 6.0,
                design::tone(design::DANGER, 255),
                false,
            );
        }
    }
}
