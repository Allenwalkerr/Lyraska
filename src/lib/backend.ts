import { invoke, isTauri } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { previewEqState } from "./eq";
import { LISTENING_CLEARED_EVENT } from "./listeningEvents";
import type { AbxChoice } from "./bindings/AbxChoice";
import type { AbxResult } from "./bindings/AbxResult";
import type { AbxSource } from "./bindings/AbxSource";
import type { AbxStatus } from "./bindings/AbxStatus";
import type { Annotation } from "./bindings/Annotation";
import type { AppInfo } from "./bindings/AppInfo";
import type { AutoVerdict } from "./bindings/AutoVerdict";
import type { ComparisonKind } from "./bindings/ComparisonKind";
import type { CrossfadeAbxOverview } from "./bindings/CrossfadeAbxOverview";
import type { CrossfadeAbxStatus } from "./bindings/CrossfadeAbxStatus";
import type { CrossfadeSummary } from "./bindings/CrossfadeSummary";
import type { KindProgress } from "./bindings/KindProgress";
import type { KindSummary } from "./bindings/KindSummary";
import type { PairCheck } from "./bindings/PairCheck";
import type { PairLabel } from "./bindings/PairLabel";
import type { Threshold } from "./bindings/Threshold";
import type { BackupCreated } from "./bindings/BackupCreated";
import type { BackupSummary } from "./bindings/BackupSummary";
import type { BeatEvaluation } from "./bindings/BeatEvaluation";
import type { BeatFrame } from "./bindings/BeatFrame";
import type { ButterchurnPreset } from "./bindings/ButterchurnPreset";
import type { ButterchurnShape } from "./bindings/ButterchurnShape";
import type { ButterchurnWave } from "./bindings/ButterchurnWave";
import type { CalibrationTrack } from "./bindings/CalibrationTrack";
import type { CrossfeedPreset } from "./bindings/CrossfeedPreset";
import type { CrossfeedSettings } from "./bindings/CrossfeedSettings";
import type { CrossfeedState } from "./bindings/CrossfeedState";
import type { DesignMethod } from "./bindings/DesignMethod";
import type { DirectorFrame } from "./bindings/DirectorFrame";
import type { DropOutcome } from "./bindings/DropOutcome";
import type { DrumKind } from "./bindings/DrumKind";
import type { EqSettings } from "./bindings/EqSettings";
import type { EqState } from "./bindings/EqState";
import type { HeadphoneFilter } from "./bindings/HeadphoneFilter";
import type { HeadphonePackageInfo } from "./bindings/HeadphonePackageInfo";
import type { HeadphonePreset } from "./bindings/HeadphonePreset";
import type { HeadphoneSearchResult } from "./bindings/HeadphoneSearchResult";
import type { HeadphoneProfile } from "./bindings/HeadphoneProfile";
import type { HeadphoneState } from "./bindings/HeadphoneState";
import type { ImportedMapStatus } from "./bindings/ImportedMapStatus";
import type { MapSource } from "./bindings/MapSource";
import type { FilterKind } from "./bindings/FilterKind";
import type { ParametricBand } from "./bindings/ParametricBand";
import type { ParametricSettings } from "./bindings/ParametricSettings";
import type { ParametricState } from "./bindings/ParametricState";
import type { KeyMap } from "./bindings/KeyMap";
import type { KeyRelation } from "./bindings/KeyRelation";
import type { ListenSource } from "./bindings/ListenSource";
import type { OpenIntent } from "./bindings/OpenIntent";
import type { DjCurve } from "./bindings/DjCurve";
import type { DjLock } from "./bindings/DjLock";
import type { DjRequest } from "./bindings/DjRequest";
import type { DjSet } from "./bindings/DjSet";
import type { DjStep } from "./bindings/DjStep";
import type { DjStepRef } from "./bindings/DjStepRef";
import type { LibraryFolder } from "./bindings/LibraryFolder";
import type { LibraryStatus } from "./bindings/LibraryStatus";
import type { LibraryAlbum } from "./bindings/LibraryAlbum";
import type { LibraryArtist } from "./bindings/LibraryArtist";
import type { LibraryTrack } from "./bindings/LibraryTrack";
import type { Playlist } from "./bindings/Playlist";
import type { PlaylistImport } from "./bindings/PlaylistImport";
import { parseMediaPayload } from "./mediaKeys";
import type { RestoredSession } from "./bindings/RestoredSession";
import type { SavedSession } from "./bindings/SavedSession";
import type { RestoreReport } from "./bindings/RestoreReport";
import type { LyricLine } from "./bindings/LyricLine";
import type { LyricWord } from "./bindings/LyricWord";
import type { Lyrics } from "./bindings/Lyrics";
import type { LyricsSource } from "./bindings/LyricsSource";
import type { LyricsText } from "./bindings/LyricsText";
import type { MarkedKey } from "./bindings/MarkedKey";
import type { MilkdropEntry } from "./bindings/MilkdropEntry";
import type { MilkdropFolder } from "./bindings/MilkdropFolder";
import type { MilkdropPreset } from "./bindings/MilkdropPreset";
import type { MusicalKey } from "./bindings/MusicalKey";
import type { LoudnessScope } from "./bindings/LoudnessScope";
import type { OnlineLyrics } from "./bindings/OnlineLyrics";
import type { PlaybackOptions } from "./bindings/PlaybackOptions";
import type { PlaybackState } from "./bindings/PlaybackState";
import type { PlaybackStatus } from "./bindings/PlaybackStatus";
import type { ScanProgress } from "./bindings/ScanProgress";
import type { SignalPath } from "./bindings/SignalPath";
import type { SongMap } from "./bindings/SongMap";
import type { TrackInfo } from "./bindings/TrackInfo";
import type { VisualFrame } from "./bindings/VisualFrame";

// Rust → arayüz veri tipleri Rust tanımlarından üretilir (ts-rs: `cd src-tauri && cargo test`,
// çıktı `./bindings/`). Elle yazılmaz; CI üretilenin depodakiyle aynı olduğunu denetler.
export type {
  BackupCreated,
  BackupSummary,
  RestoreReport,
  ListenSource,
  OpenIntent,
  AbxChoice,
  AbxResult,
  AbxSource,
  AbxStatus,
  ComparisonKind,
  CrossfadeAbxOverview,
  CrossfadeAbxStatus,
  CrossfadeSummary,
  KindProgress,
  KindSummary,
  PairCheck,
  PairLabel,
  Threshold,
  Annotation,
  AppInfo,
  AutoVerdict,
  BeatEvaluation,
  BeatFrame,
  ButterchurnPreset,
  ButterchurnShape,
  ButterchurnWave,
  CalibrationTrack,
  CrossfeedPreset,
  CrossfeedSettings,
  CrossfeedState,
  DesignMethod,
  DirectorFrame,
  DropOutcome,
  DrumKind,
  EqSettings,
  EqState,
  HeadphoneFilter,
  HeadphonePackageInfo,
  HeadphonePreset,
  HeadphoneSearchResult,
  HeadphoneProfile,
  HeadphoneState,
  ImportedMapStatus,
  MapSource,
  FilterKind,
  ParametricBand,
  ParametricSettings,
  ParametricState,
  KeyMap,
  KeyRelation,
  LibraryFolder,
  LibraryStatus,
  DjCurve,
  DjLock,
  DjRequest,
  DjSet,
  DjStep,
  DjStepRef,
  LibraryAlbum,
  LibraryArtist,
  LibraryTrack,
  Playlist,
  PlaylistImport,
  RestoredSession,
  SavedSession,
  LyricLine,
  LyricWord,
  Lyrics,
  LyricsSource,
  LyricsText,
  MarkedKey,
  MilkdropEntry,
  MilkdropFolder,
  MilkdropPreset,
  MusicalKey,
  LoudnessScope,
  OnlineLyrics,
  PlaybackOptions,
  PlaybackState,
  PlaybackStatus,
  ScanProgress,
  SignalPath,
  SongMap,
  TrackInfo,
  VisualFrame,
};

