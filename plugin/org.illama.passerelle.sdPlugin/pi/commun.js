// Passerelle — code commun des pages de réglage.
"use strict";

const PI = {
  ws: null,
  uuid: "",
  action: "",
  settings: {},
  catalogue: [],      // [{g, a: [{id, l, k, m, d?, t?, x?, s?, o?}]}]
  index: new Map(),   // id → fonction
  statut: null,
  ecouteurs: [],

  envoyer(event, payload) {
    if (this.ws && this.ws.readyState === 1) {
      this.ws.send(JSON.stringify({ event, context: this.uuid, action: this.action, payload }));
    }
  },
  plugin(payload) { this.envoyer("sendToPlugin", payload); },
  enregistrer(changes) {
    Object.assign(this.settings, changes);
    this.envoyer("setSettings", this.settings);
  },
  sur(fn) { this.ecouteurs.push(fn); },
  // Une erreur dans un écouteur ne doit pas empêcher les autres (dont le statut).
  diffuser(msg) {
    for (const f of this.ecouteurs) {
      try { f(msg); } catch (e) { console.error(e); }
    }
  },
};

window.connectElgatoStreamDeckSocket = (port, uuid, registerEvent, info, actionInfo) => {
  PI.uuid = uuid;
  try {
    I18N.activer(((JSON.parse(info || "{}").application) || {}).language);
  } catch (e) {
    console.error(e);
  }
  const ai = JSON.parse(actionInfo || "{}");
  PI.action = ai.action || "";
  PI.settings = (ai.payload && ai.payload.settings) || {};
  PI.ws = new WebSocket("ws://127.0.0.1:" + port);
  PI.ws.onopen = () => {
    PI.ws.send(JSON.stringify({ event: registerEvent, uuid }));
    PI.plugin({ event: "pret" });
    PI.diffuser({ event: "settings" });
    // Sans réponse du plugin, on le dit au lieu de rester sur « Connexion ».
    setTimeout(() => { if (!PI.statut) PI.plugin({ event: "pret" }); }, 1500);
    setTimeout(() => {
      if (PI.statut) return;
      PI.statut = { etat: "erreur", message: "Le plugin ne répond pas. Redémarrez l'application Stream Deck ; si ça continue, envoyez %APPDATA%\\Passerelle\\passerelle.log", muet: true };
      PI.diffuser({ event: "injoignable" });
    }, 5000);
  };
  PI.ws.onmessage = (e) => {
    const msg = JSON.parse(e.data);
    if (msg.event === "didReceiveSettings") {
      PI.settings = msg.payload.settings || {};
      PI.diffuser({ event: "settings" });
    } else if (msg.event === "sendToPropertyInspector") {
      const p = msg.payload || {};
      if (p.event === "catalogue") {
        PI.catalogue = p.groupes || [];
        PI.index = new Map();
        for (const g of PI.catalogue) for (const a of g.a) { a.g = g.g; PI.index.set(a.id.toLowerCase(), a); }
      }
      PI.statut = p.statut || PI.statut;
      PI.diffuser(p);
    }
  };
};

// ---------------------------------------------------------------------------
// Utilitaires
// ---------------------------------------------------------------------------

const $ = (sel, root = document) => root.querySelector(sel);
const el = (tag, cls, txt) => {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (txt !== undefined) e.textContent = txt;
  return e;
};
const sansAccents = (s) => (s || "").normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();

const MODES = {
  press: "Appui",
  press_quicker: "Appui",
  tap: "Appui bref",
  tap_quicker: "Appui très bref",
  double_tap: "Double appui",
  double_tap_nonblocking: "Double appui",
  delayed_press: "Appui long (0,25 s)",
  delayed_press_quicker: "Appui long (0,15 s)",
  delayed_press_medium: "Appui long (0,5 s)",
  delayed_press_long: "Appui long (1,5 s)",
  hold: "Maintenu",
  hold_no_retrigger: "Maintenu",
  all: "Maintenu",
  delayed_hold: "Maintenu après 0,25 s",
  delayed_hold_long: "Maintenu après 1,5 s",
  delayed_hold_no_retrigger: "Maintenu après 0,15 s",
  hold_toggle: "Bascule (appui / relâchement)",
  smart_toggle: "Bascule intelligente",
};
const nomMode = (m) => I18N.t(MODES[m] || m);

function afficherStatut(zone) {
  const s = PI.statut;
  if (!zone || !s) return;
  zone.className = "statut " + (s.etat || "");
  zone.textContent = s.etat === "pret" ? "✔ " + s.message : s.etat === "erreur" ? "⚠ " + s.message : "… " + s.message;
  // Jeu introuvable : on propose de choisir Data.p4k ici même.
  if (s.etat === "erreur" && !s.muet) {
    const ligne = el("div", "fichier");
    ligne.style.marginTop = "6px";
    const fichier = el("input");
    fichier.type = "file";
    fichier.accept = ".p4k";
    const bouton = el("button", "", "Choisir Data.p4k…");
    bouton.onclick = () => fichier.click();
    fichier.onchange = () => {
      const chemin = cheminFichier(fichier);
      if (chemin) PI.plugin({ event: "chemin", chemin });
    };
    const aide = el("div", "aide", "Exemple : C:\\Program Files (x86)\\Roberts Space Industries\\StarCitizen\\LIVE\\Data.p4k");
    ligne.append(bouton, fichier);
    zone.append(ligne, aide);
  }
}

// Sélection d'un fichier : Stream Deck renvoie « C:\fakepath\… » encodé.
function cheminFichier(input) {
  return decodeURIComponent((input.value || "").replace(/^C:\\fakepath\\/, ""));
}

