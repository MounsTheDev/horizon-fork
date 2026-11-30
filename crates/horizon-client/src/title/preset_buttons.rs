use super::*;

/// Whether button `id` is the one main action of the screen, drawn on the accent face: Play on
/// the title, Choose World on the world list, Create on the new-world form, Save on the edit form.
pub(super) fn is_primary(mode: &Mode, id: u8) -> bool {
    match mode {
        Mode::Main => id == 1,
        Mode::Select { .. } => id == 10,
        Mode::Create { .. } => id == 21,
        Mode::Edit { .. } => id == 35,
        _ => false,
    }
}

/// The main menu's card: the mockup's four rows, the row of two of Options and Quit, then the
/// player's strip at the card's foot — the way into the profile.
pub(super) struct MenuColumn {
    /// The card, `[x, y, w, h]`.
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// The first button's top, its height and the pitch between buttons.
    pub top: f32,
    pub bh: f32,
    pub row: f32,
    /// The two half-width buttons under the four rows.
    pub bottom: [f32; 4],
    /// The rule above the player's strip, and the strip itself.
    pub rule_y: f32,
    pub player: [f32; 4],
}

/// The classic logo's bottom edge: the card never climbs into it.
pub(super) const LOGO_BOTTOM: f32 = 68.0;
const FOOTER_TOP: f32 = 22.0;
/// The card's padding around its rows.
const CARD_PAD: f32 = 8.0;
/// The card's full-width rows above Options and Quit: Play, Marketplace, Friends.
const ROWS: f32 = 3.0;
/// The player's strip at the card's foot.
const STRIP_H: f32 = 32.0;

/// Where the main menu's buttons sit: one card under the vanilla logo, centred in the band between
/// the logo and the footer, its rows shrinking to fit a short window and its whole height used.
pub(super) fn menu_column(w: f32, h: f32) -> MenuColumn {
    let (w, h) = (w.ceil(), h.ceil());
    let bw = (w - 48.0).clamp(196.0, 300.0);
    // Three rows, the two-button row, the rule and the player's strip.
    let gap = 6.0;
    let bottom_h = 22.0;
    let card_h = |bh: f32| {
        CARD_PAD * 2.0 + bh * ROWS + gap * (ROWS + 1.0) + bottom_h + 10.0 + 1.0 + 8.0 + STRIP_H
    };
    let band_top = LOGO_BOTTOM + 8.0;
    let band_bottom = h - FOOTER_TOP - 10.0;
    let band = band_bottom - band_top;
    let mut bh: f32 = 26.0;
    if card_h(bh) > band {
        bh = (bh - (card_h(bh) - band) / ROWS).clamp(15.0, 26.0);
    }
    let ch = card_h(bh);
    let y = band_top + ((band - ch) / 2.0).max(0.0);
    let card = crate::ui_layout::rect("title.card", [((w - bw) / 2.0).floor(), y, bw, ch]);
    let half = ((card[2] - CARD_PAD * 2.0 - gap) / 2.0).floor();
    let bottom = crate::ui_layout::rect(
        "title.card.bottom",
        [
            card[0] + CARD_PAD,
            card[1] + CARD_PAD + bh * ROWS + gap * (ROWS + 1.0),
            half,
            bottom_h,
        ],
    );
    let rule_y = bottom[1] + bottom_h + 10.0;
    let player = crate::ui_layout::rect(
        "title.player_strip",
        [
            card[0] + CARD_PAD,
            rule_y + 9.0,
            card[2] - CARD_PAD * 2.0,
            STRIP_H - 8.0,
        ],
    );
    MenuColumn {
        x: card[0],
        y: card[1],
        w: card[2],
        h: card[3],
        top: card[1] + CARD_PAD,
        bh,
        row: bh + gap,
        bottom,
        rule_y,
        player,
    }
}

