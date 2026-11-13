import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { CrossfeedControls } from "../hooks/useCrossfeed";
import type { EqualizerControls } from "../hooks/useEqualizer";
import type { HeadphoneControls } from "../hooks/useHeadphone";
import type { ParametricControls } from "../hooks/useParametric";
import { NO_HEADPHONE, NO_HEADPHONE_PACKAGE } from "../lib/backend";
import { DEFAULT_CROSSFEED, previewCrossfeedState } from "../lib/crossfeed";
import { EQ_BANDS_HZ, previewEqState } from "../lib/eq";
import { DEFAULT_PARAMETRIC, previewParametricState } from "../lib/parametric";
import { CrossfeedStrip } from "./CrossfeedStrip";
import { EqualizerPanel } from "./EqualizerPanel";
import { ParametricEq } from "./ParametricEq";

afterEach(cleanup);

const css = readFileSync(resolve(__dirname, "../styles/global.css"), "utf8");

const eqSettings = {
  enabled: true,
  gainsDb: EQ_BANDS_HZ.map(() => 0),
  bassDb: 0,
  smallSpeaker: false,
  bassDepth: 0,
  bassPunch: 0,
};

function equalizer(error: string | null): EqualizerControls {
  return {
    settings: eqSettings,
    state: previewEqState(eqSettings),
    active: false,
    error,
    setGain: vi.fn(),
    setEnabled: vi.fn(),
    setBass: vi.fn(),
    setSmallSpeaker: vi.fn(),
    setBassDepth: vi.fn(),
    setBassPunch: vi.fn(),
    reset: vi.fn(),
  } as unknown as EqualizerControls;
}

function headphone(error: string | null): HeadphoneControls {
  return {
    state: NO_HEADPHONE,
    active: false,
    busy: false,
    error,
    importProfile: vi.fn(async () => undefined),
    setEnabled: vi.fn(async () => undefined),
    clear: vi.fn(async () => undefined),
    pkg: NO_HEADPHONE_PACKAGE,
    notice: null,
    installPackage: vi.fn(async () => undefined),
    uninstallPackage: vi.fn(async () => undefined),
    search: vi.fn(async () => ({ presets: [], truncated: false })),
    applyPreset: vi.fn(async () => undefined),
  };
}

function parametric(error: string | null): ParametricControls {
  return {
    settings: DEFAULT_PARAMETRIC,
    state: previewParametricState(DEFAULT_PARAMETRIC),
    active: false,
    comparing: false,
    busy: false,
    error,
    update: vi.fn(),
    setCompare: vi.fn(),
    importFile: vi.fn(async () => undefined),
    exportFile: vi.fn(async () => undefined),
    reset: vi.fn(),
  };
}

function crossfeed(error: string | null): CrossfeedControls {
  return {
    settings: DEFAULT_CROSSFEED,
    state: previewCrossfeedState(DEFAULT_CROSSFEED),
    active: false,
    error,
    update: vi.fn(),
  };
}

const live = (el: HTMLElement) => el.closest('[role="alert"],[role="status"],[aria-live]');

describe("ARY-07: hata ve uyarılar ekran okuyucuya duyurulur", () => {
  it("parametrik ekolayzerin hatası role=alert içinde", () => {
    render(<ParametricEq parametric={parametric("3. satır okunamadı")} />);
    expect(live(screen.getByText("3. satır okunamadı"))?.getAttribute("role")).toBe("alert");
  });

  it("crossfeed hatası role=alert içinde", () => {
    render(<CrossfeedStrip crossfeed={crossfeed("Crossfeed uygulanamadı")} />);
    expect(live(screen.getByText("Crossfeed uygulanamadı"))?.getAttribute("role")).toBe("alert");
  });

  it("kulaklık hatası ve grafik ekolayzer hatası role=alert içinde", () => {
    render(
      <EqualizerPanel
        equalizer={equalizer("Ekolayzer uygulanamadı")}
        headphone={headphone("Profil okunamadı")}
      />,
    );
    expect(live(screen.getByText("Profil okunamadı"))?.getAttribute("role")).toBe("alert");
    expect(live(screen.getByText("Ekolayzer uygulanamadı"))?.getAttribute("role")).toBe("alert");
  });

  it("bit-perfect uyarıları role=status içinde", () => {
    render(<ParametricEq parametric={parametric(null)} bypassed />);
    render(<EqualizerPanel equalizer={equalizer(null)} bypassed />);
    const notices = screen.getAllByText(/Bit-perfect açık/);
    expect(notices).toHaveLength(2);
    for (const n of notices) expect(live(n)?.getAttribute("role")).toBe("status");
  });
});

