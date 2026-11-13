// CLAUDE.md'deki, derleyicinin ve lint'in tek başına zorlayamadığı kuralları denetler:
//
// - `unsafe` yalnızca WASAPI çıkışında açılır (`#[allow(unsafe_code …)]` başka dosyada olamaz).
// - Testler atlanmaz, devre dışı bırakılmaz: arayüzde `.skip` / `.only` / `.todo`, Rust'ta gerekçesiz
//   `#[ignore]` yok. Gerekçeli `#[ignore = "…"]` yalnızca elle çalıştırılan ölçüm ve tablo üreticileri
//   içindir (ör. ffmpeg gerektiren deney).
// - Test dosyaları `*.test.ts(x)` / `*.test.mjs` adını taşır: başka adla yazılan test hiç koşmaz.
// - Program internete bağlanmak zorunda değildir: arayüz kodunda ve sayfada uzak adres (http/https) yoktur;
//   içerik güvenliği politikası (CSP) uzak kaynağa, `eval`'e ve satır içi betiğe izin vermez. Çekirdekte ağ
//   kodu yalnızca `src-tauri/src/library/lyrics_online.rs`'te olabilir (proje sahibinin kararı, 7 Kasım 2026;
//   30 Ekim'deki "programa ağ kodu girmez" kararının yerine): kullanıcı "Sözü internette ara"ya basınca
//   LRCLIB'e giden istek. Arayüz yine ağa çıkmaz; isteği çekirdek yapar.
// - Tauri izinleri (capabilities) bilinen en dar listededir.
// - Yerel paketler (kulaklık paketi: AutoEq profilleri, lisansı belirsiz) yayın iş akışlarına, kurulum
//   ayarlarına ve depoya girmez (scripts/lib/localPackages.mjs).
// - Yerel model paketleri (ton, davul; ticari olmayan ağırlıklar) iş akışlarına, kurulum dosyasına ve depoya girmez
//   (scripts/lib/modelPackages.mjs).
// - CI iş akışları gevşetilmez (scripts/lib/workflows.mjs): `continue-on-error`, `|| true`, `if: false`,
//   Clippy'de `-D warnings` eksikliği, süzülen testler, silinen iş/komut, fork/PR'a açık yayın kapısı.
// Kullanım: npm run check:rules

import { readFileSync, readdirSync, statSync } from "node:fs";
import { join, relative, resolve, sep } from "node:path";
import { execFileSync } from "node:child_process";
import { localPackageProblems } from "./lib/localPackages.mjs";
import { modelPackageProblems } from "./lib/modelPackages.mjs";
import { networkProblems } from "./lib/network.mjs";
import { workflowProblems } from "./lib/workflows.mjs";

const ROOT = resolve(import.meta.dirname, "..");
// Depo içi yol her zaman "/" ile (Windows'ta da kurallar aynı adlarla eşleşsin).
const rel = (file) => relative(ROOT, file).split(sep).join("/");
const UNSAFE_ALLOWED = new Set(["src-tauri/src/audio/output/wasapi.rs"]);

function* walk(dir) {
  for (const entry of readdirSync(dir)) {
    if (entry === "node_modules" || entry === "target" || entry === "bindings") continue;
    const path = join(dir, entry);
    if (statSync(path).isDirectory()) yield* walk(path);
    else yield path;
  }
}

const problems = [];
const lineOf = (text, index) => text.slice(0, index).split("\n").length;

for (const file of walk(join(ROOT, "src-tauri"))) {
  if (!file.endsWith(".rs")) continue;
  const name = rel(file);
  const text = readFileSync(file, "utf8");
  for (const m of text.matchAll(/\b(?:allow|expect|warn)\s*\([^)\]]*\bunsafe_code\b/g)) {
    if (!UNSAFE_ALLOWED.has(name)) {
      problems.push(
        `${name}:${lineOf(text, m.index)}: unsafe yalnızca WASAPI çıkışında açılabilir`,
      );
    }
  }
  for (const m of text.matchAll(/#\[(?:ignore\s*\]|cfg_attr\([^\]]*\bignore\b(?!\s*=)[^\]]*\])/g)) {
    problems.push(
      `${name}:${lineOf(text, m.index)}: gerekçesiz #[ignore] (#[ignore = "neden"] yazın)`,
    );
  }
}

