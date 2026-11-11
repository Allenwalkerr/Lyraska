import { useEffect, useState } from "react";
import { clearListening, errorMessage, listeningCount } from "../lib/backend";

/**
 * Ayarlar'da dinleme geçmişi: kaç kayıt var, hepsini silme. Geçmiş yalnızca bu bilgisayarda durur
 * (şarkı, ne kadar dinlendiği, nasıl bittiği; otomatik seçim için) ve hiçbir yere gönderilmez.
 */
export function ListeningSettings() {
  // `null`: sayı henüz gelmedi ya da okunamadı.
  const [count, setCount] = useState<number | null>(null);
  const [confirming, setConfirming] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    listeningCount().then(
      (value) => {
        if (alive) setCount(value);
      },
      () => {
        /* Sayı okunamazsa yalnızca gösterilmez. */
      },
    );
    return () => {
      alive = false;
    };
  }, []);

  const remove = () => {
    setBusy(true);
    clearListening().then(
      () => {
        setBusy(false);
        setConfirming(false);
        setError(null);
        setCount(0);
      },
      (e) => {
        setBusy(false);
        setError(errorMessage(e));
      },
    );
  };

  return (
    <div className="settings__group">
      <h2 className="settings__title">Dinleme geçmişi</h2>
      <p className="settings__text">
        Lyraska hangi şarkıyı ne kadar dinlediğinizi, sonuna kadar mı yoksa atlayarak mı
        bıraktığınızı bu bilgisayarda saklar. Programın sonraki sürümlerindeki otomatik seçim bundan
        öğrenir. Çalma düğmelerinin yanındaki "Beğen" ve "Beğenme" düğmeleri şimdilik yalnızca
        notunuzu kaydeder. Hiçbir yere gönderilmez.
      </p>
      {count !== null && (
        <p className="settings__hint">
          {count === 0 ? "Kayıtlı dinleme yok." : `Kayıtlı dinleme: ${count}`}
        </p>
      )}
      {confirming ? (
        <div className="settings__row" role="group" aria-label="Silme onayı">
          <span className="settings__text">
            {count === null ? "Bütün dinleme geçmişi" : `${count} kayıt`} silinsin mi? Bu geri
            alınamaz.
          </span>
          <button type="button" className="glass-button" disabled={busy} onClick={remove}>
            Evet, sil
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
        <button
          type="button"
          className="glass-button"
          disabled={count === 0}
          onClick={() => setConfirming(true)}
        >
          Dinleme geçmişini sil
        </button>
      )}
      {error && <p className="settings__warn">{error}</p>}
    </div>
  );
}
