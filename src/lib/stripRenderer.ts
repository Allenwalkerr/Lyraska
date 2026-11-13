/**
 * WebGL2 şerit taslaklarının çizicisi: saydam tuval (camın ve sahnenin üstünde ışık olarak toplanır),
 * tek tam tuval üçgeni, iki veri dokusu (enerji ve renk) ve `stripLight.ts`'in durumu.
 */
import { linkFullscreenProgram } from "./gl";
import { parseHexColor } from "./sky";
import { DROP_EFFECTS, energyAt, type DropEffect, type StripDetail } from "./stripDraft";
import {
  dropUniforms,
  energyTexels,
  paletteTexels,
  STRIP_MAX_CUTS,
  STRIP_TEXELS,
  type Rgb,
  type StripLight,
} from "./stripLight";
import { STRIP_SHADERS, type GlStripStyle } from "./stripShaders";

const UNIFORMS = [
  "uRes",
  "uTrack",
  "uDpr",
  "uTime",
  "uHead",
  "uGlow",
  "uPulse",
  "uWobble",
  "uBurst",
  "uBurstAge",
  "uBurstX",
  "uBurstStrong",
  "uBurstKind",
  "uDropIn",
  "uDropInStrong",
  "uTension",
  "uTensionX",
  "uDuration",
  "uHot",
  "uDropNormal",
  "uDropStrong",
  "uCool",
  "uArc",
  "uSpark",
  "uSafe",
  "uEnergy",
  "uPalette",
  "uDrops",
  "uDropCount",
  "uCuts",
  "uCutCount",
] as const;

type UniformName = (typeof UNIFORMS)[number];

/** Şeridin tuvaldeki yeri (cihaz pikseli; y alttan). */
export interface TrackRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface StripRenderer {
  setData(detail: StripDetail, colors: StripColors): void;
  draw(light: StripLight, track: TrackRect, dpr: number, safe: boolean, burst: DropEffect): void;
  dispose(): void;
}

const THEME_FALLBACK: { low: Rgb; high: Rgb } = { low: [0.27, 0.94, 0.65], high: [0.49, 0.36, 1] };

/** Şeridin renkleri; hepsi :root'tan (`global.css`). */
export interface StripColors {
  /** Gece göğünün dört bölüm teması (`--sky-theme-N-low/high`). */
  themes: { low: Rgb; high: Rgb }[];
  hot: Rgb;
  dropNormal: Rgb;
  dropStrong: Rgb;
  cool: Rgb;
  arc: Rgb;
  spark: Rgb;
}

export function readStripColors(): StripColors {
  const style = getComputedStyle(document.documentElement);
  const color = (name: string, fallback: Rgb) =>
    parseHexColor(style.getPropertyValue(name), fallback);
  return {
    themes: [0, 1, 2, 3].map((i) => ({
      low: color(`--sky-theme-${i}-low`, THEME_FALLBACK.low),
      high: color(`--sky-theme-${i}-high`, THEME_FALLBACK.high),
    })),
    hot: color("--strip-hot", [1, 0.97, 0.93]),
    dropNormal: color("--accent", [1, 0.71, 0.3]),
    dropStrong: color("--strip-drop-strong", [1, 0.42, 0.66]),
    cool: color("--strip-cool", [0.36, 0.42, 0.78]),
    arc: color("--strip-arc", [0.55, 0.7, 1]),
    spark: color("--strip-spark", [1, 0.86, 0.6]),
  };
}

/** Saydam WebGL2 bağlamı (premultiplied alfa); açılamazsa `null`. */
export function stripContext(canvas: HTMLCanvasElement): WebGL2RenderingContext | null {
  try {
    return canvas.getContext("webgl2", {
      alpha: true,
      premultipliedAlpha: true,
      antialias: false,
      depth: false,
      stencil: false,
    });
  } catch {
    return null;
  }
}

