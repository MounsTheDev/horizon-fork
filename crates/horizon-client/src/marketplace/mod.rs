//! The Marketplace, as the main menu's Marketplace row opens it (`Mode::Marketplace`).
//!
//! Four catalogues and a library: **Mods** (Horizon's registry — the only mods this game can
//! load), **Ressources** and **Shaders** (Modrinth, installed into `resourcepacks/` and
//! `shaderpacks/`), **Skins** (MineSkin's live gallery, a name search, and this player's
//! `custom_skins/`), and **Installés** (everything this folder already has). Every category stays
//! free: each card reads Installer — then Installé / Supprimer. No price anywhere.
//!
//! A card opens its own page ([`Route::Detail`]): the project's description as published, its
//! gallery, its versions with their changelogs, its licence and its links, and a button per
//! version. That page is where installing from a chosen version lives.
//!
//! The screen never touches the network: each job runs on a worker and [`Market::tick`] takes what
//! a thread finished, as the mod browser does.
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

pub mod catalog;
pub mod markdown;
pub mod ui;

pub use catalog::{CUSTOM_SKINS, MOD_STAGING, PACKS_DIR};
pub use ui::draw;

/// One catalogue of the Marketplace, or this folder's library.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Mods,
    Packs,
    Shaders,
    Skins,
    Installed,
}

impl Source {
    pub const ALL: [Source; 5] = [
        Source::Mods,
        Source::Packs,
        Source::Shaders,
        Source::Skins,
        Source::Installed,
    ];

    /// The record's `kind` for what this tab installs.
    pub fn kind(self) -> &'static str {
        match self {
            Source::Mods => "mod",
            Source::Packs => "pack",
            Source::Shaders => "shader",
            Source::Skins => "skin",
            Source::Installed => "installed",
        }
    }
    /// The tab's pill, from `horizon.marketplace.tab.<kind>`.
    pub fn label(self) -> &'static str {
        match self {
            Source::Mods => "Mods",
            Source::Packs => "Ressources",
            Source::Shaders => "Shaders",
            Source::Skins => "Skins",
            Source::Installed => "Installés",
        }
    }
    pub fn icon(self) -> &'static str {
        match self {
            Source::Mods => "blocks",
            Source::Packs => "folder",
            Source::Shaders => "sparkle",
            Source::Skins => "user",
            Source::Installed => "check",
        }
    }
    /// What one card installs, for the empty state and the search placeholder.
    /// What one entry is called, for the search field's placeholder.
    pub fn noun(self) -> String {
        let key = match self {
            Source::Mods => "horizon.marketplace.noun.mods",
            Source::Packs => "horizon.marketplace.noun.packs",
            Source::Shaders => "horizon.marketplace.noun.shaders",
            Source::Skins => "horizon.marketplace.noun.skins",
            Source::Installed => "horizon.marketplace.noun.installed",
        };
        let fallback = match self {
            Source::Mods => "mod",
            Source::Packs => "pack de ressources",
            Source::Shaders => "pack de shaders",
            Source::Skins => "skin",
            Source::Installed => "élément installé",
        };
        crate::lang::get_or(key, fallback)
    }
    /// Whether a card of this tab is something that can be installed (the library's are not).
    /// Whether the tab has sorts and service categories: the skins gallery and the library do
    /// not, so their cards start right under the search field.
    pub fn browsable(self) -> bool {
        matches!(self, Source::Mods | Source::Packs | Source::Shaders)
    }
    /// The language key of the tab's own label.
    pub fn lang_key(self) -> &'static str {
        match self {
            Source::Mods => "horizon.marketplace.tab.mods",
            Source::Packs => "horizon.marketplace.tab.packs",
            Source::Shaders => "horizon.marketplace.tab.shaders",
            Source::Skins => "horizon.marketplace.tab.skins",
            Source::Installed => "horizon.marketplace.tab.installed",
        }
    }
}

/// How the list is ordered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Popular,
    Followed,
    Recent,
    Updated,
}

impl Sort {
    pub const ALL: [Sort; 4] = [Sort::Popular, Sort::Followed, Sort::Recent, Sort::Updated];
    pub fn label(self) -> &'static str {
        match self {
            Sort::Popular => "Populaires",
            Sort::Followed => "Suivis",
            Sort::Recent => "Récents",
            Sort::Updated => "À jour",
        }
    }
    pub fn lang_key(self) -> &'static str {
        match self {
            Sort::Popular => "horizon.marketplace.sort.popular",
            Sort::Followed => "horizon.marketplace.sort.followed",
            Sort::Recent => "horizon.marketplace.sort.recent",
            Sort::Updated => "horizon.marketplace.sort.updated",
        }
    }
}

/// What the screen shows: a catalogue, or one project's page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Route {
    #[default]
    Browse,
    Detail,
}

/// One card of a list.
#[derive(Clone, Debug)]
pub struct Card {
    pub id: String,
    pub slug: String,
    pub title: String,
    pub summary: String,
    pub author: String,
    pub downloads: u64,
    /// Modrinth's followers, the registry's stars, a skin's views.
    pub follows: u64,
    pub updated: String,
    pub published: String,
    /// The picture on disk once it is downloaded (`marketplace-icons/…`), else empty.
    pub icon: String,
    /// Where the card's own file or picture comes from, when it is not `icon`: a skin texture.
    pub link: String,
    pub source: Source,
    /// Modrinth's categories, or the registry's.
    pub categories: Vec<String>,
    pub license: String,
    /// The game versions it says it runs on.
    pub versions: Vec<String>,
    /// Modrinth's featured flag, or the registry's own pick.
    pub featured: bool,
    /// The file it installed into, when it is installed.
    pub installed: Option<String>,
    pub installed_version: Option<String>,
    /// The newest version the service lists, once the detail page or an update check said so.
    pub latest: Option<String>,
    /// Whether the marketplace deletes it again (a skin, a pack); a Horizon mod installs inside
    /// the game and so does remove.
    pub removable: bool,
    /// The download failed once and this build cannot install it: the button says so.
    pub blocked: bool,
}

