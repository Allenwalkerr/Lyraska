// CI'ın "degisiklik" işi: sahne denetimi bu koşuda gerekli mi? Karar scripts/lib/sceneInputs.mjs'te.
// PR'da çalışma kopyası GitHub'ın birleştirme commit'idir (refs/pull/N/merge, fetch-depth: 2): ilk ebeveyni
// hedef dalın ucu, yani `git diff HEAD^1 HEAD` tam olarak PR'ın getirdiği değişikliktir. Bu okunamazsa
// (birleştirme commit'i değil, git hatası) liste bilinmiyor sayılır ve denetim çalışır.
// Kullanım (CI): OLAY=<github.event_name> node scripts/sahne-gerekli.mjs  → GITHUB_OUTPUT'a "sahne=true|false"
import { execFileSync } from "node:child_process";
import { appendFileSync } from "node:fs";
import { scenesNeeded } from "./lib/sceneInputs.mjs";

const event = process.env.OLAY;

function changedFiles() {
  try {
    const git = (...args) => execFileSync("git", args, { encoding: "utf8" }).trim();
    const parents = git("rev-list", "--parents", "-n", "1", "HEAD").split(/\s+/).slice(1);
    if (parents.length !== 2) {
      console.log(`HEAD birleştirme commit'i değil (${parents.length} ebeveyn)`);
      return null;
    }
    return git("diff", "--name-only", "HEAD^1", "HEAD")
      .split("\n")
      .filter((f) => f !== "");
  } catch (e) {
    console.log(`Değişen dosyalar okunamadı: ${String(e).split("\n")[0]}`);
    return null;
  }
}

const files = event === "pull_request" ? changedFiles() : null;
const { needed, reason } = scenesNeeded({ event, files });
console.log(`Sahne denetimi ${needed ? "çalışacak" : "atlanacak"}: ${reason}`);
if (process.env.GITHUB_OUTPUT) appendFileSync(process.env.GITHUB_OUTPUT, `sahne=${needed}\n`);
