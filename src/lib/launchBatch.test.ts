import { describe, expect, it } from "vitest";
import { decideLaunch, LAUNCH_JOIN_MAX_MS, LAUNCH_JOIN_MS, type LaunchWindow } from "./launchBatch";

describe("Birlikte aç toplama penceresi", () => {
  it("ilk parti kuyruğu değiştirir", () => {
    expect(decideLaunch(null, 1000)).toEqual({
      mode: "replace",
      window: { start: 1000, last: 1000 },
    });
  });

  it("pencere içinde gelen partiler sona eklenir ve pencere uzar", () => {
    let window: LaunchWindow | null = null;
    const modes: string[] = [];
    // On dosya, 400 ms arayla: toplam 3,6 sn sürer ama her ara pencerenin içinde.
    for (let i = 0; i < 10; i++) {
      const decision = decideLaunch(window, 1000 + i * 400);
      modes.push(decision.mode);
      window = decision.window;
    }
    expect(modes).toEqual(["replace", ...Array(9).fill("append")]);
  });

  it("pencere kapandıktan sonra gelen yeni açılış kuyruğu değiştirir", () => {
    const first = decideLaunch(null, 0);
    const later = decideLaunch(first.window, LAUNCH_JOIN_MS + 1);
    expect(later.mode).toBe("replace");
    expect(later.window).toEqual({ start: LAUNCH_JOIN_MS + 1, last: LAUNCH_JOIN_MS + 1 });
  });

  it("tam sınırda hâlâ eklenir", () => {
    expect(decideLaunch({ start: 0, last: 0 }, LAUNCH_JOIN_MS).mode).toBe("append");
  });

  it("pencere üst sınırı aşamaz: sürekli akan dosyalar sonsuza dek eklenmez", () => {
    let window: LaunchWindow | null = null;
    let mode = "";
    for (let t = 0; t <= LAUNCH_JOIN_MAX_MS + 1000; t += 1000) {
      const decision = decideLaunch(window, t);
      mode = decision.mode;
      window = decision.window;
      if (t <= LAUNCH_JOIN_MAX_MS) expect(mode).toBe(t === 0 ? "replace" : "append");
    }
    expect(mode).toBe("replace");
  });
});