impl Card {
    pub fn slug_or_id(&self) -> String {
        if self.slug.is_empty() {
            self.id.clone()
        } else {
            self.slug.clone()
        }
    }

    /// Downloaded from the gallery, which is the only installed state a skin knows.
    pub fn is_installed(&self) -> bool {
        self.installed.is_some()
    }

    /// An installed project whose service lists a newer version: the card and the page say so.
    pub fn update_available(&self) -> bool {
        match (&self.installed_version, &self.latest) {
            (Some(here), Some(latest)) => !latest.is_empty() && here != latest,
            _ => false,
        }
    }

    /// The first letter of the title, for a card with no picture yet.
    pub fn initial(&self) -> String {
        self.title
            .chars()
            .find(|c| c.is_alphanumeric())
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_else(|| "?".to_owned())
    }

    pub fn matches(&self, query: &str) -> bool {
        let query = query.trim().to_lowercase();
        query.is_empty()
            || self.title.to_lowercase().contains(&query)
            || self.summary.to_lowercase().contains(&query)
            || self.author.to_lowercase().contains(&query)
            || self
                .categories
                .iter()
                .any(|c| c.to_lowercase().contains(&query))
    }
}

/// A request that arrived while a worker was busy.
enum Pending {
    Reload,
    Detail(String),
}

/// What a worker finished.
enum Job {
    Search(Result<catalog::Page, String>),
    /// Another page of the same list, appended.
    More(Result<catalog::Page, String>),
    /// The card's id, and its page.
    Detail(String, Result<catalog::Detail, String>),
    /// The card's id, and what installing it did.
    Installed(String, Result<catalog::Installed, String>),
    /// The card's id, and what deleting it did.
    Removed(String, Result<(), String>),
    /// Project id and newest version number, for every installed pack.
    Updates(Result<Vec<(String, String)>, String>),
}

static DIR: Mutex<Option<PathBuf>> = Mutex::new(None);

/// The game folder the Marketplace reads and writes, once the title screen told it.
pub fn remember_dir(dir: &Path) {
    let mut slot = DIR.lock().unwrap_or_else(|e| e.into_inner());
    *slot = Some(dir.to_path_buf());
}

/// That folder, or `.` before the screen ever opened (a test's).
pub fn dir() -> PathBuf {
    DIR.lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .unwrap_or_else(|| PathBuf::from("."))
}

/// One project's open page, and what the worker brought back for it.
pub struct DetailView {
    /// What the card said: the page draws this while its own answer is on the way.
    pub card: Card,
    /// The page itself, `None` while it loads.
    pub detail: Option<catalog::Detail>,
    /// Why it could not load, when it could not.
    pub error: Option<String>,
    pub scroll: f32,
    /// The versions panel has its own scroll: a project can publish a hundred versions.
    pub version_scroll: f32,
}

impl DetailView {
    fn new(card: Card) -> DetailView {
        DetailView {
            card,
            detail: None,
            error: None,
            scroll: 0.0,
            version_scroll: 0.0,
        }
    }

    /// The newest version, once the page is here.
    pub fn latest(&self) -> String {
        self.detail
            .as_ref()
            .map(|d| d.latest.clone())
            .or_else(|| self.card.latest.clone())
            .unwrap_or_default()
    }
}

/// The screen's state.
#[derive(Default)]
pub struct Market {
    pub route: Route,
    pub tab: Source,
    pub sort: Sort,
    pub query: String,
    /// Whether the search field has the keyboard.
    pub search_focus: bool,
    /// The chosen category (Modrinth id, or a registry one), `None` for all of them.
    pub category: Option<String>,
    /// "Ma version": only the projects that name this game's version.
    pub mine_only: bool,
    /// This tab's categories, `(id, label)`.
    pub categories: Vec<(String, String)>,
    /// `None` until the tab's first answer.
    pub cards: Option<Vec<Card>>,
    /// The service's total, for "Charger plus".
    pub total: usize,
    /// How many cards the service has already given.
    pub offset: usize,
    pub scroll: f32,
    /// The card a worker is installing or removing.
    pub busy: Option<String>,
    /// The last outcome, already translated, and whether it worked.
    pub message: Option<(String, bool)>,
    /// The project page, while [`Route::Detail`] is the route.
    pub detail: Option<DetailView>,
    /// The skin gallery's page cursor: the last uuid listed.
    cursor: Option<String>,
    running: Option<Receiver<Job>>,
    /// What a press asked for while a worker was busy: run once it finishes.
    pending: Option<Pending>,
    /// Whether the library has asked for its list once (it reloads on every open).
    loaded_updates: bool,
}

impl Default for Source {
    fn default() -> Self {
        Source::Mods
    }
}

impl Default for Sort {
    fn default() -> Self {
        Sort::Popular
    }
}

impl Market {
    /// The screen opened: the first tab's list.
    pub fn open(&mut self) {
        self.route = Route::Browse;
        self.detail = None;
        self.cards = None;
        self.scroll = 0.0;
        self.message = None;
        self.loaded_updates = false;
        self.reload();
    }

