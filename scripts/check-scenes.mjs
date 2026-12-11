// Sahne denetimi: derlenmiş arayüzü gerçek bir tarayıcıda açar, "Gece göğü" ve
// "Gece otoyolu" sahnelerini sahte müzik verisiyle çalıştırır ve ölçer:
//
// - Ekran kartı çizimi (WebGL2) açıldı mı, gölgelendiriciler derlendi mi?
// - Konsolda hata var mı? (Programın CSP'si de uygulanır: CSP ihlali konsol hatasıdır.)
// - Görüntü gerçekten çiziliyor mu (düz/karanlık değil) ve zamanla değişiyor mu?
// - Gece göğünde sağ üstteki Lyra takımyıldızının yıldızları görünüyor mu?
// - Parlama sınırı (Epilepsi güvenli modunda; varsayılan modda sınır yok, proje sahibinin kararı,
//   24 Ekim 2026): sessizden tam sese geçişte ekrandaki en büyük parlaklık farkı. Gece göğünün
//   her manzarası (göl, korona, karlı vadi) ölçülür; renkleri bölüm temasına göre değişen
//   sahneler her temada (göğün varsayılan dışındaki manzaraları en parlak iki temada). Galerinin
//   iki sahnesi ayrıca en parlak sabit palette ve en yüksek hızda (hazır ayarlar).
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
// Ayrıca parlaklık freni (src/lib/flashGuard.ts) güvenli modda zamana bağlı ölçülür
// (`SCENE_ONLY=flash-guard`): bilerek parlayan bir desen frenden geçirilir, ekrandaki parlamalar
// kare kare sayılır.
//
// MilkDrop sahnesi (`SCENE_ONLY=milkdrop`) programın özgün deneme presetiyle
// (src-tauri/tests/data/milkdrop/lyraska-parlama.*: saniyede dört kez tersine dönen, bilerek parlayan
// bir görsel) gerçek sahnede çalışır: WebGL, hareket ve kare kare parlama ölçümü (görünen tuval,
// Butterchurn'ün görünmeyen tuvali frensiz denetim olarak). Güvenli modda görünen tuval frenli
// (saniyede ≤ 1); varsayılan modda fren devrede değildir: görünen tuval frensizle aynı parlamalı.
// Gölgelendirici denemesi (lyraska-golge.*: HLSL bükme ve birleştirme gölgelendiricisi; birleştirme
// saniyede dört kez beyaza çakar) çekirdeğin GLSL çevirisinin gerçek tarayıcıda derlendiğini
// (`data-shaders="ok"`) ve çakan gölgelendiricide de güvenli modda frenin tuttuğunu gösterir.
// Kırmızı denemesi (lyraska-kirmizi.*: tam ekran doygun kırmızı ↔ aynı parlaklıkta gri, saniyede dört
// kez) güvenli modda kırmızı freni denetler: parlaklık değişmeden kırmızı parlar.
//
// "Kendi resmin" (`SCENE_ONLY=photo`): düz renkli resimlerde sessizden tam sese geçişte
// parlaklık ve kırmızı fark; projenin ürettiği, bilerek parlayan hareketli APNG'de kare kare
// (fren + çubuklar birlikte) parlama ölçümü: güvenli modda sınırlı, varsayılan modda olduğu gibi.
// Parçacıklar: Kıvılcım çizginin üstünde, Kar altında çizilmeli; Kapalı'da ve güvenli modda hiç.
//
// Program sayfaları programın gerçek içerik güvenlik politikasıyla (CSP, tauri.conf.json) açılır:
// `eval`/`new Function` engellidir; Butterchurn'ün yalnızca WebAssembly yolunu kullandığı böylece
// gerçek tarayıcıda denetlenir (engellenen her şey konsola hata yazar, denetim kırmızı olur).

import { readFileSync } from "node:fs";
import { crc32, deflateSync } from "node:zlib";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";
import { build, preview } from "vite";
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
 * `parlama`: bilerek parlar; `dongu`: denkleminde çok büyük bir `loop` (programın sınırıyla kırpılmış);
 * `golge`: HLSL gölgelendiricileri GLSL'e çevrilmiş (`milkdrop/shader.rs`), birleştirmesi bilerek çakar.
 * `kirmizi`: tam ekran doygun kırmızı ↔ aynı parlaklıkta gri (güvenli modda kırmızı fren).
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
  kirmizi: { name: "Lyraska kırmızı denemesi", preset: milkdropFixture("kirmizi") },
};
const EXPECT_FALLBACK = process.env.SCENE_EXPECT === "fallback";
// Sunucu ve sayfa aynı IPv4 adresini kullanır: "localhost" Windows'ta ::1 ve 127.0.0.1 arasında
// seçilebilir, sunucu yalnızca birini dinlerse öbürüne giden istek reddedilir.
const HOST = "127.0.0.1";
const APP_URL = `http://${HOST}:${PORT}`;

/**
 * Tarayıcıda Tauri yerine geçen sahte çekirdek: 128 BPM'lik bir şarkı çalıyor. `level` verilirse bütün bantlar ve
 * VU seviyeleri sabit o düzeyde (parlama sınırı ölçümü için: 0 = sessiz, 1 = tam). `theme`: bölümün renk teması.
 */
const fakeCore = (level = null, theme = 1, safe = false, milk = "parlama", image = null) => `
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
      case "visual_safe_get": return ${safe};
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
    safe = false,
    milk = "parlama",
    image = null,
    particles = null,
    lyrics = null,
  } = {},
) =>
  // İlk açılış uyarısı (FlashWarning) görülmüş sayılır: sahnenin önüne geçmesin.
  `try { localStorage.setItem("lyraska.scene", "${sceneId}");` +
  ` localStorage.setItem("lyraska.flashWarning.seen", "1");` +
  (look ? ` localStorage.setItem("lyraska.skyLook", "${look}");` : "") +
  (particles ? ` localStorage.setItem("lyraska.photoParticles", "${particles}");` : "") +
  (sceneLook
    ? ` localStorage.setItem("lyraska.sceneLooks", ${JSON.stringify(
        JSON.stringify({ version: 1, looks: { [sceneId]: sceneLook } }),
      )});`
    : "") +
  ` } catch {}\n` +
  (lyrics ? `window.__fakeLyrics = ${JSON.stringify(lyrics)};\n` : "") +
  fakeCore(level, theme, safe, milk, image);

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
 * parlama ölçümünü yumuşatmaz.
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
 * dört kat az piksel, yazılımsal çizimde dört kat hızlı. Gölgelendiriciler aynı derlenir;
 * parlama penceresi de aynı oranda küçülür (ekranın aynı payı), ölçümün anlamı değişmez.
 */
const SCALE = 0.5;

/**
 * Sahnelerin sanal zamanı: ekran kareleri gerçek zamanda döner (ekran görüntüleri bekletmez),
 * ama sahnelere verilen zaman damgası sanaldır. Her kare en fazla `STEP_MS` ilerler ve yalnızca
 * denetimin izin verdiği kadar kare ilerler; sonra sahne aynı anda durur. Böylece her sayfa,
 * makinenin hızından bağımsız olarak tam aynı sanal süreyi yaşar. Gerçek zamanla, ekran kartsız
 * makinede iki sayfa farklı sayıda kare çiziyor, perdeler farklı yerde yakalanıyordu: parlama
 * ölçümü müziğin etkisi yerine iki ayrı anı karşılaştırıyordu.
 */
const STEP_MS = 250;
/**
 * Sanal zaman (`stepMs` adımla). Yeni her sanal karenin başında, kare çizilmeden önce,
 * `window.__frameProbe` varsa çağrılır: bir önceki karenin bitmiş görüntüsünü okur (zamana bağlı
 * parlama ölçümü).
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

/**
 * Sayfa açılmadan: iş parçacıklarına giden ve onlardan gelen ileti sayılır (`window.__workerMessages`;
 * "Kendi resmin"de yalnızca resmin ölçümü iş parçacığında). Yalnızca denetimde; program bunu yapmaz.
 */
const COUNT_WORKER_MESSAGES = `
  (() => {
    const count = { sent: 0, received: 0 };
    window.__workerMessages = count;
    const Original = window.Worker;
    if (typeof Original !== "function") return;
    window.Worker = class extends Original {
      constructor(...args) {
        super(...args);
        this.addEventListener("message", () => (count.received += 1));
      }
      postMessage(...args) {
        count.sent += 1;
        return super.postMessage(...args);
      }
    };
  })();
