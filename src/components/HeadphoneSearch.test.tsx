import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { HeadphoneControls } from "../hooks/useHeadphone";
import { NO_HEADPHONE, NO_HEADPHONE_PACKAGE, type HeadphonePreset } from "../lib/backend";
import { EqualizerPanel } from "./EqualizerPanel";
import { HeadphoneSearch } from "./HeadphoneSearch";
import type { EqualizerControls } from "../hooks/useEqualizer";
import { EQ_BANDS_HZ, previewEqState } from "../lib/eq";

afterEach(cleanup);

const presets: HeadphonePreset[] = [
  {
    id: 3,
    name: "Deneme Akustik HD 100",
    source: "oratory1990",
    rig: "",
    form: "over-ear",
    target: "Harman kulak üstü 2018",
    recommended: true,
  },
  {
    id: 7,
    name: "Deneme Akustik HD 100",
    source: "crinacle",
    rig: "GRAS 43AG-7",
    form: "over-ear",
    target: "Harman kulak üstü 2018",
    recommended: false,
  },
];

function controls(over: Partial<HeadphoneControls> = {}): HeadphoneControls {
  return {
    state: NO_HEADPHONE,
    active: false,
    busy: false,
    error: null,
    importProfile: vi.fn(async () => undefined),
    setEnabled: vi.fn(async () => undefined),
    clear: vi.fn(async () => undefined),
    pkg: { ...NO_HEADPHONE_PACKAGE, installed: true, profiles: 8 },
    notice: null,
    installPackage: vi.fn(async () => undefined),
    search: vi.fn(async (query: string) => (query.includes("yok") ? [] : presets)),
    applyPreset: vi.fn(async () => undefined),
    ...over,
  };
}

function nth(list: HTMLElement[], i: number): HTMLElement {
  const element = list[i];
  if (!element) throw new Error(`${i}. seçenek yok`);
  return element;
}

function box() {
  return screen.getByRole("combobox", { name: "Kulaklığını ara" });
}

describe("HeadphoneSearch", () => {
  it("yazınca arar, sonuçları kaynak etiketiyle listeler, ekran okuyucuya sayıyı söyler", async () => {
    const hp = controls();
    render(<HeadphoneSearch headphone={hp} />);
    fireEvent.focus(box());
    fireEvent.change(box(), { target: { value: "hd 100" } });
    const options = await screen.findAllByRole("option");
    expect(hp.search).toHaveBeenCalledWith("hd 100");
    expect(options).toHaveLength(2);
    expect(nth(options, 0).textContent).toContain(
      "oratory1990 / Harman kulak üstü 2018 · önerilen",
    );
    expect(nth(options, 1).textContent).toContain("crinacle (GRAS 43AG-7)");
    expect(box().getAttribute("aria-expanded")).toBe("true");
    expect(box().getAttribute("aria-activedescendant")).toBe(nth(options, 0).id);
    expect(nth(options, 0).getAttribute("aria-selected")).toBe("true");
    expect(screen.getByRole("status").textContent).toBe("2 sonuç.");
  });

  it("↓ ile ikinci ölçüm seçilir, Enter uygular ve kutuyu temizler", async () => {
    const hp = controls();
    render(<HeadphoneSearch headphone={hp} />);
    fireEvent.focus(box());
    fireEvent.change(box(), { target: { value: "hd" } });
    const options = await screen.findAllByRole("option");
    fireEvent.keyDown(box(), { key: "ArrowDown" });
    expect(box().getAttribute("aria-activedescendant")).toBe(nth(options, 1).id);
    fireEvent.keyDown(box(), { key: "Enter" });
    expect(hp.applyPreset).toHaveBeenCalledWith(presets[1]);
    expect((box() as HTMLInputElement).value).toBe("");
    // ↑ başa sarar: ilkinden yukarı son sonuca.
  });

  it("tıklama ile uygular; Esc önce listeyi kapatır, sonra kutuyu temizler", async () => {
    const hp = controls();
    render(<HeadphoneSearch headphone={hp} />);
    fireEvent.focus(box());
    fireEvent.change(box(), { target: { value: "hd" } });
    await screen.findAllByRole("option");
    fireEvent.keyDown(box(), { key: "Escape" });
    expect(box().getAttribute("aria-expanded")).toBe("false");
    fireEvent.keyDown(box(), { key: "Escape" });
    expect((box() as HTMLInputElement).value).toBe("");
    fireEvent.change(box(), { target: { value: "hd" } });
    const [first] = await screen.findAllByRole("option");
    fireEvent.click(first as HTMLElement);
    expect(hp.applyPreset).toHaveBeenCalledWith(presets[0]);
  });

  it("bulunamayınca söyler; eski aramanın geç gelen sonucu gösterilmez", async () => {
    let release: (value: HeadphonePreset[]) => void = () => undefined;
    const search = vi
      .fn<(query: string) => Promise<HeadphonePreset[]>>()
      .mockImplementationOnce(() => new Promise((resolve) => (release = resolve)))
      .mockImplementation(async () => []);
    render(<HeadphoneSearch headphone={controls({ search })} />);
    fireEvent.focus(box());
    fireEvent.change(box(), { target: { value: "hd" } });
    await waitFor(() => expect(search).toHaveBeenCalledTimes(1));
    fireEvent.change(box(), { target: { value: "yok böyle" } });
    await waitFor(() =>
      expect(screen.getByRole("status").textContent).toBe("Bu adla kulaklık bulunamadı."),
    );
    release(presets);
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(screen.queryAllByRole("option")).toHaveLength(0);
  });
});

