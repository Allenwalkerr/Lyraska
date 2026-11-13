// Şarkı haritası şeridinin taslak görüntülerini üretir (13 Kasım 2026; geçici, seçilen taslak varsayılan
// olunca bu klasörle birlikte silinir). Önce `npm run build`; sonra depo kökünde:
//   node docs/gorsel/serit-taslak/cek.mjs
// Sahte çekirdek `scripts/check-scenes.mjs`'inkine benzer; şarkı haritası gerçekçi ve sentetiktir: drop anları ve
// güvenleri sahibinin kütüphanesinin ölçümünden (docs/arastirma/koy-isi/sonuclar-esit-nabiz.jsonl, 280 ve 457
// numaralı şarkılar), bölümler, enerji ve ölçü başları bu betiğin üretimi. Ses dosyası kullanılmaz.
import { createServer } from "node:http";
import { readFileSync, existsSync, mkdirSync } from "node:fs";
import { extname, join, resolve } from "node:path";
import { chromium } from "playwright-core";

const ROOT = resolve(import.meta.dirname, "../../..");
const DIST = join(ROOT, "dist");
const OUT = join(ROOT, "docs/gorsel/serit-taslak");
const PORT = 4183;

/** Bölümleri, saniyede bir enerjiyi ve ölçü başlarını üretir (tohumlu, her koşuda aynı). */
function songMap({ duration, bpm, drops, dropConfidence, cuts }) {
  const bar = (4 * 60) / bpm;
  const downbeats = [];
  for (let t = 0.2; t < duration; t += bar) downbeats.push(Math.round(t * 1000) / 1000);
  const sections = cuts.map(([start, label, energy], i) => ({
    start,
    end: cuts[i + 1]?.[0] ?? duration,
    energy,
    label,
  }));
  let seed = 7;
  const rand = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  const energy = Array.from({ length: Math.ceil(duration) }, (_, t) => {
    const s = sections.find((x) => t >= x.start && t < x.end) ?? sections[0];
    let e = s.energy;
    // Dropa giden 8 sn'lik yükseliş ve droptan sonra yavaş düşüş.
    for (const d of drops) {
      if (t < d && t >= d - 8) e = Math.max(e, 0.35 + 0.45 * (1 - (d - t) / 8));
      if (t >= d && t < d + 20) e = Math.max(e, 0.98 - 0.012 * (t - d));
    }
    return Math.max(0, Math.min(1, e + 0.06 * Math.sin(t * 0.9) + 0.05 * (rand() - 0.5)));
  });
  return {
    meter: 4,
    downbeatPhase: 0,
    grouping: [],
    meterConfidence: 0.8,
    downbeats,
    sections,
    drops,
    dropConfidence,
    energy,
    gridFit: { bpmExact: bpm, residualMedianMs: 0, residualP95Ms: 0, djReady: false, segments: [] },
  };
}

/** 280: 300 sn, 170 BPM, 9 aday (8'i gösterilir: sahibinin görüntüsündeki gibi çok drop'lu şarkı). */
const MANY = songMap({
  duration: 300,
  bpm: 170,
  drops: [25.51, 59.07, 94.69, 118.73, 141.28, 163.18, 223.16, 248.57, 270.48],
  dropConfidence: [0.96, 1.0, 0.2, 0.76, 0.7, 0.67, 0.65, 1.0, 0.68],
  cuts: [
    [0, 0, 0.28],
    [25.51, 1, 0.86],
    [47, 2, 0.5],
    [59.07, 1, 0.9],
    [80.1, 3, 0.55],
    [102.4, 2, 0.48],
    [118.73, 1, 0.8],
    [141.28, 4, 0.72],
    [163.18, 1, 0.82],
    [190.6, 3, 0.4],
    [223.16, 1, 0.88],
    [248.57, 1, 0.95],
    [280.4, 0, 0.3],
  ],
});

