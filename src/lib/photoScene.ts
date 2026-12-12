/**
 * "Kendi resmin" sahnesinin saf hesapları: kullanıcının resmi arka planda, ortada şarkıyla oynayan
 * ışık çizgisi, üstünde şarkının adı ve süre.
 *
 * Görünüş proje sahibinin örnek videolarından ölçüldü (docs/arastirma/kendi-resmin/):
 * - Çizgi ekranın tam ortasında; çubuklar yalnızca **aşağı** sarkar (üst kenarları düz bir çizgi).
 *   Sessizlikte her çubuk ekran yüksekliğinin ~%0,33'ü kadar kısa bir çentik: noktalı çizgi.
 * - 200 çubuk kenardan kenara (ilk çubuk sol kenarda, son çubuk sağ kenarda); çubuk ince: aralığın
 *   %32'si. Her çubuk tek bir frekanstır (src-tauri/src/audio/spectrum.rs: 20 Hz – 2 kHz doğrusal).
 * - Çubuğun özü neredeyse beyaz (ışıltı renginin %12'si karışır: örnekte (254, 226, 230)), çevresi
 *   resmin baskın rengiyle parlar. Işıltı, çubuk aralığı genişliğinde bir dikdörtgenin Gauss
 *   bulanıklığıdır (σ = aralığın 0,6'sı); örnekte yatay kesit bu modele %5 içinde uyuyor.
 * - Işık **eklenir** (tuval `mix-blend-mode: plus-lighter`): kırmızı ışıltı koyu kırmızı zemini
 *   parlatır, beyaz tüyün üstünde ise bir şey değiştirmez (örnekte de öyle). Koyu bant ya da
 *   karartma yoktur.
 */

/** Çubuk sayısı (soldan sağa bastan tize). */
export const PHOTO_BARS = 200;
/** Çubuğun (özün) genişliğinin çubuk aralığına oranı (örnekte 3,5 / 10,9). */
export const BAR_DUTY = 0.32;
/** Işıltı dikdörtgeninin genişliği ve bulanıklığı (σ), çubuk aralığı cinsinden. */
export const GLOW_WIDTH = 1;
export const GLOW_SIGMA = 0.6;
/**
 * Işıltının parlaklığı: ışıltı renginin bağıl parlaklığı bunu geçerse saydamlığı o oranda azalır
 * (kırmızıda 1, beyazda 0,21). Örneklerde de beyaz ışıltı kırmızıdan sönüktü; ikisinin eklediği
 * parlaklık yakın (ölçülen oran 0,76).
 */
export const GLOW_LUMINANCE = 0.2126;
/** Özün rengine karışan ışıltı payı (geri kalanı beyaz). */
export const CORE_TINT = 0.12;
/** Çizginin yüksekliği (ekranın oranı). */
export const LINE_Y = 0.5;
/** Sessizlikte çubuğun boyu (ekran yüksekliğinin oranı; en az 2 piksel). */
export const REST_FRACTION = 0.0033;
/** Çubuğun en büyük boyu (ekran yüksekliğinin oranı): seviye 1. */
export const MAX_EXTENT_FRACTION = 0.45;

export type Rgb = [number, number, number];

/** sRGB bileşeninden doğrusal ışığa (WCAG bağıl parlaklık). */
function linearRaw(channel: number): number {
  const c = channel / 255;
  return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
}

/** 0..255 tamsayılar için önceden hesaplanmış (resim ölçümü hızlı olsun). */
const LINEAR = Float64Array.from({ length: 256 }, (_, i) => linearRaw(i));

function linear(channel: number): number {
  return Number.isInteger(channel) && channel >= 0 && channel <= 255
    ? LINEAR[channel]!
    : linearRaw(channel);
}

/** WCAG bağıl parlaklık (0..1). */
export function relativeLuminance([r, g, b]: Rgb): number {
  return 0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b);
}

/** Çubukların ekrandaki ölçüleri (CSS piksel). */
export interface BarGeometry {
  width: number;
  height: number;
  /** Çubuk aralığı: çubuk ortaları `k · pitch` (ilk sol kenarda, son sağ kenarda). */
  pitch: number;
  /** Özün genişliği. */
  core: number;
  /** Işıltı dikdörtgeninin genişliği ve bulanıklığı (σ). */
  glowWidth: number;
  sigma: number;
  /** Çizginin yüksekliği (çubukların üst kenarı). */
  top: number;
  /** Sessizlikteki ve en büyük boy. */
  rest: number;
  cap: number;
}

