import { describe, expect, it } from "vitest";
import { describeActionError, describeClickProbe, describeMainThread } from "./clickProbe.mjs";

/** @param {string} type @param {boolean} onButton @param {boolean} [cinema] @param {string} [target] */
const ev = (type, onButton, cinema = false, target = "BUTTON.hw-button") => ({
  type,
  target,
  onButton,
  cinema,
});

const base = {
  armed: true,
  events: [],
  buttonConnected: true,
  sameButton: true,
  dialogOpened: false,
  frames: 12,
  navigations: 0,
};

describe("describeClickProbe", () => {
  it("işleyici çalışmadıysa click'in düğmeye ulaştığını ayrıca söyler", () => {
    const events = ["pointerdown", "mousedown", "pointerup", "mouseup", "click"].map((t) =>
      ev(t, true),
    );
    expect(describeClickProbe({ ...base, events })).toBe(
      "click düğmeye ulaştı ama işleyici pencereyi açmadı · olaylar: pointerdown→düğme, " +
        "mousedown→düğme, pointerup→düğme, mouseup→düğme, click→düğme · sonra 12 kare",
    );
  });

  it("bırakma başka öğeye giderse click'in nereye gittiğini yazar", () => {
    const events = [
      ev("pointerdown", true, true),
      ev("mousedown", true),
      ev("pointerup", false, false, "DIV.photo-scene"),
      ev("mouseup", false, false, "DIV.photo-scene"),
      ev("click", false, false, "DIV.photo-scene"),
    ];
    const text = describeClickProbe({ ...base, events });
    expect(text).toMatch(/^click düğmeye değil başka öğeye gitti/);
    expect(text).toContain("pointerdown→düğme (sinema)");
    expect(text).toContain("click→DIV.photo-scene");
  });

  it("basılan düğüm belgeden çıktıysa yeniden kurulduğunu söyler", () => {
    const events = [ev("pointerdown", true), ev("mousedown", true)];
    expect(describeClickProbe({ ...base, events, buttonConnected: false })).toMatch(
      /^düğme tıklama sırasında yeniden kuruldu/,
    );
    expect(describeClickProbe({ ...base, events, sameButton: false })).toMatch(
      /^düğme tıklama sırasında yeniden kuruldu/,
    );
  });

  it("hiç olay yoksa bunu söyler", () => {
    expect(describeClickProbe({ ...base, frames: 0 })).toBe(
      "sayfaya hiç fare olayı ulaşmadı · olaylar: yok · sonra 0 kare",
    );
  });

  it("sayfa yeniden yüklendiyse olaylardan önce onu söyler", () => {
    expect(describeClickProbe({ ...base, navigations: 1 })).toMatch(/^sayfa tıklama sırasında/);
    expect(describeClickProbe({ ...base, armed: false })).toMatch(/^sayfa tıklama sırasında/);
  });

  it("pencere açıldıysa başarı yazar", () => {
    const events = [ev("click", true)];
    expect(describeClickProbe({ ...base, events, dialogOpened: true })).toMatch(
      /^click düğmeye ulaştı, pencere açıldı/,
    );
  });
});

describe("describeActionError", () => {
  // Playwright'ın zaman aşımı iletisinin biçimi (playwright-core 1.5x: ilk satır, "Call log:", girintili adımlar).
  const hoverTimeout = [
    "TimeoutError: locator.hover: Timeout 30000ms exceeded.",
    "Call log:",
    "  - waiting for getByRole('button', { name: 'Resim seç…' })",
    '    - locator resolved to <button type="button" class="photo-choose">Resim seç…</button>',
    "  - attempting hover action",
    "    2 × waiting for element to be visible, enabled and stable",
    "      - element is not stable",
    "    - retrying hover action",
    "    - waiting 20ms",
    "    2 × waiting for element to be visible, enabled and stable",
    "      - element is not stable",
    "    - retrying hover action",
    "      - waiting 100ms",
    "    57 × waiting for element to be visible, enabled and stable",
    "       - element is not stable",
    "     - retrying hover action",
    "       - waiting 500ms",
    "",
  ].join("\n");

  it("Playwright'ın neyi beklediğini atmaz: ilk satır ve son adımlar iletide", () => {
    const text = describeActionError(new Error(hoverTimeout));
    expect(text).toContain("Timeout 30000ms exceeded");
    expect(text).toContain("57 × waiting for element to be visible, enabled and stable");
    expect(text).toContain("element is not stable");
  });

  it("örtü varsa onu da yazar", () => {
    const text = describeActionError(
      "TimeoutError: locator.hover: Timeout 30000ms exceeded.\nCall log:\n  - attempting hover action\n" +
        '    - <canvas class="photo-bars"></canvas> intercepts pointer events\n    - retrying hover action\n',
    );
    expect(text).toContain("intercepts pointer events");
  });

  it("uzun kayıt kısalır: ilk satır ve son 8 adım, arası atlandığı yazılarak", () => {
    const lines = Array.from({ length: 40 }, (_, i) => `    - adım ${i}`);
    const text = describeActionError(`TimeoutError: x\nCall log:\n${lines.join("\n")}`);
    expect(text).toContain("adım 39");
    expect(text).toContain("adım 32");
    expect(text).not.toContain("adım 31 ");
    expect(text).toContain("32 adım atlandı");
    expect(text.split(" · ")[0]).toBe("TimeoutError: x");
  });

  it("Playwright'ın renk kodları iletiye girmez", () => {
    const text = describeActionError(
      "TimeoutError: x\nCall log:\n\u001b[2m    2 × waiting for element to be visible and stable\u001b[22m\n" +
        "\u001b[2m      - element is not stable\u001b[22m\n",
    );
    expect(text).toBe(
      "TimeoutError: x · 2 × waiting for element to be visible and stable · element is not stable",
    );
  });

  it("kayıt yoksa yalnızca ilk satır", () => {
    expect(describeActionError(new Error("Hata: bir şey"))).toBe("Error: Hata: bir şey");
  });
});

describe("describeMainThread", () => {
  const at = (seconds, task, script = 0, layout = 0, style = 0) => ({
    Timestamp: seconds,
    TaskDuration: task,
    ScriptDuration: script,
    LayoutDuration: layout,
    RecalcStyleDuration: style,
  });

  it("geçen süreyi, ana iş parçacığının dolu payını ve en büyük kalemi yazar", () => {
    const text = describeMainThread(at(10, 1), at(15, 5.5, 0.5, 3, 1), [900, 120, 2500]);
    expect(text).toBe(
      "ana iş parçacığı 5000 ms'nin 4500 ms'si dolu (%90; betik 500, yerleşim 3000, stil 1000 ms) · " +
        "uzun görev 3 (en uzun 2500 ms, toplam 3520 ms)",
    );
  });

  it("ana iş parçacığı boşken bekleme başka yerde (ekran kartı, süreçler arası) diye yazılır", () => {
    const text = describeMainThread(at(0, 0), at(8, 0.4), []);
    expect(text).toContain("8000 ms'nin 400 ms'si dolu (%5");
    expect(text).toContain("bekleme ana iş parçacığı dışında");
    expect(text).toContain("uzun görev yok");
  });

  it("ölçüm yoksa söyler", () => {
    expect(describeMainThread(null, at(1, 1), [])).toBe("ana iş parçacığı ölçülemedi");
    expect(describeMainThread(at(1, 1), at(1, 1), [])).toBe("ana iş parçacığı ölçülemedi");
  });
});
