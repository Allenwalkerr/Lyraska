import { useCallback, useRef, useState } from "react";
import { djReplace, djSuggest, errorMessage, type DjSet } from "../lib/backend";
import {
  DEFAULT_OPTIONS,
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
 * isteğinde mevcut set (yol + kilit) geri gönderilir. Aynı anda tek iş çalışır; panelden ayrılınca
 * ya da yeni öneri başlayınca eski sonuç uygulanmaz.
 */
export function useAutoDj(currentPath: string | null): AutoDjControls {
  const [options, setOptionsState] = useState<AutoDjOptions>(DEFAULT_OPTIONS);
  const [set, setSet] = useState<DjSet | null>(null);
  const [busy, setBusy] = useState(false);
  const [replacing, setReplacing] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);
  const seq = useRef(0);
  const working = useRef(false);

  const setOptions = useCallback((patch: Partial<AutoDjOptions>) => {
    setOptionsState((previous) => ({ ...previous, ...patch }));
  }, []);

  const suggest = useCallback(async () => {
    if (working.current) return;
    working.current = true;
    const mine = ++seq.current;
    setBusy(true);
    setError(null);
    try {
      const next = await djSuggest(buildRequest(options, currentPath, set));
      if (mine === seq.current) setSet(next);
    } catch (e) {
      if (mine === seq.current) setError(errorMessage(e));
    } finally {
      working.current = false;
      if (mine === seq.current) setBusy(false);
    }
  }, [options, currentPath, set]);

  const replace = useCallback(
    async (index: number) => {
      if (working.current || !set) return;
      working.current = true;
      const mine = ++seq.current;
      setReplacing(index);
      setError(null);
      try {
        const next = await djReplace(
          buildRequest(options, currentPath, null),
          stepRefs(set),
          index,
        );
        if (mine === seq.current) setSet(next);
      } catch (e) {
        if (mine === seq.current) setError(errorMessage(e));
      } finally {
        working.current = false;
        if (mine === seq.current) setReplacing(null);
      }
    },
    [options, currentPath, set],
  );

  const toggle = useCallback((index: number) => {
    setSet((previous) => (previous ? toggleLock(previous, index) : previous));
  }, []);

  return { options, setOptions, set, busy, replacing, error, suggest, replace, toggleLock: toggle };
}
