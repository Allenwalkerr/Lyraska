import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { RestoreReport } from "../lib/backend";

const backend = vi.hoisted(() => ({
  report: null as unknown,
  reportFails: false,
  folderOpened: 0,
  cleared: 0,
}));

vi.mock("../lib/backend", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../lib/backend")>();
  return {
    ...actual,
    takeRestoreReport: async () => {
      if (backend.reportFails) throw new Error("köprü yok");
      return backend.report;
    },
    clearRestoreReport: async () => {
      backend.cleared += 1;
    },
    openAutoBackupFolder: async () => {
      backend.folderOpened += 1;
    },
  };
});

import { RestoreNotice } from "./RestoreNotice";

describe("RestoreNotice", () => {
  beforeEach(() => {
    backend.report = null;
    backend.reportFails = false;
    backend.folderOpened = 0;
    backend.cleared = 0;
  });
  afterEach(cleanup);

  it("sonuç yoksa hiçbir şey göstermez", async () => {
    const { container } = render(<RestoreNotice />);
    await waitFor(() => expect(container).toBeEmptyDOMElement());
  });

  it("sonuç okunamazsa hiçbir şey göstermez", async () => {
    backend.reportFails = true;
    const { container } = render(<RestoreNotice />);
    await waitFor(() => expect(container).toBeEmptyDOMElement());
  });

  it("başarılı geri yüklemeyi ve otomatik yedeğin yerini gösterir", async () => {
    const report: RestoreReport = {
      ok: true,
      message: "Yedek geri yüklendi: 4 çalma listesi, 1203 dinleme kaydı.",
      playlists: 4,
      unmatched: 0,
      autoBackup: "C:\\Veri\\otomatik-yedekler\\x.lyraska-yedek",
    };
    backend.report = report;
    render(<RestoreNotice />);
    expect(await screen.findByRole("status")).toHaveTextContent(/Yedek geri yüklendi: 4/);
    expect(screen.getByText(/otomatik-yedekler\\x.lyraska-yedek/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Otomatik yedekler klasörünü aç" }));
    await waitFor(() => expect(backend.folderOpened).toBe(1));
    fireEvent.click(screen.getByRole("button", { name: "Tamam" }));
    expect(screen.queryByRole("status")).toBeNull();
    await waitFor(() => expect(backend.cleared).toBe(1));
  });

  it("başarısız ya da yarıda kesilen geri yüklemeyi uyarı olarak gösterir", async () => {
    backend.report = {
      ok: false,
      message: "Önceki geri yükleme yarıda kesilmişti; eski verileriniz geri alındı.",
      playlists: 0,
      unmatched: 0,
      autoBackup: null,
    };
    render(<RestoreNotice />);
    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent(/yarıda kesilmişti/);
    expect(alert).toHaveClass("restore-notice--warn");
  });
});
