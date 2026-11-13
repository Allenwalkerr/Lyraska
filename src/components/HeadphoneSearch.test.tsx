import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { HeadphoneControls } from "../hooks/useHeadphone";
import {
  NO_HEADPHONE,
  NO_HEADPHONE_PACKAGE,
  type HeadphonePreset,
  type HeadphoneSearchResult,
} from "../lib/backend";
import { useDrawer } from "../hooks/useDrawer";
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
    uninstallPackage: vi.fn(async () => undefined),
    search: vi.fn(async (query: string) => ({
      presets: query.includes("yok") ? [] : presets,
      truncated: false,
    })),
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
  });

  it("yeni harf yazılıp sonucu gelmeden Enter'a basılırsa eski aramanın sonucu uygulanmaz", async () => {
    const hp = controls();
    render(<HeadphoneSearch headphone={hp} />);
    fireEvent.focus(box());
    fireEvent.change(box(), { target: { value: "hd" } });
    await screen.findAllByRole("option");
    fireEvent.change(box(), { target: { value: "hd6" } });
    fireEvent.keyDown(box(), { key: "Enter" });
    expect(hp.applyPreset).not.toHaveBeenCalled();
    expect(screen.queryAllByRole("option")).toHaveLength(0);
  });

  it("eski aramanın yanıtı yenisinden sonra gelirse yeni sonuçlar silinmez", async () => {
    let release: (value: HeadphoneSearchResult) => void = () => undefined;
    const search = vi
      .fn<(query: string) => Promise<HeadphoneSearchResult>>()
      .mockImplementationOnce(() => new Promise((resolve) => (release = resolve)))
      .mockImplementation(async () => ({ presets, truncated: false }));
    render(<HeadphoneSearch headphone={controls({ search })} />);
    fireEvent.focus(box());
    fireEvent.change(box(), { target: { value: "hd" } });
    await waitFor(() => expect(search).toHaveBeenCalledTimes(1));
    fireEvent.change(box(), { target: { value: "hd650" } });
    expect(await screen.findAllByRole("option")).toHaveLength(2);
    // "hd"nin geç gelen yanıtı (boş) "hd650"nin sonuçlarını silmemeli.
    release({ presets: [], truncated: false });
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(screen.queryAllByRole("option")).toHaveLength(2);
    expect(screen.getByRole("status").textContent).toBe("2 sonuç.");
  });

  it("profil uygulanırken listeden tıklama ikinci profili uygulamaz", async () => {
    const hp = controls();
    const { rerender } = render(<HeadphoneSearch headphone={hp} />);
    fireEvent.focus(box());
    fireEvent.change(box(), { target: { value: "hd" } });
    const options = await screen.findAllByRole("option");
    rerender(<HeadphoneSearch headphone={{ ...hp, busy: true }} />);
    fireEvent.click(nth(options, 1));
    fireEvent.keyDown(box(), { key: "Enter" });
    expect(hp.applyPreset).not.toHaveBeenCalled();
  });

  it("sonuç sınırda kesildiyse kaç tanesinin gösterildiğini söyler (sayı çekirdekten)", async () => {
    const search = vi.fn(async () => ({ presets, truncated: true }));
    render(<HeadphoneSearch headphone={controls({ search })} />);
    fireEvent.focus(box());
    fireEvent.change(box(), { target: { value: "deneme" } });
    await screen.findAllByRole("option");
    expect(screen.getByRole("status").textContent).toBe(
      "2 sonuç (ilk 2; adı daha ayrıntılı yazın).",
    );
  });

  it("profil uygulanırken kutu kilitlenir ama odak kutuda kalır", () => {
    render(<HeadphoneSearch headphone={controls({ busy: true })} />);
    const input = box() as HTMLInputElement;
    expect(input.disabled).toBe(false);
    expect(input.readOnly).toBe(true);
    expect(input.getAttribute("aria-busy")).toBe("true");
    input.focus();
    expect(document.activeElement).toBe(input);
  });

  it("liste açıkken Esc pencereye ulaşmaz; çekmece kapanmaz", async () => {
    const onWindowKey = vi.fn();
    window.addEventListener("keydown", onWindowKey);
    function Drawer() {
      const drawer = useDrawer({ onLeave: () => undefined, escapeBusy: false });
      return (
        <div>
          <span data-testid="cekmece">{drawer.open ? "açık" : "kapalı"}</span>
          <HeadphoneSearch headphone={controls()} />
        </div>
      );
    }
    render(<Drawer />);
    fireEvent.focus(box());
    fireEvent.change(box(), { target: { value: "hd" } });
    await screen.findAllByRole("option");
    fireEvent.keyDown(box(), { key: "Escape" });
    expect(onWindowKey).not.toHaveBeenCalled();
    expect(screen.getByTestId("cekmece").textContent).toBe("açık");
    window.removeEventListener("keydown", onWindowKey);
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
    let release: (value: HeadphoneSearchResult) => void = () => undefined;
    const search = vi
      .fn<(query: string) => Promise<HeadphoneSearchResult>>()
      .mockImplementationOnce(() => new Promise((resolve) => (release = resolve)))
      .mockImplementation(async () => ({ presets: [], truncated: false }));
    render(<HeadphoneSearch headphone={controls({ search })} />);
    fireEvent.focus(box());
    fireEvent.change(box(), { target: { value: "hd" } });
    await waitFor(() => expect(search).toHaveBeenCalledTimes(1));
    fireEvent.change(box(), { target: { value: "yok böyle" } });
    await waitFor(() =>
      expect(screen.getByRole("status").textContent).toBe("Bu adla kulaklık bulunamadı."),
    );
    release({ presets, truncated: false });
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

  it("kuruluyken yenile kaynak seçtirir, kaldır onay ister", () => {
    const hp = controls();
    render(<EqualizerPanel equalizer={equalizer} headphone={hp} />);
    fireEvent.click(screen.getByRole("button", { name: "Paketi yenile" }));
    fireEvent.click(screen.getByRole("button", { name: "Paket dosyasından kur" }));
    expect(hp.installPackage).toHaveBeenCalledWith("file");
    // Kaldır: önce onay; Vazgeç bir şey yapmaz.
    fireEvent.click(screen.getByRole("button", { name: "Paketi kaldır" }));
    expect(hp.uninstallPackage).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Vazgeç" }));
    expect(hp.uninstallPackage).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Paketi kaldır" }));
    fireEvent.click(screen.getByRole("button", { name: "Evet, kaldır" }));
    expect(hp.uninstallPackage).toHaveBeenCalledTimes(1);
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
