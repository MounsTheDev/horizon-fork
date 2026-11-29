# Horizon — Dossier complet du fork souverain (pour la prochaine IA)

> **Dernière mise à jour :** 2026-11-17
> **Dépôt :** `C:\Users\Administrator\Documents\mc-rust\horizon-src` (fork de `horizon-rust/horizon`, branche `main`, HEAD `c07bfa7`)
> **Machine de build :** Windows, Git Bash, RAM **7,5 Go**, contrainte disque **~15 Go**.
> **Ce document** décrit TOUT ce qui a été construit, comment compiler/lancer, le plan (Étape 1 faite, Étape 2 Android à venir) et les pièges connus. Objectif : qu'un nouvel agent puisse reprendre sans rien redécouvrir.

---

## 0. TL;DR — état actuel

- **Étape 1 : TERMINÉE et testée.** Un `.exe` Windows fonctionne, **sans aucun compte Microsoft/Xbox/Mojang** (profil souverain local), avec un menu **Amis** natif (code ami, copie, ajout, liste, présence temps réel, rejoindre) et un bouton **« Ouvrir en ligne »** (menu pause) qui publie le statut « En partie sur [Monde] » + code de session.
- **Étape 2 : NON COMMENCÉE.** Portable Android (APK) + UI tactile. À démarrer **uniquement après validation utilisateur** de l'Étape 1.
- Binaire final : `C:/Users/Administrator/Documents/mc-rust/horizon-src/target/release/horizon-official.exe` (~218 Mo).
- Relais : `target/release/horizon-relay.exe` (~24 Mo).
- Ressources jeu préparées : `C:/Users/Administrator/AppData/Roaming/horizon-launcher/versions/nightly-2026-11-13-9f42064/.local/horizon-client/26.3` (642 Mo, **patché** — voir §10).
- Profil souverain créé au 1er lancement : `%APPDATA%\horizon\profile.json` (dossier = répertoire de travail du process).

---

## 1. Objectif du fork

Faire un fork open‑source **indépendant de Microsoft/Mojang**, avec :
1. **Zéro authentification Microsoft/Xbox/Mojang** → identité locale souveraine (`profile.json` : pseudo éditable, UUID v4, paire de clés Ed25519).
2. **Menu Amis natif** dans l'écran Multijoueur (style vanilla) : code ami basé sur la clé publique, bouton copier, ajout/recherche, roster persistant (`friends.json`), présence temps réel via relais, bouton **Rejoindre** en un clic.
3. **« Ouvrir en ligne »** (remplace « Ouvrir en LAN » dans le menu pause) : options *Amis uniquement* / *Sur invitation*, en réutilisant `horizon-friends` (hole‑punching + relais de secours).
4. **Étape 2 (plus tard)** : cross‑play PC ↔ Android, APK + UI tactile, système d'amis intégré.

**Contraintes utilisateur respectées :**
- Workflow strictement séquentiel : l'Étape 1 doit être compilée/testée avant tout code Android.
- Architecture pensée pour la portabilité Android dès maintenant.
- **Ne jamais committer d'assets propriétaires** extraits des `.jar` officiels ; uniquement les ressources préparées localement.
- UI via widgets natifs uniquement (`Row`, `Page`, `ui.rs`/`widgets.rs`) → look vanilla pixel‑perfect.
- L'utilisateur parle **français** ; les livraisons finales (chemins, instructions de test) doivent être en français.

---

## 2. Environnement machine

| Élément | Valeur |
|---|---|
| OS | Windows (Git Bash / MSYS2) |
| RAM | **7,5 Go total** → builds release LTO = OOM LLVM. Voir §6. |
| Disque | garder `target/` **< 15 Go**, espace libre ~12–14 Go |
| Toolchain | Rust **1.100.0**, cible `x86_64-pc-windows-gnu` |
| Linker | `/c/msys64/mingw64/bin` (à ajouter au PATH) |
| Node.js | `/c/Program Files/nodejs/node` (pas de `python` système utilisable pour patcher — utiliser Node/`edit`/`sed`) |
| JDK / Java | runtime inclus dans la version lancée (nécessaire à `horizon-prepare`) |
| Préfixe PATH builds | `export PATH="$HOME/.cargo/bin:/c/msys64/mingw64/bin:$PATH"` |

