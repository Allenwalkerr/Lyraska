"""Bir karışımı tek modelle dört köke ayırır; kökleri float32 WAV olarak yazar (kırpma yok).

Kullanım:
  ayir_model.py htdemucs <mixture.wav> <çıktı klasörü>
  ayir_model.py msst <model_type> <config.yaml> <ağırlık.ckpt> <msst klasörü> <mixture.wav> <çıktı klasörü>

- htdemucs: Demucs 4.0.1 CLI'nin varsayılanlarıyla aynı yol (karışımı ortalama/sapmayla normalle, shifts=1,
  overlap=0.25, split=True, segment modelin varsayılanı); CLI tohumsuzdu, burada rastgele kaydırma tohumlanır
  (random.seed(0), torch.manual_seed(0)) ki aynı şarkı aynı çıktıyı versin.
- msst: ZFTurbo Music-Source-Separation-Training'in `inference.py`'sinin yolu: `get_model_from_config`, ağırlık
  (yalnızca tensör, weights_only=True), yapılandırmanın `normalize` ayarı, `utils.model_utils.demix` (yapılandırmanın
  chunk_size, num_overlap, batch_size değerleri), TTA yok. CPU'da float32 (autocast yalnızca CUDA'da açılır).
Çıktı: <çıktı>/{vocals,drums,bass,other}.wav ve stdout'a JSON {"ayirma_sn": ...}.
"""
import json, os, random, sys, time

import numpy as np
import soundfile as sf
import torch

STEMS = ["vocals", "drums", "bass", "other"]
torch.set_num_threads(int(os.environ.get("AYIR_IS", "3")))


def write(out_dir, stems):
    os.makedirs(out_dir, exist_ok=True)
    for name in STEMS:
        sf.write(os.path.join(out_dir, f"{name}.wav"), stems[name].T.astype(np.float32), 44100, subtype="FLOAT")


def run_htdemucs(mix_path, out_dir):
    from demucs.apply import apply_model
    from demucs.pretrained import get_model

    random.seed(0)
    torch.manual_seed(0)
    model = get_model("htdemucs")
    model.eval()
    mix, sr = sf.read(mix_path, dtype="float32", always_2d=True)
    assert sr == model.samplerate == 44100
    wav = torch.from_numpy(mix.T.copy())
    t0 = time.time()
    ref = wav.mean(0)
    wav = (wav - ref.mean()) / ref.std()
    with torch.no_grad():
        sources = apply_model(model, wav[None], device="cpu", shifts=1, split=True, overlap=0.25,
                              progress=False, num_workers=0, segment=None)[0]
    sources = sources * ref.std() + ref.mean()
    secs = time.time() - t0
    stems = {name: sources[model.sources.index(name)].numpy() for name in STEMS}
    write(out_dir, stems)
    return secs


def run_msst(model_type, config_path, ckpt_path, msst_dir, mix_path, out_dir):
    sys.path.insert(0, msst_dir)
    from utils.audio_utils import denormalize_audio, normalize_audio
    from utils.model_utils import demix
    from utils.settings import get_model_from_config

    model, config = get_model_from_config(model_type, config_path)
    state = torch.load(ckpt_path, map_location="cpu", weights_only=True)
    for key in ("state", "state_dict", "model_state_dict"):
        if isinstance(state, dict) and key in state:
            state = state[key]
    model.load_state_dict(state)
    model.eval()
    mix, sr = sf.read(mix_path, dtype="float32", always_2d=True)
    assert sr == config.audio.sample_rate == 44100
    mix = mix.T.copy()
    t0 = time.time()
    norm = None
    if "normalize" in config.inference and config.inference["normalize"] is True:
        mix, norm = normalize_audio(mix)
    out = demix(config, model, mix, torch.device("cpu"), model_type=model_type, pbar=False)
    if norm is not None:
        out = {k: denormalize_audio(v, norm) for k, v in out.items()}
    secs = time.time() - t0
    write(out_dir, {name: np.asarray(out[name]) for name in STEMS})
    return secs


if __name__ == "__main__":
    if sys.argv[1] == "htdemucs":
        s = run_htdemucs(sys.argv[2], sys.argv[3])
    else:
        s = run_msst(*sys.argv[2:8])
    print(json.dumps({"ayirma_sn": round(s, 1)}))
