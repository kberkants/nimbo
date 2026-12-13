//! Parlaklik ve sistem sekmeleri.

use super::*;

impl Ada {
    pub(super) fn parlaklik_ayarla(&mut self, i: usize, oran: f32) {
        let s = (oran * 100.0).round() as u8;
        if i >= MAVI_TABAN && i != usize::MAX {
            self.mavi_surukle = Some((i, s));
            if i == MAVI_IDX {
                for e in &self.parlak {
                    crate::blue_light::uygula_bir(&e.cihaz, s);
                }
            } else if let Some(e) = self.parlak.get(i - MAVI_TABAN) {
                crate::blue_light::uygula_bir(&e.cihaz, s);
            }
            return;
        }
        if i == usize::MAX {
            self.parlak_hepsi = Some(s);
        }
        for (k, e) in self.parlak.iter().enumerate() {
            if e.seviye.is_some() && (i == usize::MAX || i == k) {
                crate::brightness::ayarla(&e.cihaz, s);
            }
        }
        self.parlak = battery::kilit(&crate::brightness::EKRANLAR).clone();
    }

    /// Parlaklik: ustte hepsi, altinda her monitor icin bir kaydirici.
    pub(super) unsafe fn parlaklik_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, cx: f32, cg: f32, y0: f32, a: f32) {
        let liste = self.parlak.clone();
        unsafe {
            if liste.is_empty() {
                self.ortada_yazi(rt, f, S_GUNES, crate::i18n::m("Ekranlar okunuyor…"), cx, cg, y0, a);
                return;
            }
            let ayarli: Vec<u8> = liste.iter().filter_map(|e| e.seviye).collect();
            let mut satirlar: Vec<(usize, String, Option<u8>)> = Vec::new();
            if ayarli.len() > 1 {
                // ilk acilista monitorlerin ortalamasi; sonra sadece kendisi surukleninde degisir
                let ort = (ayarli.iter().map(|&s| s as u32).sum::<u32>() / ayarli.len() as u32) as u8;
                let h = *self.parlak_hepsi.get_or_insert(ort);
                satirlar.push((usize::MAX, crate::i18n::m("Hepsi").to_string(), Some(h)));
            }
            for (k, e) in liste.iter().enumerate() {
                let ad = if e.ad.is_empty() { crate::i18n::f("Ekran {n}", &[("n", &(k + 1).to_string())]) } else { e.ad.clone() };
                satirlar.push((k, ad, e.seviye));
            }
            let mavi_mod = self.mavi_sayfa;
            if mavi_mod {
                let kopya = self.ayar_kopya.clone().unwrap_or_default();
                let sur = self.mavi_surukle;
                let seviye_k = |k: usize, c: &str| match sur {
                    Some((i, v)) if i == MAVI_TABAN + k || i == MAVI_IDX => v,
                    // otomatik acikken kaydiricilar gecenin gucunu gosterir ve ayarlar (her ekran icin ayni)
                    _ if kopya.mavi_oto != 0 => kopya.mavi_oto_guc.clamp(1, 100),
                    _ => kopya.mavi.get(c).copied().unwrap_or(0),
                };
                satirlar.clear();
                if liste.len() > 1 {
                    let ort = (liste.iter().enumerate().map(|(k, e)| seviye_k(k, &e.cihaz) as u32).sum::<u32>() / liste.len() as u32) as u8;
                    let h = match sur { Some((i, v)) if i == MAVI_IDX => v, _ => ort };
                    satirlar.push((usize::MAX, crate::i18n::m("Hepsi").to_string(), Some(h)));
                }
                for (k, e) in liste.iter().enumerate() {
                    let ad = if e.ad.is_empty() { crate::i18n::f("Ekran {n}", &[("n", &(k + 1).to_string())]) } else { e.ad.clone() };
                    satirlar.push((k, ad, Some(seviye_k(k, &e.cihaz))));
                }
            }
            let sn = satirlar.len();
            self.parlak_toplam = sn;
            self.parlak_kaydir = self.parlak_kaydir.min(sn.saturating_sub(4));
            let sbas = self.parlak_kaydir;
            let satir_sayisi = sn.min(4);
            if sn > 4 {
                let toplam = 4.0 * 32.0 - 4.0;
                let boy = (toplam * 4.0 / sn as f32).max(14.0);
                let ust = (toplam - boy) * sbas as f32 / (sn - 4) as f32;
                self.kutu(rt, f, dikdortgen(cx + cg + 7.0, y0 + 2.0 + ust, 3.0, boy), 1.5, BEYAZ, 0.3 * a);
            }
            for (j, (k, ad, seviye)) in satirlar.into_iter().skip(sbas).take(4).enumerate() {
                let y = y0 + 2.0 + j as f32 * 32.0;
                let sim = if mavi_mod && k == usize::MAX { S_AY } else if k == usize::MAX { S_GUNES } else { S_MONITOR };
                let soluk = seviye.is_none();
                self.simge(rt, f, sim, &self.b.dugme, dikdortgen(cx, y, 28.0, 28.0), if soluk { IKINCIL } else { BEYAZ }, a);
                self.yazi(rt, f, &ad, &self.b.orta, dikdortgen(cx + 36.0, y, 190.0, 28.0), if soluk { IKINCIL } else { BEYAZ }, a);
                let bx = cx + 240.0;
                let bg = cg - 240.0 - 60.0;
                match seviye {
                    Some(s) => {
                        let alan = dikdortgen(bx, y + 2.0, bg, 24.0);
                        let idx = if !mavi_mod { k } else if k == usize::MAX { MAVI_IDX } else { MAVI_TABAN + k };
                        let tutuluyor = matches!(self.surukle, Some((_, Eylem::Parlaklik(x))) if x == idx);
                        self.cubuk(rt, f, bx, y + 11.0, bg, 6.0, s as f32 / 100.0, if mavi_mod { 0xffa040 } else { self.vurgu() }, a);
                        let kx = bx + bg * s as f32 / 100.0;
                        let rr = if tutuluyor || self.ustunde(&alan) { 8.0 } else { 6.5 };
                        f.SetColor(&renk(ZEMIN, a));
                        rt.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { x: kx, y: y + 14.0 }, radiusX: rr + 1.5, radiusY: rr + 1.5 }, f);
                        f.SetColor(&renk(0xffffff, a));
                        rt.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { x: kx, y: y + 14.0 }, radiusX: rr, radiusY: rr }, f);
                        let yaz = if mavi_mod && s == 0 { crate::i18n::m("Kapalı").to_string() } else { crate::i18n::yuzde(s) };
                        self.yazi(rt, f, &yaz, &self.b.sag, dikdortgen(bx + bg + 8.0, y, 52.0, 28.0), BEYAZ, a);
                        self.bolgeler.push((alan, Eylem::Parlaklik(idx)));
                    }
                    None => {
                        self.yazi(rt, f, crate::i18n::m("Bu monitör izin vermiyor"), &self.b.kucuk, dikdortgen(bx, y, bg + 60.0, 28.0), IKINCIL, a);
                    }
                }
            }
            // sayfa degistirme dugmesi
            let y = y0 + 2.0 + satir_sayisi as f32 * 32.0 + 6.0;
            let yazi = if self.mavi_sayfa { crate::i18n::m("‹ Parlaklık") } else { crate::i18n::m("Mavi ışık filtresi ›") };
            let g = self.olc(yazi, &self.b.kucuk) + 28.0;
            let r = dikdortgen(cx + 4.0, y, g, 26.0);
            let ust = self.ustunde(&r);
            self.kutu(rt, f, r, 13.0, 0xffa040, if ust { 0.3 } else { 0.18 } * a);
            self.yazi(rt, f, yazi, &self.b.merkez, r, BEYAZ, a);
            self.bolgeler.push((r, Eylem::MaviSayfa));
            // hizli sistem anahtarlari (Wi-Fi, Bluetooth, Sessiz, Mikrofon)
            if !mavi_mod {
                let mut hx = r.right + 14.0;
                let wifi_ok = crate::radio::WIFI_ACIK.load(std::sync::atomic::Ordering::Acquire);
                let bt_ok = crate::radio::BT_ACIK.load(std::sync::atomic::Ordering::Acquire);
                let sessiz = self.ses_durum.sessiz;
                let mik_sus = self.ses_durum.mik_sessiz.unwrap_or(false);
                for (sim, ipucu, aktif, renk_aktif, eylem) in [
                    ('\u{E701}', "Wi-Fi", wifi_ok, YESIL, Eylem::HizliWifi),
                    ('\u{E702}', "Bluetooth", bt_ok, MAVI, Eylem::HizliBluetooth),
                    (if sessiz { S_SESSIZ } else { S_SES }, "Ses", sessiz, KIRMIZI, Eylem::Sessiz),
                    ('\u{E720}', "Mikrofon", mik_sus, KIRMIZI, Eylem::Mik),
                ] {
                    if hx + 32.0 > cx + cg {
                        break;
                    }
                    let hr = dikdortgen(hx, y, 32.0, 26.0);
                    let hust = self.ustunde(&hr);
                    self.kutu(rt, f, hr, 13.0, if aktif { renk_aktif } else { BEYAZ }, if aktif { 0.28 } else if hust { 0.16 } else { 0.08 } * a);
                    self.simge(rt, f, sim, &self.b.dugme, hr, if aktif { renk_aktif } else { BEYAZ }, a);
                    self.bolgeler.push((hr, eylem));
                    self.ipucu_ekle(hr, ipucu);
                    hx += 38.0;
                }
            }
            // mavi isik otomatigi: tiklayinca Kapali -> Gun batimi -> Saat araligi
            if mavi_mod {
                let oto = self.ayar_kopya.as_ref().map(|k| k.mavi_oto).unwrap_or(0);
                let yz = match oto {
                    0 => crate::i18n::m("Otomatik: kapalı"),
                    2 => crate::i18n::m("Otomatik: saat aralığı"),
                    _ => crate::i18n::m("Otomatik: konuma göre"),
                };
                let g2 = self.olc(yz, &self.b.kucuk) + 28.0;
                let r2 = dikdortgen(r.right + 10.0, y, g2, 26.0);
                let ust2 = self.ustunde(&r2);
                if oto != 0 {
                    self.kutu(rt, f, r2, 13.0, 0xffa040, 0.85 * a);
                } else {
                    self.kutu(rt, f, r2, 13.0, BEYAZ, if ust2 { 0.2 } else { 0.1 } * a);
                }
                self.yazi(rt, f, yz, &self.b.merkez, r2, BEYAZ, a);
                self.bolgeler.push((r2, Eylem::Secenek("mavi_oto_dongu")));
                // saat araligi: baslangic ve bitis saati (her tikta 30 dk ileri)
                if oto == 2 {
                    let (bas, bit) = self.ayar_kopya.as_ref().map(|k| (k.mavi_bas, k.mavi_bit)).unwrap_or((0, 0));
                    let mut x = r2.right + 10.0;
                    // her saat icin: ‹ 21:00 › (sol ok 30 dk geri, sag ok 30 dk ileri)
                    for (dk, geri, ileri) in [(bas, "mavi_bas_geri", "mavi_bas_ileri"), (bit, "mavi_bit_geri", "mavi_bit_ileri")] {
                        let yz = format!("{:02}:{:02}", dk / 60 % 24, dk % 60);
                        let gm = self.olc(&yz, &self.b.kucuk) + 8.0;
                        let sol = dikdortgen(x, y, 24.0, 26.0);
                        let orta = dikdortgen(sol.right, y, gm, 26.0);
                        let sag = dikdortgen(orta.right, y, 24.0, 26.0);
                        self.kutu(rt, f, dikdortgen(x, y, 48.0 + gm, 26.0), 13.0, 0xffa040, 0.22 * a);
                        for (r, ok, kimlik) in [(sol, "‹", geri), (sag, "›", ileri)] {
                            if self.ustunde(&r) {
                                self.kutu(rt, f, r, 13.0, 0xffa040, 0.55 * a);
                            }
                            self.yazi(rt, f, ok, &self.b.merkez, r, BEYAZ, a);
                            self.bolgeler.push((r, Eylem::Secenek(kimlik)));
                        }
                        self.yazi(rt, f, &yz, &self.b.merkez, orta, BEYAZ, a);
                        x = sag.right + 10.0;
                    }
                }
            }
        }
    }

    pub(super) unsafe fn sistem_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, cx: f32, cg: f32, y0: f32, alt: f32, a: f32) {
        let o = self.sistem.son;
        unsafe {
            let kg = (cg - 48.0) / 5.0;
            let ky = alt - y0 - 4.0;
            // islemci
            let k1 = dikdortgen(cx, y0 + 2.0, kg, ky);
            self.kart(rt, f, k1, crate::i18n::m("İşlemci"), a);
            self.yazi(rt, f, &crate::i18n::yuzde(o.islemci.round()), &self.b.dev, dikdortgen(k1.left, k1.top + 26.0, kg, 40.0), BEYAZ, a);
            self.cubuk(rt, f, k1.left + 14.0, k1.top + 76.0, kg - 28.0, 6.0, o.islemci / 100.0, renk_yuk(o.islemci), a);
            if let Some(t) = o.islemci_sicaklik {
                let tr = if t >= 85.0 { KIRMIZI } else if t >= 75.0 { SARI } else { BEYAZ };
                self.yazi(rt, f, &format!("{}°C", t.round()), &self.b.merkez_kalin, dikdortgen(k1.left, k1.top + 88.0, kg, 22.0), tr, a);
            }
            // son 60 sn cizgisi
            let gecmis = self.sistem.gecmis.clone();
            if gecmis.len() > 1 {
                let (gx, gy, gg, gk) = (k1.left + 14.0, k1.top + 112.0, kg - 28.0, ky - 118.0);
                let adim = gg / 59.0;
                let bas = gx + gg - adim * (gecmis.len() - 1) as f32;
                f.SetColor(&renk(self.vurgu(), 0.8 * a));
                for i in 1..gecmis.len() {
                    let p0 = Vector2 { x: bas + adim * (i - 1) as f32, y: gy + gk - gk * gecmis[i - 1] / 100.0 };
                    let p1 = Vector2 { x: bas + adim * i as f32, y: gy + gk - gk * gecmis[i] / 100.0 };
                    rt.DrawLine(p0, p1, f, 1.2, None::<&ID2D1StrokeStyle>);
                }
            }
            // ekran karti
            let k2 = dikdortgen(cx + kg + 12.0, y0 + 2.0, kg, ky);
            self.kart(rt, f, k2, crate::i18n::m("Ekran kartı"), a);
            let kart = o.kart.map(|k| crate::i18n::yuzde(k.round())).unwrap_or_else(|| "—".into());
            self.yazi(rt, f, &kart, &self.b.dev, dikdortgen(k2.left, k2.top + 26.0, kg, 40.0), BEYAZ, a);
            self.cubuk(rt, f, k2.left + 14.0, k2.top + 76.0, kg - 28.0, 6.0, o.kart.unwrap_or(0.0) / 100.0, renk_yuk(o.kart.unwrap_or(0.0)), a);
            if let Some(t) = o.kart_sicaklik {
                let tr = if t >= 85.0 { KIRMIZI } else if t >= 75.0 { SARI } else { BEYAZ };
                self.yazi(rt, f, &format!("{}°C", t.round()), &self.b.merkez_kalin, dikdortgen(k2.left, k2.top + 88.0, kg, 22.0), tr, a);
            }
            // bellek
            let k3 = dikdortgen(cx + 2.0 * (kg + 12.0), y0 + 2.0, kg, ky);
            self.kart(rt, f, k3, crate::i18n::m("Bellek"), a);
            let oran = if o.bellek_toplam > 0.0 { o.bellek_kullanilan / o.bellek_toplam } else { 0.0 };
            self.yazi(rt, f, &crate::i18n::yuzde((oran * 100.0).round()), &self.b.dev, dikdortgen(k3.left, k3.top + 26.0, kg, 40.0), BEYAZ, a);
            self.cubuk(rt, f, k3.left + 14.0, k3.top + 76.0, kg - 28.0, 6.0, oran, renk_yuk(oran * 100.0), a);
            let gb = crate::i18n::ondalik(format!("{:.1} / {:.0} GB", o.bellek_kullanilan, o.bellek_toplam));
            self.yazi(rt, f, &gb, &self.b.merkez_kalin, dikdortgen(k3.left, k3.top + 88.0, kg, 22.0), BEYAZ, a);
            // ag
            let k4 = dikdortgen(cx + 3.0 * (kg + 12.0), y0 + 2.0, kg, ky);
            self.kart(rt, f, k4, crate::i18n::m("Ağ"), a);
            let ag = battery::kilit(&crate::network::AG).clone();
            if !ag.cevrimici {
                self.yazi(rt, f, crate::i18n::m("Bağlantı yok"), &self.b.merkez_kalin, dikdortgen(k4.left, k4.top + 40.0, kg, 28.0), KIRMIZI, a);
            } else {
                self.yazi(rt, f, &format!("↓ {}", crate::network::hiz_yazi(ag.indirme)), &self.b.merkez_kalin, dikdortgen(k4.left, k4.top + 28.0, kg, 24.0), self.vurgu(), a);
                self.yazi(rt, f, &format!("↑ {}", crate::network::hiz_yazi(ag.yukleme)), &self.b.merkez_kalin, dikdortgen(k4.left, k4.top + 54.0, kg, 24.0), BEYAZ, a);
                if ag.gecmis.len() > 1 {
                    let (gx, gy, gg, gk) = (k4.left + 14.0, k4.top + 90.0, kg - 28.0, ky - 98.0);
                    let tepe = ag.gecmis.iter().map(|g| g.0.max(g.1)).fold(100_000.0f64, f64::max) as f32;
                    let adim = gg / 59.0;
                    let bas = gx + gg - adim * (ag.gecmis.len() - 1) as f32;
                    for (sec, renk_) in [(0, self.vurgu()), (1, BEYAZ)] {
                        f.SetColor(&renk(renk_, 0.85 * a));
                        let deger = |i: usize| (if sec == 0 { ag.gecmis[i].0 } else { ag.gecmis[i].1 }) as f32 / tepe;
                        for i in 1..ag.gecmis.len() {
                            let p0 = Vector2 { x: bas + adim * (i - 1) as f32, y: gy + gk - gk * deger(i - 1) };
                            let p1 = Vector2 { x: bas + adim * i as f32, y: gy + gk - gk * deger(i) };
                            rt.DrawLine(p0, p1, f, 1.2, None::<&ID2D1StrokeStyle>);
                        }
                    }
                }
            }
            // Nimbo'nun kendi kaynak kullanimi
            let k5 = dikdortgen(cx + 4.0 * (kg + 12.0), y0 + 2.0, kg, ky);
            self.kart(rt, f, k5, "Nimbo", a);
            self.yazi(rt, f, &crate::i18n::ondalik(format!("{:.0} MB", o.nimbo_bellek)), &self.b.dev, dikdortgen(k5.left, k5.top + 26.0, kg, 40.0), BEYAZ, a);
            self.cubuk(rt, f, k5.left + 14.0, k5.top + 76.0, kg - 28.0, 6.0, (o.nimbo_bellek / 200.0).clamp(0.0, 1.0), self.vurgu(), a);
            self.yazi(rt, f, &format!("{} {}", crate::i18n::yuzde(o.nimbo_islemci.max(0.0).round()), crate::i18n::m("işlemci")), &self.b.merkez_kalin, dikdortgen(k5.left, k5.top + 88.0, kg, 22.0), BEYAZ, a);
        }
    }
}
