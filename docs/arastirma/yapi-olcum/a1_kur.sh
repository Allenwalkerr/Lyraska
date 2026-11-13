#!/usr/bin/env bash
# Yapı karnesi: All-In-One'ın (allin1 1.1.0) bulut makinesinde kurulumu. Ön kaydın (§4) ortamını kurar ve denetler.
# Kullanım (depo kökünden): docs/arastirma/yapi-olcum/a1_kur.sh <iş klasörü>
set -euo pipefail
W=${1:?iş klasörü gerekli}
D=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$W"
uv venv -q -p 3.11 "$W/a1"
export VIRTUAL_ENV="$W/a1"
uv pip install -q --index-url https://download.pytorch.org/whl/cpu --extra-index-url https://pypi.org/simple \
  --index-strategy unsafe-best-match "torch==2.5.1+cpu" "torchaudio==2.5.1+cpu"
uv pip install -q "setuptools<70" wheel cmake ninja packaging cython mido
# NATTEN'in CPU çekirdekleri kaynaktan derlenir (PyPI'de Linux tekerleği yok; ~15 dk).
uv pip install -q --no-build-isolation natten==0.17.5
uv pip install -q allin1==1.1.0 demucs==4.1.0
uv pip install -q --no-build-isolation madmom==0.16.1
uv pip install -q numpy==1.23.5 numba==0.58.1 matplotlib==3.7.5 scipy==1.10.1 librosa==0.10.1
SP="$W/a1/lib/python3.11/site-packages"
# Uyumluluk (hesabı değiştirmez): Python 3.10+ için collections.abc; aygıtsız makinede Triton bayrağı.
sed -i 's/^from collections import MutableSequence/from collections.abc import MutableSequence/' "$SP/madmom/processors.py"
sed -i 's/^_IS_TRITON_SUPPORTED = get_device_cc() >= 70/_IS_TRITON_SUPPORTED = torch.cuda.is_available() and get_device_cc() >= 70/' \
  "$SP/natten/utils/testing.py"
# Demucs htdemucs ağırlığı: resmî sunucu bu ortamdan kapalı; HF aynası, Demucs'un listesindeki adla ve tam SHA-256 ile.
mkdir -p "$HOME/.cache/torch/hub/checkpoints"
H="$HOME/.cache/torch/hub/checkpoints/955717e8-8726e21a.th"
[ -f "$H" ] || curl -sSfL --retry 4 -o "$H" https://huggingface.co/anchor-flux/demucs-htdemucs/resolve/main/htdemucs.th
echo "8726e21a993978c7ba086d3872e7608d7d5bfca646ca4aca459ffda844faa8b4  $H" | sha256sum -c -
grep -qx "955717e8-8726e21a.th" "$SP/demucs/remote/files.txt"
# Küme ve Harmonix kimlik listesi (sabit sürüm, SHA-256 denetimli).
curl -sSfL --retry 4 -o "$W/SongFormBench.jsonl" \
  https://huggingface.co/datasets/ASLP-lab/SongFormBench/resolve/acd574ecbf666be535b0d051b71936f6ec9956ec/data/SongFormBench.jsonl
echo "a58ee6409152dab54a8bf160665b366944c1e139b2be269165862f0b75668bce  $W/SongFormBench.jsonl" | sha256sum -c -
curl -sSfL --retry 4 -o "$W/metadata.csv" https://raw.githubusercontent.com/urinieto/harmonixset/master/dataset/metadata.csv
echo "0c9202a10e95562c60341c758a180e6ff562f73937b7d1b51537520382d6b86b  $W/metadata.csv" | sha256sum -c -
# NATTEN ad köprüsünün sınaması (fark 0 olmalı) ve içe aktarma.
"$W/a1/bin/python" -W ignore "$D/natten_sina.py" "$D"
PYTHONPATH="$D" "$W/a1/bin/python" -W ignore -c "import natten_eski_ad, allin1, madmom, numpy; print('kurulum tamam', numpy.__version__)"
