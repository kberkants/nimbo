//! Zamanlayici ve kronometre.

use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Zamanlayici {
    /// Calisiyorsa bitis ani
    pub bitis: Option<Instant>,
    /// Duraklatilmissa kalan sure
    pub duran: Option<Duration>,
    /// Son kurulan sure (sifirlayinca buna doner)
    pub kurulan: Duration,
}

impl Zamanlayici {
    pub fn kur(&mut self, d: Duration) {
        self.kurulan = d;
        self.bitis = Some(Instant::now() + d);
        self.duran = None;
    }

    /// Calisiyorsa duraklat, duruyorsa devam et, hic kurulmadiysa son sureyle baslat.
    pub fn baslat_durdur(&mut self) {
        if let Some(b) = self.bitis.take() {
            self.duran = Some(b.saturating_duration_since(Instant::now()));
        } else if let Some(k) = self.duran.take() {
            self.bitis = Some(Instant::now() + k);
        } else if !self.kurulan.is_zero() {
            self.kur(self.kurulan);
        }
    }

    /// Calisiyor ya da duraklatilmissa kurulan sureye doner; zaten bostaysa sureyi 00:00 yapar.
    pub fn sifirla(&mut self) {
        if self.bitis.is_none() && self.duran.is_none() {
            self.kurulan = Duration::ZERO;
        }
        self.bitis = None;
        self.duran = None;
    }

    pub fn calisiyor(&self) -> bool {
        self.bitis.is_some()
    }

    pub fn kalan(&self) -> Duration {
        match (self.bitis, self.duran) {
            (Some(b), _) => b.saturating_duration_since(Instant::now()),
            (None, Some(d)) => d,
            _ => self.kurulan,
        }
    }

    /// Sure doldu mu? Dolduysa durumu sifirlar ve bir kez true doner.
    pub fn doldu_mu(&mut self) -> bool {
        if self.bitis.is_some_and(|b| b <= Instant::now()) {
            self.bitis = None;
            self.duran = None;
            return true;
        }
        false
    }
}

#[derive(Default)]
pub struct Kronometre {
    pub baslangic: Option<Instant>,
    pub birikmis: Duration,
}

impl Kronometre {
    pub fn baslat_durdur(&mut self) {
        match self.baslangic.take() {
            Some(b) => self.birikmis += b.elapsed(),
            None => self.baslangic = Some(Instant::now()),
        }
    }
    pub fn sifirla(&mut self) {
        self.baslangic = None;
        self.birikmis = Duration::ZERO;
    }
    pub fn calisiyor(&self) -> bool {
        self.baslangic.is_some()
    }
    pub fn gecen(&self) -> Duration {
        self.birikmis + self.baslangic.map(|b| b.elapsed()).unwrap_or_default()
    }
}

/// 04:59 ya da 1:02:03
pub fn sure_yazi(d: Duration) -> String {
    let s = d.as_secs();
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
    } else {
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}

/// Zamanlayici gosterimi: kalan sureyi yukari yuvarla (04:59,2 -> 05:00 degil 04:59 gorunur ama 0'da biter)
pub fn kalan_yazi(d: Duration) -> String {
    let s = d.as_millis().div_ceil(1000) as u64;
    sure_yazi(Duration::from_secs(s))
}

/// 12:07,4
pub fn krono_yazi(d: Duration) -> String {
    let ds = d.as_millis() / 100;
    let s = ds / 10;
    if s >= 3600 {
        format!("{}:{:02}:{:02},{}", s / 3600, (s / 60) % 60, s % 60, ds % 10)
    } else {
        format!("{:02}:{:02},{}", s / 60, s % 60, ds % 10)
    }
}

pub struct Zaman {
    pub yil: i32,
    pub ay: u32,
    pub gun: u32,
    pub saat: u16,
    pub dakika: u16,
    pub saniye: u16,
    pub tarih: String,
}

pub fn simdi() -> Zaman {
    let z = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    Zaman {
        yil: z.wYear as i32,
        ay: z.wMonth as u32,
        gun: z.wDay as u32,
        saat: z.wHour,
        dakika: z.wMinute,
        saniye: z.wSecond,
        tarih: crate::dil::tarih(z.wDay as u32, z.wMonth as u32, z.wDayOfWeek as u32),
    }
}

pub fn ay_gun_sayisi(yil: i32, ay: u32) -> u32 {
    match ay {
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (yil % 4 == 0 && yil % 100 != 0) || yil % 400 == 0 { 29 } else { 28 }
        }
        _ => 31,
    }
}

/// Ayin 1'i haftanin kacinci gunu (0 = Pazartesi).
pub fn ilk_gun(yil: i32, ay: u32) -> u32 {
    // Sakamoto: 0 = Pazar
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let y = if ay < 3 { yil - 1 } else { yil };
    let g = (y + y / 4 - y / 100 + y / 400 + T[(ay - 1) as usize] + 1).rem_euclid(7) as u32;
    (g + 6) % 7
}
