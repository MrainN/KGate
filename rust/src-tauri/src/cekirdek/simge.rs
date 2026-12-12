//! Uygulama simgeleri: kullanıcının kendi kurulumundan PrivateExtractIconsW ile 64 px PNG çıkarır
//! ve önbelleğe yazar.

use base64::Engine;
use sha1::{Digest, Sha1};
use std::fs;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::time::UNIX_EPOCH;

use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
};
use windows_sys::Win32::UI::Shell::ExtractIconExW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, DrawIconEx, PrivateExtractIconsW, DI_NORMAL, HICON,
};

use super::guvenlik::{baglanti_denetle, baglanti_mi, wide_null, yerel_sabit_exe, yerel_sabit_yol};
use super::bilinen_ortam_degeri;

/// Glob deseninin bir segmentini Windows kurallarına göre (büyük/küçük harf duyarsız) eşleştirir.
/// Sadece `*` ve `?` jokerdir; `[` ve `]` joker sayılmaz.
fn joker_eslesir(desen: &str, ad: &str) -> bool {
    let d: Vec<char> = desen.to_lowercase().chars().collect();
    let a: Vec<char> = ad.to_lowercase().chars().collect();
    let (mut di, mut ai) = (0usize, 0usize);
    let mut yildiz_di = None;
    let mut yildiz_ai = 0usize;

    while ai < a.len() {
        if di < d.len() && (d[di] == '?' || d[di] == a[ai]) {
            di += 1;
            ai += 1;
        } else if di < d.len() && d[di] == '*' {
            yildiz_di = Some(di);
            yildiz_ai = ai;
            di += 1;
        } else if let Some(ydi) = yildiz_di {
            di = ydi + 1;
            yildiz_ai += 1;
            ai = yildiz_ai;
        } else {
            return false;
        }
    }
    while di < d.len() && d[di] == '*' {
        di += 1;
    }
    di == d.len()
}

/// Bir desendeki `%VAR%` ortam değişkenlerini (bilinen klasörler KnownFolder API'den) açar;
/// herhangi bir değişken eksikse veya açılan yol yerel sabit sürücüde değilse dosya sistemine
/// değmeden `None` döner. Ortam değişkeninden gelen parçalar joker olarak yorumlanmaz.
fn desen_parcalari(desen: &str) -> Option<Vec<(String, bool)>> {
    let mut segments: Vec<(String, bool)> = Vec::new();
    let mut mevcut = String::new();
    let mut jokerli = false;
    let mut ham_acik = String::with_capacity(desen.len());

    let mut kalan = desen;
    while !kalan.is_empty() {
        if let Some(bas) = kalan.find('%') {
            let once = &kalan[..bas];
            ham_acik.push_str(once);
            for ch in once.chars() {
                if ch == '\\' || ch == '/' {
                    if !mevcut.is_empty() {
                        segments.push((std::mem::take(&mut mevcut), jokerli));
                        jokerli = false;
                    }
                } else {
                    if ch == '*' || ch == '?' {
                        jokerli = true;
                    }
                    mevcut.push(ch);
                }
            }
            let sonra = &kalan[bas + 1..];
            if let Some(bit) = sonra.find('%') {
                let var_ad = &sonra[..bit];
                let deger = bilinen_ortam_degeri(var_ad)?;
                ham_acik.push_str(&deger);
                for ch in deger.chars() {
                    if ch == '\\' || ch == '/' {
                        if !mevcut.is_empty() {
                            segments.push((std::mem::take(&mut mevcut), jokerli));
                            jokerli = false;
                        }
                    } else {
                        mevcut.push(ch);
                    }
                }
                kalan = &sonra[bit + 1..];
            } else {
                ham_acik.push('%');
                mevcut.push('%');
                kalan = sonra;
            }
        } else {
            ham_acik.push_str(kalan);
            for ch in kalan.chars() {
                if ch == '\\' || ch == '/' {
                    if !mevcut.is_empty() {
                        segments.push((std::mem::take(&mut mevcut), jokerli));
                        jokerli = false;
                    }
                } else {
                    if ch == '*' || ch == '?' {
                        jokerli = true;
                    }
                    mevcut.push(ch);
                }
            }
            break;
        }
    }
    if !mevcut.is_empty() {
        segments.push((mevcut, jokerli));
    }

    // Dosya sistemine değmeden önce ham genişletilmiş yolu (\\host\share, \??\, ağ sürücüsü vb.)
    // ortak yerel_sabit_yol doğrulayıcısından geçir.
    if ham_acik.starts_with('\\') || ham_acik.starts_with('/') {
        return None;
    }
    let sabit_on = segments
        .iter()
        .take_while(|(_, j)| !*j)
        .enumerate()
        .fold(PathBuf::new(), |mut acc, (idx, (p, _))| {
            if idx == 0 && p.ends_with(':') {
                acc.push(format!("{p}\\"));
            } else {
                acc.push(p);
            }
            acc
        });
    yerel_sabit_yol(&sabit_on)?;
    Some(segments)
}

