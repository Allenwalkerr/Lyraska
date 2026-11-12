import { describe, expect, it } from "vitest";
import {
  EMPTY_QUEUE,
  currentPath,
  enqueue,
  seededRandom,
  shuffledQueueFrom,
  withShuffle,
  type Queue,
} from "./queue";

const plain = (paths: string[], index = 0): Queue => ({ paths, index });

/** Karışık sırada her yerin asıl listedeki karşılığı doğru mu. */
function consistent(queue: Queue): boolean {
  const { original, positions, paths } = queue;
  if (!original || !positions) return true;
  return (
    positions.length === paths.length &&
    new Set(positions).size === positions.length &&
    paths.every((p, i) => original[positions[i]!] === p)
  );
}

describe("sıraya ekleme (saf)", () => {
  it("sıradakine eklenenler çalan şarkıdan hemen sonra, verilen sırayla girer", () => {
    const result = enqueue(plain(["A", "B", "C"], 0), ["X", "Y"], "next");
    expect(result.paths).toEqual(["A", "X", "Y", "B", "C"]);
    expect(result.index).toBe(0);
    expect(currentPath(result)).toBe("A");
  });

  it("sonuna eklenenler sıranın sonuna girer, çalan yer değişmez", () => {
    const result = enqueue(plain(["A", "B", "C"], 1), ["X", "Y"], "last");
    expect(result.paths).toEqual(["A", "B", "C", "X", "Y"]);
    expect(result.index).toBe(1);
  });

  it("son şarkı çalarken sıradakine ekleme sona ekler", () => {
    expect(enqueue(plain(["A", "B"], 1), ["X"], "next").paths).toEqual(["A", "B", "X"]);
  });

  it("aynı şarkı iki kez eklenebilir (çalma listesi gibi tekrar ayıklanmaz)", () => {
    const once = enqueue(plain(["A", "B"], 0), ["B"], "next");
    const twice = enqueue(once, ["B"], "last");
    expect(twice.paths).toEqual(["A", "B", "B", "B"]);
  });

  it("çekirdeğe bildirilen sıradaki şarkı korunur: eklenenler onun arkasına girer", () => {
    const result = enqueue(plain(["A", "B", "C"], 0), ["X"], "next", true);
    expect(result.paths).toEqual(["A", "B", "X", "C"]);
  });

  it("boş sıra, çalan şarkısı olmayan sıra ve boş ekleme sırayı değiştirmez", () => {
    expect(enqueue(EMPTY_QUEUE, ["X"], "next")).toBe(EMPTY_QUEUE);
    const q = plain(["A", "B"], 0);
    expect(enqueue(q, [], "last")).toBe(q);
    const noCurrent = plain(["A"], -1);
    expect(enqueue(noCurrent, ["X"], "last")).toBe(noCurrent);
  });

  it("verilen sıra değişmez (saf)", () => {
    const q = plain(["A", "B"], 0);
    enqueue(q, ["X"], "next");
    expect(q.paths).toEqual(["A", "B"]);
  });

  describe("karışık çalarken", () => {
    const shuffledQ = () => shuffledQueueFrom(["A", "B", "C", "D", "E"], "C", seededRandom(7));

    it("sıradakine eklenenler karışmaz: karışığa rağmen hemen sonra çalar", () => {
      const q = shuffledQ();
      const result = enqueue(q, ["X", "Y"], "next");
      expect(result.paths.slice(result.index, result.index + 3)).toEqual(["C", "X", "Y"]);
      expect(result.paths).toHaveLength(7);
      expect(consistent(result)).toBe(true);
    });

    it("sona eklenenler karışık sıranın ve asıl sıranın sonuna girer", () => {
      const q = shuffledQ();
      const result = enqueue(q, ["X"], "last");
      expect(result.paths.at(-1)).toBe("X");
      expect(result.original?.at(-1)).toBe("X");
      expect(consistent(result)).toBe(true);
    });

    it("karışık çal kapanınca eklenenler asıl sırada kalır, çalma çalan şarkıdan sürer", () => {
      const q = enqueue(shuffledQ(), ["X"], "next");
      const off = withShuffle(q, false);
      expect(off.original).toBeUndefined();
      expect(currentPath(off)).toBe("C");
      expect(off.paths).toContain("X");
      expect(off.paths).toHaveLength(6);
    });

    it("aynı şarkı karışık sıraya iki kez eklenince tutarlılık bozulmaz", () => {
      let q = shuffledQ();
      q = enqueue(q, ["A"], "next");
      q = enqueue(q, ["A", "C"], "last");
      q = enqueue(q, ["B"], "next", true);
      expect(consistent(q)).toBe(true);
      expect(q.paths.filter((p) => p === "A")).toHaveLength(3);
    });
  });
});
