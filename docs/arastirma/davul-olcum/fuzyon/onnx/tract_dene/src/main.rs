//! LarsNet kick maskesi (ONNX) tract'ta: giriş [1, 2, 2048, 512] f32, çıktı aynı boyda; süre üç çalıştırmanın en iyisi.
use std::time::Instant;
use tract_onnx::prelude::*;

fn main() -> TractResult<()> {
    let args: Vec<String> = std::env::args().collect();
    let (model_path, input_path, output_path) = (&args[1], &args[2], &args[3]);
    let shape = [1usize, 2, 2048, 512];
    let t0 = Instant::now();
    let model = tract_onnx::onnx()
        .model_for_path(model_path)?
        .with_input_fact(0, f32::fact(shape).into())?
        .into_optimized()?
        .into_runnable()?;
    let load = t0.elapsed().as_secs_f64();
    let bytes = std::fs::read(input_path)?;
    let data: Vec<f32> = bytes
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect();
    let input: Tensor = tract_ndarray::Array4::from_shape_vec(shape, data)?.into();
    let mut best = f64::INFINITY;
    let mut out = None;
    for _ in 0..3 {
        let t = Instant::now();
        let r = model.run(tvec!(input.clone().into()))?;
        best = best.min(t.elapsed().as_secs_f64());
        out = Some(r);
    }
    let out = out.ok_or("çıktı yok")?;
    let y = out[0].to_array_view::<f32>()?;
    let mut buf = Vec::with_capacity(y.len() * 4);
    for v in y.iter() {
        buf.extend_from_slice(&v.to_le_bytes());
    }
    std::fs::write(output_path, buf)?;
    println!("{{\"yukleme_sn\": {load:.3}, \"calistirma_sn\": {best:.3}, \"cikti_boyu\": {:?}}}", y.shape());
    Ok(())
}
