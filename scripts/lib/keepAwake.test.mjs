import { readFileSync } from "node:fs";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { KEEP_AWAKE_INTERVAL_MS, startKeepAwakeInPage, stopKeepAwakeInPage } from "./keepAwake.mjs";

/** Gerçek `useIdle` mantığının aynısı: son uyanıştan `delay` sonra boşta olur. */
function fakeApp(win, delay) {
  const state = { idle: false };
  let timer = win.setTimeout(() => (state.idle = true), delay);
  win.addEventListener("pointermove", () => {
    state.idle = false;
    win.clearTimeout(timer);
    timer = win.setTimeout(() => (state.idle = true), delay);
  });
  return state;
}

describe("keepAwake", () => {
  let listeners;
  beforeEach(() => {
    vi.useFakeTimers();
    listeners = [];
    globalThis.PointerEvent = class {
      constructor(type) {
        this.type = type;
      }
    };
    globalThis.window = {
      setTimeout: (...a) => setTimeout(...a),
      clearTimeout: (...a) => clearTimeout(...a),
      setInterval: (...a) => setInterval(...a),
      clearInterval: (...a) => clearInterval(...a),
      addEventListener: (type, fn) => listeners.push([type, fn]),
      dispatchEvent: (e) => listeners.filter(([t]) => t === e.type).forEach(([, fn]) => fn(e)),
    };
  });
  afterEach(() => {
    vi.useRealTimers();
    delete globalThis.window;
    delete globalThis.PointerEvent;
  });

  it("aralık, ürünün boşta süresinin çok altında kalır", () => {
    const src = readFileSync("src/components/PlayerScreen.tsx", "utf8");
    const idleMs = Number(/const IDLE_MS = (\d+);/.exec(src)?.[1]);
    expect(idleMs).toBeGreaterThan(0);
    expect(KEEP_AWAKE_INTERVAL_MS * 4).toBeLessThanOrEqual(idleMs);
  });

  it("açıkken boşta olunmaz, tıkanma sonrası bile", () => {
    const app = fakeApp(window, 4000);
    startKeepAwakeInPage(KEEP_AWAKE_INTERVAL_MS);
    vi.advanceTimersByTime(30_000);
    expect(app.idle).toBe(false);
    stopKeepAwakeInPage();
  });

  it("kapatılınca boşta olunur (sinema görünümü denetimi için)", () => {
    const app = fakeApp(window, 4000);
    startKeepAwakeInPage(KEEP_AWAKE_INTERVAL_MS);
    vi.advanceTimersByTime(10_000);
    stopKeepAwakeInPage();
    vi.advanceTimersByTime(4000);
    expect(app.idle).toBe(true);
  });

  it("açılmazsa 4 sn sonra boşta olunur (yarışın kendisi)", () => {
    const app = fakeApp(window, 4000);
    vi.advanceTimersByTime(4000);
    expect(app.idle).toBe(true);
  });

  it("ikinci başlatma ilk aralığı bırakmaz", () => {
    startKeepAwakeInPage(KEEP_AWAKE_INTERVAL_MS);
    startKeepAwakeInPage(KEEP_AWAKE_INTERVAL_MS);
    let n = 0;
    window.addEventListener("pointermove", () => n++);
    vi.advanceTimersByTime(KEEP_AWAKE_INTERVAL_MS * 4);
    expect(n).toBe(4);
    stopKeepAwakeInPage();
  });
});
