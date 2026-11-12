import { act, renderHook, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

const core = vi.hoisted(() => ({
  invoke: vi.fn(),
  isTauri: vi.fn(() => true),
}));
vi.mock("@tauri-apps/api/core", () => core);

import { usePlaybackOptions } from "./usePlaybackOptions";

const stored = {
  normalize: true,
  bitPerfect: false,
  loudnessScope: "smart",
  crossfadeSecs: 0,
  smartTransition: false,
};

describe("usePlaybackOptions: akıllı geçiş", () => {
  beforeEach(() => {
    core.invoke.mockReset();
    core.isTauri.mockReturnValue(true);
    core.invoke.mockImplementation(async (command: string, args?: { options?: object }) =>
      command === "playback_options_set" ? args?.options : stored,
    );
  });

  it("varsayılan kapalıdır; düz geçiş süresi hep 0 kalır", async () => {
    const { result } = renderHook(() => usePlaybackOptions());
    expect(result.current.options.smartTransition).toBe(false);
    await waitFor(() => expect(core.invoke).toHaveBeenCalledWith("playback_options_get"));
    expect(result.current.options.crossfadeSecs).toBe(0);
  });

  it("açılınca çekirdeğe yalnızca akıllı geçiş değişmiş olarak gönderilir", async () => {
    const { result } = renderHook(() => usePlaybackOptions());
    await waitFor(() => expect(core.invoke).toHaveBeenCalledWith("playback_options_get"));
    await act(async () => result.current.setSmartTransition(true));
    expect(core.invoke).toHaveBeenLastCalledWith("playback_options_set", {
      options: { ...stored, smartTransition: true },
    });
    expect(result.current.options.smartTransition).toBe(true);
    await act(async () => result.current.setSmartTransition(false));
    expect(core.invoke).toHaveBeenLastCalledWith("playback_options_set", {
      options: { ...stored, smartTransition: false },
    });
  });
});

describe("usePlaybackOptions: çekirdek ayarı reddedince", () => {
  beforeEach(() => {
    core.invoke.mockReset();
    core.isTauri.mockReturnValue(true);
  });

  it("düğme yeni durumda kalır, neden yazılır; söz reddedilmez, günlüğe gitmez", async () => {
    core.invoke.mockImplementation(async (command: string) => {
      if (command === "playback_options_set") throw "Ses aygıtı yeniden açılamadı.";
      return stored;
    });
    const { result } = renderHook(() => usePlaybackOptions());
    await waitFor(() => expect(core.invoke).toHaveBeenCalledWith("playback_options_get"));
    // Hata hook'un içinde yakalanır: çağıranın sözü çözülür (yakalanmamış hata yok, bu yüzden
    // arayüz hata günlüğüne de yazılmaz; neden Ayarlar'da gösterilir).
    await act(async () => {
      await expect(result.current.setSmartTransition(true)).resolves.toBeUndefined();
    });
    expect(result.current.options.smartTransition).toBe(true);
    expect(result.current.error).toBe("Ses aygıtı yeniden açılamadı.");
    expect(core.invoke).not.toHaveBeenCalledWith("log_frontend_error", expect.anything());
    // Sonraki ayar uygulanınca uyarı kalkar; çekirdeğin döndürdüğü değer geçerli olur.
    core.invoke.mockImplementation(async (command: string, args?: { options?: object }) =>
      command === "playback_options_set" ? args?.options : stored,
    );
    await act(async () => result.current.setSmartTransition(false));
    expect(result.current.error).toBeNull();
    expect(result.current.options.smartTransition).toBe(false);
  });
});
