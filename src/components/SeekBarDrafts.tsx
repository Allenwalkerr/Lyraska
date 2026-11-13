/**
 * Şarkı haritası şeridinin üç taslağı (geçici; bkz. `lib/stripDraft.ts`). Hepsi aynı veriyi
 * kullanır; sarma, ipucu ve erişilebilirlik `SeekBar`'da kalır, burada yalnızca çizim var.
 * Çalınan kısım parlak, kalan soluk: içerik iki kez çizilir, parlak kopya çalma konumunda kırpılır.
 * `calm` (epilepsi güvenli modu ya da "animasyonları azalt") açıkken hiçbir şey kendiliğinden
 * hareket etmez, parıldamaz: yalnızca çalma konumu ilerler.
 */
import { useId, type CSSProperties, type ReactNode } from "react";
import {
  energyArea,
  energyAt,
  energyLine,
  shownRoles,
  stringPath,
  stringRing,
  type StripDetail,
  type StripStyle,
} from "../lib/stripDraft";

export interface DraftTrackProps {
  style: Exclude<StripStyle, "klasik">;
  detail: StripDetail;
  /** Çalınan oran (0..1; sürüklerken gidilecek yer). */
  ratio: number;
  positionSecs: number;
  calm: boolean;
}

const pct = (v: number) => `${v * 100}%`;
/** Şeridin yüksekliği (px; `.songmap` ile aynı) ve SVG'nin koordinat sistemi (genişlik 1000). */
const H = 50;

/** Bölüm renklerinden yatay renk geçişi: dalga ve tel bölümün gökyüzü renginde akar. */
function ThemeGradient({
  id,
  detail,
  tone,
}: {
  id: string;
  detail: StripDetail;
  tone: "low" | "high";
}) {
  const stops: ReactNode[] = [];
  detail.sections.forEach((s, i) => {
    const color = `var(--sky-theme-${s.theme}-${tone})`;
    stops.push(<stop key={`${i}a`} offset={s.x} style={{ stopColor: color }} />);
    stops.push(<stop key={`${i}b`} offset={s.x + s.width} style={{ stopColor: color }} />);
  });
  if (stops.length === 0) {
    stops.push(<stop key="0" offset={0} style={{ stopColor: `var(--sky-theme-0-${tone})` }} />);
  }
  return (
    // Kullanıcı birimiyle: yatay tel çizgisinin kutusu sıfır yükseklikli, kutuya göre geçiş çizilmez.
    <linearGradient id={id} gradientUnits="userSpaceOnUse" x1="0" x2="1000" y1="0" y2="0">
      {stops}
    </linearGradient>
  );
}

/** Kırpılmış iki katman: `render(past)` önce soluk, sonra parlak (konuma kadar). */
function Layers({ ratio, render }: { ratio: number; render: (past: boolean) => ReactNode }) {
  return (
    <>
      <div className="songmap__layer draft__future">{render(false)}</div>
      <div
        className="songmap__layer draft__past"
        style={{ clipPath: `inset(-12px ${pct(1 - ratio)} -12px 0)` }}
      >
        {render(true)}
      </div>
    </>
  );
}

/** Bölüm adları şeridin üstünde (dar bölümde yazılmaz, aynı ad art arda yazılmaz). */
function RoleLabels({ detail, className }: { detail: StripDetail; className: string }) {
  return (
    <div className={className} aria-hidden>
      {shownRoles(detail.sections).map((i) => {
        const s = detail.sections[i];
        return s ? (
          <span key={i} style={{ left: pct(s.x) }}>
            {s.role}
          </span>
        ) : null;
      })}
    </div>
  );
}

/* ------------------------------ A: enerji dalgası ------------------------------ */