describe("Ekolayzer panelinde kulaklık paketi", () => {
  const eqSettings = {
    enabled: true,
    gainsDb: EQ_BANDS_HZ.map(() => 0),
    bassDb: 0,
    smallSpeaker: false,
    bassDepth: 0,
    bassPunch: 0,
  };
  const equalizer = {
    settings: eqSettings,
    state: previewEqState(eqSettings),
    active: false,
    error: null,
    setGain: vi.fn(),
    setEnabled: vi.fn(),
    setBass: vi.fn(),
    setSmallSpeaker: vi.fn(),
    setBassDepth: vi.fn(),
    setBassPunch: vi.fn(),
    reset: vi.fn(),
  } as unknown as EqualizerControls;

  it("paket yokken elle yükleme ve iki kurulum düğmesi; arama yok", () => {
    const hp = controls({ pkg: NO_HEADPHONE_PACKAGE });
    render(<EqualizerPanel equalizer={equalizer} headphone={hp} />);
    expect(screen.queryByRole("combobox")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Profil yükle" }));
    expect(hp.importProfile).toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "AutoEq klasöründen kur" }));
    expect(hp.installPackage).toHaveBeenCalledWith("folder");
    fireEvent.click(screen.getByRole("button", { name: "Paket dosyasından kur" }));
    expect(hp.installPackage).toHaveBeenCalledWith("file");
  });

  it("paket kuruluysa arama kutusu; kurulum bilgisi ve paket sorunu gösterilir", () => {
    render(
      <EqualizerPanel
        equalizer={equalizer}
        headphone={controls({ notice: "Kulaklık paketi kuruldu: 8 profil." })}
      />,
    );
    expect(box()).toBeTruthy();
    expect(screen.getByText("Kulaklık paketi kuruldu: 8 profil.")).toBeTruthy();
    cleanup();
    render(
      <EqualizerPanel
        equalizer={equalizer}
        headphone={controls({ pkg: { ...NO_HEADPHONE_PACKAGE, problem: "Bozuk." } })}
      />,
    );
    expect(screen.getByText(/Kulaklık paketi açılamadı: Bozuk\./)).toBeTruthy();
  });
});