fn adaylari_bul(parcalar: &[(String, bool)]) -> Vec<PathBuf> {
    if parcalar.is_empty() {
        return Vec::new();
    }
    let mut yollar = vec![PathBuf::new()];
    for (idx, (parca, jokerli)) in parcalar.iter().enumerate() {
        let mut sonraki = Vec::new();
        for temel in yollar {
            if idx == 0 && parca.ends_with(':') {
                let kok = PathBuf::from(format!("{parca}\\"));
                if yerel_sabit_yol(&kok).is_some() {
                    sonraki.push(kok);
                }
            } else if !*jokerli {
                let aday = temel.join(parca);
                if yerel_sabit_yol(&aday).is_some()
                    && baglanti_denetle(&aday).is_ok()
                    && aday.exists()
                {
                    sonraki.push(aday);
                }
            } else if yerel_sabit_yol(&temel).is_some()
                && baglanti_denetle(&temel).is_ok()
            {
                if let Ok(girdiler) = fs::read_dir(&temel) {
                    for g in girdiler.flatten() {
                        let ad = g.file_name();
                        if joker_eslesir(parca, &ad.to_string_lossy()) {
                            let yol = g.path();
                            if !baglanti_mi(&yol) && yerel_sabit_yol(&yol).is_some() {
                                sonraki.push(yol);
                            }
                        }
                    }
                }
            }
        }
        yollar = sonraki;
        if yollar.is_empty() {
            break;
        }
    }
    yollar
        .into_iter()
        .filter_map(|p| yerel_sabit_exe(&p.to_string_lossy()))
        .collect()
}

/// Ortam değişkenli, `*` jokerli desenlerden ilk eşleşen exe; bir desende birden çok sürüm varsa en yenisi.
pub fn simge_exe(desenler: &[String]) -> Option<PathBuf> {
    for desen in desenler {
        let Some(parcalar) = desen_parcalari(desen) else {
            continue;
        };
        let adaylar = adaylari_bul(&parcalar);
        if !adaylar.is_empty() {
            return adaylar.into_iter().max_by_key(|p| {
                fs::metadata(p)
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .unwrap_or_default()
            });
        }
    }
    None
}

pub fn uygulama_exe(exe: Option<&str>, simge_desenleri: &[String]) -> Option<PathBuf> {
    if let Some(yol) = exe.filter(|s| !s.is_empty()) {
        return yerel_sabit_exe(yol);
    }
    simge_exe(simge_desenleri).and_then(|p| yerel_sabit_exe(&p.to_string_lossy()))
}

