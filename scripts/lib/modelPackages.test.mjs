import { describe, expect, it } from "vitest";
import { modelPackageProblems } from "./modelPackages.mjs";

const file = (path, text) => ({ path, text });
const workflow = file(".github/workflows/ci.yml", "jobs:\n  a:\n    steps:\n      - run: npm ci\n");
const bundle = file(
  "src-tauri/tauri.ritim.conf.json",
  JSON.stringify({
    bundle: { resources: { "ritim-modeli/ritim-modeli.onnx": "ritim-modeli.onnx" } },
  }),
);
const tracked = [
  "src-tauri/davul-modeli/hazirla.ps1",
  "src-tauri/tests/data/davul-modeli/deneme.onnx",
];

describe("yerel paket kuralı", () => {
  it("temiz iş akışı, ritim modelli kurulum ve hazırlama betikleri sorun değil", () => {
    expect(modelPackageProblems([workflow], [bundle], tracked)).toEqual([]);
  });

  it("iş akışında davul ya da ton paketinin izi yakalanır", () => {
    const bad = [
      file(
        ".github/workflows/test-surumu.yml",
        "run: python src-tauri/davul-modeli/hazirla.py out",
      ),
      file(".github/workflows/ci.yml", "run: curl -L https://github.com/MZehren/ADTOF/raw/x/a"),
      file(".github/workflows/x.yml", "files: dist/davul-modeli.onnx"),
      file(".github/workflows/y.yml", "path: ton-modeli.onnx"),
      // Klasöre girip betiği çalıştırmak da (bağımsız incelemenin bulduğu kaçış).
      file(".github/workflows/z.yml", "run: cd src-tauri/davul-modeli && python hazirla.py out"),
      file(".github/workflows/w.yml", "run: cd src-tauri/ton-modeli && python hazirla.py out"),
    ];
    const problems = modelPackageProblems(bad, [bundle], []);
    expect(problems).toHaveLength(6);
    expect(problems.join("\n")).toMatch(/z\.yml: Davul paketi/);
    expect(problems.join("\n")).toMatch(/w\.yml: Ton paketi/);
    expect(problems.join("\n")).toMatch(/test-surumu\.yml: Davul paketi/);
    expect(problems.join("\n")).toMatch(/y\.yml: Ton paketi/);
  });

  it("kurulum dosyasına eklenen paket yakalanır", () => {
    const bad = file(
      "src-tauri/tauri.conf.json",
      JSON.stringify({ bundle: { resources: { "x/davul-modeli.onnx": "davul-modeli.onnx" } } }),
    );
    expect(modelPackageProblems([], [bad], [])).toEqual([
      'src-tauri/tauri.conf.json: Davul paketi kurulum dosyasına girmez ("davul-modeli")',
    ]);
    expect(modelPackageProblems([], [file("a.json", "{")], [])).toEqual(["a.json: JSON okunamadı"]);
  });

  it("depoya giren model ya da ağırlık dosyası yakalanır", () => {
    const problems = modelPackageProblems(
      [],
      [],
      [
        "src-tauri/davul-modeli/davul-modeli.onnx",
        "veri/Frame_RNN_adtofAll_0.data-00000-of-00001",
        "Frame_RNN_adtofAll_0.index",
        "src-tauri/ton-modeli/key_cnn.pkl",
      ],
    );
    expect(problems).toHaveLength(4);
  });
});
