# Davulun sahnelere örnek tepkisi (14 Kasım 2026, geçici)

"Davul paketi"nin vuruşları Görsel Yönetmen'e bağlandı (`docs/arastirma/davul-olcum/PAKET-SONUC.md` §6): her nabzın
türü bas davul, trampet ya da "yok". Hangi sahnenin buna nasıl tepki vereceği proje sahibinin görsel kararıdır.
**Sahibinin kararı (14 Kasım 2026): "Hiçbiri şimdilik"**: sahneler davula tepki vermez, örnekler geliştirme
bayrağının (`lyraska.davulTaslak` = `"1"`, `src/lib/drumPreview.ts`) arkasında kalır. Bu klasördeki kayıtlar o
bayrakla alınmış örneklerdir. Sahibi bir tepki seçerse ayrı bir işte programa girer; bu klasör ve bayrak silinir.

| Kayıt                                    | Sahne        | Bas davul                           | Trampet                       |
| ---------------------------------------- | ------------ | ----------------------------------- | ----------------------------- |
| [`gece-gogu.webp`](gece-gogu.webp)       | Gece göğü    | kuzey ışıkları "nefes alır"         | yıldızların bir kısmı çakar   |
| [`gece-otoyolu.webp`](gece-otoyolu.webp) | Gece otoyolu | sokak lambaları ve yansıması parlar | orta şerit çizgileri parıldar |

- Kayıt: 5 sn, drop (60. sn) ortada; 20 kare/sn, 960 × 540, animasyonlu WebP (video kapsayıcısı yok). Sahte
  çekirdek: 128 BPM, 1. ve 3. vuruşta bas davul (güç 0,9), 2. ve 4. vuruşta trampet (0,7); Yönetmen'in notu
  çekirdeğin kuralıyla. Ses dosyası yok.
- Epilepsi güvenli modunda ve "animasyonları azalt" açıkken örnekler **hiç** görünmez (davul yeni parlama kaynağı
  eklemez). Varsayılan modda parlama sınırı yoktur (CLAUDE.md "Görsel güvenlik").
- Yeniden üretmek: `npm run build`, sonra depo kökünde `node docs/gorsel/davul-taslak/cek.mjs` (yerel Chromium).
