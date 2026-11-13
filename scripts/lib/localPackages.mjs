// Yerel paketler herkese açık hiçbir yere konmaz (scripts/check-rules.mjs kullanır; testleri
// localPackages.test.mjs).
//
// Kulaklık paketi (AutoEq'in hazır profilleri) lisansı belirsiz veridir: yalnızca proje sahibinin
// bilgisayarında kurulur (CLAUDE.md "Yerel model paketleri"; docs/LISANSLAR.md). Bu yüzden:
// - yayın iş akışları (.github/workflows; test-surumu Release'i dahil) ve kurulum ayarları
//   (src-tauri/tauri*.conf.json, kurulum dosyasına giren kaynaklar) paketin adını, AutoEq'i ya da
//   ParametricEQ dosyalarını anamaz;
// - depoda gerçek paket dosyası (kulaklik-paketi.json) ve test verisi dışında ParametricEQ dosyası olamaz
//   (src-tauri/tests/data/kulaklik-paketi/ özgün, uydurma deneme ağacıdır).

const FORBIDDEN = /kulakl[ıi]k[-_ ]?paket|autoeq|parametriceq/i;
const TEST_DATA = "src-tauri/tests/data/kulaklik-paketi/";

/**
 * @param {{ configs: { path: string, text: string }[], files: string[] }} input
 *   configs: iş akışları ve kurulum ayarları (metinleriyle); files: depodaki dosya yolları ("/" ile).
 * @returns {string[]} sorunlar
 */
export function localPackageProblems({ configs, files }) {
  const problems = [];
  for (const { path, text } of configs) {
    const lines = text.split("\n");
    const at = lines.findIndex((line) => FORBIDDEN.test(line));
    if (at >= 0) {
      problems.push(
        `${path}:${at + 1}: kulaklık paketi (AutoEq profilleri) yayına ya da kuruluma giremez (yerel paket)`,
      );
    }
  }
  for (const file of files) {
    const name = file.split("/").pop() ?? file;
    if (/^kulakl[ıi]k-paketi\.json$/i.test(name)) {
      problems.push(`${file}: gerçek kulaklık paketi depoya giremez (yerel paket)`);
    } else if (/parametriceq\.txt$/i.test(name) && !file.startsWith(TEST_DATA)) {
      problems.push(`${file}: AutoEq profili depoya giremez (yalnızca ${TEST_DATA} deneme ağacı)`);
    }
  }
  return problems;
}