/** Çiziciyi kurar; gölgelendirici derlenemezse hata fırlatır. */
export function createStripRenderer(
  gl: WebGL2RenderingContext,
  style: GlStripStyle,
): StripRenderer {
  const program = linkFullscreenProgram(gl, STRIP_SHADERS[style]);
  const loc = {} as Record<UniformName, WebGLUniformLocation | null>;
  for (const name of UNIFORMS) loc[name] = gl.getUniformLocation(program, name);
  const vao = gl.createVertexArray();
  const makeTexture = () => {
    const tex = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    return tex;
  };
  const energyTex = makeTexture();
  const paletteTex = makeTexture();
  let drops = dropUniforms([]);
  let cuts = new Float32Array(STRIP_MAX_CUTS);
  let cutCount = 0;
  let duration = 1;
  let palette: StripColors | null = null;

  return {
    setData(detail, colors) {
      gl.bindTexture(gl.TEXTURE_2D, energyTex);
      gl.texImage2D(
        gl.TEXTURE_2D,
        0,
        gl.RGBA,
        STRIP_TEXELS,
        1,
        0,
        gl.RGBA,
        gl.UNSIGNED_BYTE,
        energyTexels(detail.energy, detail.drops, energyAt),
      );
      gl.bindTexture(gl.TEXTURE_2D, paletteTex);
      gl.texImage2D(
        gl.TEXTURE_2D,
        0,
        gl.RGBA,
        STRIP_TEXELS,
        2,
        0,
        gl.RGBA,
        gl.UNSIGNED_BYTE,
        paletteTexels(detail.sections, colors.themes),
      );
      drops = dropUniforms(detail.drops);
      duration = detail.durationSecs;
      palette = colors;
      cuts = new Float32Array(STRIP_MAX_CUTS);
      const starts = detail.sections.slice(1).map((s) => s.x);
      cutCount = Math.min(STRIP_MAX_CUTS, starts.length);
      starts.slice(0, cutCount).forEach((x, i) => (cuts[i] = x));
    },
    draw(light, track, dpr, safe, burst) {
      const { width, height } = gl.canvas as HTMLCanvasElement;
      gl.viewport(0, 0, width, height);
      gl.clearColor(0, 0, 0, 0);
      gl.clear(gl.COLOR_BUFFER_BIT);
      gl.useProgram(program);
      gl.bindVertexArray(vao);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, energyTex);
      gl.uniform1i(loc.uEnergy, 0);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, paletteTex);
      gl.uniform1i(loc.uPalette, 1);
      gl.uniform2f(loc.uRes, width, height);
      gl.uniform4f(loc.uTrack, track.x, track.y, track.width, track.height);
      gl.uniform1f(loc.uDpr, dpr);
      gl.uniform1f(loc.uTime, light.time);
      gl.uniform1f(loc.uHead, light.head);
      gl.uniform1f(loc.uGlow, light.glow);
      gl.uniform1f(loc.uPulse, light.pulse);
      gl.uniform1f(loc.uWobble, light.wobble);
      gl.uniform1f(loc.uBurst, light.burst);
      gl.uniform1f(loc.uBurstAge, light.burstAge);
      gl.uniform1f(loc.uBurstX, light.burstX);
      gl.uniform1f(loc.uBurstStrong, light.burstStrong);
      gl.uniform1f(
        loc.uBurstKind,
        DROP_EFFECTS.findIndex((e) => e.id === burst),
      );
      gl.uniform1f(loc.uDropIn, light.dropIn);
      gl.uniform1f(loc.uDropInStrong, light.dropInStrong);
      gl.uniform1f(loc.uTension, light.tension);
      gl.uniform1f(loc.uTensionX, light.tensionX);
      gl.uniform1f(loc.uDuration, duration);
      if (palette) {
        gl.uniform3f(loc.uHot, ...palette.hot);
        gl.uniform3f(loc.uDropNormal, ...palette.dropNormal);
        gl.uniform3f(loc.uDropStrong, ...palette.dropStrong);
        gl.uniform3f(loc.uCool, ...palette.cool);
        gl.uniform3f(loc.uArc, ...palette.arc);
        gl.uniform3f(loc.uSpark, ...palette.spark);
      }
      gl.uniform1f(loc.uSafe, safe ? 1 : 0);
      gl.uniform4fv(loc.uDrops, drops.data);
      gl.uniform1i(loc.uDropCount, drops.count);
      gl.uniform1fv(loc.uCuts, cuts);
      gl.uniform1i(loc.uCutCount, cutCount);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    },
    dispose() {
      gl.deleteProgram(program);
      gl.deleteTexture(energyTex);
      gl.deleteTexture(paletteTex);
      gl.deleteVertexArray(vao);
    },
  };
}