/** Şarkının içindeki kapak resmi (`data:` adresi); yoksa ya da tarayıcı önizlemesinde `null`. */
export async function getTrackCover(path: string): Promise<string | null> {
  if (!isTauri()) return null;
  return invoke<string | null>("track_cover", { path });
}

/**
 * Şarkının sözleri: kullanıcının Lyraska'da düzenlediği, yoksa yanındaki `.lrc` dosyası ya da şarkıya
 * gömülü sözler; yoksa ya da tarayıcı önizlemesinde `null`. Sözler yalnızca kullanıcıdan gelir.
 */
export async function getTrackLyrics(path: string): Promise<Lyrics | null> {
  if (!isTauri()) return null;
  return invoke<Lyrics | null>("track_lyrics", { path });
}

/** Düzenlemek için sözlerin ham metni (LRC ya da düz metin) ve kaynağı; yoksa `null`. */
export async function getTrackLyricsText(path: string): Promise<LyricsText | null> {
  if (!isTauri()) return null;
  return invoke<LyricsText | null>("track_lyrics_text", { path });
}

/**
 * Düzenlenen sözleri Lyraska'nın klasöründe saklar (müzik dosyasına dokunulmaz); boş metin kaydı
 * siler.
 */
export function saveTrackLyrics(path: string, text: string): Promise<void> {
  return invoke<void>("track_lyrics_save", { path, text });
}

/** Düzenlenmiş sözleri siler: şarkının kendi sözlerine dönülür. */
export function clearTrackLyrics(path: string): Promise<void> {
  return invoke<void>("track_lyrics_clear", { path });
}

/**
 * Şarkının sözünü internette (LRCLIB) arar: programın ağa çıktığı tek yer, yalnızca kullanıcı düğmeye
 * basınca (proje sahibinin kararı, 7 Kasım 2026). Giden: sanatçı ve şarkı adı (etiket yoksa temizlenmiş
 * dosya adı) ve bağlantının kendi bilgileri (IP adresi, program sürümünü söyleyen User-Agent); ayrıntı
 * `library/lyrics_online.rs`. Arama çekirdekte yapılır (arayüz ağa çıkmaz). Bulunan kaydedilmez: taslağa
 * konur, kullanıcı doğruysa kaydeder.
 */
export function searchTrackLyricsOnline(path: string): Promise<OnlineLyrics> {
  return invoke<OnlineLyrics>("track_lyrics_search_online", { path });
}

/** Söz paketi (sözleri şarkının sesine oturtan model) kurulu mu? */
export async function isLyricsPackageInstalled(): Promise<boolean> {
  if (!isTauri()) return false;
  return invoke<boolean>("lyrics_package_installed");
}

/**
 * Kullanıcının indirip seçtiği dosyayı söz paketi olarak kurar (boyutu ve özeti denetlenir; seçilen
 * dosyaya dokunulmaz). Dosya paket değilse hata metniyle reddedilir.
 */
export function installLyricsPackage(path: string): Promise<void> {
  return invoke<void>("lyrics_package_install", { path });
}

/** Ton paketi (tonu madmom'un ağıyla bulan yerel model) kurulu ve çalışıyor mu? */
export async function isKeyPackageInstalled(): Promise<boolean> {
  if (!isTauri()) return false;
  return invoke<boolean>("key_package_installed");
}

/**
 * Kullanıcının seçtiği dosyayı ton paketi olarak kurar (boyutu ve özeti denetlenir; seçilen dosyaya
 * dokunulmaz). Dosya paket değilse hata metniyle reddedilir. Kütüphanenin tonları arka planda yeniden
 * hesaplanır.
 */
export function installKeyPackage(path: string): Promise<void> {
  return invoke<void>("key_package_install", { path });
}

/** Ton paketini kaldırır; ton yeniden programın kendi yoluyla bulunur. */
export function uninstallKeyPackage(): Promise<void> {
  return invoke<void>("key_package_uninstall");
}

/** Davul paketi (bas davul, trampet ve hi-hat vuruşlarını ADTOF'un ağıyla bulan yerel model) kurulu ve çalışıyor mu? */
export async function isDrumPackageInstalled(): Promise<boolean> {
  if (!isTauri()) return false;
  return invoke<boolean>("drum_package_installed");
}

/**
 * Kullanıcının seçtiği dosyayı davul paketi olarak kurar (boyutu ve özeti denetlenir; seçilen dosyaya
 * dokunulmaz). Dosya paket değilse hata metniyle reddedilir. Kütüphanenin davul vuruşları arka planda hesaplanır.
 */
export function installDrumPackage(path: string): Promise<void> {
  return invoke<void>("drum_package_install", { path });
}

/** Davul paketini ve saklanan davul vuruşlarını kaldırır. */
export function uninstallDrumPackage(): Promise<void> {
  return invoke<void>("drum_package_uninstall");
}

/** Çalan şarkının yapısı; analiz bitmediyse `null`. */
export async function getSongMap(): Promise<SongMap | null> {
  if (!isTauri()) return null;
  return invoke<SongMap | null>("song_map");
}

/** Çalan şarkının tonu ve tonu farklı bölümleri; ton analizi bitmediyse `null`. */
export async function getSongKey(): Promise<KeyMap | null> {
  if (!isTauri()) return null;
  return invoke<KeyMap | null>("song_key");
}

export const EMPTY_LIBRARY: LibraryStatus = {
  folders: [],
  trackCount: 0,
  analyzed: 0,
  scan: { scanning: false, found: 0, processed: 0, current: null },
  problems: [],
};

export const IDLE_STATUS: PlaybackStatus = {
  state: "idle",
  track: null,
  positionSecs: 0,
  underruns: 0,
  error: null,
  bpm: null,
  output: null,
};

/** Tarayıcıda (Tauri dışında) geliştirme yaparken kullanılan yedek bilgi. */
export const BROWSER_FALLBACK: AppInfo = {
  name: "Lyraska",
  version: __APP_VERSION__,
  commit: "tarayıcı",
  phase: "Test sürümü",
  audioEngine: "tarayıcı önizlemesi",
  analysis: "tarayıcı önizlemesi",
  visualBridge: "tarayıcı önizlemesi",
  supportedExtensions: [],
};

/** Program Tauri penceresinde mi çalışıyor? (Tarayıcı önizlemesinde ses çalınamaz.) */
export function isDesktop(): boolean {
  return isTauri();
}

/** Program bilgisini Rust çekirdeğinden alır. */
export async function getAppInfo(): Promise<AppInfo> {
  if (!isTauri()) return BROWSER_FALLBACK;
  return invoke<AppInfo>("app_info");
}

/** Kör test kurulu değilken çekirdeğin döndürdüğü durum (tarayıcı önizlemesinde de). */
export const ABX_INACTIVE: AbxStatus = {
  active: false,
  aName: "",
  bName: "",
  startSecs: 0,
  clipSecs: 0,
  positionSecs: 0,
  playing: null,
  answered: 0,
  total: 0,
  result: null,
  levelDiffDb: 0,
  offsetMs: 0,
  similarity: 0,
  sampleRate: 0,
  error: null,
};

export interface AbxRequest {
  a: string;
  b: string;
  startSecs: number;
  clipSecs: number;
  trials: number;
}

/**
 * Kör dinleme testini (ABX) kurar: iki dosyanın aynı bölümü belleğe çözülür, hizalanır ve ses
 * yüksekliği eşitlenir. Çalan şarkı durur; test bitince kaldığı yerde duraklatılmış açılır.
 */