impl Title {
    pub(super) fn buttons(&self, w: f32, h: f32) -> Vec<Button> {
        // The game rules draw and press their own.
        if self.rules.borrow().is_some() {
            return Vec::new();
        }
        let (w, h) = (w.ceil(), h.ceil());
        let b = |x: f32, y: f32, w: f32, label: &str, enabled: bool, id: u8| Button {
            x,
            y,
            w,
            h: 20.0,
            label: label.into(),
            enabled,
            id,
            icon: None,
            trailing: None,
            action: None,
        };
        match &self.mode {
            // The gate, the Play page and the Marketplace draw and take their own presses: no
            // vanilla widget.
            Mode::Gate | Mode::Marketplace | Mode::Play => Vec::new(),
            Mode::QuitConfirm => {
                let card = crate::title::quit_card(w, h);
                let half = ((card[2] - 34.0) / 2.0).floor();
                let row_y = card[1] + card[3] - 36.0;
                vec![
                    b(
                        card[0] + 12.0,
                        row_y,
                        half,
                        &lang::get_or("gui.cancel", "Annuler"),
                        true,
                        80,
                    )
                    .does(crate::widgets::Action::Back),
                    Button {
                        x: card[0] + 22.0 + half,
                        y: row_y,
                        w: half,
                        h: 22.0,
                        label: lang::get_or("menu.quit", "Quitter"),
                        enabled: true,
                        id: 81,
                        icon: None,
                        trailing: None,
                        action: None,
                    }
                    .does(crate::widgets::Action::Exit),
                ]
            }
            Mode::Main => {
                // The shell: the rail of sections on the left, the page they open on the right.
                let shell = super::shell::layout(w, h, super::shell::Section::ALL.len());
                let mut buttons = Vec::new();
                for (i, section) in super::shell::Section::ALL.iter().enumerate() {
                    let (key, _icon, id) = section.rows();
                    let rect = shell.items[i];
                    buttons.push(Button {
                        x: rect[0],
                        y: rect[1],
                        w: rect[2],
                        h: rect[3],
                        label: lang::get_or(key, key),
                        enabled: true,
                        id: id as u8,
                        icon: None,
                        trailing: None,
                        action: None,
                    });
                }
                // The page the rail opens: the two ways into a world, side by side.
                let page = shell.page;
                let big_h = 30.0;
                let w1 = ((page[2] - 40.0) * 0.56).floor();
                let w2 = page[2] - 40.0 - w1 - 8.0;
                buttons.push(Button {
                    x: page[0] + 16.0,
                    y: page[1] + 62.0,
                    w: w1,
                    h: big_h,
                    label: lang::get_or("horizon.play.title", "Jouer"),
                    enabled: true,
                    id: 1,
                    icon: None,
                    trailing: None,
                    action: None,
                });
                buttons.push(Button {
                    x: page[0] + 16.0 + w1 + 8.0,
                    y: page[1] + 62.0,
                    w: w2,
                    h: big_h,
                    label: lang::get_or("selectWorld.create", "Créer un monde"),
                    enabled: true,
                    id: 34,
                    icon: None,
                    trailing: None,
                    action: None,
                });
                // The three most recent worlds, under the two ways in: the page is the way
                // back into a world, so it lists them instead of hiding them behind a click.
                let recent = crate::title::list_worlds(&self.saves);
                for (i, world) in recent.iter().take(3).enumerate() {
                    buttons.push(Button {
                        x: page[0] + 16.0,
                        y: page[1] + 112.0 + i as f32 * 32.0,
                        w: page[2] - 32.0,
                        h: 28.0,
                        label: world.name.clone(),
                        enabled: true,
                        id: 40 + i as u8,
                        icon: None,
                        trailing: Some(("chevron-right", 9.0)),
                        action: None,
                    });
                }
                // The way out, at the rail's foot, under the account strip.
                let quit = shell.quit;
                buttons.push(Button {
                    x: quit[0],
                    y: quit[1],
                    w: quit[2],
                    h: quit[3],
                    label: lang::get_or("menu.quit", "Quitter"),
                    enabled: true,
                    id: 2,
                    icon: None,
                    trailing: None,
                    action: None,
                }
                .does(crate::widgets::Action::Exit));
                buttons
            }
            Mode::Select { worlds, selected } => {
                let f = crate::title::solo_page::frame(w, h);
                let world = selected.and_then(|i| worlds.get(i));
                let play = if world.is_some_and(|w| w.corrupted) {
                    lang::get_or("recover_world.button", "Attempt to Recover")
                } else if world.is_some_and(|w| w.file_fixing) {
                    lang::get_or("selectWorld.upgrade_and_play", "Upgrade and Play")
                } else {
                    lang::get_or("horizon.solo.play", "Play the selected world")
                };
                let mut buttons = vec![
                    // The header's chevron is the way back.
                    b(
                        f.back[0],
                        f.back[1],
                        f.back[2],
                        &lang::get_or("gui.back", "Back"),
                        true,
                        12,
                    )
                    .does(crate::widgets::Action::Back),
                    b(
                        f.play[0],
                        f.play[1],
                        f.play[2],
                        &play,
                        world.is_some_and(WorldEntry::can_play),
                        10,
                    ),
                    b(
                        f.create[0],
                        f.create[1],
                        f.create[2],
                        &lang::get_or("selectWorld.create", "Create New World"),
                        true,
                        11,
                    ),
                    b(
                        f.edit[0],
                        f.edit[1],
                        f.edit[2],
                        &lang::get_or("selectWorld.edit", "Edit"),
                        world.is_some_and(WorldEntry::can_edit),
                        13,
                    ),
                    b(
                        f.delete[0],
                        f.delete[1],
                        f.delete[2],
                        &lang::get_or("selectWorld.delete", "Delete"),
                        selected.is_some(),
                        14,
                    ),
                    b(
                        f.recreate[0],
                        f.recreate[1],
                        f.recreate[2],
                        &lang::get_or("selectWorld.recreate", "Re-Create"),
                        world.is_some_and(WorldEntry::can_edit),
                        15,
                    ),
                ];
                for button in &mut buttons {
                    if button.id != 12 {
                        button.h = if button.id >= 13 { 16.0 } else { 20.0 };
                    }
                }
                buttons
            }
            Mode::Create {
                creative, options, ..
            } => create_world::buttons(w, h, *creative, options, self.preset_data.is_some()),
            Mode::CreateFlat { flat, .. } => flat::buttons(w, h, flat),
            Mode::CreateBuffet { buffet, .. } => buffet::buttons(w, h, buffet),
            Mode::CreatePreset { .. } => vec![
                b(
                    w / 2.0 - 155.0,
                    h - 28.0,
                    150.0,
                    &lang::get("gui.done"),
                    true,
                    94,
                )
                .does(crate::widgets::Action::Done),
                b(
                    w / 2.0 + 5.0,
                    h - 28.0,
                    150.0,
                    &lang::get("gui.cancel"),
                    true,
                    95,
                )
                .does(crate::widgets::Action::Back),
            ],
            Mode::Edit {
                world,
                name,
                adopt_regions,
                ..
            } => {
                let x = (w / 2.0).floor() - 100.0;
                let top = edit_top(h);
                let mut buttons = vec![
                    b(
                        x,
                        top + 64.0,
                        200.0,
                        &lang::get_or("selectWorld.edit.resetIcon", "Reset Icon"),
                        self.saves.join(&world.folder).join("icon.png").is_file(),
                        30,
                    ),
                    b(
                        x,
                        top + 89.0,
                        200.0,
                        &lang::get_or("selectWorld.edit.openFolder", "Open World Folder"),
                        true,
                        31,
                    ),
                    b(
                        x,
                        top + 114.0,
                        200.0,
                        &lang::get_or("selectWorld.edit.backup", "Make Backup"),
                        true,
                        32,
                    ),
                    b(
                        x,
                        top + 139.0,
                        200.0,
                        &lang::get_or("selectWorld.edit.backupFolder", "Open Backups Folder"),
                        true,
                        33,
                    ),
                    b(
                        x,
                        top + 164.0,
                        200.0,
                        &lang::get_or("selectWorld.edit.optimize", "Optimize World"),
                        true,
                        34,
                    ),
                    b(
                        x,
                        top + 214.0,
                        98.0,
                        &lang::get_or("selectWorld.edit.save", "Save"),
                        !name.trim().is_empty(),
                        35,
                    ),
                    b(
                        x + 102.0,
                        top + 214.0,
                        98.0,
                        &lang::get_or("gui.cancel", "Cancel"),
                        true,
                        36,
                    )
                    .does(crate::widgets::Action::Cancel),
                ];
                // Horizon's opt-in (arismoko/horizon#2554), in the row vanilla leaves empty above Save.
                if *adopt_regions {
                    buttons.push(b(
                        x,
                        top + 189.0,
                        200.0,
                        &lang::get("horizon.biome_regions.adopt.button"),
                        true,
                        98,
                    ));
                }
                buttons
            }
            Mode::AdoptBiomeRegions { .. } => {
                let y = confirm_top(h, self.message_lines.get())
                    + 41.0
                    + self.message_lines.get() as f32 * 9.0;
                vec![
                    b(
                        (w / 2.0).floor() - 152.0,
                        y,
                        150.0,
                        &lang::get("horizon.biome_regions.adopt.confirm"),
                        true,
                        99,
                    ),
                    b(
                        (w / 2.0).floor() + 2.0,
                        y,
                        150.0,
                        &lang::get_or("gui.cancel", "Cancel"),
                        true,
                        100,
                    )
                    .does(crate::widgets::Action::Back),
                ]
            }
            Mode::Delete { .. } => {
                let y = confirm_top(h, self.message_lines.get())
                    + 41.0
                    + self.message_lines.get() as f32 * 9.0;
                vec![
                    b(
                        (w / 2.0).floor() - 152.0,
                        y,
                        150.0,
                        &lang::get_or("selectWorld.deleteButton", "Delete"),
                        true,
                        37,
                    ),
                    b(
                        (w / 2.0).floor() + 2.0,
                        y,
                        150.0,
                        &lang::get_or("gui.cancel", "Cancel"),
                        true,
                        38,
                    )
                    .does(crate::widgets::Action::Cancel),
                ]
            }
            Mode::LowDiskSpace { .. } => {
                let y = confirm_top(h, self.message_lines.get())
                    + 41.0
                    + self.message_lines.get() as f32 * 9.0;
                vec![
                    b(
                        (w / 2.0).floor() - 152.0,
                        y,
                        150.0,
                        &lang::get_or("gui.continue", "Continue"),
                        true,
                        94,
                    ),
                    b(
                        (w / 2.0).floor() + 2.0,
                        y,
                        150.0,
                        &lang::get_or("gui.back", "Back"),
                        true,
                        95,
                    )
                    .does(crate::widgets::Action::Back),
                ]
            }
            Mode::MissingMods { .. } => {
                let (_, _, narrow) = missing_mods::layout(w, h);
                let button_width = if narrow { (w - 20.0).min(300.0) } else { 150.0 };
                let center = (w - button_width) / 2.0;
                let y = h - if narrow { 76.0 } else { 52.0 };
                vec![
                    // Don't Open is the default: first, and what Escape does.
                    b(
                        center,
                        y + if narrow { 48.0 } else { 24.0 },
                        button_width,
                        &lang::get("horizon.missing_mods.dont_open"),
                        true,
                        101,
                    )
                    .does(crate::widgets::Action::Cancel),
                    b(
                        if narrow {
                            center
                        } else {
                            (w / 2.0).floor() - 152.0
                        },
                        y,
                        button_width,
                        &lang::get("horizon.missing_mods.backup_open"),
                        true,
                        102,
                    ),
                    b(
                        if narrow {
                            center
                        } else {
                            (w / 2.0).floor() + 2.0
                        },
                        y + if narrow { 24.0 } else { 0.0 },
                        button_width,
                        &lang::get("horizon.missing_mods.open"),
                        true,
                        103,
                    ),
                ]
            }
            Mode::MissingBiomeRegions { .. } => {
                let y = confirm_top(h, self.message_lines.get())
                    + 41.0
                    + self.message_lines.get() as f32 * 9.0;
                vec![
                    b(
                        (w / 2.0).floor() - 152.0,
                        y,
                        150.0,
                        &lang::get("horizon.biome_regions.missing.open_vanilla"),
                        true,
                        96,
                    ),
                    b(
                        (w / 2.0).floor() + 2.0,
                        y,
                        150.0,
                        &lang::get("horizon.biome_regions.missing.dont_open"),
                        true,
                        97,
                    )
                    .does(crate::widgets::Action::Back),
                ]
            }
            Mode::Recover { issues, .. } => {
                let y = recover_buttons_top(h, self.message_lines.get());
                // The restore button is active only when level.dat is the broken one
                // and level.dat_old reads.
                vec![
                    b(
                        (w / 2.0).floor() - 60.0,
                        y,
                        120.0,
                        &lang::get_or("recover_world.restore", "Attempt to Restore"),
                        issues[0].is_some() && issues[1].is_none(),
                        90,
                    ),
                    b(
                        (w / 2.0).floor() - 60.0,
                        y + 28.0,
                        120.0,
                        &lang::get_or("gui.back", "Back"),
                        true,
                        91,
                    )
                    .does(crate::widgets::Action::Back),
                ]
            }
            Mode::Recovered { success: true, .. } => {
                let y = confirm_top(h, self.message_lines.get())
                    + 41.0
                    + self.message_lines.get() as f32 * 9.0;
                vec![
                    b(
                        (w / 2.0).floor() - 152.0,
                        y,
                        150.0,
                        &lang::get_or("gui.continue", "Continue"),
                        true,
                        92,
                    ),
                    b(
                        (w / 2.0).floor() + 2.0,
                        y,
                        150.0,
                        &lang::get_or("gui.back", "Back"),
                        true,
                        93,
                    )
                    .does(crate::widgets::Action::Back),
                ]
            }
            Mode::Recovered { success: false, .. } => {
                // AlertScreen.init: the button follows the text, kept inside the screen.
                let y = (90.0 + self.message_lines.get() as f32 * 9.0 + 12.0)
                    .max(h / 6.0 + 96.0)
                    .min(h - 24.0);
                vec![
                    b(
                        (w / 2.0).floor() - 75.0,
                        y,
                        150.0,
                        &lang::get_or("gui.back", "Back"),
                        true,
                        93,
                    )
                    .does(crate::widgets::Action::Back),
                ]
            }
            Mode::Error { alert, .. } => {
                let lines = self.message_lines.get();
                let y = if alert.is_some() {
                    // AlertScreen.init: the button follows the text, kept inside the screen.
                    (90.0 + lines as f32 * 9.0 + 12.0)
                        .max(h / 6.0 + 96.0)
                        .min(h - 24.0)
                } else {
                    confirm_top(h, lines) + 41.0 + lines as f32 * 9.0
                };
                vec![
                    b(
                        (w / 2.0).floor() - 75.0,
                        y,
                        150.0,
                        &lang::get_or("gui.back", "Back"),
                        true,
                        39,
                    )
                    .does(crate::widgets::Action::Back),
                ]
            }
            Mode::BackupBeforeUpgrade { .. } => {
                // BackupConfirmScreen.init: the buttons sit under the text at fixed offsets.
                let y = 109.0 + self.message_lines.get() as f32 * 9.0;
                vec![
                    b(
                        (w / 2.0).floor() - 155.0,
                        y,
                        150.0,
                        &lang::get_or(
                            "selectWorld.backupJoinConfirmButton",
                            "Create Backup and Load",
                        ),
                        true,
                        40,
                    ),
                    b(
                        (w / 2.0).floor() + 5.0,
                        y,
                        150.0,
                        &lang::get_or("selectWorld.backupJoinSkipButton", "I Know What I'm Doing!"),
                        true,
                        41,
                    ),
                    b(
                        (w / 2.0).floor() - 75.0,
                        y + 24.0,
                        150.0,
                        &lang::get_or("gui.cancel", "Cancel"),
                        true,
                        42,
                    )
                    .does(crate::widgets::Action::Cancel),
                ]
            }
            Mode::OptimizeConfirm { .. } => {
                // BackupConfirmScreen.init with the Erase Cached Data box: the buttons sit
                // under the text at fixed offsets.
                let y = 100.0 + (self.message_lines.get() as f32 + 1.0) * 9.0;
                vec![
                    b(
                        (w / 2.0).floor() - 155.0,
                        y,
                        150.0,
                        &lang::get_or(
                            "optimizeWorld.confirm.proceed",
                            "Create Backup and Optimize",
                        ),
                        true,
                        43,
                    ),
                    b(
                        (w / 2.0).floor() + 5.0,
                        y,
                        150.0,
                        &lang::get_or("selectWorld.backupJoinSkipButton", "I Know What I'm Doing!"),
                        true,
                        44,
                    ),
                    b(
                        (w / 2.0).floor() - 75.0,
                        y + 24.0,
                        150.0,
                        &lang::get_or("gui.cancel", "Cancel"),
                        true,
                        45,
                    )
                    .does(crate::widgets::Action::Cancel),
                ]
            }
            // No `does`: Escape is inert here on purpose, so B is too. A on the button stops it.
            Mode::Optimize { .. } => vec![b(
                (w / 2.0).floor() - 100.0,
                (h / 4.0).floor() + 150.0,
                200.0,
                &lang::get_or("gui.cancel", "Cancel"),
                true,
                46,
            )],
            Mode::MultiplayerWarning { .. } => {
                let lines = self.message_lines.get();
                let y = warning_top(h, lines) + 82.0 + lines as f32 * 9.0;
                vec![
                    b(
                        (w / 2.0).floor() - 154.0,
                        y,
                        150.0,
                        &lang::get_or("gui.proceed", "Proceed"),
                        true,
                        70,
                    ),
                    b(
                        (w / 2.0).floor() + 4.0,
                        y,
                        150.0,
                        &lang::get_or("gui.back", "Back"),
                        true,
                        71,
                    )
                    .does(crate::widgets::Action::Back),
                ]
            }
            Mode::Onboarding(_) => self.onboarding_buttons(w, h),
            Mode::BanNotice(_) => {
                // ConfirmLinkScreen.addButtons: Open in Browser, Copy to Clipboard, then the
                // notice's Acknowledge, 100 wide each.
                let labels = [
                    lang::get_or("chat.link.open", "Open in Browser"),
                    lang::get_or("chat.copy", "Copy to Clipboard"),
                    lang::get_or("gui.acknowledge", "Acknowledge"),
                ];
                let positions = self.ban_buttons.get();
                (0..3)
                    .map(|i| {
                        b(
                            positions[i].0,
                            positions[i].1,
                            100.0,
                            &labels[i],
                            true,
                            120 + i as u8,
                        )
                    })
                    .collect()
            }
            Mode::Backup { .. } => Vec::new(),
            // The social hub draws and presses its own controls.
            Mode::Social => Vec::new(),
            Mode::Multiplayer(screen) => screen
                .buttons(w, h)
                .into_iter()
                .map(|(x, y, bw, label, enabled, id)| {
                    let mut button = b(x, y, bw, &label, enabled, id);
                    button.action = crate::multiplayer::button_action(id);
                    button
                })
                .collect(),
            Mode::Realms(screen) => screen
                .buttons(w, h)
                .into_iter()
                .map(|(x, y, bw, label, enabled, id, icon)| {
                    let mut btn = b(x, y, bw, &label, enabled, id);
                    btn.icon = icon;
                    btn
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The logo above the main menu's card, at the logical sizes a window can have.
    fn logo(w: f32) -> [f32; 4] {
        [(w / 2.0) - 128.0, 16.0, 256.0, 51.0]
    }

    fn overlaps(a: [f32; 4], b: [f32; 4]) -> bool {
        a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
    }

    /// The card sits under the logo, above the footer rule, and its rows, its two half buttons and
    /// the player's strip all stay inside it.
    #[test]
    fn the_main_menu_card_keeps_its_gaps() {
        for (w, h) in [
            (677.0, 308.0),
            (640.0, 360.0),
            (854.0, 480.0),
            (960.0, 540.0),
            (480.0, 270.0),
            (400.0, 300.0),
            (1920.0, 1080.0),
        ] {
            let col = menu_column(w, h);
            let card = [col.x, col.y, col.w, col.h];
            assert!(
                card[1] >= LOGO_BOTTOM + 6.0,
                "{w}x{h}: card top {} reaches the logo bottom {LOGO_BOTTOM}",
                card[1]
            );
            assert!(
                card[1] + card[3] <= h - 22.0 - 4.0,
                "{w}x{h}: card bottom {} runs into the footer rule {}",
                card[1] + card[3],
                h - 22.0
            );
            assert!(
                !overlaps(card, logo(w)),
                "{w}x{h}: the card runs over the logo"
            );
            assert!(
                col.player[1] + col.player[3] <= card[1] + card[3],
                "{w}x{h}: the player's strip leaves the card"
            );
            assert!(
                col.rule_y > col.bottom[1] + col.bottom[3],
                "{w}x{h}: the rule sits on the half buttons"
            );
            assert!(col.bh >= 12.0, "{w}x{h}: row height {} below legibility", col.bh);
            // The rows never leave the card they sit in.
            let last = col.top + 6.0 * col.row + col.bh;
            assert!(
                last <= card[1] + card[3],
                "{w}x{h}: the last button ({last}) leaves the card"
            );
        }
    }
}
