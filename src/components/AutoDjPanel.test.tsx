import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { DjPoolChoices, DjRequest, DjSet, DjStep, DjStepRef, Playlist } from "../lib/backend";

const backend = vi.hoisted(() => ({
  suggest: vi.fn(),
  replace: vi.fn(),
}));

vi.mock("../lib/backend", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../lib/backend")>();
  return {
    ...actual,
    djSuggest: (request: DjRequest) => backend.suggest(request),
    djReplace: (request: DjRequest, current: DjStepRef[], index: number) =>
      backend.replace(request, current, index),
  };
});

import { useAutoDj } from "../hooks/useAutoDj";
import { AutoDjPanel } from "./AutoDjPanel";

function step(position: number, patch: Partial<DjStep> = {}): DjStep {
  return {
    position,
    path: `/m/${position}.flac`,
    title: `Şarkı ${position + 1}`,
    artist: `Sanatçı ${position + 1}`,
    bpm: 120 + position,
    key: "8A",
    durationSecs: 200,
    explanation: `Gerekçe ${position + 1}: tempo uyumlu.`,
    locked: false,
    hardPair: false,
    discovery: false,
    ...patch,
  };
}

function djSet(steps: DjStep[], patch: Partial<DjSet> = {}): DjSet {
  return {
    seed: 7,
    steps,
    totalSecs: steps.length * 200,
    hardPairs: 0,
    notes: ["Tını benzerliği henüz yok."],
    ...patch,
  };
}

const TRACKS = [
  { path: "/z.flac", title: "Zeytin", artist: "Bir" },
  { path: "/s.flac", title: "Sabah", artist: "İki" },
];

const CHOICES: DjPoolChoices = {
  albums: [
    { name: "Gece", artist: "Ay Işığı", tracks: 10, ready: 9 },
    { name: "Çarşı", artist: "Bir", tracks: 4, ready: 4 },
  ],
  artists: [
    { name: "Ay Işığı", artist: null, tracks: 10, ready: 9 },
    { name: "Bir", artist: null, tracks: 4, ready: 4 },
  ],
  genres: [{ name: "Rock", artist: null, tracks: 20, ready: 20 }],
  firstYear: 1975,
  lastYear: 2024,
};

const PLAYLISTS = [
  { id: 3, name: "Yol", trackCount: 12, durationSecs: 2400, collage: [], customCover: false },
] as unknown as Playlist[];

function Harness({
  onPlay = () => {},
  currentPath = null,
  available = true,
  choices = CHOICES,
  choicesError = null,
  playlists = PLAYLISTS,
  onPickFolder = () => Promise.resolve(null),
}: {
  onPlay?: (paths: string[]) => void;
  currentPath?: string | null;
  available?: boolean;
  choices?: DjPoolChoices | null;
  choicesError?: string | null;
  playlists?: Playlist[] | null;
  onPickFolder?: () => Promise<string | null>;
}) {
  const autoDj = useAutoDj(currentPath);
  return (
    <AutoDjPanel
      autoDj={autoDj}
      available={available}
      hasCurrent={currentPath !== null}
      tracks={TRACKS}
      onPlay={onPlay}
      choices={choices}
      choicesError={choicesError}
      playlists={playlists}
      onPickFolder={onPickFolder}
    />
  );
}

async function suggest() {
  fireEvent.click(screen.getByRole("button", { name: "Set öner" }));
  await screen.findByRole("list", { name: "Önerilen set" });
}

