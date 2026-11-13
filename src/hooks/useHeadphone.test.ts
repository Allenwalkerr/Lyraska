import { act, renderHook, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

const backend = vi.hoisted(() => ({
  pick: vi.fn<(kind: string) => Promise<string | null>>(),
  install: vi.fn(),
  uninstall: vi.fn(),
}));

vi.mock("../lib/backend", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../lib/backend")>();
  return {
    ...actual,
    pickHeadphonePackage: backend.pick,
    installHeadphonePackage: backend.install,
    uninstallHeadphonePackage: backend.uninstall,
  };
});

import { NO_HEADPHONE_PACKAGE } from "../lib/backend";
import { useHeadphone } from "./useHeadphone";

afterEach(() => vi.clearAllMocks());

describe("useHeadphone: kulaklık paketi", () => {
  it("çift tıklama ikinci seçim penceresini açmaz", async () => {
    let choose: (path: string | null) => void = () => undefined;
    backend.pick.mockImplementation(() => new Promise((resolve) => (choose = resolve)));
    backend.install.mockResolvedValue({ ...NO_HEADPHONE_PACKAGE, installed: true, profiles: 8 });
    const { result } = renderHook(() => useHeadphone());
    let first: Promise<void> = Promise.resolve();
    act(() => {
      first = result.current.installPackage("file");
      void result.current.installPackage("file");
    });
    expect(backend.pick).toHaveBeenCalledTimes(1);
    await act(async () => {
      choose("/paket.json");
      await first;
    });
    expect(backend.install).toHaveBeenCalledTimes(1);
    expect(result.current.pkg.installed).toBe(true);
    expect(result.current.notice).toBe("Kulaklık paketi kuruldu: 8 profil.");
  });

  it("kaldırınca kurulu değil der ve uygulanmış düzeltmenin kaldığını söyler", async () => {
    backend.uninstall.mockResolvedValue(NO_HEADPHONE_PACKAGE);
    const { result } = renderHook(() => useHeadphone());
    await act(() => result.current.uninstallPackage());
    expect(backend.uninstall).toHaveBeenCalledTimes(1);
    await waitFor(() => expect(result.current.pkg.installed).toBe(false));
    expect(result.current.notice).toMatch(/Uygulanmış kulaklık düzeltmesi aynen kaldı/);
  });
});
