/**
 * WebGL2 şerit taslaklarının (D neon, E 3B dalga, F yıldız tozu, G aurora) ışık ve hareket durumu (saf
 * hesap). Gölgelendirici parlaklığı yalnızca buradan alır: varsayılan modda nabız, drop açılımı ve
 * gerilim müzikle anında; Epilepsi güvenli modunda parlaklık tek bir hız sınırlı çarpandan gelir
 * (`SAFE_GLOW_RATE`), nabzın ve patlamanın ışığa etkisi yoktur. "Animasyonları azalt"ta ve
 * duraklatılınca (`still`) akış zamanı durur: görüntü yalnızca çalma konumuyla değişir.
 */
import type { DropTier } from "./stripDraft";

export interface StripLightInput {
  /** Geçen süre (saniye). */
  dt: number;
  /** Çalma konumu (0..1). */
  head: number;
  durationSecs: number;
  drops: readonly { x: number; tier: DropTier }[];
  /** Çalma konumundaki enerji (0..1). */
  energyAtHead: number;
  /** Görsel Yönetmen'in notu (`VisualFrame.director.rhythm`); veri yoksa `null`. */
  rhythm: { pulse: number; anticipation: number; release: number } | null;
  /** Epilepsi güvenli modu. */
  safe: boolean;
  /** "Animasyonları azalt" ya da duraklatılmış: akış durur. */
  still: boolean;
}

export interface StripLight {
  /** Akış zamanı (saniye; `still` iken durur, güvenli modda yarı hızda). */
  time: number;
  /** Genel parlaklık çarpanı. */
  glow: number;
  /** Nabzın ışığa etkisi (0..1; güvenli modda ve durgunken 0). */
  pulse: number;
  /** Nabzın biçime etkisi (0..1; güvenli modda yumuşatılmış ve yarım). */
  wobble: number;
  /** Drop patlamasının gücü (0..1; güvenli modda 0). */
  burst: number;
  /** Son patlamadan bu yana geçen süre (saniye). */
  burstAge: number;
  burstX: number;
  /** Son patlama güçlü drop'taysa 1. */
  burstStrong: number;
  /** Drop'a gerilim (0..1). */
  tension: number;
  /**
   * Gerilimin ait olduğu drop'un yeri (yoksa −1). Varsayılan modda hep sıradaki drop; güvenli modda geçilen
   * drop'un gerilimi hız sınırlı sönene kadar onda kalır, sıradakine ancak sıfırdan geçer (fitil ve işaret
   * tek karede başka drop'a atlamasın).
   */
  tensionX: number;
  /** Önceki karenin çalma konumu (sarmayı drop geçişinden ayırmak için). */
  head: number;
  /** Sıradaki drop'a kalan süre (saniye; drop yoksa, güvenli modda ve durgunken 99). */
  dropIn: number;
  /** Sıradaki drop güçlüyse 1. */
  dropInStrong: number;
}

/**
 * Güvenli modda genel parlaklığın ve gerilimin en büyük değişim hızları (birim/sn). Parlaklık modeli
 * (`stripBrightness`) en çok `glow · 2,6 · (1 + 1,6·gerilim)` olduğundan değişim hızı en çok
 * 2,6·SAFE_GLOW_RATE + 1,6·1,02·SAFE_TENSION_RATE ≈ 0,2/sn'dir: 0,1'lik iki zıt değişim (bir parlama)
 * en az 1 sn sürer, girdi ne olursa olsun saniyede ≤ 1 parlama (`SAFE_BRIGHTNESS_RATE`).
 */
export const SAFE_GLOW_RATE = 0.04;
export const SAFE_TENSION_RATE = 0.055;
/** Güvenli modda parlaklık modelinin en büyük değişim hızı (birim/sn; yukarıdaki iki hızdan). */
export const SAFE_BRIGHTNESS_RATE = 2.6 * SAFE_GLOW_RATE + 1.6 * 1.02 * SAFE_TENSION_RATE;
/** Patlamanın sönme süresi (saniye, 1/e). */
export const BURST_DECAY_SECS = 0.9;
/** Gerilim bu kadar saniye kala başlar. */
export const TENSION_SECS = 12;
/** Konum bir karede bundan çok ilerlediyse (saniye) sarmadır: drop patlaması olmaz. */
const SEEK_JUMP_SECS = 1;

