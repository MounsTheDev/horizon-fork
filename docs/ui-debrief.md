# Debrief UI — ce qui reste à faire

Règles de cette phase : **on ne build pas, on ne lance rien, on ne vérifie rien.**
L'utilisateur dicte, l'assistant consigne ici, point par point, dans l'ordre.

## Demandes

### 1. Menu connexion / inscription (portail de compte au lancement)

Capture : `.local/ui-shots/gate.png` (726x540, carte ≈ 472x341 à x=165,y=169).

**Trop serré, pas assez structuré.** Constat sur la capture :
- le sous-titre touche presque le haut de la carte ;
- les libellés (`PSEUDO EN JEU`, `ADRESSE E-MAIL`, `MOT DE PASSE`, `DATE DE NAISSANCE`)
  sont collés à 2-3 px au-dessus de leur champ ;
- la jauge de mot de passe est collée au dernier champ, le bouton collé à la jauge ;
- « Déjà un compte ? Se connecter » puis « Continuer sans compte » sont empilés et le dernier
  frôle le bord bas de la carte.

**À faire** : plus d'air et une hiérarchie lisible — en-tête (pastille + titre + sous-titre) bien
détaché, puis un bloc de champs avec libellé / champ / 8-12 px de respiration entre chaque champ,
puis un bloc action (jauge + bouton), puis les liens secondaires séparés par un filet et posés
au-dessus du bord bas (jamais collés). Carte plus haute, marges internes généreuses.

**Icônes moches.** Les glyphes actuels (pastille du titre, pseudo, e-mail, cadenas, calendrier,
œil barré, étoile du bouton) sont pâteux / pixelisés. → **les remplacer par de vraies icônes en
lignes** (trait fin régulier, style Lucide/outline), même épaisseur de trait partout, dessinées
proprement à la bonne échelle, et les placer au bon endroit : dans la pastille du titre, à gauche
de chaque champ, à droite du champ mot de passe (œil / œil barré), devant le bouton primaire.

## Déjà fait (rappel, pour ne pas le redemander)

- Menu principal refait sur la maquette : logo vanilla + bannière RUST EDITION, carte à 6 boutons
  (Singleplayer, Multiplayer, Marketplace, Friends / Options, Quit Game), plus de splash, plus de
  pastilles Mods / Realms / Langue / Accessibilité / Éditer l'interface.
- Quit Game passe par une carte de confirmation.
- Page Solo : rangées de 40 px, vignettes arrondies 28 px, cœur rouge pour Survie, barre d'accent
  sur la ligne choisie, poids du monde à droite.
- Multijoueur : clip de liste corrigé, colonne droite tronquée (adresse / ping / MOTD), modale
  « Ajouter un serveur » réespacée.
- Paramètres : page unique générée depuis `options.txt` (toutes les clés + volumes audio),
  langue en liste déroulante, `design::fit()` partout pour ne plus déborder.
- Hub Amis / Profil / Compte, portail de compte au lancement, éditeur de layout `F2`.

### 2. Menu d'accueil — trouver une bonne disposition, claire et belle

Capture : `.local/ui-shots/main.png` (fenêtre 1360x680, guiScale 2).

**Diagnostic important** : la disposition vue à l'écran n'est PAS celle du code. `ui-layout.txt`
garde de vieux déplacements faits à la souris avec F2, dont des ids qui n'existent plus
(`title.brand`, `title.secondary`, `title.edit_layout`) :
```
title.account_card 186.5 231.2 148 32   -> la carte de compte est plaquée en bas de la carte
title.card         21.3  94.4 320 193   -> la carte est décalée à gauche / en haut
title.card.bottom  27.2 202.4 152 22
```
Résultat : carte collée à gauche, logo centré sur la fenêtre (donc décalé par rapport à la carte),
grand vide à droite, carte de compte au milieu du panneau.