    /// Another tab (or another sort): its own list.
    pub fn set_tab(&mut self, tab: Source) {
        if self.tab != tab {
            self.tab = tab;
            self.query.clear();
            self.category = None;
            self.mine_only = false;
            self.cards = None;
            self.scroll = 0.0;
            self.message = None;
            self.route = Route::Browse;
            self.detail = None;
            self.cursor = None;
            self.reload();
        }
    }

    pub fn set_sort(&mut self, sort: Sort) {
        if self.sort != sort {
            self.sort = sort;
            self.cards = None;
            self.scroll = 0.0;
            self.reload();
        }
    }

    /// A category pill, or the same one again for "toutes".
    pub fn set_category(&mut self, category: Option<String>) {
        if self.category != category {
            self.category = category;
            self.cards = None;
            self.scroll = 0.0;
            self.reload();
        }
    }

    /// "Ma version".
    pub fn toggle_mine(&mut self) {
        self.mine_only = !self.mine_only;
        self.cards = None;
        self.scroll = 0.0;
        self.reload();
    }

    /// Runs the search on the service (the field's Enter).
    pub fn submit_search(&mut self) {
        self.search_focus = false;
        self.cards = None;
        self.scroll = 0.0;
        self.reload();
    }

    /// Asks a worker for the current tab's first page.
    pub fn reload(&mut self) {
        if self.running.is_some() {
            self.pending = Some(Pending::Reload);
            return;
        }
        let (tab, sort, query, category, mine_only) = (
            self.tab,
            self.sort,
            self.query.clone(),
            self.category.clone(),
            self.mine_only,
        );
        let home = dir();
        let (send, receive) = channel();
        self.running = Some(receive);
        self.offset = 0;
        self.total = 0;
        self.cursor = None;
        spawn("marketplace-search", move || {
            let read = match tab {
                Source::Installed => catalog::installed_cards(&home).map(|cards| catalog::Page {
                    total: cards.len(),
                    cards,
                    categories: Vec::new(),
                }),
                Source::Mods => catalog::horizon_mods(&home).map(|cards| catalog::Page {
                    total: cards.len(),
                    cards,
                    categories: registry_categories(&home),
                }),
                Source::Packs | Source::Shaders => catalog::search(
                    tab,
                    &query,
                    sort,
                    category.as_deref(),
                    mine_only,
                    0,
                    catalog::PAGE,
                ),
                // A name searches that player's skin; an empty field browses the live gallery.
                Source::Skins if query.trim().is_empty() => catalog::skin_gallery(None, 24),
                Source::Skins => Ok(catalog::Page {
                    cards: vec![catalog::skin_by_name(&query)],
                    total: 1,
                    categories: Vec::new(),
                }),
            };
            // The pictures, on the same worker: a card without its icon reads as an empty tile.
            let read = read.map(|mut page| {
                catalog::fetch_icons(&home, &mut page.cards);
                page
            });
            let _ = send.send(Job::Search(read));
        });
    }

    /// Whether the foot offers another page.
    pub fn can_more(&self) -> bool {
        if self.running.is_some() {
            return false;
        }
        match self.tab {
            Source::Installed | Source::Mods => false,
            // The live gallery pages by its own cursor, not by a total it does not publish.
            Source::Skins => self.query.trim().is_empty() && self.cursor.is_some(),
            Source::Packs | Source::Shaders => {
                self.total > 0 && self.cards.as_ref().is_some_and(|cards| cards.len() < self.total)
            }
        }
    }

    /// Asks for the next page, on a worker like the first one.
    pub fn more(&mut self) {
        if !self.can_more() {
            return;
        }
        let (tab, sort, query, category, mine_only, offset) = (
            self.tab,
            self.sort,
            self.query.clone(),
            self.category.clone(),
            self.mine_only,
            self.offset,
        );
        let after = self.cursor.clone().unwrap_or_default();
        let home = dir();
        let (send, receive) = channel();
        self.running = Some(receive);
        spawn("marketplace-more", move || {
            let read = match tab {
                Source::Skins => catalog::skin_gallery(Some(&after), 24),
                _ => catalog::search(
                    tab,
                    &query,
                    sort,
                    category.as_deref(),
                    mine_only,
                    offset,
                    catalog::PAGE,
                ),
            }
            .map(|mut page| {
                catalog::fetch_icons(&home, &mut page.cards);
                page
            });
            let _ = send.send(Job::More(read));
        });
    }

    /// Opens a card's own page, and asks a worker for what it shows.
    pub fn open_detail(&mut self, id: &str) {
        let Some(card) = self
            .cards
            .as_ref()
            .and_then(|cards| cards.iter().find(|c| c.id == id).cloned())
        else {
            return;
        };
        // The card as the list knows it, with the library's records on it.
        self.detail = Some(DetailView::new(card.clone()));
        self.route = Route::Detail;
        self.message = None;
        // One job at a time: an install in flight keeps the page, and the request waits.
        if self.running.is_some() {
            self.pending = Some(Pending::Detail(card.id.clone()));
            return;
        }
        let home = dir();
        let (send, receive) = channel();
        self.running = Some(receive);
        spawn("marketplace-detail", move || {
            let read = match card.source {
                Source::Mods => catalog::mod_detail(&home, &card),
                Source::Packs | Source::Shaders => catalog::project(&home, &card),
                Source::Skins => catalog::skin_detail(&home, &card),
                Source::Installed => match installed_detail(&home, &card) {
                    Some(detail) => detail,
                    None => Err("this item has no page".into()),
                },
            };
            let _ = send.send(Job::Detail(card.id.clone(), read));
        });
    }

