//! Hava sekmesi ve sehir arama kutusu.

use super::*;

impl Ada {
    /// Sehir arama: yazi kutusu ve bulunan yerler.
    pub(super) unsafe fn sehir_arama_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, sorgu: &str, cx: f32, cg: f32, y0: f32, a: f32) {
        unsafe {
            let kg = cg.min(360.0);
            let kr = dikdortgen(cx, y0, kg - 36.0, 30.0);
            self.kutu(rt, f, kr, 8.0, BEYAZ, 0.09 * a);
            self.simge(rt, f, '\u{E721}', &self.b.dugme, dikdortgen(kr.left + 6.0, kr.top, 22.0, 30.0), IKINCIL, a);
            let (metin, renk_m) = if sorgu.is_empty() { (crate::i18n::m("Şehir ara…").to_string(), IKINCIL) } else { (format!("{sorgu}|"), BEYAZ) };
            self.yazi(rt, f, &metin, &self.b.orta, dikdortgen(kr.left + 32.0, kr.top, kg - 80.0, 30.0), renk_m, a);
            let xr = dikdortgen(cx + kg - 30.0, y0, 30.0, 30.0);
            let ust = self.ustunde(&xr);
            self.kutu(rt, f, xr, 8.0, BEYAZ, if ust { 0.16 } else { 0.06 } * a);
            self.simge(rt, f, '\u{E711}', &self.b.dugme, xr, if ust { BEYAZ } else { IKINCIL }, a);
            self.bolgeler.push((xr, Eylem::SehirKapat));
            let arama = battery::kilit(&weather::ARAMA);
            let liste = if arama.0 == sorgu.trim() { arama.1.clone() } else { Vec::new() };
            drop(arama);
            for (i, b) in liste.iter().take(4).enumerate() {
                let y = y0 + 36.0 + i as f32 * 28.0;
                let satir = dikdortgen(cx, y, cg, 26.0);
                if self.ustunde(&satir) {
                    self.kutu(rt, f, satir, 6.0, BEYAZ, 0.08 * a);
                }
                self.simge(rt, f, S_KONUM, &self.b.dugme, dikdortgen(cx + 4.0, y, 20.0, 26.0), IKINCIL, a);
                self.yazi(rt, f, &b.konum.ad, &self.b.orta, dikdortgen(cx + 28.0, y, 200.0, 26.0), BEYAZ, a);
                let ag = self.olc(&b.konum.ad, &self.b.orta).min(200.0);
                self.yazi(rt, f, &b.ek, &self.b.kucuk, dikdortgen(cx + 36.0 + ag, y, cg - ag - 44.0, 26.0), IKINCIL, a);
                self.bolgeler.push((satir, Eylem::SehirSec(i)));
            }
        }
    }

    /// Sehir aramayi ac ve klavyeyi al (kullanici tikladigi icin pencereyi one almaya izin var).
    pub(super) fn sehir_arama_ac(&mut self) {
        self.duzen_bitir();
        self.sehir_ara = Some(String::new());
        weather::ara("", "");
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow(self.hwnd);
            let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(self.hwnd));
        }
    }

    pub(super) fn gok_simge(g: Gok) -> (char, u32) {
        match g {
            Gok::Gunes => (S_GUNES, SARI),
            Gok::Ay => (S_AY, 0xd8d8f0),
            Gok::Parcali => (S_BULUT, 0xe8e8ee),
            Gok::Bulut => (S_BULUT, IKINCIL),
            Gok::Sis => (S_BULUT, 0x707078),
            Gok::Yagmur => (S_BULUT, MAVI),
            Gok::Kar => (S_BULUT, 0xcfe6ff),
            Gok::Firtina => (S_SIMSEK, SARI),
        }
    }

    pub(super) unsafe fn hava_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, cx: f32, cg: f32, y0: f32, _alt: f32, a: f32) {
        if let Some(sorgu) = self.sehir_ara.clone() {
            unsafe { self.sehir_arama_ciz(rt, f, &sorgu, cx, cg, y0, a) };
            return;
        }
        let Some(hv) = self.hava.clone() else {
            let t = if self.hava_sehir.is_some() { crate::i18n::m("Hava bilgisi alınıyor…") } else { crate::i18n::m("Şehir seçmek için tıkla") };
            unsafe { self.ortada_yazi(rt, f, S_BULUT, t, cx, cg, y0, a) };
            self.bolgeler.push((dikdortgen(cx, y0, cg, 104.0), Eylem::SehirAra));
            if self.hava_sehir.is_some() {
                // sunucuya ulasilamiyorsa elle tekrar dene
                let yr = dikdortgen(cx + cg / 2.0 - 13.0, y0 + 112.0, 26.0, 26.0);
                let ust = self.ustunde(&yr);
                unsafe {
                    self.kutu(rt, f, yr, 13.0, BEYAZ, if ust { 0.14 } else { 0.07 } * a);
                    self.simge(rt, f, '\u{E72C}', &self.b.dugme, yr, if ust { BEYAZ } else { IKINCIL }, a);
                }
                self.bolgeler.push((yr, Eylem::HavaYenile));
            }
            if self.hava_sehir.is_none() {
                let yazi = crate::i18n::m("Konumumu bul");
                let g = self.olc(yazi, &self.b.kucuk) + 40.0;
                let r = dikdortgen(cx + cg / 2.0 - g / 2.0, y0 + 112.0, g, 26.0);
                let ust = self.ustunde(&r);
                unsafe {
                    self.kutu(rt, f, r, 13.0, self.vurgu(), if ust { 0.32 } else { 0.22 } * a);
                    self.simge(rt, f, '\u{E81D}', &self.b.dugme, dikdortgen(r.left + 8.0, r.top, 20.0, 26.0), if self.konum_araniyor { BEYAZ } else { self.vurgu() }, a);
                    self.yazi(rt, f, yazi, &self.b.kucuk, dikdortgen(r.left + 30.0, r.top, g - 30.0, 26.0), BEYAZ, a);
                }
                self.bolgeler.push((r, Eylem::KonumBul));
            }
            return;
        };
        let (fahr, mph) = self.ayar_kopya.as_ref().map(|a| (a.hava_f, a.hava_mph)).unwrap_or((false, false));
        let d = |c: f32| if fahr { c * 9.0 / 5.0 + 32.0 } else { c };
        unsafe {
            // sehir adina tiklayinca baska sehir aranir
            let sr = dikdortgen(cx - 4.0, y0 - 2.0, self.olc(&hv.sehir, &self.b.baslik).min(176.0) + 30.0, 24.0);
            if self.ustunde(&sr) {
                self.kutu(rt, f, sr, 6.0, BEYAZ, 0.07 * a);
            }
            self.bolgeler.push((sr, Eylem::SehirAra));
            self.simge(rt, f, S_KONUM, &self.b.dugme, dikdortgen(cx, y0, 18.0, 20.0), IKINCIL, a);
            let sg = self.olc(&hv.sehir, &self.b.baslik).min(176.0);
            self.yazi(rt, f, &hv.sehir, &self.b.baslik, dikdortgen(cx + 22.0, y0, 180.0, 20.0), BEYAZ, a);
            // konumumu bul
            let kb = dikdortgen(cx + 22.0 + sg + 8.0, y0 - 2.0, 24.0, 24.0);
            let ust = self.ustunde(&kb);
            self.kutu(rt, f, kb, 12.0, if self.konum_araniyor { self.vurgu() } else { BEYAZ }, if self.konum_araniyor { 0.3 } else if ust { 0.14 } else { 0.07 } * a);
            self.simge(rt, f, '\u{E81D}', &self.b.dugme, kb, if self.konum_araniyor || ust { BEYAZ } else { IKINCIL }, a);
            self.bolgeler.push((kb, Eylem::KonumBul));
            let yr = dikdortgen(kb.left + 28.0, y0 - 2.0, 24.0, 24.0);
            let yust = self.ustunde(&yr);
            self.kutu(rt, f, yr, 12.0, BEYAZ, if yust { 0.14 } else { 0.07 } * a);
            self.simge(rt, f, '\u{E72C}', &self.b.dugme, yr, if yust { BEYAZ } else { IKINCIL }, a);
            self.bolgeler.push((yr, Eylem::HavaYenile));
            let (gs, gr) = Self::gok_simge(weather::gok(hv.kod, hv.gunduz));
            let derece = format!("{}°", d(hv.sicaklik).round() as i32);
            self.yazi(rt, f, &derece, &self.b.sicaklik, dikdortgen(cx, y0 + 22.0, 120.0, 56.0), BEYAZ, a);
            let dg = self.olc(&derece, &self.b.sicaklik);
            // birim harfi: tiklayinca C / F degisir
            let br = dikdortgen(cx, y0 + 24.0, dg + 18.0, 52.0);
            self.yazi(rt, f, if fahr { "F" } else { "C" }, &self.b.orta, dikdortgen(cx + dg + 1.0, y0 + 30.0, 16.0, 18.0), if self.ustunde(&br) { BEYAZ } else { IKINCIL }, a);
            self.bolgeler.push((br, Eylem::Secenek("hava_f")));
            let dg = dg + 14.0;
            self.simge(rt, f, gs, &self.b.simge_buyuk, dikdortgen(cx + dg + 8.0, y0 + 30.0, 40.0, 40.0), gr, a);
            self.yazi(rt, f, weather::gok_yazi(hv.kod), &self.b.orta, dikdortgen(cx, y0 + 80.0, 240.0, 20.0), BEYAZ, a);
            let ruzgar = if mph { hv.ruzgar * 0.621_371 } else { hv.ruzgar };
            let ayrinti = crate::i18n::f(
                if mph { "Hissedilen {h}° · Nem {n} · Rüzgâr {r} mph" } else { "Hissedilen {h}° · Nem {n} · Rüzgâr {r} km/sa" },
                &[("h", &(d(hv.hissedilen).round() as i32).to_string()), ("n", &crate::i18n::yuzde(hv.nem.round())), ("r", &(ruzgar.round() as i32).to_string())],
            );
            // tiklayinca km/sa / mph degisir
            let ar = dikdortgen(cx, y0 + 100.0, 250.0, 22.0);
            self.yazi(rt, f, &ayrinti, &self.b.minik, dikdortgen(cx, y0 + 102.0, 250.0, 18.0), if self.ustunde(&ar) { BEYAZ } else { IKINCIL }, a);
            self.bolgeler.push((ar, Eylem::Secenek("hava_mph")));
            // tahmin: ustte 1 sa / 4 sa / Gun secici, altinda 6 sutun
            let sx = cx + 270.0;
            let sg = cg - 270.0;
            let secenekler: [(u8, &str, &'static str); 3] = [
                (1, crate::i18n::m("1 sa"), "hava_aralik:1"),
                (4, crate::i18n::m("4 sa"), "hava_aralik:4"),
                (24, crate::i18n::m("Gün#hava"), "hava_aralik:24"),
            ];
            let dg = 46.0;
            let mut dx = sx + sg - dg * 3.0;
            self.kutu(rt, f, dikdortgen(dx - 2.0, y0 - 4.0, dg * 3.0 + 4.0, 22.0), 11.0, BEYAZ, 0.06 * a);
            for (deger, ad, kimlik) in secenekler {
                let r = dikdortgen(dx, y0 - 2.0, dg, 18.0);
                let secili = self.hava_aralik == deger;
                if secili {
                    self.kutu(rt, f, r, 9.0, BEYAZ, 0.16 * a);
                } else if self.ustunde(&r) {
                    self.kutu(rt, f, r, 9.0, BEYAZ, 0.08 * a);
                }
                self.yazi(rt, f, ad, &self.b.merkez, r, if secili { BEYAZ } else { IKINCIL }, a);
                self.bolgeler.push((r, Eylem::Secenek(kimlik)));
                dx += dg;
            }
            // (ust yazi, gok kodu, gunduz, ana derece, ikinci derece)
            let sutunlar: Vec<(String, u32, bool, f32, Option<f32>)> = if self.hava_aralik == 24 {
                hv.gunluk
                    .iter()
                    .take(6)
                    .enumerate()
                    .map(|(i, g)| {
                        let ad = if i == 0 { crate::i18n::m("Bugün").to_string() } else { kisa_gun(g.haftagunu) };
                        (ad, g.kod, true, g.en_yuksek, Some(g.en_dusuk))
                    })
                    .collect()
            } else {
                let adim = if self.hava_aralik == 4 { 4 } else { 1 };
                hv.saatlik
                    .iter()
                    .step_by(adim)
                    .take(6)
                    .enumerate()
                    .map(|(i, s)| {
                        let ad = if i == 0 { crate::i18n::m("Şimdi").to_string() } else { format!("{:02}:00", s.saat) };
                        (ad, s.kod, s.gunduz, s.sicaklik, None)
                    })
                    .collect()
            };
            if !sutunlar.is_empty() {
                let kg = sg / sutunlar.len() as f32;
                for (i, (ust, kod, gunduz, d1, d2)) in sutunlar.iter().enumerate() {
                    let x = sx + i as f32 * kg;
                    self.yazi(rt, f, ust, &self.b.merkez, dikdortgen(x, y0 + 26.0, kg, 18.0), IKINCIL, a);
                    let (gs, gr) = Self::gok_simge(weather::gok(*kod, *gunduz));
                    self.simge(rt, f, gs, &self.b.simge_buyuk, dikdortgen(x, y0 + 48.0, kg, 36.0), gr, a);
                    self.yazi(rt, f, &format!("{}°", d(*d1).round() as i32), &self.b.merkez_kalin, dikdortgen(x, y0 + 88.0, kg, 20.0), BEYAZ, a);
                    if let Some(d2) = d2 {
                        self.yazi(rt, f, &format!("{}°", d(*d2).round() as i32), &self.b.merkez, dikdortgen(x, y0 + 108.0, kg, 18.0), IKINCIL, a);
                    }
                }
            }
        }
    }
}
