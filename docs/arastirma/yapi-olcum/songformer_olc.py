"""Yapı karnesi: SongFormer'ı resmî çıkarım koduyla (CPU'da) çalıştırır ve sonucu karne biçimine yazar.

Resmî kod: Hugging Face Space `ASLP-lab/SongFormer` (`src/SongFormer/infer/infer.py`; GitHub
`ASLP-lab/SongFormer`'ın aynısı). Tek değişiklik aygıt: `device = f"cuda:{rank}"` → `"cpu"` (kaynak
metninde değiştirilip çalıştırılır; başka hiçbir satır, eşik ya da son işlem değişmez; kural tabanlı son
işlem açık, varsayılan). Ağırlıklar: `ckpts/SongFormer.safetensors`, `ckpts/MusicFM/` (resmî
`utils/fetch_pretrained.py` adresleri, `ckpts/md5sum.txt` ile denetlenir), MuQ `OpenMuQ/MuQ-large-msd-iter`.

**Bellek (sayısal eşdeğer değiştirme):** MuQ ve MusicFM `transformers`'ın `Wav2Vec2ConformerSelfAttention`'ını
kullanır; bu katman T × T puan ve olasılık matrislerini aynı anda tutar (287 sn'lik şarkıda katman başına ~6,6 GB; 15 GB
makinede süreç kapanır). `--bellek-dostu` ile aynı hesap (`softmax(QKᵀ/√d)V`, döner konum gömmesi aynen) PyTorch'un
`scaled_dot_product_attention`'ıyla yapılır; ağırlık, girdi ve son işlem değişmez. Eşdeğerlik ölçümle gösterilir:
değiştirmesiz çalışmanın bitirdiği şarkılarda çıktı (`msa`) aynı olmalı (`SONUC.md`).

Süreç bir şarkıda kapanırsa yeniden başlatmada nedenine göre davranılır (`<sonuç>.suruyor` işareti;
`songformer_calistir.py` önceki çıkış kodunu `SONGFORMER_ONCEKI_CIKIS` ile verir; `crash_decision`):
bellek yetmediyse (SIGKILL / Windows STATUS_NO_MEMORY) ya da başka bir çıkış koduyla kapandıysa şarkı kayda nedeniyle
"hata" olarak yazılır; neden bilinmiyorsa (makine yeniden açıldı, elle yeniden başlatma) şarkı baştan denenir, aynı
şarkı ikinci kez bilinmeyen nedenle kapanırsa durulur. `--logit <klasör>`: son işlemden önceki işlev ve sınır
logitleri şarkı başına `<ad>.npz` olarak yazılır (eşdeğerlik denetimi için; hesap değişmez).

Şarkılar `sira.txt`'teki önceden yazılı sırayla işlenir; çıktı dosyasında olan şarkı atlanır. Her satır:
{"set", "parca", "yontem": "songformer", "msa": [[başlangıç, etiket], …, [son, "end"]], "analiz_sn"}.

Kullanım (SongFormer'ın `src/SongFormer` klasöründen, PYTHONPATH=../third_party:.):
  python songformer_olc.py <SongFormBench.jsonl> <ses kökü> <sira.txt> <sonuç.jsonl> <iş parçacığı> [--bellek-dostu] [--gpu]
      [--logit <klasör>]
(`--gpu`: resmî kodun kendi aygıtı, CUDA; sahibinin bilgisayarında. Bulut ölçümü `--bellek-dostu` ile CPU'daydı.)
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


# Bellekten öldürülme çıkış kodları: Linux SIGKILL (çekirdeğin OOM öldürmesi; Python -9, kabuk 137) ve Windows
# STATUS_NO_MEMORY (0xC0000017).
MEMORY_EXITS = {-9, 137, 0xC0000017, 0xC0000017 - (1 << 32)}


def crash_decision(previous_exit):
    """Yarıda kalan şarkı için (kayda hata yazılsın mı, neden). Çıkış kodu bilinmiyorsa şarkı yeniden denenir."""
    if previous_exit is None:
        return False, None
    if previous_exit in MEMORY_EXITS:
        return True, f"süreç bu şarkıda kapandı: bellek yetmedi (çıkış {previous_exit}; büyük olasılıkla OOM öldürmesi)"
    return True, f"süreç bu şarkıda başka bir nedenle kapandı (çıkış {previous_exit})"


def load_official_inference(device="cpu", logit_dir=None):
    source = Path("infer/infer.py").read_text()
    old = 'device = f"cuda:{rank}"'
    assert source.count(old) == 1, "resmî infer.py beklenen biçimde değil"
    source = source.replace(old, f'device = "{device}"')
    if logit_dir is not None:
        anchor = "msa_infer_output = postprocess_functional_structure(logits, hp)"
        lines = [l for l in source.splitlines() if l.strip() == anchor]
        assert len(lines) == 1, "resmî infer.py beklenen biçimde değil (son işlem satırı)"
        indent = lines[0][: len(lines[0]) - len(lines[0].lstrip())]
        save = (
            f"{indent}np.savez(os.path.join({logit_dir!r}, Path(item).stem + '.npz'), "
            "function_logits=logits['function_logits'].numpy(), boundary_logits=logits['boundary_logits'].numpy())\n"
        )
        source = source.replace(lines[0] + "\n", save + lines[0] + "\n", 1)
    namespace = {"__name__": "songformer_infer", "__file__": str(Path("infer/infer.py").resolve())}
    exec(compile(source, "infer/infer.py", "exec"), namespace)
    return namespace["inference"]


def memory_friendly_attention():
    """`Wav2Vec2ConformerSelfAttention.forward`'ın SDPA'lı eşdeğeri (göreli konum gömmesi yoksa)."""
    import torch
    import torch.nn.functional as F
    from transformers.models.wav2vec2_conformer import modeling_wav2vec2_conformer as m

    original = m.Wav2Vec2ConformerSelfAttention.forward

    def forward(self, hidden_states, attention_mask=None, relative_position_embeddings=None, output_attentions=False):
        if self.position_embeddings_type == "relative" or output_attentions or self.training:
            return original(self, hidden_states, attention_mask, relative_position_embeddings, output_attentions)
        batch_size, _, _ = hidden_states.size()
        query_key_states, value_states = hidden_states, hidden_states
        if self.position_embeddings_type == "rotary":
            query_key_states = self._apply_rotary_embedding(query_key_states, relative_position_embeddings)
        shape = (batch_size, -1, self.num_heads, self.head_size)
        query = self.linear_q(query_key_states).view(shape).transpose(1, 2)
        key = self.linear_k(query_key_states).view(shape).transpose(1, 2)
        value = self.linear_v(value_states).view(shape).transpose(1, 2)
        out = F.scaled_dot_product_attention(query, key, value, attn_mask=attention_mask)
        out = out.transpose(1, 2).reshape(batch_size, -1, self.num_heads * self.head_size)
        return self.linear_out(out), None

    m.Wav2Vec2ConformerSelfAttention.forward = forward


def main():
    friendly = "--bellek-dostu" in sys.argv
    device = "cuda" if "--gpu" in sys.argv else "cpu"
    logit_dir = None
    if "--logit" in sys.argv:
        i = sys.argv.index("--logit")
        logit_dir = os.path.abspath(sys.argv[i + 1])
        os.makedirs(logit_dir, exist_ok=True)
        del sys.argv[i : i + 2]
    sys.argv = [a for a in sys.argv if a not in ("--bellek-dostu", "--gpu")]
    bench, root, order_path, out_path, threads = sys.argv[1:6]
    import torch

    if friendly:
        memory_friendly_attention()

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
    marker = Path(out_path + ".suruyor")
    retry = {}
    if marker.exists():
        parts = marker.read_text().split()
        crashed, attempt = (parts[0], int(parts[1]) if len(parts) > 1 else 1) if parts else (None, 0)
        if crashed and crashed not in done:
            env = os.environ.get("SONGFORMER_ONCEKI_CIKIS")
            write, reason = crash_decision(int(env) if env not in (None, "") else None)
            if write:
                r = rows[crashed]
                record = {"set": "BHX" if r["subset"] == "HarmonixSet" else "BC", "parca": crashed,
                          "yontem": "songformer", "hata": reason}
                with open(out_path, "a") as out:
                    out.write(json.dumps(record, ensure_ascii=False) + "\n")
                done.add(crashed)
            elif attempt >= 2:
                sys.exit(f"{crashed} ikinci kez bilinmeyen nedenle kapandı: dur ve bildir")
            else:
                retry[crashed] = attempt
        marker.unlink()
    todo = [i for i in order if i not in done]
    print(f"{len(order)} şarkı, {len(done)} tanesi dosyada", file=sys.stderr)

    inference = load_official_inference(device, logit_dir)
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
            marker.write_text(f"{song_id} {retry.get(song_id, 0) + 1}")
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
    if marker.exists():
        marker.unlink()


if __name__ == "__main__":
    main()
