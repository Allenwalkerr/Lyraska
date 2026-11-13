"""ADTOF'un davul ağını (`Frame_RNN_adtofAll_0`; Zehren, Alunno, Bientinesi, "High-Quality and Reproducible Automatic
Drum Transcription from Crowdsourced Data", Signals 4(4), 2023) Lyraska'nın "Davul paketi" dosyasına
(`davul-modeli.onnx`) çevirir. Ağırlıkların ve ADTOF kodunun lisansı CC BY-NC-SA 4.0 (ticari olmayan): çıktı **depoya,
kurulum dosyasına, CI'ya ve herkese açık sürüme girmez**, yalnızca kullanıcının bilgisayarında durur (CLAUDE.md "Yerel
model paketleri"). Lyraska dosyayı Ayarlar → Davul paketi'nden kurar (`src/analysis/drum_package.rs`).

Kullanım: python -I onnx_cevir.py <Frame_RNN_adtofAll_0.index> <Frame_RNN_adtofAll_0.data-00000-of-00001> <çıktı.onnx>
Girişlerin ve çıkışın SHA-256'sı denetlenir (ADTOF'un iki dosyası `INDEX_SHA256`, `DATA_SHA256`; Lyraska'nın beklediği
`ONNX_SHA256` = `drum_net::MODEL_SHA256`).

1. **Ağırlıkları okumak** (TensorFlow'u kurmadan): Keras'ın `save_weights` dosyası bir TensorFlow "tensor bundle"ıdır.
   `.index` sıkıştırmasız bir LevelDB tablosudur (anahtar: değişkenin adı, değer: `BundleEntryProto`: tür, şekil, veri
   dosyasındaki yer ve boy); `.data` değişkenlerin ham baytları (küçük endian float32). Burada yalnızca bu iki biçim
   okunur: tablo bloklarında anahtar öneki, protobuf'ta varint ve sabit alanlar. Sıkıştırılmış blok, bilinmeyen tür ya
   da beklenmeyen ad/şekil reddedilir.
2. **Ağ** (ADTOF `adtof/model/model.py` `_getCRNNFunctional`, `hyperparameters.py` "Frame_RNN": `conv_Filter=[32, 64]`,
   `GRU_units=[60, 60, 60]`, `samePadding=True`, `context=9` → bağlam eklenmez, 5 çıkış): iki evrişim bloğu
   [Conv 3×3 "same" + ReLU, BatchNorm (ε = 0,001), Conv 3×3 + ReLU, BatchNorm, MaxPool 1×3 (adım 1×3, "same"), Dropout
   (çıkarımda yok)], zaman başına düzleştirme (10 bant × 64 kanal = 640), üç çift yönlü GRU (60 birim; Keras
   `reset_after=True` = ONNX `linear_before_reset=1`, kapı sırası z, r, h ikisinde de aynı; çıkışlar ileri + geri
   yan yana), Dense 5 + sigmoid. Ağırlıklar değiştirilmeden kopyalanır (katlama yok: BatchNorm ONNX'in kendi düğümü);
   böylece çıktı her makinede bayt bayt aynıdır.
   Giriş `spektrogram` [1, 1, T, 84] float32 (`src/analysis/drum_features.rs`), çıkış `etkinlik` [1, T, 5]
   (ADTOF `LABELS_5` sırası: 35 bas davul, 38 trampet, 47 tom, 42 hi-hat, 49 zil). `T` sembolik: Lyraska ağı sabit
   uzunluklu pencerelerle çalıştırır (tract GRU'da sabit dizi uzunluğu ister).

Bu dosyanın TensorFlow'daki resmî ADTOF'la karşılaştırması: `docs/arastirma/davul-olcum/PAKET-SONUC.md`.
"""
import hashlib
import struct
import sys

import numpy as np
import onnx
from onnx import TensorProto, helper, numpy_helper

