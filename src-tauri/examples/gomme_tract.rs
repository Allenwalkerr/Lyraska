//! S3b: bir ses gömme modelinin (ONNX) programın tract'ıyla çalıştırılması (araştırma aracı; ürün kodu değil).
//! Python'daki çıktıyla sayısal eşitliği göstermek ve tract'taki hızı ölçmek için:
//! `docs/arastirma/tini-olcum/S3B-ON-KAYIT.md` "Rust/tract eşitliği".
//!
//! `gomme_tract <model.onnx> <giriş.f32> <şekil, ör. 1,960000> <çıkış.f32> [tekrar]`
//!
//! Giriş ve çıkış küçük sonlu (little-endian) ham f32 dosyalarıdır. Model ilk çıkışının hepsini yazar;
//! `tekrar` (varsayılan 1) kez çalıştırılır, ortanca süre yazılır.

use std::time::Instant;
use tract_onnx::prelude::*;

fn main() {
    if let Err(e) = run() {
        eprintln!("hata: {e}");
        std::process::exit(1);
    }
}

fn run() -> TractResult<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 4 {
        return Err(TractError::msg(
            "kullanım: gomme_tract <model.onnx> <giriş.f32> <şekil> <çıkış.f32> [tekrar]",
        ));
    }
    let shape: Vec<usize> = args[2]
        .split(',')
        .map(|s| s.trim().parse::<usize>())
        .collect::<Result<_, _>>()?;
    let bytes = std::fs::read(&args[0])?;
    let raw = std::fs::read(&args[1])?;
    let input: Vec<f32> = raw
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect();
    let repeats: usize = args.get(4).map_or(Ok(1), |s| s.parse())?;
    let t0 = Instant::now();
    let plan = tract_onnx::onnx()
        .with_ignore_output_shapes(true)
        .with_ignore_value_info(true)
        .model_for_read(&mut bytes.as_slice())?
        .with_input_fact(0, f32::fact(&shape).into())?
        .into_optimized()?
        .into_runnable()?;
    let load = t0.elapsed().as_secs_f64();
    let tensor: Tensor = tract_ndarray::ArrayD::from_shape_vec(shape.clone(), input)?.into();
    let mut times = Vec::new();
    let mut output = Vec::new();
    for _ in 0..repeats.max(1) {
        let t = Instant::now();
        let out = plan.run(tvec!(tensor.clone().into()))?;
        times.push(t.elapsed().as_secs_f64());
        output = out[0]
            .to_plain_array_view::<f32>()?
            .iter()
            .copied()
            .collect();
    }
    times.sort_by(f64::total_cmp);
    let le: Vec<u8> = output.iter().flat_map(|v| v.to_le_bytes()).collect();
    std::fs::write(&args[3], le)?;
    println!(
        "yükleme + iyileştirme {load:.2} sn; çalıştırma ortancası {:.3} sn ({} tekrar); çıkış {} değer",
        times[times.len() / 2],
        times.len(),
        output.len()
    );
    Ok(())
}