/** 457: 204,6 sn, 123 BPM, 3 aday (biri güçlü, biri normal, biri zayıf: gizli). */
const TYPICAL = songMap({
  duration: 204.6,
  bpm: 123,
  drops: [55.2, 115.7, 164.5],
  dropConfidence: [0.9, 0.24, 0.81],
  cuts: [
    [0, 0, 0.25],
    [16, 2, 0.5],
    [39.8, 3, 0.62],
    [55.2, 1, 0.9],
    [86.4, 2, 0.52],
    [115.7, 3, 0.66],
    [164.5, 1, 0.92],
    [187.9, 0, 0.3],
  ],
});

const fakeCore = (map, positionSecs, state) => `
  window.isTauri = true;
  const track = { path: "C:/Müzik/deneme.flac", fileName: "deneme", title: "Gece Treni", artist: "Lyraska",
    codec: "flac", sampleRate: 44100, channels: 2, durationSecs: ${map.energy.length} };
  const status = { state: "${state}", track, positionSecs: ${positionSecs}, underruns: 0, error: null, bpm: 128,
    output: null };
  const started = performance.now();
  const MAP = ${JSON.stringify(map)};
  window.__TAURI_INTERNALS__ = { transformCallback: () => 0, invoke: async (cmd) => {
    const t = (performance.now() - started) / 1000;
    const beats = t * 128 / 60;
    switch (cmd) {
      case "app_info": return { name: "Lyraska", version: "taslak", phase: "", audioEngine: "", analysis: "",
        visualBridge: "", supportedExtensions: ["flac"] };
      case "library_status": return { folders: [], trackCount: 0, analyzed: 0,
        scan: { scanning: false, found: 0, processed: 0, current: null }, problems: [] };
      case "library_search": return [];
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
      case "visual_safe_get": return false;
      case "audio_delay_get": return 0;
      case "song_map": return MAP;
      case "annotation_get": case "song_key": case "song_map_imported": return null;
      case "track_lyrics": case "track_lyrics_text": case "background_image_get": case "song_cover_get":
        return null;
      case "playlists_list": return [];
      case "visual_waveform": return new Uint8Array(3 * 1024).fill(128).buffer;
      case "visual_spectrum": return Array.from({ length: 200 }, () => 0.2);
      case "visual_frame": return {
        positionSecs: ${positionSecs} + t,
        bands: Array.from({ length: 32 }, (_, i) => Math.max(0, 0.7 - i * 0.015 + 0.1 * Math.sin(i + t * 4))),
        rmsDb: [-12, -12], peakDb: [-3, -3], vuReferenceDb: -14, energy: 0.7, section: 1,
        beat: { bpm: 128, index: Math.floor(beats), phase: beats % 1, barBeat: 1 + (Math.floor(beats) % 4), meter: 4 },
        director: {
          atmosphere: { section: 1, theme: 1, mood: 0.7, warmth: 0.5 },
          rhythm: { pulse: 0.3, accent: 0.1, beatPhase: beats % 1, barPhase: (beats / 4) % 1,
            anticipation: 0, release: 0.2, barsConfident: true },
          texture: { detail: 0.5, motion: 0.5 },
        },
      };
      default: return status;
    }
  }};
`;

const TYPES = {
  ".html": "text/html",
  ".js": "text/javascript",
  ".css": "text/css",
  ".json": "application/json",
  ".woff2": "font/woff2",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".jpg": "image/jpeg",
  ".txt": "text/plain",
};
const server = createServer((req, res) => {
  const path = decodeURIComponent(new URL(req.url, "http://x").pathname);
  let file = join(DIST, path);
  if (!file.startsWith(DIST) || !existsSync(file) || path === "/") file = join(DIST, "index.html");
  res.writeHead(200, { "content-type": TYPES[extname(file)] ?? "application/octet-stream" });
  res.end(readFileSync(file));
});
await new Promise((done) => server.listen(PORT, "127.0.0.1", done));

