import { act, cleanup, renderHook } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { PlaybackStatus, TrackInfo } from "../lib/backend";
import { queueFrom, seededRandom, withShuffle } from "../lib/queue";
import { usePlayback } from "./usePlayback";

// Şarkı açmak çekirdekte zaman alır: her açılış, test "bitir" diyene kadar bekler.
const backend = vi.hoisted(() => ({
  current: null as string | null,
  opens: [] as { path: string; finish: () => void }[],
  next: [] as (string | null)[],
  /** Çekirdeğin alıp henüz çalmadığı sıradaki (`takenNext`). */
  taken: null as string | null,
  /** Açılamayan (bozuk ya da silinmiş) dosyalar. */
  broken: [] as string[],
  /** Çalan şarkı bitti mi (çekirdek "ended" bildirir). */
  ended: false,
  /**
   * Çekirdek açılamayan dosyayı önce yoklar: çalan şarkı varsa çalmaya devam eder (N1). `false`:
   * çalan şarkı yokken (ya da eski çekirdekte) oturum kapanır.
   */
  keepPlayingOnError: false,
  /** Çekirdeğin boşluksuz geçiş sayacı. */
  gapless: 0,
  /** Oturum numarası: her açılışta artar (açılamayan dosya yoklamada kalırsa artmaz). */
  session: 0,
  /** Arayüzün "çekirdek sıradakine geçti" olayına bağladığı işlev. */
  advanced: null as (() => void) | null,
  /** Çekirdeğin "sıradakini açamadım" olayına bağladığı işlev. */
  advanceFailed: null as ((path: string) => void) | null,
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
  gaplessCount: backend.gapless,
  sessionSeq: backend.session,
  ...(backend.taken === null ? {} : { takenNext: backend.taken }),
});

vi.mock("../lib/backend", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../lib/backend")>();
  return {
    ...actual,
    isDesktop: () => true,
    openTrack: (path: string) =>
      new Promise<TrackInfo>((resolve, reject) =>
        backend.opens.push({
          path,
          finish: () => {
            const wasEnded = backend.ended;
            const probed = backend.keepPlayingOnError && backend.current !== null;
            if (!(backend.broken.includes(path) && probed)) backend.session += 1;
            backend.ended = false;
            if (backend.broken.includes(path)) {
              // Çekirdek: açılamayan şarkıda oturum kapanır, çalan şarkı kalmaz (çalan şarkı
              // yoklamayla korunuyorsa o çalmaya devam eder).
              if (!backend.keepPlayingOnError || backend.current === null) backend.current = null;
              else backend.ended = wasEnded;
              reject(new Error(`Dosya açılamadı: ${path}`));
              return;
            }
            backend.current = path;
            resolve(track(path));
          },
        }),
      ),
    getPlaybackStatus: async () => status(),
    onPlaybackAdvanced: async (handler: () => void) => {
      backend.advanced = handler;
      return () => {
        backend.advanced = null;
      };
    },
    onPlaybackAdvanceFailed: async (handler: (path: string) => void) => {
      backend.advanceFailed = handler;
      return () => {
        backend.advanceFailed = null;
      };
    },
    setNextTrack: async (path: string | null) => {
      backend.next.push(path);
    },
  };
});

