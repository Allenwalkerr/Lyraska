import { describe, expect, it } from "vitest";
import type { DjCurve, DjSet, DjStep } from "./backend";
// Çekirdeğin `curve_target`'ından üretilen tablo (`auto_dj/tests.rs`); elle düzenlenmez.
import curveTable from "./bindings/DjCurveTargets.json";
import {
  DEFAULT_OPTIONS,
  POOL_KINDS,
  buildReplaceRequest,
  buildRequest,
  curvePoints,
  choiceLabel,
  curveTarget,
  defaultPool,
  focusAfterResult,
  poolProblem,
  repairPool,
  setSummary,
  sortedAlbums,
  sortedChoices,
  stepKeyText,
  stepRefs,
  toggleLock,
} from "./autoDj";

function step(position: number, locked = false): DjStep {
  return {
    position,
    path: `/m/${position}.flac`,
    title: `Şarkı ${position}`,
    artist: "Sanatçı",
    bpm: 120,
    key: "8A",
    durationSecs: 200,
    explanation: "neden",
    locked,
    hardPair: false,
    discovery: false,
  };
}

function set(steps: DjStep[]): DjSet {
  return { seed: 1, steps, totalSecs: 2890, hardPairs: 2, notes: [] };
}

describe("Otomatik DJ yardımcıları", () => {
  it("eğri değerleri çekirdekteki formülle aynı", () => {
    expect(curveTarget("singlePeak", 0.75)).toBeCloseTo(0.9);
    expect(curveTarget("singlePeak", 1)).toBeCloseTo(0.4);
    expect(curveTarget("rising", 0)).toBeCloseTo(0.25);
    expect(curveTarget("flat", 0.3)).toBe(0.55);
    expect(curveTarget("peakMiddle", 0.5)).toBeCloseTo(0.9);
    expect(curveTarget("wave", 0)).toBeCloseTo(0.25);
  });

  it("eğri tablosu çekirdekten üretilenle birebir aynı (formül kayarsa düşer)", () => {
    const table = curveTable as {
      positions: number[];
      curves: { curve: DjCurve; targets: number[] }[];
    };
    expect(table.curves.map((c) => c.curve).sort()).toEqual([
      "flat",
      "peakMiddle",
      "rising",
      "singlePeak",
      "wave",
    ]);
    for (const { curve, targets } of table.curves) {
      expect(targets).toHaveLength(table.positions.length);
      table.positions.forEach((x, i) => {
        expect(Math.abs(curveTarget(curve, x) - targets[i]!)).toBeLessThan(1e-12);
      });
    }
  });

  it("önizleme çizgisi kutunun içinde kalır", () => {
    const pts = curvePoints("wave", 100, 30).split(" ");
    expect(pts).toHaveLength(41);
    for (const p of pts) {
      const [x, y] = p.split(",").map(Number);
      expect(x).toBeGreaterThanOrEqual(0);
      expect(x).toBeLessThanOrEqual(100);
      expect(y).toBeGreaterThanOrEqual(0);
      expect(y).toBeLessThanOrEqual(30);
    }
  });

  it("istek: şarkı sayısı ya da süre, keşif oranı 0..1", () => {
    const a = buildRequest({ ...DEFAULT_OPTIONS, tracks: 9, explorationPct: 20 }, null, null);
    expect(a).toMatchObject({
      tracks: 9,
      minutes: null,
      exploration: 0.2,
      start: null,
      seed: null,
      pool: { kind: "library" },
    });
    const b = buildRequest({ ...DEFAULT_OPTIONS, lengthMode: "minutes", minutes: 45 }, null, null);
    expect(b).toMatchObject({ tracks: null, minutes: 45 });
  });

  it("istek: havuz olduğu gibi gider, değiştirme isteği de aynı havuzu taşır", () => {
    const pool = { kind: "album", album: "Gece", artist: "Ay Işığı" } as const;
    expect(buildRequest({ ...DEFAULT_OPTIONS, pool }, null, null).pool).toEqual(pool);
    expect(buildReplaceRequest({ ...DEFAULT_OPTIONS, pool }).pool).toEqual(pool);
  });

  it("istek: çalan şarkıdan başla yalnızca çalan şarkı varken", () => {
    const o = { ...DEFAULT_OPTIONS, start: "current" as const };
    expect(buildRequest(o, "/c.flac", null).start).toBe("/c.flac");
    expect(buildRequest(o, null, null).start).toBeNull();
  });

  it("istek: kütüphaneden seçilen şarkıdan başla; seçilmediyse seçici seçer", () => {
    const chosen = { ...DEFAULT_OPTIONS, start: "chosen" as const, startPath: "/s.flac" };
    expect(buildRequest(chosen, "/c.flac", null).start).toBe("/s.flac");
    expect(buildRequest({ ...chosen, startPath: null }, "/c.flac", null).start).toBeNull();
    // Seçici kipinde ne çalan ne seçilen şarkı gönderilir.
    const auto = { ...DEFAULT_OPTIONS, startPath: "/s.flac" };
    expect(auto.start).toBe("auto");
    expect(buildRequest(auto, "/c.flac", null).start).toBeNull();
  });

  it("istek: kilitli adımlar korunur; çalan şarkıdan başlanıyorsa ilk sıradaki eski kilit atılır", () => {
    const previous = set([step(0, true), step(1), step(2, true)]);
    const plain = buildRequest(DEFAULT_OPTIONS, null, previous);
    expect(plain.locks.map((l) => l.position)).toEqual([0, 2]);
    const fromCurrent = buildRequest({ ...DEFAULT_OPTIONS, start: "current" }, "/c.flac", previous);
    expect(fromCurrent.locks.map((l) => l.position)).toEqual([2]);
    const fromChosen = buildRequest(
      { ...DEFAULT_OPTIONS, start: "chosen", startPath: "/s.flac" },
      null,
      previous,
    );
    expect(fromChosen.locks.map((l) => l.position)).toEqual([2]);
  });

  it("kilidi çevirir, adım listesi ve özet", () => {
    const s = set([step(0), step(1)]);
    const locked = toggleLock(s, 1);
    expect(locked.steps[1]!.locked).toBe(true);
    expect(s.steps[1]!.locked).toBe(false);
    expect(stepRefs(locked)).toEqual([
      { path: "/m/0.flac", locked: false, discovery: false },
      { path: "/m/1.flac", locked: true, discovery: false },
    ]);
    expect(setSummary(s)).toBe("2 şarkı · 48:10 · 2 zor geçiş");
  });

  it("ton: Türkçe ad, Camelot kodu parantezde; tanınmayan kod olduğu gibi, ton yoksa boş", () => {
    expect(stepKeyText("8A")).toBe("La minör (8A)");
    expect(stepKeyText("8B")).toBe("Do majör (8B)");
    expect(stepKeyText("13A")).toBe("13A");
    expect(stepKeyText(null)).toBeNull();
  });
});