`;

/**
 * "Kendi resmin"in resim ölçümünün bitmesini bekler (çubuk tuvalinde `data-measured="on"`). Ölçüm ayrı
 * iş parçacığında sürerken sahnenin kareleri bekletilir: sanal saat ilerlemiyor, ama sahne her karede
 * aynı görüntüyü yeniden çiziyordu. Ekran kartsız CI'da (Windows, yazılımla çizim) bu çizim işlemciyi
 * doldurup ölçümün iş parçacığını aç bırakıyordu: ölçüm 6–140 sn (ortanca 52), yerelde 2–5 sn
 * (11 Aralık 2026; tek çekirdekte yerelde bekletmeden 12–15 sn, bekleterek 3–4 sn). Ölçümün kendisi
 * değişmez; ölçüm başlamak ve sonucu tuvale yazmak için kareler gerektiğinden aralarda bırakılır.
 * Sayfaya önceden `COUNT_WORKER_MESSAGES` eklenmiş olmalı.
 */
async function waitPhotoMeasured(page) {
  for (;;) {
    // Ölçüm başlasın (iş parçacığına ileti gitti) ya da bitsin.
    const busy = await page.waitForFunction(
      () => {
        const count = window.__workerMessages;
        if (count.sent > count.received) return "busy";
        return document.querySelector(".photo-scene__bars")?.dataset.measured === "on" && "done";
      },
      null,
      { polling: 20 },
    );
    if ((await busy.jsonValue()) === "done") return;
    await holdSceneFrames(page);
    try {
      await page.waitForFunction(
        () => window.__workerMessages.received >= window.__workerMessages.sent,
        null,
        { polling: 50 },
      );
    } finally {
      await page.evaluate(() => window.__releaseSceneFrames());
    }
  }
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
 * İki görüntü arasındaki en büyük ortalama parlaklık farkı, WCAG'nin parlama alanı
 * büyüklüğündeki (1024×768 ekranda 341×256 piksel; görüntünün ölçeğiyle) en kötü pencerede.
 */
async function worstWindowDifference([before, after, scale, mode = "luminance"]) {
  const load = async (data) => {
    const img = new Image();
    img.src = "data:image/png;base64," + data;
    await img.decode();
    const c = document.createElement("canvas");
    c.width = img.width;
    c.height = img.height;
    const g = c.getContext("2d");
    g.drawImage(img, 0, 0);
    return g.getImageData(0, 0, c.width, c.height);
  };
  const a = await load(before);
  const b = await load(after);
  const lin = (v) => {
    v /= 255;
    return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
  };
  // Kırmızı ölçü istenirse (WCAG kırmızı parlaması): kapılı (doygun kırmızıda 320·(R−G−B))
  // ya da sürekli (320·max(0, R−G−B)) tanım; ikisinin pencere farkının büyüğü.
  const red = (d, i, gated) => {
    const r = lin(d[i]);
    const g = lin(d[i + 1]);
    const b = lin(d[i + 2]);
    if (!gated) return 320 * Math.max(0, r - g - b);
    const sum = r + g + b;
    return sum > 0 && r >= 0.8 * sum ? 320 * (r - g - b) : 0;
  };
  const lum =
    mode === "luminance"
      ? (d, i) => 0.2126 * lin(d[i]) + 0.7152 * lin(d[i + 1]) + 0.0722 * lin(d[i + 2])
      : (d, i) => red(d, i, mode === "red-gated");
  const W = a.width;
  const H = a.height;
  const sum = new Float64Array((W + 1) * (H + 1));
  for (let y = 0; y < H; y++) {
    for (let x = 0; x < W; x++) {
      const i = (y * W + x) * 4;
      sum[(y + 1) * (W + 1) + x + 1] =
        lum(b.data, i) -
        lum(a.data, i) +
        sum[y * (W + 1) + x + 1] +
        sum[(y + 1) * (W + 1) + x] -
        sum[y * (W + 1) + x];
    }
  }
  const bw = Math.min(Math.round(341 * scale), W);
  const bh = Math.min(Math.round(256 * scale), H);
  let worst = 0;
  for (let y = 0; y + bh <= H; y += 4) {
    for (let x = 0; x + bw <= W; x += 4) {
      const s =
        sum[(y + bh) * (W + 1) + x + bw] -
        sum[y * (W + 1) + x + bw] -
        sum[(y + bh) * (W + 1) + x] +
        sum[y * (W + 1) + x];
      worst = Math.max(worst, Math.abs(s) / (bw * bh));
    }
  }
  return worst;
}

/** WCAG 2.3.1: bağıl parlaklıkta %10'dan küçük değişim parlama sayılmaz. */
const FLASH_DELTA = 0.1;

/**
 * Parlama sınırı (Epilepsi güvenli modunda): sahne müziğin en sessiz hâlinden en yüksek hâline
 * geçerken bile ekrandaki parlaklık farkı parlama eşiğinin altındaysa, hangi ritimde olursa olsun
 * parlama üretemez. (Gece göğü ve otoyolda güvenli modda ayrıca değişim hızı da sınırlıdır.)
 */
async function checkFlashBound(browser, scene, variant, theme) {
  const name = theme === null ? variant.label : `${variant.label} (tema ${theme})`;
  const shots = [];
  const errors = [];
  // Resmin ölçümünün süresi (sn, sayfa başına): CI'da (Windows, yazılım çizici) 6–140 sn sürüp 180 sn'lik
  // beklemeyi aşabiliyordu (14 Kasım 2026, #340; nedeni `waitPhotoMeasured`). Günlükte görünsün.
  const measureSecs = [];
  const measureJobs = [];
  for (const level of [0, 1]) {
    const page = await openPage(browser);
    watchErrors(page, (e) => errors.push(e));
    if (variant.image) await page.addInitScript(COUNT_WORKER_MESSAGES);
    await page.addInitScript(
      initScript(scene.id, {
        look: variant.look,
        sceneLook: variant.sceneLook,
        level,
        theme: theme ?? 1,
        image: variant.image,
        // Parlama sınırı yalnızca Epilepsi güvenli modunda (proje sahibinin kararı, 24 Ekim 2026):
        // bütün sahnelerde sınır o modda ölçülür.
        safe: true,
      }),
    );
    // Hız sınırlı değerler yerine otursun: enerjiler güvenli modda ~1,7 sn'de, renk teması 2 sn'de.
    await startPlaying(page, 2500);
    if (variant.image) {
      // Resim yüklenince ölçülür (o ana dek çubuklar bilinmeyen zemine göre kısa): ölçülmüş
      // resimle çizilmiş kare karşılaştırılır.
      await page.waitForFunction(() => {
        const img = document.querySelector(".photo-scene__image");
        return !!img && img.complete && img.naturalWidth > 0;
      });
      // Ölçüm ayrı iş parçacığında (gerçek zamanda) biter.
      const measureStart = Date.now();
      await waitPhotoMeasured(page);
      measureSecs.push((Date.now() - measureStart) / 1000);
      // Resim kaç kez ölçüldü (iş parçacığı sırayla ölçer; yinelenen ölçüm süreyi katlar).
      measureJobs.push(await page.evaluate(() => window.__workerMessages.sent));
      await advance(page, 1000);
    }
    await hideChrome(page);
    const stage = page.locator(".stage");
    const problem = await renderProblem(page, stage, errors);
    if (problem) {
      await page.close();
      return [`${name}: ${problem}`];
    }
    shots.push(await capture(page, stage));
    await page.close();
  }
  const { budget, redBudget } = scene.limits ? await scene.limits() : scene;
  const page = await browser.newPage();
  const worst = await page.evaluate(worstWindowDifference, [...shots, SCALE]);
  // Kırmızı parlama payı olan sahnede (ör. "Kendi resmin": güvenli modda 8, eşik 20) kırmızı ölçü de.
  const redWorst = redBudget
    ? Math.max(
        await page.evaluate(worstWindowDifference, [...shots, SCALE, "red-gated"]),
        await page.evaluate(worstWindowDifference, [...shots, SCALE, "red-continuous"]),
      )
    : null;
  await page.close();
  console.log(
    `${name}: sessiz → tam ses en büyük parlaklık farkı ${worst.toFixed(4)}` +
      (redWorst === null ? "" : ` · kırmızı ${redWorst.toFixed(2)}`) +
      (budget === undefined ? "" : ` (pay ${budget} / ${redBudget})`) +
      (measureSecs.length
        ? ` · resmin ölçümü ${measureSecs.map((t) => t.toFixed(1)).join(" / ")} sn` +
          ` (${measureJobs.join(" / ")} ölçüm)`
        : ""),
  );
  // Sahnenin kendi payı varsa (ör. "Kendi resmin": güvenli modda 0,04) o da aşılmamalı.
  const limit = budget ?? FLASH_DELTA;
  // Sahne çizilse de sayfa ya da konsol hatası denetimi kırmızıya çevirir.
  const problems = errors.map((e) => `${name}: ${e}`);
  if (!(worst < limit)) {
    problems.push(`${name}: parlaklık farkı ${worst.toFixed(3)} ≥ ${limit} (parlama riski)`);
  }
  if (redWorst !== null && !(redWorst < redBudget)) {
    problems.push(
      `${name}: kırmızı fark ${redWorst.toFixed(2)} ≥ ${redBudget} (kırmızı parlama riski)`,
    );
  }
  return problems;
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
    themed: true,
  },
  { id: "highway", name: "Gece otoyolu", extra: () => null, themed: true },
  // Ön camdan aynı yol; torpidonun ışığı ve teyp de temada.
  { id: "drive", name: "Gece sürüşü", extra: () => null, themed: true },
  // Galerinin gölgelendirici sahneleri (src/lib/shaderScene.ts). Renkleri gece göğünün temaları;
  // parlama sınırı en parlak iki temada ölçülür (denetim süresi). Renk alanı geniş iki sahne
  // ayrıca en parlak sabit palette ve en yüksek hızda (hazır ayarlar, src/lib/sceneLook.ts).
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
    themed: true,
    brightOnly: true,
    palette,
  })),
  // Kullanıcının .milk görselleri (burada programın özgün deneme preseti). Parlaklığı müzikten
  // değil presetten gelir: sessiz/tam ses sınırı yerine zamana bağlı ölçülür
  // (`checkMilkdropFlashes`). Burada varsayılan modda açılır: fren sınırlamaz, görüntü ilk karede
  // belirir (güvenli modda fren siyahtan yavaşça açardı). Isınma görselin açılması için. Görsel
  // açılmış ve fren kurulmuş olmalı.
  {
    id: "milkdrop",
    name: "MilkDrop",
    extra: () => null,
    warmup: 6000,
    timeBased: true,
    // Gölgelendiricisiz deneme ve çevrilen HLSL gölgelendiricili deneme (WebGL, hareket).
    milks: [null, "golge"],
    requires: (state) =>
      !state.preset
        ? "MilkDrop görseli açılmadı"
        : !state.guard
          ? "parlaklık freni kurulmadı"
          : null,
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
 * Bölüm renk temaları (`SKY_THEMES`, src/lib/sky.ts). Temaya göre renklenen sahnelerin parlama
 * sınırı her temada ölçülür: renklerin parlaklığı temadan temaya %25'e kadar değişiyor.
 */
const THEMES = [0, 1, 2, 3];

/**
 * Perde rengi (`--sky-theme-N-low`) en parlak olan temalar, src/styles/global.css'ten. Varsayılan
 * manzara her temada, diğerleri yalnızca bunlarda ölçülür (denetim süresi).
 */
function brightestThemes(count) {
  const css = readFileSync(new URL("../src/styles/global.css", import.meta.url), "utf8");
  const luminance = (theme) => {
    const hex = css.match(new RegExp(`--sky-theme-${theme}-low:\\s*#([0-9a-f]{6})`, "i"))?.[1];
    if (!hex) throw new Error(`--sky-theme-${theme}-low okunamadı`);
    return hexLuminance(hex);
  };
  return [...THEMES].sort((a, b) => luminance(b) - luminance(a)).slice(0, count);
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
      fixedPalette: true,
    },
  ];
}

