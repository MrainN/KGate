//! KGate çekirdeği: arayüz içermeyen mantık (komut, ayar, motor, süreç, güvenlik, görev).

pub mod gorev;
pub mod guvenlik;
pub mod katalog;
pub mod simge;
pub mod test_baglanti;

use sha2::{Digest, Sha256};
use std::collections::VecDeque;
use std::ffi::{OsStr, OsString};
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, Read};
use std::os::windows::ffi::OsStringExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::ptr::{null, null_mut};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use windows_sys::core::GUID;
use windows_sys::Win32::Foundation::{CloseHandle, LocalFree, HANDLE, HLOCAL};
use windows_sys::Win32::Globalization::{MultiByteToWideChar, CP_OEMCP};
use windows_sys::Win32::Storage::FileSystem::{
    GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_DIRECTORY,
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ,
};
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::LibraryLoader::{
    GetModuleHandleW, GetProcAddress, SetDefaultDllDirectories, SetDllDirectoryW,
    LOAD_LIBRARY_SEARCH_SYSTEM32,
};
use windows_sys::Win32::System::SystemInformation::{GetLocalTime, GetSystemDirectoryW};
use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
use windows_sys::Win32::UI::Shell::{
    CommandLineToArgvW, FOLDERID_LocalAppData, FOLDERID_Profile, FOLDERID_ProgramData,
    FOLDERID_ProgramFiles, FOLDERID_ProgramFilesX86, FOLDERID_RoamingAppData, FOLDERID_Windows,
    IsUserAnAdmin, SHGetKnownFolderPath, KF_FLAG_DEFAULT_PATH,
};

use guvenlik::wide_null;
use katalog::{kapsam, Ayarlar, Katalog};

include!(concat!(env!("OUT_DIR"), "/lisanslar_gomulu.rs"));

pub const AD: &str = "KGate";
pub const BASLIK: &str = "KGate";
pub const SURUM: &str = env!("CARGO_PKG_VERSION");
pub const MOTOR_DOSYALARI: [&str; 3] = ["goodbyedpi.exe", "WinDivert.dll", "WinDivert64.sys"];
pub const EN_AZ_BIR: &str = "Listeden en az bir uygulama aç.";
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const MAKS_SATIR_BAYT: usize = 8192;
const OKUYUCU_BEKLEME: Duration = Duration::from_secs(1);

pub const GOMULU_MOTOR: [(&str, &[u8]); 3] = [
    (
        "goodbyedpi.exe",
        include_bytes!("../../../../motor/goodbyedpi.exe"),
    ),
    (
        "WinDivert.dll",
        include_bytes!("../../../../motor/WinDivert.dll"),
    ),
    (
        "WinDivert64.sys",
        include_bytes!("../../../../motor/WinDivert64.sys"),
    ),
];

/// Motora verilebilecek profil bayrakları. Liste dışındaki her şey reddedilir.
pub const PROFIL_BAYRAKLARI: &[&str] = &[
    "-1",
    "-2",
    "-3",
    "-4",
    "-5",
    "-6",
    "-7",
    "-8",
    "-9",
    "-a",
    "-b",
    "-e",
    "-f",
    "-k",
    "-m",
    "-n",
    "-p",
    "-q",
    "-r",
    "-s",
    "-t",
    "-w",
    "--set-ttl",
    "--auto-ttl",
    "--min-ttl",
    "--wrong-chksum",
    "--wrong-seq",
    "--native-frag",
    "--reverse-frag",
    "--max-payload",
];

#[derive(Debug, Clone)]
pub struct MotorHatasi(pub String);

impl fmt::Display for MotorHatasi {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for MotorHatasi {}

/// Sürecin DLL arama sırasını sıkılaştırır: yalnız System32 + CWD araması kapalı.
pub fn dll_arama_sikilastir() {
    let bos = [0u16];
    unsafe {
        let _ = SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32);
        let _ = SetDllDirectoryW(bos.as_ptr());
    }
}