    /// Back to the list the page was opened from.
    pub fn close_detail(&mut self) {
        self.route = Route::Browse;
        self.detail = None;
        self.message = None;
    }

    /// Installs `id` on a worker: a pack's file can be tens of megabytes.
    pub fn install(&mut self, id: &str) {
        self.install_version(id, None);
    }

    /// Installs one chosen version of `id` (a project page's version row), or its newest.
    pub fn install_version(&mut self, id: &str, version: Option<&str>) {
        let Some(card) = self
            .cards
            .as_ref()
            .and_then(|cards| cards.iter().find(|c| c.id == id).cloned())
            .or_else(|| self.detail.as_ref().map(|view| view.card.clone()).filter(|c| c.id == id))
        else {
            return;
        };
        if self.running.is_some() {
            return;
        }
        let home = dir();
        let (send, receive) = channel();
        self.running = Some(receive);
        self.busy = Some(card.id.clone());
        self.message = None;
        let version = version.map(str::to_owned);
        let id = card.id.clone();
        spawn("marketplace-install", move || {
            let done = catalog::install(&home, &card, version.as_deref());
            let _ = send.send(Job::Installed(id, done));
        });
    }

    /// Deletes an installed card.
    pub fn remove(&mut self, id: &str) {
        let Some(card) = self
            .cards
            .as_ref()
            .and_then(|cards| cards.iter().find(|c| c.id == id).cloned())
            .or_else(|| self.detail.as_ref().map(|view| view.card.clone()).filter(|c| c.id == id))
        else {
            return;
        };
        if self.running.is_some() {
            return;
        }
        let home = dir();
        let (send, receive) = channel();
        self.running = Some(receive);
        self.busy = Some(card.id.clone());
        self.message = None;
        let id = card.id.clone();
        spawn("marketplace-remove", move || {
            let done = catalog::remove(&home, &card);
            let _ = send.send(Job::Removed(id, done));
        });
    }

    /// The library's "Vérifier les mises à jour": each installed pack's newest version.
    pub fn check_updates(&mut self) {
        if self.running.is_some() || self.loaded_updates {
            return;
        }
        let home = dir();
        let (send, receive) = channel();
        self.running = Some(receive);
        spawn("marketplace-updates", move || {
            let _ = send.send(Job::Updates(catalog::check_updates(&home)));
        });
    }