/** Parlama sınırı ölçülen sahneler (hepsi). */
const ALL_SCENES = [
  // Halesi bölüm temasının renginde (`--aurora`).
  { id: "spectrum", name: "Nokta matris spektrum", themed: true },
  { id: "vu", name: "VU ibreleri", themed: true },
  // Kullanıcının resmi ve ortada ışık çizgisi (2D tuval): çubukların boyu parlama sınırından
  // hesaplanır (src/lib/photoScene.ts). Resim yokken koyu zeminde vurgu yeşili çizgi; resimle
  // de: orta gride beyaz çizgi (denetimde en büyük fark buradaydı, 0,063) ve çok koyu kırmızıda
  // kırmızı çizgi (sınırın en çok ışık bıraktığı zemin). Sınır gerçek tarayıcının çizimini de
  // (ölçekleme, bulanıklık, plus-lighter) karşılamalı.
  {
    id: "photo",
    name: "Kendi resmin",
    // Çubukların her karede pencereye ekleyebileceği ışık ve kırmızı değişim (artış + azalış;
    // eşik 20), güvenli moddaki paylar (sınır yalnızca o modda): src/lib/photoScene.ts'ten
    // (`flashBudget(true)` = 0,04, `RED_BUDGET / 2` = 8). Denetim çok koyu kırmızıda eski sınırla
    // 21,1 ölçmüştü.
    limits: photoSafeLimits,
    images: [
      null,
      { name: "orta gri resim", rgb: [90, 90, 90] },
      { name: "koyu kırmızı resim", rgb: [40, 0, 0] },
      { name: "kırmızı resim (110, 10, 20)", rgb: [110, 10, 20] },
    ],
  },
  ...SCENES.filter((s) => !s.timeBased),
];

/**
 * "Kendi resmin"in Epilepsi güvenli modundaki payları, programın kendi hesabından
 * (src/lib/photoScene.ts ayrı derlenir, `dist/`e dokunmaz): `{ budget, redBudget }`.
 */
let photoLimits = null;
async function photoSafeLimits() {
  if (photoLimits) return photoLimits;
  const result = await build({
    logLevel: "warn",
    build: {
      write: false,
      emptyOutDir: false,
      copyPublicDir: false,
      minify: false,
      lib: {
        entry: fileURLToPath(new URL("../src/lib/photoScene.ts", import.meta.url)),
        formats: ["es"],
        fileName: () => "photo-scene.js",
      },
    },
  });
  const outputs = Array.isArray(result) ? result : [result];
  const chunk = outputs.flatMap((o) => o.output ?? []).find((c) => c.type === "chunk");
  if (!chunk) throw new Error("photoScene.ts derlenemedi");
  const photo = await import(
    `data:text/javascript;base64,${Buffer.from(chunk.code).toString("base64")}`
  );
  const budgets = photo.flashBudgets(true, 0.5);
  photoLimits = {
    budget: photo.flashBudget(true),
    redBudget: budgets.redIncrease + budgets.redDecrease,
  };
  return photoLimits;
}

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
    guard: c.dataset.guard ?? null,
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
 * Parlaklık freninin denetim paketi: `src/lib/flashGuardCheck.ts` (parlayan desen ve ölçüm)
 * ayrı derlenir, programın paketine (`dist/`) girmez. Sayfada `LyraskaFlashGuardCheck` olarak
 * açılır.
 */
async function flashGuardBundle() {
  const result = await build({
    logLevel: "warn",
    build: {
      write: false,
      emptyOutDir: false,
      copyPublicDir: false,
      minify: false,
      lib: {
        entry: fileURLToPath(new URL("../src/lib/flashGuardCheck.ts", import.meta.url)),
        formats: ["iife"],
        name: "LyraskaFlashGuardCheck",
        fileName: () => "flash-guard-check.js",
      },
    },
  });
  const outputs = Array.isArray(result) ? result : [result];
  const chunk = outputs.flatMap((o) => o.output ?? []).find((c) => c.type === "chunk");
  if (!chunk) throw new Error("parlaklık freni denetim paketi derlenemedi");
  return chunk.code;
}

/**
 * Zamana bağlı parlama ölçümü: bilerek parlayan desen (saniyede 10 ve 1 kez siyah ↔ beyaz, tam
 * ekran ve tek bölge) frenden geçirilir; her karede ekran okunur, en kötü WCAG penceresinin
 * parlaklık dizisi `countFlashes` ile sayılır. Frenli her durum (güvenli mod) saniyede ≤ 1
 * parlamalı; frensiz denetim parlamayı görmeli (ölçümün çalıştığının kanıtı). İnce desen (1
 * piksellik şerit ve dama, blok ortalaması sabit) piksel başına `countChanges` ile sayılır: en
 * kötü blokta saniyede ≤ 1,05 tersine dönme (güvenli mod); frensiz denetim görmeli.
 */
async function checkFlashGuard(browser, code) {
  const page = await browser.newPage({ viewport: { width: 400, height: 300 } });
  page.setDefaultTimeout(SLOW);
  const problems = [];
  page.on("pageerror", (e) => problems.push(`parlaklık freni: sayfa hatası: ${e}`));
  page.on("console", (m) => {
    if (m.type() === "error") problems.push(`parlaklık freni: konsol: ${consoleText(m)}`);
  });
  await page.setContent("<!doctype html><html><body></body></html>");
  await page.addScriptTag({ content: code });
  const started = Date.now();
  const results = await page.evaluate(() => window.LyraskaFlashGuardCheck.runFlashGuardCheck());
  const cases = await page.evaluate(() => window.LyraskaFlashGuardCheck.FLASH_CHECK_CASES);
  await page.close();
  for (const r of results) {
    const c = cases.find((x) => x.id === r.id);
    const name = `Parlaklık freni · ${r.label}`;
    if (r.error) {
      problems.push(`${name}: ${r.error}`);
      continue;
    }
    console.log(
      `${name}: saniyede ${r.flashesPerSecond.toFixed(2)} parlama · ` +
        `${r.reversalsPerSecond.toFixed(2)} desen dönüşü · karede en büyük değişim ` +
        `${r.maxStep.toFixed(4)} · ${r.storage ? `saklama ${r.storage} · ` : ""}` +
        `kare ${r.frameMs.toFixed(1)} ms`,
    );
    if (c.maxPerSecond !== undefined && r.flashesPerSecond > c.maxPerSecond) {
      problems.push(
        `${name}: saniyede ${r.flashesPerSecond.toFixed(2)} parlama > ${c.maxPerSecond}`,
      );
    }
    if (c.minPerSecond !== undefined && r.flashesPerSecond < c.minPerSecond) {
      problems.push(
        `${name}: frensiz desen parlama olarak ölçülmedi (${r.flashesPerSecond.toFixed(2)} < ` +
          `${c.minPerSecond}): ölçüm çalışmıyor`,
      );
    }
    if (c.maxReversals !== undefined && r.reversalsPerSecond > c.maxReversals) {
      problems.push(
        `${name}: saniyede ${r.reversalsPerSecond.toFixed(2)} desen dönüşü > ${c.maxReversals}`,
      );
    }
    if (c.minReversals !== undefined && r.reversalsPerSecond < c.minReversals) {
      problems.push(
        `${name}: frensiz desen dönüşü ölçülmedi (${r.reversalsPerSecond.toFixed(2)} < ` +
          `${c.minReversals}): ölçüm çalışmıyor`,
      );
    }
  }
  console.log(`Parlaklık freni denetimi ${((Date.now() - started) / 1000).toFixed(1)} sn sürdü.`);
  return problems;
}