/// Yükseltilmiş süreçte WebView2'yi dışarıdan yönlendirebilecek tüm `WEBVIEW2_*` ortam
/// değişkenlerini Tauri başlamadan önce siler.
pub fn webview2_ortam_temizle() {
    let silinecek: Vec<OsString> = std::env::vars_os()
        .map(|(k, _)| k)
        .filter(|k| k.to_string_lossy().to_ascii_uppercase().starts_with("WEBVIEW2_"))
        .collect();
    for k in silinecek {
        std::env::remove_var(k);
    }
}

pub fn yonetici_mi() -> bool {
    unsafe { IsUserAnAdmin() != 0 }
}

/// `--yonetici-yok` yalnız yönetici izni olmayan süreçte geçerlidir; yükseltilmiş süreçte yok sayılır.
pub fn gelistirme_mi_args<S: AsRef<OsStr>>(args: &[S], yonetici: bool) -> bool {
    args.iter().any(|a| a.as_ref() == OsStr::new("--yonetici-yok")) && !yonetici
}

pub fn gelistirme_mi() -> bool {
    let args: Vec<OsString> = std::env::args_os().collect();
    gelistirme_mi_args(&args, yonetici_mi())
}

/// Windows Known Folder API (`SHGetKnownFolderPath` + `KF_FLAG_DEFAULT_PATH`) ile ortam
/// değişkenlerine güvenmeden klasör yolunu çözer.
fn bilinen_klasor(rfid: &GUID) -> Option<PathBuf> {
    let mut ptr: *mut u16 = null_mut();
    let hr = unsafe { SHGetKnownFolderPath(rfid, KF_FLAG_DEFAULT_PATH as u32, null_mut(), &mut ptr) };
    if hr != 0 || ptr.is_null() {
        return None;
    }
    let yol = unsafe {
        let mut len = 0usize;
        while *ptr.add(len) != 0 {
            len += 1;
        }
        let slice = std::slice::from_raw_parts(ptr, len);
        let p = PathBuf::from(OsString::from_wide(slice));
        CoTaskMemFree(ptr as *const core::ffi::c_void);
        p
    };
    if yol.as_os_str().is_empty() {
        None
    } else {
        Some(yol)
    }
}

pub fn veri_klasoru(gelistirme: bool) -> PathBuf {
    let program_data =
        bilinen_klasor(&FOLDERID_ProgramData).unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));
    let klasor_adi = if gelistirme {
        format!("{AD}-dev")
    } else {
        AD.to_string()
    };
    program_data.join(klasor_adi)
}

pub fn yerel_uygulama_verisi() -> Option<PathBuf> {
    bilinen_klasor(&FOLDERID_LocalAppData)
}

/// 1.2.x Inno yükseltmesi sırasında NSIS kurulum kancasının yalnızca yöneticilere açık olarak
/// oluşturduğu geçiş klasörü (`C:\Windows\KGate-Gecis`). Ortam değişkenlerine güvenmez.
pub fn gecis_klasoru() -> Option<PathBuf> {
    bilinen_klasor(&FOLDERID_Windows).map(|w| w.join(format!("{AD}-Gecis")))
}

/// Bilinen Windows klasör değişkenlerini (`LOCALAPPDATA`, `ProgramFiles`, `ProgramFiles(x86)`,
/// `ProgramData`, `APPDATA`, `USERPROFILE`) ortam değişkeni yerine KnownFolder API ile çözer;
/// diğer değişkenler için `std::env::var` döner. Çağıran sonucu dosya sistemine değmeden önce
/// `yerel_sabit_yol` ile doğrulamalıdır.
pub fn bilinen_ortam_degeri(ad: &str) -> Option<String> {
    let bilinen = if ad.eq_ignore_ascii_case("LOCALAPPDATA") {
        Some(&FOLDERID_LocalAppData)
    } else if ad.eq_ignore_ascii_case("PROGRAMFILES") || ad.eq_ignore_ascii_case("PROGRAMW6432") {
        Some(&FOLDERID_ProgramFiles)
    } else if ad.eq_ignore_ascii_case("PROGRAMFILES(X86)") {
        Some(&FOLDERID_ProgramFilesX86)
    } else if ad.eq_ignore_ascii_case("PROGRAMDATA") {
        Some(&FOLDERID_ProgramData)
    } else if ad.eq_ignore_ascii_case("APPDATA") {
        Some(&FOLDERID_RoamingAppData)
    } else if ad.eq_ignore_ascii_case("USERPROFILE") {
        Some(&FOLDERID_Profile)
    } else {
        None
    };

    if let Some(rfid) = bilinen {
        return bilinen_klasor(rfid).map(|p| p.to_string_lossy().into_owned());
    }
    std::env::var(ad).ok()
}

