//! Nimbo'nun kendi guncelleme bildirimi: GitHub'daki son surum numarasini okur (indirme yok).

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub static ACIK: AtomicBool = AtomicBool::new(true);
/// Bulunan yeni surum ("0.1.2")
pub static YENI: Mutex<Option<String>> = Mutex::new(None);

fn sayilar(s: &str) -> Vec<u32> {
    s.trim_start_matches(['v', 'V']).split('.').map(|p| p.trim().parse().unwrap_or(0)).collect()
}

/// `etiket` su an calisan surumden yeni mi? (sadece "X.Y.Z" veya "vX.Y.Z" biciminde)
pub fn yeni_mi(etiket: &str) -> bool {
    let temiz = etiket.trim().trim_start_matches(['v', 'V']);
    let parcalar: Vec<&str> = temiz.split('.').collect();
    if parcalar.len() != 3 || parcalar.iter().any(|p| p.is_empty() || p.len() > 4 || !p.chars().all(|c| c.is_ascii_digit())) {
        return false;
    }
    sayilar(temiz) > sayilar(env!("CARGO_PKG_VERSION"))
}

/// 0 bos, 1 indiriyor, 2 hata, 3 hazir (program kapanip yenisi acilacak)
pub static DURUM: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Yeni surumu GitHub'dan indirir ve program kapaninca yerine koyup yeniden acar.
/// Sadece resmi `kberkants/nimbo` surum paketi indirilir; hata olursa mevcut program olduğu gibi kalir.
pub fn uygula(surum: String, haber: fn()) {
    let mut simdi = DURUM.load(Ordering::Relaxed);
    loop {
        if matches!(simdi, 1 | 3) {
            return;
        }
        match DURUM.compare_exchange_weak(simdi, 1, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => break,
            Err(d) => simdi = d,
        }
    }
    let _ = std::thread::Builder::new()
        .name("guncelle".into())
        .stack_size(256 * 1024)
        .spawn(move || {
            let sonuc = indir_ve_hazirla(&surum);
            match sonuc {
                Ok(()) => DURUM.store(3, Ordering::Relaxed),
                Err(e) => {
                    crate::settings::gunluk(&format!("guncelleme hatasi: {e}"));
                    DURUM.store(2, Ordering::Relaxed);
                }
            }
            haber();
        })
        .map_err(|_| DURUM.store(0, Ordering::Relaxed));
}

