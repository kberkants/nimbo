//! Ada penceresi: secilen ekranin ust ortasinda duran, acilip kapanan serit.
//! Tek, sabit boyutlu katmanli pencere; Direct2D (yazilim modu) ile 32 bitlik bir resme cizilir ve
//! UpdateLayeredWindow ile ekrana verilir. Saydam pikseller tiklamayi alttaki pencereye gecirir.
//!
//! Acik halde ustte sekmeler vardir; farenin simgenin ustune gelmesi sekmeyi degistirir.

use crate::settings::{Ayarlar, gunluk};
use crate::weather::{self, Gok, Hava};
use crate::media::{self, KAPAK_BOY, Kapak, Komut, Sarki};
use crate::clipboard::{self, Pano};
use crate::shelf::{self, Raf};
use crate::battery::{self, Cihaz, Hal, Olay, OlayTur};
use crate::clock::{self, Kronometre, Zamanlayici};
use crate::audio::{self, Ses, SesDurum};
use crate::system::Sistem;
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, POINT, RECT, SIZE};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_GRADIENT_STOP, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_BITMAP_PROPERTIES, D2D1_DRAW_TEXT_OPTIONS_CLIP,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_FEATURE_LEVEL_DEFAULT, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1_RENDER_TARGET_USAGE_NONE, D2D1_ROUNDED_RECT,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1CreateFactory, D2D1_EXTEND_MODE_CLAMP, D2D1_GAMMA_2_2,
    D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, D2D1_ELLIPSE, ID2D1Bitmap, ID2D1DCRenderTarget, ID2D1Factory,
    ID2D1SolidColorBrush, ID2D1StrokeStyle, ID2D1BitmapBrush, ID2D1LinearGradientBrush,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
    DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_MEASURING_MODE_NATURAL,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_METRICS, DWRITE_TRIMMING,
    DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP, DWriteCreateFactory, IDWriteFactory,
    IDWriteTextFormat,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC,
    CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, EnumDisplayMonitors, GetMonitorInfoW, HBITMAP, HDC,
    HGDIOBJ, HMONITOR, MONITORINFO, MONITORINFOEXW, SelectObject,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    HWND_TOPMOST, KillTimer, MONITORINFOF_PRIMARY, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SetTimer, SetWindowPos, ShowWindow, ULW_ALPHA, UpdateLayeredWindow,
};
use windows::core::{BOOL, w};
use windows_numerics::{Matrix3x2, Vector2};

/// Pencerenin sabit boyutu (dp). Cizilen serit bunun icinde ortalanir.
pub const PEN_G: f32 = 640.0;
pub const PEN_Y: f32 = 280.0;
/// Acik halin boyutu
const ACIK_G: f32 = 600.0;
const ACIK_Y: f32 = 214.0;

pub const ZAMAN_ANIM: usize = 1;
pub const ZAMAN_KAPAT: usize = 2;
pub const ZAMAN_SANIYE: usize = 3;
pub const ZAMAN_CANLI: usize = 5;
pub const ZAMAN_OSD: usize = 6;

const BILDIRIM_SURE: Duration = Duration::from_secs(4);

// Renkler
const ZEMIN: u32 = 0x0d0d0f;
const YESIL: u32 = 0x2fd6a0;
/// Varsayilan sabit tema rengi (loş mavi-mor)
pub const TEMA: u32 = 0x8a8ff0;
const SARI: u32 = 0xf5b342;
const KIRMIZI: u32 = 0xff5a5a;
const MAVI: u32 = 0x5aa0ff;
const BEYAZ: u32 = 0xffffff;
const IKINCIL: u32 = 0x9a9aa0;
const CIZGI: u32 = 0x6e6e74;

// Segoe Fluent Icons
const S_KULAKLIK: char = '\u{E7F6}';
const S_FARE: char = '\u{E962}';
const S_KLAVYE: char = '\u{E765}';
const S_OYNAT: char = '\u{E768}';
const S_DURAKLAT: char = '\u{E769}';
const S_SONRAKI: char = '\u{E893}';
const S_ONCEKI: char = '\u{E892}';
const S_MUZIK: char = '\u{EC4F}';
const S_SIMSEK: char = '\u{E945}';
const S_PIL_DOLU: char = '\u{E83F}';
const S_PIL_BOS: char = '\u{E851}';
const S_AG: char = '\u{E839}';
const S_AG_YOK: char = '\u{F384}';
const S_SES: char = '\u{E767}';
const S_SESSIZ: char = '\u{E74F}';
const S_MIK: char = '\u{E720}';
const S_MIK_KAPALI: char = '\u{F781}';
const S_HOPARLOR: char = '\u{E7F5}';
const S_PANO: char = '\u{F0E3}';
const S_RAF: char = '\u{ED25}';
const S_DOSYA: char = '\u{E8A5}';
const S_SAAT: char = '\u{E823}';
const S_KRONO: char = '\u{E916}';
const S_BULUT: char = '\u{E753}';
const S_GUNES: char = '\u{E706}';
/// Parlaklik sekmesindeki mavi isik kaydiricisinin Eylem::Parlaklik indeksi
/// Mavi isik kaydiricilari: Eylem::Parlaklik(MAVI_IDX) = hepsi, MAVI_TABAN + k = k. ekran
const MAVI_IDX: usize = usize::MAX - 1;
const MAVI_TABAN: usize = usize::MAX / 2;
const S_AY: char = '\u{E708}';
const S_ISLEMCI: char = '\u{E950}';
const S_MONITOR: char = '\u{E7F4}';
const S_IGNE: char = '\u{E718}';
const S_COP: char = '\u{E74D}';
const S_SIFIRLA: char = '\u{E72C}';
const S_KONUM: char = '\u{E707}';
const S_DISLI: char = '\u{E713}';

/// Gorunus ayarlarinda secilebilen renkler
pub const ZEMIN_RENKLERI: [u32; 6] = [0x0d0d0f, 0x1c1c20, 0x101828, 0x1a1030, 0x0e1a16, 0x2a1414];
pub const YAZI_RENKLERI: [u32; 6] = [0xffffff, 0xf3ead8, 0xcfe3ff, 0xc9f5e3, 0xffe08a, 0xffd0e6];
pub const VURGU_RENKLERI: [u32; 5] = [TEMA, 0x5aa0ff, 0xb48cff, 0xff9f43, 0xff6b9d];

/// Adanin kendi icinden degistirilen gorunus ayarlari
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gorunus {
    pub zemin_renk: u32,
    pub zemin_saydam: u8,
    pub yazi_renk: u32,
    pub yazi_saydam: u8,
    /// None: kapaktan al
    pub vurgu: Option<u32>,
    pub acik_kalsin: bool,
}

