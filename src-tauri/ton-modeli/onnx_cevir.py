"""madmom 0.16.1'in ton ağını (`madmom/models/key/2018/key_cnn.pkl`; Korzeniowski ve Widmer, ISMIR 2018) Lyraska'nın
"Ton paketi" dosyasına (`ton-modeli.onnx`) çevirir. Ağırlıkların lisansı CC BY-NC-SA 4.0 (ticari olmayan): çıktı
**depoya, kurulum dosyasına ve herkese açık sürüme girmez**, yalnızca kullanıcının bilgisayarında durur (CLAUDE.md
"Yerel model paketleri"). Lyraska dosyayı Ayarlar → Ton paketi'nden kurar (`src/analysis/key_package.rs`).

Kullanım: python -I onnx_cevir.py <key_cnn.pkl> <çıktı.onnx>
Giriş ve çıkışın SHA-256'sı denetlenir (madmom'un dosyası `PKL_SHA256`, Lyraska'nın beklediği `ONNX_SHA256`
= `key_net::MODEL_SHA256`); onnx 1.18 ve 1.23'te bayt bayt aynı çıktı.

1. **Pickle'ı açmak** (madmom'u kurmadan, kodunu çalıştırmadan): olağan `pickle.load` içindeki sınıfları içe
   aktarıp çalıştırır. Burada kısıtlı okuyucu var: yalnızca numpy dizisi kurucuları gerçek; madmom sınıfları
   durumunu saklayan boş kaba, etkinleştirme işlevleri adlarına dönüşür; başka her ad reddedilir.
2. **Ağ** (madmom/ml/nn/layers.py sırasıyla): Pad (zaman ve frekans), Conv (madmom gerçek evrişim yapar → ONNX'in
   ilinti çekirdeği ters çevrilir, kanal ekseni [çıkış, giriş]), BN (y = (x − m)·γ·inv_std + β → Mul + Add), Elu,
   MaxPool 2×2 (adım 2, taban), ReduceMean (zaman, frekans), Softmax.
   Giriş `spektrogram` [1, 1, T, 105] float32 (`src/analysis/key_features.rs`), çıkış `olasilik` [1, 24]
   (madmom sınıf sırası: 0 = La majör … 11 = La♭ majör, 12 = la minör … 23 = sol♯ minör).

Bu dosyanın numpy karşılığı ve madmom'un resmî test çıktısıyla karşılaştırması:
`docs/arastirma/ton-olcum/v2/` (madmom_cnn.py, madmom_agirlik.py, madmom_onnx.py).
"""
import hashlib
import pickle
import sys

import numpy as np
import onnx
from onnx import TensorProto, helper, numpy_helper

PKL_SHA256 = "c58ba553be1048877662a663a2670c0051b3c2c66d109b6042ba722ed0bfc7a6"
ONNX_SHA256 = "6fa7309501a89f0020bdcd4ed77c34135d0c3f5bbb4fd328f58651c2a43b6bde"

MADMOM_CLASSES = {
    ("madmom.ml.nn", "NeuralNetwork"),
    ("madmom.ml.nn.layers", "PadLayer"),
    ("madmom.ml.nn.layers", "ConvolutionalLayer"),
    ("madmom.ml.nn.layers", "BatchNormLayer"),
    ("madmom.ml.nn.layers", "MaxPoolLayer"),
    ("madmom.ml.nn.layers", "AverageLayer"),
}
ACTIVATIONS = {("madmom.ml.nn.activations", "linear"), ("madmom.ml.nn.activations", "elu")}


def _reconstruct():
    # numpy 2'de `numpy.core` `numpy._core`'un eski adıdır; pickle eski adı yazar.
    core = getattr(np, "_core", None) or np.core
    return core.multiarray._reconstruct


NUMPY = {
    ("numpy.core.multiarray", "_reconstruct"): _reconstruct(),
    ("numpy", "ndarray"): np.ndarray,
    ("numpy", "dtype"): np.dtype,
}


class Stub:
    """madmom nesnesinin yerine: yalnız durumunu tutar."""

    kind = "?"

    def __setstate__(self, state):
        self.__dict__.update(state)


class Activation(str):
    pass


class SafeUnpickler(pickle.Unpickler):
    def find_class(self, module, name):
        if (module, name) in NUMPY:
            return NUMPY[(module, name)]
        if (module, name) in MADMOM_CLASSES:
            return type(name, (Stub,), {"kind": name})
        if (module, name) in ACTIVATIONS:
            return Activation(name)
        raise pickle.UnpicklingError(f"izin verilmeyen ad: {module}.{name}")


