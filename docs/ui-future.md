# UI — la prochaine MAJ (feuille de travail)

Un endroit pour penser le layout avant de le coder. Ce qui est décidé ici devient une tâche.
Garde-fous à respecter : la grille `design::space` (12 / 16 / 8 / 4 · lignes 40 / 32 / 22 · rail
112), et tout ce qui est déplaçable reste éditable dans le jeu avec `F2`.

---

## 1. Ce qui existe aujourd'hui

| Page | Rôle | Forme |
|---|---|---|
| Menu principal | jouer, magasin, amis | 3 grandes cartes centrées |
| Jouer | mes mondes, mes amis, mes serveurs | rail 112 + liste |
| Amis | demandes, roster, recherche | colonne étroite centrée (maquette) |
| Profil | skin, pseudo, naissance, e-mail | 2 colonnes : skin · champs |
| Magasin | mods, ressources, shaders, skins | carte + onglets + grille |
| Paramètres | tout, en 6 groupes | carte + rail 112 + liste |
| Création de monde | monde / règles / packs | 3 panneaux |
| Portail de compte | connexion / inscription | carte centrée |

## 2. Les emplacements libres (les vraies questions de layout)

- [ ] **Un 4ᵉ bouton au menu principal ?** Il en a 3 (Jouer / Magasin / Amis). Une 4ᵉ carte
      casse la symétrie : soit 4 en 2×2, soit une rangée de 4 plus étroite, soit un 4ᵉ *plus petit*
      en dessous (style « Actualités »).
- [ ] **Où va une page d'accueil / actualités ?** Derrière le menu (une bande en bas), ou une page
      à part entière ? Une bande garde le menu à 3 boutons et donne de la vie.
- [ ] **Les cosmétiques** (chapeaux, capes, emotes) : un onglet du Magasin, ou une page
      « Collection » à côté du Profil ?
- [ ] **Les statistiques du joueur** (blocs cassés, temps de jeu, mondes) : dans le Profil, ou une
      page dédiée ?
- [ ] **Le chat entre amis** : panneau latéral dans Amis, ou bulle flottante visible partout ?
- [ ] **L'écran partagé** : où se choisit le nombre de joueurs ? Dans Jouer (au moment de lancer),
      ou dans une page « Dispositifs » ?
- [ ] **Le mode « j'héberge »** : un bandeau permanent en haut, ou une entrée dans Jouer ?

## 3. Pages à dessiner (à remplir)

### Accueil / Actualités
- contenu : nouveautés de la version, un monde récent, un ami en ligne
- forme envisagée :
- ce que je veux y voir en premier :

### Collection (cosmétiques)
- contenu :
- forme envisagée :
- liens avec le Profil :

### Statistiques
- contenu :
- forme envisagée :

### Chat / messages
- contenu :
- forme envisagée (panneau, bulle, onglet) :

## 4. Ce que je ne veux pas

<!-- les choses à éviter : trop de pages, trop de clics, des menus dans les menus… -->

-

## 5. Décisions prises

| Date | Décision |
|---|---|
| | |

## 6. Décision : Amis devient **Social** (idée de l'utilisateur, retenue)

Une seule page, deux panneaux. Le vide de la page Amis devient une conversation utile.

```
┌────────────────────────────────────────────────────────────────────────────────┐
│  [<]   Social                                                                   │
├──────────────────────┬─────────────────────────────────────────────────────────┤
│ ┌──────────────────┐ │  ┌────┐  MounsYT                              ● en jeu   │
│ │ 🔍 Rechercher…   │ │  │skin│  Survie · depuis 12 min                        │
│ └──────────────────┘ │  └────┘                                                 │
│  ☺+  <- carré 28×28  │ ─────────────────────────────────────────────────────── │
│  ┌──┐ MounsYT     ●  │   18:42  MounsYT   tu viens jouer ?                     │
│  ┌──┐ MounsTest   ○  │   18:43  Moi       oui, dans 2 min                      │
│                      │                         ┌────────────────────┐          │
│  ──────────────────  │                         │   [img]  capture   │          │
│  3 amis · 1 en ligne │  (📎) (🖼)  Écris un message…             [Envoyer]    │
└──────────────────────┴─────────────────────────────────────────────────────────┘
   ◄── 300 px ──►        ◄──────────── conversation ──────────────►
```

**La barre de recherche et le bouton d'ajout**
- à gauche : le champ de recherche ; à sa droite : **un bouton carré 28×28 à l'icône avatar+**
  (`☺+`). Pas de fenêtre d'ajout, pas de page à part.
- la barre sert aux **deux** usages : filtrer ses amis, et chercher un pseudo qui n'en est pas un.
- un pseudo trouvé qui n'est pas encore un ami s'affiche comme une **ligne de résultat** portant
  elle aussi l'icône `☺+` : un clic l'ajoute ;
- un pseudo déjà ami s'affiche comme une ligne normale, sans proposition d'ajout ;
- aucun résultat : « Aucun joueur trouvé », jamais du vide.

**Règles de layout**
- panneau gauche : 300, recherche (`ROW_S`) + bouton carré à sa droite, lignes d'ami `ROW` 40 avec
  pastille de présence, pied `3 amis · 1 en ligne` ;
- panneau droit : en-tête d'identité (skin 40, pseudo, statut, monde), historique, zone d'écriture
  de 40 avec pièce jointe et image ;
- sélection : la ligne choisie garde un fond `SURFACE_HI` et un bord accent.

**Découpage (jamais tout d'un coup)**
1. [ ] Layout deux panneaux + recherche + bouton carré + en-tête de conversation. Aucun protocole
       nouveau : la page se remplit et se voit immédiatement.
2. [ ] Messages texte : le relais passe des notes courtes à de vrais messages, historique gardé
       dans le dossier du joueur (`social/<key>.json`, taille plafonnée).
3. [ ] Images : redimensionnées avant envoi, taille maximale stricte, affichées dans la
       conversation. Après le texte, jamais avant.
