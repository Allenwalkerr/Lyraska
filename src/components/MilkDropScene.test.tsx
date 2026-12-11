import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { MilkdropFolder, MilkdropPreset, VisualFrame } from "../lib/backend";

/** Sahte çekirdek, sahte Butterchurn ve sahte WebGL. */
const fake = vi.hoisted(() => ({
  folder: null as MilkdropFolder | null,
  picked: null as string | null,
  loads: [] as string[],
  loadFails: new Set<string>(),
  setFolder: vi.fn(),
  webgl: true,
  software: false,
  visualizers: [] as {
    options: Record<string, unknown>;
    canvas: unknown;
    internalCanvas: HTMLCanvasElement;
    outputGl: unknown;
    loadPreset: ReturnType<typeof vi.fn>;
    render: ReturnType<typeof vi.fn>;
    setRendererSize: ReturnType<typeof vi.fn>;
    loseGLContext: ReturnType<typeof vi.fn>;
  }[],
  tick: null as ((frame: VisualFrame | null, dt: number) => void) | null,
  waveform: null as Uint8Array | null,
  /** Butterchurn'ün çizimi bu kadar kez hata versin (ör. denklemde WebAssembly tuzağı). */
  renderThrows: 0,
}));

const preset = (name: string): MilkdropPreset => ({
  name,
  simplified: name.includes("sade"),
  shaderError: name.includes("sade") ? "bükme: gölgelendirici çevrilemedi" : null,
  preset: {
    version: 2,
    baseVals: { zoom: 1.01 },
    shapes: [],
    waves: [],
    init_eqs_eel: "",
    frame_eqs_eel: "",
    pixel_eqs_eel: "",
    warp: "",
    comp: "",
  },
});

vi.mock("../lib/backend", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../lib/backend")>();
  return {
    ...actual,
    getMilkdropFolder: async () => fake.folder ?? actual.NO_MILKDROP_FOLDER,
    pickMilkdropFolder: async () => fake.picked,
    setMilkdropFolder: async (path: string) => {
      fake.setFolder(path);
      return fake.folder ?? actual.NO_MILKDROP_FOLDER;
    },
    loadMilkdropPreset: async (path: string) => {
      fake.loads.push(path);
      if (fake.loadFails.has(path)) throw "Görsel açılamadı (bozuk): MilkDrop görseli değil";
      return preset(path.replace(/^.*\//, "").replace(/\.milk$/, ""));
    },
    getVisualWaveform: async () => fake.waveform,
    logFrontendError: async () => undefined,
  };
});

vi.mock("../hooks/useVisualFeed", () => ({
  useVisualFeed: (_playing: boolean, onTick: (frame: VisualFrame | null, dt: number) => void) => {
    fake.tick = onTick;
  },
}));

vi.mock("../lib/gl", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../lib/gl")>();
  return {
    ...actual,
    getWebGl2: (canvas: HTMLCanvasElement) => {
      if (!fake.webgl) return null;
      if (fake.software) canvas.dataset.gpuCaveat = "software";
      return { isContextLost: () => false, getExtension: () => null } as never;
    },
    gpuName: () => "deneme kartı",
    fitCanvas: () => ({ width: 320, height: 180, pixel: 1 }),
  };
});

vi.mock("butterchurn", () => ({
  default: {
    createVisualizer: (_context: unknown, canvas: unknown, options: Record<string, unknown>) => {
      const visualizer = {
        options,
        canvas,
        internalCanvas: document.createElement("canvas"),
        outputGl: {} as unknown,
        loadPreset: vi.fn(async () => undefined),
        render: vi.fn(() => {
          if (fake.renderThrows > 0) {
            fake.renderThrows -= 1;
            throw new Error("unreachable");
          }
        }),
        setRendererSize: vi.fn(),
        loseGLContext: vi.fn(),
      };
      fake.visualizers.push(visualizer);
      return visualizer;
    },
  },
}));

import { MilkDropScene } from "./MilkDropScene";
import { SceneGallery } from "./SceneGallery";
import { useMilkdrop, type MilkdropControls } from "../hooks/useMilkdrop";

const PENDING_KEY = "lyraska.milkdrop.pending";
const SKIP_KEY = "lyraska.milkdrop.skipped";
import type { ScenePresetControls } from "../hooks/useScenePresets";

