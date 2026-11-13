import { useCallback, useEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";
import {
  IDLE_STATUS,
  errorMessage,
  getAppInfo,
  getPlaybackStatus,
  isDesktop,
  onPlaybackAdvanceFailed,
  onPlaybackAdvanced,
  openTrack,
  pickAudioFile,
  seekPlayback,
  stopPlayback,
  togglePlayback,
  type ListenSource,
  type OpenIntent,
  type PlaybackStatus,
} from "../lib/backend";
import {
  ClockOffset,
  FrameClock,
  displayTime,
  nextFrameAt,
  positionAt,
  reanchor,
  statusTime,
  type ClockAnchor,
} from "../lib/clock";

/** Durum sorgulama aralığı. Ekrandaki süre arada saatle akıcı ilerler. */
const POLL_MS = 250;
/** Ok tuşlarıyla sarma adımı (saniye). */
export const SEEK_STEP_SECONDS = 5;

export interface PlayerControls {
  status: PlaybackStatus;
  /**
   * Son bilinen konum: ses motorunun düzenli bildiriminde (saniyede birkaç kez) ve sarmada
   * güncellenir. Her karede akıcı ilerleyen konum için [`useLivePosition`]: ekranın tamamı
   * her karede yeniden çizilmesin diye yalnızca onu gösteren bileşenler kullanır.
   */
  position: number;
  /**
   * Tam şu anki konum (saat ölçümü; React çizimini beklemez). İşaretleme için. `at` verilirse o
   * andaki (`performance.now()` ms; ekran karesinin anı).
   */
  positionNow: (at?: number) => number;
  /** Ses çalınabilir mi? (Tarayıcı önizlemesinde hayır.) */
  available: boolean;
  /** Son komut hatası; bir sonraki başarılı komutta temizlenir. */
  error: string | null;
  openFile: () => Promise<void>;
  /**
   * Şarkıyı açar. `true`: açıldı; `false`: çekirdek açamadı (hata `error`'da); `undefined`:
   * başka bir komut sürdüğü için sıraya alındı, sonucu bilinmiyor.
   */
  openPath: (path: string, context?: OpenContext) => Promise<boolean | undefined>;
  toggle: () => Promise<void>;
  stop: () => Promise<void>;
  /** Şarkıda verilen saniyeye atlar. Ekran beklemeden yeni konumu gösterir. */
  seek: (seconds: number) => Promise<void>;
  /**
   * Çekirdeğin durumunu yeniden sorar. Başka bir yer oturumu değiştirdiğinde (kör test çalan
   * şarkıyı kapatıp bitince geri açar) ekran güncellensin diye.
   */
  refresh: () => Promise<void>;
}

/**
 * Şarkı açılırken çekirdeğe söylenen bağlam (dinleme günlüğü için): kullanıcı ne yaptı, sıra karışık
 * mı. Verilmezse çekirdek kendi bildiğiyle kaydeder.
 */
export interface OpenContext {
  intent?: OpenIntent;
  source?: ListenSource;
  /** Şarkı Otomatik DJ setinin (DJ'in koyduğu) şarkısı (dinleme günlüğü). */
  autoDj?: boolean;
}

/** Bağlamsız çağrıda çekirdeğe yalnızca yol gider (eski sözleşme). */
function openWith(path: string, context?: OpenContext): Promise<void> {
  const opened = context
    ? openTrack(path, context.intent, context.source, context.autoDj)
    : openTrack(path);
  return opened.then(() => undefined);
}

const now = () => performance.now();

/**
 * Oynatıcıyı yöneten hook: komutları Rust çekirdeğine iletir, durumu düzenli
 * aralıklarla sorar, konumu akıcı bir saatle gösterir ve klavye kısayollarını bağlar.
 * (Sürükle-bırak ana ekranda ele alınır: şarkılar sıraya, klasörler kütüphaneye.)
 *
 * Kısayollar: Boşluk = çal/duraklat, ←/→ = 5 sn geri/ileri, Ctrl+O = dosya aç.
 */
export interface PlayerOptions {
  /** Şarkı sonuna kadar çalınınca bir kez çağrılır (sıradaki şarkıya geçmek için). */
  onEnded?: (status: PlaybackStatus) => void;
  /** Çekirdek sıradakini açamadı ve çalan şarkı kalmadı (yük: açılamayan şarkı). */
  onAdvanceFailed?: (path: string) => void;
}

export function usePlayer(extensions: string[], options: PlayerOptions = {}): PlayerControls {
  const available = isDesktop();
  const [status, setStatus] = useState<PlaybackStatus>(IDLE_STATUS);
  const [position, setPosition] = useState(0);
  const [error, setError] = useState<string | null>(null);

  const statusRef = useRef(status);
  const anchor = useRef<ClockAnchor | null>(null);
  /** Çekirdeğin duvar saati ile arayüzün saati arasındaki farkın tahmini. */
  const clockOffset = useRef(new ClockOffset());
  const busy = useRef(false);
  /** Bir komut sürerken açılmak istenen şarkı (o komut bitince açılır). */
  const pendingOpen = useRef<{ path: string; context?: OpenContext } | null>(null);
  const seekInFlight = useRef(false);
  const pendingSeek = useRef<number | null>(null);
  const onEnded = useRef(options.onEnded);
  useEffect(() => {
    onEnded.current = options.onEnded;
  }, [options.onEnded]);
  const onAdvanceFailed = useRef(options.onAdvanceFailed);
  useEffect(() => {
    onAdvanceFailed.current = options.onAdvanceFailed;
  }, [options.onAdvanceFailed]);

  /** Şu anki tahmini konum (saniye). */
  const positionNow = useCallback((at: number = now()) => {
    const current = statusRef.current;
    if (!anchor.current) return current.positionSecs;
    return positionAt(anchor.current, at, current.track?.durationSecs ?? null);
  }, []);

  /**
   * Ses motorundan gelen durumu uygular. `exact` ise konum olduğu gibi alınır
   * (komut cevapları); değilse küçük sapmalar yumuşakça düzeltilir (düzenli sorgular).
   * `at`: konumun geçerli olduğu an (`performance.now()` ms); düzenli sorguda `statusTime` (çekirdeğin
   * ölçüm anı; bilinmiyorsa kısa sorguda istek ile yanıtın ortası).
   */
  const applyStatus = useCallback((next: PlaybackStatus, exact: boolean, at: number = now()) => {
    const previous = statusRef.current;
    statusRef.current = next;
    setStatus(next);
    if (
      previous.state !== "ended" &&
      next.state === "ended" &&
      previous.track?.path === next.track?.path
    ) {
      onEnded.current?.(next);
    }

    // Sarma sürerken gelen eski konumlar ekranı geri çekmesin.
    if (seekInFlight.current && !exact) return;

    const running = next.state === "playing";
    const duration = next.track?.durationSecs ?? null;
    const trackChanged = previous.track?.path !== next.track?.path;
    anchor.current =
      exact || trackChanged
        ? { position: next.positionSecs, at, running }
        : reanchor(anchor.current, next.positionSecs, running, at, duration);
    setPosition(positionAt(anchor.current, now(), duration));
  }, []);

  /**
   * Yanıttaki konumun geçerli olduğu an: çekirdeğin ölçüm anı (`statusTime`), yanıt geç işlense de
   * (ağır sahne açılırken). Yanıtın okunduğu an saat farkı tahminine de eklenir.
   */
  const replyAt = useCallback(
    (next: PlaybackStatus, sentAt: number, previousAt: number | null = null) => {
      const receivedAt = now();
      if (next.readAtMs !== undefined) clockOffset.current.add(next.readAtMs, sentAt, receivedAt);
      return statusTime(
        next.positionAtMs,
        clockOffset.current.estimate(performance.timeOrigin),
        sentAt,
        receivedAt,
        previousAt,
      );
    },
    [],
  );

  /**
   * Komutları sıraya koyar: aynı anda iki komut gönderilmez. Bir komut sürerken gelen komut
   * yok sayılır (art arda basışlar birikmez); yalnızca açılmak istenen şarkı bekletilir ve
   * komut bitince açılır (#52).
   */
  const run = useCallback(
    async (command: () => Promise<PlaybackStatus | void>): Promise<boolean | undefined> => {
      if (busy.current) return undefined;
      busy.current = true;
      // İlk komutun sonucu çağırana döner (bekletilen açılışlar kendi hatasını `error`'a yazar).
      let succeeded = true;
      try {
        let next: (() => Promise<PlaybackStatus | void>) | null = command;
        let first = true;
        while (next) {
          try {
            const sentAt = now();
            const result = await next();
            const status = result ?? (await getPlaybackStatus());
            applyStatus(status, true, replyAt(status, sentAt));
            setError(null);
          } catch (e) {
            if (first) succeeded = false;
            setError(errorMessage(e));
            applyStatus(await getPlaybackStatus().catch(() => IDLE_STATUS), true);
          }
          first = false;
          const waiting = pendingOpen.current;
          pendingOpen.current = null;
          next = waiting === null ? null : () => openWith(waiting.path, waiting.context);
        }
      } finally {
        busy.current = false;
      }
      return succeeded;
    },
    [applyStatus, replyAt],
  );

  const openPath = useCallback(
    (path: string, context?: OpenContext) => {
      // Bir komut (ör. başka bir şarkının açılışı) sürüyorsa bu şarkı onun ardından açılır;
      // arada istenenlerden yalnızca sonuncusu.
      if (busy.current) {
        pendingOpen.current = { path, context };
        return Promise.resolve(undefined);
      }
      return run(async () => {
        await openWith(path, context);
      });
    },
    [run],
  );

  const openFile = useCallback(async () => {
    if (!available || busy.current) return;
    try {
      // Uzantı listesi program bilgisiyle gelir; henüz gelmediyse önce onu al ki pencere
      // süzgeçsiz açılmasın.
      const filters = extensions.length > 0 ? extensions : (await getAppInfo()).supportedExtensions;
      const path = await pickAudioFile(filters);
      if (path) await openPath(path);
    } catch (e) {
      setError(errorMessage(e));
    }
  }, [available, extensions, openPath]);

  const toggle = useCallback(() => run(togglePlayback).then(() => undefined), [run]);
  const stop = useCallback(() => run(stopPlayback).then(() => undefined), [run]);

  const seek = useCallback(
    async (seconds: number) => {
      const current = statusRef.current;
      if (!current.track) return;
      const duration = current.track.durationSecs ?? Infinity;
      const target = Math.min(Math.max(0, seconds), duration);

      // Ekranı hemen yeni konuma taşı; ses motoru arkadan yetişir.
      anchor.current = { position: target, at: now(), running: current.state === "playing" };
      setPosition(target);

      // Bir sarma sürüyorsa yalnızca en son hedefi hatırla (art arda basışlar birikir).
      if (seekInFlight.current) {
        pendingSeek.current = target;
        return;
      }
      seekInFlight.current = true;
      try {
        let next = target;
        for (;;) {
          const result = await seekPlayback(next);
          if (pendingSeek.current === null) {
            seekInFlight.current = false;
            applyStatus(result, true);
            break;
          }
          next = pendingSeek.current;
          pendingSeek.current = null;
        }
        setError(null);
      } catch (e) {
        seekInFlight.current = false;
        pendingSeek.current = null;
        setError(errorMessage(e));
        applyStatus(await getPlaybackStatus().catch(() => IDLE_STATUS), true);
      }
    },
    [applyStatus],
  );

  // Şarkı açıkken durumu düzenli sor (konum, şarkı sonu, aygıt hataları).
  const hasTrack = status.track !== null;
  useEffect(() => {
    if (!available || !hasTrack) return;
    // Yanıt gelmeden yenisi gönderilmez: çekirdek meşgulken (şarkı açılırken kilit birkaç
    // saniye tutulabilir) sorgular birikip çekirdeğin iş parçacıklarını bekletmesin, eski
    // yanıt yenisinden sonra gelip konumu geri çekmesin.
    let inFlight = false;
    let cancelled = false;
    const timer = window.setInterval(() => {
      if (inFlight) return;
      inFlight = true;
      const sentAt = now();
      getPlaybackStatus()
        .then((next) => {
          if (cancelled) return;
          applyStatus(next, false, replyAt(next, sentAt, anchor.current?.at ?? null));
        })
        .catch(() => {
          /* Geçici hata: bir sonraki turda yeniden denenir. */
        })
        .finally(() => {
          inFlight = false;
        });
    }, POLL_MS);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [available, hasTrack, applyStatus, replyAt]);

  const refresh = useCallback(async () => {
    if (!available) return;
    try {
      applyStatus(await getPlaybackStatus(), true);
    } catch {
      /* Geçici hata: bir sonraki komutta yeniden sorulur. */
    }
  }, [available, applyStatus]);

  // Çekirdek şarkı sonunda sıradakini kendisi açınca durum hemen sorulur: küçültülmüş pencerede
  // yoklama zamanlayıcısı saniyede bire, sonra dakikada bire düşer; olay buna bağlı değildir.
  useEffect(() => {
    if (!available) return;
    let cancelled = false;
    let unlisten: (() => void) | null = null;
    onPlaybackAdvanced(() => void refresh())
      .then((stop) => {
        if (cancelled) stop();
        else unlisten = stop;
      })
      .catch(() => {
        /* Olay yoksa yoklama yetmeye devam eder. */
      });
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [available, refresh]);

  // Çekirdek sıradakini açamadıysa oturum kapanmıştır: durum `error` olur, `ended` görülmez ve
  // şarkı yoksa yoklama durur. Arayüz bunu eski `openPath` reddi gibi ele alır (sıradakine geçer).
  useEffect(() => {
    if (!available) return;
    let cancelled = false;
    let unlisten: (() => void) | null = null;
    onPlaybackAdvanceFailed((path) => {
      void refresh().then(() => onAdvanceFailed.current?.(path));
    })
      .then((stop) => {
        if (cancelled) stop();
        else unlisten = stop;
      })
      .catch(() => {
        /* Olay yoksa yalnızca bu bildirim kaybolur. */
      });
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [available, refresh]);

  // Klavye kısayolları
  useEffect(() => {
    if (!available) return;
    const onKey = (event: KeyboardEvent) => {
      // Odak bir düğmedeyse Boşluk o düğmeye basar; çift komut gönderme.
      const target = event.target instanceof Element ? event.target : null;
      const interactive = target?.closest("button, input, select, textarea, [contenteditable]");
      if (event.code === "Space" && !interactive && !event.repeat) {
        event.preventDefault();
        void toggle();
      } else if (
        (event.key === "ArrowLeft" || event.key === "ArrowRight") &&
        !event.altKey && // Alt+←/→: sözleri kaydırır (useLyrics)
        !interactive &&
        statusRef.current.track
      ) {
        event.preventDefault();
        const direction = event.key === "ArrowRight" ? 1 : -1;
        // Ekranda görülen konumdan say: art arda basışlar birikir.
        void seek(positionNow() + direction * SEEK_STEP_SECONDS);
      } else if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "o") {
        event.preventDefault();
        void openFile();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [available, toggle, openFile, seek, positionNow]);

  return {
    status,
    position,
    positionNow,
    available,
    error,
    openFile,
    openPath,
    toggle,
    stop,
    seek,
    refresh,
  };
}

/**
 * Çalarken her ekran karesinde akıcı ilerleyen konum: bu karenin ekrana çıkacağı andaki konum
 * (duraklatılmışken son bilinen konum).
 * Yalnızca konumu gösteren küçük bileşenler (süre, şarkı haritası şeridi, drop sayacı)
 * kullanır: yoksa her karede bütün ekran (çekmecedeki paneller, kütüphane listesi) yeniden
 * çizilirdi; büyük kütüphanede bu, karenin önemli bir kısmını yiyordu.
 */
export function useLivePosition(
  player: Pick<PlayerControls, "status" | "position" | "positionNow">,
) {
  const { status, position, positionNow } = player;
  const playing = status.state === "playing";
  const [live, setLive] = useState(position);
  // Kare saati duraklat/sürdürde sıfırlanmaz (yavaş makinede ilk kareler yeniden 60 Hz sanılmasın).
  const [clock] = useState(() => new FrameClock());
  // Sarma ve ses motorunun bildirimi bir sonraki kareyi beklemeden görünsün. Bildirim şimdiki anın
  // konumudur; çalarken ekrandaki konum karenin ekrana çıkacağı anınki: bir kare eklenir (yoksa her
  // bildirimde söz bir kare geri sıçrardı).
  const [known, setKnown] = useState(position);
  if (known !== position) {
    setKnown(position);
    setLive(playing ? position + clock.frameMs() / 1000 : position);
  }
  useEffect(() => {
    if (!playing || typeof window.requestAnimationFrame !== "function") return;
    let raf = 0;
    let lastAt = -Infinity;
    const tick = (frameStamp: number) => {
      // Konum, karenin ekrana çıkacağı ana göre okunur (ölçülen kare süresiyle; ardışık karelerde an
      // küçük adımlarla geri gitmez, söz bir kelime geri dönüp yanıp sönmesin) ve bu karede hemen
      // çizilir: React'in sıradan güncellemesi kare boyandıktan sonra işlenir, konum bir kare geride kalırdı.
      const frameMs = clock.tick(frameStamp);
      lastAt = nextFrameAt(lastAt, displayTime(frameStamp, now(), frameMs), frameMs);
      const at = lastAt;
      flushSync(() => setLive(positionNow(at)));
      raf = window.requestAnimationFrame(tick);
    };
    raf = window.requestAnimationFrame(tick);
    return () => window.cancelAnimationFrame(raf);
  }, [playing, positionNow, clock]);
  // Duraklatılmışken ya da sarınca (bir sonraki kareden önce) bilinen konum.
  return playing ? live : position;
}
