// Davulun sahnelere örnek tepkisinin kayıtları (geçici; geliştirme bayrağı `lyraska.davulTaslak`). Önce
// `npm run build`; sonra depo kökünde: node docs/gorsel/davul-taslak/cek.mjs [sky highway]
// Sahte çekirdek: 128 BPM, 4/4; 1. ve 3. vuruşta bas davul, 2. ve 4. vuruşta trampet; drop 60. saniyede.
// Görsel Yönetmen'in notu çekirdeğin kuralıyla üretilir (nabız vuruş ızgarasından, davul yalnızca türü
// seçer, `drumPulse` = nabız × vuruşun gücü). Saat sanaldır (kare kare): yazılımla çizen tarayıcının
// yavaşlığı kayda girmez. Kayıt drop'tan 2,5 sn önce başlar, 5 sn sürer; animasyonlu WebP (Pillow;
// video kapsayıcısı yok), dosya başına ≤ 1 MB. Ses dosyası yok.
import { execFileSync } from "node:child_process";
import { createServer } from "node:http";
import { existsSync, mkdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { extname, join, resolve } from "node:path";
import { chromium } from "playwright-core";

const ROOT = resolve(import.meta.dirname, "../../..");
const DIST = join(ROOT, "dist");
const OUT = join(ROOT, "docs/gorsel/davul-taslak");
const TMP = join(OUT, ".kareler");
const PORT = 4186;
const BPM = 128;
const DROP = 60;
const FPS = 20;
const STEP = 1000 / FPS;
const SECONDS = 5;
const args = process.argv.slice(2);
const SCENES = args.length ? args : ["sky", "highway"];

/** Sanal saat (scripts/check-scenes.mjs'teki gibi): kareler yalnızca izin verildikçe ilerler. */
const virtualTime = `
  (() => {
    const realFrame = window.requestAnimationFrame.bind(window);
    const time = { allowed: 0, done: 0, now: 0 };
    window.__sceneTime = time;
    performance.now = () => time.now;
    let queue = [];
    let nextId = 1;
    const cancelled = new Set();
    const pump = () => {
      if (time.done < time.allowed) {
        time.done += 1;
        time.now += ${STEP};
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

/** Sahte çekirdek: konum sanal saatle ilerler; Yönetmen'in notu davul türünü taşır. */
const fakeCore = (start) => `
  window.isTauri = true;
  const BPM = ${BPM}, DROP = ${DROP}, BEAT = 60 / BPM;
  const track = { path: "C:/Müzik/deneme.flac", fileName: "deneme", title: "Gece Treni", artist: "Lyraska",
    codec: "flac", sampleRate: 44100, channels: 2, durationSecs: 180 };
  const pos = () => ${start} + (window.__sceneTime?.now ?? 0) / 1000;
  const downbeats = Array.from({ length: 96 }, (_, i) => i * 4 * BEAT);
  const MAP = { meter: 4, downbeatPhase: 0, grouping: [], meterConfidence: 0.9, downbeats,
    sections: [{ start: 0, end: DROP, energy: 0.45, label: 0 }, { start: DROP, end: 180, energy: 0.9, label: 1 }],
    drops: [DROP], dropConfidence: [0.95], energy: Array.from({ length: 180 }, (_, t) => (t < DROP ? 0.45 : 0.9)),
    gridFit: { bpmExact: BPM, residualMedianMs: 0, residualP95Ms: 0, djReady: false, segments: [] } };
  const status = () => ({ state: "playing", track, positionSecs: pos(), underruns: 0, error: null, bpm: BPM,
    output: null });
  window.__TAURI_INTERNALS__ = { transformCallback: () => 0, invoke: async (cmd) => {
    switch (cmd) {
      case "app_info": return { name: "Lyraska", version: "taslak", phase: "", audioEngine: "", analysis: "",
        visualBridge: "", supportedExtensions: ["flac"] };
      case "library_status": return { folders: [], trackCount: 0, analyzed: 0,
        scan: { scanning: false, found: 0, processed: 0, current: null }, problems: [] };
      case "library_search": case "playlists_list": case "launch_files_take": return [];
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
      case "annotation_get": case "song_key": case "song_map_imported": case "track_lyrics":
      case "track_lyrics_text": case "background_image_get": case "song_cover_get": case "session_load":
      case "backup_restore_report": return null;
      case "visual_waveform": return new Uint8Array(3 * 1024).fill(128).buffer;
      case "visual_spectrum": return Array.from({ length: 200 }, () => 0.2);
      case "visual_frame": {
        const p = pos();
        const beats = p / BEAT;
        const index = Math.floor(beats);
        const phase = beats - index;
        const after = p >= DROP;
        const mood = after ? 0.9 : 0.45;
        // Çekirdekteki gibi: nabız vuruş ızgarasından, sönüm vuruşun dörtte biri.
        const raw = Math.exp(-phase * 4);
        const kick = index % 2 === 0;
        const strength = kick ? 0.9 : 0.7;
        const anticipation = p < DROP && DROP - p < 8 * 4 * BEAT
          ? Math.pow(1 - (DROP - p) / (8 * 4 * BEAT), 2) : 0;
        const release = after ? Math.exp(-(p - DROP) / (4 * 4 * BEAT / 3)) : 0;
        const level = after ? 0.75 : 0.5;
        return {
          positionSecs: p,
          bands: Array.from({ length: 32 }, (_, i) =>
            Math.max(0, level - i * 0.012 + (i < 6 ? 0.25 * raw * (kick ? 1 : 0.3) : 0) + 0.05 * Math.sin(i + p * 3))),
          rmsDb: [-12, -12], peakDb: [-3, -3], vuReferenceDb: -14, energy: level, section: after ? 1 : 0,
          beat: { bpm: BPM, index, phase, barBeat: 1 + (index % 4), meter: 4 },
          director: {
            atmosphere: { section: after ? 1 : 0, theme: after ? 1 : 0, mood, warmth: 0.15 + 0.7 * mood },
            rhythm: { pulse: raw * (0.4 + 0.6 * mood), accent: index % 4 === 0 ? raw * (0.4 + 0.6 * mood) : 0,
              beatPhase: phase, barPhase: (beats / 4) % 1, anticipation, release, barsConfident: true,
              drum: kick ? "kick" : "snare", drumPulse: raw * (0.4 + 0.6 * mood) * strength },
            texture: { detail: 0.5, motion: after ? 0.8 : 0.5 },
          },
        };
      }
      default: return status();
    }
  }};
`;

async function advance(page, frames) {
  await page.evaluate((n) => {
    window.__sceneTime.allowed += n;
  }, frames);
  await page.waitForFunction(() => window.__sceneTime.done >= window.__sceneTime.allowed, null, {
    polling: 30,
    timeout: 120000,
  });
}

const TYPES = {
  ".html": "text/html",
  ".js": "text/javascript",
  ".css": "text/css",
  ".woff2": "font/woff2",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".jpg": "image/jpeg",
  ".json": "application/json",
};
const server = createServer((req, res) => {
  const path = decodeURIComponent(new URL(req.url, "http://x").pathname);
  let file = join(DIST, path);
  if (!file.startsWith(DIST) || !existsSync(file) || path === "/") file = join(DIST, "index.html");
  res.writeHead(200, { "content-type": TYPES[extname(file)] ?? "application/octet-stream" });
  res.end(readFileSync(file));
});
await new Promise((done) => server.listen(PORT, "127.0.0.1", done));
const browser = await chromium.launch({
  executablePath: "/opt/pw-browsers/chromium",
  args: ["--use-gl=angle", "--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});

for (const scene of SCENES) {
  const context = await browser.newContext({
    viewport: { width: 960, height: 540 },
    deviceScaleFactor: 1,
  });
  const page = await context.newPage();
  page.setDefaultTimeout(240000);
  page.on("pageerror", (e) => console.log(`[${scene}] sayfa hatası: ${e.message}`));
  page.on("console", (m) => {
    if (m.type() === "error") console.log(`[${scene}] konsol: ${m.text()}`);
  });
  await page.addInitScript(virtualTime);
  await page.addInitScript(
    `try { localStorage.setItem("lyraska.flashWarning.seen", "1"); localStorage.setItem("lyraska.scene", "${scene}");` +
      ` localStorage.setItem("lyraska.davulTaslak", "1"); } catch {}` +
      fakeCore(DROP - 6),
  );
  await page.goto(`http://127.0.0.1:${PORT}/`);
  await advance(page, 4);
  await page.mouse.click(5, 5);
  if (await page.locator("#drawer.is-open").count()) {
    await page.keyboard.press("Escape");
    await advance(page, 2);
  }
  await page.keyboard.press("Space");
  await advance(page, 6);
  await page.waitForSelector(`canvas[data-webgl='on']`, { timeout: 60000 });
  // Bir saniye ısınma (perdeler, yol, palet yerine otursun); sinema görünümü için fare dokunmaz.
  await advance(page, FPS);
  await page.waitForTimeout(3500);
  // Kayıt tam drop'tan 2,5 sn önce başlasın (açılışın kareleri değişebilir).
  const now = await page.evaluate(() => window.__sceneTime.now / 1000);
  const lead = Math.round((DROP - 2.5 - (DROP - 6 + now)) * FPS);
  if (lead > 0) await advance(page, lead);
  rmSync(TMP, { recursive: true, force: true });
  mkdirSync(TMP, { recursive: true });
  for (let i = 0; i < SECONDS * FPS; i++) {
    await advance(page, 1);
    await page.screenshot({ path: join(TMP, `${String(i).padStart(3, "0")}.png`) });
  }
  await context.close();
  const name = { sky: "gece-gogu", highway: "gece-otoyolu" }[scene] ?? scene;
  const out = join(OUT, `${name}.webp`);
  writeFileSync(
    join(TMP, "yap.py"),
    `
import glob, os, sys
from PIL import Image
files = sorted(glob.glob(sys.argv[1] + "/*.png"))
frames = [Image.open(f).convert("RGB") for f in files]
for quality in (70, 60, 50, 40, 30):
    frames[0].save(sys.argv[2], save_all=True, append_images=frames[1:], duration=${Math.round(STEP)}, loop=0,
                   quality=quality, method=6)
    if os.path.getsize(sys.argv[2]) <= 900_000:
        break
`,
  );
  execFileSync("python3", ["-I", join(TMP, "yap.py"), TMP, out]);
  rmSync(TMP, { recursive: true, force: true });
  console.log(`kayıt: ${out} (${Math.round(statSync(out).size / 1024)} KB)`);
}
await browser.close();
server.close();
