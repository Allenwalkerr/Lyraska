import type { MediaInput } from "./backend";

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
