import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { PlaybackStatus, SavedSession, TrackInfo } from "../lib/backend";
import { useLaunchFiles } from "./useLaunchFiles";
import { usePlayback } from "./usePlayback";

// Kaldığı yerden sürdürme ve medya tuşları: çekirdek sahte, arayüz gerçek.
const backend = vi.hoisted(() => ({
  /** Çekirdeğin kayıtlı oturumu (`session_load`'ın döndürdüğü). */
  restored: null as { session: SavedSession | null; removed: number } | null,
  /** `session_restore_track` çağrıları. */
  restores: [] as { path: string; startSecs: number }[],
  restoreResult: true,
  restoreFails: false,
  saves: [] as SavedSession[],
  positionSaves: [] as { path: string; secs: number }[],
  seeks: [] as number[],
  current: null as string | null,
  state: "idle" as "idle" | "playing" | "paused",
  position: 0,
  toggles: 0,
  stops: 0,
  opens: [] as string[],
  /** Çekirdeğin "Birlikte aç" gelen kutusu (`launch_files_take` her çağrıda boşaltır). */
  launch: [] as string[][],
  /** `launch_files_take` reddedilir (çekirdeğe ulaşılamadı). */
  launchFails: false,
  /** Verilirse `launch_files_take` yanıtı bu söz bitince gelir (gelen kutusu geç okunur). */
  launchGate: null as Promise<void> | null,
  /** `session_load` çağrı sayısı. */
  loads: 0,
  /** `useLaunchFiles`'ın kaydettiği `dosya-geldi` dinleyicisi (yoksa olay kaybolur, kutuda bekler). */
  launchListener: null as (() => void) | null,
  button: null as ((button: string | { seekTo: number }) => void) | null,
  /** Verilirse `session_load` yanıtı bu söz bitince gelir (açılışın yavaş okunması). */
  loadGate: null as Promise<void> | null,
  /** Verilirse `session_restore_track` yanıtı bu söz bitince gelir (şarkı çekirdekte hemen kurulur). */
  restoreGate: null as Promise<void> | null,
  /** Açılamayan şarkılar (`open_track` hata verir, çalan şarkı kalmaz). */
  broken: [] as string[],
}));

/** Dışarıdan bitirilen söz. */
const gate = () => {
  let open = () => {};
  const promise = new Promise<void>((resolve) => {
    open = resolve;
  });
  return { promise, open };
};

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
  state: backend.state,
  track: backend.current ? track(backend.current) : null,
  positionSecs: backend.position,
  underruns: 0,
  error: null,
  bpm: null,
  output: null,
  gaplessCount: 0,
  sessionSeq: backend.current ? 1 : 0,
});

vi.mock("../lib/backend", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../lib/backend")>();
  return {
    ...actual,
    isDesktop: () => true,
    launchFilesTake: async () => {
      if (backend.launchFails) throw new Error("çekirdeğe ulaşılamadı");
      if (backend.launchGate) await backend.launchGate;
      return backend.launch.shift() ?? [];
    },
    onLaunchFiles: async (handler: () => void) => {
      backend.launchListener = handler;
      return () => {
        backend.launchListener = null;
      };
    },
    logFrontendError: async () => {},
    sessionLoad: async () => {
      if (backend.loadGate) await backend.loadGate;
      backend.loads += 1;
      return backend.restored;
    },
    sessionRestoreTrack: async (path: string, startSecs: number) => {
      backend.restores.push({ path, startSecs });
      if (backend.restoreFails) throw new Error("açılamadı");
      if (!backend.restoreResult) return false;
      backend.current = path;
      backend.state = "paused";
      backend.position = startSecs;
      if (backend.restoreGate) await backend.restoreGate;
      return true;
    },
    sessionSavePosition: async (path: string, secs: number) => {
      backend.positionSaves.push({ path, secs });
    },
    seekPlayback: async (secs: number) => {
      backend.seeks.push(secs);
      backend.position = secs;
      return status();
    },
    sessionSave: async (session: SavedSession) => {
      backend.saves.push(session);
    },
    openTrack: async (path: string) => {
      backend.opens.push(path);
      if (backend.broken.includes(path)) {
        backend.current = null;
        backend.state = "idle";
        throw new Error("açılamadı");
      }
      backend.current = path;
      backend.state = "playing";
      backend.position = 0;
      return track(path);
    },
    togglePlayback: async () => {
      backend.toggles += 1;
      backend.state = backend.state === "playing" ? "paused" : "playing";
      return status();
    },
    stopPlayback: async () => {
      backend.stops += 1;
      backend.state = "paused";
      backend.position = 0;
      return status();
    },
    getPlaybackStatus: async () => status(),
    onPlaybackAdvanced: async () => () => {},
    onPlaybackAdvanceFailed: async () => () => {},
    onMediaButton: async (handler: (button: string | { seekTo: number }) => void) => {
      backend.button = handler;
      return () => {
        backend.button = null;
      };
    },
    setNextTrack: async () => {},
  };
});

