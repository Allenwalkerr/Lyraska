//! Müzik kütüphanesi.
//!
//! - [`db`]: SQLite veritabanı (kaynaklar, şarkılar, arama).
//! - [`scan`]: kaynakları tarayıp veritabanını güncel tutan tarama.
//!
//! Kütüphaneye "kaynak" eklenir: bir klasör (alt klasörleriyle birlikte) ya da
//! tek bir şarkı dosyası. İkisi de aynı şekilde taranır, güncellenir ve çıkarılır.
//! - [`auto_dj`]: Otomatik DJ paneli için çekirdek katmanı: seçiciyi arayüz biçimine çevirir (durumsuz).
//! - [`feature_card`]: şarkı başına özellik kartı (etiket, tür, yıl, tempo, ton, enerji, drop, dinleme; Otomatik
//!   DJ'in seçicisi bunu okur).
//! - [`selector`]: sessiz seçici (Otomatik DJ S4): özellik kartlarından açıklamalı şarkı sırası kurar.
//! - [`listening`]: dinleme günlüğü (hangi şarkı ne kadar dinlendi, nasıl bitti; yalnızca yerel, silinebilir).
//! - [`covers`]: kullanıcının albümlere seçtiği kapaklar (veri klasöründe; müzik dosyalarına dokunulmaz).
//! - [`user_lyrics`]: kullanıcının yapıştırıp düzenlediği şarkı sözleri (veri klasöründe `sozler/`).
//! - [`lyrics_online`]: sözü internette (LRCLIB) arama; programın ağa çıkan tek yeri, yalnızca kullanıcı
//!   isteyince.
//! - [`service`]: veritabanı + arka plan taraması; Tauri komutlarının kullandığı katman.
//! - [`watch`]: klasör izleme; sonradan eklenen, değişen ya da silinen şarkılar kendiliğinden taranır.
//!
//! Veritabanı kullanıcının bilgisayarında, makineye özgü uygulama veri klasöründe durur
//! (`%LOCALAPPDATA%\io.github.gozlemesevdalisi.lyraska\library.sqlite3`; bkz. `data_dirs`). İnternet
//! gerekmez.

pub mod auto_dj;
pub mod covers;
pub mod db;
pub mod feature_card;
pub mod listening;
pub mod lyrics_online;
pub mod playlist_file;
pub mod playlists;
pub mod scan;
pub mod selector;
pub mod service;
pub mod user_lyrics;
pub mod watch;

use std::path::{Component, Path};

use thiserror::Error;

pub use db::{AlbumRow, ArtistRow, FolderRow, Library, TrackRow};
pub use service::{DropOutcome, LibraryService, LibraryStatus};

/// Kütüphane hataları. Mesajlar doğrudan kullanıcıya gösterilir.
#[derive(Debug, Error)]
pub enum LibraryError {
    #[error("Kütüphane veritabanı hatası: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("{0}")]
    Schema(#[from] crate::storage::SchemaError),
    #[error("Klasör okunamadı: {0}")]
    Io(#[from] std::io::Error),
    #[error("Bu zaten kütüphanede.")]
    FolderExists,
    #[error("Bu zaten kütüphanede: \"{0}\" klasörünün içinde.")]
    AlreadyCovered(String),
    #[error("Bulunamadı (taşınmış ya da silinmiş olabilir): {0}")]
    FolderMissing(String),
    #[error("Bu dosya türü desteklenmiyor: {0}")]
    UnsupportedFile(String),
    #[error("Çalma listesi bulunamadı (silinmiş olabilir).")]
    PlaylistMissing,
    #[error("Çalma listesinin adı boş olamaz.")]
    PlaylistNameEmpty,
    #[error("Çalma listesi dosyası okunamadı: {0}")]
    PlaylistFile(String),
}

/// `parent` yolu `child` yolunu kapsıyor mu (aynı yol ya da onun içinde mi)?
/// Bileşen bileşen karşılaştırılır: "D:/Müzik", "D:/Müzik 2" klasörünü kapsamaz.
/// Windows'ta büyük/küçük harf farkı yok sayılır.
pub fn path_covers(parent: &Path, child: &Path) -> bool {
    let mut child_parts = child.components().filter(|c| *c != Component::CurDir);
    parent
        .components()
        .filter(|c| *c != Component::CurDir)
        .all(|p| child_parts.next().is_some_and(|c| same_component(p, c)))
}

fn same_component(a: Component<'_>, b: Component<'_>) -> bool {
    let (a, b) = (
        a.as_os_str().to_string_lossy(),
        b.as_os_str().to_string_lossy(),
    );
    if cfg!(windows) {
        a.to_lowercase() == b.to_lowercase()
    } else {
        a == b
    }
}

/// Aramada kullanılan sadeleştirilmiş metin: küçük harf, Türkçe harfler ve
/// aksanlar sade karşılıklarına çevrilir ("Şebnem Ferah" → "sebnem ferah").
/// Böylece Türkçe klavyesi olmayan biri de "sebnem" yazarak bulabilir.
pub fn search_key(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        let folded = match ch {
            'I' | 'ı' | 'İ' | 'i' | 'Í' | 'í' | 'Ì' | 'ì' | 'Î' | 'î' | 'Ï' | 'ï' => 'i',
            'Ş' | 'ş' | 'Ś' | 'ś' | 'Š' | 'š' => 's',
            'Ç' | 'ç' | 'Ć' | 'ć' | 'Č' | 'č' => 'c',
            'Ğ' | 'ğ' => 'g',
            'Ö' | 'ö' | 'Ó' | 'ó' | 'Ò' | 'ò' | 'Ô' | 'ô' | 'Õ' | 'õ' | 'Ø' | 'ø' => {
                'o'
            }
            'Ü' | 'ü' | 'Ú' | 'ú' | 'Ù' | 'ù' | 'Û' | 'û' => 'u',
            'Á' | 'á' | 'À' | 'à' | 'Â' | 'â' | 'Ä' | 'ä' | 'Ã' | 'ã' | 'Å' | 'å' => {
                'a'
            }
            'É' | 'é' | 'È' | 'è' | 'Ê' | 'ê' | 'Ë' | 'ë' => 'e',
            'Ñ' | 'ñ' => 'n',
            'Ý' | 'ý' | 'Ÿ' | 'ÿ' => 'y',
            'Ž' | 'ž' => 'z',
            other => {
                out.extend(other.to_lowercase());
                continue;
            }
        };
        out.push(folded);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yol_kapsama_bilesen_bilesen_karsilastirilir() {
        let covers = |a: &str, b: &str| path_covers(Path::new(a), Path::new(b));
        assert!(covers("/muzik", "/muzik"));
        assert!(covers("/muzik", "/muzik/rock/a.mp3"));
        assert!(covers("/muzik/", "/muzik/a.mp3"));
        assert!(
            !covers("/muzik", "/muzik 2/a.mp3"),
            "benzer adlı kardeş klasör"
        );
        assert!(!covers("/muzik/rock", "/muzik"));
        assert!(!covers("/muzik/a.mp3", "/muzik/a.mp3.bak"));
    }

    #[test]
    fn turkce_harfler_ve_aksanlar_sadelesir() {
        assert_eq!(search_key("Şebnem Ferah"), "sebnem ferah");
        assert_eq!(search_key("IŞIK İÇİN ĞÖÜ"), "isik icin gou");
        assert_eq!(search_key("Beyoncé – Déjà Vu"), "beyonce – deja vu");
        assert_eq!(search_key("Sigur Rós"), "sigur ros");
    }
}