describe("focusAfterResult", () => {
  const a = set([step(0)]);
  const b = set([step(0)]);
  it("odak yalnızca isteğin sonucu (yeni set) gelince alınır", () => {
    const pending = { target: { kind: "replace" as const, index: 1 }, from: a };
    // Önceki isteğin geç kalan etkisi aynı seti görür: hedef harcanmaz (yük altında görülen yarış).
    expect(focusAfterResult(pending, a)).toBeNull();
    expect(focusAfterResult(pending, b)).toEqual({ kind: "replace", index: 1 });
  });
  it("ilk öneride önceki set yoksa ilk set sonuçtur; set yoksa hedef yok", () => {
    const pending = { target: { kind: "summary" as const }, from: null };
    expect(focusAfterResult(pending, a)).toEqual({ kind: "summary" });
    expect(focusAfterResult(pending, null)).toBeNull();
    expect(focusAfterResult(null, a)).toBeNull();
  });
});

describe("Otomatik DJ havuzu", () => {
  const choice = (name: string, tracks: number, ready: number, artist: string | null = null) => ({
    name,
    artist,
    tracks,
    ready,
  });
  const choices = {
    albums: [choice("Zaman", 3, 3, "B"), choice("Çiçek", 5, 0, "A"), choice("Cam", 4, 4, "A")],
    artists: [choice("Şebnem", 9, 9), choice("Ali", 2, 2)],
    genres: [choice("Rock", 20, 18), choice("caz", 4, 4)],
    firstYear: 1975,
    lastYear: 2024,
  };
  const playlist = (id: number, name: string, trackCount: number) =>
    ({ id, name, trackCount, durationSecs: 0, collage: [], customCover: false }) as never;

  it("seçenekler Türkçe sıralı, adlarda hazır sayısı", () => {
    expect(sortedAlbums(choices).map((a) => a.name)).toEqual(["Cam", "Çiçek", "Zaman"]);
    expect(sortedChoices(choices.genres).map((g) => g.name)).toEqual(["caz", "Rock"]);
    expect(choiceLabel(choice("Gece", 10, 9, "Ay Işığı"))).toBe(
      "Gece — Ay Işığı · 10 şarkı (9 hazır)",
    );
    expect(choiceLabel(choice("Ali", 2, 2))).toBe("Ali · 2 şarkı");
    expect(choiceLabel(choice("Çiçek", 5, 0, "A"))).toBe(
      "Çiçek — A · 5 şarkı (hiçbiri hazır değil)",
    );
  });

  it("tür değişince ilk hazır seçenek seçilir; seçenek yoksa seçilmedi sayılır", () => {
    expect(defaultPool("album", choices, [])).toEqual({ kind: "album", album: "Cam", artist: "A" });
    expect(defaultPool("artist", choices, [])).toEqual({ kind: "artist", artist: "Ali" });
    expect(defaultPool("genre", choices, [])).toEqual({ kind: "genre", genre: "caz" });
    expect(defaultPool("years", choices, [])).toEqual({ kind: "years", from: 1975, to: 2024 });
    expect(
      defaultPool("playlist", choices, [playlist(4, "Yol", 0), playlist(2, "Akşam", 7)]),
    ).toEqual({ kind: "playlist", id: 2 });
    expect(defaultPool("library", null, [])).toEqual({ kind: "library" });

    for (const kind of POOL_KINDS.map((k) => k.id)) {
      const pool = defaultPool(kind, null, []);
      expect(poolProblem(pool) === null).toBe(kind === "library");
    }
    expect(poolProblem({ kind: "folder", path: "D:\\Müzik" })).toBeNull();
    expect(poolProblem(defaultPool("album", choices, []))).toBeNull();
  });
});

