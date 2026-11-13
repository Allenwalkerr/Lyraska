"""Ton paketi girişinin ölçümü (ön kayıt: PAKET-ON-KAYIT.md). Ses depoya girmez; betik yalnızca sayıları yazar.

Adımlar:
  python -I paket_karsilastir.py s16 <referans.jsonl> <ses kökü> <s16 klasörü>
      Her parçayı madmom'un yükleyicisinin çağrısıyla (`ffmpeg -f s16le -ac 1 -ar 44100`) <parça>.s16'ya çözer.
      Ses `<kök>/<tür>/<parça>.wav` (GTZAN) ya da `<kök>/<parça>.wav` (GiantSteps).
  python -I paket_karsilastir.py esitlik <referans.jsonl> <s16 klasörü> <rust f32 klasörü> <ag.jsonl>
          [--model key_cnn.pkl] [--kayit kayit.jsonl]
      1. ölçüm: Rust özellikleri (`ton_olcum ozellik`) ↔ numpy aktarımı (`madmom_cnn.spectrogram`), aynı int16.
      2. ölçüm: Rust özellikleri + tract (`ton_olcum ag`) ↔ referansın `olasilik` ve `tahmin`'i. `--model`
         verilirse numpy ağı da aynı int16'da çalıştırılır (girdi referanstan farklıysa "aynı girdi" karşılaştırması).
         `--kayit`: parça başına sonuç bu dosyaya eklenir (GiantSteps parça parça işlenir; özet `ozet` ile).
  python -I paket_karsilastir.py ozet <kayit.jsonl>
      `--kayit` dosyalarının toplu özeti (1. ve 2. ölçüm).
  python -I paket_karsilastir.py urun <referans.jsonl> <paket.jsonl>
      3. ölçüm: ürünün yolu (`ton_olcum paket`) ↔ referansın `tahmin`'i.
"""
import json
import subprocess
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import madmom_cnn  # noqa: E402

BANDS = 105


def read_jsonl(path):
    with open(path, encoding="utf-8") as f:
        return [json.loads(line) for line in f if line.strip()]


def audio_path(root, rec):
    if rec["set"] == "gtzan":
        return Path(root) / rec["tur"] / f"{rec['parca']}.wav"
    return Path(root) / f"{rec['parca']}.wav"


def key_of(rec):
    t = rec.get("tahmin")
    return None if t is None else (t["tonik"], t["minor"])


def to_s16(reference, root, out):
    out = Path(out)
    out.mkdir(parents=True, exist_ok=True)
    missing = 0
    for rec in read_jsonl(reference):
        target = out / f"{rec['parca']}.s16"
        src = audio_path(root, rec)
        if target.exists():
            continue
        if not src.exists():
            missing += 1
            continue
        raw = subprocess.run(["ffmpeg", "-v", "quiet", "-y", "-i", str(src), "-f", "s16le", "-ac", "1", "-ar",
                              "44100", "pipe:1"], check=True, stdout=subprocess.PIPE).stdout
        target.write_bytes(raw)
    print(f"eksik ses: {missing}")


