//! Durum ve zamanlayicilar: olaylar, saniye adimi, hedef boyut, guncelleme, canli/animasyon kareleri.

use super::*;

impl Ada {
    pub fn pil_olayi(&mut self, o: &Olay, ayar: &Ayarlar) {
        if !ayar.pil_bildirim || (ayar.rahatsiz && o.tur != OlayTur::Kritik) {
            return;
        }
        if self.oyunda && o.tur != OlayTur::Kritik {
            return;
        }
        let ad = kisa_ad(o.ad);
        let mut b = match o.tur {
            OlayTur::Baglandi => {
                Bildirim::yeni(cihaz_simgesi(o.cihaz_tur), self.vurgu(), crate::i18n::f("{ad} bağlandı", &[("ad", ad)]), crate::i18n::yuzde(o.seviye))
            }
            // pil dakikada bir okundugu icin gec geliyordu; kullanici istemedi
            OlayTur::SarjBasladi => return,
            OlayTur::Doldu => Bildirim::yeni(S_PIL_DOLU, self.vurgu(), crate::i18n::f("{ad} doldu", &[("ad", ad)]), crate::i18n::yuzde(100)),
            OlayTur::Seviye => Bildirim::yeni(cihaz_simgesi(o.cihaz_tur), self.vurgu(), ad.to_string(), crate::i18n::yuzde(o.seviye)),
            OlayTur::Azaldi => {
                Bildirim::yeni(S_PIL_BOS, KIRMIZI, crate::i18n::f("{ad} pili azaldı", &[("ad", ad)]), crate::i18n::yuzde(o.seviye))
            }
            OlayTur::Kritik => {
                Bildirim::yeni(S_PIL_BOS, KIRMIZI, crate::i18n::f("{ad} pili bitmek üzere", &[("ad", ad)]), crate::i18n::yuzde(o.seviye))
            }
        };
        if o.tur == OlayTur::Kritik {
            b.oyunda_da = true;
            b.sure = Duration::from_secs(6);
        }
        self.bildirim_ekle(b);
        if ayar.pil_ses {
            use crate::sounds::{Ses, cal};
            let s = match o.tur {
                OlayTur::Baglandi => Some(Ses::Baglandi),
                OlayTur::SarjBasladi => None,
                OlayTur::Doldu => Some(Ses::Doldu),
                OlayTur::Seviye => None,
                OlayTur::Azaldi => Some(Ses::Azaldi),
                OlayTur::Kritik => Some(Ses::Kritik),
            };
            if let Some(s) = s {
                cal(s);
            }
        }
    }

    /// Cikis cihazi degisti: program sesi onbellegini bosalt.
    pub fn ses_cihazi_degisti(&mut self) {
        self.ses.onbellek_temizle();
    }

    /// Windows sesi degisti (klavye tusu, baska program, tekerlek...).
    pub fn ses_degisti(&mut self, ayar: &Ayarlar) {
        let d = crate::audio::SON_SES.load(std::sync::atomic::Ordering::Relaxed);
        if d == u32::MAX {
            return;
        }
        self.ses_durum.seviye = (d & 0x7fff_ffff) as f32 / 1000.0;
        self.ses_durum.sessiz = d >> 31 == 1;
        if !ayar.ses_gostergesi || self.oyunda || ayar.rahatsiz {
            if !self.anim {
                self.ciz();
            }
            return;
        }
        let bitis = Instant::now() + Duration::from_millis(1500);
        if self.gorunum == Gorunum::Acik {
            // ses sekmesindeyse zaten ana kaydirici oynuyor
            if self.sekme != Sekme::Ses || self.ayar_acik || self.sekme_ayar {
                self.ses_goster_bitis = Some(bitis);
            }
        } else {
            self.osd_bitis = Some(bitis);
            self.kilit_bitis = None;
        }
        self.osd_zamanla();
        self.guncelle(ayar);
    }

    /// Caps Lock (caps true) ya da Num Lock basildi; acik: simdiki hali.
    pub fn kilit_degisti(&mut self, caps: bool, acik: bool, ayar: &Ayarlar) {
        if !ayar.kilit_gostergesi || self.oyunda || ayar.rahatsiz || self.gorunum == Gorunum::Acik {
            return;
        }
        self.kilit = (caps, acik);
        self.kilit_bitis = Some(Instant::now() + Duration::from_millis(1500));
        self.osd_bitis = None;
        self.osd_zamanla();
        self.guncelle(ayar);
    }

    pub(super) fn osd_zamanla(&self) {
        unsafe {
            SetTimer(Some(self.hwnd), ZAMAN_OSD, 1520, None);
        }
    }

    pub fn osd_bitti(&mut self, ayar: &Ayarlar) {
        unsafe {
            let _ = KillTimer(Some(self.hwnd), ZAMAN_OSD);
        }
        let simdi = Instant::now();
        let kalan = [self.osd_bitis, self.kilit_bitis, self.ses_goster_bitis].into_iter().flatten().filter(|b| *b > simdi).min();
        match kalan {
            Some(b) => unsafe {
                SetTimer(Some(self.hwnd), ZAMAN_OSD, u32::try_from((b - simdi).as_millis()).unwrap_or(u32::MAX).saturating_add(20), None);
            },
            None => {
                self.osd_bitis = None;
                self.kilit_bitis = None;
            }
        }
        self.guncelle(ayar);
    }

