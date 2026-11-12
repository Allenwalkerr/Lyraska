import { useEffect, useRef } from "react";
import { launchFilesTake, logFrontendError, onLaunchFiles } from "../lib/backend";
import { describeError } from "../lib/errorReporting";

/**
 * "Birlikte aç": çalışırken gelen dosyalar (sağ tık → "Birlikte aç → Lyraska" ya da çift tık).
 *
 * Açılıştaki dosyalar ve sürdürmeyle ilişki burada DEĞİL, `usePlayback`'in açılış kararındadır
 * (sahibinin kararı, 11 Kasım 2026: dosyayla açılış sürdürmenin önüne geçer; tek karar yeri orası).
 * Bu hook, o karar verilince (`enabled`) olayı dinlemeye başlar. Çekirdek yolları zaten
 * doğrulamıştır (`launch.rs`). Gelen kutusu dinleyici kaydedildikten SONRA boşaltılır: kayıt
 * sırasında gelen dosya ne olay olarak ne de ilk alışta yakalanırdı (dar yarış).
 */
export function useLaunchFiles(onFiles: (paths: string[]) => void, enabled: boolean): void {
  const handler = useRef(onFiles);
  useEffect(() => {
    handler.current = onFiles;
  });

  useEffect(() => {
    if (!enabled) return;
    let cancelled = false;
    let unlisten: (() => void) | undefined;
    const drain = () => {
      launchFilesTake()
        .then((paths) => {
          // `cancelled` aranmaz: kutu boşaltıldı, yol atılırsa (StrictMode'un ilk bağlanışı) kaybolur.
          if (paths.length > 0) handler.current(paths);
        })
        .catch((e) => {
          logFrontendError(`Birlikte aç dosyaları alınamadı: ${describeError(e)}`).catch(() => {
            /* Günlüğe yazılamazsa yapılacak bir şey yok. */
          });
        });
    };
    onLaunchFiles(drain)
      .then((fn) => {
        if (cancelled) fn();
        else unlisten = fn;
        drain();
      })
      .catch(() => {
        drain();
      });
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [enabled]);
}
