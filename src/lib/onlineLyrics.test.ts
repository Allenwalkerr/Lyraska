import { describe, expect, it } from "vitest";
import { formatMinutes, onlineLyricsNote } from "./onlineLyrics";

describe("Sözü internette arama notu", () => {
  it("süre dakika:saniye yazılır", () => {
    expect(formatMinutes(220)).toBe("3:40");
    expect(formatMinutes(219.6)).toBe("3:40");
    expect(formatMinutes(59.4)).toBe("0:59");
    expect(formatMinutes(3601)).toBe("60:01");
    expect(formatMinutes(Number.NaN)).toBe("0:00");
    expect(formatMinutes(-3)).toBe("0:00");
  });

  it("bulunan, sözsüz ve bulunamayan için ayrı not", () => {
    expect(
      onlineLyricsNote({
        kind: "found",
        artist: "Gülben Ergen",
        title: "Şıkır Şıkır",
        durationSecs: 220,
        text: "Şıkır şıkır",
        synced: true,
      }),
    ).toBe(
      "LRCLIB'de bulundu: Gülben Ergen – Şıkır Şıkır (3:40), zamanlı. Doğruysa Kaydet'e basın.",
    );
    expect(
      onlineLyricsNote({
        kind: "found",
        artist: "A",
        title: "B",
        durationSecs: 61,
        text: "düz söz",
        synced: false,
      }),
    ).toBe(
      "LRCLIB'de bulundu: A – B (1:01), düz (Lyraska şarkıya oturtacak). Doğruysa Kaydet'e basın.",
    );
    expect(onlineLyricsNote({ kind: "instrumental", artist: "A", title: "B" })).toBe(
      "Arşivde sözsüz parça olarak geçiyor (A – B).",
    );
    expect(onlineLyricsNote({ kind: "notFound" })).toBe("Bu şarkının sözü bulunamadı.");
  });
});
