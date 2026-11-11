import type { MediaButton } from "./backend";

/** Medya düğmesinin programda yaptığı iş; `null`: yapılacak bir şey yok. */
export type MediaAction = "toggle" | "next" | "previous" | "stop";

/**
 * Medya düğmesi → iş. Çal ve Duraklat ayrı düğmelerdir: zaten çalıyorsa Çal, duruyorsa Duraklat
 * bir şey yapmaz (Windows durumu geç gösterse de çift basış şarkıyı durdurmasın). Çal/duraklat tuşu
 * (`toggle`) duruma göre çevirir.
 */
export function mediaAction(button: MediaButton, playing: boolean): MediaAction | null {
  switch (button) {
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
  }
}
