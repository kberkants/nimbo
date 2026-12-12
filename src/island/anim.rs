//! Gecis animasyonunun kare is parcacigi.

use super::*;

/// Gecis suruyor mu (kare dizisi bunu goruce durur).
pub(super) static ANIM_SURUYOR: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Kalici animasyon is parcacigi: animasyon yokken uyur, baslayinca uyanir (her seferinde yeni is parcacigi acilmaz).
pub(super) static ANIM_ISCI: std::sync::OnceLock<std::thread::Thread> = std::sync::OnceLock::new();

/// Gecis boyunca her ekran yenilemesinde pencereye "bir kare ciz" haberi gonderir.
/// Windows'un sayaci ~15.6 ms adimli oldugu icin saniyede 60 kareyi gecemiyordu; DwmFlush ekranin
/// bir sonraki yenilenmesini bekler. Mesaj en fazla 12.5 ms'de bir gonderilir (180 Hz ekranda
/// bos mesajlarla ana is parcacigini yormamak icin).
pub(super) fn anim_kare_baslat(hwnd: HWND) {
    use std::sync::atomic::Ordering;
    let h = hwnd.0 as isize;
    let isci = ANIM_ISCI.get_or_init(|| {
        std::thread::Builder::new()
            .name("anim".into())
            .stack_size(128 * 1024)
            .spawn(move || {
                let hwnd = HWND(h as _);
                let mut son = Instant::now();
                loop {
                    if !ANIM_SURUYOR.load(Ordering::Relaxed) {
                        std::thread::park();
                        continue;
                    }
                    unsafe {
                        if windows::Win32::Graphics::Dwm::DwmFlush().is_err() {
                            std::thread::sleep(Duration::from_millis(8));
                        }
                        if ANIM_SURUYOR.load(Ordering::Relaxed) && son.elapsed() >= Duration::from_micros(12_500) {
                            son = Instant::now();
                            let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                                Some(hwnd),
                                windows::Win32::UI::WindowsAndMessaging::WM_TIMER,
                                windows::Win32::Foundation::WPARAM(ZAMAN_ANIM),
                                LPARAM(0),
                            );
                        }
                    }
                }
            })
            .expect("anim thread")
            .thread()
            .clone()
    });
    ANIM_SURUYOR.store(true, Ordering::Relaxed);
    isci.unpark();
}