fn indir_ve_hazirla(surum: &str) -> Result<(), String> {
    // tam olarak "sayi.sayi.sayi" olmali (yol/betik icine karisabilecek baska bir sey olmasin)
    let parcalar: Vec<&str> = surum.split('.').collect();
    if parcalar.len() != 3 || parcalar.iter().any(|p| p.is_empty() || p.len() > 4 || !p.chars().all(|c| c.is_ascii_digit())) {
        return Err("gecersiz surum".into());
    }
    let klasor = crate::settings::veri_klasoru().join("update");
    let _ = std::fs::remove_dir_all(&klasor);
    std::fs::create_dir_all(&klasor).map_err(|e| e.to_string())?;
    let sonuc = (|| -> Result<(), String> {
        let zip = klasor.join("nimbo.zip");
        let yol = format!("/kberkants/nimbo/releases/download/v{surum}/Nimbo-{surum}-windows-x64.zip");
        let veri = crate::weather::https_indir("github.com", &yol)?;
        if veri.len() < 100_000 || &veri[..2] != b"PK" {
            return Err("indirilen dosya zip degil".into());
        }
        // ozet dosyasi (ayni surum sayfasinda "<zip adi>.sha256") ile indirilen zip karsilastirilir
        let ozet_metin = crate::weather::https_al("github.com", &format!("{yol}.sha256"))?;
        let beklenen: String = ozet_metin.split_whitespace().next().unwrap_or("").to_ascii_lowercase();
        if beklenen.len() != 64 || !beklenen.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err("ozet dosyasi gecersiz".into());
        }
        if sha256_hex(&veri) != beklenen {
            return Err("ozet uyusmuyor, paket kurulmadi".into());
        }
        std::fs::write(&zip, &veri).map_err(|e| e.to_string())?;
        let hedef = std::env::current_exe().map_err(|e| e.to_string())?;
        let betik = klasor.join("guncelle.ps1");
        let pid = std::process::id();
        let icerik = format!(
            "$ErrorActionPreference='Stop'\r\n\
try {{ Wait-Process -Id {pid} -Timeout 30 -ErrorAction SilentlyContinue }} catch {{}}\r\n\
$k = '{k}'\r\n\
Add-Type -AssemblyName System.IO.Compression.FileSystem\r\n\
$z = [System.IO.Compression.ZipFile]::OpenRead((Join-Path $k 'nimbo.zip'))\r\n\
if (@($z.Entries | Where-Object {{ $_.FullName.Split([char[]]'\\/') -contains '..' -or $_.FullName.StartsWith('/') -or $_.FullName.StartsWith('\\') -or $_.FullName.Contains(':') }}).Count -gt 0) {{ $z.Dispose(); throw 'guncelleme: arsivde dizin gecisi var' }}\r\n\
$z.Dispose()\r\n\
Expand-Archive -LiteralPath (Join-Path $k 'nimbo.zip') -DestinationPath (Join-Path $k 'ac') -Force\r\n\
$yeni = Get-ChildItem -LiteralPath (Join-Path $k 'ac') -Recurse -Filter 'nimbo.exe' | Select-Object -First 1\r\n\
$kl = Split-Path -Parent '{h}'\r\n\
$ok = $false\r\n\
if ($yeni) {{ for ($i = 0; $i -lt 10; $i++) {{ try {{ Copy-Item -LiteralPath $yeni.FullName -Destination '{h}' -Force; $ok = $true; break }} catch {{ Start-Sleep -Milliseconds 700 }} }}}}\r\n\
if (-not $ok) {{ try {{ Add-Content -LiteralPath (Join-Path $kl 'data\\nimbo.log') -Value 'guncelleme: nimbo.exe kopyalanamadi' -ErrorAction SilentlyContinue }} catch {{}} }}\r\n\
foreach ($ad in 'nimbo-temperature.exe','setup-temperature.ps1') {{ $y = Get-ChildItem -LiteralPath (Join-Path $k 'ac') -Recurse -Filter $ad | Select-Object -First 1; $e = Join-Path $kl $ad; if ($y -and (Test-Path -LiteralPath $e)) {{ try {{ Copy-Item -LiteralPath $y.FullName -Destination $e -Force -ErrorAction Stop }} catch {{}} }} }}\r\n\
Start-Process -FilePath (Join-Path $env:SystemRoot 'explorer.exe') -ArgumentList '\"{h}\"'\r\n\
Remove-Item -LiteralPath $k -Recurse -Force -ErrorAction SilentlyContinue\r\n",
            k = crate::uninstall::ps_kac(&klasor.display().to_string()),
            h = crate::uninstall::ps_kac(&hedef.display().to_string()),
        );
        std::fs::write(&betik, format!("\u{feff}{icerik}")).map_err(|e| e.to_string())?;
        use std::os::windows::process::CommandExt;
        // PATH'te onde duran sahte bir powershell.exe calismasin: tam yol
        let mut win = [0u16; 260];
        let win_uzunluk = unsafe { windows::Win32::System::SystemInformation::GetSystemWindowsDirectoryW(Some(&mut win)) } as usize;
        let win_koku = if win_uzunluk == 0 || win_uzunluk >= win.len() {
            std::path::PathBuf::from("C:\\Windows")
        } else {
            std::path::PathBuf::from(String::from_utf16_lossy(&win[..win_uzunluk]))
        };
        let ps = win_koku.join("System32\\WindowsPowerShell\\v1.0\\powershell.exe");
        std::process::Command::new(ps)
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-File"])
            .arg(&betik)
            .creation_flags(0x0800_0000)
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    })();
    if sonuc.is_err() {
        let _ = std::fs::remove_dir_all(&klasor);
    }
    sonuc
}

