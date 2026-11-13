import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const backend = vi.hoisted(() => ({
  installed: false,
  statusFails: false,
  picked: "C:/İndirilenler/ton-modeli.onnx" as string | null,
  installError: null as string | null,
  installs: [] as string[],
  uninstalls: 0,
  picks: 0,
}));

vi.mock("../lib/backend", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../lib/backend")>();
  return {
    ...actual,
    isKeyPackageInstalled: async () => {
      if (backend.statusFails) throw new Error("okunamadı");
      return backend.installed;
    },
    pickKeyPackageFile: async () => {
      backend.picks += 1;
      return backend.picked;
    },
    installKeyPackage: async (path: string) => {
      if (backend.installError) throw new Error(backend.installError);
      backend.installs.push(path);
      backend.installed = true;
    },
    uninstallKeyPackage: async () => {
      backend.uninstalls += 1;
      backend.installed = false;
    },
  };
});

import { KeyPackageSettings } from "./KeyPackageSettings";

describe("KeyPackageSettings", () => {
  beforeEach(() => {
    backend.installed = false;
    backend.statusFails = false;
    backend.picked = "C:/İndirilenler/ton-modeli.onnx";
    backend.installError = null;
    backend.installs = [];
    backend.uninstalls = 0;
    backend.picks = 0;
  });
  afterEach(cleanup);

  it("lisansı ve yerel kaldığını söyler, durumu gösterir", async () => {
    render(<KeyPackageSettings />);
    expect(await screen.findByText("Durum: kurulu değil.")).toBeInTheDocument();
    expect(screen.getByText(/ticari olmayan bir lisansla/)).toBeInTheDocument();
    expect(screen.getByText(/yalnızca\s+bu bilgisayara kurulur/)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Ton paketini kaldır" })).toBeNull();
  });

  it("seçilen dosyayı kurar ve durumu günceller", async () => {
    render(<KeyPackageSettings />);
    await screen.findByText("Durum: kurulu değil.");
    fireEvent.click(screen.getByRole("button", { name: "Ton paketini ekle…" }));
    expect(await screen.findByText(/Ton paketi eklendi/)).toBeInTheDocument();
    expect(backend.installs).toEqual(["C:/İndirilenler/ton-modeli.onnx"]);
    expect(screen.getByText("Durum: kurulu, tonlar bu paketle bulunuyor.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Ton paketini kaldır" })).toBeEnabled();
  });

  it("seçim penceresi kapatılırsa hiçbir şey kurulmaz", async () => {
    backend.picked = null;
    render(<KeyPackageSettings />);
    await screen.findByText("Durum: kurulu değil.");
    fireEvent.click(screen.getByRole("button", { name: "Ton paketini ekle…" }));
    await waitFor(() => expect(backend.picks).toBe(1));
    expect(backend.installs).toEqual([]);
    expect(screen.getByRole("button", { name: "Ton paketini ekle…" })).toBeEnabled();
  });

  it("paket olmayan dosyanın hatasını gösterir, durumu değiştirmez", async () => {
    backend.installError = "Bu dosya Lyraska'nın ton paketi değil";
    render(<KeyPackageSettings />);
    await screen.findByText("Durum: kurulu değil.");
    fireEvent.click(screen.getByRole("button", { name: "Ton paketini ekle…" }));
    expect(await screen.findByText(/ton paketi değil/)).toBeInTheDocument();
    expect(screen.getByText("Durum: kurulu değil.")).toBeInTheDocument();
  });

  it("kaldırmadan önce onay sorar; onaylanınca kaldırır", async () => {
    backend.installed = true;
    render(<KeyPackageSettings />);
    await screen.findByText("Durum: kurulu, tonlar bu paketle bulunuyor.");
    fireEvent.click(screen.getByRole("button", { name: "Ton paketini kaldır" }));
    fireEvent.click(screen.getByRole("button", { name: "Vazgeç" }));
    expect(backend.uninstalls).toBe(0);
    fireEvent.click(screen.getByRole("button", { name: "Ton paketini kaldır" }));
    fireEvent.click(screen.getByRole("button", { name: "Evet, kaldır" }));
    expect(await screen.findByText("Durum: kurulu değil.")).toBeInTheDocument();
    expect(backend.uninstalls).toBe(1);
    expect(screen.getByText(/Ton paketi kaldırıldı/)).toBeInTheDocument();
  });

  it("durum okunamazsa yine de paket eklenebilir", async () => {
    backend.statusFails = true;
    render(<KeyPackageSettings />);
    fireEvent.click(screen.getByRole("button", { name: "Ton paketini ekle…" }));
    expect(await screen.findByText(/Ton paketi eklendi/)).toBeInTheDocument();
  });
});
