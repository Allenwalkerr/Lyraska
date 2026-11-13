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
