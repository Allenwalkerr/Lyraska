// WebGL2 şerit taslaklarının (D neon, E 3B dalga, F yıldız tozu, G aurora) görüntüleri ve kayıtları (geçici).
// Önce `npm run build`; sonra depo kökünde: node docs/gorsel/serit-taslak/cek-gl.mjs [d e f g] [--hizli]
// Saat sanaldır (kare kare): kayıt gerçek zamanlıdır, yazılımla çizen tarayıcının yavaşlığı görünmez.
// Kayıtlar animasyonlu WebP (Pillow ile; video kapsayıcısı yok). Kare süresi `window.__stripBench` ile
// ölçülür (yazılımla çizim: üst sınır; gerçek ekran kartında çok daha kısa).
import { execFileSync } from "node:child_process";
import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { chromium } from "playwright-core";
import { MANY, advance, fakeCore, startServer, virtualTime } from "./ortak.mjs";

const ROOT = resolve(import.meta.dirname, "../../..");
const DIST = join(ROOT, "dist");
const OUT = join(ROOT, "docs/gorsel/serit-taslak/cikti");
const TMP = join(ROOT, "docs/gorsel/serit-taslak/cikti/.kareler");
const PORT = 4184;
const args = process.argv.slice(2);
const quick = args.includes("--hizli");
const styles = args.filter((a) => /^[defg]$/.test(a));
const STYLES = styles.length ? styles : args.includes("--efekt") ? [] : ["d", "e", "f", "g"];
/** Kayıt: güçlü drop'tan (248,57 sn) 2,6 sn önce başlar, 5 sn sürer; 20 kare/sn. */
const DROP = 248.57;
const FPS = 20;
const STEP = 1000 / FPS;

mkdirSync(OUT, { recursive: true });
const server = await startServer(DIST, PORT);
const browser = await chromium.launch({
  executablePath: "/opt/pw-browsers/chromium",
  args: ["--use-gl=angle", "--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});

async function open(style, positionSecs, { dsf = 2, safe = false, drop = "isik" } = {}) {
  const context = await browser.newContext({
    viewport: { width: 1920, height: 1080 },
    deviceScaleFactor: dsf,
  });
  const page = await context.newPage();
  page.setDefaultTimeout(240000);
  page.on("pageerror", (e) => console.log(`[${style}] sayfa hatası: ${e.message}`));
  page.on("console", (m) => {
    if (m.type() === "error") console.log(`[${style}] konsol: ${m.text()}`);
  });
  await page.addInitScript(virtualTime(STEP));
  await page.addInitScript(
    `try { localStorage.setItem("lyraska.flashWarning.seen", "1"); localStorage.setItem("lyraska.scene", "sky");` +
      ` localStorage.setItem("lyraska.serit", "${style}"); localStorage.setItem("lyraska.seritDrop", "${drop}"); } catch {}` +
      ` setInterval(() => window.dispatchEvent(new PointerEvent("pointermove")), 300);` +
      fakeCore(MANY, positionSecs, "playing", { safe, virtual: true }),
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
  await page.waitForSelector(".strip-gl__canvas[data-webgl='on']", { timeout: 60000 });
  return { context, page };
}

/** Şeridin ve üstündeki taşmanın kırpma alanı (CSS pikseli). */
async function stripClip(page) {
  const box = await page.locator(".dock .seekbar").boundingBox();
  return { x: box.x - 24, y: box.y - 190, width: box.width + 48, height: box.height + 200 };
}

/** Kayıt: drop yaklaşırken gerilim (fitil), drop anında açılım; 5 sn, ölçek 1, animasyonlu WebP. */
async function record(style, drop, name) {
  const { context, page } = await open(style, DROP - 2.6, { dsf: 1, drop });
  const clip = await stripClip(page);
  rmSync(TMP, { recursive: true, force: true });
  mkdirSync(TMP, { recursive: true });
  const frames = Math.round(5 * FPS);
  for (let i = 0; i < frames; i++) {
    await advance(page, 1);
    await page.screenshot({ path: join(TMP, `${String(i).padStart(3, "0")}.png`), clip });
  }
  await context.close();
  const out = join(OUT, name);
  const py = `
import glob, sys
from PIL import Image
files = sorted(glob.glob(sys.argv[1] + "/*.png"))
frames = [Image.open(f).convert("RGB") for f in files]
w = 1280
frames = [f.resize((w, round(f.height * w / f.width)), Image.LANCZOS) for f in frames]
frames[0].save(sys.argv[2], save_all=True, append_images=frames[1:], duration=${STEP}, loop=0, quality=72, method=6)
`;
  writeFileSync(join(TMP, "yap.py"), py);
  execFileSync("python3", ["-I", join(TMP, "yap.py"), TMP, out]);
  rmSync(TMP, { recursive: true, force: true });
  console.log(`kayıt: ${out}`);
}

const results = [];
// Drop efektlerinin anları: D neonda şimşek (+0,15 sn) ve süpernova (çöküş −0,08 sn, patlama +0,3 sn).
if (args.includes("--efekt")) {
  for (const [name, drop, at] of [
    ["simsek", "simsek", 0.15],
    ["simsek-2", "simsek", 0.45],
    ["supernova-cokus", "supernova", -0.08],
    ["supernova", "supernova", 0.3],
    ["supernova-2", "supernova", 0.9],
  ]) {
    // Sayfa hazırlanırken (0,6 sn) drop geçmesin: 1,2 sn önceden açılıp ileri sarılır.
    const { context, page } = await open("d", DROP - 1.2, { drop });
    await advance(page, Math.round((at + 0.6) * FPS));
    await page.screenshot({ path: join(OUT, `efekt-${name}.png`), clip: await stripClip(page) });
    if (name === "supernova")
      await page.screenshot({ path: join(OUT, `efekt-${name}-pencere.png`) });
    await context.close();
    console.log(`efekt ${name}`);
  }
  for (const drop of ["simsek", "supernova"]) await record("d", drop, `efekt-${drop}-kayit.webp`);
}
for (const style of STYLES) {
  // Durgun görüntüler: güçlü drop'tan 0,35 sn sonra (patlama sürüyor).
  {
    const { context, page } = await open(style, DROP - 0.9);
    await advance(page, Math.round(0.6 * FPS));
    await page.screenshot({ path: join(OUT, `${style}-pencere.png`) });
    await page.screenshot({ path: join(OUT, `${style}-serit.png`), clip: await stripClip(page) });
    // Drop'tan uzak, sakin bir an (gerilim ve patlama yok).
    const bench = await page.evaluate(() => {
      const c = document.querySelector(".strip-gl__canvas");
      return {
        burst: c?.dataset.burst,
        // Sanal saat performance.now'u durdurur: süre Date.now ile.
        ms: (() => {
          if (!window.__stripBench) return null;
          window.__stripBench(1);
          const t0 = Date.now();
          window.__stripBench(5);
          return (Date.now() - t0) / 5;
        })(),
        width: c?.width ?? 0,
        height: c?.height ?? 0,
      };
    });
    results.push({ style, bench });
    console.log(
      `[${style}] patlama ${bench.burst} · kare: ${bench.ms?.toFixed(1)} ms (${bench.width}×${bench.height}, yazılımla)`,
    );
    await context.close();
  }
  if (quick) continue;
  await record(style, "isik", `${style}-kayit.webp`);
}
writeFileSync(join(OUT, "kare-sureleri.json"), JSON.stringify(results, null, 2) + "\n");
await browser.close();
server.close();