pub fn sistem32() -> PathBuf {
    let mut tampon = [0u16; 260];
    let len = unsafe { GetSystemDirectoryW(tampon.as_mut_ptr(), tampon.len() as u32) } as usize;
    if len == 0 || len > tampon.len() {
        return PathBuf::from(r"C:\Windows\System32");
    }
    PathBuf::from(OsString::from_wide(&tampon[..len]))
}

/// Sistem ikililerini her zaman tam `System32` yolundan, kabuk olmadan çalıştırır.
pub fn calistir(program: &str, args: &[&OsStr]) -> io::Result<Output> {
    let tam_yol = sistem32().join(format!("{program}.exe"));
    Command::new(tam_yol)
        .args(args)
        .stdin(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
}

pub fn windows_64bit() -> bool {
    let mimari = std::env::var("PROCESSOR_ARCHITEW6432")
        .ok()
        .filter(|s| !s.is_empty())
        .or_else(|| std::env::var("PROCESSOR_ARCHITECTURE").ok())
        .unwrap_or_default();
    mimari.eq_ignore_ascii_case("AMD64")
}

/// Windows OEM kod sayfasındaki baytları UTF-8 metne çevirir.
pub fn oem_coz(baytlar: &[u8]) -> String {
    if baytlar.is_empty() {
        return String::new();
    }
    let Ok(bayt_len) = i32::try_from(baytlar.len()) else {
        return String::from_utf8_lossy(baytlar).into_owned();
    };
    let len = unsafe {
        MultiByteToWideChar(
            CP_OEMCP,
            0,
            baytlar.as_ptr(),
            bayt_len,
            null_mut(),
            0,
        )
    };
    if len <= 0 {
        return String::from_utf8_lossy(baytlar).into_owned();
    }
    let mut wide = vec![0u16; len as usize];
    let yazilan = unsafe {
        MultiByteToWideChar(
            CP_OEMCP,
            0,
            baytlar.as_ptr(),
            bayt_len,
            wide.as_mut_ptr(),
            len,
        )
    };
    if yazilan <= 0 {
        return String::from_utf8_lossy(baytlar).into_owned();
    }
    String::from_utf16_lossy(&wide[..yazilan as usize])
}

pub fn sha256_bytes(veri: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(veri);
    hasher.finalize().into()
}

pub fn sha256_dosya(yol: &Path) -> io::Result<[u8; 32]> {
    let mut dosya = OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(yol)?;
    let mut bilgi: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    if unsafe { GetFileInformationByHandle(dosya.as_raw_handle() as HANDLE, &mut bilgi) } == 0
        || (bilgi.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) != 0
        || (bilgi.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) != 0
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "normal dosya değil veya bağlantı",
        ));
    }
    let mut veri = Vec::new();
    dosya.read_to_end(&mut veri)?;
    Ok(sha256_bytes(&veri))
}

/// Üç motor dosyasını `FILE_SHARE_READ` paylaşım kipiyle açık tutarak SHA-256 doğrulamasından
/// süreç `"acik"` olana (veya başlatma başarısız olana) kadar yazma/silme/yeniden adlandırmayı engeller.
#[derive(Debug)]
pub struct MotorKilidi {
    pub exe: PathBuf,
    _dosyalar: Vec<File>,
}

pub enum MotorKaynagi<'a> {
    Gomulu,
    Klasor(&'a Path),
}

fn motor_kaynak_oku(kaynak: &MotorKaynagi<'_>, ad: &str) -> Result<Vec<u8>, MotorHatasi> {
    match kaynak {
        MotorKaynagi::Gomulu => GOMULU_MOTOR
            .iter()
            .find(|(isim, _)| *isim == ad)
            .map(|(_, veri)| veri.to_vec())
            .ok_or_else(|| MotorHatasi(format!("Gömülü motor dosyası eksik: {ad}"))),
        MotorKaynagi::Klasor(k) => fs::read(k.join(ad))
            .map_err(|e| MotorHatasi(format!("Kaynak motor dosyası okunamadı ({ad}): {e}"))),
    }
}

