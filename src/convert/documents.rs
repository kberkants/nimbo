//! PDF, Word, Excel ve PowerPoint donusum yoneticisi (kopya klasorde guvenli calisir).

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};

use super::office::Made;
use super::{Kind, To, cannot, ending_of, libre, office, pages};
use crate::i18n::m;
use crate::settings::veri_klasoru;

const LOOK: Duration = Duration::from_millis(100);
const LIMIT: Duration = Duration::from_secs(10 * 60);
const GOING: Duration = Duration::from_secs(2);
const NEARLY: f32 = 0.95;
const USUAL_SECS: f32 = 10.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Engine {
    Office,
    Libre,
}

pub fn engine(kind: Kind) -> Option<Engine> {
    if office::can(kind) {
        Some(Engine::Office)
    } else {
        libre::can(kind).then_some(Engine::Libre)
    }
}

pub struct WorkDir(PathBuf);

impl WorkDir {
    pub fn new() -> std::io::Result<WorkDir> {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let all = veri_klasoru().join("work");
        let _ = std::fs::remove_dir_all(&all);
        let dir = all.join(format!("{}-{}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed)));
        for d in ["in", "out", "pages"] {
            std::fs::create_dir_all(dir.join(d))?;
        }
        Ok(WorkDir(dir))
    }

    fn at(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for WorkDir {
    fn drop(&mut self) {
        for _ in 0..10 {
            if std::fs::remove_dir_all(&self.0).is_ok() {
                return;
            }
            std::thread::sleep(LOOK);
        }
    }
}

const BOM: &[u8] = &[0xEF, 0xBB, 0xBF];

fn needs_mark(text: &[u8]) -> bool {
    !text.starts_with(BOM) && !text.is_ascii() && std::str::from_utf8(text).is_ok()
}

fn copy_name(file: &Path) -> String {
    const LONGEST: usize = 80;
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    if name.chars().count() <= LONGEST && !name.contains(['[', ']', '%', '#']) {
        name.into_owned()
    } else {
        format!("document.{}", ending_of(&name))
    }
}

fn copy(file: &Path, dir: &Path) -> std::io::Result<PathBuf> {
    let to = dir.join(copy_name(file));
    std::fs::copy(file, &to)?;
    let mut rights = std::fs::metadata(&to)?.permissions();
    if rights.readonly() {
        #[allow(clippy::permissions_set_readonly_false)]
        rights.set_readonly(false);
        std::fs::set_permissions(&to, rights)?;
    }
    if matches!(ending_of(&to.to_string_lossy()).as_str(), "csv" | "txt") {
        let text = std::fs::read(&to)?;
        if needs_mark(&text) {
            std::fs::write(&to, [BOM, &text].concat())?;
        }
    }
    Ok(to)
}

fn locked(file: &Path) -> bool {
    const OLD_STYLE: [u8; 4] = [0xD0, 0xCF, 0x11, 0xE0];
    if !matches!(ending_of(&file.to_string_lossy()).as_str(), "docx" | "docm" | "dotx" | "xlsx" | "xlsm" | "xlsb" | "pptx" | "pptm" | "ppsx") {
        return false;
    }
    if std::fs::metadata(file).map_or(true, |m| m.len() > 64 * 1024 * 1024) {
        return false;
    }
    let mut start = [0u8; 4];
    let head = std::fs::File::open(file).and_then(|mut f| f.read_exact(&mut start));
    if head.is_err() || start != OLD_STYLE {
        return false;
    }
    let inside: Vec<u8> = "EncryptedPackage".encode_utf16().flat_map(u16::to_le_bytes).collect();
    std::fs::read(file).is_ok_and(|b| b.windows(inside.len()).any(|w| w == inside))
}

fn so_far(t: Duration) -> f32 {
    NEARLY * (1.0 - (-t.as_secs_f32() / USUAL_SECS).exp())
}

fn by_office(kind: Kind, file: &Path, to: To, out: &Path, stop: &AtomicBool, progress: &dyn Fn(f32)) -> Result<Vec<Made>, String> {
    let (pid, halt) = (Arc::new(AtomicU32::new(0)), Arc::new(AtomicBool::new(false)));
    let (tx, rx) = channel();
    let (file, out, at_work, halted) = (file.to_path_buf(), out.to_path_buf(), pid.clone(), halt.clone());
    let _ = std::thread::Builder::new().name("office".into()).stack_size(512 * 1024).spawn(move || {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        let done = office::make(kind, &file, to, &out, &at_work, &halted);
        let _ = tx.send(done.map_err(|e| e.to_string()));
    });
    let since = Instant::now();
    loop {
        let stopped = stop.load(Ordering::Relaxed);
        if stopped || since.elapsed() > LIMIT {
            halt.store(true, Ordering::Relaxed);
            office::end(pid.load(Ordering::Relaxed));
            let _ = rx.recv_timeout(GOING);
            return Err(if stopped { String::new() } else { m("Office çok uzun sürdü").into() });
        }
        match rx.recv_timeout(LOOK) {
            Ok(done) => return done.map_err(|e| cannot("Office bu dosyayı dönüştüremedi", e)),
            Err(RecvTimeoutError::Timeout) => progress(so_far(since.elapsed())),
            Err(e) => return Err(cannot("Office başlatılamadı", e)),
        }
    }
}

pub fn make(file: &Path, kind: Kind, to: To, work: &WorkDir, stop: &AtomicBool, progress: &dyn Fn(f32)) -> Result<Vec<Made>, String> {
    let own = copy(file, &work.at("in")).map_err(|e| cannot("Bu dosya okunamadı", e))?;
    if locked(&own) {
        return Err(m(pages::LOCKED).into());
    }
    let pictures = matches!(to, To::Jpg | To::Png);
    let drawn = |pdf: &Path, progress: &dyn Fn(f32)| {
        let made = pages::draw(pdf, to, &work.at("pages"), stop, progress)?;
        Ok(made.into_iter().map(|p| (p, String::new())).collect())
    };
    if kind == Kind::Pdf {
        if pictures {
            return drawn(&own, progress);
        }
        pages::check(&own)?;
    }
    let (first, share) = if pictures { (To::Pdf, 0.7) } else { (to, 1.0) };
    let part = |p: f32| progress(p * share);
    let out = work.at("out");
    let made = match engine(kind).ok_or(m("Microsoft Office veya LibreOffice gerekli"))? {
        Engine::Office => by_office(kind, &own, first, &out, stop, &part)?,
        Engine::Libre => libre::make(kind, &own, first, &out, &work.at("settings"), stop, LIMIT, &|t| part(so_far(t)))?,
    };
    if made.iter().any(|(f, _)| std::fs::metadata(f).map_or(true, |m| m.len() == 0)) {
        return Err(cannot("Dosyadan çıktı alınamadı", "dosya bos veya eksik"));
    }
    match made.first() {
        Some((pdf, _)) if pictures => drawn(pdf, &|p| progress(share + p * (1.0 - share))),
        _ => Ok(made),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf8_bom_gerektiren_metin_isaretlenir() {
        assert!(needs_mark("Türkçe,10".as_bytes()));
        assert!(!needs_mark(b"tea,10"));
        assert!(!needs_mark(&[BOM, "Türkçe".as_bytes()].concat()));
        assert!(!needs_mark(&[b'a', 0xE9, b',']));
    }

    #[test]
    fn orijinal_dosya_degismez_ve_calisma_klasoru_silinir() {
        let dir = std::env::temp_dir().join(format!("nb-doc-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("a.csv");
        std::fs::write(&file, "Türkçe,10").unwrap();
        let mut rights = std::fs::metadata(&file).unwrap().permissions();
        rights.set_readonly(true);
        std::fs::set_permissions(&file, rights.clone()).unwrap();
        let work = WorkDir::new().unwrap();
        let own = copy(&file, &work.at("in")).unwrap();
        assert!(std::fs::read(&own).unwrap().starts_with(BOM));
        assert_eq!(std::fs::read(&file).unwrap(), "Türkçe,10".as_bytes());
        let at = work.0.clone();
        drop(work);
        assert!(!at.exists());
        #[allow(clippy::permissions_set_readonly_false)]
        rights.set_readonly(false);
        std::fs::set_permissions(&file, rights).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn uzun_veya_ozel_karakterli_adlar_temizlenir() {
        assert_eq!(copy_name(Path::new(r"D:\Budget 2026.xlsx")), "Budget 2026.xlsx");
        assert_eq!(copy_name(Path::new(r"D:\a[1].xlsx")), "document.xlsx");
        assert_eq!(copy_name(Path::new(&format!(r"D:\{}.docx", "x".repeat(200)))), "document.docx");
    }

    #[test]
    fn ilerleme_egrisi_kendiliginden_sona_ulasamaz() {
        let at = |s| so_far(Duration::from_secs(s));
        assert!(at(0) < 0.01 && at(5) > 0.3 && at(5) < at(20) && at(600) <= NEARLY);
    }
}
