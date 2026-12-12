import type {
  DjChoice,
  DjCurve,
  DjLock,
  DjPool,
  DjPoolChoices,
  DjRequest,
  DjSet,
  DjStepRef,
  Playlist,
} from "./backend";
import { formatTime } from "./format";
import { camelotName } from "./librarySort";

/** Panelin seçenekleri. */
export interface AutoDjOptions {
  /** Uzunluk şarkı sayısıyla mı süreyle mi verilir. */
  lengthMode: "tracks" | "minutes";
  tracks: number;
  minutes: number;
  curve: DjCurve;
  /** Keşif oranı, yüzde (0–30). */
  explorationPct: number;
  /** Setin ilk şarkısı: seçici seçer, çalan şarkı ya da kütüphaneden seçilen (`startPath`). */
  start: DjStart;
  startPath: string | null;
  /** Şarkıların seçileceği yer: bütün kütüphane, albüm, sanatçı, liste, tür, yıllar ya da klasör. */
  pool: DjPool;
}

export type DjStart = "auto" | "current" | "chosen";

export const DEFAULT_OPTIONS: AutoDjOptions = {
  lengthMode: "tracks",
  tracks: 12,
  minutes: 60,
  curve: "singlePeak",
  explorationPct: 15,
  start: "auto",
  startPath: null,
  pool: { kind: "library" },
};

export const TRACKS_RANGE = { min: 3, max: 100 } as const;
export const MINUTES_RANGE = { min: 10, max: 360 } as const;
export const EXPLORATION_MAX_PCT = 30;

/** Eğri seçenekleri: kullanıcıya görünen ad ve kısa tarif. */
export const CURVES: { id: DjCurve; label: string; hint: string }[] = [
  {
    id: "singlePeak",
    label: "Yükselen tek tepe",
    hint: "Yavaş başlar, dörtte üçünde zirve yapar, sonra iner.",
  },
  { id: "rising", label: "Yükselen", hint: "Baştan sona giderek coşar." },
  { id: "wave", label: "Dalga", hint: "İki kez yükselir, iki kez dinlenir." },
  { id: "peakMiddle", label: "Zirve ortada", hint: "Ortada coşar, iki ucu sakin." },
  { id: "flat", label: "Düz", hint: "Baştan sona aynı orta enerji." },
];

/**
 * Hedef enerji eğrisi (0..1), set konumunda (0..1). Çekirdekteki `curve_target`'ın kopyası (önizleme
 * için anında çizilir); kayarsa `bindings/DjCurveTargets.json` (Rust testinden üretilir) testi düşer.
 */
export function curveTarget(curve: DjCurve, position: number): number {
  const x = Math.min(1, Math.max(0, position));
  switch (curve) {
    case "flat":
      return 0.55;
    case "rising":
      return 0.25 + 0.65 * x;
    case "wave":
      return 0.55 - 0.3 * Math.cos(4 * Math.PI * x);
    case "peakMiddle":
      return 0.25 + 0.65 * Math.sin(Math.PI * x);
    case "singlePeak":
      return x < 0.75 ? 0.25 + 0.65 * (x / 0.75) : 0.9 - 0.5 * ((x - 0.75) / 0.25);
  }
}

/** Önizleme çizgisinin SVG `points` değeri (`width` × `height` kutusunda, üstte yüksek enerji). */
export function curvePoints(curve: DjCurve, width: number, height: number, steps = 40): string {
  const pad = 2;
  const points: string[] = [];
  for (let i = 0; i <= steps; i++) {
    const x = (i / steps) * width;
    const y = pad + (1 - curveTarget(curve, i / steps)) * (height - 2 * pad);
    points.push(`${x.toFixed(1)},${y.toFixed(1)}`);
  }
  return points.join(" ");
}

/** Seçeneklere göre başlangıç şarkısı (`null`: seçici seçer). */
export function startPathOf(options: AutoDjOptions, currentPath: string | null): string | null {
  switch (options.start) {
    case "current":
      return currentPath;
    case "chosen":
      return options.startPath;
    case "auto":
      return null;
  }
}

/**
 * Çekirdeğe gidecek istek. Mevcut setin kilitli adımları korunur; ama başlangıç şarkısı verildiyse
 * (çalan ya da seçilen) ilk sıradaki eski kilit atılır (iki ayrı şarkı aynı yere konamaz).
 */
export function buildRequest(
  options: AutoDjOptions,
  currentPath: string | null,
  previous: DjSet | null,
): DjRequest {
  const start = startPathOf(options, currentPath);
  const locks: DjLock[] = (previous?.steps ?? [])
    .filter((s) => s.locked && !(start !== null && s.position === 0))
    .map((s) => ({ position: s.position, path: s.path }));
  return {
    start,
    tracks: options.lengthMode === "tracks" ? options.tracks : null,
    minutes: options.lengthMode === "minutes" ? options.minutes : null,
    curve: options.curve,
    exploration: options.explorationPct / 100,
    locks,
    seed: null,
    pool: options.pool,
  };
}

