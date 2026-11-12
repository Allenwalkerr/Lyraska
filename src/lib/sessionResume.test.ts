import { describe, expect, it } from "vitest";
import { EMPTY_QUEUE, queueFrom, seededRandom, shuffledQueueFrom } from "./queue";
import { queueFromSaved, removedNote, savedFrom, unavailableNote } from "./sessionResume";

describe("savedFrom / queueFromSaved", () => {
  it("düz sıra gidiş dönüşte aynı kalır", () => {
    const queue = queueFrom(["a", "b", "c"], "b");
    const saved = savedFrom(queue, 41.5)!;
    expect(saved).toEqual({
      paths: ["a", "b", "c"],
      index: 1,
      original: null,
      positions: null,
      positionSecs: 41.5,
    });
    expect(queueFromSaved(saved)).toEqual(queue);
  });

  it("karışık sıra asıl sırasıyla birlikte döner", () => {
    const queue = shuffledQueueFrom(["a", "b", "c", "d"], "c", seededRandom(7));
    const back = queueFromSaved(savedFrom(queue, 3)!);
    expect(back).toEqual(queue);
    expect(back.original).toBeDefined();
  });

  it("çalan şarkı yoksa kaydedilecek bir şey yok", () => {
    expect(savedFrom(EMPTY_QUEUE, 5)).toBeNull();
  });

  it("geçersiz konum başa çekilir", () => {
    const queue = queueFrom(["a"], "a");
    expect(savedFrom(queue, -2)!.positionSecs).toBe(0);
    expect(savedFrom(queue, Number.NaN)!.positionSecs).toBe(0);
  });
});

describe("removedNote", () => {
  it("çıkarılan yoksa not yok, varsa tek satır", () => {
    expect(removedNote(0)).toBeNull();
    expect(removedNote(1)).toContain("1 şarkının");
    expect(removedNote(3)).toContain("3 şarkının");
    // Şarkılar kayıttan silinmez: bilgi bunu söyler.
    expect(removedNote(3)).toContain("kayıtta duruyor");
    expect(removedNote(3)).not.toContain("çıkarıldı");
  });
});

describe("unavailableNote", () => {
  it("kaydın korunduğunu söyler", () => {
    expect(unavailableNote(4)).toContain("4 şarkısı bulunamadı");
    expect(unavailableNote(4)).toContain("Kayıt korundu");
    expect(unavailableNote(4)).toContain("başka şarkı açmadan");
  });
});
