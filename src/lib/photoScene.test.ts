import { describe, expect, it } from "vitest";
import {
  BAR_DUTY,
  PHOTO_BARS,
  barColors,
  barGeometry,
  clockText,
  coreColor,
  coreRects,
  displayUpper,
  dominantColor,
  glowFilter,
  glowRects,
  isTurkishText,
  relativeLuminance,
  targetExtents,
  type Rgb,
} from "./photoScene";

describe("kendi resmin sahnesi: görünüş (örnek videolardan ölçülen)", () => {
  it("çubuklar çizgiden yalnızca aşağı sarkar, kenardan kenara 200 çubuk", () => {
    const g = barGeometry(1920, 1080);
    expect(g.top).toBe(540);
    expect(g.pitch).toBeCloseTo(1920 / 199);
    expect(g.core).toBeCloseTo(BAR_DUTY * g.pitch);
    expect(g.rest).toBeCloseTo(0.0033 * 1080);
    expect(g.cap).toBeCloseTo(0.45 * 1080);
    const extents = targetExtents([0, 1, 0.5], g);
    expect(extents[0]).toBeCloseTo(g.rest);
    expect(extents[1]).toBeCloseTo(g.cap);
    expect(extents[2]).toBeCloseTo((g.rest + g.cap) / 2);
    const rects = coreRects(extents, g);
    expect(rects[0]!.y).toBe(540); // üst kenar çizgide: yukarı uzanmaz
    expect(rects[1]!.height).toBeCloseTo(g.cap);
    expect(rects[0]!.x + rects[0]!.width / 2).toBeCloseTo(0); // ilk çubuk sol kenarda
    const last = coreRects(new Array<number>(PHOTO_BARS).fill(4), g)[PHOTO_BARS - 1]!;
    expect(last.x + last.width / 2).toBeCloseTo(1920); // son çubuk sağ kenarda
    // Işıltı dikdörtgenleri çubuk aralığı genişliğinde, örtüşmez.
    const glows = glowRects([10, 10], g);
    expect(glows[0]!.width).toBeCloseTo(g.pitch);
    expect(glows[1]!.x).toBeCloseTo(glows[0]!.x + glows[0]!.width);
  });

  it("öz beyaza yakın (ışıltının %12'si), ışıltı aynı parlaklıkta", () => {
    // Örnekte kırmızı çubuğun özü (254, 226, 230).
    expect(coreColor([255, 0, 23])).toEqual([255, 224, 227]);
    expect(coreColor([255, 255, 255])).toEqual([255, 255, 255]);
    expect(barColors([255, 0, 23]).glowAlpha).toBeCloseTo(1, 2);
    // Beyaz ışıltı kırmızıyla aynı parlaklığı ekler: saydamlığı ~0,21.
    const white = barColors([255, 255, 255]);
    expect(white.glowAlpha).toBeCloseTo(0.2126, 3);
    expect(white.glowAlpha * relativeLuminance(white.glow)).toBeCloseTo(
      relativeLuminance([255, 0, 0]),
      3,
    );
  });

  it("baskın renk: kırmızı resimde saf kırmızı, çok renkli açık resimde beyaz", () => {
    const pixels = (rgb: Rgb, n: number) => Array.from({ length: n }, () => [...rgb, 255]).flat();
    // Çoğu koyu kırmızı, beyaz tüyler, biraz pembe (örnek resim gibi).
    const red = dominantColor([
      ...pixels([53, 14, 21], 40),
      ...pixels([250, 240, 236], 25),
      ...pixels([220, 180, 178], 15),
      ...pixels([110, 45, 55], 20),
    ]);
    expect(red[0]).toBe(255);
    expect(red[1]).toBeLessThan(40);
    expect(red[2]).toBeLessThan(60);
    // Lacivert, ten rengi, açık gök mavisi, kahverengi: tonlar birbirini götürür, beyaz.
    const mixed = dominantColor([
      ...pixels([39, 31, 60], 30),
      ...pixels([215, 185, 145], 20),
      ...pixels([190, 220, 236], 25),
      ...pixels([120, 80, 50], 10),
      ...pixels([150, 158, 158], 15),
    ]);
    expect(Math.min(...mixed)).toBeGreaterThan(225);
    // Renksiz resim ve boş örnek: beyaz. Tek renkli mavi resim: mavi.
    expect(dominantColor(pixels([90, 90, 90], 50))).toEqual([255, 255, 255]);
    expect(dominantColor([])).toEqual([255, 255, 255]);
    const blue = dominantColor(pixels([20, 40, 200], 50));
    expect(blue[2]).toBe(255);
    expect(blue[0]).toBeLessThan(40);
  });

  it("baskın ton en yakın saf renge oturur: pembe-kızıl resimde saf kırmızı (orijinal video gibi)", () => {
    // Sahibinin resmi (30 Ekim): renklerin çoğu 340–350° (pembe kanat, kızıl zemin); orijinal videonun
    // çubukları saf kırmızı (ton ≈ 0–6°), resimden aynen alınan ton pembemsi kızıldı (346°).
    const pixels = (rgb: Rgb, n: number) => Array.from({ length: n }, () => [...rgb, 255]).flat();
    const crimson = dominantColor([
      ...pixels([120, 20, 50], 40),
      ...pixels([230, 150, 180], 30),
      ...pixels([250, 235, 240], 20),
    ]);
    expect(crimson).toEqual([255, 0, 0]);
    // Saf renkler: turuncu, sarı, yeşil, camgöbeği, mavi, mor, pembe kendine oturur.
    expect(dominantColor(pixels([200, 100, 20], 50))).toEqual([255, 128, 0]);
    expect(dominantColor(pixels([20, 60, 210], 50))).toEqual([0, 0, 255]);
    expect(dominantColor(pixels([150, 30, 200], 50))).toEqual([170, 0, 255]);
  });

  it("soluk tek renkli resimde (bej) çizgi de soluk: parlak turuncu değil", () => {
    const pixels = (rgb: Rgb, n: number) => Array.from({ length: n }, () => [...rgb, 255]).flat();
    const beige = dominantColor([...pixels([222, 205, 180], 70), ...pixels([200, 182, 160], 30)]);
    expect(Math.min(...beige)).toBeGreaterThan(190);
    // Koyu ama canlı kırmızı (doygunluk 0,8) yine tam canlı kırmızı.
    const crimson = dominantColor(pixels([150, 20, 40], 50));
    expect(crimson[0]).toBe(255);
    expect(crimson[1]).toBeLessThan(40);
  });
  it("ışıltı bulanıklığı ekran ölçeğiyle büyür: σ CSS pikselinde kalır", () => {
    // Tuvalin dönüşümü (setTransform) süzgeç uzunluklarını ölçeklemez: σ cihaz pikseline çevrilir.
    expect(glowFilter(3.9, 1)).toBe("blur(3.9px)");
    expect(glowFilter(3.9, 2)).toBe("blur(7.8px)");
    expect(glowFilter(4, 0.5)).toBe("blur(2px)");
  });
});