describe("Otomatik DJ paneli", () => {
  beforeEach(() => {
    backend.suggest.mockReset();
    backend.replace.mockReset();
    backend.suggest.mockResolvedValue(djSet([step(0), step(1), step(2)]));
  });
  afterEach(cleanup);

  it("varsayılan seçeneklerle öneri ister ve sırayı gösterir", async () => {
    render(<Harness />);
    // Varsayılanlar: yükselen tek tepe, keşif %15.
    expect(screen.getByRole("radio", { name: /Yükselen tek tepe/ })).toBeChecked();
    expect(screen.getByLabelText("Keşif")).toHaveValue("15");

    await suggest();
    expect(backend.suggest).toHaveBeenCalledTimes(1);
    expect(backend.suggest.mock.calls[0]![0]).toMatchObject({
      start: null,
      tracks: 12,
      minutes: null,
      curve: "singlePeak",
      exploration: 0.15,
      locks: [],
      seed: null,
      pool: { kind: "library" },
    });
    const items = screen.getAllByRole("listitem").filter((li) => li.className.includes("step"));
    expect(items).toHaveLength(3);
    expect(screen.getByText("Şarkı 1")).toBeInTheDocument();
    expect(screen.getByText(/Sanatçı 2 · 121 BPM · La minör \(8A\) · 03:20/)).toBeInTheDocument();
    expect(screen.getByRole("status")).toHaveTextContent("3 şarkı · 10:00");
    expect(screen.getByText("Tını benzerliği henüz yok.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Yeniden öner" })).toBeInTheDocument();
  });

  it("seçenekler isteğe geçer: süre, eğri, keşif, çalan şarkıdan başla", async () => {
    render(<Harness currentPath="/c.flac" />);
    fireEvent.click(screen.getByRole("radio", { name: "Süre" }));
    fireEvent.change(screen.getByLabelText("Süre", { selector: "input[type=range]" }), {
      target: { value: "90" },
    });
    fireEvent.click(screen.getByRole("radio", { name: /Dalga/ }));
    fireEvent.change(screen.getByLabelText("Keşif"), { target: { value: "30" } });
    fireEvent.click(screen.getByRole("radio", { name: /Çalan şarkı/ }));
    await suggest();
    expect(backend.suggest.mock.calls[0]![0]).toMatchObject({
      start: "/c.flac",
      tracks: null,
      minutes: 90,
      curve: "wave",
      exploration: 0.3,
    });
  });

  it("şarkı çalmıyorsa 'çalan şarkı' kapalıdır; seçici seçer", () => {
    render(<Harness />);
    expect(screen.getByRole("radio", { name: /Çalan şarkı/ })).toBeDisabled();
    expect(screen.getByRole("radio", { name: "Seçici seçsin" })).toBeChecked();
  });

  it("kütüphaneden seçilen şarkıdan başlar; liste adlara göre sıralı", async () => {
    render(<Harness currentPath="/c.flac" />);
    expect(screen.queryByLabelText("İlk şarkı")).toBeNull();
    fireEvent.click(screen.getByRole("radio", { name: "Kütüphaneden bir şarkı" }));
    const select = screen.getByLabelText("İlk şarkı") as HTMLSelectElement;
    expect([...select.options].map((o) => o.textContent)).toEqual([
      "Şarkı seçin (seçmezseniz seçici seçer)",
      "Bir — Zeytin",
      "İki — Sabah",
    ]);
    fireEvent.change(select, { target: { value: "/s.flac" } });
    await suggest();
    expect(backend.suggest.mock.calls[0]![0].start).toBe("/s.flac");
    // Seçici kipine dönülünce başlangıç gönderilmez.
    fireEvent.click(screen.getByRole("radio", { name: "Seçici seçsin" }));
    fireEvent.click(screen.getByRole("button", { name: "Yeniden öner" }));
    await waitFor(() => expect(backend.suggest).toHaveBeenCalledTimes(2));
    expect(backend.suggest.mock.calls[1]![0].start).toBeNull();
  });

  it("'Neden?' açıklamayı açar ve kapatır", async () => {
    render(<Harness />);
    await suggest();
    const why = screen.getAllByRole("button", { name: "Neden?" })[1]!;
    expect(why).toHaveAttribute("aria-expanded", "false");
    expect(screen.getByText("Gerekçe 2: tempo uyumlu.")).not.toBeVisible();
    fireEvent.click(why);
    expect(why).toHaveAttribute("aria-expanded", "true");
    expect(screen.getByText("Gerekçe 2: tempo uyumlu.")).toBeVisible();
    expect(why.getAttribute("aria-controls")).toBe(screen.getByText("Gerekçe 2: tempo uyumlu.").id);
    fireEvent.click(why);
    expect(screen.getByText("Gerekçe 2: tempo uyumlu.")).not.toBeVisible();
  });

  it("kilitlenen adım yeniden önerirken istekte kilit olarak gider; kilitli adım değiştirilemez", async () => {
    render(<Harness />);
    await suggest();
    const lock = screen.getByRole("button", { name: "Kilitle: Şarkı 2" });
    expect(lock).toHaveAttribute("aria-pressed", "false");
    fireEvent.click(lock);
    expect(lock).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByRole("button", { name: "Buradan değiştir: Şarkı 2" })).toHaveAttribute(
      "aria-disabled",
      "true",
    );
    expect(screen.getByRole("button", { name: "Buradan değiştir: Şarkı 1" })).toHaveAttribute(
      "aria-disabled",
      "false",
    );

    fireEvent.click(screen.getByRole("button", { name: "Yeniden öner" }));
    await waitFor(() => expect(backend.suggest).toHaveBeenCalledTimes(2));
    expect(backend.suggest.mock.calls[1]![0].locks).toEqual([{ position: 1, path: "/m/1.flac" }]);
  });

  it("'Değiştir' mevcut seti ve kilitleri çekirdeğe gönderir, dönen seti gösterir", async () => {
    render(<Harness />);
    await suggest();
    fireEvent.click(screen.getByRole("button", { name: "Kilitle: Şarkı 3" }));
    backend.replace.mockResolvedValue(
      djSet([
        step(0),
        step(1, { path: "/m/9.flac", title: "Yeni Şarkı" }),
        step(2, { locked: true }),
      ]),
    );
    fireEvent.click(screen.getByRole("button", { name: "Buradan değiştir: Şarkı 2" }));
    expect(await screen.findByText("Yeni Şarkı")).toBeInTheDocument();
    expect(screen.queryByText("Şarkı 2")).not.toBeInTheDocument();
    const [request, current, index] = backend.replace.mock.calls[0]!;
    expect(index).toBe(1);
    expect(current).toEqual([
      { path: "/m/0.flac", locked: false, discovery: false },
      { path: "/m/1.flac", locked: false, discovery: false },
      { path: "/m/2.flac", locked: true, discovery: false },
    ]);
    expect(request).toMatchObject({ tracks: 12, curve: "singlePeak" });
    expect(screen.getByRole("button", { name: "Kilitle: Şarkı 3" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
  });

  it("'Buradan değiştir' bu ve sonraki kilitsiz şarkıların yeniden seçileceğini söyler", async () => {
    render(<Harness />);
    await suggest();
    const replace = screen.getByRole("button", { name: "Buradan değiştir: Şarkı 2" });
    expect(replace).toHaveTextContent("Buradan değiştir");
    expect(replace).toHaveAccessibleDescription(
      "Bu şarkı ve sonraki kilitsiz şarkılar yeniden seçilir; kilitliler yerinde kalır.",
    );
    expect(
      screen.getByText(
        "Bu şarkı ve sonraki kilitsiz şarkılar yeniden seçilir; kilitliler yerinde kalır.",
      ),
    ).toBeVisible();
  });

  it("kilit düğmesinin görünen yazısı erişilebilir adının içindedir; kilitli satır rozet taşır", async () => {
    render(<Harness />);
    await suggest();
    const lock = screen.getByRole("button", { name: "Kilitle: Şarkı 2" });
    const nameHasText = () =>
      (lock.getAttribute("aria-label") ?? "").includes(String(lock.textContent));
    expect(nameHasText()).toBe(true);
    fireEvent.click(lock);
    expect(lock).toHaveAttribute("aria-pressed", "true");
    expect(nameHasText()).toBe(true);
    expect(screen.getByText("kilitli")).toBeInTheDocument();
  });

  it("kilitli satırın 'Buradan değiştir'i tıklansa da çekirdeğe gitmez", async () => {
    render(<Harness />);
    await suggest();
    fireEvent.click(screen.getByRole("button", { name: "Kilitle: Şarkı 2" }));
    fireEvent.click(screen.getByRole("button", { name: "Buradan değiştir: Şarkı 2" }));
    expect(backend.replace).not.toHaveBeenCalled();
  });

  it("değiştirme sürerken 'Seti çal' çalmaz (set henüz değişiyor)", async () => {
    const onPlay = vi.fn();
    render(<Harness onPlay={onPlay} />);
    await suggest();
    let finish: (set: DjSet) => void = () => {};
    backend.replace.mockReturnValue(new Promise<DjSet>((resolve) => (finish = resolve)));
    fireEvent.click(screen.getByRole("button", { name: "Buradan değiştir: Şarkı 2" }));
    const play = screen.getByRole("button", { name: "Seti çal" });
    expect(play).toHaveAttribute("aria-disabled", "true");
    fireEvent.click(play);
    expect(onPlay).not.toHaveBeenCalled();
    finish(djSet([step(0), step(1, { path: "/m/9.flac", title: "Yeni Şarkı" }), step(2)]));
    await screen.findByText("Yeni Şarkı");
    fireEvent.click(screen.getByRole("button", { name: "Seti çal" }));
    expect(onPlay).toHaveBeenCalledWith(["/m/0.flac", "/m/9.flac", "/m/2.flac"]);
  });

  it("ton herkesin dilinde, Camelot kodu yanında; ton yoksa yazılmaz", async () => {
    backend.suggest.mockResolvedValue(djSet([step(0, { key: "8B" }), step(1, { key: null })]));
    render(<Harness />);
    await suggest();
    expect(screen.getByText(/Sanatçı 1 · 120 BPM · Do majör \(8B\) · 03:20/)).toBeInTheDocument();
    expect(screen.getByText("Sanatçı 2 · 121 BPM · 03:20")).toBeInTheDocument();
  });

  it("'Seti çal' bütün yolları setin sırasıyla verir", async () => {
    const onPlay = vi.fn();
    render(<Harness onPlay={onPlay} />);
    await suggest();
    fireEvent.click(screen.getByRole("button", { name: "Seti çal" }));
    expect(onPlay).toHaveBeenCalledWith(["/m/0.flac", "/m/1.flac", "/m/2.flac"]);
  });

  it("hazırlanırken düğme kapanır ve 'Hazırlanıyor…' yazar", async () => {
    let finish: (set: DjSet) => void = () => {};
    backend.suggest.mockReturnValue(new Promise<DjSet>((resolve) => (finish = resolve)));
    render(<Harness />);
    fireEvent.click(screen.getByRole("button", { name: "Set öner" }));
    const busy = await screen.findByRole("button", { name: "Hazırlanıyor…" });
    expect(busy).toHaveAttribute("aria-disabled", "true");
    expect(busy).toHaveAttribute("aria-busy", "true");
    finish(djSet([step(0)]));
    await screen.findByRole("list", { name: "Önerilen set" });
  });

  it("çekirdeğin hatasını olduğu gibi gösterir; set yoksa liste çıkmaz", async () => {
    backend.suggest.mockRejectedValue(
      "Set kurmak için şarkıların analizi bitmeli. Analiz arka planda sürüyor; biraz sonra yeniden deneyin.",
    );
    render(<Harness />);
    fireEvent.click(screen.getByRole("button", { name: "Set öner" }));
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Set kurmak için şarkıların analizi bitmeli",
    );
    expect(screen.queryByRole("list", { name: "Önerilen set" })).not.toBeInTheDocument();
    // Hata sonrası yeniden denenebilir.
    expect(screen.getByRole("button", { name: "Set öner" })).toBeEnabled();
  });

  it("değiştirme hatası setin kendisini bozmaz", async () => {
    render(<Harness />);
    await suggest();
    backend.replace.mockRejectedValue("Değiştirilecek sıra sette yok.");
    fireEvent.click(screen.getByRole("button", { name: "Buradan değiştir: Şarkı 1" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Değiştirilecek sıra sette yok.");
    expect(screen.getByText("Şarkı 1")).toBeInTheDocument();
    expect(screen.getByText("Şarkı 3")).toBeInTheDocument();
  });

  it("masaüstü dışında öneri istenemez", () => {
    render(<Harness available={false} />);
    expect(screen.getByRole("button", { name: "Set öner" })).toHaveAttribute(
      "aria-disabled",
      "true",
    );
    expect(screen.getByText(/yalnızca masaüstü programında/)).toBeInTheDocument();
  });

  it("zor geçiş ve keşif rozetleri görünür", async () => {
    backend.suggest.mockResolvedValue(
      djSet([step(0), step(1, { hardPair: true, discovery: true })], { hardPairs: 1 }),
    );
    render(<Harness />);
    await suggest();
    expect(screen.getByText("keşif")).toBeInTheDocument();
    expect(screen.getAllByText("zor geçiş").length).toBeGreaterThan(0);
    expect(screen.getByRole("status")).toHaveTextContent("1 zor geçiş");
  });
  it("çalan şarkı sonradan değişse de 'Değiştir' başlangıç göndermez (set ilk adımı zaten taşır)", async () => {
    backend.replace.mockResolvedValue(djSet([step(0), step(1), step(2)]));
    const { rerender } = render(<Harness currentPath="/a.flac" />);
    fireEvent.click(screen.getByRole("radio", { name: /Çalan şarkı/ }));
    await suggest();
    expect(backend.suggest.mock.calls[0]![0].start).toBe("/a.flac");
    // "Seti çal" sonrası çalan şarkı setin başka bir şarkısına geçti.
    rerender(<Harness currentPath="/b.flac" />);
    fireEvent.click(screen.getByRole("button", { name: "Buradan değiştir: Şarkı 2" }));
    await waitFor(() => expect(backend.replace).toHaveBeenCalledTimes(1));
    expect(backend.replace.mock.calls[0]![0].start).toBeNull();
  });

  it("meşgulken tıklamalar yok sayılır; düğme odağı kaybetmez (aria-disabled)", async () => {
    render(<Harness />);
    await suggest();
    let finish: (set: DjSet) => void = () => {};
    backend.replace.mockReturnValue(new Promise<DjSet>((resolve) => (finish = resolve)));
    const first = screen.getByRole("button", { name: "Buradan değiştir: Şarkı 1" });
    first.focus();
    fireEvent.click(first);
    expect(first).toHaveFocus();
    expect(first).not.toBeDisabled();
    expect(first).toHaveAttribute("aria-disabled", "true");
    fireEvent.click(screen.getByRole("button", { name: "Buradan değiştir: Şarkı 2" }));
    fireEvent.click(screen.getByRole("button", { name: "Yeniden öner" }));
    expect(backend.replace).toHaveBeenCalledTimes(1);
    expect(backend.suggest).toHaveBeenCalledTimes(1);
    finish(djSet([step(0, { title: "Yeni" }), step(1), step(2)]));
    await screen.findByText("Yeni");
  });

  it("'Değiştir' sonrası odak aynı sıradaki 'Değiştir' düğmesine döner", async () => {
    render(<Harness />);
    await suggest();
    backend.replace.mockResolvedValue(
      djSet([step(0), step(1, { path: "/m/9.flac", title: "Yeni Şarkı" }), step(2)]),
    );
    const old = screen.getByRole("button", { name: "Buradan değiştir: Şarkı 2" });
    old.focus();
    fireEvent.click(old);
    await screen.findByText("Yeni Şarkı");
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Buradan değiştir: Yeni Şarkı" })).toHaveFocus(),
    );
  });

  it("öneri gelince odak set özetine gider", async () => {
    render(<Harness />);
    await suggest();
    await waitFor(() => expect(screen.getByRole("status")).toHaveFocus());
  });

  it("alt yazı 'Seti çal'ın karışık çalmayı kapattığını söyler", async () => {
    render(<Harness />);
    await suggest();
    expect(screen.getByText(/karışık çalmayı kapatır/)).toBeInTheDocument();
    // Seçicinin tempo uyumu geçişin hizalanacağı anlamına gelmez: alt yazı bunu söyler.
    expect(screen.getByText(/en çok %2/)).toBeInTheDocument();
    expect(screen.getByText(/vuruşa hizalanmadan/)).toBeInTheDocument();
  });

  it("başka uygun şarkı yoksa mesaj gelir, set olduğu gibi kalır", async () => {
    render(<Harness />);
    await suggest();
    backend.replace.mockRejectedValue(
      "Bu adım için başka uygun şarkı bulunamadı; set olduğu gibi kaldı.",
    );
    fireEvent.click(screen.getByRole("button", { name: "Buradan değiştir: Şarkı 2" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("set olduğu gibi kaldı");
    expect(screen.getAllByRole("button", { name: /^Buradan değiştir: / })).toHaveLength(3);
    expect(screen.getByText("Şarkı 2")).toBeInTheDocument();
  });

  it("'Değiştir' isteği setteki keşif işaretini çekirdeğe geri gönderir", async () => {
    backend.suggest.mockResolvedValue(djSet([step(0, { discovery: true }), step(1), step(2)]));
    render(<Harness />);
    await suggest();
    backend.replace.mockResolvedValue(djSet([step(0, { discovery: true }), step(1), step(2)]));
    fireEvent.click(screen.getByRole("button", { name: "Buradan değiştir: Şarkı 3" }));
    await waitFor(() => expect(backend.replace).toHaveBeenCalledTimes(1));
    expect(backend.replace.mock.calls[0]![1].map((s: DjStepRef) => s.discovery)).toEqual([
      true,
      false,
      false,
    ]);
  });

  it("kaynak albüm seçilince ilk hazır albüm (Türkçe sıra) istekte havuz olarak gider", async () => {
    backend.suggest.mockResolvedValue(djSet([step(0)]));
    render(<Harness />);
    fireEvent.change(screen.getByLabelText("Kaynak"), { target: { value: "album" } });
    const album = screen.getByLabelText("Albüm") as HTMLSelectElement;
    expect(album.selectedOptions[0]!.textContent).toBe("Çarşı — Bir · 4 şarkı");
    fireEvent.change(album, { target: { value: "1" } });
    expect(album.selectedOptions[0]!.textContent).toBe("Gece — Ay Işığı · 10 şarkı (9 hazır)");
    await suggest();
    expect(backend.suggest.mock.calls[0]![0].pool).toEqual({
      kind: "album",
      album: "Gece",
      artist: "Ay Işığı",
    });
  });

  it("çalma listesi, tür ve yıllar havuz olarak gider", async () => {
    backend.suggest.mockResolvedValue(djSet([step(0)]));
    render(<Harness />);
    const kind = screen.getByLabelText("Kaynak");
    fireEvent.change(kind, { target: { value: "playlist" } });
    await suggest();
    expect(backend.suggest.mock.calls.at(-1)![0].pool).toEqual({ kind: "playlist", id: 3 });
    fireEvent.change(kind, { target: { value: "genre" } });
    fireEvent.click(screen.getByRole("button", { name: "Yeniden öner" }));
    await waitFor(() =>
      expect(backend.suggest.mock.calls.at(-1)![0].pool).toEqual({ kind: "genre", genre: "Rock" }),
    );
    fireEvent.change(kind, { target: { value: "years" } });
    fireEvent.change(screen.getByLabelText("İlk yıl"), { target: { value: "1990" } });
    fireEvent.click(screen.getByRole("button", { name: "Yeniden öner" }));
    await waitFor(() =>
      expect(backend.suggest.mock.calls.at(-1)![0].pool).toEqual({
        kind: "years",
        from: 1990,
        to: 2024,
      }),
    );
  });

  it("klasör seçilmeden öneri istenmez ve nedeni yazılır; seçilince klasör gider", async () => {
    backend.suggest.mockResolvedValue(djSet([step(0)]));
    const pick = vi.fn(() => Promise.resolve("D:\\Müzik\\Rock"));
    render(<Harness onPickFolder={pick} />);
    fireEvent.change(screen.getByLabelText("Kaynak"), { target: { value: "folder" } });
    const button = screen.getByRole("button", { name: "Set öner" });
    expect(button).toHaveAttribute("aria-disabled", "true");
    expect(button).toHaveAccessibleDescription("Önce bir klasör seçin.");
    fireEvent.click(button);
    expect(backend.suggest).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Klasör seç…" }));
    expect(await screen.findByText("D:\\Müzik\\Rock")).toBeInTheDocument();
    await suggest();
    expect(backend.suggest.mock.calls[0]![0].pool).toEqual({
      kind: "folder",
      path: "D:\\Müzik\\Rock",
    });
  });

  it("seçenekler sonradan gelirse ilk uygun seçenek o an seçilir", () => {
    const { rerender } = render(<Harness choices={null} />);
    fireEvent.change(screen.getByLabelText("Kaynak"), { target: { value: "artist" } });
    expect(screen.getByRole("button", { name: "Set öner" })).toHaveAttribute(
      "aria-disabled",
      "true",
    );
    rerender(<Harness choices={CHOICES} />);
    expect(screen.getByRole("button", { name: "Set öner" })).not.toHaveAttribute(
      "aria-disabled",
      "true",
    );
    expect((screen.getByLabelText("Sanatçı") as HTMLSelectElement).value).toBe("Ay Işığı");
  });

  it("ilk yıl silinince son yıl korunur ve kutu boş kalabilir (bağımsız inceleme)", () => {
    render(<Harness />);
    fireEvent.change(screen.getByLabelText("Kaynak"), { target: { value: "years" } });
    fireEvent.change(screen.getByLabelText("Son yıl"), { target: { value: "2000" } });
    fireEvent.change(screen.getByLabelText("İlk yıl"), { target: { value: "" } });
    expect((screen.getByLabelText("İlk yıl") as HTMLInputElement).value).toBe("");
    expect((screen.getByLabelText("Son yıl") as HTMLInputElement).value).toBe("2000");
    expect(screen.getByRole("button", { name: "Set öner" })).toHaveAccessibleDescription(
      "İki yılı da dört haneyle yazın.",
    );
  });

  it("seçili albüm kütüphaneden kalkınca görünen ve giden aynıdır (bağımsız inceleme)", async () => {
    backend.suggest.mockResolvedValue(djSet([step(0)]));
    const { rerender } = render(<Harness />);
    fireEvent.change(screen.getByLabelText("Kaynak"), { target: { value: "album" } });
    fireEvent.change(screen.getByLabelText("Albüm"), { target: { value: "1" } });
    rerender(<Harness choices={{ ...CHOICES, albums: [CHOICES.albums[1]!] }} />);
    const album = screen.getByLabelText("Albüm") as HTMLSelectElement;
    expect(album.selectedOptions[0]!.textContent).toBe("Çarşı — Bir · 4 şarkı");
    await suggest();
    expect(backend.suggest.mock.calls[0]![0].pool).toEqual({
      kind: "album",
      album: "Çarşı",
      artist: "Bir",
    });
  });

  it("silinen çalma listesi seçili kalmaz", () => {
    const { rerender } = render(<Harness />);
    fireEvent.change(screen.getByLabelText("Kaynak"), { target: { value: "playlist" } });
    rerender(<Harness playlists={[]} />);
    expect(screen.getByRole("button", { name: "Set öner" })).toHaveAccessibleDescription(
      "Seçili çalma listesi silinmiş; başka bir liste seçin.",
    );
  });

  it("türler arasında gidip gelince seçim hatırlanır", async () => {
    render(<Harness onPickFolder={() => Promise.resolve("D:\\Müzik")} />);
    const kind = screen.getByLabelText("Kaynak");
    fireEvent.change(kind, { target: { value: "folder" } });
    fireEvent.click(screen.getByRole("button", { name: "Klasör seç…" }));
    expect(await screen.findByText("D:\\Müzik")).toBeInTheDocument();
    fireEvent.change(kind, { target: { value: "artist" } });
    fireEvent.change(screen.getByLabelText("Sanatçı"), { target: { value: "Bir" } });
    fireEvent.change(kind, { target: { value: "folder" } });
    expect(screen.getByText("D:\\Müzik")).toBeInTheDocument();
    fireEvent.change(kind, { target: { value: "artist" } });
    expect((screen.getByLabelText("Sanatçı") as HTMLSelectElement).value).toBe("Bir");
  });

  it("seçenekler okunamazsa nedeni söylenir; değiştir düğmesi havuz sorununu anlatır", async () => {
    backend.suggest.mockResolvedValue(djSet([step(0), step(1)]));
    render(<Harness choicesError="Veritabanı kilitli." />);
    expect(screen.getByRole("alert")).toHaveTextContent(
      "Seçenekler okunamadı: Veritabanı kilitli.",
    );
    await suggest();
    fireEvent.change(screen.getByLabelText("Kaynak"), { target: { value: "folder" } });
    expect(
      screen.getByRole("button", { name: "Buradan değiştir: Şarkı 2" }),
    ).toHaveAccessibleDescription(/Önce bir klasör seçin\./);
  });
});
