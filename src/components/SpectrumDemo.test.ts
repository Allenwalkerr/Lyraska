import { describe, expect, it } from "vitest";
import { FRAME_MS, createDemo, spectrumColumns, stepDemo } from "./SpectrumDemo";

const BANDS = 16;
const ROWS = 10;

describe("karşılama gösterisi", () => {
  it("görüntü eskisiyle aynı: 2000 karede seviye ve tepe toplamı değişmedi", () => {
    // Sayı güvenli mod kaldırılmadan önceki kodla (varsayılan mod) hesaplandı.
    const demo = createDemo(BANDS);
    let sum = 0;
    for (let f = 0; f < 2000; f++) {
      stepDemo(demo);
      for (let i = 0; i < BANDS; i++) sum += demo.levels[i]! + demo.peaks[i]!;
    }
    expect(sum).toBe(31349.192120946987);
  });

  it("senaryo hareket eder ve sütunlar matrisin içinde kalır", () => {
    const demo = createDemo(BANDS);
    const lit = new Set<number>();
    for (let f = 0; f < Math.round(20_000 / FRAME_MS); f++) {
      stepDemo(demo);
      const columns = spectrumColumns(demo.levels, demo.peaks, ROWS);
      expect(columns.every((c) => c.length === ROWS)).toBe(true);
      lit.add(columns.reduce((n, c) => n + c.filter(Boolean).length, 0));
    }
    expect(lit.size).toBeGreaterThan(5);
  });
});
