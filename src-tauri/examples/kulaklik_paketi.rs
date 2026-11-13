//! Kulaklık paketi dosyasını üretir: AutoEq klasöründeki (ya da onun `results/` klasöründeki) hazır
//! profillerden tek bir `kulaklik-paketi.json` (geliştirici aracı: paket biçimini sınamak, ölçmek). Sahibi
//! paketi kendi bilgisayarında `kulaklik-paketi/hazirla.ps1` ile hazırlar ve klasörü Lyraska'da seçer;
//! program aynı paketi kendisi üretir. Dosya depoya, kurulum dosyasına, test-surumu Release'ine ve
//! herkese açık hiçbir yere girmez (`.gitignore`, `check:rules`; bkz. `src/headphone_package.rs`,
//! `docs/LISANSLAR.md`).
//!
//! Kullanım: `cargo run --release --example kulaklik_paketi -- <AutoEq klasörü> <çıkış.json> [AutoEq commit]`
//!
//! AutoEq'in yalnızca profillerini indirmek için (birkaç MB; deponun tamamı çok büyük):
//!
//! ```sh
//! git clone --depth 1 --filter=blob:none --sparse https://github.com/jaakkopasanen/AutoEq.git
//! cd AutoEq && git sparse-checkout set --no-cone '/results/*/*/*/*ParametricEQ.txt'
//! ```

use std::path::Path;

use lyraska_lib::headphone_package::{build_from_autoeq, Package};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("kullanım: kulaklik_paketi <AutoEq klasörü> <çıkış.json> [AutoEq commit]");
        std::process::exit(2);
    }
    let (mut file, skipped) = build_from_autoeq(Path::new(&args[1]))?;
    file.source_commit = args.get(3).cloned();
    let bytes = serde_json::to_vec(&file)?;
    // Program kurarken ne denetliyorsa burada da: üretilen dosya kurulabilir olmalı.
    let package = Package::from_bytes(&bytes)?;
    std::fs::write(&args[2], &bytes)?;
    println!(
        "{} profil yazıldı ({skipped} okunamadığı için atlandı), {:.1} MB: {}",
        package.len(),
        bytes.len() as f64 / 1e6,
        args[2]
    );
    Ok(())
}