/** Bekleyen ilk açılışı bitirir ve arayüzün durumu almasını bekler. */
async function finishOpen(expected: string) {
  const open = backend.opens.shift();
  expect(open?.path).toBe(expected);
  await act(async () => {
    open!.finish();
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

beforeEach(() => {
  backend.current = null;
  backend.opens = [];
  backend.next = [];
  backend.taken = null;
  backend.broken = [];
  backend.ended = false;
  backend.keepPlayingOnError = false;
  backend.gapless = 0;
  backend.session = 0;
  backend.advanced = null;
  backend.advanceFailed = null;
});

describe("çalma sırası", () => {
  it("'Önceki' sırayı bozmaz: önceki şarkı sıradaki yerinde çalar, sonra devam eder (#51)", async () => {
    const { result } = renderHook(() => usePlayback(["flac"]));
    act(() => result.current.playList(["A", "B", "C"], "B"));
    await finishOpen("B");
    expect(result.current.queueLabel).toBe("2 / 3");

    // Şarkının başında (ilk 3 sn) "Önceki": A açılır. A açılana kadar B çalmaya devam eder.
    act(() => result.current.previous());
    await finishOpen("A");
    expect(result.current.player.status.track?.path).toBe("A");
    expect(result.current.queueLabel).toBe("1 / 3");
    expect(result.current.canNext).toBe(true);
    expect(result.current.upcoming).toBe("B");
    expect(backend.next.at(-1)).toBe("B");
  });

  it("set çalınırken ilk şarkı zaten çalıyorsa yeniden açılmaz; yalnızca sıra kurulur", async () => {
    const { result } = renderHook(() => usePlayback(["flac"]));
    act(() => result.current.playList(["Z"], "Z"));
    await finishOpen("Z");
    act(() => result.current.playList(["Z", "A"], "Z", "shuffled"));
    await finishOpen("Z");
    expect(result.current.shuffle).toBe(true);

    act(() => result.current.playSet(["Z", "B", "C"]));
    expect(backend.opens).toHaveLength(0);
    expect(result.current.shuffle).toBe(false);
    expect(result.current.queueLabel).toBe("1 / 3");
    expect(result.current.upcoming).toBe("B");
    expect(backend.next.at(-1)).toBe("B");
  });

  it("çekirdek sıradakini çoktan aldıysa set onun arkasından sürer; çalma durmaz", async () => {
    const { result } = renderHook(() => usePlayback(["flac"]));
    act(() => result.current.playList(["A", "B", "C"], "A", "ordered"));
    await finishOpen("A");
    backend.taken = "B";
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 300));
    });
    act(() => result.current.playSet(["A", "S2", "S3"]));
    expect(backend.opens).toHaveLength(0);
    // B akışta zaten var: yerinde kalır, set onun arkasından gelir.
    expect(result.current.queue.paths).toEqual(["A", "B", "S2", "S3"]);
    expect(result.current.upcoming).toBe("B");
    // Çekirdek B'ye geçince sıra onu tanır ve setin ikinci şarkısını sıradaki olarak bildirir.
    backend.taken = null;
    backend.current = "B";
    backend.gapless = 1;
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 300));
    });
    expect(result.current.queueLabel).toBe("2 / 4");
    expect(result.current.upcoming).toBe("S2");
    expect(backend.next.at(-1)).toBe("S2");
  });

  it("çekirdeğin aldığı şarkı setin ikincisiyse araya bir daha girmez", async () => {
    const { result } = renderHook(() => usePlayback(["flac"]));
    act(() => result.current.playList(["A", "B", "C"], "A", "ordered"));
    await finishOpen("A");
    backend.taken = "B";
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 300));
    });
    act(() => result.current.playSet(["A", "B", "S3"]));
    expect(result.current.queue.paths).toEqual(["A", "B", "S3"]);
  });

  it("başka bir şarkı açılırken çalınan set kaybolmaz: setin ilk şarkısı açılır", async () => {
    const { result } = renderHook(() => usePlayback(["flac"]));
    act(() => result.current.playList(["A", "B", "C"], "A", "ordered"));
    await finishOpen("A");
    // Kullanıcı X'i seçti; X açılırken (A hâlâ çalıyor) çalan şarkıdan başlayan seti çaldı.
    act(() => result.current.playList(["X"], "X"));
    act(() => result.current.playSet(["A", "S2", "S3"]));
    await finishOpen("X");
    await finishOpen("A");
    expect(result.current.player.status.track?.path).toBe("A");
    expect(result.current.queue.paths).toEqual(["A", "S2", "S3"]);
    expect(result.current.queueLabel).toBe("1 / 3");
    expect(result.current.upcoming).toBe("S2");
  });

  it("çalan şarkı bitmişse (ended) set ilk şarkıyı yeniden açar", async () => {
    const { result } = renderHook(() => usePlayback(["flac"]));
    act(() => result.current.playList(["A"], "A"));
    await finishOpen("A");
    backend.ended = true;
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 350));
    });
    expect(result.current.player.status.state).toBe("ended");
    act(() => result.current.playSet(["A", "S2"]));
    await finishOpen("A");
    expect(result.current.player.status.state).toBe("playing");
    expect(result.current.upcoming).toBe("S2");
  });

  it("set çalınırken ilk şarkı çalan değilse ilk şarkı açılır", async () => {
    const { result } = renderHook(() => usePlayback(["flac"]));
    act(() => result.current.playList(["Z"], "Z"));
    await finishOpen("Z");
    act(() => result.current.playSet(["A", "B", "C"]));
    await finishOpen("A");
    expect(result.current.queueLabel).toBe("1 / 3");
    expect(result.current.upcoming).toBe("B");
  });

  it("listede çalanın hemen öncesindeki şarkı seçilince de sıra o şarkıdadır (#51)", async () => {
    const { result } = renderHook(() => usePlayback(["flac"]));
    act(() => result.current.playList(["X", "A", "Y"], "A"));
    await finishOpen("A");
    act(() => result.current.playList(["X", "A", "Y"], "X"));
    await finishOpen("X");
    expect(result.current.queueLabel).toBe("1 / 3");
    expect(result.current.upcoming).toBe("A");
  });

  it("boşluksuz geçişte sıra çekirdekle birlikte ilerler (art arda iki geçiş)", async () => {
    const { result } = renderHook(() => usePlayback(["flac"]));
    act(() => result.current.playList(["A", "B", "C"], "A"));
    await finishOpen("A");
    expect(result.current.upcoming).toBe("B");
    // Çekirdek A bitince B'ye kendisi geçer; sonra C'ye.
    for (const [path, label, upcoming] of [
      ["B", "2 / 3", "C"],
      ["C", "3 / 3", null],
    ] as const) {
      backend.current = path;
      await act(async () => {
        await new Promise((resolve) => setTimeout(resolve, 300));
      });
      expect(result.current.queueLabel).toBe(label);
      expect(result.current.upcoming).toBe(upcoming);
    }
  });

  // Hata avı (1 Kasım 2026) A4: yol değişmez; geçiş çekirdeğin sayacından anlaşılır.
  it("aynı şarkı art arda: sıra boşluksuz geçişte ilerler, sıradaki yeniden bildirilir", async () => {
    const { result } = renderHook(() => usePlayback(["flac"]));
    act(() => result.current.playList(["X", "X", "X"], "X"));
    await finishOpen("X");
    expect(result.current.queueLabel).toBe("1 / 3");
    expect(backend.next.at(-1)).toBe("X");
    for (const [count, label, upcoming] of [
      [1, "2 / 3", "X"],
      [2, "3 / 3", null],
    ] as const) {
      const sent = backend.next.length;
      backend.gapless = count;
      await act(async () => {
        await new Promise((resolve) => setTimeout(resolve, 300));
      });
      expect(result.current.queueLabel).toBe(label);
      expect(result.current.upcoming).toBe(upcoming);
      // Çekirdek sıradakini aldı: aynı yol olsa da yeniden bildirilir.
      expect(backend.next.slice(sent)).toContain(upcoming);
    }
  });

  // A4'ün bağımsız incelemesi: açılamayan şarkıda bekleyen sıra da aynı şarkının geçişiyle ilerler.
  it("açılamayan şarkıdan sonra aynı şarkı art arda: sıra ilerler, şarkı sonsuza dek dönmez", async () => {
    backend.broken = ["BAD"];
    backend.keepPlayingOnError = true;
    const { result } = renderHook(() => usePlayback(["flac"]));
    act(() => result.current.playList(["X", "BAD", "X", "Y"], "X"));
    await finishOpen("X");
    act(() => result.current.next());
    await finishOpen("BAD");
    expect(result.current.queueLabel).toBe("2 / 4");
    expect(result.current.upcoming).toBe("X");
    backend.gapless = 1;
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 300));
    });
    expect(result.current.queueLabel).toBe("3 / 4");
    expect(result.current.upcoming).toBe("Y");
    expect(backend.next.at(-1)).toBe("Y");
  });

  it("aynı şarkı art arda: 'Sonraki' sürerken çekirdeğin geçişi bir kopya daha atlatmaz", async () => {
    const { result } = renderHook(() => usePlayback(["flac"]));
    act(() => result.current.playList(["X", "X", "X", "Y"], "X"));
    await finishOpen("X");
    act(() => result.current.next());
    // Açılış sürerken eski oturum ikinci kopyaya kendisi geçer; kullanıcının açtığı onun yerini alır.
    backend.gapless = 1;
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 300));
    });
    await finishOpen("X");
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 300));
    });
    expect(result.current.queueLabel).toBe("2 / 4");
    expect(result.current.upcoming).toBe("X");
    // Sonraki geçiş yine sayılır.
    backend.gapless = 2;
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 300));
    });
    expect(result.current.queueLabel).toBe("3 / 4");
    expect(result.current.upcoming).toBe("Y");
  });

  it("aynı şarkı art arda: boşluksuz geçiş olmadan biterse ikinci kopya atlanmaz", async () => {
    const { result } = renderHook(() => usePlayback(["flac"]));
    act(() => result.current.playList(["X", "X", "Y"], "X"));
    await finishOpen("X");
    backend.ended = true;
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 350));
    });
    await finishOpen("X");
    expect(result.current.queueLabel).toBe("2 / 3");
    expect(result.current.upcoming).toBe("Y");
  });

  it("şarkı açılırken seçilen ikinci şarkı kaybolmaz: son seçim çalar (#52)", async () => {
    const { result } = renderHook(() => usePlayback(["flac"]));
    act(() => result.current.playList(["A", "B", "C"], "B"));
    // B açılırken C seçildi.
    act(() => result.current.playList(["A", "B", "C"], "C"));
    await finishOpen("B");
    await finishOpen("C");
    expect(backend.opens).toHaveLength(0);
    expect(result.current.player.status.track?.path).toBe("C");
    expect(result.current.queueLabel).toBe("3 / 3");
  });

  it("açılamayan şarkı sırayı öldürmez: Sonraki çalışır ve bir sonraki şarkı açılır (#74)", async () => {
    backend.broken = ["B"];
    const { result } = renderHook(() => usePlayback(["flac"]));
    act(() => result.current.playList(["A", "B", "C"], "A"));
    await finishOpen("A");
    act(() => result.current.next());
    await finishOpen("B");
    // B açılamadı: çalan şarkı yok ama sıra duruyor; Sonraki ve Önceki hâlâ çalışır.
    expect(result.current.player.status.track).toBeNull();
    expect(result.current.canNext).toBe(true);
    expect(result.current.queueLabel).toBe("2 / 3");
    act(() => result.current.next());
    await finishOpen("C");
    expect(result.current.player.status.track?.path).toBe("C");
    expect(result.current.queueLabel).toBe("3 / 3");
  });

  it("şarkı sonunda sıradaki açılamazsa bir sonrakine geçilir (#74)", async () => {
    backend.broken = ["B"];
    const { result } = renderHook(() => usePlayback(["flac"]));
    act(() => result.current.playList(["A", "B", "C"], "A"));
    await finishOpen("A");
    // A bitti (boşluksuz geçiş olamadı): düzenli durum sorgusu "bitti" görür, arayüz B'yi
    // açar; B bozuk → C denenir.
    backend.ended = true;
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 350));
    });
    await finishOpen("B");
    await finishOpen("C");
    expect(result.current.player.status.track?.path).toBe("C");
  });

  it("açılamayan şarkıda çalan şarkı sürerse sıra yine işler: Sonraki, boşluksuz geçiş, şarkı sonu (N1, #74)", async () => {
    backend.broken = ["B"];
    backend.keepPlayingOnError = true;
    const { result } = renderHook(() => usePlayback(["flac"]));
    act(() => result.current.playList(["A", "B", "C", "D"], "A"));
    await finishOpen("A");
    act(() => result.current.next());
    await finishOpen("B");
    // B açılamadı, A çalmaya devam ediyor: sıra B'de durur, Sonraki C'ye götürür.
    expect(result.current.player.status.track?.path).toBe("A");
    expect(result.current.canNext).toBe(true);
    expect(result.current.queueLabel).toBe("2 / 4");
    // A bitince ses kesilmeden C gelsin diye çekirdeğe C bildirilir.
    expect(result.current.upcoming).toBe("C");
    // Çekirdek A'dan C'ye kendisi geçer: sıra C'ye ilerler.
    backend.current = "C";
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 300));
    });
    expect(result.current.queueLabel).toBe("3 / 4");
    expect(result.current.upcoming).toBe("D");
  });

  it("açılamayan şarkıda çalan şarkı sürer; o şarkı bitince sıranın bir sonrakine geçilir (N1, #74)", async () => {
    backend.broken = ["B"];
    backend.keepPlayingOnError = true;
    const { result } = renderHook(() => usePlayback(["flac"]));
    act(() => result.current.playList(["A", "B", "C"], "A"));
    await finishOpen("A");
    act(() => result.current.next());
    await finishOpen("B");
    // Boşluksuz geçiş olamadı (ör. kanal sayısı farklı): A biter, arayüz C'yi açar.
    backend.ended = true;
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 350));
    });
    await finishOpen("C");
    expect(result.current.player.status.track?.path).toBe("C");
    expect(result.current.queueLabel).toBe("3 / 3");
  });

  it("açılamayan şarkıdan sonra 'Dosya aç' ile açılan şarkıda sıra etkin değildir", async () => {
    backend.broken = ["B"];
    backend.keepPlayingOnError = true;
    const { result } = renderHook(() => usePlayback(["flac"]));
    act(() => result.current.playList(["A", "B", "C"], "A"));
    await finishOpen("A");
    act(() => result.current.next());
    await finishOpen("B");
    act(() => void result.current.player.openPath("X"));
    await finishOpen("X");
    expect(result.current.player.status.track?.path).toBe("X");
    expect(result.current.canNext).toBe(false);
    expect(result.current.queueLabel).toBeNull();
    expect(result.current.upcoming).toBeNull();
  });

  it("açılış sürerken art arda seçilenlerden yalnızca sonuncusu açılır", async () => {
    const { result } = renderHook(() => usePlayback(["flac"]));
    act(() => result.current.playList(["A", "B", "C"], "A"));
    act(() => result.current.playList(["A", "B", "C"], "B"));
    act(() => result.current.playList(["A", "B", "C"], "C"));
    await finishOpen("A");
    await finishOpen("C");
    expect(backend.opens).toHaveLength(0);
    expect(result.current.queueLabel).toBe("3 / 3");
  });
});

