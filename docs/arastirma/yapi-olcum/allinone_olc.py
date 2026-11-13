"""Yapı karnesi: All-In-One'ı (allin1 1.1.0, resmî PyPI paketi) çalıştırır ve sonucu karne biçimine yazar.

- `allinone`: paketin varsayılanı `allin1.analyze(..., model="harmonix-all")` (8 katın birleşimi), her şarkıda.
- `allinone-katdisi` (yalnızca BHX): şarkının HarmonixSet çapraz doğrulamasında test katında olduğu tek model
  (`harmonix-fold<k>`). Kat, allin1'in eğitim kodundaki kural: sıralı 912 parça kimliğinde sıra mod 8
  (`training/data/datasets/harmonix/dataset.py`); kimlik listesi HarmonixSet `dataset/metadata.csv`'nin `File`
  sütunu (yazarların 912 dosyanın hepsine sahip olduğu varsayımdır).
Etiket eşlemesi SongFormer makalesinin kuralı: start/end → silence, break/solo → inst.
NATTEN 0.17.5'in yeni adları eski adlarla köprülenir (`natten_eski_ad.py`). Demucs (`htdemucs`) ağırlığı torch hub önbelleğinde önceden durur (`955717e8-8726e21a.th`).

Kullanım: python allinone_olc.py <SongFormBench.jsonl> <ses kökü> <sira.txt> <metadata.csv> <iş klasörü> <sonuç.jsonl>
"""

import csv
import json
import os
import sys
import time

import natten.functional

import natten_eski_ad

# allin1 1.1.0 NATTEN'in eski adlarını içe aktarır (≤ 0.15); 0.17.5'te aynı işlemler yeni adlarla durur.
# Köprü yalnızca ad ve argüman sırasıdır (`natten_eski_ad.py`; `natten_sina.py` tanıma göre sınar, fark 0).
for _name in ("natten1dqkrpb", "natten1dav", "natten2dqkrpb", "natten2dav"):
    setattr(natten.functional, _name, getattr(natten_eski_ad, _name))

import allin1  # noqa: E402

MAP = {"start": "silence", "end": "silence", "break": "inst", "solo": "inst"}


def to_msa(result):
    segments = result.segments
    msa = [[float(s.start), MAP.get(s.label, s.label)] for s in segments]
    msa.append([float(segments[-1].end), "end"])
    return msa


def main():
    bench, root, order_path, metadata, work, out_path = sys.argv[1:7]
    rows = {json.loads(l)["id"]: json.loads(l) for l in open(bench) if l.strip()}
    files = sorted(r["File"] for r in csv.DictReader(open(metadata)))
    fold = {name: i % 8 for i, name in enumerate(files)}
    order = [l.strip() for l in open(order_path) if l.strip()]
    done = set()
    if os.path.exists(out_path):
        done = {(json.loads(l)["parca"], json.loads(l)["yontem"]) for l in open(out_path) if l.strip()}
    with open(out_path, "a") as out:
        for song_id in order:
            r = rows[song_id]
            s = "BHX" if r["subset"] == "HarmonixSet" else "BC"
            runs = [("allinone", "harmonix-all")]
            if s == "BHX":
                runs.append(("allinone-katdisi", f"harmonix-fold{fold[song_id[4:]]}"))
            for method, model in runs:
                if (song_id, method) in done:
                    continue
                started = time.time()
                record = {"set": s, "parca": song_id, "yontem": method, "model": model}
                try:
                    result = allin1.analyze(
                        os.path.join(root, r["audio_path"]), model=model, device="cpu",
                        demix_dir=os.path.join(work, "demix"), spec_dir=os.path.join(work, "spec"),
                        keep_byproducts=True, multiprocess=False,
                    )
                    record["msa"] = to_msa(result)
                except Exception as e:  # resmî kod hata verirse şarkı kayda hatayla yazılır
                    record["hata"] = repr(e)
                record["analiz_sn"] = time.time() - started
                out.write(json.dumps(record, ensure_ascii=False) + "\n")
                out.flush()
                print(f"{song_id} {method} {record['analiz_sn']:.1f} sn", file=sys.stderr)


if __name__ == "__main__":
    main()
