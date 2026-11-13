"""S3c: CLAP gömmesinin pencere tanımları ve fp16 ağırlık denemesi (programa girmez).

Tam şarkıdan (mp3, `librosa.load(sr=48000, mono=True)`, int16'ya **bir kez** nicemleme: ürün düzeni) 10 sn'lik
(480 000 örnek) pencerelerin gömmeleri; her tanım pencere gömmelerini L2 ile birim yapıp ortalar (512 boyut,
`gomme_cikar.py`'deki CLAP ile aynı). Tanımlar ön kayıtta (`../S3C-ON-KAYIT.md`):

- `w0-orta30`: ortadaki 30 sn'nin 3 penceresi (başlangıç ⌊(n − 1 440 000) / 2⌋ + 0, 480 000, 960 000).
- `w1-tam`: baştan, örtüşmesiz, sığan bütün pencereler (⌊n / 480 000⌋ pencere).
- `w2-bolum`: programın şarkı haritasındaki bölümler (`tini_olcum bolumler`); bölüm başına bir pencere, bölümün
  ortasına ortalanmış, şarkının içine kırpılmış; 8'den çok bölümde en uzun 8'i (eşitlikte önce gelen). Bölüm yoksa
  `w0-orta30` (sayısı yazılır).
- `w3-rastgele3`: 3 pencere, başlangıçları [0, n − 480 000] aralığında tekdüze tamsayı; tohum
  sha256("s3c-pencere|<parça>")'nın ilk 8 baytı (belirlenimli).
- `w4-orta1`: şarkının ortasına ortalanmış tek pencere.

    python -I pencere_clap.py <ağırlık.pt> <secim.jsonl> <mp3 klasörü> <bolumler.jsonl> <çıktı öneki> [--fp16]
    python -I pencere_clap.py <ağırlık.pt> --boyut <çıkış klasörü>   # fp16 / fp32 ses kolu ağırlık dosyaları

`--fp16`: modelin bütün kayan noktalı ağırlık ve tamponları fp16'ya çevrilip f32'ye geri açılır (saklama fp16, hesap
f32); yalnız `w0-orta30` hesaplanır. Çıktı: tanım başına `<önek>-<tanım>.jsonl` (`hepsi` türüyle; tür ve bölme
`s3c_birlestir.py` ile eklenir) ve pencere sayıları `<önek>-pencere-sayisi.jsonl`. Kaldığı yerden sürer.
"""

import hashlib
import json
import os
import sys
import time

import numpy as np

N = 480000
SR = 48000
EN_COK_BOLUM = 8


def model_ac(agirlik, fp16):
    import laion_clap
    import torch

    m = laion_clap.CLAP_Module(enable_fusion=False, amodel="HTSAT-base", device="cpu")
    izinli = [np.core.multiarray.scalar, np.dtype] + [type(np.dtype(t)) for t in ("f8", "f4", "i8")]
    with torch.serialization.safe_globals(izinli):
        ckpt = torch.load(agirlik, map_location="cpu", weights_only=True)
    sd = ckpt["state_dict"] if isinstance(ckpt, dict) and "state_dict" in ckpt else ckpt
    if next(iter(sd)).startswith("module"):
        sd = {k[7:]: v for k, v in sd.items()}
    sd.pop("text_branch.embeddings.position_ids", None)
    if fp16:
        sd = {k: (v.half().float() if v.is_floating_point() else v) for k, v in sd.items()}
    m.model.load_state_dict(sd)
    m.eval()
    return m


