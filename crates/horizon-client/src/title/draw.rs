use super::*;

/// `text`, cut to `room` pixels with a trailing ellipsis.
fn fit_text(atlas: &HudAtlas, text: &str, room: f32) -> String {
    if HudBatch::text_width(atlas, text) <= room || room <= 8.0 {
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

/// The rule above the footer's line of text.
const FOOTER_RULE: f32 = 22.0;

impl Title {
    pub fn draw(
        &self,
        atlas: &HudAtlas,
        batch: &mut HudBatch,
        cursor: (f32, f32),
        hide_splash: bool,
        phases: &mut dyn FnMut(crate::screen_draw::RenderPhase, &mut HudBatch),
    ) {
        self.draw_with_items(atlas, None, batch, cursor, hide_splash, false, phases);
    }
    /// [`Title::draw`] with the item models, which draw the item icons of the
    /// Superflat screens the way `GuiGraphicsExtractor.item` does.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_with_items(
        &self,
        atlas: &HudAtlas,
        items: Option<&crate::item_render::ItemRenderer>,
        batch: &mut HudBatch,
        cursor: (f32, f32),
        hide_splash: bool,
        hide_server_address: bool,
        phases: &mut dyn FnMut(crate::screen_draw::RenderPhase, &mut HudBatch),
    ) {
        let (w, h) = (batch.width.ceil(), batch.height.ceil());
        // The live layout file: read it when it changes, and start this frame's list of the
        // rectangles the editor can drag.
        if let Some(dir) = self.saves.parent() {
            crate::ui_layout::ensure(dir);
        }
        crate::ui_layout::begin_frame();
        if self.rules.borrow().is_some() {
            self.rules
                .borrow()
                .as_ref()
                .expect("rules screen is open")
                .draw_background(batch, atlas);
            phases(crate::screen_draw::RenderPhase::Background, batch);
            let tooltip = self
                .rules
                .borrow_mut()
                .as_mut()
                .expect("rules screen is open")
                .draw_contents(batch, atlas, cursor);
            phases(crate::screen_draw::RenderPhase::Foreground, batch);
            if let Some(tooltip) = tooltip {
                crate::ui::tooltip(batch, atlas, &tooltip, cursor);
            }
            return;
        }
        if self.preparing {
            // `CreateWorldScreen.openCreateWorldScreen`'s queued
            // `GenericMessageScreen`: the menu background and the message
            // alone, centred, no progress.
            crate::ui::menu_background(batch, atlas, 0.0, 0.0, w, h, false);
            phases(crate::screen_draw::RenderPhase::Background, batch);
            let text =
                crate::lang::get_or("createWorld.preparing", "Preparing for world creation...");
            let tw = atlas.font.width_text(&Text::literal(text.clone()));
            let (tx, ty) = (w / 2.0 - tw / 2.0, h / 2.0 - 4.5);
            // `FocusableTextWidget.builder(title, font, 12)`: 12 pixels of
            // padding around the text, on a black box with a 1-pixel border.
            let (bx, by) = (tx - 12.0, ty - 12.0);
            let (bw, bh) = (tw + 24.0, 9.0 + 24.0);
            batch.fill(atlas, bx - 1.0, by - 1.0, bw + 2.0, bh + 2.0, 0xFFD0D0D0);
            batch.fill(atlas, bx, by, bw, bh, 0xFF000000);
            batch.text(atlas, &text, tx, ty, u32::MAX, false);
            phases(crate::screen_draw::RenderPhase::Foreground, batch);
            return;
        }
        if let Some(screen) = self.confirm_experiments.borrow().as_ref() {
            return screen.draw(batch, atlas, cursor, phases);
        }
        if let Some(screen) = self.experiments.borrow().as_ref() {
            return screen.draw(batch, atlas, cursor, phases);
        }
        let mut fade_from = None;
        if crate::widgets::narrating()
            && let Some(info) = self.narration()
        {
            crate::widgets::begin_screen(|| info);
        }
        match &self.mode {
            Mode::Main => {
                phases(crate::screen_draw::RenderPhase::Background, batch);
                // The panorama under Horizon's lighter home veil.
                crate::design::backdrop_home(batch, atlas, [0.0, 0.0, w, h]);
                // The classic logo, with the "RUST EDITION" banner under it.
                // The shell: the rail of sections, the page it opens, and the account at the
                // rail's foot. 'Sections' is spelled 'section' where it is drawn below.
                let shell = super::shell::layout(w, h, super::shell::Section::ALL.len());
                crate::design::floating_panel(batch, atlas, shell.rail, 14.0);
                // The brand mark at the rail's top, over the sections.
                let wordmark = crate::design::text_big_width(atlas, "FlowMC", 1.5);
                crate::design::text_big(
                    batch,
                    atlas,
                    "FlowMC",
                    shell.rail[0] + (shell.rail[2] - wordmark) / 2.0,
                    shell.rail[1] + 9.0,
                    1.5,
                    crate::design::ink(),
                    true,
                );
                crate::design::rounded(
                    batch,
                    atlas,
                    [shell.rail[0] + 10.0, shell.rail[1] + 26.0, shell.rail[2] - 20.0, 1.0],
                    0.5,
                    crate::design::tone(0xffffff, 18),
                );
                // The rail's active section: a lavender bar on its edge and a soft halo, so
                // the player sees which page the shell is showing.
                if let Some(active) = shell.items.first() {
                    crate::design::glow(batch, atlas, *active, 9.0, crate::design::ACCENT, 22);
                    crate::design::rounded(
                        batch,
                        atlas,
                        [active[0] - 4.0, active[1] + 5.0, 3.0, active[3] - 10.0],
                        1.5,
                        crate::design::tone(crate::design::ACCENT, 235),
                    );
                }
                // The page, and its head: what the rail's first section holds.
                crate::design::glass(batch, atlas, shell.page, 14.0);
                crate::design::text_big(
                    batch,
                    atlas,
                    &lang::get_or("horizon.play.title", "Jouer"),
                    shell.page[0] + 16.0,
                    shell.page[1] + 14.0,
                    1.6,
                    crate::design::ink(),
                    false,
                );
                batch.text(
                    atlas,
                    &crate::design::fit(
                        atlas,
                        &lang::get_or(
                            "horizon.play.subtitle",
                            "Reprends ta partie, ou crée un monde",
                        ),
                        shell.page[2] - 32.0,
                    ),
                    shell.page[0] + 16.0,
                    shell.page[1] + 36.0,
                    crate::design::muted(),
                    false,
                );
                // How many worlds the player has, between the head and the buttons.
                let worlds = self.saves.read_dir().map(|d| d.count()).unwrap_or(0);
                batch.text(
                    atlas,
                    &crate::design::fit(
                        atlas,
                        &format!("{worlds} {}", lang::get_or("horizon.title.worlds", "mondes")),
                        shell.page[2] - 32.0,
                    ),
                    shell.page[0] + 16.0,
                    shell.page[1] + 47.0,
                    crate::design::tone(crate::design::ACCENT, 210),
                    true,
                );

                // The label over the recent worlds, or the empty page's invitation.
                if crate::title::list_worlds(&self.saves).is_empty() {
                    let line = lang::get_or(
                        "horizon.play.empty",
                        "Aucun monde pour le moment",
                    );
                    let sub = lang::get_or(
                        "horizon.play.empty_sub",
                        "Crée ton premier monde : il apparaîtra ici.",
                    );
                    let lw = crate::design::text_big_width(atlas, &line, 1.2);
                    crate::design::text_big(
                        batch,
                        atlas,
                        &line,
                        shell.page[0] + (shell.page[2] - lw) / 2.0,
                        shell.page[1] + 124.0,
                        1.2,
                        crate::design::ink_soft(),
                        false,
                    );
                    let sw = HudBatch::text_width(atlas, &sub);
                    batch.text(
                        atlas,
                        &crate::design::fit(atlas, &sub, shell.page[2] - 48.0),
                        shell.page[0] + (shell.page[2] - sw.min(shell.page[2] - 48.0)) / 2.0,
                        shell.page[1] + 146.0,
                        crate::design::muted(),
                        false,
                    );
                }
                // The label over the recent worlds, when there are some.
                if !crate::title::list_worlds(&self.saves).is_empty() {
                    batch.text(
                        atlas,
                        &lang::get_or("horizon.play.recent", "Mondes récents"),
                        shell.page[0] + 16.0,
                        shell.page[1] + 100.0,
                        crate::design::tone(crate::design::MUTED, 235),
                        true,
                    );
                }
                // The player's strip at the rail's foot: the avatar, the name, the way in.
                let strip = shell.account;
                let hovered = cursor.0 >= strip[0]
                    && cursor.0 < strip[0] + strip[2]
                    && cursor.1 >= strip[1]
                    && cursor.1 < strip[1] + strip[3];
                crate::widgets::record(
                    &lang::get_or("horizon.title.account", "Horizon Account"),
                    strip,
                    true,
                );
                crate::widgets::target(strip);
                crate::design::rounded(
                    batch,
                    atlas,
                    strip,
                    9.0,
                    crate::design::tone(0xffffff, if hovered { 14 } else { 7 }),
                );
                let avatar = [strip[0] + 4.0, strip[1] + (strip[3] - 18.0) / 2.0, 18.0, 18.0];
                batch.fill_disc(
                    atlas,
                    [avatar[0] + 9.0, avatar[1] + 9.0],
                    9.0,
                    crate::design::tone(crate::design::accent(), 235),
                );
                match &self.user_name {
                    Some(name) => {
                        if let Some(initial) = name.chars().next() {
                            batch.text(
                                atlas,
                                &initial.to_uppercase().to_string(),
                                avatar[0] + 6.5,
                                avatar[1] + 5.0,
                                crate::design::tone(0x14121f, 255),
                                true,
                            );
                        }
                        let room = strip[2] - 44.0;
                        batch.text(
                            atlas,
                            &fit_text(atlas, name, room),
                            strip[0] + 27.0,
                            strip[1] + 4.0,
                            crate::design::ink(),
                            true,
                        );
                        let online = crate::social_hub::friends_online();
                        let sub = if online > 0 {
                            crate::lang::tr(
                                "horizon.title.friends_online",
                                &[&online.to_string()],
                            )
                        } else {
                            lang::get_or("horizon.title.account", "Horizon Account")
                        };
                        batch.text(
                            atlas,
                            &fit_text(atlas, &sub, room),
                            strip[0] + 27.0,
                            strip[1] + 15.0,
                            crate::design::muted(),
                            false,
                        );
                    }
                    None => {
                        crate::icon::draw(
                            batch,
                            atlas,
                            "user",
                            [avatar[0] + 4.0, avatar[1] + 4.0, 10.0, 10.0],
                            crate::design::tone(0x14121f, 255),
                        );
                        let room = strip[2] - 44.0;
                        batch.text(
                            atlas,
                            &lang::get_or("horizon.title.signin", "Se connecter"),
                            strip[0] + 27.0,
                            strip[1] + 4.0,
                            crate::design::ink(),
                            true,
                        );
                        batch.text(
                            atlas,
                            &fit_text(
                                atlas,
                                &lang::get_or(
                                    "horizon.title.signin_sub",
                                    "Amis, profil et serveurs",
                                ),
                                room,
                            ),
                            strip[0] + 27.0,
                            strip[1] + 15.0,
                            crate::design::muted(),
                            false,
                        );
                    }
                }
                crate::icon::draw(
                    batch,
                    atlas,
                    "chevron-right",
                    [strip[0] + strip[2] - 15.0, strip[1] + (strip[3] - 10.0) / 2.0, 10.0, 10.0],
                    crate::design::tone(0x9a86ff, if hovered { 220 } else { 120 }),
                );
                // The roster's news, once per frame.
                if let Some(dir) = self.saves.parent() {
                    crate::social_hub::ensure(dir);
                }
                crate::social_hub::tick();
                crate::social_hub::draw_toasts(atlas, batch, w);

                // The footer, inside the page: the build on the left, the notice on the right.
                let foot = shell.page[1] + shell.page[3] - 20.0;
                crate::design::divider(
                    batch,
                    atlas,
                    shell.page[0] + 12.0,
                    foot,
                    shell.page[2] - 24.0,
                );
                let version = format!("FlowMC {} (Rust)", horizon_core::VANILLA_VERSION);
                batch.text(
                    atlas,
                    &version,
                    shell.page[0] + 12.0,
                    foot + 6.0,
                    crate::design::tone(crate::design::MUTED, 255),
                    true,
                );
                if let Some(nightly) = horizon_core::release::nightly_label() {
                    batch.text(atlas, &nightly, 2.0, 2.0, u32::MAX, true);
                }
                let notice = &lang::get_or(
                    "horizon.title.not_affiliated",
                    "Not affiliated with Mojang or Microsoft",
                );
                let tw = HudBatch::text_width(atlas, notice).ceil();
                let rect = [w - tw - 12.0, foot + 6.0, tw, 10.0];
                self.credits_button.set(rect);
                crate::widgets::record(notice, rect, true);
                let inside = cursor.0 >= rect[0]
                    && cursor.0 < rect[0] + rect[2]
                    && cursor.1 >= rect[1]
                    && cursor.1 < rect[1] + rect[3];
                crate::widgets::widget_cursor(inside, true);
                let mut text = Text::literal(notice);
                if inside {
                    text = text.underlined();
                }
                batch.text_styled(
                    atlas,
                    &text,
                    rect[0],
                    rect[1],
                    crate::design::tone(crate::design::MUTED, 255),
                    true,
                );
            }
            Mode::Select { worlds, selected } => {
                phases(crate::screen_draw::RenderPhase::Background, batch);
                self.draw_solo_page(atlas, batch, cursor, (w, h), worlds, *selected);
            }
            Mode::Create {
                name,
                seed,
                focus,
                options,
                ..
            } => self.draw_create(atlas, batch, cursor, name, seed, *focus, options, phases),
            Mode::CreateFlat { flat, .. } => {
                flat::draw(self, atlas, items, batch, cursor, flat, phases)
            }
            Mode::CreateBuffet { buffet, .. } => {
                buffet::draw(self, atlas, batch, cursor, buffet, phases)
            }
            Mode::CreatePreset { .. } => {
                crate::ui::menu_background(batch, atlas, 0.0, 0.0, w, h, false);
                phases(crate::screen_draw::RenderPhase::Background, batch);
            }
            Mode::Edit { name, focused, .. } => {
                self.draw_edit(atlas, batch, (w, h), name, *focused, phases)
            }
            Mode::AdoptBiomeRegions { .. } => self.draw_adopt_regions(atlas, batch, (w, h), phases),
            Mode::Delete { world } => {
                crate::ui::menu_background(batch, atlas, 0.0, 0.0, w, h, false);
                phases(crate::screen_draw::RenderPhase::Background, batch);
                let message = translate(
                    "selectWorld.deleteWarning",
                    "'%s' will be lost forever! (A long time!)",
                    &[&world.name],
                );
                let lines = wrapped(atlas, &message, w - 50.0);
                self.message_lines.set(lines.len());
                let top = confirm_top(h, lines.len());
                centered(
                    atlas,
                    batch,
                    &lang::get_or(
                        "selectWorld.deleteQuestion",
                        "Are you sure you want to delete this world?",
                    ),
                    top,
                    u32::MAX,
                );
                for (i, line) in lines.iter().enumerate() {
                    centered(atlas, batch, line, top + 17.0 + i as f32 * 9.0, u32::MAX);
                }
            }
            Mode::Recover { world, issues } => {
                crate::ui::menu_background(batch, atlas, 0.0, 0.0, w, h, false);
                phases(crate::screen_draw::RenderPhase::Background, batch);
                let dir = self.saves.join(&world.folder);
                let title =
                    Text::literal(lang::get_or("recover_world.title", "Failed to load world"))
                        .bold();
                let message = format_translation(
                    &lang::get_or(
                        "recover_world.message",
                        "The following issues occurred while trying to read world folder \"%s\".\nIt might be possible to restore the world from an older state or you can report this issue on the bug tracker.",
                    ),
                    &[Text::colored(world.folder.clone(), GRAY)],
                );
                let message: Vec<Text> = atlas
                    .font
                    .split_lines(&message, w - 50.0)
                    .into_iter()
                    .map(|(line, _)| line)
                    .collect();
                let issues: Vec<Text> = [false, true]
                    .into_iter()
                    .zip(issues)
                    .filter_map(|(old, issue)| recover_info(&dir, old, issue.as_ref()))
                    .flat_map(|info| atlas.font.split_lines(&info, w - 50.0))
                    .map(|(line, _)| line)
                    .collect();
                self.message_lines.set(message.len() + issues.len());
                let row = recover_buttons_top(h, message.len() + issues.len());
                let top = row - 8.0 - 8.0 - (message.len() + issues.len()) as f32 * 9.0 - 8.0 - 9.0;
                let center =
                    |text: &Text| (w / 2.0).floor() - (atlas.font.width_text(text) / 2.0).floor();
                batch.text_styled(atlas, &title, center(&title), top, u32::MAX, true);
                let mut y = top + 17.0;
                for line in &message {
                    batch.text_styled(atlas, line, center(line), y, u32::MAX, true);
                    y += 9.0;
                }
                // The issues widget is left aligned, the widget centred.
                let width = issues
                    .iter()
                    .map(|l| atlas.font.width_text(l))
                    .fold(0.0, f32::max);
                let x = (w / 2.0).floor() - (width / 2.0).floor();
                for line in &issues {
                    batch.text_styled(atlas, line, x, y + 8.0, u32::MAX, true);
                    y += 9.0;
                }
            }
            Mode::Recovered { success, .. } => {
                crate::ui::menu_background(batch, atlas, 0.0, 0.0, w, h, false);
                phases(crate::screen_draw::RenderPhase::Background, batch);
                let title = lang::get_or("recover_world.done.title", "Recovery done");
                let message = if *success {
                    lang::get_or("recover_world.done.success", "Recovery was successful!")
                } else {
                    lang::get_or(
                        "recover_world.done.failed",
                        "Failed to recover from previous state.",
                    )
                };
                let lines = wrapped(atlas, &message, w - 50.0);
                self.message_lines.set(lines.len());
                // ConfirmScreen centres its column; AlertScreen puts the title at 70, the text at 90.
                let (top, text_top) = if *success {
                    let top = confirm_top(h, lines.len());
                    (top, top + 17.0)
                } else {
                    (70.0, 90.0)
                };
                centered(atlas, batch, &title, top, u32::MAX);
                for (i, line) in lines.iter().enumerate() {
                    centered(atlas, batch, line, text_top + i as f32 * 9.0, u32::MAX);
                }
            }
            Mode::BackupBeforeUpgrade {
                downgrade, stem, ..
            } => {
                crate::ui::menu_background(batch, atlas, 0.0, 0.0, w, h, false);
                phases(crate::screen_draw::RenderPhase::Background, batch);
                // BackupStatus.DOWNGRADE is severe: its question is red (-2142128).
                let (question, warning, color) = match (downgrade, stem) {
                    (None, Some(StemIssue::Customized)) => (
                        lang::get_or(
                            "selectWorld.backupQuestion.customized",
                            "Customized worlds are no longer supported",
                        ),
                        lang::get_or(
                            "selectWorld.backupWarning.customized",
                            "Unfortunately, we do not support customized worlds in this version of Minecraft. We can still load this world and keep everything the way it was, but any newly generated terrain will no longer be customized. We're sorry for the inconvenience!",
                        ),
                        u32::MAX,
                    ),
                    (None, Some(StemIssue::Experimental)) => (
                        lang::get_or(
                            "selectWorld.backupQuestion.experimental",
                            "Worlds using Experimental Settings are not supported",
                        ),
                        lang::get_or(
                            "selectWorld.backupWarning.experimental",
                            "This world uses experimental settings that could stop working at any time. We cannot guarantee it will load or work. Here be dragons!",
                        ),
                        u32::MAX,
                    ),
                    (Some(version), _) => (
                        lang::get_or(
                            "selectWorld.backupQuestion.downgrade",
                            "Downgrading a world is not supported",
                        ),
                        translate(
                            "selectWorld.backupWarning.downgrade",
                            "This world was last played in version %s; you are on version %s. Downgrading a world could cause corruption - we cannot guarantee that it will load or work. If you still want to continue, please make a backup.",
                            &[version, &crate::save::VERSION_NAME],
                        ),
                        rgba(223, 80, 80, 255),
                    ),
                    (None, None) => (
                        lang::get_or(
                            "selectWorld.backupQuestion.file_fixing_required",
                            "Create a backup before upgrading this world?",
                        ),
                        lang::get_or(
                            "selectWorld.backupWarning.file_fixing_required",
                            "This world needs to be upgraded before you can play it. We strongly suggest creating a backup before continuing in case you experience world corruption.",
                        ),
                        u32::MAX,
                    ),
                };
                let lines = wrapped(atlas, &warning, w - 50.0);
                self.message_lines.set(lines.len());
                // BackupConfirmScreen.extractRenderState: the title at 50, the text from 70.
                centered(atlas, batch, &question, 50.0, color);
                for (i, line) in lines.iter().enumerate() {
                    centered(atlas, batch, line, 70.0 + i as f32 * 9.0, u32::MAX);
                }
            }
            Mode::OptimizeConfirm { erase_cache, .. } => {
                crate::ui::menu_background(batch, atlas, 0.0, 0.0, w, h, false);
                phases(crate::screen_draw::RenderPhase::Background, batch);
                let description = lang::get_or(
                    "optimizeWorld.confirm.description",
                    "This will attempt to optimize your world by making sure all data is stored in the most recent game format. This can take a very long time, depending on your world. Once done, your world may play faster but will no longer be compatible with older versions of the game. Are you sure you wish to proceed?",
                );
                let lines = wrapped(atlas, &description, w - 50.0);
                self.message_lines.set(lines.len());
                centered(
                    atlas,
                    batch,
                    &lang::get_or("optimizeWorld.confirm.title", "Optimize World"),
                    50.0,
                    u32::MAX,
                );
                for (i, line) in lines.iter().enumerate() {
                    centered(atlas, batch, line, 70.0 + i as f32 * 9.0, u32::MAX);
                }
                // The Checkbox: at `width / 2 - 155 + 80`, `76 + textSize`.
                let label = lang::get_or("selectWorld.backupEraseCache", "Erase Cached Data");
                let width = BOX + 4.0 + HudBatch::text_width(atlas, &label).ceil();
                let x = (w / 2.0).floor() - 155.0 + 80.0;
                let y = 76.0 + (lines.len() as f32 + 1.0) * 9.0;
                self.erase_check.set([x, y, width, BOX]);
                crate::widgets::target([x, y, width, BOX]);
                let hover = (x..x + width).contains(&cursor.0) && (y..y + BOX).contains(&cursor.1);
                let sprite = match (*erase_cache, hover) {
                    (true, true) => "gui/sprites/widget/checkbox_selected_highlighted",
                    (true, false) => "gui/sprites/widget/checkbox_selected",
                    (false, true) => "gui/sprites/widget/checkbox_highlighted",
                    (false, false) => "gui/sprites/widget/checkbox",
                };
                batch.sprite_scaled(atlas, sprite, x, y, BOX, BOX, u32::MAX);
                batch.text(
                    atlas,
                    &label,
                    x + BOX + 4.0,
                    y + 4.0,
                    rgba(224, 224, 224, 255),
                    true,
                );
            }
            Mode::Optimize { world } => {
                crate::ui::menu_background(batch, atlas, 0.0, 0.0, w, h, false);
                phases(crate::screen_draw::RenderPhase::Background, batch);
                self.draw_optimize(atlas, batch, w, h, &world.name);
            }
            Mode::LowDiskSpace { .. } => {
                crate::ui::menu_background(batch, atlas, 0.0, 0.0, w, h, false);
                phases(crate::screen_draw::RenderPhase::Background, batch);
                let message = lang::get_or(
                    "selectWorld.warning.lowDiskSpace.description",
                    "There is not much space left on your device.\nRunning out of disk space while in game can lead to your world being damaged.",
                );
                let lines = wrapped(atlas, &message, w - 50.0);
                self.message_lines.set(lines.len());
                let top = confirm_top(h, lines.len());
                // ChatFormatting.RED.
                centered(
                    atlas,
                    batch,
                    &lang::get_or(
                        "selectWorld.warning.lowDiskSpace.title",
                        "Warning! Low disk space!",
                    ),
                    top,
                    rgba(255, 85, 85, 255),
                );
                for (i, line) in lines.iter().enumerate() {
                    centered(atlas, batch, line, top + 17.0 + i as f32 * 9.0, u32::MAX);
                }
            }
            Mode::MissingBiomeRegions { missing, .. } => {
                self.draw_missing_biome_regions(atlas, batch, (w, h), missing, phases)
            }
            Mode::Backup { .. } => {
                self.backup_shown.set(true);
                crate::ui::menu_background(batch, atlas, 0.0, 0.0, w, h, false);
                phases(crate::screen_draw::RenderPhase::Background, batch);
                centered(
                    atlas,
                    batch,
                    &lang::get_or("selectWorld.waitingForBackup.title", "Creating Backup"),
                    80.0,
                    u32::MAX,
                );
                let dots = ["O o o", "o O o", "o o O", "o O o"]
                    [(self.started.elapsed().as_millis() / 300 % 4) as usize];
                centered(atlas, batch, dots, 120.0, rgba(128, 128, 128, 255));
                let message = lang::get_or(
                    "selectWorld.waitingForBackup.message",
                    "Depending on the size of your world, this may take a while. Please do not close the game or shut off your device.",
                );
                for (i, line) in wrapped(atlas, &message, 360.0).iter().enumerate() {
                    centered(
                        atlas,
                        batch,
                        line,
                        132.0 + i as f32 * 9.0,
                        rgba(170, 170, 170, 255),
                    );
                }
            }
            Mode::Error { message, alert, .. } => {
                crate::ui::menu_background(batch, atlas, 0.0, 0.0, w, h, false);
                phases(crate::screen_draw::RenderPhase::Background, batch);
                let lines: Vec<String> = message
                    .split('\n')
                    .flat_map(|line| wrapped(atlas, line, w - 50.0))
                    .collect();
                self.message_lines.set(lines.len());
                // AlertScreen: the title at 70, the text at 90.
                let (top, text_top, key, fallback, color) = if let Some(alert) = alert {
                    let (key, fallback, color) = match alert {
                        Alert::Incompatible => (
                            "selectWorld.incompatible.title",
                            "Incompatible version",
                            rgba(255, 0, 0, 255),
                        ),
                        Alert::Recreate => (
                            "selectWorld.recreate.error.title",
                            "An error occurred!",
                            u32::MAX,
                        ),
                        Alert::Symlink => (
                            "symlink_warning.title.world",
                            "The world folder contains links",
                            u32::MAX,
                        ),
                    };
                    (70.0, 90.0, key, fallback, color)
                } else {
                    let top = confirm_top(h, lines.len());
                    (
                        top,
                        top + 17.0,
                        "selectWorld.access_failure",
                        "Failed to access world",
                        u32::MAX,
                    )
                };
                centered(atlas, batch, &lang::get_or(key, fallback), top, color);
                for (i, line) in lines.iter().enumerate() {
                    centered(atlas, batch, line, text_top + i as f32 * 9.0, u32::MAX);
                }
            }
            Mode::MissingMods { missing, .. } => {
                crate::ui::menu_background(batch, atlas, 0.0, 0.0, w, h, false);
                phases(crate::screen_draw::RenderPhase::Background, batch);
                self.draw_missing_mods(atlas, batch, (w, h), missing)
            }
            Mode::MultiplayerWarning { check } => {
                crate::ui::menu_background(batch, atlas, 0.0, 0.0, w, h, false);
                phases(crate::screen_draw::RenderPhase::Background, batch);
                let message = lang::get_or(
                    "multiplayerWarning.message",
                    "Caution: Online play is offered by third-party servers that are not owned, operated, or supervised by Mojang Studios or Microsoft. During online play, you may be exposed to unmoderated chat messages or other types of user-generated content that may not be suitable for everyone.",
                );
                // The message sits in a text box `width - 100` wide with 4 px
                // inside, left aligned (FittingMultiLineTextWidget).
                let box_w = w - 100.0;
                let lines = wrapped(atlas, &message, box_w - 8.0);
                self.message_lines.set(lines.len());
                let top = warning_top(h, lines.len());
                let header = Text::translate("multiplayerWarning.header", &[]).bold();
                batch.text_styled(
                    atlas,
                    &header,
                    (w / 2.0).floor() - (atlas.font.width_text(&header) / 2.0).floor(),
                    top,
                    u32::MAX,
                    true,
                );
                let box_x = ((w - box_w) / 2.0).floor();
                let box_y = top + 29.0;
                let box_h = lines.len() as f32 * 9.0 + 8.0;
                // WarningScreen's FittingMultiLineTextWidget narrates the
                // message; the title's StringWidget isn't active.
                crate::widgets::narratable(|| {
                    crate::widgets::Narratable::text(message.clone(), [box_x, box_y, box_w, box_h])
                });
                crate::ui::nine_slice(
                    batch,
                    atlas,
                    "gui/sprites/widget/text_field",
                    box_x,
                    box_y,
                    box_w,
                    box_h,
                    u32::MAX,
                );
                for (i, line) in lines.iter().enumerate() {
                    batch.text(
                        atlas,
                        line,
                        box_x + 4.0,
                        box_y + 4.0 + i as f32 * 9.0,
                        u32::MAX,
                        true,
                    );
                }
                // Checkbox: the box, its label right of it (as the dialogs draw theirs).
                let label =
                    lang::get_or("multiplayerWarning.check", "Do not show this screen again");
                let width = BOX + 4.0 + HudBatch::text_width(atlas, &label).ceil();
                let x = (w / 2.0).floor() - (width / 2.0).floor();
                let y = top + 57.0 + lines.len() as f32 * 9.0;
                self.warning_check.set([x, y, width, BOX]);
                crate::widgets::target([x, y, width, BOX]);
                let hover = (x..x + width).contains(&cursor.0) && (y..y + BOX).contains(&cursor.1);
                crate::widgets::narratable(|| {
                    crate::widgets::Narratable::checkbox(
                        label.clone(),
                        *check,
                        [x, y, width, BOX],
                        true,
                    )
                    .hovered(hover)
                });
                let sprite = match (*check, hover) {
                    (true, true) => "gui/sprites/widget/checkbox_selected_highlighted",
                    (true, false) => "gui/sprites/widget/checkbox_selected",
                    (false, true) => "gui/sprites/widget/checkbox_highlighted",
                    (false, false) => "gui/sprites/widget/checkbox",
                };
                batch.sprite_scaled(atlas, sprite, x, y, BOX, BOX, u32::MAX);
                batch.text(
                    atlas,
                    &label,
                    x + BOX + 4.0,
                    y + 4.0,
                    rgba(224, 224, 224, 255),
                    true,
                );
            }
            Mode::Onboarding(_) => {
                fade_from = Some(self.draw_onboarding(atlas, batch, w, h, phases))
            }
            Mode::BanNotice(notice) => {
                crate::ui::menu_background(batch, atlas, 0.0, 0.0, w, h, false);
                phases(crate::screen_draw::RenderPhase::Background, batch);
                let now = chrono::Utc::now().timestamp_millis();
                let layout = crate::confirm_screen::Choice::new(
                    &atlas.font,
                    (w, h),
                    &notice.title(),
                    &notice.message(now),
                    3,
                    100.0,
                );
                for (line, x, y) in &layout.lines {
                    batch.text_styled(atlas, line, *x, *y, u32::MAX, true);
                }
                self.ban_buttons
                    .set([layout.buttons[0], layout.buttons[1], layout.buttons[2]]);
            }
            Mode::QuitConfirm => {
                phases(crate::screen_draw::RenderPhase::Background, batch);
                crate::design::backdrop_home(batch, atlas, [0.0, 0.0, w, h]);
                // The menu under the card, dimmed.
                batch.fill(atlas, 0.0, 0.0, w, h, 0xB0140a26);
                let card = quit_card(w, h);
                crate::design::glass(batch, atlas, card, 14.0);
                // The icon disc, the title, the body, then the buttons — one rhythm, top down.
                let mid = card[0] + card[2] / 2.0;
                let disc = [mid, card[1] + 26.0];
                batch.fill_disc(atlas, disc, 12.0, crate::design::tone(0x2e0d1c, 255));
                batch.fill_disc(atlas, disc, 12.0, crate::design::tone(0xf07a68, 26));
                crate::icon::draw(
                    batch,
                    atlas,
                    "power",
                    [disc[0] - 7.0, disc[1] - 7.0, 14.0, 14.0],
                    crate::design::tone(0xf07a68, 255),
                );
                let title = lang::get_or("horizon.quit.title", "Quitter le jeu ?");
                let tw = crate::design::text_big_width(atlas, &title, 1.6);
                crate::design::text_big(
                    batch,
                    atlas,
                    &title,
                    mid - tw / 2.0,
                    card[1] + 45.0,
                    1.6,
                    crate::design::tone(crate::design::INK, 250),
                    false,
                );
                let body = lang::get_or(
                    "horizon.quit.body",
                    "Es-tu sûr de vouloir fermer le jeu ? La partie non sauvegardée sera perdue.",
                );
                let lines = crate::design::wrap_lines(atlas, &body, card[2] - 32.0, 2);
                for (i, line) in lines.iter().enumerate() {
                    let lw = HudBatch::text_width(atlas, line);
                    batch.text(
                        atlas,
                        line,
                        mid - lw / 2.0,
                        card[1] + 62.0 + i as f32 * 11.0,
                        crate::design::muted(),
                        false,
                    );
                }
            }
            Mode::Gate => {
                if let Some(gate) = self.gate.borrow_mut().as_mut() {
                    gate.draw(atlas, batch, cursor, w, h);
                }
            }
            Mode::Play => {
                phases(crate::screen_draw::RenderPhase::Background, batch);
                if let Some(play) = self.play.borrow_mut().as_mut() {
                    play.draw(atlas, batch, cursor, (w, h));
                }
            }
            Mode::Social => {
                phases(crate::screen_draw::RenderPhase::Background, batch);
                if self.on_social_page() {
                    // Friends on the left, the conversation on the right: the page replaces the
                    // friend list the hub drew, and the hub keeps the card and the account.
                    self.social_page
                        .borrow_mut()
                        .draw(atlas, batch, cursor, (w, h));
                } else if let Some(hub) = self.social.borrow_mut().as_mut() {
                    hub.draw(atlas, batch, cursor, w, h);
                }
            }
            Mode::Marketplace => {
                phases(crate::screen_draw::RenderPhase::Background, batch);
                if let Some(market) = self.market.borrow_mut().as_mut() {
                    market.tick();
                    crate::marketplace::draw(batch, atlas, (w, h), market, cursor);
                }
            }
            Mode::Multiplayer(screen) => screen.draw(
                atlas,
                batch,
                &mut self.caret.borrow_mut(),
                self.started,
                cursor,
                hide_server_address,
                phases,
            ),
            Mode::Realms(screen) => screen.draw(
                batch,
                atlas,
                &mut self.caret.borrow_mut(),
                self.started,
                cursor,
                w,
                h,
                self.focused_button.is_none(),
                phases,
            ),
        }
        // The hovered button's `Tooltip`, drawn once the widgets are.
        let mut button_tooltip = None;
        for b in self.buttons(w, h) {
            crate::widgets::record(&b.label, [b.x, b.y, b.w, b.h], b.enabled);
            // Realms' icon buttons have no label to record.
            if b.enabled && b.label.trim().is_empty() {
                crate::widgets::target([b.x, b.y, b.w, b.h]);
            }
            if let Some(action) = b.action.filter(|_| !self.preparing) {
                crate::widgets::declare_action(action, [b.x, b.y, b.w, b.h], b.enabled);
            }
            let inside =
                cursor.0 >= b.x && cursor.0 < b.x + b.w && cursor.1 >= b.y && cursor.1 < b.y + b.h;
            crate::widgets::narratable(|| self.button_narration(&b).hovered(inside));
            crate::widgets::widget_cursor(inside, b.enabled);
            if inside && let Some(key) = self.button_tooltip(b.id) {
                button_tooltip = Some((key, [b.x, b.y, b.w, b.h]));
            }
            let is_focused = self.focused_button == Some(b.id);
            let hover = b.enabled && (inside || is_focused);
            // Every labelled button wears Horizon's glass pill: rounded, with the accent ring and
            // a soft glow while hovered. The screen's one main action takes the accent face.
            // Icon-only buttons keep their sprite.
            if b.icon.is_none() && b.trailing.is_none() {
                let state = if !b.enabled {
                    crate::design::ButtonState::Disabled
                } else if hover {
                    crate::design::ButtonState::Hover
                } else {
                    crate::design::ButtonState::Normal
                };
                let primary = b.enabled && preset_buttons::is_primary(&self.mode, b.id);
                crate::design::button(
                    batch,
                    atlas,
                    [b.x, b.y, b.w, b.h],
                    state,
                    primary,
                );
                let ink = crate::design::button_ink(state, primary);
                // The mockups' rows lead with an icon and end with a count: the main menu's
                // first six buttons take that layout, the quiet row below keeps its centred text.
                let glyph = match b.id {
                    // The shell's rail, in its order.
                    30 => Some("play"),
                    31 => Some("users"),
                    32 => Some("store"),
                    33 => Some("settings"),
                    34 => Some("plus"),
                    1 => Some("compass"),
                    4 => Some("globe"),
                    21 => Some("store"),
                    5 => Some("users"),
                    3 => Some("settings"),
                    2 => Some("power"),
                    _ => None,
                };
                let text_y = b.y + ((b.h - 8.0) / 2.0).floor();
                if let Some(name) = glyph {
                    crate::icon::draw(
                        batch,
                        atlas,
                        name,
                        [b.x + 9.0, text_y - 1.0, 9.0, 9.0],
                        ink,
                    );
                }
                if b.id == 5 {
                    // Waiting messages first: they are the reason to open the page. Then who
                    // is online, which is only news when nothing is waiting.
                    let unread = crate::social_chat::unread_count(&crate::social_hub::game_dir());
                    let online = crate::social_hub::friends_online();
                    let (label, colour) = if unread > 0 {
                        let word = if unread > 1 { "messages" } else { "message" };
                        (format!("{unread} {word}"), 0x9a86ff)
                    } else if online > 0 {
                        (
                            format!(
                                "{online} {}",
                                lang::get_or("horizon.title.online", "en ligne")
                            ),
                            0x45c27a,
                        )
                    } else {
                        (String::new(), 0)
                    };
                    if !label.is_empty() {
                        let cw = HudBatch::text_width(atlas, &label) + 9.0;
                        crate::design::badge(
                            batch,
                            atlas,
                            [b.x + b.w - cw - 8.0, b.y + (b.h - 10.0) / 2.0, cw, 10.0],
                            colour,
                            &label,
                            crate::design::tone(0x14121f, 255),
                        );
                    }
                }
                let tw = HudBatch::text_width(atlas, &b.label);
                let tx = if glyph.is_some() {
                    b.x + 22.0
                } else {
                    b.x + ((b.w - tw) / 2.0).floor()
                };
                let room = if glyph.is_some() { b.w - 40.0 } else { b.w - 8.0 };
                batch.text(
                    atlas,
                    &fit_text(atlas, &b.label, room),
                    tx.max(b.x + 4.0),
                    text_y,
                    ink,
                    true,
                );
                continue;
            }
            let sprite = if !b.enabled {
                "gui/sprites/widget/button_disabled"
            } else if hover {
                "gui/sprites/widget/button_highlighted"
            } else {
                "gui/sprites/widget/button"
            };
            // Nine-slice approximation: left and right halves of the 200-wide sprite.
            if let Some(r) = atlas.sprites.get(sprite).copied() {
                let half = b.w / 2.0;
                let mut left = r;
                left.u1 = r.u0 + (r.u1 - r.u0) * (half / r.w as f32);
                batch.rect_uv(b.x, b.y, half, b.h, left, u32::MAX);
                let mut right = r;
                right.u0 = r.u1 - (r.u1 - r.u0) * (half / r.w as f32);
                batch.rect_uv(b.x + half, b.y, half, b.h, right, u32::MAX);
            }
            let color = if b.enabled {
                u32::MAX
            } else {
                rgba(160, 160, 160, 255)
            };
            if let Some((icon, size)) = b.icon {
                // CenteredIcon divides the button and sprite sizes separately:
                // a 15px icon in a 20px button starts at 10 - 7 = 3, not 2.
                batch.sprite_scaled(
                    atlas,
                    &format!("gui/sprites/{icon}"),
                    b.x + (b.w / 2.0).floor() - (size / 2.0).floor(),
                    b.y + (b.h / 2.0).floor() - (size / 2.0).floor(),
                    size,
                    size,
                    u32::MAX,
                );
                continue;
            }
            b.draw_label(batch, atlas, color);
            if let Some((icon, size)) = b.trailing {
                // TextAndIcon: `x + width - spriteWidth - 2`, centred in the height.
                batch.sprite_scaled(
                    atlas,
                    &format!("gui/sprites/{icon}"),
                    b.x + b.w - size - 2.0,
                    b.y + (b.h / 2.0) - (size / 2.0).floor(),
                    size,
                    size,
                    u32::MAX,
                );
            }
        }
        // RealmsHeader's notification badges sit on their buttons, so they draw after.
        if let Mode::Realms(screen) = &self.mode {
            screen.draw_header_badges(atlas, batch, w);
        }
        if let Some(from) = fade_from {
            self.draw_onboarding_logo(atlas, batch, w, from);
        }
        phases(crate::screen_draw::RenderPhase::Foreground, batch);
        if let Mode::Create {
            name,
            creative,
            options,
            ..
        } = &self.mode
        {
            self.create_tooltip(atlas, batch, cursor, name, *creative, options);
        }
        if let Mode::Select { worlds, selected } = &self.mode {
            self.select_tooltip(atlas, batch, cursor, (w, h), worlds, *selected);
        }
        if let Mode::Multiplayer(screen) = &self.mode {
            screen.draw_tooltip(atlas, batch, cursor);
        }
        if let Mode::Realms(screen) = &self.mode {
            screen.draw_tooltip(atlas, batch, cursor, (w, h));
        }
        // WidgetTooltipHolder.refreshTooltipForNextRenderPass: beside the
        // pointer and kept by its button (`MenuTooltipPositioner`), split at
        // `Tooltip`'s 170. It comes after the onboarding fade: vanilla fades
        // the widgets, not the tooltip.
        if let Some((key, rect)) = button_tooltip {
            let lines = atlas.font.split(&Text::translate(key, &[]), 170.0);
            crate::ui::tooltip_menu(batch, atlas, &lines, cursor, rect);
        }
        if let Some(toast) = &self.toast {
            toast.draw(atlas, batch, 0.0);
        }
        // The layout editor's outlines, over every screen it can place.
        crate::ui_layout::end_frame(atlas, batch, cursor, w, h);
    }
}