export function barGeometry(width: number, height: number): BarGeometry {
  const pitch = width / Math.max(1, PHOTO_BARS - 1);
  return {
    width,
    height,
    pitch,
    core: Math.max(1, BAR_DUTY * pitch),
    glowWidth: GLOW_WIDTH * pitch,
    sigma: Math.max(0.5, GLOW_SIGMA * pitch),
    top: height * LINE_Y,
    rest: Math.max(2, REST_FRACTION * height),
    cap: Math.max(2, MAX_EXTENT_FRACTION * height),
  };
}

/** Işıltı rengi ve saydamlığı, özün rengi. */
export interface BarColors {
  glow: Rgb;
  /** Işıltının saydamlığı (`GLOW_LUMINANCE`). */
  glowAlpha: number;
  core: Rgb;
}

/**
 * Işıltının tuval süzgeci. Tuvalin dönüşümü (`setTransform(ratio, …)`) süzgecin uzunluklarını
 * ölçeklemez (HTML tuval tanımı; Chromium da böyle): σ CSS pikselinden cihaz pikseline elle
 * çevrilir.
 */
export function glowFilter(sigma: number, ratio: number): string {
  return `blur(${sigma * ratio}px)`;
}

/** Işıltı renginden çubuğun renkleri: öz beyaza yakın (`CORE_TINT`), ışıltı aynı parlaklıkta. */
export function barColors(glow: Rgb): BarColors {
  const lum = relativeLuminance(glow);
  return {
    glow,
    glowAlpha: lum > GLOW_LUMINANCE ? GLOW_LUMINANCE / lum : 1,
    core: coreColor(glow),
  };
}

/** Özün rengi: beyaz, ışıltı renginden `CORE_TINT` kadar. */
export function coreColor([r, g, b]: Rgb): Rgb {
  const mix = (c: number) => Math.round(255 - (255 - c) * CORE_TINT);
  return [mix(r), mix(g), mix(b)];
}

/** Seviyelerden (0..1) hedef boylar: sessizlik boyundan en büyük boya doğrusal. */
export function targetExtents(levels: readonly number[], geometry: BarGeometry): number[] {
  const { rest, cap } = geometry;
  return levels.map((v) => rest + Math.max(0, Math.min(1, v)) * (cap - rest));
}

/** Çubuğun ekrandaki dikdörtgeni. */
export interface BarRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** Çubukların özleri: ortaları `k · pitch`, üst kenarları çizgide, boyları `extents`. */
export function coreRects(extents: readonly number[], geometry: BarGeometry): BarRect[] {
  const { pitch, core, top } = geometry;
  return extents.map((e, k) => ({ x: k * pitch - core / 2, y: top, width: core, height: e }));
}

/** Işıltı dikdörtgenleri (bulanıklaştırılarak çizilir): çubuk aralığı genişliğinde. */
export function glowRects(extents: readonly number[], geometry: BarGeometry): BarRect[] {
  const { pitch, glowWidth, top } = geometry;
  return extents.map((e, k) => ({
    x: k * pitch - glowWidth / 2,
    y: top,
    width: glowWidth,
    height: e,
  }));
}

/** RGB → ton (0..1), renklilik (en büyük − en küçük, 0..1). */
function hueChroma(r: number, g: number, b: number): [number, number] {
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const d = max - min;
  if (d === 0) return [0, 0];
  const h = max === r ? ((g - b) / d + 6) % 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return [h / 6, d / 255];
}

/** Ton (0..1), doygunluk, parlaklık 1 → RGB. */
function fromHsv(h: number, s: number): Rgb {
  const f = (n: number) => {
    const k = (n + h * 6) % 6;
    return Math.round(255 * (1 - s * Math.max(0, Math.min(k, 4 - k, 1))));
  };
  return [f(5), f(3), f(1)];
}

/** Resimden renk bulunamazsa (resim yok) çizginin rengi: programın vurgu yeşili. */
export const DEFAULT_ACCENT: Rgb = [70, 240, 166];

/**
 * Resmin baskın rengi (RGBA pikseller, küçültülmüş resimden). Her pikselin tonu renkliliğiyle
 * (en büyük − en küçük bileşen) ağırlıklı bir yön; yönlerin ortalaması baskın tonu verir.
 * Ortalamanın uzunluğunun ortalama renkliliğe oranı (tutarlılık) resmin tek bir renge mi
 * boyandığını söyler: kırmızı resimde 0,99, çok renkli açık resimde 0,28. Renk o tonun kendisidir,
 * parlaklığı tam (ışık): tek renkli resimde saf ton, çok renkli ya da renksiz resimde beyaz.
 * Örnekteki kırmızı çubukların ışıltısı da saf kırmızıydı (doygunluk ≈ 0,97); resmin kendi
 * kırmızısı koyu (doygunluk 0,76) olduğundan onu parlatmak pembe verirdi. Resmin kendi rengi
 * soluksa (bej, pastel) çizgi de soluk ya da beyaz: soluk resme parlak turuncu çizgi yakışmaz.
 * Ton en yakın saf tona oturur ([`nearestPureHue`]).
 */
