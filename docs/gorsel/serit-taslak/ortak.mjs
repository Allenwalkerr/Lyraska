// Şerit taslak betiklerinin ortak parçası: gerçekçi sentetik şarkı haritaları, sahte çekirdek, sanal saat ve
// dist/ sunucusu (cek.mjs ve cek-gl.mjs kullanır; geçici).
import { createServer } from "node:http";
import { readFileSync, existsSync } from "node:fs";
import { extname, join } from "node:path";

/** Bölümleri, saniyede bir enerjiyi ve ölçü başlarını üretir (tohumlu, her koşuda aynı). */
export function songMap({ duration, bpm, drops, dropConfidence, cuts }) {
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
export const MANY = songMap({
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
export const TYPICAL = songMap({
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

/**
 * Sahte çekirdek. `virtual` verilirse saat sanaldır (`window.__sceneTime.now`, ms; `virtualTime` ile): konum,
 * vuruş ve Görsel Yönetmen'in nabzı kare kare ilerler (kayıtlar ve parlama ölçümü için). `safe`: Epilepsi
 * güvenli modu.
 */
export const fakeCore = (map, positionSecs, state, { safe = false, virtual = false } = {}) => `
  window.isTauri = true;
  const track = { path: "C:/Müzik/deneme.flac", fileName: "deneme", title: "Gece Treni", artist: "Lyraska",
    codec: "flac", sampleRate: 44100, channels: 2, durationSecs: ${map.energy.length} };
  const started = performance.now();
  const clock = () => ${virtual ? "(window.__sceneTime?.now ?? 0) / 1000" : "(performance.now() - started) / 1000"};
  const playing = "${state}" === "playing";
  const pos = () => ${positionSecs} + (playing ? clock() : 0);
  const MAP = ${JSON.stringify(map)};
  const BPM = 170;
  window.__TAURI_INTERNALS__ = { transformCallback: () => 0, invoke: async (cmd) => {
    const t = clock();
    const beats = pos() * BPM / 60;
    const status = { state: "${state}", track, positionSecs: pos(), underruns: 0, error: null, bpm: BPM,
      output: null };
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
      case "visual_safe_get": return ${safe};
      case "audio_delay_get": return 0;
      case "song_map": return MAP;
      case "annotation_get": case "song_key": case "song_map_imported": return null;
      case "track_lyrics": case "track_lyrics_text": case "background_image_get": case "song_cover_get":
        return null;
      case "playlists_list": return [];
      // Oturum kaydı ve yedekten geri yükleme bildirimi yok (görüntüde gereksiz uyarı çıkmasın).
      case "session_load": case "backup_restore_report": return null;
      case "launch_files_take": return [];
      case "visual_waveform": return new Uint8Array(3 * 1024).fill(128).buffer;
      case "visual_spectrum": return Array.from({ length: 200 }, () => 0.2);
      case "visual_frame": {
        const phase = beats % 1;
        // Varsayılan modda her vuruşta nabız; güvenli modda (çekirdekteki gibi) saniyede en çok bir.
        const pulse = ${safe} ? Math.exp(-(pos() % 1.2) * 4) : Math.exp(-phase * 5);
        const next = MAP.drops.filter((d, i) => d > pos() && MAP.dropConfidence[i] >= 0.6)[0];
        const last = MAP.drops.filter((d, i) => d <= pos() && MAP.dropConfidence[i] >= 0.6).at(-1);
        const anticipation = next && next - pos() < 8 ? 1 - (next - pos()) / 8 : 0;
        const release = last !== undefined && pos() - last < 4 ? 1 - (pos() - last) / 4 : 0;
        return {
          positionSecs: pos(),
          bands: Array.from({ length: 32 }, (_, i) => Math.max(0, 0.7 - i * 0.015 + 0.1 * Math.sin(i + t * 4))),
          rmsDb: [-12, -12], peakDb: [-3, -3], vuReferenceDb: -14, energy: 0.7, section: 1,
          beat: { bpm: BPM, index: Math.floor(beats), phase, barBeat: 1 + (Math.floor(beats) % 4), meter: 4 },
          director: {
            atmosphere: { section: 1, theme: 1, mood: 0.7, warmth: 0.5 },
            rhythm: { pulse, accent: 0.1, beatPhase: phase, barPhase: (beats / 4) % 1,
              anticipation, release, barsConfident: true },
            texture: { detail: 0.5, motion: 0.5 },
          },
        };
      }
      default: return status;
    }
  }};
`;

/**
 * Sanal saat (scripts/check-scenes.mjs'teki gibi): `requestAnimationFrame` ve `performance.now` yalnızca
 * `window.__sceneTime.allowed` kadar kare ilerler; her kare `stepMs`.
 */
export const virtualTime = (stepMs) => `
  (() => {
    const realFrame = window.requestAnimationFrame.bind(window);
    const time = { allowed: 0, done: 0, now: 0 };
    window.__sceneTime = time;
    performance.now = () => time.now;
    // İzin verilmeyen karede kimse çizmez: istekler bekletilir (görüntü alırken sayfa boşta kalsın).
    let queue = [];
    let nextId = 1;
    const cancelled = new Set();
    const pump = () => {
      if (time.done < time.allowed && queue.length) {
        time.done += 1;
        time.now += ${stepMs};
        const run = queue;
        queue = [];
        for (const [id, cb] of run) {
          if (cancelled.has(id)) continue;
          try { cb(time.now); } catch (e) { console.error(e); }
        }
        cancelled.clear();
      }
      realFrame(pump);
    };
    realFrame(pump);
    window.requestAnimationFrame = (callback) => {
      const id = nextId++;
      queue.push([id, callback]);
      return id;
    };
    window.cancelAnimationFrame = (id) => cancelled.add(id);
  })();
`;

/** Sayfayı `frames` kare (sanal) ilerletir ve çizilmesini bekler. */
export async function advance(page, frames) {
  await page.evaluate((n) => {
    window.__sceneTime.allowed += n;
  }, frames);
  await page.waitForFunction(() => window.__sceneTime.done >= window.__sceneTime.allowed, null, {
    polling: 30,
    timeout: 120000,
  });
  await page.waitForTimeout(30);
}
/** dist/ klasörünü sunan küçük sunucu. */
export async function startServer(DIST, PORT) {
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
    if (!file.startsWith(DIST) || !existsSync(file) || path === "/")
      file = join(DIST, "index.html");
    res.writeHead(200, { "content-type": TYPES[extname(file)] ?? "application/octet-stream" });
    res.end(readFileSync(file));
  });
  await new Promise((done) => server.listen(PORT, "127.0.0.1", done));
  return server;
}