/// Motor dosyalarını hedefe çıkarır, üç dosyayı yalnız `FILE_SHARE_READ` ile açıp tutamaçlar
/// üzerinden SHA-256 doğrular ve tutamaçları `MotorKilidi` içinde açık döndürür.
pub fn motor_hazirla_ile<R>(
    kaynak: MotorKaynagi<'_>,
    hedef: &Path,
    veri_gosterim: &Path,
    mut degistir: R,
) -> Result<MotorKilidi, MotorHatasi>
where
    R: FnMut(&Path, &Path) -> io::Result<()>,
{
    fs::create_dir_all(hedef)
        .map_err(|e| MotorHatasi(format!("Motor klasörü oluşturulamadı: {e}")))?;

    let mut beklenen_ozetler: [(&str, [u8; 32]); 3] = [
        (MOTOR_DOSYALARI[0], [0; 32]),
        (MOTOR_DOSYALARI[1], [0; 32]),
        (MOTOR_DOSYALARI[2], [0; 32]),
    ];

    for (idx, ad) in MOTOR_DOSYALARI.iter().enumerate() {
        let kaynak_veri = motor_kaynak_oku(&kaynak, ad)?;
        let kaynak_ozet = sha256_bytes(&kaynak_veri);
        beklenen_ozetler[idx] = (ad, kaynak_ozet);

        let h = hedef.join(ad);
        if h.exists() && sha256_dosya(&h).ok() == Some(kaynak_ozet) {
            continue;
        }
        let mut gecici_os = h.as_os_str().to_os_string();
        gecici_os.push(".yeni");
        let gecici = PathBuf::from(gecici_os);
        let sonuc = fs::write(&gecici, &kaynak_veri).and_then(|_| degistir(&gecici, &h));
        if sonuc.is_err() {
            if gecici.exists() {
                let _ = fs::remove_file(&gecici);
            }
            return Err(MotorHatasi(format!(
                "Motor dosyası güncellenemedi ({ad} kullanımda). Çalışan GoodbyeDPI ya da benzeri programı durdurup uygulamayı yeniden aç; olmazsa bilgisayarı yeniden başlat."
            )));
        }
    }

    // Başlatmadan hemen önce son denetim: üç dosyayı yalnız FILE_SHARE_READ ile aç,
    // bu tutamaçlardan SHA-256 hesapla ve başlatma tamamlanana kadar açık tut.
    let mut acik_dosyalar = Vec::with_capacity(3);
    for (ad, kaynak_ozet) in &beklenen_ozetler {
        let h = hedef.join(ad);
        let mut dosya = OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .open(&h)
            .map_err(|_| {
                MotorHatasi(format!(
                    "Motor dosyası kilitlenemedi ({ad}). {} klasörünü silip uygulamayı yeniden aç.",
                    veri_gosterim.display()
                ))
            })?;

        let mut bilgi: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
        let gecerli_dosya = unsafe {
            GetFileInformationByHandle(dosya.as_raw_handle() as HANDLE, &mut bilgi) != 0
        } && (bilgi.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) == 0
            && (bilgi.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) == 0;
        if !gecerli_dosya {
            return Err(MotorHatasi(format!(
                "Motor dosyası doğrulanamadı ({ad}). {} klasörünü silip uygulamayı yeniden aç.",
                veri_gosterim.display()
            )));
        }

        let mut veri = Vec::new();
        if dosya.read_to_end(&mut veri).is_err() || sha256_bytes(&veri) != *kaynak_ozet {
            return Err(MotorHatasi(format!(
                "Motor dosyası doğrulanamadı ({ad}). {} klasörünü silip uygulamayı yeniden aç.",
                veri_gosterim.display()
            )));
        }
        acik_dosyalar.push(dosya);
    }

    Ok(MotorKilidi {
        exe: hedef.join(MOTOR_DOSYALARI[0]),
        _dosyalar: acik_dosyalar,
    })
}

