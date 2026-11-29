//! Where the Marketplace's cards, detail pages and files come from.
//!
//! - Resource packs and shaders: Modrinth's public v2 API (`api.modrinth.com`), no key, an
//!   explicit User-Agent. A search is one request; a detail page is a project and its versions;
//!   an install is one version's file.
//! - Mods: Horizon's own registry (`crate::mod_registry`), the only mods this game can load, read
//!   from the signed `index.json` it already caches.
//! - Skins: `custom_skins/` on disk, MineSkin's live gallery, and MineSkin by nickname.
//!
//! Everything here blocks (ureq, fs); the caller runs it on a worker (`super::Market::tick`).
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde_json::Value;

use super::{Card, Sort, Source};

/// The Marketplace's User-Agent, as Modrinth's rules ask: what this is and how to reach it.
pub const AGENT: &str = concat!(
    "horizon-rust/horizon/",
    env!("CARGO_PKG_VERSION"),
    " (in-game marketplace; +https://playhorizon.dev)"
);

/// Modrinth's API root.
const API: &str = "https://api.modrinth.com/v2";
/// Modrinth's website, where a project's own page lives.
const SITE: &str = "https://modrinth.com";
/// Mineskin's: a nickname to a skin texture.
const MINESKIN: &str = "https://mineskin.eu";
/// MineSkin's API root: the public skin gallery the Skins tab browses.
pub const MINE_SKINS: &str = "https://api.mineskin.org";
/// The gallery's address, overridable for tests.
pub const SKINS_LIST: &str = "https://api.mineskin.org/v2/skins";
/// The what-is-installed file, beside `options.txt`.
const STATE: &str = "marketplace.json";
/// The staging folder for mods the marketplace downloads: never the folder that loads at boot.
pub const MOD_STAGING: &str = "marketplace_mods";
/// Where resource packs live (the same folder the settings page's pack popup lists).
pub const PACKS_DIR: &str = "resourcepacks";
/// Downloaded skins.
pub const CUSTOM_SKINS: &str = "custom_skins";
/// The cards' pictures, downloaded once and kept, so the list draws real icons.
pub const ICON_CACHE: &str = "marketplace-icons";
/// Larger than any pack, skin or search answer should be.
const MAX_DOWNLOAD: u64 = 512 << 20;
const MAX_JSON: u64 = 8 << 20;
/// One page of a browse list.
pub const PAGE: usize = 20;

/// What one download did.
#[derive(Clone, Debug)]
pub struct Installed {
    /// The file it wrote, relative to the game folder.
    pub file: String,
    /// The version, or the skin's name.
    pub version: String,
}

/// One page of cards, and how many there are in all.
#[derive(Clone, Debug, Default)]
pub struct Page {
    pub cards: Vec<Card>,
    /// The service's own total, when it says one: what "Charger plus" is measured against.
    pub total: usize,
    /// This tab's categories, as `(id, label)`.
    pub categories: Vec<(String, String)>,
}

/// One file of a project version.
#[derive(Clone, Debug, Default)]
pub struct FileInfo {
    pub filename: String,
    pub url: String,
    pub size: u64,
    pub primary: bool,
}

/// What a version needs: another project, by id.
#[derive(Clone, Debug, Default)]
pub struct Dependency {
    pub project_id: String,
    pub version_id: String,
    pub name: String,
    /// `required`, `optional`, `incompatible` or `embedded`.
    pub kind: String,
}

/// One published version of a project.
#[derive(Clone, Debug, Default)]
pub struct VersionInfo {
    pub id: String,
    pub name: String,
    pub changelog: String,
    pub date: String,
    pub downloads: u64,
    pub game_versions: Vec<String>,
    pub loaders: Vec<String>,
    /// `release`, `beta` or `alpha`.
    pub channel: String,
    pub files: Vec<FileInfo>,
    pub dependencies: Vec<Dependency>,
}

impl VersionInfo {
    /// The file an install writes: its primary one, else the first.
    pub fn file(&self) -> Option<&FileInfo> {
        self.files.iter().find(|f| f.primary).or_else(|| self.files.first())
    }
}

/// Everything a project's own page shows, beyond the card.
#[derive(Clone, Debug, Default)]
pub struct Detail {
    /// The project's markdown description, as published.
    pub body: String,
    /// Pictures: gallery addresses (`https://`), then their cached local files in `gallery`.
    pub gallery: Vec<String>,
    pub gallery_files: Vec<String>,
    pub categories: Vec<String>,
    pub followers: u64,
    pub downloads: u64,
    pub license: String,
    pub published: String,
    pub updated: String,
    pub source_url: String,
    pub issues_url: String,
    pub wiki_url: String,
    pub discord_url: String,
    pub page_url: String,
    /// `client` side support: `required`, `optional`, `unsupported`, `unknown`.
    pub client_side: String,
    pub server_side: String,
    pub game_versions: Vec<String>,
    pub loaders: Vec<String>,
    /// Newest first.
    pub versions: Vec<VersionInfo>,
    /// The newest version's number, for "Mise à jour".
    pub latest: String,
}

impl Detail {
    pub fn latest_version(&self) -> Option<&VersionInfo> {
        self.versions.first()
    }
}

fn get_json(url: &str) -> Result<Value, String> {
    let body = crate::mod_registry::download_with_agent(url, MAX_JSON, AGENT)?;
    serde_json::from_slice(&body).map_err(|e| format!("{url}: {e}"))
}

fn get_file(url: &str, max: u64) -> Result<Vec<u8>, String> {
    crate::mod_registry::download_with_agent(url, max, AGENT)
}

