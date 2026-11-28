#!/usr/bin/env python3
"""Dessine les icônes de Passerelle (Pillow). Usage : python3 plugin/icones.py"""
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

OUT = Path(__file__).parent / "org.illama.passerelle.sdPlugin" / "images"
CYAN = (63, 208, 255)
CYAN_DOUX = (58, 127, 168)
GRIS = (74, 86, 104)
FOND = (10, 20, 34)
BLANC = (255, 255, 255)
SS = 4  # suréchantillonnage


def canvas(size, bg=None):
    return Image.new("RGBA", (size * SS, size * SS), bg or (0, 0, 0, 0))


def fini(img, size, name):
    img.resize((size, size), Image.LANCZOS).save(OUT / f"{name}.png")


def pts(points, k):
    return [(x * k, y * k) for x, y in points]


def quad(p0, p1, p2, n=64):
    return [
        ((1 - t) ** 2 * p0[0] + 2 * (1 - t) * t * p1[0] + t * t * p2[0],
         (1 - t) ** 2 * p0[1] + 2 * (1 - t) * t * p1[1] + t * t * p2[1])
        for t in (i / n for i in range(n + 1))
    ]


def trait(d, points, k, color, w):
    p = pts(points, k)
    d.line(p, fill=color, width=int(w * k), joint="curve")
    r = w * k / 2
    for x, y in (p[0], p[-1]):
        d.ellipse([x - r, y - r, x + r, y + r], fill=color)


def coins(d, k, color, w, m=10, l=24, s=144):
    for pl in (
        [(m, m + l), (m, m), (m + l, m)],
        [(s - m - l, m), (s - m, m), (s - m, m + l)],
        [(s - m, s - m - l), (s - m, s - m), (s - m - l, s - m)],
        [(m + l, s - m), (m, s - m), (m, s - m - l)],
    ):
        trait(d, pl, k, color, w)


def etoile(d, cx, cy, r, k, color):
    a = r * 0.28
    d.polygon(pts([(cx, cy - r), (cx + a, cy - a), (cx + r, cy), (cx + a, cy + a),
                   (cx, cy + r), (cx - a, cy + a), (cx - r, cy), (cx - a, cy - a)], k), fill=color)


def logo(size, name):
    k = size * SS / 256
    img = canvas(size)
    fond = Image.new("RGBA", img.size)
    fd = ImageDraw.Draw(fond)
    for y in range(img.size[1]):
        t = y / img.size[1]
        fd.line([(0, y), (img.size[0], y)], fill=(int(13 - 8 * t), int(27 - 16 * t), int(46 - 26 * t), 255))
    masque = Image.new("L", img.size, 0)
    ImageDraw.Draw(masque).rounded_rectangle([0, 0, img.size[0] - 1, img.size[1] - 1], radius=44 * k, fill=255)
    img.paste(fond, (0, 0), masque)

    halo = canvas(size)
    hd = ImageDraw.Draw(halo)
    trait(hd, quad((40, 172), (128, 60), (216, 172)), k, CYAN + (150,), 22)
    img.alpha_composite(halo.filter(ImageFilter.GaussianBlur(10 * k)))

    d = ImageDraw.Draw(img)
    coins(d, k, CYAN_DOUX, 6, m=26, l=24, s=256)
    trait(d, quad((40, 172), (128, 60), (216, 172)), k, CYAN, 13)
    trait(d, [(36, 172), (220, 172)], k, CYAN, 10)
    for x, top in ((84, 134), (128, 116), (172, 134)):
        trait(d, [(x, 172), (x, top)], k, (140, 228, 255), 6)
    etoile(d, 128, 64, 19, k, BLANC)
    for cx, cy, r in ((204, 66, 4), (58, 96, 3), (188, 112, 2.5)):
        d.ellipse(pts([(cx - r, cy - r), (cx + r, cy + r)], k), fill=(255, 255, 255, 190))
    fini(img, size, name)


def touche(size, name, accent, barre=None, lueur=False):
    k = size * SS / 144
    img = canvas(size, FOND + (255,))
    if lueur:
        g = canvas(size)
        ImageDraw.Draw(g).ellipse(pts([(10, 90), (134, 190)], k), fill=(27, 111, 153, 255))
        img.alpha_composite(g.filter(ImageFilter.GaussianBlur(26 * k)))
    d = ImageDraw.Draw(img)
    coins(d, k, accent, 5)
    if barre:
        d.rounded_rectangle(pts([(52, 116), (92, 124)], k), radius=4 * k, fill=barre)
    fini(img, size, name)


