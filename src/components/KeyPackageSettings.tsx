import { useEffect, useRef, useState } from "react";
import {
  errorMessage,
  installKeyPackage,
  isKeyPackageInstalled,
  pickKeyPackageFile,
  uninstallKeyPackage,
} from "../lib/backend";

/**
 * Ayarlar'da "Ton paketi": şarkının tonunu (ör. la minör, 8A) daha isabetli bulan madmom ağı. Ağın
 * ağırlıkları ticari olmayan lisanslıdır (CC BY-NC-SA 4.0): programla gelmez, yalnızca bu bilgisayara
 * kurulur. Paket yoksa ton programın kendi yoluyla bulunur.
 */
export function KeyPackageSettings() {
  // `null`: durum henüz okunmadı ya da okunamadı.
  const [installed, setInstalled] = useState<boolean | null>(null);
  const [busy, setBusy] = useState(false);
  const [confirming, setConfirming] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  // Çift tıklama ikinci seçim penceresini açmasın.
  const working = useRef(false);

  useEffect(() => {
    let alive = true;
    isKeyPackageInstalled().then(
      (value) => {
        if (alive) setInstalled(value);
      },
      () => {
        /* Durum okunamazsa yalnızca gösterilmez. */
      },
    );
    return () => {
      alive = false;
    };
  }, []);

  const add = async () => {
    if (working.current) return;
    working.current = true;
    setBusy(true);
    setError(null);
    try {
      const file = await pickKeyPackageFile();
      if (!file) return;
      setMessage("Ton paketi denetleniyor ve ekleniyor…");
      await installKeyPackage(file);
      setInstalled(true);
      setMessage(
        "Ton paketi eklendi. Kütüphanenizin tonları arka planda yeniden bulunuyor; bitene kadar eski tonlar görünür.",
      );
    } catch (e) {
      setMessage(null);
      setError(errorMessage(e));
    } finally {
      working.current = false;
      setBusy(false);
    }
  };

  const remove = async () => {
    if (working.current) return;
    working.current = true;
    setBusy(true);
    setError(null);
    try {
      await uninstallKeyPackage();
      setInstalled(false);
      setConfirming(false);
      setMessage(
        "Ton paketi kaldırıldı. Tonlar arka planda programın kendi yoluyla yeniden bulunuyor.",
      );
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      working.current = false;
      setBusy(false);
    }
  };

  return (
    <div className="settings__group">
      <h2 className="settings__title">Ton paketi</h2>
      <p className="settings__text">
        Şarkıların tonunu (ör. la minör, Camelot 8A) daha isabetli bulur; Otomatik DJ uyumlu tonlu
        şarkıları buna göre sıralar. Ölçümde tam doğru bulunan ton elektronik müzikte %34'ten %68'e,
        başka türlerde %37'den %64'e çıktı. Paket ticari olmayan bir lisansla gelir (madmom, CC
        BY-NC-SA 4.0): programla dağıtılmaz, yalnızca bu bilgisayara kurulur ve hiçbir yere
        gönderilmez. Paket yoksa ton programın kendi yoluyla bulunur.
      </p>
      {installed !== null && (
        <p className="settings__hint">
          {installed ? "Durum: kurulu, tonlar bu paketle bulunuyor." : "Durum: kurulu değil."}
        </p>
      )}
      {confirming ? (
        <div className="settings__row" role="group" aria-label="Kaldırma onayı">
          <span className="settings__text">
            Ton paketi kaldırılsın mı? Tonlar programın kendi yoluyla yeniden bulunur.
          </span>
          <button
            type="button"
            className="glass-button"
            disabled={busy}
            onClick={() => void remove()}
          >
            Evet, kaldır
          </button>
          <button
            type="button"
            className="glass-button"
            disabled={busy}
            onClick={() => setConfirming(false)}
          >
            Vazgeç
          </button>
        </div>
      ) : (
        <div className="settings__row">
          <button type="button" className="glass-button" disabled={busy} onClick={() => void add()}>
            {installed ? "Ton paketini yeniden seç…" : "Ton paketini ekle…"}
          </button>
          {installed && (
            <button
              type="button"
              className="glass-button"
              disabled={busy}
              onClick={() => setConfirming(true)}
            >
              Ton paketini kaldır
            </button>
          )}
        </div>
      )}
      {message && <p className="settings__hint">{message}</p>}
      {error && <p className="settings__warn">{error}</p>}
    </div>
  );
}
