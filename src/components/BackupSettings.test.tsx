import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { BackupSummary } from "../lib/backend";

const summary: BackupSummary = {
  createdAt: 1794398400,
  appVersion: "0.9.0",
  playlists: 4,
  playlistTracks: 40,
  plays: 1203,
  lyrics: 7,
  covers: 3,
  marks: 2,
  maps: 1,
  settings: true,
  crossfadeTest: false,
  sizeBytes: 5000,
};

const backend = vi.hoisted(() => ({
  created: [] as string[],
  createResult: null as unknown,
  createFails: null as string | null,
  picked: "C:\\Yedek\\a.lyraska-yedek" as string | null,
  inspectFails: null as string | null,
  restored: [] as string[],
  restoreFails: null as string | null,
}));

vi.mock("../lib/backend", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../lib/backend")>();
  return {
    ...actual,
    createBackup: async (name: string) => {
      backend.created.push(name);
      if (backend.createFails) throw new Error(backend.createFails);
      return backend.createResult;
    },
    pickBackupFile: async () => backend.picked,
    inspectBackup: async () => {
      if (backend.inspectFails) throw new Error(backend.inspectFails);
      return summary;
    },
    restoreBackup: async (file: string) => {
      backend.restored.push(file);
      if (backend.restoreFails) throw new Error(backend.restoreFails);
    },
  };
});

import { BackupSettings, describeBackup, suggestedBackupName } from "./BackupSettings";

describe("BackupSettings", () => {
  beforeEach(() => {
    backend.created = [];
    backend.createResult = { path: "D:\\Yedekler\\yedek.lyraska-yedek", summary };
    backend.createFails = null;
    backend.picked = "C:\\Yedek\\a.lyraska-yedek";
    backend.inspectFails = null;
    backend.restored = [];
    backend.restoreFails = null;
  });
  afterEach(cleanup);

  it("neyin yedeklendiğini ve hiçbir yere gönderilmediğini söyler", () => {
    render(<BackupSettings />);
    expect(screen.getByText(/hiçbir yere\s+gönderilmez/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Yedekle" })).toBeEnabled();
    expect(screen.getByRole("button", { name: "Yedekten geri yükle" })).toBeEnabled();
  });

  it("yedek alınca kaydedilen yeri ve içeriği gösterir", async () => {
    render(<BackupSettings />);
    fireEvent.click(screen.getByRole("button", { name: "Yedekle" }));
    expect(
      await screen.findByText(/Yedek kaydedildi: D:\\Yedekler\\yedek.lyraska-yedek/),
    ).toBeInTheDocument();
    expect(screen.getByText(/4 çalma listesi, 1203 dinleme kaydı/)).toBeInTheDocument();
    expect(backend.created).toHaveLength(1);
    expect(backend.created[0]).toMatch(/^Lyraska-yedek-\d{4}-\d{2}-\d{2}\.lyraska-yedek$/);
  });

  it("kaydetme penceresi kapatılırsa hiçbir şey göstermez", async () => {
    backend.createResult = null;
    render(<BackupSettings />);
    fireEvent.click(screen.getByRole("button", { name: "Yedekle" }));
    await waitFor(() => expect(backend.created).toHaveLength(1));
    expect(screen.queryByText(/Yedek kaydedildi/)).toBeNull();
    expect(screen.getByRole("button", { name: "Yedekle" })).toBeEnabled();
  });

  it("yedek alınamazsa hatayı gösterir", async () => {
    backend.createFails = "Yedek yazılamadı: disk dolu";
    render(<BackupSettings />);
    fireEvent.click(screen.getByRole("button", { name: "Yedekle" }));
    expect(await screen.findByText(/disk dolu/)).toBeInTheDocument();
  });

  it("geri yüklemeden önce onay sorar; vazgeçilirse hiçbir şey yapılmaz", async () => {
    render(<BackupSettings />);
    fireEvent.click(screen.getByRole("button", { name: "Yedekten geri yükle" }));
    expect(await screen.findByText(/değiştirilir/)).toBeInTheDocument();
    expect(screen.getByText(/otomatik bir yedeği alınır/)).toBeInTheDocument();
    expect(
      screen.getByText(/güvenli modu \(epilepsi\) şimdi açıksa açık kalır/),
    ).toBeInTheDocument();
    expect(screen.getByText(/1203 dinleme kaydı/)).toBeInTheDocument();
    expect(backend.restored).toEqual([]);
    fireEvent.click(screen.getByRole("button", { name: "Vazgeç" }));
    expect(backend.restored).toEqual([]);
    expect(screen.getByRole("button", { name: "Yedekle" })).toBeEnabled();
  });

  it("onaylanınca seçilen yedeği geri yükler", async () => {
    render(<BackupSettings />);
    fireEvent.click(screen.getByRole("button", { name: "Yedekten geri yükle" }));
    fireEvent.click(await screen.findByRole("button", { name: "Evet, geri yükle" }));
    await waitFor(() => expect(backend.restored).toEqual(["C:\\Yedek\\a.lyraska-yedek"]));
  });

  it("dosya seçme penceresi kapatılırsa bir şey olmaz", async () => {
    backend.picked = null;
    render(<BackupSettings />);
    fireEvent.click(screen.getByRole("button", { name: "Yedekten geri yükle" }));
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Yedekten geri yükle" })).toBeEnabled(),
    );
    expect(screen.queryByRole("group", { name: "Geri yükleme onayı" })).toBeNull();
  });

  it("bozuk ya da daha yeni sürümün yedeğinde Türkçe hatayı gösterir, onay açılmaz", async () => {
    backend.inspectFails =
      "Bu yedek Lyraska'nın daha yeni bir sürümüyle alınmış (Lyraska 9.0.0). Geri yüklemek için önce programı güncelleyin.";
    render(<BackupSettings />);
    fireEvent.click(screen.getByRole("button", { name: "Yedekten geri yükle" }));
    expect(await screen.findByText(/daha yeni bir sürümüyle alınmış/)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Evet, geri yükle" })).toBeNull();
  });

  it("geri yükleme başarısız olursa hatayı gösterir ve onayı kapatır", async () => {
    backend.restoreFails = "Yedek hazırlanamadı: disk dolu";
    render(<BackupSettings />);
    fireEvent.click(screen.getByRole("button", { name: "Yedekten geri yükle" }));
    fireEvent.click(await screen.findByRole("button", { name: "Evet, geri yükle" }));
    expect(await screen.findByText(/Yedek hazırlanamadı/)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Evet, geri yükle" })).toBeNull();
  });
});

describe("yedek yardımcıları", () => {
  it("önerilen ad yerel tarihi taşır", () => {
    expect(suggestedBackupName(new Date(2026, 10, 11, 23, 30))).toBe(
      "Lyraska-yedek-2026-11-11.lyraska-yedek",
    );
    expect(suggestedBackupName(new Date(2027, 0, 5))).toBe(
      "Lyraska-yedek-2027-01-05.lyraska-yedek",
    );
  });

  it("içeriği ayarlar varsa ayarlarla birlikte sayar", () => {
    expect(describeBackup(summary)).toBe(
      "4 çalma listesi, 1203 dinleme kaydı, 7 söz, 3 kapak, 2 işaret dosyası, 1 şarkı haritası, ayarlar",
    );
    expect(describeBackup({ ...summary, settings: false })).not.toMatch(/ayarlar/);
    expect(describeBackup({ ...summary, crossfadeTest: true })).toMatch(
      /ayarlar, kör geçiş testi sonuçları$/,
    );
  });
});
