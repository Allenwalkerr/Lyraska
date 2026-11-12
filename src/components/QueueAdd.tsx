import { useContext, useRef, type ReactNode } from "react";
import { QueueEndIcon, QueueNextIcon } from "./icons";
import { QueueContext } from "./queueContext";
import type { LibraryTrack } from "../lib/backend";

/**
 * Şarkı satırındaki iki düğme: "Sıradakine ekle" ve "Sıranın sonuna ekle". Satırın üstüne gelince ya
 * da satır seçiliyken görünür (klavye odağı da gösterir); tıklama satırı seçmez, çift tık çalmaz.
 */
export function QueueRowButtons({ track }: { track: LibraryTrack }) {
  const actions = useContext(QueueContext);
  if (!actions) return null;
  const button = (place: "next" | "last", label: string, key: string, icon: ReactNode) => (
    <button
      type="button"
      className="library__enqueue"
      onDoubleClick={(event) => event.stopPropagation()}
      onClick={(event) => {
        event.stopPropagation();
        actions.add([track.path], place);
      }}
      aria-label={`${label}: ${track.title}`}
      title={`${label} (${key})`}
    >
      {icon}
    </button>
  );
  return (
    <>
      {button("next", "Sıradakine ekle", "Q", <QueueNextIcon />)}
      {button("last", "Sıranın sonuna ekle", "Shift+Q", <QueueEndIcon />)}
    </>
  );
}

/**
 * Albüm, sanatçı ve çalma listesi sayfasındaki "Sıraya ekle" menüsü: sayfadaki bütün şarkıları
 * sıradakine ya da sıranın sonuna ekler. Menü "Listeye ekle" gibi açılır; Esc kapatır.
 */
export function QueueAddMenu({ paths, label }: { paths: string[]; label: string }) {
  const actions = useContext(QueueContext);
  const menuRef = useRef<HTMLDetailsElement>(null);
  if (!actions) return null;
  const close = () => {
    if (menuRef.current) menuRef.current.open = false;
  };
  const add = (place: "next" | "last") => {
    close();
    actions.add(paths, place);
  };
  const disabled = paths.length === 0;
  return (
    <span className="playlist-add">
      <details
        className="playlist-add__menu"
        ref={menuRef}
        onKeyDown={(event) => {
          // Esc önce açık menüyü kapatır (sayfayı değil).
          if (event.key === "Escape" && menuRef.current?.open) {
            event.preventDefault();
            event.stopPropagation();
            close();
          }
        }}
      >
        <summary
          className={`hw-button hw-button--small${disabled ? " is-disabled" : ""}`}
          aria-label={label}
          aria-disabled={disabled}
          onClick={(event) => {
            if (disabled) event.preventDefault();
          }}
        >
          + Sıraya ekle
        </summary>
        <div className="album__menu-list playlist-add__list">
          <button type="button" onClick={() => add("next")}>
            Sıradakine ekle
          </button>
          <button type="button" onClick={() => add("last")}>
            Sıranın sonuna ekle
          </button>
        </div>
      </details>
    </span>
  );
}