/// SHA-256 (kucuk dosyalar icin yeterli, disaridan kutuphane gerekmez).
pub fn sha256_hex(veri: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3,
        0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13,
        0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208,
        0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let mut m = veri.to_vec();
    m.push(0x80);
    while m.len() % 64 != 56 {
        m.push(0);
    }
    m.extend_from_slice(&((veri.len() as u64) * 8).to_be_bytes());
    for blok in m.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([blok[i * 4], blok[i * 4 + 1], blok[i * 4 + 2], blok[i * 4 + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let mut v = h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7].wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v = [t1.wrapping_add(t2), v[0], v[1], v[2], v[3].wrapping_add(t1), v[4], v[5], v[6]];
        }
        for i in 0..8 {
            h[i] = h[i].wrapping_add(v[i]);
        }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

/// Elle denetim durumu: 0 bos, 1 denetleniyor, 2 guncel, 3 yeni surum var, 4 baglanamadi
pub static DENETIM: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// GitHub'daki son surum etiketini okur; kendi surumumuzden yeniyse kaydeder. Ok(true) = yeni var.
fn son_surum_denetle() -> Result<bool, String> {
    let m = crate::weather::https_al("api.github.com", "/repos/kberkants/nimbo/releases/latest")?;
    let t = serde_json::from_str::<serde_json::Value>(&m)
        .ok()
        .and_then(|j| j["tag_name"].as_str().map(str::to_string))
        .ok_or_else(|| "surum okunamadi".to_string())?;
    if yeni_mi(&t) {
        *crate::battery::kilit(&YENI) = Some(t.trim_start_matches(['v', 'V']).to_string());
        Ok(true)
    } else {
        Ok(false)
    }
}

/// "Guncellemeleri denetle" dugmesi: arka planda bir kez bakar, sonucu DENETIM'e yazar.
pub fn denetle(haber: fn()) {
    if DENETIM.swap(1, Ordering::Relaxed) == 1 {
        return;
    }
    std::thread::Builder::new()
        .name("denetim".into())
        .stack_size(256 * 1024)
        .spawn(move || {
            let d = match son_surum_denetle() {
                Ok(true) => 3,
                Ok(false) => 2,
                Err(e) => {
                    crate::settings::gunluk(&format!("denetim hatasi: {e}"));
                    4
                }
            };
            DENETIM.store(d, Ordering::Relaxed);
            haber();
            if d != 3 {
                // "Nimbo guncel" / "Denetlenemedi" yazisi birkac saniye sonra eski haline donsun
                std::thread::sleep(std::time::Duration::from_secs(6));
                let _ = DENETIM.compare_exchange(d, 0, Ordering::Relaxed, Ordering::Relaxed);
                haber();
            }
        })
        .ok();
}

pub fn baslat(haber: fn()) {
    std::thread::Builder::new()
        .name("update".into())
        .stack_size(256 * 1024)
        .spawn(move || {
            std::thread::sleep(Duration::from_secs(45));
            loop {
                if ACIK.load(Ordering::Relaxed) {
                    if let Ok(true) = son_surum_denetle() {
                        haber();
                    }
                }
                std::thread::sleep(Duration::from_secs(6 * 3600));
            }
        })
        .ok();
}

#[cfg(test)]
mod testler {
    use super::*;
    #[test]
    fn sha256_bilinen_degerler() {
        assert_eq!(sha256_hex(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
    #[test]
    fn surum_karsilastirma() {
        assert!(yeni_mi("v99.0.0"));
        assert!(!yeni_mi("v0.0.1"));
        assert!(!yeni_mi(&format!("v{}", env!("CARGO_PKG_VERSION"))));
        assert!(sayilar("v0.10.0") > sayilar("0.9.9"));
    }
}
