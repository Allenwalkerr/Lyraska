pub type Sample = f64;
#[path = "../../../../../../src-tauri/src/audio/biquad.rs"]
pub mod biquad;
pub mod loudness {
    pub const SHORT_TERM_WINDOW_SECS: f64 = 3.0;
    pub const SHORT_TERM_HOP_SECS: f64 = 0.1;
    pub struct Out {
        pub true_peak_dbtp: f64,
    }
    pub struct LoudnessMeter;
    impl LoudnessMeter {
        pub fn new(_r: u32, _c: usize) -> Self {
            Self
        }
        pub fn add(&mut self, _f: &[f64]) {}
        pub fn finish(self) -> Option<Out> {
            None
        }
    }
}
pub mod crossfade;
