/**
 * Şarkı haritası şeridinin görünümleri (13 Kasım 2026; sahibi bugünküyü "yavan" buldu, sekizini de
 * beğendi: "hepsini ekleyelim, kullanıcı değiştirebilsin"). Hepsi aynı veriyi farklı çizer; Ayarlar →
 * Şarkı haritası şeridi'nden seçilir, varsayılan bugünkü ("Klasik"). A–C DOM ile (`SeekBarDrafts.tsx`),
 * D–G WebGL2 ile (`SeekBarGl.tsx`); WebGL2 taslaklarında drop efekti de seçilir.
 *
 * Burada yalnızca saf hesaplar durur: seçimin saklanması, enerji eğrisi, ölçü noktaları, drop'ların
 * güven kademesi, bölümlerin tahmini adı, telin titreşimi.
 */
import { DROP_CONFIDENCE_MIN, METER_CONFIDENCE_MIN, sectionTheme } from "./songMap";

export type StripStyle = "klasik" | "a" | "b" | "c" | "d" | "e" | "f" | "g";

/** Ayarlar'daki sırayla şerit görünümleri. */
export const STRIP_STYLES: readonly { id: StripStyle; name: string; hint: string }[] = [
  { id: "klasik", name: "Klasik", hint: "Bölüm blokları ve drop işaretleri." },
  { id: "a", name: "Enerji dalgası", hint: "Bölümün renginde akan enerji eğrisi." },
  { id: "b", name: "Lir teli", hint: "Ölçü yıldızları, takımyıldız çizgileri, titreşen tel." },
  { id: "c", name: "Cümle cetveli", hint: "Ayna dalga ve ölçü cetveli; drop'a kaç cümle kaldı." },
  { id: "d", name: "Neon", hint: "Hâleli neon tüp, ıslak zemin yansıması." },
  { id: "e", name: "3B dalga", hint: "Derinliğe uzanan ışıklı dalga sırtları." },
  { id: "f", name: "Yıldız tozu", hint: "Müzikle akan binlerce parçacık." },
  { id: "g", name: "Aurora", hint: "Enerjiyle parlayan kuzey ışığı perdesi." },
];

/** WebGL2 şeritlerinin drop efekti (sıra gölgelendiricideki `uBurstKind`). */
export type DropEffect = "isik" | "simsek" | "supernova";

export const DROP_EFFECTS: readonly { id: DropEffect; name: string; hint: string }[] = [
  {
    id: "isik",
    name: "Işık patlaması",
    hint: "Beyaz çekirdek, ışık hüzmeleri, renkli şok halkaları.",
  },
  { id: "simsek", name: "Şimşek", hint: "Şerit boyunca koşan, dallanan, çakan şimşekler." },
  { id: "supernova", name: "Süpernova", hint: "Işık drop'a çöker, drop anında patlar." },
];

/** Seçimin saklandığı anahtarlar; eski geliştirme bayrağı ilk açılışta okunur. */
export const STRIP_STYLE_KEY = "lyraska.serit";
export const DROP_EFFECT_KEY = "lyraska.seritDrop";
const LEGACY_STYLE_KEY = "lyraska.dev.serit";

/** Saklanan değerden görünüm; tanınmayan her değer (ya da hiç değer) varsayılandır. */
export function parseStripStyle(value: string | null | undefined): StripStyle {
  const v = (value ?? "").trim().toLowerCase();
  return STRIP_STYLES.find((s) => s.id === v)?.id ?? "klasik";
}

export function parseDropEffect(value: string | null | undefined): DropEffect {
  const v = (value ?? "").trim().toLowerCase();
  return DROP_EFFECTS.find((e) => e.id === v)?.id ?? "isik";
}

/** Saklanan görünüm; depolama kapalıysa (ya da hata verirse) varsayılan. */
export function loadStripStyle(): StripStyle {
  try {
    const saved = window.localStorage.getItem(STRIP_STYLE_KEY);
    return parseStripStyle(saved ?? window.localStorage.getItem(LEGACY_STYLE_KEY));
  } catch {
    return "klasik";
  }
}

export function loadDropEffect(): DropEffect {
  try {
    return parseDropEffect(window.localStorage.getItem(DROP_EFFECT_KEY));
  } catch {
    return "isik";
  }
}

export function saveStripLook(style: StripStyle, drop: DropEffect): void {
  try {
    window.localStorage.setItem(STRIP_STYLE_KEY, style);
    window.localStorage.setItem(DROP_EFFECT_KEY, drop);
  } catch {
    /* Kaydedilemezse bir sonraki açılışta varsayılanla başlar. */
  }
}

