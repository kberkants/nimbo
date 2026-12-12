//! Uyari sesleri: Windows'un standart "ding"i yerine programin kendi urettigi yumusak, can benzeri sesler.
//! Ses dosyasi yok: her ses birkac notadan, anlik olarak hesaplanir (44.1 kHz, tek kanal) ve
//! bellekteki WAV olarak calinir. Calma ayri bir is parcaciginda olur, ada beklemez.

use std::f32::consts::TAU;

use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ses {
    /// Zamanlayici doldu: yukselen dort notali can, iki kez
    SureDoldu,
    /// Cihaz baglandi: kisa yukselen iki nota
    Baglandi,
    /// Pil doldu: yukselen uclu
    Doldu,
    /// Pil azaldi: inen uclu
    Azaldi,
    /// Pil bitmek uzere: kalin, iki kez tekrarlanan inis
    Kritik,
}

const HZ: u32 = 44_100;
/// Ayni anda tek ses: ust uste binmesin
static CALIYOR: AtomicBool = AtomicBool::new(false);

/// (baslangic sn, frekans Hz, ses yuksekligi 0-1, sonme suresi sn)
type Nota = (f32, f32, f32, f32);

fn notalar(s: Ses) -> Vec<Nota> {
    // C6=1046.5 D6=1174.7 E6=1318.5 G6=1568 A6=1760 C7=2093 / C5=523.3 E5=659.3 G5=784 A4=440
    match s {
        Ses::SureDoldu => {
            let mut v = Vec::new();
            for (k, t0) in [0.0f32, 1.05].into_iter().enumerate() {
                let y = if k == 0 { 1.0 } else { 0.8 };
                for (i, f) in [1046.5f32, 1318.5, 1568.0, 2093.0].into_iter().enumerate() {
                    v.push((t0 + i as f32 * 0.13, f, y * (1.0 - i as f32 * 0.08), 0.9));
                }
            }
            v
        }
        Ses::Baglandi => vec![(0.0, 1318.5, 0.8, 0.35), (0.09, 1975.5, 0.7, 0.5)],
        Ses::Doldu => vec![(0.0, 1046.5, 0.8, 0.5), (0.12, 1318.5, 0.8, 0.5), (0.24, 1568.0, 0.85, 0.9)],
        Ses::Azaldi => vec![(0.0, 784.0, 0.8, 0.45), (0.16, 659.3, 0.8, 0.45), (0.32, 523.3, 0.85, 0.8)],
        Ses::Kritik => {
            let mut v = Vec::new();
            for t0 in [0.0f32, 0.55] {
                v.push((t0, 659.3, 0.9, 0.35));
                v.push((t0 + 0.15, 440.0, 0.95, 0.5));
            }
            v
        }
    }
}

/// Notalardan 16 bit PCM ornekler (marimba tini: bir oktav pes, tahta gibi kisa ve sicak).
fn ornekler(notalar: &[Nota]) -> Vec<i16> {
    let (carpan, sonme_k, giris_sn) = (0.5f32, 0.45f32, 0.002f32);
    let notalar: Vec<Nota> = notalar.iter().map(|&(t, f, y, d)| (t, f * carpan, y, d * sonme_k)).collect();
    let son = notalar.iter().map(|n| n.0 + n.3 * 1.6).fold(0.0f32, f32::max) + 0.05;
    let n = (son * HZ as f32) as usize;
    let mut v = vec![0f32; n];
    for &(t0, f, y, sonme) in &notalar {
        let bas = (t0 * HZ as f32) as usize;
        let boy = ((sonme * 1.6) * HZ as f32) as usize;
        for i in 0..boy.min(n.saturating_sub(bas)) {
            let t = i as f32 / HZ as f32;
            let giris = (t / giris_sn).min(1.0);
            let zarf = giris * (-t * 4.5 / sonme).exp();
            let faz = TAU * f * t;
            let s = faz.sin() + 0.35 * (3.93 * faz).sin() * (-t * 30.0).exp() + 0.1 * (9.2 * faz).sin() * (-t * 60.0).exp();
            v[bas + i] += s * zarf * y;
        }
    }
    olcekle(v)
}

/// Sona dogru sifira in ki tik sesi olmasin, sonra olcekle.
fn olcekle(v: Vec<f32>) -> Vec<i16> {
    let n = v.len();
    let tepe = v.iter().fold(0f32, |m, x| m.max(x.abs())).max(1e-6);
    let kazanc = 0.32 / tepe;
    let kuyruk = (0.02 * HZ as f32) as usize;
    v.iter()
        .enumerate()
        .map(|(i, x)| {
            let k = if i + kuyruk > n { (n - i) as f32 / kuyruk as f32 } else { 1.0 };
            (x * kazanc * k * 32767.0) as i16
        })
        .collect()
}

fn wav(ornek: &[i16]) -> Vec<u8> {
    let veri = (ornek.len() * 2) as u32;
    let mut w = Vec::with_capacity(44 + veri as usize);
    w.extend_from_slice(b"RIFF");
    w.extend_from_slice(&(36 + veri).to_le_bytes());
    w.extend_from_slice(b"WAVEfmt ");
    w.extend_from_slice(&16u32.to_le_bytes());
    w.extend_from_slice(&1u16.to_le_bytes()); // PCM
    w.extend_from_slice(&1u16.to_le_bytes()); // tek kanal
    w.extend_from_slice(&HZ.to_le_bytes());
    w.extend_from_slice(&(HZ * 2).to_le_bytes());
    w.extend_from_slice(&2u16.to_le_bytes());
    w.extend_from_slice(&16u16.to_le_bytes());
    w.extend_from_slice(b"data");
    w.extend_from_slice(&veri.to_le_bytes());
    for o in ornek {
        w.extend_from_slice(&o.to_le_bytes());
    }
    w
}

/// Sesi arka planda cal. Baska bir ses caliyorsa bu atlanir.
pub fn cal(s: Ses) {
    if CALIYOR.swap(true, Ordering::AcqRel) {
        return;
    }
    let basladi = std::thread::Builder::new().name("ses".into()).stack_size(128 * 1024).spawn(move || {
        let w = wav(&ornekler(&notalar(s)));
        unsafe {
            use windows::Win32::Media::Audio::{PlaySoundW, SND_MEMORY, SND_NODEFAULT, SND_SYNC};
            let _ = PlaySoundW(windows::core::PCWSTR(w.as_ptr() as *const u16), None, SND_MEMORY | SND_SYNC | SND_NODEFAULT);
        }
        CALIYOR.store(false, Ordering::Release);
    });
    if basladi.is_err() {
        CALIYOR.store(false, Ordering::Release);
    }
}

#[cfg(test)]
mod testler {
    use super::*;
    #[test]
    fn sesler_uretilir() {
        for s in [Ses::SureDoldu, Ses::Baglandi, Ses::Doldu, Ses::Azaldi, Ses::Kritik] {
            assert!(wav(&ornekler(&notalar(s))).len() > 1000);
        }
    }
}
