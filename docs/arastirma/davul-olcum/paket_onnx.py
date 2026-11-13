"""Davul paketi ön kaydı §2 "ONNX ↔ Keras" (bilgi): `davul-modeli.onnx`'in (elle yazılan, `onnx_cevir.py`) resmî Keras
ağıyla (ADTOF `Model.modelFactory("Frame_RNN", "adtofAll", 0)`, `predict_on_batch`) ve `tf2onnx`'in aynı Keras
modelinden ürettiği ONNX'le farkı; giriş madmom'un özellikleri (`paket_sinyal.py`'nin `<parça>.madmom.npy`'si).

    TF_USE_LEGACY_KERAS=True PYTHONPATH=<ADTOF kodu> python paket_onnx.py <davul-modeli.onnx> <sinyal klasörü> <çıktı.json>
"""
import json
import os
import sys
from pathlib import Path

import numpy as np


def main(onnx_path: Path, signals: Path, out: Path):
    import onnxruntime as ort
    import tensorflow as tf
    import tf2onnx
    from adtof.model.model import Model

    model, _ = Model.modelFactory(modelName="Frame_RNN", scenario="adtofAll", fold=0)
    assert model.weightLoadedFlag, "ağırlık yüklenmedi"
    spec = (tf.TensorSpec((1, None, 84, 1), tf.float32, name="x"),)
    proto, _ = tf2onnx.convert.from_keras(model.model, input_signature=spec, opset=18)
    ours = ort.InferenceSession(str(onnx_path))
    theirs = ort.InferenceSession(proto.SerializeToString())
    rows = {}
    for npy in sorted(signals.glob("*.madmom.npy")):
        x = np.load(npy).astype(np.float32)
        keras = model.model.predict_on_batch(x.reshape(1, -1, 84, 1))[0]
        a = ours.run(None, {"spektrogram": x.reshape(1, 1, -1, 84)})[0][0]
        b = theirs.run(None, {theirs.get_inputs()[0].name: x.reshape(1, -1, 84, 1)})[0][0]
        rows[npy.name.removesuffix(".madmom.npy")] = {
            "kare": int(len(x)),
            "elle_keras": float(np.abs(a - keras).max()),
            "tf2onnx_keras": float(np.abs(b - keras).max()),
            "elle_tf2onnx": float(np.abs(a - b).max()),
        }
        print(npy.name, rows[npy.name.removesuffix(".madmom.npy")])
    summary = {k: max(r[k] for r in rows.values()) for k in ("elle_keras", "tf2onnx_keras", "elle_tf2onnx")}
    out.write_text(json.dumps({"en_buyuk": summary, "parcalar": rows}, indent=1, ensure_ascii=False))
    print("en büyük:", summary)


if __name__ == "__main__":
    if len(sys.argv) != 4:
        raise SystemExit(__doc__)
    args = [Path(a).resolve() for a in sys.argv[1:]]
    os.chdir(Path(__import__("adtof").__file__).parent)  # config.CHECKPOINT_DIR göreli: "models"
    main(*args)
