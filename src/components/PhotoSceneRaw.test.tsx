import { act, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { VisualFrame } from "../lib/backend";
import type { Animation } from "../lib/animatedImage";

/** "Kendi resmin"in hareketli arka planı: kareler olduğu gibi bir 2D tuvale çizilir. */
const fake = vi.hoisted(() => ({
  source: null as unknown,
  tick: null as ((frame: VisualFrame | null, dt: number) => void) | null,
  drawn: [] as unknown[],
}));

vi.mock("../hooks/useBackgroundSource", () => ({
  useBackgroundSource: () => fake.source,
}));

vi.mock("../hooks/useVisualFeed", () => ({
  useVisualFeed: (_playing: boolean, onTick: (frame: VisualFrame | null, dt: number) => void) => {
    fake.tick = onTick;
  },
}));

vi.mock("../lib/gl", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../lib/gl")>();
  return {
    ...actual,
    fitCanvas: (canvas: HTMLCanvasElement) => {
      canvas.width = 320;
      canvas.height = 180;
      return { width: 320, height: 180, pixel: 1 };
    },
  };
});

import { PhotoScene } from "./PhotoScene";

const FRAMES = [{ id: "kare 1" }, { id: "kare 2" }] as unknown as ImageBitmap[];
const ANIMATION: Animation = {
  frames: FRAMES,
  durations: [100, 100],
  repetitions: Infinity,
  width: 64,
  height: 36,
};

/** 2D bağlam: çizilen kareleri kaydeder, diğer her şey boş. */
function fakeContext(): CanvasRenderingContext2D {
  return new Proxy(
    {},
    {
      get: (_target, key) =>
        key === "drawImage" ? (image: unknown) => fake.drawn.push(image) : () => undefined,
      set: () => true,
    },
  ) as CanvasRenderingContext2D;
}

beforeEach(() => {
  fake.source = { kind: "animated", animation: ANIMATION, still: "blob:ilk-kare" };
  fake.tick = null;
  fake.drawn = [];
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockImplementation(((kind: string) =>
    kind === "2d" ? fakeContext() : null) as never);
});

afterEach(() => {
  vi.restoreAllMocks();
});

describe("Kendi resmin: hareketli arka plan", () => {
  it("hareketli resim kareleriyle oynar", () => {
    const { container } = render(<PhotoScene playing image="data:image/gif;base64,AA==" />);
    const motion = container.querySelector<HTMLCanvasElement>(".photo-scene__motion");
    expect(motion).not.toBeNull();
    expect(motion!.dataset.frames).toBe("2");
    expect(container.querySelector("img.photo-scene__image")).toBeNull();
    act(() => fake.tick?.(null, 1 / 60));
    expect(fake.drawn).toEqual([FRAMES[0]]);
    // Çalarken ikinci kareye geçer.
    act(() => fake.tick?.(null, 0.12));
    expect(fake.drawn).toEqual([FRAMES[0], FRAMES[1]]);
  });

  it("çalmıyorken kare ilerlemez", () => {
    render(<PhotoScene playing={false} image="data:image/gif;base64,AA==" />);
    act(() => fake.tick?.(null, 1 / 60));
    act(() => fake.tick?.(null, 0.5));
    expect(fake.drawn).toEqual([FRAMES[0]]);
  });
});
