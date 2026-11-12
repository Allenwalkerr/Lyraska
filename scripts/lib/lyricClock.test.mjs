import { describe, expect, it } from "vitest";
import { FrameClock } from "../../src/lib/clock.js";
import {
  LYRIC_FRAME_LIMIT_MS,
  LYRIC_SLOW_FRAME_MS,
  LYRIC_TOLERANCE_MS,
  lyricClockVerdict,
  lyricTolerance,
  programFrameMs,
  shownRange,
} from "./lyricClock.mjs";

/** n ölçüm: `bad` tanesi `high` ms, geri kalanı `low` ms sapar (işaret karışık). */
const errors = (n, low, bad, high) =>
  Array.from({ length: n }, (_, i) => (i < bad ? high : low) * (i % 2 ? -1 : 1));

describe("söz saati denetiminin sınırı", () => {
  it("60 Hz'te ve daha hızlıda 8 ms; kareler 17 ms'den uzunsa ölçülen karenin yarısı", () => {
    for (const frameMs of [1000 / 60, 16.8, LYRIC_SLOW_FRAME_MS, 10]) {
      expect(lyricTolerance(frameMs)).toBe(LYRIC_TOLERANCE_MS);
    }
    expect(lyricTolerance(17.2)).toBeCloseTo(8.6);
    expect(lyricTolerance(19.9)).toBeCloseTo(9.95);
    expect(lyricTolerance(Number.NaN)).toBe(LYRIC_TOLERANCE_MS);
  });

  it("yavaş CI makinesindeki titreme geçer (31 Ekim 2026, #168: kare 18,7 ve 19,9 ms)", () => {
    // O çalışmalarda %95'lik değer 8,4 ve 9,7 ms idi; ortalama ~0 (kayma yok, yalnızca titreme).
    const slow = lyricClockVerdict(errors(255, 3, 20, 9.7), 19.9);
    expect(slow.p95).toBe(9.7);
    expect(slow.ok).toBe(true);
    expect(lyricClockVerdict(errors(269, 3, 20, 8.4), 18.7).ok).toBe(true);
  });

  it("60 Hz'te sınır aynı kalır: %95'i 8 ms'yi aşan saat yine kalır", () => {
    expect(lyricClockVerdict(errors(300, 3, 20, 8.4), 1000 / 60).ok).toBe(false);
  });

  it("sistematik bir kare gecikme sıkı yolun her kare süresinde yakalanır", () => {
    for (const frameMs of [1000 / 60, 18, 19.9]) {
      expect(lyricClockVerdict(errors(300, 1000 / 60, 0, 0), frameMs).ok).toBe(false);
    }
  });

  it("tek bir karede bir kareyi aşan sapma %99'da yakalanır", () => {
    const verdict = lyricClockVerdict(errors(300, 3, 5, LYRIC_FRAME_LIMIT_MS + 5), 19.9);
    expect(verdict.p95).toBe(3);
    expect(verdict.ok).toBe(false);
  });
});

describe("kare titremesi söz saatinin hatası sayılmaz", () => {
  it("programın kare süresi tahmini FrameClock gibidir: ortanca, ama son aralıktan uzun değil", () => {
    expect(programFrameMs([])).toBeCloseTo(1000 / 60);
    expect(programFrameMs([16.7, 16.7, 16.7])).toBeCloseTo(16.7);
    // Ortanca 33,3 ama son aralık 16,7: kısa olanı alır (ağır sahneden hafife geçiş).
    expect(programFrameMs([33.3, 33.3, 33.3, 16.7])).toBeCloseTo(16.7);
    // Ortanca 16,7: tek uzun aralık tahmini bozmaz.
    expect(programFrameMs([16.7, 16.7, 16.7, 100, 16.7, 16.7, 33.3])).toBeCloseTo(16.7);
    // Yalnızca son 15 aralık sayılır.
    expect(programFrameMs([...Array(20).fill(50), ...Array(15).fill(20)])).toBeCloseTo(20);
  });

  it("tahmin src/lib/clock.ts FrameClock ile bire bir aynıdır (ayrışırsa bu test kırılır)", () => {
    const gaps = [
      16.7, 33.4, 16.6, 50, 16.7, 16.7, 100, 33.3, 16.6, 16.7, 16.7, 33.3, 16.7, 2, 16.7,
    ];
    const clock = new FrameClock();
    let stamp = 1000;
    const seen = [];
    clock.tick(stamp);
    for (const g of [...gaps, ...gaps]) {
      stamp += g;
      seen.push(g);
      expect(programFrameMs(seen)).toBeCloseTo(clock.tick(stamp), 6);
    }
  });

  it("görünme anı programın tahmini ile gerçek sonraki kare arasındadır (6× yavaşlatmada ölçülen desen)", () => {
    // 33 ms'lik aralıklardan sonra 16,7 ms'lik kare: program 33 bekledi, kare erken geldi.
    expect(shownRange(1000, 16.7, 33.3)).toEqual({ lo: 1016.7, hi: 1033.3 });
    // Tersi: program 16,7 bekledi, kare 33,3'te geldi.
    expect(shownRange(1000, 33.3, 16.7)).toEqual({ lo: 1016.7, hi: 1033.3 });
  });

  it("düzenli karede aralık bir noktadır: sistematik gecikme saklanamaz", () => {
    const range = shownRange(1000, 16.7, programFrameMs(Array(15).fill(16.7)));
    expect(range.lo).toBeCloseTo(range.hi);
  });
});
