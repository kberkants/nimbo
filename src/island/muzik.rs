//! Muzik sekmesi: dalga, kayan yazi, calar cizimi.

use super::*;

impl Ada {
    /// Ses dalgasi cubuklari. `ayna`: bantlar ortadan iki yana yayilir (genis gosterim).
    pub(super) unsafe fn dalga_ciz(&self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, x: f32, ym: f32, g: f32, en_y: f32, sayi: usize, ayna: bool, a: f32) {
        let bant = *battery::kilit(&crate::visualizer::CUBUKLAR);
        let n = crate::visualizer::BANT;
        let adim = g / sayi as f32;
        let kalin = (adim * 0.55).clamp(2.0, 3.5);
        unsafe {
            f.SetColor(&renk(self.vurgu(), a));
            for i in 0..sayi {
                // bu cubuga dusen bant
                let t = if ayna {
                    let orta = (sayi as f32 - 1.0) / 2.0;
                    ((i as f32 - orta).abs() / (orta + 0.5)).min(0.999)
                } else {
                    i as f32 / sayi as f32
                };
                let k = t * (n - 1) as f32;
                let (k0, oran) = (k.floor() as usize, k.fract());
                let v = bant[k0] * (1.0 - oran) + bant[(k0 + 1).min(n - 1)] * oran;
                let yuk = (v * en_y).max(kalin);
                let cx = x + i as f32 * adim + (adim - kalin) / 2.0;
                rt.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT { rect: dikdortgen(cx, ym - yuk / 2.0, kalin, yuk), radiusX: kalin / 2.0, radiusY: kalin / 2.0 },
                    f,
                );
            }
        }
    }

    /// Tam genislikte dalga + ilerleme cubugu. Sessizken/dururken duz bir cizgi gibi gorunur.
    pub(super) unsafe fn dalga_ilerleme(&self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, x: f32, ym: f32, g: f32, en_y: f32, oran: f32, caliyor: bool, a: f32) {
        let bant = if caliyor { *battery::kilit(&crate::visualizer::CUBUKLAR) } else { [0.0; crate::visualizer::BANT] };
        let n = crate::visualizer::BANT;
        let adim = 4.0;
        let kalin = 2.4;
        let sayi = (g / adim) as usize;
        let sinir = x + g * oran.clamp(0.0, 1.0);
        let vurgu = self.vurgu();
        unsafe {
            for i in 0..sayi {
                // ortada baslar (bas sesler), iki yana tizlere dogru; her cubuga sabit bir dogal oynama
                let orta = (sayi as f32 - 1.0) / 2.0;
                let t = ((i as f32 - orta).abs() / (orta + 0.5)).min(0.999);
                let k = t * (n - 1) as f32;
                let (k0, kesir) = (k.floor() as usize, k.fract());
                let v = bant[k0] * (1.0 - kesir) + bant[(k0 + 1).min(n - 1)] * kesir;
                let oynama = 0.55 + 0.45 * (((i as u32).wrapping_mul(2654435761) >> 24) as f32 / 255.0);
                let yuk = (v * oynama * en_y).max(kalin);
                let cx = x + i as f32 * adim;
                let (c, al) = if cx + kalin / 2.0 <= sinir { (vurgu, a) } else { (0xffffff, 0.22 * a) };
                f.SetColor(&renk(c, al));
                rt.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT { rect: dikdortgen(cx, ym - yuk / 2.0, kalin, yuk), radiusX: kalin / 2.0, radiusY: kalin / 2.0 },
                    f,
                );
            }
        }
    }

    /// Sigmayan yaziyi 2 sn bekleyip yavasca kaydirir (bastan sona, sonra yeniden).
    pub(super) unsafe fn kayan_yazi(&self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, metin: &str, bicim: &IDWriteTextFormat, r: D2D_RECT_F, c: u32, a: f32) {
        let genislik = r.right - r.left;
        let yg = self.olc(metin, bicim);
        let calisiyor = self.canli_aralik > 0 && self.canli_aralik <= 100;
        if yg <= genislik || !calisiyor {
            unsafe { self.yazi(rt, f, metin, bicim, r, c, a) };
            return;
        }
        let bosluk = 40.0;
        let hiz = 30.0; // dp / sn
        let bekle = 2.0;
        let tur = bekle + (yg + bosluk) / hiz;
        let t = self.kayan_bas.elapsed().as_secs_f32() % tur;
        let kay = ((t - bekle).max(0.0) * hiz).min(yg + bosluk);
        unsafe {
            rt.PushAxisAlignedClip(&r, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            for ek in [0.0, yg + bosluk] {
                let x = r.left - kay + ek;
                self.yazi(rt, f, metin, bicim, dikdortgen(x, r.top, yg + 8.0, r.bottom - r.top), c, a);
            }
            rt.PopAxisAlignedClip();
        }
    }

    pub(super) unsafe fn muzik_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, cx: f32, cg: f32, y0: f32, alt: f32, a: f32) {
        let n = self.kaynaklar.len();
        if n < 2 {
            unsafe { self.muzik_icerik(rt, f, cx, cg, y0, alt, a) };
            return;
        }
        let kayma = self.kaynak_kayma();
        let i = self.kaynak_sira();
        unsafe {
            // icerik kayma kadar yana gider ve hafifce solar
            let mut eski = Matrix3x2::default();
            rt.GetTransform(&mut eski);
            let mut m = eski;
            m.m31 += kayma;
            rt.PushAxisAlignedClip(&dikdortgen(cx - 4.0, y0, cg + 8.0, alt - y0), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            rt.SetTransform(&m);
            let sol = (1.0 - kayma.abs() / 320.0).clamp(0.3, 1.0);
            let bolge_say = self.bolgeler.len();
            self.muzik_icerik(rt, f, cx, cg, y0, alt, a * sol);
            rt.SetTransform(&eski);
            if kayma != 0.0 {
                // kayarken tiklama bolgeleri yanlis yerde: atla
                self.bolgeler.truncate(bolge_say);
            }
            // yandan gelen komsu kaynagin adi
            let komsu = if kayma < 0.0 { self.kaynaklar.get(i + 1) } else if kayma > 0.0 && i > 0 { self.kaynaklar.get(i - 1) } else { None };
            if let Some(k) = komsu.filter(|_| self.kaynak_kay.is_some()) {
                let ka = (kayma.abs() / 120.0).min(1.0) * a;
                let kx = if kayma < 0.0 { cx + cg + kayma } else { cx + kayma - 160.0 };
                self.yazi(rt, f, &k.ad, &self.b.buyuk_orta, dikdortgen(kx, y0 + 40.0, 160.0, 30.0), BEYAZ, ka);
            }
            rt.PopAxisAlignedClip();
            // kaynak hapi: her kaynakta kapak altinda sabit konumda durur
            // tiklayinca sabitlenir: baska kaynak calmaya baslasa da ada bunda kalir (igne)
            let k = self.kaynaklar[i.min(n - 1)].clone();
            let tg = self.olc(&k.ad, &self.b.kucuk).min(56.0);
            let ig = 16.0;
            let hap_w = (tg + 22.0 + ig).min(98.0);
            let hr = dikdortgen(cx + 6.0 + (104.0 - hap_w) / 2.0, y0 + 85.0, hap_w, 20.0);
            let ust = self.ustunde(&hr);
            if k.sabit {
                self.kutu(rt, f, hr, 10.0, self.vurgu(), if ust { 1.0 } else { 0.95 } * a);
                if k.caliyor {
                    f.SetColor(&renk(0x000000, a));
                    rt.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { x: hr.left + 10.0, y: hr.top + 10.0 }, radiusX: 2.5, radiusY: 2.5 }, f);
                }
                self.yazi(rt, f, &k.ad, &self.b.kucuk, dikdortgen(hr.left + 17.0, hr.top, tg + 6.0, 20.0), 0x000000, a);
                let ir = dikdortgen(hr.right - ig - 6.0, hr.top, ig, 20.0);
                self.simge(rt, f, '\u{E840}', &self.b.simge_kucuk, ir, 0x000000, a);
            } else {
                self.kutu(rt, f, hr, 10.0, ZEMIN, 0.82 * a);
                self.kutu(rt, f, hr, 10.0, BEYAZ, if ust { 0.18 } else { 0.08 } * a);
                f.SetColor(&renk(BEYAZ, if ust { 0.35 } else { 0.14 } * a));
                rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: hr, radiusX: 10.0, radiusY: 10.0 }, f, 1.0, None::<&ID2D1StrokeStyle>);
                if k.caliyor {
                    f.SetColor(&renk(self.vurgu(), a));
                    rt.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { x: hr.left + 10.0, y: hr.top + 10.0 }, radiusX: 2.5, radiusY: 2.5 }, f);
                }
                self.yazi(rt, f, &k.ad, &self.b.kucuk, dikdortgen(hr.left + 17.0, hr.top, tg + 6.0, 20.0), BEYAZ, a);
                let ir = dikdortgen(hr.right - ig - 6.0, hr.top, ig, 20.0);
                self.simge(rt, f, S_IGNE, &self.b.simge_kucuk, ir, IKINCIL, if ust { a } else { 0.55 * a });
            }
            // Kaynak hapi kapagin uzerinde oldugu icin KaynakAc'tan once eslesmeli
            self.bolgeler.insert(0, (hr, Eylem::KaynakSabit));
            self.ipucu_ekle(hr, if k.sabit { "Bu kaynak sabitlendi (kaldırmak için tıkla)" } else { "Bu medya kaynağını sabitle" });
            // kenar oklari
            for (yon, s, x) in [(-1, '\u{E76B}', cx - 17.0), (1, '\u{E76C}', cx + cg + 1.0)] {
                let var = if yon < 0 { i > 0 } else { i + 1 < n };
                if !var {
                    continue;
                }
                let r = dikdortgen(x, y0 + 36.0, 16.0, 36.0);
                let ust = self.ustunde(&r);
                if ust {
                    self.kutu(rt, f, r, 8.0, BEYAZ, 0.1 * a);
                }
                self.simge(rt, f, s, &self.b.dugme, r, BEYAZ, if ust { 0.7 } else { 0.25 } * a);
                self.bolgeler.push((en_az_hedef(r, 24.0), Eylem::KaynakYon(yon)));
            }
            // sayfa noktalari (ilerleme yazilarinin ortasinda)
            let ny = alt - 11.0;
            let top_g = (n - 1) as f32 * 11.0 + 16.0;
            let mut nx = cx + cg / 2.0 - top_g / 2.0;
            for (j, k) in self.kaynaklar.clone().iter().enumerate() {
                let (g, c, al) = if j == i { (16.0, BEYAZ, 0.9) } else if k.caliyor { (5.0, self.vurgu(), 0.75) } else { (5.0, BEYAZ, 0.3) };
                self.kutu(rt, f, dikdortgen(nx, ny - 2.5, g, 5.0), 2.5, c, al * a);
                self.bolgeler.push((dikdortgen(nx - 3.0, ny - 7.0, g + 6.0, 14.0), Eylem::KaynakSec(j)));
                nx += g + 6.0;
            }
        }
    }

    pub(super) unsafe fn muzik_icerik(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, cx: f32, cg: f32, y0: f32, alt: f32, a: f32) {
        let Some(s) = self.sarki.clone() else {
            // muzik kapaliysa sekme yine gorunur: ayarlardan geri acilabilsin
            let kapali = self.ayar_kopya.as_ref().is_some_and(|a| !a.muzik);
            let t = if kapali { crate::i18n::m("Müzik kapalı") } else { crate::i18n::m("Müzik çalmıyor") };
            unsafe { self.ortada_yazi(rt, f, S_MUZIK, t, cx, cg, y0, a) };
            return;
        };
        let vurgu = self.vurgu();
        unsafe {
            // kapak + yazi + dugmeler bir blok olarak ortalanir
            let alt_yazi = if s.sanatci.is_empty() { "—".to_string() } else { s.sanatci.clone() };
            let soz_var = self.ayar_kopya.as_ref().is_none_or(|x| x.sarki_sozleri) && !self.sozler.is_empty();
            // kapak solda; soz varsa baslik ve dugmeler orta-solda, sozler sagda; yoksa ortada
            let kr = dikdortgen(cx + 6.0, y0 + 4.0, 104.0, 104.0);
            self.bolgeler.push((kr, Eylem::KaynakAc));
            if !self.kapak_ciz(rt, kr, 14.0, a) {
                self.kutu(rt, f, kr, 14.0, vurgu, 0.15 * a);
                self.simge(rt, f, S_MUZIK, &self.b.simge_buyuk, kr, vurgu, a);
            }
            let (mx, tg) = if soz_var { (cx + 216.0, 196.0) } else { (cx + cg / 2.0, cg - 2.0 * 130.0) };
            self.kayan_yazi(rt, f, &s.baslik, &self.b.buyuk_orta, dikdortgen(mx - tg / 2.0, y0 + 4.0, tg, 26.0), BEYAZ, a);
            self.yazi(rt, f, &alt_yazi, &self.b.orta_merkez, dikdortgen(mx - tg / 2.0, y0 + 30.0, tg, 20.0), IKINCIL, a);
            let (uyg_ses, uyg_sessiz) = self
                .muzik_uyg_bul()
                .and_then(|i| self.ses_durum.uygulamalar.get(i))
                .map(|u| (u.seviye, u.sessiz))
                .unwrap_or((self.ses_durum.seviye, self.ses_durum.sessiz));
            // dugmeler
            if soz_var {
                let dy = y0 + 54.0;
                self.dugme(rt, f, dikdortgen(mx - 58.0, dy + 4.0, 32.0, 32.0), S_ONCEKI, BEYAZ, a, Eylem::Muzik(Komut::Onceki));
                let or = dikdortgen(mx - 20.0, dy, 40.0, 40.0);
                let ust = self.ustunde(&or);
                self.kutu(rt, f, or, 20.0, vurgu, if ust { 1.0 } else { 0.85 } * a);
                self.simge(rt, f, if s.caliyor { S_DURAKLAT } else { S_OYNAT }, &self.b.simge, or, ZEMIN, a);
                self.bolgeler.push((or, Eylem::Muzik(Komut::OynatDuraklat)));
                self.dugme(rt, f, dikdortgen(mx + 26.0, dy + 4.0, 32.0, 32.0), S_SONRAKI, BEYAZ, a, Eylem::Muzik(Komut::Sonraki));
                // calan programin ses kontrolu (sozler varken dugmelerin altinda)
                let (vx, vy) = (cx + 122.0, y0 + 96.0);
                let sr = dikdortgen(vx, vy, 20.0, 20.0);
                self.simge(rt, f, if uyg_sessiz { S_SESSIZ } else { S_SES }, &self.b.simge_kucuk, sr, if uyg_sessiz { KIRMIZI } else { IKINCIL }, a);
                self.bolgeler.push((en_az_hedef(sr, 24.0), Eylem::MuzikSessiz));
                let mr = dikdortgen(vx + 22.0, vy, 20.0, 20.0);
                let m_ust = self.ustunde(&mr);
                if m_ust {
                    self.kutu(rt, f, mr, 6.0, BEYAZ, 0.14 * a);
                }
                self.yazi(rt, f, "−", &self.b.merkez, mr, if m_ust { BEYAZ } else { IKINCIL }, a);
                self.bolgeler.push((mr, Eylem::MuzikSesAdim(-5)));
                let (cx0, cw) = (vx + 45.0, 86.0);
                let oran_ses = if uyg_sessiz { 0.0 } else { uyg_ses };
                self.cubuk(rt, f, cx0, vy + 8.0, cw, 4.0, oran_ses, if uyg_sessiz { IKINCIL } else { vurgu }, a);
                self.bolgeler.push((dikdortgen(cx0, vy, cw, 20.0), Eylem::MuzikSesCubugu));
                let pr = dikdortgen(cx0 + cw + 3.0, vy, 20.0, 20.0);
                let p_ust = self.ustunde(&pr);
                if p_ust {
                    self.kutu(rt, f, pr, 6.0, BEYAZ, 0.14 * a);
                }
                self.yazi(rt, f, "+", &self.b.merkez, pr, if p_ust { BEYAZ } else { IKINCIL }, a);
                self.bolgeler.push((pr, Eylem::MuzikSesAdim(5)));
                self.yazi(rt, f, &crate::i18n::yuzde((oran_ses * 100.0).round()), &self.b.minik_sag, dikdortgen(pr.right + 2.0, vy, 32.0, 20.0), IKINCIL, a);
                self.sozleri_ciz(rt, f, cx + 324.0, y0 + 2.0, cg - 324.0, 110.0, s.simdiki_konum(), a);
            } else {
                let dy = y0 + 62.0;
                self.dugme(rt, f, dikdortgen(mx - 70.0, dy + 4.0, 36.0, 36.0), S_ONCEKI, BEYAZ, a, Eylem::Muzik(Komut::Onceki));
                let or = dikdortgen(mx - 22.0, dy, 44.0, 44.0);
                let ust = self.ustunde(&or);
                self.kutu(rt, f, or, 22.0, vurgu, if ust { 1.0 } else { 0.85 } * a);
                self.simge(rt, f, if s.caliyor { S_DURAKLAT } else { S_OYNAT }, &self.b.simge, or, ZEMIN, a);
                self.bolgeler.push((or, Eylem::Muzik(Komut::OynatDuraklat)));
                self.dugme(rt, f, dikdortgen(mx + 34.0, dy + 4.0, 36.0, 36.0), S_SONRAKI, BEYAZ, a, Eylem::Muzik(Komut::Sonraki));
                // calan programin sesi (- / +)
                self.dugme(rt, f, dikdortgen(mx + 82.0, dy + 4.0, 36.0, 36.0), if uyg_sessiz { S_SESSIZ } else { S_SES }, if uyg_sessiz { KIRMIZI } else { IKINCIL }, a, Eylem::MuzikSessiz);
                let (vx, vy) = (mx + 124.0, dy + 11.0);
                let mr = dikdortgen(vx, vy, 22.0, 22.0);
                let m_ust = self.ustunde(&mr);
                if m_ust {
                    self.kutu(rt, f, mr, 6.0, BEYAZ, 0.14 * a);
                }
                self.yazi(rt, f, "−", &self.b.merkez, mr, if m_ust { BEYAZ } else { IKINCIL }, a);
                self.bolgeler.push((mr, Eylem::MuzikSesAdim(-5)));
                let (cx0, cw) = (vx + 25.0, 74.0);
                let oran_ses = if uyg_sessiz { 0.0 } else { uyg_ses };
                self.cubuk(rt, f, cx0, vy + 9.0, cw, 4.0, oran_ses, if uyg_sessiz { IKINCIL } else { vurgu }, a);
                self.bolgeler.push((dikdortgen(cx0, vy, cw, 22.0), Eylem::MuzikSesCubugu));
                let pr = dikdortgen(cx0 + cw + 3.0, vy, 22.0, 22.0);
                let p_ust = self.ustunde(&pr);
                if p_ust {
                    self.kutu(rt, f, pr, 6.0, BEYAZ, 0.14 * a);
                }
                self.yazi(rt, f, "+", &self.b.merkez, pr, if p_ust { BEYAZ } else { IKINCIL }, a);
                self.bolgeler.push((pr, Eylem::MuzikSesAdim(5)));
            }
            // ilerleme
            // ilerleme: sesle hareket eden dalga; calinan kisim vurgu renginde
            let by = alt - 28.0;
            let mut oran = if s.sure_ms > 0 { s.simdiki_konum() as f32 / s.sure_ms as f32 } else { 0.0 };
            let alan = dikdortgen(cx, by - 10.0, cg, 20.0);
            let surukleniyor = matches!(self.surukle, Some((_, Eylem::Ilerleme)));
            if surukleniyor {
                oran = ((self.fare.0 - cx) / cg).clamp(0.0, 1.0);
            }
            self.dalga_ilerleme(rt, f, cx, by, cg, 14.0, oran, s.caliyor, a);
            // ustune gelince (ya da surüklerken) konumda kucuk bir yuvarlak: tutup surukle, birakinca oraya git
            if s.sure_ms > 0 && (surukleniyor || self.ustunde(&alan)) {
                let kx = cx + cg * oran.clamp(0.0, 1.0);
                f.SetColor(&renk(ZEMIN, a));
                rt.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { x: kx, y: by }, radiusX: 7.5, radiusY: 7.5 }, f);
                f.SetColor(&renk(vurgu, a));
                rt.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { x: kx, y: by }, radiusX: 6.0, radiusY: 6.0 }, f);
                f.SetColor(&renk(0xffffff, a));
                rt.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { x: kx, y: by }, radiusX: 2.2, radiusY: 2.2 }, f);
            }
            if s.sure_ms > 0 {
                let konum = s.simdiki_konum();
                self.bolgeler.push((dikdortgen(cx, by - 10.0, cg, 20.0), Eylem::Ilerleme));
                self.yazi(rt, f, &dk_sn(konum), &self.b.minik, dikdortgen(cx, by + 9.0, 80.0, 16.0), IKINCIL, a);
                self.yazi(rt, f, &dk_sn(s.sure_ms), &self.b.minik_sag, dikdortgen(cx + cg - 80.0, by + 9.0, 80.0, 16.0), IKINCIL, a);
            }
        }
    }

    /// Sag tarafta 5 satirlik senkronize sarki sozleri: ortada anlik, ust/alta dogru bulaniklasip soluklasir.
    unsafe fn sozleri_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, lx: f32, ly: f32, lg: f32, lh: f32, konum_ms: u64, a: f32) {
        let satir_h = 22.0;
        let aktif = crate::lyrics::aktif_satir(&self.sozler, konum_ms);
        if aktif != self.soz_son_idx {
            let yon = match (self.soz_son_idx, aktif) {
                (Some(eski), Some(yeni)) if yeni < eski => -1.0,
                _ => 1.0,
            };
            self.soz_son_idx = aktif;
            self.soz_gecis = Some((Instant::now(), yon * satir_h));
        }
        let kayma = self
            .soz_gecis
            .map(|(t, bas)| {
                let p = (t.elapsed().as_secs_f32() / 0.22).min(1.0);
                let ease = 1.0 - (1.0 - p).powi(3);
                bas * (1.0 - ease)
            })
            .unwrap_or(0.0);
        // Ilk satir henuz baslamadiysa merkez = -1 (ilk satirlar altta gelecek olanlarda gorunsun)
        let merkez: isize = aktif.map(|i| i as isize).unwrap_or(-1);
        let clip = dikdortgen(lx, ly, lg, lh);
        unsafe {
            rt.PushAxisAlignedClip(&clip, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            for d in -2isize..=2isize {
                let idx = merkez + d;
                if idx < 0 || idx >= self.sozler.len() as isize {
                    continue;
                }
                let ham = self.sozler[idx as usize].metin.trim();
                let metin = if ham.is_empty() { "♪" } else { ham };
                let ry = ly + (d + 2) as f32 * satir_h + kayma;
                let rect = dikdortgen(lx, ry, lg, satir_h);
                if d == 0 {
                    if self.olc(metin, &self.b.soz_aktif) > lg {
                        self.kayan_yazi(rt, f, metin, &self.b.soz_aktif, rect, BEYAZ, a);
                    } else {
                        self.yazi(rt, f, metin, &self.b.soz_aktif, rect, BEYAZ, a);
                    }
                } else if d.abs() == 1 {
                    let bicim = &self.b.soz_yakin;
                    for (ox, oy) in [(-0.9, -0.6), (0.9, -0.6), (-0.9, 0.6), (0.9, 0.6)] {
                        self.yazi(rt, f, metin, bicim, dikdortgen(lx + ox, ry + oy, lg, satir_h), BEYAZ, 0.10 * a);
                    }
                    self.yazi(rt, f, metin, bicim, rect, BEYAZ, 0.36 * a);
                } else {
                    let bicim = &self.b.soz_uzak;
                    for (ox, oy) in [(-1.6, -1.0), (1.6, -1.0), (-1.6, 1.0), (1.6, 1.0)] {
                        self.yazi(rt, f, metin, bicim, dikdortgen(lx + ox, ry + oy, lg, satir_h), BEYAZ, 0.05 * a);
                    }
                    for (ox, oy) in [(-0.8, 0.0), (0.8, 0.0)] {
                        self.yazi(rt, f, metin, bicim, dikdortgen(lx + ox, ry + oy, lg, satir_h), BEYAZ, 0.05 * a);
                    }
                    self.yazi(rt, f, metin, bicim, rect, BEYAZ, 0.15 * a);
                }
            }
            rt.PopAxisAlignedClip();
        }
    }
}
