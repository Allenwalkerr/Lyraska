/**
 * Söz zamanlaması denetiminin sınırları (scripts/check-scenes.mjs): tek tük düzensiz kare (vsync
 * kaçması, çöp toplama) bir olayı bir iki kare kaydırabilir; sistematik bir kare gecikme ise her ölçümü
 * aşar. Sınır yarım karedir: 60 Hz'te 8 ms (değişmez); CI makinesi yavaşken (kareler 17 ms'den uzun)
 * ölçülen karenin yarısı. Bir karelik gecikme yine her zaman yakalanır: denetimin sıkı yolu kareler 20 ms'den
 * kısayken çalışır, yarım kare de 10 ms'nin altında kalır.
 */

/** 60 Hz'te yarım kare (ms): oynatma saatinin tahmini (bildirimler arası yerel saat, IPC) birkaç ms oynar. */
export const LYRIC_TOLERANCE_MS = 8;
/** Bundan uzun kareler (ms) 60 Hz'in altındadır; 60 Hz'in kendi titremesi (16,6–16,8 ms) sınırı oynatmaz. */
export const LYRIC_SLOW_FRAME_MS = 17;
/** Tek bir düzensiz karede kabul edilen en büyük sapma (ms; bir kare ve biraz pay). */
export const LYRIC_FRAME_LIMIT_MS = 20;

/** Ölçülen ortanca kare süresine (ms) göre yarım kare sınırı: 60 Hz'te ve daha hızlıda 8 ms. */
export function lyricTolerance(frameMs) {
  return frameMs > LYRIC_SLOW_FRAME_MS ? frameMs / 2 : LYRIC_TOLERANCE_MS;
}

/**
 * Söz saatinin sapmaları (ms) için hüküm: %95'i yarım karenin, %99'u bir karenin (ve payın) içinde
 * olmalı.
 */
export function lyricClockVerdict(errors, frameMs) {
  const sorted = errors.map(Math.abs).sort((a, b) => a - b);
  const p95 = sorted[Math.floor(errors.length * 0.95)] ?? 0;
  const p99 = sorted[Math.floor(errors.length * 0.99)] ?? 0;
  return { p95, p99, ok: p95 <= lyricTolerance(frameMs) && p99 <= LYRIC_FRAME_LIMIT_MS };
}

/** Programın kare süresi tahmini son bu kadar aralığın ortancasıdır (src/lib/clock.ts `FRAME_HISTORY`). */
export const FRAME_HISTORY = 15;

/**
 * Programın bir sonraki karenin süresi için o ana dek bildiği tahmin (ms): son `FRAME_HISTORY`
 * aralığın ortancası, ama son aralıktan uzun değil (`FrameClock.frameMs`, src/lib/clock.ts; 4–240 Hz
 * sınırı dahil). `gaps`: bu kareye kadar ölçülen ardışık kare aralıkları (ms).
 */
export function programFrameMs(gaps) {
  const recent = gaps.filter((g) => g > 0).slice(-FRAME_HISTORY);
  if (recent.length === 0) return 1000 / 60;
  const sorted = [...recent].sort((a, b) => a - b);
  const estimate = Math.min(sorted[sorted.length >> 1], recent.at(-1));
  return Math.min(250, Math.max(1000 / 240, estimate));
}

/**
 * Söz saati ölçümünde bir karenin ekranda göründüğü anın aralığı (şarkı saniyesi değil, `at` ile aynı
 * saatte ms): programın tahmini (`predictedMs`) ile gerçekte gelen sonraki karenin (`gapMs`) arasında.
 * Sonraki kare önceden bilinemez: 16,7 ↔ 33,3 ms arasında titreyen karelerde (yavaş, yazılımla çizen
 * koşucu) program tahminini son aralıklardan yapar ve tahminle gerçek arasındaki fark kadar sapma
 * kaçınılmazdır; ölçüm bunu programın hatası saymaz. Kareler düzenliyse (tahmin = gerçek) aralık bir
 * noktadır ve sistematik gecikme yine tam yakalanır.
 */
export function shownRange(at, gapMs, predictedMs) {
  return { lo: at + Math.min(gapMs, predictedMs), hi: at + Math.max(gapMs, predictedMs) };
}
