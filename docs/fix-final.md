# Fix final — debrief de la session de test

État : **les 9 points sont codés**, `cargo +stable check -p horizon-client --all-targets` passe,
un seul build `fast` a été fait pour tout le lot : **49 min 16 s**, `target/fast/horizon-client`
**18:47**, 196 750 832 o, 0 erreur (log `/tmp/build-final.log`). Le relais n'a pas changé.

| Point | Sujet | État |
|---|---|---|
| 1 | « Ajouter » muet sur un ami | corrigé — la demande reçue se voit et s'accepte |
| 2 | titre / sous-titre collés | corrigé — +1 / +17 px |
| 3a | double barre dans les champs | corrigé — `bordered = false` |
| 3b | options de création manquantes | refait — assistant à 3 panneaux dans la page |
| 4 | sortie de monde → ancien menu | corrigé — page Jouer + bandeau |
| 5 | amis en code ami | corrigé — pseudo partout, code retiré |
| 6 | page Profil | corrigé — 3 champs, skin à gauche, sélecteur de skins |
| 7 | cartes de skins | refait — grille, personnage, bouton Télécharger/Équipé |
| 8 | magasin qui ne défile pas | corrigé — dessin et clic suivent `first(scroll)` |
| 9 | skin équipé invisible | corrigé en local (atlas + modèle) ; **partage aux amis non fait** |

Reste ouvert, assumé : le point 9c (envoyer son skin aux amis par `horizon:skin`) n'est **pas**
implémenté — chaque joueur voit son propre skin, mais un invité voit le skin par défaut de l'hôte.

---

---

## Point 1 — « Ajouter » sur un ami ne fait rien

> « Quand je clique sur Add sur mon ami, ça ne veut pas et ça fait rien. »