/**
 * Sayfa açılmadan: WebGL2 bağlamları `preserveDrawingBuffer` ile açılır (görüntü kare bittikten
 * sonra da okunabilsin) ve OffscreenCanvas'ta açılan (Butterchurn'ün görünmeyen tuvali) bağlam
 * `window.__offscreenGl` olarak saklanır. Yalnızca denetimde; program bunu yapmaz.
 */
const PRESERVE_DRAWING_BUFFER = `
  (() => {
    const patch = (proto, record) => {
      const original = proto.getContext;
      proto.getContext = function (type, attributes) {
        if (type !== "webgl2") return original.call(this, type, attributes);
        const gl = original.call(this, type, { ...(attributes ?? {}), preserveDrawingBuffer: true });
        if (record && gl) window.__offscreenGl = gl;
        return gl;
      };
    };
    patch(HTMLCanvasElement.prototype, false);
    if (window.OffscreenCanvas) patch(OffscreenCanvas.prototype, true);
  })();
`;

/** MilkDrop'un kare kare ölçümü: süre (sn) ve pencere (küçük: yazılımsal çizimde de hızlı). */
const MILKDROP_SECONDS = { normal: 4, safe: 3 };
const MILKDROP_VIEWPORT = { width: 384, height: 216 };

/**
 * Gerçek MilkDrop sahnesinde zamana bağlı parlama ölçümü (60 kare/sn sanal zaman): her karede
 * görünen tuval ve Butterchurn'ün görünmeyen tuvali (frensiz) okunur, en kötü WCAG penceresinin
 * parlamaları sayılır. Güvenli modda görünen tuval frenli, saniyede ≤ 1 olmalı. Varsayılan modda
 * fren devrede değildir (proje sahibinin kararı, 24 Ekim 2026): görünen tuval frensizle aynı
 * parlamalı (deneme preseti saniyede ≥ 2). Frensiz denetim deneme presetinin gerçekten parladığını
 * göstermeli (ölçümün çalıştığının kanıtı).
 * Ayrıca sayfanın CSP'sinin `eval`'i gerçekten engellediği denetlenir: Butterchurn bu koşulda
 * çalışıyorsa JavaScript (`new Function`) yolunu kullanmıyordur.
 */
async function checkMilkdropFlashes(browser, bundle, safe, milk = "parlama") {
  const label =
    `MilkDrop · zamana bağlı parlama${safe ? " (güvenli mod)" : ""}` +
    (milk === "parlama" ? "" : ` · ${MILKDROP_PRESETS[milk].name}`);
  const seconds = safe ? MILKDROP_SECONDS.safe : MILKDROP_SECONDS.normal;
  const step = 1000 / 60;
  const page = await openPage(browser, { stepMs: step, viewport: MILKDROP_VIEWPORT, scale: 1 });
  const problems = [];
  // CSP denetiminin bilerek engellettiği dizgi `setTimeout`'unun konsol hatası beklenir.
  let expectEvalRefusal = false;
  page.on("console", (m) => {
    if (m.type() !== "error") return;
    if (expectEvalRefusal && /unsafe-eval/.test(m.text())) return;
    problems.push(`${label}: konsol: ${consoleText(m)}`);
  });
  page.on("pageerror", (e) => problems.push(`${label}: sayfa hatası: ${e}`));
  await page.addInitScript(PRESERVE_DRAWING_BUFFER);
  // Başlangıç betikleri bir işlevin içinde çalışır: paketin `var`'ı pencereye ayrıca konur.
  await page.addInitScript(`${bundle}\n;window.LyraskaFlashGuardCheck = LyraskaFlashGuardCheck;`);
  await page.addInitScript(initScript("milkdrop", { safe, milk }));
  const started = Date.now();
  // Görsel açılsın (güvenli modda fren siyahtan biraz açılsın).
  await startPlaying(page, 2000, step);
  const canvas = page.locator(".milkdrop-scene__canvas");
  const problem = await renderProblem(page, canvas, problems);
  if (problem) {
    await page.close();
    return [`${label}: ${problem}`];
  }
  const state = await canvas.evaluate((c) => ({
    webgl: c.dataset.webgl ?? null,
    preset: c.dataset.preset ?? null,
    guard: c.dataset.guard ?? null,
    shaders: c.dataset.shaders ?? null,
    error: c.dataset.webglError ?? null,
  }));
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
  if (state.webgl !== "on" || !state.preset || !state.guard) {
    problems.push(
      `${label}: sahne çizilmiyor (WebGL ${state.webgl}, görsel ${state.preset ?? "yok"}, fren ` +
        `${state.guard ?? "yok"}${state.error ? `, ${state.error}` : ""})`,
    );
    await page.close();
    return problems;
  }
  await page.evaluate(() => {
    const visible = document.querySelector(".milkdrop-scene__canvas").getContext("webgl2");
    const internal = window.__offscreenGl ?? null;
    const frames = { guarded: [], raw: [], guardedRed: [], rawRed: [] };
    window.__flashFrames = frames;
    window.__frameProbe = () => {
      const check = window.LyraskaFlashGuardCheck;
      frames.guarded.push(check.screenWindows(visible));
      frames.guardedRed.push(check.screenRedWindows(visible));
      if (internal) {
        frames.raw.push(check.screenWindows(internal));
        frames.rawRed.push(check.screenRedWindows(internal));
      }
    };
  });
  await advance(page, seconds * 1000, step);
  const result = await page.evaluate((s) => {
    window.__frameProbe = null;
    const { guarded, raw, guardedRed, rawRed } = window.__flashFrames;
    const check = window.LyraskaFlashGuardCheck;
    // Kırmızı parlama: kapılı ve sürekli tanımın kötüsü (ikisi de WCAG'nin kırmızı ölçüsü).
    const redRate = (list) =>
      Math.max(
        check.flashRate(
          list.map((f) => f.gated),
          s,
        ).flashesPerSecond,
        check.flashRate(
          list.map((f) => f.continuous),
          s,
        ).flashesPerSecond,
      );
    return {
      error: window.__probeError ?? null,
      frames: guarded.length,
      guarded: check.flashRate(guarded, s),
      raw: raw.length === guarded.length ? check.flashRate(raw, s) : null,
      guardedRed: redRate(guardedRed),
      rawRed: rawRed.length === guarded.length ? redRate(rawRed) : null,
    };
  }, seconds);
  await page.close();
  const limit = safe ? 1 : Infinity;
  console.log(
    `${label}: ${safe ? "frenli" : "görünen (frensiz geçer)"} saniyede ` +
      `${result.guarded.flashesPerSecond.toFixed(2)} parlama (karede en ` +
      `büyük değişim ${result.guarded.maxStep.toFixed(4)}) · frensiz ` +
      `${result.raw ? result.raw.flashesPerSecond.toFixed(2) : "-"} · kırmızı ` +
      `${result.guardedRed.toFixed(2)} (frensiz ${result.rawRed === null ? "-" : result.rawRed.toFixed(2)}) · ` +
      `${result.frames} kare · ` +
      `fren ${state.guard} · gölgelendirici ${state.shaders ?? "-"} · eval engelli · ` +
      `${((Date.now() - started) / 1000).toFixed(1)} sn`,
  );
  if (result.error) problems.push(`${label}: ölçüm hatası: ${result.error}`);
  if (result.frames < seconds * 60 * 0.9) {
    problems.push(`${label}: yalnızca ${result.frames} kare ölçüldü`);
  }
  if (result.guarded.flashesPerSecond > limit) {
    problems.push(
      `${label}: saniyede ${result.guarded.flashesPerSecond.toFixed(2)} parlama > ${limit}`,
    );
  }
  // Güvenli modda kırmızı da frenlenir (sahibinin onayı, 6 Kasım 2026; ITU-R BT.1702-3).
  if (result.guardedRed > limit) {
    problems.push(`${label}: saniyede ${result.guardedRed.toFixed(2)} kırmızı parlama > ${limit}`);
  }
  // Kırmızı denemesi gerçekten kırmızı parlamalı (ölçümün çalıştığının kanıtı).
  if (milk === "kirmizi" && (result.rawRed === null || result.rawRed < 2)) {
    problems.push(
      `${label}: frensiz kırmızı deneme kırmızı parlama olarak ölçülmedi ` +
        `(${result.rawRed === null ? "-" : result.rawRed.toFixed(2)}): ölçüm çalışmıyor`,
    );
  }
  // Varsayılan modda fren devrede değil: görünen tuval de deneme presetinin parlamasını taşır.
  if (!safe && result.raw) {
    const shown = result.guarded.flashesPerSecond;
    if (shown < 2 || shown < 0.75 * result.raw.flashesPerSecond) {
      problems.push(
        `${label}: güvenli mod kapalıyken MilkDrop frenlenmiş (görünen ${shown.toFixed(2)}, ` +
          `frensiz ${result.raw.flashesPerSecond.toFixed(2)})`,
      );
    }
  }
  // Kırmızı denemesinin parlaklığı bilerek sabit (kırmızı ↔ aynı parlaklıkta gri): onun kanıtı yukarıda
  // kırmızı parlamadır. Öbür denemeler parlaklıkta parlamalı.
  if (milk !== "kirmizi" && (!result.raw || result.raw.flashesPerSecond < 2)) {
    problems.push(
      `${label}: frensiz deneme preseti parlama olarak ölçülmedi ` +
        `(${result.raw ? result.raw.flashesPerSecond.toFixed(2) : "okunamadı"}): ölçüm çalışmıyor`,
    );
  }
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
 * Bilerek parlayan hareketli deneme resmi (64×36, 10 Hz): sol yarı siyah ↔ beyaz, sağ üst doymuş
 * kırmızı ↔ aynı parlaklıkta gri, alt şerit koyu ↔ parlak kırmızı; üstte bir ışık bloğu kayar
 * (olağan hareket). Saniyede 5 parlama: frensiz hem parlaklıkta hem kırmızıda eşiğin çok üstünde.
 */
const FLASHING_SIZE = [64, 36];
const FLASHING_DELAY_MS = 100;
function flashingAnimation() {
  const [w, h] = FLASHING_SIZE;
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
    return { rgba, delayMs: FLASHING_DELAY_MS };
  });
  return { frames, url: `data:image/png;base64,${apng(w, h, frames).toString("base64")}` };
}

