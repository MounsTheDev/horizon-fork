//! The account gate: the create-account and sign-in pages a player meets at launch, drawn as
//! the dark mockups (a centred card, captioned fields, a strength meter, one primary pill).
//! It is the only way into the title screen while no account is signed in, so the friends and
//! server pages always have an identity to show.
use crate::design::{self, tone, DANGER, SUCCESS};
use crate::hud::{HudAtlas, HudBatch};
use crate::ui::EditBox;
use horizon_account::{Account, Config, Session};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

/// Which of the two pages is up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    SignUp,
    SignIn,
}

/// Which box takes the typing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Focus {
    None,
    Pseudo,
    Email,
    Password,
    Birth,
    Ident,
    Primary,
}

/// What the gate tells the title screen.
pub enum Ask {
    None,
    /// A session is on disk: the title screen may show the menu.
    Entered,
}

enum Reply {
    Auth(Result<String, String>),
}

/// Whether the gate must show: no session saved, and no signed-out marker either.
pub fn required(saves: &Path) -> bool {
    let dir = game_dir(saves);
    Session::load(&dir).is_none() && !dir.join(SKIP_FILE).exists()
}

/// The marker a player leaves by choosing to play without an account.
const SKIP_FILE: &str = "account-skipped.txt";

fn game_dir(saves: &Path) -> PathBuf {
    saves.parent().unwrap_or(Path::new(".")).to_path_buf()
}

/// The gate's screen: its page, its boxes, and the worker it waits on.
pub struct Gate {
    dir: PathBuf,
    pub kind: Kind,
    focus: Focus,
    pseudo: EditBox,
    email: EditBox,
    password: EditBox,
    birth: EditBox,
    ident: EditBox,
    /// The password's characters are shown rather than starred.
    shown: bool,
    /// "Rester connecté" is on.
    remember: bool,
    busy: bool,
    feedback: String,
    good: bool,
    worker: Option<Receiver<Reply>>,
    /// The worker signed a session in: the title screen must leave this page.
    entered: bool,
}

impl Gate {
    /// The gate on this game folder, on the create-account page.
    pub fn open(saves: &Path) -> Gate {
        let dir = game_dir(saves);
        let mut pseudo = EditBox::new(0.0, 0.0, 100.0, 18.0);
        pseudo.edit.max_length = 16;
        let mut email = EditBox::new(0.0, 0.0, 100.0, 18.0);
        email.edit.max_length = 96;
        let mut password = EditBox::new(0.0, 0.0, 100.0, 18.0);
        password.edit.max_length = 64;
        let mut birth = EditBox::new(0.0, 0.0, 100.0, 18.0);
        birth.edit.max_length = 10;
        let mut ident = EditBox::new(0.0, 0.0, 100.0, 18.0);
        ident.edit.max_length = 96;
        let mut gate = Gate {
            dir,
            kind: Kind::SignUp,
            focus: Focus::None,
            pseudo,
            email,
            password,
            birth,
            ident,
            shown: false,
            remember: true,
            busy: false,
            entered: false,
            feedback: String::new(),
            good: true,
            worker: None,
        };
        gate.focus = gate.first();
        gate
    }

    fn first(&self) -> Focus {
        match self.kind {
            Kind::SignUp => Focus::Pseudo,
            Kind::SignIn => Focus::Ident,
        }
    }

    fn box_of(&mut self, focus: Focus) -> Option<&mut EditBox> {
        match focus {
            Focus::Pseudo => Some(&mut self.pseudo),
            Focus::Email => Some(&mut self.email),
            Focus::Password => Some(&mut self.password),
            Focus::Birth => Some(&mut self.birth),
            Focus::Ident => Some(&mut self.ident),
            Focus::None | Focus::Primary => None,
        }
    }

    /// Whether a box has the focus, so the title screen keeps the keyboard for it.
    pub fn has_focus(&self) -> bool {
        self.box_of_focus()
    }

