# Idées de MAJ — carnet partagé

Un seul fichier pour tout noter : ce qui est fait, ce qui reste, et les idées en vrac.
On ajoute une ligne à la fin, on coche quand c'est livré. Rien n'est perdu.

Légende : `[x]` fait · `[~]` en cours · `[ ]` à faire · `[?]` à décider

---

## 1. Jouer avec un ami (le cœur du sujet)

- [x] Un compte = un skin, ses réglages, ses amis, ses mondes.
- [x] Recherche d'un joueur par pseudo, demande d'ami, accepter / refuser.
- [x] Liste d'amis avec présence (« en ligne », « dans un monde »).
- [x] Bouton **Rejoindre** à côté d'un ami qui partage un monde.
- [x] Partager un monde depuis le jeu, avec un code.
- [x] Point de rendez-vous (relais) démarré **invisiblement** avec le jeu.
- [x] Adresse fixe (`bore.pub:40256`) : plus rien à recopier d'une session à l'autre.
- [~] Dossier « prêt à jouer » pour un ami (jeu + ressources + réglage déjà dedans).
- [ ] Version **Windows** native (compilation croisée), pour un simple double-clic.
- [ ] Repli documenté : WSL, si le build Windows pose problème.

## 2. Skins

- [x] Le skin s'applique **vraiment** en jeu (atlas + modèle joueur), plus de faux resource pack.
- [x] Aperçu du skin porté dans le profil.
- [x] Sélecteur de skins (« Par défaut » + tous les skins possédés).
- [x] Importer un skin par **glisser-déposer** d'un PNG sur la fenêtre.
- [ ] **Voir le skin des autres joueurs** (envoyer son PNG par la connexion de jeu, canal
      `horizon:skin`). Aujourd'hui chacun ne voit que le sien.
- [ ] Choisir le modèle Classic / Slim et que ça se voie chez les autres.
- [ ] Galerie de skins du magasin → « Équipé » directement sans repasser par le disque.

## 3. Menus et interface

