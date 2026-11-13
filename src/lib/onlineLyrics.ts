import type { OnlineLyrics } from "./backend";

/** Süreyi "3:40" biçiminde yazar (dakika başında sıfır yok). */
export function formatMinutes(seconds: number): string {
  const total = Number.isFinite(seconds) && seconds > 0 ? Math.round(seconds) : 0;
  return `${Math.floor(total / 60)}:${String(total % 60).padStart(2, "0")}`;
}

/** "Sözü internette ara"nın (LRCLIB) sonucunu kullanıcıya anlatan not (Sözler paneli). */
export function onlineLyricsNote(result: OnlineLyrics): string {
  switch (result.kind) {
    case "found":
      return (
        `LRCLIB'de bulundu: ${result.artist} – ${result.title} ` +
        `(${formatMinutes(result.durationSecs)}), ` +
        `${result.synced ? "zamanlı" : "düz (Lyraska şarkıya oturtacak)"}. Doğruysa Kaydet'e basın.`
      );
    case "instrumental":
      return `Arşivde sözsüz parça olarak geçiyor (${result.artist} – ${result.title}).`;
    case "notFound":
      return "Bu şarkının sözü bulunamadı.";
  }
}