// ---------- Kontrast (ARY-08) ----------

type Rgb = [number, number, number];
type Rgba = [number, number, number, number];

/** `:root` içindeki bildirimden değer (örn. `--scale-ink: #9ea7ad`). */
function rootVar(name: string): string {
  const start = css.indexOf(":root {");
  const root = css.slice(start, css.indexOf("\n}", start));
  const match = new RegExp(`${name}:\\s*([^;]+);`).exec(root);
  if (!match) throw new Error(`${name} :root'ta yok`);
  return match[1]!.trim();
}

function rgba(value: string): Rgba {
  const hex = /^#([0-9a-f]{6})$/i.exec(value);
  if (hex) {
    const n = parseInt(hex[1]!, 16);
    return [(n >> 16) & 255, (n >> 8) & 255, n & 255, 1];
  }
  const m = /^rgba?\(([^)]+)\)$/.exec(value);
  if (!m) throw new Error(`renk okunamadı: ${value}`);
  const p = m[1]!.split(",").map((s) => parseFloat(s));
  return [p[0]!, p[1]!, p[2]!, p[3] ?? 1];
}

/** Saydam rengi zeminin üstüne karıştırır (tarayıcı gibi, sRGB'de). */
function over(top: Rgba, ground: Rgb): Rgb {
  return [0, 1, 2].map((i) => top[i]! * top[3] + ground[i]! * (1 - top[3])) as Rgb;
}

function luminance([r, g, b]: Rgb): number {
  const lin = (c: number) => {
    const s = c / 255;
    return s <= 0.04045 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
  };
  return 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b);
}

function ratio(a: Rgb, b: Rgb): number {
  const [x, y] = [luminance(a), luminance(b)];
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
}

/** Pano zemininin altındaki en zor sahne pikselleri: en koyu (--bg) ve kuzey ışığı yeşili. */
const SCENES: Rgb[] = [
  [2, 4, 11],
  [0x46, 0xf0, 0xa6],
];

function ruleBody(selector: string): string {
  const start = css.indexOf(`\n${selector} {`);
  if (start < 0) throw new Error(`${selector} kuralı yok`);
  return css.slice(start, css.indexOf("}", start));
}

describe("ARY-08: dB ölçeği ve bant çizgileri okunur", () => {
  const board = rgba(rootVar("--glass-strong"));

  it("dB ölçeği metni 4,5:1 (AA) sağlar", () => {
    expect(ruleBody(".eq__scale span")).toContain("var(--scale-ink)");
    const ink = rgba(rootVar("--scale-ink"));
    expect(ink[3]).toBe(1);
    for (const scene of SCENES) {
      expect(ratio([ink[0], ink[1], ink[2]], over(board, scene))).toBeGreaterThanOrEqual(4.5);
    }
  });

  it("seçili olmayan bant çizgisi 3:1 (WCAG 1.4.11) sağlar", () => {
    expect(ruleBody(".peq__band-line")).toContain("var(--band-line)");
    const line = rgba(rootVar("--band-line"));
    for (const scene of SCENES) {
      const ground = over(board, scene);
      expect(ratio(over(line, ground), ground)).toBeGreaterThanOrEqual(3);
    }
  });
});

describe("ARY-18: tanımsız --glass kalmadı", () => {
  it("her var(--glass...) başvurusu :root'ta tanımlı", () => {
    const names = new Set([...css.matchAll(/var\((--glass[\w-]*)\)/g)].map((m) => m[1]!));
    expect(names.size).toBeGreaterThan(0);
    for (const name of names) expect(() => rootVar(name), name).not.toThrow();
  });

  it("iki pano zemini tanımlı bir cam değişkeni kullanır", () => {
    expect(ruleBody(".eq__board")).toContain("var(--glass-strong)");
    expect(ruleBody(".peq__board")).toContain("var(--glass-strong)");
  });
});