export function abxStart(request: AbxRequest): Promise<AbxStatus> {
  return invoke<AbxStatus>("abx_start", {
    a: request.a,
    b: request.b,
    startSecs: request.startSecs,
    clipSecs: request.clipSecs,
    trials: request.trials,
  });
}

/** Testte A, B ya da X'i çalar (aynı konumdan, kısa geçişle). */
export function abxSelect(choice: AbxChoice): Promise<AbxStatus> {
  return invoke<AbxStatus>("abx_select", { choice });
}

export function abxPause(): Promise<AbxStatus> {
  return invoke<AbxStatus>("abx_pause");
}

/** "X, A'dır" ya da "X, B'dir". */
export function abxAnswer(guess: AbxSource): Promise<AbxStatus> {
  return invoke<AbxStatus>("abx_answer", { guess });
}

export async function abxStatus(): Promise<AbxStatus> {
  if (!isTauri()) return ABX_INACTIVE;
  return invoke<AbxStatus>("abx_status");
}

export function abxStop(): Promise<AbxStatus> {
  return invoke<AbxStatus>("abx_stop");
}

/** Kör geçiş testi kurulu değilken çekirdeğin döndürdüğü durum (tarayıcı önizlemesinde de). */
export const CROSSFADE_ABX_INACTIVE: CrossfadeAbxStatus = {
  active: false,
  kind: "smartVsFlat",
  outgoingName: "",
  incomingName: "",
  clipSecs: 0,
  positionSecs: 0,
  midSecs: 0,
  playing: null,
  answered: false,
  recordedPairs: 0,
  revealPairs: 20,
  sampleRate: 0,
  notice: null,
};

/** Kör geçiş testinin ilerlemesi, sonuç dosyası yokken (tarayıcı önizlemesinde de). */
export const CROSSFADE_OVERVIEW_EMPTY: CrossfadeAbxOverview = {
  kinds: [
    { kind: "smartVsFlat", pairs: 0 },
    { kind: "bassSwapVsNoSwap", pairs: 0 },
    { kind: "sweepVsPlain", pairs: 0 },
    { kind: "echoVsPlain", pairs: 0 },
    { kind: "stretchVsVarispeed", pairs: 0 },
  ],
  revealPairs: 20,
  summary: null,
  summaryHeld: false,
  skipped: 0,
  notice: null,
};

export interface CrossfadePair {
  outgoing: string;
  incoming: string;
}

/**
 * Kör geçiş testi: çiftte geçiş vuruşa hizalanabilir mi (dinlemeden önce; kayda yazmaz). Tür,
 * hazırlıkla aynı planlayıcı ayarını seçer (germe ↔ varispeed %4'e kadar hizalar).
 */
export function crossfadeAbxCheck(pair: CrossfadePair, kind: ComparisonKind): Promise<PairCheck> {
  return invoke<PairCheck>("crossfade_abx_check", {
    outgoing: pair.outgoing,
    incoming: pair.incoming,
    kind,
  });
}

/**
 * Kör geçiş testinde çifti kurar: aynı çiftin iki geçişi çizilir ve "1", "2" diye rastgele
 * dağıtılır. Çalan şarkı durur; test bitince kaldığı yerde duraklatılmış açılır.
 */
export function crossfadeAbxStart(
  pair: CrossfadePair,
  kind: ComparisonKind,
): Promise<CrossfadeAbxStatus> {
  return invoke<CrossfadeAbxStatus>("crossfade_abx_start", {
    outgoing: pair.outgoing,
    incoming: pair.incoming,
    kind,
  });
}

/** "1"i ya da "2"yi çalar (aynı konumdan). */
export function crossfadeAbxSelect(label: PairLabel): Promise<CrossfadeAbxStatus> {
  return invoke<CrossfadeAbxStatus>("crossfade_abx_select", { label });
}

export function crossfadeAbxPause(): Promise<CrossfadeAbxStatus> {
  return invoke<CrossfadeAbxStatus>("crossfade_abx_pause");
}

/** Tercihi kaydeder; `familiar`: şarkıları önceden tanıyor muydunuz (isteğe bağlı). */
export function crossfadeAbxAnswer(
  preference: PairLabel,
  familiar: boolean | null,
): Promise<CrossfadeAbxStatus> {
  return invoke<CrossfadeAbxStatus>("crossfade_abx_answer", { preference, familiar });
}

export async function crossfadeAbxStatus(): Promise<CrossfadeAbxStatus> {
  if (!isTauri()) return CROSSFADE_ABX_INACTIVE;
  return invoke<CrossfadeAbxStatus>("crossfade_abx_status");
}

export function crossfadeAbxStop(): Promise<CrossfadeAbxStatus> {
  return invoke<CrossfadeAbxStatus>("crossfade_abx_stop");
}

/** Her türde kaç çift kaydedildi; özet yalnızca 20 çifte ulaşan türde. */
export async function crossfadeAbxOverview(): Promise<CrossfadeAbxOverview> {
  if (!isTauri()) return CROSSFADE_OVERVIEW_EMPTY;
  return invoke<CrossfadeAbxOverview>("crossfade_abx_overview");
}

/** Kör test için tek bir ses dosyası seçtirir. */
export async function pickAbxFile(label: string, extensions: string[]): Promise<string | null> {
  const selected = await open({
    title: `${label} dosyasını seçin`,
    multiple: false,
    directory: false,
    filters: extensions.length > 0 ? [{ name: "Ses dosyaları", extensions }] : undefined,
  });
  return typeof selected === "string" ? selected : null;
}

/** "Dosya aç" penceresini gösterir; seçilen dosyanın yolunu ya da `null` döndürür. */
export async function pickAudioFile(extensions: string[]): Promise<string | null> {
  const selected = await open({
    title: "Şarkı seç",
    multiple: false,
    directory: false,
    filters: extensions.length > 0 ? [{ name: "Ses dosyaları", extensions }] : undefined,
  });
  return typeof selected === "string" ? selected : null;
}

/**
 * Şarkıyı açar ve çalar. `intent` ve `source` dinleme günlüğü içindir (çekirdeğin bilemeyeceği
 * şeyler: "Sonraki" mi, başka şarkı mı; sıra karışık mı); verilmezse çekirdek kendi bildiğiyle yazar.
 * `autoDj`: şarkı Otomatik DJ setinin (DJ'in koyduğu) şarkısı; kullanıcının sete eklediği değil.
 */
export function openTrack(
  path: string,
  intent?: OpenIntent,
  source?: ListenSource,
  autoDj?: boolean,
): Promise<TrackInfo> {
  return invoke<TrackInfo>("open_track", { path, intent, source, autoDj });
}

/** Dinleme geçmişindeki kayıt sayısı. */
export function listeningCount(): Promise<number> {
  return invoke<number>("listening_count");
}

/** Şarkının geçerli açık geri bildirimi: 1 beğen, -1 beğenme, `null` yok. */
export function trackFeedback(path: string): Promise<number | null> {
  return invoke<number | null>("track_feedback", { path });
}

/**
 * Şarkıya geri bildirim yazar (1 beğen, -1 beğenme, 0 geri al). `false`: şarkının günlükte hiç
 * dinlemesi yok, bir şey yazılmadı.
 */
export function setTrackFeedback(path: string, value: number): Promise<boolean> {
  return invoke<boolean>("set_track_feedback", { path, value });
}

/** Bütün dinleme geçmişini siler. */
export async function clearListening(): Promise<void> {
  await invoke<void>("clear_listening");
  window.dispatchEvent(new Event(LISTENING_CLEARED_EVENT));
}

/**
 * Kullanıcı verisinin (çalma listeleri, dinleme geçmişi, sözler, kapaklar, işaretler, ayarlar)
 * yedeğini seçilen tek dosyaya yazar. Kaydetme penceresini çekirdek açar; vazgeçilirse `null`.
 */
