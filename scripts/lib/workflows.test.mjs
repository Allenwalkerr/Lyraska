import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import {
  CI_JOB_CONDITIONS,
  REQUIRED_CI_COMMANDS,
  REQUIRED_CI_JOBS,
  workflowProblems,
} from "./workflows.mjs";

const SHA = "3d3c42e5aac5ba805825da76410c181273ba90b1";
const ROOT = join(import.meta.dirname, "../..");
const wf = (body, path = ".github/workflows/x.yml") => [{ path, text: body }];
const step = (run) =>
  `jobs:\n  a:\n    steps:\n      - uses: actions/checkout@${SHA}\n      - run: ${run}\n`;
const bad = (body, pattern, path) => {
  expect(workflowProblems(wf(body, path)).join("\n")).toMatch(pattern);
};

describe("iş akışı gevşetme kuralı: genel", () => {
  it("meşru kalıplar geçer", () => {
    const ok = [
      step("cargo clippy --all-targets --locked -- -D warnings"),
      step("cargo test --locked"),
      step("cargo test --locked --no-run"),
      step("cargo test --locked --lib analysis::x::tests::y -- --ignored --exact"),
      step("npm run lint"),
      // Yankı metnindeki komut adı komut sayılmaz.
      step(`echo "'cargo test' ile üretip commit edin:"`),
      step("npm audit --audit-level=high"),
      "jobs:\n  a:\n    strategy:\n      fail-fast: false\n    continue-on-error: false\n    steps:\n      - run: echo\n        if: matrix.shard == '1/3'\n",
      "jobs:\n  a:\n    # continue-on-error: true yorumda\n    steps:\n      - run: echo x # || true\n",
    ];
    for (const body of ok) expect(workflowProblems(wf(body))).toEqual([]);
  });

  it("continue-on-error, '|| true', 'set +e' yakalanır", () => {
    bad("jobs:\n  a:\n    continue-on-error: true\n    steps: []\n", /continue-on-error/);
    bad(
      "jobs:\n  a:\n    continue-on-error: ${{ matrix.x }}\n    steps: []\n",
      /continue-on-error/,
    );
    bad(step("npm run lint || true"), /\|\| true/);
    bad(step("npm test || exit 0"), /\|\| true/);
    bad(step("set +e"), /set \+e/);
  });

  it("'if: false' (satır içi ve blok) yakalanır", () => {
    bad("jobs:\n  a:\n    if: false\n    steps: []\n", /if: false/);
    bad("jobs:\n  a:\n    if: ${{ false }}\n    steps: []\n", /if: false/);
    bad("jobs:\n  a:\n    if: >-\n      0\n    steps: []\n", /if: false/);
  });

  it("Clippy: -D warnings eksik ya da susturulmuş", () => {
    bad(step("cargo clippy --all-targets"), /-D warnings/);
    bad(step("cargo clippy -- -D warnings -A clippy::all"), /susturuyor/);
    bad(step("cargo clippy -- -D warnings --cap-lints warn"), /susturuyor/);
    bad(step("RUSTFLAGS='-A warnings' cargo build"), /RUSTFLAGS/);
  });

  it("test süzme: --skip, --exclude, ad süzgeci, vitest", () => {
    bad(step("cargo test --locked -- --skip yavas"), /atlar/);
    bad(step("cargo test --workspace --exclude x"), /atlar/);
    bad(step("cargo test --locked yalniz_bu"), /süzgeci/);
    bad(step("cargo test --locked yalniz_bu -- --ignored"), /süzgeci/);
    bad(step("npm test -- --passWithNoTests"), /vitest/);
    bad(step("npx vitest run -t belli"), /vitest/);
  });

  it("uyarı eşiği ve audit eşiği gevşetilemez", () => {
    bad(step("eslint . --max-warnings 50"), /max-warnings/);
    bad(step("npm audit --audit-level=critical"), /critical/);
  });

  it("sabitlenmemiş eylem yakalanır; yerel eylem geçer", () => {
    bad("jobs:\n  a:\n    steps:\n      - uses: actions/checkout@v4\n", /SHA/);
    expect(
      workflowProblems(wf("jobs:\n  a:\n    steps:\n      - uses: ./.github/actions/x\n")),
    ).toEqual([]);
  });

  it("depodaki gerçek iş akışları temiz", () => {
    const dir = join(ROOT, ".github/workflows");
    const files = readdirSync(dir)
      .filter((f) => f.endsWith(".yml"))
      .map((f) => ({ path: `.github/workflows/${f}`, text: readFileSync(join(dir, f), "utf8") }));
    expect(files.length).toBeGreaterThan(0);
    expect(workflowProblems(files)).toEqual([]);
  });
});

