// Kör geçiş testinin (M4a) saf yardımcıları: karşılaştırma türlerinin adları, çalma sırasından
// önerilen çiftler ve sonucun dürüst Türkçe anlatımı.
//
// Körlük: dinleme sırasında gösterilen metinler ("1", "2", türün yansız adı) hangi geçişin
// programın planı olduğunu söylemez. "Akıllı" sözcüğü yalnızca kurulumda (tür seçimi) ve 20 çiftten
// sonra görünen özette geçer.

import type { ComparisonKind, KindSummary, PairLabel, Threshold } from "./backend";
import { percentText } from "./abx";
import { fileStem } from "./format";

export interface KindChoice {
  kind: ComparisonKind;
  /** Kurulumdaki adı. */
  label: string;
  /** Kurulumdaki açıklaması. */
  detail: string;
  /** Dinlerken gösterilen yansız adı (hangisinin ne olduğunu söylemez). */
  neutral: string;
  /** Özette tercih edilen geçişin adı. */
  winner: string;
  /** Öldürme eşiğinde "… varsayılan olmaz" denen özellik (eşiği olmayan türde kullanılmaz). */
  feature: string;
  /** Öldürme eşiğinin altının anlamı, varsayılan "<özellik> varsayılan olmaz"dan farklıysa. */
  killMeaning?: string;
}

export const KIND_CHOICES: readonly KindChoice[] = [
  {
    kind: "smartVsFlat",
    label: "Akıllı ↔ düz",
    detail:
      "Programın vuruşa ve cümleye hizalanmış geçişi, aynı yerde yapılan 5 saniyelik düz geçişle karşılaştırılır.",
    neutral: "Geçiş yöntemi",
    winner: "akıllı geçiş",
    feature: "akıllı geçiş",
  },
  {
    kind: "bassSwapVsNoSwap",
    label: "Bas takaslı ↔ takassız",
    detail:
      "Aynı hizalı geçiş iki kez çizilir: birinde iki şarkının bası takas edilir, ötekinde edilmez.",
    neutral: "Bas geçişi",
    winner: "bas takaslı geçiş",
    feature: "bas takası",
  },
  {
    kind: "sweepVsPlain",
    label: "Süzgeçli ↔ süzgeçsiz çıkış",
    detail:
      "Aynı hizalı geçiş iki kez çizilir: birinde giden şarkı geçişin ikinci yarısında giderek incelir (bası ve ortası süzülür), ötekinde süzülmez.",
    neutral: "Giden şarkının sonu",
    winner: "süzgeçli çıkış",
    feature: "süzgeçli çıkış",
  },
  {
    kind: "echoVsPlain",
    label: "Yankılı ↔ yankısız çıkış",
    detail:
      "Aynı hizalı geçiş iki kez çizilir: birinde giden şarkı son çeyrekte bir vuruşta kesilir ve son vuruşu vuruş vuruş azalan yankılarla söner, ötekinde böyle bitmez.",
    neutral: "Giden şarkının çıkışı",
    winner: "yankılı çıkış",
    feature: "yankılı çıkış",
  },
  {
    kind: "stretchVsVarispeed",
    label: "Germeli ↔ varispeed",
    detail:
      "Aynı hizalı geçiş iki kez çizilir: gelen şarkının hızı birinde sesi inceltip kalınlaştırmadan (zaman germe), ötekinde plak hızını değiştirir gibi (ses biraz kayar) ayarlanır. Yalnızca temposu %1–4 farklı çiftlerde.",
    neutral: "Gelen şarkının sesi",
    winner: "germeli geçiş",
    feature: "zaman germe",
    killMeaning: "varispeed yeğleniyor demektir, zaman germe ürüne girmez",
  },
];

export function kindChoice(kind: ComparisonKind): KindChoice {
  return KIND_CHOICES.find((c) => c.kind === kind) ?? KIND_CHOICES[0]!;
}

/** Etiketin ekrandaki adı: yalnızca sayı. */
export function labelText(label: PairLabel): string {
  return label === "one" ? "1" : "2";
}

