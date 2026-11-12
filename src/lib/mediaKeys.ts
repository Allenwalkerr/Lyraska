import type { MediaButton, MediaInput } from "./backend";

/** Hızlı ileri/geri düğmesinin sardığı süre (saniye); ok tuşlarıyla aynı. */
export const MEDIA_SEEK_STEP_SECONDS = 5;

/** Medya olayının programda yaptığı iş; `null`: yapılacak bir şey yok. */
export type MediaAction =
  "toggle" | "next" | "previous" | "stop" | { seekBy: number } | { seekTo: number };

/**
 * Medya olayı → iş. Çal ve Duraklat ayrı düğmelerdir: zaten çalıyorsa Çal, duruyorsa Duraklat
 * bir şey yapmaz (Windows durumu geç gösterse de çift basış şarkıyı durdurmasın). Çal/duraklat tuşu
 * (`toggle`) duruma göre çevirir. Hızlı ileri/geri sabit adımla sarar; panelin ilerleme çubuğu
 * istenen konuma sarar.
 */
export function mediaAction(input: MediaInput, playing: boolean): MediaAction | null {
  if (typeof input === "object") return { seekTo: input.seekTo };
  switch (input) {
    case "toggle":
      return "toggle";
    case "play":
      return playing ? null : "toggle";
    case "pause":
      return playing ? "toggle" : null;
    case "next":
      return "next";
    case "previous":
      return "previous";
    case "stop":
      return "stop";
    case "seekForward":
      return { seekBy: MEDIA_SEEK_STEP_SECONDS };
    case "seekBackward":
      return { seekBy: -MEDIA_SEEK_STEP_SECONDS };
  }
}

/** Olay yükünü çözer ("seek:83.5" -> konum isteği); tanınmayan yük `null`. */
export function parseMediaPayload(payload: string): MediaInput | null {
  if (payload.startsWith("seek:")) {
    const secs = Number(payload.slice(5));
    return Number.isFinite(secs) && secs >= 0 ? { seekTo: secs } : null;
  }
  const buttons: string[] = [
    "play",
    "pause",
    "toggle",
    "next",
    "previous",
    "stop",
    "seekForward",
    "seekBackward",
  ];
  return buttons.includes(payload) ? (payload as MediaButton) : null;
}
