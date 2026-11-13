import { useEffect, useRef, useState } from "react";
import {
  errorMessage,
  installDrumPackage,
  isDrumPackageInstalled,
  pickDrumPackageFile,
  uninstallDrumPackage,
} from "../lib/backend";

/**
 * Ayarlar'da "Davul paketi": şarkıdaki bas davul, trampet ve hi-hat vuruşlarını bulan ADTOF ağı. Ağın
 * ağırlıkları ticari olmayan lisanslıdır (CC BY-NC-SA 4.0): programla gelmez, kullanıcı kendi
 * bilgisayarında hazırlar ve yalnızca buraya kurar. Bulunan vuruşlar görsellere sonraki bir sürümde
 * bağlanacak; şimdilik yalnızca hesaplanıp saklanır.
 */
export function DrumPackageSettings() {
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
    isDrumPackageInstalled().then(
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
      const file = await pickDrumPackageFile();
      if (!file) return;
      setMessage("Davul paketi denetleniyor ve ekleniyor…");
      await installDrumPackage(file);
      setInstalled(true);
      setMessage(
        "Davul paketi eklendi. Kütüphanenizdeki şarkıların davul vuruşları arka planda bulunuyor (şarkı başına birkaç saniye).",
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
      await uninstallDrumPackage();
      setInstalled(false);
      setConfirming(false);
      setMessage("Davul paketi kaldırıldı; bulunan davul vuruşları da silindi.");
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      working.current = false;
      setBusy(false);
    }
  };

  return (
    <div className="settings__group">
      <h2 className="settings__title">Davul paketi</h2>
      <p className="settings__text">
        Şarkılardaki bas davul, trampet ve hi-hat vuruşlarını ayrı ayrı bulur (görseller bunları
        sonraki bir sürümde kullanacak). Ölçümde programın kendi yolundan çok daha isabetli çıktı
        (bas davul 0,31 yerine 0,85; trampet 0,51 yerine 0,71; hi-hat 0,61 yerine 0,85). Paket
        ticari olmayan bir lisansla gelir (ADTOF, CC BY-NC-SA 4.0): programla dağıtılmaz, bu
        bilgisayarda hazırlanır, yalnızca buraya kurulur ve hiçbir yere gönderilmez. Paket yoksa
        davul vuruşları bulunmaz; program her zamanki gibi çalışır.
      </p>
      {installed !== null && (
        <p className="settings__hint">
          {installed
            ? "Durum: kurulu, davul vuruşları bu paketle bulunuyor."
            : "Durum: kurulu değil."}
        </p>
      )}
      {confirming ? (
        <div className="settings__row" role="group" aria-label="Kaldırma onayı">
          <span className="settings__text">
            Davul paketi kaldırılsın mı? Bulunan davul vuruşları da silinir.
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
            {installed ? "Davul paketini yeniden seç…" : "Davul paketini ekle…"}
          </button>
          {installed && (
            <button
              type="button"
              className="glass-button"
              disabled={busy}
              onClick={() => setConfirming(true)}
            >
              Davul paketini kaldır
            </button>
          )}
        </div>
      )}
      {message && <p className="settings__hint">{message}</p>}
      {error && <p className="settings__warn">{error}</p>}
    </div>
  );
}