const saved = (over: Partial<SavedSession> = {}): SavedSession => ({
  paths: ["A", "B", "C"],
  index: 1,
  original: null,
  positions: null,
  positionSecs: 83.5,
  ...over,
});

const settle = () =>
  act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });

beforeEach(() => {
  backend.restored = null;
  backend.restores = [];
  backend.restoreResult = true;
  backend.restoreFails = false;
  backend.saves = [];
  backend.positionSaves = [];
  backend.seeks = [];
  backend.current = null;
  backend.state = "idle";
  backend.position = 0;
  backend.toggles = 0;
  backend.stops = 0;
  backend.opens = [];
  backend.launch = [];
  backend.launchFails = false;
  backend.launchGate = null;
  backend.loads = 0;
  backend.launchListener = null;
  backend.button = null;
  backend.loadGate = null;
  backend.restoreGate = null;
  backend.broken = [];
});

afterEach(cleanup);

describe("kaldığı yerden sürdürme", () => {
  it("kayıtlı sıra geri gelir, şarkı duraklatılmış olarak kaldığı konumda yüklenir", async () => {
    backend.restored = { session: saved(), removed: 0 };
    const { result } = renderHook(() => usePlayback(["flac"]));
    await settle();
    expect(backend.restores).toEqual([{ path: "B", startSecs: 83.5 }]);
    expect(result.current.player.status.state).toBe("paused");
    expect(result.current.player.status.track?.path).toBe("B");
    expect(result.current.queueLabel).toBe("2 / 3");
    expect(result.current.upcoming).toBe("C");
    expect(result.current.canNext).toBe(true);
    // Kendiliğinden çalmaz: hiçbir şarkı "açılmadı", çal komutu gitmedi.
    expect(backend.opens).toEqual([]);
    expect(backend.toggles).toBe(0);
    expect(result.current.notice).toBeNull();
  });

  it("karışık sıra asıl sırasıyla geri gelir", async () => {
    backend.restored = {
      session: saved({
        paths: ["C", "A", "B"],
        index: 0,
        original: ["A", "B", "C"],
        positions: [2, 0, 1],
      }),
      removed: 0,
    };
    const { result } = renderHook(() => usePlayback(["flac"]));
    await settle();
    expect(result.current.queue.original).toEqual(["A", "B", "C"]);
    expect(result.current.queue.paths).toEqual(["C", "A", "B"]);
  });

  it("sıradan çıkarılan şarkılar tek satırla bildirilir", async () => {
    backend.restored = { session: saved(), removed: 2 };
    const { result } = renderHook(() => usePlayback(["flac"]));
    await settle();
    expect(result.current.notice).toContain("2 şarkının dosyası bulunamadı");
    // Yeni bir şarkı seçilince bilgi kalkar.
    act(() => result.current.playList(["X", "Y"], "X"));
    await settle();
    expect(result.current.notice).toBeNull();
  });

  it("kayıt yoksa hiçbir şey yüklenmez", async () => {
    const { result } = renderHook(() => usePlayback(["flac"]));
    await settle();
    expect(backend.restores).toEqual([]);
    expect(result.current.player.status.track).toBeNull();
    expect(result.current.queueLabel).toBeNull();
  });

  it("çekirdek başka şarkı açıldığı için yüklemezse sıra da geri gelmez", async () => {
    backend.restored = { session: saved(), removed: 0 };
    backend.restoreResult = false;
    const { result } = renderHook(() => usePlayback(["flac"]));
    await settle();
    expect(result.current.queueLabel).toBeNull();
  });

  it("yükleme hata verirse program açılır, tek satır bilgi çıkar", async () => {
    backend.restored = { session: saved(), removed: 0 };
    backend.restoreFails = true;
    const { result } = renderHook(() => usePlayback(["flac"]));
    await settle();
    expect(result.current.player.status.track).toBeNull();
    expect(result.current.notice).toContain("açılamadı");
  });

  it("sürdürme bitmeden oturum kaydı yazılmaz; sonra şarkı değişince yazılır", async () => {
    backend.restored = { session: saved(), removed: 0 };
    const { result } = renderHook(() => usePlayback(["flac"]));
    await settle();
    // Geri yüklenen durumun kendisi yazılabilir ama boş sıra hiç yazılmaz.
    expect(backend.saves.every((s) => s.paths.length > 0)).toBe(true);
    backend.saves = [];
    act(() => result.current.playList(["X", "Y"], "X"));
    await settle();
    await settle();
    const last = backend.saves.at(-1);
    expect(last?.paths).toEqual(["X", "Y"]);
    expect(last?.index).toBe(0);
  });

  it("kayıt okunurken kullanıcı şarkı seçerse o arada hiçbir şey yazılmaz, seçimi sonra yazılır", async () => {
    backend.restored = { session: saved(), removed: 0 };
    const load = gate();
    backend.loadGate = load.promise;
    const { result } = renderHook(() => usePlayback(["flac"]));
    await settle();
    act(() => result.current.playList(["X", "Y"], "X"));
    await settle();
    await settle();
    // Sürdürme bitmeden kayıt yazılmaz (eski kayıt, sürdürme kararı verilmeden ezilmesin).
    expect(backend.saves).toEqual([]);
    expect(backend.positionSaves).toEqual([]);
    await act(async () => load.open());
    await settle();
    await settle();
    // Kullanıcı seçti: kayıtlı şarkı yüklenmez, kayıtlı sıra uygulanmaz; seçimi yazılır.
    expect(backend.restores).toEqual([]);
    expect(result.current.queue.paths).toEqual(["X", "Y"]);
    expect(backend.saves.at(-1)?.paths).toEqual(["X", "Y"]);
  });

  it("sürdürme yanıtı gelmeden kullanıcı şarkı seçerse kayıtlı sıra onun sırasını ezmez", async () => {
    backend.restored = { session: saved(), removed: 0 };
    const restore = gate();
    backend.restoreGate = restore.promise;
    const { result } = renderHook(() => usePlayback(["flac"]));
    await settle();
    expect(backend.restores).toHaveLength(1);
    act(() => result.current.playList(["X", "Y"], "X"));
    await settle();
    await act(async () => restore.open());
    await settle();
    await settle();
    expect(result.current.queue.paths).toEqual(["X", "Y"]);
    expect(result.current.player.status.track?.path).toBe("X");
    expect(backend.saves.at(-1)?.paths).toEqual(["X", "Y"]);
  });

  it("sürdürme yanıtı gelmeden çalan şarkıdan başlayan DJ seti uygulanırsa kayıtlı sıra onu ezmez", async () => {
    backend.restored = { session: saved(), removed: 0 };
    const restore = gate();
    backend.restoreGate = restore.promise;
    const { result } = renderHook(() => usePlayback(["flac"]));
    await settle();
    // Çekirdek kayıtlı şarkıyı (B) kurdu, yanıt henüz gelmedi; arayüz durumu okuyup B'yi görür.
    await act(async () => {
      await result.current.player.refresh();
    });
    expect(result.current.player.status.track?.path).toBe("B");
    // Otomatik DJ çalan şarkıdan başlayan seti uygular: B yeniden açılmaz, yalnızca sıra kurulur.
    act(() => result.current.playSet(["B", "D", "E"]));
    await act(async () => restore.open());
    await settle();
    await settle();
    expect(backend.opens).toEqual([]);
    expect(result.current.queue.paths).toEqual(["B", "D", "E"]);
    expect(result.current.upcoming).toBe("D");
    expect(backend.saves.at(-1)?.paths).toEqual(["B", "D", "E"]);
    expect(backend.saves.every((s) => s.paths.join() !== "A,B,C")).toBe(true);
  });

  it("duraklatılmış şarkıdan başlayan set çalmayı başlatır (yeniden açmadan)", async () => {
    backend.restored = { session: saved(), removed: 0 };
    const { result } = renderHook(() => usePlayback(["flac"]));
    await settle();
    expect(result.current.player.status.state).toBe("paused");
    act(() => result.current.playSet(["B", "D", "E"]));
    await settle();
    expect(backend.opens).toEqual([]);
    expect(backend.toggles).toBe(1);
    expect(result.current.player.status.state).toBe("playing");
    expect(result.current.queue.paths).toEqual(["B", "D", "E"]);
  });

  it("kayıt okunurken DJ seti çalınırsa kayıtlı sıra uygulanmaz, set yazılır", async () => {
    backend.restored = { session: saved(), removed: 0 };
    const load = gate();
    backend.loadGate = load.promise;
    const { result } = renderHook(() => usePlayback(["flac"]));
    await settle();
    act(() => result.current.playSet(["X", "Y", "Z"]));
    await settle();
    await act(async () => load.open());
    await settle();
    await settle();
    expect(backend.restores).toEqual([]);
    expect(result.current.queue.paths).toEqual(["X", "Y", "Z"]);
    expect(backend.saves.at(-1)?.paths).toEqual(["X", "Y", "Z"]);
  });

  it("açılamayan şarkının sırası yazılmaz: kayıt çalan şarkıyla eşleşmeli", async () => {
    backend.broken = ["X"];
    const { result } = renderHook(() => usePlayback(["flac"]));
    await settle();
    act(() => result.current.playList(["X", "Y"], "X"));
    await settle();
    await settle();
    // Sıra açılamayan şarkıda bekler (Sonraki çalışır) ama kayda geçmez: açılışta yine açılamazdı.
    expect(result.current.queue.paths).toEqual(["X", "Y"]);
    expect(backend.saves).toEqual([]);
    expect(backend.positionSaves).toEqual([]);
  });

  it("hiçbir dosya bulunamazsa sürdürülmez, kayıt korunur ve bilgi çıkar", async () => {
    backend.restored = { session: null, removed: 3 };
    const { result } = renderHook(() => usePlayback(["flac"]));
    await settle();
    expect(backend.restores).toEqual([]);
    expect(result.current.queueLabel).toBeNull();
    expect(result.current.notice).toContain("Kayıt korundu");
    // Hiçbir şey yazılmadı: eski kayıt ezilmedi.
    expect(backend.saves).toEqual([]);
    expect(backend.positionSaves).toEqual([]);
  });

  it("konum sık, sıra yalnızca değişince yazılır", async () => {
    const { result } = renderHook(() => usePlayback(["flac"]));
    act(() => result.current.playList(["X", "Y"], "X"));
    await settle();
    await settle();
    const queueWrites = backend.saves.length;
    expect(queueWrites).toBeGreaterThan(0);
    backend.position = 42;
    await act(async () => {
      await result.current.player.toggle();
    });
    await settle();
    // Duraklatma yalnızca küçük konum yazımı üretir; sıra yeniden gönderilmez.
    expect(backend.saves.length).toBe(queueWrites);
    expect(backend.positionSaves.at(-1)?.path).toBe("X");
  });

  it("duraklatınca o anki konum kaydedilir", async () => {
    const { result } = renderHook(() => usePlayback(["flac"]));
    act(() => result.current.playList(["X", "Y"], "X"));
    await settle();
    await settle();
    backend.saves = [];
    backend.position = 42;
    await act(async () => {
      await result.current.player.toggle();
    });
    await settle();
    expect(backend.positionSaves.at(-1)).toEqual({ path: "X", secs: expect.any(Number) });
  });
});