/** WebGL2 ile çizilen görünümler (D–G): drop efekti yalnızca bunlarda. */
export function isGlStyle(style: StripStyle): style is "d" | "e" | "f" | "g" {
  return style === "d" || style === "e" || style === "f" || style === "g";
}

/**
 * Güçlü drop: güveni bunun üstündekiler belirgin çizilir. Sahibinin kütüphanesinde (656 şarkı,
 * `docs/arastirma/koy-isi`) gösterilen (≥ 0,6) dropların yarısı bunun üstünde: şarkı başına ortanca 1.
 */
export const DROP_STRONG = 0.85;

export type DropTier = "strong" | "normal";

export interface DraftDrop {
  /** Şeritteki yeri (0..1). */
  x: number;
  confidence: number;
  tier: DropTier;
  /** Drop anındaki enerji (0..1; eğrinin o noktası). */
  energy: number;
}

/** Bölümün tahmini adı. Analiz bölümlerin ne olduğunu bilmez: ad, tekrar ve enerjiden tahmindir. */
export type SectionRole = "Giriş" | "Kıta" | "Nakarat" | "Köprü" | "Son";

export interface DraftSection {
  x: number;
  width: number;
  energy: number;
  theme: number;
  label: number;
  role: SectionRole;
}

export interface DraftBar {
  x: number;
  /** 0 sıradan ölçü, 1 dört ölçünün başı, 2 sekiz ölçülük cümlenin başı (bölüm başından sayılır). */
  level: 0 | 1 | 2;
  energy: number;
}

export interface StripDetail {
  durationSecs: number;
  /** Eşit aralıklı, yumuşatılmış enerji (0..1); boşsa bölümlerin enerjisinden basamak. */
  energy: number[];
  sections: DraftSection[];
  /** Ölçü başları; ölçü güveni düşükse boş (yanlış ölçü göstermektense hiç göstermemek). */
  bars: DraftBar[];
  /** Yalnızca gösterilen (güveni ≥ `DROP_CONFIDENCE_MIN`) droplar; zayıf adaylar hiç çizilmez. */
  drops: DraftDrop[];
  /** Ölçü başlarının zamanları (saniye; titreşim için), `bars` ile aynı süzgeçten. */
  downbeats: number[];
}

export interface StripInput {
  sections: { start: number; end: number; energy: number; label: number }[];
  drops: number[];
  dropConfidence?: number[];
  energy: number[];
  downbeats: number[];
  meterConfidence: number;
}

/** Enerji eğrisinin en çok nokta sayısı (şerit ~1800 px: 3 px'te bir nokta yeter). */
export const ENERGY_POINTS = 600;

const clamp01 = (v: number) => (Number.isFinite(v) ? Math.min(1, Math.max(0, v)) : 0);

/** Diziyi `points` kovaya ortalamayla indirir, sonra iki kez üç noktalı ortalamayla yumuşatır. */
export function resampleEnergy(values: readonly number[], points = ENERGY_POINTS): number[] {
  if (values.length === 0 || points <= 0) return [];
  const n = Math.min(points, values.length);
  const out: number[] = [];
  for (let i = 0; i < n; i++) {
    const from = Math.floor((i * values.length) / n);
    const to = Math.max(from + 1, Math.floor(((i + 1) * values.length) / n));
    let sum = 0;
    for (let j = from; j < to; j++) sum += clamp01(values[j] ?? 0);
    out.push(sum / (to - from));
  }
  let smooth = out;
  for (let pass = 0; pass < 2; pass++) {
    smooth = smooth.map((v, i) => {
      const a = smooth[Math.max(0, i - 1)] ?? v;
      const b = smooth[Math.min(smooth.length - 1, i + 1)] ?? v;
      return (a + 2 * v + b) / 4;
    });
  }
  return smooth;
}

/** Eğrinin `x` (0..1) noktasındaki değeri (doğrusal ara değer). */
export function energyAt(energy: readonly number[], x: number): number {
  if (energy.length === 0) return 0;
  const p = clamp01(x) * (energy.length - 1);
  const i = Math.floor(p);
  const a = energy[i] ?? 0;
  const b = energy[Math.min(energy.length - 1, i + 1)] ?? a;
  return a + (b - a) * (p - i);
}