    /// Kamera / mikrofon kullanimi degisti.
    pub fn gizlilik_degisti(&mut self, ayar: &Ayarlar) {
        self.gizlilik = battery::kilit(&crate::privacy::DURUM).clone();
        self.guncelle(ayar);
    }

    pub fn renk_secildi(&mut self, ayar: &Ayarlar) {
        let c = crate::eyedropper::SON_RENK.swap(u32::MAX, std::sync::atomic::Ordering::AcqRel);
        if c != u32::MAX {
            self.bildirim_ekle(Bildirim::yeni('\u{EF3C}', c, format!("#{c:06X}"), crate::i18n::m("Kopyalandı").to_string()));
            self.guncelle(ayar);
        }
    }

    pub fn sozler_guncellendi(&mut self) {
        let d = crate::battery::kilit(&crate::lyrics::SOZLER).clone();
        if self.soz_anahtar != d.anahtar {
            self.soz_anahtar = d.anahtar;
            self.soz_son_idx = None;
            self.soz_gecis = None;
        }
        self.sozler = d.satirlar;
        self.canli_ayarla();
        if !self.anim {
            self.ciz();
        }
    }

    pub fn sarki_degisti(&mut self, ayar: &Ayarlar) {
        if !ayar.muzik || !ayar.sarki_degisince || self.oyunda || ayar.rahatsiz {
            return;
        }
        let Some(s) = battery::kilit(&media::SARKI).clone() else { return };
        // ayni sarki zaten kuyrukta bekliyorsa ekleme
        self.bildirimler.retain(|b| b.simge != S_MUZIK);
        self.bildirim_bitis = self.bildirimler.front().map(|b| Instant::now() + b.sure);
        self.bildirim_ekle(Bildirim::yeni(S_MUZIK, self.vurgu(), s.baslik, s.sanatci));
    }

    /// Ag olayi: internet koptu / geldi.
    /// Nimbo'nun yeni surumu var: sadece haber verir, indirmez.
    pub fn guncelleme_bildirimi(&mut self, surum: &str, ayar: &Ayarlar) {
        let b = Bildirim::yeni(
            S_BULUT,
            self.vurgu(),
            crate::i18n::f("Nimbo {v} çıktı", &[("v", surum)]),
            "github.com/kberkants/nimbo".to_string(),
        );
        if self.oyunda || ayar.rahatsiz {
            return;
        }
        self.bildirim_ekle(b);
        self.guncelle(ayar);
    }

    pub fn ag_olayi(&mut self, o: crate::network::AgOlay, ayar: &Ayarlar) {
        use crate::network::AgOlay;
        if ayar.rahatsiz {
            return;
        }
        let sure_yazi = |d: Duration| {
            let sn = d.as_secs();
            if sn >= 3600 {
                format!("{} {}", crate::i18n::f("{n} sa", &[("n", &(sn / 3600).to_string())]), crate::i18n::f("{n} dk", &[("n", &(sn % 3600 / 60).to_string())]))
            } else if sn >= 60 {
                crate::i18n::f("{n} dk", &[("n", &(sn / 60).to_string())])
            } else {
                crate::i18n::f("{n} sn", &[("n", &sn.to_string())])
            }
        };
        let b = match o {
            AgOlay::Koptu if ayar.ag_bildirim => {
                let mut b = Bildirim::yeni(S_AG_YOK, KIRMIZI, crate::i18n::m("İnternet koptu").to_string(), String::new());
                b.oyunda_da = true;
                b
            }
            AgOlay::GeriGeldi { sure } if ayar.ag_bildirim => {
                Bildirim::yeni(S_AG, self.vurgu(), crate::i18n::m("İnternet geri geldi").to_string(), sure_yazi(sure))
            }
            _ => return,
        };
        if self.oyunda && !b.oyunda_da {
            return;
        }
        self.bildirim_ekle(b);
        self.guncelle(ayar);
    }

    pub fn bildirim_ekle(&mut self, b: Bildirim) {
        let sure = b.sure;
        self.bildirimler.push_back(b);
        if self.bildirim_bitis.is_none() {
            self.bildirim_bitis = Some(Instant::now() + sure);
        }
    }

    /// Rahatsiz etme acilinca bekleyen bildirimleri at.
    pub fn bildirimleri_temizle(&mut self) {
        self.bildirimler.clear();
        self.bildirim_bitis = None;
    }

    /// "Destek iste": bilgi dosyasini yazar, klasorunu dosya secili acar ve sonucu bildirir.
    pub fn hid_tani_yaz(&mut self, ayar: &Ayarlar) {
        let b = match crate::battery_hid::destek_yaz() {
            Some((yol, n)) => {
                let mut aciklama = crate::i18n::f("{n} cihaz · nimbo-destek.txt dosyasını gönder", &[("n", &n.to_string())]);
                if !super::klasorde_goster(yol.to_string_lossy().as_ref()) {
                    aciklama.push_str(" · klasör açılamadı");
                }
                Bildirim::yeni(
                    S_PIL_DOLU,
                    self.vurgu(),
                    crate::i18n::m("Destek dosyası hazır").to_string(),
                    aciklama,
                )
            }
            None => Bildirim::yeni(S_AG_YOK, KIRMIZI, crate::i18n::m("Cihaz listesi yazılamadı").to_string(), String::new()),
        };
        self.bildirim_ekle(b);
        self.guncelle(ayar);
    }

    /// Sol tik: adayi 5 saniye acik goster.
    pub fn bes_saniye_goster(&mut self, ayar: &Ayarlar) {
        self.goster(5, ayar);
    }

