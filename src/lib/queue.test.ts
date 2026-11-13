import { describe, expect, it } from "vitest";
import {
  isAlbumOrder,
  EMPTY_QUEUE,
  autoDjQueue,
  isAutoDjAt,
  currentPath,
  enqueue,
  followQueue,
  isShuffled,
  nextInQueue,
  previousInQueue,
  queueFrom,
  seededRandom,
  shuffled,
  shuffledQueueFrom,
  upcomingPath,
  withShuffle,
  type Queue,
} from "./queue";

const list = Array.from({ length: 12 }, (_, i) => `${String(i + 1).padStart(2, "0")}.flac`);

/** Sırayı baştan sona yürür: "sonraki"lerle görülen şarkılar. */
function walk(queue: Queue): string[] {
  const seen = [currentPath(queue)!];
  for (let q = nextInQueue(queue); q; q = nextInQueue(q)) seen.push(currentPath(q)!);
  return seen;
}

describe("karışık çalma", () => {
  it("seçilen şarkıdan başlar, her şarkı tam bir kez bulunur", () => {
    const queue = shuffledQueueFrom(list, "05.flac", seededRandom(1));
    expect(currentPath(queue)).toBe("05.flac");
    expect(queue.paths).toHaveLength(list.length);
    expect([...queue.paths].sort()).toEqual(list);
    expect(queue.paths).not.toEqual(list);
    expect(isShuffled(queue)).toBe(true);
  });

  it("aynı tohumla aynı sıra, başka tohumla başka sıra", () => {
    const a = shuffledQueueFrom(list, "01.flac", seededRandom(42));
    const b = shuffledQueueFrom(list, "01.flac", seededRandom(42));
    const c = shuffledQueueFrom(list, "01.flac", seededRandom(7));
    expect(a.paths).toEqual(b.paths);
    expect(a.paths).not.toEqual(c.paths);
  });

  it("şarkı verilmezse ilk şarkı da rastgeledir; asıl sıra saklanır", () => {
    const queue = shuffledQueueFrom(list, null, seededRandom(3));
    expect(queue.index).toBe(0);
    expect([...queue.paths].sort()).toEqual(list);
    expect(queue.original).toEqual(list);
  });

  it("tekrarlanan yol düz sıradaki gibi kalır; kapatınca liste, sayı ve yer aynen döner", () => {
    const withDupes = ["a", "b", "a", "c", "b"];
    const queue = shuffledQueueFrom(withDupes, "a", seededRandom(5));
    expect(queue.paths).toHaveLength(withDupes.length);
    expect([...queue.paths].sort()).toEqual([...withDupes].sort());
    // İkinci "a"ya kadar ilerle: kapatınca asıl listede ikinci "a"nın yerinden (2) sürer.
    let at = queue;
    while (!(currentPath(at) === "a" && at.index > 0)) at = nextInQueue(at)!;
    const restored = withShuffle(at, false);
    expect(restored.paths).toEqual(withDupes);
    expect(restored.index).toBe(2);
    // Düz sıradan açıp kapatınca da aynı yer.
    const ordered = { paths: withDupes, index: 2 };
    expect(withShuffle(withShuffle(ordered, true, seededRandom(1)), false)).toEqual(ordered);
  });

  it("sonraki ve önceki karışık sırayı izler", () => {
    const queue = shuffledQueueFrom(list, "03.flac", seededRandom(9));
    const order = walk(queue);
    expect(order).toEqual(queue.paths);
    const second = nextInQueue(queue)!;
    expect(currentPath(second)).toBe(queue.paths[1]);
    expect(currentPath(previousInQueue(second)!)).toBe("03.flac");
    expect(previousInQueue(queue)).toBeNull();
    // Boşluksuz geçiş de karışık sıradakini bildirir.
    expect(upcomingPath(queue, "03.flac")).toBe(queue.paths[1]);
    expect(isShuffled(followQueue(queue, queue.paths[1]!))).toBe(true);
  });

  it("kapatınca asıl sıraya döner ve çalan şarkıdan sürer", () => {
    let queue = shuffledQueueFrom(list, "04.flac", seededRandom(11));
    queue = nextInQueue(nextInQueue(queue)!)!;
    const playing = currentPath(queue)!;
    const ordered = withShuffle(queue, false);
    expect(isShuffled(ordered)).toBe(false);
    expect(ordered.paths).toEqual(list);
    expect(currentPath(ordered)).toBe(playing);
    expect(currentPath(nextInQueue(ordered)!)).toBe(list[list.indexOf(playing) + 1]);
  });

  it("açınca çalınmışlar yerinde kalır, yalnızca sonrakiler karışır; durum aynıysa sıra değişmez", () => {
    const ordered = queueFrom(list, "06.flac");
    const on = withShuffle(ordered, true, seededRandom(2));
    expect(currentPath(on)).toBe("06.flac");
    // Sayaç baştan başlamaz, "Önceki" çalınmış şarkılara gider.
    expect(on.index).toBe(5);
    expect(on.paths.slice(0, 6)).toEqual(list.slice(0, 6));
    expect(currentPath(previousInQueue(on)!)).toBe("05.flac");
    expect([...on.paths.slice(6)].sort()).toEqual(list.slice(6));
    expect(on.paths.slice(6)).not.toEqual(list.slice(6));
    expect(on.original).toEqual(list);
    expect(withShuffle(on, true)).toBe(on);
    expect(withShuffle(ordered, false)).toBe(ordered);
    expect(withShuffle(on, false)).toEqual(ordered);
  });

  it("bildirilmiş sıradaki şarkı açınca da kapatınca da hemen sıradaki kalır", () => {
    // Açınca: 07 çekirdeğe bildirilmişti; o kalır, sonrası karışır.
    const ordered = queueFrom(list, "06.flac");
    const on = withShuffle(ordered, true, seededRandom(2), true);
    expect(currentPath(nextInQueue(on)!)).toBe("07.flac");
    expect(on.paths.slice(0, 7)).toEqual(list.slice(0, 7));
    expect(on.paths.slice(7)).not.toEqual(list.slice(7));
    expect([...on.paths.slice(7)].sort()).toEqual(list.slice(7));

    // Kapatınca: karışık sırada bildirilen şarkı kalır, ardından asıl sıra çalan şarkıdan sürer.
    const shuffledQueue = shuffledQueueFrom(list, "03.flac", seededRandom(9));
    const announced = shuffledQueue.paths[1]!;
    const off = withShuffle(shuffledQueue, false, Math.random, true);
    expect(isShuffled(off)).toBe(false);
    expect(currentPath(off)).toBe("03.flac");
    expect(currentPath(nextInQueue(off)!)).toBe(announced);
    expect(off.paths).toHaveLength(list.length);
    expect([...off.paths].sort()).toEqual(list);
    expect(off.paths.filter((path) => path !== announced)).toEqual(
      list.filter((path) => path !== announced),
    );
    // Sıranın sonunda bildirilecek şarkı yoksa düz dönüş.
    const last = { ...shuffledQueue, index: list.length - 1 };
    expect(withShuffle(last, false, Math.random, true).paths).toEqual(list);
  });

  it("tek şarkı ve boş liste", () => {
    const single = shuffledQueueFrom(["tek.flac"], "tek.flac", seededRandom(1));
    expect(single.paths).toEqual(["tek.flac"]);
    expect(nextInQueue(single)).toBeNull();
    expect(shuffledQueueFrom([], null)).toEqual(EMPTY_QUEUE);
    // Listede olmayan şarkı tek başına sıra olur (düz sıradaki gibi).
    expect(shuffledQueueFrom([], "x.flac").paths).toEqual(["x.flac"]);
    expect(withShuffle(EMPTY_QUEUE, true)).toBe(EMPTY_QUEUE);
    expect(shuffled([])).toEqual([]);
  });

  it("karıştırma verilen diziyi değiştirmez ve kaynak 1'e yaklaşsa da taşmaz", () => {
    const copy = [...list];
    const result = shuffled(list, () => 0.999999999);
    expect(list).toEqual(copy);
    expect([...result].sort()).toEqual(list);
  });

  it("tohumlu kaynak 0 ile 1 arasında kalır", () => {
    const random = seededRandom(123);
    for (let i = 0; i < 1000; i++) {
      const value = random();
      expect(value).toBeGreaterThanOrEqual(0);
      expect(value).toBeLessThan(1);
    }
  });
});

