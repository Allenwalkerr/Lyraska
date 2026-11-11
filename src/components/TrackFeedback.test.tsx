import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { PlaybackStatus, TrackInfo } from "../lib/backend";
import type { PlayerControls } from "../hooks/usePlayer";
import { Dock } from "./Dock";
import { LISTENING_CLEARED_EVENT } from "../lib/listeningEvents";

// Sahte çekirdek: şarkı başına kayıtlı geri bildirim ve gelen komutlar.
const backend = vi.hoisted(() => ({
  stored: {} as Record<string, number | null>,
  calls: [] as [string, number][],
  logged: true,
  fails: false,
  hold: false,
  pending: [] as { resolve: () => void; reject: () => void }[],
}));

vi.mock("../lib/backend", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../lib/backend")>();
  return {
    ...actual,
    trackFeedback: async (path: string) => backend.stored[path] ?? null,
    setTrackFeedback: async (path: string, value: number) => {
      if (backend.fails) throw new Error("yazılamadı");
      backend.calls.push([path, value]);
      if (backend.hold) {
        await new Promise<void>((resolve, reject) =>
          backend.pending.push({ resolve, reject: () => reject(new Error("yazılamadı")) }),
        );
      }
      if (!backend.logged) return false;
      backend.stored[path] = value === 0 ? null : value;
      return true;
    },
  };
});

const track = (path: string): TrackInfo => ({
  path,
  fileName: path,
  title: path,
  artist: null,
  album: null,
  albumArtist: null,
  trackNumber: null,
  discNumber: null,
  codec: "flac",
  sampleRate: 44100,
  channels: 2,
  durationSecs: 200,
});

function controls(path: string | null): PlayerControls {
  const status: PlaybackStatus = {
    state: path ? "playing" : "idle",
    track: path ? track(path) : null,
    positionSecs: 0,
    underruns: 0,
    error: null,
    bpm: null,
    output: null,
  };
  return { status, position: 0, available: true } as unknown as PlayerControls;
}

function dock(path: string | null) {
  return (
    <Dock
      player={controls(path)}
      position={0}
      layout={null}
      canNext={false}
      onPrevious={() => {}}
      onNext={() => {}}
      shuffle={false}
      onToggleShuffle={() => {}}
    />
  );
}

const like = () => screen.getByRole("button", { name: "Beğen" });
const dislike = () => screen.getByRole("button", { name: "Beğenme" });