mkdirSync(OUT, { recursive: true });
const browser = await chromium.launch({
  executablePath: "/opt/pw-browsers/chromium",
  args: ["--use-gl=angle", "--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});

async function open(style, map, positionSecs, state = "paused", { dsf = 2 } = {}) {
  const context = await browser.newContext({
    viewport: { width: 1920, height: 1080 },
    deviceScaleFactor: dsf,
  });
  const page = await context.newPage();
  await page.addInitScript(
    `try { localStorage.setItem("lyraska.flashWarning.seen", "1"); localStorage.setItem("lyraska.scene", "sky");` +
      (style === "klasik" ? "" : ` localStorage.setItem("lyraska.dev.serit", "${style}");`) +
      ` } catch {}` +
      // Sinema görünümü (4 sn dokunulmayınca denetimler çekilir) görüntü boyunca açılmasın: yazılımla çizen
      // tarayıcıda Playwright'ın fare olayları geç işlenir; sayfanın kendisi kıpırdatır.
      ` setInterval(() => window.dispatchEvent(new PointerEvent("pointermove")), 300);` +
      fakeCore(map, positionSecs, state),
  );
  await page.goto(`http://127.0.0.1:${PORT}/`);
  await page.waitForTimeout(300);
  await page.mouse.click(5, 5);
  // Kütüphane boşken çekmece açık başlar: kapatılır; Boşluk durumu (şarkıyı) çekirdekten ister.
  if (await page.locator("#drawer.is-open").count()) {
    await page.keyboard.press("Escape");
    await page.waitForFunction(() => !document.querySelector("#drawer.is-open"));
  }
  await page.keyboard.press("Space");
  await page.waitForSelector(".seekbar--map");
  await page.mouse.move(960, 300);
  await page.waitForTimeout(1500);
  return { context, page };
}

const strip = (page) => page.locator(".dock .seekbar");
const shots = [];
for (const style of ["klasik", "a", "b", "c"]) {
  // Çok drop'lu şarkı: tam pencere ve yalnızca şerit.
  const { context, page } = await open(style, MANY, 132);
  await page.mouse.move(960, 300);
  await page.screenshot({ path: join(OUT, `${style}-pencere.png`) });
  await strip(page).screenshot({ path: join(OUT, `${style}-serit.png`) });
  // Fare şeridin üstündeyken ipucu (süre · bölüm · drop).
  const box = await strip(page).boundingBox();
  await page.mouse.move(box.x + box.width * (248.6 / 300), box.y + box.height * 0.6);
  await page.waitForTimeout(500);
  // İpucu şeridin üstünde: görüntü yukarı doğru genişletilir.
  await page.screenshot({
    path: join(OUT, `${style}-serit-ipucu.png`),
    clip: {
      x: box.x + box.width * 0.6,
      y: box.y - 40,
      width: box.width * 0.4,
      height: box.height + 40,
    },
  });
  await context.close();
  // Tipik şarkı (3 aday: biri zayıf).
  const typical = await open(style, TYPICAL, 70);
  await strip(typical.page).screenshot({ path: join(OUT, `${style}-serit-tipik.png`) });
  await typical.context.close();
  shots.push(style);
}

// Hareketli hâl: çalarken üç kare (A parıltı, B tel titreşimi). Ölçü başının hemen ardından.
for (const style of ["a", "b"]) {
  const { context, page } = await open(style, MANY, 131.6, "playing");
  const loc = strip(page);
  await page.waitForFunction(() => !document.querySelector("main.is-cinema"));
  await page.waitForTimeout(800);
  for (let i = 1; i <= 3; i++) {
    await page.mouse.move(960, 300 + i);
    await loc.screenshot({ path: join(OUT, `${style}-hareket-${i}.png`) });
    await page.waitForTimeout(90);
  }
  await context.close();
}
await browser.close();
server.close();
console.log("Görüntüler:", OUT, shots.join(", "));
