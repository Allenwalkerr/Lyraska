"""madmom ton ağını (`key_cnn.pkl`) ONNX'e çevirir; tract (Rust) ile çalıştırmak için. Çıktı dosyası ağırlıkları
içerir (CC BY-NC-SA 4.0): **depoya ve kuruluma girmez**, yalnızca yerel paket olarak sahibinin bilgisayarında durur.

Giriş `spektrogram`: [1, 1, T, 105] float32 (madmom_cnn.spectrogram'ın çıktısı, T kare); çıkış `olasilik`: [1, 24].
Katmanlar madmom'daki sırayla: Pad (yalnız zaman ve frekans), Conv (madmom gerçek evrişim yapar → ONNX'in ilinti
çekirdeği ters çevrilir, kanal ekseni [çıkış, giriş]), BN (y = (x − m)·γ·inv_std + β → Mul + Add), Elu, MaxPool 2×2
(adım 2, taban), ReduceMean (T, F), Softmax.

Kullanım: python -I madmom_onnx.py <key_cnn.pkl> <çıktı.onnx> [deneme.npy]
  deneme.npy verilirse onnxruntime çıktısı numpy karşılığıyla karşılaştırılır.
"""
import sys
from pathlib import Path

import numpy as np
import onnx
from onnx import TensorProto, helper, numpy_helper

sys.path.insert(0, str(Path(__file__).resolve().parent))
import madmom_agirlik  # noqa: E402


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
            w = np.ascontiguousarray(layer.weights.transpose(1, 0, 2, 3)[:, :, ::-1, ::-1]).astype(np.float32)
            b = np.broadcast_to(np.asarray(layer.bias, dtype=np.float32), (w.shape[0],)).copy()
            inits += [numpy_helper.from_array(w, f"w{i}"), numpy_helper.from_array(b, f"b{i}")]
            nodes.append(helper.make_node("Conv", [cur, f"w{i}", f"b{i}"], [out], kernel_shape=list(w.shape[2:])))
        elif k == "BatchNormLayer":
            scale = (layer.gamma * layer.inv_std).astype(np.float32).reshape(1, -1, 1, 1)
            shift = (layer.beta - layer.mean * layer.gamma * layer.inv_std).astype(np.float32).reshape(1, -1, 1, 1)
            inits += [numpy_helper.from_array(scale, f"s{i}"), numpy_helper.from_array(shift, f"h{i}")]
            nodes += [helper.make_node("Mul", [cur, f"s{i}"], [f"{out}m"]),
                      helper.make_node("Add", [f"{out}m", f"h{i}"], [f"{out}a"]),
                      helper.make_node("Elu", [f"{out}a"], [out], alpha=1.0)]
        elif k == "MaxPoolLayer":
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


if __name__ == "__main__":
    layers = madmom_agirlik.load(sys.argv[1])
    model = build(layers)
    onnx.save(model, sys.argv[2])
    if len(sys.argv) > 3:
        import onnxruntime as ort

        import madmom_cnn
        spec = np.load(sys.argv[3])
        want = madmom_cnn.network(layers, spec)
        sess = ort.InferenceSession(sys.argv[2], providers=["CPUExecutionProvider"])
        got = sess.run(None, {"spektrogram": spec[None, None].astype(np.float32)})[0][0]
        print(f"onnxruntime – numpy en büyük fark {np.max(np.abs(got - want)):.2e}")
