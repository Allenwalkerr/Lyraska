// Ağ kodu kuralının saf mantığı (scripts/check-rules.mjs kullanır; testleri network.test.mjs).
//
// Proje sahibinin kararı (7 Kasım 2026; 30 Ekim'deki "programa ağ kodu girmez" kararının yerine): program
// internete yalnızca kullanıcı Sözler panelinde "Sözü internette ara"ya basınca ve yalnızca LRCLIB'e bağlanır.
// Kural üç parçadır:
// - Çekirdeğin hiçbir Rust dosyasında (src, examples, tests, build.rs) ağ kodu yok; tek istisna söz arama
//   modülü.
// - O modül ağ istemcisini (ureq, rustls) dışarı açmaz: `pub use`, `pub type` ya da açık bir öğenin imzası
//   (fonksiyon, alan, sabit …) bu türleri taşıyamaz; başka kod istemciyi modülün içinden alamaz.
// - Modülü yalnızca kullanıcının düğmesinin komutu (commands.rs) çağırır; lib.rs komutu kaydeder,
//   library/mod.rs yalnızca `pub mod lyrics_online;` satırını taşır. Arka plan işi aramayı kendiliğinden
//   başlatamaz.
// Yorum satırları sayılmaz (belgede adı geçebilir).

export const NETWORK_MODULE = "src-tauri/src/library/lyrics_online.rs";
/** Söz arama modülünü kullanabilen dosyalar. */
export const SEARCH_CALLERS = new Set([
  NETWORK_MODULE,
  "src-tauri/src/commands.rs",
  "src-tauri/src/lib.rs",
]);
const NETWORK =
  /\b(std::net|TcpStream|TcpListener|UdpSocket|reqwest|ureq|hyper|rustls|attohttpc|isahc|tungstenite)\b/g;
const CLIENT = /\b(ureq|rustls)\b/;
/** Açık öğe: imzası `{` ya da `;`'e kadar (çok satırlı imzalar dahil). */
const PUBLIC_ITEM =
  /\bpub(?:\([^)]*\))?\s+(?:use|type|fn|const|static|struct|enum|trait|mod)\b[^{;]*/g;
/** Açık alan: `pub ad: tür`. */
const PUBLIC_FIELD = /\bpub(?:\([^)]*\))?\s+\w+\s*:[^,}\n]*/g;

/** Yorumları boşaltır; satırlar yerinde kalır (satır numaraları tutsun). */
function code(text) {
  return text
    .split("\n")
    .map((line) => (/^\s*\/\//.test(line) ? "" : line.replace(/(^|[^:])\/\/.*$/, "$1")))
    .join("\n");
}

const lineOf = (text, index) => text.slice(0, index).split("\n").length;

/** `files`: `{ path, text }` (yol depo köküne göre, "/" ile). Bulunan sorunlar. */
export function networkProblems(files) {
  const problems = [];
  for (const { path, text } of files) {
    if (!path.endsWith(".rs")) continue;
    const body = code(text);
    if (path === NETWORK_MODULE) {
      for (const pattern of [PUBLIC_ITEM, PUBLIC_FIELD]) {
        for (const m of body.matchAll(pattern)) {
          if (CLIENT.test(m[0])) {
            problems.push(
              `${path}:${lineOf(body, m.index)}: "${m[0].trim().split("\n")[0]}" ağ istemcisini modülün dışarı açıyor`,
            );
          }
        }
      }
      continue;
    }
    const lines = body.split("\n");
    lines.forEach((line, i) => {
      const found = [...new Set([...line.matchAll(NETWORK)].map((m) => m[1]))];
      if (found.length === 0) return;
      problems.push(
        `${path}:${i + 1}: ağ kodu (${found.join(", ")}); yalnızca library/lyrics_online.rs ağa çıkabilir`,
      );
    });
    if (SEARCH_CALLERS.has(path)) continue;
    lines.forEach((line, i) => {
      if (!/\blyrics_online\b/.test(line)) return;
      if (path === "src-tauri/src/library/mod.rs" && /^\s*pub mod lyrics_online;\s*$/.test(line))
        return;
      problems.push(
        `${path}:${i + 1}: söz arama modülü (lyrics_online) yalnızca commands.rs'ten, kullanıcının düğmesiyle çağrılır`,
      );
    });
  }
  return problems;
}