describe("aynı şarkı sırada iki kez", () => {
  const list = ["a.flac", "b.flac", "a.flac", "c.flac"];

  it("başlangıç sırası verilirse o satırdan başlar (ilk eşleşmeden değil)", () => {
    expect(queueFrom(list, "a.flac", 2).index).toBe(2);
    expect(queueFrom(list, "a.flac").index).toBe(0);
    // Sıra yola uymuyorsa yol aranır.
    expect(queueFrom(list, "b.flac", 2).index).toBe(1);
    const shuffledQueue = shuffledQueueFrom(list, "a.flac", seededRandom(3), 2);
    expect(currentPath(shuffledQueue)).toBe("a.flac");
    expect(shuffledQueue.positions?.[0]).toBe(2);
  });
});

describe("listede olmayan şarkı", () => {
  it("listede yoksa sıra yalnızca o şarkıdan oluşur", () => {
    expect(queueFrom(["a.flac", "b.flac"], "c.flac")).toEqual({ paths: ["c.flac"], index: 0 });
  });
});

describe("albüm sırası (akıllı ses yüksekliği kapsamı)", () => {
  const t = (
    path: string,
    album: string | null,
    trackNumber: number | null,
    artist = "Kuş",
    discNumber: number | null = null,
  ) => ({ path, album, albumArtist: null, artist, trackNumber, discNumber });
  const lib = new Map(
    [
      t("a1", "Gece", 1),
      t("a2", "Gece", 2),
      t("a3", "Gece", 3),
      t("d1", "İki Disk", 1),
      t("d2", "İki Disk", 2),
      t("e1", "İki Disk", 1, "Kuş", 2), // ikinci diskin ilk şarkısı
      t("x1", "Başka", 1),
      t("g1", "Gece", 4, "Başka sanatçı"), // aynı adlı başka sanatçının albümü
      t("n1", null, 1),
      t("n2", null, 2),
    ].map((track) => [track.path, track]),
  );
  const look = (path: string) => lib.get(path) ?? null;

  it("aynı albüm, albüm sırasıyla, karışık değil: albüm", () => {
    expect(isAlbumOrder({ paths: ["a1", "a2", "a3"], index: 0 }, look)).toBe(true);
    // Albümün ortasından başlamış sıra da albüm sırasıdır.
    expect(isAlbumOrder({ paths: ["a2", "a3"], index: 0 }, look)).toBe(true);
    // İki disk: numara 1'e döner.
    expect(isAlbumOrder({ paths: ["d1", "d2", "e1"], index: 0 }, look)).toBe(true);
  });

  it("karışık, sırasız, karma liste, albümsüz ya da tek şarkı: şarkı", () => {
    expect(
      isAlbumOrder({ paths: ["a2", "a1", "a3"], index: 0, original: ["a1", "a2", "a3"] }, look),
    ).toBe(false);
    expect(isAlbumOrder({ paths: ["a2", "a1", "a3"], index: 0 }, look)).toBe(false);
    // İkinci disk birinciden önce.
    expect(isAlbumOrder({ paths: ["e1", "d1", "d2"], index: 0 }, look)).toBe(false);
    // Aynı şarkı iki kez.
    expect(isAlbumOrder({ paths: ["a1", "a1"], index: 0 }, look)).toBe(false);
    expect(isAlbumOrder({ paths: ["a1", "x1"], index: 0 }, look)).toBe(false);
    expect(isAlbumOrder({ paths: ["a1", "a2", "g1"], index: 0 }, look)).toBe(false);
    expect(isAlbumOrder({ paths: ["n1", "n2"], index: 0 }, look)).toBe(false);
    expect(isAlbumOrder({ paths: ["a1"], index: 0 }, look)).toBe(false);
    expect(isAlbumOrder({ paths: ["a1", "bilinmeyen"], index: 0 }, look)).toBe(false);
    expect(isAlbumOrder({ paths: [], index: -1 }, look)).toBe(false);
  });
});

