# Construire vite — mesures, pas impressions

Machine : 4 cœurs, 7 Go de RAM, pas de swap. Tous les chiffres ci-dessous sont mesurés sur ce
poste, pas estimés.

## Où passe le temps (profil `ui`, retouche d'un fichier de menu)

| étape | temps |
|---|---|
| `horizon-mod-points` | 2 s |
| `horizon-client-input` | 17 s |
| `horizon-client-render` (184 k lignes) | 2 min 10 |
| `horizon-client-lib` (menus, 209 k lignes) | 6 min 20 |
| `horizon-mod-wasm` | 3 min 45 |
| `horizon-client` (moteur) | 3 min 20 |
| `horizon-mod-render`, `horizon-mod-host` | 9 s |
| `horizon-game` (le binaire : monomorphisation) | **9 min 30** |
| **link final de 208 Mo** | **3 s** |

Deux conséquences, contre l'intuition :

- **Le linker n'est pas le problème.** 3 s pour 208 Mo. Installer `mold` ou `lld` ne gagnerait
  rien ; le temps est dans `rustc`, pas dans `ld`.
- **Le binaire lui-même coûte 9 min 30.** `horizon-game` est petit mais instancie tout le client :
  c'est de la monomorphisation, pas de la compilation de code écrit.

## Les trois leviers, mesurés

| réglage | temps d'une retouche de menu |
|---|---|
| `ui`, `CARGO_BUILD_JOBS=1` (l'ancien réglage) | **38 min 35** |
| `ui`, `CARGO_BUILD_JOBS=2` | **27 min 29** |
| `menus`, `CARGO_BUILD_JOBS=3` | **6 min 43** |
| link seul | 3 s |

Pic de mémoire : 4,2 Go pour `ui` à 2 jobs (400 Mo libres à la pire seconde : ça passe, mais le
jeu ne doit pas tourner en même temps) ; 1,4 Go pour `menus` à 3 jobs.

## Ce qui est en place

- `~/build-horizon.sh [fast|ui|menus]`, **2 jobs** par défaut.
- Profil `menus` dans `Cargo.toml` : `opt-level = 0`, `codegen-units = 256`, dépendances à
  `opt-level = 1`. Rien à optimiser ⇒ presque rien à faire pour rustc.
- Les lanceurs prennent **le binaire le plus récent** parmi `fast`, `ui`, `menus`.

## Quand utiliser quoi

| profil | usage | temps |
|---|---|---|
| `menus` | regarder les menus, corriger des placements | ~7 min |
| `ui` | jouer, tester en jeu, mesurer | ~27 min |
| `fast` | version livrable à une autre personne | ~45 min |

Le jeu tourne plus lentement en `menus` (pas d'optimisation) : les menus sont identiques, les
images par seconde non.

## Si un jour il faut descendre sous 3 minutes

Le seul vrai levier qui reste est **structurel** : sortir les menus de `horizon-client-lib` dans
une petite crate qui ne dépend que de `horizon-client-render` et d'un trait d'actions. Une
retouche ne recompilerait alors que cette crate (1 à 2 min) plus le binaire. C'est un
déménagement de dizaines de fichiers, à faire quand le rythme des retouches le justifiera.

Autres pistes, non retenues :

- `lld`/`mold` : sans effet, le link fait 3 s.
- `sccache` : n'aide pas entre deux retouches du même arbre.
- `incremental = false` : ne rend pas la recompilation d'une grosse crate plus rapide.
- `CARGO_BUILD_JOBS=4` : dépasserait la RAM quand deux grosses crates se chevauchent.
