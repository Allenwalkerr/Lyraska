// Sahne denetimi: derlenmiş arayüzü gerçek bir tarayıcıda açar, "Gece göğü" ve
// "Gece otoyolu" sahnelerini sahte müzik verisiyle çalıştırır ve ölçer:
//
// - Ekran kartı çizimi (WebGL2) açıldı mı, gölgelendiriciler derlendi mi?
// - Konsolda hata var mı? (Programın CSP'si de uygulanır: CSP ihlali konsol hatasıdır.)
// - Görüntü gerçekten çiziliyor mu (düz/karanlık değil) ve zamanla değişiyor mu?
// - Gece göğünde sağ üstteki Lyra takımyıldızının yıldızları görünüyor mu?
// - Programdaki öbür sahneler (nokta matris, VU, "Kendi resmin") tam seste hatasız açılıyor mu?
//
// CI'da Windows'ta Microsoft Edge ile çalışır: programın kullandığı WebView2 de Edge
// motorudur ve gölgelendiriciler Windows'ta (ANGLE → Direct3D) Linux'takinden farklı
// derlenir. Yerelde: SCENE_BROWSER_PATH=/yol/chromium npm run check:scenes
//
// Ortam değişkenleri:
//   SCENE_BROWSER_CHANNEL  ör. "msedge" (kurulu tarayıcı)
//   SCENE_BROWSER_PATH     tarayıcı dosyası (kanal verilmediyse)
//   SCENE_BROWSER_ARGS     ek tarayıcı argümanları (boşlukla ayrılmış)
//   SCENE_EXPECT           "webgl" (varsayılan) ya da "fallback": WebGL kapalı bir
//                          tarayıcıda gece göğünün 2D yedek çizimle (Lyra dahil) göründüğü denetlenir
//   SCENE_CPU_THROTTLE     ör. "4": söz zamanlaması denetiminde işlemciyi 4× yavaşlatır (yavaş koşucuyu taklit)
//   SCENE_SHARD            "2/3": denetimlerin yalnızca bu parçası (CI'da üç paralel iş; boşsa hepsi)
//
// MilkDrop sahnesi (`SCENE_ONLY=milkdrop`) programın özgün deneme presetleriyle
// (src-tauri/tests/data/milkdrop/) gerçek sahnede çalışır: WebGL, hareket, sayfanın CSP'sinin `eval`'i
// engellediği (Butterchurn yalnızca WebAssembly yolunu kullanır) ve gölgelendirici denemesinde
// (lyraska-golge.*: HLSL bükme ve birleştirme gölgelendiricisi) çekirdeğin GLSL çevirisinin gerçek
// tarayıcıda derlendiği (`data-shaders="ok"`).
//
// "Kendi resmin" (`SCENE_ONLY=photo`): düz renkli resimlerle açılış ve resmin ölçümü, projenin ürettiği
// hareketli APNG'nin kare kare oynaması, ışıltının ekran ölçeği, sözlerin yeri ve parçacıklar
// (Kıvılcım çizginin üstünde, Kar altında; Kapalı'da ve "animasyonları azalt"ta hiç).
//
// Program sayfaları programın gerçek içerik güvenlik politikasıyla (CSP, tauri.conf.json) açılır:
// `eval`/`new Function` engellidir; Butterchurn'ün yalnızca WebAssembly yolunu kullandığı böylece
// gerçek tarayıcıda denetlenir (engellenen her şey konsola hata yazar, denetim kırmızı olur).

import { readFileSync } from "node:fs";
import { crc32, deflateSync } from "node:zlib";
import { chromium } from "playwright-core";
import { preview } from "vite";
import {
  LYRIC_FRAME_LIMIT_MS,
  LYRIC_TOLERANCE_MS,
  lyricClockVerdict,
  programFrameMs,
  shownRange,
  lyricTolerance,
} from "./lib/lyricClock.mjs";
import { parseShard, pickShard } from "./lib/shard.mjs";
import { runWithNetworkRetry } from "./lib/netRetry.mjs";
import { startKeepAwake, stopKeepAwake } from "./lib/keepAwake.mjs";
import {
  describeActionError,
  describeClickProbe,
  describeMainThread,
  PROBE_EVENTS,
} from "./lib/clickProbe.mjs";

const PORT = 4179;
/** Programın içerik güvenlik politikası (Tauri penceresindekiyle aynı). */
const APP_CSP = JSON.parse(
  readFileSync(new URL("../src-tauri/tauri.conf.json", import.meta.url), "utf8"),
).app.security.csp;
/**
 * MilkDrop sahnesinin deneme presetleri: Rust ayrıştırıcısının özgün `.milk` dosyalarından ürettiği
 * JSON (`milkdrop::tests::ornek_gorsel_beklenen_jsona_cevrilir` aynı olduklarını denetler).
 * `parlama`: hızlı değişen görsel; `dongu`: denkleminde çok büyük bir `loop` (programın sınırıyla
 * kırpılmış); `golge`: HLSL gölgelendiricileri GLSL'e çevrilmiş (`milkdrop/shader.rs`).
 */
const milkdropFixture = (name) =>
  JSON.parse(
    readFileSync(
      new URL(`../src-tauri/tests/data/milkdrop/lyraska-${name}.json`, import.meta.url),
      "utf8",
    ),
  );
const MILKDROP_PRESETS = {
  parlama: { name: "Lyraska parlama denemesi", preset: milkdropFixture("parlama") },
  dongu: { name: "Lyraska döngü denemesi", preset: milkdropFixture("dongu") },
  golge: { name: "Lyraska gölgelendirici denemesi", preset: milkdropFixture("golge") },
};
const EXPECT_FALLBACK = process.env.SCENE_EXPECT === "fallback";
// Sunucu ve sayfa aynı IPv4 adresini kullanır: "localhost" Windows'ta ::1 ve 127.0.0.1 arasında
// seçilebilir, sunucu yalnızca birini dinlerse öbürüne giden istek reddedilir.
const HOST = "127.0.0.1";
const APP_URL = `http://${HOST}:${PORT}`;

/**
 * Tarayıcıda Tauri yerine geçen sahte çekirdek: 128 BPM'lik bir şarkı çalıyor. `level` verilirse bütün bantlar ve
 * VU seviyeleri sabit o düzeyde (0 = sessiz, 1 = tam). `theme`: bölümün renk teması.
 */
const fakeCore = (level = null, theme = 1, milk = "parlama", image = null) => `
  const LEVEL = ${level === null ? "null" : level};
  window.isTauri = true;
  const started = performance.now();
  const track = { path: "C:/Müzik/deneme.flac", fileName: "deneme", title: "Deneme", artist: "Lyraska",
    codec: "flac", sampleRate: 44100, channels: 2, durationSecs: 240 };
  const status = { state: "playing", track, positionSecs: 60, underruns: 0, error: null, bpm: 128, output: null };
  window.__TAURI_INTERNALS__ = { transformCallback: () => 0, invoke: async (cmd, args) => {
    const t = (performance.now() - started) / 1000;
    const beats = t * 128 / 60;
    switch (cmd) {
      case "app_info": return { name: "Lyraska", version: "denetim", phase: "", audioEngine: "", analysis: "",
        visualBridge: "", supportedExtensions: ["flac"] };
      // Kütüphane: boş; yalnızca kütüphane denetiminde (\`window.__fakeLibrary\`) şarkılı.
      case "library_status": return window.__fakeLibrary?.status ?? { folders: [], trackCount: 0,
        analyzed: 0, scan: { scanning: false, found: 0, processed: 0, current: null }, problems: [] };
      case "library_search": return window.__fakeLibrary?.tracks ?? [];
      case "library_albums": return window.__fakeLibrary?.albums ?? [];
      case "library_artists": return window.__fakeLibrary?.artists ?? [];
      case "library_artist_tracks": return (window.__fakeLibrary?.tracks ?? [])
        .filter((t) => (t.albumArtist ?? t.artist) === args?.artist).map((t) => t.path);
      // Kütüphane denetimi: önceki oturumun ve geri yüklemenin bildirimleri görünümü kapatmasın.
      case "session_load": case "backup_restore_report":
        if (window.__quietNotices) return null;
        return status;
      case "library_album_tracks": return (window.__fakeLibrary?.tracks ?? [])
        .filter((t) => t.album === args?.album).map((t) => t.path);
      case "album_cover_get": case "playlist_cover_get": case "track_cover":
        if (window.__fakeLibrary) return null;
        return status;
      case "playlist_tracks": return (window.__fakeLibrary?.tracks ?? []).slice(0, 12).map((t) => t.path);
      // EqState'in bütün alanları (src/lib/bindings/EqState.ts): eksik alan arayüzü çökertir.
      case "equalizer_get": return { enabled: true, gainsDb: Array(10).fill(0), bassDb: 0,
        smallSpeaker: false, bassDepth: 0, bassPunch: 0, maxBassDb: 18,
        bandsHz: [31.25, 62.5, 125, 250, 500, 1000, 2000, 4000, 8000, 16000], maxGainDb: 12, preampDb: 0,
        curveHz: [20, 20000], curveDb: [0, 0] };
      case "headphone_get": return { enabled: false, profile: null, curveHz: [], curveDb: [] };
      case "parametric_get": return { settings: { enabled: true, bands: [], design: "matched" },
        comparing: false, curveHz: [], curveDb: [], bandCurvesDb: [], boostDb: 0, loudnessDb: 0,
        maxBands: 20, maxGainDb: 24, minQ: 0.1, maxQ: 30 };
      case "crossfeed_get": return { settings: { enabled: false, cutoffHz: 700, levelDb: 6 }, presets: [],
        delayUs: 227, curveHz: [], nearDb: [], farDb: [] };
      // MilkDrop: tek görsellik klasör ve programın özgün deneme preseti.
      case "milkdrop_list": return { folder: "C:/MilkDrop", truncated: false, error: null,
        presets: [{ name: ${JSON.stringify(MILKDROP_PRESETS[milk].name)},
          path: "C:/MilkDrop/lyraska-${milk}.milk" }] };
      case "milkdrop_load": return { name: ${JSON.stringify(MILKDROP_PRESETS[milk].name)},
        simplified: false, shaderError: null,
        preset: ${JSON.stringify(MILKDROP_PRESETS[milk].preset)} };
      case "audio_delay_get": return 0;
      // Tek bölümlük harita: arayüzün vurgu rengi (VU ve spektrum sahnelerinin halesi) de temada.
      case "song_map": return { meter: 4, downbeatPhase: 0, grouping: [], meterConfidence: 1, downbeats: [],
        drops: [], dropConfidence: [],
        energy: [], sections: [{ start: 0, end: 240, energy: 0.8, label: ${theme} }] };
      case "annotation_get": case "song_key": case "song_map_imported": return null;
      // Şarkı sözleri: yalnızca söz denetiminde (\`window.__fakeLyrics\`), yoksa sözsüz şarkı.
      case "track_lyrics": return window.__fakeLyrics ?? null;
      // Düzenlemek için sözlerin metni (Sözler paneli): denetimde yok.
      case "track_lyrics_text": return null;
      // "Kendi resmin": resim seçilmemiş (koyu zemin, vurgu yeşili çizgi) ya da IMAGE renginde düz
      // bir resim (pencere boyunda; tarayıcı kendisi çizer, programın sayfasındaki gibi \`data:\`).
      case "background_image_get": {
        const IMAGE = ${JSON.stringify(image)};
        if (!IMAGE) return null;
        // Hazır \`data:\` adresi (ör. projenin ürettiği hareketli APNG).
        if (typeof IMAGE === "string") return IMAGE;
        const c = new OffscreenCanvas(innerWidth, innerHeight);
        const g = c.getContext("2d");
        g.fillStyle = \`rgb(\${IMAGE.join(",")})\`;
        g.fillRect(0, 0, c.width, c.height);
        const blob = await c.convertToBlob({ type: "image/png" });
        return await new Promise((done) => {
          const reader = new FileReader();
          reader.onload = () => done(reader.result);
          reader.readAsDataURL(blob);
        });
      }
      // Şarkıya seçilmiş kapak yok (çalan şarkının kapağı şarkının kendisinden).
      case "song_cover_get": return null;
      // Çalma listeleri: denetimde liste yok (kütüphane panelindeki "Listeye ekle" menüsü boş).
      case "playlists_list": return window.__fakeLibrary?.playlists ?? [];
      // Dosya seçme penceresi: açıldığı kaydedilir (kullanıcı vazgeçmiş gibi boş döner).
      case "plugin:dialog|open": window.__dialogOpened = true; return null;
      // Ham dalga biçimi (karışım, sol, sağ; 128 = sessizlik): 441 Hz sinüs, LEVEL verilirse o genlikte.
      case "visual_waveform": {
        const bytes = new Uint8Array(3 * 1024);
        for (let i = 0; i < 1024; i++) {
          const v = Math.floor(128 * (1 + (LEVEL ?? 0.5) * Math.sin(2 * Math.PI * 441 * (t + i / 44100))));
          bytes[i] = bytes[1024 + i] = bytes[2048 + i] = Math.max(0, Math.min(255, v));
        }
        return bytes.buffer;
      }
      // "Kendi resmin" spektrum çubukları (200 seviye, 0..1; bas solda): LEVEL verilirse hepsi o
      // seviyede, yoksa vuruşta inen bas ve tırtıklı orta/tiz. Dizi olmalı: başka yanıt arayüzü bozar.
      case "visual_spectrum": {
        const kick = Math.exp(-((t * 128) / 60 % 1) * 6);
        return Array.from({ length: 200 }, (_, i) =>
          LEVEL ?? Math.min(1, (i < 60 ? kick * (1 - i / 70) : 0.15) + 0.2 * Math.abs(Math.sin(i * 2.3 + t * 7))));
      }
      case "visual_frame": return {
        positionSecs: 60 + t,
        bands: Array.from({ length: 32 }, (_, i) =>
          LEVEL ?? Math.max(0, 0.85 - i * 0.015 + 0.12 * Math.sin(i + t * 4))),
        rmsDb: LEVEL === null ? [-12, -12] : LEVEL ? [0, 0] : [-60, -60],
        peakDb: LEVEL === null ? [-3, -3] : LEVEL ? [0, 0] : [-60, -60],
        vuReferenceDb: -14, energy: 0.8, section: 1,
        beat: { bpm: 128, index: Math.floor(beats), phase: beats % 1, barBeat: 1 + (Math.floor(beats) % 4), meter: 4 },
        director: {
          atmosphere: { section: 1, theme: ${theme}, mood: 0.9, warmth: 0.6 },
          // Davul (Davul paketi): çift vuruşta bas davul, tek vuruşta trampet; sönüm vuruşun içinde.
          rhythm: { pulse: 0.5, accent: 0.2, beatPhase: beats % 1, barPhase: (beats / 4) % 1,
            anticipation: 0, release: 0.4, barsConfident: true,
            drum: Math.floor(beats) % 2 === 0 ? "kick" : "snare", drumPulse: Math.exp(-6 * (beats % 1)) },
          texture: { detail: 0.6, motion: 0.6 },
        },
      };
      default: return status;
    }
  }};
`;

/**
 * Sayfa açılmadan çalışan betik: sahne ve gök manzarası seçili, sahte çekirdek kurulu.
 * `sceneLook`: galeri sahnesinin görünümü (`{ speed, palette }`, src/lib/sceneLook.ts).
 */
const initScript = (
  sceneId,
  {
    look = null,
    sceneLook = null,
    level = null,
    theme = 1,
    milk = "parlama",
    image = null,
    particles = null,
    lyrics = null,
  } = {},
) =>
  `try { localStorage.setItem("lyraska.scene", "${sceneId}");` +
  (look ? ` localStorage.setItem("lyraska.skyLook", "${look}");` : "") +
  (particles ? ` localStorage.setItem("lyraska.photoParticles", "${particles}");` : "") +
  (sceneLook
    ? ` localStorage.setItem("lyraska.sceneLooks", ${JSON.stringify(
        JSON.stringify({ version: 1, looks: { [sceneId]: sceneLook } }),
      )});`
    : "") +
  ` } catch {}\n` +
  (lyrics ? `window.__fakeLyrics = ${JSON.stringify(lyrics)};\n` : "") +
  fakeCore(level, theme, milk, image);

