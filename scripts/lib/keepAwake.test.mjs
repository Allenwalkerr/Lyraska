import { readFileSync } from "node:fs";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { KEEP_AWAKE_INTERVAL_MS, startKeepAwakeInPage, stopKeepAwakeInPage } from "./keepAwake.mjs";

/** Gerçek `useIdle` mantığının aynısı: son uyanıştan `delay` sonra boşta olur. */
function fakeApp(delay) {
  const state = { idle: false };
  let timer = win.setTimeout(() => (state.idle = true), delay);
  win.addEventListener("pointermove", () => {
    state.idle = false;
    win.clearTimeout(timer);
    timer = win.setTimeout(() => (state.idle = true), delay);
  });
  return state;
}

/**
 * Testin kurduğu sahte sayfa: Node'un `globalThis`'i, zamanlayıcıları sahte, olay yöntemleri eklenmiş.
 * @typedef {{
 *   setTimeout: typeof setTimeout,
 *   clearTimeout: typeof clearTimeout,
 *   addEventListener?: (type: string, fn: (e: Event) => void) => void,
 *   dispatchEvent?: (e: Event) => boolean,
 *   PointerEvent?: new (type: string) => Event,
 * }} FakeWindow
 */
const win = /** @type {FakeWindow} */ (/** @type {unknown} */ (globalThis));

describe("keepAwake", () => {
  /** @type {Array<[string, (e: Event) => void]>} */
  let listeners;
  beforeEach(() => {
    vi.useFakeTimers();
    listeners = [];
    win.PointerEvent = class extends Event {};
    // Sayfada `globalThis` penceredir: zamanlayıcılar sahte, olay yöntemleri burada eklenir.
    win.addEventListener = (type, fn) => void listeners.push([type, fn]);
    win.dispatchEvent = (e) => {
      listeners.filter(([t]) => t === e.type).forEach(([, fn]) => fn(e));
      return true;
    };
  });
  afterEach(() => {
    vi.useRealTimers();
    delete win.addEventListener;
    delete win.dispatchEvent;
    delete win.PointerEvent;
  });

  it("aralık, ürünün boşta süresinin çok altında kalır", () => {
    const src = readFileSync("src/components/PlayerScreen.tsx", "utf8");
    const idleMs = Number(/const IDLE_MS = (\d+);/.exec(src)?.[1]);
    expect(idleMs).toBeGreaterThan(0);
    expect(KEEP_AWAKE_INTERVAL_MS * 4).toBeLessThanOrEqual(idleMs);
  });

  it("açıkken boşta olunmaz, tıkanma sonrası bile", () => {
    const app = fakeApp(4000);
    startKeepAwakeInPage(KEEP_AWAKE_INTERVAL_MS);
    vi.advanceTimersByTime(30_000);
    expect(app.idle).toBe(false);
    stopKeepAwakeInPage();
  });

  it("kapatılınca boşta olunur (sinema görünümü denetimi için)", () => {
    const app = fakeApp(4000);
    startKeepAwakeInPage(KEEP_AWAKE_INTERVAL_MS);
    vi.advanceTimersByTime(10_000);
    stopKeepAwakeInPage();
    vi.advanceTimersByTime(4000);
    expect(app.idle).toBe(true);
  });

  it("açılmazsa 4 sn sonra boşta olunur (yarışın kendisi)", () => {
    const app = fakeApp(4000);
    vi.advanceTimersByTime(4000);
    expect(app.idle).toBe(true);
  });

  it("ikinci başlatma ilk aralığı bırakmaz", () => {
    startKeepAwakeInPage(KEEP_AWAKE_INTERVAL_MS);
    startKeepAwakeInPage(KEEP_AWAKE_INTERVAL_MS);
    let n = 0;
    win.addEventListener("pointermove", () => n++);
    vi.advanceTimersByTime(KEEP_AWAKE_INTERVAL_MS * 4);
    expect(n).toBe(4);
    stopKeepAwakeInPage();
  });
});
