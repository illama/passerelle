# Fiche Marketplace Elgato — Passerelle

Tout ce qui se saisit dans la Maker Console, **en anglais** (exigence d'Elgato).
Les traductions françaises en italique sont là pour toi, ne pas les coller.

## Étape « Files »

- **Type de produit** : Stream Deck Plugin
- **Fichier** : `dist/org.illama.passerelle.streamDeckPlugin` (créé et validé par `@elgato/cli`)

## Étape « Details »

- **Name** : `Passerelle`
  *Nom de marque, accepté tel quel. Ne pas mettre « Star Citizen » dans le nom (marque de CIG).*
- **Description** : contenu de [`description-en.txt`](description-en.txt) (1 471 caractères, limite 1 500).
- **Tags** : `Star Citizen`, `Gaming`, `Space Sim`, `Telemetry`, `Keybinds`, `Macros`, `Stream Deck +`
- **Price** : Free
- **Additional links** :
  - Source / Support : `https://github.com/illama/passerelle`
  - Issues : `https://github.com/illama/passerelle/issues`
- **Privacy policy** : non requise (aucune donnée personnelle collectée, aucun compte).

### AI usage (déclaration obligatoire)

> AI disclosure: Passerelle's code, icons and listing images were developed with the help of
> an AI coding assistant (Anthropic Claude). The maker defined the features, directed the
> work and tested the plugin in game. The gallery shows the plugin's real interface and key
> rendering; no AI-generated artwork or game imagery is used.

*Traduction : le code, les icônes et les visuels ont été développés avec l'aide d'un assistant
de programmation IA (Claude) ; tu as défini les fonctions, dirigé le travail et testé en jeu.
Adapte si besoin, mais reste exact : Elgato refuse les produits jugés « entièrement faits par
IA » et demande une déclaration claire.*

## Étape « Media »

| Champ | Fichier | Taille |
| --- | --- | --- |
| App icon | `visuels/icon-288.png` | 288 × 288 |
| Thumbnail | `visuels/thumbnail.png` | 1920 × 960 |
| Gallery 1 | `visuels/gallery-1.png` — fonctions et rythme | 1920 × 960 |
| Gallery 2 | `visuels/gallery-2.png` — télémétrie | 1920 × 960 |
| Gallery 3 | `visuels/gallery-3.png` — molettes et écran | 1920 × 960 |
| Gallery 4 | `visuels/gallery-4.png` — bascules et réglages | 1920 × 960 |

Aucune image du jeu (droits de CIG) : uniquement l'interface réelle du plugin et ses touches.

### Release notes (première version)

> First Marketplace release.
> - Function, Toggle, Dial and Telemetry actions for Star Citizen, on keys and Stream Deck + dials.
> - Reads the game files and your own key bindings; exact tap / long press / double tap / hold timing.
> - Live telemetry from Star Citizen 4.10.3+ (80+ values: vitals, radiation, fuel, warnings, countermeasures…).
> - English and French interface.

## Points qui peuvent faire réagir la revue (à expliquer si on te le demande)

- **Simulation de touches** (SendInput) : c'est le principe même du plugin, comme tout plugin de macros.
- **Commandes lancées** : `setx GRPC_CLIENT_SERVER_ENABLED true` uniquement quand l'utilisateur clique
  « Enable game telemetry » ; `curl` (fourni avec Windows) pour la traduction française, seulement
  si le Stream Deck est en français.
- **Téléchargement** : uniquement la traduction communautaire depuis GitHub, stockée dans
  `%APPDATA%\Passerelle`, jamais dans le dossier du jeu ni du plugin.
- **Exécutable non signé** : Elgato n'exige pas de signature ; Windows SmartScreen peut avertir.
