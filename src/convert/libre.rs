//! Microsoft Office olmayan bilgisayarlarda LibreOffice (--headless) ile belge donusturme.

use std::ffi::OsString;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation, SetInformationJobObject,
};
use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
use windows::Win32::System::Threading::CREATE_NO_WINDOW;
use windows::core::w;

use super::office::Made;
use super::{Kind, To, cannot};

const LOOK: Duration = Duration::from_millis(100);

fn registered() -> Option<PathBuf> {
    let mut buf = [0u16; 520];
    let mut len = size_of_val(&buf) as u32;
    let key = w!(r"SOFTWARE\LibreOffice\UNO\InstallPath");
    let r = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, key, None, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr().cast()), Some(&mut len)) };
    let n = buf.iter().position(|c| *c == 0)?;
    (r.is_ok() && n > 0).then(|| PathBuf::from(String::from_utf16_lossy(&buf[..n])))
}

fn program() -> Option<PathBuf> {
    let usual = ["ProgramFiles", "ProgramFiles(x86)"].into_iter().filter_map(std::env::var_os).map(|d| PathBuf::from(d).join(r"LibreOffice\program"));
    registered().into_iter().chain(usual).map(|d| d.join("soffice.exe")).find(|p| p.is_file())
}

pub fn can(kind: Kind) -> bool {
    matches!(kind, Kind::Document | Kind::Pdf | Kind::Sheet | Kind::Slides) && program().is_some()
}

fn format(to: To) -> &'static str {
    match to {
        To::Docx => "docx",
        To::Rtf => "rtf",
        To::Txt => "txt:Text (encoded):UTF8",
        To::Xlsx => "xlsx",
        To::Csv => "csv:Text - txt - csv (StarCalc):44,34,76,1,,0,false,true,false,false,false,-1",
        To::Pptx => "pptx",
        _ => "pdf",
    }
}

pub fn address(dir: &Path) -> String {
    let path = dir.to_string_lossy().replace('\\', "/");
    let mut out = String::from("file:///");
    for b in path.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b':' | b'-' | b'_' | b'.' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn arguments(kind: Kind, file: &Path, to: To, out: &Path, settings: &Path) -> Vec<OsString> {
    let mut a: Vec<OsString> = vec![format!("-env:UserInstallation={}", address(settings)).into()];
    a.extend(["--headless", "--norestore", "--nolockcheck"].map(OsString::from));
    if kind == Kind::Pdf {
        a.push("--infilter=writer_pdf_import".into());
    }
    a.extend(["--convert-to".into(), format(to).into(), "--outdir".into(), out.into(), file.into()]);
    a
}

struct Job(HANDLE);

impl Job {
    fn new() -> windows::core::Result<Job> {
        unsafe {
            let job = Job(CreateJobObjectW(None, None)?);
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(job.0, JobObjectExtendedLimitInformation, (&raw const limits).cast(), size_of_val(&limits) as u32)?;
            Ok(job)
        }
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

fn made(out: &Path, stem: &str) -> std::io::Result<Vec<Made>> {
    let mut all: Vec<Made> = std::fs::read_dir(out)?
        .flatten()
        .map(|f| {
            let own = f.path().file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let sheet = own.strip_prefix(stem).and_then(|s| s.strip_prefix('-')).unwrap_or_default().to_string();
            (f.path(), sheet)
        })
        .collect();
    all.sort();
    Ok(all)
}

pub fn make(kind: Kind, file: &Path, to: To, out: &Path, settings: &Path, stop: &AtomicBool, limit: Duration, wait: &dyn Fn(Duration)) -> Result<Vec<Made>, String> {
    let program = program().ok_or(crate::i18n::m("LibreOffice bulunamadı"))?;
    run(&program, kind, file, to, out, settings, stop, limit, wait)
}

#[allow(clippy::too_many_arguments)]
fn run(program: &Path, kind: Kind, file: &Path, to: To, out: &Path, settings: &Path, stop: &AtomicBool, limit: Duration, wait: &dyn Fn(Duration)) -> Result<Vec<Made>, String> {
    let says = |e: &dyn std::fmt::Display| cannot("LibreOffice bu dosyayı dönüştüremedi", e);
    let job = Job::new().map_err(|e| says(&e))?;
    let mut run = Command::new(program);
    run.args(arguments(kind, file, to, out, settings)).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0);
    let mut child = run.spawn().map_err(|e| says(&e))?;
    if let Err(e) = unsafe { AssignProcessToJobObject(job.0, HANDLE(child.as_raw_handle())) } {
        let _ = child.kill();
        return Err(says(&e));
    }
    let since = Instant::now();
    let ended = loop {
        if let Some(how) = child.try_wait().map_err(|e| says(&e))? {
            break how;
        }
        if stop.load(Ordering::Relaxed) {
            return Err(String::new());
        }
        if since.elapsed() > limit {
            return Err(crate::i18n::m("LibreOffice çok uzun sürdü").into());
        }
        wait(since.elapsed());
        std::thread::sleep(LOOK);
    };
    if !ended.success() {
        return Err(says(&ended));
    }
    let stem = file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    match made(out, &stem) {
        Ok(all) if !all.is_empty() => Ok(all),
        Ok(_) => Err(says(&"bos cikti")),
        Err(e) => Err(says(&e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn libreoffice_komut_argumanlari_dogru_kurulur() {
        let a = |kind, to| arguments(kind, Path::new(r"E:\w\a b.pdf"), to, Path::new(r"E:\w\out"), Path::new(r"E:\w\own set"));
        let pdf = a(Kind::Pdf, To::Docx);
        assert_eq!(pdf[0], "-env:UserInstallation=file:///E:/w/own%20set");
        assert!(pdf.contains(&"--infilter=writer_pdf_import".into()) && pdf.contains(&"docx".into()));
        assert_eq!(pdf.last().unwrap(), r"E:\w\a b.pdf");
        assert!(!a(Kind::Document, To::Pdf).iter().any(|x| x.to_string_lossy().starts_with("--infilter")));
    }

    #[test]
    fn her_sayfa_adi_dosyasindan_okunur() {
        let dir = std::env::temp_dir().join(format!("nb-libre-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for n in ["a-b-Prices.csv", "a-b-Old.csv"] {
            std::fs::write(dir.join(n), b"1").unwrap();
        }
        let names: Vec<String> = made(&dir, "a-b").unwrap().into_iter().map(|m| m.1).collect();
        assert_eq!(names, ["Old", "Prices"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
