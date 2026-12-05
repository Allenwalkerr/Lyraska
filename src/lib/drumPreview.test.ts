import { afterEach, describe, expect, it } from "vitest";
import type { DirectorFrame, DrumKind } from "./backend";
import { DRUM_PREVIEW_KEY, NO_DRUM, drumPreviewEnabled, drumReaction } from "./drumPreview";
import { HIGHWAY_AT_REST, stepHighway, type HighwayInput } from "./highway";
import { SKY_AT_REST, stepSky, type DirectorInput } from "./sky";

const DT = 1 / 60;

function director(drum: DrumKind, drumPulse: number): DirectorFrame {
  return {
    atmosphere: { section: 0, theme: 0, mood: 0.8, warmth: 0.5 },
    rhythm: {
      pulse: drumPulse,
      accent: 0,
      beatPhase: 0,
      barPhase: 0,
      anticipation: 0,
      release: 0,
      barsConfident: true,
      drum,
      drumPulse,
    },
    texture: { detail: 0.5, motion: 0.5 },
  };
}

const ON = { enabled: true, safe: false, reducedMotion: false };

describe("davulun örnek tepkisi (geliştirme bayrağı)", () => {
  afterEach(() => window.localStorage.removeItem(DRUM_PREVIEW_KEY));

  it("bayrak yalnızca '1' iken açık", () => {
    expect(drumPreviewEnabled()).toBe(false);
    window.localStorage.setItem(DRUM_PREVIEW_KEY, "1");
    expect(drumPreviewEnabled()).toBe(true);
    window.localStorage.setItem(DRUM_PREVIEW_KEY, "evet");
    expect(drumPreviewEnabled()).toBe(false);
  });

  it("türü ayırır; bayrak kapalıyken, güvenli modda ve animasyonları azalt'ta sıfır", () => {
    expect(drumReaction(director("kick", 0.8), ON)).toEqual({ kick: 0.8, snare: 0 });
    expect(drumReaction(director("snare", 0.6), ON)).toEqual({ kick: 0, snare: 0.6 });
    expect(drumReaction(director("none", 0), ON)).toEqual(NO_DRUM);
    expect(drumReaction(director("kick", Number.NaN), ON)).toEqual(NO_DRUM);
    expect(drumReaction(director("kick", 3), ON)).toEqual({ kick: 1, snare: 0 });
    expect(drumReaction(null, ON)).toEqual(NO_DRUM);
    expect(drumReaction(director("kick", 1), { ...ON, enabled: false })).toEqual(NO_DRUM);
    expect(drumReaction(director("kick", 1), { ...ON, safe: true })).toEqual(NO_DRUM);
    expect(drumReaction(director("snare", 1), { ...ON, reducedMotion: true })).toEqual(NO_DRUM);
  });

  it("gece göğü: davulsuz notla önceki hâli aynı; güvenli modda örnek hiç yok", () => {
    const base: DirectorInput = {
      mood: 0.8,
      theme: 1,
      pulse: 0.5,
      accent: 0,
      anticipation: 0,
      release: 0,
    };
    const plain = stepSky(SKY_AT_REST, [0.5, 0.5, 0.5], DT, false, base, false);
    const drummed = stepSky(SKY_AT_REST, [0.5, 0.5, 0.5], DT, false, {
      ...base,
      kick: 0.9,
      snare: 0.4,
    });
    // Örnek yalnızca kendi alanlarını değiştirir.
    expect({ ...drummed, kick: 0, snare: 0 }).toEqual(plain);
    expect([drummed.kick, drummed.snare]).toEqual([0.9, 0.4]);
    for (const [safe, reduced] of [
      [true, false],
      [false, true],
    ]) {
      const s = stepSky(SKY_AT_REST, [0.5, 0.5, 0.5], DT, reduced, { ...base, kick: 1 }, safe);
      expect([s.kick, s.snare]).toEqual([0, 0]);
    }
  });

  it("gece otoyolu: davulsuz notla önceki hâli aynı; güvenli modda örnek hiç yok", () => {
    const input = (kick?: number, snare?: number): HighwayInput => ({
      energies: [0.5, 0.5, 0.5],
      beat: { bpm: 120, phase: 0.2 },
      director: { mood: 0.8, theme: 0, barPhase: 0.1, anticipation: 0, release: 0, kick, snare },
    });
    const plain = stepHighway(HIGHWAY_AT_REST, input(), DT);
    const drummed = stepHighway(HIGHWAY_AT_REST, input(0.7, 0.3), DT);
    expect({ ...drummed, kick: 0, snare: 0 }).toEqual(plain);
    expect([drummed.kick, drummed.snare]).toEqual([0.7, 0.3]);
    expect(stepHighway(HIGHWAY_AT_REST, input(1, 1), DT, false, true).kick).toBe(0);
    expect(stepHighway(HIGHWAY_AT_REST, input(1, 1), DT, true, false).snare).toBe(0);
    expect(stepHighway(HIGHWAY_AT_REST, null, DT).kick).toBe(0);
  });
});
