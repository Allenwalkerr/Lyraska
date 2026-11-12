import { renderHook, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { useLaunchFiles } from "./useLaunchFiles";

const backend = vi.hoisted(() => ({
  pending: [] as string[][],
  onEvent: null as (() => void) | null,
  unlisten: vi.fn(),
}));

vi.mock("../lib/backend", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../lib/backend")>();
  return {
    ...actual,
    launchFilesTake: async () => backend.pending.shift() ?? [],
    onLaunchFiles: async (handler: () => void) => {
      backend.onEvent = handler;
      return backend.unlisten;
    },
    logFrontendError: async () => {},
  };
});

describe("Birlikte aç", () => {
  beforeEach(() => {
    backend.pending = [];
    backend.onEvent = null;
    backend.unlisten.mockClear();
  });

  it("açılışta gelen kutudaki dosyaları çalar", async () => {
    backend.pending = [["C:/Müzik/a.flac"]];
    const onFiles = vi.fn();
    renderHook(() => useLaunchFiles(onFiles));
    await waitFor(() => expect(onFiles).toHaveBeenCalledWith(["C:/Müzik/a.flac"]));
  });

  it("gelen kutu boşsa hiçbir şey çalmaz (sürdürme önüne geçilmez)", async () => {
    const onFiles = vi.fn();
    renderHook(() => useLaunchFiles(onFiles));
    await waitFor(() => expect(backend.onEvent).not.toBeNull());
    expect(onFiles).not.toHaveBeenCalled();
  });

  it("çalışırken gelen dosya olayla alınır", async () => {
    const onFiles = vi.fn();
    renderHook(() => useLaunchFiles(onFiles));
    await waitFor(() => expect(backend.onEvent).not.toBeNull());
    backend.pending = [["C:/Müzik/b.mp3", "C:/Müzik/c.ogg"]];
    backend.onEvent?.();
    await waitFor(() => expect(onFiles).toHaveBeenCalledWith(["C:/Müzik/b.mp3", "C:/Müzik/c.ogg"]));
  });

  it("kapanınca dinleme bırakılır", async () => {
    const { unmount } = renderHook(() => useLaunchFiles(vi.fn()));
    await waitFor(() => expect(backend.onEvent).not.toBeNull());
    unmount();
    await waitFor(() => expect(backend.unlisten).toHaveBeenCalled());
  });
});