À qualifier (il me manque l'écran exact) :

- [ ] **Hub Amis** (`ui-social`, icône Amis du menu principal → onglet Amis → recherche → pastille
      « Ajouter ») : `social_hub::click_friends`, pastille `[rect.x + rect.w - 78, rect.y + 7, 70, 20]`.
- [ ] **Page Jouer → Amis** (`play_page.rs`) : cette section n'a pas de bouton « Ajouter », elle
      n'affiche que Accepter / refuser / En attente / Rejoindre.
- [ ] **Écran d'amis vanilla** (page `Place::Title`, barre « ajouter un ami » + liste sombre).

### Pistes déjà vérifiées dans le code (lecture seule)

1. `social_hub::click_friends` : la pastille dessinée et la zone cliquée sont **les mêmes
   coordonnées** — pas de décalage de hit-test.
2. Le clic est ignoré sans aucun retour visible si `found.state != FoundState::Addable` ou si
   `self.busy` est resté vrai. Dans ce cas **rien ne s'affiche** — c'est exactement le symptôme
   décrit, donc `busy` bloqué est la piste n° 1 (la pastille est dessinée désactivée, le clic
   n'entre dans aucune branche).
3. `add_request()` renvoie toujours un message : `Added(pseudo)` → « Demande envoyée à X. »,
   ou `Auth(Err(..))` en rouge (« Clé de joueur invalide. », « Profil local illisible. »,
   « Liste d'amis illisible. »). **Si rien ne change à l'écran, la requête n'est pas partie** :
   on est dans le cas 2, pas dans un échec réseau silencieux.
4. Le résultat n'arrive que par `poll()`, appelé à chaque `draw()` du hub ; `busy` ne retombe que
   là. Si le worker panique (thread nommé par `spawn`), `TryRecvError::Disconnected` remet
   `busy = false` — donc un worker mort ne bloque pas durablement.

### Ce qu'il me faut pour trancher

- une capture de l'écran où se trouve le bouton « Add » (avec la ligne du joueur visible),
- et, au moment du clic, si le texte sous la barre de recherche change (« Envoi de la demande… »
  ou un message rouge) ou reste identique.

Correctif prévu selon le cas :
- `busy` bloqué → retomber après un délai et rendre la pastille cliquable tant que le worker n'a
  pas répondu, et afficher une erreur au bout de quelques secondes ;
- pastille jamais `Addable` → corriger la dérivation de `FoundState` (l'ami trouvé doit être
  `Addable` tant qu'aucun lien n'existe) ;
- clique non reçu → élargir la zone à la ligne entière, comme « Rejoindre » sur la page Jouer.

---

## Point 2 — en-tête des sections de la page Jouer : titre et sous-titre collés

> « Entre le nom et le sous-titre des sections ils sont trop collés entre eux : Mondes est trop
> collé avec “Tes sauvegardes locales”. Et un monde neuf, son sous-titre… »

Cause trouvée (lecture seule, `play_page.rs::draw_head`) :

- le titre est dessiné en `design::text_big(.., y = f.back[1] + 2.0, scale 1.5)`, soit environ
  13 px de haut pour une origine à y = 8 ;
- le sous-titre est dessiné à `y = f.back[1] + 13.0`, soit **5 px sous l'origine du titre** :
  les deux glyphes se chevauchent.

Correctif : titre à `f.back[1] + 1.0` (y = 7) et sous-titre à `f.back[1] + 16.0` (y = 22).
La barre de recherche commence à y = 34, il reste donc 12 px de respiration sous le sous-titre.
Même correction pour les trois sections (Mondes / Amis / Serveurs) puisqu'elles partagent
`draw_head`, et pour l'écran de création / ajout de serveur s'ils réutilisent l'en-tête.

À préciser : « un monde neuf, son sous-titre » — la ligne d'un monde qui vient d'être créé
n'affiche pas son sous-titre (mode · version · taille), ou l'affiche mal ?

Suspicion, `draw_worlds` : le sous-titre d'une ligne est
`format!("{} · {} · {}", mode_label(w), w.version, human_size(w.size))`. Pour un monde qui vient
d'être créé et jamais ouvert, `version` est vide et `size` vaut 0 : la ligne affiche donc
« Survie ·  · 0 o » (double séparateur, taille nulle) au lieu d'un sous-titre propre.
À corriger en ne gardant que les morceaux non vides, et en écrivant « Monde neuf » quand la
version et la taille manquent toutes les deux.

## Point 3 — création de monde : barres de texte en double, et options incomplètes

> « Les barres pour rentrer du texte, il y a deux fois la même sur une autre, ça fait un bug
> visuel — pareil quand on rentre un texte dans serveurs. Ensuite il n'est pas complet : tu n'as
> pas mis toutes les options de la création de monde vanilla. Je veux toutes les options, une par
> une, pas une qui y échappe, et bien triées. »

Capture : `docs/fix-final-1-creation.png`.

### 3a — la barre dessinée deux fois (cause trouvée)

`play_page.rs::field_box` dessine d'abord `design::field(...)` (le cadre arrondi), puis appelle
`EditBox::draw`, et **`EditBox` redessine lui-même un `design::field`** dès que
`EditBox.bordered` est vrai — ce qui est son défaut (`ui.rs:1525`, `ui.rs:1797`). Comme
`field_box` décale le widget (`y = rect.y + (rect.h - 8) / 2`, `height = rect.h`), le second
cadre tombe quelques pixels plus bas et plus haut que le premier : deux barres superposées, dont
une seule porte le texte.

Correctif : dans `field_box`, `box_.bordered = false;` avant `box_.draw(...)`. Le cadre vient
alors uniquement de `design::field`, le widget ne dessine que le texte, le curseur et la
sélection. Vaut pour **nom du monde, graine, nom du serveur, adresse du serveur** (les quatre
champs de la page).

### 3b — toutes les options de la création de monde vanilla

Le vrai écran vanilla de ce moteur (`title/create_world.rs`) a trois onglets et ces options :

| Onglet vanilla | Option | Type |
|---|---|---|
| Game | Nom du monde | champ |
| Game | Mode de jeu : Survie / Hardcore / Créatif | cycle |
| Game | Difficulté : Paisible / Facile / Normal / Difficile | cycle (grisé en Hardcore) |
| Game | Autoriser les commandes | interrupteur (grisé en Hardcore) |
| World | Type de monde : Normal / Plat / Grandes biomes / Amplifié / Biome unique | cycle |
| World | Personnaliser le type (couches du monde plat, biome unique) | bouton |
| World | Graine | champ |
| World | Générer les structures | interrupteur |
| World | Coffre bonus | interrupteur (grisé en Hardcore) |
| More | Règles de jeu… | écran |
| More | Expériences… | écran |
| More | Packs de données… | écran |

La page n'en a que 6 aujourd'hui (nom, graine, mode Survie/Créatif, difficulté, structures,
commandes) : il manque **Hardcore**, **Coffre bonus**, **Type de monde**, **Personnaliser**,
**Règles de jeu**, **Expériences**, **Packs de données**.

Mise en page proposée (une seule colonne qui défile, titres de groupe) :

1. `NOM DU MONDE` — champ
2. `GRAINE` — champ
3. `MODE DE JEU` — 3 pilules : Survie · Hardcore · Créatif
4. `DIFFICULTÉ` — 4 pilules, grisées et forcées à Difficile en Hardcore
5. `COMMANDES` — interrupteur, grisé en Hardcore
6. `TYPE DE MONDE` — 5 pilules + bouton `Personnaliser…`
7. `STRUCTURES` / `COFFRE BONUS` — deux interrupteurs côte à côte
8. `AVANCÉ` — trois lignes qui ouvrent les écrans vanilla : Règles de jeu… / Expériences… /
   Packs de données…
9. pied : `Annuler` / `Créer le monde`

Les trois écrans de la section 8 ne sont **pas** réimplémentés : ils existent déjà dans
`Mode::Create` (règles de jeu, expériences, packs de données) et la création de monde plat /
biome unique a ses propres écrans (`flat.rs`, `buffet.rs`). La page bascule sur `Mode::Create`
au bon onglet pour les afficher, et le monde créé garde ses choix.

La forme doit aussi **défiler** : à 600 px de haut, neuf groupes ne tiennent pas.

## Réponses et arbitrages du debrief

- **Point 1, cause probable donnée par l'utilisateur** : une demande d'ami était **déjà en attente**
  avant la mise à jour, et il n'existait aucun endroit pour l'accepter. À corriger :
  1. dans les résultats de recherche, une ligne dont le lien local est `Received` doit proposer
     **Accepter** (et non « Ajouter ») ; `Sent` reste « En attente », `Friends` reste « Ami » ;
  2. l'endroit pour accepter doit être **visible** : section Amis de la page Jouer, onglet Amis du
     hub, et le compteur de demandes affiché sur le bouton Amis du menu principal ;
  3. `add_request` doit toujours rendre la main avec un message (jamais muet).
  Vérifié dans le code : `social_hub::search` lit bien le roster local
  (`roster.friends().find(|e| e.friend.key == hex)`), donc une demande en attente donne aujourd'hui
  `FoundState::Sent` → pastille « Envoyée » **grisée** : rien ne se passe au clic. C'est cohérent
  avec le symptôme, et c'est ce chemin qu'il faut transformer en « Accepter » quand le lien est
  `Received`.

- **Point 3b, arbitrage** : les trois écrans avancés (Règles de jeu, Expériences, Packs de données)
  et la personnalisation du type de monde **ne réutilisent pas les écrans vanilla** : ils sont
  refaits **dans la page**, au nouveau format, et complets. La page devient donc un assistant à
  panneaux qui remplacent `Mode::Create` :

  | Panneau | Contenu | Source des données (déjà dans le moteur) |
  |---|---|---|
  | Création | nom, graine, mode, difficulté, commandes, type de monde, structures, coffre bonus | `WorldOptions`, `save::WorldPreset::ALL` |
  | **Règles de jeu** | **47 règles** en 6 catégories (`updates`, `drops`, `spawning`, `player`, `chat`, `misc`) : interrupteurs et valeurs entières avec leurs bornes | `gamerules::GameRules::available_rules()` (`Rule { name, category, default, min, max }`) |
  | **Expériences** | la liste des feature packs à activer, avec l'avertissement vanilla | `datapack::feature_packs(resources)` (`DataPack::is_feature`) |
  | **Packs de données** | packs disponibles / activés, dans l'ordre | `datapack::discover_folder`, `DataPack` |
  | **Personnaliser** | couches du monde plat (ajouter, retirer, choisir le bloc) et biome unique | `flat::Layer`, registre des biomes |

  Chaque panneau est une sous-page de la page Jouer (même rail, même en-tête, même pied
  Annuler / Créer), pas une fenêtre vanilla.

## Point 4 — quitter un serveur multi ramène à l'ancien menu Multijoueur

> « Une fois que tu quittes un serveur multi tu tombes sur l'ancien menu multijoueur et non la
> page Jouer dans la section Serveurs. »

Cause trouvée, `game/network/remote/mod.rs` (~1615-1632, le chemin « retour au titre » après une
déconnexion) : le code construit le titre puis affecte directement

```rust
title.mode = Mode::Multiplayer(match reason {
    Some(reason) => Screen::Disconnected { .. },
    None => Screen::list(&saves),
});
```

— donc l'écran Multijoueur vanilla, quel que soit le menu d'où l'on vient. C'est aussi ce chemin
qui gère la sortie d'un monde solo (`if single_player && reason.is_none()` → titre en `Mode::Main`).

Correctif :

- déconnexion d'un serveur (avec ou sans raison) → `title.open_play(Tab::Servers)` ; la raison
  (« Connection lost », « Timed out »…) s'affiche en **bandeau dans la page** (`Play::notice`)
  au lieu de l'écran `Screen::Disconnected` ;
- sortie d'un monde solo → `title.open_play(Tab::Worlds)` ;
- à vérifier au même moment : le bouton retour de l'écran `Disconnected` et
  `title.rs:4306` (`refresh_servers`) qui reconstruit `Screen::list` — la page Jouer lit
  elle-même `servers::load()`, donc rien d'autre à recâbler.

`Play` reçoit donc une petite API publique `notice(text)` pour que le retour au titre puisse
expliquer la coupure.

## Point 5 — les amis s'affichent par code ami au lieu du pseudo

> « Les gens sont nommés en code ami et non en pseudo, alors qu'on a dit que le code ami devait
> être viré. »

Capture : `docs/fix-final-2-amis-code.png` (une ligne
`HCBR2X-2P06-H10M-B4F5-H2W3-CADJ-S3JB-P…`, puis « Looking up… » / « Pending »).

### Cause

`horizon-roster/src/lib.rs::add_request` écrit **le code ami comme nom** de la personne :

```rust
friend: Friend {
    key: hex(&key),
    // Until the relay reports the name, the code is the best this side knows.
    name: friend_code(&key),
```

et `social_hub::add_request(key_hex, pseudo)` l'appelle avec le code, en **jetant le pseudo**
tapé par le joueur. Aucune API ne permet de renommer une entrée ensuite (`Roster` n'a pas de
`set_name`), donc le pseudo ne peut jamais revenir : la liste affiche des codes à vie.
`play_page.rs` et `social_hub.rs` dessinent `e.friend.name` tel quel (lignes 281, 1493), d'où
le symptôme.

### Correctif

1. `horizon-roster` : `add_request` écrit `name: String::new()` (jamais un code) et
   **`Roster::set_name(&mut self, key, name)`** est ajouté.
2. `social_hub::add_request` : après l'ajout, `set_name(key, pseudo)` avec le pseudo cherché.
3. `Friend::code_label()` : le nom s'il existe, sinon **« Joueur Horizon »** ; un nom qui
   ressemble à un code (`HC…-…`) n'est plus jamais affiché.
4. À la réception d'un `Seen` du relais (qui porte le nom annoncé), l'entrée connue prend ce
   nom si elle n'en a pas — c'est ce qui remplit les vieilles entrées ajoutées par code.
5. **Le code ami disparaît de l'interface** : plus de code au pied du rail de la page Jouer
   (`play_page.rs:495`, `my_friend_code()`), plus de ligne « code ami » dans le profil du hub
   (`social_hub.rs:1840`). Les seuls endroits où un code reste utile sont le partage d'un monde
   (invite `friend:`), qui est un code de session, pas un code d'ami.
6. La ligne « Looking up… » : tant que le nom est inconnu elle affiche « Joueur Horizon », et
   plus jamais un code tronqué.

## Point 6 — page Profil : nouveau layout, email cassé, popup de skins

> « Il faudrait proposer un nouveau layout organisé qui affiche toujours le skin, le pseudo, la
> date de naissance définie à la création du compte, l'email et non le pseudo (bug que j'ai).
> On s'en fout de “membre depuis quand”, du statut/bio, du player id et du nombre d'amis. Et si on
> clique sur “Change skin”, on devrait avoir une belle popup des skins qu'on possède, avec tous les
> skins téléchargés dans le store, et un bouton upload pour mettre le sien. »

Capture : `docs/fix-final-3-profil.png`.

### Ce qui s'affiche aujourd'hui (et qui saute)

| Aujourd'hui | Sort |
|---|---|
| `IN-GAME NAME` = MounsTest | **reste** |
| `DATE OF BIRTH` = vide | **reste**, mais alimenté à la création du compte |
| `EMAIL ADDRESS` = « MounsTest » | **bug** : c'est le pseudo, pas l'email |
| `STATUS / BIO` | supprimé |
| `MEMBER …` (2026) | supprimé |
| `FRIENDS 0` | supprimé |
| `PLAYER ID` = `#HC1DZP…` (code ami !) | supprimé |

### Cause du bug email

`social_hub.rs:1847` : `let email = self.signed_in_as().unwrap_or_default();` et
`signed_in_as()` renvoie **`Session::username`**. `Session` (`horizon-account`) n'a **aucun champ
email** : le vrai email est stocké côté serveur dans `public.players.contact_email`, volontairement
jamais renvoyé (`supabase/schema.sql:68`), et **le client ne le garde pas localement**.

Correctif :
1. écrire l'email dans un fichier local du dossier de jeu au moment de l'inscription **et** de la
   connexion (la porte le connaît déjà, champ `email` de `account_gate.rs`) ;
2. la page Profil lit ce fichier ; s'il manque, elle affiche « — » et non le pseudo ;
3. pour les comptes créés avant, ajouter une RPC `public.my_email()` au `supabase/schema.sql`
   (security definer, `auth.uid()`), que je fournis prête à coller dans l'éditeur SQL Supabase —
   je ne peux pas l'appliquer moi-même sans accès DDL.

### Date de naissance

Elle vient aujourd'hui d'une « carte d'identité » locale (`birth=` dans le fichier de profil),
que **rien ne remplit** : la porte de création de compte ne demande pas la date. Correctif :
un champ date de naissance dans l'inscription (et un repli éditable dans le Profil pour les
comptes existants), écrit au même endroit.

### Nouveau layout proposé

```
┌───────────────────────────┬──────────────────────────────────────────────┐
│   [aperçu du skin]        │  PSEUDO                MounsTest             │
│   vue de face, grande     │  DATE DE NAISSANCE     12/04/2001            │
│   (Classic / Slim)        │  ADRESSE E-MAIL        moi@exemple.fr        │
│                           │                                              │
│   [ Changer de skin ]     │  (compte Horizon · déconnexion)              │
└───────────────────────────┴──────────────────────────────────────────────┘
```

- Colonne gauche = 38 % de la largeur : aperçu du skin sur un halo, sélecteur Classic/Slim sous
  l'aperçu, bouton `Changer de skin` au pied.
- Colonne droite = trois lignes `design::read_field` seulement : pseudo, date de naissance, email.
  Rien d'autre — pas de bio, pas de stats, pas d'identifiant.
- En pied de page, un lien discret `Se déconnecter`.

### Popup « Changer de skin »

- Grille de vignettes (3 colonnes) de **tous les skins possédés** : le contenu de
  `custom_skins/`, donc ceux téléchargés depuis le store (le Marketplace y écrit,
  `marketplace/catalog.rs::CUSTOM_SKINS`) plus ceux importés à la main ;
- la vignette sélectionnée porte un liseré accent, un clic applique le skin immédiatement
  (`marketplace::equip_skin`, déjà en place) ;
- une vignette `Par défaut` en tête ;
- bouton **`Importer un skin…`** : la fenêtre accepte le **glisser-déposer** d'un PNG
  (`WindowEvent::DroppedFile`, déjà géré par `startup_menu.rs`) — le fichier est copié dans
  `custom_skins/`, la galerie se rafraîchit et le skin s'applique ; le bouton affiche
  « Dépose une image PNG ici » tant qu'aucun fichier n'est passé au-dessus ;
- pas de sélecteur de fichiers natif : le moteur n'en a pas, et le glisser-déposer marche sans
  dépendance supplémentaire.

## Point 7 — onglet Skins du magasin : cartes géantes avec aperçu du skin

> « Les skins dans le magasin devraient s'afficher avec des grosses cartes, pas en forme de liste :
> une carte avec le skin en aperçu, pas l'icône — le skin en preview. Et en dessous du skin un
> bouton vert ‘Download’ bien beau, qui devient ‘Équipé’ une fois fini. »

Aujourd'hui (`marketplace/ui.rs`, `draw_card`) l'onglet Skins utilise **la même liste de lignes de
46 px** que les mods et les packs (`ROW_H = 46.0`), avec une vignette carrée de 40 px : l'aperçu
tient dans une ligne, et le skin n'est visible que comme son visage.

Correctif :

1. **Grille de cartes pour l'onglet Skins uniquement** : 3 colonnes (2 si la fenêtre est étroite),
   carte de largeur `(list_w - 2 * gap) / 3` et de hauteur `largeur + 52`, coins arrondis,
   survol qui éclaircit, liseré accent sur la carte dont le skin est équipé. Le défilement et la
   sélection réutilisent `Frame` en mode grille (`cols`, `card_at(index)`) pour que le hit-test
   reste le même objet que le dessin.
2. **Aperçu = le personnage, pas une icône** : composition de la vue de face à partir de la texture
   64×64 (tête 8×8, torse 8×12, deux bras 4×12, deux jambes 4×12, proportions 1:2,1:3,1:2),
   dessinée dans la moitié haute de la carte sur un halo coloré. Nécessite un découpage de
   sous-rectangle : `HudBatch::sprite_region` ne sait prendre que le coin haut-gauche, donc
   ajout d'un `sprite_crop(atlas, name, dst, src, 64.0, 64.0)` à `hud.rs` (10 lignes, même calcul
   d'uv que `sprite_region`).
3. **Bouton sous l'aperçu, pleine largeur de la carte** : vert (`Tone::Success`) avec l'icône
   `download` et le libellé `Télécharger` ; pendant le téléchargement il affiche la progression ;
   une fois le fichier dans `custom_skins/` et le skin appliqué, il devient **`Équipé`** (icône
   `check`, ton neutre) — c'est le comportement « Installer → Installé » déjà en place pour les
   autres onglets, transposé aux skins avec le mot du joueur.
4. Le nom et l'auteur restent sous l'aperçu, au-dessus du bouton, sur deux lignes tronquées.

Aucune autre modification du magasin : les onglets Mods / Ressources / Shaders gardent leurs
lignes de 46 px.

## Point 8 — le magasin ne défile pas : on revient toujours au premier mod

> « Quand on scroll dans le magasin, on peut pas descendre : ça fait comme si on scrollait mais on
> revient toujours au premier mod ou à quelque chose d'autre de la liste. »

**Cause trouvée** — c'est un bug d'appariement lignes/cartes, pas un problème de molette.

`marketplace/mod.rs::Frame::rows(scroll, count)` renvoie **les lignes à partir de la première
visible** :

```rust
let first = (scroll / step).floor().max(0.0) as usize;
(first..(first + shown).min(count)).map(|i| … y = list.y + i * step - scroll)
```

Mais les deux appelants zippent ces lignes avec **la liste depuis l'index 0** :

- dessin, `marketplace/ui.rs` : `for (row, card) in rows.iter().zip(cards.iter())` ;
- clic, `marketplace/mod.rs::hit` :
  `frame.rows(market.scroll, cards.len()).into_iter().zip(cards)`.

Après quelques crans de molette, les rectangles se décalent bien (le contenu « bouge »), mais ils
dessinent et cliquent toujours **cards[0], cards[1], …** : le premier mod reste à l'écran et rien
d'autre n'apparaît. Exactement le symptôme décrit.

Correctif : `Frame::first(scroll)` public, puis `.skip(frame.first(market.scroll))` des deux
côtés (dessin et hit-test), pour que la ligne `k` porte toujours `cards[first + k]`. Le reste
(molette, `max_scroll`, barre de défilement) est correct et ne change pas.

## Point 9 — équiper un skin ne change rien (ni profil, ni monde, ni chez les amis) et crée un pack

> « Quand on équipe un skin il ne change pas d'apparence dans le profil, mon avatar, ni en monde.
> J'ai l'hypothèse que si on va dans Resource Packs on voit un pack “Horizon skins”. Moi je veux
> que dès que je l'équipe je le voie, et que mes amis voient mon skin, sans resource pack, un vrai
> truc. »

### Ce que fait le code aujourd'hui

`game/world/world_session.rs::equip_skin` fabrique un **resource pack** :
`resourcepacks/horizon-custom-skin/` avec `pack.mcmeta` + la texture sous
`textures/entity/player/wide/horizon_custom.png`, l'ajoute à `options.txt` (`resource_packs`),
appelle `reload_packs()`, puis mappe `id:<uuid>` → cette texture. D'où :

- le pack apparaît dans Resource Packs (exactement ce que le joueur ne veut pas) ;
- le changement est **global** (tout ce qui lit ce chemin change) et dépend d'un rechargement de
  packs, donc fragile : si le pack n'est pas encore appliqué, l'avatar ne change pas ;
- la page Profil ne lit pas ce mapping : elle dessine la tête depuis les packs, donc rien ne bouge ;
- **les amis ne voient rien** : le pack est local, il n'est jamais transmis.

### Correctif 9a — équiper sans pack (local)

- lire le PNG (`marketplace::CUSTOM_SKINS/<fichier>`) ;
- l'uploader dans l'atlas comme une sprite ordinaire `skins/horizon-<hash>` — c'est le mécanisme
  déjà utilisé pour les icônes du magasin (`upload_patches` aux texels) et par le cache de skins
  `skins/…` (`skins.rs::patch_skin`) ;
- `atlas.set_object_skin("id:<uuid>", "skins/horizon-<hash>")` (et `name:<pseudo>`) : le modèle du
  joueur lit ce mapping, aucun pack en jeu ;
- **supprimer** `resourcepacks/horizon-custom-skin` et son entrée d'`options.txt` s'ils existent,
  pour nettoyer les installations déjà faites ;
- l'aperçu de la popup de skins du Profil (point 6) lit le même hash.

### Correctif 9b — l'avatar de la page Profil

La page dessine la tête via `social_hub::skin_of(key)`, qui passe par les packs. Elle doit d'abord
regarder `atlas.object_skins` pour la clé du joueur local, et seulement ensuite le cache/packs.

### Correctif 9c — les amis voient le skin

La texture doit voyager avec la session LAN. Le moteur a déjà les **custom payloads** du protocole
(`play::Clientbound::CustomPayload`, canal + octets, `MAX_PAYLOAD_SIZE` en 1 Mio) :

1. le client qui héberge envoie, à l'arrivée de chaque invité **et** à chaque changement de skin,
   un `CustomPayload { channel: "horizon:skin", data: uuid (16 o) + version (1 o) + PNG }` pour
   chaque joueur qui a un skin ;
2. à la réception, l'invité uploade le PNG dans son atlas (`skins/horizon-<hash>`) et fait
   `set_object_skin("id:<uuid>")` : le joueur apparaît avec son skin, sans pack ;
3. côté héberge aussi : la même réception pour les skins des invités (chacun envoie le sien en
   arrivant) ;
4. un client qui ne connaît pas le canal ignore le paquet : rien ne casse.

Taille : un PNG 64×64 de skin fait 1 à 5 Ko, très loin de la limite de 1 Mio, et une seule fois
per joueur et par changement.

<!-- Points suivants à ajouter ici au fil du debrief. -->