for (const dir of ["src", "scripts"]) {
  for (const file of walk(join(ROOT, dir))) {
    if (!/\.(ts|tsx|mjs)$/.test(file)) continue;
    const name = rel(file);
    if (name === "scripts/check-rules.mjs") continue; // kendi kalıpları
    const text = readFileSync(file, "utf8");
    const isTest = /\.test\.(ts|tsx|mjs)$/.test(file);
    if (isTest) {
      for (const m of text.matchAll(
        /\b(describe|it|test|bench)(?:\.\w+)*\.(skip|only|todo|skipIf|runIf)\b/g,
      )) {
        problems.push(`${name}:${lineOf(text, m.index)}: ${m[0]} — testler atlanmaz`);
      }
      for (const m of text.matchAll(/\b(xit|xdescribe|fit|fdescribe)\(/g)) {
        problems.push(`${name}:${lineOf(text, m.index)}: ${m[1]} — testler atlanmaz`);
      }
    } else if (/from "vitest"/.test(text) || /^\s*(describe|it|test)\(\s*["'`]/m.test(text)) {
      problems.push(
        `${name}: test içeriyor ama adı *.test.ts(x)/*.test.mjs değil (proje kuralı; başka adlar koşmayabilir)`,
      );
    }
  }
}

// Çevrimdışı: arayüzde uzak adres yok (yorumlar ve testler hariç): http(s), ws(s), ftp ve
// protokolsüz `//alan.adi/...` (CSS `url(//…)`, `src="//…"`).
const REMOTE =
  /\b(?:https?|wss?|ftp):\/\/|(?:url\(\s*["']?|(?:src|href)\s*=\s*["'])\/\/[\w.-]+\.[a-z]{2,}/i;
for (const file of [...walk(join(ROOT, "src")), join(ROOT, "index.html")]) {
  if (!/\.(ts|tsx|css|html)$/.test(file) || /\.test\./.test(file)) continue;
  const lines = readFileSync(file, "utf8").split("\n");
  lines.forEach((line, i) => {
    // Yorumlar atlanır; `https://` içindeki `//` yorum değildir (önünde `:` olan `//` kalır).
    const code = line.replace(/(^|[^:("'=])\/\/.*$/, "$1").replace(/^\s*\*.*$/, "");
    if (REMOTE.test(code)) {
      problems.push(`${rel(file)}:${i + 1}: uzak adres (program internete bağlanmaz)`);
    }
  });
}
// Çekirdekte ağ kodu (soket, HTTP istemcisi) yalnızca sözü internette arayan modülde; modül istemciyi dışarı
// açmaz ve onu yalnızca kullanıcının düğmesinin komutu çağırır. Proje sahibinin kararı (7 Kasım 2026):
// program internete yalnızca kullanıcı "Sözü internette ara"ya basınca ve yalnızca LRCLIB'e bağlanır.
// Kuralın kendisi scripts/lib/network.mjs (testleri network.test.mjs). Bütün src-tauri taranır: src,
// examples, tests, build.rs.
problems.push(
  ...networkProblems(
    [...walk(join(ROOT, "src-tauri"))]
      .filter((file) => file.endsWith(".rs"))
      .map((file) => ({ path: rel(file), text: readFileSync(file, "utf8") })),
  ),
);
const csp = JSON.parse(readFileSync(join(ROOT, "src-tauri/tauri.conf.json"), "utf8")).app.security
  .csp;
const remote =
  csp.match(/https?:\/\/[^\s;]+/g)?.filter((url) => url !== "http://ipc.localhost") ?? [];
if (remote.length > 0) problems.push(`tauri.conf.json CSP: uzak kaynak ${remote.join(", ")}`);
const cspTokens = new Set(csp.split(/[\s;]+/));
for (const unsafe of ["'unsafe-eval'", "'unsafe-inline'", "*", "https:", "http:"]) {
  if (cspTokens.has(unsafe)) problems.push(`tauri.conf.json CSP: ${unsafe} olamaz`);
}
for (const required of ["object-src 'none'", "base-uri 'none'", "frame-ancestors 'none'"]) {
  if (!csp.includes(required)) problems.push(`tauri.conf.json CSP: "${required}" eksik`);
}
// Arayüz programın kendi dosyalarını `fetch` ile okuyorsa (ör. Ayarlar > Lisanslar) CSP buna izin
// vermeli: `connect-src` `default-src`'ye geri düşmez; 'self' yoksa sürümde metin açılmaz.
const usesFetch = [...walk(join(ROOT, "src"))].some(
  (file) =>
    /\.(ts|tsx)$/.test(file) &&
    !/\.test\./.test(file) &&
    /\bfetch\(/.test(readFileSync(file, "utf8")),
);
const connectSrc = /connect-src([^;]*)/.exec(csp)?.[1] ?? "";
if (usesFetch && !connectSrc.split(/\s+/).includes("'self'")) {
  problems.push("tauri.conf.json CSP: arayüz fetch kullanıyor ama connect-src'de 'self' yok");
}

// İzinler en dar hâlinde: yeni bir Tauri izni (ör. dosya sistemi, kabuk, http) bilinçli eklenir.
// Arayüzün kullandıkları: olay dinleme (pencereye sürükle-bırak) ve dosya seçme penceresi.
// Kaydetme penceresini arayüz açamaz: yazılacak yolu çekirdek sorar (commands.rs ask_save_path).
const ALLOWED_PERMISSIONS = [
  "core:event:allow-listen",
  "core:event:allow-unlisten",
  "dialog:allow-open",
];
for (const file of readdirSync(join(ROOT, "src-tauri/capabilities"))) {
  const capability = JSON.parse(readFileSync(join(ROOT, "src-tauri/capabilities", file), "utf8"));
  for (const permission of capability.permissions ?? []) {
    const id = typeof permission === "string" ? permission : permission.identifier;
    if (!ALLOWED_PERMISSIONS.includes(id)) {
      problems.push(
        `src-tauri/capabilities/${file}: "${id}" izni listede yok (scripts/check-rules.mjs ALLOWED_PERMISSIONS; önce gerekçe)`,
      );
    }
  }
}

// Test sürümü sayfasındaki söz paketi programın beklediği dosya olmalı: iş akışının yazdığı SHA-256
// (sürüm notları) ve koruduğu ad, çekirdeğin denetlediği özetle aynı.
const workflow = readFileSync(join(ROOT, ".github/workflows/test-surumu.yml"), "utf8");
const modelSha = /pub const MODEL_SHA256: &str = "([0-9a-f]{64})"/.exec(
  readFileSync(join(ROOT, "src-tauri/src/analysis/lyrics_model.rs"), "utf8"),
)?.[1];
const packageSha = /^\s*PACKAGE_SHA256: ([0-9a-f]{64})$/m.exec(workflow)?.[1];
if (!modelSha || packageSha !== modelSha) {
  problems.push(
    `test-surumu.yml PACKAGE_SHA256 (${packageSha ?? "yok"}) lyrics_model.rs MODEL_SHA256 ile aynı değil (${modelSha ?? "yok"})`,
  );
}
if (!/\[ "\$name" != "\$PACKAGE_NAME" \]/.test(workflow)) {
  problems.push("test-surumu.yml: eski dosyalar silinirken söz paketi ($PACKAGE_NAME) korunmuyor");
}

// Ritim modeli kurulum dosyasına girer: iki kurulum derlemesi de modeli kaynak olarak ekler ve sonra
// kurulumdaki dosyanın programın beklediği dosya olduğunu denetler.
for (const file of ["ci.yml", "test-surumu.yml"]) {
  const text = readFileSync(join(ROOT, ".github/workflows", file), "utf8");
  const builds = text.match(/npm run tauri build\b.*$/gm) ?? [];
  if (
    builds.length === 0 ||
    builds.some((line) => !line.includes("--config src-tauri/tauri.ritim.conf.json"))
  ) {
    problems.push(
      `${file}: kurulum dosyası ritim modelisiz derleniyor (--config src-tauri/tauri.ritim.conf.json)`,
    );
  }
  if (
    !text.includes("scripts/ritim-modeli-denetle.sh src-tauri/target/release/ritim-modeli.onnx")
  ) {
    problems.push(
      `${file}: kurulumdaki ritim modeli denetlenmiyor (scripts/ritim-modeli-denetle.sh)`,
    );
  }
}

// Kulaklık paketi yalnızca sahibinin bilgisayarında: test-surumu Release'i dahil hiçbir iş akışı ve kurulum
// ayarı onu anamaz; gerçek paket dosyası depoya giremez. Kuralın kendisi scripts/lib/localPackages.mjs.
{
  const configs = [
    ...readdirSync(join(ROOT, ".github/workflows"))
      .filter((file) => /\.ya?ml$/.test(file))
      .map((file) => `.github/workflows/${file}`),
    ...readdirSync(join(ROOT, "src-tauri"))
      .filter((file) => /^tauri.*\.json$/.test(file))
      .map((file) => `src-tauri/${file}`),
  ].map((path) => ({ path, text: readFileSync(join(ROOT, path), "utf8") }));
  const SKIP = new Set([".git", "node_modules", "target", "dist", "coverage"]);
  const files = [];
  const collect = (dir) => {
    for (const entry of readdirSync(dir)) {
      if (SKIP.has(entry)) continue;
      const path = join(dir, entry);
      if (statSync(path).isDirectory()) collect(path);
      else files.push(rel(path));
    }
  };
  collect(ROOT);
  problems.push(...localPackageProblems({ configs, files }));
}

// CI iş akışları gevşetilemez: hatayı yutan kalıp, süzülen test, silinen iş/komut, açık yayın kapısı yok.
// Kuralın kendisi scripts/lib/workflows.mjs (testleri workflows.test.mjs).
const workflowsDir = join(ROOT, ".github/workflows");
problems.push(
  ...workflowProblems(
    readdirSync(workflowsDir)
      .filter((file) => file.endsWith(".yml"))
      .map((file) => ({
        path: `.github/workflows/${file}`,
        text: readFileSync(join(workflowsDir, file), "utf8"),
      })),
  ),
);

// Yerel model paketleri (ton, davul) iş akışlarına, kurulum dosyasına ve depoya girmez.
const readAll = (dir, filter) =>
  readdirSync(join(ROOT, dir))
    .filter(filter)
    .map((file) => ({ path: `${dir}/${file}`, text: readFileSync(join(ROOT, dir, file), "utf8") }));
problems.push(
  ...modelPackageProblems(
    readAll(".github/workflows", (file) => file.endsWith(".yml")),
    readAll("src-tauri", (file) => /^tauri.*\.json$/.test(file)),
    execFileSync("git", ["ls-files"], { cwd: ROOT, encoding: "utf8" }).split("\n").filter(Boolean),
  ),
);

if (problems.length > 0) {
  console.error(`Kural ihlali:\n  ${problems.join("\n  ")}`);
  process.exit(1);
}
console.log(
  "Kural denetimi tamam: unsafe yalnızca WASAPI'de, atlanan test yok, test adları doğru, " +
    "arayüzde uzak adres yok, ağ kodu yalnızca söz aramasında, CSP sıkı, söz paketi test sürümünde korunuyor, ritim modeli kurulumda, kulaklık paketi yayında ve depoda yok, ton ve davul paketleri dağıtımda yok, CI iş akışları gevşetilmemiş.",
);
