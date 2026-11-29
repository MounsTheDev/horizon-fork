# Marketplace

The main menu's **Marketplace** row (`Mode::Marketplace`, `crates/horizon-client/src/marketplace/`)
opens a full screen: a rail of five tabs, a search field, sorts, category pills and a grid of
cards, each card opening a **project page** of its own. Nothing here costs anything: every card
reads **Installer**, then **Installé** / **Supprimer**. There is no price, no currency, no cart
anywhere.

## The five tabs, and where each one's content comes from

| Tab | Source | Installs into | Actually runs |
| --- | --- | --- | --- |
| **Mods** | Horizon's registry (`mod_registry`, the signed `index.json`) | `horizon-mods/<id>.hmod` | yes — after the mod is turned on in Options → Mods |
| **Ressources** | Modrinth v2, `project_type:resourcepack` | `resourcepacks/` | yes, next pack reload |
| **Shaders** | Modrinth v2, `project_type:shader` | `shaderpacks/` | yes, when a shader pack is selected |
| **Skins** | MineSkin's live public gallery (`api.mineskin.org/v2/skins`, pages of 24) and Mineskin by nickname; `custom_skins/` on disk first | `custom_skins/<name>.png` | yes — **Équiper** writes it as a resource pack and wears it |
| **Installés** | `marketplace.json` (what this game put on disk), the registry's installed mods, and `custom_skins/` | — (it is the library) | — |

The **Installés** tab is the library: everything this marketplace installed, in one place, with
its kind, its version and a single button that removes it. **Mises à jour** asks Modrinth for each
pack's and shader's current version and puts a **MAJ** badge on the cards that are behind.

Beneath the tabs: a search field (Enter re-runs the query against the service), four sorts
(*Populaires*, *Suivis*, *Récents*, *À jour*), a **Ma version** pill that keeps only projects that
name this game's version, and the tab's own categories as pills. The grid shows 2 to 5 columns
depending on the window; **Charger plus** pages the service twenty at a time.

**Why Mods is Horizon's registry and not Modrinth.** A Modrinth mod is a JVM `.jar` for
Fabric/Forge: this engine has no JVM, no `ClassLoader`, no `fabric.mod.json`. Horizon's mods are
`.hmod` content packages and native code mods, loaded by `horizon-mod-host`. A tab that downloaded
jars into a folder nothing reads would be a button that lies, so the Mods tab lists exactly what
this game can install and run.

## Files

- `marketplace/mod.rs` — the state (`Market`), the routes (`Route::Browse` / `Route::Detail`), the
  tabs, the sorts, the workers, and the two geometries: `Frame` (catalogue) and `DetailFrame`
  (project page). One geometry per screen serves both the drawing and `hit()`.
- `marketplace/catalog.rs` — every network and disk job: Modrinth search/project/versions/download,
  MineSkin skins, the registry mods, `marketplace.json` (what is installed), `custom_skins/`
  gallery, update checks. `AGENT` is the explicit User-Agent both services' rules ask for.
- `marketplace/ui/mod.rs` — the catalogue: page frame, rail of tabs, search well with its caret,
  sort and category pills, the card grid (cover, icon or initial, badges, name, author ·
  category, downloads, action), the empty and loading states, the foot and the scroll bar.
- `marketplace/ui/detail.rs` — the project page: crumb and back, hero (tile, name, author,
  licence, category chips, stats, install button, link to the project's page), the body (first
  gallery shot, thumbnails, the description, the changelog) and the side panel (details rows, game
  versions, every version with its own *Installer*).
- `marketplace/ui/pictures.rs` — icons and pictures: each downloaded PNG is resampled to the
  64×64 an atlas slot holds and patched into `WORLD_ICON_SLOTS`, then drawn as a sprite.
- `marketplace/markdown.rs` — a small CommonMark reader for project descriptions (headings,
  paragraphs, lists, quotes, code, rules, tables, links and images as their text), with its own
  tests. Descriptions are wrapped once per width and cached.

## The project page

A card opens `Route::Detail`: a full screen, not a modal, with a breadcrumb and a back button —
**Escape** steps back to the catalogue, and the close button leaves the marketplace. The page is
fetched on a worker (`/project/{id}`, `/project/{id}/version`); while it loads the hero and the
body already draw what the card knew.

