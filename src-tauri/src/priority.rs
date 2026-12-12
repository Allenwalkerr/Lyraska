//! Arka plan işlerinin iş parçacığı önceliği (yalnızca Windows; öbür sistemlerde hiçbir şey yapmaz).
//!
//! Kütüphanenin arka plan analizi ve sözleri zamanlama işi ağır ve acelesizdir: çekirdeklerin yarısını tutabilir. Bu
//! işler Windows'ta **normalin altında** çalışır ([`lower_current`]); arayüz, şarkıyı çözen iş parçacığı ve çalan
//! şarkının analizi normal öncelikte kalır, ses çıkışı zaten MMCSS "Pro Audio"dadır (`output/wasapi.rs`). Çekirdek
//! boşsa düşük öncelikli iş yine tam hızla ilerler; yalnızca sıra kavgasında geri çekilir.
//!
//! Windows'ta yeni iş parçacığı açanın önceliğini almaz (sürecin önceliğiyle başlar). Arka plan işinin açtığı
//! yardımcı iş parçacıkları (söz modelinin pencereleri, ritim, ton ve davul ağları) bu yüzden açanın önceliğini açıkça
//! kopyalar: açmadan önce [`current`], açılan iş parçacığının başında [`Level::apply`]. Çalan şarkının analizi aynı
//! yardımcıları normal öncelikten çağırır; onlar da normal kalır.
//!
//! İşletim sistemi çağrısı `thread-priority` crate'inde (MIT); bu modülde `unsafe` yoktur.

/// Bir iş parçacığının önceliği: açılan yardımcı iş parçacığına taşınır.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Level(Inner);

#[cfg(windows)]
type Inner = Option<thread_priority::ThreadPriority>;
#[cfg(not(windows))]
type Inner = ();

/// Bu iş parçacığını arka plan önceliğine (Windows'ta `THREAD_PRIORITY_BELOW_NORMAL`) indirir. Başarısızlık hata
/// değildir: iş normal öncelikle sürer, günlüğe bir satır yazılır.
pub fn lower_current() {
    #[cfg(windows)]
    {
        use thread_priority::{
            set_current_thread_priority, ThreadPriority, ThreadPriorityOsValue,
            WinAPIThreadPriority,
        };
        let below = ThreadPriority::Os(ThreadPriorityOsValue::from(
            WinAPIThreadPriority::BelowNormal,
        ));
        if let Err(e) = set_current_thread_priority(below) {
            crate::diagnostics::info(&format!(
                "Arka plan işinin önceliği düşürülemedi, normal öncelikle sürüyor: {e:?}"
            ));
        }
    }
}

/// Bu iş parçacığının önceliği (okunamazsa "dokunma": [`Level::apply`] hiçbir şey yapmaz).
pub fn current() -> Level {
    #[cfg(windows)]
    {
        Level(thread_priority::get_current_thread_priority().ok())
    }
    #[cfg(not(windows))]
    {
        Level(())
    }
}

impl Level {
    /// Bu iş parçacığına aynı önceliği verir (yardımcı iş parçacığının başında). Başarısızlık sessizdir: yardımcı
    /// normal öncelikle çalışır (açanınki zaten günlüğe yazıldı).
    pub fn apply(self) {
        #[cfg(windows)]
        if let Some(priority) = self.0 {
            let _ = thread_priority::set_current_thread_priority(priority);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oncelik_her_sistemde_paniksiz_tasinir() {
        std::thread::spawn(|| {
            lower_current();
            let level = current();
            std::thread::spawn(move || {
                level.apply();
                assert_eq!(current(), level);
            })
            .join()
            .unwrap();
        })
        .join()
        .unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn arka_plan_onceligi_yardimciya_tasinir_kendiliginden_tasinmaz() {
        use thread_priority::{ThreadPriority, ThreadPriorityOsValue, WinAPIThreadPriority};
        let os = |p| Level(Some(ThreadPriority::Os(ThreadPriorityOsValue::from(p))));
        std::thread::spawn(move || {
            assert_eq!(current(), os(WinAPIThreadPriority::Normal));
            lower_current();
            let level = current();
            assert_eq!(level, os(WinAPIThreadPriority::BelowNormal));
            // Windows'ta yeni iş parçacığı açanın önceliğini almaz: kopyalamak gerekir.
            let fresh = std::thread::spawn(current).join().unwrap();
            assert_eq!(fresh, os(WinAPIThreadPriority::Normal));
            let inherited = std::thread::spawn(move || {
                level.apply();
                current()
            })
            .join()
            .unwrap();
            assert_eq!(inherited, os(WinAPIThreadPriority::BelowNormal));
        })
        .join()
        .unwrap();
    }
}
