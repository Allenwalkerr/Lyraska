import { useEffect, useRef, useState } from "react";
import type { LyricsControls } from "../hooks/useLyrics";
import {
  errorMessage,
  installLyricsPackage,
  isLyricsPackageInstalled,
  pickLyricsPackageFile,
  searchTrackLyricsOnline,
  type LyricsText,
} from "../lib/backend";
import { LYRICS_SOURCE_TEXT, autoTiming, autoTimingText, lyricsTextStats } from "../lib/lyrics";
import { onlineLyricsNote } from "../lib/onlineLyrics";

export interface LyricsPanelProps {
  lyrics: LyricsControls;
  /** Çalan şarkının yolu ve adı (yoksa `null`). */
  trackPath: string | null;
  trackTitle: string | null;
  /** Panel ekranda mı (çekmece açık ve bu sekme seçili)? Değilse metin okunmaz. */
  visible: boolean;
}

type Loaded = { path: string; text: LyricsText | null };

/** "Sözü internette ara"nın ipucu: ne gönderildiği tam olarak. */
const ONLINE_SEARCH_HINT =
  "LRCLIB söz arşivinde (lrclib.net) arar. Gönderilen: sanatçı ve şarkı adı (etiket yoksa temizlenmiş " +
  "dosya adı) ile her bağlantının taşıdığı IP adresi ve program sürümü; Windows sertifikanın iptal " +
  "edilip edilmediğini sertifika yetkilisine sorabilir. Bulunan söz kaydedilmez, buraya konur.";

/**
 * Şarkı sözlerini yapıştırma ve düzenleme: kullanıcının bulduğu düz metin ya da şarkının kendi sözleri
 * (yan `.lrc`, gömülü) burada düzeltilir. Kaydedilen metin Lyraska'nın klasöründe saklanır, müzik
 * dosyasına dokunulmaz ve şarkının kendi sözlerinden önce gelir. Zamanlı satırlar (`[01:23.45]`)
 * sahnede akar; zamanı olmayanlar şarkının sesine kendiliğinden oturtulur (söz paketi gerekir: kullanıcı
 * indirir ve burada ekler). Otomatik zamanlamanın durumu burada yazar.
 *
 * "Sözü internette ara" çalan şarkının sözünü LRCLIB'de arar (programın ağa çıktığı tek yer, yalnızca bu
 * düğmeyle; proje sahibinin kararı, 7 Kasım 2026). Bulunan söz kaydedilmez, taslağa konur: kullanıcı
 * doğruysa Kaydet'e basar ve söz her zamanki yoldan saklanıp zamanlanır.
 */
