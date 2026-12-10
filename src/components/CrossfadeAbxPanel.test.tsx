import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type {
  ComparisonKind,
  CrossfadeAbxOverview,
  CrossfadeAbxStatus,
  CrossfadeSummary,
  PairCheck,
  PairLabel,
} from "../lib/backend";
import { useAbx } from "../hooks/useAbx";
import { useCrossfadeAbx } from "../hooks/useCrossfadeAbx";
import { AbxPanel } from "./AbxPanel";

// Rust çekirdeğinin kör geçiş testi komutlarını taklit eden sahte arka uç.
const core = vi.hoisted(() => ({
  status: null as CrossfadeAbxStatus | null,
  overview: null as CrossfadeAbxOverview | null,
  /** Çift denetimi: yola göre sonuç; yoksa hizalanabilir. */
  checks: new Map<string, PairCheck>(),
  startError: null as string | null,
  answerError: null as string | null,
  /** Yanıttan sonra sonuç dosyasının özeti (20. çift); çekirdek onu test sürerken vermez. */
  revealAfterAnswer: null as CrossfadeSummary | null,
  start: vi.fn(),
  select: vi.fn(),
  pause: vi.fn(),
  answer: vi.fn(),
  stop: vi.fn(),
  check: vi.fn(),
  abxPause: vi.fn(),
  /** Açıksa çift hazırlığı `release` çağrılana kadar sürer. */
  holdStart: false,
  release: null as (() => void) | null,
  /** Açıksa durum sorguları o anki durumu alır ama yanıtı `heldPolls` bırakılana kadar bekletir. */
  holdStatus: false,
  heldPolls: [] as (() => void)[],
}));

vi.mock("../lib/backend", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../lib/backend")>();
  const now = () => core.status ?? actual.CROSSFADE_ABX_INACTIVE;
  return {
    ...actual,
    abxPause: async () => {
      core.abxPause();
      return actual.ABX_INACTIVE;
    },
    crossfadeAbxStatus: () => {
      const snapshot = now();
      if (!core.holdStatus) return Promise.resolve(snapshot);
      return new Promise<CrossfadeAbxStatus>((resolve) =>
        core.heldPolls.push(() => resolve(snapshot)),
      );
    },
    // Çekirdeğin kuralı: test kuruluyken özet verilmez, yalnızca tutulduğu söylenir.
    crossfadeAbxOverview: async () => {
      const base = core.overview ?? actual.CROSSFADE_OVERVIEW_EMPTY;
      const summary = core.revealAfterAnswer ?? base.summary;
      return core.status?.active
        ? { ...base, summary: null, summaryHeld: summary !== null }
        : { ...base, summary, summaryHeld: false };
    },
    crossfadeAbxCheck: async (
      pair: import("../lib/backend").CrossfadePair,
      kind: ComparisonKind,
    ) => {
      core.check(pair, kind);
      return (
        core.checks.get(`${pair.incoming}|${kind}`) ??
        core.checks.get(pair.incoming) ?? { alignable: true, reason: null }
      );
    },
    crossfadeAbxStart: async (
      pair: import("../lib/backend").CrossfadePair,
      kind: ComparisonKind,
    ) => {
      core.start(pair, kind);
      if (core.holdStart) await new Promise<void>((resolve) => (core.release = resolve));
      if (core.startError) throw core.startError;
      core.status = listening(kind);
      return now();
    },
    crossfadeAbxSelect: async (label: PairLabel) => {
      core.select(label);
      core.status = { ...now(), playing: label };
      return now();
    },
    crossfadeAbxPause: async () => {
      core.pause();
      core.status = { ...now(), playing: null };
      return now();
    },
    crossfadeAbxAnswer: async (preference: PairLabel, familiar: boolean | null) => {
      core.answer(preference, familiar);
      if (core.answerError) throw core.answerError;
      const current = now();
      core.status = {
        ...current,
        answered: true,
        recordedPairs: current.recordedPairs + 1,
      };
      return now();
    },
    crossfadeAbxStop: async () => {
      core.stop();
      core.status = null;
      return actual.CROSSFADE_ABX_INACTIVE;
    },
  };
});

function listening(kind: ComparisonKind = "smartVsFlat"): CrossfadeAbxStatus {
  return {
    active: true,
    kind,
    outgoingName: "giden.flac",
    incomingName: "gelen.flac",
    clipSecs: 42,
    positionSecs: 3,
    midSecs: 21,
    playing: null,
    answered: false,
    recordedPairs: 18,
    revealPairs: 20,
    sampleRate: 48000,
    notice: null,
  };
}

