import { useMemo } from "react";
import type { CrossfadeAbxControls } from "../hooks/useCrossfadeAbx";
import type { CrossfadeSummary } from "../lib/backend";
import {
  KIND_CHOICES,
  PAIR_LABELS,
  kindChoice,
  labelAccusative,
  labelText,
  progressText,
  queuePairs,
  stretchPairs,
  summaryLines,
  trackName,
  type TrackName,
} from "../lib/crossfadeAbx";
import { fileStem, formatTime } from "../lib/format";

export interface CrossfadeAbxPanelProps {
  test: CrossfadeAbxControls;
  /** Ses çalınabilir mi (tarayıcı önizlemesinde hayır). */
  available: boolean;
  /** Kütüphanedeki şarkılar (çift seçimi için). */
  tracks: TrackName[];
  /** Çalma sırası ve çalan şarkının yeri (önerilen çiftler için). */
  queue: string[];
  queueIndex: number;
}

/** 20 çifte ulaşmış türlerin sonucu. */
function Summary({ summary }: { summary: CrossfadeSummary }) {
  return (
    <div className="crossfade-abx__summary" role="status">
      {summary.kinds.map((k) => {
        const { title, lines } = summaryLines(k);
        return (
          <div key={k.kind} className="abx__result">
            <h3>{title}</h3>
            {lines.map((line) => (
              <p key={line}>{line}</p>
            ))}
          </div>
        );
      })}
      {summary.skipped > 0 && (
        <p className="sync__caption">
          Planı yapılamadığı için atlanan çift: {summary.skipped} (sonuca girmez).
        </p>
      )}
    </div>
  );
}