describe("karışık çal ve çalma sırası", () => {
  beforeEach(() => window.localStorage.clear());

  it("sıradaki bildirildikten sonra karıştırınca çekirdeğin açtığı şarkı sırada kalır, sıra sürer", async () => {
    const random = seededRandom(3);
    const list = ["A", "B", "C", "D", "E", "F", "G", "H"];
    const { result } = renderHook(() => usePlayback(["flac"], { random }));
    act(() => result.current.playList(list, "A"));
    await finishOpen("A");
    expect(result.current.upcoming).toBe("B");

    // Çekirdek B'yi şarkı bitmeden önce aldı: karıştırma B'yi sıradaki bırakır.
    backend.taken = "B";
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 300));
    });
    act(() => result.current.toggleShuffle());
    expect(result.current.shuffle).toBe(true);
    expect(result.current.upcoming).toBe("B");
    expect(result.current.queueLabel).toBe("1 / 8");

    // Çekirdek B'ye kendisi geçti: sıra etkin kalır, sonrası karışık.
    backend.current = "B";
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 300));
    });
    expect(result.current.queueLabel).toBe("2 / 8");
    expect(result.current.canNext).toBe(true);
    const expected = withShuffle(queueFrom(list, "A"), true, seededRandom(3), true).paths;
    expect(result.current.upcoming).toBe(expected[2]);
    expect(expected.slice(2)).not.toEqual(list.slice(2));

    // Kapatınca: çekirdeğin aldığı sıradaki yine kalır, sonra asıl sıra.
    const announced = result.current.upcoming!;
    backend.taken = announced;
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 300));
    });
    act(() => result.current.toggleShuffle());
    expect(result.current.shuffle).toBe(false);
    expect(result.current.upcoming).toBe(announced);
    expect(result.current.canNext).toBe(true);
  });

  it("çekirdek sıradakini almadıysa karıştırınca sıradaki şarkı değişir ve yeniden bildirilir", async () => {
    const list = ["A", "B", "C", "D", "E", "F", "G", "H"];
    const { result } = renderHook(() => usePlayback(["flac"], { random: seededRandom(3) }));
    act(() => result.current.playList(list, "A", "ordered"));
    await finishOpen("A");
    expect(result.current.upcoming).toBe("B");
    expect(backend.taken).toBeNull();

    act(() => result.current.toggleShuffle());
    // Yalnızca çalan şarkı yerinde kalır; sıradaki de karışır (alınmış sıradaki olmadığı için).
    const expected = withShuffle(queueFrom(list, "A"), true, seededRandom(3), false).paths;
    expect(expected[1]).not.toBe("B");
    expect(result.current.upcoming).toBe(expected[1]);
    expect(backend.next.at(-1)).toBe(expected[1]);
    expect(result.current.queue.paths).toEqual(expected);
  });

  it("karıştırınca sayaç baştan başlamaz, Önceki çalınmış şarkıya gider", async () => {
    const { result } = renderHook(() => usePlayback(["flac"], { random: seededRandom(1) }));
    act(() => result.current.playList(["A", "B", "C", "D", "E"], "C"));
    await finishOpen("C");
    act(() => result.current.toggleShuffle());
    expect(result.current.queueLabel).toBe("3 / 5");
    act(() => result.current.previous());
    await finishOpen("B");
    expect(result.current.queueLabel).toBe("2 / 5");
  });
});

