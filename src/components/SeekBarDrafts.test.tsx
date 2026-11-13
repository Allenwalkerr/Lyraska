import { describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { SeekBar } from "./SeekBar";
import { stripDetail, type StripStyle } from "../lib/stripDraft";
import { timelineLayout } from "../lib/timeline";
import { confidentDrops } from "../lib/songMap";

const map = {
  sections: [
    { start: 0, end: 40, energy: 0.2, label: 0 },
    { start: 40, end: 120, energy: 0.9, label: 1 },
    { start: 120, end: 160, energy: 0.5, label: 2 },
    { start: 160, end: 240, energy: 0.95, label: 1 },
  ],
  // 100. saniyedeki aday zayıf: hiçbir taslakta çizilmez.
  drops: [40, 100, 160, 200],
  dropConfidence: [0.97, 0.3, 0.7, 0.62],
  energy: Array.from({ length: 240 }, (_, t) => (t < 40 ? 0.2 : 0.85)),
  downbeats: Array.from({ length: 120 }, (_, i) => i * 2),
  meterConfidence: 0.9,
};
const layout = timelineLayout({
  durationSecs: 240,
  sections: map.sections,
  programDrops: confidentDrops(map),
  markedDrops: [],
})!;
const detail = stripDetail(map, 240)!;

function strip(style: StripStyle, { calm = false, position = 80, onSeek = vi.fn() } = {}) {
  return render(
    <SeekBar
      positionSecs={position}
      durationSecs={240}
      disabled={false}
      onSeek={onSeek}
      layout={layout}
      draft={{ style, detail }}
      calm={calm}
    />,
  );
}

const DROP_SELECTOR: Record<"a" | "b" | "c", string> = {
  a: ".draft-a__drop",
  b: ".draft-b__drop",
  c: ".draft-c__drop",
};

describe("şerit taslakları", () => {
  it("bayrak yoksa (klasik) bugünkü şerit çizilir", () => {
    const { container } = strip("klasik");
    expect(container.querySelector(".draft")).toBeNull();
    expect(container.querySelectorAll(".songmap__layer--future .songmap__drop")).toHaveLength(0);
    expect(container.querySelectorAll(".songmap__drop")).toHaveLength(3);
    expect(screen.getAllByText("DROP").length).toBeGreaterThan(0);
  });

  for (const style of ["a", "b", "c"] as const) {
    describe(`taslak ${style.toUpperCase()}`, () => {
      it("yalnızca gösterilen droplar çizilir, güçlüsü ayrı; 'DROP' yazısı yok", () => {
        const { container } = strip(style);
        // Her katmanda (soluk + parlak) 3 drop: zayıf aday yok.
        const past = container.querySelectorAll(`.draft__past ${DROP_SELECTOR[style]}`);
        expect(past).toHaveLength(3);
        expect(
          container.querySelectorAll(`.draft__past ${DROP_SELECTOR[style]}--strong`),
        ).toHaveLength(1);
        expect(screen.queryByText("DROP")).not.toBeInTheDocument();
      });

      it("sürgü erişilebilirliği ve sarma aynen çalışır", () => {
        const onSeek = vi.fn();
        const { container } = strip(style, { onSeek });
        const slider = screen.getByRole("slider", { name: "Şarkıda konum" });
        expect(slider).toHaveAttribute("tabindex", "0");
        expect(slider).toHaveAttribute("aria-valuetext", "01:20 / 04:00");
        expect(container.querySelector(".draft")).toHaveAttribute("aria-hidden");
        slider.getBoundingClientRect = () =>
          ({ left: 0, width: 400, top: 0, height: 20, right: 400, bottom: 20 }) as DOMRect;
        fireEvent.pointerDown(slider, { button: 0, clientX: 100, pointerId: 1 });
        fireEvent.pointerUp(slider, { button: 0, clientX: 100, pointerId: 1 });
        expect(onSeek).toHaveBeenCalledWith(60);
      });

      it("ipucu süreden sonra bölümü ve yakındaki dropu söyler", () => {
        strip(style);
        const slider = screen.getByRole("slider");
        slider.getBoundingClientRect = () =>
          ({ left: 0, width: 2400, top: 0, height: 20, right: 2400, bottom: 20 }) as DOMRect;
        fireEvent.pointerMove(slider, { clientX: 401 });
        expect(screen.getByText(/güçlü drop/)).toBeInTheDocument();
      });
    });
  }

  it("sakin modda hiçbir şey kendiliğinden hareket etmez (parıltı, titreşim, ışıldama yok)", () => {
    // Ölçü başının hemen ardı: sakin değilken tel titrer.
    const lively = strip("b", { position: 30.01 });
    expect(lively.container.querySelector(".draft-b__vibration")).not.toBeNull();
    expect(lively.container.querySelector(".draft-b__drop.is-next")).not.toBeNull();
    lively.unmount();
    for (const style of ["a", "b", "c"] as const) {
      const { container, unmount } = strip(style, { calm: true, position: 30.01 });
      expect(container.querySelector(".draft-a__shimmer")).toBeNull();
      expect(container.querySelector(".draft-b__vibration")).toBeNull();
      expect(container.querySelector(".is-next")).toBeNull();
      expect(container.querySelector(".draft-c__phrase")).toBeNull();
      unmount();
    }
  });
});

describe("WebGL2 şeritleri (D–G)", () => {
  // jsdom'da WebGL2 yok: bileşen Klasik şeride düşer; sarma ve erişilebilirlik aynen çalışmalı.
  for (const style of ["d", "e", "f", "g"] as const) {
    it(`${style.toUpperCase()}: WebGL2 yokken Klasik şerit, sürgü ve fareyle sarma çalışır`, async () => {
      const onSeek = vi.fn();
      const { container } = strip(style, { onSeek });
      // Yedek, bir sonraki mikro görevde devreye girer.
      await act(async () => {
        await Promise.resolve();
      });
      expect(container.querySelector(".seekbar--gl")).not.toBeNull();
      expect(container.querySelectorAll(".songmap__section").length).toBeGreaterThan(0);
      expect(container.querySelector(".strip-gl__canvas")).toBeNull();
      const slider = screen.getByRole("slider", { name: "Şarkıda konum" });
      expect(slider).toHaveAttribute("tabindex", "0");
      expect(slider).toHaveAttribute("aria-valuetext", "01:20 / 04:00");
      slider.getBoundingClientRect = () =>
        ({ left: 0, width: 400, top: 0, height: 20, right: 400, bottom: 20 }) as DOMRect;
      fireEvent.pointerDown(slider, { button: 0, clientX: 300, pointerId: 1 });
      fireEvent.pointerUp(slider, { button: 0, clientX: 300, pointerId: 1 });
      expect(onSeek).toHaveBeenCalledWith(180);
    });
  }
});