/** Tuvalin görüntüsünü çözüp parlaklık ölçer (bağıl parlaklık, 0..1). */
function measure(png) {
  return new Promise((resolve) => {
    const img = new Image();
    img.onload = () => {
      const c = document.createElement("canvas");
      c.width = img.width;
      c.height = img.height;
      const g = c.getContext("2d");
      g.drawImage(img, 0, 0);
      const d = g.getImageData(0, 0, c.width, c.height).data;
      const lin = (v) => {
        v /= 255;
        return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
      };
      const W = c.width;
      const H = c.height;
      const lum = new Float32Array(W * H);
      for (let i = 0; i < W * H; i++) {
        lum[i] = 0.2126 * lin(d[i * 4]) + 0.7152 * lin(d[i * 4 + 1]) + 0.0722 * lin(d[i * 4 + 2]);
      }
      const region = (x0, y0, x1, y1) => {
        let sum = 0;
        let max = 0;
        let n = 0;
        for (let y = Math.floor(y0 * H); y < Math.floor(y1 * H); y++) {
          for (let x = Math.floor(x0 * W); x < Math.floor(x1 * W); x++) {
            const l = lum[y * W + x];
            sum += l;
            max = Math.max(max, l);
            n++;
          }
        }
        return { mean: n ? sum / n : 0, max };
      };
      let sum = 0;
      let sq = 0;
      for (const l of lum) {
        sum += l;
        sq += l * l;
      }
      const mean = sum / lum.length;
      resolve({
        width: W,
        height: H,
        mean,
        spread: Math.sqrt(Math.max(0, sq / lum.length - mean * mean)),
        // Ekranın üstü sağ çeyreği (Lyra) ve ortası (kuzey ışıkları / ufuk).
        topRight: region(0.7, 0, 1, 0.45),
        middle: region(0.1, 0.25, 0.9, 0.6),
        pixels: Array.from(lum.filter((_, i) => i % 97 === 0)),
      });
    };
    img.src = "data:image/png;base64," + png;
  });
}

/**
 * Sahnenin üstündeki cam katmanlar (başlık, düğmeler, çekmece) ölçüme girmesin: yalnızca
 * sahne ölçülür. Beyaz düğmeler Lyra'nın parlaklığı sanılmaz; katmanların karartması da
 * ölçümü yumuşatmaz.
 */
async function hideChrome(page) {
  // Satır içi <style> programın CSP'sine takılır (style-src 'self'); CSSOM ile kurulan stil sayfası
  // CSP'nin dışındadır ve sayfanın kendi stillerine dokunmaz.
  await page.evaluate(() => {
    const sheet = new CSSStyleSheet();
    sheet.replaceSync(
      ".chrome, .drawer, .stage__shade, .drop-notice { visibility: hidden !important; }",
    );
    document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
  });
}

/**
 * Ekran kartsız CI makinesinde (Windows, "Microsoft Basic Render Driver") tam pencere sahne
 * yazılımsal çizilir: tek bir ekran görüntüsü 10–60 sn sürebiliyor. İşlemlerin süresi buna
 * göre uzun tutulur; denetlenen şey hız değil, çizimin doğruluğudur.
 */
const SLOW = 180_000;

/**
 * Sahneler pencere düzeni aynı kalarak yarı çözünürlükte çizilir (cihaz piksel oranı 0,5):
 * dört kat az piksel, yazılımsal çizimde dört kat hızlı. Gölgelendiriciler aynı derlenir.
 */
const SCALE = 0.5;

/**
 * Sahnelerin sanal zamanı: ekran kareleri gerçek zamanda döner (ekran görüntüleri bekletmez),
 * ama sahnelere verilen zaman damgası sanaldır. Her kare en fazla `STEP_MS` ilerler ve yalnızca
 * denetimin izin verdiği kadar kare ilerler; sonra sahne aynı anda durur. Böylece her sayfa,
 * makinenin hızından bağımsız olarak tam aynı sanal süreyi yaşar. Gerçek zamanla, ekran kartsız
 * makinede iki sayfa farklı sayıda kare çiziyor, perdeler farklı yerde yakalanıyordu: ölçüm
 * müziğin etkisi yerine iki ayrı anı karşılaştırıyordu.
 */
const STEP_MS = 250;
/**
 * Sanal zaman (`stepMs` adımla). Yeni her sanal karenin başında, kare çizilmeden önce,
 * `window.__frameProbe` varsa çağrılır: bir önceki karenin bitmiş görüntüsünü okur (zamana bağlı
 * ölçüm).
 */
const virtualTime = (stepMs) => `
  (() => {
    const realFrame = window.requestAnimationFrame.bind(window);
    // Denetimin kendi kare sayacı (tıklama kaydı) sahnenin bekletilmesinden etkilenmesin.
    window.__realFrame = realFrame;
    const time = { allowed: 0, done: 0, now: 0, lastFrame: -1, hold: false, held: [] };
    window.__sceneTime = time;
    // Kareleri bekletme (\`holdSceneFrames\`): sahnenin istekleri saklanır, bırakılınca sürer.
    window.__releaseSceneFrames = () => {
      time.hold = false;
      for (const callback of time.held.splice(0)) window.requestAnimationFrame(callback);
    };
    window.requestAnimationFrame = (callback) => {
      if (time.hold) {
        time.held.push(callback);
        return 0;
      }
      return realFrame((frame) => {
        if (frame !== time.lastFrame) {
          time.lastFrame = frame;
          if (time.done < time.allowed) {
            time.done += 1;
            time.now += ${stepMs};
            // Ölçüm hatası sahnenin döngüsünü durdurmasın: hata saklanır, denetim bildirir.
            try {
              if (window.__frameProbe) window.__frameProbe();
            } catch (error) {
              window.__frameProbe = null;
              window.__probeError = String(error);
            }
          }
        }
        callback(time.now);
      });
    };
  })();
`;

/**
 * Sahnenin karelerini bekletir: sahne (ve sayfadaki her `requestAnimationFrame` döngüsü) yeni kare çizmez,
 * belge ve katmanlar olduğu gibi kalır. Sanal saat ilerlemezken sahne her karede aynı görüntüyü yeniden
 * çiziyordu; yazılımla çizen CI'da bu ana iş parçacığını %89 dolduruyordu (7 Aralık 2026, "Resim seç…").
 */
async function holdSceneFrames(page) {
  await page.evaluate(() => {
    window.__sceneTime.hold = true;
  });
}

/** Sahneyi `ms` kadar (sanal) ilerletir ve sahnenin o kareleri işlemesini bekler. */
async function advance(page, ms, stepMs = STEP_MS) {
  await page.evaluate(
    (frames) => {
      window.__sceneTime.allowed += frames;
    },
    Math.round(ms / stepMs),
  );
  await page.waitForFunction(() => window.__sceneTime.done >= window.__sceneTime.allowed, null, {
    polling: 50,
  });
  // Son karenin de çizilip ekrana gelmesi için bir kare daha (sanal saat ilerlemez).
  await page.waitForTimeout(50);
}

/**
 * Sahne denetimi için yeni sayfa: sanal zamanlı; bütün işlemler yavaş çizime göre beklenir.
 * Program sayfası programın gerçek CSP'siyle gelir (Tauri penceresindeki gibi).
 */
async function openPage(
  browser,
  { stepMs = STEP_MS, viewport = { width: 1280, height: 860 }, scale = SCALE } = {},
) {
  const page = await browser.newPage({ viewport, deviceScaleFactor: scale });
  page.setDefaultTimeout(SLOW);
  await page.route("**/*", async (route) => {
    if (route.request().resourceType() !== "document") return route.continue();
    const response = await route.fetch();
    await route.fulfill({
      response,
      headers: { ...response.headers(), "content-security-policy": APP_CSP },
    });
  });
  await page.addInitScript(virtualTime(stepMs));
  return page;
}

/** Programı açar ve çalmaya başlatır; sahne `ms` kadar (sanal) ilerler. */
async function startPlaying(page, ms, stepMs = STEP_MS) {
  await page.goto(APP_URL);
  await advance(page, stepMs, stepMs);
  await page.mouse.click(5, 5);
  await page.keyboard.press("Space"); // çal
  await page.waitForTimeout(100);
  await advance(page, ms, stepMs);
}

/**
 * Arayüz çöktüyse (ör. sahte çekirdeğin verisinde yeni bir alan eksik) sahne hiç çizilmez:
 * zaman aşımını beklemeden nedeni bildirilir.
 */
/**
 * Konsol iletisinin metni; bir kaynak yüklenemediyse ("Failed to load resource: …") adresiyle
 * birlikte. Ara sıra görülen `ERR_CONNECTION_REFUSED`'ın hangi adreste olduğu (önizleme sunucusu mu,
 * başka bir yer mi) metinden anlaşılmıyordu.
 */
function consoleText(m) {
  const url = m.location()?.url;
  return url && m.text().startsWith("Failed to load resource") ? `${m.text()} (${url})` : m.text();
}

/**
 * Sayfa hataları ve konsol hataları (CSP ihlali konsol hatasıdır, `pageerror` olmaz) `push`'a gider.
 * Her denetim ikisini de dinler (hata avı, 1 Kasım 2026: B14, B15).
 */
function watchErrors(page, push) {
  page.on("console", (m) => {
    if (m.type() === "error") push(`konsol: ${consoleText(m)}`);
  });
  page.on("pageerror", (e) => push(`sayfa hatası: ${e}`));
}

async function renderProblem(page, locator, errors) {
  if ((await locator.count()) > 0) return null;
  return `sahne çizilmedi${errors.length > 0 ? ` (${errors.join("; ")})` : ""}`;
}

/**
 * Öğenin ekran görüntüsü (base64 PNG). Playwright'ın öğe görüntüsü öğenin "durgun"
 * olmasını bekler; yazılımsal çizimde bu bekleme bitmeyebiliyor. Konum bir kez okunur,
 * o alan çekilir.
 */
async function capture(page, locator) {
  const box = await locator.boundingBox();
  if (!box) throw new Error("öğe görünmüyor");
  const shot = await page.screenshot({ clip: box, animations: "allow" });
  return shot.toString("base64");
}

/**
 * Sahne açılır: tam seste çalarken sayfa ya da konsol hatası yok, sahne çiziliyor; resimli
 * "Kendi resmin"de resim ölçülüyor (çubukların rengi ve sözlerin zemini).
 */
async function checkSceneOpens(browser, scene, variant) {
  const name = variant.label;
  const errors = [];
  const page = await openPage(browser);
  watchErrors(page, (e) => errors.push(e));
  await page.addInitScript(
    initScript(scene.id, {
      look: variant.look,
      sceneLook: variant.sceneLook,
      level: 1,
      image: variant.image,
    }),
  );
  await startPlaying(page, 2500);
  // Resmin ölçümünün süresi (sn): CI'da (Windows, yazılım çizici) uzun sürebiliyor; günlükte görünsün.
  let measureSecs = null;
  if (variant.image) {
    await page.waitForFunction(() => {
      const img = document.querySelector(".photo-scene__image");
      return !!img && img.complete && img.naturalWidth > 0;
    });
    const measureStart = Date.now();
    await page.waitForFunction(
      () => document.querySelector(".photo-scene__bars")?.dataset.measured === "on",
    );
    measureSecs = (Date.now() - measureStart) / 1000;
    await advance(page, 1000);
  }
  await hideChrome(page);
  const stage = page.locator(".stage");
  const problem = await renderProblem(page, stage, errors);
  if (problem) {
    await page.close();
    return [`${name}: ${problem}`];
  }
  const shot = await page.evaluate(measure, await capture(page, stage));
  await page.close();
  console.log(
    `${name}: açıldı · ortalama ${shot.mean.toFixed(4)} · sapma ${shot.spread.toFixed(4)}` +
      (measureSecs === null ? "" : ` · resmin ölçümü ${measureSecs.toFixed(1)} sn`),
  );
  // Sahne çizilse de sayfa ya da konsol hatası denetimi kırmızıya çevirir.
  return errors.map((e) => `${name}: ${e}`);
}

/** Gece göğünün manzaraları (`SKY_LOOKS`, src/lib/sky.ts); ilki varsayılan. */
const SKY_LOOKS = [
  { id: "lake", name: "Göl" },
  { id: "corona", name: "Korona" },
  { id: "snow", name: "Karlı vadi" },
];

const SCENES = [
  {
    id: "sky",
    name: "Gece göğü",
    looks: SKY_LOOKS,
    // Lyra'nın yıldızları: sağ üstte parlak noktalar (Vega en parlak).
    extra: (m) =>
      m.topRight.max > 0.35
        ? null
        : `Lyra yıldızları görünmüyor (en parlak ${m.topRight.max.toFixed(3)})`,
  },
  { id: "highway", name: "Gece otoyolu", extra: () => null },
  // Ön camdan aynı yol; torpidonun ışığı ve teyp de temada.
  { id: "drive", name: "Gece sürüşü", extra: () => null },
  // Galerinin gölgelendirici sahneleri (src/lib/shaderScene.ts). Renkleri gece göğünün temaları.
  // Renk alanı geniş iki sahne ayrıca en parlak sabit palette ve en yüksek hızda (hazır ayarlar,
  // src/lib/sceneLook.ts).
  ...[
    ["nebula", "Bulutsu", true],
    ["tunnel", "Işık tüneli"],
    ["kaleido", "Kaleydoskop", true],
    ["ribbons", "İpek şeritler"],
    ["galaxy", "Sarmal gökada"],
    ["rain", "Yağmurlu cam"],
  ].map(([id, name, palette = false]) => ({
    id,
    name,
    extra: () => null,
    palette,
  })),
  // Kullanıcının .milk görselleri (burada programın özgün deneme preseti). Isınma görselin
  // açılması için. Görsel açılmış olmalı.
  {
    id: "milkdrop",
    name: "MilkDrop",
    extra: () => null,
    warmup: 6000,
    timeBased: true,
    // Gölgelendiricisiz deneme ve çevrilen HLSL gölgelendiricili deneme (WebGL, hareket).
    milks: [null, "golge"],
    requires: (state) => (!state.preset ? "MilkDrop görseli açılmadı" : null),
  },
];

/** Galeri sahnelerinin sabit paletlerinin adları (`SCENE_PALETTES`, src/lib/sceneLook.ts). */
const PALETTE_NAMES = { ice: "Buz", ember: "Kor", forest: "Orman", rose: "Gül" };

