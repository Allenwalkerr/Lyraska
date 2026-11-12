//! Ölçüm tezgâhı için ana paketin üç dosyasını (`biquad.rs`, `crossfade/{measure,synthetic}.rs`) olduğu
//! gibi alan ince sarmalayıcı: ana paketi (tauri, symphonia...) derlemeden aynı kodu kullanır.
//! `loudness` yalnızca `measure.rs`'in true_peak ölçüsü için gerekir (burada kullanılmaz), kısa bir taslaktır.
//! Not: `#[path]` yolları dosyanın bulunduğu dizine göredir.
#![allow(dead_code, clippy::all)]
pub mod audio;
