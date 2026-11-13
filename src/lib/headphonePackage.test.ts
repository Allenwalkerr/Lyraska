import { describe, expect, it } from "vitest";
import type { HeadphonePreset } from "./bindings/HeadphonePreset";
import { installNotice, presetSource } from "./headphonePackage";

const preset = (over: Partial<HeadphonePreset>): HeadphonePreset => ({
  id: 0,
  name: "Deneme Akustik HD 100",
  source: "oratory1990",
  rig: "",
  form: "over-ear",
  target: "Harman kulak üstü 2018",
  recommended: true,
  ...over,
});

describe("presetSource", () => {
  it("kaynak, hedef ve öneri", () => {
    expect(presetSource(preset({}))).toBe("oratory1990 / Harman kulak üstü 2018 · önerilen");
  });

  it("düzenek parantezde; önerilmeyen ve hedefi bilinmeyen", () => {
    expect(
      presetSource(preset({ source: "crinacle", rig: "GRAS 43AG-7", recommended: false })),
    ).toBe("crinacle (GRAS 43AG-7) / Harman kulak üstü 2018");
    expect(presetSource(preset({ source: "X", target: null, recommended: false }))).toBe("X");
  });
});

describe("installNotice", () => {
  const info = { installed: true, profiles: 8850, sourceCommit: null, skipped: 0, problem: null };

  it("profil sayısı Türkçe basamak ayırıcıyla", () => {
    expect(installNotice(info)).toBe("Kulaklık paketi kuruldu: 8.850 profil.");
  });

  it("atlanan profiller bildirilir", () => {
    expect(installNotice({ ...info, skipped: 2 })).toBe(
      "Kulaklık paketi kuruldu: 8.850 profil (2 profil okunamadığı için atlandı).",
    );
  });
});
