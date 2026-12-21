//! Ses ve pil sekmeleri.

use super::*;

/// Pil tarama animasyonunun zaman ekseni: SystemTime/UNIX_EPOCH yerine sure sayaci.
static BASLANGIC: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

/// Direct2D satir-vektor kurali: once `a`, sonra `b` uygulanan donusumu dondurur (a * b).
fn matris_carp(a: Matrix3x2, b: Matrix3x2) -> Matrix3x2 {
    Matrix3x2 {
        m11: a.m11 * b.m11 + a.m12 * b.m21,
        m12: a.m11 * b.m12 + a.m12 * b.m22,
        m21: a.m21 * b.m11 + a.m22 * b.m21,
        m22: a.m21 * b.m12 + a.m22 * b.m22,
        m31: a.m31 * b.m11 + a.m32 * b.m21 + b.m31,
        m32: a.m31 * b.m12 + a.m32 * b.m22 + b.m32,
    }
}

impl Ada {
    pub(super) unsafe fn ses_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, cx: f32, cg: f32, y0: f32, a: f32) {
        let d = self.ses_durum.clone();
        unsafe {
            let sol_g = cg - 230.0;
            // ana ses: sessiz dugmesi, kaydirici, yuzde, mikrofon dugmesi
            let y = y0 + 2.0;
            self.dugme(rt, f, dikdortgen(cx, y, 34.0, 34.0), if d.sessiz { S_SESSIZ } else { S_SES }, if d.sessiz { KIRMIZI } else { BEYAZ }, a, Eylem::Sessiz);
            let bx = cx + 46.0;
            let bg = sol_g - 46.0 - 52.0 - 42.0;
            self.cubuk(rt, f, bx, y + 14.0, bg, 6.0, d.seviye, if d.sessiz { IKINCIL } else { self.vurgu() }, a);
            let alan = dikdortgen(bx, y + 3.0, bg, 28.0);
            let surukleniyor = matches!(self.surukle, Some((_, Eylem::SesCubugu)));
            let buyuk = surukleniyor || self.ustunde(&alan);
            self.tutamak(rt, f, bx + bg * d.seviye.clamp(0.0, 1.0), y + 17.0, buyuk, a);
            self.bolgeler.push((alan, Eylem::SesCubugu));
            let yuzde = if d.sessiz { crate::i18n::m("sessiz").to_string() } else { crate::i18n::yuzde((d.seviye * 100.0).round()) };
            self.yazi(rt, f, &yuzde, &self.b.sag, dikdortgen(bx + bg + 2.0, y, 50.0, 34.0), BEYAZ, a);
            let mr = dikdortgen(cx + sol_g - 34.0, y, 34.0, 34.0);
            match d.mik_sessiz {
                Some(m) => self.dugme(rt, f, mr, if m { S_MIK_KAPALI } else { S_MIK }, if m { KIRMIZI } else { BEYAZ }, a, Eylem::Mik),
                None => self.simge(rt, f, S_MIK_KAPALI, &self.b.dugme, mr, IKINCIL, a),
            }
            // program basina ses
            let ly = y0 + 44.0;
            let gorunen = 3;
            let n = d.uygulamalar.len();
            if n == 0 {
                self.yazi(rt, f, crate::i18n::m("Ses çıkaran program yok"), &self.b.kucuk, dikdortgen(cx + 4.0, ly, sol_g, 30.0), IKINCIL, a);
            }
            self.uyg_kaydir = self.uyg_kaydir.min(n.saturating_sub(gorunen));
            self.uyg_alan = (n > gorunen).then(|| dikdortgen(cx, ly, sol_g + 8.0, gorunen as f32 * 34.0));
            for (i, u) in d.uygulamalar.iter().enumerate().skip(self.uyg_kaydir).take(gorunen) {
                let ry = ly + (i - self.uyg_kaydir) as f32 * 34.0;
                self.kutu(rt, f, dikdortgen(cx, ry, sol_g, 30.0), 8.0, BEYAZ, 0.05 * a);
                if u.aktif {
                    f.SetColor(&renk(self.vurgu(), a));
                    rt.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { x: cx + 9.0, y: ry + 15.0 }, radiusX: 2.5, radiusY: 2.5 }, f);
                }
                self.yazi(rt, f, &u.ad, &self.b.kucuk, dikdortgen(cx + 16.0, ry, 84.0, 30.0), BEYAZ, a);
                let sr = dikdortgen(cx + 102.0, ry + 3.0, 24.0, 24.0);
                let ust = self.ustunde(&sr);
                if ust {
                    self.kutu(rt, f, sr, 6.0, BEYAZ, 0.12 * a);
                }
                self.simge(rt, f, if u.sessiz { S_SESSIZ } else { S_SES }, &self.b.dugme, sr, if u.sessiz { KIRMIZI } else { IKINCIL }, a);
                self.bolgeler.push((sr, Eylem::UygSessiz(u.anahtar.clone())));
                let kx = cx + 136.0;
                let kg = sol_g - 136.0 - 46.0;
                self.cubuk(rt, f, kx, ry + 13.0, kg, 4.0, u.seviye, if u.sessiz { IKINCIL } else { self.vurgu() }, a);
                let alan = dikdortgen(kx, ry + 2.0, kg, 26.0);
                let buyuk = matches!(&self.surukle, Some((_, Eylem::UygSes(a))) if a == &u.anahtar) || self.ustunde(&alan);
                self.tutamak(rt, f, kx + kg * u.seviye.clamp(0.0, 1.0), ry + 15.0, buyuk, a);
                self.bolgeler.push((alan, Eylem::UygSes(u.anahtar.clone())));
                self.yazi(rt, f, &crate::i18n::yuzde((u.seviye * 100.0).round()), &self.b.minik_sag, dikdortgen(cx + sol_g - 44.0, ry, 38.0, 30.0), IKINCIL, a);
            }
            if n > gorunen {
                let toplam = gorunen as f32 * 34.0 - 4.0;
                let boy = toplam * gorunen as f32 / n as f32;
                let ust = toplam * self.uyg_kaydir as f32 / n as f32;
                self.kutu(rt, f, dikdortgen(cx + sol_g + 3.0, ly + ust, 3.0, boy), 1.5, BEYAZ, 0.3 * a);
            }
            // cikislar
            let sx = cx + cg - 214.0;
            self.yazi(rt, f, crate::i18n::m("Çıkış#ses"), &self.b.minik, dikdortgen(sx, y0, 214.0, 18.0), IKINCIL, a);
            let cn = d.cikislar.len();
            self.cikis_kaydir = self.cikis_kaydir.min(cn.saturating_sub(4));
            self.cikis_alan = (cn > 4).then(|| dikdortgen(sx, y0 + 22.0, 214.0, 4.0 * 32.0));
            let cbas = self.cikis_kaydir;
            for (i, c) in d.cikislar.iter().enumerate().skip(cbas).take(4) {
                let r = dikdortgen(sx, y0 + 22.0 + (i - cbas) as f32 * 32.0, 214.0, 28.0);
                let ust = self.ustunde(&r);
                self.kutu(rt, f, r, 8.0, BEYAZ, if ust { 0.14 } else { 0.06 } * a);
                if c.varsayilan {
                    f.SetColor(&renk(self.vurgu(), a));
                    rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r, radiusX: 8.0, radiusY: 8.0 }, f, 1.0, None::<&ID2D1StrokeStyle>);
                }
                let kucuk = c.ad.to_lowercase();
                let s = if ["kulak", "head", "razer", "blackshark"].iter().any(|k| kucuk.contains(k)) { S_KULAKLIK } else { S_HOPARLOR };
                self.simge(rt, f, s, &self.b.dugme, dikdortgen(r.left + 4.0, r.top, 26.0, 28.0), if c.varsayilan { self.vurgu() } else { IKINCIL }, a);
                self.yazi(rt, f, &audio::kisa_cihaz_adi(&c.ad), &self.b.kucuk, dikdortgen(r.left + 32.0, r.top, 214.0 - 40.0, 28.0), BEYAZ, a);
                self.bolgeler.push((r, Eylem::Cikis(i)));
            }
            if cn > 4 {
                let toplam = 4.0 * 32.0 - 4.0;
                let boy = (toplam * 4.0 / cn as f32).max(14.0);
                let ust = (toplam - boy) * cbas as f32 / (cn - 4) as f32;
                self.kutu(rt, f, dikdortgen(sx + 217.0, y0 + 22.0 + ust, 3.0, boy), 1.5, BEYAZ, 0.3 * a);
            }
        }
    }

    pub(super) unsafe fn pil_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, cx: f32, cg: f32, y0: f32, a: f32) {
        // baslik: cihaz sayisi + tara dugmesi
        let taraniyor = battery::TARANIYOR.load(std::sync::atomic::Ordering::Relaxed);
        let zaman = BASLANGIC.get_or_init(std::time::Instant::now).elapsed().as_secs_f32();
        unsafe {
            let n = self.cihazlar.len();
            let baslik = if n == 0 { crate::i18n::m("Bağlı cihaz yok").to_string() } else { format!("{} · {n}", crate::i18n::m("Bağlı cihazlar")) };
            let etiket = if taraniyor { crate::i18n::m("Taranıyor…") } else { crate::i18n::m("Cihaz tara") };
            let yg = self.olc(etiket, &self.b.minik).clamp(68.0, 150.0);
            let bg = yg + 34.0;
            self.yazi(rt, f, &baslik, &self.b.minik, dikdortgen(cx, y0 - 2.0, (cg - bg - 8.0).max(120.0), 22.0), IKINCIL, a);
            let tr = dikdortgen(cx + cg - bg, y0 - 2.0, bg, 24.0);
            let ust = self.ustunde(&tr);
            if taraniyor {
                // dugme arka planinda vurgu rengiyle hafif nefes alan parlaklik (sinus)
                let nefes = 0.5 + 0.5 * (zaman * 2.0 * std::f32::consts::PI * 0.8).sin();
                self.kutu(rt, f, tr, 8.0, self.vurgu(), (0.12 + 0.18 * nefes) * a);
            } else {
                self.kutu(rt, f, tr, 8.0, BEYAZ, if ust { 0.16 } else { 0.07 } * a);
            }
            let simge_r = dikdortgen(tr.left + 2.0, tr.top, 26.0, 24.0);
            let simge_c = if taraniyor { self.vurgu() } else if ust { BEYAZ } else { IKINCIL };
            if taraniyor {
                // S_SIFIRLA kendi merkezi etrafinda saniyede ~360 derece doner
                let mx = (simge_r.left + simge_r.right) / 2.0;
                let my = (simge_r.top + simge_r.bottom) / 2.0;
                let (sin, cos) = (zaman * 2.0 * std::f32::consts::PI).sin_cos();
                let mut eski = Matrix3x2::default();
                rt.GetTransform(&mut eski);
                let m = Matrix3x2 {
                    m11: cos,
                    m12: sin,
                    m21: -sin,
                    m22: cos,
                    m31: mx - mx * cos + my * sin,
                    m32: my - mx * sin - my * cos,
                };
                // Mevcut transformu (DPI / sekme donusumu) koruyarak birlestir
                let birlesik = matris_carp(m, eski);
                rt.SetTransform(&birlesik);
                self.simge(rt, f, S_SIFIRLA, &self.b.dugme, simge_r, simge_c, a);
                rt.SetTransform(&eski);
            } else {
                self.simge(rt, f, S_SIFIRLA, &self.b.dugme, simge_r, simge_c, a);
            }
            self.yazi(rt, f, etiket, &self.b.minik, dikdortgen(tr.left + 28.0, tr.top, yg + 4.0, 24.0), if ust || taraniyor { BEYAZ } else { IKINCIL }, a);
            self.bolgeler.push((tr, Eylem::PilTara));
        }
        if self.cihazlar.is_empty() {
            unsafe { self.ortada_yazi(rt, f, S_PIL_DOLU, crate::i18n::m("Cihazlar Bluetooth, USB ve oyun kolu olarak aranır"), cx, cg, y0 + 14.0, a) };
            return;
        }
        let sinir = battery::SINIR.load(std::sync::atomic::Ordering::Relaxed);
        unsafe {
            let pn = self.cihazlar.len();
            self.pil_kaydir = self.pil_kaydir.min(pn.saturating_sub(5));
            let pbas = self.pil_kaydir;
            if pn > 5 {
                let (ty, tk) = (y0 + 28.0, 5.0 * 27.0 - 6.0);
                let boy = (tk * 5.0 / pn as f32).max(14.0);
                let yer = (tk - boy) * pbas as f32 / (pn - 5) as f32;
                self.kutu(rt, f, dikdortgen(cx + cg + 7.0, ty + yer, 3.0, boy), 1.5, BEYAZ, 0.3 * a);
            }
            for (idx, c) in self.cihazlar.clone().iter().enumerate().skip(pbas).take(5) {
                let i = idx - pbas;
                let y = y0 + 26.0 + i as f32 * 27.0;
                let simge = cihaz_simgesi(c.tur);
                let acik = matches!(c.hal, Hal::Acik { .. });
                let yr = if acik { BEYAZ } else { IKINCIL };
                self.simge(rt, f, simge, &self.b.simge, dikdortgen(cx, y, 28.0, 28.0), yr, a);
                let nr = dikdortgen(cx + 36.0, y + 1.0, cg - 252.0, 26.0);
                if let Some((_, metin)) = self.pil_duzen.as_ref().filter(|(id, _)| id == c.id) {
                    self.kutu(rt, f, nr, 6.0, self.vurgu(), 0.22 * a);
                    self.yazi(rt, f, &format!("{metin}|"), &self.b.orta, dikdortgen(cx + 42.0, y, cg - 262.0, 28.0), BEYAZ, a);
                } else {
                    let ust = self.ustunde(&nr);
                    if ust {
                        self.kutu(rt, f, nr, 6.0, BEYAZ, 0.08 * a);
                    }
                    let ad = self.cihaz_adi(c.id, c.ad);
                    let ag = self.olc(ad, &self.b.orta).min(cg - 284.0);
                    self.yazi(rt, f, ad, &self.b.orta, dikdortgen(cx + 40.0, y, cg - 260.0, 30.0), yr, a);
                    if ust {
                        self.simge(rt, f, '\u{E70F}', &self.b.dugme, dikdortgen(cx + 44.0 + ag, y + 1.0, 20.0, 26.0), IKINCIL, a);
                    }
                    self.bolgeler.push((nr, Eylem::PilAdDuzenle(idx)));
                }
                match c.hal {
                    Hal::Acik { seviye, sarj } => {
                        let rk = if sarj {
                            self.vurgu()
                        } else if seviye <= sinir {
                            KIRMIZI
                        } else if seviye <= 40 {
                            SARI
                        } else {
                            self.vurgu()
                        };
                        let bx = cx + cg - 196.0;
                        self.cubuk(rt, f, bx, y + 12.0, 130.0, 6.0, seviye as f32 / 100.0, rk, a);
                        if sarj {
                            self.simge(rt, f, S_SIMSEK, &self.b.dugme, dikdortgen(bx - 24.0, y, 18.0, 30.0), self.vurgu(), a);
                        }
                        self.yazi(rt, f, &crate::i18n::yuzde(seviye), &self.b.sag, dikdortgen(cx + cg - 50.0, y, 50.0, 30.0), BEYAZ, a);
                    }
                    Hal::Kapali { son } => {
                        let durum = match son {
                            Some(s) => crate::i18n::f("kapalı (son {s})", &[("s", crate::i18n::yuzde(s).as_str())]),
                            None => crate::i18n::m("kapalı").to_string(),
                        };
                        self.yazi(rt, f, &durum, &self.b.sag, dikdortgen(cx + cg - 160.0, y, 160.0, 30.0), IKINCIL, a);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn matris_carp_satir_vektor() {
        let birim = Matrix3x2 { m11: 1.0, m12: 0.0, m21: 0.0, m22: 1.0, m31: 0.0, m32: 0.0 };
        let m = Matrix3x2 { m11: 0.0, m12: 1.0, m21: -1.0, m22: 0.0, m31: 10.0, m32: 20.0 };
        let eski = Matrix3x2 { m11: 2.0, m12: 0.0, m21: 0.0, m22: 3.0, m31: 5.0, m32: 7.0 };

        // Birim eleman: m * I = I * m = m
        for r in [matris_carp(m, birim), matris_carp(birim, m)] {
            assert_eq!((r.m11, r.m12, r.m21, r.m22, r.m31, r.m32), (0.0, 1.0, -1.0, 0.0, 10.0, 20.0));
        }
        // Once m (donus + oteleme), sonra eski (olcek + oteleme): p * m * eski
        let r = matris_carp(m, eski);
        assert_eq!((r.m11, r.m12, r.m21, r.m22, r.m31, r.m32), (0.0, 3.0, -2.0, 0.0, 25.0, 67.0));
        // Iki oteleme toplanir
        let t1 = Matrix3x2 { m11: 1.0, m12: 0.0, m21: 0.0, m22: 1.0, m31: 10.0, m32: 20.0 };
        let t2 = Matrix3x2 { m11: 1.0, m12: 0.0, m21: 0.0, m22: 1.0, m31: 5.0, m32: -3.0 };
        let t = matris_carp(t1, t2);
        assert_eq!((t.m31, t.m32), (15.0, 17.0));
    }
}
