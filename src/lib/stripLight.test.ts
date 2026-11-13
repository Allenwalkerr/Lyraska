import { describe, expect, it } from "vitest";
import { countFlashes } from "./flash";
import {
  dockKick,
  dropTension,
  dropUniforms,
  energyTexels,
  hitStopRate,
  initialStripLight,
  paletteTexels,
  SAFE_BRIGHTNESS_RATE,
  SAFE_TENSION_RATE,
  STRIP_TEXELS,
  stepStripLight,
  stripBrightness,
  type StripLight,
  type StripLightInput,
} from "./stripLight";
import { energyAt } from "./stripDraft";

const DURATION = 200;
const drops = [
  { x: 0.25, tier: "strong" as const },
  { x: 0.5, tier: "normal" as const },
];

function input(over: Partial<StripLightInput> = {}): StripLightInput {
  return {
    dt: 1 / 60,
    head: 0.2,
    durationSecs: DURATION,
    drops,
    energyAtHead: 0.5,
    rhythm: { pulse: 0, anticipation: 0, release: 0 },
    safe: false,
    still: false,
    ...over,
  };
}

/** `seconds` boyunca 60 kare/sn çalar; her karede girdiyi `at(t)` verir. */
function run(
  seconds: number,
  at: (t: number) => Partial<StripLightInput>,
  start = initialStripLight(0.2),
) {
  const out: StripLight[] = [];
  let light = start;
  for (let i = 0; i < seconds * 60; i++) {
    light = stepStripLight(light, input(at(i / 60)));
    out.push(light);
  }
  return out;
}

describe("stripLight", () => {
  it("drop'un üstünden geçilince patlama başlar, güçlüsü daha güçlü", () => {
    const frames = run(4, (t) => ({ head: 0.24 + (t / DURATION) * 1 }));
    const crossed = frames.findIndex((l) => l.burst > 0.5);
    expect(crossed).toBeGreaterThan(0);
    expect(frames[crossed]!.burstX).toBe(0.25);
    expect(frames[crossed]!.burstStrong).toBe(1);
    // Normal drop: aynı anda 0,6 güç.
    const normal = run(1, (t) => ({ head: 0.4995 + (t / DURATION) * 1 }));
    const peak = Math.max(...normal.map((l) => l.burst));
    expect(peak).toBeGreaterThan(0.5);
    expect(peak).toBeLessThan(0.65);
  });

  it("sarmada (büyük sıçrama) patlama olmaz", () => {
    let light = initialStripLight(0.1);
    light = stepStripLight(light, input({ head: 0.1 }));
    light = stepStripLight(light, input({ head: 0.6 }));
    expect(light.burst).toBe(0);
  });

  it("drop yaklaşırken gerilim artar, drop'ta 1'e varır", () => {
    expect(dropTension(0.1, DURATION, drops)).toBe(0);
    const near = dropTension(0.25 - 6 / DURATION, DURATION, drops);
    const nearer = dropTension(0.25 - 1 / DURATION, DURATION, drops);
    expect(near).toBeGreaterThan(0);
    expect(nearer).toBeGreaterThan(near);
    expect(nearer).toBeLessThan(1);
  });

  it("vuruş donması: drop'tan hemen sonra akış neredeyse durur, yarım saniyede normale döner", () => {
    expect(hitStopRate(0.01)).toBeLessThan(0.1);
    expect(hitStopRate(0.3)).toBeLessThan(1);
    expect(hitStopRate(0.6)).toBe(1);
  });

  it("durgunken (animasyonları azalt, duraklatılmış) akış durur, nabız ve patlama yok", () => {
    const frames = run(3, (t) => ({
      still: true,
      head: 0.24 + t / DURATION,
      rhythm: { pulse: t % 0.5 < 0.1 ? 1 : 0, anticipation: 0.5, release: 1 },
    }));
    for (const l of frames) {
      expect(l.time).toBe(0);
      expect(l.pulse).toBe(0);
      expect(l.burst).toBe(0);
      expect(dockKick(l)).toBe(0);
    }
  });

  it("güvenli modda en kötü girdiyle de saniyede en çok bir parlama; nabız ve patlama ışığa yansımaz", () => {
    // Saniyede 8 tam nabız, art arda drop'lar (her 0,5 sn), açılım ve enerji tam açık-kapalı.
    const many = Array.from({ length: 40 }, (_, i) => ({
      x: 0.2 + (i * 0.5) / DURATION,
      tier: "strong" as const,
    }));
    const seconds = 20;
    const frames = run(seconds, (t) => {
      const on = Math.floor(t * 16) % 2 === 0;
      return {
        safe: true,
        drops: many,
        head: 0.2 + t / DURATION,
        energyAtHead: on ? 1 : 0,
        rhythm: { pulse: on ? 1 : 0, anticipation: on ? 1 : 0, release: on ? 1 : 0 },
      };
    });
    const brightness = frames.map(stripBrightness);
    expect(countFlashes(brightness)).toBeLessThanOrEqual(seconds);
    for (let i = 1; i < frames.length; i++) {
      expect(frames[i]!.pulse).toBe(0);
      expect(frames[i]!.burst).toBe(0);
      expect(dockKick(frames[i]!)).toBe(0);
      expect(Math.abs(brightness[i]! - brightness[i - 1]!)).toBeLessThanOrEqual(
        SAFE_BRIGHTNESS_RATE / 60 + 1e-9,
      );
    }
  });

  it("güvenli modda drop geçilince gerilim sıradaki drop'a atlamaz: geçileni hız sınırlı söner, sonra sıfırdan", () => {
    // İnceleme bulgusu Ö1: drop'lar 0,3 ve 0,6, şarkı 240 sn. Geçişten sonra gerilim 0,95'ten 0,2/sn ile
    // inerken gölgelendirici onu aynı karede 70 sn uzaktaki drop'a uyguluyordu (fitil ve işaret tek karede parladı).
    const twoDrops = [
      { x: 0.3, tier: "strong" as const },
      { x: 0.6, tier: "strong" as const },
    ];
    const duration = 240;
    const start = 0.3 - 11 / duration;
    let light = initialStripLight(start);
    let crossed = false;
    for (let i = 0; i < 20 * 60; i++) {
      const head = start + i / 60 / duration;
      const prev = light;
      light = stepStripLight(
        prev,
        input({ safe: true, drops: twoDrops, durationSecs: duration, head }),
      );
      expect(Math.abs(light.tension - prev.tension)).toBeLessThanOrEqual(
        SAFE_TENSION_RATE / 60 + 1e-9,
      );
      if (head >= 0.3) crossed = true;
      // Gerilim, sönene kadar geçilen drop'a aittir; sıradaki drop'a ancak sıfırdan geçer.
      if (crossed && light.tension > 0.001) expect(light.tensionX).toBe(0.3);
      if (light.tensionX === 0.6) expect(light.tension).toBeLessThan(0.3);
    }
    expect(crossed).toBe(true);
  });

  it("varsayılan modda gerilim hep sıradaki drop'un", () => {
    const frames = run(3, (t) => ({ head: 0.24 + t / DURATION }));
    expect(frames[0]!.tensionX).toBe(0.25);
    expect(frames.at(-1)!.tensionX).toBe(0.5);
  });

  it("varsayılan modda aynı girdi sınırsız parlar (ölçüm çalışıyor)", () => {
    const frames = run(5, (t) => {
      const on = Math.floor(t * 8) % 2 === 0;
      return { head: 0.2, rhythm: { pulse: on ? 1 : 0, anticipation: 0, release: 0 } };
    });
    expect(countFlashes(frames.map(stripBrightness))).toBeGreaterThan(10);
  });

  it("güvenli modun hız sınırları birlikte saniyede ≤ 1 parlamayı garanti eder", () => {
    // Bir parlama 0,1'lik iki zıt değişimdir: en az 0,2 yol; hız ≤ 0,2/sn ise ≥ 1 sn.
    expect(SAFE_BRIGHTNESS_RATE).toBeLessThanOrEqual(0.2);
  });

  it("Dock darbesi drop anında başlar ve yarım saniyede söner", () => {
    const base = { ...initialStripLight(), burst: 1, burstStrong: 1 };
    expect(Math.abs(dockKick({ ...base, burstAge: 0 }))).toBeGreaterThan(5);
    expect(dockKick({ ...base, burstAge: 0.6 })).toBe(0);
    expect(dockKick({ ...base, burst: 0, burstAge: 0 })).toBe(0);
  });
});