describe("kendi resmin sahnesi: yazılar", () => {
  it("büyük harf: İngilizce adda I, Türkçe harfli adda İ", () => {
    expect(displayUpper("Flying High")).toBe("FLYING HIGH");
    expect(displayUpper("DJ Splash Remix")).toBe("DJ SPLASH REMIX");
    expect(displayUpper("Şirin")).toBe("ŞİRİN");
    expect(displayUpper("Gülpembe")).toBe("GÜLPEMBE");
  });

  it("büyük harf kuralı adla sanatçı birlikte seçilir", () => {
    // "Kelimeler"de Türkçeye özgü harf yok; sanatçısı Türkçe harfliyse Türkçe kural.
    const turkish = isTurkishText("Kelimeler", "Şebnem Ferah");
    expect(turkish).toBe(true);
    expect(displayUpper("Kelimeler", turkish)).toBe("KELİMELER");
    expect(displayUpper("Şebnem Ferah", turkish)).toBe("ŞEBNEM FERAH");
    // İkisinde de yoksa İngilizce kural.
    const english = isTurkishText("Flying High", "DJ Splash Remix");
    expect(english).toBe(false);
    expect(displayUpper("Flying High", english)).toBe("FLYING HIGH");
    expect(isTurkishText(null, undefined, "")).toBe(false);
  });

  it("parlaklık ve süre yazısı", () => {
    expect(relativeLuminance([255, 255, 255])).toBeCloseTo(1);
    expect(relativeLuminance([0, 0, 0])).toBe(0);
    expect(clockText(25.9)).toBe("00:25");
    expect(clockText(3725)).toBe("1:02:05");
    expect(clockText(Number.NaN)).toBe("00:00");
  });
});