export async function createBackup(fileName: string): Promise<BackupCreated | null> {
  if (!isTauri()) return null;
  return invoke<BackupCreated | null>("backup_create", { fileName });
}

/** Yedek dosyası seçme penceresi. */
export async function pickBackupFile(): Promise<string | null> {
  const selected = await open({
    title: "Yedek dosyası seçin",
    multiple: false,
    directory: false,
    filters: [{ name: "Lyraska yedeği", extensions: ["lyraska-yedek"] }],
  });
  return typeof selected === "string" ? selected : null;
}

/** Yedeğin içini denetler ve özetler; bozuk ya da daha yeni sürümün yedeği hata verir. */
export function inspectBackup(file: string): Promise<BackupSummary> {
  return invoke<BackupSummary>("backup_inspect", { file });
}

/** Yedeği geri yüklemek üzere hazırlar ve programı yeniden başlatır (dönmez). */
export function restoreBackup(file: string): Promise<void> {
  return invoke<void>("backup_restore", { file });
}

/** Geri yüklemenin sonucu (program yeniden açılınca); yalnızca bir kez döner. */
export function takeRestoreReport(): Promise<RestoreReport | null> {
  return invoke<RestoreReport | null>("backup_restore_report");
}

/** Kullanıcı geri yükleme sonucunu kapattı; başarısız sonuç bundan sonra gelmez. */
export function clearRestoreReport(): Promise<void> {
  return invoke<void>("backup_restore_report_clear");
}

/** Geri yüklemeden önce alınan otomatik yedeklerin klasörünü açar. */
export function openAutoBackupFolder(): Promise<void> {
  return invoke<void>("backup_open_auto_folder");
}

/** Otomatik DJ: istekten açıklamalı bir şarkı sırası kurar (kütüphanenin analizi bitmiş olmalı). */
export function djSuggest(request: DjRequest): Promise<DjSet> {
  return invoke<DjSet>("dj_suggest", { request });
}

/** Otomatik DJ: setin `index`. adımını başka şarkıyla değiştirir; kilitli adımlar korunur. */
export function djReplace(request: DjRequest, current: DjStepRef[], index: number): Promise<DjSet> {
  return invoke<DjSet>("dj_replace", { request, current, index });
}

export function togglePlayback(): Promise<PlaybackStatus> {
  return invoke<PlaybackStatus>("toggle_playback");
}

export function stopPlayback(): Promise<PlaybackStatus> {
  return invoke<PlaybackStatus>("stop_playback");
}

/** Şarkının kayıtlı işaretleri (yoksa `null`). Tarayıcı önizlemesinde hep `null`. */
export async function getAnnotation(path: string): Promise<Annotation | null> {
  if (!isTauri()) return null;
  return invoke<Annotation | null>("annotation_get", { path });
}

/** İşaretleri kaydeder; yazılan dosyanın yolunu döndürür. */
export async function saveAnnotation(
  path: string,
  beats: number[],
  drops: number[],
  key: MarkedKey | null = null,
): Promise<string> {
  return invoke<string>("annotation_save", { path, beats, drops, key });
}

/** Kayıtlı işaretleri programın beat analiziyle karşılaştırır (birkaç saniye sürer). */
export async function evaluateAnnotation(path: string): Promise<Annotation> {
  return invoke<Annotation>("annotation_evaluate", { path });
}

export async function openAnnotationFolder(): Promise<void> {
  await invoke("annotation_open_folder");
}

/** Arayüzde oluşan hatayı çekirdeğin günlüğüne yazar (tarayıcı önizlemesinde yok sayılır). */
export async function logFrontendError(message: string): Promise<void> {
  if (!isTauri()) return;
  await invoke("log_frontend_error", { message });
}

/** Hata günlüğünü dosya gezgininde seçili olarak gösterir. */
export async function openLog(): Promise<void> {
  await invoke("open_log");
}

/**
 * Boşluksuz geçiş için sıradaki şarkıyı çekirdeğe bildirir (`null`: sıra yok). `autoDj`: sıradaki
 * Otomatik DJ setinin (DJ'in koyduğu) şarkısı; dinleme günlüğü içindir.
 */
export async function setNextTrack(path: string | null, autoDj?: boolean): Promise<void> {
  if (!isTauri()) return;
  await invoke("set_next_track", { path, autoDj });
}

export function seekPlayback(seconds: number): Promise<PlaybackStatus> {
  return invoke<PlaybackStatus>("seek_playback", { seconds });
}

/** Ekran gecikmesinin varsayılanı (saniye; 60 Hz'de bir kare), çekirdeğinkiyle aynı. */
export const DISPLAY_LEAD_SECS = 1 / 60;

/**
 * Şu an duyulan anın görsel verisi; analiz o ana yetişmediyse `null`. `displayLeadSecs`: ölçülen kare
 * süresi (karenin ekrana çıkmasına kadar; veri o kadar ileriden okunur, çekirdek 0–0,25 sn'ye kırpar).
 */
export function getVisualFrame(
  displayLeadSecs: number = DISPLAY_LEAD_SECS,
): Promise<VisualFrame | null> {
  return invoke<VisualFrame | null>("visual_frame", { displayLeadSecs });
}

/** Dalga biçimi yanıtının uzunluğu: karışım, sol, sağ (her biri 1024 örnek). */
export const WAVEFORM_BYTES = 3 * 1024;

/**
 * Şu an duyulan anın ham dalga biçimi (MilkDrop sahnesi): 3 × 1024 bayt — karışım, sol, sağ;
 * 44,1 kHz; 0..255, 128 = sessizlik (WebAudio `getByteTimeDomainData` biçimi). Görsel karelerle
 * aynı an (gecikme telafili; `displayLeadSecs` `getVisualFrame`'deki gibi). Duraklatılmışsa ya da
 * şarkı bittiyse hepsi 128; çalan şarkı yoksa ya da tarayıcı önizlemesinde `null`. Çekirdek ham bayt
 * döndürür (JSON değil).
 */
export async function getVisualWaveform(
  displayLeadSecs: number = DISPLAY_LEAD_SECS,
): Promise<Uint8Array | null> {
  if (!isTauri()) return null;
  const bytes = await invoke<ArrayBuffer | number[]>("visual_waveform", { displayLeadSecs });
  const array = bytes instanceof ArrayBuffer ? new Uint8Array(bytes) : Uint8Array.from(bytes);
  return array.length === WAVEFORM_BYTES ? array : null;
}

/**
 * Şu an duyulan anın ince spektrum çubukları ("Kendi resmin" sahnesi): `bars` seviye, 0..1, bas
 * solda (20 Hz – 2 kHz, doğrusal; genlikle doğru orantılı, src-tauri/src/audio/spectrum.rs). Görsel
 * karelerle aynı an (`displayLeadSecs` `getVisualFrame`'deki gibi). Duraklatılmışsa hepsi 0; çalan
 * şarkı yoksa, yanıt beklenen uzunlukta değilse ya da tarayıcı önizlemesinde `null`.
 */
export async function getVisualSpectrum(
  bars: number,
  displayLeadSecs: number = DISPLAY_LEAD_SECS,
): Promise<number[] | null> {
  if (!isTauri()) return null;
  // Sahte çekirdekte ya da eski sürümde dizi olmayan yanıt gelebilir: türüne güvenilmez.
  const levels: unknown = await invoke<number[]>("visual_spectrum", { displayLeadSecs });
  return Array.isArray(levels) &&
    levels.length === bars &&
    levels.every((v) => typeof v === "number" && Number.isFinite(v))
    ? levels.map((v: number) => Math.max(0, Math.min(1, v)))
    : null;
}

/** MilkDrop klasörü seçilmemişken (ve tarayıcı önizlemesinde) durum. */
export const NO_MILKDROP_FOLDER: MilkdropFolder = {
  folder: null,
  presets: [],
  truncated: false,
  error: null,
};