def equality(reference, s16_dir, rust_dir, ag_path, model=None, record=None):
    refs = {r["parca"]: r for r in read_jsonl(reference)}
    ag = {r["parca"]: r for r in read_jsonl(ag_path)}
    layers = None
    if model:
        import madmom_agirlik
        layers = madmom_agirlik.load(model)
    worst, worst_track, frames_bad = 0.0, None, []
    same_ref, same_np, n = 0, 0, 0
    prob_diff_ref, prob_diff_np = 0.0, 0.0
    over, mismatches = [], []
    for name, ref in sorted(refs.items()):
        s16 = Path(s16_dir) / f"{name}.s16"
        rust = Path(rust_dir) / f"{name}.f32"
        if not s16.exists() or not rust.exists() or name not in ag:
            continue
        n += 1
        signal = np.frombuffer(s16.read_bytes(), dtype="<i2")
        want = madmom_cnn.spectrogram(signal)
        got = np.frombuffer(rust.read_bytes(), dtype="<f4").reshape(-1, BANDS)
        if got.shape != want.shape:
            frames_bad.append((name, got.shape, want.shape))
            continue
        diff = float(np.max(np.abs(got.astype(np.float64) - want.astype(np.float64))))
        if diff > worst:
            worst, worst_track = diff, name
        if diff > 1e-5:
            over.append((name, diff))
        probs = np.asarray(ag[name]["olasilik"], dtype=np.float64)
        rust_key = madmom_cnn.to_key(int(np.argmax(probs)))
        ref_key = key_of(ref)
        same_ref += rust_key == ref_key
        if "olasilik" in ref:
            prob_diff_ref = max(prob_diff_ref, float(np.max(np.abs(probs - np.asarray(ref["olasilik"])))))
        np_key = None
        if layers is not None:
            np_probs = madmom_cnn.network(layers, want)
            np_key = madmom_cnn.to_key(int(np.argmax(np_probs)))
            same_np += rust_key == np_key
            prob_diff_np = max(prob_diff_np, float(np.max(np.abs(probs - np_probs))))
        if record:
            with open(record, "a", encoding="utf-8") as f:
                f.write(json.dumps({"parca": name, "fark": diff, "rust": rust_key, "referans": ref_key,
                                    "numpy": np_key, "olasilik": [round(float(v), 7) for v in probs]}) + "\n")
        if rust_key != ref_key or (np_key is not None and rust_key != np_key):
            top = np.argsort(probs)[::-1][:2]
            mismatches.append({"parca": name, "rust": rust_key, "referans": ref_key, "numpy_ayni_girdi": np_key,
                               "rust_ilk_iki": [(madmom_cnn.to_key(int(i)), round(float(probs[i]), 4)) for i in top],
                               "referans_ilk_iki": ref.get("olasilik") and [
                                   (madmom_cnn.to_key(int(i)), ref["olasilik"][i])
                                   for i in np.argsort(ref["olasilik"])[::-1][:2]]})
    print(f"parça: {n}; kare sayısı tutmayan: {len(frames_bad)} {frames_bad[:5]}")
    print(f"1. özellik matrisi: en büyük mutlak fark {worst:.3e} ({worst_track}); 1e-5'i aşan parça: {len(over)}")
    print(f"2. ton referansla aynı: {same_ref}/{n} = %{100 * same_ref / max(n, 1):.2f}; "
          f"olasılık farkı (referans 6 basamak) en çok {prob_diff_ref:.2e}")
    if layers is not None:
        print(f"   ton numpy ağıyla (aynı int16) aynı: {same_np}/{n} = %{100 * same_np / max(n, 1):.2f}; "
              f"olasılık farkı en çok {prob_diff_np:.2e}")
    for m in mismatches:
        print("   uyuşmayan:", json.dumps(m, ensure_ascii=False))


def summary(record):
    rows = read_jsonl(record)
    n = len(rows)
    worst = max(rows, key=lambda r: r["fark"]) if rows else None
    over = [r["parca"] for r in rows if r["fark"] > 1e-5]
    same_ref = sum(1 for r in rows if tuple(r["rust"]) == tuple(r["referans"] or ()))
    with_np = [r for r in rows if r["numpy"] is not None]
    same_np = sum(1 for r in with_np if tuple(r["rust"]) == tuple(r["numpy"]))
    print(f"parça: {n}")
    if worst:
        print(f"1. özellik matrisi: en büyük mutlak fark {worst['fark']:.3e} ({worst['parca']}); "
              f"1e-5'i aşan: {len(over)} {over[:10]}")
    print(f"2. ton referansla aynı: {same_ref}/{n} = %{100 * same_ref / max(n, 1):.2f}")
    if with_np:
        print(f"   numpy ağıyla (aynı int16) aynı: {same_np}/{len(with_np)} = %{100 * same_np / len(with_np):.2f}")
    for r in rows:
        if tuple(r["rust"]) != tuple(r["referans"] or ()) or (r["numpy"] is not None
                                                              and tuple(r["rust"]) != tuple(r["numpy"])):
            print("   uyuşmayan:", r["parca"], "rust", r["rust"], "referans", r["referans"], "numpy", r["numpy"])


def product(reference, package):
    refs = {r["parca"]: r for r in read_jsonl(reference)}
    rows = read_jsonl(package)
    n = same = 0
    sources = {}
    mismatches = []
    for row in rows:
        ref = refs.get(row["parca"])
        if ref is None or "hata" in row:
            continue
        n += 1
        sources[row.get("kaynak")] = sources.get(row.get("kaynak"), 0) + 1
        if key_of(row) == key_of(ref):
            same += 1
        else:
            mismatches.append({"parca": row["parca"], "urun": key_of(row), "urun_guven": row.get("guven"),
                               "referans": key_of(ref), "referans_guven": ref.get("guven")})
    errors = sum(1 for r in rows if "hata" in r)
    print(f"3. ürünün yolu: {same}/{n} = %{100 * same / max(n, 1):.2f} aynı ton; hata: {errors}; kaynak: {sources}")
    for m in mismatches:
        print("   uyuşmayan:", json.dumps(m, ensure_ascii=False))


if __name__ == "__main__":
    cmd, args = sys.argv[1], sys.argv[2:]
    if cmd == "s16":
        to_s16(*args)
    elif cmd == "esitlik":
        options = {}
        for flag in ("--model", "--kayit"):
            if flag in args:
                i = args.index(flag)
                options[flag[2:]] = args[i + 1]
                args = args[:i] + args[i + 2:]
        equality(*args, model=options.get("model"), record=options.get("kayit"))
    elif cmd == "ozet":
        summary(*args)
    elif cmd == "urun":
        product(*args)
    else:
        raise SystemExit(__doc__)