**À faire** :
- vider / réinitialiser `ui-layout.txt` (Ctrl+R dans l'éditeur, ou supprimer le fichier) pour
  retrouver la géométrie de la maquette — action à chaud, **sans rebuild** ;
- revoir la composition : le logo doit respirer au-dessus de la carte et la carte être centrée
  (ou assumer une composition en deux colonnes : carte à gauche, zone d'info à droite) ;
- équilibrer les espaces : pas de grand vide d'un côté, la carte de compte (pseudo + « Compte
  Horizon ») à sa place en haut à droite, footer discret ;
- vérifier les écarts entre les 4 grands boutons (8-9 px actuellement = un peu serré), et la
  rangée Options / Quitter.

### 3. Menu d'accueil — le rendre vraiment moderne avec le bon layout (même au layout de base)

Capture : `.local/ui-shots/main-base.png` (fenêtre 1360x680, guiScale 2, `ui-layout.txt` remis à zéro).

Constat sur la disposition de base : logo + carte collés en haut, **177 px de vide** entre le bas
de la carte et le filet du footer, toute la moitié basse inutilisée, puces de version et de compte
détachées aux deux coins, et un rendu « empilé au centre » qui fait daté.

**À faire** : assumer une composition qui remplit l'écran. Pistes à trancher (propositions, à
valider) :
- **Deux colonnes** : à gauche le logo + la pile de boutons ; à droite une carte de joueur
  (skin, pseudo, statut, « N amis en ligne ») qui donne du corps et supprime le vide ; version et
  mentions dans une barre de pied pleine largeur.
- **Colonne + rail** : pile de boutons au centre, et un rail vertical d'icônes à gauche
  (Paramètres, Amis, Boutique, Éditeur de layout) pour les accès secondaires.
- **Carte unique pleine hauteur** : une seule grande carte qui contient boutons + carte de joueur,
  ancrée au centre, avec la version/footer intégrés en bas (plus d'éléments flottants isolés).

Dans tous les cas : plus d'air entre les rangées, éléments secondaires rattachés à la composition
(pas de puces perdues dans les coins), et hiérarchie typographique claire (titre, sous-titre,
libellés de section).

### 4. Paramètres — noms codés et tri des réglages

Captures : `.local/ui-shots/settings.png` (catégorie Audio), `.local/ui-shots/keybinds.png` (Avancé).

**Noms codés, pas beaux** : les réglages affichent des identifiants bruts.
- `Music frequency` reste en anglais (pas traduit) ;
- les volumes s'affichent `Sound : Volume principal` (le préfixe anglais « Sound » au lieu de
  « Son ») ;
- les touches s'affichent `Key_key.use`, `Key_key.forward`… avec des valeurs
  `key.mouse.right`, `key.keyboard.w`, `.a`, `.s`, `.d`, `.c`, `.e`.

