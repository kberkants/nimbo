//! Cizim: ana cizim dongusu, kucuk cizim yardimcilari, kapak/logo, acik hal.

use super::*;

impl Ada {
    pub fn ciz(&mut self) {
        if self.dc.is_invalid() {
            return;
        }
        if self.rt.is_none() {
            self.rt_kur();
        }
        let (Some(rt), Some(f)) = (self.rt.clone(), self.firca.clone()) else { return };
        self.bolgeler.clear();
        self.sekme_kutulari.clear();
        self.ipuclari.clear();
        self.hover_alanlar.borrow_mut().clear();
        // Sadece seridin kapladigi alan (ve onceki karede kapladigi alan) temizlenip ekrana verilir:
        // kucuk gorunumlerde 30 fps'de tum yuzeyi kopyalamasin
        let alan = RECT { left: 0, top: 0, right: self.pg, bottom: self.py };
        let simdi = {
            let (w, h) = self.boy;
            let x0 = (PEN_G - w) / 2.0;
            let o = self.olcek;
            let (sol, sag, alt) = (x0.min((PEN_G - 220.0) / 2.0) - 2.0, (x0 + w).max((PEN_G + 220.0) / 2.0) + 2.0, h.max(16.0) + 2.0);
            RECT {
                left: ((sol * o).floor() as i32).clamp(0, self.pg),
                top: 0,
                right: ((sag * o).ceil() as i32).clamp(0, self.pg),
                bottom: ((alt * o).ceil() as i32).clamp(0, self.py),
            }
        };
        let kirli = match self.kirli {
            Some(k) => RECT { left: k.left.min(simdi.left), top: 0, right: k.right.max(simdi.right), bottom: k.bottom.max(simdi.bottom) },
            None => alan,
        };
        let sonuc = unsafe {
            if rt.BindDC(self.dc, &alan).is_err() {
                return;
            }
            rt.BeginDraw();
            let o = self.olcek;
            rt.PushAxisAlignedClip(
                &D2D_RECT_F { left: kirli.left as f32 / o, top: 0.0, right: kirli.right as f32 / o, bottom: kirli.bottom as f32 / o },
                windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_ALIASED,
            );
            rt.Clear(Some(&renk(0, 0.0)));
            self.icerik(&rt, &f);
            rt.PopAxisAlignedClip();
            rt.EndDraw(None, None)
        };
        if let Err(e) = sonuc {
            gunluk(&format!("EndDraw: {e}; cizim yuzeyi yeniden kuruluyor"));
            self.kirli = None;
            self.rt = None;
            self.firca = None;
            self.kapak = None;
            self.logo = None;
            self.onbellek_temizle();
            return;
        }
        self.hover_imza = self.hover_alanlar.borrow().iter().map(|r| icinde(r, self.fare.0, self.fare.1)).collect();
        let saydam = if self.gorunum == Gorunum::Huzme {
            255
        } else {
            (self.gorunus.zemin_saydam as f32 * 2.55).round().clamp(76.0, 255.0) as u8
        };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: saydam,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        unsafe {
            use windows::Win32::UI::WindowsAndMessaging::{UPDATELAYEREDWINDOWINFO, UpdateLayeredWindowIndirect};
            let boyut = SIZE { cx: self.pg, cy: self.py };
            let kaynak = POINT { x: 0, y: 0 };
            let bilgi = UPDATELAYEREDWINDOWINFO {
                cbSize: std::mem::size_of::<UPDATELAYEREDWINDOWINFO>() as u32,
                hdcDst: Default::default(),
                pptDst: &self.konum,
                psize: &boyut,
                hdcSrc: self.dc,
                pptSrc: &kaynak,
                crKey: COLORREF(0),
                pblend: &blend,
                dwFlags: ULW_ALPHA,
                prcDirty: &kirli,
            };
            if UpdateLayeredWindowIndirect(self.hwnd, &bilgi).as_bool() {
                self.kirli = Some(simdi);
            } else {
                // olmadiysa bir dahaki kare her seyi yeniden versin
                self.kirli = None;
                let _ = UpdateLayeredWindow(self.hwnd, None, Some(&self.konum), Some(&boyut), Some(self.dc), Some(&kaynak), COLORREF(0), Some(&blend), ULW_ALPHA);
            }
        }
    }

    pub(super) unsafe fn yazi(
        &self,
        rt: &ID2D1DCRenderTarget,
        f: &ID2D1SolidColorBrush,
        metin: &str,
        bicim: &IDWriteTextFormat,
        r: D2D_RECT_F,
        c: u32,
        a: f32,
    ) {
        utf16_ile(metin, |s| unsafe { self.yazi_u16(rt, f, s, bicim, r, c, a) });
    }

    /// Sabit genislikli rakamlarla (`tnum`) yazi cizer: saat/zamanlayici/kronometre titremesin.
    pub(super) unsafe fn yazi_tnum(
        &self,
        rt: &ID2D1DCRenderTarget,
        f: &ID2D1SolidColorBrush,
        metin: &str,
        bicim: &IDWriteTextFormat,
        r: D2D_RECT_F,
        c: u32,
        a: f32,
    ) {
        let Some(typo) = &self.tnum else {
            unsafe { self.yazi(rt, f, metin, bicim, r, c, a) };
            return;
        };
        utf16_ile(metin, |s| unsafe {
            let g = (r.right - r.left).max(1.0);
            let y = (r.bottom - r.top).max(1.0);
            if let Ok(layout) = self.dw.CreateTextLayout(s, bicim, g, y) {
                let _ = layout.SetTypography(typo, DWRITE_TEXT_RANGE { startPosition: 0, length: s.len() as u32 });
                let ys = self.gorunus.yazi_saydam as f32 / 100.0;
                let (c, a) = match c {
                    BEYAZ => (self.gorunus.yazi_renk, a * ys),
                    IKINCIL => (self.gorunus.yazi_renk, a * ys * if self.tema_acik { 0.68 } else { 0.60 }),
                    _ => (acik_tema_renk(c, self.tema_acik), a),
                };
                f.SetColor(&renk(c, a));
                rt.DrawTextLayout(Vector2 { x: r.left, y: r.top }, &layout, f, D2D1_DRAW_TEXT_OPTIONS_CLIP);
            } else {
                self.yazi_u16(rt, f, s, bicim, r, c, a);
            }
        });
    }

