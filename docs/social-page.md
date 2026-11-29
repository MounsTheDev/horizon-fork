# La page Social — liste et conversation

Une seule page remplace l'ancien onglet « Amis » : **les amis à gauche, la conversation à
droite**. L'onglet Profil et l'onglet Compte restent ceux du hub, atteignables par les trois
pastilles du haut (`Amis` / `Profil` / `Compte`).

## Ce que la page fait

| Zone | Contenu |
|---|---|
| Barre du haut | fermer (`x`), titre `Social`, les compteurs (`3 en ligne · 8 amis · 1 demande`), les trois pastilles |
| Panneau gauche (264 px) | champ de recherche, bouton carré `+`, la liste, la ligne d'état en bas |
| Ligne d'ami | pastille d'initiale colorée, pseudo, point de présence, statut (`En ligne`, `Dans <monde>`, `Hors ligne`) |
| Demande reçue | la ligne passe en tête avec une pastille `Accepter` : un clic accepte |
| Demande envoyée | `demandé`, en gris |
| Panneau droit | en-tête (point, pseudo, statut, `Rejoindre` si l'ami héberge), historique, champ d'écriture, `Envoyer` |

Rien n'est dessiné pendant une I/O : la page lit le carnet et les conversations au moment du
dessin, sans réseau bloquant. Une recherche de pseudo part dans un fil, comme les autres
requêtes du hub.

## Touches

| Touche | Effet |
|---|---|
| Clic sur un ami | ouvre la conversation, le curseur va dans le champ |
| `Entrée` | envoie le message (ou lance la recherche d'ami si le champ de recherche a le focus) |
| `Maj+Entrée` | ne fait rien : la place est gardée pour les sauts de ligne |
| `Tab` | passe du champ de recherche au champ du message |
| `Échap` | quitte le champ, puis ferme la page |
| Molette | remonte l'historique de la conversation, 3 messages par cran |

## Les messages

Aucun nouveau protocole. Le relais transporte déjà des **notes** courtes entre deux joueurs
(`ToRelay::Note`) ; un message est une note préfixée `msg:`.

- **Émission** : `social_chat::send` écrit le message dans le fichier **avant** de le confier au
  relais, pour qu'il s'affiche immédiatement même sans réseau.
- **Réception** : `social_hub::take_note` voit le préfixe et range le message dans la
  conversation, sans toucher au carnet d'amis.
- **Boîte aux lettres** : si l'ami est hors ligne, le relais garde la note et la remet à sa
  prochaine connexion. Ce n'est pas un chat instantané, c'est un courrier qui arrive vite.
- **Limites** : 400 caractères, sauts de ligne retirés (ils couperaient la ligne du relais).

## Les fichiers

```
~/.local/horizon-client/<version>/social/<clé publique de l'ami>.json
```

Un tableau de messages, le plus ancien d'abord :

```json
[
  { "at": 1763841720, "mine": true,  "text": "salut" },
  { "at": 1763841795, "mine": false, "text": "ça va ?" }
]
```

- 200 messages gardés par conversation, les plus vieux partent.
- Un fichier absent ou illisible est une conversation **vide**, jamais une erreur : une
  conversation qui ne se charge pas ne doit pas empêcher la page de s'afficher.
- L'heure affichée est celle du joueur (`date +%z`), pas UTC.

## Ce qui reste

- **9c** : envoyer le skin porté aux amis (canal `horizon:skin`).
- Un signal « message reçu » quand la page n'est pas ouverte (une pastille sur le bouton Social
  du menu principal).
- Le défilement de la liste quand il y a plus d'amis que de place (aujourd'hui les premiers
  visibles seulement ; la recherche sert de raccourci).
- Les images dans la conversation.
