// Passerelle — traduction des pages de réglage (français → anglais).
// Les pages sont écrites en français ; si le logiciel Stream Deck n'est pas en
// français, tout le texte affiché (y compris celui ajouté plus tard) est traduit.
"use strict";

const I18N = {
  anglais: false,
  exact: {
    // Titres et intitulés
    "Passerelle — Fonction": "Passerelle — Function",
    "Passerelle — Bascule": "Passerelle — Toggle",
    "Passerelle — Molette": "Passerelle — Dial",
    "Passerelle — Panneau": "Passerelle — Settings",
    "Passerelle — Télémétrie": "Passerelle — Telemetry",
    "Fonction": "Function",
    "Son": "Sound",
    "Son (appui)": "Sound (push)",
    "Titre": "Title",
    "Valeur": "Value",
    "Canal": "Channel",
    "Langue": "Language",
    "Jeu": "Game",
    "Nom affiché": "Display name",
    "Appui long": "Long press",
    "Appui bref": "Short press",
    "Tourner à gauche": "Turn left",
    "Tourner à droite": "Turn right",
    "Appuyer": "Push",
    "Envoi des touches": "Key sending",
    "Installations trouvées": "Installations found",
    "Chemins manuels": "Manual paths",
    "Télémétrie du jeu": "Game telemetry",
    "Alerte (rouge et clignotement)": "Warning (red and blinking)",
    "Appui sur la touche (facultatif)": "Key press (optional)",
    "Si inférieur à": "If below",
    "Si supérieur à": "If above",
    "Si": "If",
    "Jamais": "Never",
    "Oui / allumé": "Yes / on",
    "Non / éteint": "No / off",
    "Aucune": "None",
    "Automatique": "Automatic",
    "Nom de la fonction comme titre": "Function name as title",
    "Nom de l'état comme titre": "State name as title",
    "Afficher toutes les fonctions (pas seulement les bascules)": "Show all functions (not only toggles)",
    // Boutons et champs
    "Relire Data.p4k": "Re-read Data.p4k",
    "Activer la télémétrie du jeu": "Enable game telemetry",
    "Choisir Data.p4k…": "Choose Data.p4k…",
    "Choisir un fichier": "Choose a file",
    "Effacer": "Clear",
    "Aucun fichier": "No file",
    "Choisir une fonction…": "Choose a function…",
    "Choisir une valeur…": "Choose a value…",
    "Rechercher (nom, touche, catégorie)…": "Search (name, key, category)…",
    "Facultatif (ex. Zoom)": "Optional (e.g. Zoom)",
    // États et messages
    "… Connexion": "… Connecting",
    "✔ Connecté au jeu": "✔ Connected to the game",
    "… Jeu non connecté : lancez Star Citizen avec la télémétrie activée (bouton en bas).":
      "… Game not connected: start Star Citizen with telemetry enabled (button below).",
    "Chargement…": "Loading…",
    "Liste en cours de chargement…": "Loading list…",
    "Raccourcis du jeu en cours de lecture…": "Reading game bindings…",
    "Rien trouvé": "Nothing found",
    "Affinez la recherche pour voir plus de résultats…": "Refine the search to see more results…",
    "Pas de valeur en ce moment": "No value right now",
    "Pas de touche clavier ou souris : assignez-en une dans le jeu": "No keyboard or mouse binding: assign one in the game",
    "Aucune installation trouvée.": "No installation found.",
    "Le plugin ne répond pas. Redémarrez l'application Stream Deck ; si ça continue, envoyez %APPDATA%\\Passerelle\\passerelle.log":
      "The plugin is not responding. Restart the Stream Deck app; if it persists, send %APPDATA%\\Passerelle\\passerelle.log",
    // Rythmes d'activation
    "Appui": "Press",
    "Appui très bref": "Very short tap",
    "Double appui": "Double tap",
    "Appui long (0,25 s)": "Long press (0.25 s)",
    "Appui long (0,15 s)": "Long press (0.15 s)",
    "Appui long (0,5 s)": "Long press (0.5 s)",
    "Appui long (1,5 s)": "Long press (1.5 s)",
    "Maintenu": "Hold",
    "Maintenu après 0,25 s": "Hold after 0.25 s",
    "Maintenu après 1,5 s": "Hold after 1.5 s",
    "Maintenu après 0,15 s": "Hold after 0.15 s",
    "Bascule (appui / relâchement)": "Toggle (press / release)",
    "Bascule intelligente": "Smart toggle",
    // Canaux et langues
    "Automatique (LIVE en priorité)": "Automatic (LIVE first)",
    "Français (ou la langue du jeu si elle est traduite)": "Game language (French if your Stream Deck is in French)",
    "Toujours la langue du jeu": "Always the game language",
    "Anglais": "English",
    "Français": "French",
    "Allemand": "German",
    "Espagnol": "Spanish",
    "Italien": "Italian",
    "Portugais (Brésil)": "Portuguese (Brazil)",
    "Polonais": "Polish",
    "Chinois simplifié": "Simplified Chinese",
    "Japonais": "Japanese",
    "Coréen": "Korean",
    // Aides
    "Passerelle reproduit le rythme attendu par le jeu : un appui bref, un appui long ou un double appui part tel quel, quelle que soit la durée de votre appui. Les fonctions « maintenues » suivent votre doigt.":
      "Passerelle reproduces the timing the game expects: a tap, a long press or a double tap is sent as such, however long you press. “Hold” functions follow your finger.",
    "Appui court : envoie la fonction au jeu et change l'état affiché. Appui plus long que la durée ci-dessus (en secondes) : change seulement l'affichage, pour le remettre d'accord avec le jeu.":
      "Short press: sends the function to the game and switches the displayed state. Press longer than the duration above (seconds): only switches the display, to resync it with the game.",
    "Chaque cran de rotation envoie un appui. Idées : zoom avant / arrière, puissance moteurs / boucliers, cible suivante / précédente, vitesse limite + / −.":
      "Each rotation step sends one press. Ideas: zoom in / out, engine / shield power, next / previous target, speed limiter + / −.",
    "Durée (ms) d'un appui bref. Augmentez-la si le jeu rate des appuis quand les images par seconde sont basses.":
      "Duration (ms) of a short press. Increase it if the game misses presses at low frame rates.",
    "À utiliser seulement si votre installation n'est pas trouvée : choisissez le Data.p4k du canal.":
      "Only if your installation is not found: choose the channel's Data.p4k.",
    "Pour une jauge (santé, boucliers…), le seuil porte sur le pourcentage. Sans seuil, les jauges passent orange sous 25 % et rouge sous 10 %.":
      "For a gauge (health, shields…), the threshold applies to the percentage. Without a threshold, gauges turn orange below 25% and red below 10%.",
    "Par défaut, les fonctions sont en français, même si le jeu est en anglais : Passerelle télécharge la traduction communautaire et la met à jour chaque semaine, sans toucher au jeu. Une traduction installée dans le jeu (data\\Localization\\<langue>\\global.ini) est prioritaire.":
      "By default, function names follow the game language. A translation installed in the game (data\\Localization\\<language>\\global.ini) is used; with a French Stream Deck, Passerelle downloads the community French translation weekly, without changing the game.",
    "Star Citizen 4.10.3 et plus récent : le jeu publie ces valeurs sur votre PC (port":
      "Star Citizen 4.10.3 and later: the game publishes these values on your PC (port",
    "). Elle est désactivée par défaut.": "). It is disabled by default.",
  },
  // Textes composés : début français → début anglais.
  debuts: [
    ["En ce moment : ", "Right now: "],
    ["États : ", "States: "],
    ["Introuvable (", "Not found ("],
    ["⚠ Télémétrie : ", "⚠ Telemetry: "],
    ["Exemple : ", "Example: "],
  ],
  fins: [[" (absent)", " (missing)"]],

  t(fr) {
    if (!this.anglais || !fr) return fr;
    const net = fr.replace(/\s+/g, " ").trim();
    if (!net) return fr;
    const avant = fr.match(/^\s*/)[0];
    const apres = fr.match(/\s*$/)[0];
    if (this.exact[net]) return avant + this.exact[net] + apres;
    for (const [a, b] of this.debuts) if (net.startsWith(a)) return avant + b + net.slice(a.length) + apres;
    for (const [a, b] of this.fins) if (net.endsWith(a)) return avant + net.slice(0, -a.length) + b + apres;
    return fr;
  },

  traduireNoeud(n) {
    if (n.nodeType === Node.TEXT_NODE) {
      if (n.parentNode && /^(SCRIPT|STYLE)$/.test(n.parentNode.nodeName)) return;
      const t = this.t(n.nodeValue);
      if (t !== n.nodeValue) n.nodeValue = t;
      return;
    }
    if (n.nodeType !== Node.ELEMENT_NODE) return;
    for (const a of ["placeholder", "title"]) {
      if (n.hasAttribute && n.hasAttribute(a)) n.setAttribute(a, this.t(n.getAttribute(a)));
    }
    for (const c of n.childNodes) this.traduireNoeud(c);
  },

  activer(langue) {
    this.anglais = !!langue && !String(langue).startsWith("fr");
    if (!this.anglais) return;
    document.documentElement.lang = "en";
    document.title = this.t(document.title);
    this.traduireNoeud(document.body);
    new MutationObserver((ms) => {
      for (const m of ms) {
        if (m.type === "characterData") this.traduireNoeud(m.target);
        for (const n of m.addedNodes) this.traduireNoeud(n);
      }
    }).observe(document.body, { childList: true, subtree: true, characterData: true });
  },
};