export function initialStripLight(head = 0): StripLight {
  return {
    time: 0,
    glow: 0.85,
    pulse: 0,
    wobble: 0,
    burst: 0,
    burstAge: 99,
    burstX: 0,
    burstStrong: 0,
    tension: 0,
    tensionX: -1,
    head,
    dropIn: 99,
    dropInStrong: 0,
  };
}

const clamp01 = (v: number) => (Number.isFinite(v) ? Math.min(1, Math.max(0, v)) : 0);

/** `from`'dan `to`'ya en çok `rate·dt` adım. */
function limit(from: number, to: number, rate: number, dt: number): number {
  const step = rate * dt;
  return to > from ? Math.min(to, from + step) : Math.max(to, from - step);
}

/** Sıradaki drop'a gerilim: `TENSION_SECS` kala 0, drop anında 1 (karesel yükselir). */
export function dropTension(head: number, durationSecs: number, drops: readonly { x: number }[]) {
  const next = nextDropX(head, drops);
  if (next < 0) return 0;
  const secs = (next - head) * durationSecs;
  return secs > 0 && secs < TENSION_SECS ? (1 - secs / TENSION_SECS) ** 2 : 0;
}

/** Sıradaki drop'un yeri (yoksa −1). */
export function nextDropX(head: number, drops: readonly { x: number }[]): number {
  let best = -1;
  for (const d of drops) if (d.x > head && (best < 0 || d.x < best)) best = d.x;
  return best;
}

/** Vuruş donmasında akış hızı (0..1): drop'tan sonra 70 ms neredeyse durur, 0,5 sn'de normale döner. */
export function hitStopRate(burstAge: number): number {
  if (burstAge < 0.07) return 0.04;
  if (burstAge < 0.5) return 0.25 + 0.75 * ((burstAge - 0.07) / 0.43) ** 2;
  return 1;
}

/** Sıradaki drop'a kalan süre (saniye) ve güçlü mü; yoksa 99. */
export function nextDropIn(
  head: number,
  durationSecs: number,
  drops: readonly { x: number; tier: DropTier }[],
): { secs: number; strong: number } {
  let secs = 99;
  let strong = 0;
  for (const d of drops) {
    const s = (d.x - head) * durationSecs;
    if (s > 0 && s < secs) {
      secs = s;
      strong = d.tier === "strong" ? 1 : 0;
    }
  }
  return { secs, strong };
}

/**
 * Güvenli modda gerilim: drop başına ve hız sınırlı. Sıradaki drop değiştiyse (önceki geçildi) eski drop'un
 * gerilimi sıfıra iner; ancak sönünce yeni drop'a geçilir ve gerilim oradan, sıfırdan yükselir.
 */
function safeTension(
  prev: StripLight,
  nextX: number,
  target: number,
  dt: number,
): { tension: number; tensionX: number } {
  const own = prev.tensionX === nextX || prev.tension <= 0.001;
  if (!own) {
    return { tension: limit(prev.tension, 0, SAFE_TENSION_RATE, dt), tensionX: prev.tensionX };
  }
  const from = prev.tensionX === nextX ? prev.tension : 0;
  return { tension: limit(from, target, SAFE_TENSION_RATE, dt), tensionX: nextX };
}