    fn box_of_focus(&self) -> bool {
        matches!(
            self.focus,
            Focus::Pseudo | Focus::Email | Focus::Password | Focus::Birth | Focus::Ident
        )
    }

    pub fn focused_rect(&self, (w, h): (f32, f32)) -> Option<[f32; 4]> {
        if !self.box_of_focus() {
            return None;
        }
        let l = layout(w, h, self.kind);
        let i = self.index();
        l.rows.get(i).copied()
    }

    /// Where the focused box sits in the row list.
    fn index(&self) -> usize {
        match self.focus {
            Focus::Pseudo => 0,
            Focus::Email => 1,
            Focus::Password => match self.kind {
                Kind::SignUp => 2,
                Kind::SignIn => 1,
            },
            Focus::Birth => 3,
            Focus::Ident => 0,
            Focus::None | Focus::Primary => 0,
        }
    }

    /// Enter: the primary button.
    pub fn key(&mut self, key: winit::keyboard::KeyCode) -> Ask {
        use winit::keyboard::KeyCode;
        match key {
            KeyCode::Enter | KeyCode::NumpadEnter => {
                self.submit();
                Ask::None
            }
            KeyCode::Tab => {
                self.advance(false);
                Ask::None
            }
            _ => Ask::None,
        }
    }

    /// Tab through the boxes, then the primary button.
    fn advance(&mut self, reverse: bool) {
        let order: &[Focus] = match self.kind {
            Kind::SignUp => &[
                Focus::Pseudo,
                Focus::Email,
                Focus::Password,
                Focus::Birth,
                Focus::Primary,
            ],
            Kind::SignIn => &[Focus::Ident, Focus::Password, Focus::Primary],
        };
        let at = order.iter().position(|f| *f == self.focus).unwrap_or(0);
        let next = if reverse {
            (at + order.len() - 1) % order.len()
        } else {
            (at + 1) % order.len()
        };
        self.focus = order[next];
    }

    pub fn type_text(&mut self, text: &str) {
        if let Some(field) = self.box_of(self.focus) {
            field.insert_text(text);
        }
    }

    pub fn backspace(&mut self) {
        if let Some(field) = self.box_of(self.focus) {
            field.delete_chars(-1);
        }
    }

    pub fn delete(&mut self) {
        if let Some(field) = self.box_of(self.focus) {
            field.delete_chars(1);
        }
    }

    /// EditBox.keyPressed: moving and deleting in the focused box.
    pub fn field_key(&mut self, key: winit::keyboard::KeyCode, ctrl: bool, shift: bool) -> bool {
        let Some(field) = self.box_of(self.focus) else {
            return false;
        };
        field.key(key, ctrl, shift)
    }

    pub fn shortcut(
        &mut self,
        shortcut: crate::clipboard::EditShortcut,
        board: &mut dyn crate::clipboard::Clipboard,
    ) {
        if let Some(field) = self.box_of(self.focus) {
            field.shortcut(shortcut, board);
        }
    }

    /// A left press: a box takes the focus, the primary pill signs in, the link swaps pages.
    pub fn click(&mut self, x: f32, y: f32, (w, h): (f32, f32)) -> Ask {
        let l = layout(w, h, self.kind);
        if inside((x, y), l.primary) {
            self.submit();
            return Ask::None;
        }
        if inside((x, y), l.link) {
            self.kind = match self.kind {
                Kind::SignUp => Kind::SignIn,
                Kind::SignIn => Kind::SignUp,
            };
            self.feedback.clear();
            self.focus = self.first();
            return Ask::None;
        }
        if let Some(eye) = l.eye
            && inside((x, y), eye)
        {
            self.shown = !self.shown;
            self.focus = Focus::Password;
            return Ask::None;
        }
        if let Some(remember) = l.remember
            && inside((x, y), remember)
        {
            self.remember = !self.remember;
            return Ask::None;
        }
        for (i, rect) in l.rows.iter().enumerate() {
            if inside((x, y), *rect) {
                self.focus = match (self.kind, i) {
                    (Kind::SignUp, 0) => Focus::Pseudo,
                    (Kind::SignUp, 1) => Focus::Email,
                    (Kind::SignUp, 2) | (Kind::SignIn, 1) => Focus::Password,
                    (Kind::SignUp, _) => Focus::Birth,
                    (Kind::SignIn, _) => Focus::Ident,
                };
                return Ask::None;
            }
        }
        self.focus = Focus::None;
        Ask::None
    }