function Setup({ test, available, tracks, queue, queueIndex }: CrossfadeAbxPanelProps) {
  const names = useMemo(() => new Map(tracks.map((t) => [t.path, trackName(t)])), [tracks]);
  const sorted = useMemo(
    () =>
      tracks
        .map((t) => ({ path: t.path, name: trackName(t) }))
        .sort((a, b) => a.name.localeCompare(b.name, "tr")),
    [tracks],
  );
  const nameOf = (path: string) => names.get(path) ?? fileStem(path);
  const bpms = useMemo(() => new Map(tracks.map((t) => [t.path, t.bpm ?? null])), [tracks]);
  const stretch = test.kind === "stretchVsVarispeed";
  const suggestions = stretch
    ? stretchPairs(queue, queueIndex, (path) => bpms.get(path) ?? null)
    : queuePairs(queue, queueIndex);
  const { overview, check } = test;
  const progress = overview.kinds.find((k) => k.kind === test.kind)?.pairs ?? 0;
  const ready =
    test.outgoing !== null &&
    test.incoming !== null &&
    check?.alignable === true &&
    !test.busy &&
    available;

  return (
    <>
      <div className="marker__help">
        <p>
          Aynı iki şarkı arasındaki geçiş iki farklı yöntemle çizilir ve <strong>1</strong>,{" "}
          <strong>2</strong> diye rastgele dağıtılır. Hangisinin hangisi olduğu gösterilmez. İkisini
          de dinleyip beğendiğinizi seçersiniz.
        </p>
        <p>
          Sonuç bir türde {overview.revealPairs} çift dolunca gösterilir. Sonuçlar yalnızca bu
          bilgisayarda saklanır.
        </p>
      </div>

      <fieldset className="crossfade-abx__kinds">
        <legend>Karşılaştırma</legend>
        {KIND_CHOICES.map((choice) => (
          <label key={choice.kind} className="crossfade-abx__kind">
            <input
              type="radio"
              name="crossfade-abx-kind"
              value={choice.kind}
              checked={test.kind === choice.kind}
              onChange={() => test.setKind(choice.kind)}
            />
            <span>
              <strong>{choice.label}</strong>
              <span className="sync__caption">{choice.detail}</span>
            </span>
          </label>
        ))}
      </fieldset>
      <p className="sync__caption">{progressText(progress, overview.revealPairs)}</p>

      <div className="crossfade-abx__pairs">
        <h3 className="crossfade-abx__heading">
          {stretch
            ? "Önerilen çiftler (çalma sırasından, temposu %1–4 farklı)"
            : "Önerilen çiftler (çalma sırasından)"}
        </h3>
        {suggestions.length === 0 ? (
          <p className="sync__caption">
            {stretch
              ? "Çalma sırasında temposu %1–4 farklı iki şarkı yok. Aşağıdan kütüphaneden iki şarkı seçin."
              : "Çalma sırasında ardışık iki şarkı yok. Aşağıdan kütüphaneden iki şarkı seçin."}
          </p>
        ) : (
          <ul className="crossfade-abx__suggestions">
            {suggestions.map((pair) => {
              const selected = pair.outgoing === test.outgoing && pair.incoming === test.incoming;
              return (
                <li key={`${pair.outgoing}\n${pair.incoming}`}>
                  <button
                    type="button"
                    className={`chip chip--button${selected ? " is-selected" : ""}`}
                    aria-pressed={selected}
                    onClick={() => test.setPair(pair.outgoing, pair.incoming)}
                  >
                    {nameOf(pair.outgoing)} → {nameOf(pair.incoming)}
                  </button>
                </li>
              );
            })}
          </ul>
        )}

        <h3 className="crossfade-abx__heading">Kütüphaneden</h3>
        <div className="sync__setting abx__settings crossfade-abx__pick">
          <label htmlFor="crossfade-abx-outgoing">Giden</label>
          <select
            id="crossfade-abx-outgoing"
            value={test.outgoing ?? ""}
            onChange={(e) => test.setPair(e.currentTarget.value || null, test.incoming)}
          >
            <option value="">Şarkı seçin</option>
            {sorted.map((t) => (
              <option key={t.path} value={t.path}>
                {t.name}
              </option>
            ))}
          </select>
          <label htmlFor="crossfade-abx-incoming">Gelen</label>
          <select
            id="crossfade-abx-incoming"
            value={test.incoming ?? ""}
            onChange={(e) => test.setPair(test.outgoing, e.currentTarget.value || null)}
          >
            <option value="">Şarkı seçin</option>
            {sorted.map((t) => (
              <option key={t.path} value={t.path}>
                {t.name}
              </option>
            ))}
          </select>
        </div>
      </div>

      <div aria-live="polite">
        {test.outgoing !== null && test.incoming !== null && (
          <p className={`sync__caption${check?.alignable === false ? " library__problem" : ""}`}>
            {test.checking || check === null
              ? "Çift denetleniyor…"
              : check.alignable
                ? `${nameOf(test.outgoing)} → ${nameOf(test.incoming)}: geçiş vuruşa hizalanabiliyor.`
                : check.reason}
          </p>
        )}
        {check?.alignable === false && (
          <button type="button" className="chip chip--button" onClick={test.recheck}>
            Yeniden denetle
          </button>
        )}
      </div>

      {overview.summary && <Summary summary={overview.summary} />}
      {overview.summaryHeld && (
        <p className="sync__caption">
          Sonuç hazır; testi bitirince görünür (test sürerken bilerek gösterilmez).
        </p>
      )}
      {overview.notice && <p className="library__notice">{overview.notice}</p>}

      <div className="marker__actions">
        <button
          type="button"
          className="hw-button hw-button--primary"
          disabled={!ready}
          onClick={() => void test.start()}
        >
          {test.busy ? "Hazırlanıyor…" : "Çifti hazırla"}
        </button>
        {test.status.active && (
          <button
            type="button"
            className="chip chip--button"
            disabled={test.busy}
            onClick={() => void test.stop()}
          >
            Testi bitir
          </button>
        )}
      </div>
    </>
  );
}

const FAMILIAR_CHOICES: [boolean | null, string][] = [
  [true, "Evet"],
  [false, "Hayır"],
  [null, "Söylemeyeyim"],
];

