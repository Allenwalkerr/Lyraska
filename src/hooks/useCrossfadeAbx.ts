import { useCallback, useEffect, useRef, useState } from "react";
import {
  CROSSFADE_ABX_INACTIVE,
  CROSSFADE_OVERVIEW_EMPTY,
  crossfadeAbxAnswer,
  crossfadeAbxCheck,
  crossfadeAbxOverview,
  crossfadeAbxPause,
  crossfadeAbxSelect,
  crossfadeAbxStart,
  crossfadeAbxStatus,
  crossfadeAbxStop,
  type ComparisonKind,
  type CrossfadeAbxOverview,
  type CrossfadeAbxStatus,
  type PairCheck,
  type PairLabel,
} from "../lib/backend";

/** Test sürerken durumun (konum) sorulma aralığı. */
const POLL_MS = 250;

export interface CrossfadeAbxControls {
  status: CrossfadeAbxStatus;
  /** Her türde kaç çift; özet yalnızca 20 çifte ulaşan türde. */
  overview: CrossfadeAbxOverview;
  kind: ComparisonKind;
  setKind: (kind: ComparisonKind) => void;
  outgoing: string | null;
  incoming: string | null;
  setPair: (outgoing: string | null, incoming: string | null) => void;
  /** Seçili çiftin önden denetimi (`null`: denetlenmedi ya da sürüyor). */
  check: PairCheck | null;
  checking: boolean;
  /** Denetimi yineler (ör. "analiz edilmedi" dedikten sonra analiz bitti). */
  recheck: () => void;
  /** Bu çiftte dinlenen etiketler (ikisi de dinlenmeden yanıt verilmez). */
  heard: PairLabel[];
  /** "Şarkıları tanıyor muydunuz?" (isteğe bağlı; `null`: söylenmedi). */
  familiar: boolean | null;
  setFamiliar: (familiar: boolean | null) => void;
  /** Yanıttan sonra yeni çift seçiliyor (test kurulu kalır, ses aygıtı testte). */
  choosing: boolean;
  /** Çift hazırlanırken (iki geçiş çiziliyor) ya da yanıt yazılırken. */
  busy: boolean;
  error: string | null;
  start: () => Promise<void>;
  select: (label: PairLabel) => Promise<void>;
  pause: () => Promise<void>;
  answer: (preference: PairLabel) => Promise<void>;
  /** Yanıttan sonra: yeni çift seçimine geç. */
  nextPair: () => Promise<void>;
  stop: () => Promise<void>;
}

function message(error: unknown): string {
  return typeof error === "string" ? error : error instanceof Error ? error.message : String(error);
}

/**
 * Kör geçiş testi (M4a). `visible`: panel açık mı; değilse süren çift duraklatılır ve durum
 * sorulmaz. `onPlayerChange`: test başlayınca ya da kapanınca (çekirdek çalan şarkıyı kapatır ya da
 * kaldığı yerde geri açar).
 */