Every version in the list can be installed on its own where that makes sense: any version of a
resource pack or a shader, and the newest of a registry mod (a `.hmod` is the whole mod, so an
older row would install the same file). The row then reads **Installé**.

Nothing on the draw path touches the network or the disk: a search, an install and a removal each
run on a worker thread, and `Market::tick()` (called once per frame by the title draw) takes what
one finished — the same shape as the mod browser and the social hub.

## Where it plugs into the screens we already have

- **Main menu** → the Marketplace row opens this screen (`title.rs`, `(Mode::Main, Some(21))`).
- **Profil** → « Changer de skin » opens this screen on its Skins tab (`social_hub::Ask::Skins`),
  so the profile's gallery is the tab: the player's own `custom_skins/` first, then the published
  ones.
- The in-game *Options → Mods → Browse mods* screen is untouched, and `Action::Marketplace` still
  reaches it from inside a world.

## The icons, and why they are not a run-time patch

`ui_icons::sheet()` is rasterized **into the atlas's own pixels** when the atlas is built
(`hud.rs`, right after the shelves are placed). It used to be pushed as an atlas patch on the
first frame that drew an icon, and that patch died with the texture: a renderer made again (the
boot screen's, a lost device, another window) is handed `atlas.pixels()`, which never had it. The
symptom was icons that showed for a second and were never seen again.

A card's picture is downloaded once into `marketplace-icons/` (`catalog::fetch_icons`) and every
card resamples it to the 64×64 an atlas slot holds: registry icons are 128×128, Modrinth's up to
512. Slots are handed out in list order, so two cards never share one. Gallery shots and skins go
through the same path, capped at 8 MiB an image.

## Mods that cannot install

The registry's index and its packages can disagree: `zoom` ships a `mod.wasm` while its index entry
claims no code, so the engine refuses the package ("mod.wasm is not a valid shared group member").
The marketplace cannot fix that data, so it names it — and remembers it in `marketplace.json`'s
`blocked` list, where the card then reads **Indisponible** instead of offering a button that cannot
work.

## The same popup, in the settings

*Paramètres* has a **Mods** pill beside *Packs de shaders* and *Packs de ressources*: the same glass
popup, listing `horizon-mods/*.hmod` with each package's own icon, version and toggle. A toggle
writes `horizon-mods.txt` (`ModList`), which is what the next start loads.

## Honest gaps, still open

1. **Per-world mod selection** (spec 3B). Horizon loads its mods once, at start: a world cannot
   change what the process loaded. The list itself is now toggleable (Paramètres → Mods), and the
   same file is what a world's next start reads; what is still missing is the button inside
   *Create World → Plus*.
2. **The join handshake** (spec 4). The missing-mods popup exists for worlds, which carry their
   mod list in `level.dat`. A server or a friend's world would have to send its mod ids in a packet
   first: that is a `horizon-protocol` change on both ends (server and client), and it can only be
   proven with two real peers — it is not something this screen can fake.
3. **Microsoft skin upload.** Horizon's account is its own (GoTrue + the friends relay), not a
   Microsoft one, so there is no `Bearer` token for `api.minecraftservices.com`. Équiper is the
   local path, and it is the one that works here.

## Comptes, et un dossier = un joueur

The launch gate (`account_gate`) writes `<game folder>/session.json`; the hub reads it through
`social_hub::reload_session`, which also names the profile after the account and publishes the
profile's public key to the account server (what "add a friend by pseudo" looks up). Signing in
also clears `account-skipped.txt`, so a marker left by "play without an account" can never hide the
account again.

Everything a player owns lives **beside that game folder**:

| | Where | One per |
| --- | --- | --- |
| account | `session.json` | folder |
| skin, pseudo | `profile.json`, `profile-card.txt` | folder |
| friends | `roster.json` | folder |
| worlds | `saves/` | folder |
| settings, packs, mods | `options.txt`, `resourcepacks/`, `horizon-mods/` | folder |

So two accounts are two folders: `~/run-horizon-player.sh 1` and `2` (the *Horizon 1* / *Horizon 2*
shortcuts) give each player its own worlds, settings, skin and friends, sharing only the
read-only resources and one relay on `127.0.0.1:7000`.