/**
 * MilkDrop sahnesi: hatırlanan klasör ve içindeki `.milk` görselleri. Lyraska hazır görsel
 * içermez; kullanıcı kendi klasörünü seçer.
 */
export async function getMilkdropFolder(): Promise<MilkdropFolder> {
  if (!isTauri()) return NO_MILKDROP_FOLDER;
  return invoke<MilkdropFolder>("milkdrop_list");
}

/** MilkDrop klasörünü seçer (hatırlanır) ve içindeki görselleri döndürür. */
export function setMilkdropFolder(path: string): Promise<MilkdropFolder> {
  return invoke<MilkdropFolder>("milkdrop_set_folder", { path });
}

/** Seçilen klasördeki bir görseli Butterchurn biçiminde açar (çekirdek `.milk`'i çevirir). */
export function loadMilkdropPreset(path: string): Promise<MilkdropPreset> {
  return invoke<MilkdropPreset>("milkdrop_load", { path });
}

/** MilkDrop görsellerinin klasörünü seçtirir; seçilen klasörün yolu ya da `null`. */
export async function pickMilkdropFolder(): Promise<string | null> {
  if (!isTauri()) return null;
  const selected = await open({
    title: "MilkDrop görsellerinin (.milk) klasörünü seçin",
    multiple: false,
    directory: true,
  });
  return typeof selected === "string" ? selected : null;
}

export function getPlaybackStatus(): Promise<PlaybackStatus> {
  return invoke<PlaybackStatus>("playback_status");
}

/**
 * Şarkı seçme penceresini gösterir (birden fazla seçilebilir); seçilen dosyaların
 * yollarını döndürür (vazgeçilirse boş liste).
 */
export async function pickAudioFiles(extensions: string[]): Promise<string[]> {
  const selected = await open({
    title: "Kütüphaneye eklenecek şarkıları seçin (birden fazla seçebilirsiniz)",
    multiple: true,
    directory: false,
    filters: extensions.length > 0 ? [{ name: "Ses dosyaları", extensions }] : undefined,
  });
  if (Array.isArray(selected)) return selected;
  return typeof selected === "string" ? [selected] : [];
}

/**
 * Klasör seçme penceresinin başlığı. Windows bu pencerede dosyaları göstermez;
 * yalnızca şarkı içeren bir klasöre girince "öğe yok" yazar. Kullanıcı bunu hata
 * sanmasın diye ne yapacağı başlıkta yazar.
 */
export const PICK_FOLDER_TITLE =
  "Müzik klasörünü seçin — şarkılar bu pencerede görünmez; klasöre girip “Klasör seç”e basın";

/** Klasör seçme penceresini gösterir; seçilen klasörün yolunu ya da `null` döndürür. */
export async function pickFolder(): Promise<string | null> {
  const selected = await open({ title: PICK_FOLDER_TITLE, multiple: false, directory: true });
  return typeof selected === "string" ? selected : null;
}

export function getLibraryStatus(): Promise<LibraryStatus> {
  return invoke<LibraryStatus>("library_status");
}

export function addLibraryFolder(path: string): Promise<LibraryStatus> {
  return invoke<LibraryStatus>("library_add_folder", { path });
}

/**
 * Pencereye bırakılanları kütüphaneye ekler. Dosya mı klasör mü olduğuna çekirdek
 * diskte bakar; çalınacak şarkıları ve sorunları döndürür.
 */
export function addDroppedPaths(paths: string[]): Promise<DropOutcome> {
  return invoke<DropOutcome>("library_add_dropped", { paths });
}

export function removeLibraryFolder(id: number): Promise<LibraryStatus> {
  return invoke<LibraryStatus>("library_remove_folder", { id });
}

export function rescanLibrary(): Promise<LibraryStatus> {
  return invoke<LibraryStatus>("library_rescan");
}

/** Kaynağın bulunamayan şarkılarını kütüphaneden çıkarır (kullanıcı gerçekten sildiğini onayladı). */
export function removeMissingTracks(folderId: number): Promise<LibraryStatus> {
  return invoke<LibraryStatus>("library_remove_missing", { folderId });
}

export function searchLibrary(query: string): Promise<LibraryTrack[]> {
  return invoke<LibraryTrack[]>("library_search", { query });
}

export function libraryAlbums(query: string): Promise<LibraryAlbum[]> {
  return invoke<LibraryAlbum[]>("library_albums", { query });
}

export function libraryArtists(query: string): Promise<LibraryArtist[]> {
  return invoke<LibraryArtist[]>("library_artists", { query });
}

/** Sanatçının şarkılarının yolları, çalma sırasıyla. */
export function libraryArtistTracks(artist: string): Promise<string[]> {
  return invoke<string[]>("library_artist_tracks", { artist });
}

/** Albüme kullanıcının seçtiği kapak (`data:` adresi); seçilmemişse `null`. */
export async function getAlbumCover(album: string, artist: string | null): Promise<string | null> {
  if (!isTauri()) return null;
  return invoke<string | null>("album_cover_get", { album, artist });
}

/** Resmi albümün kapağı yapar (kopyası Lyraska'da saklanır; müzik dosyalarına dokunulmaz). */
export function setAlbumCover(album: string, artist: string | null, path: string): Promise<void> {
  return invoke<void>("album_cover_set", { album, artist, path });
}

export function clearAlbumCover(album: string, artist: string | null): Promise<void> {
  return invoke<void>("album_cover_clear", { album, artist });
}

/** Şarkıya seçilmiş kapak (`data:` adresi); seçilmemişse `null`. */
export async function getSongCover(path: string): Promise<string | null> {
  if (!isTauri()) return null;
  return invoke<string | null>("song_cover_get", { path });
}

/** Resmi şarkının kapağı yapar (kopyası Lyraska'da saklanır; müzik dosyasına dokunulmaz). */
export function setSongCover(path: string, image: string): Promise<void> {
  return invoke<void>("song_cover_set", { path, image });
}

export function clearSongCover(path: string): Promise<void> {
  return invoke<void>("song_cover_clear", { path });
}

/** Çalma listeleri, en son değişen önce. */
export async function listPlaylists(): Promise<Playlist[]> {
  if (!isTauri()) return [];
  return invoke<Playlist[]>("playlists_list");
}

export function createPlaylist(name: string): Promise<Playlist> {
  return invoke<Playlist>("playlist_create", { name });
}

export function renamePlaylist(id: number, name: string): Promise<void> {
  return invoke<void>("playlist_rename", { id, name });
}

/** Listeyi siler; şarkı dosyalarına dokunulmaz. */
export function deletePlaylist(id: number): Promise<void> {
  return invoke<void>("playlist_delete", { id });
}

/** Listedeki şarkıların yolları, sırasıyla. */
export function playlistTracks(id: number): Promise<string[]> {
  return invoke<string[]>("playlist_tracks", { id });
}

/** Şarkıları listenin sonuna ekler; listenin yeni şarkı sayısını döndürür. */
export function addToPlaylist(id: number, paths: string[]): Promise<number> {
  return invoke<number>("playlist_add", { id, paths });
}

export function removeFromPlaylist(id: number, positions: number[]): Promise<void> {
  return invoke<void>("playlist_remove", { id, positions });
}

export function moveInPlaylist(id: number, from: number, to: number): Promise<void> {
  return invoke<void>("playlist_move", { id, from, to });
}

/** Listeye kullanıcının seçtiği kapak (`data:` adresi); seçilmemişse `null`. */
export async function getPlaylistCover(id: number): Promise<string | null> {
  if (!isTauri()) return null;
  return invoke<string | null>("playlist_cover_get", { id });
}

export function setPlaylistCover(id: number, path: string): Promise<void> {
  return invoke<void>("playlist_cover_set", { id, path });
}