describe("iş akışı gevşetme kuralı: Test sürümü kapısı", () => {
  const path = ".github/workflows/test-surumu.yml";
  const gate = (cond) => `jobs:\n  derle:\n    if: >-\n      ${cond}\n    steps: []\n`;
  const full =
    "(github.event_name == 'workflow_dispatch' && github.ref == 'refs/heads/main') || (github.event_name == 'workflow_run' && github.event.workflow_run.conclusion == 'success' && github.event.workflow_run.event == 'push' && github.event.workflow_run.head_branch == 'main' && github.event.workflow_run.head_repository.full_name == github.repository)";

  it("tam kapı geçer", () => {
    expect(workflowProblems(wf(gate(full), path))).toEqual([]);
  });

  it("fork/PR, dal ve başarı koşulu eksilince yakalanır", () => {
    const cut = (text) => full.replace(text, "");
    bad(gate(cut(" && github.event.workflow_run.event == 'push'")), /event == 'push'/, path);
    bad(
      gate(cut(" && github.event.workflow_run.head_repository.full_name == github.repository")),
      /head_repository/,
      path,
    );
    bad(gate(cut(" && github.event.workflow_run.head_branch == 'main'")), /head_branch/, path);
    bad(
      gate(full.replace("workflow_run.conclusion == 'success'", "workflow_run.conclusion != 'x'")),
      /conclusion/,
      path,
    );
  });

  it("elle başlatma main ile sınırlı olmalı", () => {
    bad(gate(full.replace(" && github.ref == 'refs/heads/main'", "")), /yalnızca main/, path);
  });
});

describe("iş akışı gevşetme kuralı: ci.yml zorunlulukları", () => {
  const path = ".github/workflows/ci.yml";
  const real = readFileSync(join(ROOT, path), "utf8");

  it("gerçek ci.yml geçer", () => {
    expect(workflowProblems(wf(real, path))).toEqual([]);
  });

  it("silinen iş yakalanır", () => {
    for (const job of REQUIRED_CI_JOBS) {
      const mutated = real.replace(new RegExp(`^  ${job}:\\s*$`, "m"), `  ${job}-silindi:`);
      expect(mutated).not.toBe(real);
      bad(mutated, new RegExp(`zorunlu iş '${job}'`), path);
    }
  });

  it("yorum satırına çevrilen zorunlu komut yakalanır", () => {
    for (const req of REQUIRED_CI_COMMANDS) {
      const mutated = real
        .split("\n")
        .map((l) => (req.match(l) ? `# ${l.trim()}` : l))
        .join("\n");
      expect(mutated).not.toBe(real);
      bad(mutated, /zorunlu komut/, path);
    }
  });

  it("iş düzeyinde yeni 'if' yakalanır; bilinen koşul değişirse de", () => {
    const added = real.replace(/^( {2}cekirdek:\n)/m, "$1    if: github.event_name == 'push'\n");
    expect(added).not.toBe(real);
    bad(added, /iş düzeyinde/, path);
    for (const job of Object.keys(CI_JOB_CONDITIONS)) {
      const mutated = real.replace(
        new RegExp(`^(  ${job}:\\n(?:    .*\\n)*?    if: ).*$`, "m"),
        "$1true",
      );
      expect(mutated).not.toBe(real);
      bad(mutated, /iş düzeyinde/, path);
    }
  });
});

describe("iş akışı kuralı: girdiler ve Dal temizliği", () => {
  const path = ".github/workflows/dal-temizligi.yml";
  const real = readFileSync(join(ROOT, path), "utf8");

  it("gerçek dal-temizligi.yml geçer", () => {
    expect(workflowProblems(wf(real, path))).toEqual([]);
  });

  it("girdi kabuğa gömülürse yakalanır (her iş akışında); env'e geçmesi serbest", () => {
    bad(step('git push origin --delete "${{ inputs.dallar }}"'), /inputs\.\*/);
    bad(step("echo ${{ github.event.inputs.dallar }}"), /inputs\.\*/);
    bad("jobs:\n  a:\n    steps:\n      - run: |\n          echo ${{ inputs.x }}\n", /inputs\.\*/);
    expect(
      workflowProblems(
        wf(
          'jobs:\n  a:\n    steps:\n      - env:\n          DALLAR: ${{ inputs.dallar }}\n        run: echo "$DALLAR"\n',
        ),
      ),
    ).toEqual([]);
  });

  it("başka tetikleyici, üst düzey izin, main kapısı ya da betik eksilince yakalanır", () => {
    bad(
      real.replace("on:\n  workflow_dispatch:", "on:\n  push:\n  workflow_dispatch:"),
      /elle başlatılır/,
      path,
    );
    bad(
      real.replace("permissions: {}\n", "permissions:\n  contents: write\n"),
      /permissions: \{\}/,
      path,
    );
    bad(real.replace("    if: github.ref == 'refs/heads/main'\n", ""), /yalnızca main'den/, path);
    bad(real.replace("refs/heads/main'", "refs/heads/x'"), /yalnızca main'den/, path);
    bad(
      real.replace("bash scripts/dal-temizligi.sh", 'git push origin --delete "$DALLAR"'),
      /dal-temizligi\.sh/,
      path,
    );
  });
});
