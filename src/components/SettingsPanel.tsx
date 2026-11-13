import { useState } from "react";
import {
  errorMessage,
  openLog,
  type AppInfo,
  type LoudnessScope,
  type PlaybackStatus,
} from "../lib/backend";
import { signalPathText } from "../lib/format";
import {
  LYRICS_SOURCE_TEXT,
  LYRIC_SHIFT_STEP_MS,
  MAX_LYRIC_SHIFT_MS,
  formatLyricShift,
} from "../lib/lyrics";
import { LYRIC_EFFECTS } from "../lib/lyricMotion";
import { BackupSettings } from "./BackupSettings";
import { DrumPackageSettings } from "./DrumPackageSettings";
import { KeyPackageSettings } from "./KeyPackageSettings";
import { ListeningSettings } from "./ListeningSettings";
import { SKY_LOOKS } from "../lib/sky";
import type { PlaybackOptionsControls } from "../hooks/usePlaybackOptions";
import type { SkyLookControls } from "../hooks/useSkyLook";
import type { StripLookControls } from "../hooks/useStripLook";
import { DROP_EFFECTS, isGlStyle, STRIP_STYLES } from "../lib/stripDraft";
import type { LyricEffectControls } from "../hooks/useLyricEffect";
import type { LyricsControls } from "../hooks/useLyrics";
import type { VisualSafeControls } from "../hooks/useVisualSafe";

export interface SettingsPanelProps {
  info: AppInfo;
  status: PlaybackStatus;
  available: boolean;
  visualSafe: VisualSafeControls;
  playback: PlaybackOptionsControls;
  skyLook: SkyLookControls;
  /** Şarkı haritası şeridinin görünümü ve drop efekti (verilmezse bölüm gösterilmez). */
  stripLook?: StripLookControls;
  /** Şarkı sözleri (verilmezse bölüm gösterilmez). */
  lyrics?: LyricsControls;
  /** Sözlerin görünümü (verilmezse seçim gösterilmez). */
  lyricEffect?: LyricEffectControls;
}

const SHORTCUTS: [string, string][] = [
  ["Boşluk", "Çal / duraklat"],
  ["← →", "5 saniye geri / ileri"],
  ["1 – 9, 0", "Sahne seç"],
  ["PageDown / PageUp", "Sonraki / önceki sahne"],
  ["S", "Karışık çal aç / kapat"],
  ["Ctrl + O", "Dosya aç"],
  ["Esc", "Paneli kapat"],
];

/** Eşitlemenin kapsamı (proje sahibinin seçimi, 7 Kasım 2026: varsayılan akıllı). */
const LOUDNESS_SCOPES: readonly { id: LoudnessScope; name: string }[] = [
  { id: "smart", name: "Akıllı" },
  { id: "album", name: "Albüm" },
  { id: "track", name: "Parça" },
];

const LOUDNESS_SCOPE_HINT: Record<LoudnessScope, string> = {
  smart:
    "Bir albümü sırasıyla çalarken albümün sesi tek kazançla ayarlanır (sessiz ve gürültülü " +
    "şarkılar arasındaki fark korunur); karışık çalarken ya da listeden her şarkı ayrı ayarlanır.",
  album:
    "Albümün bütün şarkıları albümün kazancıyla çalar, karışık çalarken de. Albümü olmayan ya da " +
    "albümünün bütün şarkıları henüz ölçülmemiş şarkı kendi kazancıyla çalar.",
  track: "Her şarkı ayrı ayarlanır: hepsi aynı yükseklikte çalar.",
};

