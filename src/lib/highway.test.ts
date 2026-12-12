import { describe, expect, it } from "vitest";
import {
  HIGHWAY_AT_REST,
  highwayClock,
  stepHighway,
  type HighwayInput,
  type HighwayState,
} from "./highway";

const DT = 1 / 60;

/** 120 BPM, 4/4: `t` saniyedeki vuruş ve ölçü fazı. */
function music(
  t: number,
  extra: Partial<NonNullable<HighwayInput["director"]>> = {},
): HighwayInput {
  const beats = t * 2;
  return {
    energies: [0.6, 0.5, 0.4],
    beat: { bpm: 120, phase: beats - Math.floor(beats) },
    director: {
      mood: 1,
      theme: 0,
      barPhase: beats / 4 - Math.floor(beats / 4),
      anticipation: 0,
      release: 0,
      ...extra,
    },
  };
}

function drive(
  state: HighwayState,
  seconds: number,
  input: (t: number) => HighwayInput | null,
  reduced = false,
  start = 0,
) {
  let s = state;
  for (let i = 1; i <= Math.round(seconds / DT); i++) {
    s = stepHighway(s, input(start + i * DT), DT, reduced);
  }
  return s;
}

const fract = (x: number) => x - Math.floor(x);
const phaseDistance = (a: number, b: number) => Math.abs(fract(a - b + 0.5) - 0.5);

describe("gece otoyolu", () => {
  it("şerit çizgileri vuruşa, lambalar ölçü başına kilitlenir", () => {
    // Yol yanlış fazda başlar; birkaç saniyede vuruşu yakalar.
    const start = { ...HIGHWAY_AT_REST, dash: 0.37, lamp: 0.81 };
    const s = drive(start, 3, (t) => music(t));
    const t = 3;
    expect(phaseDistance(s.dash, fract(t * 2))).toBeLessThan(0.02);
    expect(phaseDistance(s.lamp, fract((t * 2) / 4))).toBeLessThan(0.02);
    // Kilitliyken her vuruşta bir çizgi geçer.
    const later = drive(s, 1, (u) => music(u), false, t);
    expect(later.dash - s.dash).toBeCloseTo(2, 1);
    expect(later.lamp - s.lamp).toBeCloseTo(0.5, 1);
  });

  it("ölçü belirsizse lambalar ölçüye kilitlenmez, çizgiler vuruşa kilitli kalır", () => {
    // Lamba, ölçü fazından çeyrek ölçü uzakta başlar.
    const start = { ...HIGHWAY_AT_REST, dash: 0.37, lamp: 0.25 };
    const s = drive(start, 3, (t) => music(t, { barPhase: null }));
    const t = 3;
    expect(phaseDistance(s.dash, fract(t * 2))).toBeLessThan(0.02);
    // Lamba fazı başladığı yerden tempoyla ilerler (çekilmez): 3 sn'de 1,5 lamba.
    expect(s.lamp - start.lamp).toBeCloseTo(1.5, 1);
    expect(phaseDistance(s.lamp, fract((t * 2) / 4))).toBeGreaterThan(0.2);
  });

  it("yakalarken bile yol geri gitmez", () => {
    let s = { ...HIGHWAY_AT_REST, dash: 0.49 };
    for (let i = 1; i <= 120; i++) {
      const next = stepHighway(s, music(i * DT), DT);
      expect(next.dash).toBeGreaterThan(s.dash);
      expect(next.lamp).toBeGreaterThan(s.lamp);
      s = next;
    }
  });

  it("drop açılımında çizgiler iki kat hızla geçer", () => {
    const calm = drive(HIGHWAY_AT_REST, 3, (t) => music(t));
    const drop = drive(HIGHWAY_AT_REST, 3, (t) => music(t, { release: 1 }));
    const a = drive(calm, 1, (t) => music(t), false, 3);
    const b = drive(drop, 1, (t) => music(t, { release: 1 }), false, 3);
    expect(b.dash - drop.dash).toBeCloseTo(2 * (a.dash - calm.dash), 1);
    // İki kat hızda da vuruşla aynı fazda (her yarım vuruşta bir çizgi).
    expect(phaseDistance(b.dash, fract(4 * 2 * 2))).toBeLessThan(0.02);
  });

  it("lambaların geçiş hızı sınırsızdır (ölçü başına kilitli kalır)", () => {
    // En hızlı tempoda da lambalar ölçü başlarını yakalar, saniyede 2'yi aşar.
    let s = HIGHWAY_AT_REST;
    for (let i = 1; i <= 600; i++) {
      const t = i * DT;
      const beats = t * 10;
      s = stepHighway(
        s,
        {
          energies: [1, 1, 1],
          beat: { bpm: 600, phase: beats % 1 },
          director: { mood: 1, theme: 0, barPhase: (beats / 4) % 1, anticipation: 0, release: 1 },
        },
        DT,
      );
    }
    expect(s.lamp / 10).toBeGreaterThan(2.05);
  });

  it("ritim yokken ve çalmıyorken yol yavaşça akar", () => {
    const idle = drive(HIGHWAY_AT_REST, 1, () => null);
    expect(idle.dash).toBeCloseTo(1.2, 5);
    expect(idle.glow).toBe(0);
    const noBeat = drive(HIGHWAY_AT_REST, 1, () => ({
      energies: [1, 1, 1],
      beat: null,
      director: null,
    }));
    expect(noBeat.dash).toBeCloseTo(1.2, 5);
    expect(noBeat.glow).toBeGreaterThan(0.9);
  });

  it("animasyonları azalt açıkken yavaşlar, vuruşa kilitlenmez, pencereler durur", () => {
    const s = drive(HIGHWAY_AT_REST, 2, (t) => music(t), true);
    expect(s.dash).toBeCloseTo(2 * 2 * 0.25, 5);
    expect(s.time).toBe(0);
  });

  it("gerilim ve açılım Yönetmen'den gelir; tema yumuşak geçer", () => {
    const tense = drive(HIGHWAY_AT_REST, 2.5, (t) => music(t, { anticipation: 1, theme: 3 }));
    expect(tense.tension).toBeCloseTo(1, 5);
    expect(tense.palette).toMatchObject({ from: 0, to: 3, mix: 1 });
    const sakin = drive(HIGHWAY_AT_REST, 3, (t) => music(t, { mood: 0 }));
    const yogun = drive(HIGHWAY_AT_REST, 3, (t) => music(t));
    expect(yogun.glow).toBeGreaterThan(sakin.glow * 1.5);
  });

  it("parıltının hız sınırı yoktur (yalnızca yumuşatılır)", () => {
    const next = stepHighway(HIGHWAY_AT_REST, music(0, { release: 1 }), DT);
    expect(next.bloom).toBe(1);
    expect(next.glow).toBeGreaterThan(0.1);
  });

  it("uzun bir sekme aradan sonra sıçramaz", () => {
    // Adım 0,25 sn'ye kırpılır: yol sıçramaz.
    expect(stepHighway(HIGHWAY_AT_REST, music(1, { release: 1 }), 30).dash).toBeLessThan(2);
  });
});

