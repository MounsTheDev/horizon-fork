# Polissage UI — la grille unique

Objectif : que les pages qu'on a créées (Jouer, Amis, Profil, Magasin, Paramètres, Création de
monde) aient l'air **d'un seul jeu**, pas de six écrans faits à six moments.

État : grille posée dans `design::space`, appliquée à Jouer, Amis et Paramètres.
Reste : Profil, Magasin, Création de monde, puis vérification sur captures.

Règle de travail : rien n'est « corrigé » parce qu'on le sent. Chaque point ci-dessous a une
mesure avant → une mesure après, et se vérifie sur capture.

---

## 1. L'échelle (tout le reste en découle)

Une seule échelle, multiples de 4 :

| Nom | Valeur | Usage |
|---|---|---|
| `GUT` | 16 | marge intérieure d'une carte |
| `SIDE` | 12 | distance au bord de la fenêtre |
| `GAP` | 8 | entre deux blocs |
| `GAP_S` | 4 | entre deux lignes d'un même bloc |
| `ROW` | 40 | ligne principale (un monde, un ami, un serveur) |
| `ROW_M` | 32 | ligne secondaire (un résultat, un pack) |
| `ROW_S` | 22 | ligne compacte (un réglage) |
| `TITLE` | 20 | hauteur du bloc de titre |
| `PILL` | 20 | hauteur d'une pilule ou d'un bouton de ligne |

Interdits : 36, 46, 26, 18, 14 (on les remplace par la case la plus proche de l'échelle).

## 2. Le cadre, identique partout

Toutes les pages secondaires partagent le même squelette :

```
┌──────────────────────────────────────────────┐  SIDE 12
│  [<]  Titre                    [action]      │  TITLE 20   (ligne de tête)
│  sous-titre                                  │  +18
│  ┌─ rail 112 ─┐  ┌──── contenu ────┐         │  GAP 8
│  │            │  │                 │         │
│  └────────────┘  └─────────────────┘         │
└──────────────────────────────────────────────┘
```

- bord de fenêtre : **12** (aujourd'hui : Jouer 8, Paramètres 10, Amis 14, Magasin 14) ;
- rail : **112** de large, lignes de 22, écart 4 (aujourd'hui : Jouer 84, Paramètres 112) ;
- contenu : commence à `rail + 16` (aujourd'hui : Jouer +8, Paramètres +?) ;
- titre : même **x**, même **y** sur toutes les pages ;
- bouton retour : **20×18** à `[12, 8]`, identique partout.

Exception assumée : **Amis et Profil** gardent leur colonne étroite centrée (358) parce que la
maquette l'exige. Mais la **barre de titre** reste celle du cadre commun : c'est elle qui donne
l'impression de continuité.

## 3. Les textes

- Partout où la largeur est **fixe**, le texte passe par `design::fit` (coupe + « … »).
  - Paramètres : **0 usage aujourd'hui** → chaque nom de pack ou de réglage peut sortir de sa colonne.
  - Amis : **1 usage** → un pseudo long chevauche le bouton *Rejoindre*.
- Une colonne de texte ne dépasse jamais `largeur_disponible - 8`.
- Deux textes sur la même ligne : chacun sa zone calculée, jamais « l'un après l'autre ».
- Les sous-titres utilisent `design::wrap_lines` (2 lignes max, coupe propre).

## 4. Les états (ce qui fait « vivant »)

Pour chaque élément cliquable, les quatre états doivent exister et être **distincts** :

| État | Traitement |
|---|---|
| normal | fond `SURFACE`, bord `EDGE` |
| survol | fond `SURFACE_HI`, bord `ACCENT` à 40 % |
| pressé | fond assombri de 10 %, texte à 90 % |
| désactivé | texte `MUTED`, aucun survol |

À vérifier page par page — un bouton qui ne réagit pas au survol donne l'impression d'un bug.

## 5. Le défilement

- La barre n'apparaît **que** s'il y a de quoi défiler.
- Une ligne qui touche le bord de la liste est **coupée** au bord, jamais dessinée par-dessus
  l'en-tête ou sous le pied de page.
- La molette ne fait jamais défiler deux listes à la fois.

---

## 6. Page par page — ce qui change

### Jouer
- [x] bord 8 → **12**, rail 84 → **112** (`design::space::SIDE/RAIL`)
- [x] lignes 40, écart 4 → **écart 8**
- [x] bouton d'action de la tête : hauteur `TITLE`, aligné sur le titre
- [ ] pseudos et noms de mondes coupés à la largeur de la ligne moins le bouton

### Amis
- [x] lignes 36 → **40** (même hauteur que Jouer)
- [ ] écart 8 conservé, mais la pilule *Rejoindre* passe à 62×20 et **le pseudo s'arrête avant**
- [ ] la barre de recherche : 18 → **22** de haut
- [x] le rail des onglets : mêmes 112 que partout

### Profil
- [ ] les trois champs (pseudo, naissance, e-mail) : même largeur, écart 8
- [ ] l'aperçu du skin : 64×128, aligné sur le haut du premier champ
- [ ] le bouton *Changer de skin* à la même hauteur que les champs

### Magasin
- [ ] la grille de skins : écart 12, cartes 76, jamais de carte coupée en bas
- [ ] les onglets : hauteur 22, écart 4, même style que le rail de Jouer
- [ ] le bouton *Télécharger / Équipé* : une seule largeur pour toutes les cartes

### Paramètres
- [x] chaque libellé passe par `fit` (déjà le cas : vérifié ligne 965 et 1218)
- [x] rail et recherche ramenés à `ROW_S` 22 et écart 4
- [x] le rail : 112, même rythme que Jouer et Amis

### Création de monde
- [ ] les trois panneaux (Monde / Règles / Packs) : largeurs égales, gouttière 16
- [ ] les lignes de règle : 22, écart 4
- [ ] le pied (Annuler / Créer) : boutons 96×20, alignés à droite, écart 8

---

## 7. Protocole de vérification

1. Fenêtre **1280×720** : une capture par page → je compare aux mesures ci-dessus.
2. Fenêtre **1920×1080** : les mêmes captures → rien ne doit s'étirer ni se coller.
3. À chaque correction, je note la mesure avant/après ici.
4. Le fichier `ui-layout.txt` (éditeur F2) reste la soupape : ce qui est déplaçable se règle
   sans recompiler.
