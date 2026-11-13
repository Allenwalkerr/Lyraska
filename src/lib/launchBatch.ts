/**
 * "Birlikte aç" toplama penceresi. Windows'ta `"%1"` ile Explorer, seçili HER dosya için ayrı bir
 * süreç başlatır; çalışan kopyaya dosyalar birkaç parti hâlinde, birkaç yüz ms arayla gelir. Her
 * parti kuyruğu değiştirseydi 10 dosyadan yalnızca sonuncusu çalardı.
 *
 * Kural: bir "açılış oturumu"nun ilk partisi kuyruğu değiştirip çalar; son partiden sonra
 * `LAUNCH_JOIN_MS` içinde gelen partiler kuyruğun SONUNA eklenir (pencere her partide uzar, ama
 * ilk partiden `LAUNCH_JOIN_MAX_MS` sonra kapanır); pencere kapandıktan sonra gelen parti yeni bir
 * açılıştır ve kuyruğu yine değiştirir.
 */
export const LAUNCH_JOIN_MS = 1500;
export const LAUNCH_JOIN_MAX_MS = 15000;

/** Açık toplama penceresi: ilk partinin ve son partinin zamanı (ms). */
export interface LaunchWindow {
  start: number;
  last: number;
}

export interface LaunchDecision {
  /** `replace`: kuyruğu bu dosyalarla değiştir ve çal; `append`: kuyruğun sonuna ekle. */
  mode: "replace" | "append";
  window: LaunchWindow;
}

/** `now` anında gelen parti için karar ve yeni pencere. */
export function decideLaunch(window: LaunchWindow | null, now: number): LaunchDecision {
  const open =
    window !== null &&
    now - window.last <= LAUNCH_JOIN_MS &&
    now - window.start <= LAUNCH_JOIN_MAX_MS;
  return open
    ? { mode: "append", window: { start: window.start, last: now } }
    : { mode: "replace", window: { start: now, last: now } };
}