    /// Sign in, or create the account the fields hold.
    fn submit(&mut self) {
        if self.busy {
            return;
        }
        let (user, password, email) = match self.kind {
            Kind::SignUp => (
                self.pseudo.edit.value.trim().to_owned(),
                self.password.edit.value.clone(),
                self.email.edit.value.trim().to_owned(),
            ),
            Kind::SignIn => (
                self.ident.edit.value.trim().to_owned(),
                self.password.edit.value.clone(),
                String::new(),
            ),
        };
        let missing = user.is_empty()
            || password.is_empty()
            || (self.kind == Kind::SignUp && email.is_empty());
        if missing {
            self.good = false;
            self.feedback = "Remplis tous les champs.".to_owned();
            return;
        }
        self.busy = true;
        self.good = true;
        self.feedback = match self.kind {
            Kind::SignUp => "Création du compte…".to_owned(),
            Kind::SignIn => "Connexion…".to_owned(),
        };
        let dir = self.dir.clone();
        let signup = self.kind == Kind::SignUp;
        let (tx, rx) = channel();
        std::thread::Builder::new()
            .name("horizon-gate".to_owned())
            .spawn(move || {
                let answer = match Config::load(&dir) {
                    Ok(config) => {
                        let account = Account::new(config);
                        let result = if signup {
                            account.sign_up(&email, &user, &password, "")
                        } else {
                            account.sign_in(&user, &password)
                        };
                        match result {
                            Ok(session) => {
                                let _ = session.save(&dir);
                                // The "play without an account" marker would hide this account's
                                // gate for good; signing in settles it.
                                let _ = std::fs::remove_file(dir.join(SKIP_FILE));
                                // The key friends look a pseudo up by: the profile this folder
                                // plays with, published to the account server.
                                if let Ok(profile) = crate::social_hub::Profile::load_or_create(&dir) {
                                    let key = crate::social_hub::hex_key(&profile.public_key());
                                    let _ = account.update_public_key(
                                        &session.access_token,
                                        &session.user_id,
                                        &key,
                                    );
                                }
                                Ok(user.clone())
                            }
                            Err(e) => Err(format!("{e}")),
                        }
                    }
                    Err(e) => Err(format!("{e}")),
                };
                let _ = tx.send(Reply::Auth(answer));
            })
            .ok();
        self.worker = Some(rx);
    }

    /// Take the worker's answer: a saved session lets the title screen through.
    fn poll(&mut self) -> bool {
        let Some(rx) = &self.worker else {
            return false;
        };
        match rx.try_recv() {
            Ok(Reply::Auth(Ok(user))) => {
                self.busy = false;
                self.worker = None;
                self.good = true;
                self.entered = true;
                // The account keeps its address private, and the session never carries it: the
                // gate keeps what it was typed, and the date of birth beside it, for the profile.
                crate::social_hub::save_email(&self.email.edit.value);
                crate::social_hub::save_birth(&self.birth.edit.value);
                self.feedback = format!("Bienvenue {user} !");
                true
            }
            Ok(Reply::Auth(Err(e))) => {
                self.busy = false;
                self.worker = None;
                self.good = false;
                self.feedback = e;
                false
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => false,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.busy = false;
                self.worker = None;
                false
            }
        }
    }

    /// Whether an account just signed in, taking the news: the title screen leaves the page and
    /// the hub reads the session it wrote.
    pub fn take_entered(&mut self) -> bool {
        self.poll();
        std::mem::take(&mut self.entered)
    }

