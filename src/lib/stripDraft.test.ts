import { afterEach, describe, expect, it } from "vitest";
import {
  DROP_STRONG,
  energyArea,
  energyAt,
  parseStripStyle,
  parseDropEffect,
  loadStripStyle,
  loadDropEffect,
  saveStripLook,
  isGlStyle,
  STRIP_STYLES,
  DROP_EFFECTS,
  resampleEnergy,
  sectionRoles,
  shownRoles,
  stringPath,
  stringRing,
  stripDetail,
  tipDetail,
  type StripInput,
} from "./stripDraft";
import { DROP_CONFIDENCE_MIN } from "./songMap";

const map = (over: Partial<StripInput> = {}): StripInput => ({
  sections: [
    { start: 0, end: 30, energy: 0.2, label: 0 },
    { start: 30, end: 90, energy: 0.9, label: 1 },
    { start: 90, end: 120, energy: 0.5, label: 2 },
    { start: 120, end: 180, energy: 0.95, label: 1 },
    { start: 180, end: 200, energy: 0.25, label: 0 },
  ],
  drops: [30, 100, 120, 150],
  dropConfidence: [0.95, 0.3, 0.7, 0.6],
  energy: Array.from({ length: 200 }, (_, t) => (t < 30 ? 0.2 : 0.8)),
  downbeats: Array.from({ length: 100 }, (_, i) => 0.5 + i * 2),
  meterConfidence: 0.9,
  ...over,
});

describe("şeridin görünümü (Ayarlar)", () => {
  afterEach(() => window.localStorage.clear());

  it("sekiz görünüm tanınır; geri kalan her şey varsayılan (Klasik)", () => {
    for (const id of ["klasik", "a", "b", "c", "d", "e", "f", "g"])
      expect(parseStripStyle(id)).toBe(id);
    expect(parseStripStyle(" B ")).toBe("b");
    for (const v of [null, undefined, "", "h", "ab"]) expect(parseStripStyle(v)).toBe("klasik");
    expect(STRIP_STYLES.map((s) => s.id)).toEqual(["klasik", "a", "b", "c", "d", "e", "f", "g"]);
  });

  it("drop efekti: ışık patlaması, şimşek, süpernova; bilinmeyen ışık patlaması", () => {
    expect(DROP_EFFECTS.map((e) => e.id)).toEqual(["isik", "simsek", "supernova"]);
    expect(parseDropEffect("simsek")).toBe("simsek");
    expect(parseDropEffect("x")).toBe("isik");
  });

  it("seçim saklanır; eski geliştirme bayrağı ilk açılışta okunur", () => {
    expect(loadStripStyle()).toBe("klasik");
    window.localStorage.setItem("lyraska.dev.serit", "f");
    expect(loadStripStyle()).toBe("f");
    saveStripLook("g", "supernova");
    expect(loadStripStyle()).toBe("g");
    expect(loadDropEffect()).toBe("supernova");
  });

  it("drop efekti yalnızca WebGL2 görünümlerinde", () => {
    expect(["d", "e", "f", "g"].every((s) => isGlStyle(parseStripStyle(s)))).toBe(true);
    expect(["klasik", "a", "b", "c"].some((s) => isGlStyle(parseStripStyle(s)))).toBe(false);
  });
});

describe("resampleEnergy ve energyAt", () => {
  it("kovalara ortalamayla iner, değerler 0..1 içinde kalır", () => {
    const out = resampleEnergy(
      Array.from({ length: 2000 }, (_, i) => (i % 2 ? 2 : -1)),
      100,
    );
    expect(out).toHaveLength(100);
    for (const v of out) expect(v).toBeCloseTo(0.5, 5);
  });

  it("kısa diziyi çoğaltmaz; boş dizi boş", () => {
    expect(resampleEnergy([0.2, 0.4, 0.6], 600)).toHaveLength(3);
    expect(resampleEnergy([])).toEqual([]);
  });

  it("ara noktada doğrusal ara değer verir", () => {
    expect(energyAt([0, 1], 0.25)).toBeCloseTo(0.25);
    expect(energyAt([0, 1], 2)).toBe(1);
    expect(energyAt([], 0.5)).toBe(0);
  });
});

