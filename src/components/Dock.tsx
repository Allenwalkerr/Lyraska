import { SeekBar } from "./SeekBar";
import {
  EjectIcon,
  NextIcon,
  PauseIcon,
  PlayIcon,
  PreviousIcon,
  ShuffleIcon,
  StopIcon,
  ThumbDownIcon,
  ThumbUpIcon,
} from "./icons";
import { formatTime } from "../lib/format";
import type { TimelineLayout } from "../lib/timeline";
import type { DropEffect, StripDetail, StripStyle } from "../lib/stripDraft";
import type { PlayerControls } from "../hooks/usePlayer";
import { useTrackFeedback } from "../hooks/useTrackFeedback";

export interface DockProps {
  player: PlayerControls;
  /** Ekranda gösterilen (akıcı) konum. */
  position: number;
  /** Şarkı haritası (analiz bitmediyse `null`: düz çubuk). */
  layout: TimelineLayout | null;
  /** Şeridin geçici taslağı (geliştirme bayrağı); `null` ürünün bugünkü şeridi. */
  draft?: { style: StripStyle; detail: StripDetail; drop?: DropEffect } | null;
  /** Epilepsi güvenli modu (şerit taslakları). */
  safe?: boolean;
  /** "Animasyonları azalt" (şerit taslakları durgun). */
  reducedMotion?: boolean;
  canNext: boolean;
  onPrevious: () => void;
  onNext: () => void;
  /** Karışık çal açık mı. */
  shuffle: boolean;
  onToggleShuffle: () => void;
}

/** Alttaki cam: şarkı haritası şeridi, süre ve çalma düğmeleri. */
export function Dock({
  player,
  position,
  layout,
  draft = null,
  safe = false,
  reducedMotion = false,
  canNext,
  onPrevious,
  onNext,
  shuffle,
  onToggleShuffle,
}: DockProps) {
  const { status, available } = player;
  const hasTrack = status.track !== null;
  const playing = status.state === "playing";
  const durationSecs = status.track?.durationSecs ?? null;
  const feedback = useTrackFeedback(status.track?.path ?? null);

  return (
    <footer className="dock chrome">
      <SeekBar
        positionSecs={position}
        durationSecs={durationSecs}
        disabled={!available}
        onSeek={(seconds) => void player.seek(seconds)}
        layout={layout}
        draft={draft}
        // Duraklatılınca da durgun: tel titreşimi ya da parıltı donup kalmasın.
        calm={safe || reducedMotion || !playing}
        safe={safe}
        still={reducedMotion || !playing}
        playing={playing}
      />
      <div className="dock__row">
        <time className="dock__time">{hasTrack ? formatTime(position) : "--:--"}</time>
        <div className="transport">
          <button
            type="button"
            className="round-button"
            onClick={() => void player.stop()}
            disabled={!available || !hasTrack}
            title="Durdur ve başa dön"
            aria-label="Durdur"
          >
            <StopIcon />
          </button>
          <button
            type="button"
            className="round-button round-button--large"
            onClick={onPrevious}
            disabled={!available || !hasTrack}
            title="Önceki şarkı (şarkının ortasındaysa başa sarar)"
            aria-label="Önceki"
          >
            <PreviousIcon />
          </button>
          <button
            type="button"
            className="play-button"
            onClick={() => void player.toggle()}
            disabled={!available || !hasTrack}
            title="Çal / Duraklat (Boşluk)"
            aria-label={playing ? "Duraklat" : "Çal"}
          >
            {playing ? <PauseIcon /> : <PlayIcon />}
          </button>
          <button
            type="button"
            className="round-button round-button--large"
            onClick={onNext}
            disabled={!available || !canNext}
            title="Sonraki şarkı"
            aria-label="Sonraki"
          >
            <NextIcon />
          </button>
          <button
            type="button"
            className={`round-button round-button--toggle${shuffle ? " is-on" : ""}`}
            onClick={onToggleShuffle}
            disabled={!available}
            aria-pressed={shuffle}
            title={shuffle ? "Karışık çal: açık (S)" : "Karışık çal: kapalı (S)"}
            aria-label="Karışık çal"
          >
            <ShuffleIcon />
          </button>
          <button
            type="button"
            className={`round-button round-button--toggle${feedback.value === 1 ? " is-on" : ""}`}
            onClick={() => feedback.toggle(1)}
            disabled={!available || !hasTrack}
            aria-pressed={feedback.value === 1}
            title={feedback.value === 1 ? "Beğendin (geri almak için bas)" : "Beğen"}
            aria-label="Beğen"
          >
            <ThumbUpIcon />
          </button>
          <button
            type="button"
            className={`round-button round-button--toggle${feedback.value === -1 ? " is-on" : ""}`}
            onClick={() => feedback.toggle(-1)}
            disabled={!available || !hasTrack}
            aria-pressed={feedback.value === -1}
            title={feedback.value === -1 ? "Beğenmedin (geri almak için bas)" : "Beğenme"}
            aria-label="Beğenme"
          >
            <ThumbDownIcon />
          </button>
          <button
            type="button"
            className="round-button"
            onClick={() => void player.openFile()}
            disabled={!available}
            title="Dosya aç (Ctrl+O)"
            aria-label="Dosya aç"
          >
            <EjectIcon />
          </button>
        </div>
        <time className="dock__time dock__time--end">
          {hasTrack ? formatTime(durationSecs ?? 0) : "--:--"}
        </time>
      </div>
    </footer>
  );
}
