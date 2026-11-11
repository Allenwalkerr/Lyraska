import { describe, expect, it } from "vitest";
import { parseMediaPayload } from "./backend";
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

  it("hızlı ileri/geri sabit adımla sarar, ilerleme çubuğu konuma sarar", () => {
    expect(mediaAction("seekForward", true)).toEqual({ seekBy: 5 });
    expect(mediaAction("seekBackward", false)).toEqual({ seekBy: -5 });
    expect(mediaAction({ seekTo: 83.5 }, true)).toEqual({ seekTo: 83.5 });
  });
});

describe("parseMediaPayload", () => {
  it("düğme adlarını ve konum isteğini çözer, gerisini yok sayar", () => {
    expect(parseMediaPayload("next")).toBe("next");
    expect(parseMediaPayload("seekForward")).toBe("seekForward");
    expect(parseMediaPayload("seek:83.5")).toEqual({ seekTo: 83.5 });
    expect(parseMediaPayload("seek:abc")).toBeNull();
    expect(parseMediaPayload("seek:-1")).toBeNull();
    expect(parseMediaPayload("bilinmeyen")).toBeNull();
  });
});
