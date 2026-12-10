import { useEffect, useMemo, useRef, useState } from "react";
import type { AutoDjControls } from "../hooks/useAutoDj";
import {
  CURVES,
  EXPLORATION_MAX_PCT,
  MINUTES_RANGE,
  TRACKS_RANGE,
  type PendingFocus,
  curvePoints,
  focusAfterResult,
  setSummary,
  stepKeyText,
} from "../lib/autoDj";
import { type TrackName, trackName } from "../lib/crossfadeAbx";
import { formatBpm, formatTime } from "../lib/format";

export interface AutoDjPanelProps {
  autoDj: AutoDjControls;
  /** Ses çalınabilir mi (tarayıcı önizlemesinde hayır). */
  available: boolean;
  /** Şu an bir şarkı açık mı ("çalan şarkıdan başla" için). */
  hasCurrent: boolean;
  /** Kütüphanedeki şarkılar (başlangıç şarkısını seçmek için). */
  tracks: TrackName[];
  /** Seti çalma sırasına koyup ilk şarkıyı çalar. */
  onPlay: (paths: string[]) => void;
}

/** "Buradan değiştir"in ne yaptığı (görünür ipucu ve düğmenin açıklaması). */
const REPLACE_HELP =
  "Bu şarkı ve sonraki kilitsiz şarkılar yeniden seçilir; kilitliler yerinde kalır.";

function CurveChoice({
  id,
  label,
  selected,
  onSelect,
}: {
  id: (typeof CURVES)[number]["id"];
  label: string;
  selected: boolean;
  onSelect: () => void;
}) {
  return (
    <label className={`autodj__curve${selected ? " is-selected" : ""}`}>
      <input
        type="radio"
        name="autodj-curve"
        value={id}
        checked={selected}
        onChange={onSelect}
        className="autodj__radio"
      />
      <svg viewBox="0 0 100 30" width="100" height="30" aria-hidden="true" focusable="false">
        <polyline points={curvePoints(id, 100, 30)} className="autodj__curve-line" />
      </svg>
      <span>{label}</span>
    </label>
  );
}

/**
 * Otomatik DJ (F6 v1): kütüphaneden açıklamalı bir set önerir; sıra, kilit, değiştirme ve "Çal".
 * Öneri sessiz seçicidendir ve her adımın gerekçesi görünür.
 */
