import { useEffect, useMemo, useRef, useState } from "react";
import type { AutoDjControls } from "../hooks/useAutoDj";
import {
  CURVES,
  EXPLORATION_MAX_PCT,
  MINUTES_RANGE,
  POOL_KINDS,
  TRACKS_RANGE,
  YEAR_RANGE,
  type DjPoolKind,
  type PendingFocus,
  choiceLabel,
  curvePoints,
  defaultPool,
  focusAfterResult,
  poolProblem,
  repairPool,
  setSummary,
  sortedAlbums,
  sortedChoices,
  stepKeyText,
} from "../lib/autoDj";
import type { DjPool, DjPoolChoices, Playlist } from "../lib/backend";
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
  /** Havuz seçenekleri (albüm, sanatçı, tür, yıllar); yüklenmediyse `null`. */
  choices: DjPoolChoices | null;
  /** Seçenekler okunamadıysa nedeni. */
  choicesError?: string | null;
  /** Çalma listeleri; yüklenmediyse `null`. */
  playlists: Playlist[] | null;
  /** Klasör seçme penceresi; vazgeçilirse `null`. */
  onPickFolder: () => Promise<string | null>;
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
export function AutoDjPanel({
  autoDj,
  available,
  hasCurrent,
  tracks,
  onPlay,
  choices,
  choicesError = null,
  playlists,
  onPickFolder,
}: AutoDjPanelProps) {
  const { options, setOptions, set, busy, replacing, error } = autoDj;
  const pool = options.pool;
  const problem = poolProblem(pool, choices, playlists);
  const albums = useMemo(() => sortedAlbums(choices), [choices]);
  const artists = useMemo(() => sortedChoices(choices?.artists), [choices]);
  const genres = useMemo(() => sortedChoices(choices?.genres), [choices]);
  const lists = useMemo(
    () => [...(playlists ?? [])].sort((a, b) => a.name.localeCompare(b.name, "tr")),
    [playlists],
  );
  // Her türün son seçimi: türler arasında gidip gelince (ör. klasöre dönünce) seçim kaybolmaz.
  const lastByKind = useRef(new Map<DjPoolKind, DjPool>());
  const chooseKind = (kind: DjPoolKind) => {
    lastByKind.current.set(pool.kind, pool);
    const saved = lastByKind.current.get(kind);
    setOptions({
      pool:
        saved && poolProblem(saved, choices, playlists) === null
          ? saved
          : defaultPool(kind, choices, playlists ?? []),
    });
  };
  // Seçenekler sonradan gelirse ya da seçili öğe kütüphaneden kalkarsa ilk uygun seçenek seçilir;
  // kullanıcının geçerli seçimi ve yazdığı yıl hiç ezilmez (`repairPool`).
  useEffect(() => {
    const next = repairPool(pool, choices, playlists);
    if (next) setOptions({ pool: next });
  }, [choices, playlists, pool, setOptions]);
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
    // Kaynak seçilmemişken (ör. klasöre geçildi) değiştirme de kurulamaz; neden düğmenin yanında yazar.
    if (working || problem !== null) return;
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
          <legend>Şarkılar nereden?</legend>
          <div className="sync__setting">
            <label htmlFor="autodj-pool">Kaynak</label>
            <select
              id="autodj-pool"
              value={pool.kind}
              onChange={(e) => chooseKind(e.currentTarget.value as DjPoolKind)}
            >
              {POOL_KINDS.map((k) => (
                <option key={k.id} value={k.id}>
                  {k.label}
                </option>
              ))}
            </select>
          </div>
          {pool.kind === "album" && (
            <div className="sync__setting">
              <label htmlFor="autodj-pool-album">Albüm</label>
              <select
                id="autodj-pool-album"
                value={albums.findIndex((a) => a.name === pool.album && a.artist === pool.artist)}
                onChange={(e) => {
                  const a = albums[Number(e.currentTarget.value)];
                  if (a) setOptions({ pool: { kind: "album", album: a.name, artist: a.artist } });
                }}
              >
                {albums.length === 0 && <option value={-1}>Kütüphanede albüm yok</option>}
                {albums.map((a, i) => (
                  <option key={`${a.name}\u0000${a.artist ?? ""}`} value={i}>
                    {choiceLabel(a)}
                  </option>
                ))}
              </select>
            </div>
          )}
          {pool.kind === "artist" && (
            <div className="sync__setting">
              <label htmlFor="autodj-pool-artist">Sanatçı</label>
              <select
                id="autodj-pool-artist"
                value={pool.artist}
                onChange={(e) =>
                  setOptions({ pool: { kind: "artist", artist: e.currentTarget.value } })
                }
              >
                {artists.length === 0 && <option value="">Kütüphanede sanatçı yok</option>}
                {artists.map((a) => (
                  <option key={a.name} value={a.name}>
                    {choiceLabel(a)}
                  </option>
                ))}
              </select>
            </div>
          )}
          {pool.kind === "playlist" && (
            <div className="sync__setting">
              <label htmlFor="autodj-pool-playlist">Liste</label>
              <select
                id="autodj-pool-playlist"
                value={pool.id}
                onChange={(e) =>
                  setOptions({ pool: { kind: "playlist", id: Number(e.currentTarget.value) } })
                }
              >
                {lists.length === 0 && <option value={-1}>Çalma listesi yok</option>}
                {lists.map((p) => (
                  <option key={p.id} value={p.id}>
                    {`${p.name} · ${p.trackCount} şarkı`}
                  </option>
                ))}
              </select>
            </div>
          )}
          {pool.kind === "genre" && (
            <div className="sync__setting">
              <label htmlFor="autodj-pool-genre">Tür</label>
              <select
                id="autodj-pool-genre"
                value={pool.genre}
                onChange={(e) =>
                  setOptions({ pool: { kind: "genre", genre: e.currentTarget.value } })
                }
              >
                {genres.length === 0 && <option value="">Etiketlerde tür yok</option>}
                {genres.map((g) => (
                  <option key={g.name} value={g.name}>
                    {choiceLabel(g)}
                  </option>
                ))}
              </select>
            </div>
          )}
          {pool.kind === "years" && (
            <div className="autodj__row">
              <label className="autodj__option">
                İlk yıl
                <input
                  type="number"
                  className="autodj__year"
                  min={YEAR_RANGE.min}
                  max={YEAR_RANGE.max}
                  value={pool.from || ""}
                  onChange={(e) =>
                    setOptions({ pool: { ...pool, from: Number(e.currentTarget.value) || 0 } })
                  }
                />
              </label>
              <label className="autodj__option">
                Son yıl
                <input
                  type="number"
                  className="autodj__year"
                  min={YEAR_RANGE.min}
                  max={YEAR_RANGE.max}
                  value={pool.to || ""}
                  onChange={(e) =>
                    setOptions({ pool: { ...pool, to: Number(e.currentTarget.value) || 0 } })
                  }
                />
              </label>
            </div>
          )}
          {pool.kind === "folder" && (
            <div className="autodj__row">
              <button
                type="button"
                className="hw-button"
                onClick={() => {
                  void onPickFolder().then((path) => {
                    if (path) setOptions({ pool: { kind: "folder", path } });
                  });
                }}
              >
                Klasör seç…
              </button>
              <span className="sync__caption autodj__folder" title={pool.path || undefined}>
                {pool.path || "Klasör seçilmedi"}
              </span>
            </div>
          )}
          {choicesError && (
            <p className="sync__caption" role="alert">
              {`Seçenekler okunamadı: ${choicesError}`}
            </p>
          )}
          <p className="sync__caption">
            {pool.kind === "library"
              ? "Set bütün kütüphaneden kurulur."
              : "Set yalnızca buradan kurulur; başlangıç şarkısı başka yerden olabilir. Yetmezse set kısalır ve nedeni yazılır."}
          </p>
        </fieldset>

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
            aria-disabled={!available || working || problem !== null}
            aria-describedby={problem !== null ? "autodj-pool-problem" : undefined}
            aria-busy={busy}
            onClick={() => {
              if (available && problem === null) suggest();
            }}
          >
            {busy ? "Hazırlanıyor…" : set ? "Yeniden öner" : "Set öner"}
          </button>
          {problem !== null && (
            <span className="sync__caption" id="autodj-pool-problem">
              {problem}
            </span>
          )}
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
                          aria-describedby={
                            problem !== null
                              ? "autodj-replace-help autodj-pool-problem"
                              : "autodj-replace-help"
                          }
                          title={REPLACE_HELP}
                          aria-disabled={step.locked || working || problem !== null}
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
