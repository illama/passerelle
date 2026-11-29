#!/usr/bin/env python3
"""Captures des pages de réglage avec un faux logiciel Stream Deck.

Usage : python3 outils/captures.py <dossier données> <dossier sortie>
Le dossier de données contient catalogue-{en,fr}.json et telemetrie-{en,fr}.json
(voir le test `donnees_apercu` dans src/plugin.rs).
"""
import json, pathlib, subprocess, sys, tempfile

DONNEES, SORTIE = map(pathlib.Path, sys.argv[1:3])
PI = pathlib.Path(__file__).resolve().parent.parent / "plugin/org.illama.passerelle.sdPlugin/pi"
CHROME = next(pathlib.Path.home().glob(".cache/ms-playwright/chromium_headless_shell-*/chrome-headless-shell-linux64/chrome-headless-shell"))
STATUT = {"etat": "pret", "message": "LIVE 4.10.3 (13220821) · 754 functions"}
PANNEAU = {
    "config": {"canal": "auto", "langue": "auto", "duree_appui_ms": 60, "chemins": [], "telemetrie_port": 2942},
    "installations": [
        {"channel": "LIVE", "version": "4.10.3 (13220821)", "dir": "C:\\Program Files\\Roberts Space Industries\\StarCitizen\\LIVE"},
        {"channel": "PTU", "version": "5.0.0 (13228337)", "dir": "C:\\Program Files\\Roberts Space Industries\\StarCitizen\\PTU"},
    ],
    "langues": ["english", "french_(france)"],
}


def page(nom, fichier, action, reglages, langue="en", ouvrir=None, recherche="", hauteur=640):
    cat = (DONNEES / f"catalogue-{langue}.json").read_text()
    tele = (DONNEES / f"telemetrie-{langue}.json").read_text()
    src = (PI / fichier).read_text().replace("<head>", f'<head>\n<base href="{PI.as_uri()}/">', 1)
    reponses = [
        {"event": "catalogue", "statut": STATUT, "groupes": "__CAT__"},
        {"event": "telemetrie", "etat": "connecte", "detail": "", "port": 2942, "champs": "__TELE__"},
        {"event": "panneau", "statut": STATUT, **PANNEAU},
    ]
    rep = json.dumps(reponses).replace('"__CAT__"', cat).replace('"__TELE__"', tele)
    ouverture = ""
    if ouvrir:
        ouverture = (
            f"setTimeout(()=>{{document.querySelector('{ouvrir} .actuel').click();"
            f"const r=document.querySelector('{ouvrir} input[type=search]');r.value={json.dumps(recherche)};"
            f"r.dispatchEvent(new Event('input'));}},300);"
        )
    info = json.dumps({"application": {"language": langue}})
    ai = json.dumps({"action": action, "payload": {"settings": reglages}})
    faux = f"""<script>
const REPONSES={rep};
class FauxWS {{
  constructor() {{ this.readyState = 1; setTimeout(() => this.onopen && this.onopen(), 10); }}
  send(m) {{
    const x = JSON.parse(m);
    if (x.event === "sendToPlugin" && x.payload.event === "pret")
      for (const p of REPONSES) setTimeout(() => this.onmessage({{data: JSON.stringify({{event: "sendToPropertyInspector", payload: p}})}}), 20);
  }}
}}
window.WebSocket = FauxWS;
window.addEventListener("load", () => {{
  connectElgatoStreamDeckSocket(1, "PI", "registerPropertyInspector", {json.dumps(info)}, {json.dumps(ai)});
  {ouverture}
}});
</script>"""
    with tempfile.NamedTemporaryFile("w", suffix=".html", delete=False) as f:
        f.write(src.replace("</body>", faux + "\n</body>"))
    sortie = SORTIE / f"{nom}.png"
    r = subprocess.run(
        [str(CHROME), "--headless", "--no-sandbox", "--disable-gpu", "--hide-scrollbars", "--force-device-scale-factor=2",
         f"--window-size=420,{hauteur}", "--virtual-time-budget=3000", "--allow-file-access-from-files",
         f"--screenshot={sortie}", f"file://{f.name}"],
        capture_output=True, text=True)
    erreurs = [l for l in r.stderr.splitlines() if "CONSOLE" in l]
    print(sortie.name, "ERREURS : " + " | ".join(erreurs) if erreurs else "ok")


SORTIE.mkdir(parents=True, exist_ok=True)
F, T = "org.illama.passerelle.fonction", "org.illama.passerelle.telemetrie"
page("fonction-en", "fonction.html", F, {"fonction": "spaceship_movement/v_toggle_landing_system"})
page("fonction-liste-en", "fonction.html", F, {"fonction": "spaceship_movement/v_toggle_landing_system"}, ouvrir="#choix", recherche="shield", hauteur=720)
page("telemetrie-en", "telemetrie.html", T, {"champ": "actor.vitals.health.current", "alerteSous": "25"})
page("telemetrie-liste-en", "telemetrie.html", T, {"champ": "actor.vitals.health.current"}, ouvrir="#champ", hauteur=720)
page("molette-en", "molette.html", "org.illama.passerelle.molette", {"nom": "Zoom", "gauche": "spaceship_view/v_view_zoom_out", "droite": "spaceship_view/v_view_zoom_in"})
page("bascule-en", "bascule.html", "org.illama.passerelle.bascule", {"fonction": "spaceship_movement/v_toggle_landing_system", "appuiLong": 1})
page("panneau-en", "panneau.html", "org.illama.passerelle.panneau", {}, hauteur=980)
page("fonction-fr", "fonction.html", F, {"fonction": "spaceship_movement/v_toggle_landing_system"}, langue="fr", ouvrir="#choix", recherche="bouclier", hauteur=720)
