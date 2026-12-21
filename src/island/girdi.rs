//! Girdi: fare, tus, tekerlek, tiklama, surukleme ve disaridan gelen olaylar.

use super::*;

impl Ada {
    pub fn fare_hareket(&mut self, px: i32, py: i32, ayar: &Ayarlar) {
        self.fare = (px as f32 / self.olcek, py as f32 / self.olcek);
        if let Some((bas, konum, basladi)) = self.tasima {
            let p = imlec();
            let (dx, dy) = (p.x - bas.x, p.y - bas.y);
            if basladi || dx.abs() > 6 || dy.abs() > 6 {
                self.tasima = Some((bas, konum, true));
                self.konum = POINT { x: konum.x + dx, y: konum.y + dy };
                unsafe {
                    let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), self.konum.x, self.konum.y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
                }
                return;
            }
        }
        if let Some((bx, _)) = self.kaynak_kay {
            let mut dx = self.fare.0 - bx;
            // ilk / son kaynakta disari cekince lastik gibi direnir
            let i = self.kaynak_sira();
            if (dx > 0.0 && i == 0) || (dx < 0.0 && i + 1 >= self.kaynaklar.len()) {
                dx = (dx * 0.25).clamp(-36.0, 36.0);
            }
            self.kaynak_kay = Some((bx, dx));
            if !self.anim {
                self.ciz();
            }
            return;
        }
        if self.cark.acik {
            let (mx, my) = self.cark.merkez;
            self.cark.secili = cark::yon_sec(self.fare.0 - mx, self.fare.1 - my);
            if !self.anim {
                self.ciz();
            }
            return;
        }
        if let Some((bx, by)) = self.cip_tut {
            if (self.fare.0 - bx).abs() > 6.0 || (self.fare.1 - by).abs() > 6.0 {
                self.raf_cikar = self.cip.as_ref().map(|c| c.yol.clone());
                self.cip_tut = None;
                unsafe {
                    let _ = windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture();
                }
            }
            return;
        }
        if let Some((i, bx, by)) = self.raf_tut {
            if (self.fare.0 - bx).abs() > 6.0 || (self.fare.1 - by).abs() > 6.0 {
                self.raf_cikar = self.raf.dosyalar.get(i).cloned();
                self.raf_tut = None;
                unsafe {
                    let _ = windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture();
                }
            }
            return;
        }
        if let Some((i, bas_y, tasindi)) = self.pano_surukle {
            let y = self.fare.1;
            if tasindi || (y - bas_y).abs() > 5.0 {
                let ust = 48.0 + 26.0;
                let gorunen = self.pano_gorunen();
                let bas = self.pano_kaydir.min(gorunen.len().saturating_sub(5));
                let satir = ((y - ust) / 26.0).floor().max(0.0) as usize;
                let hedef = gorunen
                    .get((bas + satir).min(gorunen.len().saturating_sub(1)))
                    .copied()
                    .unwrap_or(i);
                let yeni = self.pano.tasi(i, hedef);
                self.pano_surukle = Some((yeni, bas_y, true));
                self.pano_kopyalanan = None;
                if !self.anim {
                    self.ciz();
                }
            }
            return;
        }
        if let Some((r, e)) = self.surukle.clone() {
            self.kaydirici(r, e, self.fare.0, self.fare.1);
            if !self.anim {
                self.ciz();
            }
            return;
        }
        unsafe {
            let _ = KillTimer(Some(self.hwnd), ZAMAN_KAPAT);
        }
        // Fare cikip 400 ms icinde geri girerse fare_ustunde hala true olur; takibi yine de yeniden
        // kur, yoksa bir sonraki cikis haberi gelmez ve ada acik kalir.
        if !self.izleniyor {
            self.izleniyor = true;
            let mut t = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: self.hwnd,
                dwHoverTime: 0,
            };
            unsafe {
                let _ = TrackMouseEvent(&mut t);
            }
        }
        if !self.fare_ustunde {
            self.fare_ustunde = true;
            self.guncelle(ayar);
            return;
        }
        // ustune gelinen sekmeye gec
        let mut zorla = false;
        if self.gorunum == Gorunum::Acik {
            let (x, y) = self.fare;
            if let Some(&(_, s)) = self.sekme_kutulari.iter().find(|(r, _)| icinde(r, x, y)).filter(|_| !self.sekme_kilit) {
                if self.ayar_acik {
                    self.ayar_acik = false;
                    self.sekme = s;
                    self.sekme_acildi();
                    zorla = true;
                } else if s != self.sekme {
                    let eski_i = self.gorunen_sekmeler.iter().position(|&x| x == self.sekme).unwrap_or(0);
                    let yeni_i = self.gorunen_sekmeler.iter().position(|&x| x == s).unwrap_or(0);
                    let yon = if yeni_i >= eski_i { 1 } else { -1 };
                    self.sekme = s;
                    self.sekme_gecis = Some((Instant::now(), yon));
                    self.sekme_acildi();
                    zorla = true;
                }
            }
        }
        // dugme vurgusu: sadece fare bir alana girdi/cikti ise yeniden ciz
        let (fx, fy) = self.fare;
        if self.gorunum == Gorunum::Acik {
            let yeni = self.ipuclari.iter().rev().find(|(r, _)| icinde(r, fx, fy)).map(|&(r, k)| (k, r));
            let degisti = self.ipucu_hedef.map(|(k, _)| k) != yeni.map(|(k, _)| k);
            if degisti {
                self.ipucu_hedef = yeni;
                if self.ipucu_acik {
                    self.ipucu_acik = false;
                    zorla = true;
                }
                unsafe {
                    let _ = KillTimer(Some(self.hwnd), ZAMAN_IPUCU);
                    if yeni.is_some() {
                        SetTimer(Some(self.hwnd), ZAMAN_IPUCU, 500, None);
                    }
                }
            }
        } else {
            self.ipucu_temizle();
        }
        let ayni = !zorla
            && self.hover_imza.len() == self.hover_alanlar.borrow().len()
            && self.hover_alanlar.borrow().iter().zip(&self.hover_imza).all(|(r, &o)| icinde(r, fx, fy) == o);
        if !self.anim && !ayni {
            self.ciz();
        }
    }

    pub fn fare_cikti(&mut self) {
        self.ipucu_temizle();
        self.izleniyor = false;
        if self.tasima.is_some_and(|t| t.2) {
            return; // tasirken ada kapanmasin
        }
        self.fare = (-1.0, -1.0);
        unsafe {
            SetTimer(Some(self.hwnd), ZAMAN_KAPAT, 400, None);
        }
        if !self.anim {
            self.ciz();
        }
    }

    pub fn kapat_zamani(&mut self, ayar: &Ayarlar) {
        unsafe {
            let _ = KillTimer(Some(self.hwnd), ZAMAN_KAPAT);
        }
        if self.surukle.is_some() || self.pano_surukle.is_some() || self.kaynak_kay.is_some() || self.raf_tut.is_some() || self.cip_tut.is_some() {
            // surukleme suruyor: fare adanin disina ciksa da kapanma
            unsafe {
                SetTimer(Some(self.hwnd), ZAMAN_KAPAT, 400, None);
            }
            return;
        }
        // Ada, imlec seridin hemen altindaki saydam payda dururken acilinca Windows "fare cikti"
        // haberini hemen yollar; fare kipirdamazsa ada kapanip yeniden acilir (dongu). Kapatmadan
        // once imlec gercekten adanin gorunen yerinde mi bak.
        if self.fare_ustunde {
            let p = imlec();
            let mut r = RECT::default();
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::GetWindowRect(self.hwnd, &mut r);
            }
            let ustunde = unsafe { windows::Win32::UI::WindowsAndMessaging::WindowFromPoint(p) } == self.hwnd;
            if ustunde {
                self.fare_hareket(p.x - r.left, p.y - r.top, ayar);
                return;
            }
            let kutuda = p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom;
            if self.anim && kutuda {
                // acilma animasyonu henuz imlece yetismedi: biraz daha bekle
                unsafe {
                    SetTimer(Some(self.hwnd), ZAMAN_KAPAT, 150, None);
                }
                return;
            }
        }
        self.fare_ustunde = false;
        self.guncelle(ayar);
    }

    /// Fare tekerlegi: pano sekmesinde listeyi kaydirir, baska yerde sesi acar/kisar.
    /// Klavyeden gelen karakter (zamanlayiciya yazarken).
    pub fn tus(&mut self, c: u32, ayar: &Ayarlar) {
        self.yazma_son = Instant::now();
        if let Some(mut sorgu) = self.pano_ara.take() {
            match c {
                27 => {
                    self.pano_kaydir = 0;
                    return self.guncelle(ayar);
                }
                13 => {
                    // Enter: ilk bulunani kopyala (filtre icin arama metni geri konur)
                    self.pano_ara = Some(sorgu.clone());
                    if let Some(&i) = self.pano_gorunen().first() {
                        if self.pano.kopyala(i, self.hwnd) {
                            self.pano_kopyalanan = Some((i, Instant::now()));
                        }
                        return self.guncelle(ayar);
                    }
                }
                8 => {
                    sorgu.pop();
                }
                _ => {
                    if let Some(ch) = char::from_u32(c).filter(|ch| !ch.is_control()) {
                        if sorgu.chars().count() < 40 {
                            sorgu.push(ch);
                        }
                    }
                }
            }
            self.pano_ara = Some(sorgu);
            self.pano_kaydir = 0;
            if !self.anim {
                self.ciz();
            }
            return;
        }
        if let Some(mut sorgu) = self.sehir_ara.take() {
            match c {
                27 => return self.guncelle(ayar),
                13 => {
                    // Enter: ilk sonucu sec
                    let secilen = {
                        let a = battery::kilit(&weather::ARAMA);
                        if a.0 == sorgu.trim() { a.1.first().cloned() } else { None }
                    };
                    if let Some(b) = secilen {
                        self.hava_sehir = Some(b.konum.ad.clone());
                        self.hava = None;
                        self.secilen_konum = Some(b.konum);
                        return self.guncelle(ayar);
                    }
                }
                8 => {
                    sorgu.pop();
                }
                _ => {
                    if let Some(ch) = char::from_u32(c).filter(|ch| !ch.is_control()) {
                        if sorgu.chars().count() < 40 {
                            sorgu.push(ch);
                        }
                    }
                }
            }
            weather::ara(&sorgu, crate::i18n::DILLER[crate::i18n::su_an()].0);
            self.sehir_ara = Some(sorgu);
            if !self.anim {
                self.ciz();
            }
            return;
        }
        if let Some(mut yazi) = self.not_yaz.take() {
            match c {
                27 => return self.guncelle(ayar),
                13 => {
                    self.notlar.ekle(&yazi, self.not_yeni_renk);
                    self.not_kaydir = 0;
                    return self.guncelle(ayar);
                }
                8 => {
                    yazi.pop();
                }
                _ => {
                    if let Some(ch) = char::from_u32(c).filter(|ch| !ch.is_control()) {
                        if yazi.chars().count() < 80 {
                            yazi.push(ch);
                        }
                    }
                }
            }
            self.not_yaz = Some(yazi);
            if !self.anim {
                self.ciz();
            }
            return;
        }
        if let Some((id, mut ad)) = self.pil_duzen.take() {
            match c {
                27 => return self.guncelle(ayar),
                13 => {
                    let temiz = ad.trim().to_string();
                    if temiz.is_empty() {
                        self.pil_adlar.remove(&id);
                    } else {
                        self.pil_adlar.insert(id.clone(), temiz.clone());
                    }
                    self.istek = Some(format!("pil_ad:{id}\t{temiz}"));
                    return self.guncelle(ayar);
                }
                8 => {
                    ad.pop();
                }
                _ => {
                    if let Some(ch) = char::from_u32(c).filter(|ch| !ch.is_control()) {
                        if ad.chars().count() < 32 {
                            ad.push(ch);
                        }
                    }
                }
            }
            self.pil_duzen = Some((id, ad));
            if !self.anim {
                self.ciz();
            }
            return;
        }
        let Some((dakika, mut yazi)) = self.duzen.take() else { return };
        match c {
            0x30..=0x39 => {
                yazi.push(char::from_u32(c).unwrap_or('0'));
                if yazi.len() >= 2 {
                    // dolunca: bu alani yaz, sonraki alana gec (saat -> dakika -> saniye)
                    self.duzen = Some((dakika, yazi));
                    self.duzen_bitir();
                    if dakika < 2 {
                        self.duzen = Some((dakika + 1, String::new()));
                    }
                    return self.guncelle(ayar);
                }
                self.duzen = Some((dakika, yazi));
            }
            8 => {
                yazi.pop();
                self.duzen = Some((dakika, yazi));
            }
            9 => {
                self.duzen = Some((dakika, yazi));
                self.duzen_bitir();
                self.duzen = Some(((dakika + 1) % 3, String::new()));
            }
            13 => {
                self.duzen = Some((dakika, yazi));
                self.duzen_bitir();
            }
            27 => {}
            _ => self.duzen = Some((dakika, yazi)),
        }
        self.guncelle(ayar);
    }

    /// Yazilani zamanlayiciya islet ve yazmayi bitir.
    pub fn duzen_bitir(&mut self) {
        let Some((dakika, yazi)) = self.duzen.take() else { return };
        // hicbir sey yazilmadiysa sure oldugu gibi kalir
        if yazi.is_empty() {
            return;
        }
        let v = yazi.parse::<u64>().unwrap_or(0);
        let simdi = self.zaman.kurulan.as_secs();
        let (sa, dk, sn) = (simdi / 3600, (simdi / 60) % 60, simdi % 60);
        let yeni = match dakika {
            0 => v.min(99) * 3600 + dk * 60 + sn,
            1 => sa * 3600 + v.min(59) * 60 + sn,
            _ => sa * 3600 + dk * 60 + v.min(59),
        };
        self.zaman.kurulan = Duration::from_secs(yeni);
        self.zaman.pomo = None;
        self.zaman.duran = None;
    }

    /// Zamanlayicinin kurulan suresini degistir (calisirken degil).
    pub(super) fn zaman_ayarla(&mut self, d: i32) {
        if self.zaman.calisiyor() {
            return;
        }
        let sn = (self.zaman.kurulan.as_secs() as i32 + d).clamp(0, 99 * 3600 + 59 * 60 + 59);
        self.zaman.kurulan = Duration::from_secs(sn as u64);
        self.zaman.duran = None;
        self.zaman.pomo = None;
    }

    pub(super) fn ana_ses_tekerlek(&mut self, delta: i16) {
        let (s, _) = self.ses.seviye();
        let adim = delta as f32 / 120.0 * 0.02;
        let yeni = ((s + adim) * 50.0).round() / 50.0;
        self.ses.seviye_ayarla(yeni);
        self.ses_durum.seviye = yeni.clamp(0.0, 1.0);
        self.ses_durum.sessiz = false;
        if self.gorunum == Gorunum::Acik && self.sekme != Sekme::Ses {
            self.ses_goster_bitis = Some(Instant::now() + Duration::from_millis(1500));
            self.osd_zamanla();
        }
    }

    pub fn tekerlek(&mut self, delta: i16) {
        self.ipucu_temizle();
        // zamanlayicinin dakika/saniye alaninda tekerlek sureyi degistirir
        if self.gorunum == Gorunum::Acik && self.sekme == Sekme::Saat {
            let (x, y) = self.fare;
            if let Some(&(_, Eylem::ZamanTeker(dakika))) =
                self.bolgeler.iter().find(|(r, e)| icinde(r, x, y) && matches!(e, Eylem::ZamanTeker(_)))
            {
                let yon = if delta > 0 { 1 } else { -1 };
                let Some(&adim) = [3600, 60, 5].get(dakika as usize) else { return };
                self.zaman_ayarla(yon * adim);
                if !self.anim {
                    self.ciz();
                }
                return;
            }
        }
        // ayar sayfalari aciksa tekerlek ne sesi ne de arkadaki listeyi degistirsin
        if self.gorunum == Gorunum::Acik && (self.ayar_acik || self.sekme_ayar) {
            return;
        }
        let (x, y) = self.fare;
        let yon: i32 = if delta > 0 { 1 } else { -1 };
        if self.gorunum == Gorunum::Acik && self.sekme == Sekme::Muzik && !self.ayar_acik {
            self.muzik_ses_adim(yon * 5);
            if !self.anim {
                self.ciz();
            }
            return;
        }
        if self.gorunum == Gorunum::Acik && self.sekme == Sekme::Ses && !self.ayar_acik {
            // liste sigmiyorsa ustunde tekerlek her yerde kaydirir
            if self.cikis_alan.is_some_and(|r| icinde(&r, x, y)) {
                self.cikis_kaydir = if yon < 0 { self.cikis_kaydir + 1 } else { self.cikis_kaydir.saturating_sub(1) };
                if !self.anim {
                    self.ciz();
                }
                return;
            }
            if self.uyg_alan.is_some_and(|r| icinde(&r, x, y)) {
                self.uyg_kaydir = if yon < 0 { self.uyg_kaydir + 1 } else { self.uyg_kaydir.saturating_sub(1) };
                if !self.anim {
                    self.ciz();
                }
                return;
            }
            let bulunan = self.bolgeler.iter().find(|(r, e)| icinde(r, x, y) && matches!(e, Eylem::UygSes(_) | Eylem::UygSessiz(_))).map(|(_, e)| e.clone());
            match bulunan {
                Some(Eylem::UygSes(anahtar)) => {
                    if let Some(u) = self.ses_durum.uygulamalar.iter_mut().find(|u| u.anahtar == anahtar) {
                        u.seviye = ((u.seviye + yon as f32 * 0.05) * 20.0).round().clamp(0.0, 20.0) / 20.0;
                        self.ses.uygulama_seviye(&anahtar, u.seviye);
                    }
                }
                Some(_) => {}
                None => self.ana_ses_tekerlek(delta),
            }
            if !self.anim {
                self.ciz();
            }
            return;
        }
        if self.gorunum == Gorunum::Acik && self.sekme == Sekme::Pil && self.cihazlar.len() > 5 {
            self.pil_kaydir = if yon < 0 { self.pil_kaydir + 1 } else { self.pil_kaydir.saturating_sub(1) };
        } else if self.gorunum == Gorunum::Acik && self.sekme == Sekme::Parlaklik && self.parlak_toplam > 4 {
            self.parlak_kaydir = if yon < 0 { self.parlak_kaydir + 1 } else { self.parlak_kaydir.saturating_sub(1) };
        } else if self.gorunum == Gorunum::Acik && self.sekme == Sekme::Notlar && self.notlar.ogeler.len() > 4 {
            let max = self.notlar.ogeler.len() - 4;
            self.not_kaydir = if yon < 0 { (self.not_kaydir + 1).min(max) } else { self.not_kaydir.saturating_sub(1) };
        } else if self.gorunum == Gorunum::Acik && self.sekme == Sekme::Sistem && self.sistem_gorevler && self.gorevler.len() > 4 {
            let max = self.gorevler.len() - 4;
            self.gorev_kaydir = if yon < 0 { (self.gorev_kaydir + 1).min(max) } else { self.gorev_kaydir.saturating_sub(1) };
        } else if self.gorunum == Gorunum::Acik && self.sekme == Sekme::Pano {
            let n = self.pano_gorunen().len();
            if delta < 0 {
                if self.pano_kaydir + 5 < n {
                    self.pano_kaydir += 1;
                }
            } else {
                self.pano_kaydir = self.pano_kaydir.saturating_sub(1);
            }
        } else {
            self.ana_ses_tekerlek(delta);
        }
        if !self.anim {
            self.ciz();
        }
    }

    /// Kaydiriciyi farenin x konumuna gore ayarla.
    pub(super) fn kaydirici(&mut self, r: D2D_RECT_F, e: Eylem, x: f32, y: f32) {
        let oran = ((x - r.left) / (r.right - r.left).max(1.0)).clamp(0.0, 1.0);
        let dikey = ((y - r.top) / (r.bottom - r.top).max(1.0)).clamp(0.0, 1.0);
        match e {
            Eylem::AdaBoyut => self.gorunus.boyut = ((75.0 + oran * 75.0) / 5.0).round() as u8 * 5,
            Eylem::ZeminSaydam => {
                let v = (30.0 + oran * 70.0).round() as u8;
                if self.hedef_renk == 1 {
                    self.gorunus.yazi_saydam = v;
                } else {
                    self.gorunus.zemin_saydam = v;
                }
            }
            Eylem::Sv => self.renk_koy(hsv_rgb(self.ton, oran, 1.0 - dikey)),
            Eylem::Ton => {
                self.ton = dikey * 360.0;
                let (_, s, v) = rgb_hsv(self.hedef_rengi());
                // tamamen gri ya da siyahsa tonu gostermek icin biraz renk ver
                let (s, v) = (if s < 0.05 { 0.8 } else { s }, if v < 0.05 { 0.8 } else { v });
                self.renk_koy(hsv_rgb(self.ton, s, v));
            }
            Eylem::SesCubugu => {
                self.ses.seviye_ayarla(oran);
                // surukleme sirasinda oturum listesini yeniden taramadan sadece seviyeyi guncelle
                self.ses_durum.seviye = oran;
                if oran > 0.0 {
                    self.ses_durum.sessiz = false;
                }
            }
            Eylem::MuzikSesCubugu => self.muzik_ses_ayarla(oran),
            Eylem::UygSes(anahtar) => self.uyg_ses(&anahtar, oran),
            Eylem::Parlaklik(i) => self.parlaklik_ayarla(i, oran),
            _ => {}
        }
    }

    pub(super) fn uyg_ses(&mut self, anahtar: &str, oran: f32) {
        if let Some(u) = self.ses_durum.uygulamalar.iter_mut().find(|u| u.anahtar == anahtar) {
            u.seviye = (oran * 100.0).round() / 100.0;
            if u.seviye > 0.0 {
                u.sessiz = false;
            }
            self.ses.uygulama_seviye(&u.anahtar, u.seviye);
        }
    }

    pub(super) fn hedef_rengi(&self) -> u32 {
        match self.hedef_renk {
            0 => self.gorunus.zemin_renk,
            1 => self.gorunus.yazi_renk,
            _ => self.vurgu(),
        }
    }

    pub(super) fn renk_koy(&mut self, c: u32) {
        match self.hedef_renk {
            0 => self.gorunus.zemin_renk = c,
            1 => self.gorunus.yazi_renk = c,
            _ => self.gorunus.vurgu = Some(c),
        }
        self.gorunus_degisti = true;
    }

    pub(super) fn hedef_sec(&mut self, h: u8) {
        self.hedef_renk = h;
        let (t, s, _) = rgb_hsv(self.hedef_rengi());
        if s > 0.02 {
            self.ton = t;
        }
    }

    /// Sol tus basildi: kaydiricinin ustundeyse surukleme baslar.
    pub fn bas(&mut self, px: i32, py: i32) {
        self.ipucu_temizle();
        let (x, y) = (px as f32 / self.olcek, py as f32 / self.olcek);
        self.fare = (x, y);
        // muzik sekmesinde bos yerden tutup yana cekmek kaynagi degistirir
        if self.kaynak_kaydirilir() && y > 48.0 && !self.bolgeler.iter().any(|(r, _)| icinde(r, x, y)) {
            self.kaynak_kay = Some((x, 0.0));
            self.kaynak_gecis = None;
            unsafe {
                windows::Win32::UI::Input::KeyboardAndMouse::SetCapture(self.hwnd);
            }
            return;
        }
        // Dugme ya da kaydirici olmayan bir yerden tutulursa ada baska ekrana tasinabilir
        if self.gorunum == Gorunum::Gizli || !self.bolgeler.iter().any(|(r, _)| icinde(r, x, y)) {
            // sekme simgesine basarken kipirdama adayi surukleyip sekme degistirmeyi bozmasin
            let sekme_ustunde = self.gorunum == Gorunum::Acik && self.sekme_kutulari.iter().any(|(r, _)| icinde(r, x, y));
            if self.gorunum != Gorunum::Gizli && !sekme_ustunde {
                self.tasima = Some((imlec(), self.konum, false));
                unsafe {
                    windows::Win32::UI::Input::KeyboardAndMouse::SetCapture(self.hwnd);
                }
            }
            return;
        }
        if !matches!(self.gorunum, Gorunum::Acik | Gorunum::Cip) {
            return;
        }
        if let Some(&(_, Eylem::CipSurukle)) = self.bolgeler.iter().find(|(r, _)| icinde(r, x, y)) {
            self.cip_tut = Some((x, y));
            unsafe {
                windows::Win32::UI::Input::KeyboardAndMouse::SetCapture(self.hwnd);
            }
            return;
        }
        // raftaki dosya: basili tutup disari surukle, kipirdamazsa tiklama (ac)
        if let Some(&(_, Eylem::RafSatir(i))) = self.bolgeler.iter().find(|(r, _)| icinde(r, x, y)) {
            self.raf_tut = Some((i, x, y));
            unsafe {
                windows::Win32::UI::Input::KeyboardAndMouse::SetCapture(self.hwnd);
            }
            return;
        }
        // sabitlenmis pano ogesi: basili tutup surukleyerek sirala
        if let Some(&(_, Eylem::PanoKopyala(i))) = self.bolgeler.iter().find(|(r, _)| icinde(r, x, y)) {
            if self.pano_ara.is_none() && self.pano.ogeler.get(i).is_some_and(|o| o.sabit) && self.pano.sabit_sayisi() > 1 {
                self.pano_surukle = Some((i, y, false));
                unsafe {
                    windows::Win32::UI::Input::KeyboardAndMouse::SetCapture(self.hwnd);
                }
            }
            return;
        }
        if let Some((r, e)) = self.bolgeler.iter().find(|(r, e)| icinde(r, x, y) && matches!(e, Eylem::AdaBoyut | Eylem::ZeminSaydam | Eylem::Sv | Eylem::Ton | Eylem::Ilerleme | Eylem::SesCubugu | Eylem::MuzikSesCubugu | Eylem::UygSes(_) | Eylem::Parlaklik(_))).map(|(r, e)| (*r, e.clone())) {
            self.surukle = Some((r, e.clone()));
            self.kaydirici(r, e, x, y);
            unsafe {
                windows::Win32::UI::Input::KeyboardAndMouse::SetCapture(self.hwnd);
            }
            self.ciz();
        }
    }

    pub(super) fn kaynak_kaydirilir(&self) -> bool {
        self.gorunum == Gorunum::Acik && self.sekme == Sekme::Muzik && !self.ayar_acik && !self.sekme_ayar && self.kaynaklar.len() >= 2
    }

    /// Sarkida orana git; cubuk hemen yeni yerde gorunur.
    pub(super) fn sar(&mut self, oran: f32) {
        if let Some(s) = self.sarki.as_mut() {
            if s.sure_ms > 0 {
                let ms = (s.sure_ms as f32 * oran) as u64;
                media::komut(Komut::Konum(ms));
                s.konum_ms = ms;
                s.okundu = Some(Instant::now());
            }
        }
    }

    /// Simdiki kaynagin sirasi
    pub(super) fn kaynak_sira(&self) -> usize {
        self.kaynaklar.iter().position(|k| k.secili).unwrap_or(0)
    }

    /// Kaynaga gec; yon: yeni icerigin hangi taraftan gelecegi (-1 soldan, 1 sagdan)
    pub(super) fn kaynaga_gec(&mut self, i: usize, kayma: f32) {
        let Some(k) = self.kaynaklar.get(i) else { return };
        let simdiki = self.kaynak_sira();
        if i != simdiki {
            media::kaynak_sec(&k.id);
            for (j, k) in self.kaynaklar.iter_mut().enumerate() {
                k.secili = j == i;
            }
        }
        let yon = if i > simdiki { 1.0 } else if i < simdiki { -1.0 } else { 0.0 };
        // yeni icerik yandan kayarak gelir; degismediyse yerine yaylanir
        let bas = if yon == 0.0 { kayma } else { yon * 140.0 };
        self.kaynak_gecis = Some((Instant::now(), bas));
        self.canli_ayarla();
    }

    /// Muzik icerigini su an ne kadar yana kaydir
    pub(super) fn kaynak_kayma(&self) -> f32 {
        if let Some((_, dx)) = self.kaynak_kay {
            return dx;
        }
        if let Some((t, bas)) = self.kaynak_gecis {
            let p = (t.elapsed().as_secs_f32() / 0.24).min(1.0);
            let e = 1.0 - (1.0 - p).powi(3);
            return bas * (1.0 - e);
        }
        0.0
    }

    /// Sol tus birakildi. Surukleme bittiyse true (tiklama sayilmaz).
    pub fn birak(&mut self) -> bool {
        if let Some((_, dx)) = self.kaynak_kay.take() {
            unsafe {
                let _ = windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture();
            }
            let i = self.kaynak_sira();
            let n = self.kaynaklar.len();
            if dx < -90.0 && i + 1 < n {
                self.kaynaga_gec(i + 1, dx);
            } else if dx > 90.0 && i > 0 {
                self.kaynaga_gec(i - 1, dx);
            } else {
                self.kaynaga_gec(i, dx);
            }
            return dx.abs() > 4.0;
        }
        if self.cip_tut.take().is_some() {
            unsafe {
                let _ = windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture();
            }
            return false;
        }
        if self.raf_tut.take().is_some() {
            unsafe {
                let _ = windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture();
            }
            return false; // kipirdamadiysa tiklama: dosyayi ac
        }
        if let Some((_, _, tasindi)) = self.pano_surukle.take() {
            unsafe {
                let _ = windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture();
            }
            if tasindi {
                self.pano.sirayi_kaydet();
                if !self.anim {
                    self.ciz();
                }
                return true;
            }
            return false; // kipirdamadiysa tiklama: kopyala
        }
        if let Some((_, _, basladi)) = self.tasima.take() {
            unsafe {
                let _ = windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture();
            }
            if basladi {
                let p = imlec();
                let liste = ekranlar();
                if let Some(e) = liste.iter().find(|e| p.x >= e.alan.left && p.x < e.alan.right && p.y >= e.alan.top && p.y < e.alan.bottom) {
                    self.birakilan_ekran = Some(e.ad.clone());
                    // ust ortaya yakin birakildiysa tam ortaya oturur, yoksa birakilan yerde kalir
                    let (g, y) = ((e.alan.right - e.alan.left) as f32, (e.alan.bottom - e.alan.top) as f32);
                    let orta_x = (self.konum.x + self.pg / 2 - e.alan.left) as f32;
                    let ust = (self.konum.y - e.alan.top) as f32;
                    let o = self.olcek;
                    self.birakilan_yer = if (orta_x - g / 2.0).abs() < 120.0 * o && ust < 80.0 * o {
                        None
                    } else {
                        Some(((orta_x / g).clamp(0.0, 1.0), (ust / y).clamp(0.0, 1.0)))
                    };
                }
                return true;
            }
            return false;
        }
        if let Some((r, e)) = self.surukle.take() {
            unsafe {
                let _ = windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture();
            }
            if e == Eylem::Ilerleme {
                // birakilan yere git
                let oran = ((self.fare.0 - r.left) / (r.right - r.left).max(1.0)).clamp(0.0, 1.0);
                self.sar(oran);
            } else if matches!(e, Eylem::Parlaklik(i) if i >= MAVI_TABAN && i != usize::MAX) {
                if let Some((i, v)) = self.mavi_surukle.take() {
                    let cihaz = if i == MAVI_IDX { "*".to_string() } else { self.parlak.get(i - MAVI_TABAN).map(|e| e.cihaz.clone()).unwrap_or_default() };
                    if !cihaz.is_empty() {
                        self.istek = Some(format!("mavi:{cihaz}:{v}"));
                    }
                }
            } else if matches!(e, Eylem::AdaBoyut | Eylem::ZeminSaydam | Eylem::Sv | Eylem::Ton) {
                // ses / parlaklik kaydiricilari ayar dosyasini degistirmez
                self.gorunus_degisti = true;
            }
            if !self.anim {
                self.ciz();
            }
            return true;
        }
        false
    }

    pub fn tiklandi(&mut self, px: i32, py: i32, ayar: &Ayarlar) {
        // sekmeye tiklandi: o sekme sabit kalsin
        if self.gorunum == Gorunum::Acik {
            let (x, y) = (px as f32 / self.olcek, py as f32 / self.olcek);
            if let Some(&(_, s)) = self.sekme_kutulari.iter().find(|(r, _)| icinde(r, x, y)) {
                self.sekme_kilit = true;
                self.ayar_acik = false;
                if s != self.sekme {
                    self.sekme = s;
                    self.sekme_acildi();
                }
                if !self.anim {
                    self.ciz();
                }
                return;
            }
        }
        let (x, y) = (px as f32 / self.olcek, py as f32 / self.olcek);
        if !matches!(self.gorunum, Gorunum::Acik | Gorunum::Cip) {
            return;
        }
        let Some((r, e)) = self.bolgeler.iter().find(|(r, _)| icinde(r, x, y)).map(|(r, e)| (*r, e.clone())) else {
            // bos bir yere tiklandi: elle sure yaziliyorsa bitir
            if self.duzen.is_some() {
                self.duzen_bitir();
                if !self.anim {
                    self.ciz();
                }
            }
            return;
        };
        let oran = ((x - r.left) / (r.right - r.left).max(1.0)).clamp(0.0, 1.0);
        match e {
            Eylem::SehirAra => self.sehir_arama_ac(),
            Eylem::SehirKapat => self.sehir_ara = None,
            Eylem::SehirSec(i) => {
                if let Some(b) = battery::kilit(&weather::ARAMA).1.get(i).cloned() {
                    self.hava_sehir = Some(b.konum.ad.clone());
                    self.hava = None;
                    self.secilen_konum = Some(b.konum);
                }
                self.sehir_ara = None;
            }
            Eylem::Muzik(k) => media::komut(k),
            Eylem::Ilerleme => self.sar(oran),
            Eylem::Sessiz => {
                self.ses.sessiz_degistir();
                self.ses_durum = self.ses.durum();
            }
            Eylem::Mik => {
                self.ses.mik_degistir();
                self.ses_durum = self.ses.durum();
            }
            Eylem::SesCubugu => {
                self.ses.seviye_ayarla(oran);
                self.ses_durum = self.ses.durum();
            }
            Eylem::MuzikSesCubugu => self.muzik_ses_ayarla(oran),
            Eylem::MuzikSesAdim(d) => self.muzik_ses_adim(d as i32),
            Eylem::MuzikSessiz => self.muzik_sessiz_degistir(),
            Eylem::UygSes(anahtar) => self.uyg_ses(&anahtar, oran),
            Eylem::UygSessiz(anahtar) => {
                self.ses.uygulama_sessiz(&anahtar);
                if let Some(u) = self.ses_durum.uygulamalar.iter_mut().find(|u| u.anahtar == anahtar) {
                    u.sessiz = !u.sessiz;
                }
            }
            Eylem::GenelSayfa(g) => self.genel_sayfa = g,
            Eylem::KaynakYon(y) => {
                let i = self.kaynak_sira() as i32 + y;
                if i >= 0 && (i as usize) < self.kaynaklar.len() {
                    self.kaynaga_gec(i as usize, 0.0);
                }
            }
            Eylem::KaynakSec(i) => self.kaynaga_gec(i, 0.0),
            Eylem::MuzikDisla(i) => {
                if let Some(ad) = self.muzik_uyg_liste.get(i).cloned() {
                    self.istek = Some(format!("muzik_disla:{ad}"));
                }
            }
            Eylem::HavaYenile => weather::yenile(),
            Eylem::KonumBul => {
                if !self.konum_araniyor {
                    self.konum_araniyor = true;
                    weather::konum_bul(crate::i18n::DILLER[crate::i18n::su_an()].0);
                }
            }
            Eylem::Cikis(i) => {
                if let Some(c) = self.ses_durum.cikislar.get(i).cloned() {
                    self.ses.varsayilan_yap(&c.id);
                    self.ses_durum = self.ses.durum();
                }
            }
            Eylem::PanoKopyala(i) => {
                // yerinde kalsin; kisa bir sure tik isareti gosterilir
                if self.pano.kopyala(i, self.hwnd) {
                    self.pano_kopyalanan = Some((i, Instant::now()));
                }
            }
            Eylem::PanoSabitle(i) => {
                self.pano.sabitle(i);
                self.pano_kopyalanan = None;
            }
            Eylem::PanoSifirla => {
                // sabitlenenler de gidecegi icin iki basis: ilki kirmiziya cevirir, 3 sn icinde ikincisi siler
                if self.pano_sil_onay.is_some_and(|t| t.elapsed() < Duration::from_secs(3)) {
                    self.pano.sifirla();
                    self.pano_kopyalanan = None;
                    self.pano_kaydir = 0;
                    self.pano_sil_onay = None;
                } else {
                    self.pano_sil_onay = Some(Instant::now());
                }
            }
            Eylem::PanoAraAc => {
                self.duzen_bitir();
                self.pano_ara = Some(String::new());
                self.pano_kaydir = 0;
                unsafe {
                    let _ = windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow(self.hwnd);
                    let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(self.hwnd));
                }
            }
            Eylem::PanoAraKapat => {
                self.pano_ara = None;
                self.pano_kaydir = 0;
            }
            Eylem::RafSatir(i) => {
                if let Some(p) = self.raf.dosyalar.get(i) {
                    // yalnizca guvenli uzantilar tek tikla acilir; digerleri klasorde secili gosterilir
                    if raf_dogrudan_acilabilir(p) {
                        let w: Vec<u16> = p.to_string_lossy().encode_utf16().chain(Some(0)).collect();
                        super::shell_ac(&w, None);
                    } else {
                        super::klasorde_goster(&p.to_string_lossy());
                    }
                }
            }
            Eylem::RafSil(i) => self.raf.sil(i),
            Eylem::RafTemizle => self.raf.bosalt(),
            Eylem::DonusturSec => crate::convert::choose::choose(crate::donustur_haber),
            Eylem::DonusturBaslat(i) => self.donustur_baslat(i),
            Eylem::DonusturIptal => self.donustur_iptal(),
            Eylem::DonusturKlasor => self.donustur_klasor(),
            Eylem::DonusturTemizle => self.donustur_temizle(),
            Eylem::EkranGoruntusu => crate::screenshot::baslat(self.hwnd.0 as isize),
            Eylem::EkranKilitle => unsafe {
                let _ = windows::Win32::System::Shutdown::LockWorkStation();
            },
            Eylem::RenkSecici => crate::eyedropper::baslat(self.hwnd.0 as isize, crate::renk_haber),
            Eylem::UykuModu => {
                if self.uyku_onay.is_some_and(|t| t.elapsed() < Duration::from_secs(3)) {
                    self.uyku_onay = None;
                    std::thread::Builder::new()
                        .name("uyku".into())
                        .stack_size(128 * 1024)
                        .spawn(|| unsafe {
                            windows::Win32::System::Power::SetSuspendState(0, 0, 0);
                        })
                        .ok();
                } else {
                    self.uyku_onay = Some(Instant::now());
                }
            }
            Eylem::PanoSil(i) => {
                self.pano.sil(i);
                self.pano_kopyalanan = None;
                let n = self.pano.ogeler.len();
                self.pano_kaydir = self.pano_kaydir.min(n.saturating_sub(5));
            }
            Eylem::ZamanAyar(d) => self.zaman_ayarla(d),
            Eylem::ZamanTeker(dakika) => {
                if !self.zaman.calisiyor() {
                    self.duzen_bitir();
                    self.duzen = Some((dakika, String::new()));
                    // klavyeyi almak icin pencereyi one al (kullanici tikladigi icin izinli)
                    unsafe {
                        let _ = windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow(self.hwnd);
                        let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(self.hwnd));
                    }
                }
            }
            Eylem::ZamanBasDur => {
                self.duzen_bitir();
                self.zaman.baslat_durdur();
            }
            Eylem::ZamanSifirla => {
                self.duzen_bitir();
                self.zaman.sifirla()
            }
            Eylem::Guncelle => self.istek = Some("guncelle".to_string()),
            Eylem::Denetle => self.istek = Some("denetle".to_string()),
            Eylem::GithubAc => {
                let url: Vec<u16> = "https://github.com/kberkants/nimbo".encode_utf16().chain(Some(0)).collect();
                super::shell_ac(&url, None);
            }
            Eylem::PilTara => {
                // Dugmeye tiklaninca tarama ve donme animasyonu hemen baslasin
                battery::tara_istegi();
                self.tarama_anim_ayarla();
                self.ciz();
            }
            Eylem::Adim(k, d) => self.istek = Some(format!("adim:{k}:{d}")),
            Eylem::MaviSayfa => self.mavi_sayfa = !self.mavi_sayfa,
            Eylem::Pomodoro => {
                self.duzen_bitir();
                if self.zaman.pomo.is_some() {
                    self.zaman.sifirla();
                } else {
                    if let Some(a) = &self.ayar_kopya {
                        self.zaman.cfg = clock::PomoAyar { calisma: a.pomo_calisma, mola: a.pomo_mola, uzun: a.pomo_uzun, tur: a.pomo_tur };
                    }
                    self.zaman.pomodoro_baslat();
                }
            }
            Eylem::KronoBasDur => self.krono.baslat_durdur(),
            Eylem::KronoSifirla => self.krono.sifirla(),
            Eylem::AyarAc => {
                self.ayar_acik = !self.ayar_acik;
                if self.ayar_acik {
                    self.genel_sayfa = true;
                }
                self.sekme_ayar = false;
            }
            Eylem::Parlaklik(i) => self.parlaklik_ayarla(i, oran),
            Eylem::SekmeAyar => {
                self.sekme_ayar = !self.sekme_ayar;
                self.ayar_acik = false;
            }
            Eylem::Secenek(k) => self.istek = Some(k.to_string()),
            Eylem::Sinir(v) => self.istek = Some(format!("sinir:{v}")),
            Eylem::AcikKalsin => {
                self.gorunus.acik_kalsin = !self.gorunus.acik_kalsin;
                self.gorunus_degisti = true;
            }
            Eylem::AdaBoyut | Eylem::ZeminSaydam => {}
            Eylem::Hedef(h) => self.hedef_sec(h),
            Eylem::SaatKarti => {
                self.takvim = match self.takvim {
                    Some(_) => None,
                    None => {
                        let z = clock::simdi();
                        Some((z.yil, z.ay))
                    }
                };
            }
            Eylem::TakvimOnceki | Eylem::TakvimSonraki => {
                if let Some((y, m)) = self.takvim {
                    let i = y * 12 + m as i32 - 1 + if e == Eylem::TakvimOnceki { -1 } else { 1 };
                    self.takvim = Some((i.div_euclid(12), (i.rem_euclid(12) + 1) as u32));
                }
            }
            Eylem::Sv | Eylem::Ton => {}
            Eylem::CipSurukle => {}
            Eylem::CipDuzenle => {
                self.cip = None;
                self.fare_ustunde = false;
                crate::screenshot::duzenleyiciyi_ac_son();
                self.guncelle(ayar);
                return;
            }
            Eylem::CarkSlot(i) => {
                self.istek = Some(format!("cark:{i}"));
                return;
            }
            Eylem::HizliRenk(c) => {
                self.renk_koy(c);
                let (t, sa, _) = rgb_hsv(c);
                if sa > 0.02 {
                    self.ton = t;
                }
            }
            Eylem::KaynakSabit => {
                media::sabit_degistir();
                if let Some(k) = self.kaynaklar.iter_mut().find(|k| k.secili) {
                    k.sabit = !k.sabit;
                }
            }
            Eylem::KaynakAc => {
                if let Some(k) = self.kaynaklar.iter().find(|k| k.secili).or(self.kaynaklar.first()) {
                    media::kaynagi_one_getir(&k.id);
                }
            }
            Eylem::Kapaktan => {
                self.gorunus.vurgu = None;
                self.gorunus_degisti = true;
            }
            Eylem::NotEkleAc => {
                self.not_yaz = Some(String::new());
                self.yazma_son = Instant::now();
                unsafe {
                    let _ = windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow(self.hwnd);
                    let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(self.hwnd));
                }
            }
            Eylem::NotKopyala(i) => {
                if let Some(metin) = self.notlar.ogeler.get(i).map(|n| n.metin.clone()) {
                    if self.pano.metin_kopyala(self.hwnd, &metin) {
                        self.bildirim_ekle(Bildirim::yeni(S_NOT, self.vurgu(), crate::i18n::m("Kopyalandı").to_string(), String::new()));
                    }
                }
            }
            Eylem::NotYeniRenk(c) => self.not_yeni_renk = c,
            Eylem::NotRenk(i) => self.notlar.renk_degistir(i),
            Eylem::NotSil(i) => self.notlar.sil(i),
            Eylem::PilAdDuzenle(i) => {
                if let Some(c) = self.cihazlar.get(i) {
                    let mevcut = self.cihaz_adi(c.id, c.ad).to_string();
                    self.pil_duzen = Some((c.id.to_string(), mevcut));
                    self.yazma_son = Instant::now();
                    unsafe {
                        let _ = windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow(self.hwnd);
                        let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(self.hwnd));
                    }
                }
            }
            Eylem::SistemGorunum(g) => {
                self.sistem_gorevler = g;
                self.gorev_kaydir = 0;
                self.gorev_zorla = None;
                if g {
                    self.sistem.dinlen();
                    self.gorevler = crate::system::gorevler_listele();
                } else {
                    self.sistem.olc();
                }
            }
            Eylem::GorevKapat(i) => {
                if let Some(g) = self.gorevler.get(i).cloned() {
                    let zorla = self.gorev_zorla.is_some_and(|(p, t)| p == g.pid && t.elapsed() < Duration::from_secs(3));
                    crate::system::gorev_kapat(g.pid, g.hwnd, zorla);
                    if zorla {
                        self.gorev_zorla = None;
                        self.gorevler.remove(i);
                    } else {
                        self.gorev_zorla = Some((g.pid, Instant::now()));
                    }
                }
            }
            Eylem::HizliWifi => crate::radio::degistir(false, crate::telsiz_haber),
            Eylem::HizliBluetooth => crate::radio::degistir(true, crate::telsiz_haber),
            Eylem::PanoFiltre(f) => {
                self.pano_gorunum = 0;
                self.pano_filtre = f;
                self.pano_kaydir = 0;
            }
            Eylem::PanoGorunum(g) => {
                self.pano_gorunum = g;
                self.pano_ara = None;
                if g == 1 {
                    self.raf_boyut.clear();
                    self.raf.olmayanlari_at();
                }
            }
        }
        self.guncelle(ayar);
    }

    pub(super) fn muzik_uyg_bul(&self) -> Option<usize> {
        let kaynak = self.sarki.as_ref()?.kaynak.as_str();
        uygulama_eslestir(kaynak, &self.ses_durum.uygulamalar)
    }

    fn muzik_ses_ayarla(&mut self, oran: f32) {
        let s = oran.clamp(0.0, 1.0);
        if self.muzik_uyg_bul().is_none() {
            self.ses_durum.uygulamalar = self.ses.uygulamalar();
        }
        if let Some(i) = self.muzik_uyg_bul() {
            let anahtar = self.ses_durum.uygulamalar[i].anahtar.clone();
            self.ses.uygulama_seviye(&anahtar, s);
            self.ses_durum.uygulamalar[i].seviye = s;
            if s > 0.0 {
                self.ses_durum.uygulamalar[i].sessiz = false;
            }
        }
    }

    fn muzik_ses_adim(&mut self, d: i32) {
        if self.muzik_uyg_bul().is_none() {
            self.ses_durum.uygulamalar = self.ses.uygulamalar();
        }
        let Some(i) = self.muzik_uyg_bul() else { return };
        let mevcut = self.ses_durum.uygulamalar.get(i).map(|u| u.seviye).unwrap_or(self.ses_durum.seviye);
        let yeni = ((mevcut * 100.0).round() as i32 + d).clamp(0, 100) as f32 / 100.0;
        self.muzik_ses_ayarla(yeni);
    }

    fn muzik_sessiz_degistir(&mut self) {
        if self.muzik_uyg_bul().is_none() {
            self.ses_durum.uygulamalar = self.ses.uygulamalar();
        }
        if let Some(i) = self.muzik_uyg_bul() {
            let anahtar = self.ses_durum.uygulamalar[i].anahtar.clone();
            self.ses.uygulama_sessiz(&anahtar);
            self.ses_durum.uygulamalar[i].sessiz = !self.ses_durum.uygulamalar[i].sessiz;
        }
    }

    /// Panoda gosterilecek ogelerin sirasi (arama varsa suzulmus).
    pub(super) fn pano_gorunen(&self) -> Vec<usize> {
        let sorgu = self.pano_ara.as_deref().unwrap_or("").to_lowercase();
        let f = self.pano_filtre;
        (0..self.pano.ogeler.len())
            .filter(|&i| {
                (f == 0 || super::pano::pano_oge_turu(&self.pano.ogeler[i]) == f)
                    && (sorgu.is_empty() || self.pano.ogeler[i].metin.to_lowercase().contains(&sorgu))
            })
            .collect()
    }

    /// Klavye odagi gitti: bos aramayi kapat.
    pub fn odak_gitti(&mut self) {
        // odak gittiyse tus alamayiz: arama kutusu acik kalip adayi tutmasin
        self.pano_ara = None;
        self.sehir_ara = None;
        self.not_yaz = None;
        self.pil_duzen = None;
    }

    /// Fare yakalamasi baska pencereye gecti (Alt+Tab vb.): suruklemeler bitmis sayilir, yoksa ada hic kapanmaz.
    pub fn yakalama_gitti(&mut self, ayar: &Ayarlar) {
        let mavi_vardi = self.mavi_surukle.take().is_some();
        let vardi = mavi_vardi || self.surukle.is_some() || self.tasima.is_some() || self.kaynak_kay.is_some() || self.pano_surukle.is_some() || self.raf_tut.is_some() || self.cip_tut.is_some() || self.cark.acik;
        if !vardi {
            return;
        }
        if matches!(self.surukle, Some((_, Eylem::AdaBoyut | Eylem::ZeminSaydam))) {
            self.gorunus_degisti = true;
        }
        self.surukle = None;
        self.tasima = None;
        self.kaynak_kay = None;
        self.pano_surukle = None;
        self.raf_tut = None;
        self.cip_tut = None;
        self.cark.acik = false;
        if mavi_vardi {
            if ayar.mavi_oto == 0 {
                crate::blue_light::uygula(&ayar.mavi);
            } else {
                self.istek = Some("mavi_tazele".to_string());
            }
        }
        self.guncelle(ayar);
    }

    /// Suruklenen dosya sag tarafa mi (Donustur) sol tarafa mi (Rafa koy) geliyor?
    fn surukle_sagda(&self) -> bool {
        let x = crate::shelf::SURUKLE_X.load(std::sync::atomic::Ordering::Relaxed);
        x >= self.konum.x + self.pg / 2
    }

    /// Disaridan bir dosya adanin ustune geldi: Pano sekmesinde (Rafa koy / Donustur) acilir.
    pub fn raf_geldi(&mut self, ayar: &Ayarlar) {
        self.raf_ustunde = true;
        self.raf_sag = self.surukle_sagda();
        self.sekme = Sekme::Pano;
        self.ayar_acik = false;
        self.sekme_ayar = false;
        self.sekme_acildi();
        self.goster(30, ayar);
    }

    /// Dosya suruklenirken sag/sol secimini canli guncelle.
    pub fn raf_hareket(&mut self) {
        let sag = self.surukle_sagda();
        if sag != self.raf_sag {
            self.raf_sag = sag;
            if !self.anim {
                self.ciz();
            }
        }
    }

    /// Dosya birakildi (sagdaysa Donustur, soldaysa Rafa koy) ya da vazgecildi.
    pub fn raf_birakildi(&mut self, yollar: Vec<std::path::PathBuf>, ayar: &Ayarlar) {
        self.raf_ustunde = false;
        if !yollar.is_empty() {
            let sag = self.surukle_sagda();
            self.sekme = Sekme::Pano;
            if sag {
                self.pano_gorunum = 2;
                let s: Vec<String> = yollar.into_iter().map(|p| p.to_string_lossy().into_owned()).collect();
                self.donustur_dosya_al(s);
                self.goster(20, ayar);
            } else {
                self.pano_gorunum = 1;
                self.raf.ekle(yollar);
                self.goster(8, ayar);
            }
        } else {
            self.goster(if self.pano_gorunum == 0 && self.pano.ogeler.is_empty() { 1 } else { 6 }, ayar);
        }
        if !self.anim {
            self.ciz();
        }
    }

    /// Raftan disari surukleme bitti.
    pub fn raf_cikarildi(&mut self, ayar: &Ayarlar) {
        self.raf.olmayanlari_at();
        self.goster(3, ayar);
    }

    pub fn cip_al(&mut self, ayar: &Ayarlar) {
        if let Ok(mut g) = refleks::BEKLEYEN_CIP.lock() {
            if let Some((yol, gecici, duzenlenebilir)) = g.take() {
                self.cip = Some(refleks::CipDurum::yeni_duzen(yol, gecici, duzenlenebilir));
                self.guncelle(ayar);
            }
        }
    }

    pub fn cark_bas(&mut self, px: i32, py: i32, ayar: &Ayarlar) {
        let (x, y) = (px as f32 / self.olcek, py as f32 / self.olcek);
        self.cark = cark::CarkDurum {
            acik: true,
            merkez: (x.clamp(PEN_G / 2.0 - 90.0, PEN_G / 2.0 + 90.0), y.clamp(72.0, 120.0)),
            secili: None,
        };
        unsafe {
            windows::Win32::UI::Input::KeyboardAndMouse::SetCapture(self.hwnd);
        }
        self.guncelle(ayar);
    }

    pub fn cark_birak(&mut self, px: i32, py: i32, ayar: &Ayarlar) {
        if !self.cark.acik {
            return;
        }
        unsafe {
            let _ = windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture();
        }
        let (x, y) = (px as f32 / self.olcek, py as f32 / self.olcek);
        let (mx, my) = self.cark.merkez;
        let sec = cark::yon_sec(x - mx, y - my).or(self.cark.secili);
        self.cark = Default::default();
        if let Some(yon) = sec {
            let eylem = self
                .ayar_kopya
                .as_ref()
                .map(|a| a.cark_eylemler[yon.indeks()].clone())
                .unwrap_or_else(|| match yon {
                    cark::CarkYon::Yukari => "renk".into(),
                    cark::CarkYon::Sag => "ekran".into(),
                    cark::CarkYon::Asagi => "mik".into(),
                    cark::CarkYon::Sol => "pano".into(),
                });
            match eylem.as_str() {
                "renk" => crate::eyedropper::baslat(self.hwnd.0 as isize, crate::renk_haber),
                "ekran" => crate::screenshot::baslat(self.hwnd.0 as isize),
                "mik" => {
                    self.ses.mik_degistir();
                    self.ses_durum = self.ses.durum();
                }
                "ses" => {
                    self.ses.sessiz_degistir();
                    self.ses_durum = self.ses.durum();
                }
                "pano" => {
                    self.sekme = Sekme::Pano;
                    self.zorla_bitis = Some(Instant::now() + Duration::from_secs(4));
                    self.sekme_acildi();
                }
                "notlar" => {
                    self.sekme = Sekme::Notlar;
                    self.zorla_bitis = Some(Instant::now() + Duration::from_secs(4));
                    self.sekme_acildi();
                }
                "muzik" => crate::media::komut(crate::media::Komut::OynatDuraklat),
                "dnd" => self.istek = Some("rahatsiz".into()),
                "kilit" => unsafe {
                    let _ = windows::Win32::System::Shutdown::LockWorkStation();
                },
                _ => {}
            }
        }
        self.guncelle(ayar);
    }

    pub fn pano_degisti(&mut self) {
        let dislanan: Vec<String> = self.ayar_kopya.as_ref().map(|a| a.pano_dislanan.clone()).unwrap_or_default();
        if self.pano.degisti(self.hwnd, &dislanan) {
            self.pano_kaydir = 0;
            self.pano_kopyalanan = None;
            if self.gorunum == Gorunum::Acik && self.sekme == Sekme::Pano && !self.anim {
                self.ciz();
            }
        }
    }
}