/** "1'i" / "2'yi": tercih düğmesinin metni için. */
export function labelAccusative(label: PairLabel): string {
  return label === "one" ? "1'i" : "2'yi";
}

export const PAIR_LABELS: readonly PairLabel[] = ["one", "two"];

export interface SuggestedPair {
  outgoing: string;
  incoming: string;
}

/**
 * Çalma sırasından önerilen çiftler: çalan şarkıdan başlayarak ardışık iki şarkı (sıranın kendisi
 * geçişleri böyle çalar). Aynı şarkı iki yanda olmaz; en çok `limit` çift.
 */
export function queuePairs(paths: string[], index: number, limit = 4): SuggestedPair[] {
  const pairs: SuggestedPair[] = [];
  for (let i = Math.max(0, index); i + 1 < paths.length && pairs.length < limit; i++) {
    const outgoing = paths[i]!;
    const incoming = paths[i + 1]!;
    if (outgoing !== incoming) pairs.push({ outgoing, incoming });
  }
  return pairs;
}

/**
 * İki tempo arasındaki fark, çekirdeğin tanımıyla: oran `büyük / küçük − 1`, oktav (yarısı / iki
 * katı) düzeltilerek (planlayıcı oktavı sayar).
 */
export function tempoDiff(a: number, b: number): number {
  let ratio = a / b;
  while (ratio >= Math.SQRT2) ratio /= 2;
  while (ratio < Math.SQRT1_2) ratio *= 2;
  return Math.max(ratio, 1 / ratio) - 1;
}

/**
 * Germe ↔ varispeed türünde önerilen fark aralığı: çekirdek %1'den azını reddeder (fark duyulmaz),
 * %4'ten fazlasını hizalamaz. Kütüphanedeki BPM yuvarlı olduğu için sınırlardan 0,1 puan pay.
 */
const STRETCH_MIN_DIFF = 0.011;
const STRETCH_MAX_DIFF = 0.039;
/** Germe türünde çalan şarkıdan sonra bakılan şarkı sayısı. */
const STRETCH_WINDOW = 20;

/**
 * Germe ↔ varispeed türünün önerileri: sırada çalan şarkıdan sonraki şarkılar arasında (sıranın
 * yönünde, ardışık olmaları gerekmez) temposu %1–4 farklı çiftler, farkı büyük olandan (şartname
 * ≈ %4). BPM'i bilinmeyen şarkı önerilmez. Son söz yine çekirdeğin denetiminde.
 */
export function stretchPairs(
  paths: string[],
  index: number,
  bpmOf: (path: string) => number | null,
  limit = 4,
): SuggestedPair[] {
  const start = Math.max(0, index);
  const window = paths.slice(start, start + STRETCH_WINDOW);
  const found: (SuggestedPair & { diff: number })[] = [];
  window.forEach((outgoing, i) => {
    const a = bpmOf(outgoing);
    if (a === null || !(a > 0)) return;
    for (const incoming of window.slice(i + 1)) {
      const b = bpmOf(incoming);
      if (incoming === outgoing || b === null || !(b > 0)) continue;
      const diff = tempoDiff(a, b);
      if (diff < STRETCH_MIN_DIFF || diff > STRETCH_MAX_DIFF) continue;
      if (found.some((p) => p.outgoing === outgoing && p.incoming === incoming)) continue;
      found.push({ outgoing, incoming, diff });
    }
  });
  return found
    .sort((x, y) => y.diff - x.diff)
    .slice(0, limit)
    .map(({ outgoing, incoming }) => ({ outgoing, incoming }));
}

export interface TrackName {
  path: string;
  title: string | null;
  artist: string | null;
  /** Kütüphanedeki BPM (germe türünün önerileri için); bilinmiyorsa yok ya da `null`. */
  bpm?: number | null;
}

/** Şarkının gösterilen adı: "Sanatçı — Ad", etiket yoksa dosya adı. */
export function trackName(track: TrackName): string {
  const title = track.title?.trim() || fileStem(track.path);
  const artist = track.artist?.trim();
  return artist ? `${artist} — ${title}` : title;
}