/** Alt rengi (`--scene-palette-<id>-low`) en parlak sabit palet, src/styles/global.css'ten. */
function brightestPalette() {
  const css = readFileSync(new URL("../src/styles/global.css", import.meta.url), "utf8");
  const found = [...css.matchAll(/--scene-palette-(\w+)-low:\s*#([0-9a-f]{6})/gi)].map(
    ([, id, hex]) => ({ id, luminance: hexLuminance(hex) }),
  );
  if (found.length === 0) throw new Error("--scene-palette-*-low okunamadı");
  return found.sort((a, b) => b.luminance - a.luminance)[0].id;
}

function hexLuminance(hex) {
  const lin = (v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
  const [r, g, b] = [0, 2, 4].map((i) => lin(parseInt(hex.slice(i, i + 2), 16) / 255));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/**
 * Sahnenin denetlenen biçimleri: gece göğünde her manzara, diğerlerinde tek; `palette` işaretli
 * galeri sahnelerinde ayrıca en parlak sabit palet ve en yüksek hız (temadan bağımsız).
 */
function variants(scene) {
  if (scene.images) {
    return scene.images.map((image) => ({
      label: image ? `${scene.name} · ${image.name}` : scene.name,
      look: null,
      image: image?.rgb ?? null,
    }));
  }
  if (scene.milks) {
    return scene.milks.map((milk) => ({
      label: milk ? `${scene.name} · ${MILKDROP_PRESETS[milk].name}` : scene.name,
      look: null,
      milk: milk ?? undefined,
    }));
  }
  if (scene.looks) {
    return scene.looks.map((look) => ({ label: `${scene.name} · ${look.name}`, look: look.id }));
  }
  const plain = [{ label: scene.name, look: null }];
  if (!scene.palette) return plain;
  const palette = brightestPalette();
  return [
    ...plain,
    {
      label: `${scene.name} · ${PALETTE_NAMES[palette] ?? palette} paleti, 2×`,
      look: null,
      sceneLook: { speed: 2, palette },
    },
  ];
}

/** Açılışı denetlenen sahneler (hepsi). */
const ALL_SCENES = [
  { id: "spectrum", name: "Nokta matris spektrum" },
  { id: "vu", name: "VU ibreleri" },
  // Kullanıcının resmi ve ortada ışık çizgisi (2D tuval). Resim yokken koyu zeminde vurgu yeşili
  // çizgi; resimle de: orta gri, çok koyu kırmızı ve kırmızı resim (resmin ölçümü).
  {
    id: "photo",
    name: "Kendi resmin",
    images: [
      null,
      { name: "orta gri resim", rgb: [90, 90, 90] },
      { name: "koyu kırmızı resim", rgb: [40, 0, 0] },
      { name: "kırmızı resim (110, 10, 20)", rgb: [110, 10, 20] },
    ],
  },
  ...SCENES.filter((s) => !s.timeBased),
];

/** Yalnızca bazı sahneleri denetlemek için (geliştirirken): `SCENE_ONLY=sea,nebula`. */
const ONLY = process.env.SCENE_ONLY?.split(",").filter(Boolean) ?? null;
const selected = (scene) => !ONLY || ONLY.includes(scene.id);

async function checkScene(browser, scene, variant) {
  const page = await openPage(browser);
  const problems = [];
  page.on("console", (m) => {
    // Yedek çizim denetiminde WebGL'in açılamadığı bildirimi beklenen bir şeydir.
    const expected = EXPECT_FALLBACK && m.text().includes("ekran kartında çizilemedi");
    if (m.type() === "error" && !expected) problems.push(`konsol: ${consoleText(m)}`);
  });
  page.on("pageerror", (e) => problems.push(`sayfa hatası: ${e}`));
  await page.addInitScript(
    initScript(scene.id, { look: variant.look, sceneLook: variant.sceneLook, milk: variant.milk }),
  );
  await startPlaying(page, scene.warmup ?? 1500);
  await hideChrome(page);

  const canvas = page.locator("canvas:not([hidden])").first();
  const problem = await renderProblem(page, canvas, problems);
  if (problem) {
    await page.close();
    return [`${variant.label}: ${problem}`];
  }
  const state = await canvas.evaluate((c) => ({
    webgl: c.dataset.webgl,
    fallback: c.dataset.fallback ?? null,
    error: c.dataset.webglError ?? null,
    gpu: c.dataset.gpu ?? null,
    preset: c.dataset.preset ?? null,
  }));
  const first = await page.evaluate(measure, await capture(page, canvas));
  await advance(page, 750);
  const second = await page.evaluate(measure, await capture(page, canvas));
  // Hareket: örneklenen noktaların ne kadarı belirgin biçimde değişti (şerit çizgileri,
  // ışık perdeleri; gökyüzünün büyük kısmı durgundur).
  let moved = 0;
  for (let i = 0; i < first.pixels.length; i++) {
    if (Math.abs(first.pixels[i] - second.pixels[i]) > 0.005) moved++;
  }
  const change = moved / first.pixels.length;

  if (EXPECT_FALLBACK) {
    if (state.fallback !== "2d") problems.push("2D yedek çizim devreye girmedi");
  } else if (state.webgl !== "on") {
    problems.push(`WebGL2 çizimi açılmadı: ${state.error ?? "neden bilinmiyor"}`);
  }
  if (first.spread < 0.01) problems.push(`görüntü düz/boş (sapma ${first.spread.toFixed(4)})`);
  if (change < 0.003) {
    problems.push(`görüntü hareket etmiyor (değişen nokta %${(change * 100).toFixed(2)})`);
  }
  const extra = scene.extra(first);
  if (extra) problems.push(extra);
  const missing = scene.requires?.(state);
  if (missing) problems.push(missing);

  console.log(
    `${variant.label}: WebGL ${state.webgl}${state.fallback ? ` (yedek: ${state.fallback})` : ""} · ekran kartı: ${state.gpu ?? "-"} · ${first.width}×${first.height} · ` +
      `ortalama ${first.mean.toFixed(4)} · sapma ${first.spread.toFixed(4)} · ` +
      `sağ üst en parlak ${first.topRight.max.toFixed(3)} · orta ${first.middle.mean.toFixed(4)} · ` +
      `değişen nokta %${(change * 100).toFixed(1)}`,
  );
  await page.close();
  return problems.map((p) => `${variant.label}: ${p}`);
}

/**
 * Sayfa açılmadan: WebGL2 bağlamları `preserveDrawingBuffer` ile açılır (görüntü kare bittikten
 * sonra da okunabilsin). Yalnızca denetimde; program bunu yapmaz.
 */
const PRESERVE_DRAWING_BUFFER = `
  (() => {
    const original = HTMLCanvasElement.prototype.getContext;
    HTMLCanvasElement.prototype.getContext = function (type, attributes) {
      if (type !== "webgl2") return original.call(this, type, attributes);
      return original.call(this, type, { ...(attributes ?? {}), preserveDrawingBuffer: true });
    };
  })();
`;

/** MilkDrop denetimlerinin penceresi (küçük: yazılımsal çizimde de hızlı). */
const MILKDROP_VIEWPORT = { width: 384, height: 216 };

/**
 * Gerçek MilkDrop sahnesinde sayfanın CSP'sinin `eval`'i gerçekten engellediği denetlenir:
 * Butterchurn bu koşulda çalışıyorsa JavaScript (`new Function`) yolunu kullanmıyordur.
 * Gölgelendiricili denemede çevrilen gölgelendirici ekran kartında derlenmiş olmalı.
 */
async function checkMilkdropPage(browser, milk = "parlama") {
  const label = "MilkDrop · CSP" + (milk === "parlama" ? "" : ` · ${MILKDROP_PRESETS[milk].name}`);
  const page = await openPage(browser, { viewport: MILKDROP_VIEWPORT, scale: 1 });
  const problems = [];
  // CSP denetiminin bilerek engellettiği dizgi `setTimeout`'unun konsol hatası beklenir.
  let expectEvalRefusal = false;
  page.on("console", (m) => {
    if (m.type() !== "error") return;
    if (expectEvalRefusal && /unsafe-eval/.test(m.text())) return;
    problems.push(`${label}: konsol: ${consoleText(m)}`);
  });
  page.on("pageerror", (e) => problems.push(`${label}: sayfa hatası: ${e}`));
  await page.addInitScript(initScript("milkdrop", { milk }));
  await startPlaying(page, 2000);
  const canvas = page.locator(".milkdrop-scene__canvas");
  const problem = await renderProblem(page, canvas, problems);
  if (problem) {
    await page.close();
    return [`${label}: ${problem}`];
  }
  await page.waitForFunction(() => {
    const c = document.querySelector(".milkdrop-scene__canvas");
    return !!c?.dataset.preset || c?.dataset.webgl === "off";
  });
  const state = await canvas.evaluate((c) => ({
    webgl: c.dataset.webgl ?? null,
    preset: c.dataset.preset ?? null,
    shaders: c.dataset.shaders ?? null,
    error: c.dataset.webglError ?? null,
  }));
  if (state.webgl !== "on" || !state.preset) {
    problems.push(
      `${label}: sahne çizilmiyor (WebGL ${state.webgl}, görsel ${state.preset ?? "yok"}` +
        `${state.error ? `, ${state.error}` : ""})`,
    );
  }
  // Gölgelendiricili görselde çeviri ekran kartında derlenmiş olmalı (varsayılana dönülmemiş).
  if (milk === "golge" && state.shaders !== "ok") {
    problems.push(
      `${label}: çevrilen gölgelendirici derlenmedi (${state.shaders ?? "bilinmiyor"})`,
    );
  }
  // CSP gerçekten uygulanıyor mu: sayfanın kendi kodundaki dizgi değerlendirmesi engellenmeli.
  // (`page.evaluate`'in kendisi CSP'den muaf olduğu için dizgi bir zamanlayıcıyla, sayfanın
  // kendi görevinde değerlendirilir.) Butterchurn bu sayfada açıldıysa `new Function`'a gerek
  // duymamıştır; engellenen her deneme konsola hata yazardı.
  expectEvalRefusal = true;
  await page.evaluate(() => {
    window.__cspViolations = [];
    document.addEventListener("securitypolicyviolation", (e) =>
      window.__cspViolations.push(e.violatedDirective),
    );
    setTimeout("window.__evalRan = true", 0);
  });
  await page.waitForTimeout(300);
  const csp = await page.evaluate(() => ({
    ran: window.__evalRan === true,
    violations: window.__cspViolations,
  }));
  expectEvalRefusal = false;
  if (csp.ran || !csp.violations.some((d) => d.startsWith("script-src"))) {
    problems.push(`${label}: sayfada eval engellenmiyor (CSP uygulanmadı)`);
  }
  await page.close();
  console.log(
    `${label}: WebGL ${state.webgl} · görsel ${state.preset ?? "-"} · gölgelendirici ` +
      `${state.shaders ?? "-"} · eval engelli`,
  );
  return problems;
}

/**
 * Projenin ürettiği hareketli APNG (`frames`: `{ rgba, delayMs }`, RGBA 8 bit): telifli içerik yok.
 */
function apng(width, height, frames) {
  const chunk = (type, data) => {
    const out = Buffer.alloc(12 + data.length);
    out.writeUInt32BE(data.length, 0);
    out.write(type, 4, "ascii");
    data.copy(out, 8);
    out.writeUInt32BE(
      crc32(Buffer.concat([Buffer.from(type, "ascii"), data])) >>> 0,
      8 + data.length,
    );
    return out;
  };
  const u32 = (...values) => {
    const b = Buffer.alloc(4 * values.length);
    values.forEach((v, i) => b.writeUInt32BE(v, 4 * i));
    return b;
  };
  const parts = [
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", Buffer.concat([u32(width, height), Buffer.from([8, 6, 0, 0, 0])])),
    chunk("acTL", u32(frames.length, 0)),
  ];
  let sequence = 0;
  frames.forEach((frame, i) => {
    const raw = Buffer.alloc((width * 4 + 1) * height);
    for (let y = 0; y < height; y++) {
      Buffer.from(frame.rgba.buffer, y * width * 4, width * 4).copy(raw, y * (width * 4 + 1) + 1);
    }
    const control = Buffer.alloc(26);
    control.writeUInt32BE(sequence++, 0);
    control.writeUInt32BE(width, 4);
    control.writeUInt32BE(height, 8);
    control.writeUInt16BE(Math.round(frame.delayMs), 20);
    control.writeUInt16BE(1000, 22);
    parts.push(chunk("fcTL", control));
    const data = deflateSync(raw);
    parts.push(
      i === 0 ? chunk("IDAT", data) : chunk("fdAT", Buffer.concat([u32(sequence++), data])),
    );
  });
  parts.push(chunk("IEND", Buffer.alloc(0)));
  return Buffer.concat(parts);
}

/**
 * Hareketli deneme resmi (64×36, 10 Hz): sol yarı siyah ↔ beyaz, sağ üst kırmızı ↔ gri, alt şerit
 * koyu ↔ parlak kırmızı; üstte bir ışık bloğu kayar.
 */
const MOVING_SIZE = [64, 36];
const MOVING_DELAY_MS = 100;
function movingAnimation() {
  const [w, h] = MOVING_SIZE;
  const grey = Math.round(255 * (1.055 * 0.2126 ** (1 / 2.4) - 0.055));
  const frames = Array.from({ length: 20 }, (_, f) => {
    const on = f % 2 === 0;
    const rgba = new Uint8Array(w * h * 4);
    for (let y = 0; y < h; y++) {
      for (let x = 0; x < w; x++) {
        let c;
        if (y >= h * 0.8) c = on ? [60, 0, 0] : [255, 0, 0];
        else if (x < w / 2) c = on ? [255, 255, 255] : [0, 0, 0];
        else c = on ? [255, 0, 0] : [grey, grey, grey];
        if (y < h * 0.25 && Math.abs(x - ((f * 3) % w)) < 3) c = [180, 200, 255];
        rgba.set([...c, 255], (y * w + x) * 4);
      }
    }
    return { rgba, delayMs: MOVING_DELAY_MS };
  });
  return { frames, url: `data:image/png;base64,${apng(w, h, frames).toString("base64")}` };
}

/**
 * "Kendi resmin" sahnesinde hareketli arka plan (projenin ürettiği APNG): kareler çözülmeli,
 * çubuklar ölçülmeli, arka plan kareden kareye değişmeli.
 */
async function checkPhotoMotion(browser) {
  const label = "Kendi resmin · hareketli arka plan";
  const step = 1000 / 60;
  const { frames, url } = movingAnimation();
  const page = await openPage(browser, {
    stepMs: step,
    viewport: { width: 384, height: 216 },
    scale: 1,
  });
  const problems = [];
  watchErrors(page, (e) => problems.push(`${label}: ${e}`));
  await page.addInitScript(initScript("photo", { image: url }));
  await startPlaying(page, 1000, step);
  await page.waitForFunction(
    () =>
      !!document.querySelector(".photo-scene__motion")?.dataset.frames &&
      document.querySelector(".photo-scene__bars")?.dataset.measured === "on",
  );
  const shown = await page.evaluate(
    () => document.querySelector(".photo-scene__motion")?.dataset.frames ?? null,
  );
  if (shown !== String(frames.length)) {
    await page.close();
    return [`${label}: hareketli resmin kareleri çözülmedi (kare ${shown ?? "yok"})`];
  }
  // Arka planın ortalama parlaklığı kareden kareye değişmeli (kareler 100 ms; 50 ms adımla).
  const means = [];
  for (let i = 0; i < 8; i++) {
    means.push(
      await page.evaluate(() => {
        const c = document.querySelector(".photo-scene__motion");
        const d = c.getContext("2d").getImageData(0, 0, c.width, c.height).data;
        let sum = 0;
        for (let k = 0; k < d.length; k += 4) sum += d[k] + d[k + 1] + d[k + 2];
        return sum / (d.length / 4) / 765;
      }),
    );
    await advance(page, 50, step);
  }
  await page.close();
  const motion = Math.max(...means) - Math.min(...means);
  console.log(`${label}: ${frames.length} kare · arka planın değişimi ${motion.toFixed(3)}`);
  if (!(motion > 0.05)) {
    problems.push(`${label}: hareketli resim oynamıyor (değişim ${motion.toFixed(4)})`);
  }
  return problems;
}

/** Işıltının ekran ölçeğinden bağımsızlığı: pencere ve izin verilen fark (CSS piksel). */
const PHOTO_GLOW_VIEWPORT = { width: 1280, height: 720 };
const PHOTO_GLOW_TOLERANCE = 1.5;

/**
 * Işıltının çubuk ucundan yukarı taşması (CSS piksel), cihaz piksel oranı `scale`'de: resimsiz
 * zeminde tam seste, her sütunda ışıltının başladığı satır (saydamlık ≥ %2) ile çubuğun opak özünün
 * başladığı satır (≥ %90) arası; özü olan sütunların ortancası. Çubukların boyundan bağımsızdır
 * (çubuk boyu çalıştırmadan çalıştırmaya birkaç piksel oynar), yalnızca bulanıklığa bağlıdır.
 */
async function photoGlowExtent(browser, scale) {
  const page = await openPage(browser, { viewport: PHOTO_GLOW_VIEWPORT, scale });
  const errors = [];
  watchErrors(page, (e) => errors.push(e));
  await page.addInitScript(initScript("photo", { level: 1 }));
  await startPlaying(page, 2500);
  await page.waitForFunction(
    () => document.querySelector(".photo-scene__bars")?.dataset.measured === "on",
  );
  const extent = await page.evaluate(() => {
    const bars = document.querySelector(".photo-scene__bars");
    const { width: W, height: H } = bars;
    const data = bars.getContext("2d").getImageData(0, 0, W, H).data;
    const tails = [];
    for (let x = 0; x < W; x++) {
      let glow = -1;
      let core = -1;
      for (let y = 0; y < H && core < 0; y++) {
        const a = data[(y * W + x) * 4 + 3];
        if (glow < 0 && a >= 0.02 * 255) glow = y;
        if (a >= 0.9 * 255) core = y;
      }
      if (glow >= 0 && core >= 0) tails.push(core - glow);
    }
    tails.sort((a, b) => a - b);
    return tails.length === 0 ? 0 : tails[Math.floor(tails.length / 2)];
  });
  await page.close();
  return { extent: extent / scale, errors };
}

/**
 * "Kendi resmin" ışıltısı ekran ölçeğinden bağımsız olmalı: tuvalin dönüşümü bulanıklık
 * süzgecini ölçeklemez (`glowFilter`): σ CSS pikselindedir; DPR 2'de ışıltının taşması DPR 1'dekiyle
 * aynı (en çok 1,5 CSS piksel farkla) olmalı.
 */
/** Söz zamanlaması denetiminde sözlerin ilk satırının başladığı an (şarkı saniyesi; çalma 60'tan başlar). */
const LYRIC_CHECK_START = 62;
/**
 * Sahte çekirdeğin yanıt gecikmesi (ms): IPC'nin payı da telafi edilmeli. Simetrik: gidiş ve dönüş
 * 3'er ms (Tauri'de ~0,5–1 ms), konum ortada okunur. Asimetrik: gidiş 6, dönüş 1 ms, konum gidişin sonunda okunur (programın
 * "ortada okundu" varsayımının bozulduğu, gerçekçi en kötü kısa sorgu).
 */
const LYRIC_IPC = { simetrik: [3, 3], asimetrik: [6, 1] };
// Sözün ekrandaki anının sapabileceği en büyük süre (yarım kare; yavaş makinede ölçülen karenin
// yarısı) ve tek bir düzensiz karedeki sınır: scripts/lib/lyricClock.mjs.
/** Kareler bundan uzunsa (ms; tarayıcı 50 kare/sn'nin altında) tek tek olaylar değil ortancalar denetlenir. */
const LYRIC_STRICT_FRAME_MS = 20;

/**
 * Denetimin sözleri: satırlar arasında boşluk var (satır söner, sıradaki belirir); her satırda dört
 * kelime, süreleri düzensiz (0,17–0,31 sn; kelime başları kare ızgarasının farklı yerlerine düşer, bir
 * karelik gecikme hep aynı fazda gizlenmesin). Biçim çekirdeğin `Lyrics` türü (src/lib/bindings/Lyrics.ts).
 */
function lyricCheckLyrics() {
  const lines = Array.from({ length: 6 }, (_, i) => {
    const start = LYRIC_CHECK_START + i * 1.537;
    const lengths = [0.17, 0.23, 0.31, 0.19].map((_, k, all) => all[(k + i) % all.length]);
    let at = start;
    const words = ["Bir ", "iki ", "üç ", `dört${i}`].map((text, k) => {
      const word = { start: at, end: at + lengths[k], text };
      at = word.end;
      return word;
    });
    return {
      start,
      end: at,
      text: words.map((w) => w.text).join(""),
      translation: null,
      words,
      estimated: false,
      uncertain: false,
    };
  });
  return { source: "sidecar", synced: true, lines, auto: null };
}

/**
 * Sözler sesle tam zamanında mı (src/lib/lyrics.ts): gerçek tarayıcıda, sanal saat olmadan; sahte
 * çekirdeğin konumu gerçek zamanla ilerler, yanıtları IPC gibi gecikir. Her karede ekrana çıkacak olan
 * (boyamadan hemen önce, `ResizeObserver` anında; CSS geçişleri dahil hesaplanmış saydamlık) okunur ve
 * o kare ekranda göründüğünde duyulan anla karşılaştırılır: kelime söylendiği karede yanmalı, satır
 * belirip sönerken saydamlığı yarıyı doğru karede geçmeli. Ses aygıtı gecikmesi ayarı (100 ms) sözleri
 * de o kadar geciktirmeli.
 *
 * Karenin ekrana çıktığı an: bir sonraki karenin başlangıcı (tarayıcı kareyi o vsync'te gösterir; ağır
 * karede de). Programın tahmininden (ölçülen kare süresi) bağımsızdır. Yine de tarayıcının anıdır,
 * ekranın değil: ekranla sesin fiziksel olarak aynı anda olduğunu yalnızca gerçek cihazda gözle deneme
 * gösterir (DOGRULAMA E11).
 * `heavyMs`: her karede sözlerden önce koşan ağır bir sahne (ms iş); `ipc`: `LYRIC_IPC`'deki biçim.
 */
/**
 * Sözlerin göründüğü iki yer: sahnenin üstündeki genel katman (`LyricsOverlay`) ve "Kendi resmin"in
 * başlık bloğu (`PhotoLyrics`). `box`: satırın saydamlığını taşıyan öğe; `lit`: kelimenin yandığı
 * saydamlık (sıradaki ile söylenenin ortası); `clock`: söylenen kelimenin ilerlemesi (`--p`) var mı.
 */
const LYRIC_VIEWS = {
  overlay: {
    name: "genel",
    scene: "spectrum",
    line: ".lyrics__line",
    box: ".lyrics__line",
    word: ".lyrics__word",
    lit: (0.34 + 1) / 2,
    clock: true,
  },
  photo: {
    name: "Kendi resmin",
    scene: "photo",
    line: ".photo-lyrics__line",
    box: ".photo-lyrics",
    word: ".photo-lyrics__word",
    // Söylenmemiş kelimenin saydamlığı ile söylenmekte olanınki (1) arası. Söylenmemiş kelime 7 Kasım'da
    // okunurluk için 0,5'ten 0,75'e çıktı (`DIMMEST_WORD_OPACITY`, src/lib/photoLyricLook.ts).
    lit: (0.75 + 1) / 2,
    clock: false,
  },
};

/** `SCENE_CPU_THROTTLE=4`: sayfanın işlemcisi 4× yavaşlatılır (yavaş CI koşucusunu yerelde taklit eder). */
async function throttleCpu(page) {
  const rate = Number(process.env.SCENE_CPU_THROTTLE ?? 1);
  if (!(rate > 1)) return;
  const cdp = await page.context().newCDPSession(page);
  await cdp.send("Emulation.setCPUThrottlingRate", { rate });
}

async function checkLyricsTiming(
  browser,
  { delayMs = 0, heavyMs = 0, ipc = "simetrik", view = LYRIC_VIEWS.overlay } = {},
) {
  const [requestMs, responseMs] = LYRIC_IPC[ipc];
  const label =
    `Söz zamanlaması (${view.name}) · ses gecikmesi ${delayMs} ms` +
    (heavyMs ? ` · ağır sahne ${heavyMs} ms` : "") +
    (ipc === "simetrik" ? "" : ` · IPC ${ipc}`);
  // Küçük pencere: ekran kartsız makinede de sahne her karede çizilebilsin (ölçüm kare hızına bağlı).
  const page = await browser.newPage({
    viewport: { width: 640, height: 430 },
    deviceScaleFactor: SCALE,
  });
  page.setDefaultTimeout(SLOW);
  await throttleCpu(page);
  await page.route("**/*", async (route) => {
    if (route.request().resourceType() !== "document") return route.continue();
    const response = await route.fetch();
    await route.fulfill({
      response,
      headers: { ...response.headers(), "content-security-policy": APP_CSP },
    });
  });
  const problems = [];
  watchErrors(page, (e) => problems.push(`${label}: ${e}`));
  const lyrics = lyricCheckLyrics();
  // Çekirdeğin konumu: 60. saniyeden gerçek zamanla ilerler (sayfanın kendi saatiyle).
  await page.addInitScript(
    `${initScript(view.scene, {})}
    (() => {
      const base = window.__TAURI_INTERNALS__.invoke;
      // Konum, çalma düğmesine basıldığı anda 60. saniyeden başlar (gerçek çekirdek de çalmayla başlar). Sayfa
      // yüklenince başlatılsaydı yavaş açılışta (ör. 6× işlemci yavaşlatma, "Kendi resmin") ilk satır sözler
      // istenmeden önce biter ve sapma olarak ölçülürdü.
      let started = performance.now();
      window.__coreStarted = started;
      const wait = (ms) => new Promise((done) => setTimeout(done, ms));
      window.__TAURI_INTERNALS__.invoke = async (cmd, args) => {
        if (cmd === "toggle_playback" && !window.__corePlayed) {
          window.__corePlayed = true;
          started = performance.now();
          window.__coreStarted = started;
        }
        if (cmd === "track_lyrics") return ${JSON.stringify(lyrics)};
        if (cmd === "audio_delay_get") return ${delayMs};
        // Sahne dinlenir (görsel verisi yok): ekran kartsız makinede de her kare çizilsin.
        if (cmd === "visual_frame") return null;
        const status = await base(cmd, args);
        if (!status || status.state !== "playing" || !("underruns" in status)) return status;
        // Çekirdek ayrı süreçtedir: isteği gidişten tam ${requestMs} ms sonra okur, ana iş parçacığı dolu
        // olsa da (sahte çekirdeğin zamanlayıcısı ana iş parçacığını bekler; gerçek gidiş beklemez). Yanıt
        // ise ana iş parçacığı boşalınca işlenir (zamanlayıcılar bunu doğal olarak yapar).
        const sent = performance.now();
        await wait(${requestMs});
        await wait(${responseMs});
        const read = sent + ${requestMs};
        // Çekirdek konumu ölçtüğü anı ve durumu okuduğu anı da bildirir (duvar saati, Unix ms;
        // programın gerçek çekirdeği gibi). Duvar saati arayüzün saatinden 37 ms ileri kaymış (NTP
        // düzeltmesi): program farkı sorgulardan tahmin etmeli.
        const wall = performance.timeOrigin + read + 37;
        return {
          ...status,
          positionSecs: 60 + (read - started) / 1000,
          positionAtMs: wall,
          readAtMs: wall,
        };
      };
      // Ağır sahne: her karede, sözlerden önce koşan çizim (ilk kaydedilen geri çağrı önce koşar).
      if (${heavyMs} > 0) {
        const busy = () => {
          const until = performance.now() + ${heavyMs};
          while (performance.now() < until) {}
          requestAnimationFrame(busy);
        };
        requestAnimationFrame(busy);
      }
      // Her karede, boyamadan hemen önce ekrana çıkacak sözler.
      const samples = [];
      window.__lyricSamples = samples;
      let frameAt = 0;
      let width = 1;
      addEventListener("DOMContentLoaded", () => {
        const probe = document.createElement("div");
        probe.style.cssText = "position:fixed;left:0;top:0;height:1px;pointer-events:none";
        document.body.append(probe);
        new ResizeObserver(() => {
          const line = document.querySelector(${JSON.stringify(view.line)});
          const box = document.querySelector(${JSON.stringify(view.box)});
          const words = line ? [...line.querySelectorAll(${JSON.stringify(view.word)})] : [];
          const current = words.findIndex((w) => w.classList.contains("is-current"));
          samples.push({
            // Söylenen kelimenin ilerlemesi (--p): programın bu karede kullandığı söz zamanı.
            current: current < 0 ? null : { k: current, p: Number(words[current].style.getPropertyValue("--p")) },
            at: frameAt,
            text: line ? line.textContent : null,
            opacity: line && box ? Number(getComputedStyle(box).opacity) : 0,
            words: words.map((w) => Number(getComputedStyle(w).opacity)),
          });
        }).observe(probe);
        const loop = (t) => {
          frameAt = t;
          width = 3 - width;
          probe.style.width = width + "px";
          requestAnimationFrame(loop);
        };
        requestAnimationFrame(loop);
      });
    })();`,
  );
  await page.goto(APP_URL);
  await page.waitForTimeout(300);
  await page.mouse.click(5, 5);
  // Kütüphane boşken çekmece açık başlar: kapatılır (sözler sahnenin üstünde, çekmecesiz görünür).
  if (await page.locator("#drawer.is-open").count()) {
    await page.keyboard.press("Escape");
    await page.waitForFunction(() => !document.querySelector("#drawer.is-open"));
  }
  await page.keyboard.press("Space"); // çal
  const last = lyrics.lines.at(-1);
  // Son satır sönene kadar (sanal saat yok: gerçek zamanla bekler). Sayfanın içinde beklenir:
  // Playwright'ın sık yoklaması (`waitForFunction`) sayfanın karelerini yavaşlatıyor.
  await page.evaluate(
    (end) =>
      new Promise((done) => {
        const check = () =>
          60 + (performance.now() - window.__coreStarted) / 1000 > end
            ? done()
            : setTimeout(check, 500);
        check();
      }),
    last.end + 1,
  );
  const { samples, started } = await page.evaluate(() => ({
    samples: window.__lyricSamples,
    started: window.__coreStarted,
  }));
  await page.close();

  // Karenin ekranda göründüğü anda duyulan şarkı anı ve sözlerin o anda olması gereken zamanı. Kare
  // en geç bir sonraki karenin başında görünür (`lyricTime`); bir sonraki kare gecikmişse (uzun kare)
  // ne zaman göründüğü bilinemez: en erken kendi başından bir kare süresi sonra (`earliestTime`;
  // önce bu kare mi taştı, yoksa araya giren iş mi sonrakini geciktirdi, tarayıcıdan okunamaz).
  // Düzenli karede ikisi aynıdır: sistematik gecikme yine yakalanır.
  const gaps = samples.slice(1).map((s, i) => s.at - samples[i].at);
  const frameMs = [...gaps].sort((a, b) => a - b)[gaps.length >> 1] ?? 0;
  const songTime = (at) => 60 + (at - started) / 1000 - delayMs / 1000;
  const shown = samples.slice(0, -1).map((s, i) => ({
    ...s,
    lyricTime: songTime(samples[i + 1].at),
    earliestTime: songTime(Math.min(s.at + frameMs, samples[i + 1].at)),
  }));
  /** Görünme anı belirsiz aralığın hedefe uzaklığı (ms; + geç, − erken, aralığın içindeyse 0). */
  const distance = (earliest, latest, target) =>
    earliest > target ? (earliest - target) * 1000 : latest < target ? (latest - target) * 1000 : 0;
  /** Uzun karede (yarım kareden çok gecikmiş sonraki kare) görülen olaylar: yalnızca bilgi için. */
  let longFrameEvents = 0;
  /**
   * Bir olayın (ör. kelime yandı) ilk görüldüğü kare: olay o karenin şarkı zamanıyla bir önceki karenin
   * zamanı arasında olmalı (± tolerans). Sapma: olayın görüldüğü aralığın hedefe uzaklığı (ms).
   */
  const events = [];
  /** Olayı ölçer ve görüldüğü karenin sırasını döndürür (`from`: aramaya bu kareden başlanır). */
  const measure = (name, target, happened, from = 1) => {
    const i = shown.findIndex(
      (s, k) => k >= Math.max(1, from) && happened(s) && !happened(shown[k - 1]),
    );
    if (i < 0) {
      events.push({ name, error: null });
      return -1;
    }
    // Olay önceki karede görülmedi, bu karede görüldü: hedef, önceki karenin en erken görünme anıyla bu
    // karenin en geç görünme anı arasında olmalı. Hedef aralığın içindeyse sapma 0; değilse en yakın ucu.
    const error = distance(shown[i - 1].earliestTime, shown[i].lyricTime, target);
    if ((shown[i - 1].lyricTime - shown[i - 1].earliestTime) * 1000 > frameMs / 2)
      longFrameEvents++;
    events.push({ name, error });
    return i;
  };
  const half = view.lit;
  lyrics.lines.forEach((line, j) => {
    const visible = (s) => s.text === line.text && s.opacity >= 0.5;
    // Belirme: saydamlık LYRIC_LEAD (0,25 sn) içinde 0 → 1, yarısı başlangıçtan 0,125 sn önce;
    // sönme: satırın bitişinden sonra LYRIC_TAIL (0,4 sn) içinde, yarısı 0,2 sn sonra.
    const shownAt = measure(`satır ${j + 1} belirir`, line.start - 0.125, visible);
    if (shownAt >= 0) measure(`satır ${j + 1} söner`, line.end + 0.2, (s) => !visible(s), shownAt);
    line.words.forEach((word, k) => {
      const lit = (s) => s.text === line.text && (s.words[k] ?? 0) >= half;
      measure(`satır ${j + 1} kelime ${k + 1}`, word.start, lit);
    });
  });
  const errors = events.map((e) => e.error).filter((e) => e !== null);
  // Programın söz saati: söylenen kelimenin ilerlemesinden (0 < p < 1) geri hesaplanan zaman, karenin
  // olması gereken zamanıyla karşılaştırılır (ms; + geç).
  const clock = [];
  for (const [si, s] of shown.entries()) {
    if (!s.current || !(s.current.p > 0 && s.current.p < 1)) continue;
    const line = lyrics.lines.find((l) => l.text === s.text);
    const word = line?.words[s.current.k];
    if (!word) continue;
    // Programın bu kareyi çizerken bildiği kare süresi (önceki aralıklardan) ile gerçekte gelen sonraki
    // karenin süresi arasındaki fark kaçınılmazdır: görünme anı bu aralıkta sayılır (`shownRange`).
    const range = shownRange(s.at, samples[si + 1].at - s.at, programFrameMs(gaps.slice(0, si)));
    clock.push(
      distance(
        songTime(range.lo),
        songTime(range.hi),
        word.start + s.current.p * (word.end - word.start),
      ),
    );
  }
  const clockMean = clock.reduce((a, b) => a + b, 0) / Math.max(1, clock.length);
  const clockWorst = clock.reduce((m, e) => (Math.abs(e) > Math.abs(m) ? e : m), 0);
  const wordErrors = events
    .filter((e) => e.name.includes("kelime") && e.error !== null)
    .map((e) => e.error);
  const lineErrors = events
    .filter((e) => !e.name.includes("kelime") && e.error !== null)
    .map((e) => e.error);
  const stat = (list) => {
    const sorted = [...list].sort((a, b) => a - b);
    return list.length
      ? `ortanca ${sorted[sorted.length >> 1].toFixed(1)} ms, en kötü ${sorted.reduce((m, e) => (Math.abs(e) > Math.abs(m) ? e : m), 0).toFixed(1)} ms`
      : "ölçülemedi";
  };
  const longFrames = gaps.filter((g) => g > frameMs * 1.5).length;
  console.log(
    `${label}: ${samples.length} kare (ortanca ${frameMs.toFixed(1)} ms; uzun ${longFrames}, ` +
      `${longFrameEvents} olay uzun karede) · kelimeler: ${stat(wordErrors)} · ` +
      `satırlar: ${stat(lineErrors)} · söz saati (${clock.length} kare): ortalama ${clockMean.toFixed(1)} ms, ` +
      `en kötü ${clockWorst.toFixed(1)} ms`,
  );
  const shownVerdict = lyricClockVerdict(clock, frameMs);
  console.log(
    `${label}: söz saati %95 ${shownVerdict.p95.toFixed(1)} ms, %99 ${shownVerdict.p99.toFixed(1)} ms ` +
      `(sınır ${lyricTolerance(frameMs).toFixed(1)} / ${LYRIC_FRAME_LIMIT_MS} ms)`,
  );
  const median = (list) => [...list].sort((a, b) => a - b)[list.length >> 1] ?? 0;
  if (frameMs > LYRIC_STRICT_FRAME_MS || heavyMs > 0) {
    // Çok yavaş tarayıcı (ekran kartsız makine) ya da ağır sahne (yüklü makinede vsync kaçar): kareler
    // düzensiz, gecikeceği önceden bilinmeyen bir kare tek olayı bir kare kaydırır. Yalnızca ortancalar
    // denetlenir: sistematik gecikme yine yakalanır (mutasyonla sınandı).
    console.log(
      `${label}: ${heavyMs > 0 ? "ağır sahne" : "yavaş tarayıcı"} (kare ${frameMs.toFixed(0)} ms): ` +
        "yalnızca ortancalar denetlendi",
    );
    const checks = [
      ["söz saati", clock],
      ["kelimeler", wordErrors],
      ["satırlar", lineErrors],
    ];
    // Aşırı yüklü karede (iş > kare süresi) saat kaymasıyla asimetrik yanıt bir arada ayırt edilemez
    // (hangi yolun uzun olduğu bilinmez): hedef bir kare (docs/arastirma/sozler).
    const tolerance = heavyMs > 1000 / 60 ? 1000 / 60 : LYRIC_TOLERANCE_MS;
    for (const [name, list] of checks) {
      if (list.length > 0 && Math.abs(median(list)) > tolerance) {
        problems.push(`${label}: ${name} ortancası ${median(list).toFixed(1)} ms sapıyor`);
      }
    }
    if (events.some((e) => e.error === null)) problems.push(`${label}: bazı olaylar hiç görülmedi`);
    if (view.clock && clock.length === 0) problems.push(`${label}: söz saati ölçülemedi`);
  } else {
    // Tek tük düzensiz kare (önceden bilinemeyen vsync kaçması, çöp toplama) bir olayı bir iki kare
    // kaydırabilir: söz saatinin %95'i yarım karenin, %99'u bir karenin içinde olmalı; olaylardan en
    // çok biri yarım kareyi (yine bir kareyi aşmadan) geçebilir. Sistematik bir kare gecikme hepsini aşar.
    // Yarım kare 60 Hz'te 8 ms, yavaş makinede (kareler 17–20 ms) ölçülen karenin yarısı.
    const halfFrame = lyricTolerance(frameMs);
    const { p95, p99, ok: clockOk } = lyricClockVerdict(clock, frameMs);
    if (!view.clock) {
      // Söylenen kelimenin ilerlemesi yok: saat genel katmanda ölçülür (aynı zaman yolu).
    } else if (clock.length < 10) {
      problems.push(`${label}: söz saati ölçülemedi (${clock.length} kare)`);
    } else if (!clockOk) {
      problems.push(
        `${label}: söz saati sapıyor (%95'i ${p95.toFixed(1)} ms, %99'u ${p99.toFixed(1)} ms; ` +
          `sınır ${halfFrame.toFixed(1)} / ${LYRIC_FRAME_LIMIT_MS} ms)`,
      );
    }
    const late = events.filter((e) => e.error !== null && Math.abs(e.error) > halfFrame);
    for (const e of events) {
      if (e.error === null) problems.push(`${label}: ${e.name} hiç görülmedi`);
      else if (
        Math.abs(e.error) > LYRIC_FRAME_LIMIT_MS ||
        (late.length > 1 && Math.abs(e.error) > halfFrame)
      ) {
        problems.push(
          `${label}: ${e.name} ${e.error > 0 ? "geç" : "erken"} (${e.error.toFixed(1)} ms)`,
        );
      }
    }
  }
  if (errors.length === 0) problems.push(`${label}: hiçbir olay ölçülemedi`);
  return problems;
}

/**
 * Tıklama kaydı (scripts/lib/clickProbe.mjs): `armClickProbe`'dan sonra sayfaya gelen güvenilir fare
 * olaylarının hedefi, hedef kaydedilen düğmenin içinde mi, o an sinema görünümü müydü; ve sonraki
 * gerçek karelerin sayısı. Yakalama evresinde, pencerede: ürünün dinleyicilerinden önce, onlara dokunmadan.
 */
const clickProbeScript = `
  (() => {
    const probe = { armed: false, button: null, events: [], frames: 0 };
    window.__clickProbe = probe;
    const name = (el) => el instanceof Element
      ? el.tagName + [...el.classList].slice(0, 2).map((c) => "." + c).join("")
      : String(el && el.nodeName);
    for (const type of ${JSON.stringify(PROBE_EVENTS)}) {
      window.addEventListener(type, (e) => {
        if (!probe.armed || !e.isTrusted || probe.events.length >= 20) return;
        probe.events.push({ type, target: name(e.target),
          onButton: !!probe.button && e.target instanceof Node && probe.button.contains(e.target),
          cinema: !!document.querySelector(".app.is-cinema") });
      }, true);
    }
    const frame = window.__realFrame ?? requestAnimationFrame;
    const tick = () => { if (probe.armed) probe.frames += 1; frame(tick); };
    frame(tick);
    // Uzun görevler (≥ 50 ms; başlangıç ve süre, ms): yavaş yanıtın sayfanın kendi işi mi olduğu.
    window.__longTasks = [];
    try {
      new PerformanceObserver((list) => {
        for (const t of list.getEntries()) {
          if (window.__longTasks.length < 500) window.__longTasks.push([t.startTime, t.duration]);
        }
      }).observe({ type: "longtask", buffered: true });
    } catch {}
  })();
`;

/**
 * Ana iş parçacığının ölçümü (CDP `Performance`): `describeMainThread`'in girdisi. Sayfa takılırsa 5 sn'de
 * vazgeçilir (null); denetimin sonucunu değiştirmez, yalnızca iletiye girer.
 */
async function mainThreadMeter(page) {
  const session = await page
    .context()
    .newCDPSession(page)
    .catch(() => null);
  if (session) await session.send("Performance.enable").catch(() => {});
  const within = (promise) =>
    Promise.race([promise, new Promise((resolve) => setTimeout(() => resolve(null), 5000))]).catch(
      () => null,
    );
  return {
    /** Anlık ölçüm ve sayfanın saati (`performance.now()`, uzun görevleri süzmek için). */
    async read() {
      if (!session) return null;
      const result = await within(session.send("Performance.getMetrics"));
      const at = await within(page.evaluate(() => performance.now()));
      if (!result || at === null) return null;
      return { metrics: Object.fromEntries(result.metrics.map((m) => [m.name, m.value])), at };
    },
    /** İki ölçüm arası, tek satır. */
    async describe(from, to) {
      if (!from || !to) return "ana iş parçacığı ölçülemedi";
      const tasks =
        (await within(
          page.evaluate(
            ([a, b]) =>
              (window.__longTasks ?? []).filter(([s]) => s >= a && s < b).map(([, d]) => d),
            [from.at, to.at],
          ),
        )) ?? [];
      return describeMainThread(from.metrics, to.metrics, tasks);
    },
  };
}

/** Kaydı tıklanacak düğmeyle başlatır (önceki olaylar silinir). */
async function armClickProbe(button) {
  await button.evaluate((b) => {
    const probe = window.__clickProbe;
    Object.assign(probe, { armed: true, button: b, events: [], frames: 0 });
  });
}

/** Kaydı okur (`describeClickProbe`'un girdisi); sayfa yeniden yüklendiyse `armed` yanlıştır. */
async function readClickProbe(page, navigations) {
  const record = await page.evaluate(() => {
    const probe = window.__clickProbe;
    const now = [...document.querySelectorAll("button")].find((b) => b === probe?.button);
    return {
      armed: !!probe?.armed,
      events: probe?.events ?? [],
      buttonConnected: !!probe?.button?.isConnected,
      sameButton: !!now,
      dialogOpened: window.__dialogOpened === true,
      frames: probe?.frames ?? 0,
    };
  });
  return { ...record, navigations };
}

/**
 * "Resim seç…" düğmesinin o anki durumu (fare gelemeyince iletiye): yeri ve yarım saniye sonraki yeri
 * (Playwright "kararlı" için iki karede aynı yeri ister), orta noktasında en üstteki öğe, düğmede ve
 * atalarında süren animasyonlar, sinema görünümü, sekme görünür mü. Sayfa takılırsa 5 sn'de vazgeçilir.
 */
async function buttonState(page) {
  const read = () =>
    page.evaluate(() => {
      const b = [...document.querySelectorAll("button")].find(
        (x) => x.textContent?.trim() === "Resim seç…",
      );
      if (!b) return null;
      const r = b.getBoundingClientRect();
      const top = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2);
      const name = (el) =>
        el
          ? el.tagName +
            [...el.classList]
              .slice(0, 2)
              .map((c) => "." + c)
              .join("")
          : "yok";
      const moving = [];
      for (let el = b; el; el = el.parentElement) {
        for (const a of el.getAnimations()) {
          if (a.playState === "running")
            moving.push(`${name(el)}:${a.animationName ?? a.transitionProperty ?? "?"}`);
        }
      }
      return {
        rect: [r.x, r.y, r.width, r.height].map((v) => Math.round(v * 10) / 10).join(","),
        top: top === b || b.contains(top) ? "düğme" : name(top),
        moving: moving.slice(0, 4).join(" ") || "yok",
        cinema: !!document.querySelector(".app.is-cinema"),
        visible: document.visibilityState,
      };
    });
  const timeout = (ms) => new Promise((_, no) => setTimeout(() => no(new Error(`${ms} ms`)), ms));
  const first = await Promise.race([read(), timeout(5000)]);
  if (!first) return "düğme belgede yok";
  await new Promise((r) => setTimeout(r, 500));
  const second = await Promise.race([read(), timeout(5000)]);
  const where =
    second && second.rect !== first.rect ? `${first.rect} → ${second.rect} (kayıyor)` : first.rect;
  return (
    `yer ${where} · ortada ${first.top} · animasyon ${first.moving} · ` +
    `sinema ${first.cinema ? "açık" : "kapalı"} · sekme ${first.visible}`
  );
}

/**
 * Resim seçilmemişken sahnenin ortasındaki "Resim seç…" düğmesi gerçekten tıklanabilmeli: tam
 * ekran çubuk tuvali (ya da başka bir katman) üstünü örtüp tıklamayı yutmamalı. Gerçek fareyle
 * tıklanır (Playwright önce düğmenin o noktada en üstte olduğunu denetler); dosya penceresi açılmalı.
 */
async function checkPhotoChooseButton(browser) {
  const label = "Kendi resmin · Resim seç… düğmesi";
  const page = await openPage(browser);
  const problems = [];
  watchErrors(page, (e) => problems.push(`${label}: ${e}`));
  await page.addInitScript(initScript("photo", {}));
  await page.addInitScript(clickProbeScript);
  // Tıklamadan sonra sayfa yeniden yüklenirse (Playwright tıklamayı yine "tamam" sayar) iletide yazar.
  let navigations = 0;
  let armed = false;
  page.on("framenavigated", (frame) => {
    if (armed && frame === page.mainFrame()) navigations += 1;
  });
  await startPlaying(page, 1500);
  // Kütüphane boşken çekmece açık başlar: kullanıcı gibi kapatılır (sahne görünür).
  if (await page.locator("#drawer.is-open").count()) {
    await page.keyboard.press("Escape");
    await page.waitForFunction(() => !document.querySelector("#drawer.is-open"));
  }
  // Düğme, arka plan resminin durumu gelince çizilir (`useBackgroundSource`: önce "pending"). Yazılımla
  // çizen yavaş CI makinesinde bu 5 sn'yi aşabiliyordu (#140, #217): önce düğmenin çıkması uzun süre
  // beklenir; tıklama ve pencerenin açılması için sınır yine 5 sn.
  const button = page.getByRole("button", { name: "Resim seç…" });
  try {
    await button.waitFor({ state: "visible", timeout: 30_000 });
  } catch (e) {
    problems.push(
      `${label}: düğme 30 sn'de görünmedi (resim durumu gelmedi?) (${String(e).split("\n")[0]})`,
    );
    await page.close();
    return problems;
  }
  // Düğme çıktığı anda sahne de kuruluyor (React etkileri, ölçüm). Yazılımla çizen yavaş CI makinesinde
  // tıklama ara sıra 5 sn'yi aşıyordu (#229, #230, #235). Nedeni ölçüldü: fare pencereye girince sinema
  // görünümü uyanır, cam denetimler belirir; o geçiş boyunca sayfa ağırlaşır (yerelde yanıt ~1 ms'den
  // ~150 ms'ye, CI'da tıklama denemesinden sonra 1,2 sn). Tıklama bu geçişin ortasına düşüyordu. Gerçek
  // kullanıcı gibi önce fare düğmeye getirilir ve sayfa yeniden sakinleşene kadar (iki görev turu art arda
  // iki kez fare gelmeden önceki yanıtın 1,5 katı ya da 50 ms içinde; en çok 30 sn, düğmenin çıkması için
  // verilen süre kadar) beklenir; sonra tıklanır. Tıklama ve
  // pencere için 5 sn'lik sınır ve Playwright'ın "düğme o noktada en üstte mi" denetimi aynen kalır.
  // Düşerse iletide sayfanın tıklamadan önce ve sonra ne kadar geç yanıt verdiği yazar.
  const responseMs = async () => {
    const started = Date.now();
    await page.evaluate(() => new Promise((r) => setTimeout(() => setTimeout(r, 0), 0)));
    return Date.now() - started;
  };
  // Sakin sayfanın yanıtı (fare gelmeden önce üç ölçümün ortancası); yazılımla çizen makinede kendisi de
  // 100 ms'yi aşabilir (#235: 130 ms).
  // Fare ve tıklama boyunca sahne yeni kare çizmez (katmanlar yerinde; denetlenen, düğmenin üstte olması).
  await holdSceneFrames(page);
  const meter = await mainThreadMeter(page);
  const atStart = await meter.read();
  const quiet = [await responseMs(), await responseMs(), await responseMs()].sort(
    (a, b) => a - b,
  )[1];
  const calmMs = Math.max(50, 1.5 * quiet);
  const atHover = await meter.read();
  const threadBefore = await meter.describe(atStart, atHover);
  const hoverStarted = Date.now();
  try {
    await button.hover({ timeout: 30_000 });
  } catch (e) {
    // Playwright'ın bekleme kaydı (görünür mü, kararlı mı, örtülü mü) ve o anki sayfa: düşüşün nedeni
    // iletiden okunsun (5 Aralık 2026, PR #344: iki koşuda bu adımda düştü, ileti nedeni söylemiyordu).
    const after = await responseMs().catch(() => "-");
    const state = await buttonState(page).catch(
      (err) => `düğmenin durumu okunamadı (${String(err).split("\n")[0]})`,
    );
    const threadAfter = await meter.describe(atHover, await meter.read());
    problems.push(
      `${label}: fare düğmeye 30 sn'de gelemedi (${describeActionError(e)}) · sayfa yanıtı: önce ` +
        `${quiet} ms, sonra ${after} ms · sayfada: ${state} · fare gelmeden: ${threadBefore} · ` +
        `sonra: ${threadAfter}`,
    );
    await page.close();
    return problems;
  }
  let calm = 0;
  let before = await responseMs();
  while (Date.now() - hoverStarted < 30_000) {
    calm = before <= calmMs ? calm + 1 : 0;
    if (calm >= 2) break;
    before = await responseMs();
  }
  const settleMs = Date.now() - hoverStarted;
  // Playwright'ın "tıklandı" demesi `click`'in düğmeye ulaştığını kanıtlamaz (bkz. clickProbe.mjs): sayfada
  // olayların gerçekte nereye gittiği kaydedilir, düşerse iletide yazar.
  await armClickProbe(button);
  armed = true;
  try {
    try {
      await button.click({ timeout: 5000 });
    } catch (first) {
      // Sayfa sakinleştikten sonra bile makine takılabiliyor (#280: fare geldikten 14 sn sonra tıklama 5 sn'yi
      // aştı, aynı koşuda ağ kaynağı da tükenmişti). Yalnızca zaman aşımı için, tıklamayı örten bir öğe
      // YOKSA, bir kez daha denenir ve günlüğe yazılır; "intercepts" (örtülü düğme) hiç yeniden denenmez.
      const text = String(first);
      if (!/TimeoutError/.test(text) || /intercepts/.test(text)) throw first;
      console.warn(
        `${label}: tıklama 5 sn'de olmadı, bir kez daha deneniyor (${text.split("\n")[0]})`,
      );
      await button.click({ timeout: 5000 });
    }
    // Yoklama zamanlayıcıyla (varsayılan her karede): ekran kartı işi takılıp kare gelmese de koşul okunur.
    await page.waitForFunction(() => window.__dialogOpened === true, null, {
      timeout: 5000,
      polling: 100,
    });
    const cinema = (await readClickProbe(page, navigations)).events.some((e) => e.cinema);
    const threadAfter = await meter.describe(atHover, await meter.read());
    console.log(
      `${label}: tıklanınca dosya seçme penceresi açılıyor (fare geldikten sonra sayfa ${settleMs} ms'de ` +
        `sakinleşti; ${cinema ? "sinema görünümünden" : "denetimler görünürken"} tıklandı) · ` +
        `fare gelmeden: ${threadBefore} · sonra: ${threadAfter}`,
    );
  } catch (e) {
    const after = await responseMs().catch(() => "-");
    const reason = describeActionError(e);
    const clicked = await readClickProbe(page, navigations)
      .then(describeClickProbe)
      .catch((err) => `tıklama kaydı okunamadı (${String(err).split("\n")[0]})`);
    const threadAfter = await meter.describe(atHover, await meter.read());
    problems.push(
      `${label}: tıklanamıyor ya da pencere açılmıyor (${reason}) · sayfa yanıtı: tıklamadan önce ` +
        `${before} ms (sakin ${quiet} ms; fare geldikten ${settleMs} ms sonra), sonra ${after} ms · ` +
        `sayfada: ${clicked} · fare gelmeden: ${threadBefore} · sonra: ${threadAfter}`,
    );
  }
  await page.close();
  return problems;
}

async function checkPhotoGlowScale(browser) {
  const one = await photoGlowExtent(browser, 1);
  const two = await photoGlowExtent(browser, 2);
  const errors = [...one.errors, ...two.errors];
  console.log(
    `Kendi resmin · ışıltının çubuk ucundan taşması: DPR 1 ${one.extent.toFixed(1)} px, DPR 2 ` +
      `${two.extent.toFixed(1)} px (CSS piksel)`,
  );
  const problems = errors.map((e) => `Kendi resmin · DPR: ${e}`);
  if (!(one.extent > 0) || !(Math.abs(one.extent - two.extent) <= PHOTO_GLOW_TOLERANCE)) {
    problems.push(
      `Kendi resmin: ışıltı ekran ölçeğine bağlı (DPR 1 ${one.extent.toFixed(1)} px, DPR 2 ` +
        `${two.extent.toFixed(1)} px; fark > ${PHOTO_GLOW_TOLERANCE})`,
    );
  }
  return problems;
}

/**
 * Söz denetiminin sahte sözleri (projenin özgün sözü). Sahte çekirdekte konum 60. saniyede durur:
 * satır 58–64 sn; kısa satırda ikinci kelime söyleniyor, uzun satırda (küçülüp kayması için) sona
 * yakın bir kelime.
 */
const LYRIC_SHORT = "Gökyüzünde yıldızlar dans ediyor";
const LYRIC_LONG =
  "Uzun bir yolun sonunda şafak söküyor, rüzgâr ıslık çalıyor, şehir uyanıyor, sokak lambaları " +
  "birer birer sönüyor, kuşlar damlarda bekleşiyor, denizden serin bir koku geliyor, biz hâlâ aynı " +
  "şarkıyı söylüyoruz, sesimiz kısılana dek, sabah olmasın diye";
function fakeLyrics(long) {
  const parts = (long ? LYRIC_LONG : LYRIC_SHORT).split(" ");
  // Konum (60 sn, sanal saatle biraz ilerler) kısa satırda ikinci, uzun satırda %60'taki kelimede.
  const at = long ? Math.floor(parts.length * 0.6) : 1;
  const step = 0.4;
  const start = 60 - (at + 0.5) * step;
  return {
    source: "file",
    synced: true,
    lines: [
      {
        start,
        end: start + step * parts.length,
        text: parts.join(" "),
        translation: null,
        estimated: false,
        words: parts.map((w, j) => ({
          start: start + j * step,
          end: start + (j + 1) * step,
          text: j < parts.length - 1 ? `${w} ` : w,
        })),
      },
    ],
  };
}

/**
 * "Kendi resmin"de sözler başlık bloğunda (sanatçı adının altında) görünür, genel üst-orta katmanda
 * görünmez ve ışık çizgisiyle (ışıltısıyla) çakışmaz; uzun satır kesilmeden ayrılan yerde kalır.
 */
/**
 * "Kendi resmin"de söz satırı başka bir öğenin üstüne biniyor mu (bağımsız incelemenin ölçümü,
 * docs/arastirma/sozler/inceleme/): denetimler görünürken üst ortadaki satır, sinema görünümünde
 * başlık bloğundaki satır; birkaç pencere boyunda, uzun satırla. Söz satırının görünen kutusu ile
 * görünür (yazısı, arka planı ya da kenarı olan) her öğenin kesişimi ölçülür. Sahnenin kendi çizimi,
 * sözlerin kendi parçaları ve çekmece (sözleri bilerek örter) sayılmaz; sahnedeki düğmeler sayılır.
 */
async function checkLyricsOverlap(browser) {
  const problems = [];
  const cases = [
    { width: 1280, height: 720, long: false },
    { width: 1280, height: 720, long: true },
    { width: 1024, height: 600, long: true },
    { width: 800, height: 600, long: true },
    { width: 1920, height: 1080, long: false },
  ];
  const measure = ([selector, clipSelector]) => {
    const visible = (el) => {
      let v = 1;
      for (let e = el; e; e = e.parentElement) {
        const st = getComputedStyle(e);
        if (st.display === "none" || st.visibility === "hidden") return 0;
        v *= parseFloat(st.opacity);
      }
      return v;
    };
    const line = document.querySelector(selector);
    if (!line) {
      const cinema = !!document.querySelector(".app.is-cinema");
      return { error: `${selector} yok (sinema görünümü ${cinema ? "açık" : "kapalı"})` };
    }
    const a = line.getBoundingClientRect();
    const clip = clipSelector ? document.querySelector(clipSelector)?.getBoundingClientRect() : a;
    const box = {
      left: Math.max(a.left, clip.left),
      right: Math.min(a.right, clip.right),
      top: Math.max(a.top, clip.top),
      bottom: Math.min(a.bottom, clip.bottom),
    };
    const stage = document.querySelector(".stage");
    const hits = [];
    for (const el of document.body.querySelectorAll("*")) {
      if (el.contains(line) || el.closest(".lyrics, .lyrics-notice, .photo-lyrics, #drawer"))
        continue;
      if (stage?.contains(el) && el.tagName !== "BUTTON") continue;
      const v = visible(el);
      if (v < 0.05) continue;
      const st = getComputedStyle(el);
      const hasText = [...el.childNodes].some(
        (n) => n.nodeType === 3 && n.textContent.trim() !== "",
      );
      const painted =
        hasText ||
        ["BUTTON", "svg", "CANVAS", "IMG", "INPUT"].includes(el.tagName) ||
        (st.backgroundColor !== "rgba(0, 0, 0, 0)" && st.backgroundColor !== "transparent") ||
        st.backdropFilter !== "none";
      if (!painted) continue;
      const r = el.getBoundingClientRect();
      const w = Math.min(r.right, box.right) - Math.max(r.left, box.left);
      const h = Math.min(r.bottom, box.bottom) - Math.max(r.top, box.top);
      if (w > 1 && h > 1) {
        hits.push(
          `${el.tagName.toLowerCase()}.${[...el.classList].join(".")} (${Math.round(w)}×${Math.round(h)} px)`,
        );
      }
    }
    return {
      cinema: !!document.querySelector(".app.is-cinema"),
      opacity: visible(line),
      hits: [...new Set(hits)].slice(0, 6),
    };
  };
  for (const { width, height, long } of cases) {
    const label = `Kendi resmin · söz üst üste · ${width}×${height}${long ? " uzun satır" : ""}`;
    const page = await openPage(browser, { viewport: { width, height }, scale: 1 });
    watchErrors(page, (e) => problems.push(`${label}: ${e}`));
    await page.addInitScript(initScript("photo", { lyrics: fakeLyrics(long) }));
    await startPlaying(page, 1500);
    if (await page.locator("#drawer.is-open").count()) {
      await page.keyboard.press("Escape");
      await page.waitForFunction(() => !document.querySelector("#drawer.is-open"));
    }
    await page.mouse.move(width / 3, height / 3);
    await page.mouse.move(width / 3 + 20, height / 3 + 10);
    await page.waitForTimeout(1200);
    // Sinema görünümü gerçek saatle 4 sn hareketsizlikte açılır; yavaş makinede (CI'da Windows,
    // yazılımla çizim) fare hareketinden ölçüme kadar bu süre dolabiliyordu ve üstteki söz katmanı
    // kalkmış oluyordu (#203). Ölçümden hemen önce fare yeniden kıpırdatılır ve satır beklenir;
    // ölçülen şey aynı (denetimler görünürken söz satırının kesişimleri).
    // Çok yavaş makinede (#218'in koşusu: tek ölçüm 30 sn) fare hareketinden ölçüme kadar 4 sn yine
    // dolabiliyor. Ölçüm boyunca kullanıcı fareyi kıpırdatıyormuş gibi sayfada her yarım saniyede bir
    // `pointermove` gönderilir: denetimler ölçüm bitene dek görünür kalır. Ölçülen şey değişmez.
    await startKeepAwake(page);
    await page.mouse.move(width / 3 + 40, height / 3 + 20);
    await page
      .waitForSelector(".photo-lyrics-top .photo-lyrics__line", {
        state: "attached",
        timeout: 3_000,
      })
      .catch(() => {});
    const controls = await page.evaluate(measure, [
      ".photo-lyrics-top .photo-lyrics__line",
      ".photo-lyrics-top",
    ]);
    await stopKeepAwake(page);
    // Fare kıpırdamaz: sinema görünümü (gerçek saatle 4 sn), yazı CSS geçişiyle (0,8 sn) gelir.
    await advance(page, 6000);
    await page.waitForFunction(() => !!document.querySelector(".app.is-cinema"), null, {
      timeout: 20_000,
    });
    await page.waitForTimeout(1200);
    const cinema = await page.evaluate(measure, [".photo-lyrics__line", ".photo-scene__lyrics"]);
    await page.close();
    console.log(
      `${label}: denetimler görünürken ${controls.hits?.length ?? "?"} kesişim, sinemada ` +
        `${cinema.hits?.length ?? "?"} kesişim`,
    );
    for (const [mode, r, wantCinema] of [
      ["denetimler görünürken", controls, false],
      ["sinema görünümünde", cinema, true],
    ]) {
      if (r.error) problems.push(`${label} (${mode}): ${r.error}`);
      else if (r.cinema !== wantCinema) problems.push(`${label} (${mode}): görünüm beklenmedik`);
      else if (!(r.opacity > 0.5)) problems.push(`${label} (${mode}): söz görünmüyor`);
      else if (r.hits.length > 0)
        problems.push(`${label} (${mode}): söz üstünde: ${r.hits.join(", ")}`);
    }
  }
  return problems;
}

async function checkPhotoLyrics(browser) {
  const problems = [];
  for (const long of [false, true]) {
    const label = `Kendi resmin · şarkı sözleri${long ? " (uzun satır)" : ""}`;
    const page = await openPage(browser, { viewport: PHOTO_GLOW_VIEWPORT, scale: 1 });
    watchErrors(page, (e) => problems.push(`${label}: ${e}`));
    await page.addInitScript(initScript("photo", { lyrics: fakeLyrics(long) }));
    await startPlaying(page, 1500);
    if (await page.locator("#drawer.is-open").count()) {
      await page.keyboard.press("Escape");
      await page.waitForFunction(() => !document.querySelector("#drawer.is-open"));
    }
    if (!long) {
      // Denetimler görünürken (fare kıpırdadı): sözler üst ortada aynı tek satır (başlık bloğunun yeri
      // alttaki büyük başlıkla çakışır); başlık bloğu görünmez.
      // Yavaş koşucuda fare hareketinden ölçüme kadar 4 sn dolup sinema görünümü ölçümden önce açılıyordu
      // ("ölçülemedi", 12 Kasım 2026): ölçüm boyunca sayfaya `pointermove` gönderilir (lib/keepAwake.mjs).
      await startKeepAwake(page);
      await page.mouse.move(400, 300);
      await page.mouse.move(420, 310);
      await page.waitForTimeout(1200); // CSS geçişi (gerçek saatle 0,8 sn)
      const shown = await page.evaluate(() => {
        const opacity = (selector) => {
          let el = document.querySelector(selector);
          let value = el ? 1 : 0;
          for (; el; el = el.parentElement) value *= parseFloat(getComputedStyle(el).opacity);
          return value;
        };
        return {
          cinema: !!document.querySelector(".app.is-cinema"),
          overlay: opacity(".photo-lyrics-top .photo-lyrics__line"),
          photo: opacity(".photo-scene__lyrics .photo-lyrics__line"),
          title: opacity(".photo-scene__title"),
        };
      });
      await stopKeepAwake(page);
      console.log(
        `${label} · denetimler görünürken: üstteki söz ${shown.overlay.toFixed(2)}, başlık altındaki ` +
          `${shown.photo.toFixed(2)}, başlık ${shown.title.toFixed(2)}`,
      );
      if (shown.cinema) {
        problems.push(`${label}: denetimler görünürken sinema görünümüne geçti (ölçülemedi)`);
      } else if (!(shown.overlay > 0.9) || !(shown.photo < 0.05) || !(shown.title < 0.05)) {
        problems.push(
          `${label}: denetimler görünürken söz üstte görünmeli, başlık bloğu görünmemeli ` +
            `(üstte ${shown.overlay.toFixed(2)}, başlık altında ${shown.photo.toFixed(2)}, başlık ` +
            `${shown.title.toFixed(2)})`,
        );
      }
    }
    // Fare kıpırdamaz: sinema görünümü (başlık ve sözler görünür; gerçek saatle 4 sn, hızlı tarayıcıda
    // sanal saat bundan önce biter: açıkça beklenir).
    await advance(page, 6000);
    await page.waitForFunction(() => !!document.querySelector(".app.is-cinema"), null, {
      timeout: 20_000,
    });
    // Yazı sinema görünümüne CSS geçişiyle (gerçek saatle, 0,8 sn) gelir.
    await page.waitForTimeout(1500);
    const samples = [];
    for (let i = 0; i < 3; i++) {
      samples.push(
        await page.evaluate(() => {
          const H = innerHeight;
          const rect = (el) => el?.getBoundingClientRect() ?? null;
          const text = document.querySelector(".photo-scene__text");
          const slot = document.querySelector(".photo-scene__lyrics");
          const line = document.querySelector(".photo-lyrics__line");
          const lift = parseFloat(getComputedStyle(text).getPropertyValue("--photo-lift")) || 0;
          const artist = rect(document.querySelector(".photo-scene__artist"));
          const clock = rect(document.querySelector(".photo-scene__clock"));
          const r = rect(slot);
          const lineRect = rect(line);
          const current = document.querySelector(".photo-lyrics__word.is-current");
          return {
            cinema: !!document.querySelector(".app.is-cinema"),
            textOpacity: text ? parseFloat(getComputedStyle(text).opacity) : 0,
            overlay: !!document.querySelector(".lyrics"),
            words: document.querySelectorAll(".photo-lyrics__word").length,
            slot: r && { top: r.top, bottom: r.bottom, left: r.left, right: r.right },
            artistBottom: artist?.bottom ?? null,
            clockLeft: clock?.left ?? null,
            lineTop: H / 2 - lift,
            currentVisible:
              !current || !r
                ? null
                : (() => {
                    const c = current.getBoundingClientRect();
                    const mid = (c.left + c.right) / 2;
                    return mid >= r.left - 1 && mid <= r.right + 1;
                  })(),
            fontSize: lineRect && line ? parseFloat(getComputedStyle(line).fontSize) : null,
            // Söz yerinin kendi yazı boyu (küçülmemiş satırınki; kullanıcının seçtiği boyla).
            slotFontSize: slot ? parseFloat(getComputedStyle(slot).fontSize) : null,
            current: current?.textContent ?? null,
            panned: line?.style.transform ?? "",
          };
        }),
      );
      await advance(page, 1000);
    }
    await page.close();
    const shown = samples.filter((s) => s.words > 0);
    const first = samples[0];
    console.log(
      `${label}: ${shown.length}/${samples.length} örnekte satır; sinema ${first.cinema ? "açık" : "kapalı"}, ` +
        `yazı saydamlığı ${first.textOpacity.toFixed(2)}; söz alanı ${first.slot ? `${Math.round(first.slot.top)}–${Math.round(first.slot.bottom)} px` : "yok"}, ` +
        `çizginin ışıltısı ${Math.round(first.lineTop)} px'ten aşağıda; yazı boyu ` +
        `${first.fontSize?.toFixed(1)} px, söylenen "${first.current}"${first.panned ? `, kayma ${first.panned}` : ""}`,
    );
    // Küçülme söz yerinin kendi boyuna göre (boy kullanıcının seçimiyle değişir; 7 Kasım'dan önce
    // sabit 16 px'ti, taban boy 1,4 kat büyüyünce göreli oldu): en az %10 küçük.
    if (long && !(first.fontSize < 0.9 * first.slotFontSize && first.panned && first.current))
      problems.push(`${label}: uzun satır küçülüp kaymadı`);
    if (shown.length < samples.length) problems.push(`${label}: sözler başlık bloğunda görünmüyor`);
    for (const s of samples) {
      if (s.overlay) problems.push(`${label}: sözler genel katmanda da çizildi (çift)`);
      if (!s.slot) {
        problems.push(`${label}: başlık bloğunda söz yeri yok`);
        continue;
      }
      if (s.slot.bottom > s.lineTop + 0.5)
        problems.push(
          `${label}: sözler ışık çizgisiyle çakışıyor (alt ${s.slot.bottom.toFixed(1)} > ${s.lineTop.toFixed(1)})`,
        );
      if (s.artistBottom !== null && s.slot.top < s.artistBottom - 0.5)
        problems.push(`${label}: sözler sanatçı adının altında değil`);
      if (s.clockLeft !== null && s.slot.right > s.clockLeft + 0.5)
        problems.push(`${label}: sözler saatin üstüne taşıyor`);
      if (s.currentVisible === false)
        problems.push(`${label}: söylenen kelime ayrılan yerin dışında (uzun satır kayamadı)`);
    }
    if (!first.cinema || first.textOpacity < 0.99)
      problems.push(`${label}: sinema görünümünde başlık ve sözler görünmüyor`);
  }
  return problems;
}

/** Parçacık denetiminde en az bu kadar görünür parçacık pikseli (çizginin doğru yanında). */
const PARTICLE_MIN_PIXELS = 20;

/**
 * "Kendi resmin" parçacıkları gerçekten çiziliyor mu: Kıvılcım çizginin üstünde, Kar altında
 * görünür piksel bırakmalı; Kapalı'da ve "animasyonları azalt"ta parçacık tuvali hiç olmamalı.
 * Parçacıklar ayrı tuvalde (`.photo-scene__particles`) olduğundan çubukların ölçümleri değişmez.
 */
async function checkPhotoParticles(browser) {
  const cases = [
    { style: "sparks", side: "above" },
    { style: "snow", side: "below" },
    { style: "off", side: null },
    { style: "sparks", reduced: true, side: null },
  ];
  const problems = [];
  for (const { style, reduced = false, side } of cases) {
    const label = `Kendi resmin · parçacıklar ${style}${reduced ? " (animasyonları azalt)" : ""}`;
    const page = await openPage(browser, { viewport: PHOTO_GLOW_VIEWPORT, scale: 1 });
    page.on("console", (m) => {
      if (m.type() === "error") problems.push(`${label}: konsol: ${consoleText(m)}`);
    });
    page.on("pageerror", (e) => problems.push(`${label}: sayfa hatası: ${e}`));
    await page.addInitScript(initScript("photo", { particles: style }));
    if (reduced) await page.emulateMedia({ reducedMotion: "reduce" });
    await startPlaying(page, 3000);
    const result = await page.evaluate(() => {
      // Sahne hiç açılmadıysa "tuval yok" bir başarı sayılmasın.
      if (!document.querySelector(".photo-scene__bars")) return "sahne yok";
      const canvas = document.querySelector(".photo-scene__particles");
      if (!canvas) return null;
      const { width: W, height: H } = canvas;
      const data = canvas.getContext("2d").getImageData(0, 0, W, H).data;
      const line = H / 2;
      let above = 0;
      let below = 0;
      for (let y = 0; y < H; y++) {
        for (let x = 0; x < W; x++) {
          if (data[(y * W + x) * 4 + 3] < 8) continue;
          if (y < line - 4) above++;
          else if (y > line + 4) below++;
        }
      }
      return { above, below };
    });
    await page.close();
    if (result === "sahne yok") {
      problems.push(`${label}: "Kendi resmin" sahnesi açılmadı`);
      continue;
    }
    if (!side) {
      console.log(`${label}: parçacık tuvali ${result ? "VAR" : "yok"}`);
      if (result) problems.push(`${label}: parçacıklar çizilmemeliydi`);
      continue;
    }
    console.log(
      `${label}: ${result ? `çizginin üstünde ${result.above}, altında ${result.below} piksel` : "tuval yok"}`,
    );
    if (!result) {
      problems.push(`${label}: parçacık tuvali yok`);
      continue;
    }
    const near = side === "above" ? result.above : result.below;
    const far = side === "above" ? result.below : result.above;
    if (near < PARTICLE_MIN_PIXELS || near <= far) {
      problems.push(
        `${label}: parçacıklar beklenen yanda değil (üstte ${result.above}, altta ${result.below})`,
      );
    }
  }
  return problems;
}

/** Döngü denemesi: bu kadar kare (60 kare/sn) en çok bu kadar sürede çizilmeli. */
const LOOP_FRAMES = 60;
const LOOP_BUDGET_MS = 60_000;

/**
 * Programı dondurabilecek döngü: deneme presetinin denkleminde `loop(2000000000, …)` var; program
 * onu MilkDrop'un sınırına (1 048 576 tur) kırpar (`milkdrop/eel.rs`). Kırpılmasaydı her kare
 * saniyelerce sürerdi. Gerçek sahnede 60 kare çizilir, süresi ölçülür.
 */
async function checkMilkdropLoop(browser) {
  const label = "MilkDrop · döngü sınırı";
  const step = 1000 / 60;
  const page = await openPage(browser, { stepMs: step, viewport: MILKDROP_VIEWPORT, scale: 1 });
  const problems = [];
  page.on("console", (m) => {
    if (m.type() === "error") problems.push(`${label}: konsol: ${consoleText(m)}`);
  });
  page.on("pageerror", (e) => problems.push(`${label}: sayfa hatası: ${e}`));
  await page.addInitScript(initScript("milkdrop", { milk: "dongu" }));
  await startPlaying(page, 500, step);
  const canvas = page.locator(".milkdrop-scene__canvas");
  const problem = await renderProblem(page, canvas, problems);
  if (problem) {
    await page.close();
    return [`${label}: ${problem}`];
  }
  const preset = await canvas.evaluate((c) => c.dataset.preset ?? null);
  const started = Date.now();
  await advance(page, (LOOP_FRAMES * 1000) / 60, step);
  const ms = Date.now() - started;
  await page.close();
  console.log(
    `${label}: görsel ${preset ?? "yok"} · ${LOOP_FRAMES} kare ${(ms / 1000).toFixed(1)} sn`,
  );
  if (preset !== MILKDROP_PRESETS.dongu.name) problems.push(`${label}: döngülü görsel açılmadı`);
  if (ms > LOOP_BUDGET_MS) {
    problems.push(
      `${label}: ${LOOP_FRAMES} kare ${(ms / 1000).toFixed(1)} sn sürdü (döngü kırpılmadı?)`,
    );
  }
  return problems;
}

/**
 * Sahte kütüphane: 400 şarkı (sanal kaydırma devrede), uzun adlar, 40 albüm, 12 sanatçı, 3 liste.
 * Adlar bilerek uzun: dar çekmecede taşan bir şey varsa görünür.
 */
function fakeLibrary() {
  const artists = Array.from({ length: 12 }, (_, i) =>
    i === 0
      ? "Çok Uzun Adlı Bir Sanatçı ve Orkestrası (Canlı Kayıt Topluluğu)"
      : `Sanatçı ${i + 1}`,
  );
  const keys = ["8A", "9B", "11A", "4B", "1A", "12B"];
  const tracks = Array.from({ length: 400 }, (_, i) => {
    const artist = artists[i % artists.length];
    const album =
      i % 10 === 0 ? "Gerçekten Uzun Bir Albüm Adı: Bütün Kayıtlar 1998–2026" : `Albüm ${i % 40}`;
    return {
      id: i + 1,
      path: `C:/Müzik/${artist}/${album}/${i + 1}.flac`,
      title:
        i % 7 === 0
          ? `Çok Uzun Bir Şarkı Adı Ki Dar Çekmeceye Sığmasın Diye Yazıldı ${i}`
          : `Şarkı ${i + 1}`,
      artist,
      album,
      albumArtist: artist,
      trackNumber: (i % 12) + 1,
      durationSecs: 180 + (i % 120),
      codec: "flac",
      bpm: 90 + (i % 60),
      analyzed: true,
      key: keys[i % keys.length],
    };
  });
  const albums = Array.from({ length: 40 }, (_, i) => ({
    name: tracks[i].album,
    artist: tracks[i].artist,
    trackCount: 10,
    durationSecs: 2400,
    coverPath: tracks[i].path,
    bpm: tracks[i].bpm,
    key: tracks[i].key,
  }));
  return {
    status: {
      folders: [{ id: 1, path: "C:/Müzik", trackCount: tracks.length, single: false }],
      trackCount: tracks.length,
      analyzed: tracks.length,
      scan: { scanning: false, found: 0, processed: 0, current: null },
      problems: [],
    },
    tracks,
    albums,
    artists: artists.map((name) => ({
      name,
      albumCount: 3,
      trackCount: 33,
      coverPath: tracks[0].path,
    })),
    playlists: [
      "Akşam",
      "Çok uzun adlı bir çalma listesi, yolculuk için seçilmiş şarkılar",
      "Koşu",
    ].map((name, i) => ({ id: i + 1, name, trackCount: 12, durationSecs: 2600, collagePaths: [] })),
  };
}

/**
 * Kütüphane de öteki paneller gibi sağdaki çekmecede açılır (proje sahibinin isteği, 13 Kasım 2026):
 * çekmece Ekolayzer'dekiyle aynı yerde ve genişlikte; içinde hiçbir görünüm yatay taşmaz (kaydırılan
 * kutunun scrollWidth'i clientWidth'ini aşmaz, hiçbir öğe çekmecenin dışına çıkmaz; başlıktaki açılır
 * menüler açıkken de). Boş ve şarkılı kütüphanede, 1280×720 ve 1920×1080'de; uzun listede sanal
 * kaydırma dar çekmecede de satır çizer. Esc çekmeceyi kapatır.
 */
async function checkLibraryDrawer(browser) {
  const problems = [];
  // Geliştirirken görünümlerin ekran görüntüsü: `SCENE_LIBRARY_SHOTS=klasör` (depoya girmez).
  const shots = process.env.SCENE_LIBRARY_SHOTS;
  for (const viewport of [
    { width: 1280, height: 720 },
    { width: 1920, height: 1080 },
  ]) {
    for (const filled of [false, true]) {
      const label = `kütüphane çekmecesi ${viewport.width}×${viewport.height} ${filled ? "şarkılı" : "boş"}`;
      const page = await openPage(browser, { viewport, scale: 1 });
      page.setDefaultTimeout(30_000);
      watchErrors(page, (p) => problems.push(`${label}: ${p}`));
      await page.addInitScript(
        initScript("sky") +
          "window.__quietNotices = true;\n" +
          (filled ? `window.__fakeLibrary = ${JSON.stringify(fakeLibrary())};` : ""),
      );
      await page.goto(APP_URL);
      await advance(page, 500);
      await page.waitForSelector("#drawer.is-open");
      const shot = async (name) => {
        const file = `${viewport.width}-${filled ? "dolu" : "bos"}-${name}`;
        if (shots) await page.screenshot({ path: `${shots}/${file}.png` });
      };
      const rect = () =>
        page.locator("#drawer").evaluate((el) => {
          const r = el.getBoundingClientRect();
          return [r.x, r.y, r.width, r.height].map(Math.round).join(",");
        });
      const overflow = async (view) => {
        const found = await page.evaluate(() => {
          const box = document.getElementById("drawer").getBoundingClientRect();
          const out = [];
          const name = (el) =>
            el.tagName.toLowerCase() +
            (typeof el.className === "string" && el.className.trim()
              ? "." + el.className.trim().split(/\s+/).join(".")
              : "");
          for (const el of document.querySelectorAll("#drawer *")) {
            const r = el.getBoundingClientRect();
            if (r.width === 0 || r.height === 0 || el.closest("[hidden]")) continue;
            // Kapalı açılır menünün içi görünmez (yerleşimi yine de ölçülebilir).
            const menu = el.closest("details");
            if (menu && !menu.open && !el.closest("summary")) continue;
            const style = getComputedStyle(el);
            if (style.visibility === "hidden") continue;
            // Dikey kaydırılan listenin görünmeyen satırları sayılmaz.
            if (r.bottom < box.top || r.top > box.bottom) continue;
            if (r.left < box.left - 1 || r.right > box.right + 1) {
              const from = Math.round(r.left - box.left);
              const to = Math.round(r.right - box.left);
              out.push(
                `${name(el)} çekmeceden taşıyor (${from}…${to} / ${Math.round(box.width)} px)`,
              );
            }
            if (/(auto|scroll)/.test(style.overflowX) && el.scrollWidth > el.clientWidth + 1) {
              out.push(`${name(el)} yatay kayıyor (${el.scrollWidth} > ${el.clientWidth})`);
            }
          }
          return [...new Set(out)].slice(0, 6);
        });
        problems.push(...found.map((p) => `${label}: ${view}: ${p}`));
      };
      // Görünümü ve başlıktaki her açılır menüyü (açıkken) ölçer.
      const measureView = async (view) => {
        await overflow(view);
        await shot(view);
        const menus = page.locator("#drawer .library__header details > summary");
        for (let i = 0; i < (await menus.count()); i++) {
          await menus.nth(i).click();
          await advance(page, 100);
          await overflow(`${view}, ${i + 1}. menü açık`);
          await menus.nth(i).click(); // kapatır (Esc çekmeceyi de kapatırdı)
          await advance(page, 100);
        }
      };
      const libraryRect = await rect();
      if (!filled) await measureView("boş kütüphane");
      for (const view of filled
        ? ["Şarkılar", "Albümler", "Sanatçılar", "Gökyüzü", "Listeler"]
        : []) {
        await page
          .locator(".library__views")
          .getByRole("button", { name: view, exact: true })
          .click();
        await advance(page, 300);
        await measureView(view);
        if (view === "Şarkılar") {
          const rows = await page.locator("#drawer .library__list .library__row").count();
          if (rows < 5) problems.push(`${label}: uzun listede yalnızca ${rows} satır çizildi`);
          // Sanal kaydırma: listenin sonuna inince görünen alan yine satırlarla dolu.
          const list = page.locator("#drawer .library__list");
          await list.evaluate((el) => {
            el.scrollTop = el.scrollHeight;
            el.dispatchEvent(new Event("scroll"));
          });
          await advance(page, 200);
          const shown = await list.evaluate((el) => {
            const box = el.getBoundingClientRect();
            return [...el.querySelectorAll(".library__row")].filter((row) => {
              const r = row.getBoundingClientRect();
              return r.top >= box.top - 1 && r.bottom <= box.bottom + 1;
            }).length;
          });
          if (shown < 5) {
            problems.push(`${label}: listenin sonunda yalnızca ${shown} satır görünüyor`);
          }
          await overflow("Şarkılar, listenin sonu");
          const dj = page.getByRole("button", { name: "DJ görünümü" });
          await dj.click();
          await advance(page, 200);
          await measureView("DJ görünümü");
          await dj.click();
        }
        const pages = {
          Albümler: ["Albüm 1", "Albümlere dön"],
          Sanatçılar: ["Sanatçı 2", "Sanatçılara dön"],
          Listeler: ["Akşam", "Listelere dön"],
        };
        if (pages[view]) {
          const [open, back] = pages[view];
          await page.locator("#drawer .library button").filter({ hasText: open }).first().click();
          await advance(page, 300);
          await measureView(`${view} sayfası`);
          await page.getByRole("button", { name: back, exact: true }).click();
          await advance(page, 200);
        }
      }
      // Öteki paneller: aynı yer, aynı genişlik.
      await page.getByRole("tab", { name: "Ekolayzer", exact: true }).click();
      await advance(page, 300);
      await shot("Ekolayzer");
      const eqRect = await rect();
      if (eqRect !== libraryRect) {
        problems.push(`${label}: kütüphane çekmecesi ${libraryRect}, Ekolayzer ${eqRect}`);
      }
      // Esc kapatır (odak listede değilken; ilk Esc aramayı temizler, burada arama boş).
      await page.getByRole("tab", { name: "Kütüphane", exact: true }).click();
      await page.keyboard.press("Escape");
      await advance(page, 600);
      if (await page.locator("#drawer.is-open").count()) {
        problems.push(`${label}: Esc çekmeceyi kapatmadı`);
      }
      await page.close();
    }
  }
  return problems;
}

const server = await preview({
  preview: { host: HOST, port: PORT, strictPort: true },
  logLevel: "warn",
});
const channel = process.env.SCENE_BROWSER_CHANNEL;
const executablePath = channel ? undefined : process.env.SCENE_BROWSER_PATH;
const args = (process.env.SCENE_BROWSER_ARGS ?? "").split(/\s+/).filter(Boolean);
const browser = await chromium.launch({ channel, executablePath, args });
console.log(`Tarayıcı: ${browser.version()} ${args.length ? `(${args.join(" ")})` : ""}`);
// Denetimler önce sırayla listelenir, sonra bu parçanınkiler koşar (`SCENE_SHARD`, CI'da üç paralel
// iş). Sıra eskisiyle aynı; tek parçada (yerelde) hepsi koşar.
const tasks = [];
/**
 * Şarkı haritası şeridinin WebGL2 görünümleri (D neon, E 3B dalga, F yıldız tozu, G aurora; Ayarlar'dan,
 * `lyraska.serit`; drop efekti `lyraska.seritDrop`): şerit iki drop'un (güçlü, normal) üstünden geçerken
 * Görsel Yönetmen'in notu hızlı desende (saniyede 8 nabız, açılım ve beklenti açık-kapalı). Şeridin tuvali
 * kare kare okunur (WCAG penceresi büyüklüğünde ortalama parlaklık): drop patlaması görülmeli ve şerit
 * değişmeli.
 */
const STRIP_SECONDS = 2;
async function checkStrip(browser, style, drop = "isik") {
  const label = `Şerit taslağı ${style.toUpperCase()}${drop === "isik" ? "" : ` · ${drop}`}`;
  const seconds = STRIP_SECONDS;
  const step = 1000 / 60;
  const page = await openPage(browser, {
    stepMs: step,
    viewport: { width: 1280, height: 720 },
    scale: 1,
  });
  const problems = [];
  page.on("console", (m) => {
    if (m.type() === "error") problems.push(`${label}: konsol: ${consoleText(m)}`);
  });
  page.on("pageerror", (e) => problems.push(`${label}: sayfa hatası: ${e}`));
  await page.addInitScript(PRESERVE_DRAWING_BUFFER);
  // Oynatıcının konum tahmini de sanal saatle (yoksa gerçek saatle tahmin edilen konum her durum yanıtında
  // birkaç piksel geri sıçrar).
  await page.addInitScript(`performance.now = () => window.__sceneTime?.now ?? 0;`);
  await page.addInitScript(initScript("vu"));
  await page.addInitScript(`
    try {
      localStorage.setItem("lyraska.serit", "${style}");
      localStorage.setItem("lyraska.seritDrop", "${drop}");
    } catch {}
    (() => {
      const base = window.__TAURI_INTERNALS__.invoke;
      const pos = () => 62.5 + (window.__sceneTime?.now ?? 0) / 1000;
      const sections = [
        { start: 0, end: 63, energy: 0.4, label: 0 },
        { start: 63, end: 120, energy: 0.9, label: 1 },
        { start: 120, end: 240, energy: 0.5, label: 2 },
      ];
      const energy = Array.from({ length: 240 }, (_, t) => (t < 63 ? 0.35 + 0.05 * (t % 3) : 0.9));
      window.__TAURI_INTERNALS__.invoke = async (cmd, args) => {
        if (cmd === "song_map") {
          return { meter: 4, downbeatPhase: 0, grouping: [], meterConfidence: 1,
            downbeats: Array.from({ length: 128 }, (_, i) => i * 1.875), sections,
            drops: [63.4, 64.4, 70, 100], dropConfidence: [0.95, 0.7, 0.95, 0.2], energy,
            gridFit: { bpmExact: 128, residualMedianMs: 0, residualP95Ms: 0, djReady: false, segments: [] } };
        }
        const r = await base(cmd, args);
        if (cmd === "visual_frame" && r) {
          const t = (window.__sceneTime?.now ?? 0) / 1000;
          const on = Math.floor(t * 16) % 2 === 0;
          return { ...r, positionSecs: pos(), director: { ...r.director, rhythm: { ...r.director.rhythm,
            pulse: on ? 1 : 0, anticipation: on ? 1 : 0, release: on ? 1 : 0 } } };
        }
        if (r && typeof r === "object" && "state" in r && "track" in r) return { ...r, positionSecs: pos() };
        return r;
      };
    })();
  `);
  const started = Date.now();
  await startPlaying(page, 300, step);
  await page.waitForFunction(
    () =>
      !!document.querySelector(
        ".strip-gl__canvas[data-webgl='on'], .strip-gl__canvas[data-webgl-error]",
      ),
  );
  const webgl = await page.evaluate(
    () => document.querySelector(".strip-gl__canvas")?.dataset.webgl,
  );
  if (webgl !== "on") {
    await page.close();
    return [`${label}: şerit WebGL2 ile çizilmiyor`];
  }
  await page.evaluate(`
    (() => {
      const lin = new Float64Array(256).map((_, i) => {
        const v = i / 255;
        return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
      });
      const out = { means: [], burst: 0 };
      window.__stripFrames = out;
      window.__frameProbe = () => {
        const c = document.querySelector(".strip-gl__canvas");
        const gl = c?.getContext("webgl2");
        if (!gl) return;
        const W = c.width;
        const H = c.height;
        const px = new Uint8Array(W * H * 4);
        gl.readPixels(0, 0, W, H, gl.RGBA, gl.UNSIGNED_BYTE, px);
        const scale = W / c.clientWidth;
        const ww = Math.min(W, Math.round(((341 * innerWidth) / 1024) * scale));
        const wh = Math.min(H, Math.round(((256 * innerWidth) / 1024) * scale));
        const col = new Float64Array(W);
        const means = [];
        for (let y0 = 0; y0 + wh <= H; y0 += 16) {
          col.fill(0);
          for (let y = y0; y < y0 + wh; y++) {
            for (let x = 0; x < W; x++) {
              const i = (y * W + x) * 4;
              col[x] += 0.2126 * lin[px[i]] + 0.7152 * lin[px[i + 1]] + 0.0722 * lin[px[i + 2]];
            }
          }
          for (let x0 = 0; x0 + ww <= W; x0 += 16) {
            let sum = 0;
            for (let x = x0; x < x0 + ww; x++) sum += col[x];
            means.push(sum / (ww * wh));
          }
        }
        out.means.push(means);
        out.burst = Math.max(out.burst, Number(c.dataset.burst ?? 0));
      };
    })();
  `);
  await advance(page, seconds * 1000, step);
  const result = await page.evaluate(() => {
    window.__frameProbe = null;
    return { ...window.__stripFrames, error: window.__probeError ?? null };
  });
  await page.close();
  if (result.error) problems.push(`${label}: ölçüm hatası: ${result.error}`);
  const count = result.means.length;
  let motion = 0;
  for (let w = 0; w < (result.means[0]?.length ?? 0); w++) {
    const series = result.means.map((f) => f[w]);
    motion = Math.max(motion, Math.max(...series) - Math.min(...series));
  }
  console.log(
    `${label}: en büyük patlama ${result.burst.toFixed(2)} · değişim ${motion.toFixed(3)} · ` +
      `${count} kare · ${((Date.now() - started) / 1000).toFixed(1)} sn`,
  );
  if (count < seconds * 60 * 0.9) problems.push(`${label}: yalnızca ${count} kare ölçüldü`);
  if (result.burst < 0.3) {
    problems.push(`${label}: drop patlaması görülmedi (${result.burst}): ölçüm drop'u kaçırdı`);
  }
  if (motion < 0.0005) problems.push(`${label}: şerit değişmiyor (${motion.toFixed(4)})`);
  return problems;
}

/**
 * Ekran kartı bağlamı düşünce (WEBGL_lose_context) şerit Klasik şeride düşer ve konum çizgisi görünür;
 * bağlam geri gelince WebGL2 şeridi yeniden kurulur.
 */
async function checkStripContextLoss(browser) {
  const label = "Şerit taslağı D · bağlam kaybı";
  const step = 1000 / 60;
  const page = await openPage(browser, {
    stepMs: step,
    viewport: { width: 1280, height: 720 },
    scale: 1,
  });
  const problems = [];
  page.on("pageerror", (e) => problems.push(`${label}: sayfa hatası: ${e}`));
  await page.addInitScript(initScript("vu", {}));
  await page.addInitScript(`try { localStorage.setItem("lyraska.serit", "d"); } catch {}`);
  await startPlaying(page, 300, step);
  await page.waitForFunction(
    () => document.querySelector(".strip-gl__canvas")?.dataset.webgl === "on",
  );
  await page.evaluate(() => {
    const gl = document.querySelector(".strip-gl__canvas").getContext("webgl2");
    window.__stripLoseExt = gl.getExtension("WEBGL_lose_context");
    window.__stripLoseExt.loseContext();
  });
  await page.waitForFunction(() => !!document.querySelector(".strip-gl.is-lost"));
  await advance(page, 200, step);
  const lost = await page.evaluate(() => {
    const thumb = document.querySelector(".seekbar__thumb");
    return {
      sections: document.querySelectorAll(".strip-gl__fallback .songmap__section").length,
      thumb: thumb ? getComputedStyle(thumb).opacity : null,
    };
  });
  if (lost.sections === 0) problems.push(`${label}: bağlam düşünce Klasik şerit çizilmedi`);
  if (lost.thumb !== "1")
    problems.push(`${label}: bağlam düşünce konum çizgisi görünmüyor (${lost.thumb})`);
  await page.evaluate(() => window.__stripLoseExt.restoreContext());
  await page.waitForFunction(
    () =>
      document.querySelector(".strip-gl__canvas")?.dataset.webgl === "on" &&
      !document.querySelector(".strip-gl.is-lost"),
  );
  await advance(page, 200, step);
  console.log(
    `${label}: yedek şerit ${lost.sections} bölüm, konum çizgisi ${lost.thumb}; geri geldi`,
  );
  await page.close();
  return problems;
}

const add = (run) => tasks.push(run);
if (EXPECT_FALLBACK) {
  // Yedek çizim yalnızca gece göğünde var (Lyra orada); manzarası tek.
  const sky = SCENES.find((s) => s.id === "sky");
  add(() => checkScene(browser, sky, variants(sky)[0]));
} else {
  for (const scene of SCENES.filter(selected)) {
    for (const variant of variants(scene)) add(() => checkScene(browser, scene, variant));
  }
  if (!ONLY || ONLY.includes("milkdrop")) {
    add(() => checkMilkdropPage(browser));
    add(() => checkMilkdropPage(browser, "golge"));
    add(() => checkMilkdropLoop(browser));
  }
  if (!ONLY || ONLY.includes("serit")) {
    // Bütün görünümler × bütün drop efektleri.
    for (const style of ["d", "e", "f", "g"]) {
      for (const drop of ["isik", "simsek", "supernova"])
        add(() => checkStrip(browser, style, drop));
    }
    add(() => checkStripContextLoss(browser));
  }
  if (!ONLY || ONLY.includes("photo")) {
    add(() => checkPhotoMotion(browser));
    add(() => checkPhotoGlowScale(browser));
    add(() => checkPhotoChooseButton(browser));
    add(() => checkPhotoParticles(browser));
    add(() => checkPhotoLyrics(browser));
    add(() => checkLyricsOverlap(browser));
  }
  if (!ONLY || ONLY.includes("library")) add(() => checkLibraryDrawer(browser));
  if (!ONLY || ONLY.includes("lyrics")) {
    for (const delayMs of [0, 100]) add(() => checkLyricsTiming(browser, { delayMs }));
    // Ağır sahne: kare bütçesine sığan (10 ms) ve sığmayan (22 ms; ana iş parçacığı dolu, yanıtlar
    // geç işlenir), konum gidişin sonunda okunur.
    add(() => checkLyricsTiming(browser, { heavyMs: 10, ipc: "asimetrik" }));
    add(() => checkLyricsTiming(browser, { heavyMs: 22, ipc: "asimetrik" }));
    add(() => checkLyricsTiming(browser, { view: LYRIC_VIEWS.photo }));
  }
  for (const scene of ALL_SCENES.filter(selected)) {
    for (const variant of variants(scene)) add(() => checkSceneOpens(browser, scene, variant));
  }
}
const shard = parseShard(process.env.SCENE_SHARD);
const mine = pickShard(tasks, shard);
if (shard.count > 1) {
  console.log(`Parça ${shard.index}/${shard.count}: ${mine.length} / ${tasks.length} denetim`);
}
let problems = [];
try {
  for (const run of mine) problems = problems.concat(await runWithNetworkRetry(run));
} finally {
  await browser.close();
  await new Promise((resolve) => server.httpServer.close(resolve));
}
if (problems.length > 0) {
  console.error("\nSahne denetimi BAŞARISIZ:\n" + problems.map((p) => `  - ${p}`).join("\n"));
  process.exit(1);
}
console.log(
  EXPECT_FALLBACK
    ? "\nSahne denetimi tamam: WebGL olmadan da gece göğü ve Lyra görünüyor."
    : "\nSahne denetimi tamam: sahneler ekran kartında çiziliyor.",
);