describe("sectionRoles", () => {
  it("sakin baş giriş, sakin son son, tekrar eden en yüksek bölüm nakarat, tek ara bölüm köprü", () => {
    expect(sectionRoles(map().sections)).toEqual(["Giriş", "Nakarat", "Köprü", "Nakarat", "Son"]);
  });

  it("tekrar eden ama daha sakin bölüm kıtadır", () => {
    const roles = sectionRoles([
      { energy: 0.9, label: 1 },
      { energy: 0.6, label: 0 },
      { energy: 0.9, label: 1 },
      { energy: 0.6, label: 0 },
      { energy: 0.9, label: 1 },
    ]);
    expect(roles).toEqual(["Nakarat", "Kıta", "Nakarat", "Kıta", "Nakarat"]);
  });

  it("aynı ad art arda yazılmaz, dar bölüm yazılmaz", () => {
    const sections = [
      { width: 0.2, role: "Giriş" as const },
      { width: 0.2, role: "Nakarat" as const },
      { width: 0.2, role: "Nakarat" as const },
      { width: 0.01, role: "Köprü" as const },
      { width: 0.2, role: "Kıta" as const },
    ];
    expect(shownRoles(sections)).toEqual([0, 1, 4]);
  });
});

describe("stripDetail", () => {
  it("zayıf drop hiç yoktur; güçlü ve normal güvene göre ayrılır", () => {
    const detail = stripDetail(map(), 200)!;
    expect(detail.drops.map((d) => [d.x * 200, d.tier])).toEqual([
      [30, "strong"],
      [120, "normal"],
      [150, "normal"],
    ]);
    for (const d of detail.drops) expect(d.confidence).toBeGreaterThanOrEqual(DROP_CONFIDENCE_MIN);
    expect(detail.drops[0]!.confidence).toBeGreaterThanOrEqual(DROP_STRONG);
  });

  it("güveni kayıtlı olmayan drop (eski analiz) gösterilmez", () => {
    expect(stripDetail(map({ dropConfidence: undefined }), 200)!.drops).toEqual([]);
  });

  it("ölçü güveni düşükse ölçü noktası yok", () => {
    const detail = stripDetail(map({ meterConfidence: 0.2 }), 200)!;
    expect(detail.bars).toEqual([]);
    expect(detail.downbeats).toEqual([]);
  });

  it("cümle başları her bölümün başından sekizer ölçüdür", () => {
    const detail = stripDetail(map(), 200)!;
    const phrases = detail.bars.filter((b) => b.level === 2).map((b) => Math.round(b.x * 200));
    // Bölüm başları 0, 30, 90, 120, 180 sn; ölçü 2 sn: cümle 16 sn.
    expect(phrases).toEqual([1, 17, 31, 47, 63, 79, 91, 107, 121, 137, 153, 169, 181, 197]);
  });

  it("saniyede bir enerji yoksa bölümlerin enerjisinden basamaklı eğri", () => {
    const detail = stripDetail(map({ energy: [] }), 200)!;
    expect(detail.energy.length).toBeGreaterThan(100);
    expect(energyAt(detail.energy, 0.05)).toBeCloseTo(0.2, 1);
    expect(energyAt(detail.energy, 0.3)).toBeCloseTo(0.9, 1);
  });

  it("süre bilinmiyorsa yok", () => {
    expect(stripDetail(map(), 0)).toBeNull();
    expect(stripDetail(map(), Number.NaN)).toBeNull();
  });
});

describe("stringRing (tel titreşimi)", () => {
  const beats = [10, 12, 14];
  it("ölçü başında 1, sonra söner", () => {
    expect(stringRing(12, beats, false)).toBeCloseTo(1);
    expect(stringRing(12.5, beats, false)).toBeLessThan(0.15);
    expect(stringRing(9, beats, false)).toBe(0);
  });

  it("güvenli modda ve 'animasyonları azalt'ta tel hiç titremez", () => {
    for (let t = 9; t < 15; t += 0.01) expect(stringRing(t, beats, true)).toBe(0);
  });

  it("titreşen tel uçlarında sabittir", () => {
    const d = stringPath(500, 38, { half: 30, amp: 4, phase: Math.PI / 2, steps: 4 });
    expect(d).toBe("M470,38 L485,40.83 L500,42 L515,40.83 L530,38");
  });
});

describe("energyArea", () => {
  it("alanın tabanı kapalı, aynada orta çizginin iki yanına simetrik", () => {
    expect(energyArea([0, 1], { height: 50, floor: 40, top: 0 })).toBe(
      "M0,50 L0,40 L1000,0 L1000,50 Z",
    );
    expect(energyArea([1, 1], { height: 50, floor: 20, top: 5, mirror: true })).toBe(
      "M0,5 L1000,5 L1000,35 L0,35 Z",
    );
  });
});

describe("tipDetail", () => {
  it("bölümün adı, yakında drop varsa güveniyle", () => {
    const detail = stripDetail(map(), 200)!;
    expect(tipDetail(detail, 30.5 / 200)).toBe("Nakarat · güçlü drop");
    expect(tipDetail(detail, 121 / 200)).toBe("Nakarat · drop");
    expect(tipDetail(detail, 60 / 200)).toBe("Nakarat");
    // 100. saniyedeki zayıf aday ipucunda da drop değildir.
    expect(tipDetail(detail, 100 / 200)).toBe("Köprü");
  });
});
