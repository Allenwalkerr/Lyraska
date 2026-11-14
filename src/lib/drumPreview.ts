import type { DirectorFrame } from "./backend";

/**
 * Davulun sahnelere örnek tepkisi (geliştirme bayrağı; geçici). Hangi sahnenin davula nasıl tepki
 * vereceği proje sahibinin görsel kararıdır (14 Kasım 2026: "Hiçbiri şimdilik"): varsayılan görünüm değişmez,
 * örnekler yalnızca `localStorage`'da `lyraska.davulTaslak` = `"1"` iken görünür (kayıtlar
 * `docs/gorsel/davul-taslak/`; test sürümünde geliştirici araçları olmadığından bayrak yalnızca geliştirici
 * derlemesinde ve tarayıcıda açılır). Örnekler:
 *
 * - **Gece göğü:** bas davulda kuzey ışıkları "nefes alır" (perde biraz güçlenir), trampette
 *   yıldızların bir kısmı çakar.
 * - **Gece otoyolu:** bas davulda sokak lambaları parlar, trampette orta şerit çizgileri parıldar.
 *
 * Epilepsi güvenli modunda örnekler kapalıdır (davul yeni parlama kaynağı eklemez); "animasyonları
 * azalt" açıkken de kapalıdır. Davul bilgisi Görsel Yönetmen'in notundan gelir (`rhythm.drum`,
 * `rhythm.drumPulse`): "Davul paketi" yoksa ya da şarkının davul parçası henüz hesaplanmadıysa
 * tür hep "none"dır ve örnekler hiçbir şey yapmaz.
 */
export const DRUM_PREVIEW_KEY = "lyraska.davulTaslak";

/** Geliştirme bayrağı açık mı? (Depolama okunamazsa kapalı.) */
export function drumPreviewEnabled(): boolean {
  try {
    return window.localStorage.getItem(DRUM_PREVIEW_KEY) === "1";
  } catch {
    return false;
  }
}

/** Örnek tepkinin gücü: bas davul ve trampet (0..1; o anda çalmayan 0). */
export interface DrumReaction {
  kick: number;
  snare: number;
}

export const NO_DRUM: DrumReaction = { kick: 0, snare: 0 };

/**
 * Yönetmen notundan örnek tepki. Bayrak kapalıysa, güvenli modda, "animasyonları azalt"ta ya da not
 * yoksa sıfır.
 */
export function drumReaction(
  director: DirectorFrame | null | undefined,
  options: { enabled: boolean; safe: boolean; reducedMotion: boolean },
): DrumReaction {
  if (!options.enabled || options.safe || options.reducedMotion || !director) return NO_DRUM;
  const raw = director.rhythm.drumPulse;
  const pulse = Number.isFinite(raw) ? Math.min(1, Math.max(0, raw)) : 0;
  switch (director.rhythm.drum) {
    case "kick":
      return { kick: pulse, snare: 0 };
    case "snare":
      return { kick: 0, snare: pulse };
    default:
      return NO_DRUM;
  }
}