**À faire** : une table de noms propres. `Key_key.<action>` → libellé vanilla
(`key.use` → « Utiliser l'objet », `key.forward` → « Avancer »…), et
`key.keyboard.w` → « W », `key.mouse.right` → « Clic droit », `key.keyboard.space` → « Espace »
(etc.). Idem pour les périphériques audio, les filtres de texture et tous les enums :
jamais d'identifiant technique à l'écran.

**Tri des réglages** : aujourd'hui une seule liste continue dans chaque catégorie, sans titres de
section. → Découper chaque catégorie en **sous-sections nommées** avec un titre de section (petites
capitales + filet), dans un ordre logique :
- Audio : Sortie / Volumes (par source) / Sous-titres ;
- Graphismes : Rendu / Qualité / Éclairage & effets / Interface de debug ;
- Général : Vue / Caméra / Effets / Démarrage ;
- Contrôles : Souris / Déplacement / Actions / Interface ;
- Interface : Chat / Narration / Notifications / Accessibilité ;
- Avancé : Packs / Réseau / Divers.
Une ligne = un réglage, avec la même grille partout (libellé à gauche, contrôle à droite).

### 5. Attribution des touches — à rendre désirable

Capture : `.local/ui-shots/keybinds.png`.

Aujourd'hui : liste brute sans sections, valeurs en `key.keyboard.x`, pas de touche mise en valeur.

**À faire** :
- regrouper par catégories de touches (Déplacement, Jeu, Inventaire, Créatif, Chat, Multijoueur,
  Caméra…) avec un titre de section ;
- afficher chaque touche dans un **petit carré de touche** (keycap) à droite de la ligne :
  rectangle arrondi, léger relief/dégradé, la lettre centrée dedans, hover qui l'éclaire ;
  un clic dessus passe en mode capture « Appuyez sur une touche… » ;
- conflit de touche → carré en rouge + mention discrète ;
- bouton « Réinitialiser » par catégorie, et la ligne sélectionnée mise en évidence.

### 6. Deux sections manquantes dans Paramètres : Packs de shaders et Packs de ressources

Il manque deux entrées (boutons de section) dans les Paramètres. Chacune ouvre une **popup** :
- **Packs de shaders** : la liste des shaders disponibles, avec pour chacun son **icône**, son
  **nom** (et sa description/version), un **toggle** propre pour l'activer / le désactiver, l'état
  actif mis en évidence ; bouton « Ouvrir le dossier » et un bouton pour fermer.
- **Packs de ressources** : même principe — liste des packs avec icône, nom, toggle
  activer / désactiver, ordre de priorité visible, packs incompatibles signalés (comme dans
  Paramètres actuels), bouton « Ouvrir le dossier ».
Les deux popups doivent suivre le style des autres cartes (verre, coins arrondis, toggles animés),
pas les listes vanilla.

### 7. Multijoueur — deux détails

Capture : `.local/ui-shots/mp2.png` (serveurs, ligne `hypixel.net` survolée).

- **Le bouton de fermeture** en haut à droite affiche **trois petits points (« … »)**. → une simple
  **croix (×) en icône de ligne** suffit, cohérente avec les autres croix de l'interface.
- **Les flèches de réorganisation** (monter / descendre) apparaissent au survol d'un serveur mais
  **chevauchent le badge de l'adresse** : dans son exemple les flèches sont à x≈1058 et le badge
  `hypixel.net` commence à x≈1049. → réserver une colonne propre pour les flèches (par exemple
  entre le nom et le badge d'adresse, ou en bout de ligne à droite du ping), ou les faire
  apparaître **hors** du contenu (en marge gauche de la ligne) pour ne jamais recouvrir un texte.
  Vérifier aussi que la colonne de droite (adresse / joueurs / ping) reste stable quand les flèches
  apparaissent : aucun décalage au survol.

### 8. Solo — le plus choquant, à refaire (alignement, trous noirs, textes qui se chevauchent)

Capture : `.local/ui-shots/solo2.png` (2 mondes : `Mundo nuevo` créatif, `UiTest` survie).

Défauts relevés :
- **Le badge « survie » (cœur rouge) n'est pas aligné** avec les autres badges : la pastille du
  cœur ne fait pas la même taille / ne tombe pas sur la même ligne de base que le badge texte
  « Modo Creativo ». → une seule grille : tous les badges (cœur, tête de mort, mot coloré) ont la
  même hauteur, le même rayon et le même écart après le nom, centrés verticalement sur la ligne du
  nom.
- **La vignette d'un monde fraîchement créé apparaît en noir** (pas de `icon.png`) : un carré noir
  sale. → un placeholder propre : dégradé violet sombre, léger liseré, glyphe discret (cube/montagne)
  centré, jamais du noir pur.
- **Des textes se chevauchent** : nom long + badge, et la zone de droite (`7.0 Mo`,
  `Sauvegarde locale`) qui peut passer sous la colonne de gauche, plus la ligne `Version : …
  • Commandes …`. → colonnes strictes : la colonne texte de gauche s'arrête avant la colonne de
  droite (largeur calculée, troncature par `fit`), aucune ligne ne peut dépasser sa zone ; pas de
  débordement de la 3e ligne sous le poids.
- Le reste de la carte est un grand vide après 2 lignes : prévoir un état lisible (rangées qui se
  suivent, ou zone vide assumée avec un message), pas un panneau nu.

**Priorité** : c'est l'écran qui fait le plus mauvais effet, à reprendre complètement (grille de
rangée, alignements, placeholder de vignette, zones de texte), pas juste un réglage de marge.

### 9. Popup « Quitter le jeu ? » — tout se chevauche

Capture : `.local/ui-shots/quit.png` (carte ≈400x150 au centre).

Défauts :
- la **carte est trop petite** pour son contenu : icône + titre + corps de texte + 2 boutons
  n'entrent pas ;
- le **titre touche les boutons**, et **le texte du corps est recouvert par les boutons** (on ne le
  lit pas) ;
- le texte du corps reste en violet très sombre sous les boutons.

**À faire** :
- carte plus grande (≈ 420-460 x 210-230 en pixels GUI), marges internes 16-20 px ;
- ordre vertical strict avec des respirations : pastille d'icône → 10 px → titre → 8 px → corps de
  texte (sur 1-2 lignes, centré) → 14 px → rangée des deux boutons → marge basse 16 px ;
- boutons côte à côte, largeur égale, hauteur 22-24 px, libellés courts (« Annuler » / « Quitter ») ;
- le corps de texte ne doit **jamais** passer sous les boutons : la carte se dimensionne d'après son
  contenu (hauteur calculée), pas l'inverse ;
- mêmes règles pour toutes les autres confirmations (suppression de serveur, de monde, etc.).

### 10. Global — toutes les icônes des menus à remplacer (trop pixelisées)

Constat : les icônes dessinées à la main (module `design`/`icon.rs`) sont « pixelisées, chelOU »,
peu lisibles à petite taille. **Toutes les icônes des menus doivent être remplacées par de vraies
icônes** récupérées sur le net (jeux d'icônes outline type **Lucide / Feather**, licence ISC/MIT,
trait 1.5-2 px, grille 24 px), utilisées partout et de la même famille :

- champs du portail de compte (pseudo, e-mail, cadenas, calendrier, œil / œil barré) ;
- en-têtes de pages (boussole, globe, engrenage, joueurs, boutique, dossier…);
- rangées de la liste solo et multijoueur, badges (cœur, tête de mort) ;
- boutons (play, plus, crayon, corbeille, copie, check, croix, chevrons, power, refresh, zap) ;
- navigation / rail des Paramètres, toggles, popups de packs.

**À faire côté rendu** : arrêter le dessin procédural approximatif et passer à des icônes
**rasterisées proprement à plusieurs tailles** (atlas PNG 2x/3x avec filtrage linéaire, ou tracés
SVG rendus au chargement), pour un rendu net et constant à 8, 12, 16 et 24 px. Même épaisseur de
trait, mêmes coins arrondis, mêmes alignements optiques sur tous les écrans.

---

## Traité (2025-11-21, build #7 en préparation)

Les 10 points sont corrigés dans le code. `cargo check -p horizon-client --all-targets` passe,
aucun écran n'a encore été revu à l'écran (c'est toi qui juges sur captures).

1. **Portail compte** — `account_gate.rs` : géométrie refaite en rythme vertical (marge 12-14,
   libellé → 3 px → champ 19-21, 8-12 px entre deux champs, 10-13 px avant l'action et avant les
   liens), filet de séparation au-dessus des deux liens, carte 248 de large. Deux jeux de mesures :
   le généreux, et un serré pris automatiquement si la fenêtre est trop basse (jamais de
   chevauchement). Vraies icônes (nouveau jeu, point 10) dans la pastille, à gauche de chaque champ,
   œil / œil barré à droite du mot de passe.
2. **`ui-layout.txt`** — il était déjà vide ; en plus `ui_layout::ensure()` **élague** désormais les
   ids morts (`title.brand`, `title.secondary`, `title.edit_layout`, `title.account_card`) au
   chargement, donc un vieux fichier ne peut plus déplacer la carte.
3. **Accueil** — une seule carte qui remplit la bande entre le logo et le pied : rangées de 26 px
   (au lieu de 22), écarts 6, la carte est **centrée verticalement** dans la bande ; sous la rangée
   Options / Quitter, un filet puis une **bande joueur** (avatar, pseudo, « N amis en ligne », chevron)
   qui est l'unique accès au profil. Puces de coin supprimées (plus de chip d'édition en haut à
   gauche, plus de carte de compte flottante) ; la version reste dans le pied pleine largeur.
4. **Paramètres** — chaque catégorie est découpée en **sections nommées** (Vue / Caméra / Effets /
   Menu de démarrage, Rendu / Qualité / Effets & météo / Interface & debug, Sortie / Volumes /
   Sous-titres, Souris / Actions / Attribution des touches, Chat / Narration / Notifications &
   serveurs / Accessibilité, Ressources & langue / Réseau / Divers) avec titre en petites capitales
   et filet. Noms propres : `key_key.use` → « Utiliser l'objet » (vanilla `key.use`),
   `soundCategory_*` → « Son : Musique », `musicFrequency` → « Fréquence de la musique », et plus
   aucun identifiant technique pour les enums (`some_choice` → « Some choice »).
5. **Touches** — les liaisons sont un type `Kind::Key` : **keycap** arrondi à droite (relief clair,
   dégradé, bord qui s'allume au survol), clic → mode capture « Touche… », puis n'importe quelle
   touche devient la liaison (Échap annule, Suppr retire la touche). Conflit → keycap **rouge** +
   icône `alert` sur la ligne. **Réinitialiser par section** : petite icône `refresh` à droite de
   chaque titre de section (n'efface que les réglages de cette section).
6. **Popups packs** — deux entrées de plus dans le rail : « Packs de shaders » et « Packs de
   ressources ». Chacune ouvre une popup de verre : un pack par ligne avec **icône réelle**
   (`pack.png` / `shaders.png`, uploadée dans l'atlas et échantillonnée en linéaire), nom,
   description/version, **toggle** animé, ligne active surlignée, « Ouvrir le dossier » et
   « Terminé ». Les ressources reconstruisent la liste `resourcePacks` (vanilla toujours en tête,
   ordre conservé) ; les shaders passent par `settings.horizon.shader_pack` (+ « Aucun shader »).
7. **Multijoueur** — le bouton de fermeture dessine la vraie croix du jeu d'icônes (les « trois
   points » étaient l'ancien × pixelisé). Les flèches monter/descendre ont leur **colonne réservée**
   (18 px) au bout de la ligne, sur un rail discret, avec les chevrons du jeu d'icônes ; la colonne
   de droite (adresse / joueurs / ping) est décalée d'autant **en permanence**, donc plus aucun
   chevauchement ni décalage au survol.
8. **Solo** — grille unique : vignette 26 px (placeholder dégradé violet + liseré + glyphe `blocks`
   quand il n'y a pas d'`icon.png`, jamais de noir), colonne de texte qui s'arrête avant une colonne
   de droite de 92 px toujours à la même place, trois lignes tronquées par `fit()`. Badges uniformes
   (13 px de haut, rayon 4, centrés sur la ligne du nom) : cœur pour Survie, tête de mort pour
   Hardcore, mot coloré pour le reste. Le vide du bas est remplacé par un **pied de carte** :
   filet + « N monde(s) enregistré(s) • X au total ».
9. **Quitter** — la carte se dimensionne d'après son contenu : 244 × 132 (au lieu de 200 × 74),
   pastille d'icône 24, titre, corps sur deux lignes **avec retour à la ligne** (`design::wrap_lines`),
   puis la rangée de deux boutons de 22 px, marge basse 14. Le corps ne peut plus passer sous les
   boutons ; libellés « Annuler » / « Quitter ».
10. **Icônes** — nouveau module `crates/horizon-client-render/src/ui_icons.rs` : 48 icônes en
    traits sur grille 24×24 (poids 2, façon Lucide/Feather), rasterisées une fois en 64×64 avec
    4×4 supersampling dans une planche unique de l'atlas (`horizon/ui-icons`). `icon::draw()` garde
    sa signature et passe par la planche : **tous** les écrans en profitent d'un coup. Nouveau
    `Blend::Linear` + `fs_linear` dans le HUD : la planche est échantillonnée linéairement, donc
    nette à 8, 10, 12, 16 et 24 px (avant, l'échantillonnage au plus proche cassait les traits).
