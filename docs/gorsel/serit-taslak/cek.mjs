// Şarkı haritası şeridinin taslak görüntülerini üretir (13 Kasım 2026; geçici, seçilen taslak varsayılan
// olunca bu klasörle birlikte silinir). Önce `npm run build`; sonra depo kökünde:
//   node docs/gorsel/serit-taslak/cek.mjs
// Sahte çekirdek `scripts/check-scenes.mjs`'inkine benzer; şarkı haritası gerçekçi ve sentetiktir: drop anları ve
// güvenleri sahibinin kütüphanesinin ölçümünden (docs/arastirma/koy-isi/sonuclar-esit-nabiz.jsonl, 280 ve 457
// numaralı şarkılar), bölümler, enerji ve ölçü başları bu betiğin üretimi. Ses dosyası kullanılmaz.
import { mkdirSync } from "node:fs";
import { join, resolve } from "node:path";
import { MANY, TYPICAL, fakeCore, startServer } from "./ortak.mjs";
import { chromium } from "playwright-core";

const ROOT = resolve(import.meta.dirname, "../../..");
const DIST = join(ROOT, "dist");
const OUT = join(ROOT, "docs/gorsel/serit-taslak/cikti");
const PORT = 4183;

const server = await startServer(DIST, PORT);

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
