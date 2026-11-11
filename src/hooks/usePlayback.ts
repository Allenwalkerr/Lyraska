import { useCallback, useEffect, useRef, useState } from "react";
import { setNextTrack, type OpenIntent, type PlaybackStatus } from "../lib/backend";
import {
  EMPTY_QUEUE,
  RESTART_THRESHOLD_SECONDS,
  currentPath,
  enqueue as enqueueInQueue,
  followQueue,
  listenSource,
  nextInQueue,
  previousInQueue,
  queueFrom,
  shuffledQueueFrom,
  upcomingPath,
  withShuffle,
  type EnqueuePlace,
  type Queue,
  type RandomSource,
} from "../lib/queue";
import { usePlayer, type OpenContext, type PlayerControls } from "./usePlayer";

/** Listenin çalınış sırası: verilmezse "Karışık çal" düğmesinin durumu geçerlidir. */
export type PlayOrder = "ordered" | "shuffled";

/** Karışık çal tercihinin tarayıcı deposundaki adı (program yeniden açılınca hatırlanır). */
export const SHUFFLE_KEY = "lyraska.playback.shuffle";

function loadShuffle(): boolean {
  try {
    return window.localStorage.getItem(SHUFFLE_KEY) === "1";
  } catch {
    return false;
  }
}

function saveShuffle(value: boolean) {
  try {
    window.localStorage.setItem(SHUFFLE_KEY, value ? "1" : "0");
  } catch {
    // Depo kapalıysa tercih yalnızca bu oturumda geçerli olur.
  }
}

/**
 * Sıraya ekleme sonucu: "queued" sıraya girdi; "started" sıra yoktu, eklenenler sıra olup çalmaya
 * başladı; "none" eklenecek şarkı yoktu.
 */
export type EnqueueResult = "queued" | "started" | "none";

/**
 * Sıradaki şarkı çekirdeğe bildirilmişse ve çalan şarkının bitmesine bu kadar saniye kaldıysa,
 * çekirdek onu çoktan açmış olabilir (şarkı bitmeden ~2 sn önce); eklemeler onun arkasına girer.
 */
export const ANNOUNCED_WINDOW_SECONDS = 3;

export interface PlaybackSetup {
  /** Karışık sıranın rastgele kaynağı (testlerde tohumlu). */
  random?: RandomSource;
}

export interface PlaybackControls {
  player: PlayerControls;
  /**
   * Listeyi sıra yapıp verilen şarkıdan çalmaya başlar. Şarkı verilmezse düz sırada ilk şarkı,
   * karışık sırada rastgele bir şarkı çalar. `order` verilirse "Karışık çal" düğmesi de ona uyar.
   * `startIndex`: başlanan satırın sırası (aynı şarkı listede iki kez olabilir).
   */
  playList: (paths: string[], start?: string, order?: PlayOrder, startIndex?: number) => void;
  /** Karışık çal açık mı (düğmenin durumu; program yeniden açılınca hatırlanır). */
  shuffle: boolean;
  /** Karışık çalı açar/kapatır; çalan sıra da hemen karışır ya da asıl sırasına döner. */
  toggleShuffle: () => void;
  /**
   * Şarkıları çalma sırasına ekler: `"next"` çalan şarkıdan hemen sonra (karışık çalmada da; eklenenler
   * karışmaz), `"last"` sıranın sonuna. Aynı şarkı birden çok kez eklenebilir. Sıradaki şarkı değişince
   * çekirdeğe yeniden bildirilir (boşluksuz/akıllı geçiş doğru şarkıya hazırlanır). Çalan sıra yoksa
   * eklenenler sıra olur ve çalmaya başlar (kütüphanedeki "Çal"la tutarlı; görünmez bir sıra kurmaz).
   */
  enqueue: (paths: string[], place: EnqueuePlace) => EnqueueResult;
  next: () => void;
  /** Önceki şarkı; şarkının ortasındaysa önce başa sarar. */
  previous: () => void;
  canNext: boolean;
  /** Çalma sırasındaki yer ("3 / 10"); sıra yoksa ya da tek şarkıysa `null`. */
  queueLabel: string | null;
  /** Sıradaki şarkının yolu (boşluksuz geçiş için çekirdeğe bildirilen). */
  upcoming: string | null;
  /** Çalan sıra (akıllı ses yüksekliği: albüm sırası mı). */
  queue: Queue;
}