# ADTOF deposu (github.com/MZehren/ADTOF), commit b3968fb332f69b65ee07c089fc62f436503755db (ağırlıklar 079d8f1,
# "Update to version 2", 9 Kasım 2023'ten beri aynı).
INDEX_SHA256 = "3fe35e421c448c395984168cd3aa1f979def902df784b6766291e55bb9aa069f"
DATA_SHA256 = "ff611129cb4a4d30722a54251e893341a58a016a40c419ab1e3786fc77a04779"
ONNX_SHA256 = "6aa77154c3432721d07345082604daee31425245a85cfac1ba593158ba82cc87"

N_BANDS = 84
N_CLASSES = 5
GRU_UNITS = 60
BN_EPSILON = 0.001  # Keras BatchNormalization varsayılanı
TABLE_MAGIC = 0xDB4775248B80FB57
DT_FLOAT = 1


def _varint(buf, i):
    value = shift = 0
    while True:
        if i >= len(buf) or shift > 63:
            raise ValueError("bozuk varint")
        byte = buf[i]
        i += 1
        value |= (byte & 0x7F) << shift
        shift += 7
        if byte < 0x80:
            return value, i


def _fields(buf):
    """Protobuf iletisinin alanları: (numara, tür, değer) — yalnızca varint (0), 64 bit (1), uzunluklu (2), 32 bit (5)."""
    i = 0
    while i < len(buf):
        key, i = _varint(buf, i)
        number, wire = key >> 3, key & 7
        if wire == 0:
            value, i = _varint(buf, i)
        elif wire == 1:
            value, i = buf[i:i + 8], i + 8
        elif wire == 2:
            n, i = _varint(buf, i)
            value, i = buf[i:i + n], i + n
        elif wire == 5:
            value, i = buf[i:i + 4], i + 4
        else:
            raise ValueError(f"desteklenmeyen protobuf türü {wire}")
        if i > len(buf):
            raise ValueError("bozuk protobuf")
        yield number, wire, value


def _block(data, offset, size):
    """LevelDB tablo bloğunun girdileri (anahtar, değer). Sıkıştırılmış blok reddedilir."""
    if offset + size + 5 > len(data) or data[offset + size] != 0:
        raise ValueError("tablo bloğu sıkıştırılmış ya da sınır dışı")
    block = data[offset:offset + size]
    restarts = struct.unpack_from("<I", block, len(block) - 4)[0]
    end = len(block) - 4 - 4 * restarts
    i, key = 0, b""
    while i < end:
        shared, i = _varint(block, i)
        unshared, i = _varint(block, i)
        length, i = _varint(block, i)
        key = key[:shared] + block[i:i + unshared]
        i += unshared
        yield key, block[i:i + length]
        i += length


def read_bundle(index, data):
    """Tensor bundle'ın float32 değişkenleri: ad → numpy dizisi."""
    if len(index) < 48 or struct.unpack_from("<Q", index, len(index) - 8)[0] != TABLE_MAGIC:
        raise ValueError("ağırlık dizini LevelDB tablosu değil")
    footer = index[-48:]
    _, i = _varint(footer, 0)
    _, i = _varint(footer, i)
    index_offset, i = _varint(footer, i)
    index_size, _ = _varint(footer, i)
    tensors = {}
    for _, handle in _block(index, index_offset, index_size):
        offset, j = _varint(handle, 0)
        size, _ = _varint(handle, j)
        for name, entry in _block(index, offset, size):
            if name == b"":
                continue  # BundleHeaderProto
            dtype, shape, start, length = 0, [], 0, 0
            for number, _, value in _fields(entry):
                if number == 1:
                    dtype = value
                elif number == 2:
                    for n2, _, dim in _fields(value):
                        if n2 == 2:
                            shape.append(next(v for k, _, v in _fields(dim) if k == 1))
                elif number == 3 and value != 0:
                    raise ValueError("birden çok veri parçası desteklenmiyor")
                elif number == 4:
                    start = value
                elif number == 5:
                    length = value
                elif number == 7:
                    raise ValueError("dilimli değişken desteklenmiyor")
            if dtype != DT_FLOAT:
                continue  # dize (nesne grafiği) ve sayaçlar: ağ kullanmaz
            count = int(np.prod(shape)) if shape else 1
            if length != 4 * count or start + length > len(data):
                raise ValueError(f"{name!r}: boy tutmuyor")
            tensors[name.decode()] = np.frombuffer(data, dtype="<f4", count=count, offset=start).reshape(shape)
    return tensors