**Disque/mémoire — règles :**
- Variables d'env **OBLIGATOIRES** pour le build release (sinon OOM/disque plein) :
  ```sh
  CARGO_PROFILE_RELEASE_LTO=false \
  CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 \
  CARGO_BUILD_JOBS=3 \
  CARGO_INCREMENTAL=0 \
  cargo build --release -p horizon-official --bin horizon-official
  ```
  (le binaire atterrit quand même dans `target/release/`).
- **Jamais deux builds cargo en parallèle** (contention de verrou).
- Espace libre : `powershell -NoProfile -Command "[math]::Round((Get-PSDrive C).Free/1GB,2)"`.
- Tuer un build bloqué : `powershell -NoProfile -Command "Get-Process rustc,cargo,horizon-relay -ErrorAction SilentlyContinue | Stop-Process -Force"`.
- Un build release complet ≈ **36–96 min** selon ce qui recompile. Modifier les fichiers de langue (`include_str!` dans `horizon-client-core`) déclenche une recompilation large (~36–45 min).

---

## 3. Vue d'ensemble de l'architecture (crates utiles)

Le fork est un **workspace Cargo** (rust-version 1.95, edition 2024). Crates créés/modifiés par le fork :

| Crate | Rôle |
|---|---|
| `crates/horizon-profile` | **(nouveau)** Identité souveraine : `profile.json`, UUID v4, clé Ed25519, `friend_code()`, `parse_friend_code`, `set_name`. |
| `crates/horizon-roster` | **(nouveau)** Liste d'amis : `friends.json`, `Bond` (Sent/Received/Friends), `Status`, `Roster` (ajout, acceptation, suppression, ordre, recherche). |
| `crates/horizon-friends-ui` | **(nouveau)** Page Amis (`Place::Title`) + hooks : charge profil/roster, démarre la présence, publie le statut, gère l'UI. |
| `crates/horizon-friends` | **Existant** (réutilisé) : `presence.rs` (message signé), `wire.rs` (protocole), `presence_client.rs` (client `PresenceClient`). |
| `crates/horizon-relay` | **Existant** (réutilisé) : sert le relais de présence + hole‑punching. |
| `crates/horizon-hooks` | **Modifié** : ajout du hook `sharing(Option<(&str,&str)>)` + variantes `Row` natives (Value/FieldButton/ListRow/ListBox). |
| `crates/horizon-client` | **Modifié** : écran liste natif dans `multiplayer/page.rs`, nom souverain, « Ouvrir en ligne », bouton Amis. |
| `crates/horizon-official` | **Modifié** : enregistre `horizon-friends-ui` (PARTS + PAGES). |

