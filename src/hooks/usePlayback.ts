import { useCallback, useEffect, useRef, useState } from "react";
import {
  launchFilesTake,
  onMediaButton,
  sessionLoad,
  sessionRestoreTrack,
  sessionSave,
  sessionSavePosition,
  setNextTrack,
  type OpenIntent,
  type PlaybackStatus,
} from "../lib/backend";
import { decideLaunch, type LaunchWindow } from "../lib/launchBatch";
import { mediaAction } from "../lib/mediaKeys";
import {
  SESSION_SAVE_INTERVAL_MS,
  queueFromSaved,
  removedNote,
  savedFrom,
  unavailableNote,
} from "../lib/sessionResume";
import {
  EMPTY_QUEUE,
  RESTART_THRESHOLD_SECONDS,
  autoDjQueue,
  currentPath,
  enqueue as enqueueInQueue,
  followQueue,
  isAutoDjAt,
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
  /**
   * Hazır bir seti (Otomatik DJ) düz sırayla çalar; karışık çalma kapanır. Setin ilk şarkısı zaten
   * çalıyorsa yeniden açılmaz (kesinti olmaz): yalnızca sıra kurulur ve ikinci şarkı sıradaki olur;
   * duraklatılmışsa çalmaya başlar. Çekirdek sıradakini çoktan aldıysa o şarkı önce çalar, set onun
   * arkasından sürer.
   */
  playSet: (paths: string[]) => void;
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
  /**
   * Kaldığı yerden sürdürmenin tek satırlık bilgisi (ör. silinen şarkılar sıradan çıkarıldı); yeni
   * bir şarkı seçilince kalkar. Hata değildir.
   */
  notice: string | null;
  /**
   * "Birlikte aç" ile gelen dosyalar. Toplama penceresi (`lib/launchBatch.ts`): açılışın ilk partisi
   * sırayı değiştirip çalar, pencere içinde gelenler sıranın sonuna eklenir. Karışık çal ne olursa
   * olsun dosyalar gelen sırayla çalar.
   */
  playLaunched: (paths: string[]) => void;
  /**
   * Açılış kararı verildi (dosyayla açılış mı, sürdürme mi). Açılıştaki dosyaları yalnızca bu hook
   * alır; sonradan gelenleri `useLaunchFiles` olayla alır ve bundan önce dinlemeye başlamaz.
   */
  launchReady: boolean;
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
  const [notice, setNotice] = useState<string | null>(null);
  // Kaldığı yerden sürdürme: açılışta bir kez denenir; bitene kadar oturum kaydı yazılmaz (eski kayıt,
  // sürdürme kararı verilmeden ezilmesin). `chosen`: kullanıcı bu arada sırayı kendisi kurdu (şarkı
  // seçti, ekledi, karıştırdı): kayıtlı sıra onun yerine geçmez.
  const resume = useRef({ started: false, chosen: false });
  // Açılış kararı verildi (dosyayla açılış ya da sürdürme bitti): oturum kaydı yazılabilir,
  // `useLaunchFiles` çalışırken gelen dosyaları dinlemeye başlar.
  const [resumeReady, setResumeReady] = useState(false);
  // "Birlikte aç" toplama penceresi (bkz. `playLaunched`).
  const launchWindow = useRef<LaunchWindow | null>(null);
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
      resume.current.chosen = true;
      setNotice(null);
      setQueue(next);
      setRequested(path);
      setStalled(null);
      setReplacing(sessionRef.current);
      // Dinleme günlüğü için: kullanıcı ne yaptı (seçti, Sonraki, Önceki, şarkı bitti), sıra karışık mı,
      // şarkıyı Otomatik DJ mi koydu.
      const context = { intent, source: listenSource(next), autoDj: isAutoDjAt(next, next.index) };
      void openPathRef.current(path, context).then((opened) => {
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
  // Sıradakini Otomatik DJ mi koydu (dinleme günlüğü; kullanıcının sete eklediği şarkı değil).
  const upcomingAutoDj = upcoming !== null && isAutoDjAt(activeQueue, activeQueue.index + 1);
  useEffect(() => {
    setNextTrack(upcoming, upcomingAutoDj).catch(() => {
      /* Bildirilemezse şarkı sonunda normal geçiş yapılır. */
    });
  }, [upcoming, upcomingAutoDj, gaplessCount]);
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
  const playSet = (paths: string[]) => {
    const first = paths[0];
    if (first === undefined) return;
    // Hızlı yol yalnızca setin ilk şarkısı gerçekten çalan (ya da duraklatılmış) şarkıysa: başka bir
    // şarkı açılırken (`replacing`) o açılınca sıra seti tanımazdı; o zaman setin ilk şarkısı açılır.
    if (status.track?.path === first && status.state !== "ended" && replacing === null) {
      // DJ'in kurduğu sıra kullanıcının kurduğu sıradır: kaldığı yerden sürdürme onu ezmez, kayda
      // o yazılır.
      resume.current.chosen = true;
      setNotice(null);
      setShuffle(false);
      // Çekirdeğin sıradaki olarak aldığı ama henüz duyulmayan şarkı akışta zaten var ve geri
      // alınamaz (`set_next` onu iki kez çaldırmamak için yeniden bildirmez): sırada yerinde kalır,
      // set onun arkasından sürer. Yoksa çekirdek ona geçince sıra onu tanımaz ve çalma durur
      // (`enqueue`'daki `announced` kuralı).
      const taken = status.takenNext ?? null;
      const inserted = taken !== null && taken !== paths[1];
      const order = inserted ? [first, taken, ...paths.slice(1)] : paths;
      // Dinleme günlüğü: çalan şarkı ve araya giren alınmış şarkı kullanıcınındır, gerisini DJ koydu.
      setQueue(autoDjQueue(order, inserted ? [0, 1] : [0]));
      // Sürdürmeyle duraklatılmış yüklenen şarkı: "Seti çal" çalmayı da başlatır.
      if (status.state === "paused") void player.toggle();
      return;
    }
    // Setin ilk şarkısını DJ seçti ("Sıra ilerledi" gibi açılır); yalnızca biten çalan şarkıdan
    // başlıyorsa o kullanıcının şarkısıdır.
    const own = status.track?.path === first ? [0] : [];
    setShuffle(false);
    playQueue(autoDjQueue(paths, own), false, own.length > 0 ? "pick" : "auto");
  };
  // Çekirdek sıradakini aldı ama henüz duyulmuyor (`status.takenNext`): sıranın bir sonraki şarkısı.
  const coreHasUpcoming = upcoming !== null && (status.takenNext ?? null) === upcoming;
  const toggleShuffle = () => {
    const on = !shuffle;
    setShuffle(on);
    // Çalan şarkı yerinde kalır (yeniden açılmaz); yalnızca sıradakiler değişir. Çekirdeğin
    // sıradaki olarak aldığı ama henüz duyulmayan şarkı yerinde kalır: akışta zaten var.
    if (queueActive) {
      resume.current.chosen = true;
      setQueue(withShuffle(activeQueue, on, random, coreHasUpcoming));
    }
  };
  const enqueue = (paths: string[], place: EnqueuePlace): EnqueueResult => {
    if (paths.length === 0) return "none";
    if (!queueActive) {
      // Çalan (ya da duraklatılmış) bir şarkı var ama sırada değil ("Dosya aç"): kesilmez, eklenenler onun arkasından gelir.
      if (statusPath !== null && (status.state === "playing" || status.state === "paused")) {
        resume.current.chosen = true;
        setQueue({ paths: [statusPath, ...paths], index: 0 });
        return "queued";
      }
      // Eklenenler verilen sırayla çalar (karışık çal açık olsa da: kullanıcı onları sırayla ekledi).
      playQueue(queueFrom(paths, paths[0]!));
      return "started";
    }
    // Çekirdek sıradakini çoktan aldıysa eklenenler onun arkasına girer (aksi halde sıra çekirdekten
    // ayrılır ve çalma durur).
    const announced = place === "next" && coreHasUpcoming;
    resume.current.chosen = true;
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

  // "Birlikte aç": ilk parti sırayı değiştirip çalar, toplama penceresindeki sonrakiler sona eklenir.
  const launchHandler = useRef<(paths: string[]) => void>(() => {});
  useEffect(() => {
    launchHandler.current = (paths: string[]) => {
      const first = paths[0];
      if (first === undefined) return;
      const decision = decideLaunch(launchWindow.current, Date.now());
      launchWindow.current = decision.window;
      if (decision.mode === "append") {
        // Gerçek sıraya eklenir: pencere içinde Sonraki ya da karışık çal kullanılmış olabilir.
        // Sıra bu arada boşaldıysa (temizlendi) parti yeni sıra olur, kendiliğinden çalmaz.
        setQueue((prev) =>
          currentPath(prev) === null
            ? queueFrom(paths, first)
            : enqueueInQueue(prev, paths, "last"),
        );
      } else {
        playQueue(queueFrom(paths, first));
      }
    };
  });
  const playLaunched = useCallback((paths: string[]) => launchHandler.current(paths), []);

  // Kaldığı yerden sürdürme: kayıtlı sıra geri gelir, çalan şarkı duraklatılmış olarak kaldığı
  // konumda yüklenir (kendiliğinden çalmaz). Dosyası olmayanlar çekirdekte sıradan çıkarılır.
  const { available, refresh } = player;
  useEffect(() => {
    if (!available || resume.current.started) return;
    resume.current.started = true;
    void (async () => {
      try {
        // AÇILIŞ KARARI (tek yer, proje sahibi 11 Kasım 2026): dosyayla açılış sürdürmenin önüne
        // geçer. Sürdürme başlamadan önce "Birlikte aç" dosyalarına bakılır; geldiyse kayıtlı oturum
        // uygulanmaz (kayıt silinmez; yeni sıra ilk kaydedilişinde onun yerini alır) ve dosyalar çalar.
        const launched = await launchFilesTake().catch(() => [] as string[]);
        if (launched.length > 0) {
          launchHandler.current(launched);
          return;
        }
        const restored = await sessionLoad();
        // Kullanıcı kayıt okunurken şarkı seçtiyse sürdürülmez: onun seçimi geçerlidir.
        if (resume.current.chosen) return;
        if (restored && !restored.session) {
          // Hiçbir dosya bulunamadı (takılı olmayan disk): kayıt çekirdekte korunur.
          setNotice(unavailableNote(restored.removed));
        } else if (restored?.session) {
          const saved = queueFromSaved(restored.session);
          const path = currentPath(saved);
          // Çekirdek yalnızca bu açılışta hiç şarkı açılmadıysa yükler; yanıt gelene kadar kullanıcı
          // şarkı seçtiyse kayıtlı sıra onun sırasını ezmez (onun şarkısı yüklenenin yerini alır).
          const loaded =
            path !== null && (await sessionRestoreTrack(path, restored.session.positionSecs));
          if (loaded && !resume.current.chosen) {
            setQueue(saved);
            setRequested(path);
            setNotice(removedNote(restored.removed));
            await refresh();
          }
        }
      } catch {
        if (!resume.current.chosen) setNotice("Önceki oturumun şarkısı açılamadı.");
      } finally {
        setResumeReady(true);
      }
    })();
  }, [available, refresh]);

  // Oturum kaydı iki parçadır: sıra yalnızca sıra ya da çalan şarkı değişince yazılır (büyük olabilir);
  // konum küçük bir dosyaya yazılır: duraklatınca/sürdürünce, çalarken aralıklarla, pencere
  // kapanırken. Kapanışta çekirdek konumu bir kez daha tazeler.
  const saveQueue = useRef(() => {});
  const savePosition = useRef(() => {});
  useEffect(() => {
    const writable = () =>
      available && resumeReady && queueActive && status.track?.path === currentPath(activeQueue);
    saveQueue.current = () => {
      if (!writable()) return;
      const saved = savedFrom(activeQueue, player.positionNow());
      if (saved) {
        sessionSave(saved).catch(() => {
          /* Yazılamazsa bir sonraki değişimde yeniden denenir. */
        });
      }
    };
    savePosition.current = () => {
      const path = currentPath(activeQueue);
      if (!writable() || path === null) return;
      sessionSavePosition(path, player.positionNow()).catch(() => {
        /* Yazılamazsa bir sonraki turda yeniden denenir. */
      });
    };
  });
  // Sürdürme bitince de yazılır: kullanıcı o arada şarkı seçtiyse onun sırası kayda geçer.
  useEffect(() => {
    saveQueue.current();
  }, [activeQueue, statusPath, resumeReady]);
  useEffect(() => {
    savePosition.current();
  }, [status.state]);
  useEffect(() => {
    if (!available || status.state !== "playing") return;
    const timer = window.setInterval(() => savePosition.current(), SESSION_SAVE_INTERVAL_MS);
    return () => window.clearInterval(timer);
  }, [available, status.state]);
  useEffect(() => {
    if (!available) return;
    const onHide = () => savePosition.current();
    const onVisibility = () => {
      if (document.visibilityState === "hidden") savePosition.current();
    };
    window.addEventListener("pagehide", onHide);
    document.addEventListener("visibilitychange", onVisibility);
    return () => {
      window.removeEventListener("pagehide", onHide);
      document.removeEventListener("visibilitychange", onVisibility);
    };
  }, [available]);

  // Medya tuşları ve Windows medya kontrolleri (ses düzeyi paneli): program arka plandayken de
  // gelir. Sonraki/Önceki çalma sırasına bağlıdır, bu yüzden burada işlenir.
  const mediaHandlers = useRef({
    next,
    previous,
    toggle: player.toggle,
    stop: player.stop,
    seek: player.seek,
    positionNow: player.positionNow,
  });
  const playing = status.state === "playing";
  const playingRef = useRef(playing);
  useEffect(() => {
    mediaHandlers.current = {
      next,
      previous,
      toggle: player.toggle,
      stop: player.stop,
      seek: player.seek,
      positionNow: player.positionNow,
    };
    playingRef.current = playing;
  });
  useEffect(() => {
    if (!available) return;
    let cancelled = false;
    let unlisten: (() => void) | null = null;
    onMediaButton((input) => {
      const action = mediaAction(input, playingRef.current);
      const handlers = mediaHandlers.current;
      if (action === null) return;
      if (typeof action === "object") {
        if ("seekBy" in action) void handlers.seek(handlers.positionNow() + action.seekBy);
        else void handlers.seek(action.seekTo);
      } else void handlers[action]();
    })
      .then((stop) => {
        if (cancelled) stop();
        else unlisten = stop;
      })
      .catch(() => {
        /* Olay yoksa medya tuşları çalışmaz; program yine kullanılır. */
      });
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [available]);

  return {
    player,
    playList,
    playSet,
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
    notice,
    playLaunched,
    launchReady: resumeReady,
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