/** Sahne ve galeri aynı denetimleri paylaşır (programdaki gibi). */
function Harness({ gallery = false }: { gallery?: boolean }) {
  const controls = useMilkdrop(true);
  return (
    <>
      {gallery && (
        <SceneGallery
          scene="milkdrop"
          onChoose={() => undefined}
          presets={{ looks: {}, presets: [] } as unknown as ScenePresetControls}
          milkdrop={controls}
        />
      )}
      <MilkDropScene playing controls={controls} />
    </>
  );
}

const FOLDER: MilkdropFolder = {
  folder: "C:/Görseller",
  presets: [
    { name: "ayna", path: "C:/Görseller/ayna.milk" },
    { name: "bulut sade", path: "C:/Görseller/bulut sade.milk" },
    { name: "çiy", path: "C:/Görseller/çiy.milk" },
  ],
  truncated: false,
  error: null,
};

beforeEach(() => {
  fake.folder = null;
  fake.picked = null;
  fake.loads = [];
  fake.loadFails = new Set();
  fake.setFolder.mockReset();
  fake.webgl = true;
  fake.software = false;
  fake.visualizers = [];
  fake.tick = null;
  fake.waveform = null;
  fake.renderThrows = 0;
  window.localStorage.clear();
});

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

/** Yeniden kurulumun 1 sn'lik bekleyişi elle ilerletilir; diğer zaman gerçek akar. */
function useRebuildTimer() {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"], shouldAdvanceTime: true });
}

/** Ekran kartı sıfırlandı: Butterchurn'ün tuvali kaybolur, sahne 1 sn sonra baştan kurulur. */
function loseContext() {
  act(() => {
    fake.visualizers[fake.visualizers.length - 1]!.internalCanvas.dispatchEvent(
      new Event("webglcontextlost"),
    );
  });
  act(() => {
    vi.advanceTimersByTime(1000);
  });
}