describe("gece otoyolunun doku katmanı", () => {
  it("vuruş yoğunluğu yolun kıvrılmasını ve şehri hızlandırır; parlaklık ve vuruş kilidi aynı", () => {
    const calm = drive(HIGHWAY_AT_REST, 6, (t) => music(t, { motion: 0 }));
    const busy = drive(HIGHWAY_AT_REST, 6, (t) => music(t, { motion: 1 }));
    const step = (from: HighwayState, motion: number) =>
      drive(from, 1, (t) => music(t, { motion }), false, 6).time - from.time;
    expect(step(busy, 1)).toBeGreaterThan(step(calm, 0) * 1.3);
    expect(busy.glow).toBeCloseTo(calm.glow, 9);
    expect(phaseDistance(busy.dash, calm.dash)).toBeLessThan(0.02);
    // Doku yoksa olağan hız.
    expect(drive(HIGHWAY_AT_REST, 6, (t) => music(t)).motion).toBeCloseTo(0.5, 6);
  });
});

describe("gece otoyolunun saati", () => {
  it("saatlerce çalınca da yolun kıvrımı sıçramaz", () => {
    let state: HighwayState = { ...HIGHWAY_AT_REST, time: 9_999.99 };
    for (let frame = 0; frame < 600; frame++) {
      const before = highwayClock(state);
      state = stepHighway(state, null, 1 / 60);
      const after = highwayClock(state);
      expect(Math.abs(after - before)).toBeLessThan(0.05);
      expect(after).toBeLessThanOrEqual(10_000);
    }
  });
});
