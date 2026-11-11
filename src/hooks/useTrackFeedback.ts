import { useCallback, useEffect, useRef, useState } from "react";
import { setTrackFeedback, trackFeedback } from "../lib/backend";
import { LISTENING_CLEARED_EVENT } from "../lib/listeningEvents";

/** Açık geri bildirim: 1 beğen, -1 beğenme, `null` yok. */
export type Feedback = 1 | -1 | null;

export interface TrackFeedback {
  value: Feedback;
  /** Beğen / beğenme düğmesi: seçili olana tekrar basmak geri alır. */
  toggle: (choice: 1 | -1) => void;
}

interface Entry {
  path: string;
  value: Feedback;
}

function normalize(raw: number | null | undefined): Feedback {
  return raw === 1 ? 1 : raw === -1 ? -1 : null;
}

/**
 * Çalan şarkının beğen / beğenme durumu. Kayıt çekirdektedir (çalan dinlemeye yazılır, sonraki
 * dinlemeye taşınmaz; şarkının geçerli tercihi en son verilendir). Şarkı değişince (ya da şarkı
 * kalmayınca) önceki şarkının durumu bırakılır; dinleme geçmişi silinince sıfırlanır.
 *
 * Basış ekrana hemen yansır. Komutlar sırayla gider: önceki dönmeden yeni basış gelirse son
 * istenen kazanır. Yazılamazsa, son basış hataysa, çekirdeğin en son onayladığı duruma dönülür.
 */
export function useTrackFeedback(trackPath: string | null): TrackFeedback {
  const [state, setState] = useState<Entry | null>(null);
  // Ekrandaki durumun her basışta anında güncellenen kopyası (art arda hızlı basışlar için).
  const shown = useRef<Entry | null>(null);
  // Çekirdeğin en son onayladığı durum.
  const confirmed = useRef<Entry | null>(null);
  const queue = useRef<Promise<void>>(Promise.resolve());
  const latest = useRef(0);

  const show = useCallback((entry: Entry | null) => {
    shown.current = entry;
    setState(entry);
  }, []);

  useEffect(() => {
    if (!trackPath) {
      // Şarkı kalmadı: eski durum bırakılır (`value` yola bakar; aynı şarkı gelince yeniden okunur).
      confirmed.current = null;
      shown.current = null;
      return;
    }
    let cancelled = false;
    const read = () =>
      Promise.resolve()
        .then(() => trackFeedback(trackPath))
        .then((raw) => {
          if (cancelled) return;
          const entry = { path: trackPath, value: normalize(raw) };
          confirmed.current = entry;
          // Okuma dönmeden kullanıcı bastıysa onun seçimi geçerli kalır.
          if (shown.current?.path !== trackPath) show(entry);
        })
        .catch(() => {
          /* Okunamazsa düğmeler boş görünür. */
        });
    void read();
    // Dinleme geçmişi silinince bayat tercih kalmasın.
    const onCleared = () => {
      confirmed.current = { path: trackPath, value: null };
      show({ path: trackPath, value: null });
    };
    window.addEventListener(LISTENING_CLEARED_EVENT, onCleared);
    return () => {
      cancelled = true;
      window.removeEventListener(LISTENING_CLEARED_EVENT, onCleared);
    };
  }, [trackPath, show]);

  const value = state && state.path === trackPath ? state.value : null;

  const toggle = useCallback(
    (choice: 1 | -1) => {
      if (!trackPath) return;
      const current = shown.current?.path === trackPath ? shown.current.value : null;
      const next: Feedback = current === choice ? null : choice;
      show({ path: trackPath, value: next });
      const mine = ++latest.current;
      queue.current = queue.current
        .then(() => setTrackFeedback(trackPath, next ?? 0))
        .then((written) => {
          if (written) {
            confirmed.current = { path: trackPath, value: next };
          } else if (mine === latest.current) {
            // Şarkının günlükte hiç dinlemesi yok: hiçbir şey yazılmadı.
            show(
              confirmed.current?.path === trackPath
                ? confirmed.current
                : { path: trackPath, value: null },
            );
          }
        })
        .catch(() => {
          if (mine === latest.current) {
            show(
              confirmed.current?.path === trackPath
                ? confirmed.current
                : { path: trackPath, value: null },
            );
          }
        });
    },
    [trackPath, show],
  );

  return { value, toggle };
}