describe("MilkDrop sahnesi", () => {
  it("klasör seçilmemişse açıklama, Klasör seç ve hazır görsel olmadığı notu görünür", async () => {
    render(<Harness />);
    expect(
      await screen.findByText("MilkDrop görsellerinizin (.milk) bulunduğu klasörü seçin."),
    ).toBeInTheDocument();
    expect(screen.getByText(/Lyraska hazır görsel içermez/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Klasör seç" })).toBeEnabled();
    expect(fake.visualizers).toHaveLength(0);
  });

  it("klasör seçilince görseller listelenir, biri yalnızca WebAssembly yoluyla açılır, görünen tuvale çizilir", async () => {
    fake.picked = "C:/Görseller";
    render(<Harness />);
    await screen.findByRole("button", { name: "Klasör seç" });
    fake.folder = FOLDER;
    await act(async () => fireEvent.click(screen.getByRole("button", { name: "Klasör seç" })));
    expect(fake.setFolder).toHaveBeenCalledWith("C:/Görseller");

    await waitFor(() => expect(fake.visualizers).toHaveLength(1));
    const visualizer = fake.visualizers[0]!;
    // JS (`new Function`) yolu kapalı; Butterchurn her karede görünen 2D tuvale kopyalar.
    expect(visualizer.options).toMatchObject({ onlyUseWASM: true, pixelRatio: 1 });
    expect(visualizer.outputGl).not.toBeNull();
    await waitFor(() => expect(visualizer.loadPreset).toHaveBeenCalledTimes(1));
    expect(fake.loads).toHaveLength(1);
    expect(FOLDER.presets.map((p) => p.path)).toContain(fake.loads[0]);
    // İlk görselde harmanlanacak önceki görsel yok.
    expect(visualizer.loadPreset.mock.calls[0]![1]).toBe(0);
    const canvas = document.querySelector<HTMLCanvasElement>(".milkdrop-scene__canvas")!;
    await waitFor(() => expect(canvas.dataset.preset).toBeDefined());
    expect(visualizer.canvas).toBe(canvas);
    expect(canvas.dataset.webgl).toBe("on");
    expect(canvas.dataset.gpu).toBe("deneme kartı");

    // Bir kare: sessizlik (çalmıyor) ile çizilir (gerçek dt ile).
    act(() => fake.tick?.(null, 1 / 60));
    expect(visualizer.render).toHaveBeenCalledTimes(1);
    const { audioLevels, elapsedTime } = visualizer.render.mock.calls[0]![0] as {
      audioLevels: { timeByteArray: Uint8Array };
      elapsedTime: number;
    };
    expect(audioLevels.timeByteArray).toHaveLength(1024);
    expect(audioLevels.timeByteArray[0]).toBe(128);
    expect(elapsedTime).toBeCloseTo(1 / 60);
  });

  it("sonraki görsel en az 3 sn harmanlanır; galeride ad, Önceki/Sonraki ve not görünür", async () => {
    fake.folder = FOLDER;
    render(<Harness gallery />);
    await waitFor(() => expect(fake.visualizers[0]?.loadPreset).toHaveBeenCalledTimes(1));
    fireEvent.click(screen.getByRole("button", { name: /MilkDrop/ }));
    const section = await screen.findByRole("group", { name: "MilkDrop görselleri" });
    expect(section).toHaveTextContent("Klasör: Görseller · 3 görsel");
    expect(section).toHaveTextContent(/Lyraska hazır görsel içermez/);

    await act(async () =>
      fireEvent.click(screen.getByRole("button", { name: "Sonraki MilkDrop görseli" })),
    );
    const visualizer = fake.visualizers[0]!;
    await waitFor(() => expect(visualizer.loadPreset).toHaveBeenCalledTimes(2));
    expect(visualizer.loadPreset.mock.calls[1]![1]).toBeGreaterThanOrEqual(3);
    expect(fake.loads[1]).not.toBe(fake.loads[0]);

    await act(async () =>
      fireEvent.click(screen.getByRole("button", { name: "Önceki MilkDrop görseli" })),
    );
    await waitFor(() => expect(visualizer.loadPreset).toHaveBeenCalledTimes(3));
    expect(fake.loads[2]).toBe(fake.loads[0]);

    // Kendiliğinden değiştirme kapatılabilir (hatırlanır).
    const auto = screen.getByRole("checkbox", { name: /kendiliğinden değiştir/ });
    expect(auto).toBeChecked();
    fireEvent.click(auto);
    expect(auto).not.toBeChecked();
    expect(window.localStorage.getItem("lyraska.milkdrop.auto")).toBe("0");
  });

  it("açılamayan görselde sonrakine geçilir ve neden bildirilir", async () => {
    fake.folder = { ...FOLDER, presets: FOLDER.presets.slice(0, 2) };
    fake.loadFails = new Set([FOLDER.presets[0]!.path]);
    // İlk seçim hep ilk görsel olsun.
    vi.spyOn(Math, "random").mockReturnValue(0);
    render(<Harness gallery />);
    await waitFor(() => expect(fake.loads).toEqual(FOLDER.presets.slice(0, 2).map((p) => p.path)));
    await waitFor(() => expect(fake.visualizers[0]!.loadPreset).toHaveBeenCalledTimes(1));
    fireEvent.click(screen.getByRole("button", { name: /MilkDrop/ }));
    const section = await screen.findByRole("group", { name: "MilkDrop görselleri" });
    // Sade hâliyle çalan görsel (gölgelendiricisi atılmış) belirtilir.
    expect(section).toHaveTextContent("bulut sade");
    expect(section).toHaveTextContent("Gölgelendiricisi çevrilemedi, sade hâliyle çalıyor.");
    // Nedeni de kısa bir not olarak görünür (çekirdeğin `shaderError`'ı).
    expect(section).toHaveTextContent("Neden: bükme: gölgelendirici çevrilemedi");
    expect(section).toHaveTextContent(
      "Görsel açılamadı, sonrakine geçildi: Görsel açılamadı (bozuk): MilkDrop görseli değil",
    );
    // Açılamayan görsel bu oturumda bir daha denenmez (Sonraki de onu seçmez).
    await act(async () =>
      fireEvent.click(screen.getByRole("button", { name: "Sonraki MilkDrop görseli" })),
    );
    await waitFor(() => expect(fake.loads).toHaveLength(3));
    expect(fake.loads[2]).toBe(FOLDER.presets[1]!.path);
    vi.restoreAllMocks();
  });

  it("çalarken kapanan görsel atlananlara girer, kalıcıdır; yeniden denenebilir", async () => {
    fake.folder = { ...FOLDER, presets: FOLDER.presets.slice(0, 2) };
    // Önceki açılışta "ayna" çalarken program kapandı (işaret kaldı).
    window.localStorage.setItem(PENDING_KEY, FOLDER.presets[0]!.path);
    vi.spyOn(Math, "random").mockReturnValue(0);
    const first = render(<Harness gallery />);
    await waitFor(() => expect(fake.visualizers[0]?.loadPreset).toHaveBeenCalledTimes(1));
    expect(fake.loads).toEqual([FOLDER.presets[1]!.path]);
    expect(JSON.parse(window.localStorage.getItem(SKIP_KEY)!)).toEqual([FOLDER.presets[0]!.path]);
    fireEvent.click(screen.getByRole("button", { name: /MilkDrop/ }));
    const section = await screen.findByRole("group", { name: "MilkDrop görselleri" });
    expect(section).toHaveTextContent(
      '"ayna" önceki açılışta çalarken program kapandı; atlananlara eklendi.',
    );
    expect(section).toHaveTextContent("1 görsel atlandı");
    // Çalan görselin işareti çaldığı sürece durur (yalnızca 2 sn değil).
    for (let i = 0; i < 400; i++) act(() => fake.tick?.(null, 1 / 60));
    expect(window.localStorage.getItem(PENDING_KEY)).toBe(FOLDER.presets[1]!.path);
    // Sahneden çıkınca silinir (programı düzgün kapatmak görseli suçlamaz).
    first.unmount();
    expect(window.localStorage.getItem(PENDING_KEY)).toBeNull();

    // Yeni açılış: atlanan yine seçilmez.
    fake.loads = [];
    fake.visualizers = [];
    render(<Harness gallery />);
    await waitFor(() => expect(fake.visualizers[0]?.loadPreset).toHaveBeenCalledTimes(1));
    expect(fake.loads).toEqual([FOLDER.presets[1]!.path]);
    fireEvent.click(screen.getByRole("button", { name: /MilkDrop/ }));
    await act(async () =>
      fireEvent.click(screen.getByRole("button", { name: "Atlanan görselleri yeniden dene" })),
    );
    expect(window.localStorage.getItem(SKIP_KEY)).toBeNull();
    await act(async () =>
      fireEvent.click(screen.getByRole("button", { name: "Sonraki MilkDrop görseli" })),
    );
    await waitFor(() => expect(fake.loads).toHaveLength(2));
    expect(fake.loads[1]).toBe(FOLDER.presets[0]!.path);
    vi.restoreAllMocks();
  });

  it("sayfa kapanırken çalan görselin işareti silinir", async () => {
    fake.folder = FOLDER;
    render(<Harness />);
    await waitFor(() => expect(fake.visualizers[0]?.loadPreset).toHaveBeenCalledTimes(1));
    expect(window.localStorage.getItem(PENDING_KEY)).toBe(fake.loads[0]);
    act(() => {
      window.dispatchEvent(new Event("pagehide"));
    });
    expect(window.localStorage.getItem(PENDING_KEY)).toBeNull();
  });

  it("bütün görseller atlandıysa hiçbiri açılmaz, neden yazılır", async () => {
    fake.folder = { ...FOLDER, presets: FOLDER.presets.slice(0, 2) };
    window.localStorage.setItem(
      SKIP_KEY,
      JSON.stringify(FOLDER.presets.slice(0, 2).map((p) => p.path)),
    );
    render(<Harness gallery />);
    fireEvent.click(await screen.findByRole("button", { name: /MilkDrop/ }));
    const section = await screen.findByRole("group", { name: "MilkDrop görselleri" });
    await waitFor(() =>
      expect(section).toHaveTextContent("Bu klasördeki görsellerin hepsi atlandı"),
    );
    expect(fake.loads).toEqual([]);
  });

  it("çizerken hata veren görsel bırakılır, sonrakine harmanlamadan geçilir", async () => {
    fake.folder = FOLDER;
    vi.spyOn(Math, "random").mockReturnValue(0);
    render(<Harness gallery />);
    const visualizer = await waitFor(() => {
      const v = fake.visualizers[0];
      expect(v?.loadPreset).toHaveBeenCalledTimes(1);
      return v!;
    });
    fake.renderThrows = 1;
    act(() => fake.tick?.(null, 1 / 60));
    await waitFor(() => expect(visualizer.loadPreset).toHaveBeenCalledTimes(2));
    expect(fake.loads[1]).not.toBe(fake.loads[0]);
    // Hatalı görsel karışmasın: yeni görsel harmanlamadan gelir.
    expect(visualizer.loadPreset.mock.calls[1]![1]).toBe(0);
    fireEvent.click(screen.getByRole("button", { name: /MilkDrop/ }));
    expect(await screen.findByRole("group", { name: "MilkDrop görselleri" })).toHaveTextContent(
      "çizilirken hata verdi",
    );
    vi.restoreAllMocks();
  });

  it("görsel açıldıktan sonraki 10 sn içinde bağlam kaybolursa görsel kalıcı atlanır", async () => {
    fake.folder = FOLDER;
    let clock = 1000;
    vi.spyOn(performance, "now").mockImplementation(() => clock);
    vi.spyOn(Math, "random").mockReturnValue(0);
    useRebuildTimer();
    render(<Harness gallery />);
    await waitFor(() => expect(fake.visualizers[0]?.loadPreset).toHaveBeenCalledTimes(1));
    const first = fake.loads[0]!;
    act(() => fake.tick?.(null, 1 / 60));
    // 4 sn sonra ekran kartı sıfırlandı (ör. gölgelendiricideki uzun döngü: Windows TDR).
    clock += 4000;
    loseContext();
    // Yeniden kurulumda aynı görsel değil, sonraki açılır; suçlanan görsel kalıcı atlanır.
    await waitFor(() => expect(fake.visualizers[1]?.loadPreset).toHaveBeenCalled());
    expect(fake.loads[fake.loads.length - 1]).not.toBe(first);
    expect(JSON.parse(window.localStorage.getItem(SKIP_KEY)!)).toEqual([first]);
    fireEvent.click(screen.getByRole("button", { name: /MilkDrop/ }));
    expect(await screen.findByRole("group", { name: "MilkDrop görselleri" })).toHaveTextContent(
      "ekran kartı",
    );
    // 10 sn'den sonraki kayıp görseli suçlamaz.
    const second = fake.loads[fake.loads.length - 1]!;
    act(() => fake.tick?.(null, 1 / 60));
    clock += 11_000;
    loseContext();
    await waitFor(() => expect(fake.visualizers[2]?.loadPreset).toHaveBeenCalled());
    expect(fake.loads[fake.loads.length - 1]).toBe(second);
    expect(JSON.parse(window.localStorage.getItem(SKIP_KEY)!)).toEqual([first]);
    vi.restoreAllMocks();
  });

  it("açılırken Butterchurn'ün tuvali kaybolursa görsel atlanır", async () => {
    fake.folder = FOLDER;
    vi.spyOn(Math, "random").mockReturnValue(0);
    render(<Harness />);
    await waitFor(() => expect(fake.visualizers[0]?.loadPreset).toHaveBeenCalledTimes(1));
    const first = fake.loads[0]!;
    act(() => {
      fake.visualizers[0]!.internalCanvas.dispatchEvent(new Event("webglcontextlost"));
    });
    expect(JSON.parse(window.localStorage.getItem(SKIP_KEY)!)).toEqual([first]);
    vi.restoreAllMocks();
  });

  it("bağlam kaybında en çok üç kez yeniden kurulur; temiz bir kare sayacı sıfırlar", async () => {
    fake.folder = FOLDER;
    // Görsel suçlanmasın: her kayıp açılıştan 10 sn'den sonra.
    let clock = 0;
    vi.spyOn(performance, "now").mockImplementation(() => (clock += 20_000));
    useRebuildTimer();
    render(<Harness />);
    const canvas = await waitFor(() => {
      const found = document.querySelector<HTMLCanvasElement>(".milkdrop-scene__canvas");
      expect(found).not.toBeNull();
      return found!;
    });
    const loseAndRestore = async (clean: boolean) => {
      const count = fake.visualizers.length;
      loseContext();
      await waitFor(() => expect(fake.visualizers.length).toBe(count + 1));
      if (clean) {
        await waitFor(() => expect(fake.visualizers[count]!.loadPreset).toHaveBeenCalled());
        act(() => fake.tick?.(null, 1 / 60));
      }
    };
    await waitFor(() => expect(fake.visualizers[0]?.loadPreset).toHaveBeenCalled());
    // Arada temiz kareler olunca kayıp sayısı birikmez.
    for (let i = 0; i < 5; i++) await loseAndRestore(true);
    expect(canvas).not.toHaveAttribute("hidden");
    // Art arda dört kayıp (arada kare yok): sahne bırakılır.
    for (let i = 0; i < 3; i++) await loseAndRestore(false);
    loseContext();
    expect(await screen.findByText(/çizmeyi bıraktı/)).toBeInTheDocument();
    // Hiçbir görsel suçlanmadı.
    expect(window.localStorage.getItem(SKIP_KEY)).toBeNull();
    vi.restoreAllMocks();
  });

  it("WebGL2 açılamazsa sahne yerine açıklama görünür", async () => {
    fake.folder = FOLDER;
    fake.webgl = false;
    render(<Harness />);
    expect(await screen.findByText(/WebGL2 açılamadı/)).toBeInTheDocument();
    expect(document.querySelector(".milkdrop-scene__canvas")).toHaveAttribute("hidden");
    expect(fake.visualizers).toHaveLength(0);
  });

  it("yazılımsal ekran kartında görünen tuval boyut sınırını alır", async () => {
    // Yazılımsal WebGL'de Butterchurn'ün boyu küçük sınırla ölçülmeli (`fitCanvas` →
    // `isSoftwareGl`), yoksa tam çözünürlükte işlemcide çizilir.
    fake.folder = FOLDER;
    fake.software = true;
    render(<Harness />);
    await waitFor(() => expect(fake.visualizers[0]?.loadPreset).toHaveBeenCalledTimes(1));
    const canvas = document.querySelector<HTMLCanvasElement>(".milkdrop-scene__canvas")!;
    expect(canvas.dataset.gpuCaveat).toBe("software");
  });

  it("animasyonları azalt açıksa sahne çalışmaz, kısa açıklama görünür", async () => {
    fake.folder = FOLDER;
    vi.stubGlobal("matchMedia", (query: string) => ({
      matches: query.includes("reduce"),
      addEventListener: () => undefined,
      removeEventListener: () => undefined,
    }));
    render(<Harness />);
    expect(await screen.findByText(/animasyonları azalt/)).toBeInTheDocument();
    expect(document.querySelector(".milkdrop-scene__canvas")).toBeNull();
    expect(fake.visualizers).toHaveLength(0);
  });
});

describe("MilkDrop denetimleri (galeri)", () => {
  it("görsel yokken Önceki/Sonraki kapalı; Klasör seç açık", () => {
    const controls = {
      library: { folder: null, presets: [], truncated: false, error: null },
      loading: false,
      request: null,
      currentName: null,
      simplified: false,
      shaderNote: null,
      notice: null,
      skippedCount: 0,
      retrySkipped: vi.fn(),
      auto: true,
      setAuto: vi.fn(),
      chooseFolder: vi.fn(async () => undefined),
      next: vi.fn(),
      previous: vi.fn(),
      advance: vi.fn(),
      loaded: vi.fn(),
      failed: vi.fn(),
    } satisfies MilkdropControls;
    render(
      <SceneGallery
        scene="milkdrop"
        onChoose={() => undefined}
        presets={{ looks: {}, presets: [] } as unknown as ScenePresetControls}
        milkdrop={controls}
      />,
    );
    fireEvent.click(screen.getByRole("button", { name: /MilkDrop/ }));
    expect(screen.getByText("Klasör seçilmedi")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Sonraki MilkDrop görseli" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Önceki MilkDrop görseli" })).toBeDisabled();
    fireEvent.click(screen.getByRole("button", { name: "MilkDrop görsellerinin klasörünü seç" }));
    expect(controls.chooseFolder).toHaveBeenCalledTimes(1);
  });
});