/** Bu türdeki ilerleme metni (sonuç 20 çiftten önce gösterilmez). */
export function progressText(pairs: number, reveal: number): string {
  if (pairs >= reveal) return `Bu türde ${pairs} çift kaydedildi; sonuç görünür.`;
  const left = reveal - pairs;
  return `Bu türde ${pairs} çift kaydedildi. Sonuç ${reveal} çiftte görünür (${left} çift kaldı); o zamana kadar ara sonuç gösterilmez ki tercihleriniz etkilenmesin.`;
}

/** Bir eşiğin bilgi metni; çift sayısı eşiğin çift sayısındaysa ona göre hüküm de. */
export function thresholdText(threshold: Threshold, summary: KindSummary): string {
  const choice = kindChoice(summary.kind);
  const meaning = choice.killMeaning ?? `${choice.feature} varsayılan olmaz`;
  const kill =
    threshold.killBelow !== null ? ` ${threshold.killBelow} kezden azsa ${meaning}.` : "";
  const base = `Eşik (${threshold.pairs} çift): en az ${threshold.targetAtLeast} kez ${choice.winner} tercih edilmeli (hedef).${kill}`;
  if (summary.pairs !== threshold.pairs) {
    return `${base} Şu an ${summary.pairs} çift var; eşik ${threshold.pairs} çift için yazıldı, bilgi olarak.`;
  }
  if (threshold.killBelow !== null && summary.smartPreferred < threshold.killBelow) {
    return `${base} Sonuç: ${summary.smartPreferred}, öldürme eşiğinin altında: ${meaning}.`;
  }
  if (summary.smartPreferred >= threshold.targetAtLeast) {
    return `${base} Sonuç: ${summary.smartPreferred}, hedefe ulaşıldı.`;
  }
  return `${base} Sonuç: ${summary.smartPreferred}, hedefin altında.`;
}

/**
 * Sonucun donduğunu söyler: gösterilen sayı eşik noktasındadır (ilk 20, sonra ilk 30 çift); aradaki
 * yanıtlar kayda girer ama sayıyı değiştirmez (değiştirseydi, iki bakış arasındaki fark az önceki
 * çiftte hangi geçişin hangisi olduğunu söylerdi).
 */
export function frozenText(summary: KindSummary): string {
  const later = summary.recordedPairs - summary.pairs;
  const next =
    summary.nextReveal !== null
      ? ` Sonuç ${summary.nextReveal}. çiftte ilk ${summary.nextReveal} çiftle yenilenir.`
      : "";
  if (later <= 0) return `Sonuç ilk ${summary.pairs} çiftte sabitlendi.${next}`;
  return `Sonuç ilk ${summary.pairs} çiftte sabitlendi; sonraki ${later} çift kayda girdi ama bu sayıyı değiştirmez.${next}`;
}

export interface SummaryLines {
  title: string;
  lines: string[];
}

/** Bir türün sonucu, sade ve dürüst Türkçeyle. */
export function summaryLines(summary: KindSummary): SummaryLines {
  const choice = kindChoice(summary.kind);
  const lines = [
    `İlk ${summary.pairs} çiftin ${summary.smartPreferred} tanesinde ${choice.winner} tercih edildi.`,
    frozenText(summary),
    `Rastgele tercihle en az bu kadar çıkma olasılığı (tek yönlü): ${percentText(summary.pValue)}.`,
    ...summary.thresholds.map((t) => thresholdText(t, summary)),
    `Düzey ipucu: ${summary.levelCues} çiftte iki geçişin ses yüksekliği farkı 0,5 dB'yi aştı; o çiftlerde fark yükseklikten de duyulmuş olabilir.`,
    `Tekrar: ${summary.repeats} yanıt aynı çifte yeniden verildi; sayıya ve olasılığa girmedi.`,
    `Tanıdık: ${summary.familiar} çiftte şarkıları önceden tanıdığınızı söylediniz.`,
    `Tek dinleyici, ${summary.pairs} çift: bu bir tercih ölçümüdür, genel bir hüküm değil.`,
  ];
  return { title: choice.label, lines };
}
