import { useCallback, useEffect, useMemo, useRef, useState, type KeyboardEvent } from "react";
import {
  CloseIcon,
  FolderIcon,
  FolderPlusIcon,
  MusicPlusIcon,
  PauseIcon,
  PlayIcon,
  RefreshIcon,
  SearchIcon,
} from "./icons";
import {
  clearAlbumCover,
  clearSongCover,
  errorMessage,
  libraryAlbumTracks,
  libraryArtistTracks,
  pickImage,
  playlistTracks,
  revealTrack,
  setAlbumCover,
  setSongCover,
  type LibraryAlbum,
  type LibraryArtist,
  type LibraryFolder,
  type LibraryTrack,
  type Playlist,
} from "../lib/backend";
import { AlbumArt, AlbumGrid, albumKey } from "./AlbumGrid";
import { AlbumPage } from "./AlbumPage";
import { ArtistGrid } from "./ArtistGrid";
import { ArtistPage, artistAlbums } from "./ArtistPage";
import { SkyView } from "./SkyView";
import { RevealButton } from "./RevealButton";
import { QueueRowButtons } from "./QueueAdd";
import { QueueContext, type QueueActions } from "./queueContext";
import { SongCoverSlot } from "./SongCoverMenu";
import { SongCoverContext, type SongCoverActions } from "./songCoverContext";
import { invalidateAlbumArt, invalidateCover } from "../hooks/useCover";
import { AddToPlaylist } from "./AddToPlaylist";
import { PlaylistGrid, importSummary } from "./PlaylistGrid";
import { PlaylistPage } from "./PlaylistPage";
import { usePlaylists } from "../hooks/usePlaylists";
import { useArtists } from "../hooks/useArtists";
import {
  albumCoverIndex,
  invalidateAlbumCover,
  invalidateSongCover,
  trackCoverRequest,
} from "../lib/albumCovers";
import { useAlbums } from "../hooks/useAlbums";
import { analysisPending, bpmLabel } from "../lib/analysis";
import {
  DEFAULT_SORT,
  keyHue,
  keyText,
  nextSort,
  sortTracks,
  type LibrarySort,
  type SortKey,
} from "../lib/librarySort";
import { formatTime } from "../lib/format";
import { menuSide } from "../lib/menuSide";
import { scrollToRow, visibleRange } from "../lib/virtual";
import type { LibraryControls } from "../hooks/useLibrary";
import type { EnqueueResult, PlayOrder } from "../hooks/usePlayback";
import type { EnqueuePlace } from "../lib/queue";

/** Satır yüksekliği (CSS'teki `--row-height` ile aynı olmalı). */
export const ROW_HEIGHT = 40;

/** DJ görünümü (tonlar Camelot koduyla) tercihinin tarayıcı deposundaki adı. */
const CAMELOT_KEY = "lyraska.library.camelot";

function loadCamelot(): boolean {
  try {
    return window.localStorage.getItem(CAMELOT_KEY) === "1";
  } catch {
    return false;
  }
}

function saveCamelot(value: boolean) {
  try {
    window.localStorage.setItem(CAMELOT_KEY, value ? "1" : "0");
  } catch {
    // Depo kapalıysa tercih yalnızca bu oturumda geçerli olur.
  }
}

const NUMBER = new Intl.NumberFormat("tr-TR");

export interface LibraryPanelProps {
  library: LibraryControls;
  available: boolean;
  /** "Şarkı ekle" penceresinde gösterilecek uzantılar. */
  extensions: string[];
  /** Çalan şarkının yolu (listede vurgulanır). */
  currentPath: string | null;
  playing: boolean;
  onPlay: (track: LibraryTrack, list: LibraryTrack[]) => void;
  /** Albümü çalar (şarkı yolları çalma sırasıyla); `start` yoksa baştan. */
  onPlayPaths: (paths: string[], start?: string, order?: PlayOrder, startIndex?: number) => void;
  /**
   * Şarkıları çalma sırasına ekler ("Sıradakine ekle", "Sıranın sonuna ekle"). Verilmezse
   * sıraya ekleme düğmeleri görünmez.
   */
  onEnqueue?: (paths: string[], place: EnqueuePlace) => EnqueueResult;
}

/**
 * "Sıraya ekle" bildirimi. Tek şarkıda adı yazılır; sıra yoktuysa eklenenlerin çalmaya başladığı
 * söylenir.
 */
export function queueNoticeText(
  paths: string[],
  byPath: Map<string, LibraryTrack>,
  place: EnqueuePlace,
  result: EnqueueResult,
): string {
  const where = place === "next" ? "Sıradakine" : "Sıranın sonuna";
  const what =
    paths.length === 1 ? (byPath.get(paths[0]!)?.title ?? "şarkı") : `${paths.length} şarkı`;
  if (result === "started") return `Sıra boştu: ${what} çalınıyor.`;
  return paths.length === 1 ? `${where} eklendi: ${what}` : `${where} eklendi: ${what}.`;
}

/** Klasör yolunun son parçası ("D:\Müzik\Rock" → "Rock"). */
export function folderName(path: string): string {
  const parts = path.split(/[\\/]+/).filter(Boolean);
  return parts[parts.length - 1] ?? path;
}

/**
 * Kaynakları ayırır: klasörler tek tek gösterilir, tek tek eklenen şarkılar tek grupta toplanır;
 * her şarkı ayrı kutucuk olmaz. Hangisinin tek şarkı olduğunu çekirdek bilir (`single`); henüz
 * taranmamış (şarkısı olmayan) kaynakta uzantıya bakılır.
 */
export function splitSources(
  sources: LibraryFolder[],
  extensions: string[],
): { folders: LibraryFolder[]; files: LibraryFolder[] } {
  const known = new Set(extensions.map((e) => e.toLowerCase()));
  const isFile = (path: string) => {
    const name = folderName(path);
    const dot = name.lastIndexOf(".");
    return dot > 0 && known.has(name.slice(dot + 1).toLowerCase());
  };
  const single = (s: LibraryFolder) => s.single || (s.trackCount === 0 && isFile(s.path));
  return {
    folders: sources.filter((s) => !single(s)),
    files: sources.filter(single),
  };
}

/** Bekleme bunu aşmazsa yer tutucu gösterilmez (kısa yüklemede yanıp sönme olmasın). */
const LOADING_DELAY_MS = 1000;

/** Uzayan yüklemede hareketsiz, soluk kart iskeletleri (animasyon yok: parlama ve hareket güvenli). */
function LoadingGrid({ label }: { label: string }) {
  const [visible, setVisible] = useState(false);
  useEffect(() => {
    const timer = window.setTimeout(() => setVisible(true), LOADING_DELAY_MS);
    return () => window.clearTimeout(timer);
  }, []);
  if (!visible) return null;
  return (
    <div role="status" aria-label={`${label}…`}>
      <ul className="albums library__skeleton" aria-hidden>
        {Array.from({ length: 12 }, (_, i) => (
          <li key={i} className="album">
            <div className="album__cover" />
            <span className="library__skeleton-line" />
          </li>
        ))}
      </ul>
    </div>
  );
}

