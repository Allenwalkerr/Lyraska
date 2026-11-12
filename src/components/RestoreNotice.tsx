import { useEffect, useState } from "react";
import {
  clearRestoreReport,
  errorMessage,
  openAutoBackupFolder,
  takeRestoreReport,
} from "../lib/backend";
import type { RestoreReport } from "../lib/backend";

/**
 * Yedekten geri yüklemeden (ya da yarıda kesilen birinin toparlanmasından) sonraki ilk açılışta
 * sonucu ana ekranda gösterir: başarılıysa kısa bir bilgi, başarısız ya da yarım kaldıysa uyarı.
 * Sonuç bir kez okunur; "Tamam"a kadar ekranda kalır.
 */
export function RestoreNotice() {
  const [report, setReport] = useState<RestoreReport | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    // Köprü kullanılamıyorsa (tarayıcıda geliştirme) yalnızca gösterilmez.
    Promise.resolve()
      .then(() => takeRestoreReport())
      .then(
        (value) => {
          if (alive && value) setReport(value);
        },
        () => {},
      );
    return () => {
      alive = false;
    };
  }, []);

  if (!report) return null;
  return (
    <div
      className={report.ok ? "restore-notice" : "restore-notice restore-notice--warn"}
      role={report.ok ? "status" : "alert"}
    >
      <p className="restore-notice__text">{report.message}</p>
      {report.autoBackup && (
        <p className="restore-notice__hint">
          Geri yüklemeden önceki verileriniz şuraya yedeklendi: {report.autoBackup}
        </p>
      )}
      {error && <p className="restore-notice__hint">{error}</p>}
      <div className="restore-notice__actions">
        <button
          type="button"
          className="glass-button"
          onClick={() => openAutoBackupFolder().catch((e) => setError(errorMessage(e)))}
        >
          Otomatik yedekler klasörünü aç
        </button>
        <button
          type="button"
          className="glass-button"
          onClick={() => {
            // Başarısız sonuç kapatılana kadar her açılışta gelir; kapatınca silinir.
            clearRestoreReport().catch(() => {});
            setReport(null);
          }}
        >
          Tamam
        </button>
      </div>
    </div>
  );
}
