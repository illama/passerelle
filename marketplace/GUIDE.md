# Publier Passerelle sur le Marketplace Elgato — étapes

Durée côté Elgato : revue de **4 à 10 jours ouvrés**, puis jusqu'à 3 h de mise en ligne.
Sources : [devenir maker](https://docs.elgato.com/marketplace/become-a-maker),
[soumettre un produit](https://docs.elgato.com/maker-console/submitting-products),
[revue](https://docs.elgato.com/maker-console/review-process),
[règles](https://docs.elgato.com/guidelines/submissions).

## 1. Créer ton espace maker (une seule fois)

1. Va sur <https://maker.elgato.com> et connecte-toi avec ton compte Elgato.
2. Crée une **organisation** (par exemple « illama »).
3. Signe le **Maker Agreement** (obligatoire avant toute soumission).
4. Pas besoin de Stripe : Passerelle est gratuit.

## 2. Créer le produit

Dans la Maker Console : **Create product**, puis les trois étapes, avec ce qui est dans
[`FICHE.md`](FICHE.md) :

1. **Files** : type « Stream Deck Plugin », fichier `dist/org.illama.passerelle.streamDeckPlugin`
   de la dernière release GitHub.
2. **Details** : nom `Passerelle`, description anglaise, tags, gratuit, liens GitHub,
   **déclaration d'IA** (texte prêt dans la fiche).
3. **Media** : icône 288, vignette, 4 images de galerie (dossier `visuels/`), notes de version.

⚠ Le **nom** et le **prix** ne se modifient plus ensuite (sauf en écrivant à maker@elgato.com).

## 3. Pendant la revue

- Garde un œil sur tes e-mails : Elgato peut poser des questions (voir « Points qui peuvent
  faire réagir la revue » dans la fiche).
- En cas de doute avant d'envoyer : maker@elgato.com ou le Discord des makers
  (<https://discord.gg/4rTB7cYzyj>).

## 4. Ensuite, à chaque nouvelle version

1. Je construis la version (`./build.sh`) : le paquet est validé par l'outil d'Elgato.
2. Tu envoies le nouveau `.streamDeckPlugin` dans la Maker Console (nouvelle version du produit)
   avec ses notes de version en anglais. Chaque version repasse en revue.

## Régénérer les visuels

```sh
python3 outils/captures.py <données> <captures>      # pages de réglage (Chromium headless)
python3 outils/marketplace.py <touches> <captures> marketplace/visuels
```
