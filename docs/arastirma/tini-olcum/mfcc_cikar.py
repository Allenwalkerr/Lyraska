"""GTZAN için MFCC referans vektörü (S3 karnesi; yöntem README.md'de).

20 MFCC'nin ortalaması + sapması (40 boyut), librosa 0.10.2 varsayılanları, dosyanın kendi örnekleme hızı.
Çıktı `tini_olcum cikar` ile aynı jsonl biçimindedir; `tini_olcum degerlendir` ile ölçülür.

    python -I mfcc_cikar.py <genres klasörü> <bölme klasörü> <sonuç.jsonl>
"""

import json
import os
import sys

import librosa
import numpy as np

BOLMELER = {
    "train_filtered.txt": "egitim",
    "valid_filtered.txt": "dogrulama",
    "test_filtered.txt": "test",
}


def bolme_oku(klasor):
    bolme = {}
    for dosya, ad in BOLMELER.items():
        with open(os.path.join(klasor, dosya), encoding="utf-8") as f:
            for satir in f:
                satir = satir.strip()
                if satir:
                    bolme[os.path.splitext(os.path.basename(satir))[0]] = ad
    return bolme


def main():
    genres, bolme_klasoru, cikti = sys.argv[1:4]
    bolme = bolme_oku(bolme_klasoru)
    yapilan = set()
    if os.path.exists(cikti):
        with open(cikti, encoding="utf-8") as f:
            yapilan = {json.loads(s)["parca"] for s in f if s.strip()}
    with open(cikti, "a", encoding="utf-8") as out:
        for tur in sorted(os.listdir(genres)):
            klasor = os.path.join(genres, tur)
            if not os.path.isdir(klasor):
                continue
            for ad in sorted(os.listdir(klasor)):
                if not ad.endswith(".wav") or ad.startswith("._"):  # macOS "._" eki
                    continue
                parca = os.path.splitext(ad)[0]
                if parca in yapilan:
                    continue
                try:
                    y, sr = librosa.load(os.path.join(klasor, ad), sr=None, mono=True)
                    m = librosa.feature.mfcc(y=y, sr=sr, n_mfcc=20)
                except Exception as hata:  # bozuk dosya: atlanır, raporlanır
                    print(f"atlandı {parca}: {hata}", file=sys.stderr)
                    continue
                vektor = np.concatenate([m.mean(axis=1), m.std(axis=1)])
                kayit = {
                    "parca": parca,
                    "tur": tur,
                    "bolme": bolme.get(parca, "yok"),
                    "kareler": int(m.shape[1]),
                    "vektor": [round(float(v), 4) for v in vektor],
                }
                out.write(json.dumps(kayit, ensure_ascii=False) + "\n")
                out.flush()


if __name__ == "__main__":
    main()