/** Yoklama zamanlayıcısı hiç çalışmaz: gizli WebView'ın en kötü durumu. */
function freezePolling() {
  return vi
    .spyOn(window, "setInterval")
    .mockImplementation(() => 0 as unknown as ReturnType<typeof window.setInterval>);
}

describe("zamanlayıcıları yavaşlamış pencere (küçültülmüş WebView, DENETIM U2)", () => {
  // Önceki testlerin takılı kalan oynatıcıları ortak sahte çekirdeği yoklamasın.
  beforeEach(() => cleanup());

  it("çekirdek sıradakine kendisi geçince olay sırayı hemen ilerletir, yoklama beklenmez", async () => {
    const frozen = freezePolling();
    try {
      const { result } = renderHook(() => usePlayback(["flac"]));
      act(() => result.current.playList(["A", "B", "C"], "A", "ordered"));
      await finishOpen("A");
      expect(backend.advanced).not.toBeNull();
      expect(result.current.upcoming).toBe("B");

      // Yoklama zamanlayıcısı hiç çalışmadı; çekirdek B'ye geçti ve olay gönderdi.
      backend.current = "B";
      backend.session += 1;
      backend.gapless += 1;
      await act(async () => {
        backend.advanced?.();
        await Promise.resolve();
      });
      expect(result.current.player.status.track?.path).toBe("B");
      expect(result.current.queueLabel).toBe("2 / 3");
      expect(backend.next.at(-1)).toBe("C");
    } finally {
      frozen.mockRestore();
    }
  });

  it("olay geldiğinde şarkı yine de bitmişse (çekirdek açamadı) arayüz sıradakini açar", async () => {
    const frozen = freezePolling();
    try {
      const { result } = renderHook(() => usePlayback(["flac"]));
      act(() => result.current.playList(["A", "B", "C"], "A", "ordered"));
      await finishOpen("A");
      backend.ended = true;
      await act(async () => {
        backend.advanced?.();
        await Promise.resolve();
      });
      await finishOpen("B");
      expect(result.current.queueLabel).toBe("2 / 3");
    } finally {
      frozen.mockRestore();
    }
  });

  it("çekirdek sıradakini açamayıp oturumu kapatırsa arayüz sonrakine geçer", async () => {
    const frozen = freezePolling();
    try {
      const { result } = renderHook(() => usePlayback(["flac"]));
      act(() => result.current.playList(["A", "B", "C"], "A", "ordered"));
      await finishOpen("A");
      expect(backend.advanceFailed).not.toBeNull();
      // Çekirdek A'yı kapattı, B'yi açamadı: çalan şarkı yok, durum hata; yoklama da durdu.
      backend.current = null;
      await act(async () => {
        backend.advanceFailed?.("B");
        await Promise.resolve();
        await Promise.resolve();
      });
      await finishOpen("C");
      expect(result.current.player.status.track?.path).toBe("C");
      expect(result.current.queueLabel).toBe("3 / 3");
    } finally {
      frozen.mockRestore();
    }
  });
});

