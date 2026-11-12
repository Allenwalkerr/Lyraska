/**
 * Sahne denetiminde sinema görünümünün ölçümü bozmasını önler (scripts/check-scenes.mjs).
 *
 * Neden: arayüz `useIdle(IDLE_MS)` ile 4 sn (gerçek saatle) hareketsizlikte sinema görünümüne geçer
 * ve denetimleri gizler. "denetimler görünürken" ölçen denetimler fareyi kıpırdatır, sonra 1,2 sn CSS
 * geçişini bekler ve ölçer. Yavaş Windows koşucusunda (yazılımla çizim) sayfanın ana iş parçacığı
 * saniyelerce tıkanabiliyor (tek ölçüm 30 sn'ye çıktı, #218): fare hareketinden ölçüme kadar geçen
 * gerçek süre 1,2 sn + gecikme olur ve 4 sn'yi aşınca sinema görünümü ölçümden önce açılır
 * ("denetimler görünürken sinema görünümüne geçti (ölçülemedi)", 12 Kasım 2026).
 *
 * Çözüm yalnızca denetimde: ölçüm boyunca kullanıcı fareyi kıpırdatıyormuş gibi sayfada her
 * `KEEP_AWAKE_INTERVAL_MS`'de bir `pointermove` gönderilir. Ana iş parçacığı tıkansa bile bekleyen
 * zamanlayıcılar son kullanma sırasıyla koşar: aralık (en geç +0,5 sn) boşta zamanlayıcısından (+4 sn)
 * önce gelir ve onu sıfırlar. Ürün kodu değişmez; ölçülen şey aynıdır.
 */

/** Sayfaya gönderilen `pointermove`'lar arası süre (ms); `IDLE_MS`'in çok altında olmalı. */
export const KEEP_AWAKE_INTERVAL_MS = 500;

/*
 * Sayfada çalışan iki işlev `page.evaluate` ile gönderilir: kendi içinde tamdırlar, dışarıdan değer almazlar.
 * Tarayıcıda `globalThis` pencerenin kendisidir; Node türleriyle denetlenen betikte `window` olmadığından
 * onun üzerinden gidilir (tsconfig.scripts.json gevşetilmez).
 */

/**
 * Sayfa nesnesinin burada kullanılan kısmı.
 * @typedef {{
 *   __keepAwake?: ReturnType<typeof setInterval>,
 *   setInterval: typeof setInterval,
 *   clearInterval: typeof clearInterval,
 *   dispatchEvent: (event: Event) => boolean,
 *   PointerEvent: new (type: string) => Event,
 * }} KeepAwakeWindow
 */

/** Sayfada çalışır (`page.evaluate`). */
export function startKeepAwakeInPage(intervalMs) {
  const win = /** @type {KeepAwakeWindow} */ (/** @type {unknown} */ (globalThis));
  win.clearInterval(win.__keepAwake);
  win.__keepAwake = win.setInterval(
    () => win.dispatchEvent(new win.PointerEvent("pointermove")),
    intervalMs,
  );
}

/** Sayfada çalışır (`page.evaluate`). */
export function stopKeepAwakeInPage() {
  const win = /** @type {KeepAwakeWindow} */ (/** @type {unknown} */ (globalThis));
  win.clearInterval(win.__keepAwake);
  win.__keepAwake = undefined;
}

/** Ölçüm boyunca sinema görünümünü kapalı tutar; ölçüm bitince `stopKeepAwake` çağrılır. */
export async function startKeepAwake(page) {
  await page.evaluate(startKeepAwakeInPage, KEEP_AWAKE_INTERVAL_MS);
}

export async function stopKeepAwake(page) {
  await page.evaluate(stopKeepAwakeInPage);
}
