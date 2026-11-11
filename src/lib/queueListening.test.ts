import { describe, expect, it } from "vitest";
import { listenSource, queueFrom, seededRandom, shuffledQueueFrom } from "./queue";

describe("listenSource (dinleme günlüğü için sıra türü)", () => {
  it("düz sıra, tek şarkı ve karışık sırayı ayırır", () => {
    expect(listenSource(queueFrom(["a", "b", "c"], "b"))).toBe("ordered");
    expect(listenSource(queueFrom(["a"], "a"))).toBe("single");
    expect(listenSource(shuffledQueueFrom(["a", "b", "c"], "b", seededRandom(1)))).toBe("shuffled");
  });
});
