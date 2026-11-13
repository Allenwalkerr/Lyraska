"""LarsNet'in kick U-Net'ini (maske ağı; STFT dışarıda) ve HTDemucs'u ONNX'e çevirmeyi dener (FUZYON-SONUC.md §6).

    python disa_aktar.py <larsnet kodu> <çıktı klasörü>

LarsNet: `UNet.produce_mask`, giriş [1, 2, 2048, 512] (stereo genlik, LarsNet'in kendi katlaması), opset 17,
`do_constant_folding=False` (BILGI-BIRIKIMI "Beat This → ONNX"). Sabit, tohumlu bir giriş ve PyTorch çıktısı ham f32
olarak yazılır (`giris.f32`, `torch.f32`); onnxruntime ile karşılaştırılır. HTDemucs: `demucs.pretrained.get_model`
→ `torch.onnx.export` denenir; hata olursa iletisi yazılır (dönüşüm bu işin kapsamında yalnızca denenir).
"""

import json
import os
import sys
from pathlib import Path

import numpy as np
import torch

code, out = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
out.mkdir(parents=True, exist_ok=True)
sys.path.insert(0, str(code))
os.chdir(code)
from unet import UNet  # noqa: E402

report = {}
net = UNet(input_size=(2, 2048, 512), device="cpu")
net.load_state_dict(torch.load("pretrained_larsnet_models/kick/pretrained_kick_unet.pth", map_location="cpu")["model_state_dict"])
net.eval()


class Mask(torch.nn.Module):
    def __init__(self, n):
        super().__init__()
        self.n = n

    def forward(self, x):
        return self.n.produce_mask(x)


g = torch.Generator().manual_seed(0)
x = torch.rand(1, 2, 2048, 512, generator=g) ** 4 * 10.0  # genliğe benzer, seyrek büyük değerler
with torch.no_grad():
    y = Mask(net)(x)
x.numpy().astype("<f4").tofile(out / "giris.f32")
y.numpy().astype("<f4").tofile(out / "torch.f32")
path = out / "larsnet_kick_mask.onnx"
torch.onnx.export(Mask(net), (x,), str(path), opset_version=17, do_constant_folding=False,
                  input_names=["genlik"], output_names=["maske"], dynamo=False)
import onnx  # noqa: E402
import onnxruntime as ort  # noqa: E402

model = onnx.load(str(path))
report["larsnet_onnx_islemler"] = sorted({n.op_type for n in model.graph.node})
report["larsnet_onnx_bayt"] = path.stat().st_size
r = ort.InferenceSession(str(path)).run(None, {"genlik": x.numpy()})[0]
report["larsnet_ort_en_buyuk_fark"] = float(np.abs(r - y.numpy()).max())

try:
    from demucs.pretrained import get_model

    m = get_model("htdemucs").models[0].eval()
    wav = torch.zeros(1, 2, int(m.segment * m.samplerate))  # eğitim parçası boyu (7,8 sn)
    torch.onnx.export(m, (wav,), str(out / "htdemucs.onnx"), opset_version=17, do_constant_folding=False, dynamo=False)
    report["htdemucs"] = "dışa aktarıldı"
    report["htdemucs_islemler"] = sorted({n.op_type for n in onnx.load(str(out / "htdemucs.onnx")).graph.node})
except Exception as e:  # noqa: BLE001
    report["htdemucs"] = f"dışa aktarılamadı: {type(e).__name__}: {str(e)[:400]}"
print(json.dumps(report, ensure_ascii=False, indent=1))
(out / "disa_aktar.json").write_text(json.dumps(report, ensure_ascii=False, indent=1))
