import { act, fireEvent, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { VisualFrame } from "../lib/backend";

/**
 * "Kendi resmin"in resim ölçümü bir kez yapılır: resim önbellekten hemen gelince (`complete`) ölçüm
 * başlar; sonradan gelen `load` olayı aynı resim için ölçümü baştan başlatmamalı. Ölçüm ayrı iş
 * parçacığında sırayla yapılır: ikinci istek birincinin bitmesini bekler, birincinin sonucu da
 * atılır (süre iki katı; CI'da sahne denetiminin 180 sn'lik beklemesine yaklaştıran nedenlerden).
 */
const fake = vi.hoisted(() => ({
  tick: null as ((frame: VisualFrame | null, dt: number) => void) | null,
  stills: 0,
  now: 0,
}));

vi.mock("../hooks/useBackgroundSource", () => ({
  useBackgroundSource: () => ({ kind: "still", url: "blob:resim" }),
}));

vi.mock("../hooks/useVisualFeed", () => ({
  displayLeadSecs: () => 1 / 60,
  useVisualFeed: (_playing: boolean, onTick: (frame: VisualFrame | null, dt: number) => void) => {
    fake.tick = onTick;
  },
}));

vi.mock("../lib/photoMeasure", () => ({
  measureStill: () => {
    fake.stills += 1;
    return new Promise(() => undefined);
  },
  measureFrames: () => ({
    add: () => undefined,
    cancel: () => undefined,
    finish: () => new Promise(() => undefined),
  }),
}));

import { PhotoScene } from "./PhotoScene";

/** 2D bağlam: piksel okuması boyuna göre dolu, diğer her şey boş. */
function fakeContext(): CanvasRenderingContext2D {
  return new Proxy(
    {},
    {
      get: (_target, key) => {
        if (key === "getImageData") {
          return (_x: number, _y: number, w: number, h: number) => ({
            data: new Uint8ClampedArray(w * h * 4).fill(90),
          });
        }
        if (key === "createLinearGradient" || key === "createRadialGradient") {
          return () => ({ addColorStop: () => undefined });
        }
        return () => undefined;
      },
      set: () => true,
    },
  ) as CanvasRenderingContext2D;
}

beforeEach(() => {
  fake.tick = null;
  fake.stills = 0;
  fake.now = 0;
  vi.spyOn(performance, "now").mockImplementation(() => fake.now);
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockImplementation(((kind: string) =>
    kind === "2d" ? fakeContext() : null) as never);
  vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(320);
  vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(180);
  // Resim önbellekten hemen gelmiş: bağlanırken tamam.
  vi.spyOn(HTMLImageElement.prototype, "complete", "get").mockReturnValue(true);
  vi.spyOn(HTMLImageElement.prototype, "naturalWidth", "get").mockReturnValue(64);
  vi.spyOn(HTMLImageElement.prototype, "naturalHeight", "get").mockReturnValue(36);
});

afterEach(() => {
  vi.restoreAllMocks();
});

describe("Kendi resmin: resmin ölçümü", () => {
  it("önbellekten gelen resim bir kez ölçülür; sonraki load olayı yeniden ölçtürmez", () => {
    const { container } = render(<PhotoScene playing image="data:image/png;base64,AA==" />);
    const tick = (ms: number) => {
      fake.now += ms;
      act(() => fake.tick?.(null, ms / 1000));
    };
    // Boy oturur (300 ms), ölçüm başlar.
    tick(16);
    tick(400);
    expect(fake.stills).toBe(1);
    // Tarayıcı `load` olayını sonra gönderir: aynı resim, ölçüm sürüyor.
    fireEvent.load(container.querySelector("img.photo-scene__image")!);
    tick(16);
    tick(400);
    expect(fake.stills).toBe(1);
  });
});
