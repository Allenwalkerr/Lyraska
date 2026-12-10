// Sahne denetimi (scripts/check-scenes.mjs) bu PR'da gerekli mi? (proje sahibinin kararı, 5 Aralık 2026)
//
// Denetim yalnızca derlenmiş arayüzü gerçek tarayıcıda açar; Rust çekirdeğini çalıştırmaz. Sonucunu yalnızca
// aşağıdaki dosyalar değiştirebilir. PR bunlardan hiçbirine dokunmuyorsa üç Windows parçası atlanır.
// main'e push ve elle başlatma her zaman tam çalışır (test sürümü ancak yeşil CI'dan derlenir). Değişen
// dosyalar bilinmiyorsa da çalışır: şüphede denetim atlanmaz.
//
// Listeye girenler (denetimin okuduğu her şey):
// - arayüz: src/ (Rust'tan üretilen bindings dahil), public/, index.html
// - derleme: package.json, package-lock.json (playwright-core dahil), .nvmrc, vite.config.ts, tsconfig*.json
// - denetimin kendisi: scripts/check-scenes.mjs, scripts/lib/ (yardımcıları), scripts/sahne-gerekli.mjs
// - programın CSP'si: src-tauri/tauri.conf.json
// - MilkDrop deneme presetleri: src-tauri/tests/data/milkdrop/ (Rust'ın çevirisi değişirse
//   `milkdrop::tests::ornek_gorsel_beklenen_jsona_cevrilir` bu dosyaların yenilenmesini zorunlu kılar)
// - iş akışının kendisi: .github/workflows/ci.yml
//
// Test dosyaları (`*.test.ts`, `*.test.tsx`, `*.test.mjs` …) listede olsa da sayılmaz: Vite yalnızca programın
// içe aktardığı dosyaları derler, denetim de test dosyası çalıştırmaz. Yalnızca test değişen PR'da üç parça atlanır.

const TEST_FILE = /\.test\.[cm]?[jt]sx?$/;

const SCENE_INPUTS = [
  /^src\//,
  /^public\//,
  /^index\.html$/,
  /^package(-lock)?\.json$/,
  /^\.nvmrc$/,
  /^vite\.config\.[cm]?[jt]s$/,
  /^tsconfig[^/]*\.json$/,
  /^scripts\/check-scenes\.mjs$/,
  /^scripts\/lib\//,
  /^scripts\/sahne-gerekli\.mjs$/,
  /^src-tauri\/tauri\.conf\.json$/,
  /^src-tauri\/tests\/data\/milkdrop\//,
  /^\.github\/workflows\/ci\.yml$/,
];

/**
 * `event`: github.event_name; `files`: PR'ın değiştirdiği dosyalar (depo köküne göre) ya da bilinmiyorsa null.
 * Döner: { needed, reason }.
 */
export function scenesNeeded({ event, files }) {
  if (event !== "pull_request") {
    return { needed: true, reason: `olay '${event ?? ""}': PR değil, her zaman çalışır` };
  }
  if (!Array.isArray(files) || files.length === 0) {
    return { needed: true, reason: "değişen dosyalar bilinmiyor: çalışır" };
  }
  const hit = files.find((f) => !TEST_FILE.test(f) && SCENE_INPUTS.some((re) => re.test(f)));
  if (hit) return { needed: true, reason: `${hit} değişti` };
  return { needed: false, reason: `${files.length} dosyanın hiçbiri sahneleri etkilemiyor` };
}
