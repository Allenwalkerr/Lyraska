import { describe, expect, it } from "vitest";
import {
  SHADER_LEVEL_FLOOR,
  SHADER_SCENES,
  isShaderScene,
  sceneGain,
  sceneLevel,
} from "./shaderScene";
import { fragmentSource } from "./shaderSources";

describe("gölgelendirici sahneleri", () => {
  it("altı sahne; adları ve kimlikleri tekil", () => {
    expect(SHADER_SCENES.map((s) => s.id)).toEqual([
      "nebula",
      "tunnel",
      "kaleido",
      "ribbons",
      "galaxy",
      "rain",
    ]);
    expect(new Set(SHADER_SCENES.map((s) => s.name)).size).toBe(SHADER_SCENES.length);
    expect(isShaderScene("nebula")).toBe(true);
    expect(isShaderScene("sky")).toBe(false);
    expect(isShaderScene("bilinmeyen")).toBe(false);
  });

  it("parlaklık çarpanı sessizde en düşük, tam seste ve açılımda en yüksek", () => {
    expect(sceneLevel({ energies: [0, 0, 0], bloom: 0 })).toBeCloseTo(0, 10);
    expect(sceneLevel({ energies: [1, 1, 1], bloom: 1 })).toBeCloseTo(1, 10);
    expect(sceneGain(0)).toBeCloseTo(SHADER_LEVEL_FLOOR, 10);
    expect(sceneGain(1)).toBeCloseTo(1, 10);
    // Bozuk değerde çökmez, sınırın dışına çıkmaz.
    expect(sceneLevel({ energies: [Number.NaN, 0, 0], bloom: 0 })).toBe(0);
    expect(sceneLevel({ energies: [5, 5, 5], bloom: 5 })).toBe(1);
    // Tekdüze artar: enerji ya da açılım arttıkça çarpan azalmaz.
    let last = -1;
    for (let e = 0; e <= 1.0001; e += 0.05) {
      const level = sceneLevel({ energies: [e, e, e], bloom: e });
      expect(level).toBeGreaterThanOrEqual(last);
      last = level;
    }
  });

  it("her sahnenin gölgelendiricisi tam: tek giriş, ortak gövde, nabız değişkeni yok (tasarım)", () => {
    for (const { id } of SHADER_SCENES) {
      const source = fragmentSource(id);
      expect(source.startsWith("#version 300 es"), id).toBe(true);
      expect(source.match(/vec3 scene\(vec2 uv, vec2 p\)/g), id).toHaveLength(1);
      expect(source.match(/void main\(\)/g), id).toHaveLength(1);
      expect(source, id).toContain("uLevel");
      // Tasarım: parlaklık yalnızca yumuşak değerlere bağlanır; anlık vuruş seviyesi
      // gölgelendiriciye hiç gitmez.
      expect(source, id).not.toMatch(/uPulse|uBeat/);
    }
  });
});