/**
 * "Adımı değiştir" isteği: başlangıç gönderilmez (set ilk adımı zaten taşır; çalan şarkı setin
 * başka bir şarkısına geçmiş olabilir) ve kilitler mevcut setten gelir.
 */
export function buildReplaceRequest(options: AutoDjOptions): DjRequest {
  return { ...buildRequest(options, null, null), start: null };
}

/** "Adımı değiştir" isteğinde geri gönderilen mevcut set. */
export function stepRefs(set: DjSet): DjStepRef[] {
  return set.steps.map((s) => ({ path: s.path, locked: s.locked, discovery: s.discovery }));
}

/** Setin bir satırlık özeti: "12 şarkı · 48:10 · 2 zor geçiş". */
export function setSummary(set: DjSet): string {
  const parts = [`${set.steps.length} şarkı`, formatTime(set.totalSecs)];
  if (set.hardPairs > 0) parts.push(`${set.hardPairs} zor geçiş`);
  return parts.join(" · ");
}

/**
 * Adımın tonu: Otomatik DJ paneli DJ görünümü sayılır; ton herkesin dilinde, Camelot kodu yanında
 * ("La minör (8A)"). Kod tanınmazsa olduğu gibi; ton yoksa `null`.
 */
export function stepKeyText(code: string | null): string | null {
  if (code === null) return null;
  const name = camelotName(code);
  return name === null ? code : `${name} (${code})`;
}

/** Kilidi çevirir (yeni set döner; çekirdeğe gitmez). */
export function toggleLock(set: DjSet, index: number): DjSet {
  return {
    ...set,
    steps: set.steps.map((s, i) => (i === index ? { ...s, locked: !s.locked } : s)),
  };
}

/** Öneri ya da değiştirme sonucu gelince odağın gideceği yer. */
export type FocusTarget = { kind: "replace"; index: number } | { kind: "summary" };

/** Bekleyen odak isteği: hedef ve istek anındaki set (sonuç ondan farklı bir set olarak gelir). */
export interface PendingFocus {
  target: FocusTarget;
  from: DjSet | null;
}

/**
 * Set değişince odak alınacak mı: yalnızca isteğin sonucu (istek anındakinden farklı set) gelince. Önceki bir
 * sonucun geç kalan etkisi aynı seti görür ve hedefi harcamaz (yük altında tıklama o etkiden önce gelebiliyordu).
 */
export function focusAfterResult(
  pending: PendingFocus | null,
  current: DjSet | null,
): FocusTarget | null {
  if (!pending || !current || current === pending.from) return null;
  return pending.target;
}

/** Havuzun türü (panelde "Şarkılar nereden?"). */
export type DjPoolKind = DjPool["kind"];

export const POOL_KINDS: { id: DjPoolKind; label: string }[] = [
  { id: "library", label: "Bütün kütüphane" },
  { id: "album", label: "Bir albüm" },
  { id: "artist", label: "Bir sanatçı" },
  { id: "playlist", label: "Bir çalma listesi" },
  { id: "genre", label: "Bir tür" },
  { id: "years", label: "Yıl aralığı" },
  { id: "folder", label: "Bir klasör" },
];

const byName = (a: string, b: string) => a.localeCompare(b, "tr");

/** Albümler Türkçe sıralı: önce ad, sonra sanatçı. */
export function sortedAlbums(choices: DjPoolChoices | null): DjChoice[] {
  return [...(choices?.albums ?? [])].sort(
    (a, b) => byName(a.name, b.name) || byName(a.artist ?? "", b.artist ?? ""),
  );
}

/** Sanatçılar ya da türler Türkçe sıralı. */
export function sortedChoices(list: DjChoice[] | undefined): DjChoice[] {
  return [...(list ?? [])].sort((a, b) => byName(a.name, b.name));
}

/** Seçeneğin görünen adı: "Gece — Ay Işığı · 10 şarkı (9 hazır)"; hazır = analizi bitmiş. */
export function choiceLabel(choice: DjChoice): string {
  const name = choice.artist ? `${choice.name} — ${choice.artist}` : choice.name;
  // Sayıya ek getirilmez ("9'u", "3'ü"…): ünlü uyumu sayıya göre değişir.
  const ready =
    choice.ready === choice.tracks
      ? ""
      : choice.ready === 0
        ? " (hiçbiri hazır değil)"
        : ` (${choice.ready} hazır)`;
  return `${name} · ${choice.tracks} şarkı${ready}`;
}

