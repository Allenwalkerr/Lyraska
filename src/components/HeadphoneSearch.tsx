import { useEffect, useId, useRef, useState, type KeyboardEvent } from "react";
import type { HeadphoneControls } from "../hooks/useHeadphone";
import type { HeadphonePreset } from "../lib/backend";
import { presetSource } from "../lib/headphonePackage";

/** Yazmayı bitirmesi beklenen süre (ms): her tuşta arama yapılmaz. */
export const SEARCH_DELAY_MS = 150;

/**
 * Kulaklık paketinde ada göre arama (açılır liste, WAI-ARIA "combobox" kalıbı): yazılır, ↑/↓ ile
 * seçilir, Enter uygular, Esc kapatır. Aynı kulaklığın birden çok ölçümü kaynak etiketiyle ayrılır
 * ("oratory1990 / Harman kulak üstü 2018"); AutoEq'in önerdiği önce gelir.
 */
export function HeadphoneSearch({ headphone }: { headphone: HeadphoneControls }) {
  const { search, applyPreset, busy } = headphone;
  const [query, setQuery] = useState("");
  // Son aramanın sonucu ve hangi metnin sonucu olduğu: kutudaki metne ait değilse gösterilmez.
  const [found, setFound] = useState<{
    text: string;
    list: HeadphonePreset[];
    truncated: boolean;
  }>({ text: "", list: [], truncated: false });
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(-1);
  const ask = useRef(0);
  const id = useId();
  const listId = `${id}-liste`;

  useEffect(() => {
    const text = query.trim();
    const turn = ++ask.current;
    // Kutu boşken sonuçlar gösterilmez (aşağıda `results`); yeni arama gerekmez.
    if (!text) return;
    const timer = window.setTimeout(() => {
      void search(text).then((page) => {
        // Arada yeni harf yazıldıysa eski sonuç gösterilmez.
        if (turn !== ask.current) return;
        setFound({ text, list: page.presets, truncated: page.truncated });
        setActive(page.presets.length > 0 ? 0 : -1);
      });
    }, SEARCH_DELAY_MS);
    return () => window.clearTimeout(timer);
  }, [query, search]);

  const searched = query.trim() !== "" && found.text === query.trim();
  const results = searched ? found.list : [];

  const choose = (preset: HeadphonePreset | undefined) => {
    if (!preset || busy) return;
    void applyPreset(preset);
    setQuery("");
    setOpen(false);
  };

  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      if (results.length === 0) return;
      event.preventDefault();
      setOpen(true);
      const step = event.key === "ArrowDown" ? 1 : -1;
      setActive((current) => (current + step + results.length) % results.length);
    } else if (event.key === "Enter") {
      if (open && results.length > 0) {
        event.preventDefault();
        choose(results[Math.max(active, 0)]);
      }
    } else if (event.key === "Escape") {
      if (open || query) {
        // Çekmeceyi kapatan Esc önce yalnızca listeyi kapatır.
        event.stopPropagation();
        event.preventDefault();
        if (open) setOpen(false);
        else setQuery("");
      }
    }
  };

  const expanded = open && results.length > 0;
  const status = !query.trim()
    ? ""
    : !searched
      ? ""
      : results.length === 0
        ? "Bu adla kulaklık bulunamadı."
        : `${results.length} sonuç${found.truncated ? ` (ilk ${results.length}; adı daha ayrıntılı yazın)` : ""}.`;

  return (
    <div className="hpsearch">
      <label className="hpsearch__label" htmlFor={`${id}-kutu`}>
        Kulaklığını ara
      </label>
      <input
        id={`${id}-kutu`}
        className="hpsearch__input"
        type="search"
        role="combobox"
        autoComplete="off"
        spellCheck={false}
        placeholder="ör. HD 650, Moondrop Aria"
        aria-autocomplete="list"
        aria-expanded={expanded}
        aria-controls={listId}
        aria-activedescendant={expanded && active >= 0 ? `${id}-${active}` : undefined}
        value={query}
        // Profil uygulanırken kutu kilitlenir ama odağı kaybetmez (disabled odağı düşürürdü).
        readOnly={busy}
        aria-busy={busy}
        onChange={(event) => {
          setQuery(event.target.value);
          setOpen(true);
        }}
        onFocus={() => setOpen(true)}
        onBlur={() => setOpen(false)}
        onKeyDown={onKeyDown}
      />
      <ul
        id={listId}
        className="hpsearch__list"
        role="listbox"
        aria-label="Bulunan kulaklıklar"
        hidden={!expanded}
      >
        {results.map((preset, i) => (
          <li
            key={`${preset.id}-${preset.name}`}
            id={`${id}-${i}`}
            role="option"
            aria-selected={i === active}
            className={`hpsearch__option${i === active ? " is-active" : ""}`}
            // Tıklama kutudan odağı almadan önce seçsin (yoksa liste kapanır).
            onMouseDown={(event) => event.preventDefault()}
            onMouseEnter={() => setActive(i)}
            onClick={() => choose(preset)}
          >
            <span className="hpsearch__name">{preset.name}</span>
            <span className="hpsearch__source">{presetSource(preset)}</span>
          </li>
        ))}
      </ul>
      <span className="hpsearch__status" role="status" aria-live="polite">
        {status}
      </span>
    </div>
  );
}
