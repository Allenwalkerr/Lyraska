import { describe, expect, it } from "vitest";
import { mediaAction } from "./mediaKeys";

describe("mediaAction", () => {
  it("çal/duraklat tuşu duruma bakmadan çevirir", () => {
    expect(mediaAction("toggle", true)).toBe("toggle");
    expect(mediaAction("toggle", false)).toBe("toggle");
  });

  it("Çal yalnızca duruyorsa, Duraklat yalnızca çalıyorsa iş yapar", () => {
    expect(mediaAction("play", false)).toBe("toggle");
    expect(mediaAction("play", true)).toBeNull();
    expect(mediaAction("pause", true)).toBe("toggle");
    expect(mediaAction("pause", false)).toBeNull();
  });

  it("Sonraki, Önceki ve Durdur olduğu gibi eşlenir", () => {
    expect(mediaAction("next", false)).toBe("next");
    expect(mediaAction("previous", true)).toBe("previous");
    expect(mediaAction("stop", true)).toBe("stop");
  });
});
