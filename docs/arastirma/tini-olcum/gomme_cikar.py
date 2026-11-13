"""S3b: önceden eğitilmiş ses gömmelerinin GTZAN karnesi için çıkarım (programa girmez).

Gömmelerin tanımı ön kayıtta (S3B-ON-KAYIT.md) sabittir; bu betik onu uygular. Çıktı `tini_olcum cikar` ile
aynı jsonl biçimidir (parça, tür, bölme, kare, vektör) ve `tini_olcum degerlendir` ile ölçülür. Dosyada olan
parça atlanır (kaldığı yerden sürer). Açılamayan parça "hata" alanıyla yazılır (vektörsüz; araç atlar).

    python -I gomme_cikar.py <aday> <genres klasörü> <bölme klasörü> <çıktı öneki> [--model <dosya>]
    python -I gomme_cikar.py <aday> --sentetik            # GTZAN'a dokunmadan boru hattı ve hız denemesi

Adaylar: panns (CNN14, 32 kHz), clap (LAION-CLAP music_audioset, 48 kHz), effnet (Essentia Discogs-EffNet,
16 kHz), mert (MERT-v1-95M, 24 kHz; 13 katmanın her biri ayrı dosya: <önek>-katman-NN.jsonl).
"""

import json
import os
import sys
import time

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


def yukle(yol, sr):
    import librosa

    y, _ = librosa.load(yol, sr=sr, mono=True)  # librosa 0.11 varsayılanı: soxr_hq
    return y.astype(np.float32)


# --- Adaylar: her biri (örnekleme hızı, yol → {ad: vektör}) döndürür. ---


def panns(model):
    import torch
    from panns_inference import AudioTagging

    at = AudioTagging(checkpoint_path=model, device="cpu")

    def gom(y):
        with torch.no_grad():
            _, emb = at.inference(y[None, :])
        return {"": emb[0]}

    return 32000, gom


CLAP_PENCERE = 480000  # 10 sn × 48 kHz: modelin füzyonsuz girişi


def clap(model):
    import laion_clap
    import torch

    m = laion_clap.CLAP_Module(enable_fusion=False, amodel="HTSAT-base", device="cpu")
    # `load_ckpt` dosyayı `weights_only=False` (pickle, kod çalıştırabilir) açıyor; burada yalnız tensörler
    # okunur, sonra aynı ad düzeltmeleri (laion_clap.clap_module.factory.load_state_dict) uygulanır.
    # Dosyadaki eğitim bilgisi numpy sayıl içeriyor; yalnız o veri türleri izinli (kod çalıştıramaz).
    izinli = [np.core.multiarray.scalar, np.dtype] + [type(np.dtype(t)) for t in ("f8", "f4", "i8")]
    with torch.serialization.safe_globals(izinli):
        ckpt = torch.load(model, map_location="cpu", weights_only=True)
    sd = ckpt["state_dict"] if isinstance(ckpt, dict) and "state_dict" in ckpt else ckpt
    if next(iter(sd)).startswith("module"):
        sd = {k[7:]: v for k, v in sd.items()}
    sd.pop("text_branch.embeddings.position_ids", None)
    m.model.load_state_dict(sd)
    m.eval()

    def gom(y):
        # README'deki gibi int16'ya nicemleyip geri (eğitimdeki giriş).
        y = (np.clip(y, -1.0, 1.0) * 32767.0).astype(np.int16).astype(np.float32) / 32767.0
        n = len(y)
        if n >= 3 * CLAP_PENCERE:
            basla = [0, CLAP_PENCERE, 2 * CLAP_PENCERE]
        elif n >= CLAP_PENCERE:
            basla = [int(round(b)) for b in np.linspace(0, n - CLAP_PENCERE, 3)]
        else:
            y = np.pad(y, (0, CLAP_PENCERE - n))
            basla = [0]
        parcalar = np.stack([y[b : b + CLAP_PENCERE] for b in basla])
        with torch.no_grad():
            e = m.get_audio_embedding_from_data(x=parcalar, use_tensor=False)
        e = e / np.linalg.norm(e, axis=1, keepdims=True)
        return {"": e.mean(axis=0)}

    return 48000, gom


def effnet(model):
    from essentia.standard import TensorflowPredictEffnetDiscogs

    m = TensorflowPredictEffnetDiscogs(graphFilename=model, output="PartitionedCall:1")

    def gom(y):
        e = np.asarray(m(y))  # (yama, 1280); yama 128 kare (~2 sn), Essentia varsayılan adımı
        return {"": e.mean(axis=0)}

    return 16000, gom


