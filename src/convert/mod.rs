//! Dosya format donusturucu: resim, ses, video, PDF ve Office/LibreOffice belgeleri.
//! Orijinal dosyalar degismez; yeni dosya ayni klasorde olusturulur.

pub mod choose;
pub mod documents;
pub mod libre;
pub mod media;
pub mod office;
pub mod pages;
pub mod pdf;
pub mod picture;

use std::fs::OpenOptions;
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows::Win32::Storage::FileSystem::{MOVE_FILE_FLAGS, MoveFileExW};
use windows::core::HSTRING;

use documents::Engine;
use office::Made;
use pdf::Page;
use crate::battery::kilit;
use crate::i18n::m;
use crate::settings::gunluk;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Picture,
    Sound,
    Video,
    Document,
    Pdf,
    Sheet,
    Slides,
}

impl Kind {
    pub fn is_document(self) -> bool {
        !matches!(self, Kind::Picture | Kind::Sound | Kind::Video)
    }
}

pub const SOUND: [&str; 9] = ["mp3", "m4a", "wav", "flac", "wma", "aac", "ogg", "opus", "amr"];
pub const VIDEO: [&str; 10] = ["mp4", "mov", "mkv", "avi", "wmv", "webm", "m4v", "3gp", "mts", "mpg"];
pub const DOCUMENT: [&str; 7] = ["docx", "doc", "docm", "dotx", "rtf", "odt", "txt"];
pub const SHEET: [&str; 6] = ["xlsx", "xls", "xlsm", "xlsb", "ods", "csv"];
pub const SLIDES: [&str; 6] = ["pptx", "ppt", "pptm", "ppsx", "pps", "odp"];

pub fn endings() -> impl Iterator<Item = &'static str> {
    let of = |l: &'static [&'static str]| l.iter().copied();
    of(&picture::ENDINGS).chain(of(&SOUND)).chain(of(&VIDEO)).chain(of(&DOCUMENT)).chain(of(&SHEET)).chain(of(&SLIDES)).chain(["pdf"])
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum To {
    Png,
    Jpg,
    Pdf,
    Bmp,
    Tiff,
    Mp4,
    Mp4Small,
    Mp3,
    M4a,
    Wav,
    Flac,
    Docx,
    Rtf,
    Txt,
    Xlsx,
    Csv,
    Pptx,
}

impl To {
    pub fn label(self) -> &'static str {
        match self {
            To::Png => "PNG",
            To::Jpg => "JPG",
            To::Pdf => "PDF",
            To::Bmp => "BMP",
            To::Tiff => "TIFF",
            To::Mp4 => "MP4",
            To::Mp4Small => "MP4 720p",
            To::Mp3 => "MP3",
            To::M4a => "M4A",
            To::Wav => "WAV",
            To::Flac => "FLAC",
            To::Docx => "Word",
            To::Rtf => "RTF",
            To::Txt => m("Metin"),
            To::Xlsx => "Excel",
            To::Csv => "CSV",
            To::Pptx => "PowerPoint",
        }
    }

    pub fn ending(self) -> &'static str {
        match self {
            To::Png => "png",
            To::Jpg => "jpg",
            To::Pdf => "pdf",
            To::Bmp => "bmp",
            To::Tiff => "tiff",
            To::Mp4 | To::Mp4Small => "mp4",
            To::Mp3 => "mp3",
            To::M4a => "m4a",
            To::Wav => "wav",
            To::Flac => "flac",
            To::Docx => "docx",
            To::Rtf => "rtf",
            To::Txt => "txt",
            To::Xlsx => "xlsx",
            To::Csv => "csv",
            To::Pptx => "pptx",
        }
    }
}

