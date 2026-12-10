import { describe, expect, it } from "vitest";
import { scenesNeeded } from "./sceneInputs.mjs";

const pr = (files) => scenesNeeded({ event: "pull_request", files });

describe("sahne denetimi bu PR'da gerekli mi", () => {
  it("PR dışında (main'e push, elle başlatma) her zaman çalışır", () => {
    for (const event of ["push", "workflow_dispatch", "", undefined]) {
      expect(scenesNeeded({ event, files: ["docs/ROADMAP.md"] }).needed).toBe(true);
    }
  });

  it("değişen dosyalar bilinmiyorsa (boş liste, okunamadı) çalışır", () => {
    expect(pr(null).needed).toBe(true);
    expect(pr([]).needed).toBe(true);
  });

  it("arayüze ve denetimin kendisine dokunan PR'da çalışır", () => {
    for (const file of [
      "src/components/PhotoScene.tsx",
      "src/lib/bindings/VisualFrame.ts",
      "src/styles/global.css",
      "public/lisanslar/UCUNCU-TARAF.txt",
      "index.html",
      "package.json",
      "package-lock.json",
      ".nvmrc",
      "vite.config.ts",
      "tsconfig.json",
      "scripts/check-scenes.mjs",
      "scripts/lib/clickProbe.mjs",
      "scripts/lib/sceneInputs.mjs",
      "scripts/sahne-gerekli.mjs",
      "src-tauri/tauri.conf.json",
      "src-tauri/tests/data/milkdrop/lyraska-golge.json",
      ".github/workflows/ci.yml",
    ]) {
      const r = pr(["docs/ROADMAP.md", file]);
      expect(r.needed, file).toBe(true);
      expect(r.reason).toContain(file);
    }
  });

  it("yalnızca çekirdek, belge ya da başka iş akışı değişince atlanır", () => {
    const r = pr([
      "src-tauri/src/audio/limiter.rs",
      "src-tauri/Cargo.toml",
      "src-tauri/Cargo.lock",
      "src-tauri/tauri.ritim.conf.json",
      "src-tauri/tests/data/kulaklik-paketi/x.json",
      "docs/devlog/2026-12-04.md",
      "CLAUDE.md",
      "scripts/ritim-modeli.sh",
      ".github/workflows/test-surumu.yml",
    ]);
    expect(r.needed).toBe(false);
  });

  it("yalnızca test dosyaları değişince atlanır (derlenmiş arayüze girmezler)", () => {
    const r = pr([
      "src/lib/autoDj.test.ts",
      "src/components/AutoDjPanel.test.tsx",
      "scripts/lib/audio.test.mjs",
      "docs/ROADMAP.md",
    ]);
    expect(r.needed).toBe(false);
  });

  it("test dosyasının yanında gerçek bir arayüz dosyası değişirse çalışır", () => {
    const r = pr(["src/lib/autoDj.test.ts", "src/lib/autoDj.ts"]);
    expect(r.needed).toBe(true);
    expect(r.reason).toContain("src/lib/autoDj.ts");
  });

  it("adında yalnızca 'test' geçen gerçek dosya atlatmaz", () => {
    for (const file of ["src/lib/testHelpers.ts", "src/lib/abTest.ts", "src/test.tsx"]) {
      expect(pr([file]).needed, file).toBe(true);
    }
  });

  it("benzer adlar yanıltmaz", () => {
    expect(pr(["docs/src/a.md", "src-tauri/src/lib.rs", "xindex.html"]).needed).toBe(false);
  });
});