/**
 * Bölümlerin tahmini adı: ilk bölüm sakinse "Giriş", son bölüm sakinse "Son"; birden çok kez
 * gelen bölümlerden enerjisi en yüksek olanı "Nakarat", öbür tekrar edenler "Kıta"; yalnızca bir
 * kez gelen ara bölüm "Köprü". Sakin: şarkının bölüm enerjisi ortancasının altında.
 */
export function sectionRoles(
  sections: readonly { energy: number; label: number }[],
): SectionRole[] {
  if (sections.length === 0) return [];
  const energies = sections.map((s) => s.energy).sort((a, b) => a - b);
  const median = energies[Math.floor(energies.length / 2)] ?? 0;
  const stats = new Map<number, { count: number; sum: number }>();
  for (const s of sections) {
    const st = stats.get(s.label) ?? { count: 0, sum: 0 };
    st.count += 1;
    st.sum += s.energy;
    stats.set(s.label, st);
  }
  let chorus: number | null = null;
  let best = -Infinity;
  for (const [label, st] of stats) {
    const mean = st.sum / st.count;
    if (st.count >= 2 && mean > best) {
      best = mean;
      chorus = label;
    }
  }
  const last = sections.length - 1;
  return sections.map((s, i) => {
    const calm = s.energy < median;
    if (i === 0 && calm && sections.length > 1) return "Giriş";
    if (i === last && calm && sections.length > 2) return "Son";
    if (s.label === chorus) return "Nakarat";
    return (stats.get(s.label)?.count ?? 0) >= 2 ? "Kıta" : "Köprü";
  });
}

/** Bölüm adının yazılacağı bölümler (sıra numarası): şeridin en az %5'i genişlikte ve bir öncekiyle
 * aynı adı taşımayanlar. */
export function shownRoles(
  sections: readonly { width: number; role: SectionRole }[],
  minWidth = 0.05,
): number[] {
  const out: number[] = [];
  sections.forEach((s, i) => {
    if (s.width >= minWidth && s.role !== sections[i - 1]?.role) out.push(i);
  });
  return out;
}

/** Şarkı haritasından taslakların ortak verisi. Süre bilinmiyorsa `null`. */
export function stripDetail(map: StripInput, durationSecs: number): StripDetail | null {
  if (!Number.isFinite(durationSecs) || durationSecs <= 0) return null;
  const x = (t: number) => clamp01(t / durationSecs);
  const inside = (t: number) => Number.isFinite(t) && t >= 0 && t <= durationSecs;
  const raw = map.sections.filter((s) => s.end > s.start && s.start < durationSecs);
  const roles = sectionRoles(raw);
  const sections: DraftSection[] = raw.map((s, i) => ({
    x: x(s.start),
    width: x(Math.min(s.end, durationSecs)) - x(s.start),
    energy: clamp01(s.energy),
    theme: sectionTheme(s.label),
    label: s.label,
    role: roles[i] ?? "Kıta",
  }));
  // Saniyede bir enerji yoksa bölümlerin enerjisinden basamaklı eğri (eski analiz).
  let perSecond = map.energy.slice(0, Math.ceil(durationSecs));
  if (perSecond.length < 2) {
    perSecond = Array.from({ length: Math.max(2, Math.ceil(durationSecs)) }, (_, t) => {
      const s = raw.find((sec) => t >= sec.start && t < sec.end);
      return s ? s.energy : 0;
    });
  }
  const energy = resampleEnergy(perSecond);
  const confident = map.meterConfidence >= METER_CONFIDENCE_MIN;
  const downbeats = confident ? map.downbeats.filter(inside) : [];
  // Cümle başı: bölüm başına en yakın ölçüden sekizer ölçü.
  const sectionOf = (t: number) => raw.findIndex((s) => t >= s.start - 0.5 && t < s.end - 0.5);
  const firstBar = new Map<number, number>();
  const bars: DraftBar[] = downbeats.map((t, index) => {
    const s = sectionOf(t);
    if (!firstBar.has(s)) firstBar.set(s, index);
    const k = index - (firstBar.get(s) ?? 0);
    const level: 0 | 1 | 2 = k % 8 === 0 ? 2 : k % 4 === 0 ? 1 : 0;
    return { x: x(t), level, energy: energyAt(energy, x(t)) };
  });
  const drops: DraftDrop[] = [];
  map.drops.forEach((t, i) => {
    const confidence = map.dropConfidence?.[i] ?? 0;
    if (!inside(t) || confidence < DROP_CONFIDENCE_MIN) return;
    drops.push({
      x: x(t),
      confidence,
      tier: confidence >= DROP_STRONG ? "strong" : "normal",
      energy: energyAt(energy, x(t)),
    });
  });
  return { durationSecs, energy, sections, bars, drops, downbeats };
}

