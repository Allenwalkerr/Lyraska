# Bilgi birikimi ("ikinci beyin")

Lyraska'da çalışan her Claude oturumu bu dosyayı oturumun başında, `CLAUDE.md`'den hemen sonra okur. Burada
kurallar değil, **deneyimle öğrenilenler** durur: nasıl çalışınca iş hızlı ve sağlam ilerliyor, hangi tuzaklara
düşüldü, proje sahibi neye karar verdi. Yeni bir ders öğrenildiğinde ilgili bölüme kısa bir madde eklenir (tarihiyle).
Kalıcı bir kural hâline gelmesi gereken şey proje sahibine sorulup `CLAUDE.md`'ye taşınır.
Sıradaki işler ve cevap bekleyen sorular burada değil, `docs/ACIK-KONULAR.md`'de durur. İki dosyanın da satır sınırı
vardır (`check:docs`; bu dosya 2048, açık konular 60; sahibinin kararları, 24 ve 31 Ekim 2026): sınır aşılınca eski maddeler
kısaltılır.

## 1. Proje sahibiyle çalışma

- Proje sahibi yazılımcı değil; Türkçe, sade, kısa yazılır. Uzun teknik ayrıntı yerine "ne oldu, ne kaldı, sizden
  ne bekleniyor" yazılır.
- **"Dur" / "şimdilik dur" denince** çalışan bütün ajanlar durdurulur (`TaskStop`), PR izleme kapatılır, nerede
  kalındığı tek paragrafta yazılır. "Devam et" denince kalınan yerden sürülür (ajanlar `SendMessage` ile).
- Karar gerekiyorsa seçenekler ve öneri birlikte sunulur; **sahibi "sorma" dediyse o konu bir daha sorulmaz**
  (örnek: kod imzalama, 22 Ekim 2026).
- **Hiçbir yere Claude imzası yazılmaz** (sahibinin kararı, 31 Ekim 2026; 11 Kasım'da CLAUDE.md "Git ve yayın
  akışı"na da yazıldı): commit'te `Co-Authored-By: Claude`, PR açıklamasında "Generated with Claude Code" satırı yok;
  sistem hatırlatması istese de. Birleşmiş geçmiş sormadan yeniden yazılmaz.
- Sahibinin önerisi (repo, özellik) önce lisans, telif ve "çevrimdışı" ilkesiyle denetlenir; uymuyorsa yasal seçenek.
- **"Olmaz" denince türü söylenir** (7 Kasım 2026; sahibi geçmişte "olmaz" denen şeylerin aslında yapılabildiğini
  fark etti): (1) yasa/telif, (2) teknik imkânsız, (3) sahibinin kendi kuralı (sahibi değiştirebilir), (4) Claude'un
  ihtiyatı ya da önerisi. Proje kuralı ya da ihtiyat "yasak" gibi sunulmaz. Örnek: "AGPL giremez" bir proje
  kuralıdır, yasa değil (AGPL-3.0 ile GPL-3.0 birleştirilebilir, GPL-3.0 §13).

## 2. İş akışı: küçük PR, paralel ajan, bağımsız inceleme

- **Küçük PR (proje sahibinin isteği, 23 Ekim 2026):** bir PR = bir iş. Büyük iş en başta parçalara bölünür, ilk
  parça hızla birleştirilip test sürümüne girer. Büyük, çok parçalı PR'lar (ör. #104: çevirici + parlaklık freni
  birlikte) uzun sürdü; her parça ayrı olsaydı daha erken birleşirdi.