Autres crates du moteur (non modifiés) : `horizon-client-lib`, `horizon-client-render` (wgpu 30, pas d'egui), `horizon-world`, `horizon-client-core` (langue), `horizon-protocol`, `horizon-server`, etc.

---

## 4. Étape 1 — détail de chaque brique

### 4.1 `horizon-profile` — identité souveraine (nouveau)

Fichier : `crates/horizon-profile/src/lib.rs` (~464 lignes, 7 tests passent).

- **`profile.json`** (dans le *game_dir* = répertoire de travail du process) :
  ```json
  { "name": "Player95968", "uuid": "<uuid v4 canonique>", "secret_key": "<hex, graine Ed25519>" }
  ```
  Fichier malformé → remplacé, l'ancien conservé en `profile.json.bad`.
- API : `Profile::load_or_create(dir)`, `name()`, `set_name(&str)` (valide + sauve), `uuid()`, `public_key() -> [u8;32]`, `sign(&[u8]) -> [u8;64]`, `friend_code()`, `Profile::from_seed_for_tests`.
- **`validate_name`** : non vide, ≤ **16** caractères, ASCII alphanumérique + `_`/`-` uniquement.
- **Code Ami (`friend_code`)** : `"HC"` + 26 symboles **Crockford base32** de la clé publique, groupés par 4 → ex. `HCB63C-KJGP-ZJF1-...-NJ50` (~60 caractères). `parse_friend_code` tolère tirets/espaces/casse.
- **Zéro réseau** : ce crate ne parle à rien.

### 4.2 `horizon-roster` — liste d'amis (nouveau)

Fichier : `crates/horizon-roster/src/lib.rs` (~508 lignes, 7 tests passent).

- **`friends.json`** : `{ "friends": [ Friend… ] }`, `Friend { key (hex), name, bond, since }`.
- Enums : `Bond::{Sent, Received, Friends}`, `Status::{Unknown, Online, InWorld{world, code:Option<String>}, Offline}`.
- `Status::describe()` → `StatusLine::{Online, InWorld(world), Offline, Lookup}` ; `Status::joinable() -> Option<&str>` (le code si rejoignable).
- `Roster` : `load(dir)`, `add_request(code, own_key, now)`, `note_incoming`, `accept(key)`, `remove(key)`, `set_status(key, status)`, `friends()` (itérateur d'`Entry { friend, status }`), `display_order()`, `save()`.

### 4.3 Présence temps réel (réutilise `horizon-friends`)

- **Protocole** (`crates/horizon-friends/src/wire.rs`) — messages JSON sur TCP :
  ```
  -> {"op":"presence","v":1,"key":"<64 hex>","sig":"<128 hex>","name":"Alice","status":{...}}
  <- {"op":"presence_ok"}
  -> {"op":"watch","keys":["<64 hex>", ...]}
  <- {"op":"seen","entries":[{"key":"...","name":"...","status":{...}}]}   // absent = hors ligne
  ```
- **Signature** : `announce_message(key, name, &Presence)` (concatène key hex + nom + statut) signé Ed25519. Le relais **vérifie** la signature → impossible d'usurper une identité ; retire l'entrée à la déconnexion.
- **`crates/horizon-friends/src/presence.rs`** : `Presence::{Online, InWorld{world, code}}`, `Seen`, `key_hex`/`key_bytes`, `announce_message`.
- **`PresenceClient`** (`presence_client.rs`, ~229 lignes) : `start(relay, key, sig, name, presence, watching)`, `set_status(presence)`, `watch(keys)`, `status_of(key)`, `snapshot() -> HashMap<hex, Seen>`, `stop()`.
- **Bug corrigé (keepalive)** : le client envoie `Watch` **toujours** (même vide) toutes les 500 ms ; sinon le relais ferme la connexion après `first_line` (10 s). Commentaire explicite dans le code.

### 4.4 `horizon-friends-ui` — la page Amis (nouveau)

Fichier : `crates/horizon-friends-ui/src/lib.rs` (~578 lignes).

- Page `Place::Title`, `PAGE_ID = "horizon.friends"`, `TITLE = "horizon.friends.title"`.
- **Indices de lignes stables** (pour router les `Act`) :
  ```rust
  mod row { NAME = 1; CODE = 2; ADD = 5; FRIENDS = 9; }  // ami i = FRIENDS + i
  ```
- **Disposition `rows()`** :
  0. `Heading("horizon.friends.profile")`
  1. `NAME` : si *renommage* → `FieldButton` (champ + « Enregistrer »), sinon `Value(pseudo, Some("horizon.friends.rename"))`
  2. `CODE` : `Value(short_code, Some("horizon.friends.copy"|"horizon.friends.copied"))`
  3–4. `Space(2)`, `Heading("horizon.friends.add")`
  5. `ADD` : `FieldButton` (champ d'ajout + « Ajouter »)
  6–8. `Space(2)`, `Heading("horizon.friends.list")`, `ListBox`
  9+. `ListRow` par ami : nom + statut coloré + bouton Rejoindre/Accepter/En attente + bouton X (Supprimer)
- **Statuts/couleurs** : InWorld = vert `rgb(85,255,85)` + `in_world(world)` ; Online = vert clair `rgb(150,230,150)` ; Offline = gris `rgb(160,160,160)` ; Unknown = gris sombre.
- **`short_code()`** : `HCMHMZ-35N4-…-NJ50` (2 premiers groupes + … + dernier) sur **une** ligne. **Copier** met toujours le code **complet**.
- **Copié ! pendant 2 s** : `copied_until = now + 2 s`, le bouton Copier affiche la clé `horizon.friends.copied`.
- **Renommage** : clic « Modifier pseudo » → `renaming=true` (champ prérempli du pseudo courant) → « Enregistrer » appelle `Profile::set_name`.
- **Hooks** : `started()` charge profil+roster et démarre `PresenceClient` ; `sharing(Some((world, code)))` → `publish_status(InWorld{world, code})` ; `sharing(None)` → `Online`.
- **Relais par défaut** : `127.0.0.1:7000` (override build `HORIZON_RELAY_DEFAULT`, env `HORIZON_RELAY`, ou `friendsRelay=<host:port>` dans `horizon.txt`).
- **⚠️ `copy_to_clipboard` = Windows uniquement** (`cmd /C clip`) ; **sous Linux = no‑op** (à corriger avec `wl-copy`/`xclip`/`xsel` — voir §11).

### 4.5 Hook `sharing` (`crates/horizon-hooks/src/lib.rs`)

- Trait : `fn sharing(&self, _shared: Option<(&str, &str)>) {}` (world, code) — ligne ~49.
- Engine : `pub fn sharing(shared: Option<(&str,&str)>)` avec `static SHARING: Mutex<Option<(String,String)>>` pour ne notifier qu'au changement — ~ligne 286–304.

### 4.6 Nom souverain dans le moteur

- `crates/horizon-client/src/offline_name.rs` : `pub fn profile_name(dir) -> Option<String>` lit le `name` de `profile.json`.
- `crates/horizon-client/src/game/runtime/launch_options.rs` : `Options::player_name()` préfère `profile_name(&dir)` au `horizon-player.txt`. → le pseudo affiché vient du profil souverain.

### 4.7 « Ouvrir en ligne » (menu pause)

- `crates/horizon-client/src/game/interface/screens.rs` : `pause_rows()` ajoute `("horizon.friends.open_online", 16)` quand `has_singleplayer_server() && friends.is_none()` (~ligne 557) ; le clic `16 => self.set_screen(Screen::Friends)` (~ligne 530).
- Publication du statut : `crates/horizon-client/src/game/network/friends.rs` appelle `horizon_hooks::engine::sharing(Some((&world, code)))` sur `HostEvent::Code` (~ligne 168), et `sharing(None)` à l'arrêt / fermeture LAN (~124, ~139).

### 4.8 Écran liste natif (`crates/horizon-client/src/multiplayer/page.rs`)

Le formulaire générique `Form` a **deux dispositions** :
- **Formulaire empilé** (Join a Friend, etc.) — comportement historique inchangé (testé).
- **Écran liste** (page Amis), activé dès qu'une ligne `Value`/`FieldButton`/`ListRow`/`ListBox` apparaît. Il redessine : titre en haut, bandeau profil, barre d'ajout, **encadré sombre bordé centré** (`batch.fill` + bordure), lignes d'amis, et bouton `Terminé` centré en pied (`gui.done`).
- Colonne : largeur `clamp(200, 330)`, centrée. Géométrie **unique** (`list_screen()`) partagée par `buttons()`/`draw()`/`click()` pour que dessin, boutons et clics concordent.
- `Form::reconcile()` : quand la page change la *forme* de ses champs (renommage ajoute/retire un champ), il réconcilie les textes **par `label`** pour ne rien perdre. Appelé dans les méthodes `&mut` (`click`, `focused_text`, `tab_dir`).
- IDs boutons : `FIRST = 100` + incrément ; bouton « quitter » = `50` (Done) / `57` (Cancel).

### 4.9 Clés de langue

Fichiers : `crates/horizon-client/assets/horizon/lang/en_us.json` et `fr_fr.json` (bundlés via `include_str!` dans `horizon-client-core/src/lang.rs` → **modifier ces fichiers force une recompilation large**).

Clés ajoutées/modifiées (FR = cible) :
```
horizon.friends.title            "Amis"
horizon.friends.button           "Amis"        (bouton de l'écran Multijoueur)
horizon.friends.profile          "Mon profil"
horizon.friends.rename           "Modifier pseudo"
horizon.friends.save             "Enregistrer"
horizon.friends.name_field       "Votre pseudo"
horizon.friends.copy             "Copier"
horizon.friends.copied           "Copié !"
horizon.friends.add              "Ajouter un ami"
horizon.friends.add_field        "Entrer un pseudo ou un Code Ami..."
horizon.friends.add_button       "Ajouter"
horizon.friends.list             "Mes amis"
horizon.friends.empty            "Aucun ami ajouté pour le moment"
horizon.friends.join             "Rejoindre"
horizon.friends.accept           "Accepter"
horizon.friends.pending          "En attente"
horizon.friends.remove           "X"
horizon.friends.status.online    "En ligne"
horizon.friends.status.in_world  "En partie sur %s"
horizon.friends.status.offline   "Hors ligne"
horizon.friends.status.lookup    "Recherche..."
horizon.friends.open_online      "Ouvrir en ligne"       (déjà présent)
```
- `gui.done` = « Terminé » vient des **ressources du pack** (`assets/minecraft/lang/fr_fr.json`), pas du crate.
- Toute clé absente s'affiche **brute** → c'était la cause du défaut n°1 (corrigé).

### 4.10 Câblage `horizon-official`

`crates/horizon-official/src/lib.rs` :
- `PARTS: [&dyn Hooks; 6]` inclut `&horizon_friends_ui::HOOKS`.
- `PAGES: [&dyn pages::Page; 2] = [&horizon_friends_ui::PAGE, &horizon_discord::SECTION]`.
- `Cargo.toml` : dépendance `horizon-friends-ui`.

Le bouton **Amis** existe déjà sur l'écran Multijoueur (`crates/horizon-client/src/multiplayer.rs`, id **48**, ligne ~715) et ouvre `Place::Title` → notre page. `gui.friends.open.narration`/tooltip côté écran titre (id 5) fonctionne aussi.

---

## 5. Fichiers créés / modifiés (liste exhaustive)

**Créés :**
- `crates/horizon-profile/{Cargo.toml,src/lib.rs}`
- `crates/horizon-roster/{Cargo.toml,src/lib.rs}`
- `crates/horizon-friends-ui/{Cargo.toml,src/lib.rs}`
- `FORK-NOTES.md` (ce document)

**Modifiés :**
- `Cargo.toml` (workspace : +3 membres)
- `crates/horizon-hooks/src/lib.rs` (hook `sharing`)
- `crates/horizon-hooks/src/pages.rs` (variantes `Row` natives : `Value`, `FieldButton`, `ListRow`, `ListBox` + constructeurs `Row::value`, `Row::field_button`, `Row::list_row`, `.in_world()`, `.action()`, `.removable()`)
- `crates/horizon-client/src/multiplayer/page.rs` (écran liste natif + `reconcile` + `fit_text`)
- `crates/horizon-client/src/game/interface/screens.rs` (« Ouvrir en ligne »)
- `crates/horizon-client/src/game/network/friends.rs` (publication `sharing`)
- `crates/horizon-client/src/game/network/friends/screen.rs` (bascule visibilité)
- `crates/horizon-client/src/game/runtime/launch_options.rs` (nom souverain)
- `crates/horizon-client/src/offline_name.rs` (`profile_name`)
- `crates/horizon-client/src/game.rs` (rien de critique — vérif. hooks started)
- `crates/horizon-client/src/multiplayer.rs` (bouton Amis existant, constantes de liste)
- `crates/horizon-client/assets/horizon/lang/{en_us,fr_fr}.json` (clés §4.9)
- `crates/horizon-friends/src/{presence.rs,wire.rs,presence_client.rs}` (protocole présence + keepalive)
- `crates/horizon-relay/*` (présence vérifiée par signature)
- `crates/horizon-official/{Cargo.toml,src/lib.rs}` (enregistrement)

---

## 6. Compilation

### Windows (cette machine) — commande exacte
```sh
cd /c/Users/Administrator/Documents/mc-rust/horizon-src
export PATH="$HOME/.cargo/bin:/c/msys64/mingw64/bin:$PATH"
CARGO_PROFILE_RELEASE_LTO=false \
CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 \
CARGO_BUILD_JOBS=3 \
CARGO_INCREMENTAL=0 \
cargo build --release -p horizon-official --bin horizon-official
```
→ sortie : `target/release/horizon-official.exe` (~218 Mo).
Le relais : `cargo build --release -p horizon-relay` → `target/release/horizon-relay.exe`.

Vérifs rapides d'un crate isolé (feedback avant gros build) :
```sh
cargo check -p horizon-hooks
cargo check -p horizon-friends-ui
```

### Linux (développement à 100 % possible — c'est même la plateforme CI principale)
D'après `CONTRIBUTING.md` : Rust stable, Python 3.11+, **JDK 25**, git ≥ 2.38, et `libasound2-dev libudev-dev`.
```sh
cargo run --release -p horizon-prepare -- --prepare --server-jar ~/Downloads/server.jar
cargo run --release -p horizon-client
```
Ou via Nix (`flake.nix`, `nix/`) : `nix develop` puis les mêmes commandes. CI sur `ubuntu-24.04`/runners self-hosted linux ; builds `linux-x86_64`, `linux-musl` + serveur Linux. **Plus de code `cfg(target_os="linux")` (71 fichiers) que Windows (19)**. Manettes : evdev/libudev ; rendu wgpu = Vulkan/GL natif.

---

## 7. Exécution

```sh
# Client (doit recevoir --resources)
./target/release/horizon-official.exe \
  --resources "C:/Users/Administrator/AppData/Roaming/horizon-launcher/versions/nightly-2026-11-13-9f42064/.local/horizon-client/26.3"
```
- Dossier de travail = *game_dir* où sont écrits `profile.json`, `options.txt`, `logs/`, `saves/`, etc. (par défaut = CWD du process). Recommandé : `C:\Users\Administrator\AppData\Roaming\horizon`.
- Tests internes utiles :
  ```sh
  ./target/release/horizon-official.exe --launch-api            # sort un JSON, exit 0
  ./target/release/horizon-official.exe --resources "<res>" --frames 3 --smoke-report out.json  # headless
  ```

### Raccourci menu Démarrer (déjà créé)
- Nom : **« Minecraft (Horizon) »** dans `%APPDATA%\Microsoft\Windows\Start Menu\Programs`.
- Cible : l'exe ci-dessus ; Arguments : `--resources "<res>"` ; Dossier de travail : `%APPDATA%\horizon`.
- Script de (re)création : PowerShell `WScript.Shell.CreateShortcut(...)` (voir §13).

---

## 8. Relais & présence — exploitation

### Lancer un relais
```sh
# Windows (le bind :: n'est PAS dual-stack sous Windows → forcer IPv4)
RELAY_BIND=0.0.0.0 PORT=7000 ./target/release/horizon-relay.exe
# Linux : bind dual-stack :: par défaut (ou RELAY_BIND=...)
```
Variables : `PORT` (défaut 7000), `RELAY_BIND` (une adresse ; sinon `::` dual-stack, sinon `0.0.0.0`), limites `RELAY_*`. `host_timeout` 60 s, `first_line` 10 s.

### Pointer les clients vers le relais
- env `HORIZON_RELAY=<host:port>`, ou `friendsRelay=<host:port>` dans `horizon.txt`, ou défaut `127.0.0.1:7000` (override build `HORIZON_RELAY_DEFAULT`).

### Test à deux (même LAN ou 2 PC)
1. Lancer le relais sur une machine joignable (`RELAY_BIND=0.0.0.0`).
2. Sur chaque client : `HORIZON_RELAY=<ip-relais>:7000`.
3. A : « Ouvrir en ligne » dans une partie → statut **En partie sur [Monde]**.
4. B : page Amis → voit A « En partie sur [Monde] » + **Rejoindre** actif → rejoint via `friend:<code>`.

---

## 9. Tests

- `horizon-profile` : **7 tests** OK.
- `horizon-roster` : **7 tests** OK.
- Présence au niveau relais : `crates/horizon-relay/tests/it/presence.rs`
  - `friends_see_each_others_status` (utilise `PresenceClient::start`, profils réels) — OK.
  - `a_forged_announcement_is_refused` (signature Ed25519 falsifiée rejetée) — OK.
- `multiplayer/page.rs` : tests du formulaire empilé (positions exactes Join a Friend) — **doivent rester verts**.
- Smoke headless validé : `--frames 3` exit 0, `smoke.json` `{error:null}`, première frame ~1,9–10,7 s, renderer Intel UHD (Vulkan).

---

## 10. Défauts connus / pièges (à connaître absolument)

1. **Ressources `fluid_state_definitions`** : le `block-behaviours.json` préparé (ancien `horizon-prepare`) **manquait** le champ `fluid_state_definitions` requis par `crates/horizon-world/src/fluid_definitions.rs`. **Patch manuel appliqué** (Node.js) : ajout d'un objet valide pour les 5 fluides (`minecraft:empty`, `flowing_water`, `water`, `flowing_lava`, `lava`) avec `properties` + `default` qui roundtrip. Si tu régénères les ressources, ce champ revient normalement.
2. **Presence IPv6 sous Windows** : bind `[::]` n'est **pas** dual-stack sous Windows → un client IPv4 reste en `SYN_SENT`. **Solution** : `RELAY_BIND=0.0.0.0`.
3. **Presence keepalive** : connexion fermée après ~10 s si le client n'envoie rien. Corrigé : `Watch` (même vide) envoyé toutes les 500 ms.
4. **Build OOM/disque** : sans les overrides (§6), LLVM OOM (7,5 Go) et/ou disque plein. `target/` doit rester < 15 Go.
5. **Clipboard Linux** : `copy_to_clipboard` de `horizon-friends-ui` = `cmd /C clip` (Windows only) → no-op sous Linux. **À corriger** (`wl-copy`/`xclip`/`xsel`).
6. **Raccourci dépend de `target/release/`** : si `target/` est supprimé, le raccourci casse. Copier l'exe ailleurs si besoin.
7. **Langues en `include_str!`** : changer un `.json` de langue recompile large (~36-45 min).
8. **Aucun asset propriétaire committé** : les 642 Mo de ressources préparées restent **hors du dépôt**, dans le dossier de la version.

---

## 11. Plan — suite

### Étape 2 (À FAIRE — après validation utilisateur) : Android
- APK + **UI tactile** (contrôles on-screen), cross-play PC ↔ Android.
- Réutiliser l'architecture existante : mêmes crates `horizon-profile`/`horizon-roster`/présence (clé Ed25519 = identité), `horizon-friends` (hole-punching + relais).
- Points d'attention portabilité : abstraction `horizon-platform`, rendu wgpu (Vulkan sur Android), entrées tactiles, stockage `profile.json`/`friends.json` dans le dossier de l'app.
- **Ne rien coder avant validation de l'Étape 1.**

### Correctifs optionnels déjà identifiés
- Clipboard multiplateforme (Linux/macOS) pour le bouton Copier.
- Défilement de la liste d'amis si > ~8 (aujourd'hui : lignes au-delà de la boîte ignorées).
- Éventuel `.desktop` Linux + copie de l'exe dans un dossier stable.

### Journal des correctifs UI (les 4 défauts signalés, corrigés)
1. Clés brutes → toutes traduites (§4.9).
2. Layout façon écran Multijoueur natif (bandeau + barre d'ajout + encadré + pied) (§4.8).
3. Code Ami sur une ligne compacte, copie du code complet (§4.4).
4. Bouton Amis sur Multijoueur + « Ouvrir en ligne » publie le statut (§4.7, §4.10).

---

## 12. Où trouver quoi (références rapides)

| Sujet | Fichier |
|---|---|
| Identité/profil | `crates/horizon-profile/src/lib.rs` |
| Roster/amis | `crates/horizon-roster/src/lib.rs` |
| Page Amis | `crates/horizon-friends-ui/src/lib.rs` |
| Présence (message) | `crates/horizon-friends/src/presence.rs` |
| Présence (client) | `crates/horizon-friends/src/presence_client.rs` |
| Protocole relais | `crates/horizon-friends/src/wire.rs` |
| Relais | `crates/horizon-relay/src/main.rs` + `lib.rs` |
| Hook sharing | `crates/horizon-hooks/src/lib.rs` (~49, ~286-304) |
| Variantes Row | `crates/horizon-hooks/src/pages.rs` |
| Écran liste natif | `crates/horizon-client/src/multiplayer/page.rs` |
| Ouvrir en ligne | `crates/horizon-client/src/game/interface/screens.rs` (~530, ~557) |
| Publication statut | `crates/horizon-client/src/game/network/friends.rs` (~168) |
| Nom souverain | `offline_name.rs` + `game/runtime/launch_options.rs` |
| Langues | `crates/horizon-client/assets/horizon/lang/en_us.json`, `fr_fr.json` |
| Enregistrement | `crates/horizon-official/src/lib.rs` |

---

## 13. Procédures utiles

### Recréer le raccourci menu Démarrer
PowerShell :
```powershell
$exe='C:\Users\Administrator\Documents\mc-rust\horizon-src\target\release\horizon-official.exe'
$res='C:\Users\Administrator\AppData\Roaming\horizon-launcher\versions\nightly-2026-11-13-9f42064\.local\horizon-client\26.3'
$work='C:\Users\Administrator\AppData\Roaming\horizon'
$lnk=Join-Path ([Environment]::GetFolderPath('Programs')) 'Minecraft (Horizon).lnk'
$s=New-Object -ComObject WScript.Shell; $sc=$s.CreateShortcut($lnk)
$sc.TargetPath=$exe; $sc.Arguments='--resources "'+$res+'"'; $sc.WorkingDirectory=$work
$sc.IconLocation=$exe+',0'; $sc.Description='Horizon - Minecraft en Rust'; $sc.Save()
```

### Patcher `fluid_state_definitions` (si ressources non patchées)
Ajouter dans `block-behaviours.json` un objet `fluid_state_definitions` valide pour les 5 fluides (voir §10.1). Clés finales attendues : `blocks, states, items, fluids, fire, fluid_state_definitions`.

### Vider place disque / relancer un build propre
```sh
powershell -NoProfile -Command "Get-Process rustc,cargo,horizon-relay -ErrorAction SilentlyContinue | Stop-Process -Force"
# (si besoin) supprimer target/ puis relancer le build §6
```

---

## 14. État final vérifié (2026-11-17)

- Build release : **0 erreur** (`horizon-official.exe` 228 732 043 octets).
- `--launch-api` : exit 0, JSON valide.
- Smoke headless `--frames 3` : exit 0, `error:null`.
- Profil souverain créé au lancement via le raccourci : `name: Player24164`, `uuid` v4, clé Ed25519 — **aucune trace Microsoft/Xbox/oauth/mojang** dans les logs.
- Chaînes FR bien embarquées dans l'exe (`Entrer un pseudo ou un Code Ami`, `Modifier pseudo`).
- **Non vérifié visuellement** (pas de capture GPU de l'écran titre) : le pixel-perfect exact du bandeau/encadré/boutons — à valider par l'utilisateur.

> **Prochaine action recommandée :** attendre la validation visuelle de l'Étape 1 par l'utilisateur, puis démarrer l'Étape 2 (Android) — éventuellement d'abord corriger le clipboard multiplateforme.
