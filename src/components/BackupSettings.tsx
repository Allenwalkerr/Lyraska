import { useEffect, useState } from "react";
import {
  createBackup,
  errorMessage,
  inspectBackup,
  openAutoBackupFolder,
  pickBackupFile,
  restoreBackup,
  takeRestoreReport,
} from "../lib/backend";
import type { BackupSummary, RestoreReport } from "../lib/backend";

/** Yedek dosyasının önerilen adı: bugünün (yerel) tarihiyle. */
export function suggestedBackupName(now: Date = new Date()): string {
  const two = (n: number) => String(n).padStart(2, "0");
  return `Lyraska-yedek-${now.getFullYear()}-${two(now.getMonth() + 1)}-${two(now.getDate())}.lyraska-yedek`;
}

/** Yedeğin içeriğini tek cümlede anlatır. */
export function describeBackup(summary: BackupSummary): string {
  const parts = [
    `${summary.playlists} çalma listesi`,
    `${summary.plays} dinleme kaydı`,
    `${summary.lyrics} söz`,
    `${summary.covers} kapak`,
    `${summary.marks} işaret dosyası`,
    `${summary.maps} şarkı haritası`,
  ];
  if (summary.settings) parts.push("ayarlar");
  return parts.join(", ");
}

function backupDate(summary: BackupSummary): string {
  return new Date(summary.createdAt * 1000).toLocaleDateString("tr-TR", {
    day: "numeric",
    month: "long",
    year: "numeric",
  });
}

/**
 * Ayarlar'da yedek: çalma listeleri, dinleme geçmişi, sözler, kapaklar, işaretler ve ayarlar tek
 * dosyaya yazılır (yerel; hiçbir yere gönderilmez). Geri yükleme onaydan sonra yapılır; program
 * yeniden açılır ve değişmeden önce mevcut verinin otomatik yedeği alınır.
 */
export function BackupSettings() {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [saved, setSaved] = useState<string | null>(null);
  // Geri yüklemesi onay bekleyen yedek.
  const [pending, setPending] = useState<{ file: string; summary: BackupSummary } | null>(null);
  // Önceki açılışta yapılan geri yüklemenin sonucu.
  const [report, setReport] = useState<RestoreReport | null>(null);

  useEffect(() => {
    let alive = true;
    takeRestoreReport().then(
      (value) => {
        if (alive && value) setReport(value);
      },
      () => {
        /* Sonuç okunamazsa yalnızca gösterilmez. */
      },
    );
    return () => {
      alive = false;
    };
  }, []);

  const backUp = () => {
    setBusy(true);
    setError(null);
    setSaved(null);
    createBackup(suggestedBackupName()).then(
      (created) => {
        setBusy(false);
        if (created) {
          setSaved(`Yedek kaydedildi: ${created.path} (${describeBackup(created.summary)}).`);
        }
      },
      (e) => {
        setBusy(false);
        setError(errorMessage(e));
      },
    );
  };

  const choose = () => {
    setError(null);
    setSaved(null);
    setBusy(true);
    pickBackupFile()
      .then(async (file) => {
        if (!file) return;
        setPending({ file, summary: await inspectBackup(file) });
      })
      .catch((e) => setError(errorMessage(e)))
      .finally(() => setBusy(false));
  };

  const restore = () => {
    if (!pending) return;
    setBusy(true);
    // Başarılıysa program yeniden başlar ve bu çağrı hiç dönmez.
    restoreBackup(pending.file).then(
      () => setBusy(false),
      (e) => {
        setBusy(false);
        setPending(null);
        setError(errorMessage(e));
      },
    );
  };

  return (
    <div className="settings__group">
      <h2 className="settings__title">Yedek</h2>
      <p className="settings__text">
        Çalma listeleriniz, dinleme geçmişiniz ve beğenileriniz, yazdığınız sözler, seçtiğiniz
        kapaklar ve "Kendi resmin" arka planı, işaretleriniz, içe aktardığınız şarkı haritaları ve
        ayarlarınız tek bir dosyaya yazılır. Dosya yalnızca seçtiğiniz yere kaydedilir, hiçbir yere
        gönderilmez. Müzik dosyalarınız ve program yeniden üretebileceği analizler yedeğe girmez.
      </p>
      {report && (
        <div role="status">
          <p className={report.ok ? "settings__text" : "settings__warn"}>{report.message}</p>
          {report.autoBackup && (
            <p className="settings__hint">
              Geri yüklemeden önceki verileriniz şuraya yedeklendi: {report.autoBackup}
            </p>
          )}
          <button
            type="button"
            className="glass-button"
            onClick={() => openAutoBackupFolder().catch((e) => setError(errorMessage(e)))}
          >
            Otomatik yedekler klasörünü aç
          </button>
          <button type="button" className="glass-button" onClick={() => setReport(null)}>
            Tamam
          </button>
        </div>
      )}
      {pending ? (
        <div role="group" aria-label="Geri yükleme onayı">
          <p className="settings__text">
            {backupDate(pending.summary)} tarihli yedekte (Lyraska {pending.summary.appVersion}):{" "}
            {describeBackup(pending.summary)}.
          </p>
          <p className="settings__warn">
            Geri yüklerseniz şimdiki çalma listeleriniz, dinleme geçmişiniz, sözleriniz,
            kapaklarınız, işaretleriniz ve ayarlarınız yedektekilerle değiştirilir. Önce şimdiki
            verinizin otomatik bir yedeği alınır. Lyraska yeniden başlar.
          </p>
          <div className="settings__row">
            <button type="button" className="glass-button" disabled={busy} onClick={restore}>
              Evet, geri yükle
            </button>
            <button
              type="button"
              className="glass-button"
              disabled={busy}
              onClick={() => setPending(null)}
            >
              Vazgeç
            </button>
          </div>
        </div>
      ) : (
        <div className="settings__row">
          <button type="button" className="glass-button" disabled={busy} onClick={backUp}>
            Yedekle
          </button>
          <button type="button" className="glass-button" disabled={busy} onClick={choose}>
            Yedekten geri yükle
          </button>
        </div>
      )}
      {saved && <p className="settings__hint">{saved}</p>}
      {error && <p className="settings__warn">{error}</p>}
    </div>
  );
}