pub fn motor_hazirla(hedef: &Path, veri_gosterim: &Path) -> Result<MotorKilidi, MotorHatasi> {
    motor_hazirla_ile(MotorKaynagi::Gomulu, hedef, veri_gosterim, |a, b| {
        fs::rename(a, b)
    })
}

pub fn lisanslar() -> Vec<(String, String)> {
    GOMULU_LISANSLAR
        .iter()
        .map(|(ad, metin)| ((*ad).to_string(), (*metin).to_string()))
        .collect()
}

/// Motor argümanları (exe hariç). Ekranda gösterilen ve çalıştırılan komut buradan çıkar.
pub fn komut_uret(
    ayarlar: &Ayarlar,
    katalog: &Katalog,
    blacklist_yolu: &Path,
) -> Result<Vec<String>, String> {
    let profil = katalog
        .profiller
        .iter()
        .find(|p| p.id == ayarlar.profil)
        .unwrap_or(&katalog.profiller[0]);
    let mut args = profil.bayraklar.clone();

    let dns = katalog
        .dns
        .iter()
        .find(|d| d.id == ayarlar.dns)
        .unwrap_or(&katalog.dns[0]);

    if let (Some(v4), Some(port)) = (&dns.v4, dns.v4_port) {
        args.push("--dns-addr".to_string());
        args.push(v4.clone());
        args.push("--dns-port".to_string());
        args.push(port.to_string());
    }
    if let (Some(v6), Some(port)) = (&dns.v6, dns.v6_port) {
        args.push("--dnsv6-addr".to_string());
        args.push(v6.clone());
        args.push("--dnsv6-port".to_string());
        args.push(port.to_string());
    }

    let (tum, _) = kapsam(ayarlar, katalog)?;
    if !tum {
        args.push("--allow-no-sni".to_string());
        args.push("--blacklist".to_string());
        args.push(blacklist_yolu.to_string_lossy().into_owned());
    }
    Ok(args)
}

/// Python `subprocess.list2cmdline` ile aynı Windows komut satırı biçimlendirmesi.
pub fn list2cmdline<S: AsRef<str>>(seq: &[S]) -> String {
    let mut result = String::new();
    for (idx, item) in seq.iter().enumerate() {
        let arg = item.as_ref();
        if idx > 0 {
            result.push(' ');
        }
        let needquote = arg.is_empty() || arg.contains(' ') || arg.contains('\t');
        if needquote {
            result.push('"');
        }
        let mut bs_buf = 0usize;
        for c in arg.chars() {
            if c == '\\' {
                bs_buf += 1;
            } else if c == '"' {
                for _ in 0..(bs_buf * 2) {
                    result.push('\\');
                }
                bs_buf = 0;
                result.push_str("\\\"");
            } else {
                for _ in 0..bs_buf {
                    result.push('\\');
                }
                bs_buf = 0;
                result.push(c);
            }
        }
        for _ in 0..bs_buf {
            result.push('\\');
        }
        if needquote {
            for _ in 0..bs_buf {
                result.push('\\');
            }
            result.push('"');
        }
    }
    result
}

pub fn komut_metni(ayarlar: &Ayarlar, katalog: &Katalog, blacklist_yolu: &Path) -> String {
    match komut_uret(ayarlar, katalog, blacklist_yolu) {
        Ok(args) => format!("goodbyedpi.exe {}", list2cmdline(&args)),
        Err(e) => format!("(başlatılamaz: {e})"),
    }
}

/// Windows'un kendi kuralıyla komut satırını parçalar (`CommandLineToArgvW`).
pub fn argv_ayir(satir: &str) -> Vec<String> {
    if satir.is_empty() {
        return Vec::new();
    }
    let w = wide_null(OsStr::new(satir));
    let mut sayi: i32 = 0;
    let p = unsafe { CommandLineToArgvW(w.as_ptr(), &mut sayi) };
    if p.is_null() {
        return Vec::new();
    }
    let mut sonuc = Vec::with_capacity(sayi.max(0) as usize);
    unsafe {
        for i in 0..sayi.max(0) as usize {
            let ptr = *p.add(i);
            if ptr.is_null() {
                continue;
            }
            let mut len = 0usize;
            while *ptr.add(len) != 0 {
                len += 1;
            }
            let slice = std::slice::from_raw_parts(ptr, len);
            sonuc.push(String::from_utf16_lossy(slice));
        }
        LocalFree(p as HLOCAL);
    }
    let _ = null::<u16>();
    sonuc
}