export function dominantColor(rgba: ArrayLike<number>): Rgb {
  let x = 0;
  let y = 0;
  let chroma = 0;
  let count = 0;
  // Renkliliğe göre ağırlıklı HSV doygunluğu: koyu ama canlı renk (koyu kırmızı) yüksek, açık
  // ama soluk renk (bej) düşük.
  let saturationSum = 0;
  for (let i = 0; i + 3 < rgba.length; i += 4) {
    const alpha = (rgba[i + 3] ?? 255) / 255;
    const [h, c] = hueChroma(rgba[i]!, rgba[i + 1]!, rgba[i + 2]!);
    const max = Math.max(rgba[i]!, rgba[i + 1]!, rgba[i + 2]!);
    x += Math.cos(h * 2 * Math.PI) * c * alpha;
    y += Math.sin(h * 2 * Math.PI) * c * alpha;
    chroma += c * alpha;
    count += alpha;
    if (max > 0) saturationSum += ((c * 255) / max) * c * alpha;
  }
  if (count === 0) return [255, 255, 255];
  const coherence = chroma > 0 ? Math.hypot(x, y) / chroma : 0;
  // Tutarlılık 0,5'in altında beyaz, 0,9'un üstünde saf ton; renksiz resimde (ortalama
  // renklilik 0,08'in altı) beyaza doğru.
  // Resmin kendi doygunluğu (renkliliğe göre ağırlıklı) 0,2'nin altında beyaz, 0,45'in üstünde
  // tam canlı: örnek kırmızı resim 0,52 (beyaz tüyleriyle) → tam canlı kırmızı; bej 0,2 → beyaz.
  const own = chroma > 0 ? saturationSum / chroma : 0;
  const saturation =
    Math.max(0, Math.min(1, (coherence - 0.5) / 0.4)) *
    Math.max(0, Math.min(1, chroma / count / 0.08)) *
    Math.max(0, Math.min(1, (own - 0.2) / 0.25));
  const hue = nearestPureHue((Math.atan2(y, x) / (2 * Math.PI) + 1) % 1);
  return fromHsv(hue, saturation);
}

/**
 * Çubukların seçilebileceği saf tonlar (0..1): kırmızı, turuncu, sarı, yeşil, camgöbeği, mavi, mor,
 * pembe. Örnek videoların yapımcısı rengi resimden hesaplamıyor, saf bir renk seçiyor: sahibinin
 * resminde renklerin çoğu 340–350° (pembe kanat, kızıl zemin) iken orijinalin çubukları saf kırmızı
 * (ton ≈ 0–6°; 30 Ekim, sahibinin seçimi). Baskın ton en yakın saf tona oturur.
 */
export const PURE_HUES = [0, 30, 60, 120, 180, 240, 280, 320].map((d) => d / 360);

/** Tonun (0..1, çember) en yakın saf ton karşılığı. */
export function nearestPureHue(hue: number): number {
  const distance = (h: number) => {
    const d = Math.abs(h - hue) % 1;
    return Math.min(d, 1 - d);
  };
  return PURE_HUES.reduce((best, h) => (distance(h) < distance(best) ? h : best), PURE_HUES[0]!);
}

/** Türkçeye özgü harfler: şarkının adında ya da sanatçısında biri varsa Türkçe kuralı. */
const TURKISH_LETTERS = /[çğıöşüÇĞİÖŞÜ]/;

/** Yazılardan biri Türkçeye özgü harf içeriyor mu (büyük harfe çevirme kuralı için). */
export function isTurkishText(...texts: readonly (string | null | undefined)[]): boolean {
  return texts.some((t) => !!t && TURKISH_LETTERS.test(t));
}

/**
 * Yazının büyük harflisi: `turkish` ise Türkçe kuralıyla (i → İ, ı → I), değilse İngilizce
 * kuralıyla. Kural şarkının adı ve sanatçısı birlikte bakılarak seçilir (`isTurkishText`):
 * "Kelimeler" tek başına Türkçe harf taşımaz, ama sanatçısı "Şebnem Ferah" ise "KELİMELER".
 */
export function displayUpper(text: string, turkish = isTurkishText(text)): string {
  return text.toLocaleUpperCase(turkish ? "tr" : "en");
}

/** Süre "00:25" biçiminde; bir saati geçince "1:02:05". */
export function clockText(seconds: number): string {
  const total = Math.max(0, Math.floor(Number.isFinite(seconds) ? seconds : 0));
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  const two = (n: number) => String(n).padStart(2, "0");
  return h > 0 ? `${h}:${two(m)}:${two(s)}` : `${two(m)}:${two(s)}`;
}