/**
 * SVG yolu (viewBox 0 0 1000 `height`): eğrinin altı dolu alan. `floor` tabanın, `top` en yüksek
 * enerjinin y'si. `mirror` verilirse alan ortadan iki yana açılır (orta çizgi `floor`).
 */
export function energyArea(
  energy: readonly number[],
  {
    height,
    floor,
    top,
    mirror = false,
  }: { height: number; floor: number; top: number; mirror?: boolean },
): string {
  if (energy.length === 0) return "";
  const n = energy.length;
  const px = (i: number) => (n === 1 ? 0 : (i / (n - 1)) * 1000);
  const y = (v: number) => floor - (floor - top) * clamp01(v);
  const fmt = (v: number) => (Math.round(v * 10) / 10).toString();
  const upper = energy.map((v, i) => `${fmt(px(i))},${fmt(y(v))}`);
  if (!mirror) {
    return `M0,${fmt(height)} L${upper.join(" L")} L1000,${fmt(height)} Z`;
  }
  const lower = energy.map((v, i) => `${fmt(px(i))},${fmt(2 * floor - y(v))}`).reverse();
  return `M${upper.join(" L")} L${lower.join(" L")} Z`;
}

/** Eğrinin üst çizgisi (dolgusuz). */
export function energyLine(
  energy: readonly number[],
  { floor, top }: { floor: number; top: number },
): string {
  if (energy.length === 0) return "";
  const n = energy.length;
  const fmt = (v: number) => (Math.round(v * 10) / 10).toString();
  return (
    "M" +
    energy
      .map(
        (v, i) =>
          `${fmt(n === 1 ? 0 : (i / (n - 1)) * 1000)},${fmt(floor - (floor - top) * clamp01(v))}`,
      )
      .join(" L")
  );
}

/** Telin titreşimi bu kadar saniyede 1/e'ye söner. */
export const STRING_DECAY_SECS = 0.22;

/**
 * Lir telinin çalma çizgisindeki titreşimi (0..1): her ölçü başında 1, sonra üstel söner. Ölçü
 * başı yoksa (ölçü güveni düşük) 0. `calm` (epilepsi güvenli modu ya da "animasyonları azalt")
 * açıkken her zaman 0: tel durgundur.
 */
export function stringRing(
  positionSecs: number,
  downbeats: readonly number[],
  calm: boolean,
): number {
  if (calm || downbeats.length === 0 || !Number.isFinite(positionSecs)) return 0;
  let last = -Infinity;
  for (const t of downbeats) {
    if (t <= positionSecs) last = t;
    else break;
  }
  if (!Number.isFinite(last)) return 0;
  return Math.exp(-(positionSecs - last) / STRING_DECAY_SECS);
}

/**
 * Titreşen tel parçasının yolu (viewBox birimi): çalma çizgisi `cx`'te, iki yana `half` genişlikte
 * duran dalga (uçları sabit), genliği `amp`. `phase` titreşimin anı (radyan).
 */
export function stringPath(
  cx: number,
  y: number,
  { half, amp, phase, steps = 24 }: { half: number; amp: number; phase: number; steps?: number },
): string {
  const fmt = (v: number) => (Math.round(v * 100) / 100).toString();
  const pts: string[] = [];
  for (let i = 0; i <= steps; i++) {
    const u = i / steps; // 0..1 boyunca
    const dx = (u * 2 - 1) * half;
    const envelope = Math.sin(Math.PI * u);
    pts.push(`${fmt(cx + dx)},${fmt(y + amp * envelope * Math.sin(phase))}`);
  }
  return "M" + pts.join(" L");
}

/** Fare altındaki noktanın ek bilgisi (ipucunda süreden sonra): bölümün adı, yakınsa drop. */
export function tipDetail(detail: StripDetail, ratio: number): string {
  const section = detail.sections.find((s) => ratio >= s.x && ratio < s.x + s.width);
  // ±%1,5 içinde drop varsa (şerit 1800 px'te ±27 px).
  const near = detail.drops.find((d) => Math.abs(d.x - ratio) <= 0.015);
  const parts: string[] = [];
  if (section) parts.push(section.role);
  if (near) parts.push(near.tier === "strong" ? "güçlü drop" : "drop");
  return parts.join(" · ");
}
