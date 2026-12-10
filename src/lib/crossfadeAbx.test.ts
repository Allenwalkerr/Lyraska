import type { KindSummary } from "./backend";
import {
  KIND_CHOICES,
  frozenText,
  labelAccusative,
  progressText,
  queuePairs,
  stretchPairs,
  tempoDiff,
  summaryLines,
  thresholdText,
  trackName,
} from "./crossfadeAbx";

function kindSummary(over: Partial<KindSummary>): KindSummary {
  return {
    kind: "smartVsFlat",
    pairs: 20,
    smartPreferred: 15,
    pValue: 0.0207,
    repeats: 0,
    levelCues: 0,
    familiar: 0,
    thresholds: [{ pairs: 20, killBelow: null, targetAtLeast: 15 }],
    recordedPairs: 20,
    nextReveal: 30,
    ...over,
  };
}

describe("kör geçiş testi yardımcıları", () => {
  it("sıradan ardışık çiftler önerir; aynı şarkı iki yanda olmaz", () => {
    expect(queuePairs(["a", "b", "b", "c"], 0)).toEqual([
      { outgoing: "a", incoming: "b" },
      { outgoing: "b", incoming: "c" },
    ]);
    expect(queuePairs(["a", "b", "c"], 1)).toEqual([{ outgoing: "b", incoming: "c" }]);
    expect(queuePairs(["a"], 0)).toEqual([]);
    expect(queuePairs(["a", "b", "c", "d", "e", "f"], -1, 2)).toHaveLength(2);
  });

  it("tempo farkı simetrik ve oktavdan bağımsız", () => {
    expect(tempoDiff(120, 124.8)).toBeCloseTo(0.04, 9);
    expect(tempoDiff(124.8, 120)).toBeCloseTo(0.04, 9);
    expect(tempoDiff(60, 124.8)).toBeCloseTo(0.04, 9);
    expect(tempoDiff(250, 120)).toBeCloseTo(250 / 240 - 1, 9);
    expect(tempoDiff(120, 120)).toBe(0);
  });

  it("germe türünde sıradan temposu %1–4 farklı çiftler önerir, büyük farktan başlar", () => {
    const bpm = new Map<string, number | null>([
      ["a", 120],
      ["b", 120.5], // a ile %0,4: duyulmaz, önerilmez
      ["c", 124.2], // a ile %3,5
      ["d", 130], // a ile %8,3: hizalanmaz
      ["e", null], // BPM yok: önerilmez
      ["f", 61.5], // a ile oktav düzeltmeli %2,5
    ]);
    const pairs = stretchPairs(["x", "a", "b", "c", "d", "e", "f"], 1, (p) => bpm.get(p) ?? null);
    // Her çift %1–4 aralığında (sınırlardan pay: 1,1–3,9).
    for (const pair of pairs) {
      const diff = tempoDiff(bpm.get(pair.outgoing)!, bpm.get(pair.incoming)!);
      expect(diff).toBeGreaterThanOrEqual(0.011);
      expect(diff).toBeLessThanOrEqual(0.039);
    }
    expect(pairs[0]).toEqual({ outgoing: "a", incoming: "c" });
    expect(pairs).toContainEqual({ outgoing: "a", incoming: "f" });
    // Çalan şarkıdan önceki şarkı ("x") öneriye girmez; en çok 4 çift, aynı şarkı iki yanda olmaz.
    expect(pairs.every((p) => p.outgoing !== "x" && p.incoming !== "x")).toBe(true);
    expect(pairs.every((p) => p.outgoing !== p.incoming)).toBe(true);
    expect(pairs.length).toBeLessThanOrEqual(4);
    expect(stretchPairs(["a", "b"], 0, (p) => bpm.get(p) ?? null)).toEqual([]);
  });

  it("dinlerken gösterilen adlar ipucu vermez", () => {
    for (const choice of KIND_CHOICES) {
      expect(choice.neutral).not.toMatch(
        /akıllı|düz|takas|süzgeç|yankı|efekt|germe|varispeed|hız/i,
      );
    }
    // Her tür kurulumda seçilebilir (çekirdeğin bütün türleri).
    expect(KIND_CHOICES.map((c) => c.kind)).toEqual([
      "smartVsFlat",
      "bassSwapVsNoSwap",
      "sweepVsPlain",
      "echoVsPlain",
      "stretchVsVarispeed",
    ]);
    expect(labelAccusative("one")).toBe("1'i");
    expect(labelAccusative("two")).toBe("2'yi");
  });

  it("ilerleme 20 çifte kadar sonucu saklar", () => {
    expect(progressText(7, 20)).toMatch(/7 çift kaydedildi\. Sonuç 20 çiftte görünür \(13 çift/);
    expect(progressText(20, 20)).toMatch(/sonuç görünür/);
  });

  it("bas takası eşiği: 20 çiftte 12'den azsa öldürme, 15'te hedef", () => {
    const swap = (smart: number, pairs = 20) =>
      thresholdText(
        { pairs: 20, killBelow: 12, targetAtLeast: 15 },
        kindSummary({ kind: "bassSwapVsNoSwap", smartPreferred: smart, pairs }),
      );
    expect(swap(11)).toMatch(/öldürme eşiğinin altında/);
    expect(swap(12)).toMatch(/hedefin altında/);
    expect(swap(15)).toMatch(/hedefe ulaşıldı/);
    // Çift sayısı eşiğinkinden farklıysa hüküm verilmez.
    expect(swap(11, 23)).toMatch(/Şu an 23 çift var; eşik 20 çift için/);
    expect(swap(11, 23)).not.toMatch(/Sonuç:/);
    expect(swap(11)).toMatch(/12 kezden azsa bas takası varsayılan olmaz/);
  });

  it("çıkış efektlerinin eşiği kendi adını söyler", () => {
    const text = (kind: "sweepVsPlain" | "echoVsPlain") =>
      thresholdText(
        { pairs: 20, killBelow: 12, targetAtLeast: 15 },
        kindSummary({ kind, smartPreferred: 15, pairs: 20 }),
      );
    expect(text("sweepVsPlain")).toMatch(/en az 15 kez süzgeçli çıkış tercih edilmeli/);
    expect(text("sweepVsPlain")).toMatch(/12 kezden azsa süzgeçli çıkış varsayılan olmaz/);
    expect(text("echoVsPlain")).toMatch(/12 kezden azsa yankılı çıkış varsayılan olmaz/);
  });

  it("germenin eşiği: 20'de 15 hedef, 6'dan azsa varispeed yeğleniyor ve germe ürüne girmez", () => {
    const text = (smart: number) =>
      thresholdText(
        { pairs: 20, killBelow: 6, targetAtLeast: 15 },
        kindSummary({ kind: "stretchVsVarispeed", smartPreferred: smart, pairs: 20 }),
      );
    expect(text(15)).toMatch(
      /en az 15 kez germeli geçiş tercih edilmeli \(hedef\)\. 6 kezden azsa varispeed yeğleniyor demektir, zaman germe ürüne girmez\. Sonuç: 15, hedefe/,
    );
    expect(text(9)).toMatch(/Sonuç: 9, hedefin altında/);
    expect(text(6)).toMatch(/Sonuç: 6, hedefin altında/);
    expect(text(5)).toMatch(
      /Sonuç: 5, öldürme eşiğinin altında: varispeed yeğleniyor demektir, zaman germe ürüne girmez\./,
    );
  });

  it("özet dürüst: çift sayısı, olasılık, düzey ipucu, tekrar, tek dinleyici", () => {
    const { title, lines } = summaryLines(
      kindSummary({ smartPreferred: 16, levelCues: 2, repeats: 3, familiar: 4 }),
    );
    expect(title).toBe("Akıllı ↔ düz");
    const text = lines.join("\n");
    expect(text).toMatch(/İlk 20 çiftin 16 tanesinde akıllı geçiş tercih edildi/);
    expect(text).toMatch(/%2,1/);
    expect(text).toMatch(/Düzey ipucu: 2 çiftte/);
    expect(text).toMatch(/Tekrar: 3 yanıt/);
    expect(text).toMatch(/Tanıdık: 4 çiftte/);
    expect(text).toMatch(/Tek dinleyici, 20 çift: bu bir tercih ölçümüdür/);
  });

  it("şarkı adı: sanatçı ve ad, etiket yoksa dosya adı", () => {
    expect(trackName({ path: "/m/x.flac", title: "Ay", artist: "Bir" })).toBe("Bir — Ay");
    expect(trackName({ path: "/m/x.flac", title: null, artist: null })).toBe("x");
  });

  it("donmuş sonucu dürüstçe söyler", () => {
    expect(frozenText(kindSummary({ recordedPairs: 20, nextReveal: 30 }))).toBe(
      "Sonuç ilk 20 çiftte sabitlendi. Sonuç 30. çiftte ilk 30 çiftle yenilenir.",
    );
    expect(
      frozenText(kindSummary({ kind: "bassSwapVsNoSwap", recordedPairs: 24, nextReveal: null })),
    ).toBe("Sonuç ilk 20 çiftte sabitlendi; sonraki 4 çift kayda girdi ama bu sayıyı değiştirmez.");
  });
});
