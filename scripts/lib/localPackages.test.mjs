import { describe, expect, it } from "vitest";
import { localPackageProblems } from "./localPackages.mjs";

describe("yerel paketler yayına girmez", () => {
  it("temiz iş akışı ve kurulum ayarı geçer", () => {
    expect(
      localPackageProblems({
        configs: [
          { path: ".github/workflows/test-surumu.yml", text: "run: npm run tauri build" },
          { path: "src-tauri/tauri.conf.json", text: '{"bundle":{"resources":["ritim.onnx"]}}' },
        ],
        files: ["src-tauri/tests/data/kulaklik-paketi/results/x/y/z/z ParametricEQ.txt"],
      }),
    ).toEqual([]);
  });

  it("Release'e ya da kuruluma kulaklık paketi eklemek yakalanır", () => {
    const configs = [
      { path: ".github/workflows/test-surumu.yml", text: "files: kulaklik-paketi.json" },
      { path: ".github/workflows/ci.yml", text: "gh release upload Kulaklık paketi" },
      { path: ".github/workflows/x.yml", text: "curl https://github.com/jaakkopasanen/AutoEq" },
      { path: "src-tauri/tauri.conf.json", text: '{"resources":["AutoEq/results"]}' },
      { path: "src-tauri/tauri.ritim.conf.json", text: '"x ParametricEQ.txt"' },
      { path: ".github/workflows/y.yml", text: "kulaklik_paketi" },
    ];
    const problems = localPackageProblems({ configs, files: [] });
    expect(problems).toHaveLength(configs.length);
    expect(problems[0]).toMatch(/test-surumu\.yml:1/);
  });

  it("gerçek paket dosyası ve test verisi dışında AutoEq profili depoya giremez", () => {
    const problems = localPackageProblems({
      configs: [],
      files: [
        "kulaklik-paketi.json",
        "docs/Kulaklik-Paketi.JSON",
        "public/autoeq/Sennheiser HD 650 ParametricEQ.txt",
        "src-tauri/tests/data/kulaklik-paketi/results/a/b/c/c ParametricEQ.txt",
      ],
    });
    expect(problems).toHaveLength(3);
  });
});