export function LyricsPanel({ lyrics, trackPath, trackTitle, visible }: LyricsPanelProps) {
  const [loaded, setLoaded] = useState<Loaded | null>(null);
  const [draft, setDraft] = useState("");
  const [message, setMessage] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  // İnternette aranan şarkının yolu: yalnızca o şarkının düzenleyicisi kilitlenir; arama sürerken şarkı
  // değişirse yeni şarkı hemen düzenlenebilir.
  const [searching, setSearching] = useState<string | null>(null);
  // Söz paketi kurulu mu (panel açılınca okunur; bilinmiyorsa `null`).
  const [packageInstalled, setPackageInstalled] = useState<boolean | null>(null);
  const adding = useRef(false);
  // Çalan şarkı: arama sonucu geldiğinde şarkı değiştiyse sonuç başka şarkının taslağına yazılmaz.
  const currentPath = useRef(trackPath);
  useEffect(() => {
    currentPath.current = trackPath;
  }, [trackPath]);
  const { loadText } = lyrics;

  useEffect(() => {
    if (!visible) return;
    let cancelled = false;
    isLyricsPackageInstalled()
      .then((installed) => !cancelled && setPackageInstalled(installed))
      .catch(() => !cancelled && setPackageInstalled(null));
    return () => {
      cancelled = true;
    };
  }, [visible]);

  // Şarkı değişince (panel açıkken) metin yeniden okunur; düzenleme taslağı o şarkınınkiyle başlar.
  useEffect(() => {
    if (!visible || !trackPath || loaded?.path === trackPath) return;
    let cancelled = false;
    loadText()
      .then((text) => {
        if (cancelled) return;
        // Beklenmedik yanıt (eski çekirdek): söz yok sayılır.
        const valid = text && typeof text.text === "string" ? text : null;
        setLoaded({ path: trackPath, text: valid });
        setDraft(valid?.text ?? "");
        setMessage(null);
      })
      .catch((e) => !cancelled && setMessage(errorMessage(e)));
    return () => {
      cancelled = true;
    };
  }, [visible, trackPath, loaded?.path, loadText]);

  const current = loaded && loaded.path === trackPath ? loaded.text : null;
  const original = current?.text ?? "";
  const changed = draft !== original;
  const stats = lyricsTextStats(draft);
  // Çalan şarkının metni okundu mu? Okunmadan arama yapılmaz: geç gelen okuma bulunan sözü ezerdi.
  const textLoaded = trackPath !== null && loaded?.path === trackPath;
  const locked = busy || (searching !== null && searching === trackPath);

  const run = async (action: () => Promise<void>, done: string, next: LyricsText | null) => {
    setBusy(true);
    try {
      await action();
      if (trackPath) setLoaded({ path: trackPath, text: next });
      setMessage(done);
    } catch (e) {
      setMessage(errorMessage(e));
    } finally {
      setBusy(false);
    }
  };

  const timing = trackPath ? autoTiming(lyrics.lyrics, packageInstalled) : null;
  const addPackage = async () => {
    // Çift tıklama ikinci seçim penceresini ve ikinci kurulumu açmaz (düğme pencere açılmadan kilitlenir).
    if (adding.current) return;
    adding.current = true;
    setBusy(true);
    try {
      const file = await pickLyricsPackageFile();
      if (!file) return;
      setMessage("Söz paketi denetleniyor ve ekleniyor…");
      await installLyricsPackage(file);
      setPackageInstalled(true);
      lyrics.refresh?.();
      setMessage("Söz paketi eklendi: zamansız sözler şarkının sesine oturtulacak.");
    } catch (e) {
      setMessage(errorMessage(e));
    } finally {
      adding.current = false;
      setBusy(false);
    }
  };

  const searchOnline = async () => {
    if (!trackPath || !textLoaded) return;
    if (
      changed &&
      draft.trim() &&
      !window.confirm("Taslaktaki değişiklikler internette bulunacak sözle değiştirilsin mi?")
    ) {
      return;
    }
    const path = trackPath;
    setSearching(path);
    setMessage("LRCLIB'de aranıyor… (sanatçı ve şarkı adı; etiket yoksa dosya adı gönderilir)");
    try {
      const result = await searchTrackLyricsOnline(path);
      if (currentPath.current !== path) return;
      // Kaydedilmez: kullanıcı taslağa bakar, doğruysa Kaydet'e basar.
      if (result.kind === "found") setDraft(result.text);
      setMessage(onlineLyricsNote(result));
    } catch (e) {
      if (currentPath.current === path) setMessage(errorMessage(e));
    } finally {
      setSearching((now) => (now === path ? null : now));
    }
  };

  const save = async () => {
    const empty = !draft.trim();
    await run(
      () => lyrics.saveText(draft),
      empty ? "Boş metin: düzenleme kaldırıldı." : "Kaydedildi: sözler Lyraska'da saklandı.",
      empty ? null : { source: "user", text: draft },
    );
    // Boş metin düzenlemeyi kaldırır: şarkının kendi sözleri yeniden okunur (`revert` gibi).
    if (empty) setLoaded(null);
  };
  const revert = async () => {
    if (
      !window.confirm("Düzenlediğiniz sözler silinsin ve şarkının kendi sözlerine dönülsün mü?")
    ) {
      return;
    }
    await run(lyrics.clearText, "Düzenleme kaldırıldı: şarkının kendi sözleri gösteriliyor.", null);
    // Şarkının kendi sözleri yeniden okunur.
    setLoaded(null);
  };

  return (
    <section className="marker lyricsedit" aria-label="Sözler">
      <header className="library__header marker__header">
        <h2 className="library__title">Sözler</h2>
        <span className="marker__track">
          {trackPath ? (trackTitle ?? "Çalan şarkı") : "Önce bir şarkı açın."}
        </span>
      </header>

      <div className="marker__body">
        <div className="marker__help">
          <p>
            Bulduğunuz sözleri buraya yapıştırın ya da şarkının sözlerini düzeltin. Kaydettiğiniz
            metin Lyraska'da saklanır; müzik dosyanıza dokunulmaz.
            {trackPath &&
              (current
                ? ` Şu an gösterilen: ${LYRICS_SOURCE_TEXT[current.source]}.`
                : " Bu şarkının sözü yok.")}
          </p>
        </div>

        {timing && (
          <div className={`lyricsedit__auto is-${timing}`}>
            <p>{autoTimingText(timing, lyrics.lyrics)}</p>
            {timing === "noPackage" && (
              <button
                type="button"
                className="chip chip--button"
                disabled={locked}
                onClick={() => void addPackage()}
              >
                Söz paketini ekle…
              </button>
            )}
          </div>
        )}

        <label className="lyricsedit__label" htmlFor="lyrics-edit">
          Sözler
        </label>
        <textarea
          id="lyrics-edit"
          className="lyricsedit__text"
          value={draft}
          onChange={(e) => setDraft(e.currentTarget.value)}
          disabled={!trackPath || locked}
          spellCheck={false}
          placeholder={"Her satır ayrı satırda:\nGece yolunda yalnız\nIşıklar akıyor"}
          rows={14}
        />
        <p className="lyricsedit__stats" aria-live="polite">
          {stats.lines} satır
          {stats.lines > 0 &&
            (stats.timed === stats.lines
              ? " · hepsi zamanlı: sahnede akar"
              : stats.timed > 0
                ? ` · ${stats.timed} zamanlı, ${stats.lines - stats.timed} zamansız`
                : " · zamansız (sahnede akması için zamanlanmalı)")}
        </p>

        <div className="marker__actions">
          <button
            type="button"
            className="hw-button hw-button--primary"
            disabled={!trackPath || locked || !changed}
            onClick={() => void save()}
          >
            Kaydet
          </button>
          <button
            type="button"
            className="chip chip--button"
            disabled={locked || !changed}
            onClick={() => setDraft(original)}
          >
            Vazgeç
          </button>
          <button
            type="button"
            className="chip chip--button"
            disabled={!trackPath || locked || !textLoaded}
            title={ONLINE_SEARCH_HINT}
            onClick={() => void searchOnline()}
          >
            Sözü internette ara
          </button>
          {current?.source === "user" && (
            <button
              type="button"
              className="chip chip--button"
              disabled={locked}
              onClick={() => void revert()}
            >
              Şarkının kendi sözlerine dön
            </button>
          )}
        </div>
        {message && (
          <p className="lyricsedit__message" role="status">
            {message}
          </p>
        )}
      </div>
    </section>
  );
}
