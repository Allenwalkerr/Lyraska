import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ListenSource, OpenIntent, PlaybackStatus, TrackInfo } from "../lib/backend";
import { usePlayback } from "./usePlayback";

// Dinleme günlüğü için çekirdeğe giden bağlam: kullanıcı ne yaptı, sıra ne tür.
const backend = vi.hoisted(() => ({
  current: null as string | null,
  ended: false,
  session: 0,
  calls: [] as { path: string; intent?: string; source?: string }[],
}));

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

const status = (): PlaybackStatus => ({
  state: backend.current ? (backend.ended ? "ended" : "playing") : "idle",
  track: backend.current ? track(backend.current) : null,
  positionSecs: 0,
  underruns: 0,
  error: null,
  bpm: null,
  output: null,
  gaplessCount: 0,
  sessionSeq: backend.session,
});

vi.mock("../lib/backend", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../lib/backend")>();
  return {
    ...actual,
    isDesktop: () => true,
    openTrack: async (path: string, intent?: OpenIntent, source?: ListenSource) => {
      backend.calls.push({ path, intent, source });
      backend.current = path;
      backend.ended = false;
      backend.session += 1;
      return track(path);
    },
    getPlaybackStatus: async () => status(),
    onPlaybackAdvanced: async () => () => {},
    onPlaybackAdvanceFailed: async () => () => {},
    setNextTrack: async () => {},
  };
});

const settle = () =>
  act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 20));
  });

beforeEach(() => {
  backend.current = null;
  backend.ended = false;
  backend.session = 0;
  backend.calls = [];
});

afterEach(cleanup);

describe("dinleme günlüğü için açılış bağlamı", () => {
  it("seçme, Sonraki, Önceki ve şarkı sonu çekirdeğe ayrı niyetlerle gider", async () => {
    const { result } = renderHook(() => usePlayback(["flac"]));
    act(() => result.current.playList(["A", "B", "C"], "B", "ordered"));
    await settle();
    expect(backend.calls.at(-1)).toEqual({ path: "B", intent: "pick", source: "ordered" });

    act(() => result.current.next());
    await settle();
    expect(backend.calls.at(-1)).toEqual({ path: "C", intent: "next", source: "ordered" });

    act(() => result.current.previous());
    await settle();
    expect(backend.calls.at(-1)).toEqual({ path: "B", intent: "previous", source: "ordered" });

    // Şarkı bitti ve çekirdek sıradakini kendisi açmadı: arayüz sırayı ilerletir.
    backend.ended = true;
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 400));
    });
    expect(backend.calls.at(-1)).toEqual({ path: "C", intent: "auto", source: "ordered" });
  });

  it("karışık sıra ve tek şarkı sıra türünü yansıtır", async () => {
    const { result } = renderHook(() => usePlayback(["flac"]));
    act(() => result.current.playList(["A", "B", "C"], "B", "shuffled"));
    await settle();
    expect(backend.calls.at(-1)).toMatchObject({ path: "B", intent: "pick", source: "shuffled" });

    act(() => result.current.playList(["Z"], "Z", "ordered"));
    await settle();
    expect(backend.calls.at(-1)).toEqual({ path: "Z", intent: "pick", source: "single" });
  });
});
