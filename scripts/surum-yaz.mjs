// Test sürümü derlemesinde sürüm numarasını yazar: tabanın (package.json) yama numarası yerine
// `git rev-list --count HEAD` konur; package.json, package-lock.json, src-tauri/Cargo.toml ve
// Cargo.lock'taki kendi paket satırı aynı değeri alır. Yalnızca derleme anında çalışır, sonuç
// commit edilmez. Kullanım: node scripts/surum-yaz.mjs [--dry]   (yeni sürüm stdout'a yazılır)
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import {
  parseVersion,
  stampCargoLock,
  stampCargoToml,
  stampPackageJson,
  stampVersion,
} from "./lib/version.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const file = (name) => join(root, name);
const git = (...args) => execFileSync("git", args, { cwd: root, encoding: "utf8" }).trim();
const dry = process.argv.includes("--dry");

const pkgText = readFileSync(file("package.json"), "utf8");
parseVersion(JSON.parse(pkgText).version);
if (git("rev-parse", "--is-shallow-repository") === "true") {
  throw new Error("Sığ klon: commit sayısı yanlış olur (checkout'ta fetch-depth: 0 gerekir)");
}
const version = stampVersion(JSON.parse(pkgText).version, git("rev-list", "--count", "HEAD"));

if (!dry) {
  writeFileSync(file("package.json"), stampPackageJson(pkgText, version));
  const cargo = readFileSync(file("src-tauri/Cargo.toml"), "utf8");
  writeFileSync(file("src-tauri/Cargo.toml"), stampCargoToml(cargo, version));
  const lock = readFileSync(file("src-tauri/Cargo.lock"), "utf8");
  writeFileSync(file("src-tauri/Cargo.lock"), stampCargoLock(lock, "lyraska", version));
  // package-lock.json'daki iki kök alan (npm ci uyarmasın).
  const pl = JSON.parse(readFileSync(file("package-lock.json"), "utf8"));
  pl.version = version;
  if (pl.packages?.[""]) pl.packages[""].version = version;
  writeFileSync(file("package-lock.json"), JSON.stringify(pl, null, 2) + "\n");
}
console.log(version);