function EnergyWave({ detail, ratio, calm }: DraftTrackProps) {
  const id = useId();
  const top = 4;
  const floor = H - 7;
  const area = energyArea(detail.energy, { height: floor, floor, top });
  const line = energyLine(detail.energy, { floor, top });
  const render = (past: boolean) => {
    const g = `${id}-${past ? "p" : "f"}`;
    return (
      <>
        <svg className="draft-a__wave" viewBox={`0 0 1000 ${H}`} preserveAspectRatio="none">
          <defs>
            <ThemeGradient id={`${g}-line`} detail={detail} tone="low" />
            <linearGradient id={`${g}-fade`} x1="0" x2="0" y1="0" y2="1">
              <stop offset="0" stopColor="#fff" stopOpacity={past ? 0.55 : 0.2} />
              <stop offset="1" stopColor="#fff" stopOpacity={0} />
            </linearGradient>
            <mask id={`${g}-mask`}>
              <rect x="0" y="0" width="1000" height={H} fill={`url(#${g}-fade)`} />
            </mask>
          </defs>
          <path d={area} fill={`url(#${g}-line)`} mask={`url(#${g}-mask)`} />
          <path
            d={line}
            fill="none"
            stroke={`url(#${g}-line)`}
            strokeWidth={past ? 2 : 1.25}
            vectorEffect="non-scaling-stroke"
            className="draft-a__line"
          />
        </svg>
        <div className="draft-a__bands">
          {detail.sections.map((s, i) => (
            <span
              key={i}
              className={`draft-a__band songmap__section--theme-${s.theme}`}
              style={{ left: pct(s.x), width: `calc(${pct(s.width)} - 2px)` }}
            />
          ))}
        </div>
        {detail.drops.map((d, i) => (
          <span
            key={i}
            className={`draft-a__drop draft-a__drop--${d.tier}`}
            style={
              {
                left: pct(d.x),
                "--drop-top": `${floor - (floor - top) * d.energy}px`,
              } as CSSProperties
            }
          />
        ))}
      </>
    );
  };
  const headTop = floor - (floor - top) * energyAt(detail.energy, ratio);
  return (
    <div className={`songmap draft draft-a${calm ? " is-calm" : ""}`} aria-hidden>
      <RoleLabels detail={detail} className="draft__roles" />
      <Layers ratio={ratio} render={render} />
      {!calm ? (
        <div className="draft-a__shimmer" style={{ clipPath: `inset(0 ${pct(1 - ratio)} 0 0)` }} />
      ) : null}
      <span className="draft-a__head" style={{ left: pct(ratio), top: `${headTop}px` }} />
    </div>
  );
}

/* --------------------------- B: lir teli ve takımyıldız --------------------------- */

/** Telin yüksekliği (px) ve yıldızların çıkabildiği en üst nokta. */
const STRING_Y = 38;
const SKY_TOP = 6;
/** Bu kadar ölçüden fazlaysa sıradan ölçüler çizilmez (yıldızlar birbirine girmesin). */
const MAX_BAR_STARS = 160;

function LyreString({ detail, ratio, positionSecs, calm }: DraftTrackProps) {
  const id = useId();
  const starY = (energy: number) => STRING_Y - 4 - (STRING_Y - 4 - SKY_TOP) * energy;
  // Ölçü yoksa (ölçü güveni düşük) yıldızlar eğrinin eşit aralıklı noktalarıdır.
  const stars =
    detail.bars.length > 0
      ? detail.bars.filter((b) => detail.bars.length <= MAX_BAR_STARS || b.level > 0)
      : Array.from({ length: 49 }, (_, i) => {
          const x = i / 48;
          return {
            x,
            level: (i % 4 === 0 ? 2 : 1) as 0 | 1 | 2,
            energy: energyAt(detail.energy, x),
          };
        });
  const anchors = stars.filter((s) => s.level === 2);
  const constellation =
    anchors.length > 1
      ? "M" +
        anchors.map((s) => `${(s.x * 1000).toFixed(1)},${starY(s.energy).toFixed(1)}`).join(" L")
      : "";
  const nextStrong = detail.drops.find((d) => d.tier === "strong" && d.x > ratio);
  const render = (past: boolean) => {
    const g = `${id}-${past ? "p" : "f"}`;
    return (
      <>
        <svg className="draft-b__sky" viewBox={`0 0 1000 ${H}`} preserveAspectRatio="none">
          <defs>
            <ThemeGradient id={`${g}-string`} detail={detail} tone="low" />
          </defs>
          {constellation ? (
            <path
              d={constellation}
              fill="none"
              className="draft-b__lines"
              strokeWidth={1}
              vectorEffect="non-scaling-stroke"
            />
          ) : null}
          <line
            x1="0"
            x2="1000"
            y1={STRING_Y}
            y2={STRING_Y}
            stroke={`url(#${g}-string)`}
            strokeWidth={past ? 2 : 1}
            vectorEffect="non-scaling-stroke"
            className="draft-b__string"
          />
        </svg>
        {detail.sections.slice(1).map((s, i) => (
          <span
            key={i}
            className={`draft-b__fret draft-b__fret--theme-${s.theme}`}
            style={{ left: pct(s.x) }}
          />
        ))}
        {stars.map((s, i) => (
          <span
            key={i}
            className={`draft-b__star draft-b__star--${s.level}`}
            style={{ left: pct(s.x), top: `${starY(s.energy)}px` }}
          />
        ))}
        {detail.drops.map((d, i) => (
          <span
            key={i}
            className={`draft-b__drop draft-b__drop--${d.tier}${d === nextStrong && !calm ? " is-next" : ""}`}
            style={
              {
                left: pct(d.x),
                top: `${starY(d.energy) - 2}px`,
                "--thread": `${STRING_Y - starY(d.energy) + 2}px`,
              } as CSSProperties
            }
          />
        ))}
      </>
    );
  };
  // Çalma çizgisinde tel her ölçü başında titrer (sakin modda durgun).
  const ring = stringRing(positionSecs, detail.downbeats, calm);
  const vibration =
    ring > 0.02
      ? stringPath(ratio * 1000, STRING_Y, {
          half: 34,
          amp: 4 * ring,
          phase: positionSecs * 2 * Math.PI * 7,
        })
      : null;
  return (
    <div className={`songmap draft draft-b${calm ? " is-calm" : ""}`} aria-hidden>
      <Layers ratio={ratio} render={render} />
      {vibration ? (
        <svg className="draft-b__vibration" viewBox={`0 0 1000 ${H}`} preserveAspectRatio="none">
          <path d={vibration} fill="none" strokeWidth={1.75} vectorEffect="non-scaling-stroke" />
        </svg>
      ) : null}
    </div>
  );
}

