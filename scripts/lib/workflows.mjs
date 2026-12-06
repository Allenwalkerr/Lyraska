// CI iş akışlarının gevşetilmesini yakalar (scripts/check-rules.mjs kullanır; testleri workflows.test.mjs).
//
// Kapılar ancak iş akışı onları gerçekten çalıştırdığı sürece kapıdır. Bir iş akışına `continue-on-error`,
// `|| true`, `if: false` eklemek, Clippy'den `-D warnings`'i kaldırmak, testleri süzmek ya da bir işi
// silmek hiçbir kapıyı kırmızı yapmaz; yalnızca kapıyı sessizce açar (denetim KAP-01). Bu kural:
//
// - Hiçbir iş akışında hatayı yutan kalıp yok: `continue-on-error`, `|| true`, `|| exit 0`, `set +e`, `if: false`.
// - Clippy her zaman `-D warnings` ile, `-A`/`--cap-lints` olmadan; RUSTFLAGS uyarıları susturmaz.
// - `cargo test` / vitest süzülmez (`--skip`, `--exclude`, ad süzgeci, `--passWithNoTests`); tek istisna ci.yml'deki
//   `--ignored --exact` ile bilerek çalıştırılan tek gerçek model testi.
// - `npm audit` eşiği `critical` yapılamaz; `--max-warnings` yalnızca 0.
// - Üçüncü taraf eylemler 40 haneli commit SHA'sıyla sabit.
// - "Test sürümü": `workflow_run` ile gelen yayın yalnızca bu deponun main push'unun yeşil CI'sinden; elle
//   başlatma yalnızca main'den (fork PR'ı ya da başka dal sabit linke yayımlanamaz).
// - Elle verilen girdiler (`inputs.*`) kabuğa gömülmez: yalnızca `AD: ${{ inputs.x }}` biçiminde env'e.
// - "Dal temizliği" (dal silen tek iş akışı): yalnızca elle başlatma, yalnızca main'den, üst düzeyde izin
//   yok, işi scripts/dal-temizligi.sh yapar (o betiğin güvenlik testleri dalTemizligi.test.mjs).
// - ci.yml: zorunlu işler ve zorunlu komutlar yerinde; iş düzeyinde `if` yalnızca bilinen dört yerde (sahne
//   parçalarınınki "degisiklik" işinin kararı: scripts/lib/sceneInputs.mjs).

/** ci.yml'de bulunması zorunlu işler (silinen bir iş kapıyı da siler). */
export const REQUIRED_CI_JOBS = [
  "arayuz",
  "ritim-modeli",
  "cekirdek",
  "hlsl",
  "guvenlik",
  "degisiklik",
  "sahneler-parca",
  "windows-testler",
  "windows-kurulum",
  "sahneler",
  "windows",
];

/** ci.yml'de iş düzeyinde `if` taşıyabilen işler ve tam koşulları. */
export const CI_JOB_CONDITIONS = {
  "windows-kurulum": "github.event_name != 'push'",
  "sahneler-parca": "needs.degisiklik.outputs.sahne == 'true'",
  sahneler: "always()",
  windows: "always()",
};

const has = (needle) => (line) => line.includes(needle);

