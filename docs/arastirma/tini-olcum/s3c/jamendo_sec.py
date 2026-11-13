"""S3c: sızıntısız tını ölçümü için Jamendo parça seçimi (yalnız meta veri; ses indirmez, programa girmez).

Kural ön kayıttadır (`../S3C-ON-KAYIT.md`); bu betik onu belirlenimli uygular. Girdi: JamendoMaxCaps'in
(HF `amaai-lab/JamendoMaxCaps`, commit 13090d785d071dcd617636deaa4a9775936ac995) `2023-03-01.jsonl` …
`2024-01-02.jsonl` meta veri dosyaları (Jamendo API'nin kendi alanları: id, artist_id, releasedate,
musicinfo.tags.genres, lisans). Çıktı: seçilen parçalar, setleri (ana / alt), türü, alt türü, bölmesi.

    python -I jamendo_sec.py <meta klasörü> <çıktı.jsonl>
"""

import collections
import glob
import hashlib
import json
import os
import sys

TARIH_ALT = "2023-06-01"  # bu günden önce yayımlanan parça alınmaz
TARIH_ESIK = "2023-05-31"  # kimlik eşiği: bu güne kadar yayımlananların en büyük Jamendo kimliği
SURE_ALT, SURE_UST = 60, 900  # sn

# Üst tür → Jamendo tür etiketleri (her etiket tek üst türe). Etiket listesi parçanın bütün tür etiketleri bu
# tabloda ve hepsi aynı üst türdeyse kabul edilir; tabloda olmayan (ör. corporate, filmscore, pop, chillout) ya da
# iki üst türe yayılan parça alınmaz.
ESLEME = {
    "ambient": ["ambient", "darkambient", "drone", "ambientdub"],
    "classical": ["classical", "neoclassical", "contemporarypiano", "symphonic", "chamber", "baroque",
                  "choral", "opera"],
    "electronic": ["electronic", "edm", "house", "deephouse", "techno", "dubstep", "futurebass", "drumnbass",
                   "breakbeat", "idm", "trance", "tropicalhouse", "progressivehouse", "electrohouse", "psytrance",
                   "acidhouse", "glitch", "jungle", "darkstep", "breakcore", "electronica", "synthwave",
                   "eurodance", "hardstep", "neurofunk", "dance"],
    "hiphop": ["hiphop", "trap", "rap", "alternativehiphop", "gangstarap", "chillhop", "lofi", "jazzrap",
               "grime"],
    "jazz": ["jazz", "jazzfusion", "smoothjazz", "latinjazz", "swing", "acidjazz", "jazzfunk", "nujazz",
             "freejazz", "bossanova", "manouche", "afrocubanjazz", "bebop"],
    "rock": ["rock", "hardrock", "indierock", "punk", "progressiverock", "alternativerock", "psychedelicrock",
             "postrock", "rocknroll", "surfrock", "garage", "artrock", "classicrock", "postpunk", "southernrock",
             "spacerock", "grunge", "rockabilly", "stoner", "poppunk", "hardcorepunk", "poprock", "krautrock",
             "mathrock", "noiserock", "shoegaze"],
    "metal": ["metal", "progressivemetal", "heavymetal", "numetal", "metalcore", "alternativemetal",
              "thrashmetal", "deathmetal", "industrialmetal", "doommetal", "groovemetal", "postmetal",
              "deathcore", "grindcore", "blackmetal", "powermetal", "sludge"],
    "folk": ["folk", "celtic", "americana", "bluegrass", "singersongwriter"],
    "world": ["world", "latin", "african", "asian", "middleeastern", "oriental", "tribal", "indian", "flamenco",
              "gypsy", "balkan", "afrobeat", "samba", "salsa", "tango", "reggae", "reggaeton", "dub", "ska",
              "klezmer", "cumbia", "rumba", "fado", "rai", "mariachi", "afropop", "americannative", "folklore"],
    "funk": ["funk", "disco", "soul", "rnb", "electrofunk", "gospel"],
    "blues": ["blues"],
    "country": ["country", "western"],
}
USTE = {t: g for g, ts in ESLEME.items() for t in ts}
ALT_BIRLESTIR = {"chillhop": "lofi"}  # eş anlamlı alt etiketler
ALT_GENEL = {"electronica", "dance", "edm"}  # alt tür sayılmaz (genel)

ANA_N, ANA_TAVAN = 70, 3  # ana set: tür başına parça, sanatçı başına en çok
ANA_ALT_SANATCI = 20  # ana sete girmek için türde en az sanatçı
ALT_N, ALT_TAVAN, ALT_MIN_SANATCI = 18, 2, 15  # alt tür seti


def ozet(metin):
    return hashlib.sha256(metin.encode("utf-8")).hexdigest()


def bolme(artist_id):
    """Sanatçıya göre bölme (bütün setlerde aynı): test %30, doğrulama %20, eğitim %50 (beklenen)."""
    u = int(ozet(f"s3c-bolme|{artist_id}")[:8], 16) / 2**32
    return "test" if u < 0.30 else ("dogrulama" if u < 0.50 else "egitim")