- [x] Menu principal à 3 boutons (Jouer / Magasin / Amis).
- [x] Page **Jouer** : Mondes, Amis, Serveurs, plus les mondes du réseau local.
- [x] Page **Paramètres** unique (fin des menus intermédiaires).
- [x] Éditeur de disposition en jeu (`F2`), sans recompiler.
- [x] Assistant de création de monde complet : monde, **règles de jeu**, packs.
- [x] Magasin à 4 onglets, cartes de skins, défilement correct.
- [ ] Notifications discrètes (ami qui se connecte) hors de la page Amis.
- [ ] Filtrer / trier les amis (en ligne d'abord, par dernière activité…).
- [ ] Historique des mondes rejoints (rejouer chez le même ami en un clic).

## 4. Compte

- [x] Portail d'authentification au lancement, contournable.
- [x] Profil : pseudo, date de naissance, e-mail.
- [?] Récupérer l'e-mail depuis le serveur (fonction SQL à ajouter côté Supabase).
- [ ] Changer de mot de passe dans le jeu.
- [ ] Supprimer son compte depuis le jeu.

## 5. Robustesse (ce qui nous a coûté du temps)

- [x] Demande d'ami muette quand la personne est déjà dans la liste.
- [x] Deux demandes croisées restaient bloquées en « envoyée » : maintenant amitié directe.
- [x] Présence refusée par le relais après ouverture d'un monde (signature périmée).
- [x] « Rejoindre » inopérant : le traducteur de codes n'était pas branché dans ce binaire.
- [ ] Écrire un test qui reproduit « deux demandes croisées » pour que ça ne revienne pas.
- [ ] Un message clair dans l'interface pour chaque échec (jamais un clic muet).

## 6. Idées en vrac (à trier plus tard)

- [ ] Un bouton « Inviter » qui envoie un message avec l'adresse prête.
- [ ] Salon vocal ? (hors jeu, mais c'est la demande suivante en général)
- [ ] Mode « regarder » un ami sans le rejoindre.
- [ ] Skins animés / capes.
- [ ] Marché : installer un mod sans quitter le jeu.
- [ ] Sauvegarde des mondes dans le cloud.

---

## 7. Idée n°1 — Écran partagé jusqu'à 4, avec les invités  `[?]`

**Le but :** sur un même ordinateur, jusqu'à 4 joueurs côte à côte — et des amis qui rejoignent
la même partie depuis chez eux, en même temps.

**Ce qui existe déjà (bonne surprise) :**
- [x] Le moteur gère l'écran partagé jusqu'à **16 joueurs** (`split_layout::MAX_PLAYERS`), avec
      une disposition calculée par nombre de joueurs (`ROWS` : 2, 3, 4… jusqu'à 16).
- [x] Chaque siège a son `Game`, ses réglages (`options` par siège), son HUD, sa caméra et ses
      sons (`game/runtime/split/` : `frames`, `hud`, `pads`, `players`, `windows`).
- [x] Un écran de **configuration** des fenêtres existe (`split/setup.rs` + `split_layout::Draft`) :
      plusieurs moniteurs, où placer chaque joueur, « Appliquer ».
- [x] Les manettes sont détectées et proposées une par une (`pads.rs`), un siège par manette.

**Ce qui manque pour en faire une fonction simple :**
- [ ] Un **bouton** dans notre page Jouer : « Écran partagé · 2 / 3 / 4 joueurs », qui lance la
      configuration puis le monde — aujourd'hui ça vit dans des écrans séparés du nouveau design.
- [ ] Un **mix local + réseau** : 2 joueurs sur le canapé **et** 2 amis qui rejoignent. Chaque
      siège local compte comme un joueur dans le monde hôte (comme un invité LAN).
- [ ] Départager les entrées : qui a la manette 1, qui a la 2, et pour les 2 autres : clavier +
      souris ? deux claviers ? (question ouverte, voir plus bas)
- [ ] Quelques réglages par siège à exposer simplement : nom du joueur, skin, modèle.
- [ ] Un garde-fou de performance : 4 vues = 4 rendus. Sur cette machine (7 Go, 4 cœurs) il
      faudra sans doute limiter la distance de rendu quand on est 3 ou 4.

**Règle d'entrée (décidée) : un dispositif = un joueur.**
- 1 clavier → 1 joueur.
- 2 claviers → 2 joueurs (chacun son clavier, pas de partage).
- 2 manettes → 2 joueurs.
- Mélange accepté : clavier 1 + manette 1 + manette 2 = 3 joueurs.
- Donc : autant de joueurs locaux que de dispositifs détectés, sans jamais deux joueurs sur le
  même clavier.

**Conséquence technique à vérifier :**
- Les **manettes** savent déjà qui est qui (`pads.rs` : une manette, un siège) : rien à faire.
- Les **claviers** non : le jeu reçoit le clavier par la fenêtre, sans savoir *quel* clavier a
  frappé. Pour deux claviers il faut lire les périphériques directement (evdev sous Linux,
  Raw Input sous Windows) et attribuer chaque clavier à un siège. C'est le vrai travail de cette
  idée, et il se fait en deux temps : d'abord manettes + 1 clavier (déjà possible), ensuite
  plusieurs claviers.

**Questions encore ouvertes :**
- [?] 4 joueurs maximum, ou reste-t-on sur les 16 possibles en laissant les réglages cachés ?
- [?] Écran partagé + amis : les invités voient **leur** plein écran (normal) et seuls les joueurs
      locaux partagent l'écran — c'est bien ça ?
- [?] La configuration multi-moniteurs : on la garde (utile en lan party) ou une seule fenêtre
      découpée pour simplifier ?
- [?] À 3-4 joueurs, on baisse automatiquement la distance de vue, ou on laisse ramer et on
      prévient ?

## 8. Mes idées (à toi de choisir)

Classées par « effet ressenti ÷ travail ». Les trois premières réutilisent ce qui existe déjà.

### A. L'invitation qui arrive tout seule  `[ ]`
Aujourd'hui il faut partager un monde puis que l'ami aille cliquer Rejoindre. Demain : dès que tu
partages, une **notification** s'affiche chez ton ami — « MounsYT t'invite dans « Survie » · [Rejoindre] ».
On a déjà tout : la présence sait que tu es dans un monde, et le relais transporte des notes.
Effort faible, effet très fort : c'est LE geste que les gens attendent.

### B. Un vrai mini-chat entre amis  `[ ]`
Le relais transporte déjà des messages courts (24 caractères aujourd'hui, extensible). Un panneau
de conversation dans l'onglet Amis, avec un point rouge quand il y a du nouveau.
Ça évite de passer par Discord pour dire « attends 2 min ».

### C. Revoir le skin des autres joueurs  `[ ]`
Déjà dans la liste (canal `horizon:skin`) : chacun envoie son PNG à la connexion. Sans ça, ton ami
te voit avec un skin généré, ce qui casse l'effet « c'est bien lui ».

### D. Premier lancement en 3 étapes  `[ ]`
Un écran unique au premier démarrage : « crée ton compte », « ajoute ton ami avec son pseudo »,
« partage un monde ». Le dossier prêt que tu envoies à un ami se lance alors sans aucune question.

### E. Statut détaillé des amis  `[ ]`
« en ligne » ne dit rien. Le relais sait déjà dans quel monde ils sont : afficher
« MounsYT · Survie · depuis 12 min », et pour les autres « dans les menus ».

### F. Ne pas perdre la session  `[ ]`
Déconnexion ou plantage réseau : garder le monde de l'hôte ouvert quelques minutes et proposer
« Se reconnecter » au lieu de renvoyer l'invité au menu. Le monde, lui, existe déjà côté hôte.

### G. Héberger sans jouer  `[ ]`
Un mode « J'héberge » qui garde le monde et le point de rendez-vous actifs alors que ton jeu est
dans les menus ou fermé — pour que tes amis puissent jouer même quand tu ne joues pas.

### H. Réglage automatique selon la machine  `[ ]`
Détecter 4 cœurs / 7 Go et proposer un profil « équilibré » : distance de vue, écran partagé,
nombre de chunks. C'est ce qui évitera les ralentissements à 3 ou 4 joueurs.

### I. Envoyer un monde à un ami  `[ ]`
Depuis la page Mondes : « Envoyer ce monde » → un `.zip` prêt à ouvrir chez lui, ou un dépôt
partagé. Complète bien le dossier prêt à jouer.

### J. Après un plantage, un vrai dialogue  `[ ]`
Les rapports sont déjà écrits dans le dossier du jeu. Au redémarrage : « Le jeu s'est arrêté
(rapport du 22/11 18:40) · [Voir] [Envoyer] » — utile pour toi comme pour moi.

### K. Accessibilité et confort  `[ ]`
Taille d'interface automatique à la première ouverture, mode daltonien, sous-titres des sons,
et un réglage « réduire les animations » pour les machines modestes.

## 9. Idée n°2 (à toi) — Une popup « Quoi de neuf » à chaque version  `[ ]`

**Le but :** au lancement, si le jeu a changé depuis la dernière fois, une petite fenêtre résume
les nouveautés — 3 à 5 lignes, lisibles, avec un bouton « Compris » et un lien « Tout voir ».

**Pourquoi c'est une bonne idée, et pas juste du décoratif :**
- Ce soir, tu ne peux pas savoir que « Rejoindre » a été réparé, que les skins s'appliquent
  vraiment, que la création de monde a des règles de jeu : rien ne te le dit.
- C'est ce qui évite de re-tester à l'aveugle et de croire qu'un bug est encore là.
- Ça donne un rythme : « nouvelle version = nouvelle popup », donc on sait qu'on a bien la bonne.

**Comment je le ferais (simple et solide) :**
- Le jeu a déjà une version (`0.1.0`) : je la lis, et je garde dans le dossier du joueur le numéro
  de la dernière version qu'il a vue (`whats-new.txt`).
- Si le numéro a changé → popup. Sinon, rien. Une seule fois par version, jamais de harcèlement.
- Le texte vient d'un fichier `docs/whats-new.md` **embarqué dans le binaire** : pas de réseau,
  pas de téléchargement, et ça marche même hors ligne.
- Contenu au format « 3 lignes max par version » : une ligne = un changement visible par le joueur.
  Les détails techniques restent dans `docs/`, pas dans la popup.
- Au premier lancement (aucune version notée), la popup se remplace par l'écran en 3 étapes
  (idée D) : on ne noie pas un nouveau joueur sous un changelog.

**Détails de forme :**
- [ ] Titre « Nouveautés · version X », fond sombre, la même famille visuelle que le reste.
- [ ] 3 à 5 puces, une icône par puce (ami, skin, monde…).
- [ ] Deux boutons : « Compris » et « Tout l'historique ».
- [ ] Fermable avec Échap, jamais bloquante pour jouer.
- [ ] Une ligne « Version installée : X » quelque part dans Paramètres, pour vérifier ce qu'on a.

**Coût :** faible — c'est de l'affichage plus un fichier de texte ; rien de réseau, rien de risqué.
Il faut juste que je tienne `docs/whats-new.md` à jour à chaque build, ce que je ferai.

## 10. Idée n°3 (à toi) — Un traducteur de mods Java → Rust  `[?]`

**Le but :** prendre un mod Minecraft Java (`.jar` Fabric/NeoForge) et en obtenir quelque chose qui
tourne dans Horizon, sans réécrire à la main.

**La vérité d'abord, sans enrobage :**
- **Traduire automatiquement le *code* Java en Rust : non.** Le mod appelle l'API de Minecraft
  Java (des milliers de classes) ; Horizon n'a ni JVM ni cette API. Un traducteur devrait
  réinventer Minecraft Java pour que le code traduit trouve ses appuis. C'est le mur sur lequel
  tous les projets de ce genre se sont arrêtés.
- **Traduire ce qui est *données* : oui, et c'est beaucoup.** La majorité d'un mod n'est pas du
  code : recettes, tables de butin, tags, biomes, modèles, textures, sons, traductions,
  datapacks, structures. Ces parties-là sont des fichiers, et Horizon sait déjà les lire (packs
  de ressources + datapacks). Un `.jar` bien fourni peut donc être **importé**, pas traduit.

**Le plan réaliste, en trois étapes :**

- [ ] **Étape 1 — Importateur de contenu (gros gain, risque faible).**
      Ouvrir un `.jar`, prendre `assets/` et `data/` dedans, et en faire un pack Horizon :
      textures, modèles, sons, traductions, recettes, butin, tags. Résultat honnête : « le
      contenu de ce mod est là ; sa logique, non ». Ça couvre beaucoup de petits mods (jolies
      briques, nouveaux minerais décoratifs, nourriture, variantes de textures).
- [ ] **Étape 2 — Le rapport d'analyse.**
      Lire le `.jar` et dire clairement : combien de contenu, combien de code, quelles classes de
      l'API Java sont utilisées, et un verdict par mod : **importable** · **importable en partie
      (logique à réécrire)** · **hors de portée**. Un outil qui dit la vérité vaut mieux qu'un
      outil qui promet.
- [ ] **Étape 3 — Générateur de squelette Rust.**
      Pour la partie déclarative (déclaration d'items, blocs, recettes, nourriture), produire un
      fichier Rust déjà correct — les registres, les ids, les propriétés — qu'il ne reste qu'à
      compléter pour les comportements. On écrit alors 20 lignes au lieu de 300.

**Ce que je refuserai de faire :** maquiller cette limite. Un `.jar` ne sera **jamais**
« installé » dans ce moteur, et un bouton « Traduire » qui prétendrait le contraire ferait perdre
des heures à tout le monde.

**La voie officielle reste :** le registre de mods Horizon (`.hmod`), avec un vrai portage pour
les mods qui ont du succès. L'importateur, lui, sert à rendre le portage beaucoup moins cher.

## Tes idées

<!-- ajoute ici, une ligne par idée, on trie ensemble ensuite -->

-