/// Modrinth's `project_type` for a tab that browses packs, shaders, or nothing.
fn project_type(source: Source) -> Option<&'static str> {
    match source {
        Source::Packs => Some("resourcepack"),
        Source::Shaders => Some("shader"),
        Source::Mods | Source::Skins | Source::Installed => None,
    }
}

/// Modrinth's `index` for a sort.
fn index(sort: Sort) -> &'static str {
    match sort {
        Sort::Popular => "downloads",
        Sort::Followed => "follows",
        Sort::Recent => "newest",
        Sort::Updated => "updated",
    }
}

/// The categories Modrinth lists for `project_type`, `(id, label)`, cached for the session: one
/// request the first time a tab asks, none after.
fn categories_for(kind: &str) -> Vec<(String, String)> {
    static TAGS: Mutex<Option<Vec<(String, String, String)>>> = Mutex::new(None);
    let tags = {
        let mut slot = TAGS.lock().unwrap_or_else(|e| e.into_inner());
        if slot.is_none() {
            let read = get_json(&format!("{API}/tag/category")).ok().and_then(|value| {
                value.as_array().map(|list| {
                    list.iter()
                        .filter_map(|entry| {
                            Some((
                                entry["project_type"].as_str()?.to_owned(),
                                entry["name"].as_str()?.to_owned(),
                                entry["header"].as_str().unwrap_or_default().to_owned(),
                            ))
                        })
                        .collect::<Vec<_>>()
                })
            });
            *slot = Some(read.unwrap_or_default());
        }
        slot.clone().unwrap_or_default()
    };
    tags.into_iter()
        .filter(|(kind_of, _, _)| kind_of == kind)
        .map(|(_, id, label)| (id.clone(), prettify(&id, &label)))
        .collect()
}

/// `gui` → `Gui`, `vanilla-like` → `Vanilla like`, `8x-` → `8x and below`.
fn prettify(id: &str, _header: &str) -> String {
    // Modrinth gives every resolution one shared `header` ("resolutions"), so the id is what
    // tells them apart: three chips all reading "resolutions" would say nothing.
    match id {
        "8x-" => {
            return crate::lang::get_or("horizon.marketplace.resolution.below", "8x et moins");
        }
        "512x+" => {
            return crate::lang::get_or("horizon.marketplace.resolution.above", "512x et plus");
        }
        _ => {}
    }
    let mut out = String::with_capacity(id.len());
    for (i, part) in id.split('-').enumerate() {
        if i > 0 {
            out.push(' ');
        }
        let mut chars = part.chars();
        if let Some(first) = chars.next() {
            out.extend(first.to_uppercase());
            out.push_str(chars.as_str());
        }
    }
    out
}