fn uygulama_eslestir(kaynak: &str, liste: &[crate::audio::Uygulama]) -> Option<usize> {
    let k = kaynak.trim().to_lowercase();
    if k.is_empty() {
        return None;
    }
    liste
        .iter()
        .position(|u| u.ad.to_lowercase() == k || u.anahtar == k)
}

/// Raf satirinda tek tikla dogrudan acilabilen guvenli uzantilar.
fn raf_dogrudan_acilabilir(yol: &std::path::Path) -> bool {
    const UZANTILAR: [&str; 42] = [
        "txt", "md", "pdf", "png", "jpg", "jpeg", "gif", "webp", "bmp", "ico", "mp3", "wav", "flac", "ogg", "m4a", "mp4", "mkv", "mov", "avi", "webm", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "odt", "ods", "odp", "rtf", "csv", "json", "xml", "yaml", "yml", "toml", "log", "zip", "7z", "rar", "tar", "gz",
    ];
    yol.extension().and_then(|e| e.to_str()).is_some_and(|e| UZANTILAR.iter().any(|u| e.eq_ignore_ascii_case(u)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raf_yalnizca_guvenli_uzantilari_dogrudan_acar() {
        assert!(raf_dogrudan_acilabilir(std::path::Path::new("not.txt")));
        assert!(raf_dogrudan_acilabilir(std::path::Path::new("resim.PDF")));
        assert!(!raf_dogrudan_acilabilir(std::path::Path::new("program.exe")));
        assert!(!raf_dogrudan_acilabilir(std::path::Path::new("betik.ps1")));
        assert!(!raf_dogrudan_acilabilir(std::path::Path::new("uzantisiz")));
    }

    #[test]
    fn muzik_kaynagi_ses_oturumuyla_eslesir() {
        let u = |anahtar: &str, ad: &str, aktif: bool| crate::audio::Uygulama {
            anahtar: anahtar.into(),
            ad: ad.into(),
            seviye: 0.5,
            sessiz: false,
            aktif,
        };
        let liste = vec![
            u("discord", "Discord", false),
            u("spotify", "Spotify", true),
            u("chrome", "Chrome", false),
            u("msedge", "Edge", false),
            u("ytm-rs", "ytm-rs", false),
        ];
        assert_eq!(uygulama_eslestir("Spotify", &liste), Some(1));
        assert_eq!(uygulama_eslestir("Chrome", &liste), Some(2));
        assert_eq!(uygulama_eslestir("Edge", &liste), Some(3));
        assert_eq!(uygulama_eslestir("ytm-rs", &liste), Some(4));
        assert_eq!(uygulama_eslestir("VLC", &liste), None);
        assert_eq!(uygulama_eslestir("Chrome Remote Desktop", &liste), None);
        let steam = vec![u("steamwebhelper", "SteamWebHelper", true)];
        assert_eq!(uygulama_eslestir("Steam", &steam), None);
    }
}