def pencereler(n, parca, bolumler):
    """Tanım → pencere başlangıçları (örnek)."""
    son = n - N
    orta30 = (n - 3 * N) // 2
    t = {
        "w0-orta30": [orta30, orta30 + N, orta30 + 2 * N],
        "w1-tam": [i * N for i in range(n // N)],
        "w4-orta1": [son // 2],
    }
    tohum = int(hashlib.sha256(f"s3c-pencere|{parca}".encode("utf-8")).hexdigest()[:16], 16)
    rng = np.random.default_rng(tohum)
    t["w3-rastgele3"] = [int(x) for x in rng.integers(0, son + 1, size=3)]
    if bolumler:
        sirali = sorted(enumerate(bolumler), key=lambda ib: (-(ib[1][1] - ib[1][0]), ib[0]))[:EN_COK_BOLUM]
        t["w2-bolum"] = [
            min(max(int(round((b[0] + b[1]) / 2 * SR)) - N // 2, 0), son) for _, b in sorted(sirali)
        ]
    else:
        t["w2-bolum"] = list(t["w0-orta30"])
    return t


def boyut(agirlik, klasor):
    """Ses kolunun (audio_branch + audio_projection) ağırlıkları fp32 ve fp16 olarak: dosya boyutları."""
    import torch
    from safetensors.torch import save_file

    m = model_ac(agirlik, False)
    sd = {k: v.contiguous() for k, v in m.model.state_dict().items()
          if k.startswith(("audio_branch.", "audio_projection."))}
    os.makedirs(klasor, exist_ok=True)
    for ad, cevir in (("fp32", lambda v: v.float()), ("fp16", lambda v: v.half())):
        yol = os.path.join(klasor, f"clap-ses-{ad}.safetensors")
        save_file({k: (cevir(v) if v.is_floating_point() else v) for k, v in sd.items()}, yol)
        print(f"{ad}: {os.path.getsize(yol)} bayt, {sum(v.numel() for v in sd.values())} sayı")
    del torch


def main():
    import librosa
    import torch

    torch.set_num_threads(int(os.environ.get("ESIK_IS", "4")))
    agirlik = sys.argv[1]
    if sys.argv[2] == "--boyut":
        boyut(agirlik, sys.argv[3])
        return
    secim_yolu, mp3, bolum_yolu, onek = sys.argv[2:6]
    fp16 = "--fp16" in sys.argv
    with open(secim_yolu, encoding="utf-8") as f:
        secim = [p for p in map(json.loads, filter(str.strip, f)) if "ana" in p["set"]]
    bolum = {}
    with open(bolum_yolu, encoding="utf-8") as f:
        for d in map(json.loads, filter(str.strip, f)):
            bolum[d["parca"]] = [b[:2] for b in d.get("bolumler", [])]
    m = model_ac(agirlik, fp16)
    tanimlar = ["w0-orta30"] if fp16 else ["w0-orta30", "w1-tam", "w2-bolum", "w3-rastgele3", "w4-orta1"]
    yollar = {t: f"{onek}-{t}.jsonl" for t in tanimlar}
    yapilan = set()
    if os.path.exists(yollar["w0-orta30"]):
        with open(yollar["w0-orta30"], encoding="utf-8") as f:
            yapilan = {json.loads(s)["parca"] for s in f if s.strip()}
    dosyalar = {t: open(y, "a", encoding="utf-8") for t, y in yollar.items()}
    sayi = open(f"{onek}-pencere-sayisi.jsonl", "a", encoding="utf-8")
    sure = []
    for p in secim:
        parca = p["parca"]
        if parca in yapilan:
            continue
        y, _ = librosa.load(os.path.join(mp3, f"{parca}.mp3"), sr=SR, mono=True)
        y = (np.clip(y, -1.0, 1.0) * 32767.0).astype(np.int16).astype(np.float32) / 32767.0
        t = pencereler(len(y), parca, bolum.get(parca))
        if fp16:
            t = {"w0-orta30": t["w0-orta30"]}
        tekil = sorted({b for bs in t.values() for b in bs})
        t0 = time.perf_counter()
        gomme = {}
        for i in range(0, len(tekil), 8):
            grup = tekil[i : i + 8]
            x = torch.from_numpy(np.stack([y[b : b + N] for b in grup]))
            with torch.no_grad():
                e = m.get_audio_embedding_from_data(x=x, use_tensor=True).numpy()
            for b, v in zip(grup, e):
                gomme[b] = v / np.linalg.norm(v)
        sure.append(time.perf_counter() - t0)
        for ad, bs in t.items():
            v = np.mean([gomme[b] for b in bs], axis=0)
            kayit = {"parca": parca, "tur": "hepsi", "bolme": "yok", "kareler": int(len(y)),
                     "vektor": [round(float(x), 6) for x in v]}
            dosyalar[ad].write(json.dumps(kayit) + "\n")
            dosyalar[ad].flush()
        sayi.write(json.dumps({"parca": parca, "sure": len(y) / SR, "bolum_var": bool(bolum.get(parca)),
                               **{ad: len(bs) for ad, bs in t.items()}}) + "\n")
        sayi.flush()
    if sure:
        print(f"{len(sure)} parça, ortanca {np.median(sure):.2f} sn/parça", file=sys.stderr)


if __name__ == "__main__":
    main()