    unsafe fn yazi_u16(
        &self,
        rt: &ID2D1DCRenderTarget,
        f: &ID2D1SolidColorBrush,
        s: &[u16],
        bicim: &IDWriteTextFormat,
        r: D2D_RECT_F,
        c: u32,
        a: f32,
    ) {
        // Beyaz ve gri yazilar kullanicinin sectigi yazi rengine ve saydamligina uyar
        let ys = self.gorunus.yazi_saydam as f32 / 100.0;
        let (c, a) = match c {
            BEYAZ => (self.gorunus.yazi_renk, a * ys),
            IKINCIL => (self.gorunus.yazi_renk, a * ys * if self.tema_acik { 0.68 } else { 0.60 }),
            _ => (acik_tema_renk(c, self.tema_acik), a),
        };
        unsafe {
            f.SetColor(&renk(c, a));
            rt.DrawText(s, bicim, &r, f, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
        }
    }

    pub(super) unsafe fn simge(&self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, s: char, bicim: &IDWriteTextFormat, r: D2D_RECT_F, c: u32, a: f32) {
        let mut buf = [0u16; 2];
        let u = s.encode_utf16(&mut buf);
        unsafe { self.yazi_u16(rt, f, u, bicim, r, c, a) }
    }

    pub(super) unsafe fn kutu(&self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, r: D2D_RECT_F, yaricap: f32, c: u32, a: f32) {
        // acik Windows temasinda yari saydam beyaz parlama katmanlari koyu olur (opak beyaz dugme/ornek kutusu haric)
        let c = if self.tema_acik && c == BEYAZ && a < 0.85 { self.gorunus.yazi_renk } else { c };
        unsafe {
            f.SetColor(&renk(c, a));
            rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r, radiusX: yaricap, radiusY: yaricap }, f);
        }
    }

    pub(super) fn ustunde(&self, r: &D2D_RECT_F) -> bool {
        self.hover_alanlar.borrow_mut().push(*r);
        icinde(r, self.fare.0, self.fare.1)
    }

    /// Yuvarlak simge dugmesi; fare ustundeyse biraz parlar.
    pub(super) unsafe fn dugme(
        &mut self,
        rt: &ID2D1DCRenderTarget,
        f: &ID2D1SolidColorBrush,
        r: D2D_RECT_F,
        s: char,
        c: u32,
        a: f32,
        e: Eylem,
    ) {
        let ust = self.ustunde(&r);
        let yc = (r.bottom - r.top).min(r.right - r.left) / 2.0;
        let simge_r = if s == S_OYNAT { D2D_RECT_F { left: r.left + 1.0, right: r.right + 1.0, ..r } } else { r };
        unsafe {
            self.kutu(rt, f, r, yc, BEYAZ, if ust { 0.18 } else { 0.07 } * a);
            self.simge(rt, f, s, &self.b.dugme, simge_r, c, a);
        }
        self.bolgeler.push((r, e));
    }

    pub(super) unsafe fn cubuk(&self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, x: f32, y: f32, g: f32, k: f32, oran: f32, c: u32, a: f32) {
        unsafe {
            self.kutu(rt, f, dikdortgen(x, y, g, k), k / 2.0, BEYAZ, 0.12 * a);
            let dolu = (g * oran.clamp(0.0, 1.0)).max(k);
            self.kutu(rt, f, dikdortgen(x, y, dolu, k), k / 2.0, acik_tema_renk(c, self.tema_acik), a);
        }
    }

    pub(super) fn onbellek_temizle(&mut self) {
        self.kapak_firca = None;
        self.pano_bmp.clear();
        self.pano_buyuk_bmp = None;
        self.gecis_onb.borrow_mut().clear();
    }

    pub(super) fn kapak_bitmap(&mut self, rt: &ID2D1DCRenderTarget) -> Option<ID2D1Bitmap> {
        let k = self.sarki.as_ref()?.kapak.clone()?;
        if let Some((eski, bmp)) = &self.kapak {
            if Arc::ptr_eq(eski, &k) {
                return Some(bmp.clone());
            }
        }
        let ozellik = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0,
            dpiY: 96.0,
        };
        let bmp = unsafe {
            rt.CreateBitmap(
                D2D_SIZE_U { width: KAPAK_BOY, height: KAPAK_BOY },
                Some(k.bgra.as_ptr() as *const _),
                KAPAK_BOY * 4,
                &ozellik,
            )
            .ok()?
        };
        self.kapak = Some((k, bmp.clone()));
        self.kapak_firca = None;
        Some(bmp)
    }

    /// Bostaki isaret icin logoyu, ekranin olcegine gore tam piksel boyunda hazirla (bulanik olmasin).
    pub(super) fn logo_bitmap(&mut self, rt: &ID2D1DCRenderTarget) -> Option<ID2D1Bitmap> {
        let (g, y) = ((MASKOT_BOY.0 * self.olcek).round().max(8.0) as u32, (MASKOT_BOY.1 * self.olcek).round().max(6.0) as u32);
        let n = g;
        if let Some((eski, bmp)) = &self.logo {
            if *eski == n {
                return Some(bmp.clone());
            }
        }
        let bgra = logo_piksel(g, y)?;
        let ozellik = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0 * self.olcek,
            dpiY: 96.0 * self.olcek,
        };
        let bmp = unsafe { rt.CreateBitmap(D2D_SIZE_U { width: g, height: y }, Some(bgra.as_ptr() as *const _), g * 4, &ozellik).ok()? };
        self.logo = Some((n, bmp.clone()));
        Some(bmp)
    }

    /// Kapagi yuvarlak koseli olarak ciz.
    pub(super) unsafe fn kapak_ciz(&mut self, rt: &ID2D1DCRenderTarget, r: D2D_RECT_F, yaricap: f32, a: f32) -> bool {
        let Some(bmp) = self.kapak_bitmap(rt) else { return false };
        unsafe {
            if self.kapak_firca.is_none() {
                self.kapak_firca = rt.CreateBitmapBrush(&bmp, None, None).ok();
            }
            let Some(fb) = self.kapak_firca.clone() else { return false };
            let o = (r.right - r.left) / KAPAK_BOY as f32;
            fb.SetTransform(&Matrix3x2 { m11: o, m12: 0.0, m21: 0.0, m22: o, m31: r.left, m32: r.top });
            fb.SetOpacity(a);
            rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r, radiusX: yaricap, radiusY: yaricap }, &fb);
        }
        true
    }

    pub(super) unsafe fn icerik(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush) {
        let (w, h) = self.boy;
        if w < 1.0 || h < 1.0 {
            return;
        }
        let x0 = (PEN_G - w) / 2.0;
        let isik = self.ayar_kopya.as_ref().map(|a| self.isiklar(a)).unwrap_or((false, false));
        let mik = self.ayar_kopya.as_ref().is_some_and(|ay| self.mik_konusuyor(ay));
        let kisa_mod = matches!(self.gorunum, Gorunum::Bos | Gorunum::MuzikKisa | Gorunum::SureKisa | Gorunum::Isik);
        let kam_ek = if kisa_mod { isik_ek(isik) } else { 0.0 };
        let ek = kam_ek + if kisa_mod && mik { 16.0 } else { 0.0 };
        if self.gorunum == Gorunum::Huzme && h < 16.0 {
            // ince isik huzmesi: ortasi parlak, iki ucu sonuk; muzik calarken ritimle dalgalanir
            let caliyor = self.sarki.as_ref().is_some_and(|s| s.caliyor);
            let c = if caliyor { self.vurgu() } else { 0x818cf8 };
            let bant = if caliyor { *battery::kilit(&crate::visualizer::CUBUKLAR) } else { [0.0; crate::visualizer::BANT] };
            let n = crate::visualizer::BANT;
            // genel ses seviyesi (bas agirlikli): parilti bununla nefes alir
            let seviye = (bant[0] * 0.5 + bant[1.min(n - 1)] * 0.3 + bant[2.min(n - 1)] * 0.2).clamp(0.0, 1.0);
            unsafe {
                // dalga: ortadan iki yana bantlar (bas ortada), her sutun ustten asagi sarkan kisa bir isik
                let adim = 3.0;
                let sayi = (w / adim) as usize;
                let x0 = (PEN_G - sayi as f32 * adim) / 2.0;
                let orta = (sayi as f32 - 1.0) / 2.0;
                for i in 0..sayi {
                    let t = ((i as f32 - orta).abs() / (orta + 0.5)).min(0.999);
                    let k = t * (n - 1) as f32;
                    let (k0, kesir) = (k.floor() as usize, k.fract());
                    let v = bant[k0] * (1.0 - kesir) + bant[(k0 + 1).min(n - 1)] * kesir;
                    let zarf = 1.0 - t * t;
                    let yuk = 1.5 + v * 7.0 * zarf;
                    let al = zarf * (0.5 + 0.5 * v);
                    f.SetColor(&renk(c, al));
                    rt.FillRoundedRectangle(
                        &D2D1_ROUNDED_RECT { rect: dikdortgen(x0 + i as f32 * adim, -2.0, 2.0, yuk + 2.0), radiusX: 1.0, radiusY: 1.0 },
                        f,
                    );
                }
                let guc = 0.6 + seviye * 0.8;
                for (i, (kal, al)) in [(6.0f32 + seviye * 4.0, 0.10f32 * guc), (4.0, 0.18 * guc), (2.5, 0.35 * guc), (1.5, 0.9)].iter().enumerate() {
                    let gg = w * (1.0 - i as f32 * 0.08);
                    let gx = (PEN_G - gg) / 2.0;
                    let rr = dikdortgen(gx, 0.0, gg, *kal);
                    self.gecis_op(rt, rr, kal / 2.0, Vector2 { x: gx, y: 0.0 }, Vector2 { x: gx + gg, y: 0.0 },
                        &[(0.0, renk(c, 0.0)), (0.5, renk(c, 1.0)), (1.0, renk(c, 0.0))], *al);
                }
                if isik_ek(isik) > 0.0 {
                    self.isik_noktalari(rt, f, x0 + w - isik_ek(isik), h / 2.0, isik, 1.0);
                }
                if mik {
                    let p = Vector2 { x: x0 + w - isik_ek(isik) - 10.0, y: h / 2.0 };
                    f.SetColor(&renk(ZEMIN, 0.55));
                    rt.FillEllipse(&D2D1_ELLIPSE { point: p, radiusX: 4.5, radiusY: 4.5 }, f);
                    f.SetColor(&renk(0xff9500, 1.0));
                    rt.FillEllipse(&D2D1_ELLIPSE { point: p, radiusX: 3.5, radiusY: 3.5 }, f);
                }
            }
            return;
        }
        unsafe {
            // Bosta: fare kolay bulsun diye neredeyse gorunmez, ama tiklanabilir genis bir alan
            if self.gorunum == Gorunum::Bos {
                f.SetColor(&renk(0, 1.0 / 255.0));
                rt.FillRectangle(&dikdortgen((PEN_G - 220.0) / 2.0, 0.0, 220.0, 16.0), f);
            }
            // Serit: ust kenari ekranin disina tasan yuvarlak dikdortgen (centik gibi)
            let r = if h > 60.0 { 26.0 } else { (h / 2.0).min(22.0) };
            let bos_mu = self.gorunum == Gorunum::Bos && h < 10.0;
            // Bostaki ince cizgi koyu ve acik ekranda da secilsin diye gri; diger hallerde siyah
            f.SetColor(&if bos_mu { renk(CIZGI, 0.9) } else { renk(self.gorunus.zemin_renk, 0.96) });
            let serit = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F { left: x0, top: -r - 2.0, right: x0 + w, bottom: h },
                radiusX: r,
                radiusY: r,
            };
            if self.gorunum == Gorunum::Bos && !bos_mu {
                // bostaki serit logonun renginde (mor -> mavi)
                let c = |x: u32| renk(x, 1.0);
                self.gecis(rt, serit.rect, r, Vector2 { x: x0, y: 0.0 }, Vector2 { x: x0 + w, y: h },
                    &[(0.0, c(0xc084fc)), (0.5, c(0x818cf8)), (1.0, c(0x38bdf8))]);
            } else {
                rt.FillRoundedRectangle(&serit, f);
            }
            if !bos_mu {
                // cam derinligi: acikken veya muzik calarken ustte hafif vurgu parlakligi
                let parlak = self.gorunum == Gorunum::Acik || self.sarki.as_ref().is_some_and(|s| s.caliyor);
                if parlak && self.gorunum != Gorunum::Bos {
                    let va = if self.tema_acik { 0.08 } else { 0.14 };
                    self.gecis_op(
                        rt,
                        serit.rect,
                        r,
                        Vector2 { x: x0, y: 0.0 },
                        Vector2 { x: x0, y: h.min(110.0) },
                        &[(0.0, renk(self.vurgu(), 1.0)), (1.0, renk(self.vurgu(), 0.0))],
                        va,
                    );
                }
                // koyu ve acik ekranda da seridin siniri cam gibi belli olsun
                f.SetColor(&renk(BEYAZ, if self.tema_acik { 0.45 } else { 0.14 }));
                rt.DrawRoundedRectangle(&serit, f, 1.0, None::<&ID2D1StrokeStyle>);
            }

            // Icerik yalnizca boyut hedefe yakinsa, yaklastikca belirginlesir
            // Asagi uzarken boy farki sayilmaz: icerik ada uzadikca yukaridan asagi acilir (kesitle kirpilir)
            let fark = (w - self.hedef.0).abs() + if h < self.hedef.1 { 0.0 } else { (h - self.hedef.1).abs() };
            let a = (1.0 - fark / 30.0).clamp(0.0, 1.0);
            if a <= 0.01 {
                return;
            }
            let kesit = D2D_RECT_F { left: x0, top: 0.0, right: x0 + w, bottom: h };
            rt.PushAxisAlignedClip(&kesit, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            match self.gorunum {
                Gorunum::MuzikKisa => {
                    if let Some(s) = self.sarki.clone() {
                        if !self.kapak_ciz(rt, dikdortgen(x0 + 10.0, 4.0, 20.0, 20.0), 5.0, a) {
                            self.simge(rt, f, S_MUZIK, &self.b.dugme, dikdortgen(x0 + 10.0, 0.0, 22.0, h), self.vurgu(), a);
                        }
                        self.kayan_yazi(rt, f, &s.baslik, &self.b.kucuk, dikdortgen(x0 + 38.0, 0.0, w - 92.0 - ek, h), BEYAZ, a);
                        self.dalga_ciz(rt, f, x0 + w - 46.0 - ek, h / 2.0, 32.0, 16.0, 6, false, a);
                    }
                }
                Gorunum::Bos => {
                    // Nimbo maskotu (hale + gulen bulut), logonun renginde seridin ortasinda
                    let m = x0 + (w - ek) / 2.0;
                    if let Some(bmp) = self.logo_bitmap(rt) {
                        // resim ekran pikseline birebir otursun: yarim piksel kayma bulaniklastirir
                        let o = self.olcek;
                        let sz = bmp.GetPixelSize();
                        let (pg, py) = (sz.width as f32, sz.height as f32);
                        let px = ((m * o) - pg / 2.0).round();
                        let pyy = ((h * o - py) / 2.0).round();
                        rt.DrawBitmap(&bmp, Some(&dikdortgen(px / o, pyy / o, pg / o, py / o)), a, windows::Win32::Graphics::Direct2D::D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None);
                    }
                }
                Gorunum::SureKisa => {
                    let s = if self.zaman.calisiyor() { S_KRONO } else { S_SAAT };
                    let c = if self.zaman.calisiyor() { self.vurgu() } else { BEYAZ };
                    self.simge(rt, f, s, &self.b.dugme, dikdortgen(x0 + 12.0, 0.0, 22.0, h), c, a);
                    let yazi = self.sure_yazisi();
                    self.yazi(rt, f, &yazi, &self.b.baslik, dikdortgen(x0 + 40.0, 0.0, w - 52.0 - ek, h), BEYAZ, a);
                }
                Gorunum::SesKisa => {
                    let (s, m) = (self.ses_durum.seviye, self.ses_durum.sessiz);
                    let c = if m { KIRMIZI } else { BEYAZ };
                    self.simge(rt, f, if m { S_SESSIZ } else { S_SES }, &self.b.dugme, dikdortgen(x0 + 10.0, 0.0, 24.0, h), c, a);
                    self.cubuk(rt, f, x0 + 40.0, h / 2.0 - 2.0, w - 92.0, 4.0, s, if m { IKINCIL } else { BEYAZ }, a);
                    let t = if m { "—".to_string() } else { format!("{}", (s * 100.0).round() as u32) };
                    self.yazi(rt, f, &t, &self.b.sag, dikdortgen(x0 + w - 48.0, 0.0, 36.0, h), c, a);
                }
                Gorunum::Kilit => {
                    let (caps, acik) = self.kilit;
                    self.simge(rt, f, if caps { '\u{E8D2}' } else { '\u{E75F}' }, &self.b.dugme, dikdortgen(x0 + 10.0, 0.0, 24.0, h), BEYAZ, a);
                    self.yazi(rt, f, if caps { "Caps Lock" } else { "Num Lock" }, &self.b.orta, dikdortgen(x0 + 40.0, 0.0, w - 110.0, h), BEYAZ, a);
                    let hr = dikdortgen(x0 + w - 66.0, h / 2.0 - 10.0, 54.0, 20.0);
                    self.kutu(rt, f, hr, 10.0, if acik { self.vurgu() } else { BEYAZ }, if acik { 0.2 } else { 0.08 } * a);
                    let t = if acik { crate::i18n::m("AÇIK") } else { crate::i18n::m("KAPALI") };
                    self.yazi(rt, f, t, &self.b.minik_merkez, hr, if acik { self.vurgu() } else { IKINCIL }, a);
                }
                Gorunum::Bildirim => {
                    if let Some(b) = self.bildirimler.front() {
                        self.simge(rt, f, b.simge, &self.b.simge, dikdortgen(x0 + 12.0, 0.0, 26.0, h), b.renk, a);
                        let ek_g = self.olc(&b.ek, &self.b.kucuk).min(w * 0.45);
                        self.yazi(rt, f, &b.metin, &self.b.baslik, dikdortgen(x0 + 44.0, 0.0, w - 64.0 - ek_g, h), BEYAZ, a);
                        self.yazi(rt, f, &b.ek, &self.b.kucuk, dikdortgen(x0 + w - 16.0 - ek_g, 0.0, ek_g, h), IKINCIL, a);
                    }
                }
                Gorunum::Cip => {
                    if let Some(cip) = &self.cip {
                        let duzen_ek = if cip.duzenlenebilir { 64.0 } else { 0.0 };
                        let br = dikdortgen(x0 + 6.0, 4.0, w - 12.0 - duzen_ek, h - 8.0);
                        let ust = self.ustunde(&br);
                        if ust {
                            self.kutu(rt, f, br, 8.0, BEYAZ, 0.10 * a);
                        }
                        self.simge(rt, f, S_DOSYA, &self.b.dugme, dikdortgen(x0 + 10.0, 0.0, 22.0, h), self.vurgu(), a);
                        self.yazi(rt, f, &cip.ad, &self.b.kucuk, dikdortgen(x0 + 36.0, 0.0, w - 104.0 - duzen_ek, h), BEYAZ, a);
                        self.yazi(rt, f, crate::i18n::m("Sürükle"), &self.b.sag, dikdortgen(x0 + w - 66.0 - duzen_ek, 0.0, 54.0, h), IKINCIL, a);
                        self.bolgeler.push((br, Eylem::CipSurukle));
                        if cip.duzenlenebilir {
                            let dr = dikdortgen(x0 + w - 66.0, 4.0, 58.0, h - 8.0);
                            let d_ust = self.ustunde(&dr);
                            self.kutu(rt, f, dr, 7.0, self.vurgu(), if d_ust { 0.34 } else { 0.22 } * a);
                            self.yazi(rt, f, crate::i18n::m("Düzenle"), &self.b.minik_merkez, dr, BEYAZ, a);
                            self.bolgeler.push((dr, Eylem::CipDuzenle));
                        }
                    }
                }
                Gorunum::Acik => self.acik_ciz(rt, f, x0, w, h, a),
                _ => {}
            }
            if kam_ek > 0.0 {
                self.isik_noktalari(rt, f, x0 + w - kam_ek, h / 2.0, isik, a);
            }
            if mik {
                // mikrofon: sag tarafta canli turuncu nokta (kamera yesilinden net ayrilsin diye)
                // acik halde sag ustteki dugmelerin (igne, disli) ustune binmesin: en ust kosede kucuk durur
                let p = if h < 40.0 { Vector2 { x: x0 + w - kam_ek - 13.0, y: h / 2.0 } } else { Vector2 { x: x0 + w - 8.0, y: 6.0 } };
                let hale = 0.20 + 0.14 * (self.kayan_bas.elapsed().as_secs_f32() * std::f32::consts::PI).sin().abs();
                f.SetColor(&renk(0xff9500, hale * a));
                rt.FillEllipse(&D2D1_ELLIPSE { point: p, radiusX: 6.4, radiusY: 6.4 }, f);
                f.SetColor(&renk(ZEMIN, 0.55 * a));
                rt.FillEllipse(&D2D1_ELLIPSE { point: p, radiusX: 5.2, radiusY: 5.2 }, f);
                f.SetColor(&renk(0xff9500, a));
                rt.FillEllipse(&D2D1_ELLIPSE { point: p, radiusX: 4.0, radiusY: 4.0 }, f);
            }
            rt.PopAxisAlignedClip();
            if self.cark.acik {
                self.cark_ciz(rt, f, 1.0);
            }
        }
    }

    pub(super) unsafe fn acik_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, x0: f32, w: f32, h: f32, a: f32) {
        unsafe {
            // --- ust cubuk: sekmeler, saat, sag bilgi ---
            let n = self.gorunen_sekmeler.len() as f32;
            let sg = if n >= 10.0 { 29.0 } else { 32.0 };
            let cubuk = dikdortgen(x0 + 14.0, 9.0, n * (sg + 2.0) + 4.0, 30.0);
            self.kutu(rt, f, cubuk, 9.0, BEYAZ, 0.06 * a);
            for (i, s) in self.gorunen_sekmeler.clone().into_iter().enumerate() {
                let r = dikdortgen(x0 + 16.0 + i as f32 * (sg + 2.0), 11.0, sg, 26.0);
                let secili = s == self.sekme;
                if secili {
                    self.kutu(rt, f, r, 7.0, BEYAZ, 0.15 * a);
                }
                self.simge(rt, f, s.simge(), &self.b.simge, r, if secili { BEYAZ } else { IKINCIL }, a);
                self.sekme_kutulari.push((r, s));
                self.ipucu_ekle(r, s.ad_anahtar());
            }
            let z = clock::simdi();
            // sekmeler cogalinca saat saga kayar
            let saat_x = (x0 + w / 2.0).max(cubuk.right + 36.0);
            let sekme_ayarli = !self.sekme_secenekleri().is_empty();
            let ses_goster = self.ses_goster_bitis.is_some_and(|b| b > Instant::now());
            // saat yazisinin sag ucu (guncelleme hapi ona binmesin)
            let mut saat_sag = cubuk.right;
            if ses_goster {
                // ses degisince saatin yerinde ses gostergesi cikar (ust uste binmesin)
                let (s, m) = (self.ses_durum.seviye, self.ses_durum.sessiz);
                // sagdaki dugmelere (sekme ayari, igne, disli) ve soldaki sekmelere carpmasin: gerekirse sola kayar, cubuk kisalir
                let sag_sinir = x0 + w - if sekme_ayarli { 118.0 } else { 82.0 } - 10.0;
                let sx = (saat_x - 26.0).min(sag_sinir - 158.0).max(cubuk.right + 10.0);
                let bw = (sag_sinir - sx - 78.0).clamp(24.0, 80.0);
                self.simge(rt, f, if m { S_SESSIZ } else { S_SES }, &self.b.dugme, dikdortgen(sx, 9.0, 24.0, 30.0), BEYAZ, a);
                self.cubuk(rt, f, sx + 32.0, 22.0, bw, 4.0, s, BEYAZ, a);
                self.yazi(rt, f, &crate::i18n::yuzde((s * 100.0).round()), &self.b.sag, dikdortgen(sx + 36.0 + bw, 9.0, 40.0, 30.0), BEYAZ, a);
            } else if self.ayar_acik {
                // disli sayfasi: saatin yerinde gorunum / genel secimi
                // sagdaki dugmelere carpmasin: gerekirse sola kayar
                let sag_sinir = x0 + w - if sekme_ayarli { 118.0 } else { 82.0 } - 10.0;
                // yer azsa dugmeler daralir; sagdaki dugmelere asla binmez
                let bg = ((sag_sinir - cubuk.right - 10.0 - 4.0) / 2.0).clamp(44.0, 82.0);
                let gx = (saat_x - 36.0).min(sag_sinir - 2.0 * bg - 4.0).max(cubuk.right + 10.0);
                for (i, (ad, genel)) in [(crate::i18n::m("Genel"), true), (crate::i18n::m("Görünüm"), false)].into_iter().enumerate() {
                    let r = dikdortgen(gx + i as f32 * (bg + 4.0), 12.0, bg, 24.0);
                    let secili = self.genel_sayfa == genel;
                    let ust = self.ustunde(&r);
                    self.kutu(rt, f, r, 8.0, BEYAZ, if secili { 0.16 } else if ust { 0.09 } else { 0.04 } * a);
                    self.yazi(rt, f, ad, &self.b.merkez, r, if secili { BEYAZ } else { IKINCIL }, a);
                    self.bolgeler.push((r, Eylem::GenelSayfa(genel)));
                    self.ipucu_ekle(r, if genel { "Genel ayarlar, sürüm ve güncellemeler" } else { "Renkler, saydamlık ve ada boyutu" });
                }
            } else {
                // Sag ust cift-alanli bilgi cipi: 03:42 (Saat) · 18° (Hava)
                let saat = clock::saat_yazi(&z, self.ayar_kopya.as_ref().is_some_and(|x| x.saat_12), false);
                let fahr = self.ayar_kopya.as_ref().is_some_and(|x| x.hava_f);
                let derece = self
                    .hava
                    .as_ref()
                    .map(|hv| {
                        let d = if fahr { hv.sicaklik * 1.8 + 32.0 } else { hv.sicaklik };
                        format!("{}°", d.round() as i32)
                    })
                    .unwrap_or_else(|| "--°".to_string());
                let sag_sinir = x0 + w - if sekme_ayarli { 118.0 } else { 82.0 } - 10.0;
                let sg_saat = self.olc(&saat, &self.b.merkez_kalin).max(36.0) + 12.0;
                let sg_hava = self.olc(&derece, &self.b.merkez_kalin).max(28.0) + 12.0;
                let toplam = sg_saat + sg_hava + 8.0;
                let cx_cip = (sag_sinir - toplam).max(cubuk.right + 8.0);
                let cip_r = dikdortgen(cx_cip, 12.0, toplam, 24.0);
                self.kutu(rt, f, cip_r, 8.0, BEYAZ, 0.06 * a);
                let r_saat = dikdortgen(cx_cip, 12.0, sg_saat, 24.0);
                let r_hava = dikdortgen(cx_cip + sg_saat + 8.0, 12.0, sg_hava, 24.0);
                if self.sekme == Sekme::Saat || self.ustunde(&r_saat) {
                    self.kutu(rt, f, r_saat, 7.0, BEYAZ, if self.sekme == Sekme::Saat { 0.16 } else { 0.09 } * a);
                }
                if self.sekme == Sekme::Hava || self.ustunde(&r_hava) {
                    self.kutu(rt, f, r_hava, 7.0, BEYAZ, if self.sekme == Sekme::Hava { 0.16 } else { 0.09 } * a);
                }
                self.yazi(rt, f, &saat, &self.b.merkez_kalin, r_saat, if self.sekme == Sekme::Saat { self.vurgu() } else { BEYAZ }, a);
                self.yazi(rt, f, "·", &self.b.merkez, dikdortgen(cx_cip + sg_saat, 12.0, 8.0, 24.0), IKINCIL, a);
                self.yazi(rt, f, &derece, &self.b.merkez_kalin, r_hava, if self.sekme == Sekme::Hava { self.vurgu() } else { BEYAZ }, a);
                self.sekme_kutulari.push((r_saat, Sekme::Saat));
                self.sekme_kutulari.push((r_hava, Sekme::Hava));
                self.ipucu_ekle(r_saat, "Saat ve zamanlayıcı");
                self.ipucu_ekle(r_hava, "Hava durumu");
                saat_sag = cip_r.right;
            }
            // sag ust: acik kalsin igne ve gorunus ayarlari
            let ir = dikdortgen(x0 + w - 82.0, 10.0, 30.0, 28.0);
            let dr = dikdortgen(x0 + w - 46.0, 10.0, 30.0, 28.0);
            // sekmenin kendi ayarlari (sadece ayari olan sekmelerde)
            let sr = dikdortgen(x0 + w - 118.0, 10.0, 30.0, 28.0);
            let mut dugmeler = vec![
                (ir, S_IGNE, self.gorunus.acik_kalsin, Eylem::AcikKalsin),
                (dr, S_DISLI, self.ayar_acik, Eylem::AyarAc),
            ];
            if sekme_ayarli {
                dugmeler.insert(0, (sr, '\u{E9E9}', self.sekme_ayar, Eylem::SekmeAyar));
            }
            for (r, s, acik, e) in dugmeler {
                let ust = self.ustunde(&r);
                if acik || ust {
                    self.kutu(rt, f, r, 7.0, BEYAZ, if acik { 0.15 } else { 0.08 } * a);
                }
                let c = if acik && e == Eylem::AcikKalsin { self.vurgu() } else if acik || ust { BEYAZ } else { IKINCIL };
                self.simge(rt, f, s, &self.b.simge, r, c, a);
                self.bolgeler.push((r, e.clone()));
                let ipucu = match e {
                    Eylem::SekmeAyar => Some(match self.sekme {
                        Sekme::Muzik => "Müzik ayarları",
                        Sekme::Ses => "Ses ayarları",
                        Sekme::Pil => "Pil ayarları",
                        Sekme::Pano => "Pano ayarları",
                        Sekme::Saat => "Saat ayarları",
                        Sekme::Hava => "Hava ayarları",
                        Sekme::Sistem => "Sistem ayarları",
                        Sekme::Hizli => "Hızlı çark ayarları",
                        _ => "Bu sekmenin ayarları",
                    }),
                    Eylem::AcikKalsin => Some("Adayı açık tut (sabitle)"),
                    Eylem::AyarAc => Some("Ayarlar ve görünüm"),
                    _ => None,
                };
                if let Some(k) = ipucu {
                    self.ipucu_ekle(r, k);
                }
            }
            // yeni surum varsa: guncelle dugmesi
            // ayar sayfasi aciksa hap saatin/ayar dugmelerinin ustune binmesin: guncelleme orada, Genel sayfasinda
            // ses gostergesi saatin yerindeyken de cizilmez (1,5 sn sonra geri gelir)
            let hap = if self.ayar_acik || ses_goster { None } else { crate::battery::kilit(&crate::updater::YENI).clone() };
            if let Some(v) = hap {
                let durum = crate::updater::DURUM.load(std::sync::atomic::Ordering::Relaxed);
                let metin = match durum {
                    1 => crate::i18n::m("İndiriliyor…").to_string(),
                    2 => crate::i18n::m("Güncellenemedi, tekrar dene").to_string(),
                    3 => crate::i18n::m("Yeniden başlıyor…").to_string(),
                    _ => crate::i18n::f("Güncelle · {v}", &[("v", &v)]),
                };
                let sagk = if sekme_ayarli { 118.0 } else { 82.0 };
                let sag = x0 + w - sagk - 10.0;
                // hap saat ile sagdaki dugmeler arasindaki boslugu asmaz; sigmazsa kisa yazi (surum / isaret)
                let bosluk = sag - saat_sag.max(cubuk.right) - 10.0;
                let mut metin = metin;
                let mut gw = (self.olc(&metin, &self.b.kucuk) + 24.0).clamp(90.0, 220.0);
                if gw > bosluk {
                    metin = match durum {
                        2 => "!".to_string(),
                        0 => format!("↑ {v}"),
                        _ => "…".to_string(),
                    };
                    gw = (self.olc(&metin, &self.b.kucuk) + 18.0).max(28.0);
                }
                if gw <= bosluk {
                    let r = dikdortgen(sag - gw, 11.0, gw, 26.0);
                    let ust = self.ustunde(&r) && durum != 1;
                    self.kutu(rt, f, r, 9.0, if durum == 2 { KIRMIZI } else { self.vurgu() }, if ust { 0.42 } else { 0.28 } * a);
                    self.yazi(rt, f, &metin, &self.b.kucuk, r, BEYAZ, a);
                    if durum != 1 && durum != 3 {
                        self.bolgeler.push((r, Eylem::Guncelle));
                    }
                }
            }
            // --- icerik ---
            let cx = x0 + 18.0;
            let cg = w - 36.0;
            let y0 = 48.0;
            let alt = h - 10.0;
            if self.ayar_acik {
                if self.genel_sayfa {
                    self.genel_ciz(rt, f, cx, cg, y0, a);
                } else {
                    self.ayar_ciz(rt, f, cx, cg, y0, a);
                }
            } else if self.sekme_ayar && sekme_ayarli {
                self.sekme_ayar_ciz(rt, f, cx, cg, y0, a);
            } else {
                let (mut eski_t, mut donusum_var, mut sa) = (Matrix3x2::default(), false, a);
                if let Some((t0, yon)) = self.sekme_gecis {
                    let p = (t0.elapsed().as_secs_f32() / 0.14).min(1.0);
                    let ease = 1.0 - (1.0 - p).powi(3);
                    let dx = (1.0 - ease) * 10.0 * yon as f32;
                    sa = a * (0.45 + 0.55 * ease);
                    rt.GetTransform(&mut eski_t);
                    let mut m = eski_t;
                    m.m31 += dx;
                    rt.SetTransform(&m);
                    donusum_var = true;
                }
                match self.sekme {
                    Sekme::Muzik => self.muzik_ciz(rt, f, cx, cg, y0, alt, sa),
                    Sekme::Ses => self.ses_ciz(rt, f, cx, cg, y0, sa),
                    Sekme::Pil => self.pil_ciz(rt, f, cx, cg, y0, sa),
                    Sekme::Pano => self.pano_ciz(rt, f, cx, cg, y0, alt, sa),
                    Sekme::Notlar => self.notlar_ciz(rt, f, cx, cg, y0, sa),
                    Sekme::Saat => self.saat_ciz(rt, f, cx, cg, y0, alt, sa),
                    Sekme::Hava => self.hava_ciz(rt, f, cx, cg, y0, alt, sa),
                    Sekme::Sistem => self.sistem_ciz(rt, f, cx, cg, y0, alt, sa),
                    Sekme::Parlaklik => self.parlaklik_ciz(rt, f, cx, cg, y0, sa),
                    Sekme::Hizli => self.hizli_ciz(rt, f, cx, cg, y0, alt, sa),
                }
                if donusum_var {
                    rt.SetTransform(&eski_t);
                }
            }
            self.ipucu_ciz(rt, f, x0, w, h, a);
        }
    }

    unsafe fn ipucu_ciz(&self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, x0: f32, w: f32, h: f32, a: f32) {
        if !self.ipucu_acik {
            return;
        }
        let Some((anahtar, hedef)) = self.ipucu_hedef else { return };
        let metin = crate::i18n::m(anahtar);
        let tek_w = self.olc(metin, &self.b.minik) + 18.0;
        let sar = tek_w > w - 20.0;
        let tw = tek_w.clamp(48.0, w - 20.0);
        let th = if sar { 38.0 } else { 24.0 };
        let tx = ((hedef.left + hedef.right - tw) / 2.0).clamp(x0 + 10.0, x0 + w - tw - 10.0);
        let mut ty = hedef.bottom + 6.0;
        if ty + th > h - 6.0 {
            ty = (hedef.top - th - 6.0).max(6.0);
        }
        let tr = dikdortgen(tx, ty, tw, th);
        let (arka, kenar, arka_a) = if self.tema_acik { (0xffffff, 0x1c1c20, 0.98) } else { (0x1b1b20, BEYAZ, 0.96) };
        let bicim = if sar { &self.b.minik_sar } else { &self.b.minik_merkez };
        unsafe {
            self.kutu(rt, f, tr, 7.0, arka, arka_a * a);
            f.SetColor(&renk(kenar, 0.22 * a));
            rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: tr, radiusX: 7.0, radiusY: 7.0 }, f, 1.0, None::<&ID2D1StrokeStyle>);
            self.yazi(rt, f, metin, bicim, tr, BEYAZ, a);
        }
    }

    pub(super) unsafe fn ortada_yazi(&self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, s: char, metin: &str, cx: f32, cg: f32, y0: f32, a: f32) {
        unsafe {
            self.simge(rt, f, s, &self.b.simge_buyuk, dikdortgen(cx, y0 + 30.0, cg, 40.0), IKINCIL, a);
            self.yazi(rt, f, metin, &self.b.merkez, dikdortgen(cx, y0 + 76.0, cg, 24.0), IKINCIL, a);
        }
    }
}