describe("gölgelendiricinin verisi", () => {
  it("enerji dokusu: R enerji, G drop tepesi, B yumuşatılmış", () => {
    const energy = Array.from({ length: 100 }, (_, i) => (i < 50 ? 0 : 1));
    const t = energyTexels(energy, [{ x: 0.75, tier: "strong" }], energyAt);
    expect(t).toHaveLength(STRIP_TEXELS * 4);
    const at = (x: number) => Math.round(x * (STRIP_TEXELS - 1)) * 4;
    expect(t[at(0.1)]).toBe(0);
    expect(t[at(0.9)]).toBe(255);
    expect(t[at(0.75) + 1]).toBeGreaterThan(240);
    expect(t[at(0.6) + 1]).toBe(0);
    // Geniş yumuşatma sınırın iki yanında ara değer verir.
    expect(t[at(0.5) + 2]).toBeGreaterThan(50);
    expect(t[at(0.5) + 2]).toBeLessThan(205);
  });

  it("renk dokusu bölümün temasını taşır", () => {
    const t = paletteTexels(
      [
        { x: 0, width: 0.5, theme: 0 },
        { x: 0.5, width: 0.5, theme: 1 },
      ],
      [
        { low: [1, 0, 0], high: [0, 0, 1] },
        { low: [0, 1, 0], high: [1, 1, 1] },
      ],
    );
    expect(Array.from(t.slice(0, 3))).toEqual([255, 0, 0]);
    const last = (STRIP_TEXELS - 1) * 4;
    expect(Array.from(t.slice(last, last + 3))).toEqual([0, 255, 0]);
    const high = (STRIP_TEXELS * 2 - 1) * 4;
    expect(Array.from(t.slice(high, high + 3))).toEqual([255, 255, 255]);
  });

  it("drop dizisi: güçlü 1, normal 0,5; en çok 24", () => {
    const u = dropUniforms(
      Array.from({ length: 30 }, (_, i) => ({
        x: i / 30,
        tier: i % 2 ? ("normal" as const) : ("strong" as const),
        confidence: 0.9,
      })),
    );
    expect(u.count).toBe(24);
    expect(u.data[1]).toBe(1);
    expect(u.data[5]).toBe(0.5);
  });
});