describe("sıraya ekleme", () => {
  it("sıradakine ekleme çekirdeğe yeni sıradakini bildirir (set_next)", async () => {
    const { result } = renderHook(() => usePlayback(["flac"]));
    act(() => result.current.playList(["A", "B", "C"], "A", "ordered"));
    await finishOpen("A");
    expect(backend.next.at(-1)).toBe("B");

    let outcome = "";
    act(() => {
      outcome = result.current.enqueue(["X", "Y"], "next");
    });
    expect(outcome).toBe("queued");
    expect(result.current.upcoming).toBe("X");
    expect(backend.next.at(-1)).toBe("X");
    expect(result.current.queueLabel).toBe("1 / 5");
    expect(result.current.queue.paths).toEqual(["A", "X", "Y", "B", "C"]);
  });

  it("sona ekleme sıradakini değiştirmez, sayacı büyütür", async () => {
    const { result } = renderHook(() => usePlayback(["flac"]));
    act(() => result.current.playList(["A", "B"], "A", "ordered"));
    await finishOpen("A");
    const sent = backend.next.length;
    act(() => {
      result.current.enqueue(["Z"], "last");
    });
    expect(result.current.upcoming).toBe("B");
    expect(backend.next.slice(sent)).toEqual([]);
    expect(result.current.queue.paths).toEqual(["A", "B", "Z"]);
    expect(result.current.queueLabel).toBe("1 / 3");
  });

  it("tek şarkılık sıranın sonuna ekleme sıradakini kurar", async () => {
    const { result } = renderHook(() => usePlayback(["flac"]));
    act(() => result.current.playList(["A"], "A", "ordered"));
    await finishOpen("A");
    expect(result.current.upcoming).toBeNull();
    act(() => {
      result.current.enqueue(["Z"], "last");
    });
    expect(result.current.upcoming).toBe("Z");
    expect(backend.next.at(-1)).toBe("Z");
    expect(result.current.canNext).toBe(true);
  });

  it("karışık çalarken sıradakine eklenen şarkı hemen sonra gelir", async () => {
    const { result } = renderHook(() => usePlayback(["flac"], { random: seededRandom(3) }));
    act(() => result.current.playList(["A", "B", "C", "D"], "A", "shuffled"));
    await finishOpen("A");
    act(() => {
      result.current.enqueue(["X"], "next");
    });
    expect(result.current.upcoming).toBe("X");
    expect(backend.next.at(-1)).toBe("X");
    expect(result.current.queue.original).toBeDefined();
  });

  it("çalan sıra yoksa eklenenler sıra olur ve çalmaya başlar", async () => {
    const { result } = renderHook(() => usePlayback(["flac"]));
    let outcome = "";
    act(() => {
      outcome = result.current.enqueue(["P", "Q"], "next");
    });
    expect(outcome).toBe("started");
    await finishOpen("P");
    expect(result.current.upcoming).toBe("Q");
  });

  it("sırada olmayan çalan şarkı ('Dosya aç') kesilmez: eklenenler arkasından gelir", async () => {
    const { result } = renderHook(() => usePlayback(["flac"]));
    act(() => {
      void result.current.player.openPath("SOLO");
    });
    await finishOpen("SOLO");
    let outcome = "";
    act(() => {
      outcome = result.current.enqueue(["P"], "next");
    });
    expect(outcome).toBe("queued");
    expect(backend.opens).toHaveLength(0);
    expect(result.current.upcoming).toBe("P");
    expect(backend.next.at(-1)).toBe("P");
  });

  it("'Dosya aç' şarkısı bitmişse ekleme çalmayı başlatır", async () => {
    const { result } = renderHook(() => usePlayback(["flac"]));
    act(() => {
      void result.current.player.openPath("SOLO");
    });
    await finishOpen("SOLO");
    backend.ended = true;
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 300));
    });
    let outcome = "";
    act(() => {
      outcome = result.current.enqueue(["P"], "next");
    });
    expect(outcome).toBe("started");
    await finishOpen("P");
  });

  it("çekirdek sıradakini aldıysa (takenNext) sıradakine ekleme onun arkasına girer", async () => {
    const { result } = renderHook(() => usePlayback(["flac"]));
    act(() => result.current.playList(["A", "B", "C"], "A", "ordered"));
    await finishOpen("A");
    backend.taken = "B";
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 300));
    });
    act(() => {
      result.current.enqueue(["X"], "next");
    });
    expect(result.current.queue.paths).toEqual(["A", "B", "X", "C"]);
    expect(result.current.upcoming).toBe("B");
    // Çekirdek B'ye geçince sıradaki X olur ve bildirilir.
    backend.taken = null;
    backend.current = "B";
    backend.gapless = 1;
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 300));
    });
    expect(result.current.upcoming).toBe("X");
    expect(backend.next.at(-1)).toBe("X");
  });

  it("çekirdek sıradakini almadıysa sıradakine ekleme hemen sonraya girer", async () => {
    const { result } = renderHook(() => usePlayback(["flac"]));
    act(() => result.current.playList(["A", "B", "C"], "A", "ordered"));
    await finishOpen("A");
    act(() => {
      result.current.enqueue(["X"], "next");
    });
    expect(result.current.queue.paths).toEqual(["A", "X", "B", "C"]);
  });

  it("boş ekleme hiçbir şey yapmaz", () => {
    const { result } = renderHook(() => usePlayback(["flac"]));
    let outcome = "";
    act(() => {
      outcome = result.current.enqueue([], "last");
    });
    expect(outcome).toBe("none");
  });
});