export function clearPlaylistCover(id: number): Promise<void> {
  return invoke<void>("playlist_cover_clear", { id });
}

/** Listeyi `.m3u8` dosyasına aktarır (kapak yanına); kaydedilen yol, vazgeçilirse `null`. */
export async function exportPlaylist(id: number): Promise<string | null> {
  if (!isTauri()) return null;
  return invoke<string | null>("playlist_export", { id });
}

/** `.m3u8`/`.m3u` dosyasından yeni liste kurar; şarkılar bu bilgisayarda aranır. */
export function importPlaylist(file: string): Promise<PlaylistImport> {
  return invoke<PlaylistImport>("playlist_import", { file });
}

/** Çalma listesi dosyası seçme penceresi. */
export async function pickPlaylistFile(): Promise<string | null> {
  const selected = await open({
    title: "Çalma listesi dosyası seçin",
    multiple: false,
    directory: false,
    filters: [{ name: "Çalma listeleri", extensions: ["m3u8", "m3u"] }],
  });
  return typeof selected === "string" ? selected : null;
}

/** Şarkının dosyasını dosya gezgininde seçili gösterir (yalnızca kütüphanedeki ve listelerdeki). */
export function revealTrack(path: string): Promise<void> {
  return invoke<void>("reveal_track", { path });
}

/** "Kendi resmin" sahnesinin arka planı (`data:` adresi); seçilmemişse `null`. */
export async function getBackgroundImage(): Promise<string | null> {
  if (!isTauri()) return null;
  return invoke<string | null>("background_image_get");
}

/** Resmi arka plan yapar (kopyası Lyraska'da saklanır). */
export function setBackgroundImage(path: string): Promise<void> {
  return invoke<void>("background_image_set", { path });
}

export function clearBackgroundImage(): Promise<void> {
  return invoke<void>("background_image_clear");
}

/** Kapak resmi seçme penceresi. */
export async function pickImage(): Promise<string | null> {
  const selected = await open({
    title: "Kapak resmi seçin",
    multiple: false,
    directory: false,
    filters: [{ name: "Resimler", extensions: ["jpg", "jpeg", "png", "webp", "gif"] }],
  });
  return typeof selected === "string" ? selected : null;
}

/** Albümün şarkılarının yolları, çalma sırasıyla. */
export function libraryAlbumTracks(album: string, artist: string | null): Promise<string[]> {
  return invoke<string[]>("library_album_tracks", { album, artist });
}

/** Ekolayzer durumu. Tarayıcı önizlemesinde yaklaşık bir eğri hesaplanır. */
export async function getEqualizer(): Promise<EqState> {
  if (!isTauri()) {
    return previewEqState({
      enabled: true,
      gainsDb: Array(10).fill(0),
      bassDb: 0,
      smallSpeaker: false,
      bassDepth: 0,
      bassPunch: 0,
    });
  }
  return invoke<EqState>("equalizer_get");
}

/** Ekolayzer ayarlarını uygular ve kaydeder; uygulanan eğriyi döndürür. */
export async function setEqualizer(settings: EqSettings): Promise<EqState> {
  if (!isTauri()) return previewEqState(settings);
  return invoke<EqState>("equalizer_set", { settings });
}

/** Epilepsi güvenli modu açık mı. Tarayıcı önizlemesinde kapalı başlar. */
export async function getVisualSafe(): Promise<boolean> {
  if (!isTauri()) return false;
  return invoke<boolean>("visual_safe_get");
}

/** Epilepsi güvenli modunu açar/kapatır ve kaydeder; uygulanan değeri döndürür. */
export async function setVisualSafe(enabled: boolean): Promise<boolean> {
  if (!isTauri()) return enabled;
  return invoke<boolean>("visual_safe_set", { enabled });
}

/** Çalma seçenekleri (ses yüksekliği eşitlemesi, bit-perfect, akıllı geçiş). Tarayıcı önizlemesinde varsayılanlar. */
export async function getPlaybackOptions(): Promise<PlaybackOptions> {
  if (!isTauri())
    return {
      normalize: true,
      bitPerfect: false,
      loudnessScope: "smart",
      crossfadeSecs: 0,
      smartTransition: false,
    };
  return invoke<PlaybackOptions>("playback_options_get");
}

/** Çalma seçeneklerini uygular ve kaydeder; uygulananı döndürür. */
export async function setPlaybackOptions(options: PlaybackOptions): Promise<PlaybackOptions> {
  if (!isTauri()) return options;
  return invoke<PlaybackOptions>("playback_options_set", { options });
}

/**
 * Çalma sırası bir albümün sırası mı (karışık değil, hepsi aynı albümden, albüm sırasıyla)?
 * Akıllı kapsamda albüm kazancını açar ya da kapatır. Tarayıcı önizlemesinde bir şey yapmaz.
 */
export async function setAlbumOrder(inOrder: boolean): Promise<void> {
  if (!isTauri()) return;
  await invoke<void>("playback_album_order", { inOrder });
}

/** Ses aygıtının ek gecikmesi (ms). Tarayıcı önizlemesinde 0. */
export async function getAudioDelay(): Promise<number> {
  if (!isTauri()) return 0;
  return invoke<number>("audio_delay_get");
}

/** Ses gecikmesini uygular ve kaydeder; uygulanan (sınırlanmış) değeri döndürür. */
export async function setAudioDelay(ms: number): Promise<number> {
  if (!isTauri()) return ms;
  return invoke<number>("audio_delay_set", { ms });
}

export function getCalibrationTrack(): Promise<CalibrationTrack> {
  return invoke<CalibrationTrack>("calibration_track");
}

export const NO_HEADPHONE: HeadphoneState = {
  enabled: false,
  profile: null,
  curveHz: [],
  curveDb: [],
};

/** Kulaklık düzeltmesi. Tarayıcı önizlemesinde profil yoktur. */
export async function getHeadphone(): Promise<HeadphoneState> {
  if (!isTauri()) return NO_HEADPHONE;
  return invoke<HeadphoneState>("headphone_get");
}

/** AutoEq profil dosyasını (ParametricEQ.txt) yükler ve düzeltmeyi açar. */
export async function importHeadphoneProfile(path: string): Promise<HeadphoneState> {
  return invoke<HeadphoneState>("headphone_import", { path });
}

export async function setHeadphoneEnabled(enabled: boolean): Promise<HeadphoneState> {
  return invoke<HeadphoneState>("headphone_set_enabled", { enabled });
}

export async function clearHeadphone(): Promise<HeadphoneState> {
  return invoke<HeadphoneState>("headphone_clear");
}

/** Kulaklık profili seçme penceresi; seçilen dosyanın yolu ya da `null`. */
export async function pickHeadphoneProfile(): Promise<string | null> {
  const selected = await open({
    title: "AutoEq kulaklık profilini seçin (ParametricEQ.txt)",
    multiple: false,
    directory: false,
    filters: [{ name: "AutoEq parametrik profil", extensions: ["txt"] }],
  });
  return typeof selected === "string" ? selected : null;
}

export const NO_HEADPHONE_PACKAGE: HeadphonePackageInfo = {
  installed: false,
  profiles: 0,
  sourceCommit: null,
  skipped: 0,
  problem: null,
};

/** Kulaklık paketi (AutoEq'in hazır profilleri) kurulu mu? Tarayıcı önizlemesinde kurulu değil. */
export async function getHeadphonePackage(): Promise<HeadphonePackageInfo> {
  if (!isTauri()) return NO_HEADPHONE_PACKAGE;
  return invoke<HeadphonePackageInfo>("headphone_package_info");
}

/**
 * Kullanıcının seçtiği AutoEq klasörünü ya da paket dosyasını kulaklık paketi olarak kurar (denetlenir,
 * Lyraska'nın klasörüne yazılır; seçilene dokunulmaz, program internete bağlanmaz).
 */