/// Exe'ye gomulu maskotu (icons/nimbo-mascot.png) g x y boyuna yuksek kaliteyle kucultur.
pub(super) fn logo_piksel(g: u32, y: u32) -> Option<Vec<u8>> {
    use windows::Win32::Graphics::Imaging::*;
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx};
    static PNG: &[u8] = include_bytes!("../../icons/nimbo-mascot.png");
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let akis = windows::Win32::UI::Shell::SHCreateMemStream(Some(PNG))?;
        let coz = wic.CreateDecoderFromStream(&akis, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?;
        let kare = coz.GetFrame(0).ok()?;
        let olcek = wic.CreateBitmapScaler().ok()?;
        olcek.Initialize(&kare, g, y, WICBitmapInterpolationModeFant).ok()?;
        let cevir = wic.CreateFormatConverter().ok()?;
        cevir.Initialize(&olcek, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).ok()?;
        let mut bgra = vec![0u8; (g * y * 4) as usize];
        cevir.CopyPixels(std::ptr::null(), g * 4, &mut bgra).ok()?;
        Some(bgra)
    }
}

/// Acik temada durum ve vurgu renklerini yeterli kontrast icin koyulastirir.
pub(super) fn acik_tema_renk(c: u32, acik: bool) -> u32 {
    if !acik {
        return c;
    }
    match c {
        YESIL => 0x0e7a56,
        SARI => 0x9a5c00,
        KIRMIZI => 0xc62828,
        MAVI => 0x1558b0,
        TEMA => 0x4b4fb8,
        _ => c,
    }
}