    /// Each frame: whatever a worker finished.
    pub fn tick(&mut self) {
        let Some(running) = self.running.take() else { return };
        let mut finished = false;
        loop {
            match running.try_recv() {
                Ok(Job::More(result)) => {
                    finished = true;
                    match result {
                        Ok(page) => {
                            if self.tab == Source::Skins {
                                self.cursor = page.cards.last().map(|card| card.id.clone());
                            } else {
                                self.offset += page.cards.len();
                            }
                            if let Some(cards) = &mut self.cards {
                                cards.extend(page.cards);
                            } else {
                                self.cards = Some(page.cards);
                            }
                        }
                        Err(error) => self.message = Some((error, false)),
                    }
                }
                Ok(Job::Search(result)) => {
                    finished = true;
                    match result {
                        Ok(mut page) => {
                            if self.tab == Source::Skins
                                && self.query.trim().is_empty()
                            {
                                self.cursor = page.cards.last().map(|card| card.id.clone());
                            }
                            self.offset = page.cards.len();
                            self.total = page.total.max(page.cards.len());
                            if !page.categories.is_empty() {
                                self.categories = page.categories.clone();
                            }
                            catalog::mark_installed(&dir(), &mut page.cards);
                            self.cards = Some(self.with_local(page.cards));
                        }
                        Err(error) => {
                            self.cursor = None;
                            self.cards = Some(Vec::new());
                            self.message = Some((error, false));
                        }
                    }
                }
                Ok(Job::Detail(id, result)) => {
                    finished = true;
                    if let Some(view) = self.detail.as_mut()
                        && view.card.id == id
                    {
                        match result {
                            Ok(detail) => {
                                view.card.latest = Some(detail.latest.clone());
                                view.detail = Some(detail);
                                view.error = None;
                            }
                            Err(error) => {
                                // A skin that only exists as a file has a page of its own kind.
                                view.error = Some(error);
                            }
                        }
                    }
                }
                Ok(Job::Installed(id, result)) => {
                    finished = true;
                    self.busy = None;
                    match result {
                        Ok(done) => {
                            self.message =
                                Some((crate::lang::get("horizon.marketplace.done"), true));
                            // The row says Installé now, not after another search.
                            let file = done.file.clone();
                            let version = done.version.clone();
                            self.set_installed(&id, file, version);
                        }
                        Err(error) => self.message = Some((error, false)),
                    }
                }
                Ok(Job::Removed(id, result)) => {
                    finished = true;
                    self.busy = None;
                    match result {
                        Ok(()) => {
                            self.message =
                                Some((crate::lang::get("horizon.marketplace.removed"), true));
                            self.set_installed(&id, String::new(), String::new());
                        }
                        Err(error) => self.message = Some((error, false)),
                    }
                }
                Ok(Job::Updates(result)) => {
                    finished = true;
                    self.loaded_updates = true;
                    match result {
                        Ok(list) => {
                            for (id, latest) in list {
                                if let Some(card) = self
                                    .cards
                                    .as_mut()
                                    .and_then(|cards| cards.iter_mut().find(|c| c.id == id))
                                {
                                    card.latest = Some(latest);
                                }
                            }
                            let updates = self
                                .cards
                                .as_ref()
                                .map(|cards| cards.iter().filter(|c| c.update_available()).count())
                                .unwrap_or(0);
                            let text = if updates == 0 {
                                crate::lang::get_or(
                                    "horizon.marketplace.up_to_date",
                                    "Tout est à jour",
                                )
                            } else {
                                crate::lang::tr("horizon.marketplace.updates", &[&updates])
                            };
                            self.message = Some((text, true));
                        }
                        Err(error) => self.message = Some((error, false)),
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    finished = true;
                    break;
                }
            }
        }
        if !finished {
            // The worker is still running: put its channel back for the next frame.
            self.running = Some(running);
            return;
        }
        {
            let home = dir();
            if let Some(list) = &mut self.cards {
                catalog::mark_installed(&home, list);
            }
        }
        // Whatever a press asked for while this worker held the screen.
        match self.pending.take() {
            Some(Pending::Reload) => self.reload(),
            Some(Pending::Detail(id)) => self.open_detail(&id),
            None => {}
        }
    }

    /// Marks `id` installed (a file and a version) or not installed (both empty) everywhere the
    /// screen holds it: the list, the library and the open page.
    fn set_installed(&mut self, id: &str, file: String, version: String) {
        let installed = (!file.is_empty()).then(|| file.clone());
        let version = (!file.is_empty()).then(|| version.clone());
        if let Some(cards) = &mut self.cards {
            if self.tab == Source::Installed && installed.is_none() {
                cards.retain(|c| c.id != id);
            }
            if let Some(card) = cards.iter_mut().find(|c| c.id == id) {
                card.installed = installed.clone();
                card.installed_version = version.clone();
            }
        }
        if let Some(view) = self.detail.as_mut()
            && view.card.id == id
        {
            view.card.installed = installed;
            view.card.installed_version = version;
        }
    }

    /// The list with this folder's own skins in front (the player's gallery), or as it came.
    fn with_local(&self, list: Vec<Card>) -> Vec<Card> {
        if self.tab != Source::Skins {
            return list;
        }
        let home = dir();
        let gallery = catalog::gallery(&home);
        let mut out = gallery;
        for card in list {
            if !out.iter().any(|c| c.id == card.id) {
                out.push(card);
            }
        }
        out
    }

    /// The cards shown: the tab's list, filtered by the search and the category.
    pub fn visible(&self) -> Vec<Card> {
        let Some(cards) = &self.cards else {
            return Vec::new();
        };
        let mut out: Vec<Card> = cards
            .iter()
            .filter(|c| c.matches(&self.query))
            .filter(|c| match &self.category {
                Some(category) if self.tab.browsable() => c
                    .categories
                    .iter()
                    .any(|own| own.eq_ignore_ascii_case(category)),
                _ => true,
            })
            .filter(|c| {
                !self.mine_only
                    || c.versions.is_empty()
                    || c.versions.iter().any(|v| v == &catalog::game_version())
            })
            .cloned()
            .collect();
        if self.tab == Source::Skins {
            // Installed skins first, then the published ones.
            out.sort_by_key(|c| !c.is_installed());
        } else if matches!(self.tab, Source::Mods | Source::Installed) {
            // The registry's list is local, so its own sorts are applied here.
            match self.sort {
                Sort::Popular => out.sort_by(|a, b| b.downloads.cmp(&a.downloads)),
                Sort::Followed => out.sort_by(|a, b| b.follows.cmp(&a.follows)),
                Sort::Recent => out.sort_by(|a, b| b.published.cmp(&a.published)),
                Sort::Updated => out.sort_by(|a, b| b.updated.cmp(&a.updated)),
            }
        }
        out
    }

    /// A wheel notch: the catalogue's grid, or whichever of a page's two panes the pointer is in.
    /// Both are clamped where they are drawn, which is the frame that knows their height.
    pub fn wheel(&mut self, delta: f32, cursor: (f32, f32), size: (f32, f32)) {
        match self.route {
            Route::Browse => self.scroll -= delta * 36.0,
            Route::Detail => {
                let frame = DetailFrame::lay(size.0, size.1);
                let over_versions = cursor.0 >= frame.versions[0] - 8.0
                    && cursor.0 < frame.versions[0] + frame.versions[2]
                    && cursor.1 >= frame.versions[1] - 18.0
                    && cursor.1 < frame.versions[1] + frame.versions[3];
                if let Some(view) = self.detail.as_mut() {
                    if over_versions {
                        view.version_scroll -= delta * 30.0;
                    } else {
                        view.scroll -= delta * 36.0;
                    }
                }
            }
        }
    }
}

/// The registry's categories, from the projects it lists, `(id, label)`.
fn registry_categories(home: &Path) -> Vec<(String, String)> {
    let Ok(index) = crate::mod_registry::load_index(home, &crate::mod_registry::location()) else {
        return Vec::new();
    };
    let mut seen: Vec<String> = Vec::new();
    for project in &index.projects {
        for category in &project.categories {
            if !seen.iter().any(|c| c.eq_ignore_ascii_case(category)) {
                seen.push(category.clone());
            }
        }
    }
    seen.sort();
    seen.into_iter()
        .map(|id| {
            let mut chars = id.chars();
            let label = match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => id.clone(),
            };
            (id, label)
        })
        .collect()
}

