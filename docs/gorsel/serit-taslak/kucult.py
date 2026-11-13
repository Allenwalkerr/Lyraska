# Depoya giren küçük görüntüleri üretir: cikti/ altındaki büyük PNG'lerden görünüm ve efekt başına tek, 1280 px
# genişlikte WebP (her biri ≤ 150 KB; klasörün toplamı ≤ 2 MB). Büyük görüntüler ve kayıtlar depoya girmez.
# Kullanım (depo kökünde, önce cek.mjs ve cek-gl.mjs): python3 docs/gorsel/serit-taslak/kucult.py
import os
import sys

from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
PICK = {
    "klasik": "klasik-serit.png",
    "a-enerji-dalgasi": "a-serit.png",
    "b-lir-teli": "b-serit.png",
    "c-cumle-cetveli": "c-serit.png",
    "d-neon": "d-serit.png",
    "e-3b-dalga": "e-serit.png",
    "f-yildiz-tozu": "f-serit.png",
    "g-aurora": "g-serit.png",
    "efekt-simsek": "efekt-simsek.png",
    "efekt-supernova": "efekt-supernova.png",
}

for name, src in PICK.items():
    path = os.path.join(HERE, "cikti", src)
    if not os.path.exists(path):
        sys.exit(f"{path} yok: önce cek.mjs ve cek-gl.mjs")
    im = Image.open(path).convert("RGB")
    im = im.resize((1280, round(im.height * 1280 / im.width)), Image.LANCZOS)
    out = os.path.join(HERE, f"{name}.webp")
    quality = 90
    while True:
        im.save(out, "WEBP", quality=quality, method=6)
        if os.path.getsize(out) <= 150_000 or quality <= 40:
            break
        quality -= 8
    print(f"{name}.webp {os.path.getsize(out) // 1024} KB")