export function installHeadphonePackage(path: string): Promise<HeadphonePackageInfo> {
  return invoke<HeadphonePackageInfo>("headphone_package_install", { path });
}

/**
 * Kulaklık paketini kaldırır. Uygulanmış kulaklık düzeltmesi kalır (profil ayarlarda kendi başına durur);
 * yalnızca arama kapanır.
 */
export function uninstallHeadphonePackage(): Promise<HeadphonePackageInfo> {
  return invoke<HeadphonePackageInfo>("headphone_package_uninstall");
}

/**
 * Kulaklık paketinde ada göre arar (Türkçe harf, büyük-küçük harf, boşluk fark etmez). Sonuç sınırlıdır;
 * `truncated` daha fazlası olduğunu söyler.
 */
export function searchHeadphonePackage(query: string): Promise<HeadphoneSearchResult> {
  return invoke<HeadphoneSearchResult>("headphone_package_search", { query });
}

/**
 * Aramadan seçilen profili uygular (elle yüklemeyle aynı yol) ve düzeltmeyi açar. Çekirdek sıra numarası,
 * ad, kaynak ve düzeneği karşılaştırır: arada paket değiştiyse başka ölçüm uygulanmaz.
 */
export function applyHeadphonePreset(preset: HeadphonePreset): Promise<HeadphoneState> {
  return invoke<HeadphoneState>("headphone_package_apply", { preset });
}

/** Kulaklık paketi kaynağı seçme penceresi: AutoEq klasörü ya da paket dosyası. */
export async function pickHeadphonePackage(kind: "folder" | "file"): Promise<string | null> {
  const selected = await open(
    kind === "folder"
      ? { title: "AutoEq klasörünü seçin", multiple: false, directory: true }
      : {
          title: "Lyraska kulaklık paketini seçin",
          multiple: false,
          directory: false,
          filters: [{ name: "Lyraska kulaklık paketi", extensions: ["json"] }],
        },
  );
  return typeof selected === "string" ? selected : null;
}

/** Elle parametrik ekolayzer. Tarayıcı önizlemesinde `null`: eğriyi arayüz yaklaşık çizer. */
export async function getParametric(): Promise<ParametricState | null> {
  if (!isTauri()) return null;
  return invoke<ParametricState>("parametric_get");
}

export async function setParametric(settings: ParametricSettings): Promise<ParametricState | null> {
  if (!isTauri()) return null;
  return invoke<ParametricState>("parametric_set", { settings });
}

/** Karşılaştırma (A/B): açıkken parametrik ekolayzer atlanır, ses eşit yükseklikte çalar. */
export async function setParametricCompare(compare: boolean): Promise<ParametricState | null> {
  if (!isTauri()) return null;
  return invoke<ParametricState>("parametric_compare", { compare });
}

/** Equalizer APO biçimindeki dosyayı (AutoEq, REW, Equalizer APO) yükler. */
export async function importParametric(path: string): Promise<ParametricState> {
  return invoke<ParametricState>("parametric_import", { path });
}

/**
 * Ayarı Equalizer APO biçiminde dosyaya yazar. Kaydetme penceresini çekirdek açar (yazılacak yolu
 * arayüz vermez); kaydedilen dosyanın yolu ya da vazgeçildiyse `null`.
 */
export async function exportParametric(): Promise<string | null> {
  if (!isTauri()) return null;
  return invoke<string | null>("parametric_export");
}

/** Parametrik ekolayzer dosyası seçme penceresi. */
export async function pickParametricFile(): Promise<string | null> {
  const selected = await open({
    title: "Equalizer APO biçiminde ekolayzer dosyası seçin",
    multiple: false,
    directory: false,
    filters: [{ name: "Equalizer APO / AutoEq / REW", extensions: ["txt"] }],
  });
  return typeof selected === "string" ? selected : null;
}

/** Crossfeed (kulaklıkta hoparlörden dinler gibi). Tarayıcı önizlemesinde `null`: arayüz çizer. */
export async function getCrossfeed(): Promise<CrossfeedState | null> {
  if (!isTauri()) return null;
  return invoke<CrossfeedState>("crossfeed_get");
}

/** Crossfeed ayarını uygular ve kaydeder; uygulanan (sınırlara çekilmiş) durumu döndürür. */
export async function setCrossfeed(settings: CrossfeedSettings): Promise<CrossfeedState | null> {
  if (!isTauri()) return null;
  return invoke<CrossfeedState>("crossfeed_set", { settings });
}

/**
 * Şarkı haritasını dosyaya yazar (açık biçim; ses içermez). İşaretlenmiş vuruş, drop ve ton
 * analizinkinin yerine geçer. Kaydetme penceresini çekirdek açar (`defaultName` önerilen ad);
 * kaydedilen dosyanın yolu ya da vazgeçildiyse `null`.
 */
export async function exportSongMap(path: string, defaultName: string): Promise<string | null> {
  if (!isTauri()) return null;
  return invoke<string | null>("song_map_export", { path, defaultName });
}

/** Şarkı haritası dosyasını şarkıya uygular; ses parmak izi tutmazsa hata verir. */
export async function importSongMap(path: string, file: string): Promise<ImportedMapStatus> {
  return invoke<ImportedMapStatus>("song_map_import", { path, file });
}

/** Şarkıya içe aktarılmış ve uygulanan harita; yoksa ya da tarayıcı önizlemesinde `null`. */
export async function getImportedSongMap(path: string): Promise<ImportedMapStatus | null> {
  if (!isTauri()) return null;
  return invoke<ImportedMapStatus | null>("song_map_imported", { path });
}

/** İçe aktarılan haritayı kaldırır: programın analizi geri gelir. */
export async function removeSongMap(path: string): Promise<void> {
  return invoke<void>("song_map_remove", { path });
}

/** Söz paketi dosyası seçme penceresi (indirilen `.onnx` dosyası). */
export async function pickLyricsPackageFile(): Promise<string | null> {
  const selected = await open({
    title: "Lyraska söz paketini seçin",
    multiple: false,
    directory: false,
    filters: [{ name: "Lyraska söz paketi", extensions: ["onnx"] }],
  });
  return typeof selected === "string" ? selected : null;
}

/** Ton paketi dosyası seçme penceresi. */
export async function pickKeyPackageFile(): Promise<string | null> {
  const selected = await open({
    title: "Lyraska ton paketini seçin",
    multiple: false,
    directory: false,
    filters: [{ name: "Lyraska ton paketi", extensions: ["onnx"] }],
  });
  return typeof selected === "string" ? selected : null;
}

/** Davul paketi dosyası (`davul-modeli.onnx`) seçme penceresi. */
export async function pickDrumPackageFile(): Promise<string | null> {
  const selected = await open({
    title: "Lyraska davul paketini seçin",
    multiple: false,
    directory: false,
    filters: [{ name: "Lyraska davul paketi", extensions: ["onnx"] }],
  });
  return typeof selected === "string" ? selected : null;
}

/** Şarkı haritası dosyası seçme penceresi. */
export async function pickSongMapFile(): Promise<string | null> {
  const selected = await open({
    title: "Lyraska şarkı haritası seçin",
    multiple: false,
    directory: false,
    filters: [{ name: "Lyraska şarkı haritası", extensions: ["json"] }],
  });
  return typeof selected === "string" ? selected : null;
}

/** Çekirdeğin, çalışırken yeni bir dosya "Birlikte aç"ıldığında gönderdiği olay (`launch.rs`: LAUNCH_FILES_EVENT). */
export const LAUNCH_FILES_EVENT = "dosya-geldi";

/**
 * "Birlikte aç" ile (sağ tık ya da çift tık) gelen ve henüz alınmamış dosyalar: çekirdek yolları
 * doğrulamıştır (var olan, desteklenen uzantılı, yerel dosya). Bir kez verilir, sonra boşalır.
 */