/** Pencere ortalama dizisindeki parlama sayısı (`src/lib/flash.ts` `countFlashes`, eşik `delta`). */
function countFlashes(series, delta) {
  let min = series[0];
  let max = series[0];
  let direction = 0;
  let changes = 0;
  for (const v of series) {
    if (direction <= 0) min = Math.min(min, v);
    if (direction >= 0) max = Math.max(max, v);
    if (direction >= 0 && max - v >= delta) {
      direction = -1;
      changes++;
      min = v;
    } else if (direction <= 0 && v - min >= delta) {
      direction = 1;
      changes++;
      max = v;
    }
  }
  return Math.floor(changes / 2);
}

/** Karelerin pencere ortalamalarından (her kare bir dizi) en çok parlayan pencerenin parlaması. */
function worstWindowFlashCount(frames, delta) {
  let worst = 0;
  for (let w = 0; w < (frames[0]?.length ?? 0); w++) {
    worst = Math.max(
      worst,
      countFlashes(
        frames.map((f) => f[w]),
        delta,
      ),
    );
  }
  return worst;
}

/**
 * Sayfada her karede: hareketli arka planın tuvali (fren, WebGL) ile çubukların tuvali okunur ve
 * tarayıcının `plus-lighter`'ı gibi toplanır; WCAG penceresi büyüklüğünde (8 piksel adımla)
 * parlaklık ve kırmızı değer (kapılı ve sürekli) ortalamaları saklanır.
 */
const PHOTO_PROBE = `
  (() => {
    const lin = new Float64Array(256).map((_, i) => {
      const v = i / 255;
      return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
    });
    const out = { luminance: [], gated: [], continuous: [] };
    window.__photoFrames = out;
    window.__frameProbe = () => {
      const motion = document.querySelector(".photo-scene__motion");
      const bars = document.querySelector(".photo-scene__bars");
      if (!motion || !bars) return;
      const gl = motion.getContext("webgl2");
      const W = motion.width;
      const H = motion.height;
      const bg = new Uint8Array(W * H * 4);
      gl.readPixels(0, 0, W, H, gl.RGBA, gl.UNSIGNED_BYTE, bg);
      const fg = bars.width === W && bars.height === H
        ? bars.getContext("2d").getImageData(0, 0, W, H).data
        : null;
      if (!fg) throw new Error("tuvallerin boyu farklı");
      const planes = [new Float64Array(W * H), new Float64Array(W * H), new Float64Array(W * H)];
      for (let y = 0; y < H; y++) {
        for (let x = 0; x < W; x++) {
          const i = ((H - 1 - y) * W + x) * 4; // WebGL satır 0 altta
          const j = (y * W + x) * 4;
          const c = [0, 1, 2].map((k) => Math.min(255, bg[i + k] + fg[j + k]));
          const r = lin[c[0]];
          const g = lin[c[1]];
          const b = lin[c[2]];
          const p = y * W + x;
          planes[0][p] = 0.2126 * r + 0.7152 * g + 0.0722 * b;
          const sum = r + g + b;
          planes[1][p] = sum > 0 && r >= 0.8 * sum ? 320 * (r - g - b) : 0;
          planes[2][p] = 320 * Math.max(0, r - g - b);
        }
      }
      const ww = Math.round((341 * W) / 1024);
      const wh = Math.min(H, Math.round((256 * W) / 1024));
      ["luminance", "gated", "continuous"].forEach((name, n) => {
        const plane = planes[n];
        const sums = new Float64Array((W + 1) * (H + 1));
        for (let y = 0; y < H; y++) {
          let rowSum = 0;
          for (let x = 0; x < W; x++) {
            rowSum += plane[y * W + x];
            sums[(y + 1) * (W + 1) + x + 1] = sums[y * (W + 1) + x + 1] + rowSum;
          }
        }
        const means = [];
        for (let y = 0; y + wh <= H; y += 8) {
          for (let x = 0; x + ww <= W; x += 8) {
            const s = sums[(y + wh) * (W + 1) + x + ww] - sums[y * (W + 1) + x + ww] -
              sums[(y + wh) * (W + 1) + x] + sums[y * (W + 1) + x];
            means.push(s / (ww * wh));
          }
        }
        out[name].push(means);
      });
    };
  })();
`;

/** Hareketli arka planın kare kare ölçümü: süre (sn) ve pencere. */
const PHOTO_MOTION_SECONDS = { normal: 4, safe: 3 };
const PHOTO_MOTION_VIEWPORT = { width: 384, height: 216 };

/**
 * "Kendi resmin" sahnesinde hareketli arka plan (projenin ürettiği, bilerek parlayan APNG):
 * kareler çözülmeli, fren (kırmızı kanalıyla) kurulmalı, çubuklar karelerin zarfıyla ölçülmeli;
 * görüntü hareket etmeli. Güvenli modda birleşik görüntüde (fren + çubuklar) en kötü pencere
 * saniyede ≤ 1 parlamalı, parlaklıkta da kırmızıda da; varsayılan modda resim olduğu gibi geçer.
 * Frensiz denetim (resmin kendi kareleri) parlamayı görmeli.
 */