describe('sıranın sonuna ekleme (Birlikte aç: enqueue "last")', () => {
  it("çalan şarkı yerinde kalır, eklenenler sona gelir", () => {
    const queue = enqueue(queueFrom(["a", "b"], "a"), ["c", "d"], "last");
    expect(queue).toEqual({ paths: ["a", "b", "c", "d"], index: 0 });
    expect(walk(queue)).toEqual(["a", "b", "c", "d"]);
  });

  it("karışık sırada asıl listenin de sonuna eklenir; karışık çal kapanınca yerinde durur", () => {
    const shuffledQueue = withShuffle(queueFrom(list.slice(0, 6), list[0]!), true, seededRandom(3));
    const grown = enqueue(shuffledQueue, ["x.flac", "y.flac"], "last");
    expect(isShuffled(grown)).toBe(true);
    expect(grown.paths.slice(-2)).toEqual(["x.flac", "y.flac"]);
    expect(grown.original).toEqual([...list.slice(0, 6), "x.flac", "y.flac"]);
    const back = withShuffle(grown, false);
    expect(back.paths).toEqual([...list.slice(0, 6), "x.flac", "y.flac"]);
    expect(currentPath(back)).toBe(currentPath(grown));
  });

  it("boş liste sırayı değiştirmez", () => {
    const queue = queueFrom(["a"], "a");
    expect(enqueue(queue, [], "last")).toBe(queue);
  });
});