#[repr(C)]
struct NtUnicodeString {
    length: u16,
    maximum_length: u16,
    buffer: *const u16,
}

type NtQueryInformationProcessFn = unsafe extern "system" fn(
    process_handle: HANDLE,
    process_information_class: u32,
    process_information: *mut core::ffi::c_void,
    process_information_length: u32,
    return_length: *mut u32,
) -> i32;

const PROCESS_COMMAND_LINE_INFORMATION: u32 = 60;
const MAKS_KOMUT_TAMPON: usize = 64 * 1024;

/// Açık süreç tutamacından `NtQueryInformationProcess(ProcessCommandLineInformation=60)` ile
/// komut satırını okur. Hiçbir harici kabuk ya da PowerShell süreci başlatmaz.
fn komut_oku_handle(handle: HANDLE) -> String {
    if handle.is_null() {
        return String::new();
    }
    let ntdll_w = wide_null(OsStr::new("ntdll.dll"));
    let modul = unsafe { GetModuleHandleW(ntdll_w.as_ptr()) };
    if modul.is_null() {
        return String::new();
    }
    let proc = unsafe { GetProcAddress(modul, c"NtQueryInformationProcess".as_ptr() as *const u8) };
    let Some(proc_fn) = proc else {
        return String::new();
    };
    let nt_query: NtQueryInformationProcessFn = unsafe { std::mem::transmute(proc_fn) };

    let mut gereken: u32 = 0;
    let _ = unsafe {
        nt_query(
            handle,
            PROCESS_COMMAND_LINE_INFORMATION,
            null_mut(),
            0,
            &mut gereken,
        )
    };
    let mut boyut = (gereken as usize).clamp(512, MAKS_KOMUT_TAMPON);

    for _ in 0..3 {
        let mut tampon = vec![0u64; boyut.div_ceil(8)];
        let buf_bytes = tampon.len() * 8;
        let mut donen: u32 = 0;
        let durum = unsafe {
            nt_query(
                handle,
                PROCESS_COMMAND_LINE_INFORMATION,
                tampon.as_mut_ptr() as *mut core::ffi::c_void,
                buf_bytes as u32,
                &mut donen,
            )
        };
        if durum >= 0 {
            if buf_bytes < std::mem::size_of::<NtUnicodeString>() {
                return String::new();
            }
            let us = unsafe { &*(tampon.as_ptr() as *const NtUnicodeString) };
            let byte_len = us.length as usize;
            if us.buffer.is_null() || byte_len == 0 || !byte_len.is_multiple_of(2) {
                return String::new();
            }
            let bas = tampon.as_ptr() as usize;
            let son = bas + buf_bytes;
            let ptr_addr = us.buffer as usize;
            if ptr_addr < bas
                || ptr_addr.checked_add(byte_len).is_none_or(|b| b > son)
                || !ptr_addr.is_multiple_of(std::mem::align_of::<u16>())
            {
                return String::new();
            }
            let slice = unsafe { std::slice::from_raw_parts(us.buffer, byte_len / 2) };
            return String::from_utf16_lossy(slice).trim().to_string();
        }
        let yeni = donen as usize;
        if yeni > buf_bytes && yeni <= MAKS_KOMUT_TAMPON {
            boyut = yeni + 64;
        } else {
            break;
        }
    }
    String::new()
}

/// Çalışan sürecin komut satırını `OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION)` +
/// `NtQueryInformationProcess(ProcessCommandLineInformation)` ile okur.
pub fn calisan_komut_oku(pid: u32) -> String {
    let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if h.is_null() {
        return String::new();
    }
    let sonuc = komut_oku_handle(h);
    unsafe { CloseHandle(h) };
    sonuc
}

