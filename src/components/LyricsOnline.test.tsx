import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { LyricsControls } from "../hooks/useLyrics";
import type { LyricsText, OnlineLyrics } from "../lib/backend";
import { LyricsPanel } from "./LyricsPanel";

const online = vi.hoisted(() => ({
  search: vi.fn<(path: string) => Promise<OnlineLyrics>>(),
}));

vi.mock("../lib/backend", async (original) => ({
  ...(await original<typeof import("../lib/backend")>()),
  searchTrackLyricsOnline: (path: string) => online.search(path),
}));

function controls(initial: LyricsText | null) {
  return {
    lyrics: null,
    visible: true,
    setVisible: () => undefined,
    shiftMs: 0,
    setShift: () => undefined,
    shiftNotice: null,
    loadText: vi.fn(async () => initial),
    saveText: vi.fn(async () => undefined),
    clearText: vi.fn(async () => undefined),
  } satisfies LyricsControls;
}

const box = () => screen.getByRole("textbox", { name: "Sözler" }) as HTMLTextAreaElement;
const searchButton = () => screen.getByRole("button", { name: "Sözü internette ara" });

const FOUND: Extract<OnlineLyrics, { kind: "found" }> = {
  kind: "found",
  artist: "Gülben Ergen",
  title: "Şıkır Şıkır",
  durationSecs: 220,
  text: "[00:12.30] Şıkır şıkır\n[00:15.80] Yanar yüreğim",
  synced: true,
};

