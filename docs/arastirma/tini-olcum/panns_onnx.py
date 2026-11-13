"""S3b: PANNs CNN14 gömmesini ONNX'e çevirip PyTorch çıktısını yazar (tract eşitliği için; programa girmez).

    python -I panns_onnx.py <Cnn14_mAP=0.431.pth> <çıkış klasörü> <örnek sayısı> <wav> [<wav> ...]

Çıkış klasörüne: `cnn14_gomme.onnx` (giriş `ses` [1, örnek sayısı] 32 kHz, çıkış `gomme` [1, 2048]; opset 17,
`do_constant_folding=False`), her giriş için `<ad>.giris.f32` (ham küçük sonlu f32) ve PyTorch'un
`<ad>.torch.f32` çıktısı. Girişler `gomme_cikar.py`'deki gibi `librosa.load(sr=32000)`; örnek sayısına kırpılır ya da
sıfırla doldurulur. Ayrıca adı `sentetik` olan 30 sn sinüs + gürültü girişi.
"""

import os
import sys

import librosa
import numpy as np
import torch
from panns_inference.config import classes_num
from panns_inference.models import Cnn14


class Gomme(torch.nn.Module):
    def __init__(self, m):
        super().__init__()
        self.m = m

    def forward(self, ses):
        return self.m(ses, None)["embedding"]


def main():
    agirlik, klasor, n = sys.argv[1], sys.argv[2], int(sys.argv[3])
    os.makedirs(klasor, exist_ok=True)
    m = Cnn14(
        sample_rate=32000, window_size=1024, hop_size=320, mel_bins=64, fmin=50, fmax=14000,
        classes_num=classes_num,
    )
    m.load_state_dict(torch.load(agirlik, map_location="cpu", weights_only=True)["model"])
    g = Gomme(m).eval()
    girisler = {}
    rng = np.random.default_rng(1)
    t = np.arange(n) / 32000
    girisler["sentetik"] = (0.3 * np.sin(2 * np.pi * 220 * t) + 0.05 * rng.standard_normal(n)).astype(
        np.float32
    )
    for wav in sys.argv[4:]:
        y, _ = librosa.load(wav, sr=32000, mono=True)
        y = np.pad(y[:n], (0, max(0, n - len(y)))).astype(np.float32)
        girisler[os.path.splitext(os.path.basename(wav))[0]] = y
    ornek = torch.from_numpy(girisler["sentetik"])[None, :]
    torch.onnx.export(
        g, (ornek,), os.path.join(klasor, "cnn14_gomme.onnx"), input_names=["ses"],
        output_names=["gomme"], opset_version=17, do_constant_folding=False, dynamo=False,
    )
    for ad, y in girisler.items():
        y.astype("<f4").tofile(os.path.join(klasor, f"{ad}.giris.f32"))
        with torch.no_grad():
            e = g(torch.from_numpy(y)[None, :])[0].numpy()
        e.astype("<f4").tofile(os.path.join(klasor, f"{ad}.torch.f32"))
        print(ad, e.shape)


if __name__ == "__main__":
    main()