pub fn komut_eslesiyor(satir: &str, args: &[String]) -> bool {
    if satir.is_empty() {
        return false;
    }
    let parcalar = argv_ayir(satir);
    !parcalar.is_empty() && parcalar[1..] == *args
}

fn yerel_zaman_iso() -> String {
    let mut st = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut st) };
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
        st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond
    )
}

pub fn calisan_kaydet(calisan_dosyasi: &Path, pid: u32, satir: &str, eslesti: bool) {
    if let Some(ust) = calisan_dosyasi.parent() {
        let _ = fs::create_dir_all(ust);
    }
    let icerik = format!(
        "zaman: {}\npid: {pid}\neslesiyor: {}\nkomut: {satir}\n",
        yerel_zaman_iso(),
        if eslesti { "evet" } else { "hayir" }
    );
    let _ = fs::write(calisan_dosyasi, icerik.as_bytes());
}

pub fn calisan_sil(calisan_dosyasi: &Path) {
    let _ = fs::remove_file(calisan_dosyasi);
}

pub fn dns_temizle() {
    let _ = calistir("ipconfig", &[OsStr::new("/flushdns")]);
}

pub fn baska_calisiyor() -> bool {
    let Ok(s) = calistir(
        "tasklist",
        &[
            OsStr::new("/FI"),
            OsStr::new("IMAGENAME eq goodbyedpi.exe"),
            OsStr::new("/FO"),
            OsStr::new("CSV"),
            OsStr::new("/NH"),
        ],
    ) else {
        return false;
    };
    let kucuk = String::from_utf8_lossy(&s.stdout).to_ascii_lowercase();
    kucuk.contains("\"goodbyedpi.exe\"")
}

pub fn baskasini_durdur() -> bool {
    let ok = calistir(
        "taskkill",
        &[
            OsStr::new("/IM"),
            OsStr::new("goodbyedpi.exe"),
            OsStr::new("/F"),
        ],
    )
    .map(|o| o.status.success())
    .unwrap_or(false);
    dns_temizle();
    ok
}

/// Akıştan en fazla `maks` bayt saklayarak tek satır okur; satır sonuna kadar olan fazlalığı
/// bellek büyütmeden atlar. EOF'ta `Ok(false)` döner.
pub fn satir_oku_sinirli<R: BufRead>(
    reader: &mut R,
    tampon: &mut Vec<u8>,
    maks: usize,
) -> io::Result<bool> {
    tampon.clear();
    let mut okundu = false;
    loop {
        let parca = reader.fill_buf()?;
        if parca.is_empty() {
            return Ok(okundu);
        }
        okundu = true;
        let (satir_bitti, tuket) = match parca.iter().position(|&b| b == b'\n') {
            Some(pos) => (true, pos + 1),
            None => (false, parca.len()),
        };
        let kalan_yer = maks.saturating_sub(tampon.len());
        if kalan_yer > 0 {
            let kopya = tuket.min(kalan_yer);
            tampon.extend_from_slice(&parca[..kopya]);
        }
        reader.consume(tuket);
        if satir_bitti {
            return Ok(true);
        }
    }
}

struct OkuyucuBitis(Arc<(Mutex<usize>, Condvar)>);

impl Drop for OkuyucuBitis {
    fn drop(&mut self) {
        let (lock, cv) = &*self.0;
        let mut kalan = lock.lock().unwrap_or_else(|e| e.into_inner());
        *kalan = kalan.saturating_sub(1);
        if *kalan == 0 {
            cv.notify_all();
        }
    }
}

fn boru_okuyucu_baslat<R: Read + Send + 'static>(
    akis: R,
    cikti: Arc<Mutex<VecDeque<String>>>,
    sayac: Arc<(Mutex<usize>, Condvar)>,
) -> JoinHandle<()> {
    {
        let mut kalan = sayac.0.lock().unwrap_or_else(|e| e.into_inner());
        *kalan += 1;
    }
    thread::spawn(move || {
        let _bitis = OkuyucuBitis(sayac);
        let mut reader = BufReader::new(akis);
        let mut ham = Vec::new();
        while satir_oku_sinirli(&mut reader, &mut ham, MAKS_SATIR_BAYT).unwrap_or(false) {
            let satir = String::from_utf8_lossy(&ham)
                .trim_end_matches(['\r', '\n'])
                .to_string();
            if let Ok(mut buf) = cikti.lock() {
                if buf.len() >= 60 {
                    buf.pop_front();
                }
                buf.push_back(satir);
            }
        }
    })
}

