// simgeler/koyu ve simgeler/acik klasorundeki PNG'leri exe'ye gomen bir tablo uretir.
use std::{env, fs, path::Path};

fn main() {
    let kok = env::var("CARGO_MANIFEST_DIR").unwrap();
    let mut s = String::from("pub static SIMGELER: &[(&str, &[u8])] = &[\n");
    for klasor in ["koyu", "acik"] {
        let yol = Path::new(&kok).join("simgeler").join(klasor);
        let mut adlar: Vec<String> = fs::read_dir(&yol)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|a| a.ends_with(".png"))
            .collect();
        adlar.sort();
        for a in adlar {
            let tam = yol.join(&a).to_string_lossy().replace('\\', "/");
            s += &format!("    (\"{klasor}/{a}\", include_bytes!(\"{tam}\")),\n");
        }
    }
    s += "];\n";
    let cikti = Path::new(&env::var("OUT_DIR").unwrap()).join("simgeler.rs");
    fs::write(cikti, s).unwrap();
    println!("cargo:rerun-if-changed=simgeler");
    simge_gom(&kok);
}

/// Programin simgesini (simgeler/nimbo.ico) Windows SDK'daki rc.exe ile derleyip exe'ye ekler.
/// rc.exe bulunamazsa sessizce gecer (program simgesiz derlenir).
fn simge_gom(kok: &str) {
    let rc_yol = Path::new(kok).join("simgeler").join("nimbo.rc");
    let bin = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let mut surumler: Vec<_> = match fs::read_dir(bin) {
        Ok(d) => d.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.join("x64").join("rc.exe").exists()).collect(),
        Err(_) => return,
    };
    surumler.sort();
    let Some(son) = surumler.last() else { return };
    let rc = son.join("x64").join("rc.exe");
    let res = Path::new(&env::var("OUT_DIR").unwrap()).join("nimbo.res");
    let tamam = std::process::Command::new(rc)
        .arg("/nologo")
        .arg("/fo")
        .arg(&res)
        .arg(&rc_yol)
        .current_dir(Path::new(kok).join("simgeler"))
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if tamam {
        println!("cargo:rustc-link-arg-bin=nimbo={}", res.display());
    }
}