def molette(size, name):
    k = size * SS / 144
    img = canvas(size, FOND + (255,))
    d = ImageDraw.Draw(img)
    d.ellipse(pts([(32, 32), (112, 112)], k), outline=CYAN, width=int(6 * k))
    trait(d, [(72, 34), (72, 56)], k, CYAN, 6)
    for sens in (-1, 1):
        cx = 72 + sens * 52
        arc = [(cx + sens * 10 * (1 - ((y - 72) / 24) ** 2) ** 0.5 * 1.6, y) for y in range(50, 95, 2)]
        trait(d, arc, k, CYAN_DOUX, 5)
    fini(img, size, name)


def picto(size, name, dessin):
    k = size * SS / 20
    img = canvas(size)
    dessin(ImageDraw.Draw(img), k)
    fini(img, size, name)


def p_fonction(d, k):
    d.rounded_rectangle(pts([(2.5, 4.5), (17.5, 15.5)], k), radius=2.5 * k, outline=BLANC, width=int(1.6 * k))
    for x in (6, 9, 12):
        trait(d, [(x, 8), (x + 2, 8)], k, BLANC, 1.6)
    trait(d, [(6, 12), (14, 12)], k, BLANC, 1.6)


def p_bascule(d, k):
    d.rounded_rectangle(pts([(2, 6), (18, 14)], k), radius=4 * k, outline=BLANC, width=int(1.6 * k))
    d.ellipse(pts([(10.9, 7.4), (16.1, 12.6)], k), fill=BLANC)


def p_molette(d, k):
    d.ellipse(pts([(4, 4), (16, 16)], k), outline=BLANC, width=int(1.6 * k))
    trait(d, [(10, 4.5), (10, 8)], k, BLANC, 1.6)
    trait(d, quad((2.5, 6.5), (0.5, 10), (2.5, 13.5), 16), k, BLANC, 1.3)
    trait(d, quad((17.5, 6.5), (19.5, 10), (17.5, 13.5), 16), k, BLANC, 1.3)


def p_panneau(d, k):
    trait(d, quad((3, 15), (10, 3), (17, 15)), k, BLANC, 1.6)
    trait(d, [(3, 15), (17, 15)], k, BLANC, 1.6)
    trait(d, [(10, 15), (13, 10)], k, BLANC, 1.5)


def p_telemetrie(d, k):
    import math
    pts_arc = [(10 + 7 * math.cos(math.radians(a)), 12 + 7 * math.sin(math.radians(a))) for a in range(150, 391, 8)]
    trait(d, pts_arc, k, BLANC, 1.6)
    trait(d, [(10, 12), (13.5, 7.5)], k, BLANC, 1.6)
    d.ellipse(pts([(8.6, 10.6), (11.4, 13.4)], k), fill=BLANC)


def telemetrie(size, name):
    import math
    k = size * SS / 144
    img = canvas(size, FOND + (255,))
    d = ImageDraw.Draw(img)
    coins(d, k, CYAN_DOUX, 5)
    fond = [(72 + 44 * math.cos(math.radians(a)), 76 + 44 * math.sin(math.radians(a))) for a in range(135, 406, 3)]
    trait(d, fond, k, (29, 42, 58), 9)
    plein = [(72 + 44 * math.cos(math.radians(a)), 76 + 44 * math.sin(math.radians(a))) for a in range(135, 316, 3)]
    trait(d, plein, k, CYAN, 9)
    fini(img, size, name)


def p_categorie(d, k):
    trait(d, quad((3, 15), (10, 4), (17, 15)), k, BLANC, 1.7)
    trait(d, [(3, 15), (17, 15)], k, BLANC, 1.7)
    for x, top in ((7, 12), (10, 10), (13, 12)):
        trait(d, [(x, 15), (x, top)], k, BLANC, 1.4)


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    for s, suffixe in ((1, ""), (2, "@2x")):
        logo(256 * s, f"plugin{suffixe}")
        picto(28 * s, f"categorie{suffixe}", p_categorie)
        for nom, f in (("fonction", p_fonction), ("bascule", p_bascule), ("molette", p_molette), ("panneau", p_panneau), ("telemetrie", p_telemetrie)):
            picto(20 * s, f"action-{nom}{suffixe}", f)
        touche(72 * s, f"touche{suffixe}", CYAN_DOUX)
        touche(72 * s, f"bascule-off{suffixe}", GRIS, barre=(42, 52, 68))
        touche(72 * s, f"bascule-on{suffixe}", CYAN, barre=CYAN, lueur=True)
        molette(72 * s, f"molette{suffixe}")
        telemetrie(72 * s, f"telemetrie{suffixe}")
    print("Icônes écrites dans", OUT)
