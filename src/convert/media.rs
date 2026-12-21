//! Ses ve video format donusturme (Windows MediaTranscoder).

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};

use windows::Foundation::{AsyncActionProgressHandler, AsyncActionWithProgressCompletedHandler, AsyncStatus};
use windows::Media::MediaProperties::{AudioEncodingQuality, MediaEncodingProfile, VideoEncodingQuality};
use windows::Media::Transcoding::{MediaTranscoder, TranscodeFailureReason};
use windows::Storage::StorageFile;
use windows::core::{HSTRING, Result};

use super::To;
use crate::i18n::m;
use crate::settings::gunluk;

const LOOK: Duration = Duration::from_millis(100);
const LIMIT: Duration = Duration::from_secs(10 * 60);
const SMALL_SIDE: f64 = 720.0;

fn profile(to: To) -> Result<MediaEncodingProfile> {
    match to {
        To::Mp3 => MediaEncodingProfile::CreateMp3(AudioEncodingQuality::High),
        To::M4a => MediaEncodingProfile::CreateM4a(AudioEncodingQuality::High),
        To::Flac => MediaEncodingProfile::CreateFlac(AudioEncodingQuality::High),
        To::Mp4 => MediaEncodingProfile::CreateMp4(VideoEncodingQuality::Auto),
        To::Mp4Small => MediaEncodingProfile::CreateMp4(VideoEncodingQuality::HD720p),
        _ => MediaEncodingProfile::CreateWav(AudioEncodingQuality::High),
    }
}

fn small_size(w: u32, h: u32) -> (u32, u32) {
    let k = (SMALL_SIDE / f64::from(w.min(h).max(1))).min(1.0);
    let even = |v: u32| ((f64::from(v) * k / 2.0).round() as u32 * 2).max(2);
    (even(w), even(h))
}

fn small_rate(rate: u32, own: (u32, u32), new: (u32, u32)) -> u32 {
    let points = |s: (u32, u32)| f64::from(s.0.max(1)) * f64::from(s.1.max(1));
    (f64::from(rate) * (points(new) / points(own)).min(1.0)) as u32
}

fn fit_small(profile: &MediaEncodingProfile, source: &StorageFile) -> Result<()> {
    let own = MediaEncodingProfile::CreateFromFileAsync(source)?.join()?.Video()?;
    let made = profile.Video()?;
    let (w, h) = (own.Width()?, own.Height()?);
    if w == 0 || h == 0 {
        return Ok(());
    }
    let new = small_size(w, h);
    made.SetWidth(new.0)?;
    made.SetHeight(new.1)?;
    let rate = small_rate(own.Bitrate()?, (w, h), new);
    if rate > 0 {
        made.SetBitrate(rate.min(made.Bitrate()?))?;
    }
    Ok(())
}

fn why(reason: TranscodeFailureReason) -> &'static str {
    match reason {
        TranscodeFailureReason::CodecNotFound => m("Windows bu dosya biçimini desteklemiyor"),
        TranscodeFailureReason::InvalidProfile => m("Bu dosya seçilen biçime dönüştürülemiyor"),
        _ => m("Bu dosya dönüştürülemedi"),
    }
}

pub fn convert(from: &Path, to_file: &Path, to: To, stop: &AtomicBool, progress: &(dyn Fn(f32) + Sync)) -> std::result::Result<(), String> {
    let done = run(from, to_file, to, stop, progress);
    done.unwrap_or_else(|e| {
        gunluk(&format!("donustur: {e}"));
        Err(m("Bu dosya dönüştürülemedi").into())
    })
}

type Outcome = std::result::Result<(), String>;

