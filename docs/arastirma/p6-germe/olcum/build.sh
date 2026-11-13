#!/bin/sh
# P6 zaman germe ölçümü: aday kütüphaneleri sabit sürümlerinden indirip ölçüm araçlarını derler.
# Kullanım: sh build.sh <calisma_klasoru>   (kaynaklar <calisma>/kaynak, ikililer <calisma>/bin)
# Gerekenler: git, curl, tar, g++ (C++20), cargo. Depoya hiçbir şey yazılmaz.
set -eu

W=${1:?calisma klasoru}
HERE=$(cd "$(dirname "$0")" && pwd)
K="$W/kaynak"
B="$W/bin"
mkdir -p "$K" "$B"

git_at() { # url klasor commit
  if [ ! -d "$K/$2/.git" ]; then git clone -q "$1" "$K/$2"; fi
  git -C "$K/$2" checkout -q "$3"
  echo "$2 $(git -C "$K/$2" rev-parse HEAD)"
}
crate_at() { # ad surum beklenen_sha256
  if [ ! -f "$K/$1-$2.crate" ]; then
    curl -sSfL -A "lyraska-arastirma" -o "$K/$1-$2.crate" "https://static.crates.io/crates/$1/$1-$2.crate"
  fi
  h=$(sha256sum "$K/$1-$2.crate" | cut -d' ' -f1)
  if [ "$h" != "$3" ]; then
    echo "HATA: $1 $2 SHA-256 uyuşmuyor ($h, beklenen $3)" >&2
    exit 1
  fi
  [ -d "$K/$1-$2" ] || tar xzf "$K/$1-$2.crate" -C "$K"
  echo "$1 $2 sha256=$h"
}

{
  git_at https://github.com/breakfastquay/rubberband.git rubberband e4296ac80b1170018a110bc326fd0d45a0eb27d6
  git_at https://github.com/Signalsmith-Audio/signalsmith-stretch.git signalsmith-stretch 88061fd4eda56a2353c5d65c74aa3f4ccf76f9da
  git_at https://github.com/Signalsmith-Audio/linear.git linear 7bb1c8f36794d6980080ce817c91f8da8fe56a66
  crate_at signalsmith-stretch 0.1.3 51dae6f10b5532510f65c309c4d868babe3aecf6ce0782678081338311f176fd
  crate_at bungee-sys 0.1.1 45fb2d75cfaa78ac3fb87bb5ca15bced367f5bb39802cf16abbfe8dc4adad106
  echo "g++ $(${CXX:-g++} -dumpfullversion)"
  python3 -I -c "import numpy, scipy; print('numpy', numpy.__version__); print('scipy', scipy.__version__)"
} | tee "$W/surumler.txt"
# Alt kabuk (boru) içindeki "exit 1" betiği durdurmaz: SHA uyuşmazlığını burada yakala.
grep -q "^bungee-sys 0.1.1 sha256=" "$W/surumler.txt" || exit 1

CXX=${CXX:-g++}
OPT="-O3 -DNDEBUG"

# Rubber Band: rubberband-sys'in yaptığı gibi tek dosya derlemesi (yerleşik FFT ve yeniden örnekleyici).
$CXX $OPT -std=c++14 -DARKA_RB -DUSE_PTHREADS -DHAVE_POSIX_MEMALIGN -I"$K/rubberband" \
  "$HERE/germe_cli.cpp" "$K/rubberband/single/RubberBandSingle.cpp" -lpthread -o "$B/germe_rb"

# Signalsmith Stretch 1.4.0 + Linear 0.6.6 (yalnızca başlık).
mkdir -p "$K/ss-inc"
ln -sfn "$K/linear" "$K/ss-inc/signalsmith-linear"
$CXX $OPT -std=c++14 -DARKA_SS -I"$K/signalsmith-stretch" -I"$K/ss-inc" \
  "$HERE/germe_cli.cpp" -o "$B/germe_ss"

# Bilgi: Rust sarmalayıcısı signalsmith-stretch 0.1.3'ün içindeki C++ (c598726) ve onun Linear'ı.
SC="$K/signalsmith-stretch-0.1.3"
$CXX $OPT -std=c++14 -DARKA_SS -I"$SC/signalsmith-stretch" -I"$SC" \
  "$HERE/germe_cli.cpp" -o "$B/germe_ss013"

# Bungee Basic: bungee-sys 0.1.1'in içindeki kaynak (CMake 3.30 istediği için doğrudan derlenir; kissfft).
BG="$K/bungee-sys-0.1.1/vendor/bungee"
KF="$BG/submodules/kissfft"
mkdir -p "$W/obj-bungee"
for c in kiss_fft kiss_fftr; do
  gcc -O3 -DNDEBUG -c "$KF/$c.c" -I"$KF" -o "$W/obj-bungee/$c.o"
done
for s in "$BG"/src/*.cpp; do
  o="$W/obj-bungee/$(basename "$s" .cpp).o"
  $CXX $OPT -std=c++20 -fwrapv -DBUNGEE_VISIBILITY= -DBUNGEE_SELF_TEST=0 -Deigen_assert=BUNGEE_ASSERT1 \
    -DEIGEN_DONT_PARALLELIZE=1 -DBUNGEE_VERSION='"bungee-sys-0.1.1"' \
    -I"$BG/submodules/eigen" -I"$BG/submodules" -I"$BG" -c "$s" -o "$o"
done
$CXX $OPT -std=c++20 -DARKA_BUNGEE -I"$BG" "$HERE/germe_cli.cpp" "$W"/obj-bungee/*.o -o "$B/germe_bungee"

# timestretch 0.16.0 (saf Rust): ayrı küçük paket.
CARGO_TARGET_DIR="$W/target-ts" cargo build -q --release --manifest-path "$HERE/ts_cli/Cargo.toml"
cp "$W/target-ts/release/germe_ts" "$B/germe_ts"

echo "derlendi: $(ls "$B" | tr '\n' ' ')"