/// Exe'nin kendi simgesini `boyut × boyut` PNG baytı olarak döner; olmazsa `None`.
pub fn simge_cikar(exe: &Path, boyut: u32) -> Option<Vec<u8>> {
    let w = wide_null(exe.as_os_str());
    let mut hicon: HICON = null_mut();
    let mut kimlik: u32 = 0;

    let adet = unsafe {
        PrivateExtractIconsW(
            w.as_ptr(),
            0,
            boyut as i32,
            boyut as i32,
            &mut hicon,
            &mut kimlik,
            1,
            0,
        )
    };
    if adet != 1 || hicon.is_null() {
        // Yedek: ExtractIconExW ile dene
        let mut buyuk: HICON = null_mut();
        let n = unsafe { ExtractIconExW(w.as_ptr(), 0, &mut buyuk, null_mut(), 1) };
        if n == 0 || buyuk.is_null() {
            return None;
        }
        hicon = buyuk;
    }

    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: boyut as i32,
            biHeight: -(boyut as i32), // yukarıdan aşağı
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        },
        bmiColors: [unsafe { std::mem::zeroed() }],
    };

    let hdc = unsafe { CreateCompatibleDC(null_mut()) };
    if hdc.is_null() {
        unsafe { DestroyIcon(hicon) };
        return None;
    }

    let mut bitler: *mut core::ffi::c_void = null_mut();
    let hbm = unsafe {
        CreateDIBSection(
            hdc,
            &bmi,
            DIB_RGB_COLORS,
            &mut bitler,
            null_mut(),
            0,
        )
    };
    if hbm.is_null() || bitler.is_null() {
        if !hbm.is_null() {
            unsafe { DeleteObject(hbm as _) };
        }
        unsafe {
            DeleteDC(hdc);
            DestroyIcon(hicon);
        }
        return None;
    }

    let byte_len = (boyut as usize) * (boyut as usize) * 4;
    let mut rgba = vec![0u8; byte_len];

    unsafe {
        let eski = SelectObject(hdc, hbm as _);
        DrawIconEx(
            hdc,
            0,
            0,
            hicon,
            boyut as i32,
            boyut as i32,
            0,
            null_mut(),
            DI_NORMAL,
        );
        let bgra = std::slice::from_raw_parts(bitler as *const u8, byte_len);
        for (src, dst) in bgra
            .as_chunks::<4>()
            .0
            .iter()
            .zip(rgba.as_chunks_mut::<4>().0.iter_mut())
        {
            dst[0] = src[2]; // R
            dst[1] = src[1]; // G
            dst[2] = src[0]; // B
            dst[3] = src[3]; // A
        }
        SelectObject(hdc, eski);
        DeleteObject(hbm as _);
        DeleteDC(hdc);
        DestroyIcon(hicon);
    }

    // Alfa kanalı olmayan eski simge: hepsi saydam çıktıysa opak kabul et.
    if rgba.as_chunks::<4>().0.iter().all(|px| px[3] == 0) {
        for px in rgba.as_chunks_mut::<4>().0 {
            px[3] = 255;
        }
    }

    let mut tampon = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut tampon, boyut, boyut);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(&rgba).ok()?;
    }
    let _ = null::<u8>();
    Some(tampon)
}

/// Arayüz için `data:image/png;base64,...` ya da `None`.
pub fn simge_veri(exe: Option<&Path>, klasor: &Path) -> Option<String> {
    let exe_ham = exe?.to_str()?;
    let exe_buf = yerel_sabit_exe(exe_ham)?;
    let exe = exe_buf.as_path();
    let meta = fs::metadata(exe).ok()?;
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let anahtar = format!("{}|{}|{}", exe.to_string_lossy().to_lowercase(), meta.len(), mtime);
    let ozet = Sha1::digest(anahtar.as_bytes());
    let mut hex = String::with_capacity(16);
    for b in &ozet[..8] {
        hex.push_str(&format!("{b:02x}"));
    }
    let yol = klasor.join(format!("{hex}.png"));

    if !yol.exists() {
        let png = simge_cikar(exe, 64)?;
        fs::create_dir_all(klasor).ok()?;
        let mut gecici = yol.as_os_str().to_os_string();
        gecici.push(".yeni");
        let gecici_yol = Path::new(&gecici);
        fs::write(gecici_yol, &png).ok()?;
        fs::rename(gecici_yol, &yol).ok()?;
    }

    let bayt = fs::read(&yol).ok()?;
    let b64 = base64::engine::general_purpose::STANDARD.encode(&bayt);
    Some(format!("data:image/png;base64,{b64}"))
}