pub fn ending_of(path: &str) -> String {
    Path::new(path).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

pub fn kind_of(path: &str) -> Option<Kind> {
    let e = ending_of(path);
    let e = e.as_str();
    let kinds: [(&[&str], Kind); 7] = [
        (&picture::ENDINGS, Kind::Picture),
        (&SOUND, Kind::Sound),
        (&VIDEO, Kind::Video),
        (&DOCUMENT, Kind::Document),
        (&["pdf"], Kind::Pdf),
        (&SHEET, Kind::Sheet),
        (&SLIDES, Kind::Slides),
    ];
    kinds.into_iter().find(|(all, _)| all.contains(&e)).map(|(_, k)| k)
}

pub fn together(files: &[String]) -> Option<(Kind, Vec<String>)> {
    let kind = files.iter().find_map(|f| kind_of(f))?;
    Some((kind, files.iter().filter(|f| kind_of(f) == Some(kind)).cloned().collect()))
}

pub fn offers(kind: Kind, files: &[String], engine: Option<Engine>) -> Vec<To> {
    let all: &[To] = match kind {
        Kind::Picture => &[To::Png, To::Jpg, To::Pdf, To::Tiff, To::Bmp],
        Kind::Sound => &[To::Mp3, To::M4a, To::Wav, To::Flac],
        Kind::Video => &[To::Mp4, To::Mp4Small, To::Mp3, To::Wav],
        Kind::Pdf if engine == Some(Engine::Libre) => &[To::Docx, To::Jpg, To::Png],
        Kind::Pdf if engine.is_some() => &[To::Docx, To::Txt, To::Jpg, To::Png],
        Kind::Pdf => &[To::Jpg, To::Png],
        _ if engine.is_none() => &[],
        Kind::Document => &[To::Pdf, To::Docx, To::Txt, To::Rtf, To::Jpg, To::Png],
        Kind::Sheet => &[To::Pdf, To::Xlsx, To::Csv],
        Kind::Slides => &[To::Pdf, To::Pptx, To::Jpg, To::Png],
    };
    let same = |to: To, file: &str| match ending_of(file).as_str() {
        "jpeg" | "jfif" => to == To::Jpg,
        "tif" => to == To::Tiff,
        e => to != To::Mp4Small && e == to.ending(),
    };
    all.iter().copied().filter(|to| !files.iter().all(|f| same(*to, f))).collect()
}

pub fn free_name(dir: &Path, stem: &str, ending: &str, taken: impl Fn(&Path) -> bool) -> PathBuf {
    let first = dir.join(format!("{stem}.{ending}"));
    if !taken(&first) {
        return first;
    }
    (2..).map(|n| dir.join(format!("{stem} ({n}).{ending}"))).find(|p| !taken(p)).unwrap_or(first)
}

fn until_free<T>(dir: &Path, stem: &str, ending: &str, make: impl Fn(&Path) -> io::Result<T>) -> io::Result<(PathBuf, T)> {
    const TRIES: usize = 50;
    let mut last = io::Error::from(ErrorKind::AlreadyExists);
    for _ in 0..TRIES {
        let path = free_name(dir, stem, ending, Path::exists);
        match make(&path) {
            Ok(t) => return Ok((path, t)),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => last = e,
            Err(e) => return Err(e),
        }
    }
    Err(last)
}

pub fn write_new(dir: &Path, stem: &str, ending: &str, bytes: &[u8]) -> io::Result<PathBuf> {
    let (path, mut file) = until_free(dir, stem, ending, |p| OpenOptions::new().write(true).create_new(true).open(p))?;
    file.write_all(bytes).inspect_err(|_| {
        let _ = std::fs::remove_file(&path);
    })?;
    Ok(path)
}

struct Unfinished(PathBuf);

impl Unfinished {
    fn begin(dir: &Path, name: &str) -> io::Result<Unfinished> {
        write_new(dir, name, "part", &[]).map(Unfinished)
    }

    fn finish(self, dir: &Path, stem: &str, ending: &str) -> io::Result<PathBuf> {
        let from = HSTRING::from(self.0.as_path());
        let moved = |to: &Path| unsafe { MoveFileExW(&from, &HSTRING::from(to), MOVE_FILE_FLAGS(0)) }.map_err(io::Error::from);
        until_free(dir, stem, ending, moved).map(|(path, _)| path)
    }
}

impl Drop for Unfinished {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

pub fn cannot(what: &'static str, e: impl std::fmt::Display) -> String {
    gunluk(&format!("donustur: {what}: {e}"));
    m(what).to_string()
}

const UNREADABLE: &str = "Windows bu resmi okuyamadı";

fn read(wic: &windows::Win32::Graphics::Imaging::IWICImagingFactory, file: &str) -> Result<(u32, u32, Vec<u8>), String> {
    picture::open(wic, Path::new(file)).and_then(|p| picture::pixels(wic, &p, u32::MAX)).map_err(|e| cannot(UNREADABLE, e))
}

fn picture_bytes(files: &[String], to: To, stop: &AtomicBool, progress: &dyn Fn(f32)) -> Result<Vec<u8>, String> {
    let wic = picture::factory().map_err(|e| cannot("Windows resim desteği bulunamadı", e))?;
    let format = match to {
        To::Jpg | To::Pdf => picture::Format::Jpeg,
        To::Bmp => picture::Format::Bmp,
        To::Tiff => picture::Format::Tiff,
        _ => picture::Format::Png,
    };
    let encode = |file: &String| -> Result<Page, String> {
        let (w, h, px) = read(&wic, file)?;
        let jpeg = picture::encode(&wic, w, h, &px, format).map_err(|e| cannot("Resim yazılamadı", e))?;
        Ok(Page { jpeg, size: (w, h) })
    };
    if to != To::Pdf {
        if stop.load(Ordering::Relaxed) {
            return Err(String::new());
        }
        let page = files.first().ok_or_else(|| m(UNREADABLE).to_string()).and_then(encode)?;
        if stop.load(Ordering::Relaxed) {
            return Err(String::new());
        }
        return Ok(page.jpeg);
    }
    let mut pages = Vec::new();
    for (i, f) in files.iter().enumerate() {
        if stop.load(Ordering::Relaxed) {
            return Err(String::new());
        }
        let named = |why: String| format!("{why}: {}", Path::new(f).file_name().unwrap_or_default().to_string_lossy());
        pages.push(encode(f).map_err(|e| if files.len() > 1 { named(e) } else { e })?);
        progress((i + 1) as f32 / files.len() as f32);
    }
    if stop.load(Ordering::Relaxed) {
        return Err(String::new());
    }
    Ok(pdf::write(&pages))
}

const NO_ROOM: &str = "Bu klasöre yazılamadı";

fn cleaned(name: &str) -> String {
    let ok = |c: char| !c.is_control() && !"<>:\"/\\|?*".contains(c);
    let name: String = name.chars().map(|c| if ok(c) { c } else { '_' }).collect();
    name.trim().trim_end_matches('.').to_string()
}

fn new_folder(dir: &Path, name: &str) -> io::Result<PathBuf> {
    free_folder(dir, name, |p| std::fs::create_dir(p))
}

fn free_folder(dir: &Path, name: &str, make: impl Fn(&Path) -> io::Result<()>) -> io::Result<PathBuf> {
    let names = std::iter::once(name.to_string()).chain((2..).map(|n| format!("{name} ({n})")));
    for path in names.map(|n| dir.join(n)).take(1000) {
        match make(&path) {
            Err(_) if path.exists() => {}
            done => return done.map(|()| path),
        }
    }
    Err(io::Error::from(ErrorKind::AlreadyExists))
}

fn place(made: &[Made], dir: &Path, stem: &str, ending: &str, stop: &AtomicBool) -> io::Result<PathBuf> {
    if let [(one, _)] = made {
        let part = Unfinished::begin(dir, &format!("{stem}.{ending}"))?;
        std::fs::copy(one, &part.0)?;
        return part.finish(dir, stem, ending);
    }
    let folder = new_folder(dir, &format!("{stem}.part"))?;
    let digits = made.len().to_string().len();
    let fill = || {
        for (i, (file, name)) in made.iter().enumerate() {
            if stop.load(Ordering::Relaxed) {
                return Err(io::Error::from(ErrorKind::Interrupted));
            }
            let own = if name.is_empty() { format!("{stem} {:0digits$}", i + 1) } else { format!("{stem} - {}", cleaned(name)) };
            std::fs::copy(file, free_name(&folder, &own, ending, Path::exists))?;
        }
        let from = HSTRING::from(folder.as_path());
        free_folder(dir, stem, |to| unsafe { MoveFileExW(&from, &HSTRING::from(to), MOVE_FILE_FLAGS(0)) }.map_err(io::Error::from))
    };
    fill().inspect_err(|_| {
        let _ = std::fs::remove_dir_all(&folder);
    })
}

fn make(files: &[String], kind: Kind, to: To, stop: &AtomicBool, progress: &(dyn Fn(f32) + Sync)) -> Result<String, String> {
    let first = Path::new(&files[0]);
    let (dir, stem) = first.parent().zip(first.file_stem()).ok_or(m("Dosya adı geçersiz"))?;
    let stem = stem.to_string_lossy();
    if kind.is_document() {
        let work = documents::WorkDir::new().map_err(|e| cannot("Çalışma klasörü oluşturulamadı", e))?;
        let made = documents::make(first, kind, to, &work, stop, progress)?;
        if stop.load(Ordering::Relaxed) || made.is_empty() {
            return Err(if made.is_empty() { m("Dosyadan çıktı alınamadı").into() } else { String::new() });
        }
        let placed = place(&made, dir, &stem, to.ending(), stop).map(|p| p.to_string_lossy().into_owned());
        return placed.map_err(|e| if e.kind() == ErrorKind::Interrupted { String::new() } else { cannot(NO_ROOM, e) });
    }
    if stop.load(Ordering::Relaxed) {
        return Err(String::new());
    }
    let part = Unfinished::begin(dir, &format!("{stem}.{}", to.ending())).map_err(|e| cannot(NO_ROOM, e))?;
    match kind {
        Kind::Picture => {
            let bytes = picture_bytes(files, to, stop, progress)?;
            if stop.load(Ordering::Relaxed) {
                return Err(String::new());
            }
            std::fs::write(&part.0, bytes).map_err(|e| cannot(NO_ROOM, e))?;
        }
        _ => media::convert(first, &part.0, to, stop, progress)?,
    }
    if stop.load(Ordering::Relaxed) {
        return Err(String::new());
    }
    let done = part.finish(dir, &stem, to.ending()).map_err(|e| cannot(NO_ROOM, e))?;
    Ok(done.to_string_lossy().into_owned())
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outcome {
    pub made: Vec<String>,
    pub failed: Vec<String>,
    pub why: String,
    pub stopped: bool,
}

pub fn convert(files: &[String], kind: Kind, to: To, stop: &AtomicBool, progress: &(dyn Fn(f32) + Sync)) -> Outcome {
    let jobs: Vec<&[String]> = if to == To::Pdf && kind == Kind::Picture { vec![files] } else { files.chunks(1).collect() };
    let mut out = Outcome::default();
    for (i, job) in jobs.iter().enumerate() {
        let part = |p: f32| progress((i as f32 + p) / jobs.len() as f32);
        let done = if stop.load(Ordering::Relaxed) { Err(String::new()) } else { make(job, kind, to, stop, &part) };
        match done {
            Ok(file) => out.made.push(file),
            Err(why) if why.is_empty() => {
                out.stopped = true;
                break;
            }
            Err(why) => {
                if out.failed.is_empty() {
                    out.why = why;
                }
                out.failed.push(job[0].clone());
            }
        }
        part(1.0);
    }
    out
}

#[derive(Clone, Debug)]
pub enum Olay {
    Dosyalar(Vec<String>),
    Ilerleme { is: u64, oran: f32 },
    Bitti { is: u64, sonuc: Outcome },
}

static OLAYLAR: Mutex<Vec<Olay>> = Mutex::new(Vec::new());
static RUNNING: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);

fn running() -> std::sync::MutexGuard<'static, Option<Arc<AtomicBool>>> {
    RUNNING.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn secilen_ekle(dosyalar: Vec<String>) {
    kilit(&OLAYLAR).push(Olay::Dosyalar(dosyalar));
}

pub fn olaylari_al() -> Vec<Olay> {
    std::mem::take(&mut *kilit(&OLAYLAR))
}

pub fn end() {
    const WAIT: Duration = Duration::from_secs(3);
    let since = Instant::now();
    if let Some(stop) = running().as_ref() {
        stop.store(true, Ordering::Relaxed);
    }
    while running().is_some() && since.elapsed() < WAIT {
        std::thread::sleep(Duration::from_millis(20));
    }
}

pub fn start(job: u64, files: Vec<String>, kind: Kind, to: To, haber: fn()) -> Arc<AtomicBool> {
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    *running() = Some(stop.clone());
    let spawned = std::thread::Builder::new().name("donustur".into()).stack_size(1024 * 1024).spawn(move || {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        let tell = std::sync::Mutex::new(0.0f32);
        let progress = |part: f32| {
            if let Ok(mut t) = tell.lock() {
                if part - *t >= 0.01 {
                    *t = part;
                    kilit(&OLAYLAR).push(Olay::Ilerleme { is: job, oran: part });
                    haber();
                }
            }
        };
        let sonuc = convert(&files, kind, to, &flag, &progress);
        *running() = None;
        kilit(&OLAYLAR).push(Olay::Bitti { is: job, sonuc });
        haber();
    });
    if let Err(e) = spawned {
        *running() = None;
        kilit(&OLAYLAR).push(Olay::Bitti {
            is: job,
            sonuc: Outcome { why: format!("donusturme baslatilamadi: {e}"), ..Default::default() },
        });
        haber();
    }
    stop
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn dosyalar_uzantisina_gore_ayrilir() {
        assert_eq!(kind_of("D:\\a.JPG"), Some(Kind::Picture));
        assert_eq!(kind_of("D:\\a.flac"), Some(Kind::Sound));
        assert_eq!(kind_of("D:\\a.mkv"), Some(Kind::Video));
        assert_eq!(kind_of("D:\\a.DOCX"), Some(Kind::Document));
        assert_eq!(kind_of("D:\\a.pdf"), Some(Kind::Pdf));
        assert_eq!(kind_of("D:\\a.csv"), Some(Kind::Sheet));
        assert_eq!(kind_of("D:\\a.ppt"), Some(Kind::Slides));
        assert_eq!(kind_of("D:\\a.exe"), None);
        assert!(endings().all(|e| kind_of(&format!("a.{e}")).is_some()));
        assert_eq!(kind_of("D:\\folder"), None);
    }

    #[test]
    fn karisik_listede_ilk_uygun_tur_secilir() {
        let (k, f) = together(&s(&["x.zip", "a.png", "b.mp3", "c.jpg"])).unwrap();
        assert_eq!((k, f), (Kind::Picture, s(&["a.png", "c.jpg"])));
        assert!(together(&s(&["x.zip"])).is_none());
    }

    #[test]
    fn mevcut_format_tekrar_onerilmez() {
        let offers = |k, f: &[&str]| offers(k, &s(f), Some(Engine::Office));
        assert!(!offers(Kind::Picture, &["a.jpeg"]).contains(&To::Jpg));
        assert!(offers(Kind::Picture, &["a.jpeg", "b.png"]).contains(&To::Jpg));
        assert_eq!(offers(Kind::Document, &["a.docx"]), [To::Pdf, To::Txt, To::Rtf, To::Jpg, To::Png]);
        assert!(offers(Kind::Document, &["a.doc"]).contains(&To::Docx));
        let film = offers(Kind::Video, &["a.mp4"]);
        assert!(!film.contains(&To::Mp4) && film.contains(&To::Mp4Small) && film.contains(&To::Mp3));
    }

    #[test]
    fn office_yokken_sadece_windows_yetenekleri_onerilir() {
        assert_eq!(offers(Kind::Pdf, &s(&["a.pdf"]), None), [To::Jpg, To::Png]);
        assert!(offers(Kind::Document, &s(&["a.docx"]), None).is_empty());
        assert!(!offers(Kind::Picture, &s(&["a.webp"]), None).is_empty());
        assert!(offers(Kind::Pdf, &s(&["a.pdf"]), Some(Engine::Libre)).contains(&To::Docx));
    }

    #[test]
    fn birden_fazla_cikti_kendi_klasorune_konur() {
        let dir = std::env::temp_dir().join(format!("nb-place-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("in")).unwrap();
        let go = AtomicBool::new(false);
        let made = |names: &[&str]| -> Vec<Made> {
            let file = |(i, n): (usize, &&str)| {
                let p = dir.join("in").join(format!("{i}"));
                std::fs::write(&p, [i as u8]).unwrap();
                (p, n.to_string())
            };
            names.iter().enumerate().map(file).collect()
        };
        assert_eq!(place(&made(&["Only"]), &dir, "a", "csv", &go).unwrap(), dir.join("a.csv"));
        let pages = place(&made(&[""; 10]), &dir, "a", "png", &go).unwrap();
        assert!(pages == dir.join("a") && pages.join("a 01.png").exists() && pages.join("a 10.png").exists());
        let sheets = place(&made(&["In|Out", "In\"Out"]), &dir, "a", "csv", &go).unwrap();
        assert_eq!(sheets, dir.join("a (2)"));
        assert!(sheets.join("a - In_Out.csv").exists() && sheets.join("a - In_Out (2).csv").exists());
        go.store(true, Ordering::Relaxed);
        assert!(place(&made(&["", ""]), &dir, "b", "png", &go).is_err());
        assert!(std::fs::read_dir(&dir).unwrap().flatten().all(|f| !f.file_name().to_string_lossy().starts_with('b')));
        assert!(std::fs::read_dir(&dir).unwrap().flatten().all(|f| !f.file_name().to_string_lossy().contains(".part")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn mevcut_dosyanin_ustune_yazilmaz() {
        let d = Path::new("D:\\x");
        assert_eq!(free_name(d, "a", "png", |_| false), d.join("a.png"));
        let taken = [d.join("a.png"), d.join("a (2).png")];
        assert_eq!(free_name(d, "a", "png", |p| taken.contains(&p.to_path_buf())), d.join("a (3).png"));
    }

    #[test]
    fn resimler_orijinalin_yaninda_donusturulur() {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        let dir = std::env::temp_dir().join(format!("nb-convert-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let wic = picture::factory().unwrap();
        let files: Vec<String> = ["a.png", "b.png"]
            .map(|n| {
                let p = dir.join(n);
                std::fs::write(&p, picture::encode(&wic, 2, 1, &[9, 9, 9, 255, 0, 0, 0, 0], picture::Format::Png).unwrap()).unwrap();
                p.to_string_lossy().into_owned()
            })
            .to_vec();
        let go = AtomicBool::new(false);
        let made = convert(&files, Kind::Picture, To::Jpg, &go, &|_| {}).made;
        assert_eq!(made.len(), 2);
        assert!(std::fs::read(&made[0]).unwrap().starts_with(&[0xFF, 0xD8]));
        let one = convert(&files, Kind::Picture, To::Pdf, &go, &|_| {}).made;
        assert_eq!(one.len(), 1);
        assert!(std::fs::read(&one[0]).unwrap().windows(8).any(|w| w == b"/Count 2"));
        let bad = dir.join("bad.png");
        std::fs::write(&bad, b"no picture").unwrap();
        let mixed = [files[0].clone(), bad.to_string_lossy().into_owned(), files[1].clone()];
        let o = convert(&mixed, Kind::Picture, To::Bmp, &go, &|_| {});
        assert_eq!((o.made.len(), o.failed.as_slice(), o.why.as_str()), (2, &mixed[1..2], m(UNREADABLE)));
        let o = convert(&mixed, Kind::Picture, To::Pdf, &go, &|_| {});
        assert!(o.made.is_empty() && o.why.ends_with("bad.png"));
        go.store(true, Ordering::Relaxed);
        assert_eq!(convert(&files, Kind::Picture, To::Jpg, &go, &|_| {}), Outcome { stopped: true, ..Default::default() });
        assert!(files.iter().all(|f| Path::new(f).exists()));
        let left = std::fs::read_dir(&dir).unwrap().flatten().any(|f| f.path().extension().is_some_and(|e| e == "part"));
        assert!(!left, "yarim dosya kaldi");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