/** ci.yml'de (yorum dışı) bulunması zorunlu komutlar: { ad, uygun mu, en az kaç satır }. */
export const REQUIRED_CI_COMMANDS = [
  { name: "npm run format:check", match: has("npm run format:check"), min: 1 },
  { name: "npm run lint", match: has("npm run lint"), min: 1 },
  { name: "npm run typecheck", match: has("npm run typecheck"), min: 1 },
  { name: "npm test", match: (l) => /\bnpm test\s*$/.test(l), min: 1 },
  { name: "npm run check:licenses", match: has("npm run check:licenses"), min: 1 },
  {
    name: "npm run check:audio -- --history",
    match: has("npm run check:audio -- --history"),
    min: 1,
  },
  { name: "npm run check:docs", match: has("npm run check:docs"), min: 1 },
  { name: "npm run check:rules", match: has("npm run check:rules"), min: 1 },
  { name: "npm run check:commands", match: has("npm run check:commands"), min: 1 },
  { name: "npm run check:notices", match: has("npm run check:notices"), min: 1 },
  { name: "npm run check:scenes", match: has("npm run check:scenes"), min: 1 },
  {
    name: "node scripts/sahne-gerekli.mjs",
    match: has("node scripts/sahne-gerekli.mjs"),
    min: 1,
  },
  { name: "cargo fmt --check", match: has("cargo fmt --check"), min: 1 },
  {
    name: "cargo clippy --all-targets --locked -- -D warnings (Linux ve Windows)",
    match: has("cargo clippy --all-targets --locked -- -D warnings"),
    min: 2,
  },
  {
    name: "cargo test --locked (Linux ve Windows)",
    match: (l) => /cargo test --locked\s*$/.test(l),
    min: 2,
  },
  {
    name: "cargo-deny: check licenses bans sources",
    match: has("check licenses bans sources"),
    min: 1,
  },
  { name: "cargo-deny: check advisories", match: has("command: check advisories"), min: 1 },
  { name: "npm audit", match: has("npm audit --audit-level=high"), min: 1 },
];

const CARGO_VALUED_FLAGS = new Set([
  "-p",
  "--package",
  "--manifest-path",
  "--features",
  "--target",
  "--test",
  "--example",
  "--bin",
  "-j",
  "--jobs",
  "--profile",
  "--color",
]);