describe("Sözler paneli: sözü internette ara", () => {
  beforeEach(() => {
    online.search.mockReset();
  });

  it("bulunan söz taslağa konur, kaydedilmez; Kaydet'le saklanır", async () => {
    online.search.mockResolvedValue(FOUND);
    const lyrics = controls(null);
    render(<LyricsPanel lyrics={lyrics} trackPath="C:/a.flac" trackTitle="A" visible />);
    await waitFor(() => expect(lyrics.loadText).toHaveBeenCalled());
    await act(async () => fireEvent.click(searchButton()));
    expect(online.search).toHaveBeenCalledWith("C:/a.flac");
    expect(box().value).toBe(FOUND.text);
    expect(screen.getByRole("status")).toHaveTextContent(
      "LRCLIB'de bulundu: Gülben Ergen – Şıkır Şıkır (3:40), zamanlı. Doğruysa Kaydet'e basın.",
    );
    expect(lyrics.saveText).not.toHaveBeenCalled();
    await act(async () => fireEvent.click(screen.getByRole("button", { name: "Kaydet" })));
    expect(lyrics.saveText).toHaveBeenCalledWith(FOUND.text);
  });

  it("bulunamayan, sözsüz parça ve bağlantı hatası taslağa dokunmadan yazılır", async () => {
    const lyrics = controls({ source: "file", text: "Kendi sözüm" });
    render(<LyricsPanel lyrics={lyrics} trackPath="C:/b.flac" trackTitle="B" visible />);
    await waitFor(() => expect(box().value).toBe("Kendi sözüm"));

    online.search.mockResolvedValueOnce({ kind: "notFound" });
    await act(async () => fireEvent.click(searchButton()));
    expect(screen.getByRole("status")).toHaveTextContent("Bu şarkının sözü bulunamadı.");

    online.search.mockResolvedValueOnce({ kind: "instrumental", artist: "B", title: "C" });
    await act(async () => fireEvent.click(searchButton()));
    expect(screen.getByRole("status")).toHaveTextContent("Arşivde sözsüz parça olarak geçiyor");

    online.search.mockRejectedValueOnce("İnternete bağlanılamadı: bağlantı kurulamadı");
    await act(async () => fireEvent.click(searchButton()));
    expect(screen.getByRole("status")).toHaveTextContent(
      "İnternete bağlanılamadı: bağlantı kurulamadı",
    );
    expect(box().value).toBe("Kendi sözüm");
    expect(lyrics.saveText).not.toHaveBeenCalled();
  });

  it("taslaktaki değişiklik sorulmadan ezilmez", async () => {
    online.search.mockResolvedValue(FOUND);
    const lyrics = controls(null);
    render(<LyricsPanel lyrics={lyrics} trackPath="C:/c.flac" trackTitle="C" visible />);
    await waitFor(() => expect(lyrics.loadText).toHaveBeenCalled());
    fireEvent.change(box(), { target: { value: "Yazdığım söz" } });
    const confirm = vi.spyOn(window, "confirm").mockReturnValue(false);
    await act(async () => fireEvent.click(searchButton()));
    expect(confirm).toHaveBeenCalled();
    expect(online.search).not.toHaveBeenCalled();
    expect(box().value).toBe("Yazdığım söz");
    confirm.mockReturnValue(true);
    await act(async () => fireEvent.click(searchButton()));
    expect(online.search).toHaveBeenCalledTimes(1);
    expect(box().value).toContain("Şıkır şıkır");
    confirm.mockRestore();
  });

  it("sonuç gelmeden şarkı değişirse yeni şarkının taslağına yazılmaz", async () => {
    let answer: (result: OnlineLyrics) => void = () => undefined;
    online.search.mockImplementation(
      () =>
        new Promise<OnlineLyrics>((resolve) => {
          answer = resolve;
        }),
    );
    const lyrics = controls(null);
    const { rerender } = render(
      <LyricsPanel lyrics={lyrics} trackPath="C:/d.flac" trackTitle="D" visible />,
    );
    await waitFor(() => expect(lyrics.loadText).toHaveBeenCalled());
    fireEvent.click(searchButton());
    rerender(<LyricsPanel lyrics={lyrics} trackPath="C:/e.flac" trackTitle="E" visible />);
    await waitFor(() => expect(lyrics.loadText).toHaveBeenCalledTimes(2));
    await act(async () => answer(FOUND));
    expect(box().value).toBe("");
    expect(screen.queryByText(/LRCLIB'de bulundu/)).toBeNull();
  });

  it("şarkının metni yüklenmeden arama düğmesi kapalı (geç gelen yükleme bulunanı ezemez)", async () => {
    let loaded: (text: LyricsText | null) => void = () => undefined;
    const lyrics = controls(null);
    lyrics.loadText.mockImplementation(
      () =>
        new Promise<LyricsText | null>((resolve) => {
          loaded = resolve;
        }),
    );
    render(<LyricsPanel lyrics={lyrics} trackPath="C:/f.flac" trackTitle="F" visible />);
    await waitFor(() => expect(lyrics.loadText).toHaveBeenCalled());
    expect(searchButton()).toBeDisabled();
    await act(async () => loaded({ source: "file", text: "Kendi" }));
    expect(box().value).toBe("Kendi");
    expect(searchButton()).toBeEnabled();
  });

  it("arama sürerken şarkı değişirse yeni şarkının düzenleyicisi kilitli kalmaz", async () => {
    online.search.mockImplementation(() => new Promise<OnlineLyrics>(() => undefined));
    const lyrics = controls(null);
    const { rerender } = render(
      <LyricsPanel lyrics={lyrics} trackPath="C:/g.flac" trackTitle="G" visible />,
    );
    await waitFor(() => expect(searchButton()).toBeEnabled());
    fireEvent.click(searchButton());
    await waitFor(() => expect(box()).toBeDisabled());
    rerender(<LyricsPanel lyrics={lyrics} trackPath="C:/h.flac" trackTitle="H" visible />);
    await waitFor(() => expect(lyrics.loadText).toHaveBeenCalledTimes(2));
    await waitFor(() => expect(box()).toBeEnabled());
    expect(searchButton()).toBeEnabled();
    expect(screen.queryByText(/LRCLIB'de aranıyor/)).toBeNull();
  });

  it("şarkı yokken düğme kapalı", () => {
    render(<LyricsPanel lyrics={controls(null)} trackPath={null} trackTitle={null} visible />);
    expect(searchButton()).toBeDisabled();
  });
});