describe("medya tuşları", () => {
  it("Sonraki sıradaki şarkıyı, Önceki öncekini açar", async () => {
    const { result } = renderHook(() => usePlayback(["flac"]));
    act(() => result.current.playList(["A", "B", "C"], "B"));
    await settle();
    await settle();
    expect(backend.button).not.toBeNull();
    backend.opens = [];
    await act(async () => backend.button?.("next"));
    await settle();
    expect(backend.opens).toEqual(["C"]);
    backend.position = 0;
    await act(async () => backend.button?.("previous"));
    await settle();
    expect(backend.opens).toEqual(["C", "B"]);
  });

  it("çal/duraklat tuşu çevirir; Çal çalarken, Duraklat dururken bir şey yapmaz", async () => {
    const { result } = renderHook(() => usePlayback(["flac"]));
    act(() => result.current.playList(["A", "B"], "A"));
    await settle();
    await settle();
    expect(result.current.player.status.state).toBe("playing");
    await act(async () => backend.button?.("play"));
    await settle();
    expect(backend.toggles).toBe(0);
    await act(async () => backend.button?.("toggle"));
    await settle();
    expect(backend.toggles).toBe(1);
    expect(backend.state).toBe("paused");
    await act(async () => backend.button?.("pause"));
    await settle();
    expect(backend.toggles).toBe(1);
    await act(async () => backend.button?.("play"));
    await settle();
    expect(backend.toggles).toBe(2);
  });

  it("Durdur oynatıcıyı durdurur", async () => {
    const { result } = renderHook(() => usePlayback(["flac"]));
    act(() => result.current.playList(["A", "B"], "A"));
    await settle();
    await settle();
    await act(async () => backend.button?.("stop"));
    await settle();
    expect(backend.stops).toBe(1);
  });

  it("panelin hızlı ileri/geri düğmesi ve ilerleme çubuğu sarar", async () => {
    const { result } = renderHook(() => usePlayback(["flac"]));
    act(() => result.current.playList(["A", "B"], "A"));
    await settle();
    await settle();
    backend.position = 30;
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 600));
    });
    await act(async () => backend.button?.("seekForward"));
    await settle();
    expect(backend.seeks.at(-1)).toBeCloseTo(35, 0);
    await act(async () => backend.button?.({ seekTo: 120 }));
    await settle();
    expect(backend.seeks.at(-1)).toBe(120);
  });
});

