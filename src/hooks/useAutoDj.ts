import { useCallback, useEffect, useRef, useState } from "react";
import {
  djPoolChoices,
  djReplace,
  djSuggest,
  errorMessage,
  isDesktop,
  type DjPoolChoices,
  type DjSet,
} from "../lib/backend";
import {
  DEFAULT_OPTIONS,
  buildReplaceRequest,
  buildRequest,
  stepRefs,
  toggleLock,
  type AutoDjOptions,
} from "../lib/autoDj";

export interface AutoDjControls {
  options: AutoDjOptions;
  setOptions: (patch: Partial<AutoDjOptions>) => void;
  /** Önerilen set (henüz öneri yoksa `null`). */
  set: DjSet | null;
  /** Yeni set hazırlanıyor. */
  busy: boolean;
  /** Şu an değiştirilen adımın sırası. */
  replacing: number | null;
  error: string | null;
  suggest: () => Promise<void>;
  /** `index`. adımı başka şarkıyla değiştirir (kilitli adım değişmez). */
  replace: (index: number) => Promise<void>;
  toggleLock: (index: number) => void;
}

/**
 * Otomatik DJ paneli: seçenekler, önerilen set, kilitler. Set çekirdekte saklanmaz; "değiştir"
 * isteğinde mevcut set (yol + kilit) geri gönderilir. Aynı anda tek iş çalışır (`working`): iş
 * sürerken gelen yeni istek yok sayılır, bu yüzden sonuçlar sırası karışıp eskisi yenisini ezmez.
 * Sonuç, panel kapansa da (hook ekranla birlikte yaşar) sete işlenir.
 */
export function useAutoDj(currentPath: string | null): AutoDjControls {
  const [options, setOptionsState] = useState<AutoDjOptions>(DEFAULT_OPTIONS);
  const [set, setSet] = useState<DjSet | null>(null);
  const [busy, setBusy] = useState(false);
  const [replacing, setReplacing] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);
  const working = useRef(false);

  const setOptions = useCallback((patch: Partial<AutoDjOptions>) => {
    setOptionsState((previous) => ({ ...previous, ...patch }));
  }, []);

  const suggest = useCallback(async () => {
    if (working.current) return;
    working.current = true;
    setBusy(true);
    setError(null);
    try {
      setSet(await djSuggest(buildRequest(options, currentPath, set)));
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      working.current = false;
      setBusy(false);
    }
  }, [options, currentPath, set]);

  const replace = useCallback(
    async (index: number) => {
      if (working.current || !set) return;
      working.current = true;
      setReplacing(index);
      setError(null);
      try {
        setSet(await djReplace(buildReplaceRequest(options), stepRefs(set), index));
      } catch (e) {
        setError(errorMessage(e));
      } finally {
        working.current = false;
        setReplacing(null);
      }
    },
    [options, set],
  );

  const toggle = useCallback((index: number) => {
    setSet((previous) => (previous ? toggleLock(previous, index) : previous));
  }, []);

  return { options, setOptions, set, busy, replacing, error, suggest, replace, toggleLock: toggle };
}

/**
 * Panelin havuz seçenekleri: panel açıkken ve kütüphane değişince (`refreshKey`) yeniden okunur.
 * Okunamazsa `null` kalır (seçimler boş görünür, set bütün kütüphaneden kurulabilir).
 */
export function useDjPoolChoices(active: boolean, refreshKey: unknown): DjPoolChoices | null {
  const [choices, setChoices] = useState<DjPoolChoices | null>(null);
  useEffect(() => {
    if (!active || !isDesktop()) return;
    let live = true;
    djPoolChoices()
      .then((result) => {
        if (live) setChoices(result);
      })
      // Çekirdek hatayı zaten günlüğe yazar; panel seçenekleri boş gösterir.
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [active, refreshKey]);
  return choices;
}
