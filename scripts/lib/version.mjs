/**
 * Test sürümünün sürüm numarası. Depodaki sürüm bir "taban"dır (major.minor.0); iş akışı derleme
 * anında yama numarasını main'deki commit sayısıyla yazar (scripts/surum-yaz.mjs). Sayı yalnızca
 * artar: aynı commit hep aynı sürümü alır, main'e eklenen her commit bir fazlasını. Depoya geri
 * yazılmaz, paralel PR'lar sürüm satırında çakışmaz.
 */

/** Windows sürüm alanları 16 bit (≤ 65535); NSIS/MSI bu sınırı ister. */
export const MAX_PART = 65535;

/** "0.1.0" → { major, minor, patch }; sayısal X.Y.Z dışındaki her şey hata verir. */
export function parseVersion(text) {
  const match = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/.exec(String(text).trim());
  if (!match) throw new Error(`Sürüm "${text}" sayısal X.Y.Z olmalı`);
  const [major, minor, patch] = match.slice(1).map(Number);
  for (const part of [major, minor, patch]) {
    if (part > MAX_PART) throw new Error(`Sürüm "${text}": alanlar ${MAX_PART}'i aşamaz`);
  }
  return { major, minor, patch };
}

/** Tabanın yama numarasını commit sayısıyla değiştirir: ("0.1.0", 944) → "0.1.944". */
export function stampVersion(base, commitCount) {
  const { major, minor } = parseVersion(base);
  const count = Number(commitCount);
  if (!Number.isInteger(count) || count < 1 || count > MAX_PART) {
    throw new Error(`Commit sayısı "${commitCount}" 1–${MAX_PART} arasında tam sayı olmalı`);
  }
  return `${major}.${minor}.${count}`;
}

/** package.json metninde yalnızca üst düzey "version" alanını değiştirir. */
export function stampPackageJson(text, version) {
  const out = text.replace(/^(\s*"version":\s*)"[^"]*"/m, `$1"${version}"`);
  if (out === text && !text.includes(`"version": "${version}"`)) {
    throw new Error('package.json\'da "version" alanı bulunamadı');
  }
  return out;
}

/** Cargo.toml'da [package] bölümündeki ilk `version = "..."` satırını değiştirir. */
export function stampCargoToml(text, version) {
  const start = text.indexOf("[package]");
  if (start < 0) throw new Error("Cargo.toml'da [package] bölümü yok");
  const rest = text.slice(start);
  const next = rest.indexOf("\n[", 1);
  const section = next < 0 ? rest : rest.slice(0, next);
  if (!/^version\s*=/m.test(section)) throw new Error("Cargo.toml [package]'da version yok");
  const changed = section.replace(/^version\s*=\s*"[^"]*"/m, `version = "${version}"`);
  return text.slice(0, start) + changed + rest.slice(section.length);
}

/** Cargo.lock'ta yalnızca kendi paketimizin (`name`) sürüm satırını değiştirir (`--locked` için). */
export function stampCargoLock(text, name, version) {
  const header = `[[package]]\nname = "${name}"\nversion = "`;
  const at = text.indexOf(header);
  if (at < 0) throw new Error(`Cargo.lock'ta "${name}" paketi yok`);
  const from = at + header.length;
  const end = text.indexOf('"', from);
  return text.slice(0, from) + version + text.slice(end);
}
