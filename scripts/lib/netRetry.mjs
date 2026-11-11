/**
 * Sahne denetiminde ağ hatasına karşı tek yeniden deneme. Yavaş Windows CI'da, sahnelerin ortasında
 * bir kaynak isteği "bağlantı reddedildi" alabiliyor (`net::ERR_CONNECTION_REFUSED`, iki kez görüldü);
 * sunucu o sırada ayakta, sonraki sahneler sorunsuz yükleniyor. Yeniden deneme YALNIZCA bu ağ
 * hataları için yapılır ve denetimin tamamı baştan koşar: gerçek bir parlama hatası ikinci koşuda da
 * çıkar, gizlenmez. Her yeniden deneme günlüğe yazılır.
 */

/** Yerel sunucuya bağlanamama türünden bir sorun metni mi (tarayıcı ya da Playwright iletisi). */
export function isNetworkFailure(text) {
  return /net::ERR_(CONNECTION_(REFUSED|RESET|CLOSED|ABORTED)|EMPTY_RESPONSE)|ECONNREFUSED|ECONNRESET/.test(
    String(text),
  );
}

/**
 * `run()` sorun listesi döndürür (ya da hata fırlatır). Listede ağ hatası varsa (ya da hata ağ
 * hatasıysa) bir kez daha koşar ve ikinci sonucu verir; ikinci koşuda da ağ hatası çıkarsa o sorun
 * olarak kalır. Ağ hatası olmayan sorunlar hiçbir zaman yeniden denemeye yol açmaz.
 */
export async function runWithNetworkRetry(run, { log = console.warn, retries = 1 } = {}) {
  let attempt = 0;
  for (;;) {
    let problems;
    let thrown = null;
    try {
      problems = await run();
    } catch (e) {
      thrown = e;
    }
    const network = thrown
      ? isNetworkFailure(thrown?.message ?? thrown)
      : problems.some(isNetworkFailure);
    if (!network || attempt >= retries) {
      if (thrown) throw thrown;
      return problems;
    }
    attempt += 1;
    const why = thrown ? String(thrown?.message ?? thrown) : problems.find(isNetworkFailure);
    log(`Ağ hatası, denetim yeniden koşuluyor (${attempt}/${retries}): ${why}`);
  }
}