/** Sıranın her yerindeki şarkı ve DJ işareti ("A*" DJ'in, "U" kullanıcının). */
function marked(queue: Queue): string[] {
  return queue.paths.map((p, i) => (isAutoDjAt(queue, i) ? `${p}*` : p));
}

describe("Otomatik DJ işaretleri (dinleme günlüğü)", () => {
  it("set DJ'in, kullanıcının şarkıları işaretsiz; sıra dışı ve sıradan liste işaretsiz", () => {
    const set = autoDjQueue(["Z", "A", "B"], [0]);
    expect(marked(set)).toEqual(["Z", "A*", "B*"]);
    expect(isAutoDjAt(set, -1)).toBe(false);
    expect(isAutoDjAt(set, 3)).toBe(false);
    expect(marked(queueFrom(["A", "B"], "A"))).toEqual(["A", "B"]);
    // İşaret ilerleyen sırayla gider.
    const second = nextInQueue(set)!;
    expect(isAutoDjAt(second, second.index)).toBe(true);
  });

  it("araya ve sona eklenen şarkılar işaretsiz; set yerinde işaretli kalır", () => {
    const set = autoDjQueue(["A", "B", "C"]);
    const withNext = enqueue(set, ["U"], "next");
    expect(marked(withNext)).toEqual(["A*", "U", "B*", "C*"]);
    // Çekirdek B'yi almışsa eklenen onun arkasına girer.
    expect(marked(enqueue(set, ["U"], "next", true))).toEqual(["A*", "B*", "U", "C*"]);
    expect(marked(enqueue(withNext, ["V", "W"], "last"))).toEqual([
      "A*",
      "U",
      "B*",
      "C*",
      "V",
      "W",
    ]);
  });

  it("karışık çal açılıp kapanınca ve karışıkken eklenince işaret doğru şarkıda kalır", () => {
    const set = enqueue(autoDjQueue(["A", "B", "C", "D", "E"]), ["U"], "next");
    const mixed = withShuffle(set, true, seededRandom(7));
    // Her şarkı kendi işaretini taşır (karışık sırada yer `positions`'tan).
    for (let i = 0; i < mixed.paths.length; i++) {
      expect(isAutoDjAt(mixed, i)).toBe(mixed.paths[i] !== "U");
    }
    const added = enqueue(mixed, ["V"], "next");
    for (let i = 0; i < added.paths.length; i++) {
      expect(isAutoDjAt(added, i)).toBe(!["U", "V"].includes(added.paths[i]!));
    }
    const back = withShuffle(added, false);
    expect(back.autoDj).toBeDefined();
    for (let i = 0; i < back.paths.length; i++) {
      expect(isAutoDjAt(back, i)).toBe(!["U", "V"].includes(back.paths[i]!));
    }
    // Bildirilmiş sıradaki korunarak kapatma (asıl sıra yeniden dizilir).
    const kept = withShuffle(added, false, Math.random, true);
    for (let i = 0; i < kept.paths.length; i++) {
      expect(isAutoDjAt(kept, i)).toBe(!["U", "V"].includes(kept.paths[i]!));
    }
  });

  it("bildirilmiş sıradaki asıl sırada uzaktaysa kapatınca işaret onunla taşınır", () => {
    // Asıl sıra A B C D U (U kullanıcının, sona eklendi); karışık sırada U hemen sıradaki.
    const mixed: Queue = {
      paths: ["A", "U", "B", "C", "D"],
      index: 0,
      original: ["A", "B", "C", "D", "U"],
      positions: [0, 4, 1, 2, 3],
      autoDj: [true, true, true, true, false],
    };
    expect(marked(mixed)).toEqual(["A*", "U", "B*", "C*", "D*"]);
    const back = withShuffle(mixed, false, Math.random, true);
    expect(marked(back)).toEqual(["A*", "U", "B*", "C*", "D*"]);
  });

  it("aynı yol hem DJ'in hem kullanıcının olabilir: işaret yere bağlıdır, yola değil", () => {
    const set = enqueue(autoDjQueue(["A", "B"]), ["B"], "last");
    expect(marked(set)).toEqual(["A*", "B*", "B"]);
  });
});
