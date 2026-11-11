# Ajan iş tanımları (29 Ekim 2026 oturumu)

Yeni oturumu başlatan istem: [DEVIR-PROMPTU.md](DEVIR-PROMPTU.md).

Bu oturumda ajanlara verilen iş tanımlarının kopyası; yarım kalan ya da karar bekleyen işler yeni oturumda buradan
sürdürülür. **Dikkat:** içlerindeki `/tmp/claude-0/...` ve `/root/.claude/uploads/...` yolları o oturumun geçici
bilgisayarındaydı, artık yok. Çalışma kopyaları GitHub'daki yedek dallardan yeniden kurulur (aşağıda); proje sahibinin
örnek videoları (Flying High, Moonlight Shadow) ve Lyraska kaydı (Flying High 0:24–0:27) gerekiyorsa sahibinden
yeniden istenir.

| İş tanımı               | Durum                                                                                    | Kod nerede                                                                               |
| ----------------------- | ---------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------- |
| `isik-ustasi.md`        | Birleşti (#149), sonra sahibi kaldırdı (30 Ekim: "sıkıcı")                               | yedek dal `claude/eloquent-shannon-0eigyf-yedek-isik-ustasi`                             |
| `drop-v2.md`            | Bitti, incelendi, düzeltildi; karar **B** (`ACIK-KONULAR.md` madde 4), en sona bırakıldı | dal `claude/clever-euler-pmhee7-yedek-drop`; özet `docs/arastirma/drop/DURUM.md` o dalda |
| `soz-zamanlamasi.md`    | Yapıldı: söz zamanlama (Söz paketi, otomatik hizalama) `main`'de (#248, #249 ve sonrası) | `main` (`src-tauri/src/analysis/lyrics_*.rs`)                                            |
| `kendi-resmin-tepki.md` | Başlamadı; kapanış kaydı yok (çubuklar "orijinal kadar canlı" mı: DOGRULAMA D13)         | — (ölçüm betiği `docs/arastirma/kendi-resmin/bolge_hareketi.py`)                         |
| `tempo-oktav.md`        | Bitti, birleşti (#142)                                                                   | `main`                                                                                   |

"Kendi resmin" sözleri (başlığın altında, söylenen kelime ışıldar) yapıldı ve karara bağlandı: ayarları (boyut, yer, renk, zemin) `main`'de; kararlar `docs/BILGI-BIRIKIMI.md` ("Kendi resmin" maddeleri). Eski yedek dal `claude/clever-euler-pmhee7-yedek-soz` içerik olarak `main`'de yok.
