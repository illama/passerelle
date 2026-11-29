#!/usr/bin/env python3
"""Visuels du Marketplace Elgato (textes en anglais, aucune image du jeu).

Usage : python3 outils/marketplace.py <touches> <captures> <sortie>
  <touches>  : tele00.png… et ecrans.json (test `apercu_anglais` + rendu Chromium)
  <captures> : captures des pages de réglage (outils/captures.py)
Produit : icon-288.png, thumbnail.png, gallery-1…4.png (1920×960).
"""
import json
import math
import pathlib
import random
import sys

from PIL import Image, ImageDraw, ImageFilter, ImageFont

RACINE = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(RACINE / "plugin"))
import icones  # noqa: E402

TOUCHES, CAPTURES, SORTIE = map(pathlib.Path, sys.argv[1:4])
SORTIE.mkdir(parents=True, exist_ok=True)
W, H = 1920, 960
CYAN = (63, 208, 255)
GRIS = (159, 184, 208)
POLICE = next(p for p in [pathlib.Path.home() / ".local/share/fonts/voxelia/Inter.ttf", pathlib.Path("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf")] if p.exists())


def police(taille, graisse="Regular"):
    f = ImageFont.truetype(str(POLICE), taille)
    try:
        f.set_variation_by_name(graisse)
    except Exception:
        pass
    return f


def fond():
    img = Image.new("RGB", (W, H))
    d = ImageDraw.Draw(img)
    for y in range(H):
        t = y / H
        d.line([(0, y), (W, y)], fill=(int(7 + 8 * t), int(13 + 14 * t), int(24 + 24 * t)))
    rnd = random.Random(42)
    for _ in range(140):
        x, y, r = rnd.randrange(W), rnd.randrange(H), rnd.choice([1, 1, 1, 2])
        a = rnd.randrange(60, 200)
        d.ellipse([x - r, y - r, x + r, y + r], fill=(a, a, min(255, a + 30)))
    # Halo cyan discret en bas à gauche.
    halo = Image.new("RGB", (W, H), (0, 0, 0))
    ImageDraw.Draw(halo).ellipse([-500, 500, 900, 1500], fill=(20, 70, 100))
    return Image.blend(img, halo.filter(ImageFilter.GaussianBlur(160)), 0.35)


def titre(img, texte, sous, x=110, y=90, largeur=900):
    d = ImageDraw.Draw(img)
    taille = 68
    while taille > 40 and d.textlength(texte, font=police(taille, "Bold")) > largeur:
        taille -= 2
    d.text((x, y), texte, font=police(taille, "Bold"), fill=(255, 255, 255))
    f = police(30)
    lignes, ligne = [], ""
    for mot in sous.split():
        essai = (ligne + " " + mot).strip()
        if d.textlength(essai, font=f) > largeur:
            lignes.append(ligne)
            ligne = mot
        else:
            ligne = essai
    lignes.append(ligne)
    for i, l in enumerate(lignes):
        d.text((x, y + 100 + i * 42), l, font=f, fill=GRIS)
    d.rectangle([x, y - 26, x + 70, y - 20], fill=CYAN)


def cadre_appareil(img, x, y, cols, rangs, taille=150, ecart=22, rayon=28):
    """Cadre générique façon clavier de touches (aucune reproduction de produit)."""
    larg = cols * taille + (cols - 1) * ecart + 2 * 40
    haut = rangs * taille + (rangs - 1) * ecart + 2 * 40
    ombre = Image.new("RGBA", img.size, (0, 0, 0, 0))
    ImageDraw.Draw(ombre).rounded_rectangle([x + 10, y + 24, x + larg + 10, y + haut + 24], radius=rayon + 10, fill=(0, 0, 0, 170))
    img.paste(ombre.filter(ImageFilter.GaussianBlur(24)), (0, 0), ombre.filter(ImageFilter.GaussianBlur(24)))
    d = ImageDraw.Draw(img)
    d.rounded_rectangle([x, y, x + larg, y + haut], radius=rayon, fill=(22, 24, 30), outline=(48, 52, 62), width=3)
    return [(x + 40 + c * (taille + ecart), y + 40 + r * (taille + ecart)) for r in range(rangs) for c in range(cols)]


def coller_touche(img, png, pos, taille=150):
    t = png.resize((taille, taille), Image.LANCZOS)
    masque = Image.new("L", (taille, taille), 0)
    ImageDraw.Draw(masque).rounded_rectangle([0, 0, taille - 1, taille - 1], radius=18, fill=255)
    img.paste(t, pos, masque)


