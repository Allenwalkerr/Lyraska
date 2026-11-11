import type { SavedSession } from "./backend";
import { currentPath, type Queue } from "./queue";

/** Çalarken konumun diske yazılma aralığı (ms): kapanış dışında (çökme, elektrik) en çok bu kadarı kaybolur. */
export const SESSION_SAVE_INTERVAL_MS = 15_000;

/** Çalma sırasından ve konumdan kaydedilecek oturum; çalan şarkı yoksa `null`. */
export function savedFrom(queue: Queue, positionSecs: number): SavedSession | null {
  if (currentPath(queue) === null) return null;
  const position = Number.isFinite(positionSecs) && positionSecs > 0 ? positionSecs : 0;
  return {
    paths: queue.paths,
    index: queue.index,
    original: queue.original ?? null,
    positions: queue.positions ?? null,
    positionSecs: position,
  };
}

/** Kaydedilen oturumdan çalma sırası. */
export function queueFromSaved(saved: SavedSession): Queue {
  const queue: Queue = { paths: saved.paths, index: saved.index };
  if (saved.original && saved.positions) {
    queue.original = saved.original;
    queue.positions = saved.positions;
  }
  return queue;
}

/** Sıradan çıkarılan şarkılar için tek satırlık bilgi; çıkarılan yoksa `null`. */
export function removedNote(removed: number): string | null {
  if (removed <= 0) return null;
  return removed === 1
    ? "Önceki oturumdan 1 şarkının dosyası bulunamadı, sıradan çıkarıldı."
    : `Önceki oturumdan ${removed} şarkının dosyası bulunamadı, sıradan çıkarıldı.`;
}

/**
 * Kayıttaki hiçbir şarkının dosyası bulunamadı (ör. takılı olmayan harici disk): kayıt silinmez,
 * bu açılışta sürdürülmez. Kullanıcı başka şarkı açarsa kayıt yenisiyle değişir.
 */
export function unavailableNote(removed: number): string {
  return `Önceki oturumun ${removed} şarkısı bulunamadı (harici disk takılı mı?). Kayıt korundu; başka şarkı açmadan diski takıp yeniden açarsanız kaldığınız yerden sürer.`;
}
