/**
 * "Resim seç…" düğmesi denetiminin (scripts/check-scenes.mjs) tıklama kaydını okunur bir nedene çevirir.
 *
 * Neden: Playwright'ın `click()`'i "başarılı" dönse de `click` olayı düğmeye ulaşmamış olabilir. Playwright
 * isabeti yalnızca ilk olayda (`pointerdown`) denetler; basma ile bırakma arasında düğüm değişir ya da
 * üstü örtülürse `click` başka öğeye gider, sayfaya hiç olay ulaşmazsa ya da sayfa bu arada yeniden
 * yüklenirse de tıklama "tamam" sayılır (playwright-core `setupHitTargetInterceptor`, `.catch(() => "done")`).
 * 13 Kasım 2026'da CI'da (PR #326) tıklama başarılı döndü, sayfa 2 ms'de yanıt veriyordu, ama pencere
 * açılmadı; ileti hangisinin olduğunu söylemiyordu. Kayıt sayfada tutulur (olayların hedefi, düğümün
 * aynısı mı, sinema görünümü, sonraki kareler); bu dosya yalnızca saf metin işidir ve test edilir.
 */

/** Kaydedilen fare olayları (yakalama evresinde, yalnızca güvenilir olaylar). */
export const PROBE_EVENTS = ["pointerdown", "mousedown", "pointerup", "mouseup", "click"];

/**
 * Sayfadaki kayıt.
 * @typedef {{
 *   type: string,
 *   target: string,
 *   onButton: boolean,
 *   cinema: boolean,
 * }} ProbeEvent
 * @typedef {{
 *   armed: boolean,
 *   events: ProbeEvent[],
 *   buttonConnected: boolean,
 *   sameButton: boolean,
 *   dialogOpened: boolean,
 *   frames: number,
 *   navigations: number,
 * }} ProbeRecord
 */

/** Olayın kısa yazımı: `click→düğme`, `mouseup→DIV.photo-scene (sinema)`. */
function eventText(/** @type {ProbeEvent} */ e) {
  return `${e.type}→${e.onButton ? "düğme" : e.target}${e.cinema ? " (sinema)" : ""}`;
}

/**
 * Tıklamanın sayfada ne olduğunu, en olası nedenle birlikte tek satırda yazar.
 * @param {ProbeRecord} r
 * @returns {string}
 */
export function describeClickProbe(r) {
  if (r.navigations > 0 || !r.armed) {
    return `sayfa tıklama sırasında yeniden yüklendi (${r.navigations} gezinme; kayıt sıfırlandı)`;
  }
  const seen = r.events.map(eventText).join(", ");
  const click = r.events.filter((e) => e.type === "click");
  /** @type {string} */
  let verdict;
  if (r.events.length === 0) {
    verdict = "sayfaya hiç fare olayı ulaşmadı";
  } else if (click.some((e) => e.onButton)) {
    verdict = r.dialogOpened
      ? "click düğmeye ulaştı, pencere açıldı"
      : "click düğmeye ulaştı ama işleyici pencereyi açmadı";
  } else if (!r.sameButton || !r.buttonConnected) {
    verdict = "düğme tıklama sırasında yeniden kuruldu (basılan düğüm artık belgede değil)";
  } else if (click.length > 0) {
    verdict = "click düğmeye değil başka öğeye gitti";
  } else {
    verdict = "click olayı hiç oluşmadı (basma ile bırakma farklı öğelerde)";
  }
  return `${verdict} · olaylar: ${seen || "yok"} · sonra ${r.frames} kare`;
}

/** Terminal renk kodu (ör. ESC "[2m"): Playwright kaydı bunlarla yazar; iletiye girmez. */
const ANSI_COLOR = new RegExp(`${String.fromCharCode(27)}\\[[0-9;]*m`, "g");

/** Playwright eylem hatasının iletide tutulan son adım sayısı. */
const ACTION_LOG_TAIL = 8;

/**
 * Playwright eylem hatasını (ör. `locator.hover` zaman aşımı) tek satıra çevirir: ilk satır ve "Call log:"
 * kaydının son adımları. Eskiden yalnızca ilk satır ve "intercepts" satırları tutuluyordu; 5 Aralık 2026'da
 * (PR #344, iki koşuda) fare düğmeye 30 sn'de gelemedi ve Playwright'ın neyi beklediği (görünür, kararlı,
 * örtülü mü) iletide yoktu.
 * @param {unknown} error
 * @returns {string}
 */
export function describeActionError(error) {
  const lines = String(error).replace(ANSI_COLOR, "").split("\n");
  const first = lines[0].trim();
  const logAt = lines.findIndex((l) => l.trim() === "Call log:");
  if (logAt < 0) return first;
  const steps = lines
    .slice(logAt + 1)
    .map((l) => l.trim().replace(/^- /, ""))
    .filter((l) => l !== "");
  const skipped = steps.length - ACTION_LOG_TAIL;
  const tail = skipped > 0 ? [`${skipped} adım atlandı`, ...steps.slice(skipped)] : steps;
  return [first, ...tail].join(" · ");
}

/**
 * CDP `Performance.getMetrics` ölçümü (saniye): yalnızca kullanılan alanlar.
 * @typedef {{
 *   Timestamp: number,
 *   TaskDuration: number,
 *   ScriptDuration: number,
 *   LayoutDuration: number,
 *   RecalcStyleDuration: number,
 * }} MainThreadMetrics
 */

/** Ana iş parçacığının bu paydan az dolu olduğu aralıkta bekleme başka yerdedir. */
const IDLE_SHARE = 0.25;

/**
 * İki ölçüm arasında ana iş parçacığının ne kadar dolu olduğu ve uzun görevler (ms). Sayfa yavaş yanıt verirken
 * ana iş parçacığı doluysa neden sayfanın kendi işidir (betik, yerleşim, stil); boşsa bekleme dışarıdadır (ekran
 * kartı süreci, süreçler arası ileti). 7 Aralık 2026: "Resim seç…" iki koşuda düştü, sayfanın yanıtı 8,8 sn'ye
 * çıkmıştı ve nedeni iletide yoktu.
 * @param {MainThreadMetrics | null} before
 * @param {MainThreadMetrics | null} after
 * @param {number[]} longTasks
 * @returns {string}
 */
export function describeMainThread(before, after, longTasks) {
  if (!before || !after || after.Timestamp <= before.Timestamp)
    return "ana iş parçacığı ölçülemedi";
  const ms = (/** @type {number} */ seconds) => Math.round(seconds * 1000);
  const wall = after.Timestamp - before.Timestamp;
  const d = (/** @type {keyof MainThreadMetrics} */ k) => after[k] - before[k];
  const busy = d("TaskDuration");
  const share = busy / wall;
  const parts =
    `betik ${ms(d("ScriptDuration"))}, yerleşim ${ms(d("LayoutDuration"))}, ` +
    `stil ${ms(d("RecalcStyleDuration"))} ms`;
  const idle = share < IDLE_SHARE ? " · bekleme ana iş parçacığı dışında" : "";
  const tasks =
    longTasks.length === 0
      ? "uzun görev yok"
      : `uzun görev ${longTasks.length} (en uzun ${Math.round(Math.max(...longTasks))} ms, toplam ` +
        `${Math.round(longTasks.reduce((x, y) => x + y, 0))} ms)`;
  return (
    `ana iş parçacığı ${ms(wall)} ms'nin ${ms(busy)} ms'si dolu ` +
    `(%${Math.round(share * 100)}; ${parts})${idle} · ${tasks}`
  );
}
