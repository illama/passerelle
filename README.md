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
- **Panneau** : canal (LIVE, HOTFIX, PTU, EPTU, TECH-PREVIEW), langue, durée d'appui,
  chemins manuels. Un appui relit les raccourcis.

## Points forts

- Lit `Data.p4k` directement, **ancien format ZIP64 et nouveau format p4k v2**, sans rien extraire.
- Prend en compte vos changements de touches en jeu (`actionmaps.xml`) **automatiquement**, en
  quelques secondes.
- Libellés dans la langue du jeu ; les traductions communautaires
  (`data\Localization\<langue>\global.ini`) sont reconnues, le français compris.
- Touches affichées selon **votre disposition de clavier** (AZERTY : la touche « a » du jeu
  s'affiche « Q »), et envoyées par position physique, donc toujours justes.
- Un seul exécutable de 1,2 Mo, **aucun runtime à installer**. Les raccourcis du jeu sont mis en
  cache : démarrage instantané tant que le jeu n'est pas mis à jour.
- Plusieurs touches peuvent partager un modificateur sans se gêner (Maj tenue par une touche
  n'est pas relâchée par une autre).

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

Journal : `%APPDATA%\Passerelle\passerelle.log`.

---

Passerelle n'est ni approuvé ni affilié à Cloud Imperium Games. Star Citizen®, Squadron 42® et
Roberts Space Industries® sont des marques de Cloud Imperium Rights LLC.
