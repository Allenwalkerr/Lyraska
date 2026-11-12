import { renderHook, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { useLaunchFiles } from "./useLaunchFiles";

const backend = vi.hoisted(() => ({
  pending: [] as string[][],
  onEvent: null as (() => void) | null,
  unlisten: vi.fn(),
  /** Dinleyici kaydı sürerken kutuya düşen dosya (dar yarış). */
  duringRegistration: null as string[] | null,
}));

vi.mock("../lib/backend", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../lib/backend")>();
  return {
    ...actual,
    launchFilesTake: async () => backend.pending.shift() ?? [],
    onLaunchFiles: async (handler: () => void) => {
      if (backend.duringRegistration) backend.pending.push(backend.duringRegistration);
      backend.onEvent = handler;
      return backend.unlisten;
    },
    logFrontendError: async () => {},
  };
});

describe("Birlikte aç (çalışırken)", () => {
  beforeEach(() => {
    backend.pending = [];
    backend.onEvent = null;
    backend.duringRegistration = null;
    backend.unlisten.mockClear();
  });

  it("açılış kararı verilmeden dinlemez ve kutuya dokunmaz", async () => {
    backend.pending = [["C:/Müzik/a.flac"]];
    const onFiles = vi.fn();
    renderHook(() => useLaunchFiles(onFiles, false));
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(backend.onEvent).toBeNull();
    expect(onFiles).not.toHaveBeenCalled();
    expect(backend.pending).toHaveLength(1);
  });

  it("dinleyici kaydı sürerken gelen dosya kaybolmaz (kayıttan sonra bir kez daha boşaltılır)", async () => {
    backend.duringRegistration = ["C:/Müzik/yarisa-giren.flac"];
    const onFiles = vi.fn();
    renderHook(() => useLaunchFiles(onFiles, true));
    await waitFor(() => expect(onFiles).toHaveBeenCalledWith(["C:/Müzik/yarisa-giren.flac"]));
  });

  it("kutu boşsa hiçbir şey çalmaz", async () => {
    const onFiles = vi.fn();
    renderHook(() => useLaunchFiles(onFiles, true));
    await waitFor(() => expect(backend.onEvent).not.toBeNull());
    expect(onFiles).not.toHaveBeenCalled();
  });

  it("çalışırken gelen dosya olayla alınır", async () => {
    const onFiles = vi.fn();
    renderHook(() => useLaunchFiles(onFiles, true));
    await waitFor(() => expect(backend.onEvent).not.toBeNull());
    backend.pending = [["C:/Müzik/b.mp3", "C:/Müzik/c.ogg"]];
    backend.onEvent?.();
    await waitFor(() => expect(onFiles).toHaveBeenCalledWith(["C:/Müzik/b.mp3", "C:/Müzik/c.ogg"]));
  });

  it("kapanınca dinleme bırakılır", async () => {
    const { unmount } = renderHook(() => useLaunchFiles(vi.fn(), true));
    await waitFor(() => expect(backend.onEvent).not.toBeNull());
    unmount();
    await waitFor(() => expect(backend.unlisten).toHaveBeenCalled());
  });
});