/// Modrinth's hits for `query` in one tab, mapped to cards.
#[allow(clippy::too_many_arguments)]
pub fn search(
    source: Source,
    query: &str,
    sort: Sort,
    category: Option<&str>,
    mine_only: bool,
    offset: usize,
    limit: usize,
) -> Result<Page, String> {
    let kind = project_type(source).ok_or("this tab does not search Modrinth")?;
    let mut facets = format!(r#"[["project_type:{kind}"]"#);
    if let Some(category) = category.filter(|c| !c.is_empty()) {
        facets.push_str(&format!(r#",["categories:{category}"]"#));
    }
    if mine_only {
        facets.push_str(&format!(r#",["versions:{}"]"#, crate::mod_registry::GAME));
    }
    facets.push(']');
    let url = format!(
        "{API}/search?query={}&index={}&limit={limit}&offset={offset}&facets={}",
        encode(query),
        index(sort),
        encode(&facets)
    );
    let value = get_json(&url)?;
    let hits = value["hits"].as_array().cloned().unwrap_or_default();
    let cards = hits.into_iter().filter_map(|hit| card_from_hit(&hit, source)).collect();
    Ok(Page {
        cards,
        total: value["total_hits"].as_u64().unwrap_or(0) as usize,
        categories: categories_for(kind),
    })
}

fn strings(value: &Value, key: &str) -> Vec<String> {
    value[key]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

fn card_from_hit(hit: &Value, source: Source) -> Option<Card> {
    let id = hit["project_id"].as_str().or(hit["slug"].as_str())?.to_owned();
    Some(Card {
        id,
        slug: hit["slug"].as_str().unwrap_or_default().to_owned(),
        title: hit["title"].as_str().unwrap_or_default().to_owned(),
        summary: hit["description"].as_str().unwrap_or_default().to_owned(),
        author: hit["author"].as_str().unwrap_or_default().to_owned(),
        downloads: hit["downloads"].as_u64().unwrap_or(0),
        follows: hit["follows"].as_u64().unwrap_or(0),
        updated: hit["date_modified"].as_str().unwrap_or_default().to_owned(),
        published: hit["date_created"].as_str().unwrap_or_default().to_owned(),
        icon: hit["icon_url"].as_str().unwrap_or_default().to_owned(),
        link: String::new(),
        source,
        categories: strings(hit, "categories"),
        license: hit["license"].as_str().unwrap_or_default().to_owned(),
        versions: strings(hit, "versions"),
        featured: hit["featured"].as_bool().unwrap_or(false),
        installed: None,
        installed_version: None,
        latest: None,
        removable: true,
        blocked: false,
    })
}

/// Percent-encodes a query parameter's value (Modrinth's facets carry `[` `]` `"`).
fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// The game version a pack is installed for: this game's, as the registry names it.
pub fn game_version() -> String {
    crate::mod_registry::GAME.to_owned()
}

/// A project's own page, from Modrinth: the description, the gallery (downloaded into the cache),
/// the metadata and every version with its changelog.
pub fn project(home: &Path, card: &Card) -> Result<Detail, String> {
    let kind = project_type(card.source).ok_or("that tab has no project page")?;
    let value = get_json(&format!("{API}/project/{}", encode(&card.id)))?;
    let mut detail = Detail {
        body: value["body"].as_str().unwrap_or_default().to_owned(),
        gallery: value["gallery"]
            .as_array()
            .map(|list| {
                list.iter()
                    .filter_map(|image| image["url"].as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default(),
        gallery_files: Vec::new(),
        categories: strings(&value, "categories"),
        followers: value["followers"].as_u64().unwrap_or(card.follows),
        downloads: value["downloads"].as_u64().unwrap_or(card.downloads),
        license: value["license"]["id"]
            .as_str()
            .or(value["license"]["name"].as_str())
            .unwrap_or(&card.license)
            .to_owned(),
        published: value["published"].as_str().unwrap_or_default().to_owned(),
        updated: value["updated"].as_str().unwrap_or_default().to_owned(),
        source_url: value["source_url"].as_str().unwrap_or_default().to_owned(),
        issues_url: value["issues_url"].as_str().unwrap_or_default().to_owned(),
        wiki_url: value["wiki_url"].as_str().unwrap_or_default().to_owned(),
        discord_url: value["discord_url"].as_str().unwrap_or_default().to_owned(),
        page_url: format!("{SITE}/{kind}/{}", card.slug_or_id()),
        client_side: value["client_side"].as_str().unwrap_or_default().to_owned(),
        server_side: value["server_side"].as_str().unwrap_or_default().to_owned(),
        game_versions: strings(&value, "game_versions"),
        loaders: strings(&value, "loaders"),
        versions: Vec::new(),
        latest: String::new(),
    };
    // The gallery, into `marketplace-icons/` once, so the page draws without a second request.
    detail.gallery_files = fetch_images(home, &detail.gallery, 6);
    let versions = get_json(&format!("{API}/project/{}/version", encode(&card.id)))?;
    let mut versions = versions_of(&versions);
    // The version whose file the button installs: the newest for this game, else the newest.
    let ours = game_version();
    versions.sort_by(|a, b| {
        let key = |v: &VersionInfo| {
            let mine = v.game_versions.iter().any(|g| *g == ours);
            (!mine, std::cmp::Reverse(v.date.clone()))
        };
        key(a).cmp(&key(b))
    });
    detail.latest = versions
        .first()
        .map(|v| v.name.clone())
        .unwrap_or_else(|| card.installed_version.clone().unwrap_or_default());
    detail.versions = versions;
    Ok(detail)
}

fn versions_of(value: &Value) -> Vec<VersionInfo> {
    value
        .as_array()
        .map(|list| {
            list.iter()
                .map(|v| VersionInfo {
                    id: v["id"].as_str().unwrap_or_default().to_owned(),
                    name: v["version_number"]
                        .as_str()
                        .or(v["name"].as_str())
                        .unwrap_or_default()
                        .to_owned(),
                    changelog: v["changelog"].as_str().unwrap_or_default().to_owned(),
                    date: v["date_published"].as_str().unwrap_or_default().to_owned(),
                    downloads: v["downloads"].as_u64().unwrap_or(0),
                    game_versions: strings(v, "game_versions"),
                    loaders: strings(v, "loaders"),
                    channel: v["version_type"].as_str().unwrap_or("release").to_owned(),
                    files: v["files"]
                        .as_array()
                        .map(|files| {
                            files
                                .iter()
                                .map(|f| FileInfo {
                                    filename: f["filename"].as_str().unwrap_or_default().to_owned(),
                                    url: f["url"].as_str().unwrap_or_default().to_owned(),
                                    size: f["size"].as_u64().unwrap_or(0),
                                    primary: f["primary"].as_bool().unwrap_or(false),
                                })
                                .collect()
                        })
                        .unwrap_or_default(),
                    dependencies: v["dependencies"]
                        .as_array()
                        .map(|deps| {
                            deps.iter()
                                .map(|d| Dependency {
                                    project_id: d["project_id"].as_str().unwrap_or_default().to_owned(),
                                    version_id: d["version_id"].as_str().unwrap_or_default().to_owned(),
                                    name: String::new(),
                                    kind: d["dependency_type"]
                                        .as_str()
                                        .unwrap_or("required")
                                        .to_owned(),
                                })
                                .collect()
                        })
                        .unwrap_or_default(),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Installs `card` (a pack or a shader) into its folder: `version`'s file when one is named, else
/// the newest version for this game.
pub fn install_pack(home: &Path, card: &Card, version: Option<&str>) -> Result<Installed, String> {
    let dir = match card.source {
        Source::Packs => PACKS_DIR,
        Source::Shaders => crate::shader_pack_list::DIR,
        _ => return Err("not a pack".into()),
    };
    let pick = match version {
        Some(id) => get_json(&format!("{API}/version/{}", encode(id)))?,
        None => {
            let versions = get_json(&format!("{API}/project/{}/version", encode(&card.id)))?;
            let list = versions.as_array().cloned().unwrap_or_default();
            let ours = game_version();
            list.iter()
                .find(|v| {
                    v["game_versions"]
                        .as_array()
                        .is_some_and(|g| g.iter().any(|v| v.as_str() == Some(ours.as_str())))
                })
                .or_else(|| list.first())
                .cloned()
                .ok_or_else(|| format!("{} has no file", card.title))?
        }
    };
    let number = pick["version_number"].as_str().unwrap_or_default().to_owned();
    let file = pick["files"]
        .as_array()
        .and_then(|files| files.iter().find(|f| f["primary"].as_bool() == Some(true)).or(files.first()))
        .ok_or_else(|| format!("{} has no file", card.title))?;
    let url = file["url"].as_str().ok_or("that file has no address")?;
    let name = file["filename"].as_str().unwrap_or("download.zip");
    let bytes = get_file(url, MAX_DOWNLOAD)?;
    let folder = home.join(dir);
    std::fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let file_name = format!("{}-{name}", card.slug_or_id());
    let path = folder.join(&file_name);
    std::fs::write(&path, &bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    record(
        home,
        &State {
            id: card.id.clone(),
            title: card.title.clone(),
            file: format!("{dir}/{file_name}"),
            version: number.clone(),
            kind: card.source.kind().to_owned(),
        },
    )?;
    Ok(Installed {
        file: format!("{dir}/{file_name}"),
        version: number,
    })
}

/// Installs one project: a pack's file, a Horizon mod through the registry, or a skin.
pub fn install(
    home: &Path,
    card: &Card,
    version: Option<&str>,
) -> Result<Installed, String> {
    match card.source {
        Source::Mods => install_mod(home, &card.id),
        Source::Packs | Source::Shaders => install_pack(home, card, version),
        Source::Skins => install_skin(home, card),
        Source::Installed => Err("this tab installs nothing".into()),
    }
}

/// Removes one installed project.
pub fn remove(home: &Path, card: &Card) -> Result<(), String> {
    match card.source {
        Source::Mods => remove_mod(home, &card.id),
        Source::Packs | Source::Shaders => remove_pack(home, &card.id),
        Source::Skins => remove_skin(home, &card.id),
        Source::Installed => remove_any(home, &card.id),
    }
}

/// Deletes an installed pack: its file, then its record.
pub fn remove_pack(home: &Path, id: &str) -> Result<(), String> {
    let state = read_state(home)?;
    let Some(entry) = state.iter().find(|e| e.id == id).cloned() else {
        return Ok(());
    };
    let path = home.join(&entry.file);
    if path.exists() {
        if path.is_dir() {
            std::fs::remove_dir_all(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        } else {
            std::fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        }
    }
    let left: Vec<State> = state.into_iter().filter(|e| e.id != id).collect();
    write_state(home, &left)
}

/// Removes whatever `id` is, whichever list it came from (the Installés tab).
fn remove_any(home: &Path, id: &str) -> Result<(), String> {
    let kind = read_state(home)?
        .into_iter()
        .find(|e| e.id == id)
        .map(|e| e.kind);
    match kind.as_deref() {
        Some("skin") => remove_skin(home, id),
        Some("mod") => remove_mod(home, id),
        Some(_) => remove_pack(home, id),
        None => remove_mod(home, id),
    }
}

/// The packs and skins this folder has installed, as records.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub id: String,
    pub title: String,
    /// The file, relative to the game folder.
    pub file: String,
    pub version: String,
    /// `pack`, `shader`, `skin` or `mod`.
    pub kind: String,
}

/// The ids this build refused to install, so the tab can say so instead of failing again.
pub fn blocked_ids(home: &Path) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(state_path(home)) else {
        return Vec::new();
    };
    let value: Value = match serde_json::from_str(&text) {
        Ok(value) => value,
        Err(_) => return Vec::new(),
    };
    value["blocked"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|id| id.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

/// Notes that `id` cannot be installed by this build (the registry's data and its package
/// disagree), so its card stops offering a button that cannot work.
pub fn mark_blocked(home: &Path, id: &str) -> Result<(), String> {
    let installed = read_state(home)?;
    let mut blocked = blocked_ids(home);
    if !blocked.iter().any(|known| known == id) {
        blocked.push(id.to_owned());
    }
    write_state_with(home, &installed, &blocked)
}

fn state_path(home: &Path) -> PathBuf {
    home.join(STATE)
}

pub fn read_state(home: &Path) -> Result<Vec<State>, String> {
    let path = state_path(home);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(format!("{}: {error}", path.display())),
    };
    let value: Value = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let entries = value["installed"].as_array().cloned().unwrap_or_default();
    Ok(entries
        .into_iter()
        .filter_map(|entry| {
            Some(State {
                id: entry["id"].as_str()?.to_owned(),
                title: entry["title"].as_str().unwrap_or_default().to_owned(),
                file: entry["file"].as_str()?.to_owned(),
                version: entry["version"].as_str().unwrap_or_default().to_owned(),
                kind: entry["kind"].as_str().unwrap_or("pack").to_owned(),
            })
        })
        .collect())
}

fn write_state(home: &Path, entries: &[State]) -> Result<(), String> {
    let blocked = blocked_ids(home);
    write_state_with(home, entries, &blocked)
}

fn write_state_with(home: &Path, entries: &[State], blocked: &[String]) -> Result<(), String> {
    let path = state_path(home);
    let list: Vec<Value> = entries
        .iter()
        .map(|e| {
            serde_json::json!({
                "id": e.id,
                "title": e.title,
                "file": e.file,
                "version": e.version,
                "kind": e.kind,
            })
        })
        .collect();
    let text = serde_json::to_string_pretty(&serde_json::json!({
        "installed": list,
        "blocked": blocked,
    }))
        .map_err(|e| e.to_string())?;
    let part = home.join(format!(".{STATE}.part"));
    std::fs::write(&part, text).map_err(|e| format!("{}: {e}", part.display()))?;
    std::fs::rename(&part, &path).map_err(|e| format!("{}: {e}", path.display()))
}

fn record(home: &Path, entry: &State) -> Result<(), String> {
    let mut list = read_state(home)?;
    list.retain(|e| e.id != entry.id);
    list.push(entry.clone());
    write_state(home, &list)
}

/// Downloads each card's picture once, into `marketplace-icons/`, and points the card at the local
/// file: the list then draws the project's own icon instead of an empty tile. `MAX_ICONS` bounds
/// one search's traffic; the next search fetches the rest.
pub fn fetch_icons(home: &Path, cards: &mut [Card]) -> usize {
    const MAX_ICONS: usize = 40;
    let mut got = 0;
    for card in cards.iter_mut() {
        // A skin carries its texture in `link`; a Modrinth or registry card carries a picture URL
        // in `icon` already.
        let address = if card.icon.is_empty() {
            card.link.clone()
        } else {
            card.icon.clone()
        };
        if !address.starts_with("https://") && !address.starts_with("http://") {
            continue;
        }
        if let Some(file) = cached(home, &address) {
            card.icon = file;
            continue;
        }
        if got >= MAX_ICONS {
            break;
        }
        if let Some(file) = fetch_image(home, &address) {
            card.icon = file;
            got += 1;
        }
    }
    got
}

/// Downloads `urls` into the icon cache, in order, and returns the local files that arrived.
pub fn fetch_images(home: &Path, urls: &[String], max: usize) -> Vec<String> {
    let mut out = Vec::new();
    for url in urls.iter().take(max) {
        if !url.starts_with("https://") && !url.starts_with("http://") {
            continue;
        }
        if let Some(file) = cached(home, url).or_else(|| fetch_image(home, url)) {
            out.push(file);
        }
    }
    out
}

/// The cache file an address already has, when it has one.
fn cached(home: &Path, address: &str) -> Option<String> {
    let name = format!("{:016x}.png", fnv(address));
    let path = home.join(ICON_CACHE).join(&name);
    path.exists().then(|| format!("{ICON_CACHE}/{name}"))
}

/// One picture into the cache, as its relative path.
fn fetch_image(home: &Path, address: &str) -> Option<String> {
    let name = format!("{:016x}.png", fnv(address));
    let folder = home.join(ICON_CACHE);
    let path = folder.join(&name);
    let bytes = get_file(address, 8 << 20).ok()?;
    crate::hud::decode_image_bytes(&bytes).ok()?;
    std::fs::create_dir_all(&folder).ok()?;
    std::fs::write(&path, &bytes).ok()?;
    Some(format!("{ICON_CACHE}/{name}"))
}

/// FNV-1a of an address: the picture's file name, so the same icon is fetched once.
fn fnv(text: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x1000_0000_01b3);
    }
    hash
}

/// Modrinth's cards, with what this folder has installed marked on them.
pub fn mark_installed(home: &Path, cards: &mut [Card]) {
    let installed = read_state(home).unwrap_or_default();
    for card in cards.iter_mut() {
        if let Some(entry) = installed.iter().find(|e| e.id == card.id) {
            card.installed = Some(entry.file.clone());
            // A skin's version is its own name: showing it twice says nothing.
            if card.source != Source::Skins && entry.version != card.title {
                card.installed_version = Some(entry.version.clone());
            }
        }
    }
}

/// Horizon's registry's mods, as cards of the Mods tab.
pub fn horizon_mods(home: &Path) -> Result<Vec<Card>, String> {
    let index = crate::mod_registry::load_index(home, &crate::mod_registry::location())?;
    let listings = crate::mod_registry::listings(&index, home);
    let blocked = blocked_ids(home);
    Ok(listings
        .into_iter()
        .map(|listing| {
            let project = index.project(&listing.id);
            let listing_id = listing.id.clone();
            Card {
                id: listing_id.clone(),
                slug: listing_id.clone(),
                title: listing.name,
                summary: listing.summary,
                author: listing.authors.join(", "),
                downloads: listing.downloads,
                follows: project.map(|p| p.stars).unwrap_or(0),
                updated: listing.published,
                published: project
                    .and_then(|p| p.versions.last().map(|v| v.published.clone()))
                    .unwrap_or_default(),
                icon: project
                    .and_then(|p| p.icon.clone())
                    .unwrap_or_default(),
                link: String::new(),
                source: Source::Mods,
                categories: listing.categories,
                license: listing.license,
                versions: project
                    .and_then(|p| p.versions.first().map(|v| v.game.clone()))
                    .into_iter()
                    .collect(),
                featured: false,
                installed: listing.installed.clone(),
                installed_version: listing.installed.clone(),
                latest: Some(listing.version),
                // A Horizon mod installs and removes inside the game; no launcher needed.
                removable: true,
                blocked: blocked.iter().any(|id| *id == listing_id),
            }
        })
        .collect())
}

/// The registry's page for one mod: its description, versions and the links it publishes.
pub fn mod_detail(home: &Path, card: &Card) -> Result<Detail, String> {
    let index = crate::mod_registry::load_index(home, &crate::mod_registry::location())?;
    let project = index
        .project(&card.id)
        .ok_or_else(|| format!("{} is not in the registry", card.title))?;
    let versions = project
        .versions
        .iter()
        .map(|v| VersionInfo {
            id: v.version.clone(),
            name: v.version.clone(),
            changelog: v.changelog.clone(),
            date: v.published.clone(),
            downloads: 0,
            game_versions: vec![v.game.clone()],
            loaders: vec!["horizon".to_owned()],
            channel: "release".to_owned(),
            files: vec![FileInfo {
                filename: v.file.name.clone(),
                url: String::new(),
                size: v.file.size,
                primary: true,
            }],
            dependencies: Vec::new(),
        })
        .collect::<Vec<_>>();
    Ok(Detail {
        body: project.description.clone(),
        gallery: project.screenshots.clone(),
        gallery_files: fetch_images(home, &project.screenshots, 4),
        categories: project.categories.clone(),
        followers: project.stars,
        downloads: project.downloads,
        license: project.license.clone(),
        published: project
            .versions
            .last()
            .map(|v| v.published.clone())
            .unwrap_or_default(),
        updated: project
            .versions
            .first()
            .map(|v| v.published.clone())
            .unwrap_or_default(),
        source_url: project.source.clone(),
        issues_url: project.source.clone(),
        wiki_url: String::new(),
        discord_url: String::new(),
        page_url: format!("{}/{}", crate::mod_registry::SITE, project.id),
        client_side: "required".to_owned(),
        server_side: "optional".to_owned(),
        game_versions: vec![crate::mod_registry::GAME.to_owned()],
        loaders: vec!["horizon".to_owned()],
        latest: project.versions.first().map(|v| v.version.clone()).unwrap_or_default(),
        versions,
    })
}

/// Installs a Horizon mod through the registry's own checked path (`horizon-mods/<id>.hmod`).
pub fn install_mod(home: &Path, id: &str) -> Result<Installed, String> {
    let index = crate::mod_registry::load_index(home, &crate::mod_registry::location())?;
    let done = crate::mod_registry::install(&index, home, id, &|url, max| {
        crate::mod_registry::download(url, max)
    })
    .map_err(|error| {
        // A package that carries `mod.wasm` while the registry calls it content is broken data,
        // not something the player can fix: say what it is, and stop offering it.
        if error.contains("mod.wasm") {
            let _ = mark_blocked(home, id);
            format!(
                "{id} : ce paquet contient du code (mod.wasm) que cette version du jeu refuse ({error}). Le registre doit être corrigé."
            )
        } else {
            error
        }
    })?;
    Ok(Installed {
        file: format!("{}/{id}.hmod", crate::mod_list::DIR),
        version: done.version,
    })
}

/// Removes a Horizon mod the marketplace installed: its file and its `mod-browser.json` record.
pub fn remove_mod(home: &Path, id: &str) -> Result<(), String> {
    let relative = format!("{}/{id}.hmod", crate::mod_list::DIR);
    let path = home.join(&relative);
    let _lock = horizon_mod_package::install_lock::lock_home(home)
        .map_err(|e| format!("cannot lock the mod browser in {}: {e}", home.display()))?;
    if path.exists() {
        std::fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    crate::mod_registry::forget_installed(home, id)
}

/// MineSkin's public gallery, live: the skins it hosts, newest first. Its own uuid cursor pages
/// through them. A skin's picture is `textures.minecraft.net`'s copy of the skin itself, so the
/// card shows a real face and Équiper needs no second request.
pub fn skin_gallery(after: Option<&str>, limit: u32) -> Result<Page, String> {
    let mut url = format!("{MINE_SKINS}/v2/skins?limit={limit}");
    if let Some(after) = after {
        url.push_str("&after=");
        url.push_str(&encode(after));
    }
    let value = get_json(&url)?;
    let list = value["skins"].as_array().cloned().unwrap_or_default();
    let cards: Vec<Card> = list
        .into_iter()
        .filter_map(|entry| {
            let uuid = entry["uuid"].as_str()?;
            let hash = entry["texture"].as_str()?;
            let short = entry["shortId"].as_str().unwrap_or(uuid);
            let name = entry["name"]
                .as_str()
                .filter(|name| !name.trim().is_empty())
                .map(str::to_owned)
                .unwrap_or_else(|| format!("Skin {short}"));
            Some(Card {
                id: uuid.to_owned(),
                slug: short.to_owned(),
                title: name,
                summary: String::new(),
                author: "MineSkin".to_owned(),
                downloads: entry["downloads"].as_u64().unwrap_or(0),
                follows: entry["views"].as_u64().unwrap_or(0),
                // Newest upload, as a date: the tab's own order.
                updated: entry["timestamp"]
                    .as_u64()
                    .map(stamp)
                    .unwrap_or_default(),
                published: String::new(),
                icon: String::new(),
                link: format!("https://textures.minecraft.net/texture/{hash}"),
                source: Source::Skins,
                categories: Vec::new(),
                license: String::new(),
                versions: Vec::new(),
                featured: false,
                installed: None,
                installed_version: None,
                latest: None,
                removable: true,
                blocked: false,
            })
        })
        .collect();
    Ok(Page {
        total: cards.len(),
        categories: Vec::new(),
        cards,
    })
}

/// One skin's own page: its picture, its views and downloads, and this folder's copy of it.
pub fn skin_detail(home: &Path, card: &Card) -> Result<Detail, String> {
    let mut detail = Detail {
        body: String::new(),
        gallery: Vec::new(),
        gallery_files: Vec::new(),
        categories: vec!["skin".to_owned()],
        followers: card.follows,
        downloads: card.downloads,
        license: String::new(),
        published: card.updated.clone(),
        updated: card.updated.clone(),
        page_url: String::new(),
        client_side: "required".to_owned(),
        server_side: "unsupported".to_owned(),
        game_versions: vec![crate::mod_registry::GAME.to_owned()],
        loaders: vec!["skin".to_owned()],
        ..Detail::default()
    };
    // A published skin answers with its own page; the local gallery has its file already.
    if card.installed.is_none() && !card.id.is_empty() {
        if let Ok(value) = get_json(&format!("{MINE_SKINS}/v2/skins/{}", encode(&card.id))) {
            detail.downloads = value["downloads"].as_u64().unwrap_or(detail.downloads);
            detail.followers = value["views"].as_u64().unwrap_or(detail.followers);
            detail.published = value["timestamp"]
                .as_u64()
                .map(stamp)
                .unwrap_or(detail.published);
            detail.updated = detail.published.clone();
            detail.page_url = value["shortId"]
                .as_str()
                .map(|short| format!("https://mineskin.org/{short}"))
                .unwrap_or_default();
        }
    }
    if let Some(url) = Some(card.link.clone()).filter(|url| !url.is_empty()) {
        detail.gallery = vec![url];
        detail.gallery_files = fetch_images(home, &detail.gallery, 1);
    }
    Ok(detail)
}

/// A Millisecond timestamp as a day, `2026-11-21`: what a card's `updated` says.
pub fn stamp(millis: u64) -> String {
    let day = millis / 1000 / 60 / 60 / 24;
    stamp_day(day as i64)
}

/// A Unix day count as `YYYY-MM-DD` (Howard Hinnant's civil-from-days).
pub fn stamp_day(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}

/// The skins list's address: `HORIZON_SKINS_LIST`, else [`SKINS_LIST`].
pub fn skins_url() -> String {
    std::env::var("HORIZON_SKINS_LIST")
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| SKINS_LIST.to_owned())
}

/// One skin by name, for the tab's search: Mineskin serves a 64×64 texture for any nickname.
pub fn skin_by_name(name: &str) -> Card {
    let name = name.trim().trim_start_matches('@').to_owned();
    Card {
        id: name.clone(),
        slug: name.clone(),
        title: name.clone(),
        summary: String::new(),
        author: "Mineskin".to_owned(),
        downloads: 0,
        follows: 0,
        updated: String::new(),
        published: String::new(),
        icon: String::new(),
        link: format!("{MINESKIN}/skin/{name}"),
        source: Source::Skins,
        categories: Vec::new(),
        license: String::new(),
        versions: Vec::new(),
        featured: false,
        installed: None,
        installed_version: None,
        latest: None,
        removable: true,
        blocked: false,
    }
}

/// Downloads a skin's 64×64 texture into `custom_skins/` and returns the file it wrote.
pub fn install_skin(home: &Path, card: &Card) -> Result<Installed, String> {
    let folder = home.join(CUSTOM_SKINS);
    std::fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let name = safe_name(&card.title);
    let path = folder.join(format!("{name}.png"));
    // A skin already in the folder is the same skin: no request, no rewrite.
    if path.exists() {
        return Ok(Installed {
            file: format!("{CUSTOM_SKINS}/{name}.png"),
            version: card.title.clone(),
        });
    }
    let address = if card.link.is_empty() {
        card.icon.clone()
    } else {
        card.link.clone()
    };
    let bytes = get_file(&address, 4 << 20)?;
    let (width, height) = crate::hud::decode_image_bytes(&bytes)
        .map(|(w, h, _)| (w, h))
        .map_err(|_| "that skin is not a PNG")?;
    if !(width == 64 || width == 128) || !(height == 32 || height == 64 || height == 128) {
        return Err(format!("that skin is {width}×{height}, not 64×64"));
    }
    std::fs::write(&path, &bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    record(
        home,
        &State {
            id: card.id.clone(),
            title: card.title.clone(),
            file: format!("{CUSTOM_SKINS}/{name}.png"),
            version: card.title.clone(),
            kind: "skin".to_owned(),
        },
    )?;
    Ok(Installed {
        file: format!("{CUSTOM_SKINS}/{name}.png"),
        version: card.title.clone(),
    })
}

/// Deletes a downloaded skin from `custom_skins/`.
pub fn remove_skin(home: &Path, id: &str) -> Result<(), String> {
    let mut deleted = false;
    if let Some(entry) = read_state(home)?.into_iter().find(|e| e.id == id)
        && entry.file.starts_with(CUSTOM_SKINS)
    {
        let path = home.join(&entry.file);
        if path.exists() {
            std::fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        }
        deleted = true;
    }
    // A skin the player dropped in `custom_skins/` has no record: its name is its file.
    if !deleted {
        let path = home.join(CUSTOM_SKINS).join(format!("{}.png", safe_name(id)));
        if path.exists() {
            std::fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        }
    }
    let left: Vec<State> = read_state(home)?
        .into_iter()
        .filter(|e| e.id != id)
        .collect();
    write_state(home, &left)
}

/// Every `.png` in `custom_skins/`: the player's own gallery, whatever put it there.
/// A skin's uuid is not a name: those cards read `Skin 25b6cbf6` instead.
fn pretty_skin(name: &str) -> String {
    let trimmed = name.trim_end_matches(['-', '.', ' ']);
    let hex = !trimmed.is_empty() && trimmed.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
    if hex && trimmed.len() >= 8 {
        format!("Skin {}", &trimmed[..8])
    } else {
        name.to_owned()
    }
}

pub fn gallery(home: &Path) -> Vec<Card> {
    let folder = home.join(CUSTOM_SKINS);
    let Ok(read) = std::fs::read_dir(&folder) else {
        return Vec::new();
    };
    let mut out: Vec<Card> = read
        .flatten()
        .filter(|entry| {
            entry
                .path()
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
        })
        .map(|entry| {
            let file = entry.file_name().to_string_lossy().into_owned();
            let name = file.trim_end_matches(".png").to_owned();
            Card {
                id: name.clone(),
                slug: name.clone(),
                title: pretty_skin(&name),
                summary: String::new(),
                author: String::new(),
                downloads: 0,
                follows: 0,
                updated: String::new(),
                published: String::new(),
                icon: String::new(),
                link: String::new(),
                source: Source::Skins,
                categories: Vec::new(),
                license: String::new(),
                versions: Vec::new(),
                featured: false,
                installed: Some(format!("{CUSTOM_SKINS}/{file}")),
                installed_version: None,
                latest: None,
                removable: true,
                blocked: false,
            }
        })
        .collect();
    out.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
    out
}

/// Everything this folder has installed, as cards of the Installés tab: the marketplace's own
/// records, the registry's installed mods and the player's `custom_skins/`.
pub fn installed_cards(home: &Path) -> Result<Vec<Card>, String> {
    let state = read_state(home)?;
    let mut out: Vec<Card> = Vec::new();
    for entry in state {
        let exists = home.join(&entry.file).exists();
        out.push(Card {
            id: entry.id.clone(),
            slug: entry.id.clone(),
            title: if entry.kind == "skin" {
                pretty_skin(&entry.title)
            } else {
                entry.title
            },
            summary: entry.file.clone(),
            author: String::new(),
            downloads: 0,
            follows: 0,
            updated: String::new(),
            published: String::new(),
            icon: if entry.kind == "skin" {
                entry.file.clone()
            } else {
                String::new()
            },
            link: String::new(),
            source: match entry.kind.as_str() {
                "skin" => Source::Skins,
                "mod" => Source::Mods,
                "shader" => Source::Shaders,
                _ => Source::Packs,
            },
            categories: Vec::new(),
            license: String::new(),
            versions: Vec::new(),
            featured: false,
            installed: exists.then_some(entry.file.clone()),
            // A skin carries no version worth showing.
            installed_version: (entry.kind != "skin").then(|| entry.version.clone()),
            latest: None,
            removable: true,
            blocked: false,
        });
    }
    // The registry's mods, which the launcher and this game both install.
    if let Ok(index) = crate::mod_registry::load_index(home, &crate::mod_registry::location()) {
        for listing in crate::mod_registry::listings(&index, home) {
            if listing.installed.is_some() && !out.iter().any(|c| c.id == listing.id) {
                out.push(Card {
                    id: listing.id.clone(),
                    slug: listing.id.clone(),
                    title: listing.name,
                    summary: listing.summary,
                    author: listing.authors.join(", "),
                    downloads: listing.downloads,
                    follows: 0,
                    updated: listing.published.clone(),
                    published: String::new(),
                    icon: index
                        .project(&listing.id)
                        .and_then(|p| p.icon.clone())
                        .unwrap_or_default(),
                    link: String::new(),
                    source: Source::Mods,
                    categories: listing.categories,
                    license: listing.license,
                    versions: Vec::new(),
                    featured: false,
                    installed: listing.installed.clone(),
                    installed_version: listing.installed.clone(),
                    latest: Some(listing.version),
                    removable: true,
                    blocked: false,
                });
            }
        }
    }
    // Skins the player put there themselves, without the marketplace.
    for card in gallery(home) {
        if !out.iter().any(|c| c.installed == card.installed) {
            out.push(card);
        }
    }
    out.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
    Ok(out)
}

/// Asks each installed pack or shader for its newest version: `(project id, version number)`.
/// A project the service no longer knows is skipped.
pub fn check_updates(home: &Path) -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::new();
    for entry in read_state(home)? {
        if entry.kind != "pack" && entry.kind != "shader" {
            continue;
        }
        let Ok(versions) = get_json(&format!("{API}/project/{}/version", encode(&entry.id))) else {
            continue;
        };
        let ours = game_version();
        let list = versions.as_array().cloned().unwrap_or_default();
        let pick = list
            .iter()
            .find(|v| {
                v["game_versions"]
                    .as_array()
                    .is_some_and(|g| g.iter().any(|v| v.as_str() == Some(ours.as_str())))
            })
            .or_else(|| list.first());
        if let Some(number) = pick.and_then(|v| v["version_number"].as_str()) {
            out.push((entry.id.clone(), number.to_owned()));
        }
    }
    Ok(out)
}

/// A file name from a skin's name: letters, digits, `-` and `_`, no path.
fn safe_name(name: &str) -> String {
    let mut out: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' })
        .collect();
    while out.contains("--") {
        out = out.replace("--", "-");
    }
    let out = out.trim_matches('-').to_owned();
    if out.is_empty() { "skin".to_owned() } else { out }
}

/// A skin's 64×64 RGBA, decoded, for the gallery's preview and for wearing it.
pub fn skin_pixels(home: &Path, card: &Card) -> Option<(u32, u32, Vec<u8>)> {
    let file = card.installed.as_ref()?;
    crate::hud::decode(&home.join(file)).ok()
}

/// `1234` → `1.2k`, `1234567` → `1.2M`, as a card's footer shows a download count.
pub fn downloads_text(count: u64) -> String {
    match count {
        0 => String::new(),
        1..=999 => count.to_string(),
        1_000..=999_999 => format!("{:.1}k", count as f64 / 1_000.0),
        _ => format!("{:.1}M", count as f64 / 1_000_000.0),
    }
}

/// A byte count as a file size, `1.4 Mo`.
pub fn size_text(bytes: u64) -> String {
    match bytes {
        0 => String::new(),
        1..=1023 => format!("{bytes} o"),
        1_024..=1_048_575 => format!("{:.0} Ko", bytes as f64 / 1024.0),
        _ => format!("{:.1} Mo", bytes as f64 / 1_048_576.0),
    }
}
