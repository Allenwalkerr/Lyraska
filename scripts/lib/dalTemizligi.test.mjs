// scripts/dal-temizligi.sh (Dal temizliği iş akışının kabuk işi) geçici yerel depolarda gerçekten
// çalıştırılır: "uzak" bir çıplak depo ve onu çeken bir kopya. Ağ ve GitHub gerekmez.
import { spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

const SCRIPT = join(import.meta.dirname, "../dal-temizligi.sh");
const ARSIV = "claude/arsiv";

let dir;
let gitEnv;

const git = (cwd, ...args) => {
  const r = spawnSync("git", args, { cwd, env: gitEnv, encoding: "utf8" });
  if (r.status !== 0) throw new Error(`git ${args.join(" ")}: ${r.stderr}`);
  return r.stdout.trim();
};

const commit = (cwd, name) => {
  writeFileSync(join(cwd, name), name);
  git(cwd, "add", name);
  git(cwd, "commit", "-q", "-m", name);
};

/** Uzak depodaki dallar (ad listesi, sıralı). */
const remoteBranches = () =>
  git(join(dir, "uzak.git"), "for-each-ref", "--format=%(refname:short)", "refs/heads")
    .split("\n")
    .filter(Boolean)
    .sort();

/** Betiği kopyada çalıştırır: { status, out, summary }. */
const run = (env) => {
  const summary = join(dir, `ozet-${Math.random().toString(36).slice(2)}.md`);
  writeFileSync(summary, "");
  const r = spawnSync("bash", [SCRIPT], {
    cwd: join(dir, "kopya"),
    env: { ...gitEnv, ARSIV, DENEME: "false", GITHUB_STEP_SUMMARY: summary, ...env },
    encoding: "utf8",
  });
  return { status: r.status, out: r.stdout + r.stderr, summary: readFileSync(summary, "utf8") };
};

beforeEach(() => {
  dir = mkdtempSync(join(tmpdir(), "lyraska-dal-temizligi-"));
  const globalConfig = join(dir, "gitconfig");
  writeFileSync(globalConfig, "");
  gitEnv = {
    PATH: process.env.PATH,
    HOME: dir,
    GIT_CONFIG_GLOBAL: globalConfig,
    GIT_CONFIG_NOSYSTEM: "1",
    GIT_AUTHOR_NAME: "Deneme",
    GIT_AUTHOR_EMAIL: "deneme@example.invalid",
    GIT_COMMITTER_NAME: "Deneme",
    GIT_COMMITTER_EMAIL: "deneme@example.invalid",
  };
  const work = join(dir, "is");
  git(dir, "init", "-q", "--bare", "-b", "main", "uzak.git");
  git(dir, "init", "-q", "-b", "main", "is");
  commit(work, "ilk");
  const first = git(work, "rev-parse", "HEAD");
  // eski: main'e birleşmiş. arsivde: yalnızca arşivde. kayip: hiçbir yerde değil.
  git(work, "checkout", "-q", "-b", "eski");
  commit(work, "eski");
  git(work, "checkout", "-q", "main");
  git(work, "merge", "-q", "--no-ff", "-m", "birlestir", "eski");
  for (const name of ["arsivde", "kayip", "korumali", "gelistirme"]) {
    git(work, "checkout", "-q", "-b", name, first);
    commit(work, name);
  }
  git(work, "checkout", "-q", "-b", ARSIV, first); // arşiv eski'yi içermez
  git(work, "merge", "-q", "--no-ff", "-m", "arsiv", "arsivde", "korumali", "gelistirme");
  git(work, "remote", "add", "origin", join(dir, "uzak.git"));
  git(work, "push", "-q", "origin", "--all");
  git(dir, "clone", "-q", join(dir, "uzak.git"), "kopya");
});

afterEach(() => {
  rmSync(dir, { recursive: true, force: true });
});

const ALL = ["arsivde", ARSIV, "eski", "gelistirme", "kayip", "korumali", "main"].sort();

describe("dal temizliği betiği", () => {
  it("deneme hiçbir şey silmez, silinecekleri yazar", () => {
    const r = run({ DALLAR: "arsivde eski", DENEME: "true" });
    expect(r.status).toBe(0);
    expect(remoteBranches()).toEqual(ALL);
    expect(r.summary).toContain("deneme: hiçbir şey silinmedi");
    expect(r.summary).toMatch(/`arsivde` .* arşivde \| silinecekti/);
    expect(r.summary).toMatch(/`eski` .* main'de \| silinecekti/);
  });

  it("arşivde ya da main'de olan dallar silinir (boşluk ve satırla ayrılmış)", () => {
    const r = run({ DALLAR: "arsivde\n  eski\n\narsivde" });
    expect(r.status).toBe(0);
    expect(remoteBranches()).toEqual(ALL.filter((b) => b !== "arsivde" && b !== "eski"));
    expect(r.summary).toMatch(/### Silinen \(2\)/);
  });

  it("ucu arşivin ya da main'in atası olmayan dal silinmez, iş başarısız olur", () => {
    const r = run({ DALLAR: "kayip arsivde" });
    expect(r.status).toBe(1);
    expect(remoteBranches()).toEqual(ALL.filter((b) => b !== "arsivde"));
    expect(r.summary).toMatch(/`kayip` \| ucu \([0-9a-f]{12}\) arşivin ya da main'in atası değil/);
  });

  it("geçersiz ad reddedilir ve kabukta çalışmaz", () => {
    const evil = ["-f", "a;touch YAPILDI", "$(touch YAPILDI)", "a..b", "a b|c", "x.lock"];
    const r = run({ DALLAR: evil.join("\n") });
    expect(r.status).toBe(1);
    expect(remoteBranches()).toEqual(ALL);
    expect(existsSync(join(dir, "kopya", "YAPILDI"))).toBe(false);
    expect(r.summary).toContain("geçersiz ad");
    // Ad tabloyu bölmez: her atlanan satırında tam üç sütun ayırıcısı.
    const rows = r.summary.split("\n").filter((l) => l.startsWith("| `"));
    expect(rows.length).toBeGreaterThan(0);
    for (const row of rows) expect(row.split("|")).toHaveLength(4);
  });

  it("main, arşiv, varsayılan ve korumalı dallar silinmez", () => {
    const r = run({
      DALLAR: `main ${ARSIV} gelistirme korumali`,
      VARSAYILAN_DAL: "gelistirme",
      KORUNAN_DALLAR: "baska\nkorumali\n",
    });
    expect(r.status).toBe(1);
    expect(remoteBranches()).toEqual(ALL);
    expect(r.summary.match(/korunan dal/g)).toHaveLength(4);
  });

  it("uzakta olmayan dal atlanır ama işi kırmızı yapmaz (yeniden çalıştırma)", () => {
    const r = run({ DALLAR: "yok-boyle-dal" });
    expect(r.status).toBe(0);
    expect(r.summary).toContain("uzak depoda yok");
  });

  it("silme denetlenen uca kilitli: dal arada ilerlediyse silinmez", () => {
    // Kopya eski ucu bilirken uzak dal ilerler; betiğin kullandığı silme komutu eski uçla reddedilir.
    const work = join(dir, "is");
    const oldTip = git(join(dir, "kopya"), "rev-parse", "origin/eski");
    git(work, "checkout", "-q", "eski");
    commit(work, "yeni-is");
    git(work, "push", "-q", "origin", "eski");
    const lease = spawnSync(
      "git",
      [
        "push",
        `--force-with-lease=refs/heads/eski:${oldTip}`,
        "origin",
        "--delete",
        "refs/heads/eski",
      ],
      { cwd: join(dir, "kopya"), env: gitEnv, encoding: "utf8" },
    );
    expect(lease.status).not.toBe(0);
    expect(remoteBranches()).toContain("eski");
    // Betik yeniden getirir: yeni uç arşivde ya da main'de değil, silmez.
    const r = run({ DALLAR: "eski" });
    expect(r.status).toBe(1);
    expect(remoteBranches()).toContain("eski");
  });

  it("hatalı girdi: DENEME true/false değilse, arşiv yoksa, dal listesi boşsa durur", () => {
    expect(run({ DALLAR: "eski", DENEME: "evet" }).status).toBe(2);
    expect(run({ DALLAR: "eski", ARSIV: "olmayan-arsiv" }).status).toBe(2);
    expect(run({ DALLAR: "eski", ARSIV: "$(touch YAPILDI)" }).status).toBe(2);
    expect(run({ DALLAR: "  \n " }).status).toBe(2);
    expect(remoteBranches()).toEqual(ALL);
    expect(existsSync(join(dir, "kopya", "YAPILDI"))).toBe(false);
  });
});
