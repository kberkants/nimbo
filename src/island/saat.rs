//! Saat sekmesi: saat, kronometre, takvim.

use super::*;

impl Ada {
    pub(super) unsafe fn kart(&self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, r: D2D_RECT_F, baslik: &str, a: f32) {
        unsafe {
            self.kutu(rt, f, r, 12.0, BEYAZ, 0.05 * a);
            self.yazi(rt, f, baslik, &self.b.merkez, dikdortgen(r.left, r.top + 6.0, r.right - r.left, 18.0), IKINCIL, a);
        }
    }

    pub(super) unsafe fn saat_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, cx: f32, cg: f32, y0: f32, alt: f32, a: f32) {
        unsafe {
            let kg = (cg - 24.0) / 3.0;
            let ky = alt - y0 - 4.0;
            // zamanlayici
            let k1 = dikdortgen(cx, y0 + 2.0, kg, ky);
            let baslik = match self.zaman.pomo {
                Some((calisma, tur)) => crate::i18n::f(
                    "Pomodoro · {f} {n}/{t}",
                    &[("f", crate::i18n::m(if calisma { "Çalışma" } else { "Mola" })), ("n", &tur.to_string()), ("t", &self.zaman.cfg.tur.to_string())],
                ),
                None => crate::i18n::m("Zamanlayıcı").to_string(),
            };
            self.kart(rt, f, k1, &baslik, a);
            let renk_z = if self.zaman.calisiyor() {
                BEYAZ
            } else if self.zaman.duran.is_some() {
                SARI
            } else {
                IKINCIL
            };
            // sure: dakika ve saniye ayri; dururken ustlerindeki/altlarindaki oklarla ya da tekerlekle ayarlanir
            let orta = k1.left + kg / 2.0;
            let kalan_s = self.zaman.kalan().as_millis().div_ceil(1000) as u64;
            let degerler = [format!("{:02}", kalan_s / 3600), format!("{:02}", (kalan_s / 60) % 60), format!("{:02}", kalan_s % 60)];
            let ty = k1.top + 44.0;
            let duzen = self.duzen.clone();
            let renk_d = if duzen.is_some() { BEYAZ } else { renk_z };
            // uc kutu: saat : dakika : saniye, ortada
            let w2 = self.olc("00", &self.b.dev);
            let ayrac = 14.0;
            let kw = w2 + 4.0;
            let bas_x = orta - (3.0 * kw + 2.0 * ayrac) / 2.0;
            let alanlar: Vec<D2D_RECT_F> = (0..3).map(|i| dikdortgen(bas_x + i as f32 * (kw + ayrac), ty, kw, 36.0)).collect();
            // elle yazarken: iki hanelik kutu, bos haneler soluk 0, yazilanlar beyaz, ince imlec
            for i in 0..3usize {
                let alan = alanlar[i];
                let bx = alan.left + 2.0;
                match &duzen {
                    Some((d, y)) if *d as usize == i => {
                        self.kutu(rt, f, dikdortgen(bx - 5.0, ty - 1.0, w2 + 10.0, 38.0), 8.0, BEYAZ, 0.12 * a);
                        let r = dikdortgen(bx, ty, w2 + 20.0, 36.0);
                        self.yazi(rt, f, "00", &self.b.dev_sol, r, IKINCIL, 0.35 * a);
                        self.yazi(rt, f, y, &self.b.dev_sol, r, BEYAZ, a);
                        let ix = bx + if y.is_empty() { 0.0 } else { self.olc(y, &self.b.dev) } + 1.0;
                        f.SetColor(&renk(BEYAZ, 0.9 * a));
                        rt.DrawLine(Vector2 { x: ix, y: ty + 7.0 }, Vector2 { x: ix, y: ty + 30.0 }, f, 1.6, None::<&ID2D1StrokeStyle>);
                    }
                    _ => self.yazi_tnum(rt, f, &degerler[i], &self.b.dev_sol, dikdortgen(bx, ty, w2 + 20.0, 36.0), renk_d, a),
                }
                if i < 2 {
                    self.yazi(rt, f, ":", &self.b.dev, dikdortgen(alan.right, ty - 2.0, ayrac, 36.0), renk_d, a);
                }
            }
            if !self.zaman.calisiyor() {
                for (i, alan) in alanlar.iter().copied().enumerate() {
                    let dakika = i as u8;
                    let adim = [3600, 60, 5][i];
                    let x = alan.left + (kw - 28.0) / 2.0;
                    let yukari = dikdortgen(x, ty - 18.0, 28.0, 16.0);
                    let asagi = dikdortgen(x, ty + 38.0, 28.0, 16.0);
                    for (r, s, d) in [(yukari, '\u{E70E}', adim), (asagi, '\u{E70D}', -adim)] {
                        let ust = self.ustunde(&r);
                        if ust {
                            self.kutu(rt, f, r, 6.0, BEYAZ, 0.12 * a);
                        }
                        self.simge(rt, f, s, &self.b.dugme, r, if ust { BEYAZ } else { IKINCIL }, a);
                        self.bolgeler.push((r, Eylem::ZamanAyar(d)));
                    }
                    self.bolgeler.push((alan, Eylem::ZamanTeker(dakika)));
                }
            }
            let s = if self.zaman.calisiyor() { S_DURAKLAT } else { S_OYNAT };
            self.dugme(rt, f, dikdortgen(orta - 63.0, k1.top + 106.0, 34.0, 34.0), s, BEYAZ, a, Eylem::ZamanBasDur);
            self.dugme(rt, f, dikdortgen(orta - 23.0, k1.top + 106.0, 34.0, 34.0), S_SIFIRLA, BEYAZ, a, Eylem::ZamanSifirla);
            // pomodoro dugmesi: 25 dk calis / 5 dk mola
            let pr = dikdortgen(orta + 17.0, k1.top + 106.0, 46.0, 34.0);
            let pa = self.zaman.pomo.is_some();
            if !pa {
                if let Some(x) = &self.ayar_kopya {
                    self.zaman.cfg = clock::PomoAyar { calisma: x.pomo_calisma, mola: x.pomo_mola, uzun: x.pomo_uzun, tur: x.pomo_tur };
                }
            }
            let pust = self.ustunde(&pr);
            self.kutu(rt, f, pr, 17.0, if pa { self.vurgu() } else { BEYAZ }, if pa { 0.35 } else if pust { 0.16 } else { 0.08 } * a);
            self.yazi(rt, f, &format!("{}/{}", self.zaman.cfg.calisma.min(999), self.zaman.cfg.mola.min(999)), &self.b.merkez, pr, if pa || pust { BEYAZ } else { IKINCIL }, a);
            self.bolgeler.push((pr, Eylem::Pomodoro));

            // kronometre
            let k2 = dikdortgen(cx + kg + 12.0, y0 + 2.0, kg, ky);
            self.kart(rt, f, k2, crate::i18n::m("Kronometre"), a);
            let renk_k = if self.krono.calisiyor() { BEYAZ } else if self.krono.gecen().is_zero() { IKINCIL } else { self.vurgu() };
            self.yazi_tnum(rt, f, &clock::krono_yazi(self.krono.gecen()), &self.b.dev, dikdortgen(k2.left, k2.top + 42.0, kg, 40.0), renk_k, a);
            let orta = k2.left + kg / 2.0;
            let s = if self.krono.calisiyor() { S_DURAKLAT } else { S_OYNAT };
            self.dugme(rt, f, dikdortgen(orta - 40.0, k2.top + 106.0, 34.0, 34.0), s, BEYAZ, a, Eylem::KronoBasDur);
            self.dugme(rt, f, dikdortgen(orta + 6.0, k2.top + 106.0, 34.0, 34.0), S_SIFIRLA, BEYAZ, a, Eylem::KronoSifirla);

            // saat
            let k3 = dikdortgen(cx + 2.0 * (kg + 12.0), y0 + 2.0, kg, ky);
            let z = clock::simdi();
            match self.takvim {
                None => {
                    if self.ustunde(&k3) {
                        self.kutu(rt, f, k3, 12.0, BEYAZ, 0.03 * a);
                    }
                    self.kart(rt, f, k3, crate::i18n::m("Saat"), a);
                    let (ay12, ay_sn) = self.ayar_kopya.as_ref().map(|x| (x.saat_12, x.saat_saniye)).unwrap_or((false, true));
                    self.yazi_tnum(rt, f, &clock::saat_yazi(&z, ay12, ay_sn), &self.b.dev, dikdortgen(k3.left, k3.top + 42.0, kg, 40.0), BEYAZ, a);
                    self.yazi(rt, f, &z.tarih, &self.b.merkez, dikdortgen(k3.left, k3.top + 88.0, kg, 20.0), IKINCIL, a);
                    self.bolgeler.push((k3, Eylem::SaatKarti));
                }
                Some((yil, ay)) => self.takvim_ciz(rt, f, k3, yil, ay, &z, a),
            }
        }
    }

    /// Aylik takvim (saat kartinin yerinde). Ay adina tiklayinca saate doner.
    pub(super) unsafe fn takvim_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, k: D2D_RECT_F, yil: i32, ay: u32, bugun: &clock::Zaman, a: f32) {
        let kg = k.right - k.left;
        unsafe {
            self.kutu(rt, f, k, 12.0, BEYAZ, 0.05 * a);
            // ust: < Aralik 2026 >
            let ol = dikdortgen(k.left + 4.0, k.top + 4.0, 24.0, 22.0);
            let sr = dikdortgen(k.right - 28.0, k.top + 4.0, 24.0, 22.0);
            for (r, s, e) in [(ol, '\u{E76B}', Eylem::TakvimOnceki), (sr, '\u{E76C}', Eylem::TakvimSonraki)] {
                let ust = self.ustunde(&r);
                if ust {
                    self.kutu(rt, f, r, 6.0, BEYAZ, 0.12 * a);
                }
                self.simge(rt, f, s, &self.b.dugme, r, if ust { BEYAZ } else { IKINCIL }, a);
                self.bolgeler.push((en_az_hedef(r, 24.0), e));
            }
            let br = dikdortgen(k.left + 30.0, k.top + 4.0, kg - 60.0, 22.0);
            self.yazi(rt, f, &crate::i18n::ay_yil(ay, yil), &self.b.merkez_kalin, br, BEYAZ, a);
            self.bolgeler.push((br, Eylem::SaatKarti));
            // gunler
            let sg = (kg - 12.0) / 7.0;
            for (i, g) in crate::i18n::kisa_gunler().iter().enumerate() {
                self.yazi(rt, f, g, &self.b.minik_merkez, dikdortgen(k.left + 6.0 + i as f32 * sg, k.top + 28.0, sg, 14.0), IKINCIL, a);
            }
            let ilk = clock::ilk_gun(yil, ay);
            let n = clock::ay_gun_sayisi(yil, ay);
            let satir_y = 17.0;
            for gun in 1..=n {
                let hucre = ilk + gun - 1;
                let (sat, sut) = (hucre / 7, hucre % 7);
                let r = dikdortgen(k.left + 6.0 + sut as f32 * sg, k.top + 44.0 + sat as f32 * satir_y, sg, satir_y);
                let bugun_mu = yil == bugun.yil && ay == bugun.ay && gun == bugun.gun;
                if bugun_mu {
                    let c = (r.left + r.right) / 2.0;
                    self.kutu(rt, f, dikdortgen(c - 9.0, r.top, 18.0, satir_y), 8.0, self.vurgu(), a);
                }
                let renk = if bugun_mu { ZEMIN } else if sut >= 5 { IKINCIL } else { BEYAZ };
                self.yazi(rt, f, &gun.to_string(), &self.b.minik_merkez, r, renk, a);
            }
            // oklarin disinda herhangi bir yere basinca saate don
            self.bolgeler.push((k, Eylem::SaatKarti));
        }
    }
}
