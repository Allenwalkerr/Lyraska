"""S3c: seçilen Jamendo parçalarını indirir, özetler ve ortadan 30 sn'lik kesiti yazar (programa girmez).

Ses yalnız bulut diskinde kalır, depoya girmez. Sırayla ve tek bağlantıyla indirir (Jamendo'nun `audiodownload`
adresi; yalnız `audiodownload_allowed` parçalar seçildi). Dosyada olan parça atlanır (kaldığı yerden sürer).

    python -I jamendo_hazirla.py indir <secim.jsonl> <mp3 klasörü> <özet.tsv>
    python -I jamendo_hazirla.py kes <secim.jsonl> <mp3 klasörü> <wav kök klasörü>

`kes`: tam şarkı soundfile (libsndfile) ile çözülür; ortadaki 30 sn (başlangıç ⌊(n − 30·sr) / 2⌋) kendi örnekleme
hızında, kendi kanallarıyla, 16 bit PCM WAV olarak `<kök>/hepsi/<parca>.wav`'a yazılır (gömme betiklerinin beklediği
`<tür klasörü>/<parça>.wav` düzeni; tür ve bölme sonradan `s3c_birlestir.py` ile seçim dosyasından eklenir).
"""

import hashlib
import json
import os
import sys
import time
import urllib.request

KESIT = 30.0


def secim_oku(yol):
    with open(yol, encoding="utf-8") as f:
        return [json.loads(s) for s in f if s.strip()]


def indir(secim, klasor, ozet_yolu):
    os.makedirs(klasor, exist_ok=True)
    yapilan = set()
    if os.path.exists(ozet_yolu):
        with open(ozet_yolu, encoding="utf-8") as f:
            yapilan = {s.split("\t")[0] for s in f if s.strip()}
    with open(ozet_yolu, "a", encoding="utf-8") as ozet:
        for p in secim:
            if p["parca"] in yapilan:
                continue
            hedef = os.path.join(klasor, f"{p['parca']}.mp3")
            istek = urllib.request.Request(p["audiodownload"], headers={"User-Agent": "olcum-betigi/1.0"})
            for deneme in range(4):
                try:
                    with urllib.request.urlopen(istek, timeout=120) as yanit:
                        veri = yanit.read()
                    break
                except OSError as hata:
                    print(f"{p['parca']}: {hata}; yeniden ({deneme + 1})", file=sys.stderr)
                    time.sleep(5 * (deneme + 1))
            else:
                ozet.write(f"{p['parca']}\thata\t0\n")
                continue
            with open(hedef, "wb") as f:
                f.write(veri)
            ozet.write(f"{p['parca']}\t{hashlib.sha256(veri).hexdigest()}\t{len(veri)}\n")
            ozet.flush()
            time.sleep(0.5)


def kes(secim, klasor, kok):
    import soundfile as sf

    hedef_klasor = os.path.join(kok, "hepsi")
    os.makedirs(hedef_klasor, exist_ok=True)
    for p in secim:
        hedef = os.path.join(hedef_klasor, f"{p['parca']}.wav")
        if os.path.exists(hedef):
            continue
        try:
            y, sr = sf.read(os.path.join(klasor, f"{p['parca']}.mp3"), dtype="float32", always_2d=True)
        except Exception as hata:  # açılamayan dosya: kesit yazılmaz, gömme betikleri parçayı görmez
            print(f"{p['parca']}: açılamadı: {hata}", file=sys.stderr)
            continue
        n = int(round(KESIT * sr))
        if len(y) < n:
            print(f"{p['parca']}: {len(y) / sr:.1f} sn, kesit için kısa", file=sys.stderr)
            continue
        b = (len(y) - n) // 2
        sf.write(hedef, y[b : b + n], sr, subtype="PCM_16")


def main():
    is_, secim_yolu, klasor, son = sys.argv[1:5]
    secim = secim_oku(secim_yolu)
    {"indir": indir, "kes": kes}[is_](secim, klasor, son)


if __name__ == "__main__":
    main()
