/**
 * Sahne denetiminde ağ hatasına karşı tek yeniden deneme. Yavaş Windows CI'da, sahnelerin ortasında
 * bir kaynak isteği "bağlantı reddedildi" alabiliyor (`net::ERR_CONNECTION_REFUSED`, iki kez görüldü);
 * sunucu o sırada ayakta, sonraki sahneler sorunsuz yükleniyor. Yeniden deneme YALNIZCA bu ağ
 * hataları için yapılır ve denetimin tamamı baştan koşar: gerçek bir parlama hatası ikinci koşuda da
 * çıkar, gizlenmez. Her yeniden deneme günlüğe yazılır.
 */

/*
 * Windows'ta soket arabelleği ya da geçici port tükenince de aynı türden gürültü çıkar:
 * `net::ERR_NO_BUFFER_SPACE` (WSAENOBUFS) ve `net::ERR_INSUFFICIENT_RESOURCES` (12 Kasım 2026, #280 ve #281:
 * parça 1/3'te iki ayrı PR'da, diff'leri sahneye dokunmadan). Ölçüm (Linux, parça 1/3, 25 denetim): her
 * denetim bir sayfa açıp kapatıyor (aynı anda en çok 1 sayfa, sızıntı yok), toplam ~150 TCP bağlantısı;
 * tükenme koşucunun kaynağıdır, programın değil. Gerçek parlama hatası bu listede değildir.
 */

/** Yerel sunucuya bağlanamama türünden bir sorun metni mi (tarayıcı ya da Playwright iletisi). */
export function isNetworkFailure(text) {
  return /net::ERR_(CONNECTION_(REFUSED|RESET|CLOSED|ABORTED)|EMPTY_RESPONSE|NO_BUFFER_SPACE|INSUFFICIENT_RESOURCES)|ECONNREFUSED|ECONNRESET|ENOBUFS/.test(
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
