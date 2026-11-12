import { useEffect, useRef } from "react";
import { launchFilesTake, logFrontendError, onLaunchFiles } from "../lib/backend";
import { describeError } from "../lib/errorReporting";

/**
 * "Birlikte aç": Windows'ta bir müzik dosyasına sağ tık → "Birlikte aç → Lyraska" ya da çift tık.
 *
 * KARAR (proje sahibi, 11 Kasım 2026): dosyayla açılış, kaldığı yerden sürdürmenin önüne geçer.
 * Açılışta ve çalışırken gelen dosyaların tek karar yeri burasıdır: çekirdeğin gelen kutusunda dosya
 * varsa `onFiles` onları çalar; sürdürme özelliği (ayrı iş) açılışta önce `takeLaunchFiles`
 * sonucuna bakmalı ve dosya geldiyse sürdürülen sırayı açmamalıdır. Çekirdek yolları zaten
 * doğrulamıştır (`launch.rs`); burada yeniden doğrulanmaz.
 *
 * Gelen kutusu açılışta bir kez, sonra her olayda boşaltılır: arayüz dinleyiciyi kurmadan gelen
 * dosya kaybolmaz.
 */
export function useLaunchFiles(onFiles: (paths: string[]) => void): void {
  const handler = useRef(onFiles);
  useEffect(() => {
    handler.current = onFiles;
  });

  useEffect(() => {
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
      .then((fn) => (cancelled ? fn() : (unlisten = fn)))
      .catch(() => {
        /* Dinlenemezse yalnızca açılıştaki dosya çalınır. */
      });
    drain();
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);
}
