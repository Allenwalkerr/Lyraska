import { describe, expect, it, vi } from "vitest";
import { isNetworkFailure, runWithNetworkRetry } from "./netRetry.mjs";

const refused =
  "Gece göğü · Korona (tema 0): konsol: Failed to load resource: net::ERR_CONNECTION_REFUSED (http://localhost:4179/assets/a.css)";
const flash = "Gece göğü · Korona (tema 0): parlaklık farkı 0.4 ≥ 0.1 (parlama riski)";

describe("sahne denetimi ağ yeniden denemesi", () => {
  it("yalnızca yerel sunucuya bağlanamamayı ağ hatası sayar", () => {
    expect(isNetworkFailure(refused)).toBe(true);
    expect(isNetworkFailure("page.goto: net::ERR_CONNECTION_RESET at http://x")).toBe(true);
    expect(
      isNetworkFailure(
        "Kendi resmin · Resim seç… düğmesi: konsol: Failed to load resource: net::ERR_NO_BUFFER_SPACE (http://127.0.0.1:4179/assets/a.woff2)",
      ),
    ).toBe(true);
    expect(isNetworkFailure("konsol: net::ERR_INSUFFICIENT_RESOURCES")).toBe(true);
    expect(isNetworkFailure(flash)).toBe(false);
    expect(isNetworkFailure("konsol: net::ERR_BLOCKED_BY_CSP")).toBe(false);
    expect(isNetworkFailure("sayfa hatası: TypeError: x is undefined")).toBe(false);
  });

  it("ağ hatasında bir kez yeniden koşar ve ikinci sonucu verir, günlüğe yazar", async () => {
    const run = vi
      .fn()
      .mockResolvedValueOnce([refused, "parlaklık farkı NaN"])
      .mockResolvedValueOnce([]);
    const log = vi.fn();
    expect(await runWithNetworkRetry(run, { log })).toEqual([]);
    expect(run).toHaveBeenCalledTimes(2);
    expect(log).toHaveBeenCalledTimes(1);
  });

  it("gerçek parlama hatasını gizlemez: yeniden denemeden de çıkar, ağ dışı hata denenmez", async () => {
    const real = vi.fn().mockResolvedValue([flash]);
    expect(await runWithNetworkRetry(real, { log: () => {} })).toEqual([flash]);
    expect(real).toHaveBeenCalledTimes(1);

    const both = vi.fn().mockResolvedValueOnce([refused]).mockResolvedValueOnce([flash]);
    expect(await runWithNetworkRetry(both, { log: () => {} })).toEqual([flash]);
  });

  it("ağ hatası sürerse en çok bir yeniden deneme yapar ve sorunu bildirir", async () => {
    const run = vi.fn().mockResolvedValue([refused]);
    expect(await runWithNetworkRetry(run, { log: () => {} })).toEqual([refused]);
    expect(run).toHaveBeenCalledTimes(2);
  });

  it("fırlatılan ağ hatasını da bir kez dener; öbür hatalar hemen fırlar", async () => {
    const run = vi
      .fn()
      .mockRejectedValueOnce(new Error("page.goto: net::ERR_CONNECTION_REFUSED at http://x"))
      .mockResolvedValueOnce([]);
    expect(await runWithNetworkRetry(run, { log: () => {} })).toEqual([]);
    const bad = vi.fn().mockRejectedValue(new Error("Timeout 30000ms exceeded"));
    await expect(runWithNetworkRetry(bad, { log: () => {} })).rejects.toThrow(/Timeout/);
    expect(bad).toHaveBeenCalledTimes(1);
  });
});