/** Bir sonraki karenin ışığı. */
export function stepStripLight(prev: StripLight, input: StripLightInput): StripLight {
  const dt = Number.isFinite(input.dt) ? Math.min(0.25, Math.max(0, input.dt)) : 0;
  const head = clamp01(input.head);
  const { safe, still } = input;
  const rhythm = input.rhythm;
  const time = prev.time + (still ? 0 : dt * (safe ? 0.5 : 1));

  // Drop geçişi: önceki konum dropun önünde, şimdiki ardında, arada sarma yok.
  let { burstAge, burstX, burstStrong } = prev;
  burstAge += dt;
  const moved = (head - prev.head) * input.durationSecs;
  if (moved > 0 && moved < SEEK_JUMP_SECS) {
    for (const d of input.drops) {
      if (d.x > prev.head && d.x <= head) {
        burstAge = 0;
        burstX = d.x;
        burstStrong = d.tier === "strong" ? 1 : 0;
      }
    }
  }
  const sinceBurst = burstAge;
  const burstEnvelope = sinceBurst < 6 ? Math.exp(-sinceBurst / BURST_DECAY_SECS) : 0;
  const burstPower = (burstStrong ? 1 : 0.6) * burstEnvelope;

  const release = clamp01(rhythm?.release ?? 0);
  const nextX = nextDropX(head, input.drops);
  // Yönetmen'in beklentisi de sıradaki drop'un gerilimidir (drop yoksa gerilim yok).
  const tensionTarget =
    nextX < 0
      ? 0
      : Math.max(
          dropTension(head, input.durationSecs, input.drops),
          clamp01(rhythm?.anticipation ?? 0),
        );
  const energy = clamp01(input.energyAtHead);

  if (safe) {
    // Parlaklık tek, hız sınırlı çarpanda; nabız ve patlama ışığa yansımaz, drop açılımı yavaş yükselir.
    const target = 0.78 + 0.16 * energy + 0.08 * Math.max(release, burstEnvelope);
    const smooth = 1 - Math.exp(-dt / 0.5);
    return {
      time,
      glow: limit(prev.glow, target, SAFE_GLOW_RATE, dt),
      pulse: 0,
      wobble: still ? 0 : prev.wobble + (0.5 * clamp01(rhythm?.pulse ?? 0) - prev.wobble) * smooth,
      burst: 0,
      burstAge,
      burstX,
      burstStrong,
      ...safeTension(prev, nextX, tensionTarget, dt),
      head,
      dropIn: 99,
      dropInStrong: 0,
    };
  }
  // Vuruş donması: drop anında görüntünün akışı bir an durur, sonra ağır çekimden normale döner
  // (patlamanın kendisi gerçek zamanda sürer; ses ve çalma konumu hiç durmaz).
  const hitStop = still ? 0 : hitStopRate(burstAge);
  const target = 0.8 + 0.25 * energy + 0.25 * release;
  const upcoming = nextDropIn(head, input.durationSecs, input.drops);
  const follow = 1 - Math.exp(-dt / 0.15);
  return {
    time: prev.time + dt * hitStop,
    glow: prev.glow + (target - prev.glow) * follow,
    pulse: still ? 0 : clamp01(rhythm?.pulse ?? 0),
    wobble: still ? 0 : clamp01(rhythm?.pulse ?? 0),
    burst: still ? 0 : burstPower,
    burstAge,
    burstX,
    burstStrong,
    tension: tensionTarget,
    tensionX: nextX,
    head,
    dropIn: still ? 99 : upcoming.secs,
    dropInStrong: upcoming.strong,
  };
}

/**
 * Gölgelendiricilerin parlaklığının üst sınır çarpanı: her taslak ışığı `glow · (1 + pulse + burst)`
 * ile ölçekler (biçim ayrıca değişir). Parlama testinin saf yarısı bunu ölçer; tarayıcıdaki yarısı
 * (`check:scenes`) çizilen görüntüyü.
 */
export function stripBrightness(light: StripLight): number {
  // Gerilim drop işaretini (1 + 1,6·gerilim) ve fitili (gerilimle) parlatır: kanıt çizilenin aynısını modeller.
  return light.glow * (1 + 0.6 * light.pulse + 1.2 * light.burst) * (1 + 1.6 * light.tension);
}

/** Dock darbesinin genliği (CSS pikseli; güçlü drop). */
export const DOCK_KICK_PX = 6;

/**
 * Drop anında Dock'un sönümlü sarsıntısı (CSS pikseli, + aşağı): ~0,4 sn'de söner. Patlama yoksa
 * (güvenli mod, "animasyonları azalt", duraklatılmış) 0.
 */
export function dockKick(light: StripLight): number {
  if (light.burst <= 0.003 || light.burstAge > 0.5) return 0;
  const t = light.burstAge;
  const amp = DOCK_KICK_PX * (light.burstStrong ? 1 : 0.55);
  return amp * Math.exp(-t * 9) * Math.cos(t * 48);
}

/* ------------------------------ Gölgelendiricinin verisi ------------------------------ */