/// A library entry's own page: the registry's for a mod, a file's own for a skin, and the
/// marketplace's record for a pack.
fn installed_detail(home: &Path, card: &Card) -> Option<Result<catalog::Detail, String>> {
    match card.source {
        Source::Mods => Some(catalog::mod_detail(home, card)),
        Source::Skins => Some(catalog::skin_detail(home, card)),
        // The service's page when it answers; the local record when the game is offline.
        Source::Packs | Source::Shaders => Some(
            catalog::project(home, card).or_else(|_| local_detail(card)),
        ),
        Source::Installed => None,
    }
}

/// What the marketplace knows about an installed pack without asking the service again.
fn local_detail(card: &Card) -> Result<catalog::Detail, String> {
    Ok(catalog::Detail {
        body: String::new(),
        categories: card.categories.clone(),
        license: card.license.clone(),
        published: card.updated.clone(),
        updated: card.updated.clone(),
        page_url: String::new(),
        game_versions: card.versions.clone(),
        latest: card.installed_version.clone().unwrap_or_default(),
        ..catalog::Detail::default()
    })
}

fn spawn(name: &str, work: impl FnOnce() + Send + 'static) {
    if let Err(e) = std::thread::Builder::new().name(name.into()).spawn(work) {
        log::warn!("Horizon: {name} did not start: {e}");
    }
}

// ---------------------------------------------------------------------------------------------
// Geometry. Every rect a page draws is one a press is tested against.
// ---------------------------------------------------------------------------------------------

/// The catalogue screen's frame.
pub struct Frame {
    pub card: [f32; 4],
    pub header: [f32; 4],
    pub rail: [f32; 4],
    pub tabs: [[f32; 4]; 5],
    pub search: [f32; 4],
    pub sorts: [[f32; 4]; 4],
    /// The row of category pills: one "Toutes", "Ma version", then the tab's own.
    pub chips: [f32; 4],
    pub chip_mine: [f32; 4],
    pub list: [f32; 4],
    pub close: [f32; 4],
    pub foot: [f32; 4],
}

impl Frame {
    pub fn lay(w: f32, h: f32, browsable: bool) -> Frame {
        let card = [8.0, 8.0, (w - 16.0).max(80.0), (h - 16.0).max(80.0)];
        let header = [card[0] + 14.0, card[1] + 10.0, card[2] - 46.0, 32.0];
        let rail = [
            card[0] + 10.0,
            card[1] + 52.0,
            96.0,
            (card[3] - 52.0 - 30.0).max(48.0),
        ];
        let mut tabs = [[0.0; 4]; 5];
        for (i, tab) in tabs.iter_mut().enumerate() {
            *tab = [rail[0] + 3.0, rail[1] + i as f32 * 25.0, rail[2] - 6.0, 21.0];
        }
        let content_x = rail[0] + rail[2] + 14.0;
        let content_w = (card[0] + card[2] - 14.0 - content_x).max(60.0);
        let search = [content_x, card[1] + 50.0, content_w, 22.0];
        // Four equal pills, wide enough for "Populaires".
        let pill_w = ((content_w - 18.0) / 4.0).clamp(60.0, 96.0);
        let filter_y = search[1] + search[3] + 6.0;
        // A tab that cannot be browsed (skins, installed) has no sorts and no categories: its
        // cards start right under the search field.
        let mut sorts = [[0.0; 4]; 4];
        if browsable {
            for (i, rect) in sorts.iter_mut().enumerate() {
                *rect = [content_x + i as f32 * (pill_w + 6.0), filter_y, pill_w, 17.0];
            }
        }
        let chips_y = if browsable {
            filter_y + 17.0 + 6.0
        } else {
            search[1] + search[3]
        };
        let chips = if browsable {
            [content_x, chips_y, content_w, 16.0]
        } else {
            [content_x, chips_y, 0.0, 0.0]
        };
        let chip_mine = if browsable {
            [content_x, chips_y, 92.0, 16.0]
        } else {
            [content_x, chips_y, 0.0, 0.0]
        };
        let foot = [content_x, card[1] + card[3] - 24.0, content_w, 16.0];
        let top = if browsable {
            chips_y + 16.0 + 8.0
        } else {
            search[1] + search[3] + 10.0
        };
        let list = [content_x, top, content_w, (foot[1] - 8.0 - top).max(24.0)];
        let close = [card[0] + card[2] - 26.0, card[1] + 8.0, 18.0, 18.0];
        Frame {
            card,
            header,
            rail,
            tabs,
            search,
            sorts,
            chips,
            chip_mine,
            list,
            close,
            foot,
        }
    }

    /// The size of one grid card: the picture on top, the name and the button under it.
    pub fn card_size(&self) -> [f32; 2] {
        let gap = 10.0;
        let cols = self.cols() as f32;
        let width = ((self.list[2] - gap * (cols - 1.0)) / cols).max(60.0);
        // The cover gives way when the window is short: a card is never taller than its list.
        let cover = (width * 0.52).clamp(56.0, 116.0).min((self.list[3] - 78.0).max(24.0));
        [width, cover + 66.0]
    }

    /// How many cards a row of the grid holds: as many as fit at a readable width.
    pub fn cols(&self) -> usize {
        (((self.list[2] + 10.0) / 178.0).floor() as usize).clamp(2, 5)
    }

    /// The grid's cards at `scroll`, row `i` starting at the list's top.
    pub fn grid_cards(&self, scroll: f32, count: usize) -> Vec<[f32; 4]> {
        let [width, height] = self.card_size();
        let cols = self.cols();
        let gap = 10.0;
        let step = height + gap;
        let first_row = (scroll / step).floor().max(0.0) as usize;
        let shown = (self.list[3] / step).ceil() as usize + 1;
        let mut out = Vec::new();
        for row in first_row..(first_row + shown) {
            for col in 0..cols {
                let i = row * cols + col;
                if i >= count {
                    return out;
                }
                out.push([
                    self.list[0] + col as f32 * (width + gap),
                    self.list[1] + row as f32 * step - scroll,
                    width,
                    height,
                ]);
            }
        }
        out
    }

