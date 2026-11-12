#!/usr/bin/env bash
# Dal temizliği: işi bitmiş dalları uzak depodan siler (".github/workflows/dal-temizligi.yml" çağırır;
# testi scripts/dal-temizligi.test.mjs geçici yerel depolarda çalıştırır).
#
# Girdiler ortam değişkeniyle gelir, betiğe metin olarak gömülmez:
#   DALLAR          silinecek dal adları (boşluk ya da satırla ayrılmış)
#   ARSIV           arşiv dalı: silinen her dalın ucu bunun ya da main'in atası olmalı
#   DENEME          "true" ise yalnızca ne silineceğini yazar, hiçbir şey silmez
#   VARSAYILAN_DAL  deponun varsayılan dalı (asla silinmez)
#   KORUNAN_DALLAR  korumalı dallar (satırla ayrılmış; asla silinmez)
#   UZAK            uzak deponun adı (varsayılan origin)
#   GITHUB_STEP_SUMMARY  özetin yazılacağı dosya (yoksa standart çıktı)
#
# Güvenlik: her ad ^[A-Za-z0-9._/-]+$ ile ve git'in kendi kuralıyla doğrulanır; main, arşiv, varsayılan
# ve korumalı dallar silinmez; ucu arşivin ya da main'in atası olmayan dal silinmez. Atlanan her dal (yok
# olan hariç) işi sonunda başarısız yapar: hata kaybolmaz. Silme, dalın denetlenen ucuna kilitlidir
# (--force-with-lease): denetimle silme arasında dal ilerlediyse silinmez.
set -euo pipefail

UZAK="${UZAK:-origin}"
DENEME="${DENEME:-true}"
OZET="${GITHUB_STEP_SUMMARY:-/dev/stdout}"
DALLAR="${DALLAR:-}"
ARSIV="${ARSIV:-}"
VARSAYILAN_DAL="${VARSAYILAN_DAL:-}"
KORUNAN_DALLAR="${KORUNAN_DALLAR:-}"

ad_gecerli() {
  [[ "$1" =~ ^[A-Za-z0-9._/-]+$ ]] && [[ "$1" != -* ]] && git check-ref-format "refs/heads/$1"
}

# Tabloda gösterim: geçersiz adın tuhaf karakterleri tabloyu bozmasın.
goster() {
  local temiz="${1//[^A-Za-z0-9._\/-]/?}"
  printf '%s' "${temiz:0:100}"
}

case "$DENEME" in
  true | false) ;;
  *)
    echo "DENEME yalnızca true ya da false olabilir: $(goster "$DENEME")" >&2
    exit 2
    ;;
esac

if ! ad_gecerli "$ARSIV"; then
  echo "Arşiv dalının adı geçersiz: $(goster "$ARSIV")" >&2
  exit 2
fi

# Uzak dalların güncel hâli (silinmiş olanlar da yerelden düşer).
git fetch --quiet --prune "$UZAK" "+refs/heads/*:refs/remotes/$UZAK/*"

ARSIV_UC="$(git rev-parse --verify --quiet "refs/remotes/$UZAK/$ARSIV^{commit}")" || {
  echo "Arşiv dalı uzak depoda yok: $ARSIV" >&2
  exit 2
}
MAIN_UC="$(git rev-parse --verify --quiet "refs/remotes/$UZAK/main^{commit}")" || {
  echo "main dalı uzak depoda yok" >&2
  exit 2
}

declare -A KORUNAN=([main]=1 ["$ARSIV"]=1)
[ -n "$VARSAYILAN_DAL" ] && KORUNAN["$VARSAYILAN_DAL"]=1
while IFS= read -r korunan; do
  [ -n "$korunan" ] && KORUNAN["$korunan"]=1
done <<<"$KORUNAN_DALLAR"

mapfile -t ADLAR < <(printf '%s\n' "$DALLAR" | tr -s '[:space:]' '\n' | sed '/^$/d')
if [ "${#ADLAR[@]}" -eq 0 ]; then
  echo "Silinecek dal verilmedi (DALLAR boş)" >&2
  exit 2
fi

declare -A GORULEN=()
silinen=()
atlanan=()
hata=0

atla() { # ad, neden, hata mı (1/0)
  atlanan+=("| \`$(goster "$1")\` | $2 |")
  echo "ATLANDI: $(goster "$1") — $2"
  if [ "$3" = 1 ]; then hata=1; fi
}

for dal in "${ADLAR[@]}"; do
  if ! ad_gecerli "$dal"; then
    atla "$dal" "geçersiz ad (yalnızca A-Z a-z 0-9 . _ / -)" 1
    continue
  fi
  if [ -n "${GORULEN[$dal]:-}" ]; then
    continue
  fi
  GORULEN["$dal"]=1
  if [ -n "${KORUNAN[$dal]:-}" ]; then
    atla "$dal" "korunan dal (main, arşiv, varsayılan ya da korumalı)" 1
    continue
  fi
  if ! uc="$(git rev-parse --verify --quiet "refs/remotes/$UZAK/$dal^{commit}")"; then
    atla "$dal" "uzak depoda yok (zaten silinmiş olabilir)" 0
    continue
  fi
  if git merge-base --is-ancestor "$uc" "$ARSIV_UC"; then
    yer="arşivde"
  elif git merge-base --is-ancestor "$uc" "$MAIN_UC"; then
    yer="main'de"
  else
    atla "$dal" "ucu (${uc:0:12}) arşivin ya da main'in atası değil: iş kaybolur" 1
    continue
  fi
  if [ "$DENEME" = true ]; then
    silinen+=("| \`$dal\` | ${uc:0:12} | $yer | silinecekti (deneme) |")
    echo "DENEME: $dal silinecekti (${uc:0:12}, $yer)"
    continue
  fi
  if git push --quiet --force-with-lease="refs/heads/$dal:$uc" "$UZAK" --delete "refs/heads/$dal"; then
    silinen+=("| \`$dal\` | ${uc:0:12} | $yer | silindi |")
    echo "SİLİNDİ: $dal (${uc:0:12}, $yer)"
  else
    atla "$dal" "silme reddedildi (dal ilerlemiş ya da korumalı olabilir)" 1
  fi
done

{
  if [ "$DENEME" = true ]; then
    echo "## Dal temizliği (deneme: hiçbir şey silinmedi)"
  else
    echo "## Dal temizliği"
  fi
  echo
  echo "Arşiv: \`$ARSIV\` (${ARSIV_UC:0:12}), main: ${MAIN_UC:0:12}"
  echo
  echo "### Silinen (${#silinen[@]})"
  echo
  if [ "${#silinen[@]}" -gt 0 ]; then
    echo "| Dal | Uç | Nerede | Sonuç |"
    echo "| --- | --- | --- | --- |"
    printf '%s\n' "${silinen[@]}"
  else
    echo "Yok."
  fi
  echo
  echo "### Atlanan (${#atlanan[@]})"
  echo
  if [ "${#atlanan[@]}" -gt 0 ]; then
    echo "| Dal | Neden |"
    echo "| --- | --- |"
    printf '%s\n' "${atlanan[@]}"
  else
    echo "Yok."
  fi
} >>"$OZET"

if [ "$hata" -ne 0 ]; then
  echo "Bazı dallar silinmedi; ayrıntı özette." >&2
  exit 1
fi