pub struct Calistirici {
    proc: Option<Child>,
    cikti: Arc<Mutex<VecDeque<String>>>,
    okuyucular: Vec<JoinHandle<()>>,
    aktif_okuyucu: Arc<(Mutex<usize>, Condvar)>,
    calisan_dosyasi: PathBuf,
}

impl Calistirici {
    pub fn yeni(calisan_dosyasi: PathBuf) -> Self {
        Self {
            proc: None,
            cikti: Arc::new(Mutex::new(VecDeque::with_capacity(60))),
            okuyucular: Vec::new(),
            aktif_okuyucu: Arc::new((Mutex::new(0), Condvar::new())),
            calisan_dosyasi,
        }
    }

    pub fn baslat(&mut self, exe: &Path, args: &[String]) -> io::Result<u32> {
        if let Ok(mut buf) = self.cikti.lock() {
            buf.clear();
        }
        self.okuyucular.clear();
        self.aktif_okuyucu = Arc::new((Mutex::new(0), Condvar::new()));

        let mut cmd = Command::new(exe);
        cmd.args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .creation_flags(CREATE_NO_WINDOW);
        if let Some(klasor) = exe.parent() {
            cmd.current_dir(klasor);
        }

        let mut child = cmd.spawn()?;
        let pid = child.id();

        if let Some(stdout) = child.stdout.take() {
            self.okuyucular.push(boru_okuyucu_baslat(
                stdout,
                Arc::clone(&self.cikti),
                Arc::clone(&self.aktif_okuyucu),
            ));
        }

        if let Some(stderr) = child.stderr.take() {
            self.okuyucular.push(boru_okuyucu_baslat(
                stderr,
                Arc::clone(&self.cikti),
                Arc::clone(&self.aktif_okuyucu),
            ));
        }

        self.proc = Some(child);
        Ok(pid)
    }

    pub fn pid(&self) -> Option<u32> {
        self.proc.as_ref().map(Child::id)
    }

    /// Sahip olunan çocuk süreç tutamacından komut satırını okur.
    pub fn komut_oku(&self) -> String {
        match &self.proc {
            Some(c) => komut_oku_handle(c.as_raw_handle() as HANDLE),
            None => String::new(),
        }
    }

    pub fn calisiyor(&mut self) -> bool {
        match &mut self.proc {
            Some(c) => matches!(c.try_wait(), Ok(None)),
            None => false,
        }
    }

    /// Okuyucu iş parçacıklarını en fazla 1 saniye bekler; kapanmayan boruda kilitlenmez.
    pub fn son_cikti(&mut self) -> String {
        let bitis = Instant::now() + OKUYUCU_BEKLEME;
        let (lock, cv) = &*self.aktif_okuyucu;
        if let Ok(mut guard) = lock.lock() {
            while *guard > 0 {
                let kalan = bitis.saturating_duration_since(Instant::now());
                if kalan.is_zero() {
                    break;
                }
                let (g, sonuc) = cv
                    .wait_timeout(guard, kalan)
                    .unwrap_or_else(|e| e.into_inner());
                guard = g;
                if sonuc.timed_out() {
                    break;
                }
            }
        }
        for h in self.okuyucular.drain(..) {
            if h.is_finished() {
                let _ = h.join();
            }
        }
        self.cikti
            .lock()
            .map(|buf| buf.iter().cloned().collect::<Vec<_>>().join("\n"))
            .unwrap_or_default()
    }

    pub fn durdur(&mut self) {
        if let Some(mut c) = self.proc.take() {
            if matches!(c.try_wait(), Ok(None)) {
                let _ = c.kill();
                let _ = c.wait();
            }
        }
        self.okuyucular.clear();
        calisan_sil(&self.calisan_dosyasi);
        dns_temizle();
    }
}
