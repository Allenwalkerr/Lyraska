# Güvenlik politikası

Lyraska çevrimdışı çalışan bir müzik çalardır: internete yalnızca kullanıcı Sözler panelinde "Sözü
internette ara"ya basınca bağlanır. İstek yalnızca LRCLIB söz arşivine (lrclib.net) gider ve sanatçıyla
şarkı adını (etiket yoksa temizlenmiş dosya adını) taşır; her bağlantıda olduğu gibi IP adresi ve programın
sürümünü söyleyen User-Agent da görünür, Windows sertifikayı doğrularken iptal durumunu sertifika
yetkilisine sorabilir. Yönlendirme izlenmez. Hesap ve telemetri yoktur. Yine de bir güvenlik açığı
bulduysanız (ör. bozuk bir ses dosyasının programı çökertmesi ya
da başka bir şey yaptırması, kurulum dosyasının ya da yayın hattının kötüye kullanılabilmesi)
lütfen **herkese açık bir hata kaydı açmadan** bildirin.

## Nasıl bildirilir

GitHub'da deponun **Security** sekmesindeki **Report a vulnerability** düğmesiyle özel bir bildirim
açın. Bildirim yalnızca proje sahibine görünür. Türkçe ya da İngilizce yazabilirsiniz.

Lütfen şunları ekleyin: sorunun ne olduğu, nasıl tekrar oluşturulacağı (gerekirse küçük bir örnek
dosya; telifli şarkı göndermeyin), hangi sürümde görüldüğü (Ayarlar → Program'daki "Sürüm … · …").

## Desteklenen sürüm

Yalnızca en güncel test sürümü desteklenir:
https://github.com/lahmacunveayran/Lyraska/releases/download/test-surumu/Lyraska-Kurulum.exe

Kurulum dosyasının bu depodan derlendiği GitHub'ın derleme kanıtıyla doğrulanabilir:

```sh
gh attestation verify Lyraska-Kurulum.exe --repo lahmacunveayran/Lyraska \
  --signer-workflow lahmacunveayran/Lyraska/.github/workflows/test-surumu.yml \
  --source-ref refs/heads/main
```

# Security policy (English)

Please report vulnerabilities privately via the repository's **Security → Report a vulnerability**
button, not as a public issue. Only the latest test build is supported.
