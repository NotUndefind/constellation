"""Génère le logo transparent et l'icône d'app de Constellation à partir du logo de l'interface.

Usage : python3 script/make_icons.py apps/desktop/ui/assets/logo.png /tmp/logo.png /tmp/icon-1024.png
Même gabarit que Comète (carré arrondi bleu de Prusse), avec un ciel de nuit :
l'étoile filante au centre et une petite constellation reliée par des traits fins.
"""
import sys
from PIL import Image, ImageDraw, ImageOps

src, out_logo, out_icon = sys.argv[1], sys.argv[2], sys.argv[3]
im = Image.open(src)
# Logo transparent : la forme est dans le canal alpha ; sinon noir sur blanc.
mask = im.getchannel("A") if im.mode in ("RGBA", "LA") else ImageOps.invert(im.convert("L"))
bbox = mask.point(lambda v: 255 if v > 40 else 0).getbbox()
mask = mask.crop(bbox)
w, h = mask.size
pad = int(max(w, h) * 0.04)
logo = Image.new("RGBA", (w + 2 * pad, h + 2 * pad), (0, 0, 0, 0))
logo.paste(Image.new("RGBA", mask.size, (0, 0, 0, 255)), (pad, pad), mask)
logo.save(out_logo)

S = 1024
m, r = 100, 185
shape = Image.new("L", (S, S), 0)
ImageDraw.Draw(shape).rounded_rectangle([m, m, S - m, S - m], r, fill=255)

# Ciel : bleu de Prusse en bas, nuit plus profonde en haut.
top, bottom = (6, 22, 40), (0, 49, 83)
grad = Image.linear_gradient("L").resize((S, S))
base = Image.composite(Image.new("RGBA", (S, S), bottom + (255,)), Image.new("RGBA", (S, S), top + (255,)), grad)

# Constellation : étoiles reliées (métaphore des appareils du réseau).
stars = [(250, 300), (360, 220), (470, 290), (610, 215), (790, 330), (800, 560), (690, 760), (270, 740), (225, 560)]
links = [(0, 1), (1, 2), (2, 3), (3, 4), (4, 5), (5, 6), (7, 8), (8, 0)]
layer = Image.new("RGBA", (S, S), (0, 0, 0, 0))
d = ImageDraw.Draw(layer)
for a, b in links:
    d.line([stars[a], stars[b]], fill=(170, 200, 230, 80), width=5)
for i, (x, y) in enumerate(stars):
    rad = 12 if i % 3 == 0 else 8
    d.ellipse([x - rad - 10, y - rad - 10, x + rad + 10, y + rad + 10], fill=(170, 200, 230, 28))
    d.ellipse([x - rad, y - rad, x + rad, y + rad], fill=(235, 242, 250, 235))
base = Image.alpha_composite(base, layer)

# Étoile filante blanche, un peu plus petite que sur Comète.
target = int((S - 2 * m) * 0.62)
scale = target / max(mask.size)
star = mask.resize((int(w * scale), int(h * scale)), Image.LANCZOS)
ox, oy = (S - star.size[0]) // 2, (S - star.size[1]) // 2 + 30
base.paste(Image.new("RGBA", star.size, (250, 250, 247, 255)), (ox, oy), star)

icon = Image.new("RGBA", (S, S), (0, 0, 0, 0))
icon.paste(base, (0, 0), shape)
icon.save(out_icon)
print("ok", logo.size)
