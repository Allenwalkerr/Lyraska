import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { SESSION_DOCS, checkSessionDoc, headingsOf } from "./sessionDocs.mjs";

/** Kuralın bütün başlıklarını taşıyan, `lines` satıra tamamlanmış örnek belge. */
function sample(rule, lines) {
  const head = rule.headings.map((h, i) => `## ${i + 1}. ${h}`);
  return [...head, ...Array(Math.max(0, lines - head.length)).fill("satır")].join("\n");
}

describe("oturum belgeleri alt sınırı", () => {
  const doc = "docs/BILGI-BIRIKIMI.md";
  const rule = SESSION_DOCS[doc];

  it("sağlam belge temiz", () => {
    expect(checkSessionDoc(doc, sample(rule, 400), rule)).toEqual([]);
  });
  it("dosya yoksa düşer", () => {
    expect(checkSessionDoc(doc, null, rule)[0]).toMatch(/dosya yok.*git log -p/);
  });
  it("boş dosya (0 bayt) düşer", () => {
    expect(checkSessionDoc(doc, "", rule)[0]).toMatch(/dosya boş.*git log -p/);
    expect(checkSessionDoc(doc, "\n \n", rule)[0]).toMatch(/dosya boş/);
  });
  it("çok kısa dosya düşer", () => {
    expect(checkSessionDoc(doc, sample(rule, 30), rule).join()).toMatch(/en az 300/);
  });
  it("başlığı eksik dosya düşer, uzun olsa bile", () => {
    const text = sample(rule, 400).replace("## 3. Teknik dersler", "Teknik dersler");
    expect(checkSessionDoc(doc, text, rule)).toEqual([
      expect.stringMatching(/"## Teknik dersler" başlığı yok/),
    ]);
  });
  it("üst sınır hâlâ denetlenir", () => {
    expect(checkSessionDoc(doc, sample(rule, 3000), rule).join()).toMatch(/sınır 2048/);
  });
  it("başlık numarası atılır", () => {
    expect(headingsOf("# a\n## 1. X\n## Y\n### Z")).toEqual(["X", "Y"]);
  });
  it("gerçek belgeler kurallara uyar (boş BILGI #300 öncesi atlanır)", () => {
    for (const [d, r] of Object.entries(SESSION_DOCS)) {
      const text = readFileSync(resolve(import.meta.dirname, "../..", d), "utf8");
      if (text.trim() === "") continue;
      expect(checkSessionDoc(d, text, r), d).toEqual([]);
    }
  });
});