/// Kucuk dugmelerin tiklama alanini merkezini bozmadan en az `min x min` dp yapar.
pub(super) fn en_az_hedef(r: D2D_RECT_F, min: f32) -> D2D_RECT_F {
    let gw = r.right - r.left;
    let gh = r.bottom - r.top;
    let dx = ((min - gw) / 2.0).max(0.0);
    let dy = ((min - gh) / 2.0).max(0.0);
    D2D_RECT_F {
        left: r.left - dx,
        top: r.top - dy,
        right: r.right + dx,
        bottom: r.bottom + dy,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acik_tema_renkleri_koyulasir() {
        assert_eq!(acik_tema_renk(YESIL, false), YESIL);
        assert_ne!(acik_tema_renk(YESIL, true), YESIL);
        assert_ne!(acik_tema_renk(SARI, true), SARI);
        assert_ne!(acik_tema_renk(KIRMIZI, true), KIRMIZI);
        assert_ne!(acik_tema_renk(MAVI, true), MAVI);
        assert_ne!(acik_tema_renk(TEMA, true), TEMA);
    }

    #[test]
    fn en_az_hedef_merkezi_korur() {
        let r = en_az_hedef(dikdortgen(92.0, 41.0, 16.0, 18.0), 24.0);
        assert_eq!((r.right - r.left, r.bottom - r.top), (24.0, 24.0));
        assert_eq!(((r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0), (100.0, 50.0));
        let buyuk = dikdortgen(10.0, 10.0, 30.0, 30.0);
        let sabit = en_az_hedef(buyuk, 24.0);
        assert_eq!((sabit.left, sabit.top, sabit.right, sabit.bottom), (10.0, 10.0, 40.0, 40.0));
    }
}