def esitle(parcalar, n, tavan, anahtar):
    """Sanatçılar arasında sırayla (önce her sanatçıdan bir parça): en çok `n` parça, sanatçı başına `tavan`."""
    sanatci = collections.defaultdict(list)
    for p in parcalar:
        sanatci[p["artist_id"]].append(p)
    sira = sorted(sanatci, key=lambda a: ozet(f"{anahtar}|sanatci|{a}"))
    for a in sira:
        sanatci[a].sort(key=lambda p: ozet(f"{anahtar}|parca|{p['id']}"))
    secilen = []
    for tur in range(tavan):
        for a in sira:
            if len(secilen) == n:
                return secilen
            if tur < len(sanatci[a]):
                secilen.append(sanatci[a][tur])
    return secilen


def main():
    klasor, cikti = sys.argv[1], sys.argv[2]
    kayit = {}
    for dosya in sorted(glob.glob(os.path.join(klasor, "20*.jsonl"))):
        with open(dosya, encoding="utf-8") as f:
            for satir in f:
                if satir.strip():
                    d = json.loads(satir)
                    kayit[d["id"]] = d  # dosyalarda aynı parça birden çok kez geçiyor
    esik = max(int(d["id"]) for d in kayit.values() if d["releasedate"] <= TARIH_ESIK)
    havuz = []
    for d in kayit.values():
        if not (d["releasedate"] >= TARIH_ALT and int(d["id"]) > esik):
            continue
        if not (SURE_ALT <= int(d["duration"]) <= SURE_UST) or not d.get("audiodownload_allowed"):
            continue
        etiket = d["musicinfo"]["tags"]["genres"]
        ust = {USTE.get(t, "?") for t in etiket}
        if not etiket or len(ust) != 1 or "?" in ust:
            continue
        g = ust.pop()
        alt = sorted({ALT_BIRLESTIR.get(t, t) for t in etiket if t != g})
        havuz.append({**d, "tur": g, "alt": alt[0] if len(alt) == 1 and alt[0] not in ALT_GENEL else None})
    print(f"kayıt {len(kayit)}, kimlik eşiği {esik}, havuz {len(havuz)} parça "
          f"{len({p['artist_id'] for p in havuz})} sanatçı", file=sys.stderr)

    secim = {}
    # Ana set: en az ANA_ALT_SANATCI sanatçısı ve tavanla en az ANA_N parçası olan üst türler.
    tur_parca = collections.defaultdict(list)
    for p in havuz:
        tur_parca[p["tur"]].append(p)
    ana_turler = []
    for g in sorted(tur_parca):
        say = collections.Counter(p["artist_id"] for p in tur_parca[g])
        if len(say) >= ANA_ALT_SANATCI and sum(min(ANA_TAVAN, n) for n in say.values()) >= ANA_N:
            ana_turler.append(g)
    for g in ana_turler:
        for p in esitle(tur_parca[g], ANA_N, ANA_TAVAN, f"s3c-ana|{g}"):
            secim.setdefault(p["id"], {"p": p, "set": []})["set"].append("ana")
    # Alt tür seti: tek alt etiketli, en az ALT_MIN_SANATCI sanatçılı alt türler.
    alt_parca = collections.defaultdict(list)
    for p in havuz:
        if p["alt"]:
            alt_parca[(p["tur"], p["alt"])].append(p)
    alt_turler = sorted(k for k, v in alt_parca.items() if len({p["artist_id"] for p in v}) >= ALT_MIN_SANATCI)
    for k in alt_turler:
        for p in esitle(alt_parca[k], ALT_N, ALT_TAVAN, f"s3c-alt|{k[0]}|{k[1]}"):
            secim.setdefault(p["id"], {"p": p, "set": []})["set"].append("alt")
    print(f"ana türler {ana_turler}", file=sys.stderr)
    print(f"alt türler {['/'.join(k) for k in alt_turler]}", file=sys.stderr)

    with open(cikti, "w", encoding="utf-8") as f:
        for pid in sorted(secim, key=int):
            p, setler = secim[pid]["p"], secim[pid]["set"]
            f.write(json.dumps({
                "parca": f"j{pid}", "id": pid, "set": setler, "tur": p["tur"], "alt": p["alt"],
                "bolme": bolme(p["artist_id"]), "artist_id": p["artist_id"], "artist_name": p["artist_name"],
                "name": p["name"], "album_id": p["album_id"], "releasedate": p["releasedate"],
                "duration": int(p["duration"]), "license": p["license_ccurl"],
                "genres": p["musicinfo"]["tags"]["genres"], "instruments": p["musicinfo"]["tags"]["instruments"],
                "vartags": p["musicinfo"]["tags"]["vartags"], "audiodownload": p["audiodownload"],
            }, ensure_ascii=False) + "\n")
    ana = [s for s in secim.values() if "ana" in s["set"]]
    alt = [s for s in secim.values() if "alt" in s["set"]]
    for ad, kume, anahtar in (("ana", ana, "tur"), ("alt", alt, "alt")):
        b = collections.Counter(bolme(s["p"]["artist_id"]) for s in kume)
        print(f"{ad}: {len(kume)} parça, {len({s['p']['artist_id'] for s in kume})} sanatçı, bölme {dict(b)}",
              file=sys.stderr)
        for g, n in sorted(collections.Counter(s["p"][anahtar] for s in kume).items()):
            t = sum(1 for s in kume if s["p"][anahtar] == g and bolme(s["p"]["artist_id"]) == "test")
            print(f"  {g}: {n} (test {t})", file=sys.stderr)
    print(f"toplam tekil {len(secim)}", file=sys.stderr)


if __name__ == "__main__":
    main()
