"""S3c: ana setin 50 parçasında tür etiketinin denetimi (dinleyerek değil; ön kayıttaki üç kanıt; programa girmez).

- (a) meta verinin kendi içinde tutarlılığı: tür etiketleri, enstrümanlar, vartags, albüm ve parça adı tabloya
  yazılır; elle okunup sonuçta "tutarlı / şüpheli / çelişkili" diye işaretlenir.
- (b) sanatçı tutarlılığı: sanatçının tarih havuzundaki (yayım ≥ 2023-06-01, kimlik eşiğin üstünde) **diğer**
  parçalarından kaçında aynı üst türden bir tür etiketi var (etiket listesi `jamendo_sec.ESLEME`).
- (c) bağımsız ses etiketleyicisi: AST (HF `MIT/ast-finetuned-audioset-10-10-0.4593`, commit
  f826b80d28226b62986cc218e5cec390b1096902, BSD-3), ortadaki 10 sn, 16 kHz mono. AudioSet'in aşağıdaki tür
  sınıflarından en yüksek olanı üst türe çevrilir (tabloda olmayan tür sınıfı "diğer").

    python -I etiket_denetimi.py <secim.jsonl> <meta klasörü> <mp3 klasörü> <çıktı.jsonl>
"""

import glob
import hashlib
import json
import os
import sys

import numpy as np

AST = "MIT/ast-finetuned-audioset-10-10-0.4593"
AST_COMMIT = "f826b80d28226b62986cc218e5cec390b1096902"
AST_TUR = {
    "ambient": ["Ambient music", "New-age music"],
    "classical": ["Classical music", "Opera"],
    "electronic": ["Electronic music", "Electronica", "Electronic dance music", "House music", "Techno", "Dubstep",
                   "Drum and bass", "Trance music"],
    "funk": ["Funk", "Disco", "Soul music", "Rhythm and blues"],
    "hiphop": ["Hip hop music"],
    "jazz": ["Jazz", "Swing music"],
    "rock": ["Rock music", "Heavy metal", "Progressive rock", "Psychedelic rock", "Punk rock", "Grunge",
             "Rock and roll"],
    "world": ["Music of Latin America", "Salsa music", "Flamenco", "Music of Africa", "Afrobeat", "Music of Asia",
              "Carnatic music", "Music of Bollywood", "Middle Eastern music", "Traditional music", "Reggae", "Ska"],
}
AST_DIGER = ["Pop music", "Folk music", "Country", "Blues", "Gospel music", "Christian music", "Dance music",
             "Independent music", "Vocal music"]

# jamendo_sec.py'deki eşleme (aynı tablo; betik bağımsız çalışsın diye buradan okunur).
SEC = os.path.join(os.path.dirname(os.path.abspath(__file__)), "jamendo_sec.py")


def esleme():
    import importlib.util

    spec = importlib.util.spec_from_file_location("jamendo_sec", SEC)
    modul = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(modul)  # yalnız tanımlar; main() çağrılmaz
    return modul.ESLEME


def main():
    secim_yolu, meta, mp3, cikti = sys.argv[1:5]
    with open(secim_yolu, encoding="utf-8") as f:
        secim = [p for p in map(json.loads, filter(str.strip, f)) if "ana" in p["set"]]
    ornek = sorted(secim, key=lambda p: hashlib.sha256(f"s3c-denetim|{p['parca']}".encode()).hexdigest())[:50]

    tablo = esleme()
    ust = {t: g for g, ts in tablo.items() for t in ts}
    kayit = {}
    for dosya in sorted(glob.glob(os.path.join(meta, "20*.jsonl"))):
        with open(dosya, encoding="utf-8") as f:
            for d in map(json.loads, filter(str.strip, f)):
                kayit[d["id"]] = d
    esik = max(int(d["id"]) for d in kayit.values() if d["releasedate"] <= "2023-05-31")
    havuz = [d for d in kayit.values() if d["releasedate"] >= "2023-06-01" and int(d["id"]) > esik]

    import librosa
    import torch
    from transformers import ASTFeatureExtractor, ASTForAudioClassification

    fe = ASTFeatureExtractor.from_pretrained(AST, revision=AST_COMMIT)
    model = ASTForAudioClassification.from_pretrained(AST, revision=AST_COMMIT).eval()
    ad_no = {v: int(k) for k, v in model.config.id2label.items()}
    siniflar = [(c, g) for g, cs in AST_TUR.items() for c in cs if c in ad_no] + [
        (c, "diğer") for c in AST_DIGER if c in ad_no]

    uyus, uyus2, sanatci_pay = 0, 0, []
    with open(cikti, "w", encoding="utf-8") as out:
        for p in ornek:
            digerleri = [d for d in havuz if d["artist_id"] == p["artist_id"] and d["id"] != p["id"]]
            ayni = sum(1 for d in digerleri if any(ust.get(t) == p["tur"] for t in d["musicinfo"]["tags"]["genres"]))
            pay = ayni / len(digerleri) if digerleri else None
            if pay is not None:
                sanatci_pay.append(pay)
            y, _ = librosa.load(os.path.join(mp3, f"{p['parca']}.mp3"), sr=16000, mono=True)
            b = max(0, len(y) // 2 - 80000)
            x = fe(y[b : b + 160000], sampling_rate=16000, return_tensors="pt")
            with torch.no_grad():
                logit = model(**x).logits[0].numpy()
            puan = sorted(((float(logit[ad_no[c]]), c, g) for c, g in siniflar), reverse=True)
            tahmin = [puan[0][2], puan[1][2]]
            uyus += tahmin[0] == p["tur"]
            uyus2 += p["tur"] in tahmin
            out.write(json.dumps({
                "parca": p["parca"], "tur": p["tur"], "alt": p["alt"], "genres": p["genres"],
                "instruments": p["instruments"], "vartags": p["vartags"], "name": p["name"],
                "artist": p["artist_name"], "sanatci_diger": len(digerleri), "sanatci_ayni_pay": pay,
                "ast_ilk": [puan[0][1], puan[0][2]], "ast_ikinci": [puan[1][1], puan[1][2]],
            }, ensure_ascii=False) + "\n")
    print(f"AST ilk tür sınıfı etiketle uyuşan {uyus}/{len(ornek)}, ilk ikide {uyus2}/{len(ornek)}; sanatçı tutarlılığı ortalama "
          f"{np.mean(sanatci_pay):.3f} ({len(sanatci_pay)} parçada sanatçının başka parçası var)")


if __name__ == "__main__":
    main()