function Listening({ test }: { test: CrossfadeAbxControls }) {
  const { status } = test;
  const progress = status.clipSecs > 0 ? Math.min(1, status.positionSecs / status.clipSecs) : 0;
  const mid = status.clipSecs > 0 ? Math.min(1, status.midSecs / status.clipSecs) : 0.5;
  const bothHeard = PAIR_LABELS.every((l) => test.heard.includes(l));
  return (
    <>
      <p className="sync__caption">
        {kindChoice(status.kind).neutral} · Giden: {status.outgoingName} · Gelen:{" "}
        {status.incomingName}
        <br />
        Bölüm: {formatTime(status.clipSecs)}. Geçişin ortası: {formatTime(status.midSecs)} (iki
        dinlemede de aynı yer).
      </p>
      <div
        className="abx__progress crossfade-abx__progress"
        role="progressbar"
        aria-label="Bölümdeki konum"
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={Math.round(progress * 100)}
      >
        <span style={{ width: `${(progress * 100).toFixed(1)}%` }} />
        <i
          className="crossfade-abx__mid"
          style={{ left: `${(mid * 100).toFixed(1)}%` }}
          aria-hidden
        />
      </div>

      <div className="abx__choices crossfade-abx__choices" role="group" aria-label="Dinle">
        {PAIR_LABELS.map((label) => (
          <button
            key={label}
            type="button"
            className={`hw-button abx__choice${status.playing === label ? " is-selected" : ""}`}
            aria-pressed={status.playing === label}
            onClick={() => void test.select(label)}
          >
            {labelText(label)}
          </button>
        ))}
        <button
          type="button"
          className="hw-button abx__choice abx__pause"
          disabled={status.playing === null}
          onClick={() => void test.pause()}
        >
          Duraklat
        </button>
      </div>
      <p className="sync__caption" aria-live="polite">
        {status.playing === null ? "Duraklatıldı." : `Şimdi çalan: ${labelText(status.playing)}.`}
      </p>

      {status.answered ? (
        <div className="abx__answer" aria-live="polite">
          <p className="abx__trial">
            Yanıt kaydedildi. Bu türde {status.recordedPairs} çift.{" "}
            {status.recordedPairs >= status.revealPairs
              ? "Sonuç hazır; testi bitirince görünür (test sürerken bilerek gösterilmez)."
              : `Sonuç ${status.revealPairs} çiftte görünür (${status.revealPairs - status.recordedPairs} çift kaldı).`}
          </p>
          <div className="marker__actions">
            <button
              type="button"
              className="hw-button hw-button--primary"
              onClick={() => void test.nextPair()}
            >
              Sonraki çift
            </button>
            <button
              type="button"
              className="chip chip--button"
              disabled={test.busy}
              onClick={() => void test.stop()}
            >
              Testi bitir
            </button>
          </div>
        </div>
      ) : (
        <div className="abx__answer">
          <fieldset className="crossfade-abx__familiar">
            <legend>Bu şarkıları önceden tanıyor muydunuz? (isteğe bağlı)</legend>
            {FAMILIAR_CHOICES.map(([value, label]) => (
              <label key={label}>
                <input
                  type="radio"
                  name="crossfade-abx-familiar"
                  checked={test.familiar === value}
                  onChange={() => test.setFamiliar(value)}
                />
                {label}
              </label>
            ))}
          </fieldset>
          <p className="abx__trial" id="crossfade-abx-question">
            Hangi geçişi tercih edersiniz?
          </p>
          <div className="marker__actions" role="group" aria-labelledby="crossfade-abx-question">
            {PAIR_LABELS.map((label) => (
              <button
                key={label}
                type="button"
                className="hw-button hw-button--primary"
                disabled={!bothHeard || test.busy}
                onClick={() => void test.answer(label)}
              >
                {labelAccusative(label)} tercih ederim
              </button>
            ))}
            <button
              type="button"
              className="chip chip--button"
              disabled={test.busy}
              onClick={() => void test.stop()}
            >
              Testi bitir
            </button>
          </div>
          {!bothHeard && (
            <p className="sync__caption">
              Yanıt vermeden önce 1'i ve 2'yi en az birer kez dinleyin.
            </p>
          )}
        </div>
      )}
      {status.notice && <p className="library__notice">{status.notice}</p>}
    </>
  );
}

/** Kör geçiş testi (M4a): aynı çiftin iki geçişinden hangisinin tercih edildiği. */
export function CrossfadeAbxPanel(props: CrossfadeAbxPanelProps) {
  const { test } = props;
  return (
    <>
      {!test.status.active || test.choosing ? <Setup {...props} /> : <Listening test={test} />}
      {test.error && <p className="library__notice library__problem">{test.error}</p>}
    </>
  );
}