fn run(from: &Path, to_file: &Path, to: To, stop: &AtomicBool, progress: &(dyn Fn(f32) + Sync)) -> Result<Outcome> {
    let source = StorageFile::GetFileFromPathAsync(&HSTRING::from(from))?.join()?;
    let made = StorageFile::GetFileFromPathAsync(&HSTRING::from(to_file))?.join()?;
    let profile = profile(to)?;
    if to == To::Mp4Small {
        fit_small(&profile, &source)?;
    }
    let coder = MediaTranscoder::new()?;
    let ready = coder.PrepareFileTranscodeAsync(&source, &made, &profile)?.join()?;
    if !ready.CanTranscode()? {
        return Ok(Err(why(ready.FailureReason()?).into()));
    }
    let job = ready.TranscodeAsync()?;
    enum Word {
        Part(f64),
        Over(AsyncStatus),
    }
    let (say, hear) = channel();
    let over = say.clone();
    job.SetProgress(&AsyncActionProgressHandler::<f64>::new(move |_, p| {
        let _ = say.send(Word::Part(p));
        Ok(())
    }))?;
    job.SetCompleted(&AsyncActionWithProgressCompletedHandler::new(move |_, s| {
        let _ = over.send(Word::Over(s));
        Ok(())
    }))?;
    let mut stopping = false;
    let began = Instant::now();
    loop {
        match hear.recv_timeout(LOOK) {
            Ok(Word::Part(p)) => progress((p / 100.0).clamp(0.0, 1.0) as f32),
            Ok(Word::Over(AsyncStatus::Completed)) => return Ok(Ok(())),
            Ok(Word::Over(_)) if stopping => return Ok(Err(String::new())),
            Ok(Word::Over(_)) | Err(RecvTimeoutError::Disconnected) => {
                job.GetResults()?;
                return Ok(Err(m("Bu dosya dönüştürülemedi").into()));
            }
            Err(RecvTimeoutError::Timeout) => {
                if began.elapsed() >= LIMIT {
                    let _ = job.Cancel();
                    gunluk("donustur: zaman asimi");
                    return Ok(Err(m("Bu dosya dönüştürülemedi").into()));
                }
            }
        }
        if !stopping && stop.load(Ordering::Relaxed) {
            stopping = true;
            job.Cancel()?;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Kind, convert as convert_files};
    use super::*;

    fn wav() -> Vec<u8> {
        let data: Vec<u8> = (0..22_050u32).flat_map(|i| ((f64::from(i) * 0.06).sin() * 8_000.0).to_le_bytes16()).collect();
        let mut b = b"RIFF".to_vec();
        b.extend((36 + data.len() as u32).to_le_bytes());
        b.extend(b"WAVEfmt ");
        b.extend(16u32.to_le_bytes());
        b.extend(1u16.to_le_bytes());
        b.extend(1u16.to_le_bytes());
        b.extend(44_100u32.to_le_bytes());
        b.extend(88_200u32.to_le_bytes());
        b.extend(2u16.to_le_bytes());
        b.extend(16u16.to_le_bytes());
        b.extend(b"data");
        b.extend((data.len() as u32).to_le_bytes());
        b.extend(data);
        b
    }

    trait Bytes16 {
        fn to_le_bytes16(self) -> [u8; 2];
    }
    impl Bytes16 for f64 {
        fn to_le_bytes16(self) -> [u8; 2] {
            (self as i16).to_le_bytes()
        }
    }

    #[test]
    fn ses_tum_bicimlere_donusur() {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        let dir = std::env::temp_dir().join(format!("nb-media-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let from = dir.join("tone.wav");
        std::fs::write(&from, wav()).unwrap();
        let go = AtomicBool::new(false);
        let one = |p: &Path| vec![p.to_string_lossy().into_owned()];
        for to in [To::Mp3, To::M4a, To::Flac, To::Wav] {
            let o = convert_files(&one(&from), Kind::Sound, to, &go, &|_| {});
            assert_eq!((o.made.len(), o.why.as_str()), (1, ""), "{to:?}");
            assert!(o.made[0].ends_with(to.ending()) && std::fs::metadata(&o.made[0]).unwrap().len() > 1_000, "{to:?}");
        }
        let bad = dir.join("bad.mp3");
        std::fs::write(&bad, b"no sound here").unwrap();
        let o = convert_files(&one(&bad), Kind::Sound, To::Wav, &go, &|_| {});
        assert!(o.made.is_empty() && o.failed == one(&bad) && !o.why.is_empty());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 6);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn kucuk_video_olcekleme_orani_korur() {
        assert_eq!(small_size(1920, 1080), (1280, 720));
        assert_eq!(small_size(1080, 1920), (720, 1280));
        assert_eq!(small_size(2560, 1080), (1706, 720));
        assert_eq!(small_size(640, 360), (640, 360));
        assert_eq!(small_size(641, 361).0 % 2, 0);
        assert_eq!(small_rate(9_000_000, (1920, 1080), (1280, 720)), 4_000_000);
        assert_eq!(small_rate(1_000_000, (640, 360), (640, 360)), 1_000_000);
    }
}