pub fn cihaz_simgesi(tur: &str) -> char {
    match tur {
        "headset" => S_KULAKLIK,
        "mouse" => S_FARE,
        "keyboard" => S_KLAVYE,
        "gamepad" => '\u{E7FC}',
        "laptop" => '\u{E7F8}',
        _ => S_PIL_DOLU,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sekme {
    Muzik,
    Ses,
    Pil,
    Pano,
    Raf,
    Saat,
    Hava,
    Sistem,
    Parlaklik,
}

impl Sekme {
    pub const HEPSI: [Sekme; 9] =
        [Sekme::Muzik, Sekme::Ses, Sekme::Parlaklik, Sekme::Pil, Sekme::Pano, Sekme::Raf, Sekme::Saat, Sekme::Hava, Sekme::Sistem];
    pub fn kimlik(self) -> &'static str {
        match self {
            Sekme::Muzik => "muzik",
            Sekme::Ses => "ses",
            Sekme::Pil => "pil",
            Sekme::Pano => "pano",
            Sekme::Raf => "raf",
            Sekme::Saat => "saat",
            Sekme::Hava => "hava",
            Sekme::Sistem => "sistem",
            Sekme::Parlaklik => "parlaklik",
        }
    }
    pub fn ad(self) -> &'static str {
        crate::i18n::m(match self {
            Sekme::Muzik => "Müzik",
            Sekme::Ses => "Ses",
            Sekme::Pil => "Piller",
            Sekme::Pano => "Pano",
            Sekme::Raf => "Dosya rafı",
            Sekme::Saat => "Saat ve zamanlayıcı",
            Sekme::Hava => "Hava durumu",
            Sekme::Sistem => "Sistem",
            Sekme::Parlaklik => "Parlaklık",
        })
    }
    fn simge(self) -> char {
        match self {
            Sekme::Muzik => S_MUZIK,
            Sekme::Ses => S_SES,
            Sekme::Pil => S_PIL_DOLU,
            Sekme::Pano => S_PANO,
            Sekme::Raf => S_RAF,
            Sekme::Saat => S_SAAT,
            Sekme::Hava => S_BULUT,
            Sekme::Sistem => S_ISLEMCI,
            Sekme::Parlaklik => S_GUNES,
        }
    }
    pub fn bul(k: &str) -> Option<Sekme> {
        Sekme::HEPSI.into_iter().find(|s| s.kimlik() == k)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gorunum {
    Gizli,
    Bos,
    MuzikKisa,
    SureKisa,
    Bildirim,
    Acik,
    /// Ses degisince kisa gosterge
    SesKisa,
    /// Caps Lock / Num Lock gostergesi
    Kilit,
    /// Sadece kamera / mikrofon isigi (ince serit kapaliyken)
    Isik,
}

#[derive(Clone, Debug)]
pub struct Bildirim {
    pub simge: char,
    pub renk: u32,
    pub metin: String,
    pub ek: String,
    /// Oyundayken de gosterilsin
    pub oyunda_da: bool,
    pub sure: Duration,
}

impl Bildirim {
    fn yeni(simge: char, renk: u32, metin: String, ek: String) -> Bildirim {
        Bildirim { simge, renk, metin, ek, oyunda_da: false, sure: BILDIRIM_SURE }
    }
}

/// Tiklanabilir bolgeler
#[derive(Clone, Copy, Debug, PartialEq)]
enum Eylem {
    Denetle,
    GithubAc,
    Muzik(Komut),
    Ilerleme,
    Sessiz,
    Mik,
    SesCubugu,
    Cikis(usize),
    PanoKopyala(usize),
    RafSatir(usize),
    RafSil(usize),
    RafTemizle,
    PanoSabitle(usize),
    PanoSil(usize),
    PanoSifirla,
    PanoAraAc,
    PanoAraKapat,
    /// Zamanlayicinin kurulan suresini degistir (saniye)
    ZamanAyar(i32),
    Pomodoro,
    Adim(&'static str, i32),
    Guncelle,
    PilTara,
    MaviSayfa,
    /// Tekerlekle ayarlanan alan: true dakika, false saniye (tiklamada bir sey yapmaz)
    /// 0 = saat, 1 = dakika, 2 = saniye
    ZamanTeker(u8),
    ZamanBasDur,
    ZamanSifirla,
    KronoBasDur,
    KronoSifirla,
    AyarAc,
    AcikKalsin,
    ZeminSaydam,
    YaziSaydam,
    /// Renk secicide hangi renk ayarlaniyor: 0 zemin, 1 yazi, 2 vurgu
    Hedef(u8),
    /// Renk alani (doygunluk/parlaklik) ve ton cubugu: suruklenir
    Sv,
    Ton,
    HizliRenk(u32),
    Kapaktan,
    /// Muzik kapagi: calan programi one getir
    KaynakAc,
    /// Saat kartina tiklayinca takvim ac/kapat
    SaatKarti,
    TakvimOnceki,
    TakvimSonraki,
    /// Hava: sehir aramayi ac / kapat, bulunan yeri sec
    SehirAra,
    SehirKapat,
    SehirSec(usize),
    /// Sekmenin kendi ayarlarini ac/kapat
    SekmeAyar,
    /// Parlaklik kaydiricisi: monitor sirasi (usize::MAX: hepsi)
    Parlaklik(usize),
    /// Bir ayari degistir (menu komutu)
    Secenek(&'static str),
    /// Dusuk pil siniri sec
    Sinir(u8),
    /// Program sesi kaydiricisi / sessiz dugmesi (ses_durum.uygulamalar sirasi)
    UygSes(usize),
    UygSessiz(usize),
    /// Disli sayfasinda gorunum / genel secimi
    GenelSayfa(bool),
    /// Muzik kaynagi: bir onceki / sonraki, ya da dogrudan bu sira
    KaynakYon(i32),
    KaynakSec(usize),
    /// Hava: Windows konumundan yeri bul
    KonumBul,
}

pub struct Ekran {
    pub ad: String,
    pub alan: RECT,
    pub ana: bool,
    pub hmon: HMONITOR,
}

/// Bagli ekranlar, soldan saga.
pub fn ekranlar() -> Vec<Ekran> {
    unsafe extern "system" fn say(h: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
        let liste = unsafe { &mut *(l.0 as *mut Vec<Ekran>) };
        let mut mi = MONITORINFOEXW::default();
        mi.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if unsafe { GetMonitorInfoW(h, &mut mi as *mut _ as *mut MONITORINFO) }.as_bool() {
            let n = mi.szDevice.iter().position(|&c| c == 0).unwrap_or(32);
            liste.push(Ekran {
                ad: String::from_utf16_lossy(&mi.szDevice[..n]),
                alan: mi.monitorInfo.rcMonitor,
                ana: mi.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
                hmon: h,
            });
        }
        BOOL(1)
    }
    let mut liste: Vec<Ekran> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(say), LPARAM(&mut liste as *mut _ as isize));
    }
    liste.sort_by_key(|e| (e.alan.left, e.alan.top));
    liste
}

fn renk(c: u32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((c >> 16) & 0xff) as f32 / 255.0,
        g: ((c >> 8) & 0xff) as f32 / 255.0,
        b: (c & 0xff) as f32 / 255.0,
        a,
    }
}

fn dikdortgen(x: f32, y: f32, g: f32, y2: f32) -> D2D_RECT_F {
    D2D_RECT_F { left: x, top: y, right: x + g, bottom: y + y2 }
}

fn icinde(r: &D2D_RECT_F, x: f32, y: f32) -> bool {
    x >= r.left && x <= r.right && y >= r.top && y <= r.bottom
}

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn dk_sn(ms: u64) -> String {
    let s = ms / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// "Razer BlackShark V2 HyperSpeed" gibi uzun adlarin kisasi.
pub fn kisa_ad(ad: &str) -> &str {
    match ad {
        "Razer BlackShark V2 HyperSpeed" => "BlackShark V2",
        "Lenovo Legion M410" => "Legion M410",
        _ => ad,
    }
}

struct Bicimler {
    baslik: IDWriteTextFormat,
    kucuk: IDWriteTextFormat,
    sag: IDWriteTextFormat,
    simge: IDWriteTextFormat,
    dugme: IDWriteTextFormat,
    orta: IDWriteTextFormat,
    minik: IDWriteTextFormat,
    minik_sag: IDWriteTextFormat,
    merkez: IDWriteTextFormat,
    merkez_kalin: IDWriteTextFormat,
    dev: IDWriteTextFormat,
    sicaklik: IDWriteTextFormat,
    simge_buyuk: IDWriteTextFormat,
    buyuk_orta: IDWriteTextFormat,
    orta_merkez: IDWriteTextFormat,
    minik_merkez: IDWriteTextFormat,
    dev_sol: IDWriteTextFormat,
}

pub struct Ada {
    pub hwnd: HWND,
    d2d: ID2D1Factory,
    dw: IDWriteFactory,
    rt: Option<ID2D1DCRenderTarget>,
    firca: Option<ID2D1SolidColorBrush>,
    b: Bicimler,

    dc: HDC,
    bmp: HBITMAP,
    eski_bmp: HGDIOBJ,
    pg: i32,
    py: i32,
    olcek: f32,
    konum: POINT,

    boy: (f32, f32),
    hedef: (f32, f32),
    gorunum: Gorunum,
    anim: bool,
    /// animasyonun basladigi boy, hedef ve an (sureye bagli yumusak gecis)
    anim_bas: ((f32, f32), (f32, f32), Instant),
    gorunur: bool,
    canli_aralik: u32,

    fare_ustunde: bool,
    /// Windows'tan "fare cikti" haberi istendi mi (TrackMouseEvent)
    izleniyor: bool,
    fare: (f32, f32),
    zorla_bitis: Option<Instant>,
    bildirimler: VecDeque<Bildirim>,
    bildirim_bitis: Option<Instant>,
    bolgeler: Vec<(D2D_RECT_F, Eylem)>,
    sekme_kutulari: Vec<(D2D_RECT_F, Sekme)>,
    /// Bir sekmeye tiklandi: ada kapanana kadar fareyle uzerinden gecmek sekme degistirmez
    sekme_kilit: bool,
    /// Muzik kaynagi kaydirma: (basilan x, simdiki kayma)
    kaynak_kay: Option<(f32, f32)>,
    /// Birakinca yerine oturma: (baslangic, baslangic kaymasi)
    kaynak_gecis: Option<(Instant, f32)>,
    kaynaklar: Vec<media::Kaynak>,
    pub oyunda: bool,
    oyun_basladi: Option<Instant>,

    // sekmeler
    pub sekme: Sekme,
    gorunen_sekmeler: Vec<Sekme>,
    pub gorunus: Gorunus,
    /// Gorunus ayari degisti: ana dongu kaydetsin
    pub gorunus_degisti: bool,
    ayar_acik: bool,
    /// Panodan son kopyalanan oge ve zamani (tik isareti icin)
    pano_kopyalanan: Option<(usize, Instant)>,
    pub raf: Raf,
    /// Raftan tutulan dosya: (sira, x, y)
    raf_tut: Option<(usize, f32, f32)>,
    /// Surukleme baslasin: ana dongu bunu alip disari surukler
    pub raf_cikar: Option<std::path::PathBuf>,
    /// Bir dosya adanin ustunde (birakilmayi bekliyor)
    raf_ustunde: bool,
    /// Panoda arama: yazilan suzgec
    pano_ara: Option<String>,
    /// Sabitlenmis ogeyi surukleyerek siralama: (oge, basilan y, tasindi mi)
    pano_surukle: Option<(usize, f32, bool)>,
    /// Cop kutusuna bir kez basildi: ikinci basista hepsi silinir
    pano_sil_onay: Option<Instant>,
    /// Monitorler ve parlakliklari (parlaklik is parcaciginin son okumasi)
    parlak: Vec<crate::brightness::Ekran>,
    /// "Hepsi" kaydiricisinin kendi degeri: tek tek monitor ayarlaninca oynamasin
    parlak_hepsi: Option<u8>,
    /// Mavi isik kaydirici surukleniyorken anlik deger
    mavi_surukle: Option<(usize, u8)>,
    /// Parlaklik sekmesinde mavi isik kaydiricilari mi gorunsun
    mavi_sayfa: bool,
    /// Sekmenin kendi ayarlari acik mi (muzik, pil, saat)
    sekme_ayar: bool,
    /// Ayarlarin son hali (sekme ayarlarini cizmek icin)
    ayar_kopya: Option<Ayarlar>,
    /// Adadan degistirilen ayar: main menu komutu gibi isler ("muzik", "sinir:20" ...)
    pub istek: Option<String>,
    surukle: Option<(D2D_RECT_F, Eylem)>,
    /// Adayi baska ekrana tasima: (basilan ekran noktasi, pencerenin o anki yeri, tasima basladi mi)
    tasima: Option<(POINT, POINT, bool)>,
    /// Tasima bitince birakilan ekran (main ayara yazar ve yerlestirir)
    pub birakilan_ekran: Option<String>,
    hedef_renk: u8,
    /// Saat kartinda acik takvim: (yil, ay)
    takvim: Option<(i32, u32)>,
    /// Zamanlayiciya klavyeyle yazma: (dakika mi, yazilan rakamlar)
    duzen: Option<(u8, String)>,
    /// Kayan yazinin baslangic ani (sarki degisince sifirlanir)
    kayan_bas: Instant,
    /// Gecis animasyonunda son cizilen karenin zamani (en fazla 60 kare/sn icin)
    son_kare: Instant,
    /// Son cizimde fare konumuna bakilan alanlar ve o anki sonuclari (fare hareketinde hover degismediyse cizme)
    hover_alanlar: std::cell::RefCell<Vec<D2D_RECT_F>>,
    hover_imza: Vec<bool>,
    /// Cizim onbellekleri (cizim yuzeyi yenilenince bosaltilir)
    kapak_firca: Option<ID2D1BitmapBrush>,
    pano_bmp: std::collections::HashMap<u64, ID2D1Bitmap>,
    gecis_onb: std::cell::RefCell<Vec<(Vec<u32>, ID2D1LinearGradientBrush)>>,
    /// Dosya rafindaki dosyalarin boyut yazisi (her cizimde diske sormamak icin)
    raf_boyut: std::collections::HashMap<std::path::PathBuf, String>,
    kayan_metin: String,
    /// Renk secicideki ton (0-360); gri renklerde ton kaybolmasin diye ayri tutulur
    ton: f32,
    pub pano: Pano,
    pano_kaydir: usize,
    zaman: Zamanlayici,
    krono: Kronometre,
    ses: Ses,
    ses_durum: SesDurum,
    ses_goster_bitis: Option<Instant>,
    /// Kapali adada ses gostergesi / Caps-Num gostergesi ne zamana kadar
    osd_bitis: Option<Instant>,
    kilit_bitis: Option<Instant>,
    /// Fare adanin ustundeyken ya da son tus basisinda (arama/yazma acik kalip kapanmasin diye)
    yazma_son: Instant,
    /// (true Caps / false Num, acik mi)
    kilit: (bool, bool),
    gizlilik: crate::privacy::Durum,
    uyg_kaydir: usize,
    cikis_kaydir: usize,
    cikis_alan: Option<D2D_RECT_F>,
    pil_kaydir: usize,
    parlak_kaydir: usize,
    parlak_toplam: usize,
    /// Program listesinin alani (tekerlekle kaydirmak icin)
    uyg_alan: Option<D2D_RECT_F>,
    /// Disli sayfasi: false gorunum (renkler), true genel ayarlar
    genel_sayfa: bool,
    sistem: Sistem,

    // ekranda gosterilenlerin kopyasi
    sarki: Option<Sarki>,
    cihazlar: Vec<Cihaz>,
    hava: Option<Hava>,
    hava_sehir: Option<String>,
    hava_aralik: u8,
    /// Hava sekmesinde sehir aranirken yazilan metin
    sehir_ara: Option<String>,
    /// Aramada secilen yer (main ayara yazar)
    pub secilen_konum: Option<weather::Konum>,
    /// "Konumumu bul" suruyor
    konum_araniyor: bool,
    kapak: Option<(Arc<Kapak>, ID2D1Bitmap)>,
    /// bostaki isaret: logonun kucugu (piksel boyu, resim)
    logo: Option<(u32, ID2D1Bitmap)>,
}

impl Ada {
    pub fn yeni(hwnd: HWND, ayar: &Ayarlar) -> windows::core::Result<Ada> {
        unsafe {
            let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let bicim = |simge: bool,
                         kalinlik: DWRITE_FONT_WEIGHT,
                         boyut: f32,
                         hiza: DWRITE_TEXT_ALIGNMENT|
             -> windows::core::Result<IDWriteTextFormat> {
                let aile = if simge { w!("Segoe Fluent Icons") } else { w!("Segoe UI") };
                let f = dw.CreateTextFormat(
                    aile,
                    None,
                    kalinlik,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    boyut,
                    &windows::core::HSTRING::from(crate::i18n::DILLER[crate::i18n::su_an()].0),
                )?;
                f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                f.SetTextAlignment(hiza)?;
                let isaret = dw.CreateEllipsisTrimmingSign(&f)?;
                let kirp = DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    delimiter: 0,
                    delimiterCount: 0,
                };
                f.SetTrimming(&kirp, &isaret)?;
                Ok(f)
            };
            let (n, k) = (DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD);
            let (sol, sag, orta) = (DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_ALIGNMENT_CENTER);
            let b = Bicimler {
                baslik: bicim(false, k, 13.0, sol)?,
                kucuk: bicim(false, n, 12.0, sol)?,
                sag: bicim(false, k, 12.0, sag)?,
                simge: bicim(true, n, 15.0, orta)?,
                dugme: bicim(true, n, 14.0, orta)?,
                orta: bicim(false, n, 13.0, sol)?,
                minik: bicim(false, n, 11.0, sol)?,
                minik_sag: bicim(false, n, 11.0, sag)?,
                merkez: bicim(false, n, 12.0, orta)?,
                merkez_kalin: bicim(false, k, 13.0, orta)?,
                dev: bicim(false, k, 27.0, orta)?,
                sicaklik: bicim(false, k, 40.0, sol)?,
                simge_buyuk: bicim(true, n, 24.0, orta)?,
                buyuk_orta: bicim(false, k, 17.0, orta)?,
                orta_merkez: bicim(false, n, 13.0, orta)?,
                minik_merkez: bicim(false, n, 11.0, orta)?,
                dev_sol: bicim(false, k, 27.0, sol)?,
            };
            let mut ada = Ada {
                hwnd,
                d2d,
                dw,
                rt: None,
                firca: None,
                b,
                dc: HDC::default(),
                bmp: HBITMAP::default(),
                eski_bmp: HGDIOBJ::default(),
                pg: 0,
                py: 0,
                olcek: 1.0,
                konum: POINT::default(),
                boy: (0.0, 0.0),
                hedef: (0.0, 0.0),
                gorunum: Gorunum::Gizli,
                anim: false,
                anim_bas: ((0.0, 0.0), (0.0, 0.0), Instant::now()),
                gorunur: false,
                canli_aralik: 0,
                fare_ustunde: false,
                izleniyor: false,
                fare: (-1.0, -1.0),
                zorla_bitis: None,
                bildirimler: VecDeque::new(),
                bildirim_bitis: None,
                bolgeler: Vec::new(),
                sekme_kutulari: Vec::new(),
                sekme_kilit: false,
                kaynak_kay: None,
                kaynak_gecis: None,
                kaynaklar: Vec::new(),
                oyunda: false,
                oyun_basladi: None,
                sekme: Sekme::Muzik,
                gorunen_sekmeler: Vec::new(),
                gorunus: Gorunus {
                    zemin_renk: ZEMIN,
                    zemin_saydam: 96,
                    yazi_renk: BEYAZ,
                    yazi_saydam: 100,
                    vurgu: None,
                    acik_kalsin: false,
                },
                gorunus_degisti: false,
                ayar_acik: false,
                pano_kopyalanan: None,
                raf: Raf::ac(),
                raf_tut: None,
                raf_cikar: None,
                raf_ustunde: false,
                pano_ara: None,
                pano_surukle: None,
                pano_sil_onay: None,
                parlak: Vec::new(),
                parlak_hepsi: None,
                mavi_surukle: None,
                mavi_sayfa: false,
                sekme_ayar: false,
                ayar_kopya: None,
                istek: None,
                surukle: None,
                tasima: None,
                birakilan_ekran: None,
                hedef_renk: 1,
                takvim: None,
                duzen: None,
                kayan_bas: Instant::now(),
                son_kare: Instant::now(),
                hover_alanlar: Default::default(),
                hover_imza: Vec::new(),
                kapak_firca: None,
                pano_bmp: Default::default(),
                gecis_onb: Default::default(),
                raf_boyut: Default::default(),
                kayan_metin: String::new(),
                ton: 0.0,
                pano: Pano::ac(),
                pano_kaydir: 0,
                zaman: Zamanlayici::default(),
                krono: Kronometre::default(),
                ses: Ses::yeni(),
                ses_durum: SesDurum::default(),
                ses_goster_bitis: None,
                osd_bitis: None,
                kilit_bitis: None,
                yazma_son: Instant::now(),
                kilit: (true, false),
                gizlilik: Default::default(),
                uyg_kaydir: 0,
                cikis_kaydir: 0,
                cikis_alan: None,
                pil_kaydir: 0,
                parlak_kaydir: 0,
                parlak_toplam: 0,
                uyg_alan: None,
                genel_sayfa: false,
                sistem: Sistem::default(),
                sarki: None,
                cihazlar: Vec::new(),
                hava: None,
                hava_sehir: None,
                hava_aralik: 1,
                sehir_ara: None,
                secilen_konum: None,
                konum_araniyor: false,
                kapak: None,
                logo: None,
            };
            ada.ayar_uygula(ayar);
            ada.sekme = Sekme::bul(&ayar.son_sekme).unwrap_or(Sekme::Muzik);
            Ok(ada)
        }
    }

    /// Ayarlardan cizimi etkileyenleri al.
    pub fn ayar_uygula(&mut self, ayar: &Ayarlar) {
        self.gorunus = Gorunus {
            zemin_renk: ayar.zemin_renk,
            zemin_saydam: ayar.saydamlik.clamp(30, 100),
            yazi_renk: ayar.yazi_renk,
            yazi_saydam: ayar.yazi_saydamlik.clamp(40, 100),
            vurgu: ayar.vurgu,
            acik_kalsin: ayar.acik_kalsin,
        };
        self.gorunen_sekmeler = Sekme::HEPSI
            .into_iter()
            .filter(|s| !ayar.gizli_sekmeler.iter().any(|g| g == s.kimlik()))
            .collect();
        if !self.gorunen_sekmeler.contains(&self.sekme) {
            if let Some(&s) = self.gorunen_sekmeler.first() {
                self.sekme = s;
            }
        }
        self.hava_sehir = ayar.hava_konum.as_ref().map(|k| k.ad.clone());
        self.hava_aralik = ayar.hava_aralik;
    }

    // ---------------- yerlesim ----------------

    /// Secilen ekrani bulur, olcegi ve konumu hesaplar; gerekirse cizim yuzeyini yeniden kurar.
    pub fn yerlestir(&mut self, ayar: &Ayarlar) {
        let liste = ekranlar();
        let ekran = ayar
            .ekran
            .as_ref()
            .and_then(|ad| liste.iter().find(|e| &e.ad == ad))
            .or_else(|| liste.iter().find(|e| e.ana))
            .or(liste.first());
        let Some(e) = ekran else { return };
        let mut dx = 96u32;
        let mut dy = 96u32;
        unsafe {
            let _ = GetDpiForMonitor(e.hmon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        }
        let dpi_olcek = dx as f32 / 96.0;
        // Mantiksal ekran yuksekligi 1080den buyukse (2K gibi) ada da orantili buyur; 1080 ve alti ayni kalir.
        let ek = if ayar.oto_boyut {
            let mantiksal = (e.alan.bottom - e.alan.top) as f32 / dpi_olcek;
            (mantiksal / 1080.0).clamp(1.0, 1.5)
        } else {
            1.0
        };
        let olcek = dpi_olcek * ek;
        let pg = (PEN_G * olcek).ceil() as i32;
        let py = (PEN_Y * olcek).ceil() as i32;
        if pg != self.pg || py != self.py || self.dc.is_invalid() {
            self.yuzey_kur(pg, py);
        }
        self.olcek = olcek;
        if let Some(rt) = &self.rt {
            unsafe { rt.SetDpi(96.0 * olcek, 96.0 * olcek) };
        }
        let genislik = e.alan.right - e.alan.left;
        self.konum = POINT { x: e.alan.left + (genislik - pg) / 2, y: e.alan.top };
        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                Some(HWND_TOPMOST),
                self.konum.x,
                self.konum.y,
                pg,
                py,
                SWP_NOACTIVATE,
            );
        }
        self.ciz();
    }

    fn yuzey_kur(&mut self, pg: i32, py: i32) {
        unsafe {
            if !self.dc.is_invalid() {
                SelectObject(self.dc, self.eski_bmp);
                let _ = DeleteObject(self.bmp.into());
                let _ = DeleteDC(self.dc);
            }
            let dc = CreateCompatibleDC(None);
            let bi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: pg,
                    biHeight: -py,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bitler: *mut core::ffi::c_void = std::ptr::null_mut();
            match CreateDIBSection(Some(dc), &bi, DIB_RGB_COLORS, &mut bitler, None, 0) {
                Ok(b) => {
                    self.eski_bmp = SelectObject(dc, b.into());
                    self.bmp = b;
                }
                Err(e) => gunluk(&format!("CreateDIBSection: {e}")),
            }
            self.dc = dc;
            self.pg = pg;
            self.py = py;
        }
        if self.rt.is_none() {
            self.rt_kur();
        }
    }

    fn rt_kur(&mut self) {
        let ozellik = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE, // ekran karti surucusu yuklenmesin: bellek
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0 * self.olcek,
            dpiY: 96.0 * self.olcek,
            usage: D2D1_RENDER_TARGET_USAGE_NONE,
            minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
        };
        unsafe {
            match self.d2d.CreateDCRenderTarget(&ozellik) {
                Ok(rt) => {
                    rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
                    self.firca = rt.CreateSolidColorBrush(&renk(BEYAZ, 1.0), None).ok();
                    self.rt = Some(rt);
                    self.kapak = None; // resimler eski cizim yuzeyine bagliydi
                    self.logo = None;
                    self.onbellek_temizle();
                }
                Err(e) => gunluk(&format!("CreateDCRenderTarget: {e}")),
            }
        }
    }

    // ---------------- durum ----------------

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
                OlayTur::Azaldi => Some(Ses::Azaldi),
                OlayTur::Kritik => Some(Ses::Kritik),
            };
            if let Some(s) = s {
                cal(s);
            }
        }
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

    fn osd_zamanla(&self) {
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
                SetTimer(Some(self.hwnd), ZAMAN_OSD, (b - simdi).as_millis() as u32 + 20, None);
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

    pub fn sarki_degisti(&mut self, ayar: &Ayarlar) {
        if !ayar.muzik || !ayar.sarki_degisince || self.oyunda || ayar.rahatsiz {
            return;
        }
        let Some(s) = battery::kilit(&media::SARKI).clone() else { return };
        // ayni sarki zaten kuyrukta bekliyorsa ekleme
        self.bildirimler.retain(|b| b.simge != S_MUZIK);
        if self.bildirimler.is_empty() {
            self.bildirim_bitis = None;
        }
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

    /// G44: HID cihaz listesini dosyaya yazar ve sonucu bildirir.
    pub fn hid_tani_yaz(&mut self) {
        let b = match crate::battery_hid::tani_yaz() {
            Some(n) => Bildirim::yeni(S_PIL_DOLU, self.vurgu(), crate::i18n::m("Cihaz listesi yazıldı").to_string(), crate::i18n::f("{n} cihaz · data\\hid-devices.json", &[("n", &n.to_string())])),
            None => Bildirim::yeni(S_AG_YOK, KIRMIZI, crate::i18n::m("Cihaz listesi yazılamadı").to_string(), String::new()),
        };
        self.bildirim_ekle(b);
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

    /// Sekmeyi disaridan degistir (deneme kapisi icin).
    #[allow(dead_code)]
    pub fn sekme_sec(&mut self, s: Sekme) {
        if self.gorunen_sekmeler.contains(&s) && s != self.sekme {
            self.sekme = s;
            self.sekme_acildi();
        }
    }

    fn sekme_acildi(&mut self) {
        self.sekme_ayar = false;
        if self.sekme == Sekme::Parlaklik {
            crate::brightness::tara();
        }
        if self.sekme != Sekme::Saat {
            self.takvim = None;
        }
        match self.sekme {
            Sekme::Ses => self.ses_durum = self.ses.durum(),
            Sekme::Sistem => self.sistem.olc(),
            Sekme::Raf => {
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
        } else if (self.sehir_ara.is_some() || self.pano_ara.is_some() || self.duzen.is_some())
            && simdi.duration_since(self.yazma_son) > Duration::from_secs(10)
        {
            self.sehir_ara = None;
            self.pano_ara = None;
            self.duzen_bitir();
            degisti = true;
        }
        // fare cikis mesaji kacmis olabilir: imlec gercekten adanin ustunde mi bak
        if self.fare_ustunde && self.surukle.is_none() && self.tasima.is_none() {
            let p = imlec();
            let mut r = RECT::default();
            let ustunde = unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowRect(self.hwnd, &mut r).is_ok() }
                && p.x >= r.left
                && p.x < r.right
                && p.y >= r.top
                && p.y < r.bottom;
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
                if self.bildirimler.is_empty() {
                    self.bildirim_bitis = None;
                }
            } else {
                let uzun = self.oyun_basladi.take().is_some_and(|b| b.elapsed() >= Duration::from_secs(600));
                if uzun && ayar.sarj_hatirlat && !ayar.rahatsiz {
                    self.sarj_hatirlat(ayar.pil_ses);
                }
            }
            gunluk(if oyunda { "oyun/tam ekran: ada gizlendi" } else { "oyun bitti: ada geri geldi" });
        }
        if self.zorla_bitis.is_some_and(|b| b <= simdi) {
            self.zorla_bitis = None;
            degisti = true;
        }
        self.zaman_kontrol(ayar);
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
                Sekme::Sistem => self.sistem.olc(),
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
    fn sarj_hatirlat(&mut self, ses: bool) {
        let sinir = battery::SINIR.load(std::sync::atomic::Ordering::Relaxed).max(20);
        let liste: Vec<Bildirim> = battery::kilit(&battery::CIHAZLAR)
            .iter()
            .filter_map(|c| match c.hal {
                Hal::Acik { seviye, sarj: false } if seviye <= sinir => Some(Bildirim::yeni(
                    S_PIL_BOS,
                    SARI,
                    crate::i18n::f("Maç bitti: {ad} şarja tak", &[("ad", kisa_ad(c.ad))]),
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
    fn zaman_kontrol(&mut self, ayar: &Ayarlar) {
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

    fn sure_calisiyor(&self) -> bool {
        self.zaman.calisiyor() || self.krono.calisiyor()
    }

    fn hedef_bul(&self, ayar: &Ayarlar) -> (Gorunum, f32, f32) {
        let bildirim = self.bildirimler.front().filter(|_| self.bildirim_bitis.is_some());
        if self.oyunda {
            if let Some(b) = bildirim.filter(|b| b.oyunda_da) {
                return (Gorunum::Bildirim, self.bildirim_gen(b), 40.0);
            }
            return (Gorunum::Gizli, 0.0, 0.0);
        }
        if self.fare_ustunde || self.zorla_bitis.is_some() || self.gorunus.acik_kalsin || self.duzen.is_some() || self.sehir_ara.is_some() || self.pano_ara.is_some() {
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
        let ek = isik_ek(self.isiklar(ayar));
        let (g, w, h) = self.kisa_hedef(ayar);
        if g == Gorunum::Gizli && ek == 0.0 && self.mik_konusuyor(ayar) {
            return (Gorunum::Isik, 28.0, 24.0);
        }
        if ek > 0.0 {
            if g == Gorunum::Gizli {
                return (Gorunum::Isik, ek + 10.0, 24.0);
            }
            return (g, w + ek, h);
        }
        (g, w, h)
    }

    /// Kamera / mikrofon isigi: (kamera, mikrofon) yaniyor mu
    fn isiklar(&self, ayar: &Ayarlar) -> (bool, bool) {
        let kam = ayar.kamera_isigi && !ayar.rahatsiz && !self.gizlilik.kamera.is_empty();
        // mikrofon: program mikrofonu tutuyor VE gercekten konusuluyor (Discord susturulmus bile olsa mikrofonu acik tutar)
        (kam, false)
    }

    /// Mikrofonda anlik ses var mi (program fark etmez). Adayi genisletmez, sag ustte yesil nokta olarak cizilir.
    fn mik_konusuyor(&self, ayar: &Ayarlar) -> bool {
        ayar.mik_isigi && !ayar.rahatsiz && crate::privacy::KONUSUYOR.load(std::sync::atomic::Ordering::Relaxed)
    }

    fn kisa_hedef(&self, ayar: &Ayarlar) -> (Gorunum, f32, f32) {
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

    fn bildirim_gen(&self, b: &Bildirim) -> f32 {
        let g = self.olc(&b.metin, &self.b.baslik) + self.olc(&b.ek, &self.b.kucuk) + 76.0;
        g.clamp(240.0, 460.0)
    }

    fn sure_yazisi(&self) -> String {
        if self.zaman.calisiyor() {
            clock::kalan_yazi(self.zaman.kalan())
        } else {
            clock::sure_yazi(self.krono.gecen())
        }
    }

    fn olc(&self, metin: &str, f: &IDWriteTextFormat) -> f32 {
        let s = utf16(metin);
        unsafe {
            if let Ok(l) = self.dw.CreateTextLayout(&s, f, 2000.0, 40.0) {
                let mut m = DWRITE_TEXT_METRICS::default();
                if l.GetMetrics(&mut m).is_ok() {
                    return m.widthIncludingTrailingWhitespace;
                }
            }
        }
        metin.chars().count() as f32 * 7.0
    }

    fn vurgu(&self) -> u32 {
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
        self.parlak = battery::kilit(&crate::brightness::EKRANLAR).clone();
        self.ayar_kopya = Some(ayar.clone());
        self.pano.resim_siniri = if ayar.pano_resim { 5 } else { 0 };
        self.sarki = battery::kilit(&media::SARKI).clone();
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
            // acilirken: muzik caliyorsa muzik sekmesi, yoksa en son bakilan
            if !self.raf_ustunde && self.sarki.as_ref().is_some_and(|s| s.caliyor) && self.gorunen_sekmeler.contains(&Sekme::Muzik) {
                self.sekme = Sekme::Muzik;
            }
            self.sekme_acildi();
        }
        if g != Gorunum::Acik && self.gorunum == Gorunum::Acik {
            self.sistem.dinlen();
            self.takvim = None;
            self.sehir_ara = None;
            self.pano_ara = None;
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
            // hedef degistiyse gecisi su anki boydan yeniden baslat
            if !self.anim || self.anim_bas.1 != (w, h) {
                self.anim_bas = (self.boy, (w, h), Instant::now());
            }
            if !self.anim {
                self.anim = true;
                anim_kare_baslat(self.hwnd);
            }
        } else {
            self.ciz();
        }
    }

    /// Kronometre, zamanlayici ya da ilerleme cubugu gorunurken sik cizim zamanlayicisini ayarla.
    /// Ses dalgasi su an ekranda mi?
    fn dalga_gorunur(&self) -> bool {
        !self.oyunda
            && self.sarki.as_ref().is_some_and(|s| s.caliyor)
            && (self.gorunum == Gorunum::MuzikKisa
                || (self.gorunum == Gorunum::Acik && self.sekme == Sekme::Muzik && !self.ayar_acik))
    }

    fn canli_ayarla(&mut self) {
        let acik = self.gorunum == Gorunum::Acik;
        let dalga = self.dalga_gorunur();
        crate::visualizer::iste(dalga);
        let aralik = if self.kaynak_gecis.is_some() {
            16
        } else if dalga {
            33
        } else if acik && self.sekme == Sekme::Saat {
            if self.krono.calisiyor() { 100 } else { 250 }
        } else if self.gorunum == Gorunum::SureKisa || (acik && self.sure_calisiyor()) {
            250
        } else if acik && self.sekme == Sekme::Muzik && self.sarki.is_some() && !self.ayar_acik {
            // duraklatilmisken de uzun ad kayabilsin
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
    }

    pub fn canli_adim(&mut self, ayar: &Ayarlar) {
        if self.kaynak_gecis.is_some_and(|(t, _)| t.elapsed() >= Duration::from_millis(260)) {
            self.kaynak_gecis = None;
            self.canli_ayarla();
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

    fn anim_durdur(&mut self) {
        if self.anim {
            self.anim = false;
            ANIM_SURUYOR.store(false, std::sync::atomic::Ordering::Relaxed);
        }
    }

    /// Gecis boyunca her ekran yenilemesinde (180 Hz ekranda saniyede 180 kez): boyu, gecen sureye gore yumusak bir egriyle hedefe yaklastir.
    /// Sureye bagli oldugu icin sayac gec kalsa bile hiz ayni kalir, sadece kare atlanir.
    pub fn anim_adim(&mut self) {
        if !self.anim {
            return; // gecis bittikten sonra kuyrukta kalan kare haberi
        }
        // Hiz yuzde 70: 0.40 sn yerine ~0.57 sn
        const SURE: f32 = 0.40 / 0.70;
        // En fazla 60 kare/sn: ekran 180 Hz olsa da sistemi zorlamasin
        if self.son_kare.elapsed() < Duration::from_micros(12_500) {
            return;
        }
        self.son_kare = Instant::now();
        let ((bw, bh), (hw, hh), t0) = self.anim_bas;
        let t = (t0.elapsed().as_secs_f32() / SURE).min(1.0);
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
            self.anim_durdur();
        }
        self.ciz();
    }

    // ---------------- fare ----------------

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
                let bas = self.pano_kaydir.min(self.pano.ogeler.len().saturating_sub(5));
                let hedef = (((y - ust) / 26.0).floor().max(0.0) as usize) + bas;
                let yeni = self.pano.tasi(i, hedef);
                self.pano_surukle = Some((yeni, bas_y, true));
                self.pano_kopyalanan = None;
                if !self.anim {
                    self.ciz();
                }
            }
            return;
        }
        if let Some((r, e)) = self.surukle {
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
                    self.sekme = s;
                    self.sekme_acildi();
                    zorla = true;
                }
            }
        }
        // dugme vurgusu: sadece fare bir alana girdi/cikti ise yeniden ciz
        let (fx, fy) = self.fare;
        let ayni = !zorla
            && self.hover_imza.len() == self.hover_alanlar.borrow().len()
            && self.hover_alanlar.borrow().iter().zip(&self.hover_imza).all(|(r, &o)| icinde(r, fx, fy) == o);
        if !self.anim && !ayni {
            self.ciz();
        }
    }

    pub fn fare_cikti(&mut self) {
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
        if self.surukle.is_some() || self.pano_surukle.is_some() || self.kaynak_kay.is_some() || self.raf_tut.is_some() {
            // surukleme suruyor: fare adanin disina ciksa da kapanma
            unsafe {
                SetTimer(Some(self.hwnd), ZAMAN_KAPAT, 400, None);
            }
            return;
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
                    if let Some(b) = battery::kilit(&weather::ARAMA).1.first().cloned() {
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
    fn zaman_ayarla(&mut self, d: i32) {
        if self.zaman.calisiyor() {
            return;
        }
        let sn = (self.zaman.kurulan.as_secs() as i32 + d).clamp(0, 99 * 3600 + 59 * 60 + 59);
        self.zaman.kurulan = Duration::from_secs(sn as u64);
        self.zaman.duran = None;
        self.zaman.pomo = None;
    }

    fn ana_ses_tekerlek(&mut self, delta: i16) {
        let (s, _) = self.ses.seviye();
        let adim = delta as f32 / 120.0 * 0.02;
        let yeni = ((s + adim) * 50.0).round() / 50.0;
        self.ses.seviye_ayarla(yeni);
        self.ses_durum.seviye = yeni.clamp(0.0, 1.0);
        self.ses_durum.sessiz = false;
        if self.gorunum == Gorunum::Acik && self.sekme != Sekme::Ses {
            self.ses_goster_bitis = Some(Instant::now() + Duration::from_millis(1500));
        }
    }

    pub fn tekerlek(&mut self, delta: i16) {
        // zamanlayicinin dakika/saniye alaninda tekerlek sureyi degistirir
        if self.gorunum == Gorunum::Acik && self.sekme == Sekme::Saat {
            let (x, y) = self.fare;
            if let Some(&(_, Eylem::ZamanTeker(dakika))) =
                self.bolgeler.iter().find(|(r, e)| icinde(r, x, y) && matches!(e, Eylem::ZamanTeker(_)))
            {
                let yon = if delta > 0 { 1 } else { -1 };
                self.zaman_ayarla(yon * [3600, 60, 5][dakika as usize]);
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
            let bulunan = self.bolgeler.iter().find(|(r, e)| icinde(r, x, y) && matches!(e, Eylem::UygSes(_) | Eylem::UygSessiz(_))).map(|&(_, e)| e);
            match bulunan {
                Some(Eylem::UygSes(i)) => {
                    if let Some(u) = self.ses_durum.uygulamalar.get_mut(i) {
                        u.seviye = ((u.seviye + yon as f32 * 0.05) * 20.0).round().clamp(0.0, 20.0) / 20.0;
                        self.ses.uygulama_seviye(&u.anahtar, u.seviye);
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
    fn kaydirici(&mut self, r: D2D_RECT_F, e: Eylem, x: f32, y: f32) {
        let oran = ((x - r.left) / (r.right - r.left).max(1.0)).clamp(0.0, 1.0);
        let dikey = ((y - r.top) / (r.bottom - r.top).max(1.0)).clamp(0.0, 1.0);
        match e {
            Eylem::ZeminSaydam => self.gorunus.zemin_saydam = (30.0 + oran * 70.0).round() as u8,
            Eylem::YaziSaydam => self.gorunus.yazi_saydam = (40.0 + oran * 60.0).round() as u8,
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
            Eylem::UygSes(i) => self.uyg_ses(i, oran),
            Eylem::Parlaklik(i) => self.parlaklik_ayarla(i, oran),
            _ => {}
        }
    }

    fn uyg_ses(&mut self, i: usize, oran: f32) {
        if let Some(u) = self.ses_durum.uygulamalar.get_mut(i) {
            u.seviye = (oran * 100.0).round() / 100.0;
            if u.seviye > 0.0 {
                u.sessiz = false;
            }
            self.ses.uygulama_seviye(&u.anahtar, u.seviye);
        }
    }

    fn hedef_rengi(&self) -> u32 {
        match self.hedef_renk {
            0 => self.gorunus.zemin_renk,
            1 => self.gorunus.yazi_renk,
            _ => self.vurgu(),
        }
    }

    fn renk_koy(&mut self, c: u32) {
        match self.hedef_renk {
            0 => self.gorunus.zemin_renk = c,
            1 => self.gorunus.yazi_renk = c,
            _ => self.gorunus.vurgu = Some(c),
        }
        self.gorunus_degisti = true;
    }

    fn hedef_sec(&mut self, h: u8) {
        self.hedef_renk = h;
        let (t, s, _) = rgb_hsv(self.hedef_rengi());
        if s > 0.02 {
            self.ton = t;
        }
    }

    /// Sol tus basildi: kaydiricinin ustundeyse surukleme baslar.
    pub fn bas(&mut self, px: i32, py: i32) {
        let (x, y) = (px as f32 / self.olcek, py as f32 / self.olcek);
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
        if self.gorunum != Gorunum::Acik {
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
        if let Some(&(r, e)) = self.bolgeler.iter().find(|(r, e)| icinde(r, x, y) && matches!(e, Eylem::ZeminSaydam | Eylem::YaziSaydam | Eylem::Sv | Eylem::Ton | Eylem::Ilerleme | Eylem::SesCubugu | Eylem::UygSes(_) | Eylem::Parlaklik(_))) {
            self.surukle = Some((r, e));
            self.kaydirici(r, e, x, y);
            unsafe {
                windows::Win32::UI::Input::KeyboardAndMouse::SetCapture(self.hwnd);
            }
            self.ciz();
        }
    }

    fn kaynak_kaydirilir(&self) -> bool {
        self.gorunum == Gorunum::Acik && self.sekme == Sekme::Muzik && !self.ayar_acik && !self.sekme_ayar && self.kaynaklar.len() >= 2
    }

    /// Simdiki kaynagin sirasi
    fn kaynak_sira(&self) -> usize {
        self.kaynaklar.iter().position(|k| k.secili).unwrap_or(0)
    }

    /// Kaynaga gec; yon: yeni icerigin hangi taraftan gelecegi (-1 soldan, 1 sagdan)
    fn kaynaga_gec(&mut self, i: usize, kayma: f32) {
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
    fn kaynak_kayma(&self) -> f32 {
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
                if let Some(s) = &self.sarki {
                    if s.sure_ms > 0 {
                        let oran = ((self.fare.0 - r.left) / (r.right - r.left).max(1.0)).clamp(0.0, 1.0);
                        media::komut(Komut::Konum((s.sure_ms as f32 * oran) as u64));
                    }
                }
            } else if matches!(e, Eylem::Parlaklik(i) if i >= MAVI_TABAN && i != usize::MAX) {
                if let Some((i, v)) = self.mavi_surukle.take() {
                    let cihaz = if i == MAVI_IDX { "*".to_string() } else { self.parlak.get(i - MAVI_TABAN).map(|e| e.cihaz.clone()).unwrap_or_default() };
                    if !cihaz.is_empty() {
                        self.istek = Some(format!("mavi:{cihaz}:{v}"));
                    }
                }
            } else if matches!(e, Eylem::ZeminSaydam | Eylem::YaziSaydam | Eylem::Sv | Eylem::Ton) {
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
        if self.gorunum != Gorunum::Acik {
            return;
        }
        let Some(&(r, e)) = self.bolgeler.iter().find(|(r, _)| icinde(r, x, y)) else {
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
            Eylem::Ilerleme => {
                if let Some(s) = &self.sarki {
                    if s.sure_ms > 0 {
                        media::komut(Komut::Konum((s.sure_ms as f32 * oran) as u64));
                    }
                }
            }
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
            Eylem::UygSes(i) => self.uyg_ses(i, oran),
            Eylem::UygSessiz(i) => {
                if let Some(u) = self.ses_durum.uygulamalar.get_mut(i) {
                    self.ses.uygulama_sessiz(&u.anahtar);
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
                    let w: Vec<u16> = p.to_string_lossy().encode_utf16().chain(Some(0)).collect();
                    unsafe {
                        windows::Win32::UI::Shell::ShellExecuteW(None, w!("open"), windows::core::PCWSTR(w.as_ptr()), None, None, windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL);
                    }
                }
            }
            Eylem::RafSil(i) => self.raf.sil(i),
            Eylem::RafTemizle => self.raf.bosalt(),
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
            Eylem::GithubAc => unsafe {
                windows::Win32::UI::Shell::ShellExecuteW(None, w!("open"), w!("https://github.com/kberkants/nimbo"), None, None, windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL);
            },
            Eylem::PilTara => self.istek = Some("tara".to_string()),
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
            Eylem::ZeminSaydam | Eylem::YaziSaydam => {}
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
            Eylem::HizliRenk(c) => {
                self.renk_koy(c);
                let (t, sa, _) = rgb_hsv(c);
                if sa > 0.02 {
                    self.ton = t;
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
        }
        self.guncelle(ayar);
    }

    /// Panoda gosterilecek ogelerin sirasi (arama varsa suzulmus).
    fn pano_gorunen(&self) -> Vec<usize> {
        let sorgu = self.pano_ara.as_deref().unwrap_or("").to_lowercase();
        (0..self.pano.ogeler.len())
            .filter(|&i| sorgu.is_empty() || self.pano.ogeler[i].metin.to_lowercase().contains(&sorgu))
            .collect()
    }

    /// Klavye odagi gitti: bos aramayi kapat.
    pub fn odak_gitti(&mut self) {
        // odak gittiyse tus alamayiz: arama kutusu acik kalip adayi tutmasin
        self.pano_ara = None;
    }

    /// Disaridan bir dosya adanin ustune geldi: raf sekmesini ac.
    pub fn raf_geldi(&mut self, ayar: &Ayarlar) {
        self.raf_ustunde = true;
        self.sekme = Sekme::Raf;
        self.ayar_acik = false;
        self.sekme_acildi();
        self.goster(30, ayar);
    }

    /// Dosya birakildi (yollar rafa eklenir) ya da vazgecildi.
    pub fn raf_birakildi(&mut self, yollar: Vec<std::path::PathBuf>, ayar: &Ayarlar) {
        self.raf_ustunde = false;
        if !yollar.is_empty() {
            self.raf.ekle(yollar);
        }
        self.goster(if self.raf.dosyalar.is_empty() { 1 } else { 6 }, ayar);
        if !self.anim {
            self.ciz();
        }
    }

    /// Raftan disari surukleme bitti.
    pub fn raf_cikarildi(&mut self, ayar: &Ayarlar) {
        self.raf.olmayanlari_at();
        self.goster(3, ayar);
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

    // ---------------- cizim ----------------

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
        self.hover_alanlar.borrow_mut().clear();
        let sonuc = unsafe {
            let alan = RECT { left: 0, top: 0, right: self.pg, bottom: self.py };
            if rt.BindDC(self.dc, &alan).is_err() {
                return;
            }
            rt.BeginDraw();
            rt.Clear(Some(&renk(0, 0.0)));
            self.icerik(&rt, &f);
            rt.EndDraw(None, None)
        };
        if let Err(e) = sonuc {
            gunluk(&format!("EndDraw: {e}; cizim yuzeyi yeniden kuruluyor"));
            self.rt = None;
            self.firca = None;
            self.kapak = None;
            self.logo = None;
            self.onbellek_temizle();
            return;
        }
        self.hover_imza = self.hover_alanlar.borrow().iter().map(|r| icinde(r, self.fare.0, self.fare.1)).collect();
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        unsafe {
            let _ = UpdateLayeredWindow(
                self.hwnd,
                None,
                Some(&self.konum),
                Some(&SIZE { cx: self.pg, cy: self.py }),
                Some(self.dc),
                Some(&POINT { x: 0, y: 0 }),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
        }
    }

    // --- kucuk cizim yardimcilari ---

    unsafe fn yazi(
        &self,
        rt: &ID2D1DCRenderTarget,
        f: &ID2D1SolidColorBrush,
        metin: &str,
        bicim: &IDWriteTextFormat,
        r: D2D_RECT_F,
        c: u32,
        a: f32,
    ) {
        let s = utf16(metin);
        // Beyaz ve gri yazilar kullanicinin sectigi yazi rengine ve saydamligina uyar
        let ys = self.gorunus.yazi_saydam as f32 / 100.0;
        let (c, a) = match c {
            BEYAZ => (self.gorunus.yazi_renk, a * ys),
            IKINCIL => (self.gorunus.yazi_renk, a * ys * 0.6),
            _ => (c, a),
        };
        unsafe {
            f.SetColor(&renk(c, a));
            rt.DrawText(&s, bicim, &r, f, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
        }
    }

    unsafe fn simge(&self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, s: char, bicim: &IDWriteTextFormat, r: D2D_RECT_F, c: u32, a: f32) {
        unsafe { self.yazi(rt, f, &s.to_string(), bicim, r, c, a) }
    }

    unsafe fn kutu(&self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, r: D2D_RECT_F, yaricap: f32, c: u32, a: f32) {
        unsafe {
            f.SetColor(&renk(c, a));
            rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r, radiusX: yaricap, radiusY: yaricap }, f);
        }
    }

    fn ustunde(&self, r: &D2D_RECT_F) -> bool {
        self.hover_alanlar.borrow_mut().push(*r);
        icinde(r, self.fare.0, self.fare.1)
    }

    /// Yuvarlak simge dugmesi; fare ustundeyse biraz parlar.
    unsafe fn dugme(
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
        unsafe {
            self.kutu(rt, f, r, yc, BEYAZ, if ust { 0.18 } else { 0.07 } * a);
            self.simge(rt, f, s, &self.b.dugme, r, c, a);
        }
        self.bolgeler.push((r, e));
    }

    unsafe fn cubuk(&self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, x: f32, y: f32, g: f32, k: f32, oran: f32, c: u32, a: f32) {
        unsafe {
            self.kutu(rt, f, dikdortgen(x, y, g, k), k / 2.0, BEYAZ, 0.12 * a);
            let dolu = (g * oran.clamp(0.0, 1.0)).max(k);
            self.kutu(rt, f, dikdortgen(x, y, dolu, k), k / 2.0, c, a);
        }
    }

    fn onbellek_temizle(&mut self) {
        self.kapak_firca = None;
        self.pano_bmp.clear();
        self.gecis_onb.borrow_mut().clear();
    }

    fn kapak_bitmap(&mut self, rt: &ID2D1DCRenderTarget) -> Option<ID2D1Bitmap> {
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
    fn logo_bitmap(&mut self, rt: &ID2D1DCRenderTarget) -> Option<ID2D1Bitmap> {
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
    unsafe fn kapak_ciz(&mut self, rt: &ID2D1DCRenderTarget, r: D2D_RECT_F, yaricap: f32, a: f32) -> bool {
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

    unsafe fn icerik(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush) {
        let (w, h) = self.boy;
        if w < 1.0 || h < 1.0 {
            return;
        }
        let x0 = (PEN_G - w) / 2.0;
        let isik = self.ayar_kopya.as_ref().map(|a| self.isiklar(a)).unwrap_or((false, false));
        let ek = if matches!(self.gorunum, Gorunum::Bos | Gorunum::MuzikKisa | Gorunum::SureKisa | Gorunum::Isik) { isik_ek(isik) } else { 0.0 };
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
            f.SetColor(&if bos_mu { renk(CIZGI, 0.9) } else { renk(self.gorunus.zemin_renk, self.gorunus.zemin_saydam as f32 / 100.0) });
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
                // koyu ekranda da seridin siniri belli olsun
                f.SetColor(&renk(BEYAZ, 0.12));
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
                Gorunum::Acik => self.acik_ciz(rt, f, x0, w, h, a),
                _ => {}
            }
            if ek > 0.0 {
                self.isik_noktalari(rt, f, x0 + w - ek, h / 2.0, isik, a);
            }
            if self.ayar_kopya.as_ref().is_some_and(|ay| self.mik_konusuyor(ay)) {
                // mikrofon: sag ustte koyu yesil nokta (mavi seritte secilsin diye biraz koyu)
                // acik halde sag ustteki dugmelerin (igne, disli) ustune binmesin: en ust kosede kucuk durur
                let p = if h < 40.0 { Vector2 { x: x0 + w - 13.0, y: h / 2.0 } } else { Vector2 { x: x0 + w - 8.0, y: 6.0 } };
                let hale = 0.25 + 0.15 * (self.kayan_bas.elapsed().as_secs_f32() * std::f32::consts::PI).sin().abs();
                f.SetColor(&renk(0x0b8a3e, hale * a));
                rt.FillEllipse(&D2D1_ELLIPSE { point: p, radiusX: 6.0, radiusY: 6.0 }, f);
                f.SetColor(&renk(0x0b8a3e, a));
                rt.FillEllipse(&D2D1_ELLIPSE { point: p, radiusX: 4.0, radiusY: 4.0 }, f);
            }
            rt.PopAxisAlignedClip();
        }
    }

    unsafe fn acik_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, x0: f32, w: f32, h: f32, a: f32) {
        unsafe {
            // --- ust cubuk: sekmeler, saat, sag bilgi ---
            let n = self.gorunen_sekmeler.len() as f32;
            let sg = 32.0;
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
            }
            let z = clock::simdi();
            // sekmeler cogalinca saat saga kayar
            let saat_x = (x0 + w / 2.0).max(cubuk.right + 36.0);
            let sekme_ayarli = !self.sekme_secenekleri().is_empty();
            let ses_goster = self.ses_goster_bitis.is_some_and(|b| b > Instant::now());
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
                    self.yazi(rt, f, crate::i18n::m(ad), &self.b.merkez, r, if secili { BEYAZ } else { IKINCIL }, a);
                    self.bolgeler.push((r, Eylem::GenelSayfa(genel)));
                }
            } else {
                self.yazi(rt, f, &clock::saat_yazi(&z, self.ayar_kopya.as_ref().is_some_and(|x| x.saat_12), false), &self.b.merkez_kalin, dikdortgen(saat_x - 40.0, 9.0, 80.0, 30.0), BEYAZ, a);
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
                self.bolgeler.push((r, e));
            }
            // yeni surum varsa: guncelle dugmesi
            // ayar sayfasi aciksa hap saatin/ayar dugmelerinin ustune binmesin: guncelleme orada, Genel sayfasinda
            let hap = if self.ayar_acik { None } else { crate::battery::kilit(&crate::updater::YENI).clone() };
            if let Some(v) = hap {
                let durum = crate::updater::DURUM.load(std::sync::atomic::Ordering::Relaxed);
                let metin = match durum {
                    1 => crate::i18n::m("İndiriliyor…").to_string(),
                    2 => crate::i18n::m("Güncellenemedi, tekrar dene").to_string(),
                    3 => crate::i18n::m("Yeniden başlıyor…").to_string(),
                    _ => crate::i18n::f("Güncelle · {v}", &[("v", &v)]),
                };
                let gw = (self.olc(&metin, &self.b.kucuk) + 24.0).clamp(90.0, 220.0);
                let sagk = if sekme_ayarli { 118.0 } else { 82.0 };
                let r = dikdortgen(x0 + w - sagk - 10.0 - gw, 11.0, gw, 26.0);
                let ust = self.ustunde(&r) && durum != 1;
                self.kutu(rt, f, r, 9.0, if durum == 2 { KIRMIZI } else { self.vurgu() }, if ust { 0.42 } else { 0.28 } * a);
                self.yazi(rt, f, &metin, &self.b.kucuk, r, BEYAZ, a);
                if durum != 1 && durum != 3 {
                    self.bolgeler.push((r, Eylem::Guncelle));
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
                return;
            }
            if self.sekme_ayar && sekme_ayarli {
                self.sekme_ayar_ciz(rt, f, cx, cg, y0, a);
                return;
            }
            match self.sekme {
                Sekme::Muzik => self.muzik_ciz(rt, f, cx, cg, y0, alt, a),
                Sekme::Ses => self.ses_ciz(rt, f, cx, cg, y0, a),
                Sekme::Pil => self.pil_ciz(rt, f, cx, cg, y0, a),
                Sekme::Pano => self.pano_ciz(rt, f, cx, cg, y0, a),
                Sekme::Raf => self.raf_ciz(rt, f, cx, cg, y0, a),
                Sekme::Saat => self.saat_ciz(rt, f, cx, cg, y0, alt, a),
                Sekme::Hava => self.hava_ciz(rt, f, cx, cg, y0, alt, a),
                Sekme::Sistem => self.sistem_ciz(rt, f, cx, cg, y0, alt, a),
                Sekme::Parlaklik => self.parlaklik_ciz(rt, f, cx, cg, y0, a),
            }
        }
    }

    /// Bu sekmenin ayarlari: (menu komutu, yazi). "sinir" ozel: sinir secici.
    fn sekme_secenekleri(&self) -> Vec<(&'static str, &'static str)> {
        match self.sekme {
            Sekme::Muzik => vec![("muzik", "Müzik"), ("sarki", "Şarkı değişince göster")],
            Sekme::Ses => vec![("ses_gosterge", "Ses değişince göster")],
            Sekme::Pano => {
                let mut l = vec![("pano_resim", "Panoda resimler"), ("pano_sure_ac", "Geçmişi kendiliğinden sil")];
                // sure ayari sadece ozellik aciksa gorunur
                if self.ayar_kopya.as_ref().is_some_and(|a| a.pano_sure_acik) {
                    l.push(("pano_sure_zaman", "Silme süresi"));
                }
                l
            }
            Sekme::Pil => vec![
                ("bildirim", "Pil bildirimleri"),
                ("sinir", "Düşük pil sınırı"),
                ("hatirlat", "Maç bitince şarj hatırlat"),
                ("pil_ses", "Pil uyarılarında ses çal"),
            ],
            Sekme::Sistem => vec![("ag_bildirim", "İnternet kopunca / gelince haber ver"), ("guncelleme_bildirim", "Nimbo'nun yeni sürümünü haber ver")],
            Sekme::Hava => vec![("hava_f", "Sıcaklık"), ("hava_mph", "Rüzgâr hızı")],
            Sekme::Saat => vec![("saat_12", "12 saatlik gösterim (AM/PM)"), ("saat_saniye", "Saniyeyi göster"), ("zaman_oyun", "Süre dolunca oyunda da göster"), ("zaman_ses", "Süre dolunca ses çal")],
            _ => Vec::new(),
        }
    }

    /// Sekme ayarlari: her satirda yazi ve sagda acik/kapali anahtari.
    unsafe fn sekme_ayar_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, cx: f32, cg: f32, y0: f32, a: f32) {
        let liste = self.sekme_secenekleri();
        match self.sekme {
            Sekme::Saat => unsafe {
                let sol = cg / 2.0 - 8.0;
                self.secenek_ciz(rt, f, cx, sol, y0 + 4.0, 34.0, liste, a);
                self.pomo_ayar_ciz(rt, f, cx + sol + 16.0, cg - sol - 16.0, y0 + 4.0, a);
            },
            Sekme::Hava => unsafe { self.hava_ayar_ciz(rt, f, cx, cg, y0 + 4.0, a) },
            _ => unsafe { self.secenek_ciz(rt, f, cx, cg, y0 + 4.0, 34.0, liste, a) },
        }
    }

    /// Pomodoro ayarlari: her satirda  « ‹ deger › »  dugmeleri.
    unsafe fn pomo_ayar_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, cx: f32, cg: f32, y0: f32, a: f32) {
        let Some(ay) = self.ayar_kopya.clone() else { return };
        let satirlar: [(&'static str, &'static str, u32, i32); 4] = [
            ("pomo_calisma", "Pomodoro çalışma (dk)", ay.pomo_calisma, 5),
            ("pomo_mola", "Pomodoro mola (dk)", ay.pomo_mola, 5),
            ("pomo_uzun", "Pomodoro uzun mola (dk)", ay.pomo_uzun, 5),
            ("pomo_tur", "Pomodoro tur sayısı", ay.pomo_tur as u32, 0),
        ];
        unsafe {
            for (i, (k, ad, v, buyuk)) in satirlar.into_iter().enumerate() {
                let y = y0 + i as f32 * 34.0;
                self.yazi(rt, f, crate::i18n::m(ad), &self.b.kucuk, dikdortgen(cx, y, cg - 150.0, 30.0), BEYAZ, a);
                let bx = cx + cg - 148.0;
                let dugmeler: [(f32, &str, i32); 4] = [(0.0, "«", -buyuk), (30.0, "‹", -1), (88.0, "›", 1), (118.0, "»", buyuk)];
                for (dx, ad, d) in dugmeler {
                    if d == 0 {
                        continue;
                    }
                    let r = dikdortgen(bx + dx, y + 2.0, 28.0, 26.0);
                    let ust = self.ustunde(&r);
                    self.kutu(rt, f, r, 7.0, BEYAZ, if ust { 0.16 } else { 0.07 } * a);
                    self.yazi(rt, f, ad, &self.b.merkez, r, if ust { BEYAZ } else { IKINCIL }, a);
                    self.bolgeler.push((r, Eylem::Adim(k, d)));
                }
                self.yazi(rt, f, &v.to_string(), &self.b.merkez_kalin, dikdortgen(bx + 58.0, y, 30.0, 30.0), BEYAZ, a);
            }
        }
    }

    /// Hava ayarlari: birim secimleri (yan yana iki dugme).
    unsafe fn hava_ayar_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, cx: f32, cg: f32, y0: f32, a: f32) {
        let Some(ay) = self.ayar_kopya.clone() else { return };
        let satirlar: [(&'static str, &'static str, bool, [&'static str; 2]); 2] = [
            ("hava_f", "Sıcaklık", ay.hava_f, ["°C", "°F"]),
            ("hava_mph", "Rüzgâr hızı", ay.hava_mph, ["km/sa", "mph"]),
        ];
        unsafe {
            for (i, (k, ad, ikinci, adlar)) in satirlar.into_iter().enumerate() {
                let y = y0 + 6.0 + i as f32 * 44.0;
                self.yazi(rt, f, crate::i18n::m(ad), &self.b.orta, dikdortgen(cx + 12.0, y, cg - 280.0, 32.0), BEYAZ, a);
                for (j, ad) in adlar.into_iter().enumerate() {
                    let r = dikdortgen(cx + cg - 8.0 - 2.0 * 84.0 + j as f32 * 84.0, y, 80.0, 32.0);
                    let secili = (j == 1) == ikinci;
                    let ust = self.ustunde(&r);
                    if secili {
                        self.kutu(rt, f, r, 9.0, self.vurgu(), 0.9 * a);
                    } else {
                        self.kutu(rt, f, r, 9.0, BEYAZ, if ust { 0.14 } else { 0.07 } * a);
                    }
                    self.yazi(rt, f, crate::i18n::m(ad), &self.b.merkez, r, if secili || ust { BEYAZ } else { IKINCIL }, a);
                    if !secili {
                        self.bolgeler.push((r, Eylem::Secenek(k)));
                    }
                }
            }
        }
    }

    /// Genel ayarlar: solda anahtarlar, sagda surum ve baglantilar.
    unsafe fn genel_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, cx: f32, cg: f32, y0: f32, a: f32) {
        let sol = cg / 2.0 - 8.0;
        let liste = vec![
            ("kilit_gosterge", "Caps / Num Lock göster"),
            ("oto_boyut", "Ekrana göre boyut"),
            ("kamera_isigi", "Kamera ışığı"),
            ("mik_isigi", "Mikrofon ışığı"),
            ("oyun", "Oyunda gizle"),
            ("baslangic", "Başlangıçta çalış"),
            ("rahatsiz", "Rahatsız etme"),
        ];
        unsafe {
            self.secenek_ciz(rt, f, cx, sol, y0 - 2.0, 24.0, liste, a);
            // sag sutun: surum, guncelleme denetimi, GitHub baglantisi
            let rx = cx + sol + 16.0;
            let rg = cg - sol - 16.0;
            self.yazi(rt, f, &format!("Nimbo v{}", env!("CARGO_PKG_VERSION")), &self.b.minik, dikdortgen(rx, y0, rg, 22.0), IKINCIL, a);
            let yeni = crate::battery::kilit(&crate::updater::YENI).clone();
            // arka plandaki denetim yeni surum bulduysa (dugmeye hic basilmasa da) dugme "Guncelle" olur
            let durum = match crate::updater::DENETIM.load(std::sync::atomic::Ordering::Relaxed) {
                1 => 1,
                _ if yeni.is_some() => 3,
                d => d,
            };
            let etiket = match durum {
                1 => crate::i18n::m("Denetleniyor…").to_string(),
                2 => crate::i18n::m("Nimbo güncel").to_string(),
                3 => crate::i18n::f("Güncelle · {v}", &[("v", yeni.as_deref().unwrap_or(""))]),
                4 => crate::i18n::m("Denetlenemedi").to_string(),
                _ => crate::i18n::m("Güncellemeleri denetle").to_string(),
            };
            let br = dikdortgen(rx, y0 + 26.0, rg, 30.0);
            let ust = self.ustunde(&br);
            self.kutu(rt, f, br, 8.0, BEYAZ, if ust { 0.16 } else { 0.07 } * a);
            self.simge(rt, f, S_SIFIRLA, &self.b.dugme, dikdortgen(br.left + 4.0, br.top, 26.0, 30.0), if ust || durum == 1 { BEYAZ } else { IKINCIL }, a);
            self.yazi(rt, f, &etiket, &self.b.kucuk, dikdortgen(br.left + 34.0, br.top, rg - 40.0, 30.0), if ust || durum == 1 { BEYAZ } else { IKINCIL }, a);
            if durum == 3 {
                // yeni surum bulunduysa ayni dugme kurar
                self.bolgeler.push((br, Eylem::Guncelle));
            } else if durum != 1 {
                self.bolgeler.push((br, Eylem::Denetle));
            }
            let gr = dikdortgen(rx, y0 + 62.0, rg, 30.0);
            let ust = self.ustunde(&gr);
            self.kutu(rt, f, gr, 8.0, BEYAZ, if ust { 0.16 } else { 0.07 } * a);
            self.simge(rt, f, S_BULUT, &self.b.dugme, dikdortgen(gr.left + 4.0, gr.top, 26.0, 30.0), if ust { BEYAZ } else { IKINCIL }, a);
            self.yazi(rt, f, crate::i18n::m("GitHub sayfası"), &self.b.kucuk, dikdortgen(gr.left + 34.0, gr.top, rg - 40.0, 30.0), if ust { BEYAZ } else { IKINCIL }, a);
            self.bolgeler.push((gr, Eylem::GithubAc));
        }
    }

    /// Acik/kapali anahtarli ayar satirlari.
    unsafe fn secenek_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, cx: f32, cg: f32, y0: f32, aralik: f32, liste: Vec<(&'static str, &'static str)>, a: f32) {
        let Some(ay) = self.ayar_kopya.clone() else { return };
        unsafe {
            for (i, (k, ad)) in liste.into_iter().enumerate() {
                let y = y0 + i as f32 * aralik;
                // satirlar sikisik dizildiyse (aralik < 30) kutu ve anahtar buna gore kisalir
                let sh = aralik.min(30.0);
                let dy = (sh - 30.0) / 2.0;
                let satir = dikdortgen(cx, y, cg, sh);
                if k == "pano_sure_zaman" {
                    self.yazi(rt, f, crate::i18n::m(ad), &self.b.orta, dikdortgen(cx + 12.0, y, cg - 280.0, 30.0), BEYAZ, a);
                    let v = ay.pano_sure_dk;
                    let gruplar: [(&'static str, String, f32); 2] = [
                        ("pano_saat", crate::i18n::f("{n} sa", &[("n", &(v / 60).to_string())]), cg - 8.0 - 250.0),
                        ("pano_dak", crate::i18n::f("{n} dk", &[("n", &(v % 60).to_string())]), cg - 8.0 - 124.0),
                    ];
                    for (kimlik, yz, dx) in gruplar {
                        let bx = cx + dx;
                        for (ox, yazi, d) in [(0.0, "‹", -1), (96.0, "›", 1)] {
                            let r = dikdortgen(bx + ox, y + 2.0, 28.0, 26.0);
                            let ust = self.ustunde(&r);
                            self.kutu(rt, f, r, 7.0, BEYAZ, if ust { 0.16 } else { 0.07 } * a);
                            self.yazi(rt, f, yazi, &self.b.merkez, r, if ust { BEYAZ } else { IKINCIL }, a);
                            self.bolgeler.push((r, Eylem::Adim(kimlik, d)));
                        }
                        self.yazi(rt, f, &yz, &self.b.merkez_kalin, dikdortgen(bx + 28.0, y, 68.0, 30.0), BEYAZ, a);
                    }
                    continue;
                }
                if k == "sinir" {
                    self.yazi(rt, f, crate::i18n::m(ad), &self.b.orta, dikdortgen(cx + 12.0, y, cg - 260.0, 30.0), BEYAZ, a);
                    let n = crate::tray::SINIRLAR.len() as f32;
                    let kg = 50.0;
                    for (j, v) in crate::tray::SINIRLAR.into_iter().enumerate() {
                        let r = dikdortgen(cx + cg - 8.0 - (n - j as f32) * (kg + 4.0), y + 2.0, kg, 26.0);
                        let secili = ay.dusuk_sinir == v;
                        let ust = self.ustunde(&r);
                        if secili {
                            self.kutu(rt, f, r, 7.0, self.vurgu(), 0.9 * a);
                        } else {
                            self.kutu(rt, f, r, 7.0, BEYAZ, if ust { 0.14 } else { 0.07 } * a);
                        }
                        self.yazi(rt, f, &crate::i18n::yuzde(v), &self.b.merkez, r, if secili || ust { BEYAZ } else { IKINCIL }, a);
                        self.bolgeler.push((r, Eylem::Sinir(v)));
                    }
                    continue;
                }
                let acik = match k {
                    "muzik" => ay.muzik,
                    "sarki" => ay.sarki_degisince,
                    "bildirim" => ay.pil_bildirim,
                    "hatirlat" => ay.sarj_hatirlat,
                    "zaman_oyun" => ay.zaman_oyunda,
                    "pil_ses" => ay.pil_ses,
                    "zaman_ses" => ay.zaman_ses,
                    "ses_gosterge" => ay.ses_gostergesi,
                    "kilit_gosterge" => ay.kilit_gostergesi,
                    "oto_boyut" => ay.oto_boyut,
                    "kamera_isigi" => ay.kamera_isigi,
                    "mik_isigi" => ay.mik_isigi,
                    "oyun" => ay.oyunda_gizle,
                    "baslangic" => ay.baslangicta,
                    "rahatsiz" => ay.rahatsiz,
                    "pano_sure_ac" => ay.pano_sure_acik,
                    "pano_resim" => ay.pano_resim,
                    "ag_bildirim" => ay.ag_bildirim,
                    "guncelleme_bildirim" => ay.guncelleme_bildirim,
                    "hava_f" => ay.hava_f,
                    "hava_mph" => ay.hava_mph,
                    "saat_12" => ay.saat_12,
                    "saat_saniye" => ay.saat_saniye,
                    _ => false,
                };
                // sarki ayari muzik kapaliyken anlamsiz
                let pasif = k == "sarki" && !ay.muzik;
                let ust = self.ustunde(&satir) && !pasif;
                if ust {
                    self.kutu(rt, f, satir, 8.0, BEYAZ, 0.06 * a);
                }
                let yr = if pasif { IKINCIL } else { BEYAZ };
                self.yazi(rt, f, crate::i18n::m(ad), &self.b.orta, dikdortgen(cx + 12.0, y + dy, cg - 90.0, 30.0), yr, a);
                // anahtar
                let ar = dikdortgen(cx + cg - 52.0, y + dy + 6.0, 38.0, 20.0);
                let aa = if pasif { 0.4 * a } else { a };
                if acik {
                    self.kutu(rt, f, ar, 10.0, self.vurgu(), aa);
                } else {
                    self.kutu(rt, f, ar, 10.0, BEYAZ, 0.15 * aa);
                }
                let tx = if acik { ar.right - 17.0 } else { ar.left + 3.0 };
                self.kutu(rt, f, dikdortgen(tx, ar.top + 3.0, 14.0, 14.0), 7.0, BEYAZ, aa);
                if !pasif {
                    self.bolgeler.push((satir, Eylem::Secenek(k)));
                }
            }
        }
    }

    /// Kaydiricinin yuvarlak tutamagi
    unsafe fn tutamak(&self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, x: f32, y: f32, buyuk: bool, a: f32) {
        let rr = if buyuk { 8.0 } else { 6.5 };
        unsafe {
            f.SetColor(&renk(ZEMIN, a));
            rt.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { x, y }, radiusX: rr + 1.5, radiusY: rr + 1.5 }, f);
            f.SetColor(&renk(0xffffff, a));
            rt.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { x, y }, radiusX: rr, radiusY: rr }, f);
        }
    }

    /// Kamera (yesil) ve mikrofon (turuncu) noktalari; x sol kenar, y orta.
    unsafe fn isik_noktalari(&self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, x: f32, y: f32, isik: (bool, bool), a: f32) {
        let mut renkler = Vec::new();
        if isik.0 {
            renkler.push(YESIL);
        }
        if isik.1 {
            renkler.push(YESIL);
        }
        // yavas nefes: hale 2 sn'de bir hafifce parlar
        let t = self.kayan_bas.elapsed().as_secs_f32();
        let hale = 0.18 + 0.12 * (t * std::f32::consts::PI).sin().abs();
        for (i, c) in renkler.into_iter().enumerate() {
            let p = Vector2 { x: x + 9.0 + i as f32 * 12.0, y };
            unsafe {
                f.SetColor(&renk(c, hale * a));
                rt.FillEllipse(&D2D1_ELLIPSE { point: p, radiusX: 5.5, radiusY: 5.5 }, f);
                f.SetColor(&renk(c, a));
                rt.FillEllipse(&D2D1_ELLIPSE { point: p, radiusX: 3.5, radiusY: 3.5 }, f);
            }
        }
    }

    /// Kaydirici: cubuk, tutamak, yuzde
    unsafe fn kaydirici_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, x: f32, y: f32, g: f32, oran: f32, yuzde: u8, a: f32, e: Eylem) {
        unsafe {
            self.cubuk(rt, f, x, y + 9.0, g, 6.0, oran, self.vurgu(), a);
            let tx = x + g * oran.clamp(0.0, 1.0);
            self.kutu(rt, f, dikdortgen(tx - 7.0, y + 5.0, 14.0, 14.0), 7.0, 0xffffff, a);
            self.yazi(rt, f, &crate::i18n::yuzde(yuzde), &self.b.sag, dikdortgen(x + g + 4.0, y, 44.0, 24.0), BEYAZ, a);
        }
        self.bolgeler.push((dikdortgen(x - 4.0, y - 2.0, g + 8.0, 28.0), e));
    }

    /// Dogrusal renk gecisiyle bir alani doldur.
    unsafe fn gecis(&self, rt: &ID2D1DCRenderTarget, r: D2D_RECT_F, yaricap: f32, bas: Vector2, son: Vector2, duraklar: &[(f32, D2D1_COLOR_F)]) {
        let d: Vec<D2D1_GRADIENT_STOP> = duraklar.iter().map(|&(position, color)| D2D1_GRADIENT_STOP { position, color }).collect();
        // ayni gecis (konum + renk duraklari) tekrar tekrar kurulmasin
        let mut anahtar: Vec<u32> = vec![bas.x.to_bits(), bas.y.to_bits(), son.x.to_bits(), son.y.to_bits()];
        for (p, c) in duraklar {
            anahtar.extend([p.to_bits(), c.r.to_bits(), c.g.to_bits(), c.b.to_bits(), c.a.to_bits()]);
        }
        unsafe {
            let onb = self.gecis_onb.borrow().iter().find(|(k, _)| *k == anahtar).map(|(_, b)| b.clone());
            let fb = match onb {
                Some(b) => b,
                None => {
                    let Ok(t) = rt.CreateGradientStopCollection(&d, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) else { return };
                    let ozellik = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: bas, endPoint: son };
                    let Ok(fb) = rt.CreateLinearGradientBrush(&ozellik, None, &t) else { return };
                    let mut l = self.gecis_onb.borrow_mut();
                    if l.len() >= 24 {
                        l.clear();
                    }
                    l.push((anahtar, fb.clone()));
                    fb
                }
            };
            rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r, radiusX: yaricap, radiusY: yaricap }, &fb);
        }
    }

    /// Gorunus ayarlari: solda zemin / yazi / vurgu secimi, sagda serbest renk secici.
    unsafe fn ayar_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, cx: f32, cg: f32, y0: f32, a: f32) {
        let g = self.gorunus;
        unsafe {
            // --- sol: hangi renk ---
            let hedefler = [
                (crate::i18n::m("Zemin"), g.zemin_renk, Some(g.zemin_saydam)),
                (crate::i18n::m("Yazı"), g.yazi_renk, Some(g.yazi_saydam)),
                (if g.vurgu.is_none() { crate::i18n::m("Vurgu (kapaktan)") } else { crate::i18n::m("Vurgu") }, self.vurgu(), None),
            ];
            for (i, (ad, c, yuzde)) in hedefler.into_iter().enumerate() {
                let r = dikdortgen(cx, y0 + 2.0 + i as f32 * 40.0, 156.0, 34.0);
                let secili = self.hedef_renk == i as u8;
                let ust = self.ustunde(&r);
                self.kutu(rt, f, r, 9.0, BEYAZ, if secili { 0.15 } else if ust { 0.09 } else { 0.05 } * a);
                self.yazi(rt, f, ad, &self.b.orta, dikdortgen(r.left + 12.0, r.top, 110.0, 34.0), if secili { BEYAZ } else { IKINCIL }, a);
                let alfa = yuzde.map(|y| y as f32 / 100.0).unwrap_or(1.0);
                let nr = dikdortgen(r.right - 30.0, r.top + 8.0, 18.0, 18.0);
                self.kutu(rt, f, nr, 9.0, c, alfa.max(0.35) * a);
                f.SetColor(&renk(0xffffff, 0.3 * a));
                rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: nr, radiusX: 9.0, radiusY: 9.0 }, f, 1.0, None::<&ID2D1StrokeStyle>);
                self.bolgeler.push((r, Eylem::Hedef(i as u8)));
            }

            // --- orta: renk alani + ton cubugu ---
            let renk_su_an = self.hedef_rengi();
            let (_, s_su_an, v_su_an) = rgb_hsv(renk_su_an);
            let px = cx + 172.0;
            let sv = dikdortgen(px, y0 + 2.0, 164.0, 114.0);
            self.kutu(rt, f, sv, 8.0, hsv_rgb(self.ton, 1.0, 1.0), a);
            self.gecis(rt, sv, 8.0, Vector2 { x: sv.left, y: 0.0 }, Vector2 { x: sv.right, y: 0.0 }, &[(0.0, renk(0xffffff, a)), (1.0, renk(0xffffff, 0.0))]);
            self.gecis(rt, sv, 8.0, Vector2 { x: 0.0, y: sv.top }, Vector2 { x: 0.0, y: sv.bottom }, &[(0.0, renk(0, 0.0)), (1.0, renk(0, a))]);
            let mx = sv.left + s_su_an * (sv.right - sv.left);
            let my = sv.top + (1.0 - v_su_an) * (sv.bottom - sv.top);
            f.SetColor(&renk(if v_su_an > 0.6 && s_su_an < 0.5 { 0 } else { 0xffffff }, a));
            rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: dikdortgen(mx - 6.0, my - 6.0, 12.0, 12.0), radiusX: 6.0, radiusY: 6.0 }, f, 2.0, None::<&ID2D1StrokeStyle>);
            self.bolgeler.push((sv, Eylem::Sv));

            let tr = dikdortgen(px + 174.0, y0 + 2.0, 16.0, 114.0);
            let tonlar: Vec<(f32, D2D1_COLOR_F)> = (0..=6).map(|i| (i as f32 / 6.0, renk(hsv_rgb(i as f32 * 60.0, 1.0, 1.0), a))).collect();
            self.gecis(rt, tr, 8.0, Vector2 { x: 0.0, y: tr.top }, Vector2 { x: 0.0, y: tr.bottom }, &tonlar);
            let ty = tr.top + self.ton / 360.0 * (tr.bottom - tr.top);
            f.SetColor(&renk(0xffffff, a));
            rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: dikdortgen(tr.left - 2.0, ty - 3.0, 20.0, 6.0), radiusX: 3.0, radiusY: 3.0 }, f, 2.0, None::<&ID2D1StrokeStyle>);
            self.bolgeler.push((dikdortgen(tr.left - 4.0, tr.top, 24.0, tr.bottom - tr.top), Eylem::Ton));

            // --- sag: kod, hazir renkler, saydamlik ---
            let ix = px + 204.0;
            let iw = cx + cg - ix;
            self.kutu(rt, f, dikdortgen(ix, y0 + 4.0, 20.0, 20.0), 6.0, renk_su_an, a);
            self.yazi(rt, f, &format!("#{renk_su_an:06X}"), &self.b.orta, dikdortgen(ix + 28.0, y0 + 2.0, iw - 28.0, 24.0), BEYAZ, a);
            let hazir: &[u32] = match self.hedef_renk {
                0 => &ZEMIN_RENKLERI,
                1 => &YAZI_RENKLERI,
                _ => &VURGU_RENKLERI,
            };
            for (i, &c) in hazir.iter().take(6).enumerate() {
                let r = dikdortgen(ix + i as f32 * 26.0, y0 + 34.0, 20.0, 20.0);
                let ust = self.ustunde(&r);
                self.kutu(rt, f, r, 10.0, c, a);
                f.SetColor(&renk(0xffffff, if c == renk_su_an { 0.9 } else if ust { 0.5 } else { 0.25 } * a));
                rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r, radiusX: 10.0, radiusY: 10.0 }, f, if c == renk_su_an { 2.0 } else { 1.0 }, None::<&ID2D1StrokeStyle>);
                self.bolgeler.push((r, Eylem::HizliRenk(c)));
            }
            match self.hedef_renk {
                0 | 1 => {
                    self.yazi(rt, f, crate::i18n::m("Saydamlık"), &self.b.minik, dikdortgen(ix, y0 + 64.0, iw, 18.0), IKINCIL, a);
                    let (yuzde, oran, e) = if self.hedef_renk == 0 {
                        (g.zemin_saydam, (g.zemin_saydam as f32 - 30.0) / 70.0, Eylem::ZeminSaydam)
                    } else {
                        (g.yazi_saydam, (g.yazi_saydam as f32 - 40.0) / 60.0, Eylem::YaziSaydam)
                    };
                    self.kaydirici_ciz(rt, f, ix + 6.0, y0 + 84.0, iw - 58.0, oran, yuzde, a, e);
                }
                _ => {
                    let kr = dikdortgen(ix, y0 + 70.0, 110.0, 28.0);
                    let ust = self.ustunde(&kr);
                    self.kutu(rt, f, kr, 8.0, BEYAZ, if g.vurgu.is_none() { 0.18 } else if ust { 0.12 } else { 0.06 } * a);
                    self.yazi(rt, f, crate::i18n::m("Kapaktan al"), &self.b.merkez, kr, BEYAZ, a);
                    self.bolgeler.push((kr, Eylem::Kapaktan));
                }
            }
        }
    }

    /// Ses dalgasi cubuklari. `ayna`: bantlar ortadan iki yana yayilir (genis gosterim).
    unsafe fn dalga_ciz(&self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, x: f32, ym: f32, g: f32, en_y: f32, sayi: usize, ayna: bool, a: f32) {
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
    unsafe fn dalga_ilerleme(&self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, x: f32, ym: f32, g: f32, en_y: f32, oran: f32, caliyor: bool, a: f32) {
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
    unsafe fn kayan_yazi(&self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, metin: &str, bicim: &IDWriteTextFormat, r: D2D_RECT_F, c: u32, a: f32) {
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

    /// Sehir arama: yazi kutusu ve bulunan yerler.
    unsafe fn sehir_arama_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, sorgu: &str, cx: f32, cg: f32, y0: f32, a: f32) {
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
            let liste = battery::kilit(&weather::ARAMA).1.clone();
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
    fn sehir_arama_ac(&mut self) {
        self.duzen_bitir();
        self.sehir_ara = Some(String::new());
        weather::ara("", "");
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow(self.hwnd);
            let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(self.hwnd));
        }
    }

    unsafe fn ortada_yazi(&self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, s: char, metin: &str, cx: f32, cg: f32, y0: f32, a: f32) {
        unsafe {
            self.simge(rt, f, s, &self.b.simge_buyuk, dikdortgen(cx, y0 + 30.0, cg, 40.0), IKINCIL, a);
            self.yazi(rt, f, metin, &self.b.merkez, dikdortgen(cx, y0 + 76.0, cg, 24.0), IKINCIL, a);
        }
    }

    unsafe fn muzik_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, cx: f32, cg: f32, y0: f32, alt: f32, a: f32) {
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
            // kaynak hapi (sag ust)
            let k = &self.kaynaklar[i.min(n - 1)];
            let tg = self.olc(&k.ad, &self.b.kucuk).min(96.0);
            let hr = dikdortgen(cx + cg - tg - 30.0, y0 + 4.0, tg + 26.0, 20.0);
            self.kutu(rt, f, hr, 10.0, BEYAZ, 0.09 * a);
            if k.caliyor {
                f.SetColor(&renk(self.vurgu(), a));
                rt.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { x: hr.left + 10.0, y: hr.top + 10.0 }, radiusX: 2.5, radiusY: 2.5 }, f);
            }
            self.yazi(rt, f, &k.ad, &self.b.kucuk, dikdortgen(hr.left + 17.0, hr.top, tg + 6.0, 20.0), BEYAZ, a);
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
                self.bolgeler.push((r, Eylem::KaynakYon(yon)));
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

    unsafe fn muzik_icerik(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, cx: f32, cg: f32, y0: f32, alt: f32, a: f32) {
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
            // kapak solda; yazi ve dugmeler sekmenin tam ortasinda
            let kr = dikdortgen(cx + 6.0, y0 + 4.0, 104.0, 104.0);
            self.bolgeler.push((kr, Eylem::KaynakAc));
            if !self.kapak_ciz(rt, kr, 14.0, a) {
                self.kutu(rt, f, kr, 14.0, vurgu, 0.15 * a);
                self.simge(rt, f, S_MUZIK, &self.b.simge_buyuk, kr, vurgu, a);
            }
            let mx = cx + cg / 2.0;
            let tg = cg - 2.0 * 130.0;
            self.kayan_yazi(rt, f, &s.baslik, &self.b.buyuk_orta, dikdortgen(mx - tg / 2.0, y0 + 4.0, tg, 26.0), BEYAZ, a);
            self.yazi(rt, f, &alt_yazi, &self.b.orta_merkez, dikdortgen(mx - tg / 2.0, y0 + 30.0, tg, 20.0), IKINCIL, a);
            // dugmeler
            let dy = y0 + 62.0;
            self.dugme(rt, f, dikdortgen(mx - 70.0, dy + 4.0, 36.0, 36.0), S_ONCEKI, BEYAZ, a, Eylem::Muzik(Komut::Onceki));
            let or = dikdortgen(mx - 22.0, dy, 44.0, 44.0);
            let ust = self.ustunde(&or);
            self.kutu(rt, f, or, 22.0, vurgu, if ust { 1.0 } else { 0.85 } * a);
            self.simge(rt, f, if s.caliyor { S_DURAKLAT } else { S_OYNAT }, &self.b.simge, or, ZEMIN, a);
            self.bolgeler.push((or, Eylem::Muzik(Komut::OynatDuraklat)));
            self.dugme(rt, f, dikdortgen(mx + 34.0, dy + 4.0, 36.0, 36.0), S_SONRAKI, BEYAZ, a, Eylem::Muzik(Komut::Sonraki));
            // sesi kapat / ac
            let sessiz = self.ses_durum.sessiz;
            self.dugme(rt, f, dikdortgen(mx + 90.0, dy + 4.0, 36.0, 36.0), if sessiz { S_SESSIZ } else { S_SES }, if sessiz { KIRMIZI } else { IKINCIL }, a, Eylem::Sessiz);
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

    unsafe fn ses_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, cx: f32, cg: f32, y0: f32, a: f32) {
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
                self.bolgeler.push((sr, Eylem::UygSessiz(i)));
                let kx = cx + 136.0;
                let kg = sol_g - 136.0 - 46.0;
                self.cubuk(rt, f, kx, ry + 13.0, kg, 4.0, u.seviye, if u.sessiz { IKINCIL } else { self.vurgu() }, a);
                let alan = dikdortgen(kx, ry + 2.0, kg, 26.0);
                let buyuk = matches!(self.surukle, Some((_, Eylem::UygSes(j))) if j == i) || self.ustunde(&alan);
                self.tutamak(rt, f, kx + kg * u.seviye.clamp(0.0, 1.0), ry + 15.0, buyuk, a);
                self.bolgeler.push((alan, Eylem::UygSes(i)));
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

    unsafe fn pil_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, cx: f32, cg: f32, y0: f32, a: f32) {
        // baslik: cihaz sayisi + tara dugmesi
        let taraniyor = battery::TARANIYOR.load(std::sync::atomic::Ordering::Relaxed);
        unsafe {
            let n = self.cihazlar.len();
            let baslik = if n == 0 { crate::i18n::m("Bağlı cihaz yok").to_string() } else { format!("{} · {n}", crate::i18n::m("Bağlı cihazlar")) };
            self.yazi(rt, f, &baslik, &self.b.minik, dikdortgen(cx, y0 - 2.0, 300.0, 22.0), IKINCIL, a);
            let tr = dikdortgen(cx + cg - 104.0, y0 - 2.0, 104.0, 24.0);
            let ust = self.ustunde(&tr);
            self.kutu(rt, f, tr, 8.0, BEYAZ, if ust { 0.16 } else { 0.07 } * a);
            self.simge(rt, f, S_SIFIRLA, &self.b.dugme, dikdortgen(tr.left + 2.0, tr.top, 26.0, 24.0), if ust || taraniyor { BEYAZ } else { IKINCIL }, a);
            let etiket = if taraniyor { crate::i18n::m("Taranıyor…") } else { crate::i18n::m("Cihaz tara") };
            self.yazi(rt, f, etiket, &self.b.minik, dikdortgen(tr.left + 28.0, tr.top, 76.0, 24.0), if ust || taraniyor { BEYAZ } else { IKINCIL }, a);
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
            for (i, c) in self.cihazlar.clone().iter().enumerate().skip(pbas).take(5) {
                let i = i - pbas;
                let y = y0 + 26.0 + i as f32 * 27.0;
                let simge = cihaz_simgesi(c.tur);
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
                        self.simge(rt, f, simge, &self.b.simge, dikdortgen(cx, y, 28.0, 28.0), BEYAZ, a);
                        self.yazi(rt, f, kisa_ad(c.ad), &self.b.orta, dikdortgen(cx + 40.0, y, cg - 260.0, 30.0), BEYAZ, a);
                        let bx = cx + cg - 196.0;
                        self.cubuk(rt, f, bx, y + 12.0, 130.0, 6.0, seviye as f32 / 100.0, rk, a);
                        if sarj {
                            self.simge(rt, f, S_SIMSEK, &self.b.dugme, dikdortgen(bx - 24.0, y, 18.0, 30.0), self.vurgu(), a);
                        }
                        self.yazi(rt, f, &crate::i18n::yuzde(seviye), &self.b.sag, dikdortgen(cx + cg - 50.0, y, 50.0, 30.0), BEYAZ, a);
                    }
                    Hal::Kapali { son } => {
                        self.simge(rt, f, simge, &self.b.simge, dikdortgen(cx, y, 30.0, 30.0), IKINCIL, a);
                        self.yazi(rt, f, kisa_ad(c.ad), &self.b.orta, dikdortgen(cx + 40.0, y, cg - 260.0, 30.0), IKINCIL, a);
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

    unsafe fn pano_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, cx: f32, cg: f32, y0: f32, a: f32) {
        unsafe {
            let n = self.pano.ogeler.len();
            let sabitler = self.pano.sabit_sayisi();
            if let Some(sorgu) = self.pano_ara.clone() {
                // arama kutusu baslik yerinde
                let kr = dikdortgen(cx, y0 - 4.0, cg - 36.0, 26.0);
                self.kutu(rt, f, kr, 8.0, BEYAZ, 0.16 * a);
                self.simge(rt, f, '\u{E721}', &self.b.dugme, dikdortgen(kr.left + 4.0, kr.top, 22.0, 26.0), IKINCIL, a);
                let (metin, rm) = if sorgu.is_empty() { (format!("|  {}", crate::i18n::m("Panoda ara…")), IKINCIL) } else { (format!("{sorgu}|"), BEYAZ) };
                self.yazi(rt, f, &metin, &self.b.kucuk, dikdortgen(kr.left + 30.0, kr.top, cg - 80.0, 26.0), rm, a);
                let xr = dikdortgen(cx + cg - 30.0, y0 - 4.0, 30.0, 26.0);
                let ust = self.ustunde(&xr);
                self.kutu(rt, f, xr, 8.0, BEYAZ, if ust { 0.16 } else { 0.06 } * a);
                self.simge(rt, f, '\u{E711}', &self.b.dugme, xr, if ust { BEYAZ } else { IKINCIL }, a);
                self.bolgeler.push((xr, Eylem::PanoAraKapat));
            } else {
                let baslik = if n == 0 { crate::i18n::m("Son kopyalananlar").to_string() } else { format!("{} · {n}", crate::i18n::m("Son kopyalananlar")) };
                self.yazi(rt, f, &baslik, &self.b.minik, dikdortgen(cx, y0, 300.0, 20.0), IKINCIL, a);
                if n > 0 {
                    // ara ve sabitlenmemisleri temizle
                    let ar = dikdortgen(cx + cg - 66.0, y0 - 2.0, 30.0, 24.0);
                    let sr = dikdortgen(cx + cg - 30.0, y0 - 2.0, 30.0, 24.0);
                    let onay = self.pano_sil_onay.is_some_and(|t| t.elapsed() < Duration::from_secs(3));
                    for (r, sim, e) in [(ar, '\u{E721}', Eylem::PanoAraAc), (sr, S_COP, Eylem::PanoSifirla)] {
                        let ust = self.ustunde(&r);
                        let kirmizi = onay && e == Eylem::PanoSifirla;
                        if kirmizi {
                            self.kutu(rt, f, r, 8.0, KIRMIZI, 0.85 * a);
                        } else {
                            self.kutu(rt, f, r, 8.0, BEYAZ, if ust { 0.16 } else { 0.06 } * a);
                        }
                        self.simge(rt, f, sim, &self.b.dugme, r, if ust || kirmizi { BEYAZ } else { IKINCIL }, a);
                        self.bolgeler.push((r, e));
                    }
                }
            }
            if n == 0 {
                self.ortada_yazi(rt, f, S_PANO, crate::i18n::m("Kopyaladığın yazılar burada görünür"), cx, cg, y0 + 6.0, a);
                return;
            }
            let gorunen = self.pano_gorunen();
            let m = gorunen.len();
            if m == 0 {
                self.yazi(rt, f, crate::i18n::m("Sonuç yok"), &self.b.merkez, dikdortgen(cx, y0 + 60.0, cg, 24.0), IKINCIL, a);
                return;
            }
            let arama = self.pano_ara.as_deref().is_some_and(|s| !s.is_empty());
            let bas = self.pano_kaydir.min(m.saturating_sub(5));
            for (j, &i) in gorunen.iter().skip(bas).take(5).enumerate() {
                let o = &self.pano.ogeler[i];
                let (sabit, zaman) = (o.sabit, o.zaman);
                let metin: String = o.metin.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(300).collect();
                let y = y0 + 26.0 + j as f32 * 26.0;
                let satir = dikdortgen(cx, y, cg, 24.0);
                let satir_ust = self.ustunde(&satir);
                if satir_ust {
                    self.kutu(rt, f, satir, 6.0, BEYAZ, 0.07 * a);
                }
                // sabitlenenlerle digerleri arasinda ince cizgi
                if !arama && i == sabitler && sabitler > 0 && j > 0 {
                    f.SetColor(&renk(BEYAZ, 0.08 * a));
                    rt.DrawLine(Vector2 { x: cx + 6.0, y: y - 1.0 }, Vector2 { x: cx + cg - 6.0, y: y - 1.0 }, f, 1.0, None::<&ID2D1StrokeStyle>);
                }
                let ir = dikdortgen(cx, y, 26.0, 24.0);
                let igne_ust = self.ustunde(&ir);
                self.simge(rt, f, S_IGNE, &self.b.dugme, ir, if sabit { self.vurgu() } else { IKINCIL }, if sabit || igne_ust { a } else { 0.45 * a });
                self.bolgeler.push((ir, Eylem::PanoSabitle(i)));
                let kucuk = self.pano.ogeler[i].resim.as_ref().map(|r| r.hash());
                if let Some(hs) = kucuk {
                    // resim: solda kucuk onizleme, yaninda boyutu
                    let ozellik = D2D1_BITMAP_PROPERTIES {
                        pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                        dpiX: 96.0,
                        dpiY: 96.0,
                    };
                    if !self.pano_bmp.contains_key(&hs) {
                        if self.pano_bmp.len() >= 16 {
                            self.pano_bmp.clear();
                        }
                        if let Some(px) = self.pano.ogeler[i].resim.as_ref().map(|r| &r.kucuk) {
                            if let Ok(bmp) = rt.CreateBitmap(D2D_SIZE_U { width: clipboard::KUCUK_G, height: clipboard::KUCUK_Y }, Some(px.as_ptr() as *const _), clipboard::KUCUK_G * 4, &ozellik) {
                                self.pano_bmp.insert(hs, bmp);
                            }
                        }
                    }
                    if let Some(bmp) = self.pano_bmp.get(&hs) {
                        let hedef = dikdortgen(cx + 30.0, y + 2.0, 36.0, 20.0);
                        rt.DrawBitmap(bmp, Some(&hedef), a, windows::Win32::Graphics::Direct2D::D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
                    }
                    self.yazi(rt, f, &metin, &self.b.kucuk, dikdortgen(cx + 72.0, y, cg - 174.0, 24.0), BEYAZ, a);
                } else {
                    self.yazi(rt, f, &metin, &self.b.kucuk, dikdortgen(cx + 30.0, y, cg - 132.0, 24.0), BEYAZ, a);
                }
                // sag: sabitlenmislerde ustune gelince siralama oklari, yoksa zaman / tik
                let yeni_kopya = self.pano_kopyalanan.is_some_and(|(k, t)| k == i && t.elapsed() < Duration::from_millis(1500));
                let tutulan = self.pano_surukle.is_some_and(|(k, _, t)| k == i && t);
                if tutulan {
                    self.kutu(rt, f, satir, 6.0, self.vurgu(), 0.25 * a);
                }
                if sabit && (satir_ust || tutulan) && !arama && sabitler > 1 {
                    // tutup surukle isareti
                    self.simge(rt, f, '\u{E76F}', &self.b.dugme, dikdortgen(cx + cg - 62.0, y, 30.0, 24.0), IKINCIL, a);
                } else if yeni_kopya {
                    self.yazi(rt, f, crate::i18n::m("Kopyalandı"), &self.b.minik_sag, dikdortgen(cx + cg - 112.0, y, 78.0, 24.0), self.vurgu(), a);
                } else {
                    let ne = if sabit && self.pano.ogeler[i].resim.is_some() { crate::i18n::m("oturum").to_string() } else if sabit { crate::i18n::m("sabit").to_string() } else { clipboard::ne_zaman(zaman) };
                    self.yazi(rt, f, &ne, &self.b.minik_sag, dikdortgen(cx + cg - 94.0, y, 60.0, 24.0), IKINCIL, a);
                }
                // sadece bu ogeyi sil
                let xr = dikdortgen(cx + cg - 28.0, y, 26.0, 24.0);
                let x_ust = self.ustunde(&xr);
                if x_ust {
                    self.kutu(rt, f, xr, 6.0, KIRMIZI, 0.25 * a);
                }
                self.simge(rt, f, '\u{E711}', &self.b.dugme, xr, if x_ust { BEYAZ } else { IKINCIL }, if x_ust { a } else { 0.6 * a });
                self.bolgeler.push((xr, Eylem::PanoSil(i)));
                self.bolgeler.push((dikdortgen(cx + 28.0, y, cg - 58.0, 24.0), Eylem::PanoKopyala(i)));
            }
            // kaydirma cubugu: listenin neresindeyiz
            if m > 5 {
                let (ty, tk) = (y0 + 28.0, 5.0 * 26.0 - 6.0);
                let tx = cx + cg + 7.0;
                self.kutu(rt, f, dikdortgen(tx, ty, 3.0, tk), 1.5, BEYAZ, 0.08 * a);
                let boy = (tk * 5.0 / m as f32).max(14.0);
                let yer = (tk - boy) * bas as f32 / (m - 5) as f32;
                self.kutu(rt, f, dikdortgen(tx, ty + yer, 3.0, boy), 1.5, BEYAZ, 0.45 * a);
            }
        }
    }

    unsafe fn raf_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, cx: f32, cg: f32, y0: f32, a: f32) {
        unsafe {
            let n = self.raf.dosyalar.len();
            if self.raf_ustunde {
                self.kutu(rt, f, dikdortgen(cx - 4.0, y0 - 4.0, cg + 8.0, 5.0 * 26.0 + 36.0), 12.0, self.vurgu(), 0.18 * a);
            }
            if n == 0 {
                let m = if self.raf_ustunde { "Bırak, rafa girsin" } else { "Dosyayı adanın üstüne bırak, sonra istediğin yere sürükle" };
                self.ortada_yazi(rt, f, S_RAF, crate::i18n::m(m), cx, cg, y0 + 6.0, a);
                return;
            }
            self.yazi(rt, f, &crate::i18n::f("Raf · {n}", &[("n", &n.to_string())]), &self.b.orta, dikdortgen(cx + 4.0, y0 - 2.0, cg - 80.0, 24.0), IKINCIL, a);
            let sr = dikdortgen(cx + cg - 30.0, y0 - 2.0, 30.0, 24.0);
            let ust = self.ustunde(&sr);
            self.kutu(rt, f, sr, 8.0, BEYAZ, if ust { 0.16 } else { 0.06 } * a);
            self.simge(rt, f, S_COP, &self.b.dugme, sr, if ust { BEYAZ } else { IKINCIL }, a);
            self.bolgeler.push((sr, Eylem::RafTemizle));
            for (j, yol) in self.raf.dosyalar.clone().iter().enumerate() {
                let y = y0 + 26.0 + j as f32 * 26.0;
                let satir = dikdortgen(cx, y, cg, 24.0);
                if self.ustunde(&satir) {
                    self.kutu(rt, f, satir, 6.0, BEYAZ, 0.07 * a);
                }
                self.simge(rt, f, S_DOSYA, &self.b.dugme, dikdortgen(cx, y, 28.0, 24.0), IKINCIL, a);
                let ad = yol.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| yol.to_string_lossy().to_string());
                self.yazi(rt, f, &ad, &self.b.kucuk, dikdortgen(cx + 30.0, y, cg - 140.0, 24.0), BEYAZ, a);
                let boyut = self.raf_boyut.entry(yol.clone()).or_insert_with(|| shelf::boyut_yazisi(yol)).clone();
                self.yazi(rt, f, &boyut, &self.b.minik_sag, dikdortgen(cx + cg - 104.0, y, 72.0, 24.0), IKINCIL, a);
                let xr = dikdortgen(cx + cg - 28.0, y, 26.0, 24.0);
                let x_ust = self.ustunde(&xr);
                if x_ust {
                    self.kutu(rt, f, xr, 6.0, KIRMIZI, 0.25 * a);
                }
                self.simge(rt, f, '\u{E711}', &self.b.dugme, xr, if x_ust { BEYAZ } else { IKINCIL }, if x_ust { a } else { 0.6 * a });
                self.bolgeler.push((xr, Eylem::RafSil(j)));
                self.bolgeler.push((dikdortgen(cx, y, cg - 34.0, 24.0), Eylem::RafSatir(j)));
            }
        }
    }

    unsafe fn kart(&self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, r: D2D_RECT_F, baslik: &str, a: f32) {
        unsafe {
            self.kutu(rt, f, r, 12.0, BEYAZ, 0.05 * a);
            self.yazi(rt, f, baslik, &self.b.merkez, dikdortgen(r.left, r.top + 6.0, r.right - r.left, 18.0), IKINCIL, a);
        }
    }

    unsafe fn saat_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, cx: f32, cg: f32, y0: f32, alt: f32, a: f32) {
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
                    _ => self.yazi(rt, f, &degerler[i], &self.b.dev_sol, dikdortgen(bx, ty, w2 + 20.0, 36.0), renk_d, a),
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
            self.yazi(rt, f, &clock::krono_yazi(self.krono.gecen()), &self.b.dev, dikdortgen(k2.left, k2.top + 42.0, kg, 40.0), renk_k, a);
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
                    self.yazi(rt, f, &clock::saat_yazi(&z, ay12, ay_sn), &self.b.dev, dikdortgen(k3.left, k3.top + 42.0, kg, 40.0), BEYAZ, a);
                    self.yazi(rt, f, &z.tarih, &self.b.merkez, dikdortgen(k3.left, k3.top + 88.0, kg, 20.0), IKINCIL, a);
                    self.bolgeler.push((k3, Eylem::SaatKarti));
                }
                Some((yil, ay)) => self.takvim_ciz(rt, f, k3, yil, ay, &z, a),
            }
        }
    }

    /// Aylik takvim (saat kartinin yerinde). Ay adina tiklayinca saate doner.
    unsafe fn takvim_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, k: D2D_RECT_F, yil: i32, ay: u32, bugun: &clock::Zaman, a: f32) {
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
                self.bolgeler.push((r, e));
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

    fn gok_simge(g: Gok) -> (char, u32) {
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

    unsafe fn hava_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, cx: f32, cg: f32, y0: f32, _alt: f32, a: f32) {
        if let Some(sorgu) = self.sehir_ara.clone() {
            unsafe { self.sehir_arama_ciz(rt, f, &sorgu, cx, cg, y0, a) };
            return;
        }
        let Some(hv) = self.hava.clone() else {
            let t = if self.hava_sehir.is_some() { crate::i18n::m("Hava bilgisi alınıyor…") } else { crate::i18n::m("Şehir seçmek için tıkla") };
            unsafe { self.ortada_yazi(rt, f, S_BULUT, t, cx, cg, y0, a) };
            self.bolgeler.push((dikdortgen(cx, y0, cg, 104.0), Eylem::SehirAra));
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
            let (gs, gr) = Self::gok_simge(weather::gok(hv.kod, hv.gunduz));
            let derece = format!("{}°", d(hv.sicaklik).round());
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
                &[("h", &d(hv.hissedilen).round().to_string()), ("n", &crate::i18n::yuzde(hv.nem.round())), ("r", &ruzgar.round().to_string())],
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
                self.yazi(rt, f, crate::i18n::m(ad), &self.b.merkez, r, if secili { BEYAZ } else { IKINCIL }, a);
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
                    self.yazi(rt, f, &format!("{}°", d(*d1).round()), &self.b.merkez_kalin, dikdortgen(x, y0 + 88.0, kg, 20.0), BEYAZ, a);
                    if let Some(d2) = d2 {
                        self.yazi(rt, f, &format!("{}°", d(*d2).round()), &self.b.merkez, dikdortgen(x, y0 + 108.0, kg, 18.0), IKINCIL, a);
                    }
                }
            }
        }
    }

    fn parlaklik_ayarla(&mut self, i: usize, oran: f32) {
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
    unsafe fn parlaklik_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, cx: f32, cg: f32, y0: f32, a: f32) {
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
            // mavi isik otomatigi: tiklayinca Kapali -> Gun batimi -> Saat araligi
            if mavi_mod {
                let oto = self.ayar_kopya.as_ref().map(|k| k.mavi_oto).unwrap_or(0);
                let yz = match oto {
                    0 => crate::i18n::m("Otomatik: kapalı"),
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
            }
        }
    }

    unsafe fn sistem_ciz(&mut self, rt: &ID2D1DCRenderTarget, f: &ID2D1SolidColorBrush, cx: f32, cg: f32, y0: f32, alt: f32, a: f32) {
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

/// 0xRRGGBB -> (ton 0-360, doygunluk 0-1, parlaklik 0-1)
fn rgb_hsv(c: u32) -> (f32, f32, f32) {
    let r = ((c >> 16) & 0xff) as f32 / 255.0;
    let g = ((c >> 8) & 0xff) as f32 / 255.0;
    let b = (c & 0xff) as f32 / 255.0;
    let mx = r.max(g).max(b);
    let mn = r.min(g).min(b);
    let d = mx - mn;
    let mut h = if d == 0.0 {
        0.0
    } else if mx == r {
        60.0 * (((g - b) / d) % 6.0)
    } else if mx == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    if h < 0.0 {
        h += 360.0;
    }
    (h, if mx == 0.0 { 0.0 } else { d / mx }, mx)
}

fn hsv_rgb(h: f32, s: f32, v: f32) -> u32 {
    let h = h.rem_euclid(360.0);
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match (h / 60.0) as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let to = |f: f32| (((f + m) * 255.0).round() as u32).min(255);
    (to(r) << 16) | (to(g) << 8) | to(b)
}

fn renk_yuk(y: f32) -> u32 {
    if y >= 90.0 {
        KIRMIZI
    } else if y >= 70.0 {
        SARI
    } else {
        YESIL
    }
}

impl Drop for Ada {
    fn drop(&mut self) {
        unsafe {
            if !self.dc.is_invalid() {
                SelectObject(self.dc, self.eski_bmp);
                let _ = DeleteObject(self.bmp.into());
                let _ = DeleteDC(self.dc);
            }
        }
    }
}

/// Gecis suruyor mu (kare dizisi bunu goruce durur).
static ANIM_SURUYOR: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Kalici animasyon is parcacigi: animasyon yokken uyur, baslayinca uyanir (her seferinde yeni is parcacigi acilmaz).
static ANIM_ISCI: std::sync::OnceLock<std::thread::Thread> = std::sync::OnceLock::new();

/// Gecis boyunca her ekran yenilemesinde pencereye "bir kare ciz" haberi gonderir.
/// Windows'un sayaci ~15.6 ms adimli oldugu icin saniyede 60 kareyi gecemiyordu; DwmFlush ekranin
/// bir sonraki yenilenmesini bekler. Mesaj en fazla 12.5 ms'de bir gonderilir (180 Hz ekranda
/// bos mesajlarla ana is parcacigini yormamak icin).
fn anim_kare_baslat(hwnd: HWND) {
    use std::sync::atomic::Ordering;
    let h = hwnd.0 as isize;
    let isci = ANIM_ISCI.get_or_init(|| {
        std::thread::Builder::new()
            .name("anim".into())
            .stack_size(128 * 1024)
            .spawn(move || {
                let hwnd = HWND(h as _);
                let mut son = Instant::now();
                loop {
                    if !ANIM_SURUYOR.load(Ordering::Relaxed) {
                        std::thread::park();
                        continue;
                    }
                    unsafe {
                        if windows::Win32::Graphics::Dwm::DwmFlush().is_err() {
                            std::thread::sleep(Duration::from_millis(8));
                        }
                        if ANIM_SURUYOR.load(Ordering::Relaxed) && son.elapsed() >= Duration::from_micros(12_500) {
                            son = Instant::now();
                            let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                                Some(hwnd),
                                windows::Win32::UI::WindowsAndMessaging::WM_TIMER,
                                windows::Win32::Foundation::WPARAM(ZAMAN_ANIM),
                                LPARAM(0),
                            );
                        }
                    }
                }
            })
            .expect("anim thread")
            .thread()
            .clone()
    });
    ANIM_SURUYOR.store(true, Ordering::Relaxed);
    isci.unpark();
}

/// Bostaki maskotun boyu (dp); resmin en/boy orani 204:148.
const MASKOT_BOY: (f32, f32) = (41.0, 30.0);

/// Exe'ye gomulu maskotu (icons/nimbo-mascot.png) g x y boyuna yuksek kaliteyle kucultur.
fn logo_piksel(g: u32, y: u32) -> Option<Vec<u8>> {
    use windows::Win32::Graphics::Imaging::*;
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx};
    static PNG: &[u8] = include_bytes!("../icons/nimbo-mascot.png");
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

/// Farenin ekrandaki yeri (piksel).
fn imlec() -> POINT {
    let mut p = POINT::default();
    unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p);
    }
    p
}

/// Kisa gun adi (Pzt, Sal...): takvim basligindaki kisaltmalar, Pazartesi'den baslar.
fn kisa_gun(haftagunu: u32) -> String {
    crate::i18n::kisa_gunler()[((haftagunu + 6) % 7) as usize].to_string()
}

/// Isik noktalarinin seritte kapladigi yer
fn isik_ek(isik: (bool, bool)) -> f32 {
    match isik {
        (true, true) => 30.0,
        (false, false) => 0.0,
        _ => 18.0,
    }
}