describe("Otomatik DJ havuzu: kaybolan seçim ve yıllar (bağımsız inceleme)", () => {
  const c = (name: string, artist: string | null = null) => ({ name, artist, tracks: 3, ready: 3 });
  const choices = {
    albums: [c("Cam", "A")],
    artists: [c("Ali")],
    genres: [c("Rock")],
    firstYear: 1980,
    lastYear: 2020,
  };
  const lists = [{ id: 2, name: "Akşam", trackCount: 7 }] as never[];

  it("kütüphaneden kalkan seçim sorun sayılır ve ilk uygun seçenekle onarılır", () => {
    const gone = { kind: "album", album: "Gece", artist: "B" } as const;
    expect(poolProblem(gone, choices, lists)).toMatch(/artık yok/);
    expect(poolProblem(gone)).toBeNull();
    expect(repairPool(gone, choices, lists)).toEqual({ kind: "album", album: "Cam", artist: "A" });
    const deleted = { kind: "playlist", id: 9 } as const;
    expect(poolProblem(deleted, choices, lists)).toMatch(/silinmiş/);
    expect(repairPool(deleted, choices, lists)).toEqual({ kind: "playlist", id: 2 });
    expect(poolProblem(deleted, choices, null)).toBeNull();
    expect(repairPool({ kind: "genre", genre: "Rock" }, choices, lists)).toBeNull();
  });

  it("yazılan yıl ezilmez; yalnızca hiç yazılmamışsa doldurulur; dört hane", () => {
    expect(repairPool({ kind: "years", from: 0, to: 2000 }, choices, lists)).toBeNull();
    expect(poolProblem({ kind: "years", from: 0, to: 2000 }, choices)).toMatch(/dört hane/);
    expect(repairPool({ kind: "years", from: 0, to: 0 }, choices, lists)).toEqual({
      kind: "years",
      from: 1980,
      to: 2020,
    });
    expect(poolProblem({ kind: "years", from: 1990, to: 65536 })).toMatch(/dört hane/);
    expect(poolProblem({ kind: "years", from: 2000, to: 1990 })).toBeNull();
    expect(
      poolProblem(
        { kind: "years", from: 0, to: 0 },
        { ...choices, firstYear: null, lastYear: null },
      ),
    ).toMatch(/etiketlenmiş/);
    expect(repairPool({ kind: "folder", path: "" }, choices, lists)).toBeNull();
  });
});
