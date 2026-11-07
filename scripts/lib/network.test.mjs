import { describe, expect, it } from "vitest";
import { NETWORK_MODULE, networkProblems } from "./network.mjs";

const file = (path, text) => ({ path, text });
const ok = file(
  NETWORK_MODULE,
  "use std::sync::Arc;\nfn agent() -> ureq::Agent {\n    ureq::Agent::config_builder().build().into()\n}\n" +
    "pub fn search(track: &TrackQuery) -> Result<OnlineLyrics, OnlineLyricsError> {\n    todo()\n}\n",
);

describe("ağ kodu kuralı", () => {
  it("ağ kodu yalnızca söz arama modülünde; komut onu çağırabilir", () => {
    expect(
      networkProblems([
        ok,
        file(
          "src-tauri/src/commands.rs",
          "use crate::library::lyrics_online;\nlyrics_online::search(&t, true)",
        ),
        file("src-tauri/src/lib.rs", "commands::track_lyrics_search_online,"),
        file(
          "src-tauri/src/library/mod.rs",
          "pub mod lyrics_online;\n//! - [`lyrics_online`]: arama",
        ),
        // Yorumdaki ad sayılmaz.
        file("src-tauri/src/library/user_lyrics.rs", "//! bkz. [`super::lyrics_online`], ureq"),
      ]),
    ).toEqual([]);
  });

  it("çekirdeğin her yerinde (src, examples, tests, build.rs) ağ kodu yakalanır", () => {
    const problems = networkProblems([
      file("src-tauri/src/audio/decode.rs", "let s = std::net::TcpStream::connect(a);"),
      file("src-tauri/examples/deneme.rs", "let r = ureq::get(u).call();"),
      file("src-tauri/tests/formats.rs", "use reqwest::blocking;"),
      file("src-tauri/build.rs", "let x = hyper::Client::new(); // ağ"),
      file("src-tauri/src/x.rs", "use rustls::ClientConfig;"),
    ]);
    expect(problems).toHaveLength(5);
    expect(problems.join("\n")).toMatch(/examples\/deneme\.rs:1/);
    expect(problems.join("\n")).toMatch(/build\.rs:1/);
  });

  it("ureq modülün dışına sızdırılamaz (yeniden dışa verme, tür takma adı, açık imza)", () => {
    for (const leak of [
      "pub use ureq;",
      "pub use ureq::Agent as HttpAgent;",
      "pub(crate) use rustls::ClientConfig;",
      "pub type Client = ureq::Agent;",
      "pub(crate) fn agent() -> ureq::Agent {",
      "pub fn fetch(\n    agent: &ureq::Agent,\n) -> String {",
      "pub struct Holder {\n    pub agent: ureq::Agent,\n}",
    ]) {
      const problems = networkProblems([file(NETWORK_MODULE, `${ok.text}\n${leak}\n`)]);
      expect(problems, leak).toHaveLength(1);
      expect(problems[0]).toMatch(/dışarı/);
    }
  });

  it("söz arama modülünü yalnızca komut (ve kayıt için lib.rs) kullanabilir", () => {
    const problems = networkProblems([
      ok,
      file(
        "src-tauri/src/analysis/lyrics_worker.rs",
        "crate::library::lyrics_online::search(&t, x)",
      ),
      file("src-tauri/src/library/service.rs", "use super::lyrics_online as online;"),
      file(
        "src-tauri/src/library/mod.rs",
        "pub mod lyrics_online;\npub use lyrics_online::search;",
      ),
      file("src-tauri/examples/soz.rs", "use lyraska_lib::library::lyrics_online::search;"),
    ]);
    expect(problems).toHaveLength(4);
    expect(problems.every((p) => /yalnızca commands\.rs/.test(p))).toBe(true);
  });
});