/** PlayerScreen'deki gibi: oynatıcı + çalışırken gelen dosyalar (açılış kararı verilince). */
const useWithLaunch = () => {
  const playback = usePlayback(["flac"]);
  useLaunchFiles(playback.playLaunched, playback.launchReady);
  return playback;
};

/** İkinci kopya dosyayı çalışan kopyanın gelen kutusuna bırakır; çekirdek `dosya-geldi` yollar. */
const deliver = async (paths: string[]) => {
  backend.launch.push(paths);
  await act(async () => backend.launchListener?.());
  await settle();
  await settle();
};

describe("Birlikte aç ile sürdürme (uçtan uca)", () => {
  it("dosyayla açılışta kayıtlı sıra uygulanmaz, kayıt okunmaz; kayda yalnızca açılan dosyanın sırası yazılır", async () => {
    // Kayıtta takılı olmayan diskte şarkılar var: çekirdek okursa onları geçici çıkarırdı.
    backend.restored = { session: saved({ paths: ["A", "B", "C"] }), removed: 1 };
    backend.launch = [["X.flac"]];
    const { result } = renderHook(useWithLaunch);
    await settle();
    await settle();
    // Kayıt hiç okunmadı (`session_load` yok): bulunamayan şarkılar çekirdekte el değmeden kalır.
    expect(backend.loads).toBe(0);
    expect(backend.restores).toEqual([]);
    expect(result.current.notice).toBeNull();
    expect(result.current.queue.paths).toEqual(["X.flac"]);
    // Kayda eski sıranın kırpılmış hâli asla yazılmadı; yalnızca dosyanın sırası.
    expect(backend.saves.length).toBeGreaterThan(0);
    expect(backend.saves.every((s) => s.paths.join() === "X.flac")).toBe(true);
  });

  it("dosyayla açılışta dosya açılamazsa kayıt hiç yazılmaz (eski oturum bozulmaz)", async () => {
    backend.restored = { session: saved(), removed: 1 };
    backend.launch = [["X.flac"]];
    backend.broken = ["X.flac"];
    renderHook(useWithLaunch);
    await settle();
    await settle();
    expect(backend.loads).toBe(0);
    expect(backend.restores).toEqual([]);
    expect(backend.saves).toEqual([]);
    expect(backend.positionSaves).toEqual([]);
  });

  it("çalışan kopyaya toplama penceresinde gelen dosyalar sıranın sonuna eklenir ve kayda yazılır", async () => {
    vi.useFakeTimers({ toFake: ["Date"] });
    try {
      vi.setSystemTime(10_000);
      backend.launch = [["1.flac"]];
      const { result } = renderHook(useWithLaunch);
      await settle();
      await settle();
      expect(backend.opens).toEqual(["1.flac"]);
      vi.setSystemTime(Date.now() + 500);
      await deliver(["2.flac", "3.flac"]);
      expect(backend.opens).toEqual(["1.flac"]);
      expect(result.current.queue.paths).toEqual(["1.flac", "2.flac", "3.flac"]);
      expect(backend.saves.at(-1)?.paths).toEqual(["1.flac", "2.flac", "3.flac"]);
      expect(backend.saves.at(-1)?.index).toBe(0);
    } finally {
      vi.useRealTimers();
    }
  });

  it("sürdürülen oturuma sonradan gelen dosya çalar ve kayda yazılır", async () => {
    backend.restored = { session: saved(), removed: 0 };
    const { result } = renderHook(useWithLaunch);
    await settle();
    await settle();
    expect(result.current.queue.paths).toEqual(["A", "B", "C"]);
    await deliver(["X.flac"]);
    expect(result.current.player.status.track?.path).toBe("X.flac");
    expect(backend.saves.at(-1)?.paths).toEqual(["X.flac"]);
  });

  it("kayıt okunurken gelen dosya kutuda bekler, karar verilince çalar: dosya kazanır", async () => {
    backend.restored = { session: saved(), removed: 0 };
    const load = gate();
    backend.loadGate = load.promise;
    const { result } = renderHook(useWithLaunch);
    await settle();
    // Dinleyici henüz yok (karar verilmedi): olay kaybolur ama yol çekirdeğin kutusunda bekler.
    expect(backend.launchListener).toBeNull();
    await deliver(["X.flac"]);
    await act(async () => load.open());
    await settle();
    await settle();
    await settle();
    expect(result.current.player.status.track?.path).toBe("X.flac");
    expect(result.current.queue.paths).toEqual(["X.flac"]);
    expect(backend.saves.at(-1)?.paths).toEqual(["X.flac"]);
  });

  it("sürdürme yanıtı gelmeden dosya açılırsa kayıtlı sıra onun yerini almaz", async () => {
    backend.restored = { session: saved(), removed: 0 };
    const restore = gate();
    backend.restoreGate = restore.promise;
    const { result } = renderHook(useWithLaunch);
    await settle();
    expect(backend.restores).toHaveLength(1);
    act(() => result.current.playLaunched(["X.flac"]));
    await settle();
    await act(async () => restore.open());
    await settle();
    await settle();
    expect(result.current.queue.paths).toEqual(["X.flac"]);
    expect(result.current.player.status.track?.path).toBe("X.flac");
    expect(backend.saves.every((s) => s.paths.join() === "X.flac")).toBe(true);
  });
});

