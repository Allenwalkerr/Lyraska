import { useCallback, useEffect, useRef, useState } from "react";
import type { VisualFrame } from "../lib/backend";
import { NO_DRUM, drumPreviewEnabled, drumReaction, type DrumReaction } from "../lib/drumPreview";
import { HIGHWAY_AT_REST, stepHighway, type HighwayInput, type HighwayState } from "../lib/highway";
import { createHighwayRenderer, type HighwayRenderer } from "../lib/highwayRenderer";
import { bandEnergies } from "../lib/sky";
import { usePrefersReducedMotion } from "../lib/usePrefersReducedMotion";
import { useVisualFeed } from "../hooks/useVisualFeed";

export interface HighwaySceneProps {
  playing: boolean;
  /** Epilepsi güvenli modu: parlaklık yarı hızla değişir, yol iki kat hızlanmaz. */
  safe?: boolean;
}

/**
 * "Gece otoyolu" sahnesi: ufukta şehir ışıkları olan boş bir yolda gece sürüşü.
 * Şerit çizgileri vuruşlarla, sokak lambaları ölçü başlarıyla geçer; ufuk
 * parıltısı müziğin enerjisiyle güçlenir, rengi bölüme göre değişir. Droptan
 * önce parıltı ufka çekilir, drop'ta yükselir ve yol hızlanır. Ekran kartında
 * (WebGL2) çizilir; WebGL2 yoksa durgun bir görüntü kalır.
 */
export function HighwayScene({ playing, safe = false }: HighwaySceneProps) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const renderer = useRef<HighwayRenderer | null>(null);
  const road = useRef<HighwayState>(HIGHWAY_AT_REST);
  const reducedMotion = usePrefersReducedMotion();
  // Davulun örnek tepkisi (geliştirme bayrağı; açılışta bir kez okunur).
  const [drumPreview] = useState(drumPreviewEnabled);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const created = createHighwayRenderer(canvas);
    renderer.current = created;
    canvas.dataset.webgl = created ? "on" : "off";
    return () => {
      created?.dispose();
      renderer.current = null;
    };
  }, []);

  // Her ekran karesinde yol ilerletilip doğrudan çizilir; React yeniden çizim yapmaz.
  const onTick = useCallback(
    (frame: VisualFrame | null, dt: number) => {
      road.current = stepHighway(
        road.current,
        frame
          ? highwayInput(
              frame,
              drumReaction(frame.director, { enabled: drumPreview, safe, reducedMotion }),
            )
          : null,
        dt,
        reducedMotion,
        safe,
      );
      renderer.current?.draw(road.current);
    },
    [reducedMotion, safe, drumPreview],
  );
  useVisualFeed(playing, onTick);

  return (
    <div className="sky-scene">
      <canvas
        ref={canvasRef}
        className="sky-scene__canvas highway-scene__canvas"
        role="img"
        aria-label="Gece otoyolu: vuruşlarla akan yol, ölçü başlarında geçen sokak lambaları ve ufukta şehir ışıkları"
      />
    </div>
  );
}

/**
 * Görsel verinin yolun kullandığı kısmı. `drum`: davulun örnek tepkisi (geliştirme bayrağı
 * kapalıyken sıfır).
 */
export function highwayInput(frame: VisualFrame, drum: DrumReaction = NO_DRUM): HighwayInput {
  const d = frame.director;
  return {
    energies: bandEnergies(frame.bands),
    beat: frame.beat ? { bpm: frame.beat.bpm, phase: frame.beat.phase } : null,
    director: d
      ? {
          mood: d.atmosphere.mood,
          theme: d.atmosphere.theme,
          // Ölçü belirsizse (ör. tanınmayan bir aksak ölçü) lambalar ölçü başına kilitlenmez.
          barPhase: d.rhythm.barsConfident ? d.rhythm.barPhase : null,
          anticipation: d.rhythm.anticipation,
          release: d.rhythm.release,
          motion: d.texture.motion,
          kick: drum.kick,
          snare: drum.snare,
        }
      : null,
  };
}