    pub fn goster(&mut self, saniye: u64, ayar: &Ayarlar) {
        self.zorla_bitis = Some(Instant::now() + Duration::from_secs(saniye));
        self.guncelle(ayar);
    }

    /// Disli sayfasini genel ayarlarda ac.
    pub fn genel_ac(&mut self) {
        self.ayar_acik = true;
        self.genel_sayfa = true;
    }

    /// Gorunum sayfasini ac (deneme kapisi icin).
    #[allow(dead_code)]
    pub fn gorunum_ac(&mut self) {
        self.ayar_acik = true;
        self.genel_sayfa = false;
    }

    /// Sekmeyi disaridan degistir (deneme kapisi icin).
    #[allow(dead_code)]
    pub fn sekme_sec(&mut self, s: Sekme) {
        if self.gorunen_sekmeler.contains(&s) && s != self.sekme {
            self.sekme = s;
            self.sekme_acildi();
        }
    }

    pub(super) fn sekme_acildi(&mut self) {
        self.ipucu_temizle();
        self.sekme_ayar = false;
        // baska sekmeye gecince arama/yazma kutulari kapansin (yoksa ada acik kalir)
        self.pano_ara = None;
        self.sehir_ara = None;
        self.duzen_bitir();
        if self.sekme == Sekme::Parlaklik {
            crate::brightness::tara();
        }
        if self.sekme != Sekme::Pano {
            self.pano_buyuk_bmp = None;
        }
        if self.sekme != Sekme::Saat {
            self.takvim = None;
        }
        if self.sekme != Sekme::Sistem || self.sistem_gorevler {
            self.sistem.dinlen();
        }
        match self.sekme {
            Sekme::Muzik | Sekme::Ses => self.ses_durum = self.ses.durum(),
            Sekme::Hizli => {
                crate::radio::yenile(crate::telsiz_haber);
                crate::radio::dnd_yenile(crate::telsiz_haber);
                self.ses_durum = self.ses.durum();
                self.uyku_onay = None;
            }
            Sekme::Sistem => {
                if self.sistem_gorevler {
                    self.gorevler = crate::system::gorevler_listele();
                } else {
                    self.sistem.olc();
                }
            }
            Sekme::Pano => {
                self.raf_boyut.clear();
                self.raf.olmayanlari_at()
            }
            _ => {}
        }
        self.canli_ayarla();
    }