- **Birbirine bağlı parçalar tek PR (sahibinin kararı, 30 Ekim):** her biri öncekinin üstüne kurulu PR zinciri
  (#144–#148, söz işleri) tek tek CI'dan geçemedi: ilk parçanın eksiğini dördüncüsü kapatıyordu. Parçalar kendi
  başına yeşil olamıyorsa tek PR açılır; ayrı commit'ler yeter. Zincir değil, bağımsız küçük PR.
- **Paralel ajanlar ("swarm") işe yarıyor:** birbirinden bağımsız işler `isolation: "worktree"` ile ayrı ajanlara
  verilir (ör. kod, lisans araştırması, inceleme aynı anda). Ana oturum birleştirir, denetler, PR açar; ajanlar
  **push etmez, PR açmaz**, yalnızca kendi çalışma kopyasında commit eder.
- **Ajan talimatında mutlaka:** CLAUDE.md'yi okusun; hangi commit'ten başlayacağı (`git checkout --detach <sha>`);
  yalnızca kendi çalışma kopyasında çalışsın; `CARGO_TARGET_DIR=/home/user/Lyraska/src-tauri/target` (disk);
  her hata için önce test; küçük commit'ler (duraklamada iş kaybolmasın); devir notuna dokunmasın; rapor biçimi.
- **Bağımsız inceleme atlanmaz:** her büyük değişiklik ayrı bir ajana (kodu verip, sonucu vermeden) okutulur; her
  seferinde gerçek hata buldu (sınırsız döngüler, frenden kaçan desen, parlama kanıtındaki açık, yanlış satırı
  silen hızlı düzenleme). Bulgular önce testle yakalanıp düzeltilir.
- Kullanım limiti dolunca ajanlar yarıda kalır; limit yenilenince `SendMessage` ile kaldıkları yerden sürdürülür.
- **PR otomasyonu (sahibinin isteği, 5 Kasım 2026: "otomasyona bağlayalım"):** PR açılınca uygulamanın PR izlemesi
  Auto-fix ile açılır; CI kırmızıya dönerse ya da yorum gelirse oturum uyanıp düzeltir (CI elle yoklanmaz). Birleştirmeyi
  Claude yapar (6 Kasım kararı, CLAUDE.md "Git ve yayın akışı"); beklemeden iş sırasındaki sıradaki işe `main`'den yeni dalda geçilir. Oturum başında açık PR'lar
  (Dependabot dahil) kontrol edilir. Kullanım sınırı yaklaşınca yarım iş commit + push edilir, kalanı devir notuna.
- **Dışarıdan gelen hata raporu önce kendi kodumuzda doğrulanır** (1 Kasım, hata avı): raporun testleri kodun bir
  kopyasıyla çalışır, bizimkiyle değil. Gerçek kodu çağıran geçici bir testle ölçmek hızlı ve kesin (10 iddia tek
  derlemede). 28 maddeden dördü yanlıştı (eel-wasm'ın kendi ön işlemesine bakılmamıştı; MP3 kapağı yalnızca kod
  okunarak iddia edilmişti, gerçek dosyayla denenince okunuyordu; iki MilkDrop anahtar adı gerçek dosyalarda ve
  başvuru çeviricisinde, milkdrop-preset-utils, bizim yazdığımız gibiydi), birinin
  "yüksek" önemi abartılıydı (taşma koruması zaten yakalıyordu). Takip tablosu `docs/arastirma/hata-avi/`.
  Raporun "belgeyle çelişiyor" dediği yerde önce hangisinin doğru olduğuna bakılır: B10'da kod ve testi doğruydu,
  belge eskiydi.
- **Dış sayı belgeye girerken "neyle karşılaştırıyorum" yazılır** (7 Kasım 2026, ölçümsüz iddia denetimi; iki denetim,
  `docs/arastirma/iddia-denetimi/LISTE.md`): 12 iddiada uydurma sayı yoktu, ama 4'ünde karşılaştırma yanlıştı. Demucs'un
  "9.00 dB"si ince ayarlı modelindi, bizim düz modelin makaledeki karşılığı 8,80 (bizimki de 8,80). Bizim %94,1 alt
  kümedeydi. Holzapfel'in tablosu yazarların düzeltme sayfasıyla eskimişti. "Fark var, nedeni bilinmiyor" demeden
  önce makalenin tablosunda aynı model satırı aranır; README'nin özet cümlesi yetmez. Makalenin düzeltme sayfası
  aranır. İki bağımsız denetim birbirinin kaçırdığını buldu (ikişer bulgu); tek denetim yetmez.
- **Tuzak: PR açıklamasına araç imza satırı ekler** (13 Kasım 2026): `create_pull_request` gövdenin sonuna
  "Generated by Claude Code" satırı ekliyor; proje kuralı imza istemiyor. PR açar açmaz `pull_request_read` ile gövde
  okunur, satır varsa `update_pull_request` ile silinir (#300–#311'de sonradan temizlendi).
- **Bir yöntem seçmeden önce birleştirme de aday sayılır ve ölçülür** (13 Kasım 2026, sahibinin isteğinden; füzyon
  denetimi `docs/arastirma/FUZYON-DENETIMI.md`): oylama, güvene göre seçme, olasılık / aktivasyon toplama, sınıf başına en
  iyi, yığma. Ön kayda tek yöntemlerle birlikte girer; ayarlı olanlar sızıntısız (bir sette ayarla, ötekinde ölç). Önce
  hata ilintisine bakılır (Yule Q, kâhin tavanı): yöntemler aynı yerlerde yanılıyorsa (tonda EDM'de Q 0,90–0,93, iki ritim
  modelinde 0,99) birleşim kazanç vermez, zayıf bileşen güçlüyü bozar; hatalar bağımsızsa (tonda GTZAN'da en bağımsız çift A–C Q 0,47; A–B 0,78) kazanç
  büyük olabilir (+4,0). Kazanç alana bağlıdır: birincil set sahibinin müziğine benzemiyorsa ikincil seti de raporla.

## 3. Ana dal başka oturumlarla ilerleyebilir

- Aynı anda başka oturumlar (ör. Faz 0 denetimi) `main`'e PR birleştirebilir. **PR açmadan ve birleştirmeden önce**
  `git fetch origin main` ile bakılır.
- Taşıma: dal `origin/main`'den yeniden kurulur, iş `git cherry-pick` ile alınır. Sürüm elle artırılmaz (11 Kasım
  2026): depodaki sürüm tabandır, test sürümü yama numarasını commit sayısından yazar (CLAUDE.md "Git ve yayın
  akışı"); çakışmada `main`'in sürümü alınır. `Cargo.lock` cargo ile yeniden üretilir; `UCUNCU-TARAF.txt` `npm run notices` ile.
- **Dışarıda yazılan yamalar eski `main`'e göre olabilir** (23 Ekim 2026): `git apply --reject`, reddedilenler elle;
  `files/` kopyasını üstüne yazmak yeni işleri siler; aynı adlı testler silinmez, yeniden adlandırılır.
- **Göç numarası paralel dallarda çakışır** (13 Kasım 2026, davul paketi ↔ mp3 gecikmesi): iki dal da V19 kullandı.
  Sonra birleşen kendi göçünü listenin **sonuna** alır (davul V21); 19'da bırakmak `drum_hits`'i hiç kurmaz,
  `cache_complete` eksik tablo görür ve bütün analiz önbelleği boşaltılırdı.
- Başka oturumun devir notu (`docs/devlog/` aynı gün) okunur: sahibinin yeni kararları orada olabilir (ör. depo adı
  `lahmacunveayran/Lyraska` oldu, "kod imzası olmayacak").

## 4. Ortam tuzakları

- **AutoEq'ten dosya indirmek** (13 Kasım 2026, kulaklık paketi): `results/INDEX.md` dosya listesi olarak güvenilmez
  (en az bir adın büyük-küçük harfi klasörle tutmuyor; raw adresi büyük-küçük harfe duyarlı, 404). Kesin liste git
  ağacıdır (`git/trees/<sha>`); `recursive=1` büyük ağaçta kesilebilir, kaynak klasörü başına istenir. Windows
  PowerShell 5.1'in JSON okuyucusu büyük yanıtta sınıra takılır: `JavaScriptSerializer` + `MaxJsonLength`. Bulut
  ortamında `codeload.github.com` (ZIP) ve `api.github.com` vekil sunucuda kapalı; raw.githubusercontent açık.
  Kimliksiz GitHub API saatte 60 istek: liste bir kez alınıp yerelde saklanır, 403/429 yeniden denenmez (sınırı
  harcar). .NET Framework'te `ServicePointManager.DefaultConnectionLimit` varsayılan 2: paralel indirme için yükseltilir.

- **Disk küçük** (~250 GB görünür ama izin verilen alan dolar). Dolunca denetimler sessizce yarıda kalır.
  Kurtarma: `src-tauri/target/debug/incremental` ve `examples` silinir; geçici klasördeki indirmeler ve bitmiş ajan
  çalışma kopyaları (`git worktree remove --force`) temizlenir. Uzun işten önce `df -h /` bakılır.
- **Çalışma kopyaları depo içinde** (`.claude/worktrees/`): Prettier ve ESLint onları da görür. Ana kopyada
  `npx eslint . --ignore-pattern ".claude/**"` kullanılır ya da çalışma kopyaları silinir. Vitest onları
  `vite.config.ts`'te dışlar (5 Kasım 2026: dışlanmadan önce 97 yerine 776 dosya koşuyordu, başka dalların sonucu
  karışıyordu). `.git/info/exclude`'a `.claude/worktrees/` yazılır (depoya girmez).
- **Sahne denetimi üç paralel parçada** (`SCENE_SHARD`, 29 Ekim 2026): bütün CI ~16 dk (en uzunu kurulum dosyası);
  yeni denetim eklerken `check-scenes.mjs`'teki görev listesine `add(...)` ile eklenir.
- **CI'da test derlemesi ayrı adımda** (`cargo test --no-run`, 30 dk; 30 Ekim 2026): tract gelince Windows'ta
  önbelleksiz derleme 15 dakikalık test adımını aştı (#158). Testlerin kendi süre sınırı 15 dk kaldı.
- **CI'da Linux işi `apt-get update`'te takılabiliyor:** test başlamadan 40 dakikada iptal olur. Bu altyapı
  hatasıdır; bir kez yeniden çalıştırılır (`rerun_failed_jobs`). Süreler: Windows sahne denetimi ~17–20 dk,
  kurulum dosyası ~10–25 dk, Rust ~3–4 dk.
- `check:scenes` yerelde: `SCENE_BROWSER_PATH=/opt/pw-browsers/chromium SCENE_BROWSER_ARGS="--use-gl=angle
--use-angle=swiftshader --enable-unsafe-swiftshader"`; `SCENE_ONLY=sahne1,sahne2` ile tek sahne. Port 4179'u
  aynı anda yalnızca bir denetim kullanabilir.
- **Sahne denetiminde beklerken kareleri beklet** (11 Aralık 2026): sanal saat durunca sahne her karede aynı görüntüyü
  yeniden çizer; yazılımla çizen CI'da bu iş parçacıklarını (resmin ölçümü: 6–140 sn) aç bırakır. Yerelde CI'yı
  `taskset -c 0` taklit eder (12–15 sn → bekletince 3 sn); `holdSceneFrames` / `waitPhotoMeasured`.

- **Buluttan Remote Control Windows'ta çalışmıyor** (30 Ekim 2026): sahibinin bilgisayarı ve klasörü listede görünür
  ama "kullanılamaz"; yalnızca Mac ve Linux. Sahibinin bilgisayarında çalışmak için Claude masaüstü uygulamasında
  Code sekmesinden yerel oturum açılır; bağlam depodaki belgelerle (bu dosya, ACIK-KONULAR, devir notu) taşınır.
- **Sahibinin bilgisayarı (31 Ekim 2026'dan beri):** Windows 11, Ryzen 7 7435HS (AVX2, VNNI yok), RTX 4050; depo
  `D:\Lyraska`. Kurulu: Git, GitHub CLI (`gh`), Rust (rustup), Node 22.22.0, VS 2022 Build Tools (C++), **CMake**
  (`opusic-sys` ister; GitHub sunucularında hazır), Python 3.12 (`onnx`, `onnxruntime` kullanıcıya kurulu), ffmpeg.
  Yalnızca İngilizce Windows sesleri var (Zira, David): sözü bilinen konuşma `System.Speech` ile üretilebilir.
  Tuzaklar: Git CRLF'ye çeviriyordu (`.gitattributes` LF eklendi; yeni kopyada `core.autocrlf=false`); denetim
  betiklerinde yol `/` ile karşılaştırılır (`path.relative` Windows'ta `\` verir); Node'un zamanlayıcısı Windows'ta
  ~15,6 ms adımlı (`setTimeout(2)` ≈ 16 ms): ms'lik zamanlamaya dayanan testler burada düşebilir. Uzun derleme
  denemelerinde LTO'suz ayrı hedef klasörü (`CARGO_TARGET_DIR=D:/LyraskaVeri/target-profil`,
  `CARGO_PROFILE_RELEASE_LTO=false`, `CODEGEN_UNITS=16`): ilk sürüm derlemesi 16 dk, böyle 1,5 dk. Model ve deneme
  verisi `D:\LyraskaVeri` (depo dışı). Kurulumlarda sahibine yalnızca Windows izin penceresi düşer.
- **PR'daki Windows deneme kurulumu LTO'suz derlenir** (12 Kasım 2026): tam LTO + `codegen-units=1` ile adım ~30 dk
  sınırında kalıyor, #292'de zaman aşımına uğradı; `ci.yml` adımı `CARGO_PROFILE_RELEASE_LTO=false`,
  `CODEGEN_UNITS=16` verir (yayınlanan `test-surumu.yml` etkilenmez). Süre sorunu yeniden çıkarsa önce bunu kontrol et.
- **Disk dolunca önce eski `lyraska` derleme çıktıları silinir** (`target/debug/deps/lyraska*`, `liblyraska*`;
  her biri ~0,5–1,5 GB, her derlemede yenisi birikir). `CARGO_INCREMENTAL=0` ile derlemek birikmeyi azaltır.
  Ajanlar derlerken yalnızca eski test ikilileri silinir; `.rlib` silmek o anki derlemeyi bozdu (12 Kasım).
- **Sahibinin bilgisayarında en çok 4 çekirdek** (1 Kasım 2026): `cargo … -j 4`, `RUST_TEST_THREADS=4`; makineyi
  kendisi de kullanıyor. Gözetimsiz ölçüm için sahibinin yt-dlp'si (`Masaüstü\DLP\yt-dlp.exe`) yalnızca altyazı
  indirir: `--js-runtimes node` şart; otomatik çeviri altyazısı (`tr`) 429 verdirir, yalnızca `en-orig,tr-orig` ve
  uzun bekleme. Listenin sırası yerel dosya numaralarından kayar: eşleştirme numarasız başlıkla yapılır.
- **Ortak hedef klasöründe en çok 2 Rust ajanı** (5 Kasım 2026): `CARGO_TARGET_DIR` paylaşılınca cargo kilidi
  derlemeleri sıraya sokar; 4 çekirdekte 5 Rust ajanı saatlerce birbirini bekledi ("testler uzun sürdü"). İki
  çalışma kopyası aynı test ikilisini aynı anda yazarsa bağlayıcı `LNK1104` verir: yeniden çalıştırmak yeter.
- **Windows'ta Python `subprocess.run(shell=True, timeout=…)` torunu öldürmez:** süre dolunca kabuk kapanır, sonsuz
  döngüye giren `vitest`/`cargo test` yaşamaya devam eder. `Popen` + süre dolunca `taskkill /T /F /PID`.
- **Stryker arayüzde kullanılamıyor** (5 Kasım 2026): 8.x projenin Vitest 5'iyle açılmıyor (`project.server`), 9.x
  geçersiz sonuç verdi (%5; elle yakalanan bozmayı "kaçtı" saydı). Arayüz bozmaları elle uygulanır
  (`docs/arastirma/test-kalitesi/betikler/denetim-1/ts_mut.py`).
- **Bulut oturumları** (`env_01UDiXdcZ3koAMDVBD8fbjUn`, "Default"): `main`'den ya da push edilmiş daldan başlar,
  her biri soğuk derlemeyle; Linux'tur (WASAPI sınanmaz, Windows'u CI sınar); buraya rapor dönmez.

- **Çalışan bozma koşusunu durdurma** (6 Kasım): `TaskStop`'tan önce görevin komutuna bakılır; bekleme döngüsü
  yerine koşunun kendisi durdurulunca kaynakta bozma kaldı (cargo-mutants da öldürülünce aynısını yapar). Bozma
  betiği artık SIGTERM'de dosyayı geri yazıyor; durdurduktan sonra yine de `git diff` ile denetlenir. Yarıda kesilen
  derleme artımlı önbelleği bozabilir (bağlayıcı hatası): `target/debug/incremental` silinir.
- **İş akışı değişikliği actionlint + shellcheck'ten geçer** (11 Kasım 2026): CI'nın "Güvenlik uyarıları" işi
  `run:` betiklerini shellcheck'le denetler (tırnaksız `$değişken` SC2086 kırmızıdır); `check:rules` bunu görmez.
  Push'tan önce `/root/go/bin/actionlint` (`go install github.com/rhysd/actionlint/cmd/actionlint@v1.7.12`;
  shellcheck PATH'te olmalı). Aynı gün: Azure Ubuntu aynası yavaşlayınca "Çekirdek (Rust)" üç kez apt'de 40 dk'da
  iptal oldu; apt adımına süre sınırı ve yedek ayna eklendi (#273). Takılan iş beklemekle düzelmiyorsa altyapıyı
  sağlamlaştır.
- **`a && b; c` zinciri**: `cargo fmt --check` düşse de `;` sonrası commit ve push çalışır. Denetim ile commit ayrı
  komutlarda ya da tamamı `&&` ile.
- **Bulut ağı:** web araması ağ kuralından bağımsız çalışır ama sayfaların kendisi açılmaz; birincil kaynak için
  sahibi ortamın Allowed domains listesine adres ekler (ortam hizmeti Claude'un önerisini reddetti). Otomatik izin
  denetimi GitHub'dan indirilmiş kodu çalıştırmayı durdurur; PyPI paketleri (ör. demucs) çalışır.
- **Testler geçici klasör bırakmaz** (12 Kasım 2026): `audio::test_util::temp_path` her test iş parçacığında açtığı
  klasörleri iş parçacığı bitince (panikte de) siler (thread-local `Drop`); eskiden `lyraska-test-<pid>` hiç silinmeyip
  bir makinede 389 klasör/6,3 GB oldu. Yeni test yardımcıları da kendi klasörünü silmeli; küresel durum (günlük) silinen
  klasörü yeniden yaratabilir, test sonunda kapatılır. Geçici klasörü silmeden önce `/tmp/lyraska-*` sayısına bakın.
- **Depo geri yüklenince** (24 Kasım 2026): GitHub Actions geçmişi gelmez (koşu yok, yeniden çalıştırılacak iş yok);
  Release dosyaları, PR'lar, otomatik birleşme ve ruleset'ler durur. PR'ın CI'ı dalda `workflow_dispatch` ile başlatılır
  ya da main birleştirilir; boş commit atılmaz. Hesap adı değişince eski adres yönlendirmez (`check:docs` eski adları reddeder).

## 5. Teknik dersler

- **SQLite numaralı parametreler** (13 Kasım 2026, ton paketi; bağımsız inceleme yakaladı): sorgunun parametre
  sayısı kullandığı **en büyük** `?N`'dir. Bir koşulu bağlamasız SQL'e çevirince (`?5` → `IN (1, 1001)`) ara
  numaralar boşta kalır, rusqlite `InvalidParameterCount` verir; `albums()` hatayı yutup analizsiz sorguya
  düştüğü için BPM ve ton sessizce kayboldu. SQL değişince tam `cargo test` (yalnızca süzülmüş testler değil).
- **Paketli ton sürümü** (aynı gün): beklenen sürüm paketin varlığına bağlı olunca "ağ bu şarkıya cevap veremedi"
  durumu da paketli sürümle saklanmalı (`KeySource::NetSkipped`); yoksa kısa ya da uzun şarkı her taramada
  yeniden analiz edilir.
- **Yöntem değişince parça sürümü artar; iki kaynak aynı slotta** (13 Kasım 2026, paketsiz ton bgate'e geçti):
  paketsiz yolun şarkı tonu `key.rs` kromasından bgate'e geçince aynı "paketsiz ton" slotunun hesabı değişti →
  yalnız `VERSIONS.key` 1 → 2 (şarkı çözülerek yeniden ton; kareler/ritim/ses yüksekliği/bas eskimez). Paketli
  sürüm ayrı tutulduğu için (`KEY_NET_BASE + key_net`) paketli kütüphanede yeniden hesap olmaz. Paketsiz yolun iki
  kaynağı (bgate; bgate cevap veremezse kroma) **aynı** sürüm slotunda saklanır: biri saklanıp öbürü beklenince
  gereksiz yeniden analiz olmaz (ton paketinin `NetSkipped` kalıbı gibi). Ölçülmüş eşik ürüne bağlanırken: güven
  ölçeği `key_net::confidence` biçiminde eşlenir (bgate `strength` 0,85 ↔ ürünün 0,35 eşiği; ön kayıt
  `docs/arastirma/ton-olcum/v2/BGATE-URUN.md`), seçicinin ağırlığı ölçülmeden değişmez. bgate şarkıya tek ton verdiği
  için bölüm tonları (kroma yolunun) verilmez (ağ gibi; iki yöntem karşılaştırılmaz). Çift örnekleme olmasın diye
  paketliyken bgate çalışmaz (ağ önceliklidir; `NetSkipped` yedeği kroma kalır). İnceleme iki ders verdi: ön kayıtta söz verilen
  eşlik testi (ürün yolu = ölçüm aracının yolu) yazılmadan kalmıştı ve gevşetilen bir test (`is_some()`) bozmayı
  kaçırıyordu; ayrıca sürüm artınca eski değeri yenilenene kadar **göstermek** gerekir (yoksa binlerce şarkılık
  kütüphanede Camelot saatlerce boş: `LEGACY_SHOWN_KEY_VERSIONS`).
- **Aktarımı başvurunun kendi çözdüğü seste de sına** (13 Kasım 2026, Essentia bgate → Rust): programın yolunda
  1441 parçadan 1'i farklı ton, 34 mp3'te güven 0,025'e kadar farklıydı; Essentia'nın `MonoLoader` çıktısı f32
  dosyasına yazılıp aynı aktarıma verilince 1441/1441 aynı (güven farkı ≤ 4·10⁻⁵). Farkın hepsi çözücüdendi: symphonia
  bazı mp3'lerde FFmpeg'den 1105+ örnek uzun ses veriyor (kodlayıcı gecikmesi olabilir), 22 050 Hz sesi rubato ve
  libsamplerate farklı çeviriyor. Algoritma hatası ile çözücü farkı böyle ayrılır (`ton_olcum bgate-ham`).
- **Saf modülün bozma sınaması küçük kopya projede** (6 Kasım 2026): `mut.py` her bozmada bütün `lyraska_lib`'i
  (tract, Tauri) yeniden derliyordu; 16 bozma ~1 saat. Yalnızca `rustfft`'e bağlı `rhythm_model.rs` aynı sürümlü
  bağımlılıkla tek dosyalık bir projeye kopyalanınca 45 sn. Kopyanın SHA'sı asılla aynı olmalı; test eklenince
  ikisine birden.
- **Testte sabit bekleme değil, ilerleyene kadar bekleme** (6 Kasım 2026, #240): "30 ms bekle, konum değişsin" yüklü
  Windows CI'da düştü. Başa saran değer (konum mod bölüm) yerine başa sarmayan sayaç izlenir, süre sınırıyla beklenir.
- **Testte "sorgudan önce alınan saat" üst sınır olamaz** (12 Kasım 2026): `durum_konumun_olculdugu_ani_bildirir`
  sorgudan önce saat okuyup `ölçüm ≤ o saat` diyordu; çıkış iş parçacığı arada yazarsa (yükte test kesilir) düşer.
  Program doğruydu (`ölçüm ≤ read_at_ms` hep sağlanır). Eskiliği sorgunun kendi `read_at_ms`'ine göre ölç.
- **Playwright tıklaması arayüzün uyandığı anda** (6 Kasım 2026, #236): fare pencereye girince sinema görünümü uyanır,
  cam denetimler (`backdrop-filter`) belirir; yazılımla çizen CI'da sayfa saniyelerce ağırlaşır. Önce `hover`, sayfa
  sakinleşince (göreli eşik) tıklanır.
- **Playwright'ın "tıklandı"sı kanıt değildir** (13 Kasım 2026, "Resim seç…", PR #326'nın koşusu): `click()` döndü,
  sayfa 2 ms'de yanıt veriyordu, pencere açılmadı. Playwright isabeti yalnızca ilk olayda (`pointerdown`) denetler;
  basma ile bırakma arasında düğüm değişir ya da örtülürse `click` başka öğeye gider ve tıklama yine "tamam" sayılır
  (bozmayla gösterildi: basınca beliren örtüde `click→BODY`). Sayfaya hiç olay ulaşmasa ya da sayfa yeniden yüklense de
  öyle. Chromium fare olayını işledikten sonra onaylar (kare durunca da; yalnız ~4,8 sn gecikir); yani `click()`
  döndüğünde işleyici çalışmış olmalıydı. Yerelde 18 koşulda (6×/20× kısma, `--disable-gpu`, sinema geçişinin
  çevresinde 100 ms adımlar) üretilemedi; CI'da sinema görünümünden tıklanan iki koşu (15,5 / 30,5 sn) geçmişti. Kök neden
  açık: denetim artık sayfada olayların hedefini, düğümün aynısı mı, sinemayı ve kareleri yazar (`scripts/lib/clickProbe.mjs`).
  Yeniden düşerse önce iletinin "sayfada:" kısmı okunur; bekleme ya da yeniden deneme eklenmez. 5 Aralık'ta (#344, iki koşu)
  fare düğmeye 30 sn'de gelemedi; ileti artık Playwright'ın bekleme kaydını ve düğmenin durumunu (kayıyor mu, ortada ne var) yazar.
  7 Aralık'ta main'in son üç push'unun ikisinde ve bir PR'ın iki koşusunda düştü; sayfanın yanıtı fare gelmeden 8,8 sn'ye
  çıkmıştı. Playwright kaydındaki son adım takıldığı adım değildir, yalnızca 5 sn dolduğunda ulaşılan adımdır. İleti artık
  ana iş parçacığının doluluğunu (CDP `Performance`: betik, yerleşim, stil) ve uzun görevleri yazar: dolu ise neden
  sayfanın işi, boşsa bekleme dışarıda (ekran kartı süreci). İlk ölçüm (#360'ın koşusu): fare gelmeden %71, sonra 15 sn'nin
  %89'u dolu (betik 6 sn, 134 uzun görev). Neden: sanal saat ilerlemezken sahne her karede aynı görüntüyü yeniden çiziyor.
  Tıklama denetimi artık fare ve tıklama boyunca sahnenin karelerini bekletir (`holdSceneFrames`; katmanlar yerinde, örten
  tuval bozmayla yine yakalandı).
- **Sahne denetimi yalnızca gerekince** (5 Aralık 2026, sahibinin kararı): PR sahneleri etkileyen bir dosyaya
  dokunmuyorsa (`scripts/lib/sceneInputs.mjs`; son 60 PR'ın 34'ü) üç Windows parçası atlanır; main'e push her zaman tam.
  Sahne denetiminin okuduğu yeni bir dosya eklenirse o listeye de eklenir. Test dosyaları (`*.test.*`) sayılmaz (10 Aralık).
- **Sinema görünümü ölçümü boyunca sayfayı uyanık tut** (12 Kasım 2026): `useIdle` 4 sn gerçek saatle çalışır; "denetimler
  görünürken" ölçen denetim fare hareketi + 1,2 sn bekleme + ölçüm yapar. Yavaş koşucuda ana iş parçacığı tıkanınca bu
  4 sn doluyor ("sinema görünümüne geçti (ölçülemedi)"). Çözüm `scripts/lib/keepAwake.mjs`: ölçüm boyunca her 0,5 sn
  `pointermove`; ürün kodu değişmez. Yeni "denetimler görünürken" ölçümü de `startKeepAwake`/`stopKeepAwake` kullanır.
- **Ağır işleri aynı anda çalıştırma** (6 Kasım 2026): 4 çekirdekte PyTorch (kendi iş parçacıklarıyla) + Demucs +
  `cargo` birlikte yük 11'e çıktı, hepsi yavaşladı. Öncelik ver: kaldığı yerden sürebileni durdur.
- **Beat This → ONNX** (6 Kasım 2026): `rotary_embedding_torch`'un önbelleği (`cache_if_possible`) kapatılmadan
  dışa aktarılırsa yanlış çıkar; `torch.onnx.export` modülü dönüşte eğitim moduna alır (dropout), karşılaştırmadan
  önce `eval()`. tract 0.23.9 modeli çalıştırıyor (fark ≤ 5·10⁻⁶).
- **ONNX dönüşümünü SHA-256 ile denetleyeceksen sabit katlamayı kapat** (7 Kasım 2026, #243): katlama açıkken bazı
  sabitler dönüştüren makinenin işlemcisiyle hesaplanıyor; yerelde iki çalıştırma ve iki Python sürümü aynı özeti
  verdi, CI'da son basamaklar farklı çıktı. `do_constant_folding=False` ile dosyada yalnızca ağırlıklar ve işlemler
  kalır, katlamayı tract yapar; CI'da da aynı özet.
- **"Yavaş" demeden önce aşama aşama ölç** (7 Kasım 2026, sahibi sordu): MUSDB ölçümü şarkı başına ~6 dk sürüyordu ve
  "yavaş" diye kabul edildi. Aşama aşama süre + çekirdek sayısı ölçülünce zamanın üçte ikisinde makinenin boşta olduğu
  görüldü (museval tek çekirdek, indirme ağ bekler); boru hattıyla ~2,5 kat hızlandı. İkinci, bağımsız denetim bellek
  (uzun şarkıda museval ~11,7 GB) ve torch iş parçacığı çekişmesini buldu. Uzun bir iş başlatırken `ps`/`free` ile
  birkaç dakika örnekle.
- **Disk sessizce dolar** (7 Kasım 2026): `TAURI_CONFIG` ile ve onsuz, `clippy` ve `test` derlemeleri crate'lerin
  ayrı kopyalarını kurar; `target/debug` 19 GB'a çıktı, `cargo test` hiçbir çıktı vermeden bitti. Uzun işten önce
  `df -h /`; gerekirse `target/debug` tamamen silinip yeniden derlenir.

- **Oynatıcı düzeltmesi arayüzün yolunda sınanır:** arayüz şarkıyı `Player::load` ile değil `open_track`'in üç
  adımıyla (`begin_transition` → `prepare` → `install`) açar. Yalnızca `load`'a konan bir koruma programda
  çalışmaz (#105'te öyle oldu); test komut gövdesini (`commands::open_on`) çağırır.
- **Geçişi yoldan değil sayaçtan anla:** aynı şarkı art arda çalınınca yol değişmez (hata avı A4); arayüz boşluksuz
  geçişi `gaplessCount`'tan anlar. Geçiş kilit dışında hazırlanırken gelen ayar `install`'da yeni oturuma yazılmalı;
  yoksa `begin_transition` anındaki kopya kalır.
- **Arayüz işi sahte çekirdekle tarayıcıda görülür:** testler geçse de şarkıya özel kapakta iki hata yalnızca
  önizlemede çıktı (hücrenin `overflow: hidden`'ı menüyü kırptı; `AlbumArt` isteği yeniden kurarken yeni alanı
  düşürdü). Satır içindeki açılır menü `createPortal` ile `body`'ye konur. Önizleme betiği `check-scenes.mjs`'in sahte
  çekirdeğini örnek alır: bilinmeyen komuta `null` yerine durum nesnesi döner, yoksa arayüz çöker.

- **Tam ekran katman tıklamayı yutar:** "Kendi resmin"in çubuk tuvali "Resim seç…" düğmesini örttü; Testing Library'nin
  `fireEvent.click`'i bunu göremez (sahibi programda fark etti). Sahnelerin tam ekran tuvallerine
  `pointer-events: none`; düğmeli her sahne katmanı `check:scenes`'te gerçek fareyle tıklanır (Playwright önce
  düğmenin en üstte olduğunu denetler).
- **Güvenli modun koruması yapının içinde olmalı:** kendi sahnelerimizde parlaklık tek çarpandan gelir (`sceneLevel`;
  güvenli modda hız sınırlı); güvenilmeyen içerik (MilkDrop) güvenli modda parlaklık freninden geçer (`flashGuard.ts`, kanıtı
  `flashGuardMath.ts`). Her yeni sahne gerçek tarayıcıda ölçülür (`check:scenes`): durağan iki görüntü yetmez,
  zamana bağlı ölçüm gerekir.
- **Dışarıdan gelen dosya güvenilmezdir** (`.milk`, `.lrc`, şarkı haritası): boyut/satır sınırı, döngü sınırı,
  yol doğrulaması (yalnızca seçilen klasör, kısayol bağlantısı yok, ağ paylaşımı yok), `eval` yok. Dışarıdan
  derlenmiş kod yalnızca kum havuzunda (`wasmi`: yakıt + bellek sınırı).
- **Önce ölç, sonra değiştir:** kum tepelerindeki "basamak" hatası gürültü fonksiyonunda sanıldı; ekran kartındaki
  değerler okununca sorunun ışıklandırmada olduğu görüldü. Varsayımla kod değiştirmeden önce sayıya bakılır.
- **Opus (23 Ekim 2026):** Symphonia'nın Matroska/WebM okuyucusu süreyi, sarmayı ve başlığı bilmiyor; çözüm
  `decode.rs`'te (sarma baştan okuyarak, zaman TOC baytından). Kısa tek kümeli test dosyası sarma hatasını gizledi:
  sarma uzun, tekrarsız sinyalle ve baştan çözülen sesle örnek örnek karşılaştırılır.
  Sondaki dolgu için Segment `Duration` güvenilmez (ms yuvarlak, dolguyu da sayar); kesin kaynak son bloğun `DiscardPadding`'i (`audio/matroska.rs`).
- GLSL kaynakları TypeScript şablon metni içindeyse yorumlarda ters tırnak işareti kullanılmaz; şablon metnini kapatır.
- **Dosya türü içinden tanınır, uzantısından değil** (23 Ekim 2026): sahibi yt-dlp'nin `.webm`'lerini elle `.opus`
  yaptı; içi Matroska kaldı, uzantıya bakan kod ön boşluğu iki kez attı (6 ms) ve sarma kaydı. EBML imzası
  (`1A 45 DF A3`) okunur; uzantı yalnızca dosya okunamazsa yedek.
- **Kapak yalnızca dosyanın içinde değildir:** gömülü kapak yoksa yandaki resim (`Şarkı.jpg`, `Şarkı.opus.webp`) okunur.
- **Sahibine dosya silen betik verilmez** (ya da önce işin başarısı denetlenir): başka bir sohbetin verdiği kapak
  gömme betiği ffmpeg hata verince yarım çıktıyı başarı sanıp sahibinin orijinal şarkılarını sildi.
- **Windows'ta klasör izleme sessizce ölebilir** (24 Ekim 2026): `notify` klasör kaybolunca ya da G/Ç hatasında
  izlemeyi haber vermeden bırakır, olay tamponu (16 KB) taşınca da haber vermez. Bu yüzden izleme kendini onarır
  (2 dk), 30 dk'da bir güvenlik taraması vardır; bütün sürücü kaynakta yeni klasör ancak içinde şarkı varsa tarama
  başlatır, yalnızca değişen alt klasör taranır.
- **Analiz, doğrusu bilinen seste ölçülmeden değiştirilmez** (24 Ekim 2026): oturumda gerçek şarkı yok (ağ yalnızca
  GitHub). Drop için `docs/arastirma/drop/uret.py` yeri tam bilinen deneme şarkıları üretir; geliştirme ve
  görülmemiş doğrulama seti (ayrı tohumlar) ayrı tutulur, eski algoritma da aynı sette ölçülür (ezber olmasın).
- **Sentetik set fazla temizse yöntem yanıltır** (29 Ekim 2026, tempo oktavı): yalnız davul + pad'li sette "snare her
  vuruşta mı" öz-ilintisi kusursuz ayırdı; sete akor vuruşları (klavye/gitar) eklenince hip-hop'u iki katına çıkardı
  ve bırakıldı. Üreticiye orta bantta tonal ritim eklenir. Bant seviyeleri desibeldir: artışları sessizlikten çıkan
  kısık sesi de sayar; "hangi davul yüksek" sorusu doğrusal güçle sorulur. 60 kare/sn'de kare sınırına düşen vuruş
  (144 BPM sekizliği = 12,5 kare) iki kareye bölünür; tepe yerine üç karelik toplam alınır.
- **Gerçek kütüphane sentetiğin göremediğini gösterir** (1 Kasım 2026, köy işi): sentetik tempo setleri iyiyken
  sahibinin şarkılarında hardstyle/frenchcore yarım tempodaydı. Aynı kaydın iki biçimi (m4a + mka) doğrusu
  bilinmeden tutarlılığı ölçer. Doğru tempo yayımlanan kaynaklardan toplanır; eşik doğru sınıfın en yükseğinden pay
  bırakılarak seçilir; değişiklikten sonra kütüphane yeniden ölçülür ve değişenlerin **hepsi** sınıflanır (düzelen,
  bozulan, yanlıştan yanlışa, bilinmeyen). İç değerler geçici bir testle yazdırılır, commit edilmez.
- **Commit'ten önce `cargo clippy --all-targets`:** yalnızca kütüphaneyi derlemek örneklerdeki (`examples/`)
  uyarıyı göstermez; CI hepsini derler.
- **Drop ölçü başına yapıştırılmaz:** vuruş ızgarası kayabilir (yarım tempo, sessizlik); an basın döndüğü karedir.
- **Push'tan önce filtresiz `cargo test`** (24 Ekim 2026): yalnızca `library::` çalıştırınca göçün kırdığı
  `storage` tablo listesi testi CI'da yakalandı. Yeni komut eklenince `check-scenes.mjs` sahte çekirdeğine de eklenir
  (bilinmeyen komuta durum nesnesi döner, `.map` arayüzü çökertir).
- **Parlama kanıtı çizilenin aynısını modellemeli** (24 Ekim 2026): "Kendi resmin"in ilk kanıtı ortalama arka plan ve
  doğrusal karışım varsaydı; bağımsız denetim sRGB karışımı, en kötü piksel ve gölgeyle gerçek bir aşım buldu.
  Doğrusu: tarayıcının çizdiği gibi çizen test + her karede ışık bütçesi (`limitExtents`).
- **Görsel taklitte tahmin değil ölçüm:** sahibinin ekran kaydında ses de var; çubuklar kare kare ölçülüp sesle
  hizalanınca eksen doğrusal 20–2000 Hz çıktı (tahminle logaritmik yapılmıştı, bas bu yüzden düzdü).
- **React 19'da `requestAnimationFrame` içindeki `setState` o kareye yetişmez** (29 Ekim 2026, söz zamanlaması): güncelleme
  kare boyandıktan sonra işlenir, ekrandaki konum bir kare geride kalır (deneyle 60 karenin 0'ı aynı karede);
  `flushSync` ile 60/60. Her karede yeniden hedeflenen CSS geçişi (ör. `transition: opacity 0.12s`) ~geçiş süresi
  kadar gecikme süzgecidir: zamandan hesaplanan değere geçiş konmaz. Konum karenin damgasıyla okunur (`frameTime`).
- **Başsız Chromium'da kare hızı ekran kartı işinden düşer:** sahne ve cam katmanlar (`backdrop-filter`) yazılımla
  çizilince kareler ~110 ms'ye çıkar, ana iş parçacığı boşta görünür (profil "idle"). Zamanlama denetimi kare
  hızından bağımsız yazılır (olayın göründüğü karenin aralığı); `waitForFunction` yoklaması yerine sayfa içinde beklenir.
- **Mutasyon deneyinde derleme sonucu denetlenir** (30 Ekim 2026): kasıtlı hata kullanılmayan içe aktarma bırakınca
  `npm run build` sessizce düştü, denetim eski `dist/`'i çalıştırıp "geçti" dedi (hata yakalanmıyor sanıldı).
- **Söz saati denetimi kare titremesini programın hatası saymaz** (12 Kasım 2026, yavaş Windows koşucusunda "%95'i 9,8 ms,
  sınır 9,7" düşüşü): kök neden ürün değil ölçümdü. Kareler 16,7 ↔ 33,3 ms arasında salınınca (yazılımla çizim) program
  sonraki karenin süresini bilemez; son aralıklardan tahmin eder ve tahminle gerçek fark kadar (≈ kare farkı) sapma
  kaçınılmazdır. Ölçüm tek bir genel ortanca kullanıyordu; 33 ms'lik aralıktan sonra gelen 16,7 ms'lik karede hata −14,6 ms
  çıkıyordu. Ses gecikmesi (0/100 ms) ilgisizdi. Yerelde `SCENE_CPU_THROTTLE=6` (CDP işlemci yavaşlatma) ile üretildi:
  %95 14,6 ms → düzeltmeyle 2,0 ms. Düzeltme: görünme anı, programın tahmini (`programFrameMs`, `FrameClock` ile bire bir;
  parite testi var) ile gelen kare arasındaki aralık sayılır (`shownRange`, scripts/lib/lyricClock.mjs). Sınır gevşemedi:
  düzenli karede aralık bir noktadır ve +16 ms'lik sistematik gecikme mutasyonu 1× ve 6×'te yine "sapıyor" der. Kalan risk:
  tahmin işlevi bozulursa aralık genişler; parite testi bunu yakalar. `scripts/check-scenes.mjs` artık %95/%99'u her
  koşuda yazar. "Kendi resmin" söz denetimi 4–6× yavaşlatmada ayrıca düşüyor (satır belirmesi 170 ms; sahne ağır): ayrı iş.
- **"Kendi resmin" söz denetiminin 6×'te düşmesi ürün değil düzenekti** (12 Kasım 2026): sahte çekirdeğin saati sayfa
  yüklenince başlıyordu, çalma düğmesine basılınca değil. 6× işlemci yavaşlatmada "Kendi resmin" sayfası genel
  görünümden ~1 sn geç açılıyor (`toggle_playback` 62,3–62,7 sn, genel görünümde 61,3), ilk satır (62,0 sn) sözler
  istenmeden (`track_lyrics`) biterdi: "satır 1 belirir 170–720 ms geç", "kelime geç". Saat artık ilk `toggle_playback`'te
  başlar. Gevşetme yok; ürün kodu aynı `lyricTime` yolunu kullanır. Bozma: `lyricTime`'a +40 ms eklenince 1× ve 6×'te
  her satır "geç" der. "−39 ms erken" olayı bu koşuda yeniden üretilemedi; 6×'te tek tük (−4…−13 ms) erken olay kare
  titremesidir (bkz. yukarısı), ayrı bir hata değil.
- **Zamanlama modeli denetimde tekrarlanmaz:** ilk söz denetimi programla aynı sabiti (1/60 sn, simetrik IPC,
  düzenli kelime aralığı) kullandı; bağımsız inceleme bunu buldu. Ekrana çıkış anı programdan bağımsız ölçülür
  (bir sonraki karenin damgası), değişkeler ağır sahne ve asimetrik IPC içerir.
- **İnceleyenin testi anlattığı senaryoyu sınamalı:** "duraklat-sürdürde sıfırlanıyor" bulgusunun testi her seferinde
  yeni bileşen kuruyordu (ilk açılışı sınıyordu, orada düzeltme imkânsız). Test senaryoya göre düzeltilir, eski kodda
  düştüğü gösterilir, nedeni yazılır.
- Testler arasında sızan sahte çekirdek durumu (`usePlayer.test.ts`'te `backend.busy`) sonraki testi sessizce
  kilitler (zaman aşımı): yeni `describe` kendi `beforeEach`'iyle sıfırlar.
- Betikle metin değiştirirken eşleşme sayısı denetlenir (`count == 1`): bir CSS değişikliği Ayarlar başlıklarının
  büyük harfini de sildi.

- **Sentetik sette model üretecin izini öğrenir** (29 Ekim 2026): drop v2'de üreteç her yükselişe parlak riser koyduğu
  için model "dropta tiz düşer" diye öğrendi (gerçekte artar) ve rock bozuldu; tempo düzeltmesi maksumu 2× yaptı.
  İkisini de **kendi üretecini sıfırdan yazan** bağımsız inceleme buldu. Kural: inceleyen ajan modelin üretecini değil
  kendi karşı örnek üretecini kullanır; ağırlıklar kanıtın fiziksel yönüyle sınırlanır; ayar türü dışarıda bırakan
  çapraz doğrulamayla yapılır; son sınama seti kod bittikten sonra üretilir; "hiçbir türde eskinin altına düşme" ve
  şarkı şarkı eski/yeni karşılaştırması raporlanır. Türk müziği (maksum, aksak, arabesk) sette mutlaka olur.
- **Aralıklı test hatası çoğu zaman gerçek hatadır** (29 Ekim 2026): klasör izleme testi CI'da iki kez düştü; yerelde
  döngüyle (`for i in $(seq 1 100)`) 1/30–1/44 yeniden üretildi; kök neden Linux inotify'da yeni alt klasöre hemen
  yazılan dosyanın kaçmasıydı (`FreshDirs`). Bir kez yeniden çalıştır; yine düşerse yerelde döngüyle üret, kök nedeni
  bul.
- **Zaman sınırı 60 Hz'e sabitlenmesin** (31 Ekim 2026): söz saati denetimi "yarım kare = 8 ms" diyordu; CI makinesi
  yavaşken (kareler 18–20 ms, sıkı yolun hemen altı) titreme 8,4–9,7 ms ölçüldü, ortalama ~0, kod değişmemişti (#168
  yalnızca Rust). Sınır artık ölçülen karenin yarısı (`scripts/lib/lyricClock.mjs`, 60 Hz'te yine 8 ms; sahibinin
  onayıyla). Kare süresine bağlı bir sınır ölçülen kare süresinden hesaplanır; bir karelik gecikme yine yakalanır.
- **Süre bütçesi testleri duvar saatiyle değil iş sayısıyla** (12 Kasım 2026): eşlenmiş süzgeç tasarımının bütçe testi
  iki süreyi oranlıyordu (7 denemenin en kısası bile); paralel `cargo test`'te yük yalnızca ilk ölçüme denk gelince
  düştü (oran 3,75; yerelde ilk ölçümü kısıtlayınca 12/28). Şimdi yalnızca `#[cfg(test)]` sayaç hesaplanan noktaları
  sayar (`biquad::work`; iş parçacığına yerel, ses yoluna maliyetsiz); bütçe ölçülen iki sürümün geometrik ortası.
- **Önizleme tuzakları:** başsız Chromium'un hızlandırılmış 2D tuvali bazı karelerde eski kareyi gösterir
  (`--disable-accelerated-2d-canvas`); "Kendi resmin" önizlemesinde sahte çekirdek `getVisualSpectrum` vermezse çubuklar
  32 banttan basamaklı çizilir — çubuklar gerçek sesten `spectrum.rs` modeliyle (Python eşi) üretilir, video sesli olur.
- **CI işi bölünürken eski ad korunur:** koruma kuralı denetimi adıyla bekleyebilir; parçalı işin yanında eski adla bir
  "ortak sonuç" işi kalır (`Sahneler (Windows, Edge)`, `Windows (Clippy, testler, kurulum dosyası)`).
- **Sahte çekirdek ana iş parçacığında çalışır, gerçek çekirdek ayrı süreçte:** sahne denetiminde sahte çekirdeğin
  zamanlayıcısı ağır sahnede ana iş parçacığını bekler, "okuma anı" gecikir; gerçekte gidiş beklemez, yalnızca yanıt
  bekler. Bu fark ortak saatin aşırı yükte 37 ms geç kalmasını gizliyordu (30 Ekim). Zaman ölçen sahte çekirdekte
  okuma anı gönderme anından sabit uzaklıkta yazılır.
- **Güvenli modda ışın ve kamera (Işık Ustası, 30 Ekim):** parlaklığı hız sınırlamak yetmez; hareket de parlama
  sayılır. Kameraya dönük geçen geniş ışın konisi ya da kayan kamera, ince parlak ışınları küçük bölgelerde karede
  0,13 değiştirir. Çözüm: güvenli modda tek, yavaş süzülen çekim (kamera ≤ 0,5 m/sn); hedefinden uzak ışın önce söner,
  karanlıkta döner, hizalanınca yanar; sarma (ok tuşu basılı) hiçbir şeyi bir karede oturtmaz. Ölçüt bölge başına
  (sahne kaldırıldı; kodu ve karşı örnekleri yedek dalda `claude/eloquent-shannon-0eigyf-yedek-isik-ustasi`).
- **tract'ın AVX çekirdekleri `vzeroupper` yapmadan döner** (30 Ekim 2026, bağımsız inceleme): modeli çalıştıran iş
  parçacığındaki sonraki SSE kayan nokta işi Intel'de ~19 kat yavaşlar (söz yerleşimi 0,8 → 15 sn). Model her zaman
  kısa ömürlü ayrı iş parçacığında çalıştırılır (`lyrics_model.rs`); test `model_cagiran_is_parcacigini_yavaslatmaz`.
- **Hız bulutta değil, kullanıcının işlemcisinde ölçülür** (31 Ekim 2026): söz modeli bulutta gerçek zamanın 0,47
  katıydı, sahibinin Ryzen'inde 15,5 katı. Neden: tract'ın int8 çarpımı bulutta VNNI çekirdeğini, ev işlemcisinde
  (VNNI'siz) AVX2 çekirdeğini kullanıyor (1,2 G işlem/sn; f32 ~99 G). Bulmanın yolu katman katman süre
  (`run_plan_with_eval`) ve işlem sayısı / süre hesabı oldu. Çözüm açılışta `W = (W_q − z)·s` ile f32
  (`dequantize_matmuls`; 29–40 kat hızlı, bellek 2,6 GB). Yeni model ya da çalıştırıcıda önce VNNI'siz işlemcide ölç.
- **Belgedeki boyut varsayımını koddan önce ölç** (31 Ekim 2026): denetim emisyonları "~60 sütun, ~1 MB" sanmıştı;
  model 410 harf sütunu veriyordu (~7,5 MB/şarkı). Gerçek modelle 1 dakikalık ölçüm tasarımı değiştirdi (yalnızca
  gereken sütunlar, kayıpsız, ~0,6 MB).
- **Modelin kare geometrisi sorulmadan varsayılmaz:** wav2vec2 tipi modelde kare 400 örnek alıcı alan, 320 adım;
  karenin merkezi 320·j + 200 (araştırma (j + 0,5)·320,64 sayıyordu, ikinci yarı 20 ms geç). Deneme modeli gerçek
  geometride olmalı (Reshape tabanlı deneme modeli hatayı göremedi).
- **Ters mühendislikte kısa ekran kaydı yanıltır (30 Ekim):** 4 sn'lik kayıtlardan çıkan ölçek "Kendi resmin"
  çubuklarını orijinalin 0,72 katı bırakmıştı; sahibinin kaydındaki ses de Windows iyileştirmesiyle bozuktu. Doğrusu:
  orijinal dosyanın tamamı ve kendi sesi, aynı saniyeler, Lyraska'nın çıktısı gerçek kodla üretilip (Rust crate +
  PhotoScene) yan yana videoyla sahibine gösterilir.
- **"Kendi resmin" çubuk rengi (30 Ekim, sahibinin seçimi; 24 Ekim'deki "birebir" kararının yerine):** resmin baskın
  tonu en yakın saf tona oturur (8 ton); riskleri (sınırda ani değişim, gök mavisi → camgöbeği) söylendi. Çubuk
  boyu yumuşak tavanlı (0,7'nin üstü `tanh`).
- **Ölçüm denetiminde uzun kare:** sonraki kare gecikince bu karenin ekrana çıkış anı bilinemez; denetim aralık kabul
  eder (en erken kare başı + bir kare, en geç sonraki kare başı). CI'nın ekran kartsız Windows'unda "Kendi resmin"
  karelerinin %12'si uzun.
- `photoScene.test.ts`'in iki testi 2–5 sn sürüyor (5 sn sınırına yakın); yüklü CI'da bir kez süreyi aştı, yeniden
  çalıştırmada geçti (30 Ekim). Yinelenirse önce sahibine sorulur (mevcut test).
- **Biquad tepkisi alçak frekansta φ biçimiyle hesaplanır** (`biquad::phi`): cos(w) biçimi yüksek örnekleme hızında
  kutuplar 1'e yaklaşınca birbirine çok yakın sayıları çıkarır (192 kHz'te 10 Hz'te ~%0,5, ~0,02 dB gürültü). EQ'nun
  tepe taraması bu gürültüyü "tepe kaçırma" sanıyordu (1 Kasım).
- **CodeQL "eksik çok karakterli temizleme":** tekrar eden `replace` döngüsünü de kabul etmez; metni kesmek (`slice`)
  kabul edilir.
- **Bu oturumun GitHub yetkisi:** yalnızca oturum dalına ve `claude/clever-euler-pmhee7-yedek-*` adlı yedek dallara
  push edilebilir; başka dal silinemez (403) — sahibi `/branches/all` sayfasından siler. Yarım iş oturum kapanmadan
  yedek dala gönderilir (geçici bilgisayar silinir).
- **Disk:** `CARGO_TARGET_DIR` unutulursa her çalışma kopyası kendi `target`'ını kurar ve disk dolar; önizleme ham
  kareleri (GB'larca) iş bitince silinir.
- **Ses yüksekliğinde kanal ağırlığı kanalın yerinden gelir, sayısından değil** (5 Kasım 2026, EBU Tech 3341 uyumu):
  ağırlık "6 ve üstü kanalda 4. ve 5. kanal 1,41" diye sayıdan veriliyordu; 5.0'da çevre 1,0 sayıldı (durum 6: −23,39
  LUFS, sınır ±0,1), 7.1'de arka ile yan, 6.1'de arka orta ile yan sağ yer değiştirmişti. Symphonia kanalları maskenin
  bit sırasıyla verir (`TrackInfo::channel_layout`); ağırlık BS.1770-5 Ek 3 Tablo 4'ten (yatayda 60°–120° 1,41, LFE 0,
  gerisi 1,0; 5.x'in arka çifti çevre sayılır). Uyum sinyalleri belgenin tablosundan okunur, özetten değil; durum
  20–23'ün süzgeci belgede yazmaz, 4·fs'deki süzülmüş tepe ayrıca ölçülerek seçilir (~−0,15 dB).

- **Test kalitesi mutasyonla ölçülür, kapsamayla değil** (5–6 Kasım 2026; `docs/arastirma/test-kalitesi/`): kod
  bilerek bozulur, testlerin düşüp düşmediğine bakılır (`cargo mutants --shard k/n` örneklem, `--lib` yeniden
  sınama). Kaçan her bozma sınıflanır: gerçek açık, eşdeğer (kanıtla), anlamsız. Yeni test önce bozmayla düşer.
  Beklenen değer standarttan, bağımsız hesaptan (NumPy), metamorfik ilişkiden ya da el hesabından gelir; kodun
  kendi çıktısı asla. Kaçanlar en çok "bağlantı" kodundaydı (A/B karşılaştırma, geçiş kazancı), hesapta değil.
- **symphonia kanal düzenini kanal sayısından uydurur** (6 Kasım 2026): maskesiz WAV, `fix_wave_channel_mask` ve
  MP4 LPCM'de `Position::from_count` (4 kanal → FL FR FC LFE, 5 → FL FR FC LFE RL). Kanal yerine dayanan hesap
  (BS.1770 ağırlıkları) bu uydurma düzeni "bilinmiyor" saymalı; yoksa 5.0'da LFE'yi ölçmez, arka kanalı yanlış tartar.
  BS.1770-5: L, R, C 1,0; 60°–120° yükseklik < 30° 1,41; LFE dışarıda. ffmpeg bütün BACK/SIDE'ı 1,41 sayar (7.1'de
  farklı), libebur128 standarda uyar.
- **Windows'ta `"%1"` dosya başına bir süreçtir** (12 Kasım 2026, "Birlikte aç" incelemesi): Explorer'da on dosya
  seçip "Birlikte aç" demek on ayrı `lyraska.exe` başlatır; çalışan kopyaya dosyalar partiler hâlinde gelir. Her
  parti sırayı değiştirseydi çoğunlukla yalnızca sonuncusu çalardı. Çözüm: toplama penceresi (`lib/launchBatch.ts`,
  ilk parti değiştirir, 1,5 sn içindekiler sona eklenir, üst sınır 15 sn). Açılıştaki dosyalar ile kaldığı yerden
  sürdürme de tek yerde (`usePlayback` açılış kararı) karara bağlanır: iki yerde ayrı ayrı yarışırsa biri ezer.
- **Tauri `bundle.fileAssociations` varsayılan çaları ezer** (12 Kasım 2026): NSIS şablonu her uzantının
  varsayılan sınıfını (`HKCU\Software\Classes\.mp3`) kendisine çevirir, `OpenWithProgids` yazmaz. Yalnızca "Birlikte
  aç" listesine girmek için `installerHooks` (`src-tauri/windows/hooks.nsh`) kullanıldı; video kapları (mp4, webm)
  kasıtlıca kayıtta yok.
- **Tuzak: symphonia CRC'si tutmayan LAME etiketini bütünüyle atar** (13 Kasım 2026, bağımsız incelemenin bulgusu):
  gecikme ve dolgu da gider, MP3 baştan ~25 ms geç ve sondaki dolguyla çalar (boşluksuz albümde şarkı arası boşluk,
  LRCLIB sözleri ve içe aktarılan haritalar +25 ms). FFmpeg (`mp3dec.c`) gecikmeyi CRC'ye bakmadan kullanır, CRC
  yalnızca ReplayGain'i onaylar; Lyraska da öyle yapar (`gapless::mp3_lame_trim`). FFmpeg'in kendi yazdığı "Lavc"
  etiketinde symphonia CRC'ye hiç bakmaz: deney dosyası için kodlayıcı adı "LAME" yapılmalı. Kod yolu çözülen sesi
  değiştirince spektrum sürümü artırılmaz (bütün kütüphane): yalnızca etkilenen dosyaları bulan ucuz bir yol aranır
  (burada göçle yeniden okuma + çözücünün bayrağı). mp3gain 1.6.2 Info çerçevesini atlar (kaynakta `Xingcheck`), CRC'yi bozmaz.
  Çözülen ses kayınca kullanıcının o sese göre kaydettiği zamanlar da kayar (orkestratörün kararı: bırakılmaz,
  düzeltilir): "kaydırıldı" işareti verinin **kendi dosyasında** durur (`timeline`), ayrı bir kayıtta değil; böylece
  yedekten dönen eski dosya da bir kez kaydırılır. Kaynağı belirsiz zaman (sözler) kaydırılmaz.
- **Kod yolu çözülen sesi değiştirince önbellek "eski" olmalı, ama bütün kütüphane değil** (13 Kasım 2026, mp3-gecikme
  incelemesi): spektrum sürümünü artırmak tüm kütüphaneyi yeniden analiz ettirir. Yalnızca etkilenen dosyalar için
  `analyses` tablosuna `timeline` sütunu konuldu: kütüphane içi dosya göç + yeniden okumayla (`apply_changes` yalnızca
  `timeline < TIMELINE` olanı eskitir, idempotent — `own_mp3_trim` kalıcı özellik, tek başına "sil" demek değil),
  kütüphane dışı dosya çalınınca (`track_analysis` önbelleği atlar) yenilenir; etkilenmeyen dosya bir kez damgalanır.
  Eski analize göre eşleşen harita `timeline: 1` yazıp kalıcı bozulmasın diye önce analiz güncellenir.
- **Herkesin kullandığı test seti, önceden eğitilmiş modelde üst sınır olabilir; yeni tarihli kayıtla ölçülür** (13 Kasım 2026, S3c): GTZAN'da
  CLAP %86,6, EffNet %82,1, MERT %80,3; modellerin eğitim tarihinden sonra yayımlanmış Jamendo parçalarında (sanatçıya
  göre bölme) %66,7, %49,4, %47,2: sıralama bile değişti. Gömme seçimi yeni tarihli kayıtla ön kayıtlı ölçülür.
  Ayrıca: isabet aynı kalsa da gömme bozulabilir (CLAP'te STFT/mel çekirdeği fp16'ya yuvarlanınca kosinüs 0,70'e
  kadar düştü, isabet değişmedi); ağırlık sıkıştırmada isabetle birlikte kosinüs dağılımı denetlenir. Kısaltılmış
  pencere (ortadaki 30 sn) tam kapsamadan 9 puan kötü (`docs/arastirma/tini-olcum/S3C-SONUC.md`).
- **HPSS davulun vuruş anını vermez, kick'i bozar** (13 Kasım 2026, davul karnesi): `hpss.rs` MDB-Drums'ta kick 0,31,
  HPSS'siz düz bant enerjisi 0,61; Demucs davul kökünde de aynı (HPSS 0,54, bant 0,75). Kısa, dar bantlı bas davul 30–150
  Hz'te frekans ortancasına "ezgisel" görünüyor. Davul öğesi için hazır ADT modeli (ADTOF) ayrıştırma + seçiciden iyi.
  Ölçümde ızgaranın ucuna dayanan ayar varsa ön kayıt dışı geniş ızgarayla "hüküm ızgaraya bağlı mı" bakılır.
- **Hazır modelle ölçümde eğitim verisi sızıntısı aranır** (13 Kasım 2026, davul karnesinin ikinci incelemesi): HTDemucs'un
  eğitimindeki MUSDB18'de MDB-Drums'ın 12 parçası vardı; ADTOF'un ağırlığı ENST'yi görmüş olabilir (senaryo adı kodda yok).
  Ön kayda "her modelin eğitim seti × ölçüm seti kesişimi" adımı yazılır; resmî arşivin içerik listesi uzak okunabilir
  (`kaynak-ayristirma/musdb/uzak_zip.py`). Görülen / görülmeyen alt küme türle çakışabilir: Demucs'suz bir aday da ölçülür.
- **Eski Keras kodu yeni TensorFlow'da** (13 Kasım 2026): `tf.keras.optimizers.legacy` hatası `pip install tf_keras` +
  `TF_USE_LEGACY_KERAS=True` ile resmî kod değiştirilmeden çözülür (ADTOF, TF 2.21). Python < 3.12 isteyen paket
  (Spleeter) için makinede `python3.11` var. Zenodo'dan büyük arşiv 8 paralel aralık isteğiyle ~10 kat hızlı iner.

- **Keras ağırlığını ONNX'e TensorFlow'suz çevirmek** (13 Kasım 2026, davul paketi): `save_weights`'in `.index`'i
  sıkıştırmasız bir LevelDB tablosu, değerleri `BundleEntryProto`; ~100 satırlık okuyucu (varint + blok önekleri) ve elle
  kurulan ONNX (`davul-modeli/onnx_cevir.py`) yeter. Sahibinin bilgisayarına TensorFlow (~600 MB) gerekmez, katlama
  olmadığı için çıktı onnx 1.22 ve 1.23'te bayt bayt aynı. Aynı Keras modelinden `tf2onnx` 1.17'nin ürettiği ONNX
  onnxruntime'da elle yazılanla **bit bit aynı** çıktı verdi (MDB 23 parça, fark 0); ikisi de Keras'tan ≤ 2,7·10⁻⁶.
  Keras GRU (`reset_after=True`) = ONNX GRU `linear_before_reset=1`, kapı sırası ikisinde de z, r, h.
- **tract'ın GRU'su sabit dizi uzunluğu ister** (aynı gün): birleşik `GruSeq` yalnızca somut `seq_len`'le kurulur
  (`tract-onnx` `rec/common.rs`); ONNX'te `T` sembolik bırakılır, Rust her pencere için somut şekille plan kurar. Uzun
  şarkıyı tek seferde vermek ilk evrişimde 32 × T × 84 tutar: örtüşen pencereler (ADTOF'un kendi uzun şarkı kuralı:
  ısınma 412) ve son pencere sona hizalı (dolgu yok).
- **madmom'un `remix`'i int16'yı keser** (aynı gün): stereo int16 WAV'ın ortalaması `astype(int16)` ile sıfıra doğru;
  float WAV'ı int16'ya çevirmeden okur ve pencereyi bölmez. Birebir karşılaştırmada madmom'un `SignalProcessor`
  çıktısı dosyaya dökülüp Rust'a verilir (`paket_sinyal.py`); ürünün yolu ayrıca ölçülür.
- **"Ses yükselmez" sinüsle kanıtlanmaz** (6 Aralık 2026, P7'nin bağımsız incelemesi): genlik yanıtı tepesiz bir
  yüksek geçiren (Butterworth) bile keskin kenarlı seste dalga biçiminde aşım yapar; süzgeç süpürmesinde kare dalganın
  tepesi girişin 2,6 katı, yankının gönderiminde 1,85 katı çıktı. Sinüs testleri bunu görmez; tepe iddiası kare ve
  testere taramasıyla (1 Hz – 2 kHz) sınanır, iddia "genlik yanıtı" ile "tepe" diye ayrı yazılır.
- **C/C++ kütüphanesinin çöküşü Rust'ta yakalanmaz** (6 Aralık 2026, Bungee incelemesi): Bungee 64 Hz altı ve aşırı
  örnekleme hızında süreci SIGSEGV ile düşürüyordu; `panic = "abort"` bile değil, doğrudan çöküş. Yabancı koda giden
  her değer (hız, uzunluk, kanal) Rust tarafında aralık denetiminden geçer; aralığın dışı hata türüyle reddedilir.
- **Ölçüm aracının "vuruş farkı" sesten ölçmez** (7 Aralık 2026, P6 bağlama): `gecis_olcum` bilinen vuruşları oynatıcının
  konum hesabıyla eşler; zaman eşlemesi aynı iki yol (varispeed, germe) aynı sonucu verir, ses ne olursa olsun. Sesi
  sınayan ölçüm ayrıca gerekir (zarf kayması, `playbackVsDecodedEnvelope`). Genel ders: bir ölçütün neyi gerçekten
  ölçtüğü, yeni yol eklenince kodundan yeniden okunur.
- **Yeni yol eskinin örtük sözleşmesine uymalı** (aynı gün, bağımsız inceleme): çözme döngüsü dönüştürücüyü bazen iki kez
  boşaltır; eski yeniden örnekleyicide ikincisi boş çıktıydı, germede hataydı ve çalma duruyordu (şarkı pencerede
  bitince). Bir bileşenin yerine geçen kod, eskinin tekrar çağrı ve boş girdi davranışını testle aynen taşır.
- **`useEffect` yük altında geç çalışır; ref'teki bekleyen hedef isteğe bağlanmalı** (7 Aralık 2026, CI'da Otomatik DJ
  odak testi): önceki önerinin odak etkisi tıklamadan sonra çalışınca "Buradan değiştir"in hedefini harcıyordu (8
  paralel koşuda 32'de 2). Bekleyen hedef istek anındaki seti taşır, yalnızca farklı set gelince alınır
  (`focusAfterResult`; sonra 64'te 0). Yük altında tekrarlamak (paralel koşu) yarışı görünür yapar.

## 6. Lisans dersleri

- "Ticari kullanım yasak" (NC) lisanslar GPL-3.0 ile çelişir (GPL satma hakkı da verir): depoya ve herkese açık
  sürüme girmez. İstisna (6 Kasım 2026): yalnızca sahibinin bilgisayarında kurulan model paketleri (CLAUDE.md "Yerel
  model paketleri"). Lisansı yazılmamış eser "tüm hakları saklı"dır; depoya ve herkese açık sürüme girmez. Yerel
  pakette sahibi bu riski bilerek kabul etti (6 Kasım 2026).
- Yapay zekâ modellerinde **kod, ağırlık ve eğitim verisi** ayrı ayrı denetlenir (ör. Demucs ağırlıkları "yalnızca
  araştırma"; MUSDB18 NC).
- npm paketinin "MIT" alanı içeriğin tamamını kapsamayabilir (ör. `butterchurn-presets`: paketleyicinin MIT'i
  preset yazarlarını kapsamaz). Otomatik lisans denetimi bu durumda yanlış güven verir.

## 7. Proje sahibinin kararları (özet; ayrıntı devir notlarında)

- Lyraska **ücretsiz** kalacak, ticarileştirme yok (22 Ekim 2026).
- **Aynı anda 2 iş** (10 Aralık 2026, sahibi: "Şimdi artık aynı anda 2 iş yap"); bağımsız inceleme de iş sayılır.
  Önceki: **aynı anda 1 iş** (14 Kasım 2026, "Şimdi aynı anda 1 iş yapalım"); yazan ve inceleyen sırayla çalışırdı. Öteki işler "ara kayıt" commit'iyle kendi dalına kaydedilip sıraya alınır. Eski karar:
  13 Kasım'da aynı anda en çok 2 iş ("takip etmesi zor; 2 mi yapsak").
- **Lisans yüzünden kalite kısılmaz** (12 Kasım 2026; "sakın unutma"): model/yöntem seçiminde lisans eleme ölçütü
  değil, yalnızca dağıtım yolunu (programda mı, yerel pakette mi) belirler (CLAUDE.md "Lisans kuralları"). S3b tını
  araştırması bu kuralla başladı: aday sırası "en yüksek beklenen isabet".
- **Davul: önce ADTOF, sonra Demucs; LarsNet'in iyi yanı alınsın** (13 Kasım 2026, sahibi: "LarsNet'ten iyi özellik alıp
  niteliği artırabilirsek bunu yap. Mühendisliğini kullan."): ADTOF ürüne ayrı oturumda bağlanıyor; LarsNet'in güçlü
  yanı (kick) ADTOF'la füzyonla birleştirilip sızıntısız sette (Slakh2100 testi) ön kayıtla ölçülür
  (`docs/arastirma/davul-olcum/FUZYON-ON-KAYIT.md`).
- **Rubber Band ve lisans denetiminin işleri onaylandı** (13 Kasım 2026, sahibi: "1 ve 2'ye de başla"): Rubber Band
  (GPL-2.0-or-later, GPL-3.0 ile uyumlu) gerektiğinde `deny.toml` izin listesine eklenir; P6'da Signalsmith ile eşit
  şartlarda, ön kayıtla ölçülür. `docs/arastirma/LISANS-GERIDE-KALANLAR.md`'nin SongFormer (şarkı yapısı), AutoEq (hazır
  kulaklık profilleri) ve LarsNet (davul ayrıştırma) işleri açıldı; ticari olmayan ağırlıklar yerel pakette.
- **"ADTOF, sonra Demucs"** (13 Kasım 2026, davul karnesinin sorusuna): önce ADTOF (kick, snare, hi-hat; MDB 0,85 /
  0,71 / 0,85, ~5 sn/şarkı) yerel **Davul paketi** olarak bağlanır (1. parça: üretim, paket, önbellek; 2. parça Görsel
  Yönetmen). HTDemucs + ADTOF ayrı, ön kayıtlı, hiçbir modelin eğitimde görmediği bir sette sonra ölçülür. **LarsNet
  yapılmayacak.**
- **PR'ları Claude birleştirir** (6 Kasım 2026; önceden sahibi birleştiriyordu): CI tamamen yeşilse, büyük iş
  bağımsız incelemeden geçtiyse; her birleştirme sahibine bildirilir (kural CLAUDE.md "Git ve yayın akışı").
- **Kod imzası olmayacak** (23 Ekim 2026).
- Görsel tasarım onayı (24 Ekim 2026'da Claude'a verilmişti) genel yetkiyle birlikte sahibine döndü: her görsel iş
  önizlenip sahibine gösterilir, onayı alınır.
- ~~Genel yetki~~ (24 Ekim 2026) **geri alındı** (sahibi: "Sen benim dediğim gibi yap. Genel yetkiyi geri alıyorum."):
  ürün ve görsel kararlar sahibine sorulur (seçenek + öneri); görsel işler önizleme videosuyla gösterilir.
- ~~Sahibinin kullanım limiti az: aynı anda tek ajan~~ (7 Kasım 2026'da kalktı; sahibi: "limit mesele değil, en iyi
  sonucu istiyorum"): bağımsız işler paralel ajanlara verilir (CLAUDE.md). Sürer: **ağır işler (cargo, PyTorch, ses
  ölçümü) aynı anda çalışmaz**, disk izlenir; küçük işler ajansız; gereksiz bekleme/denetim döngüsü yok.
- **Mevcut testler** silinmez, atlanmaz, gevşetilmez; yeni test yanlışsa düzeltilip nedeni söylenir; mevcut test
  bozulursa hangisi ve neden önce sahibine söylenir (sahibinin kuralı).
- İşe yarayan GitHub repoları kullanılabilir; lisans kuralıyla birlikte.
- YouTube'dan indirme (yt-dlp) önerilmedi (telif, çevrimdışı ilkesi, kalite); yasal "klasör izleme" önerildi;
  karar Faz 4 sonrasına kaldı.
- **Kaynak ayrıştırma** (davul/bas/vokal; 6 Kasım kararıyla aşıldı, aşağıda): **Spleeter** seçildi (23 Ekim 2026; kod ve ağırlıklar MIT, kurulum
  +40–80 MB, önceden arka planda hesaplanır). Uygulamadan önce ağırlık lisansı ve çalışma zamanı (ONNX) lisansı
  birincil kaynaktan yeniden doğrulanır. **Doğrulandı (6 Kasım 2026):** README yalnızca kodu söylüyor, ama Deezer'ın
  JOSS makalesi (depodaki `paper.md`) "source code and pre-trained models … distributed under a MIT license" diyor;
  eğitim verisi Deezer'ın iç kataloğu, MUSDB18 yok. Demucs, Open-Unmix, RoFormer'lar, Banquet, UVR kurala aykırı ya da
  belirsiz. Ayrıntı ve seçenekler: `docs/arastirma/kaynak-ayristirma/RAPOR.md`.
- **Sahneler v2 Faz 7'den sonra** (6 Kasım 2026): sahibi "sahneler v2'yi faz 7'den sonra yapacağız, şu an onun
  için kaynak taraması yapıyorum" dedi. Sıra: Faz 4'ün kalanı, analizin iyileştirilmesi, Faz 5, Faz 6–7, sonra
  Sahneler v2.
- **Güvenli modda MilkDrop kırmızı freni** (6 Kasım 2026, sahibinin onayı): iki bağımsız araştırma taraması
  güvenli modda MilkDrop'ta kırmızı kanalın sınırsız olduğunu buldu (kodda doğrulandı; "Kendi resmin"de açıktı).
  ITU-R BT.1702-3 doygun kırmızı geçişini parlaklıktan bağımsız olarak zararlı sayar. Fren açılır; yalnızca güvenli
  modu sıkılaştırır, varsayılan mod değişmez.
- **Kaynak ayrıştırmada yeni karar (6 Kasım 2026):** Lyraska ticari olmayacak ve topluluğa dağıtılmayacak. Sahibi
  "çığır açan, standartlı" iş istiyor ve "dünyada en iyi ayrıştırma çalışmaları varsa hepsini kullanabilirsin" dedi.
  Ticari olmayan ve araştırma lisanslı modeller (HTDemucs, BS-RoFormer, MDX23C …) ile MUSDB18-HQ ölçümü
  **yalnızca sahibinin bilgisayarında** kullanılabilir (seçenek A; depo herkese açık kalır, depoyu gizlemek CI
  dakikalarını tüketirdi). Aynı gün ikinci karar: lisansı yazılmamış ya da belirsiz modeller de (ör. Demucs
  ağırlıkları) yerel pakette kullanılır, gerekirse harmanlanır ("o kuralı kaldır … hepsini kullanalım"). Yol: ölçü aleti
  (BSS Eval v4, museval ile doğrulanmış) → MUSDB18-HQ'da klasik, Spleeter, HTDemucs, RoFormer karşılaştırması →
  kazanan ONNX'le Lyraska'da → yapı ve söz zamanıyla bilgilendirilmiş iyileştirmeler, her biri ölçülerek.
- Sahibi Spleeter'ı "geliştirip daha iyi yapmak" istiyor (23 Ekim 2026; 6 Kasım kararıyla aşıldı: daha iyi hazır modeller yerelde). Yeniden eğitim yasal veriye bağlı (MUSDB18
  NC, kullanılamaz); önce eğitimsiz iyileştirmeler (Wiener süzgeci, 16 kHz bant, analiz amaçlı kullanım) ölçülür.
- **İş sırası (23 Ekim 2026):** yama 0001 (#105) → `.opus`/`.webm` → kütüphanenin baştan tasarımı (4 PR: çekirdek
  sorguları ve gruplama; tam ekran kütüphane + Şarkılar; Albümler ve Sanatçılar; Klasörler ve uyarılar) → kaynak
  ayrıştırma → Otomatik DJ (Bölüm II). Kütüphane kararı: **tam ekran**, arayüz baştan, çekirdek korunup iyileştirilir (veri ve analiz kaybı yok).
- Görev kitabı `docs/gorev/00-CEKIRDEK.md`, `10-BOLUM-I.md`, `20-BOLUM-II-DJ.md` (dışarıda hazırlandı). Bölüm II
  (Otomatik DJ) için sahibi onay verdi (23 Ekim 2026: "DJ işlerini de yap, gerekli hassasiyetle"); sırada en
  sonda. Aşama A'dan başlar, her aşama ayrı oturumda; A–D ürün koduna dokunmaz, onay kapıları (K0, B0, tez seçimi,
  çıkış modu, Aşama E uygulaması) atlanmaz.
- **Geri bildirim (23 Ekim 2026):** drop gösterimi tam olmamış; kütüphane paneli "aşırı kötü", beğenilmedi
  (yeniden tasarım gerekli). `.opus` ve `.webm` açılmalı (Faz 3b).
- Sahibi "çok yıldızlı GitHub repolarını kullan" dedi (23 Ekim 2026): yıldız sayısı ölçüt değildir; her repo
  lisans (NC yok; AGPL 7 Kasım'dan beri serbest), çevrimdışı ilkesi ve gerçek bir ihtiyaca uygunlukla seçilir.
- MilkDrop: programla hazır görsel dağıtılmaz; kullanıcı kendi `.milk` dosyalarını açar.
- **Varsayılanda epilepsi sınırı yok** (24 Ekim 2026; "o ışık şovunu istiyorum"): koruma yalnızca Epilepsi güvenli
  modunda (aynen korunur ve test edilir); ilk açılışta uyarı. Claude riskleri iki kez açıkladı, karar sahibinin.
- **Kütüphanenin görsel kararları (23 Ekim 2026):** sanat yönü "baskı atölyesi + gerçek gökyüzü"; açılış ekranı
  **Gökyüzü** ve **renkli** (renk tondan; Camelot çarkı renk çemberine oturur: `--key-1…12`). Ton herkesin dilinde
  ("La minör"); Camelot yalnızca "DJ görünümü" seçeneğinde. Yazılar: başlık **Bricolage Grotesque**, şarkı listesi
  **Martian Mono**, sayılar JetBrains Mono (Fraunces, Inter kalın/ince, Unbounded, Instrument Serif reddedildi).
  Tek vurgu rengi pembe `#FF5A88`, az kullanılır. Yıldız verisi: HYG v4 + Stellarium modern (CC BY-SA 4.0, atıfla).
- **Albüm kapağını kullanıcı seçebilir** (23 Ekim 2026): seçilen resmin kopyası Lyraska'nın veri klasöründe
  (`kapaklar/`) tutulur; müzik dosyalarına ve klasörlerine dokunulmaz (sahibinin seçimi). Sıra: seçilen kapak →
  şarkıdaki kapak → yandaki resim → baskı kapağı.
- **Kütüphane düzeni (13 Kasım 2026; 23 Ekim'deki "ortada yüzen cam sayfa"nın yerine geçti):** kütüphane de
  Ekolayzer ve öteki paneller gibi sağdaki çekmecede açılır (aynı genişlik, yer, Esc/✕). Dar çekmecede şarkı tablosu
  sıra, başlık, sanatçı, süre; BPM ve ton yalnızca "DJ görünümü"nde; satır düğmeleri üstüne gelince açılır.
  `check:scenes` (`SCENE_ONLY=library`) yatay taşmayı ölçer. Kısayollar araştırmaya dayalı: Ctrl+F/Ctrl+K
  arama, Ctrl+1/2/3 görünüm (tek başına rakamlar sahne değiştirir), ilk Esc aramayı temizler. Ekleme tek "Müzik
  ekle" menüsünde, yeniden tarama kaynak menüsünde. Şarkı adı Martian Mono, sanatçı/albüm orantılı ve soluk.
- **Kutucuk yok:** her klasör ya da tek eklenen şarkı için ayrı "çip" sahibi tarafından reddedildi. Kaynaklar
  başlığın yanında tek düğmede; tek tek eklenenler tek satır, seçilince liste süzülür; kaldırma önce sorar.
- **Çalma listeleri (24 Ekim 2026):** kapak seçilebilir, yoksa ilk dört albümden kolaj; başka bilgisayara `.m3u8`
  ile taşınır (şarkı yoldan, olmazsa sanatçı + ad + süreden bulunur). PR yalnızca bağımsız incelemeden sonra açılır
  (sahibi istese de; "incelensin öyle PR edilsin").
- **"Kendi resmin" sahnesi (24 Ekim 2026):** kullanıcının resmi + Nightcore videolarındaki ince çubuk çizgisi; renk
  resmin baskın rengi (tek renkliyse o ton tam canlı, karışıksa beyaz; 30 Ekim'den beri en yakın saf ton), yazı
  Audiowide (Michroma ve Orbitron'la karşılaştırıldı, Audiowide seçildi; `global.css`, `LISANSLAR.md`). Sahibi kararları
  iki kez (biri tamamen bağımsız) denetlenerek verilsin istiyor.
- **29 Ekim 2026 kararları:** Gece denizi, Ateşböcekleri, Kum tepeleri, Kristal ağ kaldırıldı (VU ve Gece sürüşü de
  yeni sahneler gelince kalkacak); ilk yeni sahne Işık Ustası ("Sakin / Normal / Çılgın"). "Kendi resmin": parçacıklar
  Kıvılcım/Kar/Kapalı + yoğunluk kaydırıcısı; önerilen estetik fikirlerden **yalnızca şarkı sözleri** beğenildi (resmin
  basla nefes alması, drop parlaması, süzülme istenmedi); "gerekirse baştan kur, nihai mühendislik ve matematiksel
  çözüm". Tempo tanımı: DnB 170'ler, dubstep/trap 140, hip-hop 85–95. Drop v2 sonuçları saklandı, karar en sona.
- **30 Ekim 2026: sahibi bekleyen dört soruyu Claude'a bıraktı** ("en iyi cevabı sen ver"): "Kendi resmin" sözleri
  beğenildi sayılır, düğmeler görünürken de kalır (üst ortada; başlık bloğunda alttaki başlıkla çakışıyordu), ışıltı şimdilik aynı (önce o dalın CSS gecikmeleri ölçülüp
  düzeltilir); Işık Ustası'nda Normal'de drop flaşı yumuşar (tam flaş Çılgın'da), söz işlerinden hemen sonra bağımsız
  inceleme + PR; drop v2 için **B** (ikisi programda, varsayılan eski, İşaretle'de yan yana; karar sahibinin 5–10
  şarkılık işaretiyle), uygulaması sırada yine en sonda. Sahibinin kendi denemeleri (A16, #25, #27) ona kalır.
- **Ses yüksekliği eşitlemesinin kapsamı (7 Kasım 2026, sahibinin seçimi "A"):** Ayarlar'da Parça / Albüm / Akıllı,
  varsayılan Akıllı: albüm sırasıyla çalınırken (karışık değil, hepsi aynı albümden, disk+şarkı numarası artıyor) albüm
  kazancı, başka zaman parça. Albümün yüksekliği şarkıların süreyle ağırlıklı enerji ortalaması (bağıl kapı yaklaşımı);
  albümün bir şarkısı ölçülmemişse şarkı kendi kazancıyla çalar. Kütüphanenin çoğu albümsüz: etkisi gerçek albümlerde.
- **"Kendi resmin" sözlerinin görünümü (7 Kasım 2026, sahibi):** "yazı çok küçüktü, resim açık renkli olunca
  okunmuyor; kullanıcı yazının konumunu, rengini, boyutunu ayarlayabilsin". Galeride "Sözler": boyut (0,8–2,4×,
  varsayılan 1,4), yer (başlığın altında ya da üstte + yükseklik), renk (hazır ya da özel), zemin (otomatik/kapalı).
  Otomatik zemin satırın arkasında, koyuluğu resmin o bölgesinin parlaklığından: yazıyla en az 7:1 (WCAG AAA).
- **Söz düzenleme (30 Ekim 2026):** bulunan düz metin Lyraska'da yapıştırılıp düzenlenir; Lyraska'nın klasöründe
  saklanır (kapaklardaki gibi; müzik dosyalarına dokunulmaz). Program söz dağıtmaz; ~~söz indirmez~~ (7 Kasım
  kararıyla değişti, aşağıda). Zamanlama **dokunarak
  değil, otomatik** (sahibi: "onu ben yapamam, çözüm bul"; iki kez irdelensin, ikincisi bağımsız ve üst düzey):
  `docs/arastirma/soz-hizalama/`. Sahibinin kararları (30 Ekim): model ayrı "Söz paketi" dosyası (aynı sürüm
  sayfasında; Lyraska'da "Dosyadan ekle"; ~~programa ağ kodu girmez~~, 7 Kasım'da değişti), emin olunmayan satır soluk + "tahmini" (şarkının
  çoğu oturmadıysa uyarı), zamanlama söz kaydedilince kendiliğinden (arka planda, düşük öncelik); ilk sürümde sahibi
  5–10 Türk pop/arabesk/rap şarkısında kayan satırları bildirir (yalnızca doğru/yanlış).
- ~~**Çıkış (v1.0) Faz 7'den sonra**~~ (30 Ekim 2026; 6 Kasım'da Faz 8'den sonraya alındı, ROADMAP "Çıkış"): eski hedef Faz 4'ün sonu (Mart 2027 başı)
  değil; Faz 5 (büyüme), 6 (Akıllı Geçiş) ve 7 (Otomatik DJ) çıkıştan önce. macOS/Linux çıkıştan sonra kalır.
- **Işık Ustası kaldırıldı (30 Ekim 2026, sahibinin kararı: "beğenmedim, sıkıcı"):** programdan tamamen silindi
  (sahne, yoğunluk ayarı, kendi testleri); kodu yedek dalda `claude/eloquent-shannon-0eigyf-yedek-isik-ustasi`.
  Kayıtlı seçim "lightshow" ise program gece göğüyle açılır. Sahneler v2 yeni bir fikirle sahibine sorularak başlar.
- **Sözlerin "Mürekkep" görünümü reddedildi (31 Ekim 2026, sahibinin kararı: "olmamış, iptal"):** sözlerin ekran
  kartında akışkan dumana dönüştüğü görünüm (önizleme videosuyla gösterildi). Kodu `claude/soz-murekkep` dalında,
  birleşmez. Sözlerde kalan görünümler Takımyıldız / Lir / Sade (#165).
- **"Kendi resmin" güvenli modda kırmızı resimde çubuklar durur, bilerek** (31 Ekim 2026; sahibi kararı Claude'a
  bıraktı): kırmızı pay (8) sessizlik boyunda doluyor, kusursuz sınır bile 3–12 px verirdi; beyaz ışık ve sınırı
  inceltmek görünüşü değiştirip büyük iş isterdi. Güvenli mod ışığa duyarlı kullanıcı için; normal modda çubuklar her
  resimde tam. Ölçüm: `docs/arastirma/kendi-resmin/README.md` "Güvenli modda kırmızı resim".
- Görsel tasarımda sahibi zor beğenir: seçenekleri gerçek boyutta, yan yana görsel olarak sun; bağımsız sanat
  yönetmeni denetimi işe yarıyor (puan 6 → hedef 8+).
- **Sıra ve v1.0** (6 Kasım 2026): Faz 7 → Sahneler v2 → Faz 8 (gerçek bilgisayar karnesi, en son); v1.0'ın çıtası Faz
  8'den sonra yazılır. Makam/usul, armonik gerilim ve "her özelliğe karne" fikirlerini beğendi; akademisyenden
  yardım istenmez (Türk müziğinin doğru cevabı başka kaynaktan).
- **Ritim modeli kurulum dosyasına gömülü** (7 Kasım 2026): Beat This small0 (MIT, 8 MB) CI'da indirilir, SHA-256 ile
  denetlenir ve programla gelir; depoya girmez, sahibine iş düşmez. Büyük model (final0) gerekirse sonra. 5 Aralık'tan
  beri çıkan ONNX `actions/cache`'te: JKU ya da PyTorch sunucusu düşse de CI geçer; önbellekteki dosya her koşuda
  SHA-256 ile denetlenir, yanlışsa silinip baştan hazırlanır (ikisi de düşükse iş kırmızı).
- **Sözü internette arama: yalnızca LRCLIB, yalnızca düğmeyle** (7 Kasım 2026; 30 Ekim'deki "program söz indirmez,
  programa ağ kodu girmez" kararının yerine; sahibinin sorusu "her şarkıya tek tek mi yazacağım?", ölçüm
  `docs/arastirma/sozler/lrclib/`: 80 şarkının 35'inde doğru söz). Program internete yalnızca kullanıcı Sözler
  panelinde "Sözü internette ara"ya basınca ve yalnızca lrclib.net'e bağlanır (ücretsiz, hesapsız). Giden:
  sanatçı ve şarkı adı (etiket yoksa temizlenmiş dosya adı), her bağlantının taşıdığı IP adresi ve programın sürümünü
  söyleyen User-Agent; Windows sertifikanın iptal durumunu sertifika yetkilisine sorabilir. Süre gönderilmez
  (eşleşmeyi doğrulamak için programda kalır); yönlendirme izlenmez. Geri kalan her şey çevrimdışı; telemetri yok.
  Bulunan kendiliğinden kaydedilmez: taslağa konur, kullanıcı Kaydet'e basar. Ağ kodu yalnızca
  `library/lyrics_online.rs`'te, onu yalnızca `commands.rs` çağırır (`check:rules`, bütün `src-tauri`; `deny.toml`'da
  `ureq` yalnızca programın kendisine açık); arayüz ve CSP yine ağa çıkmaz. İstemci `ureq` 3 (rustls + ring,
  sertifikalar işletim sisteminden; webpki-roots ve aws-lc yok).
- **DJ araştırmasında hukuk sınırı yok** (7 Kasım 2026; sahibi: "ticari olmayacağı ve kimse ile paylaşılmayacağı için
  sorun yok, onu iptal ediyorum"): görev kitabı Bölüm II §7 madde 5'teki "yalnızca açık lisanslı kayıt, kazımadan önce
  şart doğrula" kuralı kaldırıldı; kamuya açık her mix, tracklist ve sayfa dinlenip ölçülebilir. Kalan: depo GitHub'da
  herkese açık olduğundan ses ve indirilen kayıt **depoya girmez** (yalnızca sayılar), ödeme duvarı/DRM/hesap
  girişi aşılmaz. Programa giren kod için ayrıntı aşağıda ("En iyi sonuç" ilkesi).
- **"En iyi sonuç" ilkesi, AGPL serbest** (7 Kasım 2026; sahibi: "en iyi sonucu istiyorum, bütün kaynaklardan her
  şeyiyle yararlanalım, hiç değilse çalışma mantığına bakalım; kimseye satılmayacak, kimseyle paylaşılmayacak"):
  lisansı ne olursa olsun her kaynak okunur ve mantığı öğrenilir. AGPL-3.0 depoya ve programa girebilir (`deny.toml`,
  `licenses.mjs`). NonCommercial vb. programa derlenmez (GPL'le gerçek çelişki): mantığından kendi kod yazılır ya da
  sahibinin bilgisayarındaki yerel pakette kullanılır. Depo GitHub'da herkese açık olduğu için ses, indirilen kayıt ve
  "tüm hakları saklı" eser depoya girmez (telif; GitHub kaldırabilir).
- **Akıllı geçişte küçük tempo eşitleme serbest** (7 Kasım 2026; sahibi: "evet, hatta olabilirse daha iyi yapacağız"):
  tempo farkı ≤ %2 olan çiftlerde gelen şarkı hafifçe hızlandırılıp yavaşlatılır (perde ≤ 34 sent), ayarla
  kapatılabilir; daha büyük farklar için perdeyi bozmayan zaman germe (yol haritası P6) de yapılacak.
- **Sahibinin bilgisayarında yalnızca `D:` kullanılır** (194 GB boş; `C:` kullanılmaz). Orada açılan yerel oturumun
  işi `docs/dj/YEREL-OTURUM.md`'de.
- **"Düz geçiş istemiyorum"** (7 Kasım 2026, sahibi; açıkça vurguladı): akıllı geçişin hedefi DJ gibi geçiştir —
  vuruş ve cümle hizalı, bas takası, tempo eşitleme/germe, yankı ve süzgeç, şarkıya uygun giriş/çıkış noktası, otomatik
  DJ'in sıra seçimi. Düz eşit güçlü karışım (parça 1) yalnızca motorun zeminidir, ürün değildir; tek başına "bitti"
  sayılmaz ve son kullanıcıya ana özellik olarak sunulmaz. Plan: `docs/dj/YOL-HARITASI-TASLAK.md`.
- **Hedef: kütüphaneden kendi kendine profesyonel DJ** (7 Kasım 2026, sahibi): Lyraska her şarkıyı DJ gözüyle derin
  analiz eder (cümle yapısı, giriş/çıkış pencereleri, bas/davul/vokal katmanları, ton/makam/gerilim, enerji, tını) ve
  kütüphaneden seti kendisi kurar. Ayrıntı ve "bugün var / yapılacak" tablosu: `docs/dj/YOL-HARITASI-TASLAK.md` §11.
- **Bit-perfect modda geçiş yok** (7 Kasım 2026; sahibi kararı Claude'a bıraktı: "Lyraska'nın vizyonu için sen karar
  ver"; görev kitabı §9 E'nin önerisi): özel (bit-perfect) modda ses değişmeden çalınır; Otomatik DJ şarkıları yine
  seçer ve sıralar, ama karıştırmaz, şarkılar boşluksuz art arda çalar. Gerekçe: bu modu seçen kullanıcı sese
  dokunulmamasını istiyor; geçiş için modu geçici kapatmak aygıt değişimi (tık, gecikme) demek.
- **7 Kasım'da değişen dört mevcut test onaylandı** (aynı yetkiyle, Claude'un incelemesiyle): `storage.rs` göç testi
  (V13 eklendi, beklenen son adım güncellendi); `soz_zamanlamasi_iki_kez_kapattiysa…` (aynı davranışı doğrudan
  denetler); `check:scenes` uzun satır (sabit 16 px yerine söz yerinin kendi boyunun %90'ı: boy kullanıcıya göre
  değiştiği için doğru değişmez "en az %10 küçülür"dür) ve `lit` (söylenmemiş kelime 0,5 → 0,75 olunca eşik yine iki
  saydamlığın ortası). Hiçbiri gevşetme değil; ilke aynen: mevcut test değişecekse önce sahibine söylenir.
- **Kalan DENETIM-3 bulguları sona** (10 Kasım 2026; sahibi: "sonradan bizi uğraştırmayacaksa proje ilerlemeye devam
  etsin, en son yaparız"): sesi bozan D1-05 ve EQ grafiği D1-02/D1-03 düzeltildi; ARY-04/07/08/18, DSP-06/07 ve Düşükler
  birbirinden ve geçiş/DJ işinden bağımsız, sona bırakıldı.
- **Alt ajanlar: altı Sonnet, orta düzey** (11 Kasım 2026; sahibi önce "1 tane", sonra "2", sonra "4", en son altı
  tane sonnet orta ajan): ajan işleri (kod, inceleme, araştırma) aynı anda en çok altı ajanla, `model: sonnet`,
  `effort: medium` (riskli işler Opus: aşağıdaki 12 Kasım maddesi). Fable ya da daha fazla ajan ancak sahibi isterse. Ajanlar aynı `target/` klasörünü paylaşır
  (cargo kilidiyle sıraya girer; aynı anda en çok dört Rust derleyen ajan, aşağıdaki yönetici maddesi); disk izlenir.
- **Sahibinin bilgisayarında denenecekler en sona** (11 Kasım 2026; sahibi: "benim bilgisayarımda denenecekleri her
  şey bittiğinde yapacağız"): gerçek cihaz denemeleri (DOGRULAMA), Y1/Y2 yerel oturum, kör testler ve Faz 8 ölçümleri
  bulut işleri bitene kadar beklenir; proje bunlar için durmaz, sahibine sürekli sorulmaz. DOGRULAMA'nın H bölümü
  (11 Kasım'da eklenen özelliklerin denemeleri) de bu gruptadır. Tek ve eksiksiz liste, sıra ve adımlar:
  `SAHIBIN-BILGISAYARI.md` (13 Kasım; sahibi: "tamamını kaydet ki kayıp yaşamayalım"); ertelenen her iş aynı PR'da oraya eklenir.
- **GitHub'da otomatik PR incelemesi kurulmaz** (11 Kasım 2026; sahibi başka deposundaki Claude incelemesini sordu,
  önce "her PR'da, API olmasın" dedi, sonra vazgeçti: "büyük değişikliklerde bağımsız inceleme zaten yapılıyor ve işe
  yarıyor; haftalık sınırı ana işe saklarız, sınır sorunu kalmayınca yeniden bakarız"). Kurulursa: abonelik anahtarı
  (`CLAUDE_CODE_OAUTH_TOKEN`, `claude setup-token`), yalnızca yorum, zorunlu denetim değil, sır yoksa sessizce atlar.
- **Tuzak: üretim `Default` ile kurar, testler `new` ile** (P5, 11 Kasım): `PlayerState` `#[derive(Default)]` olduğu
  için program `Player::default()` kullanır; yalnızca `Player::new`'de açılan bir bayrak üretimde kapalı kalır ve
  testler bunu görmez. Varsayılan tipin kendisine (`impl Default`) konur; üretim yolunu (`PlayerState::default()`)
  deneyen test yazılır.
- **Tuzak: kısa test şarkısı halka tampona sığar** (#264, Windows CI): 2 sn şarkı 2 sn tampona tamamen yazılınca çözme,
  test sıradakini bildirmeden dosyanın sonuna varabilir (yük altında). Boşluksuz geçiş testinde şarkı tampondan uzun
  (4 sn) olur ve duraklatılmış açılır, sıradaki bildirilince çalınır; tampon dolunca çözme bekler, yarış kalkar.
- **Tuzak: arka planda gelen ölçümün anlık görüntüsü** (12 Kasım 2026, #309 Windows CI): `load` ses yüksekliğini ayrı iş
  parçacığında ölçer; test beklenen korumayı `current_level()` ile, gerçeğini ardından `equalizer_state()` ile okuyordu.
  Ölçüm araya girince −12,47 ↔ 0 dB (uzun dosya + araya bekleme ile birebir üretildi). Aygıt hızının `thread_local`'ı
  değildi: `load` aygıtı test iş parçacığında açar. Ölçüme bağlı karşılaştırmadan önce analiz bitene kadar beklenir
  (`wait_until_state`). Ek ders: yerelde ölçüm hep önce geliyordu, iddia iki hızda da 0 = 0'dı (boş); her iddianın
  boş olmadığı ayrıca sınanır (192 ↔ 48 kHz farkı > 1 dB).
- **Ölçüm aracının hatası önce dışlanır** (11 Kasım): 126 ↔ 124 BPM'de 16 sn örtüşmedeki "tık" motorun değil ölçüm
  tezgâhının bir kare kaymış referansıydı. Kalıntı sabit tek kare gecikmeyse referans, ortada değişiyorsa motordur.
- **Seçim kararları S-K1…S-K6** (11 Kasım 2026; sahibinin "vizyon kararlarını sen ver" yetkisiyle Claude, önerildiği
  gibi): yerel ve silinebilir dinleme günlüğü (beğen düğmesi isteğe bağlı), hedef eğriyi kullanıcı seçer (varsayılan
  yükselen tek tepe), önce kendi tını vektörünün karnesi, keşif %15, kör test 30 çift iki gün, öğrenen ağırlık
  kapatılabilir ve açıklamalı. Ayrıntı `docs/dj/SECIM-ARASTIRMASI.md` §8.
- **Dinleme günlüğünde "tam dinleme"** (S1, 11 Kasım): sona kadar çalmak tek başına yetmez; duyulan süre en az
  min(sürenin yarısı, 4 dk) olmalı (sona sarıp bitirmek tarafsız). Akıllı geçişle biten şarkının ayrı kodu var; aynı
  şarkıyı yeniden seçmek atlama sayılmaz; 10 dk'dan uzun boşluktan sonra "önceki şarkı" bağlamı yoktur.
- **Ana oturum yönetici, kodu ajanlar yazar** (11 Kasım 2026; sahibi: "sen kod yazma, orkestra yöneticisi gibi altındaki 4
  tane sonnet orta ajanı yöneterek projeye devam et"): ana oturum iş tanımı yazar, raporları doğrular, bağımsız
  inceleme yaptırır, dalları birleştirip PR açar, CI'ı izler, belgeleri (devir notu, bilgi birikimi) tutar; kod ve
  test yazımı, CI hatasının düzeltmesi dahil, ajanlara verilir. **Ek ders (11 Kasım):** ajanlar asla ayrı `target/`
  açmaz (disk payı; hepsi `CARGO_TARGET_DIR=/home/user/Lyraska/src-tauri/target`); aynı anda en çok **dört** ajan Rust
  derler. Farklı tabanlardan gelen işler birleştirilince CI'a göndermeden önce yerel tam test (`cargo test`) beklenir:
  #272'de iki işin birleşimi `PlayRecord.feedback` alanında derleme hatası verdi, CI'da kırmızı çıktı.
- **Günlük kullanım özellikleri Otomatik DJ ile paralel** (11 Kasım 2026, sahibinin cevabı): medya tuşları, kapatıp
  açınca sıranın ve konumun korunması, dosya ilişkilendirmesi ("Birlikte aç") ve "Sıradakine ekle" Otomatik DJ'i
  beklemez; ikisi aynı anda yürür (`ACIK-KONULAR.md`).
- **Sürüm numarası her test sürümünde artar** (11 Kasım 2026, sahibinin cevabı; 0.0.99'da donmuştu): DOGRULAMA'nın
  "hangi sürümde eklendi" mantığı buna dayanır. Nasıl yapılacağı (elle mi, iş akışında otomatik mi) ayrı bir iştir.
- **Eski dallar** (11 Kasım 2026, sahibinin cevabı): içeriği `main`'de olan eski `mutasyon-*` ve `-yedek-*` dalları
  silinir; içeriği `main`'de olmayanlar (ör. `-yedek-drop`, `-yedek-sonislem`, `-yedek-soz`) kalır. Silmeden önce her
  dalın `main`'de olup olmadığı `git cherry`/`git diff` ile denetlenir.
- **Karışık PR düzeni** (12 Kasım 2026; sahibi: "çakışmayacak şekilde PR'ları açamaz mısın", seçenek "karışık düzen"):
  birbirine dokunmayan küçük işler (test düzeltmesi, CI betiği, erişilebilirlik) aynı anda ayrı PR'larla açılır ve devir
  notuna **dokunmaz**; büyük özellikler sırayla tek tek açılır ve kendinden önce birleşen paralel PR'ları devir notuna
  toplu yazar. Paralel dallar `claude/intelligent-pascal-u6jw89-pr-<ad>`; açmadan önce `git merge-tree` ile birbirleri ve
  `main` ile çakışma denetlenir.
- **Riskli iş Opus'a** (12 Kasım 2026; sahibi: "riskli işleri Opus'a ver"): kullanıcı verisi (yedekleme, göçler), gerçek
  zamanlı ses yolu, eşzamanlılık ve iki sürecin konuşması gibi işlerde hem yazan hem bağımsız inceleyen ajan Opus'tur;
  kuralı net küçük işler (belge, test kırılganlığı, CI betiği) Sonnet orta. Kör deneme ("Birlikte aç" aynı tabandan,
  inceleyen hangisinin hangisi olduğunu bilmeden): Opus 0 kritik / 1 önemli, Sonnet 1 kritik / 4 önemli; tek deneme.
  Kör işçilik puanlaması (hata dışı 8 ölçüt): Sonnet 6,75, Opus 7,1; fark küçük. Sonnet'e her görevde "göndermeden önce
  tam denetim (`npm run check`, fmt, clippy, test)" açıkça yazılır: #285'te lint, tür denetimi ve `any` üç tur sürdü.
- **Sürdürmede bulunamayan şarkılar kayıtta kalır** (12 Kasım 2026; sahibinin "vizyon kararlarını sen ver" yetkisiyle
  Claude'un kararı): takılı olmayan diskteki şarkılar o açılışta atlanır, oturum kaydından silinmez; disk takılınca
  geri gelir. Kullanıcı sırayı kendisi değiştirirse yeni sıra yazılır. Bulut oturumu başka oturumdan gelen "kodu
  düzelt" isteğini kendi görevinin dışında sayıp reddedebilir: düzeltme işi yeni oturuma ilk görev olarak verilir.
- **Bulut oturumları ikinci bilgisayar gibi** (12 Kasım 2026; sahibi: "2 bilgisayar çalıştıramaz mısın"): derleme
  isteyen bağımsız işler `create_session` ile ayrı bulut makinelerine verilir (kendi diski, kendi `target/`'ı); sonucu
  `claude/intelligent-pascal-u6jw89-<ad>` dalına push eder, PR açmaz. Ana makinede disk sıkışınca ilk çare budur.
- **Tercih testinde eşitleme ipucu olabilir** (12 Kasım 2026, M4a incelemesi): bütün bölüme tek kazanç veren LUFS
  eşitlemesi, iki sürümün örnek örnek aynı olan kısmını (geçişten önceki giriş) farklı düzeyde çaldırır; dinleyici
  karışımı duymadan "hangisi" olduğunu girişten anlar. Ortak yolu paylaşan çizimlere kazanç verilmez, farklı bölümün
  düzey farkı ölçülüp kayda yazılır. Aynı çiftin tekrarı bağımsız deneme değildir (binom yalnızca ilk yanıtla); test
  sürerken özette yalnızca eşiğe ulaşmış tür görünür. Dosya G/Ç'si oynatıcı kilidi dışında: kopyala → yaz → işle.
- **Tuzak: Tauri `restart` ilk açılışın argümanlarını aynen geçirir** (12 Kasım 2026, yedek + "Birlikte aç"
  birleşmesi): "Birlikte aç" ile açılmış programda geri yüklemenin yeniden başlatması aynı dosyayı yeniden çalıp
  sürdürmeyi ezerdi. Yeni kopya `launch::without_launch_files` ile elle başlatılır. Açılış sırası tek yerde
  (`lib.rs`, `early_start`): kilit → geri yükleme → "Birlikte aç" alıcısı → kütüphane → Tauri.
- **Tuzak: Windows'ta `sync_all` yazma izinli tutamak ister** (12 Kasım 2026, yedek incelemesi): `File::open(yol)?.sync_all()`
  Linux'ta çalışır, Windows'ta `FlushFileBuffers` "erişim engellendi (os error 5)" döner. Diske işlenecek dosya
  `OpenOptions::new().write(true)` ile açılır (`backup::sync_handle`; Linux testi `set_len` ile yazma iznini sınar).
  Windows'ta klasör adı değiştirme antivirüs yüzünden bir an "erişim engellendi" verebilir: kısa yeniden deneme.
- **Yeni kullanıcı verisi dosyası yedeğe de girer** (12 Kasım 2026, #305 incelemesinin K2'si): kör geçiş testinin
  `gecis-testi.json`'u yedeğin dışında kalmıştı. Kalıcı kullanıcı verisi yazan her iş `backup/mod.rs` tablosuna bakar.
  Yedeğe yeni girdi eklemek **biçimi** artırır (`backup::FORMAT_VERSION`); yedek, girdilerini okuyabilen en eski biçimle
  yazılır (`container::required_format`), eski program yeniyi açık hatayla reddeder. Tek dosya yedekte yoksa silinmez.
- **Tuzak: çakışma çözümü dosyayı boşaltabilir** (12 Kasım 2026): #299'daki `main` birleştirmesinde (c7f25d4)
  `BILGI-BIRIKIMI.md` çakışması 0 bayta çözüldü ve böyle birleşti; `check:docs` yalnız üst sınırı denetlediği için
  düşmedi, iki bulut oturumu boş dosyayı fark etti. Geri getirme: iki ebeveyn ve ortak atadan `git merge-file`, ikisi
  de korunur. Çakışmalı her birleştirmeden sonra `git show --stat HEAD` ile silinen satırlara bakılır.
- **Niteliği birleştirmeyle artırmak** (13 Kasım 2026): davulda "LarsNet'ten iyi özellik alıp niteliği
  artırabilirsek yap" dedikten sonra: "Bunun gibi niteliğimizi artırabilecek şeylerde aynı şekilde mühendisliğini
  kullanıp kalitemizi artır. Önceden bu tarz bir kalite artırabilir miydik?" Karşılığı genel ders (§2: birleştirme de aday
  sayılır ve ölçülür) ve füzyon denetimi (`docs/arastirma/FUZYON-DENETIMI.md`): ton, ritim, tınıda önceden yazılı kurala
  göre kabul çıkmadı; tonda EDM dışında sinyal var (yeni ön kayıt), davul füzyonu ayrı oturumda.