/**
 * Oynatıcı ve çalma sırası: kütüphaneden (ya da pencereye bırakılarak) çalınan liste
 * sıra olur. Sıradaki şarkı çekirdeğe önceden bildirilir, şarkı bitince ses kesilmeden
 * ona geçilir; boşluksuz geçiş olamazsa şarkı sonunda sıradaki açılır.
 */
export function usePlayback(
  extensions: string[],
  { random = Math.random }: PlaybackSetup = {},
): PlaybackControls {
  const [queue, setQueue] = useState<Queue>(EMPTY_QUEUE);
  const [shuffle, setShuffleState] = useState(loadShuffle);
  const setShuffle = useCallback((on: boolean) => {
    setShuffleState(on);
    saveShuffle(on);
  }, []);

  // Sıradan en son açılması istenen şarkı. Açılamazsa (bozuk ya da silinmiş dosya) çalan şarkı
  // kalmaz ama sıra bu şarkıda durur: Önceki/Sonraki çalışmayı sürdürür (#74).
  const [requested, setRequested] = useState<string | null>(null);
  // Sıranın açılamayan şarkısı. Çekirdek çalan şarkıyı korur (N1): o çalmaya devam ederken sıra
  // açılamayan şarkıda durur; Sonraki, boşluksuz geçiş ve şarkı sonu oradan sürer.
  const [stalled, setStalled] = useState<string | null>(null);
  // Sıradaki şarkıyı çalmak için oynatıcıya ihtiyaç var; oynatıcı da şarkı bitince
  // sırayı soruyor. Döngüyü kırmak için açma işlevi sonradan bağlanır.
  const [openPathRef] = useState<{
    current: (path: string, context?: OpenContext) => Promise<boolean | undefined>;
  }>(() => ({
    current: async () => undefined,
  }));
  // Sıranın en son gördüğü çalan şarkı ve çekirdeğin boşluksuz geçiş sayacı (hata avı A4: aynı şarkı
  // art arda çalınınca yol değişmez, geçiş sayaçtan anlaşılır).
  const [seen, setSeen] = useState<{ path: string | null; gapless: number }>({
    path: null,
    gapless: 0,
  });
  // Sıradan açılan şarkı beklenirken eski oturumun numarası: o oturumun (yerini alacak şarkı
  // açılırken gelen) geçişleri sıraya işlenmez, kullanıcının seçimi onların yerini alır.
  const [replacing, setReplacing] = useState<number | null>(null);
  const [sessionRef] = useState(() => ({ current: 0 }));
  const playQueue = useCallback(
    function play(
      next: Queue,
      automatic = false,
      intent: OpenIntent = automatic ? "auto" : "pick",
    ) {
      const path = currentPath(next);
      if (!path) return;
      setQueue(next);
      setRequested(path);
      setStalled(null);
      setReplacing(sessionRef.current);
      // Dinleme günlüğü için: kullanıcı ne yaptı (seçti, Sonraki, Önceki, şarkı bitti), sıra karışık mı.
      void openPathRef.current(path, { intent, source: listenSource(next) }).then((opened) => {
        // Açılamadı (yoklamada kaldı): çalan oturum sürer, geçişleri yine sayılır.
        if (opened === false) setReplacing(null);
        if (opened === false) setStalled(path);
        // Şarkı sonunda kendiliğinden geçilen şarkı açılamadıysa bir sonrakine geçilir
        // (kullanıcının seçtiği şarkı açılamazsa hata gösterilir, sıra beklemede kalır).
        if (opened === false && automatic) {
          const following = nextInQueue(next);
          if (following) play(following, true);
        }
      });
    },
    [openPathRef, sessionRef],
  );
  const onEnded = useCallback(
    (ended: PlaybackStatus) => {
      // Yalnızca sıradan çalınan şarkı bittiyse sonrakine geç (boşluksuz geçiş
      // olamadıysa: ör. kanal sayısı farklı ya da şarkı açılamadı). Sıra yalnızca görülmemiş bir
      // geçiş varsa ilerletilir: aynı şarkı art arda geçerken yol eşleşmesi tek başına yetmez.
      const endedPath = ended.track?.path ?? null;
      const moved = endedPath !== seen.path || (ended.gaplessCount ?? 0) > seen.gapless;
      const current = moved ? followQueue(queue, endedPath) : queue;
      const position = currentPath(current);
      if (position !== ended.track?.path && (stalled === null || position !== stalled)) return;
      const next = nextInQueue(current);
      if (next) playQueue(next, true);
    },
    [queue, playQueue, stalled, seen],
  );

  // Çekirdek sıradakini açamadı (aygıt meşgul ya da yok): açılamayan şarkıda sıra durur ve
  // bir sonrakine geçilir; `openPath` reddiyle aynı kural.
  const onAdvanceFailed = useCallback(
    (failed: string) => {
      const current = followQueue(queue, failed);
      if (currentPath(current) !== failed) return;
      setQueue(current);
      setRequested(failed);
      setStalled(failed);
      const next = nextInQueue(current);
      if (next) playQueue(next, true);
    },
    [queue, playQueue],
  );

  const player = usePlayer(extensions, { onEnded, onAdvanceFailed });
  const { status } = player;
  const statusPath = status.track?.path ?? null;
  // Boşluksuz geçişte çekirdek sıradakine kendisi geçer: sıra buna göre ilerler. Yalnızca
  // çalan şarkı değiştiği anda ve o ana kadar sıranın şarkısı çalıyorduysa: kullanıcı başka
  // bir şarkı seçince o açılana kadar eski şarkı çalıyor görünür; sıra o arada kaymamalı
  // (yoksa "Önceki"de sıra yeniden çalan şarkıya ilerler, #51). Aynı şarkı art arda çalınınca yol
  // değişmez: geçiş çekirdeğin boşluksuz geçiş sayacından anlaşılır (hata avı A4). Sayaç yalnızca
  // artar; sırası karışan eski bir durum yanıtı onu geri çekmez.
  const gaplessCount = status.gaplessCount ?? 0;
  const sessionSeq = status.sessionSeq ?? 0;
  // Yeni oturumun ilk durumu eskisinin geçişlerini de taşır: o da sayılmaz, bekleyiş biter.
  const replaced = replacing !== null;
  if (replacing !== null && sessionSeq !== replacing) setReplacing(null);
  const gapless = Math.max(seen.gapless, gaplessCount);
  let activeQueue = queue;
  let stalledNow = stalled;
  if (statusPath !== seen.path || (!replaced && gaplessCount > seen.gapless)) {
    const stalledHere = stalled !== null && stalled === currentPath(queue);
    if (seen.path !== null && (seen.path === currentPath(queue) || stalledHere)) {
      activeQueue = followQueue(queue, statusPath);
    }
    setSeen({ path: statusPath, gapless });
    // Başka bir şarkı çalmaya başladı: açılamayan şarkıda bekleyiş biter.
    if (stalled !== null) {
      stalledNow = null;
      setStalled(null);
    }
  } else if (gapless !== seen.gapless) {
    setSeen({ path: statusPath, gapless });
  }
  // İlerleyen sıra saklanır: yoksa ikinci geçişte sıra eski yerinden bakar, çalan
  // şarkıyı tanımaz ve çalma o şarkının sonunda durur. (Çizim sırasında güncellenir;
  // yalnızca çalan şarkı değişince, döngü olmaz.)
  if (activeQueue !== queue) setQueue(activeQueue);

  // Sıradaki şarkı çekirdeğe önceden bildirilir: şarkı bitince ses kesilmeden ona geçer.
  // Sıra açılamayan şarkıda bekliyorsa çalan şarkıdan sonra onun ardındaki gelir. Boşluksuz
  // geçişte çekirdek sıradakini aldı: aynı yol olsa da (aynı şarkı art arda) yeniden bildirilir.
  const stalledActive = stalledNow !== null && stalledNow === currentPath(activeQueue);
  const upcoming = upcomingPath(activeQueue, stalledActive ? stalledNow : statusPath);
  useEffect(() => {
    setNextTrack(upcoming).catch(() => {
      /* Bildirilemezse şarkı sonunda normal geçiş yapılır. */
    });
  }, [upcoming, gaplessCount]);
  useEffect(() => {
    openPathRef.current = player.openPath;
  }, [openPathRef, player.openPath]);
  useEffect(() => {
    sessionRef.current = sessionSeq;
  }, [sessionRef, sessionSeq]);

  // Sıra yalnızca çalan şarkı sıradaysa geçerlidir ("Dosya aç" ile tek şarkı açılınca değil).
  // Çalan şarkı yoksa (açılamadı), sıranın şarkısı en son istenen şarkıysa sıra yine geçerlidir.
  const queueCurrent = currentPath(activeQueue);
  const queueActive =
    queueCurrent !== null &&
    (stalledActive ||
      (status.track === null ? queueCurrent === requested : queueCurrent === status.track.path));
  const canNext = queueActive && nextInQueue(activeQueue) !== null;

  const playList = useCallback(
    (paths: string[], start?: string, order?: PlayOrder, startIndex?: number) => {
      const shuffled = order ? order === "shuffled" : shuffle;
      if (order) setShuffle(shuffled);
      if (shuffled) {
        playQueue(shuffledQueueFrom(paths, start ?? null, random, startIndex));
      } else {
        const first = start ?? paths[0];
        if (first !== undefined) playQueue(queueFrom(paths, first, startIndex));
      }
    },
    [playQueue, shuffle, setShuffle, random],
  );
  const toggleShuffle = () => {
    const on = !shuffle;
    setShuffle(on);
    // Çalan şarkı yerinde kalır (yeniden açılmaz); yalnızca sıradakiler değişir. Çekirdeğe
    // bildirilmiş sıradaki şarkı yerinde kalır: çekirdek onu çoktan açmış olabilir.
    if (queueActive) setQueue(withShuffle(activeQueue, on, random, upcoming !== null));
  };
  const enqueue = (paths: string[], place: EnqueuePlace): EnqueueResult => {
    if (paths.length === 0) return "none";
    if (!queueActive) {
      // Çalan (ya da duraklatılmış) bir şarkı var ama sırada değil ("Dosya aç"): kesilmez, eklenenler onun arkasından gelir.
      if (statusPath !== null && (status.state === "playing" || status.state === "paused")) {
        setQueue({ paths: [statusPath, ...paths], index: 0 });
        return "queued";
      }
      // Eklenenler verilen sırayla çalar (karışık çal açık olsa da: kullanıcı onları sırayla ekledi).
      playQueue(queueFrom(paths, paths[0]!));
      return "started";
    }
    const duration = status.track?.durationSecs ?? null;
    const announced =
      place === "next" &&
      upcoming !== null &&
      duration !== null &&
      duration - player.positionNow() < ANNOUNCED_WINDOW_SECONDS;
    setQueue(enqueueInQueue(activeQueue, paths, place, announced));
    return "queued";
  };
  const next = () => {
    const target = queueActive ? nextInQueue(activeQueue) : null;
    if (target) playQueue(target, false, "next");
  };
  const previous = () => {
    const target = queueActive ? previousInQueue(activeQueue) : null;
    // Şarkının ortasındaysa önce başa sar (alışılmış davranış).
    if (player.position > RESTART_THRESHOLD_SECONDS || !target) void player.seek(0);
    else playQueue(target, false, "previous");
  };

  return {
    player,
    playList,
    shuffle,
    toggleShuffle,
    enqueue,
    next,
    previous,
    canNext,
    queueLabel:
      queueActive && activeQueue.paths.length > 1
        ? `${activeQueue.index + 1} / ${activeQueue.paths.length}`
        : null,
    upcoming,
    queue: activeQueue,
  };
}

/**
 * Klavye: S karışık çalı açar/kapatır. Yazı yazılırken, Ctrl/Alt ile ve `enabled` kapalıyken
 * (oynatıcı yok, işaretleme sürüyor) çalışmaz.
 */
export function useShuffleShortcut(onToggle: () => void, enabled: boolean) {
  const toggleRef = useRef(onToggle);
  useEffect(() => {
    toggleRef.current = onToggle;
  });
  useEffect(() => {
    if (!enabled) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.defaultPrevented || event.repeat) return;
      if (event.ctrlKey || event.metaKey || event.altKey) return;
      if (event.key.toLowerCase() !== "s") return;
      const target = event.target instanceof Element ? event.target : null;
      if (target?.closest("input, textarea, select, [contenteditable]")) return;
      event.preventDefault();
      toggleRef.current();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [enabled]);
}