export function useCrossfadeAbx(
  visible: boolean,
  onPlayerChange?: () => void,
): CrossfadeAbxControls {
  const [status, setStatus] = useState<CrossfadeAbxStatus>(CROSSFADE_ABX_INACTIVE);
  const [overview, setOverview] = useState<CrossfadeAbxOverview>(CROSSFADE_OVERVIEW_EMPTY);
  const [kind, setKind] = useState<ComparisonKind>("smartVsFlat");
  const [outgoing, setOutgoing] = useState<string | null>(null);
  const [incoming, setIncoming] = useState<string | null>(null);
  // Denetimin sonucu, hangi çiftin olduğuyla: seçim değişince eskisi kendiliğinden geçersiz.
  const [checked, setChecked] = useState<{ key: string; check: PairCheck } | null>(null);
  const [heard, setHeard] = useState<PairLabel[]>([]);
  const [familiar, setFamiliar] = useState<boolean | null>(null);
  const [choosing, setChoosing] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const alive = useRef(true);
  // İsteklerin sıra numarası: geç gelen eski yanıt yenisinin üstüne yazmasın (ör. yanıttan önce
  // gönderilmiş bir durum sorgusu "yanıtlandı"yı geri almasın).
  const issued = useRef(0);
  const applied = useRef(0);

  useEffect(() => {
    alive.current = true;
    return () => {
      alive.current = false;
    };
  }, []);

  const apply = useCallback((id: number, next: CrossfadeAbxStatus) => {
    if (!alive.current || id < applied.current) return;
    applied.current = id;
    setStatus(next);
  }, []);
  const run = useCallback(
    async (action: () => Promise<CrossfadeAbxStatus>): Promise<boolean> => {
      try {
        const next = await action();
        // Sıra numarası yanıt gelince verilir: komut sürerken gönderilen (eski durumu taşıyan) bir
        // sorgu komutun yanıtını geçersiz kılmasın (ör. yeni çift kurulmuşken eski çift görünmesin).
        apply(++issued.current, next);
        return true;
      } catch (e) {
        if (alive.current) setError(message(e));
        return false;
      }
    },
    [apply],
  );
  const refreshOverview = useCallback(async () => {
    try {
      const next = await crossfadeAbxOverview();
      if (alive.current) setOverview(next);
    } catch (e) {
      if (alive.current) setError(message(e));
    }
  }, []);

  // Test başlayınca ya da kapanınca oynatıcı da güncellensin.
  const playerChange = useRef(onPlayerChange);
  useEffect(() => {
    playerChange.current = onPlayerChange;
  }, [onPlayerChange]);
  const wasActive = useRef(status.active);
  useEffect(() => {
    if (wasActive.current === status.active) return;
    wasActive.current = status.active;
    playerChange.current?.();
  }, [status.active]);

  // Denetimi yinelemek için (ör. analiz sonradan bitti).
  const [checkRound, setCheckRound] = useState(0);

  // Panel açılınca güncel durum ve ilerleme.
  useEffect(() => {
    if (!visible) return;
    void run(crossfadeAbxStatus);
    crossfadeAbxOverview()
      .then((next) => {
        if (alive.current) setOverview(next);
      })
      .catch((e: unknown) => {
        if (alive.current) setError(message(e));
      });
  }, [visible, run]);

  // Panelden ayrılınca ses arkada çalmasın.
  useEffect(() => {
    if (!visible && status.active && status.playing) void run(crossfadeAbxPause);
  }, [visible, status.active, status.playing, run]);

  // Test sürerken konum ve durum; yanıt gelmeden yenisi gönderilmez.
  useEffect(() => {
    if (!visible || !status.active) return;
    let inFlight = false;
    const timer = window.setInterval(() => {
      if (inFlight) return;
      inFlight = true;
      const id = ++issued.current;
      crossfadeAbxStatus()
        .then((next) => apply(id, next))
        .catch(() => {})
        .finally(() => {
          inFlight = false;
        });
    }, POLL_MS);
    return () => window.clearInterval(timer);
  }, [visible, status.active, apply]);

  // Seçilen çiftin önden denetimi: hizalanamıyorsa nedeni dinlemeden önce görünür. Tür de anahtarda:
  // germe ↔ varispeed türü daha geniş tempo farkını hizalar (%4) ve çok yakın çifti reddeder.
  const pairKey =
    outgoing !== null && incoming !== null ? `${outgoing}\n${incoming}\n${kind}` : null;
  useEffect(() => {
    if (outgoing === null || incoming === null) return;
    const key = `${outgoing}\n${incoming}\n${kind}`;
    let current = true;
    crossfadeAbxCheck({ outgoing, incoming }, kind)
      .then((check) => {
        if (current && alive.current) setChecked({ key, check });
      })
      .catch((e: unknown) => {
        if (current && alive.current)
          setChecked({ key, check: { alignable: false, reason: message(e) } });
      });
    return () => {
      current = false;
    };
  }, [outgoing, incoming, kind, checkRound]);
  const check = checked !== null && checked.key === pairKey ? checked.check : null;

  const setPair = useCallback((out: string | null, inc: string | null) => {
    setOutgoing(out);
    setIncoming(inc);
    setError(null);
  }, []);

  const start = useCallback(async () => {
    if (!outgoing || !incoming) return;
    setBusy(true);
    setError(null);
    const ok = await run(() => crossfadeAbxStart({ outgoing, incoming }, kind));
    if (!alive.current) return;
    if (ok) {
      setHeard([]);
      setFamiliar(null);
      setChoosing(false);
    }
    // Atlanan çift ilerlemede sayılır.
    await refreshOverview();
    if (alive.current) setBusy(false);
  }, [outgoing, incoming, kind, run, refreshOverview]);

  const select = useCallback(
    async (label: PairLabel) => {
      setHeard((prev) => (prev.includes(label) ? prev : [...prev, label]));
      await run(() => crossfadeAbxSelect(label));
    },
    [run],
  );

  const answer = useCallback(
    async (preference: PairLabel) => {
      setBusy(true);
      setError(null);
      await run(() => crossfadeAbxAnswer(preference, familiar));
      await refreshOverview();
      if (alive.current) setBusy(false);
    },
    [familiar, run, refreshOverview],
  );

  const nextPair = useCallback(async () => {
    if (status.playing) await run(crossfadeAbxPause);
    if (!alive.current) return;
    setOutgoing(null);
    setIncoming(null);
    setError(null);
    setChoosing(true);
  }, [status.playing, run]);

  const stop = useCallback(async () => {
    setError(null);
    await run(crossfadeAbxStop);
    if (alive.current) setChoosing(false);
    await refreshOverview();
  }, [run, refreshOverview]);

  return {
    status,
    overview,
    kind,
    setKind,
    outgoing,
    incoming,
    setPair,
    check,
    checking: pairKey !== null && check === null,
    recheck: () => {
      setChecked(null);
      setCheckRound((n) => n + 1);
    },
    heard,
    familiar,
    setFamiliar,
    // Test kapanınca (başka yerden de) seçim görünümü kendiliğinden biter.
    choosing: choosing && status.active,
    busy,
    error,
    start,
    select,
    pause: async () => {
      await run(crossfadeAbxPause);
    },
    answer,
    nextPair,
    stop,
  };
}