    /// The whole page, drawn as the mockups: a halo, the header, then the card.
    pub fn draw(&mut self, atlas: &HudAtlas, batch: &mut HudBatch, cursor: (f32, f32), w: f32, h: f32) {
        let _entered = self.poll();
        design::page(batch, atlas, [w, h]);
        let l = layout(w, h, self.kind);
        // The halo behind the card, as the mockups' blurred violet disc.
        batch.fill_disc(
            atlas,
            [w / 2.0, h * 0.32],
            (w * 0.35).min(h * 0.6),
            tone(0x6d5cd8, 22),
        );
        // The header: the icon tile, the title, the subtitle.
        design::rounded(batch, atlas, l.icon, 9.0, tone(0x160b2b, 255));
        design::rounded(batch, atlas, l.icon, 9.0, tone(0x9a86ff, 70));
        crate::icon::draw(
            batch,
            atlas,
            match self.kind {
                Kind::SignUp => "user-plus",
                Kind::SignIn => "user",
            },
            [
                l.icon[0] + (l.icon[2] - 12.0) / 2.0,
                l.icon[1] + (l.icon[3] - 12.0) / 2.0,
                12.0,
                12.0,
            ],
            tone(0x9a86ff, 255),
        );
        let title = match self.kind {
            Kind::SignUp => tr("horizon.gate.title_signup", "Créer un compte"),
            Kind::SignIn => tr("horizon.gate.title_signin", "Connexion"),
        };
        let tw = design::text_big_width(atlas, &title, 2.0);
        design::text_big(
            batch,
            atlas,
            &title,
            ((w - tw) / 2.0).floor(),
            l.title_y,
            2.0,
            tone(design::INK, 255),
            false,
        );
        let sub = match self.kind {
            Kind::SignUp => tr(
                "horizon.gate.sub_signup",
                "Rejoins tes amis et personnalise ton profil de jeu",
            ),
            Kind::SignIn => tr(
                "horizon.gate.sub_signin",
                "Accède à ton compte, tes amis et tes serveurs",
            ),
        };
        let sw = HudBatch::text_width(atlas, &sub);
        batch.text(
            atlas,
            &sub,
            ((w - sw) / 2.0).floor(),
            l.sub_y,
            design::muted(),
            false,
        );

        // The card, and its fields.
        design::glass(batch, atlas, l.card, 12.0);
        for (i, rect) in l.rows.iter().enumerate() {
            let label = match (self.kind, i) {
                (Kind::SignUp, 0) => tr("horizon.gate.pseudo", "Pseudo en jeu"),
                (Kind::SignUp, 1) => tr("horizon.gate.email", "Adresse e-mail"),
                (Kind::SignUp, 2) | (Kind::SignIn, 1) => {
                    tr("horizon.gate.password", "Mot de passe")
                }
                (Kind::SignUp, _) => tr("horizon.gate.birth", "Date de naissance"),
                (Kind::SignIn, _) => tr("horizon.gate.ident", "E-mail ou pseudo"),
            };
            let icon = match (self.kind, i) {
                (Kind::SignUp, 0) => "at",
                (Kind::SignUp, 1) => "mail",
                (Kind::SignUp, 2) | (Kind::SignIn, 1) => "lock",
                (Kind::SignUp, _) => "calendar",
                (Kind::SignIn, _) => "user",
            };
            let focus = match (self.kind, i) {
                (Kind::SignUp, 0) => Focus::Pseudo,
                (Kind::SignUp, 1) => Focus::Email,
                (Kind::SignUp, 2) | (Kind::SignIn, 1) => Focus::Password,
                (Kind::SignUp, _) => Focus::Birth,
                (Kind::SignIn, _) => Focus::Ident,
            };
            self.draw_row(atlas, batch, *rect, &label, icon, focus);
        }

        // The strength meter, under the password of a new account.
        if let Some(bars) = l.bars {
            let value = &self.password.edit.value;
            let (score, label, rgb) = strength(value);
            for i in 0..3u32 {
                let r = [bars[0] + i as f32 * 20.0, bars[1], 18.0, 3.0];
                design::rounded(
                    batch,
                    atlas,
                    r,
                    1.5,
                    if i < score {
                        tone(rgb, 230)
                    } else {
                        tone(0xffffff, 26)
                    },
                );
            }
            batch.text(
                atlas,
                label,
                bars[0] + 66.0,
                bars[1] - 2.0,
                tone(rgb, 210),
                false,
            );
        }

        // "Rester connecté", then the primary pill and the link to the other page.
        if let Some(remember) = l.remember {
            let box_ = [remember[0], remember[1], 9.0, 9.0];
            design::rounded(
                batch,
                atlas,
                box_,
                2.5,
                if self.remember {
                    tone(0x6d5cd8, 255)
                } else {
                    tone(0x090412, 255)
                },
            );
            design::rounded(
                batch,
                atlas,
                box_,
                2.5,
                tone(0x9a86ff, if self.remember { 220 } else { 70 }),
            );
            if self.remember {
                crate::icon::draw(
                    batch,
                    atlas,
                    "check",
                    [box_[0] + 1.0, box_[1] + 1.0, 7.0, 7.0],
                    tone(0xffffff, 245),
                );
            }
            batch.text(
                atlas,
                &tr("horizon.gate.remember", "Rester connecté"),
                remember[0] + 14.0,
                remember[1] + 1.0,
                design::muted(),
                false,
            );
        }
        let primary = match self.kind {
            Kind::SignUp => tr("horizon.gate.create", "Créer mon compte"),
            Kind::SignIn => tr("horizon.gate.connect", "Se connecter"),
        };
        design::pill(
            batch,
            atlas,
            l.primary,
            &primary,
            Some("user-plus"),
            design::Tone::Primary,
            inside(cursor, l.primary),
            !self.busy,
        );
        // A hairline between the action and the two ways out, so the card reads in three parts.
        design::rounded(
            batch,
            atlas,
            [l.card[0] + 14.0, l.link[1] - 7.0, l.card[2] - 28.0, 1.0],
            0.5,
            tone(0xffffff, 16),
        );
        let swap = match self.kind {
            Kind::SignUp => tr("horizon.gate.have_account", "Déjà un compte ? Se connecter"),
            Kind::SignIn => tr("horizon.gate.no_account", "Pas encore de compte ? Créer un compte"),
        };
        let lw = HudBatch::text_width(atlas, &swap);
        batch.text(
            atlas,
            &swap,
            l.link[0] + (l.link[2] - lw) / 2.0,
            l.link[1] + 2.0,
            tone(if inside(cursor, l.link) { 0xffffff } else { 0x9a86ff }, 200),
            false,
        );
        let skip = tr("horizon.gate.skip", "Continuer sans compte");
        let kw = HudBatch::text_width(atlas, &skip);
        batch.text(
            atlas,
            &skip,
            l.skip[0] + (l.skip[2] - kw) / 2.0,
            l.skip[1],
            tone(
                if inside(cursor, l.skip) { 0xffffff } else { 0x6f6a85 },
                210,
            ),
            false,
        );
        if !self.feedback.is_empty() {
            let ink = if self.good {
                tone(SUCCESS, 235)
            } else {
                tone(DANGER, 235)
            };
            let fw = HudBatch::text_width(atlas, &self.feedback);
            batch.text(
                atlas,
                &self.feedback,
                l.primary[0] + (l.primary[2] - fw) / 2.0,
                l.primary[1] + l.primary[3] + 6.0,
                ink,
                false,
            );
        }
        let _ = _entered;
    }

