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
    /// Pomodoro: (calisma mi, kacinci tur 1..=4); None = kapali
    pub pomo: Option<(bool, u8)>,
    /// Pomodoro ayari: calisma dk, mola dk, uzun mola dk, tur sayisi
    pub cfg: PomoAyar,
}

#[derive(Clone, Copy)]
pub struct PomoAyar {
    pub calisma: u32,
    pub mola: u32,
    pub uzun: u32,
    pub tur: u8,
}

impl Default for PomoAyar {
    fn default() -> Self {
        PomoAyar { calisma: 25, mola: 5, uzun: 15, tur: 4 }
    }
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
    /// 25 dk calisma, 5 dk mola; 4 turda bir 15 dk uzun mola.
    pub fn pomodoro_baslat(&mut self) {
        self.pomo = Some((true, 1));
        self.kur(Duration::from_secs(self.cfg.calisma.max(1) as u64 * 60));
    }

    /// Pomodoro'da sure dolunca siradaki evreyi baslatir; (calisma mi, tur, uzun mola mi) doner.
    pub fn pomodoro_sonraki(&mut self) -> Option<(bool, u8, bool)> {
        let (calisma, tur) = self.pomo?;
        let (yeni, sure, uzun) = if calisma {
            if tur >= self.cfg.tur.max(1) { ((false, tur), self.cfg.uzun, true) } else { ((false, tur), self.cfg.mola, false) }
        } else {
            ((true, if tur >= self.cfg.tur.max(1) { 1 } else { tur + 1 }), self.cfg.calisma, false)
        };
        let sure = sure.max(1) as u64;
        self.pomo = Some(yeni);
        self.kur(Duration::from_secs(sure * 60));
        Some((yeni.0, yeni.1, uzun))
    }

    pub fn sifirla(&mut self) {
        self.pomo = None;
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
        tarih: crate::i18n::tarih(z.wDay as u32, z.wMonth as u32, z.wDayOfWeek as u32),
    }
}

/// Saati ayara gore yazar: 24 saat "14:05:09" ya da 12 saat "2:05:09 PM".
pub fn saat_yazi(z: &Zaman, on_iki: bool, saniye: bool) -> String {
    let (s, ek) = if on_iki {
        let h = z.saat % 12;
        (if h == 0 { 12 } else { h }, if z.saat >= 12 { " PM" } else { " AM" })
    } else {
        (z.saat, "")
    };
    let mut y = if on_iki { format!("{}:{:02}", s, z.dakika) } else { format!("{:02}:{:02}", s, z.dakika) };
    if saniye {
        y.push_str(&format!(":{:02}", z.saniye));
    }
    y.push_str(ek);
    y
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
    if !(1..=12).contains(&ay) {
        return 0;
    }
    // Sakamoto: 0 = Pazar
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let y = if ay < 3 { yil - 1 } else { yil };
    let g = (y + y / 4 - y / 100 + y / 400 + T[(ay - 1) as usize] + 1).rem_euclid(7) as u32;
    (g + 6) % 7
}