function summary(kind: ComparisonKind, pairs: number, smart: number): CrossfadeSummary {
  return {
    kinds: [
      {
        kind,
        pairs,
        smartPreferred: smart,
        pValue: 0.0207,
        repeats: 2,
        levelCues: 1,
        familiar: 3,
        thresholds:
          kind === "bassSwapVsNoSwap"
            ? [{ pairs: 20, killBelow: 12, targetAtLeast: 15 }]
            : [
                { pairs: 20, killBelow: null, targetAtLeast: 15 },
                { pairs: 30, killBelow: null, targetAtLeast: 20 },
              ],
        recordedPairs: pairs,
        nextReveal: kind === "smartVsFlat" && pairs < 30 ? 30 : null,
      },
    ],
    skipped: 1,
  };
}

const TRACKS = [
  { path: "/m/a.flac", title: "Ay", artist: "Bir", bpm: 120 },
  { path: "/m/b.flac", title: "Bulut", artist: "İki", bpm: 120.4 },
  { path: "/m/c.flac", title: "Ceren", artist: "Üç", bpm: 124 },
];

function Harness({ queue = [] as string[], index = -1 }) {
  const abx = useAbx(["flac"], true);
  const crossfade = useCrossfadeAbx(true);
  return (
    <AbxPanel
      abx={abx}
      available
      crossfade={{ test: crossfade, tracks: TRACKS, queue, queueIndex: index }}
    />
  );
}

async function openCrossfadeTab() {
  fireEvent.click(screen.getByRole("tab", { name: "Geçiş" }));
  return screen.findByRole("tabpanel");
}

beforeEach(() => {
  core.status = null;
  core.overview = null;
  core.checks = new Map();
  core.startError = null;
  core.answerError = null;
  core.revealAfterAnswer = null;
  core.holdStart = false;
  core.release = null;
  core.holdStatus = false;
  core.heldPolls = [];
  for (const fn of [
    core.start,
    core.select,
    core.pause,
    core.answer,
    core.stop,
    core.check,
    core.abxPause,
  ])
    fn.mockClear();
});

