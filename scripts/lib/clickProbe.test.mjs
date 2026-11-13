import { describe, expect, it } from "vitest";
import { describeClickProbe } from "./clickProbe.mjs";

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
