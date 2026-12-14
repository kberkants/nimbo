//! 4 yonlu HUD hizli carki (3.3): sag-tik veya orta-tik basili tutup 24 px surukleyerek hizli eylem.

use super::*;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CarkYon {
    Yukari,
    Sag,
    Asagi,
    Sol,
}

impl CarkYon {
    pub fn indeks(self) -> usize {
        match self {
            CarkYon::Yukari => 0,
            CarkYon::Sag => 1,
            CarkYon::Asagi => 2,
            CarkYon::Sol => 3,
        }
    }
}

pub const EYLEMLER: &[(&str, char, &str)] = &[
    ("renk", '\u{EF3C}', "Renk"),
    ("ekran", '\u{E722}', "Ekran"),
    ("mik", S_MIK_KAPALI, "Mikrofon"),
    ("ses", S_SESSIZ, "Sessiz"),
    ("pano", S_PANO, "Pano"),
    ("notlar", S_NOT, "Notlar"),
    ("muzik", S_OYNAT, "Müzik"),
    ("dnd", S_AY, "Rahatsız"),
    ("kilit", '\u{E72E}', "Kilitle"),
];

pub fn eylem_bilgi(id: &str) -> (char, &'static str) {
    EYLEMLER.iter().find(|(k, _, _)| *k == id).map(|(_, s, a)| (*s, *a)).unwrap_or(('\u{E71D}', "Hızlı"))
}

pub fn sonraki_eylem(mevcut: &str) -> &'static str {
    let i = EYLEMLER.iter().position(|(k, _, _)| *k == mevcut).unwrap_or(0);
    EYLEMLER[(i + 1) % EYLEMLER.len()].0
}

/// 24 px olu bolge disindaki hareketi 4 ana yonden birine esler.
pub fn yon_sec(dx: f32, dy: f32) -> Option<CarkYon> {
    if dx * dx + dy * dy < 24.0 * 24.0 {
        return None;
    }
    if dx.abs() >= dy.abs() {
        if dx >= 0.0 { Some(CarkYon::Sag) } else { Some(CarkYon::Sol) }
    } else if dy >= 0.0 {
        Some(CarkYon::Asagi)
    } else {
        Some(CarkYon::Yukari)
    }
}

#[derive(Clone, Debug, Default)]
pub struct CarkDurum {
    pub acik: bool,
    pub merkez: (f32, f32),
    pub secili: Option<CarkYon>,
}

impl Ada {
    pub(super) unsafe fn cark_ciz(&self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, a: f32) {
        if !self.cark.acik {
            return;
        }
        let (mx, my) = self.cark.merkez;
        let eylemler = self
            .ayar_kopya
            .as_ref()
            .map(|ay| ay.cark_eylemler.clone())
            .unwrap_or_else(|| ["renk".into(), "ekran".into(), "mik".into(), "pano".into()]);
        unsafe {
            f.SetColor(&renk(ZEMIN, 0.88 * a));
            rt.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { x: mx, y: my }, radiusX: 68.0, radiusY: 68.0 }, f);
            f.SetColor(&renk(BEYAZ, 0.18 * a));
            rt.DrawEllipse(&D2D1_ELLIPSE { point: Vector2 { x: mx, y: my }, radiusX: 68.0, radiusY: 68.0 }, f, 1.2, None::<&ID2D1StrokeStyle>);

            let konumlar = [
                (CarkYon::Yukari, 0.0f32, -44.0f32, 0usize),
                (CarkYon::Sag, 44.0, 0.0, 1),
                (CarkYon::Asagi, 0.0, 44.0, 2),
                (CarkYon::Sol, -44.0, 0.0, 3),
            ];
            for (yon, ox, oy, idx) in konumlar {
                let (simge, ad) = eylem_bilgi(&eylemler[idx]);
                let sec = self.cark.secili == Some(yon);
                let px = mx + ox;
                let py = my + oy;
                if sec {
                    f.SetColor(&renk(self.vurgu(), 0.90 * a));
                    rt.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { x: px, y: py }, radiusX: 22.0, radiusY: 22.0 }, f);
                } else {
                    f.SetColor(&renk(BEYAZ, 0.08 * a));
                    rt.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { x: px, y: py }, radiusX: 20.0, radiusY: 20.0 }, f);
                }
                let sr = dikdortgen(px - 14.0, py - 16.0, 28.0, 20.0);
                self.simge(rt, f, simge, &self.b.dugme, sr, if sec { BEYAZ } else { IKINCIL }, a);
                self.yazi(rt, f, crate::i18n::m(ad), &self.b.minik_merkez, dikdortgen(px - 24.0, py + 4.0, 48.0, 14.0), if sec { BEYAZ } else { IKINCIL }, a);
            }
            f.SetColor(&renk(BEYAZ, 0.25 * a));
            rt.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { x: mx, y: my }, radiusX: 6.0, radiusY: 6.0 }, f);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cark_olu_bolge_ve_yonler() {
        assert_eq!(yon_sec(0.0, 0.0), None);
        assert_eq!(yon_sec(15.0, 15.0), None);
        assert_eq!(yon_sec(0.0, -30.0), Some(CarkYon::Yukari));
        assert_eq!(yon_sec(30.0, 5.0), Some(CarkYon::Sag));
        assert_eq!(yon_sec(-4.0, 30.0), Some(CarkYon::Asagi));
        assert_eq!(yon_sec(-30.0, -2.0), Some(CarkYon::Sol));
    }

    #[test]
    fn cark_eylem_dongusu() {
        assert_eq!(sonraki_eylem("renk"), "ekran");
        assert_eq!(sonraki_eylem("kilit"), "renk");
        assert_eq!(eylem_bilgi("ekran").1, "Ekran");
    }
}