/** Ayarlar: gece göğünün görünümü, görsel güvenlik, ses, sesin yolu, kısayollar, dinleme geçmişi, program bilgisi, hata günlüğü, lisanslar. */
export function SettingsPanel({
  info,
  status,
  available,
  visualSafe,
  playback,
  skyLook,
  stripLook,
  lyrics,
  lyricEffect,
}: SettingsPanelProps) {
  const [logError, setLogError] = useState<string | null>(null);
  const signalPath = signalPathText(status);
  const notice = status.output?.notice ?? null;

  return (
    <section className="settings" aria-label="Ayarlar">
      <div className="settings__group">
        <h2 className="settings__title">Gece göğü</h2>
        <div className="settings__looks" role="group" aria-label="Gece göğünün görünümü">
          {SKY_LOOKS.map((option) => (
            <button
              key={option.id}
              type="button"
              className={`settings__look${skyLook.look === option.id ? " is-on" : ""}`}
              aria-pressed={skyLook.look === option.id}
              aria-label={option.name}
              aria-describedby={`sky-look-${option.id}`}
              onClick={() => skyLook.setLook(option.id)}
            >
              <span className="settings__look-name">{option.name}</span>
              <span className="settings__look-hint" id={`sky-look-${option.id}`}>
                {option.hint}
              </span>
            </button>
          ))}
        </div>
      </div>

      {stripLook && (
        <div className="settings__group">
          <h2 className="settings__title">Şarkı haritası şeridi</h2>
          <div
            className="settings__looks"
            role="group"
            aria-label="Şarkı haritası şeridinin görünümü"
          >
            {STRIP_STYLES.map((option) => (
              <button
                key={option.id}
                type="button"
                className={`settings__look${stripLook.style === option.id ? " is-on" : ""}`}
                aria-pressed={stripLook.style === option.id}
                aria-label={option.name}
                aria-describedby={`strip-style-${option.id}`}
                onClick={() => stripLook.setStyle(option.id)}
              >
                <span className="settings__look-name">{option.name}</span>
                <span className="settings__look-hint" id={`strip-style-${option.id}`}>
                  {option.hint}
                </span>
              </button>
            ))}
          </div>
          {isGlStyle(stripLook.style) && (
            <div className="settings__looks" role="group" aria-label="Drop efekti">
              {DROP_EFFECTS.map((option) => (
                <button
                  key={option.id}
                  type="button"
                  className={`settings__look${stripLook.drop === option.id ? " is-on" : ""}`}
                  aria-pressed={stripLook.drop === option.id}
                  aria-label={`Drop efekti: ${option.name}`}
                  aria-describedby={`strip-drop-${option.id}`}
                  onClick={() => stripLook.setDrop(option.id)}
                >
                  <span className="settings__look-name">{option.name}</span>
                  <span className="settings__look-hint" id={`strip-drop-${option.id}`}>
                    {option.hint}
                  </span>
                </button>
              ))}
            </div>
          )}
          {isGlStyle(stripLook.style) && (
            <p className="settings__hint">
              Drop efekti yalnızca varsayılan modda; Epilepsi güvenli modunda ve "animasyonları
              azalt" açıkken drop patlaması, sarsıntı ve parlama olmaz.
            </p>
          )}
        </div>
      )}

      {lyrics && (
        <div className="settings__group">
          <h2 className="settings__title">Şarkı sözleri</h2>
          <button
            type="button"
            className={`settings__toggle${lyrics.visible ? " is-on" : ""}`}
            aria-pressed={lyrics.visible}
            onClick={() => lyrics.setVisible(!lyrics.visible)}
          >
            <span className="settings__switch" aria-hidden />
            Sahnede şarkı sözleri: {lyrics.visible ? "Açık" : "Kapalı"}
          </button>
          {lyricEffect && (
            <>
              <div className="settings__looks" role="group" aria-label="Sözlerin görünümü">
                {LYRIC_EFFECTS.map((option) => (
                  <button
                    key={option.id}
                    type="button"
                    className={`settings__look${lyricEffect.effect === option.id ? " is-on" : ""}`}
                    aria-pressed={lyricEffect.effect === option.id}
                    aria-label={option.name}
                    aria-describedby={`lyric-effect-${option.id}`}
                    onClick={() => lyricEffect.setEffect(option.id)}
                  >
                    <span className="settings__look-name">{option.name}</span>
                    <span className="settings__look-hint" id={`lyric-effect-${option.id}`}>
                      {option.hint}
                    </span>
                  </button>
                ))}
              </div>
              <p className="settings__hint">
                Epilepsi güvenli modunda sözler hep sade görünür; "animasyonları azalt" açıksa
                hareket etmez.
              </p>
            </>
          )}
          <p className="settings__hint">
            Sözler sizin dosyalarınızdan okunur: şarkının yanındaki aynı adlı <code>.lrc</code>{" "}
            dosyası, şarkının içine gömülü sözler ya da Sözler panelinde kaydettikleriniz. Zamanlı
            sözler kelime kelime akar. Lyraska kendiliğinden söz indirmez; yalnızca siz Sözler
            panelinde "Sözü internette ara"ya basınca LRCLIB'de arar.
            {lyrics.lyrics &&
              (lyrics.lyrics.synced
                ? ` Çalan şarkının sözleri: ${LYRICS_SOURCE_TEXT[lyrics.lyrics.source]}.`
                : " Çalan şarkının sözleri zamanlı değil; sahnede gösterilmez.")}
          </p>
          {lyrics.lyrics?.synced && (
            <>
              <div className="settings__row">
                <span id="lyric-shift-label">Bu şarkının sözleri</span>
                <button
                  type="button"
                  className="chip chip--button"
                  onClick={() => lyrics.setShift(lyrics.shiftMs - LYRIC_SHIFT_STEP_MS)}
                  disabled={lyrics.shiftMs <= -MAX_LYRIC_SHIFT_MS}
                  aria-label="Sözleri 50 ms erken getir"
                >
                  −
                </button>
                <output className="settings__value" aria-labelledby="lyric-shift-label">
                  {formatLyricShift(lyrics.shiftMs)}
                </output>
                <button
                  type="button"
                  className="chip chip--button"
                  onClick={() => lyrics.setShift(lyrics.shiftMs + LYRIC_SHIFT_STEP_MS)}
                  disabled={lyrics.shiftMs >= MAX_LYRIC_SHIFT_MS}
                  aria-label="Sözleri 50 ms geç getir"
                >
                  +
                </button>
                <button
                  type="button"
                  className="chip chip--button"
                  disabled={lyrics.shiftMs === 0}
                  onClick={() => lyrics.setShift(0)}
                >
                  Sıfırla
                </button>
              </div>
              <p className="settings__hint">
                Sözler bu şarkıda hep erken ya da geç geliyorsa (çoğu zaman <code>.lrc</code>{" "}
                dosyasının kendi hatası): çalarken <kbd>Alt</kbd>+<kbd>←</kbd> daha erken,{" "}
                <kbd>Alt</kbd>+<kbd>→</kbd> daha geç (50 ms). Şarkı başına bu bilgisayarda
                hatırlanır; bütün şarkılarda kayıyorsa Senkron panelindeki ses gecikmesini
                ayarlayın.
              </p>
            </>
          )}
        </div>
      )}

      <div className="settings__group">
        <h2 className="settings__title">Görsel güvenlik</h2>
        <button
          type="button"
          className={`settings__toggle${visualSafe.safe ? " is-on" : ""}`}
          aria-pressed={visualSafe.safe}
          onClick={() => void visualSafe.setSafe(!visualSafe.safe)}
        >
          <span className="settings__switch" aria-hidden />
          Epilepsi güvenli modu: {visualSafe.safe ? "Açık" : "Kapalı"}
        </button>
        <p className="settings__hint">
          Açıkken görseller saniyede en fazla bir kez parlar ve parlaklık yavaş değişir. Kapalıyken
          görseller sınırsızdır: müzikle birlikte hızlı yanıp sönebilir.
        </p>
        {visualSafe.error && <p className="settings__warn">{visualSafe.error}</p>}
      </div>

      <div className="settings__group">
        <h2 className="settings__title">Ses</h2>
        <button
          type="button"
          className={`settings__toggle${playback.options.normalize ? " is-on" : ""}`}
          aria-pressed={playback.options.normalize}
          onClick={() => void playback.setNormalize(!playback.options.normalize)}
        >
          <span className="settings__switch" aria-hidden />
          Ses yüksekliği eşitleme: {playback.options.normalize ? "Açık" : "Kapalı"}
        </button>
        <p className="settings__hint">
          Bütün şarkılar aynı yükseklikte çalar (EBU R128, −14 LUFS); yüksek kaydedilmiş şarkılar
          kısılır, sessiz kaydedilmişler bozulmadan yükseltilir. Ekolayzer de sesi kısmadan
          yükseltebilir: bas dediğinizde bas gerçekten artar. Diğer programlardan biraz kısık
          gelirse Windows sesini açın.
        </p>
        {playback.options.normalize && (
          <>
            <div className="settings__looks" role="group" aria-label="Eşitlemenin kapsamı">
              {LOUDNESS_SCOPES.map(({ id, name }) => (
                <button
                  key={id}
                  type="button"
                  className={`settings__look${playback.options.loudnessScope === id ? " is-on" : ""}`}
                  aria-pressed={playback.options.loudnessScope === id}
                  onClick={() => void playback.setLoudnessScope(id)}
                >
                  {name}
                </button>
              ))}
            </div>
            <p className="settings__hint">{LOUDNESS_SCOPE_HINT[playback.options.loudnessScope]}</p>
          </>
        )}
        <button
          type="button"
          className={`settings__toggle${playback.options.bitPerfect ? " is-on" : ""}`}
          aria-pressed={playback.options.bitPerfect}
          onClick={() => void playback.setBitPerfect(!playback.options.bitPerfect)}
        >
          <span className="settings__switch" aria-hidden />
          Bit-perfect (özel mod): {playback.options.bitPerfect ? "Açık" : "Kapalı"}
        </button>
        <p className="settings__hint">
          Şarkı ses aygıtına hiç değiştirilmeden, kendi hızında ve çözünürlüğünde gider; aygıt
          yalnızca Lyraska'ya ayrılır. Açıkken ekolayzer, kulaklık düzeltmesi ve ses yüksekliği
          eşitleme çalışmaz, diğer programların sesi duyulmaz. Tek istisna: çalma başlarken, sarınca
          ve duraklatıp sürdürürken ses 10 ms içinde yumuşakça açılıp kapanır (hoparlörden tık
          gelmesin diye); arada her örnek aynen gider.
        </p>
        <p className="settings__warn">
          Dikkat: özel modda Windows ses düzeyi çoğu aygıtta etkisizdir ve ses tam yükseklikte
          gelebilir. Açmadan önce kulaklığı çıkarın ya da aygıtın kendi ses düğmesini kısın.
        </p>
        {notice && (
          <p className="settings__warn">
            Bit-perfect açılamadı: {notice}. Ses normal yoldan çalıyor.
          </p>
        )}
        <button
          type="button"
          className={`settings__toggle${playback.options.smartTransition ? " is-on" : ""}`}
          aria-pressed={playback.options.smartTransition}
          onClick={() => void playback.setSmartTransition(!playback.options.smartTransition)}
        >
          <span className="settings__switch" aria-hidden />
          Akıllı geçiş: {playback.options.smartTransition ? "Açık" : "Kapalı"}
        </button>
        <p className="settings__hint">
          Açıkken şarkılar tempo ve cümle hizalanabiliyorsa DJ gibi birbirine geçer (bas takasıyla);
          hizalanamazsa boşluksuz art arda çalar. Albüm sırasıyla çalarken ve bit-perfect'te geçiş
          yapılmaz.
        </p>
        {playback.error && <p className="settings__warn">{playback.error}</p>}
      </div>

      <div className="settings__group">
        <h2 className="settings__title">Sesin yolu</h2>
        <p className="settings__text">
          {signalPath ?? "Bir şarkı açılınca sesin dosyadan hoparlöre giden yolu burada görünür."}
        </p>
        {status.track && (
          <p className={status.underruns > 0 ? "settings__warn" : "settings__hint"}>
            Kesinti: {status.underruns}
          </p>
        )}
        <p className="settings__hint">
          Şarkı, ses aygıtının kendi hızına Lyraska'nın stüdyo kalitesindeki dönüştürücüsüyle
          çevrilir; Windows sese dokunmaz. Taşma koruması, yüksek kayıtlardaki tepelerin cızırtı
          yapmasını önler.
        </p>
      </div>

      <div className="settings__group">
        <h2 className="settings__title">Klavye</h2>
        <dl className="settings__keys">
          {SHORTCUTS.map(([key, action]) => (
            <div key={key}>
              <dt>
                <kbd>{key}</kbd>
              </dt>
              <dd>{action}</dd>
            </div>
          ))}
        </dl>
      </div>

      {available && <ListeningSettings />}

      {available && <KeyPackageSettings />}

      {available && <DrumPackageSettings />}

      {available && <BackupSettings />}

      <div className="settings__group">
        <h2 className="settings__title">Program</h2>
        <p className="settings__text">
          {info.phase} · Sürüm {info.version} · {info.commit}
        </p>
        <p className="settings__hint">Ses motoru: {info.audioEngine}</p>
        {available && (
          <button
            type="button"
            className="glass-button"
            title="Hata ve çökme günlüğünü dosya gezgininde gösterir. Hata kaydı açarken bu dosyayı ekleyin."
            onClick={() => {
              openLog()
                .then(() => setLogError(null))
                .catch((e) => setLogError(errorMessage(e)));
            }}
          >
            Hata günlüğü
          </button>
        )}
        {logError && <p className="settings__warn">{logError}</p>}
      </div>

      <div className="settings__group">
        <h2 className="settings__title">Lisanslar</h2>
        <p className="settings__text">
          Lyraska özgür yazılımdır: GNU Genel Kamu Lisansı sürüm 3 (yalnızca bu sürüm, GPL-3.0-only)
          ile dağıtılır ve hiçbir garanti verilmez. Bu lisansın koşullarıyla kopyalayabilir,
          değiştirebilir ve dağıtabilirsiniz. © 2026 Lyraska katkıcıları. Kaynak kodu:
          github.com/lahmacunveayran/Lyraska
        </p>
        <p className="settings__hint">
          Program açık kaynak kütüphaneler içerir; telif sahipleri ve lisans metinleri aşağıda.
        </p>
        <LicenseText src="/lisanslar/GPL-3.0.txt" title="GNU GPL sürüm 3 (lisans metni)" />
        <LicenseText src="/lisanslar/UCUNCU-TARAF.txt" title="Üçüncü taraf lisans bildirimleri" />
      </div>
    </section>
  );
}

/**
 * Programın içine paketlenmiş bir lisans metni; yalnızca açılınca yüklenir (bildirimler 450 KB).
 * `fetch().text()` her zaman UTF-8 okur: Türkçe harfler, sunucunun bildirdiği karakter kümesinden
 * bağımsız olarak doğru görünür.
 */
function LicenseText({ src, title }: { src: string; title: string }) {
  const [text, setText] = useState<string | null>(null);
  const [failed, setFailed] = useState(false);
  return (
    <details
      className="settings__notices"
      onToggle={(event) => {
        if (!event.currentTarget.open || text !== null) return;
        fetch(src)
          .then((response) => (response.ok ? response.text() : Promise.reject(response.status)))
          .then(setText)
          .catch(() => setFailed(true));
      }}
    >
      <summary className="glass-button">{title}</summary>
      {failed ? (
        <p className="settings__warn">Metin açılamadı ({src}).</p>
      ) : (
        text !== null && (
          <pre className="settings__notices-text" tabIndex={0} aria-label={title}>
            {text}
          </pre>
        )
      )}
    </details>
  );
}