/**
 * Tür değişince ilk uygun seçenek seçilir (Türkçe sıradaki ilk; hazır şarkısı olan önce). Seçenek yoksa
 * boş değerli havuz döner: {@link poolProblem} onu "seçilmedi" sayar. Klasör kullanıcıya seçtirilir (boş).
 */
export function defaultPool(
  kind: DjPoolKind,
  choices: DjPoolChoices | null,
  playlists: Playlist[],
): DjPool {
  const first = (list: DjChoice[]) => list.find((c) => c.ready > 0) ?? list[0];
  switch (kind) {
    case "library":
      return { kind };
    case "album": {
      const album = first(sortedAlbums(choices));
      return { kind, album: album?.name ?? "", artist: album?.artist ?? null };
    }
    case "artist":
      return { kind, artist: first(sortedChoices(choices?.artists))?.name ?? "" };
    case "genre":
      return { kind, genre: first(sortedChoices(choices?.genres))?.name ?? "" };
    case "playlist": {
      const list = [...playlists].sort((a, b) => byName(a.name, b.name));
      return { kind, id: (list.find((p) => p.trackCount > 0) ?? list[0])?.id ?? -1 };
    }
    case "years": {
      const from = choices?.firstYear ?? 0;
      const to = choices?.lastYear ?? 0;
      return { kind, from, to };
    }
    case "folder":
      return { kind, path: "" };
  }
}

/** Yıl kutusunda kabul edilen yıllar (çekirdek yılı 16 bitle okur; dört hane yeter). */
export const YEAR_RANGE = { min: 1000, max: 9999 } as const;

const validYear = (y: number) => Number.isInteger(y) && y >= YEAR_RANGE.min && y <= YEAR_RANGE.max;

/**
 * Havuz isteğe hazır mı; değilse kullanıcıya ne yapacağı. Seçenekler yüklendiyse seçili albüm, sanatçı,
 * tür ya da liste hâlâ orada mı diye de bakılır (kütüphaneden kalkmış olabilir: ekranda başkası görünür,
 * istek eskisiyle giderdi). Seçenekler yüklenmediyse (`null`) yalnızca seçim yapılmış mı denetlenir.
 */
export function poolProblem(
  pool: DjPool,
  choices: DjPoolChoices | null = null,
  playlists: Playlist[] | null = null,
): string | null {
  switch (pool.kind) {
    case "library":
      return null;
    case "album":
      if (!pool.album) return "Önce bir albüm seçin.";
      if (choices && !choices.albums.some((a) => a.name === pool.album && a.artist === pool.artist))
        return "Seçili albüm kütüphanede artık yok; başka bir albüm seçin.";
      return null;
    case "artist":
      if (!pool.artist) return "Önce bir sanatçı seçin.";
      if (choices && !choices.artists.some((a) => a.name === pool.artist))
        return "Seçili sanatçı kütüphanede artık yok; başka bir sanatçı seçin.";
      return null;
    case "genre":
      if (!pool.genre) return "Önce bir tür seçin.";
      if (choices && !choices.genres.some((g) => g.name === pool.genre))
        return "Seçili tür kütüphanede artık yok; başka bir tür seçin.";
      return null;
    case "playlist":
      if (pool.id < 0) return "Önce bir çalma listesi seçin.";
      if (playlists && !playlists.some((p) => p.id === pool.id))
        return "Seçili çalma listesi silinmiş; başka bir liste seçin.";
      return null;
    case "years":
      if (pool.from === 0 && pool.to === 0 && choices && choices.firstYear === null)
        return "Kütüphanede yılı etiketlenmiş şarkı yok.";
      return validYear(pool.from) && validYear(pool.to) ? null : "İki yılı da dört haneyle yazın.";
    case "folder":
      return pool.path ? null : "Önce bir klasör seçin.";
  }
}

/**
 * Seçim kaybolduysa (seçili öğe kütüphaneden kalktı ya da seçenekler sonradan geldi) yerine konacak
 * havuz; kullanıcının yazdığı ya da seçtiği geçerli bir değer hiçbir zaman ezilmez. Yıllarda yalnızca
 * hiç yazılmamışsa (ikisi de 0) doldurulur; klasör hep kullanıcıya seçtirilir.
 */
export function repairPool(
  pool: DjPool,
  choices: DjPoolChoices | null,
  playlists: Playlist[] | null,
): DjPool | null {
  if (poolProblem(pool, choices, playlists) === null) return null;
  if (pool.kind === "folder" || pool.kind === "library") return null;
  if (pool.kind === "years" && !(pool.from === 0 && pool.to === 0)) return null;
  const next = defaultPool(pool.kind, choices, playlists ?? []);
  return poolProblem(next, choices, playlists) === null ? next : null;
}