def load_layers(data):
    return SafeUnpickler(__import__("io").BytesIO(data), encoding="latin1").load().layers


def build(layers):
    nodes, inits = [], []
    cur = "spektrogram"
    for i, layer in enumerate(layers):
        out = f"t{i}"
        k = layer.kind
        if k == "PadLayer":
            w = int(layer.width)
            pads = np.array([0, 0, w, w, 0, 0, w, w], dtype=np.int64)
            inits.append(numpy_helper.from_array(pads, f"pad{i}"))
            inits.append(numpy_helper.from_array(np.array(layer.value, dtype=np.float32), f"padv{i}"))
            nodes.append(helper.make_node("Pad", [cur, f"pad{i}", f"padv{i}"], [out], mode="constant"))
        elif k == "ConvolutionalLayer":
            assert layer.activation_fn == "linear" and layer.pad == "valid" and layer.stride == 1
            w = np.ascontiguousarray(layer.weights.transpose(1, 0, 2, 3)[:, :, ::-1, ::-1]).astype(np.float32)
            b = np.broadcast_to(np.asarray(layer.bias, dtype=np.float32), (w.shape[0],)).copy()
            inits += [numpy_helper.from_array(w, f"w{i}"), numpy_helper.from_array(b, f"b{i}")]
            nodes.append(helper.make_node("Conv", [cur, f"w{i}", f"b{i}"], [out], kernel_shape=list(w.shape[2:])))
        elif k == "BatchNormLayer":
            assert layer.activation_fn == "elu"
            scale = (layer.gamma * layer.inv_std).astype(np.float32).reshape(1, -1, 1, 1)
            shift = (layer.beta - layer.mean * layer.gamma * layer.inv_std).astype(np.float32).reshape(1, -1, 1, 1)
            inits += [numpy_helper.from_array(scale, f"s{i}"), numpy_helper.from_array(shift, f"h{i}")]
            nodes += [helper.make_node("Mul", [cur, f"s{i}"], [f"{out}m"]),
                      helper.make_node("Add", [f"{out}m", f"h{i}"], [f"{out}a"]),
                      helper.make_node("Elu", [f"{out}a"], [out], alpha=1.0)]
        elif k == "MaxPoolLayer":
            assert tuple(layer.size) == (2, 2) and tuple(layer.stride) == (2, 2)
            nodes.append(helper.make_node("MaxPool", [cur], [out], kernel_shape=[2, 2], strides=[2, 2]))
        elif k == "AverageLayer":
            inits.append(numpy_helper.from_array(np.array([2, 3], dtype=np.int64), f"ax{i}"))
            nodes.append(helper.make_node("ReduceMean", [cur, f"ax{i}"], [out], keepdims=0))
        else:
            raise ValueError(k)
        cur = out
    nodes.append(helper.make_node("Softmax", [cur], ["olasilik"], axis=1))
    graph = helper.make_graph(
        nodes, "lyraska_ton_madmom",
        [helper.make_tensor_value_info("spektrogram", TensorProto.FLOAT, [1, 1, "T", 105])],
        [helper.make_tensor_value_info("olasilik", TensorProto.FLOAT, [1, 24])], inits)
    model = helper.make_model(graph, opset_imports=[helper.make_opsetid("", 18)], producer_name="lyraska")
    model.ir_version = 8
    onnx.checker.check_model(model)
    return model


def convert(pkl_bytes):
    """madmom'un pickle'ının baytlarından ONNX dosyasının baytları (iki özet de denetlenir)."""
    if hashlib.sha256(pkl_bytes).hexdigest() != PKL_SHA256:
        raise SystemExit("key_cnn.pkl madmom 0.16.1'in dosyası değil (SHA-256 tutmadı)")
    data = build(load_layers(pkl_bytes)).SerializeToString()
    if hashlib.sha256(data).hexdigest() != ONNX_SHA256:
        raise SystemExit("çıkan dosya Lyraska'nın beklediği ton paketi değil (SHA-256 tutmadı)")
    return data


if __name__ == "__main__":
    with open(sys.argv[1], "rb") as f:
        out = convert(f.read())
    with open(sys.argv[2], "wb") as f:
        f.write(out)
    print(f"Ton paketi hazır: {sys.argv[2]} ({len(out)} bayt, SHA-256 {ONNX_SHA256})")