export function AutoDjPanel({ autoDj, available, hasCurrent, tracks, onPlay }: AutoDjPanelProps) {
  const { options, setOptions, set, busy, replacing, error } = autoDj;
  const sorted = useMemo(
    () =>
      tracks
        .map((t) => ({ path: t.path, name: trackName(t) }))
        .sort((a, b) => a.name.localeCompare(b.name, "tr")),
    [tracks],
  );
  const [open, setOpen] = useState<ReadonlySet<string>>(new Set());
  const working = busy || replacing !== null;
  // Öneri ya da değiştirme sonucu gelince odağın gideceği yer: değiştirilen satırın "Buradan değiştir"i
  // (satır yeniden oluşsa da) ya da set özeti. Hata olursa odak olduğu yerde kalır. Hedef yalnızca isteğin sonucu
  // gelince harcanır (`focusAfterResult`).
  const pendingFocus = useRef<PendingFocus | null>(null);
  const replaceButtons = useRef<(HTMLButtonElement | null)[]>([]);
  const summary = useRef<HTMLParagraphElement | null>(null);
  useEffect(() => {
    const target = focusAfterResult(pendingFocus.current, set);
    if (!target) return;
    pendingFocus.current = null;
    if (target.kind === "summary") summary.current?.focus();
    else replaceButtons.current[target.index]?.focus();
  }, [set]);
  useEffect(() => {
    if (error) pendingFocus.current = null;
  }, [error]);
  const suggest = () => {
    if (working) return;
    pendingFocus.current = { target: { kind: "summary" }, from: set };
    void autoDj.suggest();
  };
  const replace = (index: number) => {
    if (working) return;
    pendingFocus.current = { target: { kind: "replace", index }, from: set };
    void autoDj.replace(index);
  };
  const curve = CURVES.find((c) => c.id === options.curve) ?? CURVES[0]!;

  const toggleOpen = (path: string) =>
    setOpen((previous) => {
      const next = new Set(previous);
      if (!next.delete(path)) next.add(path);
      return next;
    });

  return (
    <section className="marker autodj" aria-label="Otomatik DJ">
      <header className="library__header marker__header">
        <h2 className="library__title">Otomatik DJ</h2>
        <span className="marker__track">Kütüphanenizden, nedenini söyleyen bir set kurar.</span>
      </header>
      <div className="marker__body">
        <div className="marker__help">
          <p>
            Tempo, ton ve enerjiye bakarak şarkıları birbirine yakışacak şekilde dizer. Her şarkının
            yanındaki <strong>Neden?</strong> düğmesi o şarkının neden seçildiğini anlatır.
          </p>
        </div>

        <fieldset className="autodj__group">
          <legend>Uzunluk</legend>
          <div className="autodj__row">
            <label className="autodj__option">
              <input
                type="radio"
                name="autodj-length"
                checked={options.lengthMode === "tracks"}
                onChange={() => setOptions({ lengthMode: "tracks" })}
              />
              Şarkı sayısı
            </label>
            <label className="autodj__option">
              <input
                type="radio"
                name="autodj-length"
                checked={options.lengthMode === "minutes"}
                onChange={() => setOptions({ lengthMode: "minutes" })}
              />
              Süre
            </label>
          </div>
          {options.lengthMode === "tracks" ? (
            <div className="sync__setting">
              <label htmlFor="autodj-tracks">Şarkı</label>
              <input
                id="autodj-tracks"
                type="range"
                min={TRACKS_RANGE.min}
                max={TRACKS_RANGE.max}
                step={1}
                value={options.tracks}
                onChange={(e) => setOptions({ tracks: Number(e.currentTarget.value) })}
              />
              <span className="sync__value">{options.tracks} şarkı</span>
            </div>
          ) : (
            <div className="sync__setting">
              <label htmlFor="autodj-minutes">Süre</label>
              <input
                id="autodj-minutes"
                type="range"
                min={MINUTES_RANGE.min}
                max={MINUTES_RANGE.max}
                step={5}
                value={options.minutes}
                onChange={(e) => setOptions({ minutes: Number(e.currentTarget.value) })}
              />
              <span className="sync__value">{options.minutes} dk</span>
            </div>
          )}
        </fieldset>

        <fieldset className="autodj__group">
          <legend>Setin gidişi</legend>
          <div className="autodj__curves">
            {CURVES.map((c) => (
              <CurveChoice
                key={c.id}
                id={c.id}
                label={c.label}
                selected={options.curve === c.id}
                onSelect={() => setOptions({ curve: c.id })}
              />
            ))}
          </div>
          <p className="sync__caption" aria-live="polite">
            {curve.hint}
          </p>
        </fieldset>

        <div className="autodj__group">
          <div className="sync__setting">
            <label htmlFor="autodj-explore">Keşif</label>
            <input
              id="autodj-explore"
              type="range"
              min={0}
              max={EXPLORATION_MAX_PCT}
              step={5}
              value={options.explorationPct}
              aria-describedby="autodj-explore-help"
              onChange={(e) => setOptions({ explorationPct: Number(e.currentTarget.value) })}
            />
            <span className="sync__value">%{options.explorationPct}</span>
          </div>
          <p className="sync__caption" id="autodj-explore-help">
            Hiç ya da az dinlediğiniz şarkılara ne kadar yer verileceği. 0: yalnızca bildikleriniz.
          </p>
        </div>

        <fieldset className="autodj__group">
          <legend>Başlangıç</legend>
          <div className="autodj__row">
            <label className="autodj__option">
              <input
                type="radio"
                name="autodj-start"
                checked={options.start === "auto" || (options.start === "current" && !hasCurrent)}
                onChange={() => setOptions({ start: "auto" })}
              />
              Seçici seçsin
            </label>
            <label className="autodj__option">
              <input
                type="radio"
                name="autodj-start"
                checked={options.start === "current" && hasCurrent}
                disabled={!hasCurrent}
                onChange={() => setOptions({ start: "current" })}
              />
              Çalan şarkı{hasCurrent ? "" : " (şu an şarkı çalmıyor)"}
            </label>
            <label className="autodj__option">
              <input
                type="radio"
                name="autodj-start"
                checked={options.start === "chosen"}
                disabled={sorted.length === 0}
                onChange={() => setOptions({ start: "chosen" })}
              />
              Kütüphaneden bir şarkı
            </label>
          </div>
          {options.start === "chosen" && (
            <div className="sync__setting">
              <label htmlFor="autodj-start-song">İlk şarkı</label>
              <select
                id="autodj-start-song"
                value={options.startPath ?? ""}
                onChange={(e) => setOptions({ startPath: e.currentTarget.value || null })}
              >
                <option value="">Şarkı seçin (seçmezseniz seçici seçer)</option>
                {sorted.map((t) => (
                  <option key={t.path} value={t.path}>
                    {t.name}
                  </option>
                ))}
              </select>
            </div>
          )}
        </fieldset>

        <div className="marker__actions">
          <button
            type="button"
            className="hw-button hw-button--primary"
            aria-disabled={!available || working}
            aria-busy={busy}
            onClick={() => {
              if (available) suggest();
            }}
          >
            {busy ? "Hazırlanıyor…" : set ? "Yeniden öner" : "Set öner"}
          </button>
          {!available && (
            <span className="sync__caption">Bu özellik yalnızca masaüstü programında çalışır.</span>
          )}
        </div>

        {error && (
          <p className="library__notice library__problem" role="alert">
            {error}
          </p>
        )}

        {set && (
          <div className="autodj__set">
            <p className="autodj__summary" role="status" tabIndex={-1} ref={summary}>
              {replacing !== null ? "Adım değiştiriliyor…" : setSummary(set)}
            </p>
            <ol className="autodj__list" aria-label="Önerilen set">
              {set.steps.map((step, index) => {
                const explainId = `autodj-why-${index}`;
                const shown = open.has(step.path);
                const meta = [
                  step.bpm !== null ? formatBpm(step.bpm) : null,
                  stepKeyText(step.key),
                  step.durationSecs !== null ? formatTime(step.durationSecs) : null,
                ].filter((m) => m !== null);
                return (
                  <li
                    key={`${index}-${step.path}`}
                    className={`autodj__step${step.locked ? " is-locked" : ""}${
                      replacing === index ? " is-replacing" : ""
                    }`}
                  >
                    <div className="autodj__line">
                      <span className="autodj__num" aria-hidden="true">
                        {index + 1}
                      </span>
                      <span className="autodj__song">
                        <span className="autodj__title" title={step.path}>
                          {step.title}
                        </span>
                        <span className="autodj__meta">
                          {[step.artist, ...meta].filter((m) => m).join(" · ")}
                          {step.discovery && <span className="autodj__badge">keşif</span>}
                          {step.hardPair && <span className="autodj__badge">zor geçiş</span>}
                          {step.locked && <span className="autodj__badge">kilitli</span>}
                        </span>
                      </span>
                      <span className="autodj__buttons">
                        <button
                          type="button"
                          className="chip chip--button"
                          aria-expanded={shown}
                          aria-controls={explainId}
                          onClick={() => toggleOpen(step.path)}
                        >
                          Neden?
                        </button>
                        {/* Aç/kapa düğmesinin adı durumla değişmez (durumu `aria-pressed` söyler);
                            görünen yazı adın içindedir (WCAG 2.5.3). */}
                        <button
                          type="button"
                          className={`chip chip--button${step.locked ? " is-selected" : ""}`}
                          aria-pressed={step.locked}
                          aria-label={`Kilitle: ${step.title}`}
                          aria-disabled={working}
                          onClick={() => {
                            if (!working) autoDj.toggleLock(index);
                          }}
                        >
                          Kilitle
                        </button>
                        {/* Seçici bu adımdan sonrasını yeni şarkıya göre baştan arar: düğme
                            yalnızca bu satırı değiştiriyormuş gibi görünmesin. */}
                        <button
                          type="button"
                          className="chip chip--button"
                          aria-label={`Buradan değiştir: ${step.title}`}
                          aria-describedby="autodj-replace-help"
                          title={REPLACE_HELP}
                          aria-disabled={step.locked || working}
                          ref={(el) => {
                            replaceButtons.current[index] = el;
                          }}
                          onClick={() => {
                            if (!step.locked) replace(index);
                          }}
                        >
                          Buradan değiştir
                        </button>
                      </span>
                    </div>
                    <p className="autodj__why" id={explainId} hidden={!shown}>
                      {step.explanation}
                    </p>
                  </li>
                );
              })}
            </ol>
            <p className="sync__caption" id="autodj-replace-help">
              {REPLACE_HELP}
            </p>
            {set.notes.length > 0 && (
              <ul className="autodj__notes" aria-label="Set notları">
                {set.notes.map((note) => (
                  <li key={note}>{note}</li>
                ))}
              </ul>
            )}
            <div className="marker__actions">
              <button
                type="button"
                className="hw-button hw-button--primary"
                aria-disabled={!available || working || set.steps.length === 0}
                onClick={() => {
                  if (available && !working && set.steps.length > 0) {
                    onPlay(set.steps.map((s) => s.path));
                  }
                }}
              >
                Seti çal
              </button>
            </div>
            <p className="sync__caption">
              Set sırayla çalınır ve karışık çalmayı kapatır; şarkılar arasındaki geçiş çalma
              ayarlarınıza göre yapılır. Tempo ve ton seçimde gözetilir ama akıllı geçiş yalnızca
              temposu çok yakın (en çok %2 fark) ve vuruşları güvenilir şarkıları vuruşa hizalar;
              ötekiler vuruşa hizalanmadan geçer ya da art arda boşluksuz çalar.
            </p>
          </div>
        )}
      </div>
    </section>
  );
}
