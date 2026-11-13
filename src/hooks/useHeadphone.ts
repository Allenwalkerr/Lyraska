import { useCallback, useEffect, useRef, useState } from "react";
import {
  NO_HEADPHONE,
  NO_HEADPHONE_PACKAGE,
  applyHeadphonePreset,
  clearHeadphone,
  errorMessage,
  getHeadphone,
  getHeadphonePackage,
  importHeadphoneProfile,
  installHeadphonePackage,
  pickHeadphonePackage,
  pickHeadphoneProfile,
  searchHeadphonePackage,
  setHeadphoneEnabled,
  uninstallHeadphonePackage,
  type HeadphonePackageInfo,
  type HeadphonePreset,
  type HeadphoneSearchResult,
  type HeadphoneState,
} from "../lib/backend";
import { installNotice } from "../lib/headphonePackage";

export interface HeadphoneControls {
  state: HeadphoneState;
  /** Düzeltme sesi şu an değiştiriyor mu? */
  active: boolean;
  busy: boolean;
  error: string | null;
  /** Dosya seçme penceresini açar ve seçilen profili yükler. */
  importProfile: () => Promise<void>;
  setEnabled: (enabled: boolean) => Promise<void>;
  clear: () => Promise<void>;
  /** Kulaklık paketi (AutoEq'in hazır profilleri); kurulu değilse elle yükleme aynen çalışır. */
  pkg: HeadphonePackageInfo;
  /** Kurulumdan sonraki bilgi ("… profil kuruldu"). */
  notice: string | null;
  /** AutoEq klasörünü ya da paket dosyasını seçtirip paketi kurar (kuruluysa yeniler). */
  installPackage: (kind: "folder" | "file") => Promise<void>;
  /** Paketi kaldırır; uygulanmış düzeltme kalır. */
  uninstallPackage: () => Promise<void>;
  /** Pakette ada göre arar (hata olursa boş sayfa; hata `error`'da). */
  search: (query: string) => Promise<HeadphoneSearchResult>;
  /** Aramadan seçilen profili uygular. */
  applyPreset: (preset: HeadphonePreset) => Promise<void>;
}

/** Kulaklık düzeltmesi (AutoEq profili): yükleme, paketten seçme, açma/kapama, kaldırma. */
export function useHeadphone(): HeadphoneControls {
  const [state, setState] = useState<HeadphoneState>(NO_HEADPHONE);
  const [pkg, setPkg] = useState<HeadphonePackageInfo>(NO_HEADPHONE_PACKAGE);
  const [notice, setNotice] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  // Çift tıklama ikinci işi (ikinci seçim penceresi, ikinci kurulum) başlatmasın.
  const working = useRef(false);

  useEffect(() => {
    let cancelled = false;
    getHeadphone()
      .then((loaded) => !cancelled && setState(loaded))
      .catch((e) => !cancelled && setError(errorMessage(e)));
    getHeadphonePackage()
      .then((loaded) => !cancelled && setPkg(loaded))
      .catch((e) => !cancelled && setError(errorMessage(e)));
    return () => {
      cancelled = true;
    };
  }, []);

  const run = useCallback(async (action: () => Promise<HeadphoneState | null>) => {
    if (working.current) return;
    working.current = true;
    setBusy(true);
    try {
      const next = await action();
      if (next) setState(next);
      setError(null);
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      working.current = false;
      setBusy(false);
    }
  }, []);

  const importProfile = useCallback(
    () =>
      run(async () => {
        const path = await pickHeadphoneProfile();
        return path ? importHeadphoneProfile(path) : null;
      }),
    [run],
  );
  const setEnabled = useCallback(
    (enabled: boolean) => run(() => setHeadphoneEnabled(enabled)),
    [run],
  );
  const clear = useCallback(() => run(() => clearHeadphone()), [run]);

  const installPackage = useCallback(
    (kind: "folder" | "file") =>
      run(async () => {
        const path = await pickHeadphonePackage(kind);
        if (!path) return null;
        setNotice(null);
        const info = await installHeadphonePackage(path);
        setPkg(info);
        setNotice(installNotice(info));
        return null;
      }),
    [run],
  );
  const uninstallPackage = useCallback(
    () =>
      run(async () => {
        setPkg(await uninstallHeadphonePackage());
        setNotice(
          'Kulaklık paketi kaldırıldı. Uygulanmış kulaklık düzeltmesi aynen kaldı; istemezseniz "Kaldır" ile kapatın.',
        );
        return null;
      }),
    [run],
  );
  const search = useCallback(async (query: string): Promise<HeadphoneSearchResult> => {
    try {
      return await searchHeadphonePackage(query);
    } catch (e) {
      setError(errorMessage(e));
      return { presets: [], truncated: false };
    }
  }, []);
  const applyPreset = useCallback(
    (preset: HeadphonePreset) =>
      run(async () => {
        setNotice(null);
        return applyHeadphonePreset(preset);
      }),
    [run],
  );

  return {
    state,
    active: state.enabled && state.profile !== null,
    busy,
    error,
    importProfile,
    setEnabled,
    clear,
    pkg,
    notice,
    installPackage,
    uninstallPackage,
    search,
    applyPreset,
  };
}
