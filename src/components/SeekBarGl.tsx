/**
 * WebGL2 şerit görünümleri (D neon, E 3B dalga, F yıldız tozu, G aurora; Ayarlar → Şarkı haritası şeridi,
 * drop efektiyle). Sarma, ipucu ve erişilebilirlik `SeekBar`'da kalır; bu bileşen yalnızca
 * çizer (`aria-hidden`, fareyi geçirir). Hareketin ve ışığın kaynağı Görsel Yönetmen'in notu
 * (`VisualFrame.director.rhythm`) ve şarkı haritasıdır; parlaklık `stripLight.ts`'ten. WebGL2
 * açılamazsa ya da bağlamı düşerse (geri gelene kadar) Klasik şerit çizilir.
 */
import { useCallback, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { useVisualFeed } from "../hooks/useVisualFeed";
import type { VisualFrame } from "../lib/backend";
import { reportSceneProblem } from "../lib/gl";
import { energyAt, type DropEffect, type StripDetail } from "../lib/stripDraft";
import { dockKick, initialStripLight, stepStripLight, type StripLight } from "../lib/stripLight";
import {
  createStripRenderer,
  readStripColors,
  stripContext,
  type StripRenderer,
} from "../lib/stripRenderer";
import { GL_STRIP_NAMES, type GlStripStyle } from "../lib/stripShaders";

/** Tuvalin şeritten taşan payları (CSS pikseli): üstte ışık ve kıvılcımlar, yanlarda hâle. */
export const GL_OVERFLOW = { top: 180, side: 18, bottom: 8 };

export interface SeekBarGlProps {
  style: GlStripStyle;
  detail: StripDetail;
  ratio: number;
  playing: boolean;
  safe: boolean;
  /** "Animasyonları azalt" ya da duraklatılmış: akış durur. */
  still: boolean;
  /** Drop efekti (Ayarlar). */
  drop: DropEffect;
  /** WebGL2 yoksa çizilecek şerit. */
  fallback: ReactNode;
}

interface Live {
  detail: StripDetail;
  ratio: number;
  safe: boolean;
  still: boolean;
  drop: DropEffect;
}

/** Bir kare: ışığı ilerletir, tuvali boyutlar ve çizer; yeni ışık durumunu döndürür. */
function drawFrame(
  canvas: HTMLCanvasElement,
  r: StripRenderer,
  prev: StripLight,
  p: Live,
  dt: number,
  frame: VisualFrame | null,
): StripLight {
  const light = stepStripLight(prev, {
    dt,
    head: p.ratio,
    durationSecs: p.detail.durationSecs,
    drops: p.detail.drops,
    energyAtHead: energyAt(p.detail.energy, p.ratio),
    rhythm: frame?.director?.rhythm ?? null,
    safe: p.safe,
    still: p.still,
  });
  const dpr = Math.min(window.devicePixelRatio || 1, 2);
  const cssW = canvas.clientWidth;
  const cssH = canvas.clientHeight;
  const w = Math.max(1, Math.round(cssW * dpr));
  const h = Math.max(1, Math.round(cssH * dpr));
  if (canvas.width !== w || canvas.height !== h) {
    canvas.width = w;
    canvas.height = h;
  }
  const s = w / Math.max(1, cssW);
  r.draw(
    light,
    {
      x: GL_OVERFLOW.side * s,
      y: GL_OVERFLOW.bottom * s,
      width: (cssW - 2 * GL_OVERFLOW.side) * s,
      height: (cssH - GL_OVERFLOW.top - GL_OVERFLOW.bottom) * s,
    },
    s,
    p.safe,
    p.drop,
  );
  return light;
}

export function SeekBarGl({
  style,
  detail,
  ratio,
  playing,
  safe,
  still,
  drop,
  fallback,
}: SeekBarGlProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const renderer = useRef<StripRenderer | null>(null);
  const light = useRef<StripLight>(initialStripLight(ratio));
  const live = useRef<Live>({ detail, ratio, safe, still, drop });
  const drawMs = useRef(0);
  const [failed, setFailed] = useState(false);
  // Ekran kartı bağlamı düştü (sürücü sıfırlandı, bellek baskısı): geri gelene kadar yedek şerit çizilir.
  const [lost, setLost] = useState(false);

  useLayoutEffect(() => {
    live.current = { detail, ratio, safe, still, drop };
  });

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const gl = stripContext(canvas);
    if (!gl) {
      queueMicrotask(() => setFailed(true));
      return;
    }
    /** Çiziciyi kurar; olmazsa nedeni bildirir ve yedek şeride düşer. */
    const setup = (): StripRenderer | null => {
      try {
        const r = createStripRenderer(gl, style);
        r.setData(live.current.detail, readStripColors());
        renderer.current = r;
        canvas.dataset.webgl = "on";
        return r;
      } catch (error) {
        reportSceneProblem(canvas, `Şerit (${GL_STRIP_NAMES[style]})`, String(error));
        queueMicrotask(() => setFailed(true));
        return null;
      }
    };
    if (!setup()) return;
    const onLost = (event: Event) => {
      // Varsayılan davranışı engellemek tarayıcıya bağlamı geri getirmesini söyler.
      event.preventDefault();
      renderer.current = null;
      canvas.dataset.webgl = "lost";
      setLost(true);
    };
    const onRestored = () => {
      // Eski bağlamın programı ve dokuları geçersizdir: çizici baştan kurulur.
      if (setup()) setLost(false);
    };
    canvas.addEventListener("webglcontextlost", onLost);
    canvas.addEventListener("webglcontextrestored", onRestored);
    // Yalnızca geliştirmede: n kare çizip ekran kartının bitirmesini bekler, kare başına ms döner.
    const w = window as unknown as { __stripBench?: (n?: number) => number | null };
    if (import.meta.env.DEV) {
      w.__stripBench = (n = 60) => {
        const r = renderer.current;
        if (!r) return null;
        const t0 = performance.now();
        const pixel = new Uint8Array(4);
        for (let i = 0; i < n; i++) {
          drawFrame(canvas, r, light.current, live.current, 0, null);
          // Bir pikseli okumak ekran kartının o kareyi bitirmesini bekletir.
          gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixel);
        }
        return (performance.now() - t0) / n;
      };
    }
    return () => {
      canvas.removeEventListener("webglcontextlost", onLost);
      canvas.removeEventListener("webglcontextrestored", onRestored);
      renderer.current?.dispose();
      renderer.current = null;
      delete w.__stripBench;
      // Dock darbesi yarıda kalmasın.
      const dock = canvas.closest<HTMLElement>(".dock");
      if (dock) dock.style.translate = "";
      // Başka görünüme geçince ekran kartının belleği hemen bırakılsın.
      gl.getExtension("WEBGL_lose_context")?.loseContext();
    };
  }, [style]);

  useEffect(() => {
    renderer.current?.setData(detail, readStripColors());
  }, [detail]);

  const onTick = useCallback((frame: VisualFrame | null, dt: number) => {
    const r = renderer.current;
    const canvas = canvasRef.current;
    if (!r || !canvas) return;
    const t0 = performance.now();
    light.current = drawFrame(canvas, r, light.current, live.current, dt, frame);
    drawMs.current = drawMs.current * 0.95 + (performance.now() - t0) * 0.05;
    canvas.dataset.frameMs = drawMs.current.toFixed(2);
    // Denetim için ışığın durumu (check:scenes drop'un geçtiğini görür).
    canvas.dataset.burst = light.current.burst.toFixed(3);
    canvas.dataset.glow = light.current.glow.toFixed(3);
    // Drop anında Dock'a küçük, sönümlü bir darbe (yalnızca varsayılan modda; bkz. `dockKick`).
    const dock = canvas.closest<HTMLElement>(".dock");
    if (dock) {
      const kick = dockKick(light.current);
      dock.style.translate = kick === 0 ? "" : `0 ${kick.toFixed(2)}px`;
    }
  }, []);
  useVisualFeed(playing, onTick);

  if (failed) return <>{fallback}</>;
  return (
    <>
      {/* Bağlam düşünce tuval yerinde kalır (geri gelme olayını alsın), yedek şerit üstte çizilir. */}
      <div className={`songmap strip-gl strip-gl--${style}${lost ? " is-lost" : ""}`} aria-hidden>
        <canvas ref={canvasRef} className="strip-gl__canvas" data-style={style} />
      </div>
      {lost ? <div className="strip-gl__fallback">{fallback}</div> : null}
    </>
  );
}