describe("Beğen / beğenme düğmeleri", () => {
  beforeEach(() => {
    backend.stored = {};
    backend.calls = [];
    backend.logged = true;
    backend.fails = false;
    backend.hold = false;
    backend.pending = [];
  });
  afterEach(cleanup);

  it("başta ikisi de basılı değildir", async () => {
    render(dock("a.flac"));
    await waitFor(() => expect(like()).toHaveAttribute("aria-pressed", "false"));
    expect(dislike()).toHaveAttribute("aria-pressed", "false");
  });

  it("beğenince çekirdeğe 1 yazar ve düğme basılı görünür", async () => {
    render(dock("a.flac"));
    fireEvent.click(like());
    expect(like()).toHaveAttribute("aria-pressed", "true");
    expect(dislike()).toHaveAttribute("aria-pressed", "false");
    await waitFor(() => expect(backend.calls).toEqual([["a.flac", 1]]));
  });

  it("tekrar basınca geri alır (0 yazar)", async () => {
    render(dock("a.flac"));
    fireEvent.click(dislike());
    await waitFor(() => expect(dislike()).toHaveAttribute("aria-pressed", "true"));
    fireEvent.click(dislike());
    expect(dislike()).toHaveAttribute("aria-pressed", "false");
    await waitFor(() =>
      expect(backend.calls).toEqual([
        ["a.flac", -1],
        ["a.flac", 0],
      ]),
    );
  });

  it("beğenmeden beğenmemeye geçince yalnızca seçili olan basılı kalır", async () => {
    render(dock("a.flac"));
    fireEvent.click(like());
    fireEvent.click(dislike());
    expect(like()).toHaveAttribute("aria-pressed", "false");
    expect(dislike()).toHaveAttribute("aria-pressed", "true");
    await waitFor(() => expect(backend.calls.at(-1)).toEqual(["a.flac", -1]));
  });

  it("şarkının kayıtlı tercihini açılışta gösterir ve başka şarkıya taşımaz", async () => {
    backend.stored["a.flac"] = 1;
    const { rerender } = render(dock("a.flac"));
    await waitFor(() => expect(like()).toHaveAttribute("aria-pressed", "true"));
    rerender(dock("b.flac"));
    await waitFor(() => expect(like()).toHaveAttribute("aria-pressed", "false"));
  });

  it("şarkı yokken düğmeler kapalıdır", () => {
    render(dock(null));
    expect(like()).toBeDisabled();
    expect(dislike()).toBeDisabled();
  });

  it("yazılamazsa eski hâline döner", async () => {
    backend.fails = true;
    render(dock("a.flac"));
    fireEvent.click(like());
    await waitFor(() => expect(like()).toHaveAttribute("aria-pressed", "false"));
  });

  it("günlükte dinlemesi olmayan şarkıda yazılmadıysa eski hâline döner", async () => {
    backend.logged = false;
    render(dock("a.flac"));
    fireEvent.click(like());
    await waitFor(() => expect(backend.calls).toHaveLength(1));
    await waitFor(() => expect(like()).toHaveAttribute("aria-pressed", "false"));
  });

  it("dinleme geçmişi silinince çalan şarkının bayat beğenisi kalkar", async () => {
    backend.stored["a.flac"] = 1;
    render(dock("a.flac"));
    await waitFor(() => expect(like()).toHaveAttribute("aria-pressed", "true"));
    act(() => {
      window.dispatchEvent(new Event(LISTENING_CLEARED_EVENT));
    });
    expect(like()).toHaveAttribute("aria-pressed", "false");
  });

  it("şarkı kalmayıp aynı şarkı yeniden gelince durumu yeniden okur", async () => {
    backend.stored["a.flac"] = 1;
    const { rerender } = render(dock("a.flac"));
    await waitFor(() => expect(like()).toHaveAttribute("aria-pressed", "true"));
    rerender(dock(null));
    backend.stored["a.flac"] = null;
    rerender(dock("a.flac"));
    await waitFor(() => expect(like()).toHaveAttribute("aria-pressed", "false"));
  });

  it("art arda hızlı basışlar sırayla gider, son istenen kazanır", async () => {
    backend.hold = true;
    render(dock("a.flac"));
    fireEvent.click(like());
    fireEvent.click(like());
    // İkinci basış (geri alma) ekranda hemen görünür; komutlar sırayla gider.
    expect(like()).toHaveAttribute("aria-pressed", "false");
    await waitFor(() => expect(backend.calls).toEqual([["a.flac", 1]]));
    await act(async () => backend.pending[0]?.resolve());
    await waitFor(() =>
      expect(backend.calls).toEqual([
        ["a.flac", 1],
        ["a.flac", 0],
      ]),
    );
    await act(async () => backend.pending[1]?.resolve());
    expect(like()).toHaveAttribute("aria-pressed", "false");
  });

  it("hızlı basışlarda hata olursa çekirdeğin son onayladığı duruma döner", async () => {
    backend.stored["a.flac"] = 1;
    backend.hold = true;
    render(dock("a.flac"));
    await waitFor(() => expect(like()).toHaveAttribute("aria-pressed", "true"));
    fireEvent.click(dislike());
    fireEvent.click(dislike());
    await waitFor(() => expect(backend.pending).toHaveLength(1));
    await act(async () => backend.pending[0]?.reject());
    await waitFor(() => expect(backend.pending).toHaveLength(2));
    // Ortadaki hata ekranı geri sarmaz (son basış hâlâ sürüyor).
    expect(dislike()).toHaveAttribute("aria-pressed", "false");
    await act(async () => backend.pending[1]?.reject());
    await waitFor(() => expect(like()).toHaveAttribute("aria-pressed", "true"));
    expect(dislike()).toHaveAttribute("aria-pressed", "false");
  });
});