def _get(tensors, name, shape):
    key = name + "/.ATTRIBUTES/VARIABLE_VALUE"
    if key not in tensors or tuple(tensors[key].shape) != tuple(shape):
        raise ValueError(f"ağırlık eksik ya da şekli farklı: {name} {shape}")
    return np.ascontiguousarray(tensors[key], dtype=np.float32)


def build(tensors):
    nodes, inits = [], []

    def const(name, array):
        inits.append(numpy_helper.from_array(np.ascontiguousarray(array), name))
        return name

    cur = "spektrogram"
    channels = 1
    bands = N_BANDS
    layer = 0  # Keras'ın `layer_with_weights-0/layer_with_weights-k` sırası (evrişim ağının içi)
    for block, filters in enumerate((32, 64)):
        for half in range(2):
            p = f"layer_with_weights-0/layer_with_weights-{layer}"
            kernel = _get(tensors, f"{p}/kernel", (3, 3, channels, filters))
            bias = _get(tensors, f"{p}/bias", (filters,))
            q = f"layer_with_weights-0/layer_with_weights-{layer + 1}"
            gamma = _get(tensors, f"{q}/gamma", (filters,))
            beta = _get(tensors, f"{q}/beta", (filters,))
            mean = _get(tensors, f"{q}/moving_mean", (filters,))
            var = _get(tensors, f"{q}/moving_variance", (filters,))
            layer += 2
            n = f"b{block}c{half}"
            # Keras çekirdeği [kh, kw, giriş, çıkış] → ONNX [çıkış, giriş, kh, kw]; ikisi de ilinti (çevirme yok).
            w = const(f"{n}_w", kernel.transpose(3, 2, 0, 1))
            b = const(f"{n}_b", bias)
            nodes.append(helper.make_node("Conv", [cur, w, b], [f"{n}_conv"], kernel_shape=[3, 3], pads=[1, 1, 1, 1]))
            nodes.append(helper.make_node("Relu", [f"{n}_conv"], [f"{n}_relu"]))
            bn = [const(f"{n}_{k}", v) for k, v in (("gamma", gamma), ("beta", beta), ("mean", mean), ("var", var))]
            nodes.append(helper.make_node("BatchNormalization", [f"{n}_relu", *bn], [f"{n}_bn"], epsilon=BN_EPSILON))
            cur = f"{n}_bn"
            channels = filters
        # MaxPool 1×3, adım 1×3, TensorFlow "same": eksik kenar iki yana (önce taban) bölünür, dolgu sayılmaz.
        out = -(-bands // 3)
        pad = max((out - 1) * 3 + 3 - bands, 0)
        nodes.append(helper.make_node("MaxPool", [cur], [f"b{block}_pool"], kernel_shape=[1, 3], strides=[1, 3],
                                      pads=[0, pad // 2, 0, pad - pad // 2]))
        cur = f"b{block}_pool"
        bands = out
    assert bands == 10 and channels == 64
    # [1, 64, T, 10] → [1, T, 10, 64] → [1, T, 640] (Keras NHWC düzleştirmesi) → [T, 1, 640] (GRU dizisi önce).
    nodes.append(helper.make_node("Transpose", [cur], ["cnn_nhwc"], perm=[0, 2, 3, 1]))
    nodes.append(helper.make_node("Reshape", ["cnn_nhwc", const("cnn_shape", np.array([1, -1, 640], np.int64))],
                                  ["cnn_flat"]))
    nodes.append(helper.make_node("Transpose", ["cnn_flat"], ["gru_in0"], perm=[1, 0, 2]))
    cur, width = "gru_in0", 640
    for g in range(3):
        p = f"layer_with_weights-{g + 1}"
        ws, rs, bs = [], [], []
        for direction in ("forward_layer", "backward_layer"):
            kernel = _get(tensors, f"{p}/{direction}/cell/kernel", (width, 3 * GRU_UNITS))
            recurrent = _get(tensors, f"{p}/{direction}/cell/recurrent_kernel", (GRU_UNITS, 3 * GRU_UNITS))
            bias = _get(tensors, f"{p}/{direction}/cell/bias", (2, 3 * GRU_UNITS))
            ws.append(kernel.T)
            rs.append(recurrent.T)
            bs.append(np.concatenate([bias[0], bias[1]]))
        w = const(f"gru{g}_w", np.stack(ws))
        r = const(f"gru{g}_r", np.stack(rs))
        b = const(f"gru{g}_b", np.stack(bs))
        nodes.append(helper.make_node("GRU", [cur, w, r, b], [f"gru{g}_y"], hidden_size=GRU_UNITS,
                                      direction="bidirectional", linear_before_reset=1))
        # Y [T, 2, 1, 60] → [T, 1, 2, 60] → [T, 1, 120] (ileri, sonra geri).
        nodes.append(helper.make_node("Transpose", [f"gru{g}_y"], [f"gru{g}_t"], perm=[0, 2, 1, 3]))
        nodes.append(helper.make_node("Reshape", [f"gru{g}_t", const(f"gru{g}_shape", np.array([0, 0, -1], np.int64))],
                                      [f"gru{g}_out"]))
        cur, width = f"gru{g}_out", 2 * GRU_UNITS
    kernel = _get(tensors, "layer_with_weights-4/kernel", (2 * GRU_UNITS, N_CLASSES))
    bias = _get(tensors, "layer_with_weights-4/bias", (N_CLASSES,))
    nodes.append(helper.make_node("MatMul", [cur, const("dense_w", kernel)], ["dense_mm"]))
    nodes.append(helper.make_node("Add", ["dense_mm", const("dense_b", bias)], ["dense_add"]))
    nodes.append(helper.make_node("Sigmoid", ["dense_add"], ["dense_sig"]))
    nodes.append(helper.make_node("Transpose", ["dense_sig"], ["etkinlik"], perm=[1, 0, 2]))
    graph = helper.make_graph(
        nodes, "lyraska_davul_adtof",
        [helper.make_tensor_value_info("spektrogram", TensorProto.FLOAT, [1, 1, "T", N_BANDS])],
        [helper.make_tensor_value_info("etkinlik", TensorProto.FLOAT, [1, "T", N_CLASSES])], inits)
    model = helper.make_model(graph, opset_imports=[helper.make_opsetid("", 18)], producer_name="lyraska")
    model.ir_version = 8
    onnx.checker.check_model(model)
    return model


def convert(index_bytes, data_bytes, check=True):
    """ADTOF'un iki ağırlık dosyasının baytlarından ONNX dosyasının baytları (üç özet de denetlenir)."""
    if hashlib.sha256(index_bytes).hexdigest() != INDEX_SHA256:
        raise SystemExit("Frame_RNN_adtofAll_0.index ADTOF'un dosyası değil (SHA-256 tutmadı)")
    if hashlib.sha256(data_bytes).hexdigest() != DATA_SHA256:
        raise SystemExit("Frame_RNN_adtofAll_0.data-00000-of-00001 ADTOF'un dosyası değil (SHA-256 tutmadı)")
    data = build(read_bundle(index_bytes, data_bytes)).SerializeToString()
    if check and hashlib.sha256(data).hexdigest() != ONNX_SHA256:
        raise SystemExit("çıkan dosya Lyraska'nın beklediği davul paketi değil (SHA-256 tutmadı)")
    return data


if __name__ == "__main__":
    if len(sys.argv) != 4:
        raise SystemExit(__doc__)
    with open(sys.argv[1], "rb") as f:
        index = f.read()
    with open(sys.argv[2], "rb") as f:
        weights = f.read()
    out = convert(index, weights)
    with open(sys.argv[3], "wb") as f:
        f.write(out)
    print(f"Davul paketi hazır: {sys.argv[3]} ({len(out)} bayt, SHA-256 {ONNX_SHA256})")
