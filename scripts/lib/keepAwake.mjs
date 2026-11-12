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

/** Sayfada çalışır (`page.evaluate`); kendi içinde tamdır, dışarıdan değer almaz. */
export function startKeepAwakeInPage(intervalMs) {
  window.clearInterval(window.__keepAwake);
  window.__keepAwake = window.setInterval(
    () => window.dispatchEvent(new PointerEvent("pointermove")),
    intervalMs,
  );
}

/** Sayfada çalışır (`page.evaluate`). */
export function stopKeepAwakeInPage() {
  window.clearInterval(window.__keepAwake);
  window.__keepAwake = undefined;
}

/** Ölçüm boyunca sinema görünümünü kapalı tutar; ölçüm bitince `stopKeepAwake` çağrılır. */
export async function startKeepAwake(page) {
  await page.evaluate(startKeepAwakeInPage, KEEP_AWAKE_INTERVAL_MS);
}

export async function stopKeepAwake(page) {
  await page.evaluate(stopKeepAwakeInPage);
}
