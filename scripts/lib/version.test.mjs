import { describe, expect, it } from "vitest";
import {
  parseVersion,
  stampCargoLock,
  stampCargoToml,
  stampPackageJson,
  stampVersion,
} from "./version.mjs";

describe("test sürümü numarası", () => {
  it("tabanın yama numarası commit sayısı olur", () => {
    expect(stampVersion("0.1.0", 944)).toBe("0.1.944");
    expect(stampVersion("0.1.0", "945")).toBe("0.1.945");
    expect(stampVersion("2.7.0", 1)).toBe("2.7.1");
  });

  it("sürüm commit sayısıyla artar, aynı sayı aynı sürümü verir", () => {
    const patch = (n) => parseVersion(stampVersion("0.1.0", n)).patch;
    expect(patch(945)).toBeGreaterThan(patch(944));
    expect(stampVersion("0.1.0", 944)).toBe(stampVersion("0.1.0", 944));
    // Eski sürümden (0.0.99) büyük.
    expect(parseVersion("0.1.1").minor).toBeGreaterThan(parseVersion("0.0.99").minor);
  });

  it("bozuk girdide hata verir", () => {
    for (const bad of ["0.1", "v0.1.0", "0.1.0-beta", "01.1.0", "0.1.x", "", "0.70000.0"]) {
      expect(() => parseVersion(bad)).toThrow(/Sürüm/);
    }
    for (const bad of [0, -1, 1.5, "abc", 65536, NaN]) {
      expect(() => stampVersion("0.1.0", bad)).toThrow(/Commit sayısı/);
    }
  });

  it("üç dosyaya aynı değer yazılır, başka alanlara dokunulmaz", () => {
    const v = "0.1.944";
    const pkg = '{\n  "name": "x",\n  "version": "0.1.0",\n  "dependencies": {"version": "1"}\n}\n';
    expect(JSON.parse(stampPackageJson(pkg, v)).version).toBe(v);
    expect(stampPackageJson(pkg, v)).toContain('"dependencies": {"version": "1"}');

    const toml =
      '[package]\nname = "lyraska"\nversion = "0.1.0"\n\n[dependencies]\nfoo = { version = "1" }\nversion = "9"\n';
    const t = stampCargoToml(toml, v);
    expect(t).toContain('[package]\nname = "lyraska"\nversion = "0.1.944"');
    expect(t).toContain('version = "9"');
    expect(t).toContain('foo = { version = "1" }');

    const lock =
      '[[package]]\nname = "aaa"\nversion = "1.0.0"\n\n[[package]]\nname = "lyraska"\nversion = "0.1.0"\ndependencies = []\n';
    const l = stampCargoLock(lock, "lyraska", v);
    expect(l).toContain('name = "lyraska"\nversion = "0.1.944"');
    expect(l).toContain('name = "aaa"\nversion = "1.0.0"');
  });

  it("dosyada alan yoksa hata verir", () => {
    expect(() => stampPackageJson("{}", "0.1.1")).toThrow(/version/);
    expect(() => stampCargoToml("[dependencies]\n", "0.1.1")).toThrow(/package/);
    expect(() => stampCargoToml('[package]\nname = "x"\n', "0.1.1")).toThrow(/version/);
    expect(() => stampCargoLock("", "lyraska", "0.1.1")).toThrow(/lyraska/);
  });
});