describe("Kör test paneli: Geçiş sekmesi", () => {
  it("ABX ile Geçiş arasında sekme; ok tuşlarıyla gezilir", async () => {
    render(<Harness />);
    const tabs = screen.getByRole("tablist", { name: "Kör test türü" });
    const [abxTab, crossTab] = within(tabs).getAllByRole("tab");
    expect(abxTab!.getAttribute("aria-selected")).toBe("true");
    expect(crossTab!.tabIndex).toBe(-1);
    abxTab!.focus();
    fireEvent.keyDown(tabs, { key: "ArrowRight" });
    expect(crossTab!.getAttribute("aria-selected")).toBe("true");
    expect(document.activeElement).toBe(crossTab);
    expect(screen.getByRole("tabpanel").getAttribute("aria-labelledby")).toBe(crossTab!.id);
    expect(await screen.findByRole("button", { name: "Çifti hazırla" })).toBeTruthy();
    fireEvent.keyDown(tabs, { key: "Home" });
    expect(abxTab!.getAttribute("aria-selected")).toBe("true");
    expect(screen.getByRole("button", { name: "Testi başlat" })).toBeTruthy();
  });

  it("sıradaki çifti önerir, denetler ve seçilen türle kurar", async () => {
    render(<Harness queue={["/m/a.flac", "/m/b.flac", "/m/c.flac"]} index={0} />);
    await openCrossfadeTab();
    const prepare = screen.getByRole("button", { name: "Çifti hazırla" }) as HTMLButtonElement;
    expect(prepare.disabled).toBe(true);
    fireEvent.click(screen.getByLabelText(/Bas takaslı ↔ takassız/));
    fireEvent.click(screen.getByRole("button", { name: "İki — Bulut → Üç — Ceren" }));
    await screen.findByText(/geçiş vuruşa hizalanabiliyor/);
    expect(core.check).toHaveBeenLastCalledWith(
      { outgoing: "/m/b.flac", incoming: "/m/c.flac" },
      "bassSwapVsNoSwap",
    );
    await waitFor(() => expect(prepare.disabled).toBe(false));
    fireEvent.click(prepare);
    await screen.findByRole("button", { name: "1" });
    expect(core.start).toHaveBeenCalledWith(
      { outgoing: "/m/b.flac", incoming: "/m/c.flac" },
      "bassSwapVsNoSwap",
    );
  });

  it("hizalanamayan çiftin nedenini gösterir ve kurdurmaz", async () => {
    core.checks.set("/m/c.flac", {
      alignable: false,
      reason: "Bu iki şarkı arasında geçiş vuruşa hizalanamıyor (tempo farkı %10).",
    });
    render(<Harness />);
    await openCrossfadeTab();
    fireEvent.change(screen.getByLabelText("Giden"), { target: { value: "/m/a.flac" } });
    fireEvent.change(screen.getByLabelText("Gelen"), { target: { value: "/m/c.flac" } });
    await screen.findByText(/tempo farkı %10/);
    expect(
      (screen.getByRole("button", { name: "Çifti hazırla" }) as HTMLButtonElement).disabled,
    ).toBe(true);
  });

  it("germe türünde temposu %1–4 farklı çiftleri önerir", async () => {
    render(<Harness queue={["/m/a.flac", "/m/b.flac", "/m/c.flac"]} index={0} />);
    await openCrossfadeTab();
    expect(screen.getByRole("button", { name: "Bir — Ay → İki — Bulut" })).toBeTruthy();
    fireEvent.click(screen.getByLabelText(/Germeli ↔ varispeed/));
    expect(screen.getByText(/temposu %1–4 farklı\)/)).toBeTruthy();
    // a → b %0,3 (duyulmaz): önerilmez; a → c %3,3 ve b → c %3,0: önerilir, büyük fark önce.
    expect(screen.queryByRole("button", { name: "Bir — Ay → İki — Bulut" })).toBeNull();
    const chips = within(screen.getByRole("list")).getAllByRole("button");
    expect(chips.map((c) => c.textContent)).toEqual([
      "Bir — Ay → Üç — Ceren",
      "İki — Bulut → Üç — Ceren",
    ]);
  });

  it("tür değişince çift o türün kuralıyla yeniden denetlenir", async () => {
    // Çekirdek: %3'lük çift yalnızca germe türünde hizalanır (germenin sınırı %4, varispeed'in %2).
    core.checks.set("/m/c.flac", {
      alignable: false,
      reason: "Bu iki şarkı arasında geçiş vuruşa hizalanamıyor (tempo farkı %3).",
    });
    core.checks.set("/m/c.flac|stretchVsVarispeed", { alignable: true, reason: null });
    render(<Harness />);
    await openCrossfadeTab();
    fireEvent.change(screen.getByLabelText("Giden"), { target: { value: "/m/a.flac" } });
    fireEvent.change(screen.getByLabelText("Gelen"), { target: { value: "/m/c.flac" } });
    await screen.findByText(/tempo farkı %3/);
    fireEvent.click(screen.getByLabelText(/Germeli ↔ varispeed/));
    await screen.findByText(/geçiş vuruşa hizalanabiliyor/);
    expect(core.check).toHaveBeenLastCalledWith(
      { outgoing: "/m/a.flac", incoming: "/m/c.flac" },
      "stretchVsVarispeed",
    );
    expect(screen.queryByText(/tempo farkı %3/)).toBeNull();
    await waitFor(() =>
      expect(
        (screen.getByRole("button", { name: "Çifti hazırla" }) as HTMLButtonElement).disabled,
      ).toBe(false),
    );
  });

  it("dinlerken hiçbir ipucu yok: 'akıllı' yazmaz, 1 ve 2 aynı görünür", async () => {
    core.status = listening();
    render(<Harness />);
    const panel = await openCrossfadeTab();
    await within(panel).findByRole("button", { name: "1" });
    const text = panel.textContent ?? "";
    expect(text).not.toMatch(/akıllı/i);
    expect(text).not.toMatch(/düz/i);
    expect(panel.innerHTML).not.toMatch(/smart|baseline|seed/i);
    const one = within(panel).getByRole("button", { name: "1" });
    const two = within(panel).getByRole("button", { name: "2" });
    expect(one.className).toBe(two.className);
    expect(one.getAttribute("aria-pressed")).toBe(two.getAttribute("aria-pressed"));
    // Sonuç 20 çiftten önce yok.
    expect(within(panel).queryByRole("status")).toBeNull();
  });

  it("ikisi de dinlenmeden yanıt yok; tercih ve tanıdıklık kaydedilir", async () => {
    core.status = listening();
    render(<Harness />);
    await openCrossfadeTab();
    const prefer2 = (await screen.findByRole("button", {
      name: "2'yi tercih ederim",
    })) as HTMLButtonElement;
    expect(prefer2.disabled).toBe(true);
    fireEvent.click(screen.getByRole("button", { name: "1" }));
    await screen.findByText("Şimdi çalan: 1.");
    expect(prefer2.disabled).toBe(true);
    fireEvent.click(screen.getByRole("button", { name: "2" }));
    await screen.findByText("Şimdi çalan: 2.");
    expect(prefer2.disabled).toBe(false);
    fireEvent.click(screen.getByLabelText("Hayır"));
    fireEvent.click(prefer2);
    await screen.findByText(/Yanıt kaydedildi\. Bu türde 19 çift\./);
    expect(core.answer).toHaveBeenCalledWith("two", false);
    expect(screen.getByText(/Sonuç 20 çiftte görünür \(1 çift kaldı\)/)).toBeTruthy();
    expect(screen.queryByRole("status")).toBeNull();

    // Sonraki çift: kurulum yeniden görünür, test kurulu kalır.
    fireEvent.click(screen.getByRole("button", { name: "Sonraki çift" }));
    expect(await screen.findByRole("button", { name: "Çifti hazırla" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Testi bitir" })).toBeTruthy();
  });

  it("sonuç 20. çiftte bile test sürerken yok; testi bitirince dürüst metin", async () => {
    core.status = { ...listening("bassSwapVsNoSwap"), recordedPairs: 19 };
    core.revealAfterAnswer = summary("bassSwapVsNoSwap", 20, 11);
    render(<Harness />);
    await openCrossfadeTab();
    fireEvent.click(await screen.findByRole("button", { name: "1" }));
    fireEvent.click(screen.getByRole("button", { name: "2" }));
    await screen.findByText("Şimdi çalan: 2.");
    fireEvent.click(screen.getByRole("button", { name: "1'i tercih ederim" }));
    await screen.findByText(/Sonuç hazır; testi bitirince görünür/);
    expect(screen.queryByRole("status")).toBeNull();
    expect(document.body.textContent).not.toMatch(/akıllı|tercih edildi/i);
    // Sonraki çift seçilirken de (test kurulu) sonuç görünmez.
    fireEvent.click(screen.getByRole("button", { name: "Sonraki çift" }));
    await screen.findByRole("button", { name: "Çifti hazırla" });
    await screen.findByText(/Sonuç hazır; testi bitirince görünür/);
    expect(screen.queryByRole("status")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Testi bitir" }));
    const result = await screen.findByRole("status");
    const text = result.textContent ?? "";
    expect(text).toMatch(/İlk 20 çiftin 11 tanesinde bas takaslı geçiş tercih edildi/);
    expect(text).toMatch(/Sonuç ilk 20 çiftte sabitlendi/);
    expect(text).toMatch(/tek yönlü\): %2,1/);
    expect(text).toMatch(/12 kezden azsa bas takası varsayılan olmaz/);
    expect(text).toMatch(/Sonuç: 11, öldürme eşiğinin altında/);
    expect(text).toMatch(/Düzey ipucu: 1 çiftte/);
    expect(text).toMatch(/Tekrar: 2 yanıt/);
    expect(text).toMatch(/Tek dinleyici, 20 çift: bu bir tercih ölçümüdür/);
  });

  it("hata yolları anlaşılır Türkçe gösterilir", async () => {
    core.startError =
      'Kör geçiş testi: Bu çiftte akıllı geçiş planı yapılamadı (tempo farkı %10). Çift "plan yok" olarak kaydedildi; başka bir çift seçin.';
    render(<Harness queue={["/m/a.flac", "/m/b.flac"]} index={0} />);
    await openCrossfadeTab();
    fireEvent.click(screen.getByRole("button", { name: "Bir — Ay → İki — Bulut" }));
    const prepare = screen.getByRole("button", { name: "Çifti hazırla" }) as HTMLButtonElement;
    await waitFor(() => expect(prepare.disabled).toBe(false));
    fireEvent.click(prepare);
    expect(await screen.findByText(/başka bir çift seçin/)).toBeTruthy();
    expect(screen.queryByRole("button", { name: "1" })).toBeNull();

    // Yanıt yazılamazsa çift yanıtlanmamış kalır.
    core.startError = null;
    core.answerError = "Kör geçiş testi: sonuç dosyası okunamadı ya da yazılamadı: izin yok";
    fireEvent.click(prepare);
    fireEvent.click(await screen.findByRole("button", { name: "1" }));
    fireEvent.click(screen.getByRole("button", { name: "2" }));
    await screen.findByText("Şimdi çalan: 2.");
    fireEvent.click(screen.getByRole("button", { name: "2'yi tercih ederim" }));
    expect(await screen.findByText(/izin yok/)).toBeTruthy();
    expect(screen.queryByText(/Yanıt kaydedildi/)).toBeNull();
  });

  it("sekmeden ayrılınca çalan geçiş duraklatılır", async () => {
    core.status = { ...listening(), playing: "one" };
    render(<Harness />);
    await openCrossfadeTab();
    await screen.findByText("Şimdi çalan: 1.");
    await act(async () => {
      fireEvent.click(screen.getByRole("tab", { name: "ABX" }));
    });
    expect(core.pause).toHaveBeenCalled();
  });

  it("hazırlık sürerken gelen eski durum yeni çiftin üstüne yazmaz; bitirme kapalı", async () => {
    core.status = { ...listening(), answered: true, recordedPairs: 5 };
    render(<Harness queue={["/m/a.flac", "/m/b.flac"]} index={0} />);
    await openCrossfadeTab();
    fireEvent.click(await screen.findByRole("button", { name: "Sonraki çift" }));
    fireEvent.click(screen.getByRole("button", { name: "Bir — Ay → İki — Bulut" }));
    const prepare = screen.getByRole("button", { name: "Çifti hazırla" }) as HTMLButtonElement;
    await waitFor(() => expect(prepare.disabled).toBe(false));
    core.holdStart = true;
    fireEvent.click(prepare);
    await screen.findByText("Hazırlanıyor…");
    // Hazırlık sürerken "Testi bitir" basılamaz (çekirdek ile ekran ayrışmasın).
    expect(
      (screen.getByRole("button", { name: "Testi bitir" }) as HTMLButtonElement).disabled,
    ).toBe(true);
    // Hazırlık sürerken birkaç durum sorgusu eski (yanıtlanmış) çifti getirir.
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 600));
    });
    await act(async () => {
      core.release?.();
      // Bir sonraki sorgudan (250 ms) önce: yalnızca hazırlığın yanıtı işlensin.
      await new Promise((resolve) => setTimeout(resolve, 20));
    });
    // Yeni çift hemen görünür: eski çiftin "Yanıt kaydedildi" ekranı geri gelmez.
    expect(screen.getByRole("button", { name: "1'i tercih ederim" })).toBeTruthy();
    expect(screen.queryByText(/Yanıt kaydedildi/)).toBeNull();
  });

  it("hazırlıktan önce gönderilip sonra dönen durum sorgusu yeni çifti ezmez", async () => {
    core.status = { ...listening(), answered: true, recordedPairs: 5 };
    render(<Harness queue={["/m/a.flac", "/m/b.flac"]} index={0} />);
    await openCrossfadeTab();
    fireEvent.click(await screen.findByRole("button", { name: "Sonraki çift" }));
    fireEvent.click(screen.getByRole("button", { name: "Bir — Ay → İki — Bulut" }));
    const prepare = screen.getByRole("button", { name: "Çifti hazırla" }) as HTMLButtonElement;
    await waitFor(() => expect(prepare.disabled).toBe(false));
    core.holdStart = true;
    fireEvent.click(prepare);
    await screen.findByText("Hazırlanıyor…");
    // Hazırlık sürerken bir durum sorgusu gider: eski (yanıtlanmış) çifti alır, yanıtı gecikir.
    core.holdStatus = true;
    await waitFor(() => expect(core.heldPolls.length).toBeGreaterThan(0), { timeout: 1000 });
    // Hazırlık biter: yeni çift.
    await act(async () => {
      core.release?.();
      await new Promise((resolve) => setTimeout(resolve, 0));
    });
    expect(screen.getByRole("button", { name: "1'i tercih ederim" })).toBeTruthy();
    // Gecikmiş sorgu şimdi döner (eski durumla): yeni çiftin üstüne yazılmaz.
    await act(async () => {
      core.holdStatus = false;
      for (const resolve of core.heldPolls.splice(0)) resolve();
      await new Promise((resolve) => setTimeout(resolve, 0));
    });
    expect(screen.queryByText(/Yanıt kaydedildi/)).toBeNull();
    expect(screen.getByRole("button", { name: "1'i tercih ederim" })).toBeTruthy();
  });
});
