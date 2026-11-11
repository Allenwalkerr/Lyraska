import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const backend = vi.hoisted(() => ({
  count: 12,
  countFails: false,
  clearFails: false,
  cleared: 0,
}));

vi.mock("../lib/backend", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../lib/backend")>();
  return {
    ...actual,
    listeningCount: async () => {
      if (backend.countFails) throw new Error("okunamadı");
      return backend.count;
    },
    clearListening: async () => {
      if (backend.clearFails) throw new Error("Kütüphane veritabanı hatası: kilitli");
      backend.cleared += 1;
      backend.count = 0;
    },
  };
});

import { ListeningSettings } from "./ListeningSettings";

describe("ListeningSettings", () => {
  beforeEach(() => {
    backend.count = 12;
    backend.countFails = false;
    backend.clearFails = false;
    backend.cleared = 0;
  });
  afterEach(cleanup);

  it("kayıt sayısını gösterir ve verinin yerelde kaldığını söyler", async () => {
    render(<ListeningSettings />);
    expect(await screen.findByText("Kayıtlı dinleme: 12")).toBeInTheDocument();
    expect(screen.getByText(/Hiçbir yere gönderilmez/)).toBeInTheDocument();
  });

  it("silmeden önce onay sorar; vazgeçilirse hiçbir şey silinmez", async () => {
    render(<ListeningSettings />);
    await screen.findByText("Kayıtlı dinleme: 12");
    fireEvent.click(screen.getByRole("button", { name: "Dinleme geçmişini sil" }));
    expect(screen.getByText(/12 kayıt silinsin mi\? Bu geri alınamaz\./)).toBeInTheDocument();
    expect(backend.cleared).toBe(0);
    fireEvent.click(screen.getByRole("button", { name: "Vazgeç" }));
    expect(backend.cleared).toBe(0);
    expect(screen.getByRole("button", { name: "Dinleme geçmişini sil" })).toBeEnabled();
  });

  it("onaylanınca geçmişi siler ve sayıyı sıfırlar", async () => {
    render(<ListeningSettings />);
    await screen.findByText("Kayıtlı dinleme: 12");
    fireEvent.click(screen.getByRole("button", { name: "Dinleme geçmişini sil" }));
    fireEvent.click(screen.getByRole("button", { name: "Evet, sil" }));
    expect(await screen.findByText("Kayıtlı dinleme yok.")).toBeInTheDocument();
    expect(backend.cleared).toBe(1);
    // Silinecek bir şey kalmadı: düğme kapalı.
    expect(screen.getByRole("button", { name: "Dinleme geçmişini sil" })).toBeDisabled();
  });

  it("silme başarısızsa hatayı gösterir ve sayıyı değiştirmez", async () => {
    backend.clearFails = true;
    render(<ListeningSettings />);
    await screen.findByText("Kayıtlı dinleme: 12");
    fireEvent.click(screen.getByRole("button", { name: "Dinleme geçmişini sil" }));
    fireEvent.click(screen.getByRole("button", { name: "Evet, sil" }));
    expect(await screen.findByText(/kilitli/)).toBeInTheDocument();
    expect(screen.getByText("Kayıtlı dinleme: 12")).toBeInTheDocument();
  });

  it("sayı okunamazsa yine de silinebilir (sayı gösterilmez)", async () => {
    backend.countFails = true;
    render(<ListeningSettings />);
    fireEvent.click(screen.getByRole("button", { name: "Dinleme geçmişini sil" }));
    expect(screen.getByText(/Bütün dinleme geçmişi silinsin mi\?/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Evet, sil" }));
    await waitFor(() => expect(backend.cleared).toBe(1));
  });
});