const VIEW_TITLES = {
  songs: "Şarkılar",
  albums: "Albümler",
  artists: "Sanatçılar",
  sky: "Gökyüzü",
  playlists: "Listeler",
} as const;

type LibraryView = keyof typeof VIEW_TITLES;

/** Kaynakların kısa özeti: "Müzik klasörü · 5 tek şarkı", "3 klasör". */
export function sourcesLabel(folders: LibraryFolder[], files: number): string {
  const parts = [];
  if (folders.length === 1 && folders[0]) parts.push(`${folderName(folders[0].path)} klasörü`);
  else if (folders.length > 1) parts.push(`${NUMBER.format(folders.length)} klasör`);
  if (files > 0) parts.push(`${NUMBER.format(files)} tek şarkı`);
  return parts.join(" · ");
}

/** Kütüphane: arama, klasörler, tarama durumu ve şarkı listesi. */
/** Satırın belge kimliği (`aria-activedescendant` için). */
function rowId(trackId: number): string {
  return `library-row-${trackId}`;
}

export function LibraryPanel({
  library,
  available,
  extensions,
  currentPath,
  playing,
  onPlay,
  onPlayPaths,
  onEnqueue,
}: LibraryPanelProps) {
  const { status, query } = library;
  const [view, setViewState] = useState<LibraryView>("songs");
  // Açık albüm sayfası (Albümler görünümünde); görünüm değişince kapanır.
  const [openAlbum, setOpenAlbum] = useState<LibraryAlbum | null>(null);
  // Açık sanatçı sayfası (Sanatçılar görünümünde) ve oradan açılan albüm sayfası.
  const [openArtist, setOpenArtist] = useState<LibraryArtist | null>(null);
  const [artistAlbum, setArtistAlbum] = useState<LibraryAlbum | null>(null);
  // Açık çalma listesi sayfası (kimliğiyle: ad ve sayılar tazelenen listeden okunur).
  const [openPlaylist, setOpenPlaylist] = useState<number | null>(null);
  const closePages = () => {
    setOpenAlbum(null);
    setOpenArtist(null);
    setArtistAlbum(null);
    setOpenPlaylist(null);
  };
  const setView = (next: LibraryView) => {
    setViewState(next);
    closePages();
  };
  const { albums, error: albumsError } = useAlbums(view === "albums", query, library.refreshKey);
  // Şarkı satırlarındaki küçük kapaklar: albümün ilk şarkısından (albüm listesi sorulmadan).
  const albumIndex = useMemo(() => albumCoverIndex(library.allTracks), [library.allTracks]);
  // Açık albüm sayfasının başlığı tazelenen albüm listesinden (tarama, analiz); albüm aramasız
  // listede artık yoksa sayfa kapanır (aramada yalnızca süzülmüş olabilir).
  const shownAlbum =
    openAlbum && (albums?.find((a) => albumKey(a) === albumKey(openAlbum)) ?? openAlbum);
  if (
    openAlbum &&
    albums &&
    query === "" &&
    !albums.some((a) => albumKey(a) === albumKey(openAlbum))
  ) {
    setOpenAlbum(null);
  }
  const { artists, error: artistsError } = useArtists(
    view === "artists",
    query,
    library.refreshKey,
  );
  // Açık sanatçı sayfasının başlığı da tazelenen listeden; sanatçı aramasız listede artık yoksa
  // sayfa (ve oradan açılan albüm) kapanır.
  const shownArtist =
    openArtist && (artists?.find((a) => a.name === openArtist.name) ?? openArtist);
  // Aramada süzülmüş liste yetmez: sanatçı aramadan bağımsız şarkılarda da yoksa kapanır.
  if (
    openArtist &&
    artists &&
    !artists.some((a) => a.name === openArtist.name) &&
    (query === "" ||
      !library.allTracks.some((t) => (t.albumArtist ?? t.artist) === openArtist.name))
  ) {
    setOpenArtist(null);
    setArtistAlbum(null);
  }
  // Sanatçının albümleri aramadan bağımsız bütün şarkılardan; oradan açılan albümün başlığı da.
  const shownArtistName = shownArtist?.name ?? null;
  const shownArtistAlbums = useMemo(
    () => (shownArtistName === null ? [] : artistAlbums(library.allTracks, shownArtistName)),
    [library.allTracks, shownArtistName],
  );
  // Sanatçı sayfasındaki kapak vurgusu: çalan şarkı aramaya uymasa da bulunur.
  const currentInAll = useMemo(
    () => library.allTracks.find((track) => track.path === currentPath) ?? null,
    [library.allTracks, currentPath],
  );
  const shownArtistAlbum =
    artistAlbum &&
    (shownArtistAlbums.find((a) => albumKey(a) === albumKey(artistAlbum)) ?? artistAlbum);
  const current = useMemo(
    () => library.tracks.find((track) => track.path === currentPath) ?? null,
    [library.tracks, currentPath],
  );
  const playlists = usePlaylists(library.refreshKey);
  const [importNotice, setImportNotice] = useState<string | null>(null);
  // Listeye ekleme liste sayfasının şarkılarını da tazeler.
  const [playlistEdits, setPlaylistEdits] = useState(0);
  const addToPlaylist = async (id: number, paths: string[]) => {
    const added = await playlists.add(id, paths);
    setPlaylistEdits((n) => n + 1);
    return added;
  };
  const shownPlaylist =
    openPlaylist === null
      ? null
      : (playlists.playlists?.find((p) => p.id === openPlaylist) ?? null);
  // Silinen listenin sayfası kapanır.
  if (openPlaylist !== null && playlists.playlists && shownPlaylist === null) {
    setOpenPlaylist(null);
  }
  const addMenu = (label: string) => (paths: string[]) => (
    <AddToPlaylist
      playlists={playlists.playlists}
      paths={paths}
      label={label}
      onAdd={addToPlaylist}
      onCreate={playlists.create}
    />
  );
  const tracksByPath = useMemo(
    () => new Map(library.allTracks.map((track) => [track.path, track])),
    [library.allTracks],
  );
  const [albumError, setAlbumError] = useState<string | null>(null);
  // "Dosya konumunu aç": dosya bulunamazsa (taşındı, disk takılı değil) neden uyarıda yazar.
  const [revealError, setRevealError] = useState<string | null>(null);
  const reveal = useCallback((path: string) => {
    setRevealError(null);
    revealTrack(path).catch((e) => setRevealError(errorMessage(e)));
  }, []);
  // Şarkıya kapak seçme/kaldırma: küçük kapak, çalan şarkının kapağı ve satırların "seçilmiş
  // kapak" bilgisi (liste yeniden sorulur) tazelenir. Hata uyarıda yazar.
  const [songCoverError, setSongCoverError] = useState<string | null>(null);
  const refreshLibrary = library.refresh;
  const songCover = useMemo<SongCoverActions>(() => {
    const apply = (path: string, action: Promise<void>) =>
      action
        .then(() => {
          invalidateSongCover(path);
          invalidateCover(path);
          refreshLibrary();
          setSongCoverError(null);
        })
        .catch((e) => setSongCoverError(errorMessage(e)));
    return {
      choose: (path) => {
        void pickImage()
          .then((image) => (image ? apply(path, setSongCover(path, image)) : undefined))
          .catch((e) => setSongCoverError(errorMessage(e)));
      },
      clear: (path) => void apply(path, clearSongCover(path)),
    };
  }, [refreshLibrary]);
  // "Sıraya ekle": bildirim ekran okuyucuya da okunur (hep sayfada duran `role="status"`); birkaç
  // saniye sonra silinir.
  const [queueNotice, setQueueNotice] = useState("");
  const queueNoticeTimer = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(queueNoticeTimer.current), []);
  // `onEnqueue` her çizimde yeni kimlikle gelir: işlem onu ref'ten okur ki bağlam (ve uzun şarkı
  // listeleri) boşuna yeniden çizilmesin.
  const enqueueRef = useRef(onEnqueue);
  useEffect(() => {
    enqueueRef.current = onEnqueue;
  });
  const hasEnqueue = onEnqueue !== undefined;
  const queueActions = useMemo<QueueActions | null>(() => {
    if (!hasEnqueue) return null;
    return {
      add: (paths, place) => {
        const result = enqueueRef.current?.(paths, place) ?? "none";
        if (result === "none") return;
        // Aynı metin art arda yazılınca da ekran okuyucu duyursun: alan önce boşalır, kısa süre
        // sonra yazılır; sonra birkaç saniye içinde silinir.
        const text = queueNoticeText(paths, tracksByPath, place, result);
        setQueueNotice("");
        window.clearTimeout(queueNoticeTimer.current);
        queueNoticeTimer.current = window.setTimeout(() => {
          setQueueNotice(text);
          queueNoticeTimer.current = window.setTimeout(() => setQueueNotice(""), 5000);
        }, 60);
      },
    };
  }, [hasEnqueue, tracksByPath]);
  // Albüm açılırken ikinci tık (çift tık) albümü ikinci kez başlatmasın.
  const startingAlbum = useRef(false);
  // Kapak seçilince ızgara yeniden çizilsin (kapağın kimliği değişti).
  const [, setCoverRevision] = useState(0);
  const changeCover = (album: LibraryAlbum, path: string | null) => {
    const action = path
      ? setAlbumCover(album.name, album.artist, path)
      : clearAlbumCover(album.name, album.artist);
    void action
      .then(() => {
        invalidateAlbumCover(album.name, album.artist);
        invalidateAlbumArt(album.name, album.artist);
        setCoverRevision((n) => n + 1);
        setAlbumError(null);
      })
      .catch((e) => setAlbumError(errorMessage(e)));
  };
  const chooseCover = (album: LibraryAlbum) => {
    void pickImage()
      .then((path) => {
        if (path) changeCover(album, path);
      })
      .catch((e) => setAlbumError(errorMessage(e)));
  };
  /** Albümü ya da sanatçıyı baştan çalar; ikinci tık (çift tık) ikinci kez başlatmaz. */
  const playGroup = (load: () => Promise<string[]>, name: string) => {
    if (startingAlbum.current) return;
    startingAlbum.current = true;
    void load()
      .then((paths) => {
        setAlbumError(paths.length > 0 ? null : `“${name}” için şarkı bulunamadı.`);
        if (paths.length > 0) onPlayPaths(paths);
      })
      .catch((e) => setAlbumError(errorMessage(e)))
      .finally(() => {
        startingAlbum.current = false;
      });
  };
  const playAlbum = (album: LibraryAlbum) =>
    playGroup(() => libraryAlbumTracks(album.name, album.artist), album.name);
  const playArtist = (artist: LibraryArtist) =>
    playGroup(() => libraryArtistTracks(artist.name), artist.name);
  const playPlaylist = (playlist: Playlist) =>
    playGroup(() => playlistTracks(playlist.id), playlist.name);
  const [sort, setSort] = useState<LibrarySort>(DEFAULT_SORT);
  const [camelot, setCamelot] = useState(loadCamelot);
  const sources = useMemo(
    () => splitSources(status.folders, extensions),
    [status.folders, extensions],
  );
  // Tek tek eklenen şarkılar kaynak listesinde tek satırdır; seçilince liste yalnızca onları gösterir.
  const singles = useMemo(
    () => new Map(sources.files.map((file) => [file.path, file])),
    [sources.files],
  );
  const [singlesView, setSinglesView] = useState(false);
  const onlySingles = singlesView && singles.size > 0;
  // Tek eklenenlerin hepsi çıkarılınca süzgeç kapanır; sonra eklenen şarkı onu kendiliğinden açmaz.
  // (Çizim sırasında düzeltilir: React'in önerdiği türetilmiş durum kalıbı.)
  if (singlesView && singles.size === 0) setSinglesView(false);
  const [confirmRemove, setConfirmRemove] = useState<number | null>(null);
  const tracks = useMemo(() => {
    const sorted = sortTracks(library.tracks, sort);
    return onlySingles ? sorted.filter((track) => singles.has(track.path)) : sorted;
  }, [library.tracks, sort, onlySingles, singles]);
  // Seçim şarkının kimliğiyle tutulur: arka plan analizi listeyi yeniden sıralasa da seçili
  // şarkı aynı kalır (Enter başka şarkıyı çalmaz).
  const [selectedId, setSelectedId] = useState<number | null>(null);
  // Arama sonucu küçülünce seçili şarkı listede olmayabilir: o zaman seçim yok sayılır
  // (Enter olmayan şarkıyı çalmaya kalkmaz, `aria-selected` yanlış satıra düşmez) (ARA-03).
  const selected = useMemo(
    () => (selectedId === null ? -1 : tracks.findIndex((t) => t.id === selectedId)),
    [tracks, selectedId],
  );
  const setSelected = (index: number) => setSelectedId(tracks[index]?.id ?? null);
  const [scrollTop, setScrollTop] = useState(0);
  const [viewport, setViewport] = useState(400);
  const listRef = useRef<HTMLDivElement>(null);
  const sourcesRef = useRef<HTMLDetailsElement>(null);
  const addMenuRef = useRef<HTMLDetailsElement>(null);
  // "Müzik ekle" menüsünün açıldığı yan: başlık dar pencerede alt satıra inince düğme solda kalır, sağa
  // hizalı menü panelin dışına taşıp kesilirdi; açılırken ölçülür.
  const [addMenuSide, setAddMenuSide] = useState<"start" | "end">("end");
  const searchRef = useRef<HTMLInputElement>(null);
  const sectionRef = useRef<HTMLElement>(null);

  // Kısayollar (yalnızca kütüphane görünürken): Ctrl+F / Ctrl+K arama, Ctrl+1–5 görünüm.
  // Rakam tuşları tek başına sahne değiştirir; burada yalnızca Ctrl ile birlikte kullanılır.
  useEffect(() => {
    const onKey = (event: globalThis.KeyboardEvent) => {
      const section = sectionRef.current;
      if (!section || section.closest("[hidden], [inert]")) return;
      if (!(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey) return;
      const key = event.key.toLowerCase();
      if (key === "f" || key === "k") {
        event.preventDefault();
        searchRef.current?.focus();
        searchRef.current?.select();
        return;
      }
      const views = ["songs", "albums", "artists", "sky", "playlists"] as const;
      const view = views[Number(event.key) - 1];
      if (view) {
        event.preventDefault();
        setViewState(view);
        setOpenAlbum(null);
        setOpenArtist(null);
        setArtistAlbum(null);
        setOpenPlaylist(null);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  // Açılır listeler (kaynaklar, müzik ekle) dışına tıklanınca ya da Esc'e basılınca kapanır.
  useEffect(() => {
    const close = (event: Event) => {
      for (const details of [sourcesRef.current, addMenuRef.current]) {
        if (!details?.open) continue;
        // Panel gizliyken (başka sekme, çekmece kapalı) açık kalan liste sessizce kapanır; Esc'i
        // yutmaz.
        if (details.closest("[hidden], [inert]")) {
          details.open = false;
          continue;
        }
        if (event instanceof window.KeyboardEvent) {
          if (event.key !== "Escape") continue;
          event.preventDefault();
        } else if (event.target instanceof Node && details.contains(event.target)) {
          continue;
        }
        details.open = false;
      }
    };
    document.addEventListener("pointerdown", close);
    document.addEventListener("keydown", close, true);
    return () => {
      document.removeEventListener("pointerdown", close);
      document.removeEventListener("keydown", close, true);
    };
  }, []);

  // Albüm sayfası: açılırken ızgaranın kaydırma yeri ve kart hatırlanır, kapanınca ikisi geri gelir
  // (odak karta döner).
  const albumsRef = useRef<HTMLDivElement>(null);
  const albumReturn = useRef<{ key: string; scrollTop: number } | null>(null);
  const showAlbum = (album: LibraryAlbum) => {
    albumReturn.current = { key: albumKey(album), scrollTop: albumsRef.current?.scrollTop ?? 0 };
    setOpenAlbum(album);
  };
  useEffect(() => {
    if (openAlbum !== null && albumsRef.current) albumsRef.current.scrollTop = 0;
  }, [openAlbum]);
  useEffect(() => {
    const back = albumReturn.current;
    if (openAlbum !== null || !back) return;
    const container = albumsRef.current;
    // Arama değiştiyse ızgara yeniden yükleniyordur: liste gelince odak verilir.
    if (container && albums === null) return;
    albumReturn.current = null;
    if (!container) return;
    container.scrollTop = back.scrollTop;
    const card = Array.from(container.querySelectorAll<HTMLElement>(".album__button")).find(
      (button) => button.dataset.album === back.key,
    );
    card?.focus({ preventScroll: true });
  }, [openAlbum, albums]);

  // Esc sırası: önce arama temizlenir (arama kutusu), sonra albüm sayfası kapanır, en son kütüphane
  // (çekmece, pencerede dinler). Belge düzeyinde dinlenir: React'in olaylarından sonra, pencereden
  // önce çalışır; olayı kullanan önceki adım `preventDefault` ile işaretler.
  // Sanatçılarda sıra: sanatçı sayfasından açılan albüm sayfası, sonra sanatçı sayfası.
  const pageOpen = openAlbum !== null || openArtist !== null || openPlaylist !== null;
  const artistAlbumOpen = artistAlbum !== null;
  useEffect(() => {
    if (!pageOpen) return;
    const onKey = (event: globalThis.KeyboardEvent) => {
      if (event.key !== "Escape" || event.defaultPrevented) return;
      const section = sectionRef.current;
      if (!section || section.closest("[hidden], [inert]")) return;
      event.preventDefault();
      if (artistAlbumOpen) {
        setArtistAlbum(null);
      } else {
        setOpenAlbum(null);
        setOpenArtist(null);
        setOpenPlaylist(null);
      }
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [pageOpen, artistAlbumOpen]);

  // Liste sayfası açılınca kaydırma başa döner (ızgarada aşağıdaysa sayfanın başı görünsün).
  const playlistsRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (openPlaylist !== null && playlistsRef.current) playlistsRef.current.scrollTop = 0;
  }, [openPlaylist]);

  // Sanatçı sayfası: albüm sayfasındaki gibi ızgaranın kaydırma yeri ve kart hatırlanır. Oradan
  // açılan albüm sayfası kapanınca sanatçı sayfasının kaydırma yeri geri gelir, odak kapağa döner
  // (sanatçı sayfası albüm açıkken gizli durur: şarkıları yeniden sorulmaz).
  const artistsRef = useRef<HTMLDivElement>(null);
  const artistReturn = useRef<{ name: string; scrollTop: number } | null>(null);
  const artistAlbumReturn = useRef<{ key: string; scrollTop: number } | null>(null);
  const showArtist = (artist: LibraryArtist) => {
    artistReturn.current = { name: artist.name, scrollTop: artistsRef.current?.scrollTop ?? 0 };
    setOpenArtist(artist);
  };
  const showArtistAlbum = (album: LibraryAlbum) => {
    artistAlbumReturn.current = {
      key: albumKey(album),
      scrollTop: artistsRef.current?.scrollTop ?? 0,
    };
    setArtistAlbum(album);
  };
  useEffect(() => {
    if (openArtist !== null && artistsRef.current) artistsRef.current.scrollTop = 0;
  }, [openArtist]);
  useEffect(() => {
    if (artistAlbum !== null && artistsRef.current) artistsRef.current.scrollTop = 0;
  }, [artistAlbum]);
  useEffect(() => {
    const back = artistAlbumReturn.current;
    if (artistAlbum !== null || !back) return;
    artistAlbumReturn.current = null;
    const container = artistsRef.current;
    if (openArtist === null || !container) return;
    container.scrollTop = back.scrollTop;
    const cover = Array.from(container.querySelectorAll<HTMLElement>(".artist-page__album")).find(
      (button) => button.dataset.album === back.key,
    );
    cover?.focus({ preventScroll: true });
  }, [artistAlbum, openArtist]);
  useEffect(() => {
    const back = artistReturn.current;
    if (openArtist !== null || !back) return;
    const container = artistsRef.current;
    // Arama değiştiyse ızgara yeniden yükleniyordur: liste gelince odak verilir.
    if (container && artists === null) return;
    artistReturn.current = null;
    if (!container) return;
    container.scrollTop = back.scrollTop;
    const card = Array.from(container.querySelectorAll<HTMLElement>(".artist__button")).find(
      (button) => button.dataset.artist === back.name,
    );
    card?.focus({ preventScroll: true });
  }, [openArtist, artists]);

  // Liste yüksekliğini izle (pencere boyutu değişince).
  useEffect(() => {
    const element = listRef.current;
    if (!element) return;
    const update = () => setViewport(element.clientHeight || 400);
    update();
    if (typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(update);
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

  const select = (index: number) => {
    const clamped = Math.max(0, Math.min(tracks.length - 1, index));
    setSelected(clamped);
    const element = listRef.current;
    if (!element) return;
    const target = scrollToRow(clamped, element.scrollTop, element.clientHeight, ROW_HEIGHT);
    if (target !== null) element.scrollTop = target;
  };

  const onListKey = (event: KeyboardEvent<HTMLDivElement>) => {
    // Satırdaki bir düğmede (ör. ×) basılan tuş o düğmenindir.
    if (event.target !== event.currentTarget) return;
    if (tracks.length === 0) return;
    const page = Math.max(1, Math.floor(viewport / ROW_HEIGHT) - 1);
    const moves: Record<string, number> = {
      ArrowDown: 1,
      ArrowUp: -1,
      PageDown: page,
      PageUp: -page,
    };
    if (event.key in moves) {
      event.preventDefault();
      select((selected < 0 ? -1 : selected) + moves[event.key]!);
    } else if (event.key === "Home" || event.key === "End") {
      event.preventDefault();
      select(event.key === "Home" ? 0 : tracks.length - 1);
    } else if (
      queueActions &&
      event.key.toLowerCase() === "q" &&
      !(event.ctrlKey || event.metaKey || event.altKey)
    ) {
      // Tuş basılı tutulunca tekrar eklemez.
      if (event.repeat) return;
      // Q: seçili şarkıyı sıradakine ekler, Shift+Q sıranın sonuna.
      const track = tracks[selected];
      if (!track) return;
      event.preventDefault();
      queueActions.add([track.path], event.shiftKey ? "last" : "next");
    } else if (event.key === "Enter") {
      const track = tracks[selected];
      if (!track) return;
      event.preventDefault();
      onPlay(track, tracks);
    }
  };

  const changeSort = (key: SortKey) => {
    setSort((current) => nextSort(current, key));
    setSelected(-1);
  };

  const sortHeader = (key: SortKey, label: string, className?: string, title?: string) => {
    const active = sort.key === key;
    return (
      <span
        role="columnheader"
        className={className}
        aria-sort={active ? (sort.descending ? "descending" : "ascending") : "none"}
      >
        <button
          type="button"
          className={`library__sort${active ? " is-active" : ""}`}
          onClick={() => changeSort(key)}
          title={title ? `${title} · sıralamak için tıklayın` : "Sıralamak için tıklayın"}
        >
          {label}
          {active && <span aria-hidden>{sort.descending ? " ↓" : " ↑"}</span>}
        </button>
      </span>
    );
  };

  /** Menüden seçilen işi yapar ve menüyü kapatır. */
  const runMenu = (menu: { current: HTMLDetailsElement | null }, action: () => void) => {
    if (menu.current) menu.current.open = false;
    action();
  };

  const closeSources = () => {
    if (sourcesRef.current) sourcesRef.current.open = false;
    setConfirmRemove(null);
  };

  const showSingles = (on: boolean) => {
    setSinglesView(on);
    // Tek eklenenler şarkı listesinde süzülür.
    if (on) setView("songs");
    setSelected(-1);
    closeSources();
  };

  const removeButton = (source: LibraryFolder, onRemove?: () => void) => (
    <button
      type="button"
      className="library__remove"
      onDoubleClick={(event) => event.stopPropagation()}
      onClick={(event) => {
        event.stopPropagation();
        if (onRemove) onRemove();
        else void library.removeFolder(source.id);
      }}
      aria-label={`Kütüphaneden çıkar: ${source.path}`}
      title="Kütüphaneden çıkar (dosyalar silinmez)"
    >
      <CloseIcon />
    </button>
  );

  const toggleCamelot = () => {
    setCamelot((value) => {
      saveCamelot(!value);
      return !value;
    });
  };

  const range = visibleRange(scrollTop, viewport, ROW_HEIGHT, tracks.length);
  const scan = status.scan;
  const noFolders = status.folders.length === 0;
  const analyzing = analysisPending(status.analyzed, status.trackCount);
  // Kütüphane açılamadıysa ekleme düğmeleri kapalıdır (çalışmazlar); nedeni uyarıda yazar.
  const usable = available && !library.unavailable;
  // Açılamamış kütüphanede her işlem aynı hatayı verir: bir kez, uyarının içinde gösterilir.
  const problems = [
    ...status.problems,
    ...(library.error && usable ? [library.error] : []),
    ...(revealError ? [revealError] : []),
    ...(songCoverError ? [songCoverError] : []),
  ];

  const panel = (
    <section className="library" aria-label="Kütüphane" ref={sectionRef}>
      <header className="library__header">
        <h2 className="library__title">
          {VIEW_TITLES[view]}
          <span className="library__count">
            {view === "albums"
              ? albums === null
                ? "…"
                : `${NUMBER.format(albums.length)} albüm`
              : view === "artists"
                ? artists === null
                  ? "…"
                  : `${NUMBER.format(artists.length)} sanatçı`
                : view === "playlists"
                  ? playlists.playlists === null
                    ? "…"
                    : `${NUMBER.format(playlists.playlists.length)} liste`
                  : `${NUMBER.format(status.trackCount)} şarkı`}
          </span>
        </h2>
        <div className="library__views" role="group" aria-label="Kütüphane görünümü">
          {(
            [
              ["songs", "Şarkılar"],
              ["albums", "Albümler"],
              ["artists", "Sanatçılar"],
              ["sky", "Gökyüzü"],
              ["playlists", "Listeler"],
            ] as const
          ).map(([id, label], index) => (
            <button
              key={id}
              type="button"
              title={`${label} (Ctrl+${index + 1})`}
              aria-pressed={view === id}
              className={`library__view${view === id ? " is-on" : ""}`}
              onClick={() => setView(id)}
            >
              {label}
            </button>
          ))}
        </div>
        {status.folders.length > 0 && (
          <details
            className="library__sources"
            ref={sourcesRef}
            onToggle={(event) => {
              if (!event.currentTarget.open) setConfirmRemove(null);
            }}
          >
            <summary title="Kütüphaneye eklenen klasörler ve şarkılar">
              <FolderIcon />
              {sourcesLabel(sources.folders, sources.files.length)}
            </summary>
            <div className="library__sources-menu" aria-label="Eklenen klasörler ve şarkılar">
              {sources.folders.length > 0 && (
                <ul>
                  {sources.folders.map((folder) => (
                    <li key={folder.id} className="library__source">
                      <span className="library__source-text">
                        <span className="library__source-name">{folderName(folder.path)}</span>
                        <span className="library__source-path">{folder.path}</span>
                      </span>
                      <span className="library__source-count">
                        {NUMBER.format(folder.trackCount)}
                      </span>
                      {confirmRemove === folder.id ? (
                        <span className="library__confirm">
                          Kaldırılsın mı?
                          <button
                            type="button"
                            onClick={() => {
                              setConfirmRemove(null);
                              void library.removeFolder(folder.id);
                            }}
                          >
                            Evet
                          </button>
                          <button type="button" onClick={() => setConfirmRemove(null)}>
                            Vazgeç
                          </button>
                        </span>
                      ) : (
                        removeButton(folder, () => setConfirmRemove(folder.id))
                      )}
                    </li>
                  ))}
                </ul>
              )}
              {sources.files.length > 0 && (
                <button
                  type="button"
                  className="library__source library__source--singles"
                  onClick={() => showSingles(true)}
                >
                  <span className="library__source-text">
                    <span className="library__source-name">Tek tek eklenenler</span>
                    <span className="library__source-path">
                      {NUMBER.format(sources.files.length)} şarkı · listede göster
                    </span>
                  </span>
                  <span aria-hidden>→</span>
                </button>
              )}
              <button
                type="button"
                className="library__source library__source--action"
                onClick={() => {
                  closeSources();
                  void library.rescan();
                }}
                disabled={!usable || scan.scanning}
                aria-label="Kütüphaneyi yeniden tara"
              >
                <RefreshIcon />
                <span className="library__source-text">
                  <span className="library__source-name">
                    {scan.scanning ? "Taranıyor…" : "Şimdi yeniden tara"}
                  </span>
                  <span className="library__source-path">
                    Değişen, eklenen ve silinen şarkıları bulur
                  </span>
                </span>
              </button>
            </div>
          </details>
        )}
        {view === "songs" &&
          addMenu(
            tracks[selected]
              ? `Seçili şarkıyı listeye ekle: ${tracks[selected].title}`
              : "Listeye eklemek için önce bir şarkı seçin",
          )(tracks[selected] ? [tracks[selected].path] : [])}
        {view === "songs" && (
          <button
            type="button"
            className={`hw-button hw-button--small library__toggle${camelot ? " is-on" : ""}`}
            aria-pressed={camelot}
            onClick={toggleCamelot}
            title="DJ görünümü: tonlar Camelot koduyla yazılır (ör. 8A = La minör)"
          >
            DJ görünümü
          </button>
        )}
        <label className="library__search">
          <SearchIcon />
          <input
            ref={searchRef}
            type="search"
            value={query}
            onChange={(e) => library.setQuery(e.target.value)}
            onKeyDown={(e) => {
              // İlk Esc aramayı temizler, ikincisi (kutu boşken) kütüphaneyi kapatır.
              if (e.key === "Escape" && query) {
                e.preventDefault();
                library.setQuery("");
              } else if (e.key === "Escape") {
                e.currentTarget.blur();
              }
            }}
            placeholder="Ara: şarkı, sanatçı, albüm (Ctrl+F)"
            aria-label="Kütüphanede ara"
            disabled={!usable || noFolders}
            spellCheck={false}
          />
          {onlySingles && (
            <button
              type="button"
              className="library__filter"
              onClick={() => showSingles(false)}
              title="Bütün şarkıları göster"
            >
              Kaynak: tek eklenenler
              <CloseIcon />
            </button>
          )}
        </label>
        <details
          className="library__add-menu"
          ref={addMenuRef}
          onToggle={(event) => {
            const menu = event.currentTarget;
            if (!menu.open) return;
            const anchor = menu.querySelector("summary")?.getBoundingClientRect();
            const list = menu.querySelector(".library__menu-list")?.getBoundingClientRect();
            const bounds = (menu.closest(".library") ?? document.body).getBoundingClientRect();
            if (anchor && list) setAddMenuSide(menuSide(anchor, list.width, bounds));
          }}
        >
          <summary className="hw-button hw-button--small library__add" title="Müzik ekle">
            <FolderPlusIcon />
            <span>Müzik ekle</span>
            <span aria-hidden className="library__caret">
              ▾
            </span>
          </summary>
          <div className={`library__menu-list${addMenuSide === "start" ? " is-start" : ""}`}>
            <button
              type="button"
              onClick={() => runMenu(addMenuRef, () => void library.addFolder())}
              disabled={!usable}
              aria-label="Klasör ekle"
            >
              <FolderPlusIcon />
              <span>
                Klasör ekle…
                <small>Önerilen: klasördeki şarkılar ve sonradan eklenenler</small>
              </span>
            </button>
            <button
              type="button"
              onClick={() => runMenu(addMenuRef, () => void library.addFiles(extensions))}
              disabled={!usable}
              aria-label="Şarkı ekle"
            >
              <MusicPlusIcon />
              <span>
                Tek tek şarkı ekle…
                <small>Birden fazla şarkı seçebilirsiniz</small>
              </span>
            </button>
            <p className="library__menu-note">
              Şarkıları ya da klasörleri pencereye sürükleyip de bırakabilirsiniz.
            </p>
          </div>
        </details>
      </header>

      <p className="library__queue-notice" role="status">
        {queueNotice}
      </p>

      {library.unavailable && (
        <div className="section-error library__unavailable" role="alert">
          <p className="section-error__title">Kütüphane açılamadı</p>
          <p className="section-error__text">
            Müzik dosyalarınıza bir şey olmadı: yalnızca Lyraska'nın şarkı listesini tuttuğu
            kütüphane dosyası okunamadı. Bu yüzden şimdilik şarkı eklenemiyor. Programı kapatıp
            yeniden açın; düzelmezse Ayarlar &gt; Hata günlüğü dosyasını bir hata kaydına ekleyin.
          </p>
          <p className="library__problem library__reason">Neden: {library.unavailable}</p>
        </div>
      )}

      {(scan.scanning || analyzing || problems.length > 0) && (
        <div className="library__notice" role="status">
          {scan.scanning && (
            <span>
              Taranıyor: {NUMBER.format(scan.processed)} / {NUMBER.format(scan.found)} dosya
              {scan.current ? ` · ${folderName(scan.current)}` : ""}
            </span>
          )}
          {!scan.scanning && analyzing && (
            <span title="Şarkılar arka planda, çalan şarkıyı yavaşlatmadan analiz ediliyor (tempo, ölçü, bölümler, drop). Biten şarkı bir daha analiz edilmez.">
              Şarkı haritası: {NUMBER.format(status.analyzed)} / {NUMBER.format(status.trackCount)}{" "}
              şarkı analiz edildi
            </span>
          )}
          {problems.map((problem) => {
            // Şarkılarının çoğu bulunamayan kaynak: disk takılı değilse beklenir; şarkılar
            // gerçekten silindiyse kullanıcı çıkarır.
            const missing = status.suspicious?.find((s) => s.message === problem);
            return (
              <span key={problem} className="library__problem">
                {problem}
                {missing && (
                  <button
                    type="button"
                    className="hw-button hw-button--small library__problem-action"
                    onClick={() => void library.removeMissing(missing.folderId)}
                    aria-label={`Bulunamayan ${NUMBER.format(missing.missing)} şarkıyı kütüphaneden çıkar: ${missing.path}`}
                    title="Şarkılar gerçekten silindiyse kütüphaneden çıkarır (dosyalara dokunulmaz). Disk yalnızca takılı değilse çıkarmayın: geri takınca yeniden taramak gerekir."
                  >
                    Yine de çıkar
                  </button>
                )}
              </span>
            );
          })}
        </div>
      )}

      {library.unavailable ? null : noFolders ? (
        <div className="library__empty">
          <p className="library__empty-title">Müziğinizi ekleyin</p>
          <p>
            <strong>Klasör ekle:</strong> klasördeki (alt klasörler dahil) bütün şarkılar eklenir.
            Bu pencerede şarkılar görünmez; klasörün içine girip "Klasör seç"e basmanız yeterli.
          </p>
          <p>
            <strong>Şarkı ekle:</strong> şarkıları (ör. mp3) tek tek ya da birkaçını birden seçip
            eklersiniz. Şarkıları ya da klasörleri bu pencereye sürükleyip de bırakabilirsiniz.
            Dosyalarınız yerinden oynamaz, internet gerekmez.
          </p>
          <div className="library__empty-actions">
            <button
              type="button"
              className="hw-button hw-button--primary"
              onClick={() => void library.addFolder()}
              disabled={!available}
            >
              <FolderPlusIcon />
              <span>Klasör ekle</span>
            </button>
            <button
              type="button"
              className="hw-button hw-button--primary"
              onClick={() => void library.addFiles(extensions)}
              disabled={!available}
            >
              <MusicPlusIcon />
              <span>Şarkı ekle</span>
            </button>
          </div>
        </div>
      ) : (
        <>
          {view === "sky" && (
            <SkyView
              tracks={tracks}
              currentPath={currentPath}
              onPlay={(track) => onPlay(track, tracks)}
            />
          )}
          {view === "artists" && (
            <div className="library__albums" ref={artistsRef}>
              {artistsError || albumError ? (
                <p className="library__problem" role="alert">
                  {artistsError ?? albumError}
                </p>
              ) : null}
              {shownArtist !== null ? (
                <>
                  <div hidden={shownArtistAlbum !== null}>
                    <ArtistPage
                      onReveal={reveal}
                      key={shownArtist.name}
                      artist={shownArtist}
                      albums={shownArtistAlbums}
                      tracks={library.allTracks}
                      refreshKey={library.refreshKey}
                      current={currentInAll}
                      currentPath={currentPath}
                      playing={playing}
                      camelot={camelot}
                      onBack={() => {
                        setOpenArtist(null);
                        setArtistAlbum(null);
                      }}
                      onOpenAlbum={showArtistAlbum}
                      onPlay={(paths, start, order) => onPlayPaths(paths, start, order)}
                      addToPlaylist={addMenu("Sanatçıyı listeye ekle")}
                    />
                  </div>
                  {shownArtistAlbum !== null && (
                    <AlbumPage
                      onReveal={reveal}
                      key={albumKey(shownArtistAlbum)}
                      album={shownArtistAlbum}
                      tracks={library.allTracks}
                      refreshKey={library.refreshKey}
                      currentPath={currentPath}
                      playing={playing}
                      camelot={camelot}
                      onBack={() => setArtistAlbum(null)}
                      backText={`← ${shownArtist.name}`}
                      backLabel={`${shownArtist.name} sayfasına dön`}
                      onPlay={(paths, start, order) => onPlayPaths(paths, start, order)}
                      onChooseCover={() => chooseCover(shownArtistAlbum)}
                      onClearCover={() => changeCover(shownArtistAlbum, null)}
                      addToPlaylist={addMenu("Albümü listeye ekle")}
                    />
                  )}
                </>
              ) : artists === null ? (
                <LoadingGrid label="Sanatçılar yükleniyor" />
              ) : artists.length === 0 ? (
                <p className="library__none">
                  {query ? `“${query}” için sanatçı yok.` : "Sanatçı etiketi olan şarkı yok."}
                </p>
              ) : (
                <ArtistGrid
                  artists={artists}
                  current={current}
                  onOpen={showArtist}
                  onPlay={playArtist}
                />
              )}
            </div>
          )}
          {view === "playlists" && (
            <div className="library__albums" ref={playlistsRef}>
              {playlists.error || albumError ? (
                <p className="library__problem" role="alert">
                  {playlists.error ?? albumError}
                </p>
              ) : null}
              {shownPlaylist !== null ? (
                <PlaylistPage
                  onReveal={reveal}
                  key={shownPlaylist.id}
                  playlist={shownPlaylist}
                  tracks={library.allTracks}
                  byPath={tracksByPath}
                  coverIndex={albumIndex}
                  coverRevision={playlists.coverRevision}
                  refreshKey={`${library.refreshKey}:${playlistEdits}`}
                  currentPath={currentPath}
                  playing={playing}
                  camelot={camelot}
                  onBack={() => setOpenPlaylist(null)}
                  onPlay={(paths, start, order, startIndex) =>
                    onPlayPaths(paths, start, order, startIndex)
                  }
                  onRename={(name) => playlists.rename(shownPlaylist.id, name)}
                  onDelete={() => {
                    setOpenPlaylist(null);
                    void playlists.remove(shownPlaylist.id);
                  }}
                  onChooseCover={() => void playlists.chooseCover(shownPlaylist.id)}
                  onClearCover={() => void playlists.clearCover(shownPlaylist.id)}
                  onExport={() => playlists.exportList(shownPlaylist.id)}
                  onChanged={playlists.refresh}
                />
              ) : playlists.playlists === null ? (
                <LoadingGrid label="Çalma listeleri yükleniyor" />
              ) : (
                <PlaylistGrid
                  playlists={playlists.playlists}
                  byPath={tracksByPath}
                  coverIndex={albumIndex}
                  coverRevision={playlists.coverRevision}
                  onOpen={(playlist) => setOpenPlaylist(playlist.id)}
                  onPlay={playPlaylist}
                  onCreate={playlists.create}
                  onImport={() =>
                    void playlists.importList().then((result) => {
                      if (result) setImportNotice(importSummary(result));
                    })
                  }
                />
              )}
              {importNotice && shownPlaylist === null && (
                <p className="library__note" role="status">
                  {importNotice}
                </p>
              )}
            </div>
          )}
          {view === "albums" && (
            <div className="library__albums" ref={albumsRef}>
              {albumsError || albumError ? (
                <p className="library__problem" role="alert">
                  {albumsError ?? albumError}
                </p>
              ) : null}
              {shownAlbum !== null ? (
                <AlbumPage
                  onReveal={reveal}
                  key={albumKey(shownAlbum)}
                  album={shownAlbum}
                  tracks={library.allTracks}
                  refreshKey={library.refreshKey}
                  currentPath={currentPath}
                  playing={playing}
                  camelot={camelot}
                  onBack={() => setOpenAlbum(null)}
                  onPlay={(paths, start, order) => onPlayPaths(paths, start, order)}
                  onChooseCover={() => chooseCover(shownAlbum)}
                  onClearCover={() => changeCover(shownAlbum, null)}
                  addToPlaylist={addMenu("Albümü listeye ekle")}
                />
              ) : albums === null ? (
                <LoadingGrid label="Albümler yükleniyor" />
              ) : albums.length === 0 ? (
                <p className="library__none">
                  {query ? `“${query}” için albüm yok.` : "Albüm etiketi olan şarkı yok."}
                </p>
              ) : (
                <AlbumGrid
                  albums={albums}
                  current={current}
                  onOpen={showAlbum}
                  onPlay={playAlbum}
                  onChooseCover={chooseCover}
                  onClearCover={(album) => changeCover(album, null)}
                />
              )}
            </div>
          )}
          <div
            className={`library__table${camelot ? " is-dj" : ""}`}
            role="grid"
            aria-rowcount={tracks.length}
            hidden={view !== "songs"}
          >
            <div
              className={`library__row library__row--head${onlySingles ? " library__row--removable" : ""}`}
              role="row"
            >
              <span role="columnheader">#</span>
              {sortHeader("title", "Başlık")}
              {sortHeader("artist", "Sanatçı", undefined, "Sanatçı, albüm ve parça sırasıyla")}
              {sortHeader("album", "Albüm", "library__album")}
              {sortHeader("bpm", "BPM", "library__time library__bpm", "Tempo (vuruş/dakika)")}
              {sortHeader(
                "key",
                "Ton",
                "library__key",
                "Ton; Camelot çarkının sırasıyla dizilir, uyumlu tonlar yan yana gelir",
              )}
              {sortHeader("duration", "Süre", "library__time")}
              {onlySingles && <span role="columnheader" aria-label="Çıkar" />}
            </div>
            <div
              ref={listRef}
              className="library__list"
              tabIndex={0}
              onScroll={(e) => setScrollTop(e.currentTarget.scrollTop)}
              onKeyDown={onListKey}
              aria-label="Şarkılar"
              aria-activedescendant={
                selected >= 0 && tracks[selected] ? rowId(tracks[selected].id) : undefined
              }
            >
              {tracks.length === 0 ? (
                <p className="library__none">
                  {query
                    ? `“${query}” için sonuç yok.`
                    : scan.scanning
                      ? "Taranıyor…"
                      : "Şarkı yok."}
                </p>
              ) : (
                <div style={{ height: tracks.length * ROW_HEIGHT, position: "relative" }}>
                  {tracks.slice(range.start, range.end).map((track, offset) => {
                    const index = range.start + offset;
                    const isCurrent = track.path === currentPath;
                    const hue = keyHue(track.key);
                    const single = onlySingles ? singles.get(track.path) : undefined;
                    return (
                      <div
                        key={track.id}
                        id={rowId(track.id)}
                        role="row"
                        aria-rowindex={index + 1}
                        aria-selected={index === selected}
                        className={`library__row${onlySingles ? " library__row--removable" : ""}${isCurrent ? " is-current" : ""}${index === selected ? " is-selected" : ""}`}
                        style={{ transform: `translateY(${index * ROW_HEIGHT}px)` }}
                        onClick={() => setSelected(index)}
                        onDoubleClick={() => onPlay(track, tracks)}
                        title={track.path}
                      >
                        <span className="library__no" role="gridcell">
                          {isCurrent ? playing ? <PlayIcon /> : <PauseIcon /> : index + 1}
                        </span>
                        <span className="library__cell library__title-cell" role="gridcell">
                          <AlbumArt
                            request={trackCoverRequest(track, albumIndex)}
                            className="library__thumb"
                          />
                          <span className="library__title-text">{track.title}</span>
                          <RevealButton title={track.title} onReveal={() => reveal(track.path)} />
                          <SongCoverSlot track={track} />
                          <QueueRowButtons track={track} />
                        </span>
                        <span className="library__cell library__muted" role="gridcell">
                          {track.artist ?? "—"}
                        </span>
                        <span
                          className="library__cell library__muted library__album"
                          role="gridcell"
                        >
                          {track.album ?? "—"}
                        </span>
                        <span
                          className="library__time library__bpm"
                          role="gridcell"
                          title={track.analyzed ? undefined : "Analiz bekliyor"}
                        >
                          {bpmLabel(track)}
                        </span>
                        <span
                          className="library__key"
                          role="gridcell"
                          title={track.analyzed ? undefined : "Analiz bekliyor"}
                        >
                          {hue !== null && (
                            <i
                              className="library__key-dot"
                              style={{ background: `var(--key-${hue})` }}
                              aria-hidden
                            />
                          )}
                          {keyText(track, camelot)}
                        </span>
                        <span className="library__time" role="gridcell">
                          {track.durationSecs ? formatTime(track.durationSecs) : ""}
                        </span>
                        {onlySingles && (
                          <span role="gridcell">{single && removeButton(single)}</span>
                        )}
                      </div>
                    );
                  })}
                </div>
              )}
            </div>
          </div>
        </>
      )}
    </section>
  );
  // Şarkı satırlarının kapak menüsü (şarkılar, albüm, sanatçı ve liste sayfaları) işlemleri buradan alır.
  return (
    <QueueContext.Provider value={queueActions}>
      <SongCoverContext.Provider value={songCover}>{panel}</SongCoverContext.Provider>
    </QueueContext.Provider>
  );
}