def touche_fonction(texte, fond_png="touche@2x.png"):
    """Touche « Fonction » : image de fond du plugin + titre comme sur le Stream Deck."""
    base = Image.open(RACINE / "plugin/org.illama.passerelle.sdPlugin/images" / fond_png).convert("RGB").resize((288, 288), Image.LANCZOS)
    d = ImageDraw.Draw(base)
    f = police(40, "SemiBold")
    lignes = texte.split("\n")
    total = len(lignes) * 48
    for i, l in enumerate(lignes):
        w = d.textlength(l, font=f)
        y = 144 - total / 2 + i * 48
        d.text(((288 - w) / 2 + 2, y + 2), l, font=f, fill=(0, 0, 0))
        d.text(((288 - w) / 2, y), l, font=f, fill=(255, 255, 255))
    return base


def capture(img, nom, x, y, hauteur):
    c = Image.open(CAPTURES / nom).convert("RGB")
    # Seulement la partie utile (sans le bas vide de la fenêtre).
    gris = c.convert("L")
    bas = c.height
    for yy in range(c.height - 1, 0, -4):
        if any(gris.getpixel((xx, yy)) > 60 for xx in range(0, c.width, 8)):
            bas = min(c.height, yy + 40)
            break
    c = c.crop((0, 0, c.width, bas))
    l = int(c.width * hauteur / c.height)
    if l > 760:
        l, hauteur = 760, int(c.height * 760 / c.width)
    c = c.resize((l, hauteur), Image.LANCZOS)
    ombre = Image.new("RGBA", img.size, (0, 0, 0, 0))
    ImageDraw.Draw(ombre).rounded_rectangle([x + 8, y + 20, x + l + 8, y + hauteur + 20], radius=18, fill=(0, 0, 0, 180))
    flou = ombre.filter(ImageFilter.GaussianBlur(22))
    img.paste(flou, (0, 0), flou)
    masque = Image.new("L", (l, hauteur), 0)
    ImageDraw.Draw(masque).rounded_rectangle([0, 0, l - 1, hauteur - 1], radius=16, fill=255)
    img.paste(c, (x, y), masque)
    ImageDraw.Draw(img).rounded_rectangle([x, y, x + l, y + hauteur], radius=16, outline=(60, 70, 84), width=2)


def ecran_molette(e, echelle=1.5):
    """Zone d'écran d'une molette (200×100) selon layouts/telemetrie.json."""
    z = Image.new("RGB", (int(200 * echelle), int(100 * echelle)), (0, 0, 0))
    d = ImageDraw.Draw(z)
    k = echelle

    def centre(texte, y, taille, couleur, graisse="Regular"):
        f = police(int(taille * k), graisse)
        w = d.textlength(texte, font=f)
        d.text(((200 * k - w) / 2, y * k), texte, font=f, fill=couleur)

    titre_ = e["titre"] if isinstance(e["titre"], str) else e["titre"]["value"]
    centre(titre_, 8, 16, GRIS)
    v = e["valeur"]
    taille = v.get("font", {}).get("size", 30)
    couleur = tuple(int(v["color"][i:i + 2], 16) for i in (1, 3, 5))
    centre(v["value"], 40 - (30 - taille) / 3, taille * 0.9, couleur, "Bold")
    b = e.get("barre", {})
    if b.get("opacity", 1) > 0:
        d.rounded_rectangle([24 * k, 82 * k, 176 * k, 90 * k], radius=4 * k, fill=(29, 42, 58))
        fill = tuple(int(b["bar_fill_c"][i:i + 2], 16) for i in (1, 3, 5))
        larg = 152 * b["value"] / 100
        if larg > 0:
            d.rounded_rectangle([24 * k, 82 * k, (24 + larg) * k, 90 * k], radius=4 * k, fill=fill)
    return z


def ecran_texte(t, g, dr, echelle=1.5):
    """Zone d'écran de l'action Molette (layouts/molette.json)."""
    z = Image.new("RGB", (int(200 * echelle), int(100 * echelle)), (0, 0, 0))
    d = ImageDraw.Draw(z)
    k = echelle
    f = police(int(19 * k), "SemiBold")
    d.text(((200 * k - d.textlength(t, font=f)) / 2, 8 * k), t, font=f, fill=(255, 255, 255))
    f2 = police(int(14 * k))
    d.text((8 * k, 52 * k), g, font=f2, fill=CYAN)
    d.text((192 * k - d.textlength(dr, font=f2), 52 * k), dr, font=f2, fill=CYAN)
    return z


def bandeau(img, zones, x, y):
    """Bande tactile avec molettes dessous (générique)."""
    h = zones[0].height
    l = sum(z.width for z in zones) + 8 * (len(zones) - 1) + 60
    cy = y + 30 + h + 110
    d = ImageDraw.Draw(img)
    d.rounded_rectangle([x, y, x + l, cy + 100], radius=34, fill=(22, 24, 30), outline=(48, 52, 62), width=3)
    xx = x + 30
    for z in zones:
        img.paste(z, (xx, y + 30))
        cx = xx + z.width // 2
        d.ellipse([cx - 62, cy - 62, cx + 62, cy + 62], fill=(38, 40, 48), outline=(70, 74, 86), width=4)
        for a in range(0, 360, 15):
            r1, r2 = 50, 58
            d.line([(cx + r1 * math.cos(math.radians(a)), cy + r1 * math.sin(math.radians(a))),
                    (cx + r2 * math.cos(math.radians(a)), cy + r2 * math.sin(math.radians(a)))], fill=(58, 62, 72), width=3)
        xx += z.width + 8
    return l