describe("Birlikte aç ile açılış", () => {
  it("açılış dosyası varsa sürdürme uygulanmaz, dosya çalar; yoksa sürdürme uygulanır", async () => {
    backend.restored = { session: saved(), removed: 0 };
    backend.launch = [["X.flac"]];
    const { result } = renderHook(() => usePlayback(["flac"]));
    await settle();
    expect(backend.restores).toEqual([]);
    expect(backend.opens).toEqual(["X.flac"]);
    expect(result.current.player.status.track?.path).toBe("X.flac");
    expect(result.current.launchReady).toBe(true);
    cleanup();

    backend.launch = [];
    backend.opens = [];
    renderHook(() => usePlayback(["flac"]));
    await settle();
    expect(backend.restores).toEqual([{ path: "B", startSecs: 83.5 }]);
    expect(backend.opens).toEqual([]);
  });

  it("açılışta birkaç dosya gelirse sıra olur, ilki çalar (karışık çal açık olsa bile)", async () => {
    window.localStorage.setItem("lyraska.playback.shuffle", "1");
    backend.launch = [["A.flac", "B.flac", "C.flac"]];
    const { result } = renderHook(() => usePlayback(["flac"]));
    await settle();
    window.localStorage.removeItem("lyraska.playback.shuffle");
    expect(backend.opens).toEqual(["A.flac"]);
    expect(result.current.queue.paths).toEqual(["A.flac", "B.flac", "C.flac"]);
  });

  it("toplama penceresi: pencere içinde gelen partiler sona eklenir, kapandıktan sonra gelen değiştirir", async () => {
    vi.useFakeTimers({ toFake: ["Date"] });
    try {
      vi.setSystemTime(10_000);
      const { result } = renderHook(() => usePlayback(["flac"]));
      await settle();
      act(() => result.current.playLaunched(["1.flac"]));
      await settle();
      expect(backend.opens).toEqual(["1.flac"]);
      for (const name of ["2.flac", "3.flac"]) {
        vi.setSystemTime(Date.now() + 400);
        act(() => result.current.playLaunched([name]));
      }
      await settle();
      // Yalnızca ilki açıldı; öteki ikisi sıranın sonuna eklendi.
      expect(backend.opens).toEqual(["1.flac"]);
      expect(result.current.queue.paths).toEqual(["1.flac", "2.flac", "3.flac"]);
      expect(result.current.queue.index).toBe(0);
      // Pencere kapandı: yeni açılış sırayı değiştirir.
      vi.setSystemTime(Date.now() + 5000);
      act(() => result.current.playLaunched(["9.flac"]));
      await settle();
      expect(backend.opens).toEqual(["1.flac", "9.flac"]);
      expect(result.current.queue.paths).toEqual(["9.flac"]);
    } finally {
      vi.useRealTimers();
    }
  });

  it("pencere içinde Sonraki'ye basılırsa sonradan gelen parti sırayı geri sarmaz", async () => {
    vi.useFakeTimers({ toFake: ["Date"] });
    try {
      vi.setSystemTime(10_000);
      const { result } = renderHook(() => usePlayback(["flac"]));
      await settle();
      act(() => result.current.playLaunched(["1.flac", "2.flac"]));
      await settle();
      act(() => result.current.next());
      await settle();
      expect(result.current.queue.index).toBe(1);
      vi.setSystemTime(Date.now() + 300);
      act(() => result.current.playLaunched(["3.flac"]));
      await settle();
      expect(result.current.queue.paths).toEqual(["1.flac", "2.flac", "3.flac"]);
      expect(result.current.queue.index).toBe(1);
    } finally {
      vi.useRealTimers();
    }
  });

  it("çekirdeğe ulaşılamazsa sürdürme yine uygulanır", async () => {
    backend.restored = { session: saved(), removed: 0 };
    backend.launchFails = true;
    const { result } = renderHook(() => usePlayback(["flac"]));
    await settle();
    expect(backend.restores).toEqual([{ path: "B", startSecs: 83.5 }]);
    expect(result.current.notice).toBeNull();
    expect(result.current.launchReady).toBe(true);
  });

  it("kapalıyken açılış: tek alıştaki dosyalar sırayı kurar, sonradan gelenler toplama penceresine eklenir", async () => {
    vi.useFakeTimers({ toFake: ["Date"] });
    try {
      vi.setSystemTime(10_000);
      backend.restored = { session: saved(), removed: 0 };
      // İlk kopyanın dosyası ve kurulum sürerken kutudan alınan, çekirdekten tek alışta gelir.
      backend.launch = [["1.flac", "2.flac"]];
      const { result } = renderHook(() => usePlayback(["flac"]));
      await settle();
      expect(backend.restores).toEqual([]);
      expect(backend.opens).toEqual(["1.flac"]);
      // Kalan süreçlerin partileri olayla, pencere içinde gelir: sıra yeniden kurulmaz.
      for (const name of ["3.flac", "4.flac"]) {
        vi.setSystemTime(Date.now() + 500);
        act(() => result.current.playLaunched([name]));
        await settle();
      }
      expect(backend.opens).toEqual(["1.flac"]);
      expect(result.current.queue.paths).toEqual(["1.flac", "2.flac", "3.flac", "4.flac"]);
      expect(result.current.queue.index).toBe(0);
    } finally {
      vi.useRealTimers();
    }
  });
});