/* ------------------------------ C: cümle cetveli ------------------------------ */

/** Dalganın orta çizgisi ve yarı yüksekliği (px). */
const WAVE_MID = 21;
const WAVE_HALF = 15;

function PhraseRuler({ detail, ratio, calm }: DraftTrackProps) {
  const wave = energyArea(
    detail.energy.map((v) => 0.12 + 0.88 * v),
    { height: H, floor: WAVE_MID, top: WAVE_MID - WAVE_HALF, mirror: true },
  );
  // Ölçü yoksa cetvel zamandır: 10 sn'de bir çizgi, dakikada bir uzun.
  const ticks =
    detail.bars.length > 0
      ? detail.bars.filter((b) => detail.bars.length <= 220 || b.level > 0)
      : Array.from({ length: Math.floor(detail.durationSecs / 10) + 1 }, (_, i) => ({
          x: (i * 10) / detail.durationSecs,
          level: (i % 6 === 0 ? 2 : 1) as 0 | 1 | 2,
          energy: 0,
        }));
  // Çalan cümle: son geçilen cümle başından bir sonrakine (cetvelde hafif zemin).
  const phrases = ticks.filter((t) => t.level === 2).map((t) => t.x);
  let from = 0;
  let to = 1;
  for (const x of phrases) {
    if (x <= ratio) from = x;
    else {
      to = x;
      break;
    }
  }
  const render = (past: boolean) => (
    <>
      <svg className="draft-c__wave" viewBox={`0 0 1000 ${H}`} preserveAspectRatio="none">
        <path d={wave} className={past ? "draft-c__fill is-past" : "draft-c__fill"} />
      </svg>
      <div className="draft-c__bands">
        {detail.sections.map((s, i) => (
          <span
            key={i}
            className={`draft-c__band songmap__section--theme-${s.theme}`}
            style={{ left: pct(s.x), width: `calc(${pct(s.width)} - 2px)` }}
          />
        ))}
      </div>
      <div className="draft-c__ruler">
        {ticks.map((t, i) => (
          <span
            key={i}
            className={`draft-c__tick draft-c__tick--${t.level}`}
            style={{ left: pct(t.x) }}
          />
        ))}
      </div>
      {detail.drops.map((d, i) => (
        <span
          key={i}
          className={`draft-c__drop draft-c__drop--${d.tier}`}
          style={{ left: pct(d.x) }}
        />
      ))}
    </>
  );
  return (
    <div className={`songmap draft draft-c${calm ? " is-calm" : ""}`} aria-hidden>
      <RoleLabels detail={detail} className="draft__roles draft__roles--mono" />
      {!calm && phrases.length > 1 ? (
        <span className="draft-c__phrase" style={{ left: pct(from), width: pct(to - from) }} />
      ) : null}
      <Layers ratio={ratio} render={render} />
    </div>
  );
}

/** Seçilen taslağın şeridi. */
export function DraftTrack(props: DraftTrackProps) {
  if (props.style === "a") return <EnergyWave {...props} />;
  if (props.style === "b") return <LyreString {...props} />;
  return <PhraseRuler {...props} />;
}