def mert(model):
    """MERT-v1-95M, deponun uzak kodu (`trust_remote_code`) çalıştırılmadan.

    Deponun `modeling_MERT.py`'si bu yapılandırmada (feature_extractor_cqt, deepnorm kapalı, attention_relax
    −1, do_stable_layer_norm kapalı) transformers'ın HubertModel'inin aynısıdır (özellik izdüşümünde
    feat_proj_layer_norm, HubertConfig'te de var). Ağırlıklar yalnız tensör olarak okunur (`weights_only`),
    katı yüklenir (eksik ya da fazla anahtar hata). Giriş: Wav2Vec2FeatureExtractor'ın do_normalize'ı
    (sıfır ortalama, birim varyans), 24 kHz. `model`: config.json + pytorch_model.bin klasörü.
    """
    import torch
    from transformers import HubertConfig, HubertModel

    with open(os.path.join(model, "config.json"), encoding="utf-8") as f:
        cfg = json.load(f)
    assert not cfg["feature_extractor_cqt"] and not cfg["deepnorm"] and cfg["attention_relax"] <= 0
    assert not cfg["do_stable_layer_norm"] and cfg["feat_proj_layer_norm"]
    for anahtar in ("auto_map", "architectures", "model_type", "_name_or_path"):
        cfg.pop(anahtar, None)
    m = HubertModel(HubertConfig(**cfg))
    sd = torch.load(os.path.join(model, "pytorch_model.bin"), map_location="cpu", weights_only=True)
    m.load_state_dict(sd, strict=True)
    m.eval()

    def gom(y):
        x = (y - y.mean()) / np.sqrt(y.var() + 1e-7)  # Wav2Vec2FeatureExtractor.zero_mean_unit_var_norm
        with torch.no_grad():
            h = m(torch.from_numpy(x)[None, :], output_hidden_states=True).hidden_states  # 13 × (1, T, 768)
        return {f"-katman-{i:02d}": t[0].mean(dim=0).numpy() for i, t in enumerate(h)}

    return 24000, gom


ADAYLAR = {"panns": panns, "clap": clap, "effnet": effnet, "mert": mert}


def sentetik(aday, model):
    import torch

    sr, gom = ADAYLAR[aday](model)
    rng = np.random.default_rng(1)
    t = np.arange(int(30.0 * sr)) / sr
    y = (0.3 * np.sin(2 * np.pi * 220 * t) + 0.05 * rng.standard_normal(len(t))).astype(np.float32)
    out = gom(y)  # ısınma
    sureler = []
    for _ in range(5):
        t0 = time.perf_counter()
        gom(y)
        sureler.append(time.perf_counter() - t0)
    for ad, v in out.items():
        print(f"{aday}{ad}: boyut {len(v)}, ilk {np.round(v[:4], 4).tolist()}")
    print(
        f"{aday}: 30 sn sentetik, {torch.get_num_threads()} iş parçacığı, 5 tekrarın ortancası "
        f"{np.median(sureler):.2f} sn (yükleme ve yeniden örnekleme hariç)"
    )


def main():
    import torch

    torch.set_num_threads(int(os.environ.get("ESIK_IS", "4")))
    aday = sys.argv[1]
    model = None
    if "--model" in sys.argv:
        model = sys.argv[sys.argv.index("--model") + 1]
    if "--sentetik" in sys.argv:
        sentetik(aday, model)
        return
    genres, bolme_klasoru, onek = sys.argv[2:5]
    bolme = bolme_oku(bolme_klasoru)
    sr, gom = ADAYLAR[aday](model)
    dosyalar = {}

    def yaz(ek, kayit):
        if ek not in dosyalar:
            dosyalar[ek] = open(f"{onek}{ek}.jsonl", "a", encoding="utf-8")
        dosyalar[ek].write(json.dumps(kayit, ensure_ascii=False) + "\n")
        dosyalar[ek].flush()

    # Kaldığı yerden: ilk dosyada (ek "" ya da "-katman-00") olan parça atlanır.
    ilk = f"{onek}{'-katman-00' if aday == 'mert' else ''}.jsonl"
    yapilan = set()
    if os.path.exists(ilk):
        with open(ilk, encoding="utf-8") as f:
            yapilan = {json.loads(s)["parca"] for s in f if s.strip()}
    sureler = []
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
            temel = {"parca": parca, "tur": tur, "bolme": bolme.get(parca, "yok")}
            try:
                y = yukle(os.path.join(klasor, ad), sr)
            except Exception as hata:  # bozuk dosya: vektörsüz yazılır, araç atlar
                print(f"atlandı {parca}: {hata}", file=sys.stderr)
                for ek in ([f"-katman-{i:02d}" for i in range(13)] if aday == "mert" else [""]):
                    yaz(ek, {**temel, "hata": f"açılamadı: {hata}"})
                continue
            t0 = time.perf_counter()
            out = gom(y)
            sureler.append(time.perf_counter() - t0)
            for ek, v in out.items():
                yaz(ek, {**temel, "kareler": int(len(y)), "vektor": [round(float(x), 6) for x in v]})
    if sureler:
        print(
            f"{aday}: {len(sureler)} parça, gömme süresi ortanca {np.median(sureler):.2f} sn, "
            f"toplam {sum(sureler):.0f} sn",
            file=sys.stderr,
        )


if __name__ == "__main__":
    main()