    /// One captioned box of the card: the caption, the well, the icon, the value or its hint.
    fn draw_row(
        &mut self,
        atlas: &HudAtlas,
        batch: &mut HudBatch,
        rect: [f32; 4],
        label: &str,
        icon: &str,
        focus: Focus,
    ) {
        design::caption(batch, atlas, &label.to_uppercase(), rect[0] + 1.0, rect[1] - 11.0);
        let focused = self.focus == focus;
        design::field(batch, atlas, rect, focused);
        crate::icon::draw(
            batch,
            atlas,
            icon,
            [rect[0] + 7.0, rect[1] + (rect[3] - 10.0) / 2.0, 10.0, 10.0],
            tone(0x9a86ff, if focused { 235 } else { 140 }),
        );
        let shown_value = move |value: &str, secret: bool| -> String {
            if secret {
                value.chars().map(|_| '•').collect()
            } else {
                value.to_owned()
            }
        };
        let secret = focus == Focus::Password && !self.shown;
        let (value, hint) = match focus {
            Focus::Pseudo => (self.pseudo.edit.value.clone(), "Ex: ShadowPlayer"),
            Focus::Email => (self.email.edit.value.clone(), "joueur@exemple.fr"),
            Focus::Password => (
                shown_value(&self.password.edit.value, secret),
                "••••••••",
            ),
            Focus::Birth => (self.birth.edit.value.clone(), "JJ/MM/AAAA"),
            Focus::Ident => (
                self.ident.edit.value.clone(),
                "Pseudo ou e-mail",
            ),
            Focus::None | Focus::Primary => (String::new(), ""),
        };
        if value.is_empty() {
            batch.text(
                atlas,
                hint,
                rect[0] + 21.0,
                rect[1] + (rect[3] - 8.0) / 2.0,
                tone(0x8b8f9c, 150),
                false,
            );
        } else {
            let room = rect[2] - 34.0;
            let shown = fit(atlas, &value, room);
            let x = rect[0] + 21.0;
            batch.text(
                atlas,
                &shown,
                x,
                rect[1] + (rect[3] - 8.0) / 2.0,
                design::ink(),
                false,
            );
        }
        if focus == Focus::Password {
            let eye = [
                rect[0] + rect[2] - 16.0,
                rect[1] + (rect[3] - 10.0) / 2.0,
                10.0,
                10.0,
            ];
            crate::icon::draw(
                batch,
                atlas,
                if self.shown { "eye" } else { "eye_off" },
                eye,
                tone(0x9a86ff, 170),
            );
        }
    }
}

