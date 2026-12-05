import { describe, expect, it } from "vitest";
import { CURRENT_OWNER, findOldOwnerLink } from "./owner.mjs";

describe("eski hesap adına link", () => {
  it("iki eski hesap adını da yakalar", () => {
    expect(findOldOwnerLink("bkz. https://github.com/gozlemesevdalisi/Lyraska")).toBe(
      "github.com/gozlemesevdalisi/",
    );
    expect(
      findOldOwnerLink(
        "https://github.com/lahmacunveayran/Lyraska/releases/download/test-surumu/Lyraska-Kurulum.exe",
      ),
    ).toBe("github.com/lahmacunveayran/");
    expect(findOldOwnerLink("GITHUB.COM/LahmacunVeAyran/Lyraska")).not.toBeNull();
  });

  it("güncel hesap adını ve program kimliğini geçirir", () => {
    expect(CURRENT_OWNER).toBe("Allenwalkerr");
    expect(findOldOwnerLink("https://github.com/Allenwalkerr/Lyraska/issues")).toBeNull();
    // Program kimliği kullanıcı verisi kaybolmasın diye eski adla kalır; link değildir.
    expect(findOldOwnerLink("io.github.gozlemesevdalisi.lyraska")).toBeNull();
    // Düz metindeki ad (tarihçe) link değildir.
    expect(findOldOwnerLink("depo `lahmacunveayran/Lyraska` oldu")).toBeNull();
  });
});