export function launchFilesTake(): Promise<string[]> {
  return invoke<string[]>("launch_files_take");
}

/**
 * Program çalışırken başka bir dosya "Birlikte aç"ılınca haber verir (dosyaları `launchFilesTake`
 * verir). Dinlemeyi bırakmak için dönen fonksiyon çağrılır.
 */
export async function onLaunchFiles(handler: () => void): Promise<() => void> {
  if (!isTauri()) return () => {};
  const { listen } = await import("@tauri-apps/api/event");
  return listen(LAUNCH_FILES_EVENT, () => handler());
}

/** Çekirdeğin kütüphane bir taramayla değişince gönderdiği olay (`lib.rs`: LIBRARY_CHANGED_EVENT). */
export const LIBRARY_CHANGED_EVENT = "kutuphane-degisti";

/**
 * Kütüphane kendiliğinden değişince (izlenen klasöre şarkı eklendi, silindi) haber verir.
 * Dinlemeyi bırakmak için dönen fonksiyon çağrılır.
 */
export async function onLibraryChanged(handler: () => void): Promise<() => void> {
  if (!isTauri()) return () => {};
  const { listen } = await import("@tauri-apps/api/event");
  return listen(LIBRARY_CHANGED_EVENT, () => handler());
}

/** Çekirdeğin bir şarkının sözünü zamanlayınca gönderdiği olay (`lib.rs`: LYRICS_ALIGNED_EVENT). */
export const LYRICS_ALIGNED_EVENT = "sozler-zamanlandi";

/**
 * Bir şarkının zamansız sözü arka planda sese oturtulunca şarkının yoluyla haber verir. Dinlemeyi
 * bırakmak için dönen fonksiyon çağrılır.
 */
export async function onLyricsAligned(handler: (path: string) => void): Promise<() => void> {
  if (!isTauri()) return () => {};
  const { listen } = await import("@tauri-apps/api/event");
  return listen<string>(LYRICS_ALIGNED_EVENT, (event) => handler(event.payload));
}

/**
 * Kaldığı yerden sürdürme: kayıtlı oturum (sıra, çalan şarkı, konum). Dosyası bulunmayan şarkılar
 * çekirdekte sıradan çıkarılır (`removed` sayısı); kayıt yoksa ya da tarayıcı önizlemesinde `null`.
 */
export async function sessionLoad(): Promise<RestoredSession | null> {
  if (!isTauri()) return null;
  return invoke<RestoredSession | null>("session_load");
}

/** Yalnızca konumu yazar (küçük dosya; sıra yazılmaz). Şarkı kayıttaki çalan şarkı değilse yok sayılır. */
export async function sessionSavePosition(path: string, positionSecs: number): Promise<void> {
  if (!isTauri()) return;
  await invoke<void>("session_save_position", { path, positionSecs });
}

/** Çalma sırasını ve konumu yazar (bölünmez; bozuk dosya bırakmaz). Yalnızca sıra değişince. */
export async function sessionSave(session: SavedSession): Promise<void> {
  if (!isTauri()) return;
  await invoke<void>("session_save", { session });
}

/**
 * Şarkıyı **duraklatılmış** olarak verilen saniyede yükler (kendiliğinden çalmaz). `false`: bu arada
 * başka bir şarkı açılmıştı, dokunulmadı.
 */
export async function sessionRestoreTrack(path: string, startSecs: number): Promise<boolean> {
  if (!isTauri()) return false;
  return invoke<boolean>("session_restore_track", { path, startSecs });
}

/** Çekirdeğin, medya tuşuna ya da Windows medya kontrollerine basılınca gönderdiği olay. */
export const MEDIA_BUTTON_EVENT = "medya-dugmesi";

/** Windows'un bildirdiği medya düğmesi (`media_keys.rs`: `MediaButton::payload`). */
export type MediaButton =
  "play" | "pause" | "toggle" | "next" | "previous" | "stop" | "seekForward" | "seekBackward";

/** Medya olayı: bir düğme ya da panelin ilerleme çubuğundan istenen konum (saniye). */
export type MediaInput = MediaButton | { seekTo: number };

/**
 * Klavyedeki medya tuşlarına ya da Windows medya kontrollerine (ses düzeyi paneli) basılınca haber
 * verir; program arka plandayken de gelir. Dinlemeyi bırakmak için dönen fonksiyon çağrılır.
 */
export async function onMediaButton(handler: (input: MediaInput) => void): Promise<() => void> {
  if (!isTauri()) return () => {};
  const { listen } = await import("@tauri-apps/api/event");
  return listen<string>(MEDIA_BUTTON_EVENT, (event) => {
    const input = parseMediaPayload(event.payload);
    if (input) handler(input);
  });
}

/**
 * Çekirdeğin, boşluksuz geçilemeyen şarkı sonunda sıradaki şarkıyı kendisi açınca gönderdiği olay
 * (`lib.rs`: PLAYBACK_ADVANCED_EVENT).
 */
export const PLAYBACK_ADVANCED_EVENT = "calma-ilerledi";

/**
 * Çekirdek sıradaki şarkıya kendiliğinden geçince haber verir. Küçültülmüş pencerede WebView
 * zamanlayıcıları yavaşlar (yoklama saniyede bire, sonra dakikada bire iner); olay zamanlayıcıya
 * bağlı değildir. Dinlemeyi bırakmak için dönen fonksiyon çağrılır.
 */
export async function onPlaybackAdvanced(handler: () => void): Promise<() => void> {
  if (!isTauri()) return () => {};
  const { listen } = await import("@tauri-apps/api/event");
  return listen(PLAYBACK_ADVANCED_EVENT, () => handler());
}

/**
 * Çekirdeğin sıradakini açmaya çalışırken eski oturumu kapatıp açamadığında gönderdiği olay
 * (`lib.rs`: PLAYBACK_ADVANCE_FAILED_EVENT). Yük: açılamayan şarkının yolu.
 */
export const PLAYBACK_ADVANCE_FAILED_EVENT = "calma-ilerleyemedi";

/** Çekirdek sıradakini açamayınca haber verir (çalan şarkı kalmadı; arayüz sıradakine geçer). */
export async function onPlaybackAdvanceFailed(
  handler: (path: string) => void,
): Promise<() => void> {
  if (!isTauri()) return () => {};
  const { listen } = await import("@tauri-apps/api/event");
  return listen<string>(PLAYBACK_ADVANCE_FAILED_EVENT, (event) => handler(event.payload));
}

/** Pencereye dosya sürükleme olaylarını dinleyen işlevler. */
export interface DragDropHandlers {
  /** Dosyalar pencerenin üstüne geldi (`true`) ya da gitti/bırakıldı (`false`). */
  onHover: (hovering: boolean) => void;
  /** Dosyalar bırakıldı. */
  onDrop: (paths: string[]) => void;
}

/** Pencereye sürüklenen dosyaları dinler. Dinlemeyi bırakmak için dönen fonksiyon çağrılır. */
export async function onDragDrop(handlers: DragDropHandlers): Promise<() => void> {
  if (!isTauri()) return () => {};
  const { getCurrentWebview } = await import("@tauri-apps/api/webview");
  return getCurrentWebview().onDragDropEvent((event) => {
    switch (event.payload.type) {
      case "enter":
      case "over":
        handlers.onHover(true);
        break;
      case "leave":
        handlers.onHover(false);
        break;
      case "drop":
        handlers.onHover(false);
        handlers.onDrop(event.payload.paths);
        break;
    }
  });
}

/** Tauri komutlarından gelen hatayı (genellikle Türkçe metin) okunur hale getirir. */
export function errorMessage(error: unknown): string {
  if (typeof error === "string") return error;
  if (error instanceof Error) return error.message;
  return "Bilinmeyen bir hata oluştu.";
}
