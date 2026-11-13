"""Lyraska'nın "Davul paketi"ni hazırlar: ADTOF'un davul ağının iki ağırlık dosyasını ve lisansını sabit bir commit'ten
(github.com/MZehren/ADTOF) indirir (ya da verilen klasördeki dosyaları kullanır), özetlerini denetler ve
`onnx_cevir.py` ile `davul-modeli.onnx`'e çevirir. Bu betik programın parçası değildir (program internete bağlanmaz);
paketi hazırlamak için kullanıcının bilgisayarında bir kez çalıştırılır. Çıktı depoya, kurulum dosyasına, CI'ya ve
herkese açık sürüme girmez (CC BY-NC-SA 4.0).

Kullanım: python -I hazirla.py <çıktı klasörü> [ADTOF deposunun klasörü (indirmek yerine)]
Windows'ta kolayı: hazirla.ps1 (Python ortamını kurar, bunu çalıştırır).
"""
import hashlib
import sys
import urllib.request
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import onnx_cevir  # noqa: E402

# ADTOF deposunun sabit commit'i (13 Kasım 2026'daki master; ağırlıklar 079d8f1'den beri aynı).
COMMIT = "b3968fb332f69b65ee07c089fc62f436503755db"
BASE = f"https://raw.githubusercontent.com/MZehren/ADTOF/{COMMIT}/"
FILES = {
    "index": ("adtof/models/Frame_RNN_adtofAll_0.index", onnx_cevir.INDEX_SHA256, 8_569),
    "data": ("adtof/models/Frame_RNN_adtofAll_0.data-00000-of-00001", onnx_cevir.DATA_SHA256, 5_419_973),
    "license": ("LICENSE", "1349a4b6148492b44f629e64eed676612e234fe9a839e4f3b277c1482c8849f1", 20_849),
}


def fetch(key, local_dir):
    path, sha, size = FILES[key]
    if local_dir:
        data = (Path(local_dir) / path).read_bytes()
    else:
        print(f"İndiriliyor: {path} ({size / 1e6:.1f} MB, raw.githubusercontent.com)…")
        with urllib.request.urlopen(BASE + path, timeout=120) as r:
            data = r.read(size + 1)
    if len(data) != size or hashlib.sha256(data).hexdigest() != sha:
        raise SystemExit(f"{path} bilinen dosya değil (boyut ya da SHA-256 tutmadı)")
    return data


def main(out_dir, local_dir=None):
    out = Path(out_dir)
    out.mkdir(parents=True, exist_ok=True)
    onnx = onnx_cevir.convert(fetch("index", local_dir), fetch("data", local_dir))
    (out / "davul-modeli.onnx").write_bytes(onnx)
    # Lisans metni paketin yanında durur (atıf: CC BY-NC-SA 4.0 "Attribution").
    (out / "LICENSE-ADTOF.txt").write_bytes(fetch("license", local_dir))
    print(f"Davul paketi hazır: {out / 'davul-modeli.onnx'}")
    print("Lyraska → Ayarlar → Davul paketi → \"Davul paketini ekle…\" ile bu dosyayı seçin.")


if __name__ == "__main__":
    if len(sys.argv) not in (2, 3):
        raise SystemExit(__doc__)
    main(*sys.argv[1:])
