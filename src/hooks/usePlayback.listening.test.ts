import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ListenSource, OpenIntent, PlaybackStatus, TrackInfo } from "../lib/backend";
import { usePlayback } from "./usePlayback";

// Dinleme günlüğü için çekirdeğe giden bağlam: kullanıcı ne yaptı, sıra ne tür.
const backend = vi.hoisted(() => ({
  current: null as string | null,
  ended: false,
  taken: null as string | null,
  session: 0,
  calls: [] as { path: string; intent?: string; source?: string; autoDj?: boolean }[],
  next: [] as { path: string | null; autoDj: boolean }[],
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
  takenNext: backend.taken ?? undefined,
});

vi.mock("../lib/backend", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../lib/backend")>();
  return {
    ...actual,
    isDesktop: () => true,
    openTrack: async (
      path: string,
      intent?: OpenIntent,
      source?: ListenSource,
      autoDj?: boolean,
    ) => {
      backend.calls.push({ path, intent, source, autoDj });
      backend.current = path;
      backend.ended = false;
      backend.session += 1;
      return track(path);
    },
    getPlaybackStatus: async () => status(),
    onPlaybackAdvanced: async () => () => {},
    onPlaybackAdvanceFailed: async () => () => {},
    setNextTrack: async (path: string | null, autoDj = false) => {
      backend.next.push({ path, autoDj });
    },
  };
});

const settle = () =>
  act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 20));
  });

beforeEach(() => {
  backend.current = null;
  backend.ended = false;
  backend.taken = null;
  backend.session = 0;
  backend.calls = [];
  backend.next = [];
});

afterEach(cleanup);

describe("dinleme günlüğü için açılış bağlamı", () => {
  it("seçme, Sonraki, Önceki ve şarkı sonu çekirdeğe ayrı niyetlerle gider", async () => {
    const { result } = renderHook(() => usePlayback(["flac"]));
    act(() => result.current.playList(["A", "B", "C"], "B", "ordered"));
    await settle();
    expect(backend.calls.at(-1)).toEqual({
      path: "B",
      intent: "pick",
      source: "ordered",
      autoDj: false,
    });

    act(() => result.current.next());
    await settle();
    expect(backend.calls.at(-1)).toEqual({
      path: "C",
      intent: "next",
      source: "ordered",
      autoDj: false,
    });

    act(() => result.current.previous());
    await settle();
    expect(backend.calls.at(-1)).toEqual({
      path: "B",
      intent: "previous",
      source: "ordered",
      autoDj: false,
    });

    // Şarkı bitti ve çekirdek sıradakini kendisi açmadı: arayüz sırayı ilerletir.
    backend.ended = true;
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 400));
    });
    expect(backend.calls.at(-1)).toEqual({
      path: "C",
      intent: "auto",
      source: "ordered",
      autoDj: false,
    });
  });

  it("karışık sıra ve tek şarkı sıra türünü yansıtır", async () => {
    const { result } = renderHook(() => usePlayback(["flac"]));
    act(() => result.current.playList(["A", "B", "C"], "B", "shuffled"));
    await settle();
    expect(backend.calls.at(-1)).toMatchObject({ path: "B", intent: "pick", source: "shuffled" });

    act(() => result.current.playList(["Z"], "Z", "ordered"));
    await settle();
    expect(backend.calls.at(-1)).toEqual({
      path: "Z",
      intent: "pick",
      source: "single",
      autoDj: false,
    });
  });
});

// Sapma 9: Otomatik DJ setinin şarkıları çekirdeğe DJ işaretiyle gider; kullanıcının sete eklediği
// şarkı işaretsizdir.
describe("Otomatik DJ işareti", () => {
  it("setin şarkıları işaretli, araya eklenen işaretsiz açılır ve sıradaki olarak bildirilir", async () => {
    const { result } = renderHook(() => usePlayback(["flac"]));
    act(() => result.current.playList(["Z"], "Z", "ordered"));
    await settle();
    expect(backend.calls.at(-1)).toMatchObject({ path: "Z", intent: "pick", autoDj: false });

    // Setin ilk şarkısını DJ seçti: sıra ilerlemiş gibi ("auto") ve işaretli açılır.
    act(() => result.current.playSet(["A", "B", "C"]));
    await settle();
    expect(backend.calls.at(-1)).toEqual({
      path: "A",
      intent: "auto",
      source: "ordered",
      autoDj: true,
    });
    expect(backend.next.at(-1)).toEqual({ path: "B", autoDj: true });

    // Kullanıcı setin arasına kendi şarkısını ekledi.
    act(() => {
      result.current.enqueue(["U"], "next");
    });
    await settle();
    expect(backend.next.at(-1)).toEqual({ path: "U", autoDj: false });

    act(() => result.current.next());
    await settle();
    expect(backend.calls.at(-1)).toMatchObject({ path: "U", intent: "next", autoDj: false });
    expect(backend.next.at(-1)).toEqual({ path: "B", autoDj: true });

    act(() => result.current.next());
    await settle();
    expect(backend.calls.at(-1)).toMatchObject({ path: "B", intent: "next", autoDj: true });

    act(() => result.current.previous());
    await settle();
    expect(backend.calls.at(-1)).toMatchObject({ path: "U", intent: "previous", autoDj: false });

    act(() => result.current.next());
    await settle();
    // Şarkı bitti, arayüz sırayı ilerletir: setin son şarkısı işaretli.
    backend.ended = true;
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 400));
    });
    expect(backend.calls.at(-1)).toMatchObject({ path: "C", intent: "auto", autoDj: true });
  });

  it("çalan şarkıdan başlayan sette çalan şarkı kullanıcınındır, sonrakiler DJ'in", async () => {
    const { result } = renderHook(() => usePlayback(["flac"]));
    act(() => result.current.playList(["Z"], "Z", "ordered"));
    await settle();
    const opened = backend.calls.length;
    act(() => result.current.playSet(["Z", "B", "C"]));
    await settle();
    expect(backend.calls).toHaveLength(opened);
    expect(backend.next.at(-1)).toEqual({ path: "B", autoDj: true });
  });

  it("çekirdeğin çoktan aldığı (kullanıcının) şarkı sette işaretsiz kalır", async () => {
    const { result } = renderHook(() => usePlayback(["flac"]));
    act(() => result.current.playList(["Z", "Q"], "Z", "ordered"));
    await settle();
    backend.taken = "Q";
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 300));
    });
    act(() => result.current.playSet(["Z", "B", "C"]));
    await settle();
    expect(result.current.queue.paths).toEqual(["Z", "Q", "B", "C"]);
    expect(backend.next.at(-1)).toEqual({ path: "Q", autoDj: false });
  });

  it("DJ seti olmayan sıra hiçbir şarkıyı işaretlemez", async () => {
    const { result } = renderHook(() => usePlayback(["flac"]));
    act(() => result.current.playList(["A", "B"], "A", "ordered"));
    await settle();
    expect(backend.next.at(-1)).toEqual({ path: "B", autoDj: false });
    act(() => result.current.next());
    await settle();
    expect(backend.calls.at(-1)).toMatchObject({ path: "B", autoDj: false });
  });
});