tele = [Image.open(TOUCHES / f"tele{i:02d}.png").convert("RGB") for i in range(12)]
ecrans = json.loads((TOUCHES / "ecrans.json").read_text())

# --- Icône de fiche 288×288 -------------------------------------------------
icones.OUT = SORTIE
icones.logo(288, "icon-288")
icones.logo(512, "_logo-512")
logo = Image.open(SORTIE / "_logo-512.png").convert("RGBA")

# --- Vignette ------------------------------------------------------------------
img = fond()
img.paste(logo.resize((300, 300), Image.LANCZOS), (110, 150), logo.resize((300, 300), Image.LANCZOS))
d = ImageDraw.Draw(img)
d.text((450, 175), "Passerelle", font=police(120, "Bold"), fill=(255, 255, 255))
d.text((456, 330), "Star Citizen controls & live telemetry", font=police(46, "Medium"), fill=GRIS)
d.text((456, 392), "for Stream Deck", font=police(46, "Medium"), fill=GRIS)
choix = [touche_fonction("Landing\nGear"), tele[0], tele[3], touche_fonction("Quantum\nDrive", "bascule-on@2x.png"), tele[5], tele[7]]
for i, t in enumerate(choix):
    coller_touche(img, t, (180 + i * 270, 600), 220)
img.save(SORTIE / "thumbnail.png")

# --- Galerie 1 : fonctions ---------------------------------------------------
img = fond()
titre(img, "Your bindings. The right timing.",
      "Every Star Citizen function, read from the game files and your own key bindings. Taps, long presses, double taps and holds are sent exactly as the game expects.",
      largeur=960)
noms = ["Landing\nGear", "Quantum\nDrive", "Lights", "Doors\nOpen", "Power\nToggle", "Decoy\nBurst", "Missile\nMode", "Exit\nSeat"]
pos = cadre_appareil(img, 110, 430, 4, 2, taille=180, ecart=24)
for p, n in zip(pos, noms):
    coller_touche(img, touche_fonction(n), p, 180)
capture(img, "fonction-liste-en.png", 1180, 90, 780)
img.save(SORTIE / "gallery-1.png")

# --- Galerie 2 : télémétrie --------------------------------------------------
img = fond()
titre(img, "Live game telemetry",
      "80+ values streamed by the game itself: health, oxygen, radiation, fuel, speed, landing gear, warning lights, countermeasures and more. Gauges and colour alerts update in real time.",
      largeur=930)
pos = cadre_appareil(img, 110, 430, 6, 2, taille=140, ecart=18)
for p, t in zip(pos, [tele[i] for i in (0, 10, 1, 2, 3, 4, 5, 6, 7, 8, 9, 11)]):
    coller_touche(img, t, p, 140)
capture(img, "telemetrie-liste-en.png", 1200, 90, 780)
img.save(SORTIE / "gallery-2.png")

# --- Galerie 3 : molettes ----------------------------------------------------
img = fond()
titre(img, "Dials and touch strips",
      "Built for Stream Deck + and dial-equipped devices: one function per rotation direction, one on push, with live labels and gauges on the screen above each dial.",
      largeur=900)
zones = [ecran_texte("Zoom", "◀ Zoom out", "Zoom in ▶"), ecran_molette(ecrans[0]), ecran_molette(ecrans[2])]
bandeau(img, zones, 110, 360)
capture(img, "molette-en.png", 1300, 260, 520)
img.save(SORTIE / "gallery-3.png")

# --- Galerie 4 : bascules et réglages ----------------------------------------
img = fond()
titre(img, "Toggles that stay in sync",
      "Two-state keys show what the next press will do. A long press resyncs the display without touching the game. Installation, channel and language are detected automatically.",
      largeur=900)
pos = cadre_appareil(img, 110, 450, 3, 2, taille=180, ecart=24)
bascules = [("Deploy\nGear", "bascule-off@2x.png"), ("Retract\nGear", "bascule-on@2x.png"), ("Lights\nOff", "bascule-on@2x.png"),
            ("Lights\nOn", "bascule-off@2x.png"), ("Quantum\nDrive", "bascule-on@2x.png"), ("Doors\nLock", "bascule-off@2x.png")]
for p, (n, f) in zip(pos, bascules):
    coller_touche(img, touche_fonction(n, f), p, 180)
capture(img, "panneau-en.png", 1180, 90, 800)
img.save(SORTIE / "gallery-4.png")

(SORTIE / "_logo-512.png").unlink()
for f in sorted(SORTIE.glob("*.png")):
    with Image.open(f) as i:
        print(f.name, i.size)
