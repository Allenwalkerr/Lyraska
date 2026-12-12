import { useCallback, useEffect, useRef, useState } from "react";
import type { ButterchurnVisualizer } from "butterchurn";
import type { MilkdropControls } from "../hooks/useMilkdrop";
import { displayLeadSecs, useVisualFeed } from "../hooks/useVisualFeed";
import {
  getVisualWaveform,
  loadMilkdropPreset,
  type MilkdropPreset,
  type VisualFrame,
} from "../lib/backend";
import { describeError } from "../lib/errorReporting";
import { fitCanvas, getWebGl2, gpuName, reportSceneProblem } from "../lib/gl";
import {
  SCHEDULE_START,
  audioLevels,
  blameContextLoss,
  restartSchedule,
  stepSchedule,
  writePending,
} from "../lib/milkdrop";
import { brokenShaders, resetShaders } from "../lib/milkdropShaders";
import { usePrefersReducedMotion } from "../lib/usePrefersReducedMotion";

const SCENE_NAME = "MilkDrop";
/** Ekran kartı bağlamı art arda (arada temiz kare olmadan) en fazla bu kadar kez yeniden kurulur. */
const MAX_REBUILDS = 3;

export interface MilkDropSceneProps {
  playing: boolean;
  controls: MilkdropControls;
}

/**
 * MilkDrop sahnesi: kullanıcının kendi `.milk` görsellerini Butterchurn ile çizer. Lyraska hazır
 * görsel içermez.
 *
 * Güvenlik:
 * - Butterchurn kendi, **görünmeyen** tuvaline çizer (OffscreenCanvas; DOM'da değil) ve her karede
 *   görünen 2D tuvale kopyalar: görüntü olduğu gibi gösterilir.
 * - Preset denklemleri yalnızca WebAssembly'ye derlenir (`onlyUseWASM`); JavaScript olarak
 *   çalıştırılmaz (CSP'de `'unsafe-eval'` yok). Gölgelendiricileri çekirdek GLSL'e çevirir;
 *   ekran kartında derlenemeyen olursa varsayılanla değiştirilir (`milkdropShaders.ts`).
 * - "Animasyonları azalt" açıksa sahne çalışmaz, kısa bir açıklama görünür.
 */
export function MilkDropScene({ playing, controls }: MilkDropSceneProps) {
  const reducedMotion = usePrefersReducedMotion();
  if (reducedMotion) {
    return (
      <div className="milkdrop-scene">
        <div className="milkdrop-scene__message" role="status">
          <p>
            İşletim sisteminizde “animasyonları azalt” açık. MilkDrop görselleri hızlı ve önceden
            bilinmeyen hareketler içerdiği için bu sahne çalışmıyor; galeriden sakin bir sahne
            seçebilirsiniz.
          </p>
        </div>
      </div>
    );
  }
  if (controls.library.presets.length === 0) return <MilkDropEmpty controls={controls} />;
  return <MilkDropCanvas playing={playing} controls={controls} />;
}

/** Klasör seçilmedi ya da klasörde görsel yok. */
function MilkDropEmpty({ controls }: { controls: MilkdropControls }) {
  const { library, loading, notice } = controls;
  const text = loading
    ? "Görseller okunuyor…"
    : library.error
      ? `Seçilen klasör okunamadı: ${library.error}`
      : library.folder
        ? "Seçilen klasörde .milk dosyası yok."
        : "MilkDrop görsellerinizin (.milk) bulunduğu klasörü seçin.";
  return (
    <div className="milkdrop-scene">
      <div className="milkdrop-scene__message">
        <p role="status">{text}</p>
        {notice && notice !== library.error && <p>{notice}</p>}
        <button
          type="button"
          className="glass-button"
          disabled={loading}
          onClick={() => void controls.chooseFolder()}
        >
          Klasör seç
        </button>
        <p className="milkdrop-scene__note">
          Lyraska hazır görsel içermez: kendi .milk dosyalarınızı seçersiniz. Dosyalar kopyalanmaz,
          yalnızca klasörün yeri hatırlanır.
        </p>
      </div>
    </div>
  );
}