/// The page's geometry: the header above a card, both centred on the screen.
struct Lay {
    card: [f32; 4],
    icon: [f32; 4],
    title_y: f32,
    sub_y: f32,
    rows: Vec<[f32; 4]>,
    bars: Option<[f32; 4]>,
    remember: Option<[f32; 4]>,
    primary: [f32; 4],
    link: [f32; 4],
    eye: Option<[f32; 4]>,
    /// "Continuer sans compte", under the card, so a player is never locked out.
    skip: [f32; 4],
}

/// The card's inside height, from the rhythm it is drawn with.
fn inner_height(kind: Kind, (pad, pair_gap, block_gap, field_h, caption): (f32, f32, f32, f32, f32)) -> f32 {
    let fields = match kind {
        Kind::SignUp => 4.0,
        Kind::SignIn => 2.0,
    };
    let mut inner = pad;
    inner += fields * (caption + 3.0 + field_h) + (fields - 1.0) * pair_gap;
    if kind == Kind::SignUp {
        inner += 6.0 + 5.0; // the strength meter, under the password
    } else {
        inner += block_gap + 11.0; // "Rester connecté"
    }
    inner += block_gap + 21.0; // the primary button
    inner += block_gap + 1.0 + block_gap; // room for the answer, then the rule
    inner += 12.0 + 4.0 + 10.0 + pad // the link to the other page, then "skip"
    ;
    inner
}

/// The header's height: the icon tile, the title, the subtitle and the air between them.
fn header_height() -> f32 {
    20.0 + 7.0 + 15.0 + 4.0 + 9.0 + 13.0
}