/** Veri dokularının genişliği. */
export const STRIP_TEXELS = 512;
/** Gölgelendiricinin aldığı en çok drop ve bölüm sınırı. */
export const STRIP_MAX_DROPS = 24;
export const STRIP_MAX_CUTS = 32;

/**
 * Enerji dokusu (RGBA8, `STRIP_TEXELS`×1): R enerji, G drop tepeleri (güçlü 1, normal 0,6; dar çan),
 * B geniş yumuşatılmış enerji (3B dalganın arka katmanları), A 255.
 */
export function energyTexels(
  energy: readonly number[],
  drops: readonly { x: number; tier: DropTier }[],
  at: (energy: readonly number[], x: number) => number,
): Uint8Array {
  const n = STRIP_TEXELS;
  const r = new Float64Array(n);
  for (let i = 0; i < n; i++) r[i] = clamp01(at(energy, i / (n - 1)));
  const wide = new Float64Array(n);
  const half = 10;
  for (let i = 0; i < n; i++) {
    let sum = 0;
    let count = 0;
    for (let j = Math.max(0, i - half); j <= Math.min(n - 1, i + half); j++) {
      sum += r[j]!;
      count++;
    }
    wide[i] = sum / count;
  }
  const out = new Uint8Array(n * 4);
  for (let i = 0; i < n; i++) {
    const x = i / (n - 1);
    let bump = 0;
    for (const d of drops) {
      const z = (x - d.x) / 0.0045;
      bump = Math.max(bump, (d.tier === "strong" ? 1 : 0.6) * Math.exp(-z * z));
    }
    out[i * 4] = Math.round(255 * r[i]!);
    out[i * 4 + 1] = Math.round(255 * clamp01(bump));
    out[i * 4 + 2] = Math.round(255 * wide[i]!);
    out[i * 4 + 3] = 255;
  }
  return out;
}

export type Rgb = [number, number, number];

/**
 * Renk dokusu (RGBA8, `STRIP_TEXELS`×2): 1. satır bölümün alt rengi, 2. satır üst rengi (gece göğünün o
 * bölümdeki teması); bölüm geçişleri ~%2 genişlikte yumuşak.
 */
export function paletteTexels(
  sections: readonly { x: number; width: number; theme: number }[],
  themes: readonly { low: Rgb; high: Rgb }[],
): Uint8Array {
  const n = STRIP_TEXELS;
  const fallback = themes[0] ?? { low: [0.27, 0.94, 0.65] as Rgb, high: [0.49, 0.36, 1] as Rgb };
  const raw: { low: Rgb; high: Rgb }[] = [];
  for (let i = 0; i < n; i++) {
    const x = i / (n - 1);
    const s = sections.find((sec) => x >= sec.x && x <= sec.x + sec.width);
    raw.push((s ? themes[s.theme] : undefined) ?? fallback);
  }
  const out = new Uint8Array(n * 2 * 4);
  const half = 5;
  for (let i = 0; i < n; i++) {
    const low: Rgb = [0, 0, 0];
    const high: Rgb = [0, 0, 0];
    let count = 0;
    for (let j = Math.max(0, i - half); j <= Math.min(n - 1, i + half); j++) {
      const c = raw[j]!;
      for (let k = 0; k < 3; k++) {
        low[k]! += c.low[k]!;
        high[k]! += c.high[k]!;
      }
      count++;
    }
    for (let k = 0; k < 3; k++) {
      out[i * 4 + k] = Math.round((255 * low[k]!) / count);
      out[(n + i) * 4 + k] = Math.round((255 * high[k]!) / count);
    }
    out[i * 4 + 3] = 255;
    out[(n + i) * 4 + 3] = 255;
  }
  return out;
}

/** Drop dizisi gölgelendiriciye: (x, güçlüyse 1 değilse 0,5, güven, 0) dörtlüleri. */
export function dropUniforms(drops: readonly { x: number; tier: DropTier; confidence: number }[]): {
  data: Float32Array;
  count: number;
} {
  const data = new Float32Array(STRIP_MAX_DROPS * 4);
  const list = drops.slice(0, STRIP_MAX_DROPS);
  list.forEach((d, i) => {
    data[i * 4] = d.x;
    data[i * 4 + 1] = d.tier === "strong" ? 1 : 0.5;
    data[i * 4 + 2] = d.confidence;
  });
  return { data, count: list.length };
}
