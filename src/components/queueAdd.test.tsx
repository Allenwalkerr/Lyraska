import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { LibraryTrack } from "../lib/backend";
import { QueueAddMenu } from "./QueueAdd";
import { queueNoticeText } from "./LibraryPanel";
import { QueueContext } from "./queueContext";
import { TrackTable } from "./TrackTable";

const song = (path: string, title: string): LibraryTrack => ({
  id: path.length,
  path,
  title,
  artist: "Sanatçı",
  album: "Albüm",
  albumArtist: null,
  trackNumber: null,
  durationSecs: 180,
  codec: "flac",
  bpm: null,
  analyzed: false,
  key: null,
});
const A = song("C:\\a.flac", "Ay");
const B = song("C:\\b.flac", "Bulut");

describe("QueueAddMenu (sayfadaki 'Sıraya ekle')", () => {
  it("menüde iki eylem var; her biri bütün şarkıları ilgili yerle ekler", () => {
    const add = vi.fn();
    render(
      <QueueContext.Provider value={{ add }}>
        <QueueAddMenu paths={[A.path, B.path]} label="Albümü sıraya ekle" />
      </QueueContext.Provider>,
    );
    expect(screen.getByText("+ Sıraya ekle")).toHaveAttribute("aria-label", "Albümü sıraya ekle");
    fireEvent.click(screen.getByRole("button", { name: "Sıradakine ekle" }));
    expect(add).toHaveBeenLastCalledWith([A.path, B.path], "next");
    fireEvent.click(screen.getByRole("button", { name: "Sıranın sonuna ekle" }));
    expect(add).toHaveBeenLastCalledWith([A.path, B.path], "last");
  });

  it("şarkı yoksa düğme kapalıdır; panel işlem vermediyse hiç görünmez", () => {
    const { container, rerender } = render(
      <QueueContext.Provider value={{ add: vi.fn() }}>
        <QueueAddMenu paths={[]} label="Albümü sıraya ekle" />
      </QueueContext.Provider>,
    );
    expect(screen.getByText("+ Sıraya ekle")).toHaveAttribute("aria-disabled", "true");
    rerender(<QueueAddMenu paths={[A.path]} label="Albümü sıraya ekle" />);
    expect(container).toBeEmptyDOMElement();
  });
});

describe("TrackTable satırında sıraya ekleme", () => {
  const renderTable = (add = vi.fn()) => {
    render(
      <QueueContext.Provider value={{ add }}>
        <TrackTable
          rows={[A, B]}
          currentPath={null}
          playing={false}
          camelot={false}
          label="Şarkılar"
          onPlay={vi.fn()}
        />
      </QueueContext.Provider>,
    );
    return add;
  };

  it("her satırda iki düğme var, tıklama satırı çaldırmaz", () => {
    const add = renderTable();
    fireEvent.click(screen.getByRole("button", { name: "Sıradakine ekle: Bulut" }));
    expect(add).toHaveBeenLastCalledWith([B.path], "next");
    fireEvent.click(screen.getByRole("button", { name: "Sıranın sonuna ekle: Ay" }));
    expect(add).toHaveBeenLastCalledWith([A.path], "last");
  });

  it("Q seçili şarkıyı sıradakine, Shift+Q sona ekler; seçim yokken bir şey yapmaz", () => {
    const add = renderTable();
    const list = screen.getByRole("grid").querySelector(".album-page__list")!;
    fireEvent.keyDown(list, { key: "q" });
    expect(add).not.toHaveBeenCalled();
    fireEvent.keyDown(list, { key: "ArrowDown" });
    fireEvent.keyDown(list, { key: "q" });
    expect(add).toHaveBeenLastCalledWith([A.path], "next");
    fireEvent.keyDown(list, { key: "Q", shiftKey: true });
    expect(add).toHaveBeenLastCalledWith([A.path], "last");
    fireEvent.keyDown(list, { key: "q", ctrlKey: true });
    expect(add).toHaveBeenCalledTimes(2);
  });

  it("tuş basılı tutulunca (repeat) tekrar eklemez; düğme adlarında kısayol yazar", () => {
    const add = renderTable();
    const list = screen.getByRole("grid").querySelector(".album-page__list")!;
    fireEvent.keyDown(list, { key: "ArrowDown" });
    fireEvent.keyDown(list, { key: "q" });
    fireEvent.keyDown(list, { key: "q", repeat: true });
    expect(add).toHaveBeenCalledTimes(1);
    expect(screen.getByRole("button", { name: "Sıradakine ekle: Ay" })).toHaveAttribute(
      "title",
      "Sıradakine ekle (Q)",
    );
    expect(screen.getByRole("button", { name: "Sıranın sonuna ekle: Ay" })).toHaveAttribute(
      "title",
      "Sıranın sonuna ekle (Shift+Q)",
    );
  });

  it("bağlam yoksa düğmeler çizilmez", () => {
    render(
      <TrackTable
        rows={[A]}
        currentPath={null}
        playing={false}
        camelot={false}
        label="Şarkılar"
        onPlay={vi.fn()}
      />,
    );
    expect(screen.queryByRole("button", { name: /Sıra/ })).not.toBeInTheDocument();
    act(() => undefined);
  });
});

describe("queueNoticeText", () => {
  const byPath = new Map([[A.path, A]]);
  it("tek şarkıda adı, çok şarkıda sayısı yazılır", () => {
    expect(queueNoticeText([A.path], byPath, "next", "queued")).toBe("Sıradakine eklendi: Ay");
    expect(queueNoticeText([A.path], byPath, "last", "queued")).toBe("Sıranın sonuna eklendi: Ay");
    expect(queueNoticeText([A.path, B.path], byPath, "next", "queued")).toBe(
      "Sıradakine eklendi: 2 şarkı.",
    );
  });
  it("sıra yoksa çalmaya başlandığı söylenir", () => {
    expect(queueNoticeText([A.path], byPath, "next", "started")).toBe("Sıra boştu: Ay çalınıyor.");
  });
});
