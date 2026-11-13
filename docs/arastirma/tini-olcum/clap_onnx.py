"""S3b: LAION-CLAP (music_audioset) ses gömmesini ONNX'e çevirip PyTorch çıktısını yazar (tract eşitliği; programa girmez).

    python -I clap_onnx.py <music_audioset_epoch_15_esc_90.14.pt> <çıkış klasörü> <wav> [<wav> ...]

Model: 10 sn (480 000 örnek, 48 kHz) pencere → 512 boyutlu, birim uzunluklu ses gömmesi (`gomme_cikar.py`'deki her
pencerenin gömmesi; ürün 3 pencereyi ortalar). Tek değişiklik: HTSAT'ın `reshape_wav2img`'i zaman eksenini 1001 kareden
1024'e **bikübik** (`align_corners=True`) uzatıyor; giriş boyu sabit olduğundan bu doğrusal bir dönüşümdür ve burada
aynı işlemin birim matrise uygulanmasıyla bulunan 1024 × 1001 matrisle çarpıma çevrilir (ONNX Resize'ın cubic kipine
gerek kalmaz). Eşdeğerlik PyTorch'ta sınanır ve yazılır. Opset 17, `do_constant_folding=False`.
Çıkış klasörüne `clap_gomme.onnx`, her giriş için `<ad>.giris.f32` ve `<ad>.torch.f32` (asıl modelin çıktısı).
Girişler: `sentetik` (10 sn sinüs + gürültü) ve her wav'ın ilk 10 sn'si (`librosa.load(sr=48000)`, int16 nicemleme).
"""

import os
import sys

import librosa
import numpy as np
import torch
import torch.nn.functional as F

N = 480000


def nicemle(y):
    return ((np.clip(y, -1.0, 1.0) * 32767.0).astype(np.int16) / 32767.0).astype(np.float32)


def model_ac(agirlik):
    import laion_clap

    m = laion_clap.CLAP_Module(enable_fusion=False, amodel="HTSAT-base", device="cpu")
    izinli = [np.core.multiarray.scalar, np.dtype] + [type(np.dtype(t)) for t in ("f8", "f4", "i8")]
    with torch.serialization.safe_globals(izinli):
        ckpt = torch.load(agirlik, map_location="cpu", weights_only=True)
    sd = ckpt["state_dict"] if isinstance(ckpt, dict) and "state_dict" in ckpt else ckpt
    if next(iter(sd)).startswith("module"):
        sd = {k[7:]: v for k, v in sd.items()}
    sd.pop("text_branch.embeddings.position_ids", None)
    m.model.load_state_dict(sd)
    return m.model.eval()


class Gomme(torch.nn.Module):
    """Dalga → normalize ses gömmesi; bikübik uzatma sabit matrisle."""

    def __init__(self, clap, matris):
        super().__init__()
        self.clap = clap
        self.register_buffer("matris", matris)  # (1024, 1001)

    def forward(self, ses):
        a = self.clap.audio_branch
        x = a.spectrogram_extractor(ses)
        x = a.logmel_extractor(x)
        x = a.bn0(x.transpose(1, 3)).transpose(1, 3)  # (B, 1, 1001, 64)
        x = torch.matmul(self.matris, x)  # zaman ekseninde bikübik uzatma: (B, 1, 1024, 64)
        x = x.permute(0, 1, 3, 2)
        x = x.reshape(x.shape[0], x.shape[1], x.shape[2], a.freq_ratio, x.shape[3] // a.freq_ratio)
        x = x.permute(0, 1, 3, 2, 4).reshape(x.shape[0], x.shape[1], x.shape[2] * a.freq_ratio, -1)
        e = a.forward_features(x)["embedding"]
        return F.normalize(self.clap.audio_projection(e), dim=-1)


def main():
    agirlik, klasor = sys.argv[1], sys.argv[2]
    os.makedirs(klasor, exist_ok=True)
    clap = model_ac(agirlik)
    a = clap.audio_branch
    hedef = int(a.spec_size * a.freq_ratio)
    with torch.no_grad():
        kare = a.logmel_extractor(a.spectrogram_extractor(torch.zeros(1, N))).shape[2]
        birim = torch.eye(kare)[None, None]  # (1, 1, kare, kare)
        matris = F.interpolate(birim, (hedef, kare), mode="bicubic", align_corners=True)[0, 0]
    g = Gomme(clap, matris).eval()

    girisler = {}
    rng = np.random.default_rng(1)
    t = np.arange(N) / 48000
    girisler["sentetik"] = nicemle(0.3 * np.sin(2 * np.pi * 220 * t) + 0.05 * rng.standard_normal(N))
    for wav in sys.argv[3:]:
        y, _ = librosa.load(wav, sr=48000, mono=True)
        girisler[os.path.splitext(os.path.basename(wav))[0]] = nicemle(np.pad(y[:N], (0, max(0, N - len(y)))))

    en_buyuk = 0.0
    for ad, y in girisler.items():
        x = torch.from_numpy(y)[None, :]
        with torch.no_grad():
            asil = clap.get_audio_embedding([{"waveform": x[0]}])[0].numpy()  # kütüphanenin kendi yolu
            bizim = g(x)[0].numpy()
        en_buyuk = max(en_buyuk, float(np.abs(asil - bizim).max()))
        y.astype("<f4").tofile(os.path.join(klasor, f"{ad}.giris.f32"))
        asil.astype("<f4").tofile(os.path.join(klasor, f"{ad}.torch.f32"))
    print(f"matrisli sürüm ↔ asıl model (PyTorch) en büyük fark: {en_buyuk:.3g}; kare {kare} → {hedef}")
    torch.onnx.export(
        g, (torch.from_numpy(girisler["sentetik"])[None, :],), os.path.join(klasor, "clap_gomme.onnx"),
        input_names=["ses"], output_names=["gomme"], opset_version=17, do_constant_folding=False, dynamo=False,
    )
    print("dışa aktarıldı")


if __name__ == "__main__":
    main()
