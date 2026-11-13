// Yerel model paketleri (ton, davul; CLAUDE.md "Yerel model paketleri"): ticari olmayan lisanslı ağırlıklar ve onlardan türeyen ONNX
// yalnızca kullanıcının bilgisayarında durur; depoya, kurulum dosyasına, CI'ya ve herkese açık sürüme (Release) asla
// girmez. Bu kural (scripts/check-rules.mjs kullanır; testleri modelPackages.test.mjs):
//
// - Hiçbir iş akışı paketin model dosyasını, ağırlıklarını ya da hazırlama betiğini anmaz (indirmez, üretmez, yüklemez).
// - Kurulum yapılandırmaları (`src-tauri/tauri*.json`) paketin dosyalarını kaynak (`resources`) olarak eklemez.
// - Depoda paketin model ya da ağırlık dosyası yoktur (`git ls-files` listesi).

/** Yerel paketler: adı, iş akışında ve kurulumda geçmemesi gereken izler, depoda olmaması gereken dosyalar. */
export const LOCAL_PACKAGES = [
  {
    name: "Ton paketi",
    marks: ["ton-modeli.onnx", "key_cnn.pkl", "ton-modeli/hazirla", "ton-modeli/onnx_cevir"],
    files: [/(^|\/)ton-modeli\.onnx$/, /(^|\/)key_cnn\.pkl$/],
  },
  {
    name: "Davul paketi",
    marks: [
      "davul-modeli.onnx",
      "Frame_RNN_adtofAll",
      "MZehren/ADTOF",
      "davul-modeli/hazirla",
      "davul-modeli/onnx_cevir",
    ],
    files: [/(^|\/)davul-modeli\.onnx$/, /Frame_RNN_adtofAll_0\.(index|data-\d+-of-\d+)$/],
  },
];

/**
 * @param {{path: string, text: string}[]} workflows `.github/workflows/*.yml`
 * @param {{path: string, text: string}[]} bundles `src-tauri/tauri*.json`
 * @param {string[]} tracked depodaki dosyalar (`git ls-files`)
 * @returns {string[]} sorunlar
 */
export function modelPackageProblems(workflows, bundles, tracked) {
  const problems = [];
  const resources = [];
  for (const { path, text } of bundles) {
    try {
      resources.push({ path, text: JSON.stringify(JSON.parse(text)?.bundle?.resources ?? {}) });
    } catch {
      problems.push(`${path}: JSON okunamadı`);
    }
  }
  for (const pkg of LOCAL_PACKAGES) {
    for (const { path, text } of workflows) {
      for (const mark of pkg.marks) {
        if (text.includes(mark)) {
          problems.push(
            `${path}: ${pkg.name} iş akışına girmez ("${mark}"; yalnızca kullanıcının bilgisayarında)`,
          );
        }
      }
    }
    for (const { path, text } of resources) {
      for (const mark of pkg.marks) {
        if (text.includes(mark)) {
          problems.push(`${path}: ${pkg.name} kurulum dosyasına girmez ("${mark}")`);
        }
      }
    }
    for (const file of tracked) {
      if (pkg.files.some((re) => re.test(file))) {
        problems.push(`${file}: ${pkg.name}nin model dosyası depoya girmez`);
      }
    }
  }
  return problems;
}
