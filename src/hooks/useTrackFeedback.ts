import { useCallback, useEffect, useState } from "react";
import { setTrackFeedback, trackFeedback } from "../lib/backend";

/** Açık geri bildirim: 1 beğen, -1 beğenme, `null` yok. */
export type Feedback = 1 | -1 | null;

export interface TrackFeedback {
  value: Feedback;
  /** Beğen / beğenme düğmesi: seçili olana tekrar basmak geri alır. */
  toggle: (choice: 1 | -1) => void;
}

function normalize(raw: number | null | undefined): Feedback {
  return raw === 1 ? 1 : raw === -1 ? -1 : null;
}

/**
 * Çalan şarkının beğen / beğenme durumu. Kayıt çekirdektedir (çalan dinlemeye yazılır, sonraki
 * dinlemeye taşınmaz; şarkının geçerli tercihi en son verilendir). Şarkı değişince önceki şarkının
 * durumu hemen bırakılır. Basış anında ekrana yansır; yazılamazsa eski hâline döner.
 */
export function useTrackFeedback(trackPath: string | null): TrackFeedback {
  const [state, setState] = useState<{ path: string; value: Feedback } | null>(null);

  useEffect(() => {
    if (!trackPath) return;
    let cancelled = false;
    Promise.resolve()
      .then(() => trackFeedback(trackPath))
      .then((raw) => {
        // Okuma dönmeden kullanıcı bastıysa onun seçimi geçerli kalır.
        if (!cancelled)
          setState((prev) =>
            prev && prev.path === trackPath ? prev : { path: trackPath, value: normalize(raw) },
          );
      })
      .catch(() => {
        /* Okunamazsa düğmeler boş görünür. */
      });
    return () => {
      cancelled = true;
    };
  }, [trackPath]);

  const value = state && state.path === trackPath ? state.value : null;

  const toggle = useCallback(
    (choice: 1 | -1) => {
      if (!trackPath) return;
      const next: Feedback = value === choice ? null : choice;
      setState({ path: trackPath, value: next });
      Promise.resolve()
        .then(() => setTrackFeedback(trackPath, next ?? 0))
        .then((written) => {
          // Şarkının günlükte hiç dinlemesi yoksa hiçbir şey yazılmamıştır: eski hâline dön.
          if (!written) setState({ path: trackPath, value });
        })
        .catch(() => setState({ path: trackPath, value }));
    },
    [trackPath, value],
  );

  return { value, toggle };
}