    /// The card index the grid starts at: the first card of the first visible row.
    pub fn grid_first(&self, scroll: f32) -> usize {
        let step = self.card_size()[1] + 10.0;
        (scroll / step).floor().max(0.0) as usize * self.cols()
    }

    /// How far the grid scrolls for `count` cards.
    pub fn max_scroll(&self, count: usize) -> f32 {
        let step = self.card_size()[1] + 10.0;
        let rows = count.div_ceil(self.cols()) as f32;
        (rows * step - 10.0 - self.list[3]).max(0.0)
    }

    /// The category pills' rects: "Toutes", then one per category, all the same width so a
    /// press lands on the pill that was drawn ("Ma version" sits first, in [`Self::chip_mine`]).
    pub fn category_chips(&self, categories: &[(String, String)]) -> Vec<([f32; 4], Option<usize>)> {
        let mut out = Vec::new();
        let mut x = self.chip_mine[0] + self.chip_mine[2] + 5.0;
        let right = self.chips[0] + self.chips[2];
        let mut labels = vec![crate::lang::get_or("horizon.marketplace.all", "Toutes")];
        labels.extend(categories.iter().map(|(_, label)| label.clone()));
        for (i, label) in labels.iter().enumerate() {
            let _ = label;
            let width = 86.0;
            if x + width > right && i > 0 {
                break;
            }
            out.push(([x, self.chips[1], width, self.chips[3]], i.checked_sub(1)));
            x += width + 5.0;
        }
        out
    }
}


/// The project page's frame.
pub struct DetailFrame {
    pub card: [f32; 4],
    pub back: [f32; 4],
    pub close: [f32; 4],
    pub hero: [f32; 4],
    pub icon: [f32; 4],
    pub action: [f32; 4],
    pub secondary: [f32; 4],
    pub body: [f32; 4],
    pub side: [f32; 4],
    /// Where the versions list starts inside `side`, and its scrolling window.
    pub versions: [f32; 4],
}

impl DetailFrame {
    pub fn lay(w: f32, h: f32) -> DetailFrame {
        let card = [8.0, 8.0, (w - 16.0).max(80.0), (h - 16.0).max(80.0)];
        let back = [card[0] + 10.0, card[1] + 8.0, 22.0, 22.0];
        let hero = [card[0] + 10.0, card[1] + 38.0, card[2] - 20.0, 92.0];
        let icon = [hero[0] + 12.0, hero[1] + 12.0, 68.0, 68.0];
        let action = [
            hero[0] + hero[2] - 116.0,
            hero[1] + hero[3] - 32.0,
            104.0,
            22.0,
        ];
        let secondary = [action[0] - 110.0, action[1], 104.0, 22.0];
        let top = hero[1] + hero[3] + 8.0;
        let bottom = card[1] + card[3] - 10.0;
        let side_w = (card[2] * 0.29).clamp(196.0, 268.0);
        let body = [
            card[0] + 10.0,
            top,
            (card[2] - 30.0 - side_w).max(120.0),
            (bottom - top).max(60.0),
        ];
        let side = [
            body[0] + body[2] + 10.0,
            top,
            (card[0] + card[2] - 10.0 - (body[0] + body[2] + 10.0)).max(80.0),
            body[3],
        ];
        // The details block takes what its rows need, and the version list the rest: on a short
        // window the rows give way so at least one version stays readable.
        let versions_top = side[1] + (side[3] * 0.62).clamp(96.0, 168.0);
        let versions = [
            side[0],
            versions_top,
            side[2],
            (side[1] + side[3] - versions_top).max(30.0),
        ];
        let close = [card[0] + card[2] - 26.0, card[1] + 8.0, 18.0, 18.0];
        DetailFrame {
            card,
            back,
            close,
            hero,
            icon,
            action,
            secondary,
            body,
            side,
            versions,
        }
    }

    /// One version row's rect inside the versions window, and its install button.
    pub fn version_row(&self, index: usize, scroll: f32) -> ([f32; 4], [f32; 4]) {
        let step = VERSION_H + 6.0;
        let y = self.versions[1] + index as f32 * step - scroll;
        let rect = [self.versions[0], y, self.versions[2], VERSION_H];
        let button = [
            rect[0] + rect[2] - 70.0,
            y + VERSION_H - 20.0,
            62.0,
            16.0,
        ];
        (rect, button)
    }

    /// How many version rows fit the window.
    pub fn version_rows(&self) -> usize {
        ((self.versions[3] / (VERSION_H + 6.0)).ceil() as usize + 1).max(1)
    }
}

/// One version row's height inside the page's versions list.
pub const VERSION_H: f32 = 40.0;

/// What a press asked for.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    None,
    Close,
    Tab(Source),
    Sort(Sort),
    /// A category pill: `Some(i)` into [`Market::categories`], `None` for "Toutes".
    Category(Option<String>),
    MineOnly,
    FocusSearch,
    /// Open this card's page.
    Open(String),
    /// Back to the list.
    Back,
    Install(String),
    /// Install this version of this card.
    InstallVersion(String, String),
    Remove(String),
    /// Wear this `custom_skins/` file: the game applies it as a resource pack of its own.
    Equip(String),
    /// The list's next page.
    More,
    /// The library's update check.
    CheckUpdates,
    /// A project's own page on the web.
    OpenUri(String),
}

