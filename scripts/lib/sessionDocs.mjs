// Her oturumda okunan belgelerin (CLAUDE.md, ikinci beyin, açık konular) boyut ve başlık denetimi.
// Üst sınır belgenin şişmesini, ALT sınır ve beklenen başlıklar içerik kaybını yakalar: bir birleştirmede
// çakışma yanlış çözülünce docs/BILGI-BIRIKIMI.md 0 bayt olarak main'e girmişti ve yalnız üst sınır
// olduğu için CI düşmemişti.
//
// Eşik gerekçesi (12 Kasım 2026 boyutları: BILGI ~611 satır, ACIK 57, CLAUDE.md 444): alt sınır bugünkü
// boyutun kabaca yarısı ile üçte biri arasındadır. Normal kısaltma (üst sınır aşılınca eski maddeler
// taşınır) bu değerlerin çok üstünde kalır; yarıdan fazlasının bir anda kaybolması ise ancak yanlış
// çözülmüş çakışma, kesilmiş dosya ya da yanlışlıkla silme demektir. Başlıklar boyuttan sağlamdır:
// dosyanın yarısı silinse bile ayakta kalan kısa dosya bu başlıklardan birini eksik bırakır.

/** @type {Record<string, {max?: number, min: number, headings: string[]}>} */
export const SESSION_DOCS = {
  "CLAUDE.md": {
    min: 200,
    headings: [
      "Proje sahibiyle çalışma",
      "Ürün",
      "Mimari",
      "Komutlar",
      "Kod standartları",
      "Test kuralları",
      "Lisans kuralları",
      "Git ve yayın akışı",
      "Oturum sonu: devir notu",
    ],
  },
  // İkinci beynin sınırı 2048 satır (proje sahibinin kararı, 31 Ekim 2026; önce 640).
  "docs/BILGI-BIRIKIMI.md": {
    max: 2048,
    min: 300,
    headings: ["Proje sahibiyle çalışma", "Ortam tuzakları", "Teknik dersler", "Lisans dersleri"],
  },
  "docs/ACIK-KONULAR.md": {
    max: 60,
    min: 20,
    headings: ["İş sırası", "Proje sahibinden beklenenler", "Ele alınmayı bekleyen geri bildirim"],
  },
};

const hint = (doc) => `çakışma çözümünde içerik silinmiş olabilir; git log -p -- ${doc} ile bak`;

/** `## ` başlıklarının metni; "1. " gibi numaralar atılır. */
export function headingsOf(text) {
  return text
    .split("\n")
    .filter((l) => l.startsWith("## "))
    .map((l) =>
      l
        .slice(3)
        .replace(/^\d+\.\s*/, "")
        .trim(),
    );
}

/** Bir belgenin sorunları (boş liste = temiz). `text` null ise dosya yoktur. */
export function checkSessionDoc(doc, text, rule) {
  if (text === null) return [`${doc}: dosya yok; ${hint(doc)}`];
  if (text.trim() === "") return [`${doc}: dosya boş; ${hint(doc)}`];
  const problems = [];
  const lines = text.split("\n").length;
  if (rule.max !== undefined && lines > rule.max) {
    problems.push(
      `${doc}: ${lines} satır (sınır ${rule.max}); eski maddeleri kısaltın ya da devir notlarına taşıyın`,
    );
  }
  if (lines < rule.min) {
    problems.push(`${doc}: ${lines} satır (en az ${rule.min} olmalı); ${hint(doc)}`);
  }
  const have = headingsOf(text);
  for (const h of rule.headings) {
    if (!have.some((x) => x.startsWith(h))) {
      problems.push(`${doc}: "## ${h}" başlığı yok; ${hint(doc)}`);
    }
  }
  return problems;
}