async function checkPhotoMotion(browser, safe) {
  const label = `Kendi resmin · hareketli arka plan${safe ? " (güvenli mod)" : ""}`;
  const seconds = safe ? PHOTO_MOTION_SECONDS.safe : PHOTO_MOTION_SECONDS.normal;
  const step = 1000 / 60;
  const { frames, url } = flashingAnimation();
  const page = await openPage(browser, { stepMs: step, viewport: PHOTO_MOTION_VIEWPORT, scale: 1 });
  const problems = [];
  page.on("console", (m) => {
    if (m.type() === "error") problems.push(`${label}: konsol: ${consoleText(m)}`);
  });
  page.on("pageerror", (e) => problems.push(`${label}: sayfa hatası: ${e}`));
  await page.addInitScript(PRESERVE_DRAWING_BUFFER);
  await page.addInitScript(initScript("photo", { safe, image: url }));
  const started = Date.now();
  await startPlaying(page, 1000, step);
  await page.waitForFunction(() => {
    const motion = document.querySelector(".photo-scene__motion");
    const bars = document.querySelector(".photo-scene__bars");
    return (
      (motion?.dataset.webgl === "off" || !!motion?.dataset.guard) &&
      bars?.dataset.measured === "on"
    );
  });
  const state = await page.evaluate(() => {
    const motion = document.querySelector(".photo-scene__motion");
    return {
      webgl: motion?.dataset.webgl ?? null,
      guard: motion?.dataset.guard ?? null,
      frames: motion?.dataset.frames ?? null,
    };
  });
  if (state.webgl !== "on" || !state.guard || state.frames !== String(frames.length)) {
    await page.close();
    return [
      `${label}: hareketli resim frenle çizilmiyor (WebGL ${state.webgl}, fren ${state.guard}, ` +
        `kare ${state.frames ?? "yok"})`,
    ];
  }
  await page.evaluate(PHOTO_PROBE);
  await advance(page, seconds * 1000, step);
  const result = await page.evaluate(() => {
    window.__frameProbe = null;
    return { ...window.__photoFrames, error: window.__probeError ?? null };
  });
  await page.close();
  if (result.error) problems.push(`${label}: ölçüm hatası: ${result.error}`);
  const count = result.luminance.length;
  const perSecond = (frames, delta) => worstWindowFlashCount(frames, delta) / seconds;
  const lum = perSecond(result.luminance, FLASH_DELTA);
  // Kırmızı eşik 20: değerler 200'e bölünüp 0,1 ile sayılır.
  const scaled = (planes) => planes.map((f) => f.map((v) => v / 200));
  const red = Math.max(
    perSecond(scaled(result.gated), FLASH_DELTA),
    perSecond(scaled(result.continuous), FLASH_DELTA),
  );
  // Hareket: en çok değişen pencerenin parlaklık aralığı.
  let motion = 0;
  for (let w = 0; w < (result.luminance[0]?.length ?? 0); w++) {
    const series = result.luminance.map((f) => f[w]);
    motion = Math.max(motion, Math.max(...series) - Math.min(...series));
  }
  // Frensiz denetim: resmin kendi kareleri tam ekran (kapak gibi kırpılmış: aynı en-boy oranı),
  // 60 kare/sn'de, aynı pencerelerle.
  const [fw, fh] = FLASHING_SIZE;
  const { width: W, height: H } = PHOTO_MOTION_VIEWPORT;
  const lin = (v) => (v / 255 <= 0.04045 ? v / 255 / 12.92 : ((v / 255 + 0.055) / 1.055) ** 2.4);
  const raw = { luminance: [], continuous: [] };
  for (let i = 0; i < count; i++) {
    const frame = frames[Math.floor((i * step) / FLASHING_DELAY_MS) % frames.length].rgba;
    const ww = Math.round((341 * W) / 1024);
    const wh = Math.min(H, Math.round((256 * W) / 1024));
    const at = (x, y) => (Math.floor((y * fh) / H) * fw + Math.floor((x * fw) / W)) * 4;
    const lumMeans = [];
    const redMeans = [];
    for (let y = 0; y + wh <= H; y += 24) {
      for (let x = 0; x + ww <= W; x += 24) {
        let l = 0;
        let r = 0;
        for (let yy = y; yy < y + wh; yy += 4) {
          for (let xx = x; xx < x + ww; xx += 4) {
            const p = at(xx, yy);
            const [cr, cg, cb] = [lin(frame[p]), lin(frame[p + 1]), lin(frame[p + 2])];
            l += 0.2126 * cr + 0.7152 * cg + 0.0722 * cb;
            r += 320 * Math.max(0, cr - cg - cb);
          }
        }
        const n = Math.ceil(wh / 4) * Math.ceil(ww / 4);
        lumMeans.push(l / n);
        redMeans.push(r / n / 200);
      }
    }
    raw.luminance.push(lumMeans);
    raw.continuous.push(redMeans);
  }
  const rawLum = perSecond(raw.luminance, FLASH_DELTA);
  const rawRed = perSecond(raw.continuous, FLASH_DELTA);
  // Fren yalnızca Epilepsi güvenli modunda (proje sahibinin kararı, 24 Ekim 2026): mod kapalıyken
  // hareketli resim olduğu gibi çizilir, deneme resminin parlaması ekrana geçmelidir.
  const limit = safe ? 1 : Infinity;
  console.log(
    `${label}: saniyede ${lum.toFixed(2)} parlama, ${red.toFixed(2)} kırmızı parlama · frensiz ` +
      `${rawLum.toFixed(2)} / ${rawRed.toFixed(2)} · hareket ${motion.toFixed(3)} · ${count} kare · ` +
      `fren ${state.guard} · ${((Date.now() - started) / 1000).toFixed(1)} sn`,
  );
  if (count < seconds * 60 * 0.9) problems.push(`${label}: yalnızca ${count} kare ölçüldü`);
  if (lum > limit) problems.push(`${label}: saniyede ${lum.toFixed(2)} parlama > ${limit}`);
  if (red > limit) problems.push(`${label}: saniyede ${red.toFixed(2)} kırmızı parlama > ${limit}`);
  if (rawLum < 4 || rawRed < 4) {
    problems.push(
      `${label}: frensiz deneme resmi parlama olarak ölçülmedi (${rawLum.toFixed(2)} / ` +
        `${rawRed.toFixed(2)}): ölçüm çalışmıyor`,
    );
  }
  if (!safe && lum < 4) {
    problems.push(
      `${label}: güvenli mod kapalıyken hareketli resim frenlenmiş (${lum.toFixed(2)})`,
    );
  }
  if (motion < 0.005) problems.push(`${label}: görüntü hareket etmiyor (${motion.toFixed(4)})`);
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
 * süzgecini ölçeklemez (`glowFilter`). Parlama sınırının modeli σ'yı CSS pikselinde varsayar;
 * DPR 2'de ışıltının taşması DPR 1'dekiyle aynı (en çok 1,5 CSS piksel farkla) olmalı.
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
 * Güvenli modda söylenen kelime ışıldamaz.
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
  const cases = [
    { safe: false, long: false },
    { safe: true, long: false },
    { safe: false, long: true },
  ];
  for (const { safe, long } of cases) {
    const label = `Kendi resmin · şarkı sözleri${long ? " (uzun satır)" : ""}${safe ? " (güvenli mod)" : ""}`;
    const page = await openPage(browser, { viewport: PHOTO_GLOW_VIEWPORT, scale: 1 });
    watchErrors(page, (e) => problems.push(`${label}: ${e}`));
    await page.addInitScript(initScript("photo", { safe, lyrics: fakeLyrics(long) }));
    await startPlaying(page, 1500);
    if (await page.locator("#drawer.is-open").count()) {
      await page.keyboard.press("Escape");
      await page.waitForFunction(() => !document.querySelector("#drawer.is-open"));
    }
    if (!safe && !long) {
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
            glow: document.querySelectorAll(".is-glow").length,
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
      if (safe && s.glow > 0) problems.push(`${label}: güvenli modda kelime ışıldıyor`);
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
 * görünür piksel bırakmalı; Kapalı'da, Epilepsi güvenli modunda parçacık tuvali hiç olmamalı.
 * Parçacıklar ayrı tuvalde (`.photo-scene__particles`) olduğundan çubukların ölçümleri değişmez.
 */
async function checkPhotoParticles(browser) {
  const cases = [
    { style: "sparks", safe: false, side: "above" },
    { style: "snow", safe: false, side: "below" },
    { style: "off", safe: false, side: null },
    { style: "sparks", safe: true, side: null },
    { style: "sparks", safe: false, reduced: true, side: null },
  ];
  const problems = [];
  for (const { style, safe, reduced = false, side } of cases) {
    const label = `Kendi resmin · parçacıklar ${style}${safe ? " (güvenli mod)" : ""}${reduced ? " (animasyonları azalt)" : ""}`;
    const page = await openPage(browser, { viewport: PHOTO_GLOW_VIEWPORT, scale: 1 });
    page.on("console", (m) => {
      if (m.type() === "error") problems.push(`${label}: konsol: ${consoleText(m)}`);
    });
    page.on("pageerror", (e) => problems.push(`${label}: sayfa hatası: ${e}`));
    await page.addInitScript(initScript("photo", { safe, particles: style }));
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
 * `lyraska.serit`; drop efekti `lyraska.seritDrop`): şerit iki drop'un (güçlü, normal) üstünden geçerken Görsel Yönetmen'in notu bilerek
 * en kötü desende (saniyede 8 nabız, açılım ve beklenti açık-kapalı); geçilen drop'tan sonra güvenilir bir
 * drop daha gelir (gerilim ona tek karede atlamasın). Şeridin tuvali kare kare okunur; parlaklık hem WCAG
 * penceresi büyüklüğünde (yüksekliği tuvali aşarsa tuvalin tamamı) hem de 16 piksellik bloklarda (ince ve
 * küçük işaretler: drop işareti, fitil; flashGuard'ın blok kuralı gibi) sayılır. Güvenli modda: her ikisinde
 * saniyede ≤ 1 parlama, hiçbir blok tek karede `STRIP_BLOCK_JUMP`'tan çok değişmez, patlama hiç başlamaz.
 * Varsayılan modda drop patlaması görülmeli (ölçüm çalışıyor) ve sınır yoktur.
 */
const STRIP_FLASH_SECONDS = { safe: 3, normal: 2 };
/** Güvenli modda bir 16 px bloğun bir karede en çok değişimi (bağıl parlaklık). */
const STRIP_BLOCK_JUMP = 0.02;
const STRIP_BLOCK = 16;
async function checkStripFlashes(browser, style, safe, drop = "isik") {
  const label = `Şerit taslağı ${style.toUpperCase()}${drop === "isik" ? "" : ` · ${drop}`}${safe ? " (güvenli mod)" : ""}`;
  const seconds = safe ? STRIP_FLASH_SECONDS.safe : STRIP_FLASH_SECONDS.normal;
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
  // birkaç piksel geri sıçrar; çalma noktasının ışığı bloğu tek karede değiştirir: düzeneğin hatası, ürünün değil).
  await page.addInitScript(`performance.now = () => window.__sceneTime?.now ?? 0;`);
  await page.addInitScript(initScript("vu", { safe }));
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
      const out = { means: [], blocks: [], jump: 0, burst: 0, glow: [] };
      let prevBlocks = null;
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
        // Satırlar 0..H: pencere yüksekliği tuvali aşarsa tuvalin tamamı (en sıkı).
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
        // 16 px bloklar: ortalama parlaklık; bir önceki kareye göre en büyük değişim.
        const B = ${STRIP_BLOCK};
        const bw = Math.floor(W / B);
        const bh = Math.floor(H / B);
        const blocks = new Float64Array(bw * bh);
        for (let y = 0; y < bh * B; y++) {
          for (let x = 0; x < bw * B; x++) {
            const i = (y * W + x) * 4;
            blocks[Math.floor(y / B) * bw + Math.floor(x / B)] +=
              0.2126 * lin[px[i]] + 0.7152 * lin[px[i + 1]] + 0.0722 * lin[px[i + 2]];
          }
        }
        for (let k = 0; k < blocks.length; k++) blocks[k] /= B * B;
        if (prevBlocks) {
          for (let k = 0; k < blocks.length; k++) {
            const d = Math.abs(blocks[k] - prevBlocks[k]);
            if (d > out.jump) {
              out.jump = d;
              // Yer (CSS pikseli, tuvalin sol üstünden), kare ve o anki çalma konumu (tanı için).
              const sc = W / c.clientWidth;
              out.jumpAt = { x: Math.round(((k % bw) * B) / sc), y: Math.round((H - Math.floor(k / bw) * B) / sc),
                frame: out.means.length, from: prevBlocks[k].toFixed(3), to: blocks[k].toFixed(3),
                head: document.querySelector(".seekbar")?.getAttribute("aria-valuenow") };
            }
          }
        }
        prevBlocks = blocks;
        out.blocks.push(Array.from(blocks));
        out.burst = Math.max(out.burst, Number(c.dataset.burst ?? 0));
        out.glow.push(Number(c.dataset.glow ?? 0));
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
  const flashes = worstWindowFlashCount(result.means, FLASH_DELTA) / seconds;
  const blockFlashes = worstWindowFlashCount(result.blocks, FLASH_DELTA) / seconds;
  let motion = 0;
  for (let w = 0; w < (result.means[0]?.length ?? 0); w++) {
    const series = result.means.map((f) => f[w]);
    motion = Math.max(motion, Math.max(...series) - Math.min(...series));
  }
  console.log(
    `${label}: saniyede ${flashes.toFixed(2)} parlama (16 px blokta ${blockFlashes.toFixed(2)}) · ` +
      `karede en büyük blok değişimi ${result.jump.toFixed(3)} · en büyük patlama ${result.burst.toFixed(2)} · ` +
      `değişim ${motion.toFixed(3)} · ${count} kare · ${((Date.now() - started) / 1000).toFixed(1)} sn`,
  );
  if (count < seconds * 60 * 0.9) problems.push(`${label}: yalnızca ${count} kare ölçüldü`);
  if (safe) {
    if (flashes > 1) problems.push(`${label}: saniyede ${flashes.toFixed(2)} parlama > 1`);
    if (blockFlashes > 1) {
      problems.push(`${label}: 16 px blokta saniyede ${blockFlashes.toFixed(2)} parlama > 1`);
    }
    if (result.jump > STRIP_BLOCK_JUMP) {
      problems.push(
        `${label}: bir blok tek karede ${result.jump.toFixed(3)} değişti > ${STRIP_BLOCK_JUMP} ` +
          `(${JSON.stringify(result.jumpAt)})`,
      );
    }
    if (result.burst > 0) problems.push(`${label}: güvenli modda drop patlaması başladı`);
  } else if (result.burst < 0.3) {
    problems.push(`${label}: drop patlaması görülmedi (${result.burst}): ölçüm drop'u kaçırdı`);
  }
  if (motion < 0.0005) problems.push(`${label}: şerit değişmiyor (${motion.toFixed(4)})`);
  return problems;
}

/**
 * Davulun sahnelere örnek tepkisi (geliştirme bayrağı `lyraska.davulTaslak`, src/lib/drumPreview.ts), güvenli
 * modda: gece göğü ve gece otoyolu bayrak açıkken iki kez çizilir, sahte çekirdeğin her vuruşunda bas davul /
 * trampet varken ve davul alanları silinmişken (yarı çözünürlük, 480 × 320 pencere, 20 kare/sn, 3 sn). Parlaklık
 * WCAG penceresi büyüklüğünde ve 16 CSS piksellik bloklarda okunur (şeridin kalıbı). Kurallar: davullu koşuda WCAG
 * penceresinde saniyede ≤ 1 parlama; davul, davulsuz koşuya göre 16 px blokta en çok `DRUM_FLASH_MARGIN` parlama/sn
 * ve en büyük tek kare blok sıçramasına en çok `DRUM_JUMP_MARGIN` ekleyebilir (örnek tepki güvenli modda hiç yoktur;
 * paylar koşudan koşuya oynamaya). Mutlak blok sınırı konmadı: otoyolun orta çizgisi ve yanımızdan geçen lambası
 * davulsuz da 16 px blokta saniyede 0,75–1,00 "parlama" sayılıyor (örnekleme hızına göre), sınırın dibinde. İki koşu
 * kare kare aynı değildir (görsel veri sayfaya eşzamansız gelir; otoyolda aynı karede 0,16'ya varan fark).
 * Ölçüm (14 Kasım 2026, Chromium + SwiftShader): bkz. devir notu; güvenli mod korumaları kaldırılınca denetim düşer.
 * Varsayılan modda denetlenmez (sınır yoktur). İlk sürüm tam çözünürlükte (960 × 540, 60 kare/sn) Windows'un yazılım
 * çizicisinde (CI) 180 karede 679 sn sürmüştü.
 */
const DRUM_FLASH_SECONDS = 3;
const DRUM_FPS = 20;
/** Davulun davulsuz koşuya ekleyebileceği blok parlaması (saniyede; ölçümde bir parlama) ve tek kare sıçrama. */
const DRUM_FLASH_MARGIN = 1 / DRUM_FLASH_SECONDS + 0.01;
const DRUM_JUMP_MARGIN = 0.05;
async function checkDrumFlashes(browser, scene) {
  const label = `Davul örneği · ${scene === "sky" ? "Gece göğü" : "Gece otoyolu"} (güvenli mod)`;
  const started = Date.now();
  const withDrums = await measureDrumScene(browser, scene, true);
  const without = await measureDrumScene(browser, scene, false);
  const problems = [...withDrums.problems, ...without.problems].map((p) => `${label}: ${p}`);
  const seconds = DRUM_FLASH_SECONDS;
  const flashes = worstWindowFlashCount(withDrums.means, FLASH_DELTA) / seconds;
  const blockFlashes = (run) => worstWindowFlashCount(run.blocks, FLASH_DELTA) / seconds;
  const drumBlocks = blockFlashes(withDrums);
  const plainBlocks = blockFlashes(without);
  console.log(
    `${label}: saniyede ${flashes.toFixed(2)} parlama · 16 px blokta davullu ${drumBlocks.toFixed(2)}, davulsuz ` +
      `${plainBlocks.toFixed(2)} · karede en büyük blok değişimi davullu ${withDrums.jump.toFixed(3)}, davulsuz ` +
      `${without.jump.toFixed(3)} · ${withDrums.blocks.length} + ${without.blocks.length} kare · ` +
      `${((Date.now() - started) / 1000).toFixed(1)} sn`,
  );
  for (const [run, name] of [
    [withDrums, "davullu"],
    [without, "davulsuz"],
  ]) {
    if (run.blocks.length < seconds * DRUM_FPS * 0.9) {
      problems.push(`${label}: ${name} koşuda yalnızca ${run.blocks.length} kare ölçüldü`);
    }
  }
  if (flashes > 1) problems.push(`${label}: saniyede ${flashes.toFixed(2)} parlama > 1`);
  if (drumBlocks - plainBlocks > DRUM_FLASH_MARGIN) {
    problems.push(
      `${label}: davul 16 px blokta parlama ekledi (${plainBlocks.toFixed(2)} → ${drumBlocks.toFixed(2)}/sn)`,
    );
  }
  if (withDrums.jump - without.jump > DRUM_JUMP_MARGIN) {
    problems.push(
      `${label}: davul tek karede blok sıçraması ekledi (${without.jump.toFixed(3)} → ` +
        `${withDrums.jump.toFixed(3)}; ${JSON.stringify(withDrums.jumpAt)})`,
    );
  }
  return problems;
}

/** Davul denetiminin bir koşusu: kare başına WCAG pencereleri ve 16 CSS px blokların parlaklığı. */
async function measureDrumScene(browser, scene, drums) {
  const step = 1000 / DRUM_FPS;
  const page = await openPage(browser, {
    stepMs: step,
    // Öbür sahne denetimleri gibi yarı çözünürlük (SCALE), küçük pencere: Windows'un yazılım çizicisinde (CI) gök
    // 960 × 540'ta kare başına ~3,8 sn sürüyordu.
    viewport: { width: 480, height: 320 },
    scale: SCALE,
  });
  const problems = [];
  page.on("console", (m) => {
    if (m.type() === "error") problems.push(`konsol: ${consoleText(m)}`);
  });
  page.on("pageerror", (e) => problems.push(`sayfa hatası: ${e}`));
  await page.addInitScript(PRESERVE_DRAWING_BUFFER);
  await page.addInitScript(initScript(scene, { safe: true }));
  await page.addInitScript(`try { localStorage.setItem("lyraska.davulTaslak", "1"); } catch {}`);
  if (!drums) {
    // Davulsuz koşu: Yönetmen'in notunda davul türü yok (Davul paketi kurulu değilmiş gibi).
    await page.addInitScript(`
      (() => {
        const base = window.__TAURI_INTERNALS__.invoke;
        window.__TAURI_INTERNALS__.invoke = async (cmd, args) => {
          const r = await base(cmd, args);
          if (cmd === "visual_frame" && r?.director) {
            return { ...r, director: { ...r.director,
              rhythm: { ...r.director.rhythm, drum: "none", drumPulse: 0 } } };
          }
          return r;
        };
      })();
    `);
  }
  await startPlaying(page, 500, step);
  await page.waitForFunction(
    () =>
      !!document.querySelector(
        ".sky-scene__canvas[data-webgl='on'], .sky-scene__canvas[data-webgl='off']",
      ),
  );
  const webgl = await page.evaluate(
    () => document.querySelector(".sky-scene__canvas")?.dataset.webgl,
  );
  if (webgl !== "on") {
    await page.close();
    return {
      means: [],
      blocks: [],
      jump: 0,
      problems: [...problems, "sahne WebGL2 ile çizilmiyor"],
    };
  }
  await page.evaluate(`
    (() => {
      const lin = new Float64Array(256).map((_, i) => {
        const v = i / 255;
        return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
      });
      const out = { means: [], blocks: [], jump: 0 };
      let prevBlocks = null;
      window.__drumFrames = out;
      window.__frameProbe = () => {
        const c = document.querySelector(".sky-scene__canvas");
        const gl = c?.getContext("webgl2");
        if (!gl) return;
        const W = c.width;
        const H = c.height;
        const px = new Uint8Array(W * H * 4);
        gl.readPixels(0, 0, W, H, gl.RGBA, gl.UNSIGNED_BYTE, px);
        const lum = new Float64Array(W * H);
        for (let i = 0; i < W * H; i++) {
          lum[i] = 0.2126 * lin[px[i * 4]] + 0.7152 * lin[px[i * 4 + 1]] + 0.0722 * lin[px[i * 4 + 2]];
        }
        // WCAG penceresi (1024 px genişlikte 341 × 256; tuval pikseline ölçekli): 16 CSS px adımlı kayan
        // pencereler (sütun toplamlarıyla).
        const scale = W / c.clientWidth;
        const ww = Math.min(W, Math.round(((341 * innerWidth) / 1024) * scale));
        const wh = Math.min(H, Math.round(((256 * innerWidth) / 1024) * scale));
        const stride = Math.max(1, Math.round(16 * scale));
        const col = new Float64Array(W);
        const means = [];
        for (let y0 = 0; y0 + wh <= H; y0 += stride) {
          col.fill(0);
          for (let y = y0; y < y0 + wh; y++) for (let x = 0; x < W; x++) col[x] += lum[y * W + x];
          for (let x0 = 0; x0 + ww <= W; x0 += stride) {
            let sum = 0;
            for (let x = x0; x < x0 + ww; x++) sum += col[x];
            means.push(sum / (ww * wh));
          }
        }
        out.means.push(means);
        // 16 CSS piksellik bloklar (tuval pikseline ölçekli).
        const B = Math.max(1, Math.round(16 * scale));
        const bw = Math.floor(W / B);
        const bh = Math.floor(H / B);
        const blocks = new Float64Array(bw * bh);
        for (let y = 0; y < bh * B; y++) {
          for (let x = 0; x < bw * B; x++) blocks[Math.floor(y / B) * bw + Math.floor(x / B)] += lum[y * W + x];
        }
        for (let k = 0; k < blocks.length; k++) blocks[k] /= B * B;
        if (prevBlocks) {
          for (let k = 0; k < blocks.length; k++) {
            const d = Math.abs(blocks[k] - prevBlocks[k]);
            if (d > out.jump) {
              out.jump = d;
              out.jumpAt = { x: (k % bw) * B, y: H - Math.floor(k / bw) * B, frame: out.means.length,
                from: prevBlocks[k].toFixed(3), to: blocks[k].toFixed(3) };
            }
          }
        }
        prevBlocks = blocks;
        out.blocks.push(Array.from(blocks));
      };
    })();
  `);
  await advance(page, DRUM_FLASH_SECONDS * 1000, step);
  const result = await page.evaluate(() => {
    window.__frameProbe = null;
    return { ...window.__drumFrames, error: window.__probeError ?? null };
  });
  await page.close();
  if (result.error) problems.push(`ölçüm hatası: ${result.error}`);
  return {
    means: result.means,
    blocks: result.blocks,
    jump: result.jump,
    jumpAt: result.jumpAt,
    problems,
  };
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
let bundle;
const guardBundle = () => (bundle ??= flashGuardBundle());
if (EXPECT_FALLBACK) {
  // Yedek çizim yalnızca gece göğünde var (Lyra orada); manzarası tek.
  const sky = SCENES.find((s) => s.id === "sky");
  add(() => checkScene(browser, sky, variants(sky)[0]));
} else {
  for (const scene of SCENES.filter(selected)) {
    for (const variant of variants(scene)) add(() => checkScene(browser, scene, variant));
  }
  if (!ONLY || ONLY.includes("flash-guard")) {
    add(async () => checkFlashGuard(browser, await guardBundle()));
  }
  if (!ONLY || ONLY.includes("milkdrop")) {
    for (const safe of [false, true]) {
      add(async () => checkMilkdropFlashes(browser, await guardBundle(), safe));
    }
    add(async () => checkMilkdropFlashes(browser, await guardBundle(), true, "golge"));
    add(async () => checkMilkdropFlashes(browser, await guardBundle(), true, "kirmizi"));
    add(() => checkMilkdropLoop(browser));
  }
  if (!ONLY || ONLY.includes("serit")) {
    // Güvenli modda bütün görünümler × bütün drop efektleri; varsayılan modda her görünüm ışık patlamasıyla,
    // şimşek ve süpernova birer görünümde (patlama görüldü mü).
    for (const style of ["d", "e", "f", "g"]) {
      for (const drop of ["isik", "simsek", "supernova"]) {
        add(() => checkStripFlashes(browser, style, true, drop));
      }
      add(() => checkStripFlashes(browser, style, false));
    }
    add(() => checkStripFlashes(browser, "f", false, "simsek"));
    add(() => checkStripFlashes(browser, "g", false, "supernova"));
    add(() => checkStripContextLoss(browser));
  }
  if (!ONLY || ONLY.includes("photo")) {
    for (const safe of [false, true]) add(() => checkPhotoMotion(browser, safe));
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
  const bright = brightestThemes(2);
  for (const scene of ALL_SCENES.filter(selected)) {
    for (const [i, variant] of variants(scene).entries()) {
      const themes =
        !scene.themed || variant.fixedPalette
          ? [null]
          : i === 0 && !scene.brightOnly
            ? THEMES
            : bright;
      for (const theme of themes) add(() => checkFlashBound(browser, scene, variant, theme));
    }
  }
  // Listenin sonunda: öncekilerin CI parçalarına dağılımı (`SCENE_SHARD`, sırayla) değişmesin. Davul denetimi
  // araya girince "Kendi resmin · koyu kırmızı resim" başka parçaya kaydı ve orada 180 sn'lik beklemeyi aştı.
  if (!ONLY || ONLY.includes("davul")) {
    for (const scene of ["sky", "highway"]) add(() => checkDrumFlashes(browser, scene));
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