/// The answer to a press at `(x, y)`.
pub fn hit(market: &Market, w: f32, h: f32, x: f32, y: f32) -> Ask {
    let inside = |rect: [f32; 4]| {
        x >= rect[0] && x < rect[0] + rect[2] && y >= rect[1] && y < rect[1] + rect[3]
    };
    if market.route == Route::Detail {
        let Some(view) = &market.detail else {
            return Ask::Close;
        };
        let frame = DetailFrame::lay(w, h);
        if !inside(frame.card) || inside(frame.close) {
            return Ask::Close;
        }
        if inside(frame.back) {
            return Ask::Back;
        }
        let card = &view.card;
        if card.blocked {
            return Ask::None;
        }
        if inside(frame.action) {
            return if market.busy.as_deref() == Some(card.id.as_str()) {
                Ask::None
            } else if card.is_installed() && card.source == Source::Skins {
                Ask::Equip(card.installed.clone().unwrap_or_default())
            } else if card.is_installed() && card.removable {
                Ask::Remove(card.id.clone())
            } else if card.is_installed() {
                Ask::None
            } else {
                Ask::Install(card.id.clone())
            };
        }
        if inside(frame.secondary) {
            if let Some(detail) = &view.detail
                && !detail.page_url.is_empty()
            {
                return Ask::OpenUri(detail.page_url.clone());
            }
            return Ask::None;
        }
        // A version's own Installer button.
        if let Some(detail) = &view.detail
            && inside(frame.versions)
        {
            let first = (view.version_scroll / (VERSION_H + 6.0)).floor().max(0.0) as usize;
            for (i, version) in detail
                .versions
                .iter()
                .enumerate()
                .skip(first)
                .take(frame.version_rows())
            {
                let (_, button) = frame.version_row(i, view.version_scroll);
                if inside(button)
                    && market.busy.as_deref() != Some(card.id.as_str())
                    && version_installable(card, version)
                {
                    return Ask::InstallVersion(card.id.clone(), version.id.clone());
                }
            }
        }
        return Ask::None;
    }

    let frame = Frame::lay(w, h, market.tab.browsable());
    if !inside(frame.card) {
        return Ask::Close;
    }
    if inside(frame.close) {
        return Ask::Close;
    }
    for (i, rect) in frame.tabs.iter().enumerate() {
        if inside(*rect) {
            return Ask::Tab(Source::ALL[i]);
        }
    }
    if market.tab.browsable() && market.tab != Source::Skins {
        for (i, rect) in frame.sorts.iter().enumerate() {
            if inside(*rect) {
                return Ask::Sort(Sort::ALL[i]);
            }
        }
    }
    if inside(frame.search) {
        return Ask::FocusSearch;
    }
    if market.tab.browsable() {
        for (rect, index) in frame.category_chips(&market.categories) {
            if inside(rect) {
                return Ask::Category(
                    index.and_then(|i| market.categories.get(i).map(|(id, _)| id.clone())),
                );
            }
        }
        if inside(frame.chip_mine) {
            return Ask::MineOnly;
        }
    }
    if market.can_more() && inside(market.more_rect(&frame)) {
        return Ask::More;
    }
    if market.tab == Source::Installed
        && !market.loaded_updates
        && inside(market.more_rect(&frame))
    {
        return Ask::CheckUpdates;
    }
    if inside(frame.list) {
        let cards = market.visible();
        let first = frame.grid_first(market.scroll);
        for (rect, card) in frame
            .grid_cards(market.scroll, cards.len())
            .iter()
            .zip(cards.iter().skip(first))
        {
            if !inside(*rect) {
                continue;
            }
            // The card's own button acts without opening the page; the rest of it opens it.
            let button = card_button(*rect);
            if inside(button) && !card.blocked {
                if card.is_installed() {
                    if card.source == Source::Skins {
                        return Ask::Equip(card.installed.clone().unwrap_or_default());
                    }
                } else {
                    return Ask::Install(card.id.clone());
                }
            }
            return Ask::Open(card.id.clone());
        }
    }
    Ask::None
}

/// Whether a version row offers its own Installer button: a pack or a shader installs exactly the
/// version it names; a registry mod only ever installs the newest one this game accepts, so its
/// older rows are a changelog, not a button.
pub fn version_installable(card: &Card, version: &catalog::VersionInfo) -> bool {
    match card.source {
        Source::Mods => version.name == card.installed_version.as_deref().unwrap_or_default()
            || (card.latest.as_deref() == Some(version.name.as_str())
                && card.installed_version.as_deref() != Some(version.name.as_str())),
        Source::Packs | Source::Shaders => {
            card.installed_version.as_deref() != Some(version.name.as_str())
        }
        Source::Skins | Source::Installed => false,
    }
}

impl Market {
    /// The "Charger plus" pill's rect, in the foot.
    pub fn more_rect(&self, frame: &Frame) -> [f32; 4] {
        [frame.foot[0] + frame.foot[2] - 96.0, frame.foot[1] - 1.0, 96.0, 18.0]
    }
}

/// The install button on a grid card: its bottom-right corner.
pub fn card_button(rect: [f32; 4]) -> [f32; 4] {
    // Wide enough for "Mettre à jour" and "Supprimer", narrow enough for a thin column.
    let w = 78.0f32.min(rect[2] - 18.0).max(44.0);
    [rect[0] + rect[2] - w - 8.0, rect[1] + rect[3] - 24.0, w, 18.0]
}
