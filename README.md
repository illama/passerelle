<p align="center"><img src="plugin/org.illama.passerelle.sdPlugin/images/plugin@2x.png" width="128" alt=""></p>

# Passerelle

Les commandes de **Star Citizen** sur le **Stream Deck** : touches, bascules et molettes,
avec **vos** raccourcis lus directement dans le jeu. Écrit en Rust, entièrement en français.

Compatible avec tous les Stream Deck, y compris les modèles à molettes et écran
(Stream Deck +, clavier **Corsair Galleon 100 SD**).

## Ce que ça fait

- **Fonction** : déclenche n'importe quelle fonction du jeu. Passerelle reproduit le rythme
  attendu par le jeu : appui bref, appui long (0,25 / 0,5 / 1,5 s), double appui ou maintien.
  Quand une même touche porte plusieurs fonctions (appui court et appui long sur la même touche),
  c'est bien celle que vous avez choisie qui part.
- **Bascule** : fonction à deux états (train d'atterrissage, lumières, verrouillage…). Le titre
  affiche l'état à venir (« Déployer » / « Rentrer »). Un appui long remet l'affichage d'accord
  avec le jeu sans rien envoyer.
- **Molette** (Stream Deck +, Galleon 100 SD) : une fonction par sens de rotation et une à l'appui
  (zoom, puissance moteurs / boucliers, cibles…), avec les libellés sur l'écran au-dessus.
  « Fonction » et « Bascule » se placent aussi sur une molette.
- **Télémétrie** : affiche une valeur du jeu **en direct**, en jauge, en texte ou en voyant,
  avec seuils d'alerte (rouge clignotant). Sur une touche ou sur l'écran d'une molette.
  Un appui peut aussi déclencher une fonction du jeu.
- **Panneau** : canal (LIVE, HOTFIX, PTU, EPTU, TECH-PREVIEW), langue, durée d'appui,
  chemins manuels. Un appui relit les raccourcis.

## Télémétrie : ce qui peut s'afficher

Depuis la 4.10.3, Star Citizen publie son état sur votre PC (service local, port 2942).
C'est le jeu qui fournit ces données : rien n'est lu en mémoire.

| Catégorie | Valeurs |
| --- | --- |
| Personnage | santé, oxygène, faim, soif, température corporelle, pouls, intoxication, gravité, pression, posture, rôle, siège, solde aUEC |
| Environnement | radiation ambiante, température extérieure, air respirable |
| Vaisseau | nom, constructeur, type, coque, boucliers (global et par face), mode NAV/SCM, saut quantique prêt, lumières, portes, verrouillage |
| Vol | vitesse, hydrogène, carburant quantique, G, boost (réserve, actif, critique), altitude, altitude radar, vitesse verticale, densité atmosphérique, cap, posé, train, VTOL, transformation |
| Aides de vol | couplé, ESP, compensation de gravité, G-safe, croisière, limiteur, assistances, stabilité, vent, IFCS, prédiction de trajectoire, amplification de lumière |
| Alimentation | centrales, moteurs, armes, refroidisseurs, support de vie, gravité, capteurs, boucliers |
| Voyants d'alerte | alimentation, armes, propulseurs, boucliers, refroidissement, quantum, radar, proximité, impact, missile |
| Armes | armes prêtes et alimentées (ex. 4/4), préréglage, leurres et brouilleurs restants, cardans, tir alterné |
| Événements | mort, à terre, réapparition, assis / debout |

**Selon la version du jeu :** en 4.10.3, le jeu n'envoie **pas encore la coque, les boucliers, le
mode NAV/SCM ni les portes** (la touche affiche « Non fourni ») ; ils arrivent avec la 5.0.
Les données du vaisseau et des armes ne sont envoyées qu'une fois **assis à un poste**.

Toute autre valeur envoyée par le jeu (nouveautés d'un patch) apparaît aussi dans la liste.
La description des données est lue dans `StarCitizen.exe` : un patch qui ajoute des
valeurs ne demande pas de mise à jour de Passerelle.

**Activer la télémétrie** (une fois) : bouton « Activer la télémétrie du jeu » dans la page
de réglage de l'action, ou à la main :

```bat
setx GRPC_CLIENT_SERVER_ENABLED true
```

puis fermez complètement le jeu **et le lanceur RSI** (icône près de l'horloge comprise) et
relancez. En 5.0, c'est la ligne `server.game.telemetry.enabled = 1` dans `user.cfg`
(le bouton l'ajoute aussi).

## Points forts

- Lit `Data.p4k` directement, **ancien format ZIP64 et nouveau format p4k v2**, sans rien extraire.
- Prend en compte vos changements de touches en jeu (`actionmaps.xml`) **automatiquement**, en
  quelques secondes.
- Fonctions **en français**, même avec le jeu en anglais : Passerelle télécharge la traduction
  communautaire française (Circuspes) dans son propre dossier et la rafraîchit chaque semaine,
  sans toucher au jeu. Une traduction installée dans le jeu est prioritaire ; d'autres langues
  se choisissent dans le panneau.
- Touches affichées selon **votre disposition de clavier** (AZERTY : la touche « a » du jeu
  s'affiche « Q »), et envoyées par position physique, donc toujours justes.
- Un seul exécutable de 1,2 Mo, **aucun runtime à installer**. Les raccourcis du jeu sont mis en
  cache : démarrage instantané tant que le jeu n'est pas mis à jour.
- Plusieurs touches peuvent partager un modificateur sans se gêner (Maj tenue par une touche
  n'est pas relâchée par une autre).

Interface en **français ou en anglais**, selon la langue de l'application Stream Deck.

## Installation

1. Téléchargez `org.illama.passerelle.streamDeckPlugin` depuis les
   [versions](https://github.com/illama/passerelle/releases) et double-cliquez dessus.
2. Glissez une action **Star Citizen** sur une touche ou une molette et choisissez la fonction.

Prérequis : Windows 10 ou 11, application Stream Deck 6.5 ou plus récente.

## Limites connues

- Les fonctions sans touche clavier ou souris (joystick ou manette uniquement) sont grisées :
  assignez-leur une touche dans le jeu.
- Les boutons souris simulés peuvent être ignorés par le jeu pendant que la souris bouge
  (pilotage, visée) : préférez des touches clavier.
- Les boutons souris 6 à 10 et les axes ne peuvent pas être simulés.

## Compiler

```sh
./build.sh            # depuis Linux/WSL : tests, compilation Windows, paquet dans dist/
cargo test            # tests (dont un dialogue complet avec un faux Stream Deck)
```

Diagnostic sur une vraie installation (Windows) :

```sh
passerelle.exe --lire "C:\Program Files\Roberts Space Industries\StarCitizen\LIVE\Data.p4k"
```

Diagnostic de la télémétrie (jeu lancé) :

```sh
passerelle.exe --telemetrie "C:\…\StarCitizen\LIVE\Bin64\StarCitizen.exe"
```

Journal : `%APPDATA%\Passerelle\passerelle.log`.

---

Passerelle n'est ni approuvé ni affilié à Cloud Imperium Games. Star Citizen®, Squadron 42® et
Roberts Space Industries® sont des marques de Cloud Imperium Rights LLC.