fn layout(w: f32, h: f32, kind: Kind) -> Lay {
    let card_w = (w - 40.0).min(248.0).floor();
    let card_x = ((w - card_w) / 2.0).floor();
    let fields = match kind {
        Kind::SignUp => 4,
        Kind::SignIn => 2,
    } as f32;
    // The rhythm: a caption over its well, air between the pairs, and a real gap before the
    // action and before the links. A short screen (GUI scale 2 on a 720p window leaves ~330
    // pixels) takes the tighter numbers rather than overlapping anything.
    // The generous rhythm first; a window too short for it takes the tight one, so nothing ever
    // overlaps along the way.
    let mut metres = if kind == Kind::SignUp {
        (12.0, 8.0, 10.0, 19.0, 8.0)
    } else {
        (14.0, 12.0, 13.0, 21.0, 8.0)
    };
    if inner_height(kind, metres) + header_height() > h - 8.0 {
        metres = if kind == Kind::SignUp {
            (8.0, 5.0, 7.0, 17.0, 7.0)
        } else {
            (10.0, 7.0, 8.0, 18.0, 7.0)
        };
    }
    let (pad, pair_gap, block_gap, field_h, caption) = metres;
    let inner = inner_height(kind, (pad, pair_gap, block_gap, field_h, caption));
    // The header above the card: the tile, the title, the subtitle, and air.
    let header = header_height();
    let total = inner + header;
    let top = ((h - total) / 2.0).floor().max(3.0);
    let icon = [((w - 20.0) / 2.0).floor(), top, 20.0, 20.0];
    let title_y = top + 27.0;
    let sub_y = top + 46.0;
    let card = [card_x, top + header, card_w, inner];
    let mut y = card[1] + pad;
    let mut rows = Vec::new();
    for _ in 0..fields as usize {
        rows.push([card[0] + pad, y + caption + 3.0, card_w - pad * 2.0, field_h]);
        y += caption + 3.0 + field_h + pair_gap;
    }
    y -= pair_gap;
    let bars = (kind == Kind::SignUp).then(|| [card[0] + pad + 1.0, y + 7.0, 0.0, 0.0]);
    let remember = (kind == Kind::SignIn).then(|| [card[0] + pad + 1.0, y + block_gap, 0.0, 0.0]);
    y += if kind == Kind::SignUp {
        6.0 + 5.0
    } else {
        block_gap + 11.0
    };
    y += block_gap;
    let primary = [card[0] + pad, y, card_w - pad * 2.0, 21.0];
    let link = [card[0] + pad, primary[1] + 21.0 + block_gap + 1.0 + 4.0, card_w - pad * 2.0, 10.0];
    let skip = [card[0], link[1] + 16.0, card_w, 10.0];
    Lay {
        card,
        icon,
        title_y,
        sub_y,
        eye: None,
        skip,
        rows,
        bars,
        remember,
        primary,
        link,
    }
}

/// How strong a password is: the lit bars, the word, and its colour.
fn strength(value: &str) -> (u32, &'static str, u32) {
    if value.is_empty() {
        return (0, "Faible", 0x8b8f9c);
    }
    let digits = value.chars().any(|c| c.is_ascii_digit());
    let upper = value.chars().any(|c| c.is_ascii_uppercase());
    let symbol = value.chars().any(|c| !c.is_ascii_alphanumeric());
    let mut score = 0;
    if value.chars().count() >= 6 {
        score += 1;
    }
    if value.chars().count() >= 10 && digits {
        score += 1;
    }
    if symbol && upper {
        score += 1;
    }
    match score {
        0 | 1 => (1, "Faible", DANGER),
        2 => (2, "Moyen", 0xffb84d),
        _ => (3, "Fort", SUCCESS),
    }
}

fn inside(p: (f32, f32), r: [f32; 4]) -> bool {
    p.0 >= r[0] && p.0 < r[0] + r[2] && p.1 >= r[1] && p.1 < r[1] + r[3]
}

fn tr(key: &str, fallback: &str) -> String {
    crate::lang::get_or(key, fallback)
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