/** Yorumları atar ve `\` ile devam eden satırları birleştirir: { n: ilk satırın numarası, text }. */
function logicalLines(text) {
  const out = [];
  let pending = null;
  text.split("\n").forEach((raw, i) => {
    if (/^\s*#/.test(raw)) return;
    const line = raw.replace(/\s+#\s.*$/, "").replace(/\s+$/, "");
    if (pending) pending.text += ` ${line.trim()}`;
    else pending = { n: i + 1, text: line };
    if (pending.text.endsWith("\\")) {
      pending.text = pending.text.slice(0, -1).trimEnd();
      return;
    }
    out.push(pending);
    pending = null;
  });
  if (pending) out.push(pending);
  return out;
}

/** `if:` girdileri (tek satırlık ya da `>-`/`|` bloğu): { n, indent, value, job }. */
function conditions(lines) {
  const found = [];
  let job = null;
  for (let i = 0; i < lines.length; i += 1) {
    const { n, text } = lines[i];
    const jobMatch = /^ {2}([\w-]+):\s*$/.exec(text);
    if (jobMatch) job = jobMatch[1];
    const m = /^\s*(?:- )?if:\s*(.*)$/.exec(text);
    if (!m) continue;
    const indent = text.indexOf("if:");
    let value = m[1].trim();
    if (/^[>|][+-]?$/.test(value)) {
      const parts = [];
      for (let j = i + 1; j < lines.length; j += 1) {
        const next = lines[j].text;
        if (next.trim() !== "" && /^\s*/.exec(next)[0].length <= indent) break;
        parts.push(next.trim());
      }
      value = parts.join(" ");
    }
    found.push({ n, indent, value: value.replace(/^\$\{\{\s*|\s*\}\}$/g, "").trim(), job });
  }
  return found;
}

/** Komutun satırdaki yeri; tırnak içindeki (yankı metni) ve yol/ad parçası olan eşleşmeler sayılmaz. */
function commandAt(line, name) {
  for (const m of line.matchAll(new RegExp(`(?<![\\w./-])${name}\\b`, "g"))) {
    const before = line.slice(0, m.index);
    const inQuotes =
      (before.match(/"/g)?.length ?? 0) % 2 === 1 || (before.match(/'/g)?.length ?? 0) % 2 === 1;
    if (!inQuotes) return m.index;
  }
  return -1;
}

function cargoTestFilter(line) {
  const args = line
    .slice(commandAt(line, "cargo test") + "cargo test".length)
    .trim()
    .split(/\s+/);
  const positional = [];
  for (let k = 0; k < args.length; k += 1) {
    if (args[k] === "" || args[k] === "--") continue;
    if (CARGO_VALUED_FLAGS.has(args[k])) k += 1;
    else if (!args[k].startsWith("-")) positional.push(args[k]);
  }
  return positional;
}

/** `files`: [{ path: ".github/workflows/ci.yml", text }]. Döner: sorun listesi (boşsa temiz). */
export function workflowProblems(files) {
  const problems = [];
  for (const { path, text } of files) {
    const lines = logicalLines(text);
    const add = (n, message) => problems.push(`${path}:${n}: ${message}`);
    for (const { n, text: line } of lines) {
      if (/\bcontinue-on-error:\s*(?!false\b)\S/.test(line)) {
        add(n, "continue-on-error hatayı yutar (kapı kırmızı olmaz)");
      }
      if (/\|\|\s*(true|:|exit\s+0)\b/.test(line)) add(n, "'|| true' ve benzeri hatayı yutar");
      if (/\bset\s+\+e\b/.test(line)) add(n, "'set +e' hatayı yutar");
      if (/--max-warnings(?:=|\s+)(?!0\b)\S/.test(line)) {
        add(n, "--max-warnings yalnızca 0 olabilir");
      }
      if (/npm audit\b.*--audit-level(?:=|\s+)critical\b/.test(line)) {
        add(n, "npm audit eşiği 'critical' yapılamaz (en az 'high')");
      }
      if (/RUSTFLAGS|RUSTDOCFLAGS/.test(line) && /(?:^|\s|')-A\b|--allow\b|cap-lints/.test(line)) {
        add(n, "RUSTFLAGS uyarıları susturamaz");
      }
      if (commandAt(line, "cargo clippy") >= 0) {
        if (!/-D warnings\b/.test(line)) add(n, "cargo clippy '-D warnings' olmadan");
        if (/(?:^|\s)-A\b|--allow\b|cap-lints|(?:^|\s)-W\b|--warn\b/.test(line)) {
          add(n, "cargo clippy uyarıyı susturuyor ya da hata olmaktan çıkarıyor");
        }
      }
      if (commandAt(line, "cargo test") >= 0) {
        if (/--skip\b|--exclude\b/.test(line)) add(n, "cargo test --skip/--exclude test atlar");
        // Süzgeç (konumsal ad) yalnızca bilerek çalıştırılan tek model testinde: --ignored --exact.
        const positional = cargoTestFilter(line);
        if (positional.length > 0 && !(/--ignored\b/.test(line) && /--exact\b/.test(line))) {
          add(
            n,
            `cargo test süzgeci (${positional.join(" ")}) yalnızca '--ignored --exact' ile olabilir`,
          );
        }
      }
      if (
        /vitest|npm (?:run )?test\b/.test(line) &&
        /--passWithNoTests|--allowOnly|--testNamePattern|(?:^|\s)-t\s+\S|\bnpm (?:run )?test\s+--\s/.test(
          line,
        )
      ) {
        add(n, "vitest süzülüyor ya da boş test geçiriliyor");
      }
      const uses = /^\s*(?:-\s*)?uses:\s*(\S+)/.exec(line);
      if (
        uses &&
        !uses[1].startsWith("./") &&
        !uses[1].startsWith("docker://") &&
        !/@[0-9a-f]{40}$/.test(uses[1])
      ) {
        add(n, `${uses[1]}: eylem commit SHA'sıyla sabitlenmeli`);
      }
    }
    const ifs = conditions(lines);
    for (const c of ifs) {
      if (/^(false|0|'')$/.test(c.value)) add(c.n, "'if: false' işi/adımı sessizce kapatır");
    }
    for (const { n, text: line } of lines) {
      if (
        /\b(?:github\.event\.)?inputs\./.test(line) &&
        /\$\{\{/.test(line) &&
        !/^\s+[A-Z][A-Z0-9_]*:\s*\$\{\{\s*inputs\.[\w-]+\s*\}\}\s*$/.test(line)
      ) {
        add(
          n,
          "girdi (inputs.*) yalnızca env'e 'AD: ${{ inputs.x }}' olarak geçer (kabuğa gömülmez)",
        );
      }
    }

    if (path.endsWith("/dal-temizligi.yml")) {
      const triggers = [];
      let inOn = false;
      for (const { text: line } of lines) {
        if (/^on:\s*$/.test(line)) inOn = true;
        else if (/^\S/.test(line)) inOn = false;
        const m = inOn ? /^ {2}([\w-]+):/.exec(line) : null;
        if (m) triggers.push(m[1]);
      }
      if (triggers.join(",") !== "workflow_dispatch") {
        add(
          1,
          `dal temizliği yalnızca elle başlatılır (on: workflow_dispatch; bulunan: ${triggers})`,
        );
      }
      if (!lines.some((l) => /^permissions:\s*\{\}\s*$/.test(l.text))) {
        add(1, "dal temizliği üst düzeyde 'permissions: {}' taşımalı (yazma izni yalnızca işte)");
      }
      const jobs = [];
      let inJobs = false;
      for (const { n, text: line } of lines) {
        if (/^jobs:\s*$/.test(line)) inJobs = true;
        else if (/^\S/.test(line)) inJobs = false;
        const m = inJobs ? /^ {2}([\w-]+):\s*$/.exec(line) : null;
        if (m) jobs.push({ n, job: m[1] });
      }
      for (const { n, job } of jobs) {
        const gate = ifs.find((c) => c.indent === 4 && c.job === job);
        if (!gate || !gate.value.includes("github.ref == 'refs/heads/main'")) {
          add(
            n,
            `dal temizliği '${job}' işi yalnızca main'den (if: github.ref == 'refs/heads/main')`,
          );
        }
      }
      if (!lines.some((l) => /^\s+bash scripts\/dal-temizligi\.sh\s*$/.test(l.text))) {
        add(
          1,
          "dal temizliği işi scripts/dal-temizligi.sh'e bırakmalı (denetimleri ve testi orada)",
        );
      }
    }

    if (path.endsWith("/test-surumu.yml")) {
      for (const c of ifs) {
        if (c.indent !== 4) continue; // iş düzeyi
        if (c.value.includes("workflow_run")) {
          for (const need of [
            "workflow_run.conclusion == 'success'",
            "workflow_run.event == 'push'",
            "workflow_run.head_branch == 'main'",
            "workflow_run.head_repository.full_name == github.repository",
          ]) {
            if (!c.value.includes(need)) {
              add(
                c.n,
                `yayın kapısı '${need}' koşulunu taşımalı (fork/PR CI'si sabit linke yayımlanamaz)`,
              );
            }
          }
        }
        if (
          c.value.includes("workflow_dispatch") &&
          !c.value.includes("github.ref == 'refs/heads/main'")
        ) {
          add(c.n, "elle başlatma yalnızca main'den olabilir (github.ref == 'refs/heads/main')");
        }
      }
    }

    if (path.endsWith("/ci.yml")) {
      const jobs = new Set();
      let inJobs = false;
      for (const { text: line } of lines) {
        if (/^jobs:\s*$/.test(line)) inJobs = true;
        else if (/^\S/.test(line)) inJobs = false;
        const m = inJobs ? /^ {2}([\w-]+):\s*$/.exec(line) : null;
        if (m) jobs.add(m[1]);
      }
      for (const job of REQUIRED_CI_JOBS) {
        if (!jobs.has(job)) add(1, `zorunlu iş '${job}' yok (silinen iş kapıyı da siler)`);
      }
      const allowed = Object.entries(CI_JOB_CONDITIONS)
        .map(([j, v]) => `${j}: ${v}`)
        .join("; ");
      for (const c of ifs) {
        if (c.indent === 4 && CI_JOB_CONDITIONS[c.job] !== c.value) {
          add(c.n, `'${c.job}' işine iş düzeyinde 'if: ${c.value}' konamaz (izinli: ${allowed})`);
        }
      }
      for (const req of REQUIRED_CI_COMMANDS) {
        const count = lines.filter((l) => req.match(l.text)).length;
        if (count < req.min) {
          add(1, `zorunlu komut yok ya da eksik: ${req.name} (en az ${req.min}, bulunan ${count})`);
        }
      }
    }
  }
  return problems;
}