interface Engine {
  visualizer: ButterchurnVisualizer;
  width: number;
  height: number;
  /** Bir görsel açıldı mı (açılmadan Butterchurn çizemez). */
  hasPreset: boolean;
  wave: Uint8Array | null;
  waveInFlight: boolean;
  /** Çalan görselin yolu ve isteğinin sırası (donma işareti ve hata bildirimi için). */
  currentPath: string | null;
  currentSerial: number;
  /**
   * Açılan ya da yeni açılmış görsel ve anı (`performance.now`): bu arada bağlam kaybolursa
   * (ekran kartı sıfırlandı) görsel suçlanır.
   */
  suspect: { serial: number; path: string; since: number } | null;
  lost: boolean;
}

/** Butterchurn; çizim her karede `useVisualFeed` ile. */
function MilkDropCanvas({ playing, controls }: Required<MilkDropSceneProps>) {
  /** Görüntünün gösterildiği tuval (2D; Butterchurn her karede buraya kopyalar). */
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const engine = useRef<Engine | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const [generation, setGeneration] = useState(0);
  const [ready, setReady] = useState(0);
  const rebuilds = useRef(0);
  const schedule = useRef(SCHEDULE_START);
  const controlsRef = useRef(controls);
  const loadChain = useRef<Promise<void>>(Promise.resolve());

  useEffect(() => {
    controlsRef.current = controls;
  }, [controls]);

  // Program düzgün kapanırken çalan görsel suçlanmasın: donma işareti silinir. (İşaret yalnızca
  // program bir görsel çalarken zorla kapandıysa kalır; bkz. `lib/milkdrop.ts`.)
  useEffect(() => {
    const clear = () => writePending(null);
    window.addEventListener("pagehide", clear);
    window.addEventListener("beforeunload", clear);
    return () => {
      window.removeEventListener("pagehide", clear);
      window.removeEventListener("beforeunload", clear);
    };
  }, []);

  // Kurulum: görünmeyen tuvalde Butterchurn, görüntü görünen 2D tuvale kopyalanır.
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    let disposed = false;
    let created: Engine | null = null;
    const fail = (problem: string, message: string) => {
      canvas.dataset.webgl = "off";
      reportSceneProblem(canvas, SCENE_NAME, problem);
      setFailure(message);
    };
    // Ekran kartı denetimi ayrı, görünmeyen bir tuvalde (görünen tuval 2D): WebGL2 var mı, ekran
    // kartının adı ve yazılımsal mı (`fitCanvas` küçük boy sınırını alır). Bağlam hemen bırakılır.
    const probe = document.createElement("canvas");
    const gl = getWebGl2(probe);
    if (!gl) {
      fail(
        "WebGL2 açılamadı",
        "Ekran kartı bu sahneyi çizemiyor (WebGL2 açılamadı). Başka bir sahne seçebilirsiniz.",
      );
      return;
    }
    canvas.dataset.gpu = gpuName(gl);
    if (probe.dataset.gpuCaveat) canvas.dataset.gpuCaveat = probe.dataset.gpuCaveat;
    else delete canvas.dataset.gpuCaveat;
    gl.getExtension("WEBGL_lose_context")?.loseContext();
    // Görsel açılırken ya da yeni açılmışken bağlam kaybolduysa (ekran kartı sıfırlandı; ör.
    // gölgelendiricideki uzun döngü) görsel kalıcı atlanır: yeniden kurulum onu bir daha açmaz.
    const blame = () => {
      const suspect = created?.suspect;
      if (!created || !suspect) return;
      created.suspect = null;
      if (blameContextLoss(suspect.since, performance.now())) {
        controlsRef.current.failed(
          suspect.serial,
          "ekran kartı bu görseli çizerken durdu (bağlam kayboldu); atlananlara eklendi",
          suspect.path,
        );
      }
    };
    const onRestored = () => {
      if (disposed) return;
      rebuilds.current += 1;
      if (rebuilds.current > MAX_REBUILDS) {
        fail("bağlam defalarca kayboldu", "Ekran kartı MilkDrop sahnesini çizmeyi bıraktı.");
        return;
      }
      setGeneration((g) => g + 1);
    };

    let internal: HTMLCanvasElement | OffscreenCanvas | null = null;
    const onInternalLost = (event: Event) => {
      event.preventDefault();
      blame();
      if (created) created.lost = true;
      // Butterchurn'ün durumu geri gelmez: kısa bir süre sonra baştan kurulur.
      window.setTimeout(onRestored, 1000);
    };

    import("butterchurn")
      .then(({ default: butterchurn }) => {
        if (disposed) return;
        const { width, height } = fitCanvas(canvas);
        // Butterchurn her karede görünen 2D tuvale kopyalar.
        const visualizer = butterchurn.createVisualizer(null, canvas, {
          width,
          height,
          pixelRatio: 1,
          textureRatio: 1,
          // Preset denklemleri yalnızca WebAssembly'ye derlenir: JS (`new Function`) yolu kapalı.
          onlyUseWASM: true,
        });
        internal = visualizer.internalCanvas;
        internal.addEventListener("webglcontextlost", onInternalLost);
        created = {
          visualizer,
          width,
          height,
          hasPreset: false,
          wave: null,
          waveInFlight: false,
          currentPath: null,
          currentSerial: 0,
          suspect: null,
          lost: false,
        };
        engine.current = created;
        canvas.dataset.webgl = "on";
        delete canvas.dataset.webglError;
        setFailure(null);
        setReady((r) => r + 1);
      })
      .catch((error: unknown) => {
        if (!disposed) {
          fail(describeError(error), "MilkDrop sahnesi açılamadı; hata günlüğe yazıldı.");
        }
      });

    return () => {
      disposed = true;
      internal?.removeEventListener("webglcontextlost", onInternalLost);
      if (created) {
        // Sahneden çıkınca çalan görsel yok: donma işareti silinir.
        writePending(null);
        try {
          // Ekran kartı kaynakları hemen bırakılsın (bağlam zaten kayıpsa uzantı yoktur).
          created.visualizer.loseGLContext();
        } catch {
          /* Bağlam zaten kayıp: bırakılacak bir şey yok. */
        }
      }
      engine.current = null;
    };
  }, [generation]);

  // İstenen görseli aç: istekler sırayla işlenir, yenisi gelmişse eskisi atlanır.
  const request = controls.request;
  useEffect(() => {
    if (!request || ready === 0) return;
    const run = async () => {
      const current = engine.current;
      if (!current || current.lost || controlsRef.current.request?.serial !== request.serial) {
        return;
      }
      let preset: MilkdropPreset;
      try {
        preset = await loadMilkdropPreset(request.entry.path);
        if (engine.current !== current) return;
        // Donma işareti: bu görsel çalarken (ya da açılırken) program zorla kapanırsa bir sonraki
        // açılışta atlanır. İşaret görsel çaldığı sürece durur.
        writePending(request.entry.path);
        current.suspect = {
          serial: request.serial,
          path: request.entry.path,
          since: performance.now(),
        };
        await current.visualizer.loadPreset(
          preset.preset,
          current.hasPreset ? request.blendSeconds : 0,
        );
      } catch (error) {
        // Açılamadı: işaret hâlâ çalan görsele döner.
        writePending(current.hasPreset ? current.currentPath : null);
        // Sahne bu arada yeniden kurulduysa ya da bağlam kaybolduysa açılamaması görselin suçu
        // değil (kayıp ayrıca değerlendirildi); yeni kurulum açar.
        if (engine.current === current && !current.lost) {
          current.suspect = null;
          controlsRef.current.failed(request.serial, describeError(error));
        }
        return;
      }
      // Çevrilen gölgelendirici ekran kartında derlenemediyse Butterchurn'ün varsayılanı kullanılır
      // (yoksa görüntü kararırdı); görsel sade hâliyle çalar.
      const broken = brokenShaders(current.visualizer);
      if (broken !== "unknown" && broken.length > 0) resetShaders(current.visualizer, broken);
      const gpuBroken = broken !== "unknown" && broken.length > 0;
      const simplified = preset.simplified || gpuBroken;
      const note =
        preset.shaderError ??
        (gpuBroken
          ? `${broken.map((s) => (s === "warp" ? "bükme" : "birleştirme")).join(", ")}: ` +
            "ekran kartında derlenemedi"
          : null);
      if (current.lost) return;
      current.hasPreset = true;
      current.currentPath = request.entry.path;
      current.currentSerial = request.serial;
      // Süre açılış bitince yeniden başlar: ilk kareler de gölgelendiriciyi çalıştırır.
      current.suspect = {
        serial: request.serial,
        path: request.entry.path,
        since: performance.now(),
      };
      schedule.current = restartSchedule(schedule.current);
      if (canvasRef.current) {
        canvasRef.current.dataset.preset = preset.name;
        canvasRef.current.dataset.shaders =
          broken === "unknown" ? "unknown" : broken.length > 0 ? "reset" : "ok";
      }
      controlsRef.current.loaded(request.serial, preset.name, simplified, note);
    };
    loadChain.current = loadChain.current.then(run, run);
  }, [request, ready]);

  const onTick = useCallback((frame: VisualFrame | null, dt: number) => {
    const current = engine.current;
    if (!current || !current.hasPreset || current.lost) return;
    // Ham dalga biçimi: istek sürerken bir önceki kullanılır; çalmıyorken sessizlik.
    if (!frame) {
      current.wave = null;
    } else if (!current.waveInFlight) {
      current.waveInFlight = true;
      getVisualWaveform(displayLeadSecs())
        .then((bytes) => {
          current.wave = bytes;
        })
        .catch(() => {
          current.wave = null;
        })
        .finally(() => {
          current.waveInFlight = false;
        });
    }
    const canvas = canvasRef.current;
    if (!canvas) return;
    const { width, height } = fitCanvas(canvas);
    if (width !== current.width || height !== current.height) {
      current.visualizer.setRendererSize(width, height, { pixelRatio: 1, textureRatio: 1 });
      current.width = width;
      current.height = height;
    }
    // Butterchurn `elapsedTime` 0 ise kendi saatine döner: en az küçük bir adım verilir.
    const step = Math.min(0.25, Math.max(1 / 240, dt));
    try {
      current.visualizer.render({ audioLevels: audioLevels(current.wave), elapsedTime: step });
    } catch (error) {
      // Görselin denklemi çizerken hata verdi (ör. WebAssembly tuzağı): görsel bırakılır, bu
      // oturumda bir daha seçilmez; sonraki harmanlamadan gelir (hatalı görsel karışmasın).
      // Görüntü o zamana kadar son karede kalır.
      current.hasPreset = false;
      current.currentPath = null;
      writePending(null);
      controlsRef.current.failed(
        current.currentSerial,
        `çizilirken hata verdi (${describeError(error)})`,
      );
      return;
    }
    // Butterchurn kareyi görünen tuvale kopyaladı. Temiz bir kare: bağlam kaybı sayacı baştan.
    rebuilds.current = 0;
    const next = stepSchedule(schedule.current, frame, dt, controlsRef.current.auto);
    schedule.current = next.state;
    if (next.reason) controlsRef.current.advance();
  }, []);
  useVisualFeed(playing, onTick);

  const name = controls.currentName;
  return (
    <div className="milkdrop-scene">
      <canvas
        ref={canvasRef}
        className="milkdrop-scene__canvas"
        hidden={failure !== null}
        role="img"
        aria-label={name ? `MilkDrop görseli: ${name}` : "MilkDrop görseli"}
      />
      {failure && (
        <div className="milkdrop-scene__message" role="status">
          <p>{failure}</p>
        </div>
      )}
    </div>
  );
}