function champFichier(conteneur, accept, valeur, auChangement) {
  conteneur.classList.add("fichier");
  const texte = el("input");
  texte.type = "text";
  texte.placeholder = "Aucun fichier";
  texte.value = valeur || "";
  const fichier = el("input");
  fichier.type = "file";
  fichier.accept = accept;
  const choisir = el("button", "", "…");
  choisir.title = "Choisir un fichier";
  const effacer = el("button", "", "✕");
  effacer.title = "Effacer";
  choisir.onclick = () => fichier.click();
  effacer.onclick = () => { texte.value = ""; auChangement(""); };
  fichier.onchange = () => { texte.value = cheminFichier(fichier); auChangement(texte.value); };
  texte.onchange = () => auChangement(texte.value.trim());
  conteneur.append(texte, choisir, effacer, fichier);
  return { set: (v) => { texte.value = v || ""; } };
}

// ---------------------------------------------------------------------------
// Sélecteur de fonction avec recherche
// ---------------------------------------------------------------------------

function selecteur(conteneur, options) {
  const { cle, details, filtreBascules } = options;
  // Source des choix : fonctions du jeu (par défaut) ou autre liste ({g, a:[{id,l,k}]}).
  const source = () => (options.source ? options.source() : PI.catalogue);
  const trouver = (id) => {
    if (!options.source) return PI.index.get(id.toLowerCase());
    for (const g of source()) for (const a of g.a) if (a.id === id) { a.g = g.g; return a; }
    return null;
  };
  conteneur.classList.add("choix");
  const actuel = el("div", "actuel");
  const liste = el("div", "liste");
  const recherche = el("input");
  recherche.type = "search";
  recherche.placeholder = "Rechercher (nom, touche, catégorie)…";
  const resultats = el("div", "resultats");
  let toutes = false;
  liste.append(recherche);
  if (filtreBascules) {
    const lab = el("label", "case aide");
    const cb = el("input");
    cb.type = "checkbox";
    cb.onchange = () => { toutes = cb.checked; remplir(); };
    lab.append(cb, document.createTextNode(" Afficher toutes les fonctions (pas seulement les bascules)"));
    lab.style.padding = "4px 8px";
    liste.append(lab);
  }
  liste.append(resultats);
  conteneur.append(actuel, liste);

  function fermer() { conteneur.classList.remove("ouvert"); }
  actuel.onclick = () => {
    conteneur.classList.toggle("ouvert");
    if (conteneur.classList.contains("ouvert")) { recherche.value = ""; remplir(); recherche.focus(); }
  };
  document.addEventListener("click", (e) => { if (!conteneur.contains(e.target)) fermer(); });
  recherche.oninput = remplir;
  recherche.onkeydown = (e) => {
    if (e.key === "Escape") fermer();
    if (e.key === "Enter") { const premier = resultats.querySelector(".item"); if (premier) premier.click(); }
  };

  function remplir() {
    resultats.textContent = "";
    const mots = sansAccents(recherche.value).split(/\s+/).filter(Boolean);
    let n = 0;
    for (const g of source()) {
      const items = g.a.filter((a) => {
        if (filtreBascules && !toutes && !a.t) return false;
        if (!mots.length) return true;
        if (!a._r) a._r = sansAccents([a.l, a.k, g.g, a.id, a.d || ""].join(" "));
        return mots.every((m) => a._r.includes(m));
      });
      if (!items.length) continue;
      resultats.append(el("div", "groupe", g.g));
      for (const a of items) {
        if (n++ >= 250) break;
        const it = el("div", "item" + (a.x ? " x" : "") + (a.id === PI.settings[cle] ? " sel" : ""));
        it.append(el("span", "", a.l), el("span", "k", a.k || "—"));
        it.title = a.x ? "Pas de touche clavier ou souris : assignez-en une dans le jeu" : (a.d || "");
        it.onclick = () => { PI.enregistrer({ [cle]: a.id }); fermer(); dessiner(); };
        resultats.append(it);
      }
      if (n >= 250) { resultats.append(el("div", "plus", "Affinez la recherche pour voir plus de résultats…")); break; }
    }
    if (!n) resultats.append(el("div", "plus", source().length ? "Rien trouvé" : (options.vide || "Raccourcis du jeu en cours de lecture…")));
  }

  function dessiner() {
    const id = PI.settings[cle];
    const a = id ? trouver(id) : null;
    actuel.textContent = "";
    if (!id) actuel.append(el("span", "vide", options.invite || "Choisir une fonction…"));
    else if (!a) actuel.append(el("span", "vide", source().length ? "Introuvable (" + id + ")" : "Chargement…"));
    else actuel.append(el("span", "", a.l), el("span", "k", a.k || "—"));
    if (!details) return;
    details.textContent = "";
    if (!a) return;
    // Rendu personnalisé (télémétrie) ; sinon détails d'une fonction du jeu.
    if (options.rendu) { options.rendu(details, a); return; }
    details.append(el("b", "", a.l), el("div", "d", a.g));
    if (a.d) details.append(el("div", "d", a.d));
    details.append(el("span", "t" + (a.x ? " x" : ""), a.x ? "Aucune touche clavier/souris" : a.k + " · " + nomMode(a.m)));
    if (a.s) details.append(el("div", "d", "États : " + a.s.join(" / ")));
    if (a.o) details.append(el("div", "d", a.o));
  }

  PI.sur(() => dessiner());
  return { dessiner, actuel: () => (PI.settings[cle] ? trouver(PI.settings[cle]) : null) };
}
