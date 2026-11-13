"""Yapı karnesi: SongFormer'ı resmî çıkarım koduyla (CPU'da) çalıştırır ve sonucu karne biçimine yazar.

Resmî kod: Hugging Face Space `ASLP-lab/SongFormer` (`src/SongFormer/infer/infer.py`; GitHub
`ASLP-lab/SongFormer`'ın aynısı). Tek değişiklik aygıt: `device = f"cuda:{rank}"` → `"cpu"` (kaynak
metninde değiştirilip çalıştırılır; başka hiçbir satır, eşik ya da son işlem değişmez; kural tabanlı son
işlem açık, varsayılan). Ağırlıklar: `ckpts/SongFormer.safetensors`, `ckpts/MusicFM/` (resmî
`utils/fetch_pretrained.py` adresleri, `ckpts/md5sum.txt` ile denetlenir), MuQ `OpenMuQ/MuQ-large-msd-iter`.

Şarkılar `sira.txt`'teki önceden yazılı sırayla işlenir; çıktı dosyasında olan şarkı atlanır. Her satır:
{"set", "parca", "yontem": "songformer", "msa": [[başlangıç, etiket], …, [son, "end"]], "analiz_sn"}.

Kullanım (SongFormer'ın `src/SongFormer` klasöründen, PYTHONPATH=../third_party:.):
  python songformer_olc.py <SongFormBench.jsonl> <ses kökü> <sira.txt> <sonuç.jsonl> <iş parçacığı>
"""

import json
import os
import queue
import sys
import tempfile
import threading
import time
from argparse import Namespace
from pathlib import Path


def load_official_inference():
    source = Path("infer/infer.py").read_text()
    old = 'device = f"cuda:{rank}"'
    assert source.count(old) == 1, "resmî infer.py beklenen biçimde değil"
    source = source.replace(old, 'device = "cpu"')
    namespace = {"__name__": "songformer_infer", "__file__": str(Path("infer/infer.py").resolve())}
    exec(compile(source, "infer/infer.py", "exec"), namespace)
    return namespace["inference"]


def main():
    bench, root, order_path, out_path, threads = sys.argv[1:6]
    import torch

    torch.set_num_threads(int(threads))
    rows = {}
    with open(bench) as f:
        for line in f:
            r = json.loads(line)
            rows[r["id"]] = r
    order = [l.strip() for l in open(order_path) if l.strip()]
    done = set()
    if os.path.exists(out_path):
        with open(out_path) as f:
            done = {json.loads(l)["parca"] for l in f if l.strip()}
    todo = [i for i in order if i not in done]
    print(f"{len(order)} şarkı, {len(done)} tanesi dosyada", file=sys.stderr)

    inference = load_official_inference()
    work = tempfile.mkdtemp(prefix="songformer-")
    args = Namespace(
        output_dir=work, win_size=420, hop_size=420, num_classes=128, model="SongFormer",
        checkpoint="SongFormer.safetensors", config_path="SongFormer.yaml", no_rule_post_processing=False,
    )
    q_in, q_out = queue.Queue(), queue.Queue()
    worker = threading.Thread(target=inference, args=(0, q_in, q_out, args), daemon=True)
    worker.start()
    with open(out_path, "a") as out:
        for song_id in todo:
            r = rows[song_id]
            audio = os.path.join(root, r["audio_path"])
            started = time.time()
            q_in.put(audio)
            q_out.get()
            seconds = time.time() - started
            result = Path(work) / f"{Path(audio).stem}.json"
            record = {"set": "BHX" if r["subset"] == "HarmonixSet" else "BC", "parca": song_id,
                      "yontem": "songformer", "analiz_sn": seconds}
            if result.exists():
                segments = json.loads(result.read_text())
                msa = [[s["start"], s["label"]] for s in segments]
                msa.append([segments[-1]["end"], "end"])
                record["msa"] = msa
            else:
                record["hata"] = "çıkarım sonucu yok (resmî kod hata verdi; günlüğe bakın)"
            out.write(json.dumps(record, ensure_ascii=False) + "\n")
            out.flush()
            print(f"{song_id} {seconds:.1f} sn", file=sys.stderr)
    q_in.put(None)


if __name__ == "__main__":
    main()