    /// Saniyede bir: sureleri dolanlari kaldir, oyun durumunu yokla.
    pub fn saniye(&mut self, ayar: &Ayarlar) {
        let simdi = Instant::now();
        // Gorunur bir sey degisti mi? Bosta/gizliyken bos yere cizmemek icin (CPU).
        let mut degisti = false;
        let bildirim_sayisi = self.bildirimler.len();
        // Arama/yazma kutusu acikken ada acik tutulur; ama fare disarida ve 10 sn tus basilmadiysa birak
        if self.fare_ustunde {
            self.yazma_son = simdi;
        } else if (self.sehir_ara.is_some() || self.pano_ara.is_some() || self.not_yaz.is_some() || self.pil_duzen.is_some() || self.duzen.is_some())
            && simdi.duration_since(self.yazma_son) > Duration::from_secs(10)
        {
            self.sehir_ara = None;
            self.pano_ara = None;
            self.not_yaz = None;
            self.pil_duzen = None;
            self.duzen_bitir();
            degisti = true;
        }
        // fare cikis mesaji kacmis olabilir: imlec gercekten adanin ustunde mi bak
        if self.fare_ustunde
            && self.surukle.is_none()
            && self.tasima.is_none()
            && self.pano_surukle.is_none()
            && self.raf_tut.is_none()
            && self.cip_tut.is_none()
            && self.kaynak_kay.is_none()
        {
            let p = imlec();
            let mut r = RECT::default();
            // pencere 640x280 saydam kutu; sadece gorunen ada seridine bak (alttaki bos alan sayilmaz)
            let (w, h) = self.boy;
            let o = self.olcek;
            let ustunde = unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowRect(self.hwnd, &mut r).is_ok() }
                && (p.x as f32) >= r.left as f32 + (PEN_G - w) / 2.0 * o - 6.0
                && (p.x as f32) < r.left as f32 + (PEN_G + w) / 2.0 * o + 6.0
                && p.y >= r.top
                && (p.y as f32) < r.top as f32 + h * o + 6.0;
            if !ustunde {
                self.fare_cikti();
                degisti = true;
            }
        }
        let oyunda = ayar.oyunda_gizle && crate::fullscreen::tam_ekranda_mi(self.hwnd);
        if oyunda != self.oyunda {
            degisti = true;
            self.oyunda = oyunda;
            media::YAVAS.store(oyunda, std::sync::atomic::Ordering::Relaxed);
            if oyunda {
                self.oyun_basladi = Some(simdi);
                self.bildirimler.retain(|b| b.oyunda_da);
                self.bildirim_bitis = self.bildirimler.front().map(|b| simdi + b.sure);
            } else {
                let uzun = self.oyun_basladi.take().is_some_and(|b| b.elapsed() >= Duration::from_secs(600));
                if uzun && ayar.sarj_hatirlat && !ayar.rahatsiz {
                    self.sarj_hatirlat(ayar.pil_ses);
                }
            }
            gunluk(if oyunda { "oyun/tam ekran: ada gizlendi" } else { "oyun bitti: ada geri geldi" });
        }
        let buyut = ayar.buyutulmus_ince && !self.oyunda && crate::fullscreen::buyutulmus_var_mi(self.hwnd);
        if buyut != self.buyutulmus {
            self.buyutulmus = buyut;
            degisti = true;
        }
        for metin in self.notlar.vadesi_gelenler() {
            if ayar.rahatsiz {
                continue;
            }
            self.bildirim_ekle(Bildirim::yeni(S_SAAT, self.vurgu(), metin, String::new()));
            if ayar.zaman_ses && !ayar.rahatsiz {
                crate::sounds::cal(crate::sounds::Ses::SureDoldu);
            }
            degisti = true;
        }
        if self.zorla_bitis.is_some_and(|b| b <= simdi) {
            self.zorla_bitis = None;
            degisti = true;
        }
        self.zaman_kontrol(ayar);
        if self.cip.as_ref().is_some_and(|c| !c.gecerli_mi()) {
            self.cip = None;
            degisti = true;
        }
        if self.bildirim_bitis.is_some_and(|b| b <= simdi) {
            self.bildirimler.pop_front();
            self.bildirim_bitis = self.bildirimler.front().map(|b| simdi + b.sure);
            degisti = true;
        }
        if self.bildirimler.len() != bildirim_sayisi {
            degisti = true;
        }
        if self.gorunum == Gorunum::Acik {
            match self.sekme {
                Sekme::Ses => self.ses_durum = self.ses.durum(),
                Sekme::Sistem => {
                    if self.sistem_gorevler {
                        self.gorevler = crate::system::gorevler_listele();
                    } else {
                        self.sistem.olc();
                    }
                }
                _ => {}
            }
        }
        // pano: suresi dolan sabitlenmemis ogeleri sil
        if self.pano.suresi_dolanlari_at(if ayar.pano_sure_acik { ayar.pano_sure_dk } else { 0 }) {
            self.pano_kopyalanan = None;
            self.pano_kaydir = 0;
            degisti = true;
        }
        if degisti || !matches!(self.gorunum, Gorunum::Bos | Gorunum::Gizli) {
            self.guncelle(ayar);
        }
    }

    /// Mac bitince: pili dusuk ve sarjda olmayan cihazlari hatirlat.
    pub(super) fn sarj_hatirlat(&mut self, ses: bool) {
        let sinir = battery::SINIR.load(std::sync::atomic::Ordering::Relaxed).max(20);
        let liste: Vec<Bildirim> = battery::kilit(&battery::CIHAZLAR)
            .iter()
            .filter_map(|c| match c.hal {
                Hal::Acik { seviye, sarj: false } if seviye <= sinir => Some(Bildirim::yeni(
                    S_PIL_BOS,
                    SARI,
                    crate::i18n::f("Maç bitti: {ad} şarja tak", &[("ad", self.cihaz_adi(c.id, c.ad))]),
                    crate::i18n::yuzde(seviye),
                )),
                _ => None,
            })
            .collect();
        if ses && !liste.is_empty() {
            crate::sounds::cal(crate::sounds::Ses::Azaldi);
        }
        for b in liste {
            self.bildirim_ekle(b);
        }
    }

    /// Zamanlayici doldu mu? Dolduysa uyar.
    pub(super) fn zaman_kontrol(&mut self, ayar: &Ayarlar) {
        let onceki = self.zaman.kurulan;
        if self.zaman.doldu_mu() {
            gunluk("zamanlayici doldu");
            // pomodoro: bir sonraki evre kendiliginden baslar
            let (baslik, govde) = match self.zaman.pomodoro_sonraki() {
                Some((calisma, _, uzun)) => (
                    crate::i18n::m(if calisma { "Çalışma zamanı" } else { "Mola zamanı" }).to_string(),
                    clock::sure_yazi(self.zaman.kurulan) + if uzun { " · " } else { "" } + if uzun { crate::i18n::m("Uzun mola") } else { "" },
                ),
                None => (crate::i18n::m("Süre doldu").to_string(), clock::sure_yazi(onceki)),
            };
            if !ayar.rahatsiz {
                let mut b = Bildirim::yeni(S_KRONO, self.vurgu(), baslik, govde);
                b.oyunda_da = ayar.zaman_oyunda;
                b.sure = Duration::from_secs(8);
                // en one al
                self.bildirimler.push_front(b);
                self.bildirim_bitis = Some(Instant::now() + Duration::from_secs(8));
                if ayar.zaman_ses {
                    crate::sounds::cal(crate::sounds::Ses::SureDoldu);
                }
            }
        }
    }

    pub(super) fn sure_calisiyor(&self) -> bool {
        self.zaman.calisiyor() || self.krono.calisiyor()
    }

    pub(super) fn hedef_bul(&self, ayar: &Ayarlar) -> (Gorunum, f32, f32) {
        let bildirim = self.bildirimler.front().filter(|_| self.bildirim_bitis.is_some());
        if self.oyunda {
            if let Some(b) = bildirim.filter(|b| b.oyunda_da) {
                return (Gorunum::Bildirim, self.bildirim_gen(b), 40.0);
            }
            if !self.zorla_bitis.is_some_and(|b| b > Instant::now()) {
                return (Gorunum::Gizli, 0.0, 0.0);
            }
        }
        if self.cark.acik {
            let g = if self.gorunum == Gorunum::Gizli { Gorunum::Bos } else { self.gorunum };
            return (g, 240.0, 160.0);
        }
        if self.duzen.is_none() && self.sehir_ara.is_none() && self.pano_ara.is_none() && self.not_yaz.is_none() && self.pil_duzen.is_none() {
            if let Some(cip) = &self.cip {
                if cip.gecerli_mi() {
                    let ek = if cip.duzenlenebilir { 66.0 } else { 0.0 };
                    let g = self.olc(&cip.ad, &self.b.kucuk) + 115.0 + ek;
                    return (Gorunum::Cip, g.clamp(190.0, 390.0), 32.0);
                }
            }
        }
        if self.fare_ustunde || self.zorla_bitis.is_some() || self.gorunus.acik_kalsin || self.duzen.is_some() || self.sehir_ara.is_some() || self.pano_ara.is_some() || self.not_yaz.is_some() || self.pil_duzen.is_some() {
            return (Gorunum::Acik, ACIK_G, ACIK_Y);
        }
        let simdi = Instant::now();
        if self.kilit_bitis.is_some_and(|b| b > simdi) {
            return (Gorunum::Kilit, 196.0, 32.0);
        }
        if self.osd_bitis.is_some_and(|b| b > simdi) {
            return (Gorunum::SesKisa, 250.0, 32.0);
        }
        if let Some(b) = bildirim {
            return (Gorunum::Bildirim, self.bildirim_gen(b), 40.0);
        }
        if ayar.huzme || (ayar.buyutulmus_ince && self.buyutulmus) {
            return (Gorunum::Huzme, 220.0, 12.0);
        }
        let ek = isik_ek(self.isiklar(ayar)) + if self.mik_konusuyor(ayar) { 16.0 } else { 0.0 };
        let (g, w, h) = self.kisa_hedef(ayar);
        if ek > 0.0 {
            if g == Gorunum::Gizli {
                return (Gorunum::Isik, (ek + 12.0).max(28.0), 24.0);
            }
            return (g, w + ek, h);
        }
        (g, w, h)
    }

    /// Kamera / mikrofon isigi: (kamera, mikrofon) yaniyor mu
    pub(super) fn isiklar(&self, ayar: &Ayarlar) -> (bool, bool) {
        let kam = ayar.kamera_isigi && !ayar.rahatsiz && !self.gizlilik.kamera.is_empty();
        // mikrofon: program mikrofonu tutuyor VE gercekten konusuluyor (Discord susturulmus bile olsa mikrofonu acik tutar)
        (kam, false)
    }

    /// Mikrofonda anlik ses var mi (program fark etmez). Adayi genisletmez, sag ustte yesil nokta olarak cizilir.
    pub(super) fn mik_konusuyor(&self, ayar: &Ayarlar) -> bool {
        ayar.mik_isigi && !ayar.rahatsiz && crate::privacy::KONUSUYOR.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub(super) fn kisa_hedef(&self, ayar: &Ayarlar) -> (Gorunum, f32, f32) {
        if self.sure_calisiyor() {
            let g = self.olc(&self.sure_yazisi(), &self.b.baslik) + 62.0;
            return (Gorunum::SureKisa, g.clamp(120.0, 200.0), 28.0);
        }
        if ayar.muzik {
            if let Some(s) = self.sarki.as_ref().filter(|s| s.caliyor) {
                let g = self.olc(&s.baslik, &self.b.kucuk) + 58.0 + 40.0;
                return (Gorunum::MuzikKisa, g.clamp(210.0, 340.0), 28.0);
            }
        }
        if ayar.ince_cizgi {
            // bostayken: kucuk bir serit icinde Nimbo simgesi
            return (Gorunum::Bos, 86.0, 34.0);
        }
        (Gorunum::Gizli, 0.0, 0.0)
    }

    pub(super) fn bildirim_gen(&self, b: &Bildirim) -> f32 {
        let g = self.olc(&b.metin, &self.b.baslik) + self.olc(&b.ek, &self.b.kucuk) + 76.0;
        g.clamp(240.0, 460.0)
    }

    pub(super) fn sure_yazisi(&self) -> String {
        if self.zaman.calisiyor() {
            clock::kalan_yazi(self.zaman.kalan())
        } else {
            clock::sure_yazi(self.krono.gecen())
        }
    }

    pub(super) fn olc(&self, metin: &str, f: &IDWriteTextFormat) -> f32 {
        use windows::core::Interface;
        let fid = f.as_raw() as usize;
        if let Some(g) = self.olc_onb.borrow().get(&fid).and_then(|m| m.get(metin)).copied() {
            return g;
        }
        let mut sonuc = metin.chars().count() as f32 * 7.0;
        utf16_ile(metin, |s| unsafe {
            if let Ok(l) = self.dw.CreateTextLayout(s, f, 2000.0, 40.0) {
                let mut m = DWRITE_TEXT_METRICS::default();
                if l.GetMetrics(&mut m).is_ok() {
                    sonuc = m.widthIncludingTrailingWhitespace;
                }
            }
        });
        let mut onb = self.olc_onb.borrow_mut();
        let toplam: usize = onb.values().map(|m| m.len()).sum();
        if toplam >= 512 {
            onb.clear();
        }
        onb.entry(fid).or_default().insert(metin.to_string(), sonuc);
        sonuc
    }

    pub(super) fn vurgu(&self) -> u32 {
        if let Some(v) = self.gorunus.vurgu {
            return v;
        }
        self.sarki.as_ref().and_then(|s| s.kapak.as_ref()).map(|k| k.renk).unwrap_or(TEMA)
    }

    /// Hedef gorunumu yeniden hesaplar, gerekirse animasyonu baslatir ve cizer.
    /// Parlaklik disaridan degisti / ekran takildi: "Hepsi" kaydiricisi yeniden ortalamadan baslasin.
    pub fn parlaklik_disaridan(&mut self) {
        if self.surukle.is_none() {
            self.parlak_hepsi = None;
        }
    }

    pub fn guncelle(&mut self, ayar: &Ayarlar) {
        self.guncelle_ic(ayar);
        self.gecis_esitle(ayar);
    }

    /// Imlec gorunen ada seridinin ustunde mi (pencere saydam kutu; alttaki bos alan sayilmaz)
    pub(super) fn serit_ustunde(&self, p: POINT) -> bool {
        let mut r = RECT::default();
        let (w, h) = self.boy;
        let o = self.olcek;
        let tamam = unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowRect(self.hwnd, &mut r).is_ok() };
        tamam
            && (p.x as f32) >= r.left as f32 + (PEN_G - w) / 2.0 * o - 6.0
            && (p.x as f32) < r.left as f32 + (PEN_G + w) / 2.0 * o + 6.0
            && p.y >= r.top
            && (p.y as f32) < r.top as f32 + h * o + 6.0
    }

    /// Ada kapaliyken tiklamalar alttaki programa gecsin (Chrome'un yeni sekme tusu gibi);
    /// fare adanin ustunde biraz bekleyince ada acilir.
    pub(super) fn gecis_esitle(&mut self, ayar: &Ayarlar) {
        use windows::Win32::UI::WindowsAndMessaging::{GWL_EXSTYLE, GetWindowLongPtrW, SetWindowLongPtrW, WS_EX_TRANSPARENT};
        let surukleme = self.surukle.is_some() || self.tasima.is_some() || self.kaynak_kay.is_some() || self.pano_surukle.is_some() || self.raf_tut.is_some() || self.cip_tut.is_some();
        let iste = ayar.tikla_gecir && self.gorunur && !self.fare_ustunde && !surukleme && !matches!(self.gorunum, Gorunum::Acik | Gorunum::Cip);
        if iste != self.gecir {
            self.gecir = iste;
            unsafe {
                let s = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
                let y = if iste { s | WS_EX_TRANSPARENT.0 as isize } else { s & !(WS_EX_TRANSPARENT.0 as isize) };
                SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, y);
                if iste {
                    SetTimer(Some(self.hwnd), ZAMAN_GECIS, 60, None);
                } else {
                    let _ = KillTimer(Some(self.hwnd), ZAMAN_GECIS);
                }
            }
            self.gecis_bekle = None;
        }
    }

    /// ZAMAN_GECIS: tiklama gecirirken fareye bak; seritte 300 ms beklerse adayi ac.
    pub fn gecis_yokla(&mut self, ayar: &Ayarlar) {
        use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON};
        if !self.gecir {
            unsafe {
                let _ = KillTimer(Some(self.hwnd), ZAMAN_GECIS);
            }
            return;
        }
        let p = imlec();
        // ada ekranin ustundeyse sadece en ust kenara dayaninca acilir (Chrome'un sekme tuslari gibi
        // seridin altindaki seylere nisan alirken acilmasin); aşağıdaysa seridin ustunde beklemek yeter
        let mut r = RECT::default();
        if unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowRect(self.hwnd, &mut r) }.is_err() {
            return;
        }
        let ekran_ust = match self.ekran_ust_onb {
            Some((ust, t)) if t.elapsed() < Duration::from_secs(5) => ust,
            _ => {
                let ust = ekranlar().iter().find(|e| r.left + self.pg / 2 >= e.alan.left && r.left + self.pg / 2 < e.alan.right).map(|e| e.alan.top).unwrap_or(r.top);
                self.ekran_ust_onb = Some((ust, Instant::now()));
                ust
            }
        };
        let ustte = r.top <= ekran_ust + 2;
        let serit = self.serit_ustunde(p);
        let basili_simdi = unsafe {
            use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
            GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000 != 0
        };
        // dosya surukleyip getirirken ince seritte bile genis yakalama alani
        let surukle_alani = if basili_simdi {
            let (w, h) = self.boy;
            let o = self.olcek;
            let gw = w.max(240.0);
            (p.x as f32) >= r.left as f32 + (PEN_G - gw) / 2.0 * o - 12.0
                && (p.x as f32) < r.left as f32 + (PEN_G + gw) / 2.0 * o + 12.0
                && p.y >= r.top
                && (p.y as f32) < r.top as f32 + (h * o).max(44.0)
        } else {
            false
        };
        let ustunde = (serit && (!ustte || p.y <= ekran_ust + 2)) || (basili_simdi && surukle_alani);
        let bekle_ms = if ustte { 120 } else { 600 };
        let basili = unsafe { [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON].iter().any(|v| GetAsyncKeyState(v.0 as i32) as u16 & 0x8000 != 0) };
        let (onceki_ust, onceki_bas) = self.gecis_onceki;
        self.gecis_onceki = (ustunde, basili);
        if !ustunde {
            self.gecis_bekle = None;
            self.gecis_cik_bekle = false;
            return;
        }
        let ac = if basili {
            // disarida basilip iceri cekildi (dosya surukleme gibi): ada hemen tutabilsin diye ac
            if onceki_bas && !onceki_ust {
                true
            } else {
                // seritin ustunde tiklandi: tiklama alttaki programa gitti, ada acilmasin
                self.gecis_cik_bekle = true;
                self.gecis_bekle = None;
                false
            }
        } else if self.gecis_cik_bekle {
            false
        } else {
            let t = *self.gecis_bekle.get_or_insert_with(Instant::now);
            t.elapsed() >= Duration::from_millis(bekle_ms)
        };
        if ac {
            self.gecis_bekle = None;
            self.fare_ustunde = false;
            self.gecir = false;
            unsafe {
                use windows::Win32::UI::WindowsAndMessaging::{GWL_EXSTYLE, GetWindowLongPtrW, SetWindowLongPtrW, WS_EX_TRANSPARENT};
                let s = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
                SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, s & !(WS_EX_TRANSPARENT.0 as isize));
                let _ = KillTimer(Some(self.hwnd), ZAMAN_GECIS);
            }
            let mut r = RECT::default();
            if unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowRect(self.hwnd, &mut r) }.is_err() {
                return;
            }
            self.fare_hareket(p.x - r.left, p.y - r.top, ayar);
        }
    }

    fn guncelle_ic(&mut self, ayar: &Ayarlar) {
        self.parlak = battery::kilit(&crate::brightness::EKRANLAR).clone();
        self.ayar_kopya = Some(ayar.clone());
        self.pano.resim_siniri = if ayar.pano_resim { 5 } else { 0 };
        self.sarki = battery::kilit(&media::SARKI).clone();
        if self.gorunum == Gorunum::Acik && self.sekme == Sekme::Muzik && self.sarki.is_some() && self.ses_durum.uygulamalar.is_empty() {
            self.ses_durum = self.ses.durum();
        }
        self.kaynaklar = battery::kilit(&media::KAYNAKLAR).clone();
        let baslik = self.sarki.as_ref().map(|s| s.baslik.as_str()).unwrap_or("");
        if baslik != self.kayan_metin {
            self.kayan_metin = baslik.to_string();
            self.kayan_bas = Instant::now();
        }
        self.cihazlar = battery::kilit(&battery::CIHAZLAR).clone();
        self.hava = battery::kilit(&weather::HAVA).clone();
        if let Some(sonuc) = battery::kilit(&weather::KONUM_SONUC).take() {
            self.konum_araniyor = false;
            match sonuc {
                Ok(k) => {
                    self.hava_sehir = Some(k.ad.clone());
                    self.hava = None;
                    self.secilen_konum = Some(k);
                }
                Err(e) => {
                    let t = if e == "izin" { "Konum izni kapalı: Windows Ayarlar > Gizlilik > Konum" } else { "Konum bulunamadı" };
                    self.bildirim_ekle(Bildirim::yeni(S_KONUM, self.vurgu(), crate::i18n::m(t).to_string(), String::new()));
                }
            }
        }
        let (g, w, h) = self.hedef_bul(ayar);
        if g == Gorunum::Acik && self.gorunum != Gorunum::Acik {
            self.sekme_kilit = false;
            self.sekme_acildi();
        }
        if g != Gorunum::Acik && self.gorunum == Gorunum::Acik {
            self.ipucu_temizle();
            self.sistem.dinlen();
            self.takvim = None;
            self.sehir_ara = None;
            self.pano_ara = None;
            self.not_yaz = None;
            self.pil_duzen = None;
            self.duzen_bitir();
        }
        self.gorunum = g;
        self.canli_ayarla();
        if g == Gorunum::Gizli {
            if self.gorunur {
                unsafe {
                    let _ = ShowWindow(self.hwnd, SW_HIDE);
                }
                self.gorunur = false;
            }
            self.boy = (0.0, 0.0);
            self.hedef = (0.0, 0.0);
            self.anim_durdur();
            return;
        }
        self.hedef = (w, h);
        if !self.gorunur {
            // gizliden gelirken ince cizgiden buyusun
            if self.boy.0 < 1.0 {
                self.boy = (120.0_f32.min(w), 6.0_f32.min(h));
            }
            self.ciz();
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
            self.gorunur = true;
        }
        if (self.boy.0 - w).abs() > 0.5 || (self.boy.1 - h).abs() > 0.5 {
            if !self.anim_acik {
                self.boy = self.hedef;
                self.anim_durdur();
                self.ciz();
            } else {
                // hedef degistiyse gecisi su anki boydan yeniden baslat
                if !self.anim || self.anim_bas.1 != (w, h) {
                    self.anim_bas = (self.boy, (w, h), Instant::now());
                }
                if !self.anim {
                    self.anim = true;
                    anim_kare_baslat(self.hwnd);
                }
            }
        } else {
            self.ciz();
        }
    }

    /// Kronometre, zamanlayici ya da ilerleme cubugu gorunurken sik cizim zamanlayicisini ayarla.
    /// Ses dalgasi su an ekranda mi?
    pub(super) fn dalga_gorunur(&self) -> bool {
        !self.oyunda
            && self.sarki.as_ref().is_some_and(|s| s.caliyor)
            && (self.gorunum == Gorunum::MuzikKisa
                || self.gorunum == Gorunum::Huzme
                || (self.gorunum == Gorunum::Acik && self.sekme == Sekme::Muzik && !self.ayar_acik && !self.sekme_ayar))
    }

    /// Pil sekmesi acik ve elle tarama suruyor mu? (Taraniyor dugmesinin canli donme animasyonu)
    pub(super) fn pil_tarama_anim(&self) -> bool {
        self.gorunum == Gorunum::Acik
            && self.sekme == Sekme::Pil
            && !self.ayar_acik
            && !self.sekme_ayar
            && battery::TARANIYOR.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Tarama animasyonu icin kare yenilemeyi ac/kapat; baska animasyon yoksa bosta calistirma.
    pub(super) fn tarama_anim_ayarla(&mut self) {
        if self.pil_tarama_anim() {
            anim_kare_baslat(self.hwnd);
        } else if !self.anim {
            anim_kare_durdur(self.hwnd);
        }
    }

    pub(super) fn canli_ayarla(&mut self) {
        let acik = self.gorunum == Gorunum::Acik;
        let sistem_acik = acik && self.sekme == Sekme::Sistem && !self.ayar_acik && !self.sekme_ayar;
        crate::network::izle(sistem_acik);
        let dalga = self.dalga_gorunur();
        crate::visualizer::iste(dalga);
        let aralik = if self.kaynak_gecis.is_some() || self.sekme_gecis.is_some() {
            16
        } else if dalga {
            33
        } else if acik && self.sekme == Sekme::Saat {
            // kronometre yokken saat yazisi saniyede bir degisir: yarim saniyede bir bakmak yeter
            if self.krono.calisiyor() { 100 } else if self.zaman.calisiyor() { 250 } else { 500 }
        } else if self.gorunum == Gorunum::SureKisa || (acik && self.sure_calisiyor()) {
            250
        } else if acik
            && self.sekme == Sekme::Muzik
            && !self.ayar_acik
            && self.sarki.as_ref().is_some_and(|s| self.olc(&s.baslik, &self.b.buyuk_orta) > 240.0)
        {
            // duraklatilmisken de uzun ad kayabilsin (kisa ad zaten sigiyor, bos yere cizilmez)
            50
        } else {
            0
        };
        if aralik != self.canli_aralik {
            self.canli_aralik = aralik;
            unsafe {
                if aralik == 0 {
                    let _ = KillTimer(Some(self.hwnd), ZAMAN_CANLI);
                } else {
                    SetTimer(Some(self.hwnd), ZAMAN_CANLI, aralik, None);
                }
            }
        }
        self.tarama_anim_ayarla();
    }

    pub fn canli_adim(&mut self, ayar: &Ayarlar) {
        if self.kaynak_gecis.is_some_and(|(t, _)| t.elapsed() >= Duration::from_millis(260)) {
            self.kaynak_gecis = None;
            self.canli_ayarla();
        }
        if self.sekme_gecis.is_some_and(|(t, _)| t.elapsed() >= Duration::from_millis(140)) {
            self.sekme_gecis = None;
            self.canli_ayarla();
        }
        if self.soz_gecis.is_some_and(|(t, _)| t.elapsed() >= Duration::from_millis(220)) {
            self.soz_gecis = None;
        }
        if self.zaman.calisiyor() && self.zaman.kalan().is_zero() {
            self.zaman_kontrol(ayar);
            self.guncelle(ayar);
            return;
        }
        if !self.anim {
            // kisa halin genisligi sure buyudukce degisebilir
            if self.gorunum == Gorunum::SureKisa {
                self.guncelle(ayar);
            } else {
                self.ciz();
            }
        }
    }

    pub(super) fn anim_durdur(&mut self) {
        if self.anim {
            self.anim = false;
        }
        if !self.pil_tarama_anim() {
            anim_kare_durdur(self.hwnd);
        }
    }

    /// Gecis boyunca her ekran yenilemesinde (180 Hz ekranda saniyede 180 kez): boyu, gecen sureye gore yumusak bir egriyle hedefe yaklastir.
    /// Sureye bagli oldugu icin sayac gec kalsa bile hiz ayni kalir, sadece kare atlanir.
    pub fn anim_adim(&mut self) {
        let tarama = self.pil_tarama_anim();
        if !self.anim && !tarama {
            // Gecis de tarama da bitti: kuyrukta kalan kare haberi, kare yenilemeyi kesin durdur
            anim_kare_durdur(self.hwnd);
            return;
        }
        // En fazla 60 kare/sn: ekran 180 Hz olsa da sistemi zorlamasin
        if self.son_kare.elapsed() < Duration::from_micros(12_500) {
            return;
        }
        self.son_kare = Instant::now();
        if self.anim {
            let ((bw, bh), (hw, hh), t0) = self.anim_bas;
            let sure = if hh >= bh { 0.32 } else { 0.20 };
            let t = (t0.elapsed().as_secs_f32() / sure).min(1.0);
            // yavaslayarak dur (ease-out cubic); a..b araligindaki ilerlemeye gore
            let egri = |a: f32, b: f32| {
                let x = ((t - a) / (b - a)).clamp(0.0, 1.0);
                1.0 - (1.0 - x).powi(3)
            };
            // Acilirken once yana genisler, sonra perde gibi asagi uzar; kapanirken tersi.
            let (ew, eh) = if hh >= bh { (egri(0.0, 0.40), egri(0.20, 1.0)) } else { (egri(0.35, 1.0), egri(0.0, 0.60)) };
            self.boy = (bw + (hw - bw) * ew, bh + (hh - bh) * eh);
            if t >= 1.0 {
                self.boy = self.hedef;
                self.anim = false;
            }
        }
        if !self.anim && !self.pil_tarama_anim() {
            anim_kare_durdur(self.hwnd);
        }
        self.ciz();
    }
}
