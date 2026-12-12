//! KGate arayüz arka ucu: Tauri 2 pencere yönetimi, tepsi simgesi/menüsü, DWM başlık çubuğu,
//! tek kopya olayı, bekçi/itici iş parçacıkları ve JS komut köprüsü.

use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::fs::OpenOptions;
use std::io::Write;
use std::os::windows::ffi::OsStringExt;
use std::os::windows::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::process::Command;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::webview::NewWindowResponse;
use tauri::window::Color;
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder, WindowEvent, Wry};
use tauri_plugin_updater::{Update, UpdaterExt};

use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, LocalFree, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, HANDLE,
    HLOCAL, HWND,
};
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::Security::Authorization::{
    ConvertSecurityDescriptorToStringSecurityDescriptorW,
    ConvertStringSecurityDescriptorToSecurityDescriptorW, GetSecurityInfo, SE_KERNEL_OBJECT,
};
use windows_sys::Win32::Security::{
    OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES,
};
use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT;
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE,
    KEY_READ, REG_DWORD, REG_SZ,
};
use windows_sys::Win32::System::Threading::{CreateEventW, SetEvent, WaitForSingleObject};
use windows_sys::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONINFORMATION, SW_SHOWNORMAL};

use crate::cekirdek::gorev::{otomatik_ayarla, otomatik_durum};
use crate::cekirdek::guvenlik::{
    guncelleme_klasoru_hazirla, wide_null, yerel_sabit_exe, WEBVIEW,
};
use crate::cekirdek::katalog::{
    alan_temizle, ayar_kaydet, ayar_yukle, blacklist_yaz, kapsam, katalog_yukle, uygulamalar,
    AyarUygulama, Ayarlar, Katalog,
};
use crate::cekirdek::simge::{simge_veri, uygulama_exe};
use crate::cekirdek::test_baglanti::{
    ayar_ara, baglanti_dene, sina, test_hedefleri, TestBildirim,
};
use crate::cekirdek::{
    baska_calisiyor, calisan_kaydet, dns_temizle, komut_eslesiyor, komut_metni, komut_uret,
    list2cmdline, motor_hazirla, sistem32, yerel_uygulama_verisi, yonetici_mi, Calistirici,
    MotorKilidi, AD, BASLIK, SURUM,
};

const WEBVIEW2_CLSID: &str = "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
const NOT_DEGISTI: &str =
    "Değişiklik uygulandı. Açık tarayıcı ve uygulamaları kapatıp yeniden aç.";
const TEST_SURUYOR_TAM: &str =
    "Ayar testi sürüyor. Bitmesini bekle ya da Ayarlar'daki İptal'e bas.";
const TEST_SURUYOR_KISA: &str = "Bağlantı sınanıyor, birkaç saniye bekle.";

// ui/stil.css içindeki --zemin ve --yazi ile aynı.
const ZEMIN_KOYU: (u8, u8, u8) = (0x17, 0x19, 0x1C);
const ZEMIN_ACIK: (u8, u8, u8) = (0xFB, 0xF6, 0xEE);
const YAZI_KOYU: (u8, u8, u8) = (0xEC, 0xED, 0xEF);
const YAZI_ACIK: (u8, u8, u8) = (0x2A, 0x2D, 0x32);

fn colorref(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

// ---------- Windows yardımcıları ----------

/// Yalnız uygulamanın kendi gömülü kökenine (`http://tauri.localhost`) gezinmeye izin verir.
pub fn gezinme_izinli_mi(scheme: &str, host: Option<&str>, port: Option<u16>) -> bool {
    scheme == "http" && host == Some("tauri.localhost") && port.is_none()
}

/// WebView2 veri klasörü: `%LOCALAPPDATA%\<veri klasörü adı>\webview` (KnownFolder API ile;
/// kurulu sürümde `KGate`, geliştirmede `KGate-dev`).
/// shortcut: 2.0.0'da yükseltilmiş WebView2 `C:\ProgramData\KGate\webview` içinde açılamadı
/// ("Veri dizini oluşturulamadı"); 1.2.3'teki gibi kullanıcı klasörü kullanılır (GUVENLIK.md kalan risk).
/// Neden açılmadığı bulununca korumalı köke geri taşınacak.
pub fn webview_veri_klasoru(veri: &std::path::Path, _etkin_yonetici: bool) -> std::io::Result<PathBuf> {
    let local_app = yerel_uygulama_verisi().ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "LocalAppData klasörü çözülemedi.",
        )
    })?;
    let klasor_adi = veri
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(AD);
    Ok(local_app.join(klasor_adi).join(WEBVIEW))
}

pub fn mesaj(metin: &str) {
    let m = wide_null(OsStr::new(metin));
    let b = wide_null(OsStr::new(BASLIK));
    unsafe {
        MessageBoxW(null_mut(), m.as_ptr(), b.as_ptr(), MB_ICONINFORMATION);
    }
}

pub fn yukselt() {
    let exe = match std::env::current_exe() {
        Ok(p) => p,
        Err(_) => {
            mesaj("Yönetici izni verilmedi. Uygulamayı yeniden açıp 'Evet'e bas.");
            return;
        }
    };
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let params = list2cmdline(&args);

    let verb = wide_null(OsStr::new("runas"));
    let exe_w = wide_null(exe.as_os_str());
    let params_w = wide_null(OsStr::new(&params));
    let dir_w = wide_null(sistem32().as_os_str());

    let sonuc = unsafe {
        ShellExecuteW(
            null_mut(),
            verb.as_ptr(),
            exe_w.as_ptr(),
            if params.is_empty() {
                null()
            } else {
                params_w.as_ptr()
            },
            dir_w.as_ptr(),
            SW_SHOWNORMAL,
        )
    } as isize;
    if sonuc <= 32 {
        mesaj("Yönetici izni verilmedi. Uygulamayı yeniden açıp 'Evet'e bas.");
    }
}

pub struct TekKopyaOlay(HANDLE);

unsafe impl Send for TekKopyaOlay {}
unsafe impl Sync for TekKopyaOlay {}

impl TekKopyaOlay {
    pub fn bekle(&self, ms: u32) -> bool {
        unsafe { WaitForSingleObject(self.0, ms) == 0 }
    }
}

impl Drop for TekKopyaOlay {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CloseHandle(self.0) };
        }
    }
}

fn kernel_sahip_guvenilir_mi(h: HANDLE) -> bool {
    let mut sd: PSECURITY_DESCRIPTOR = null_mut();
    let kod = unsafe {
        GetSecurityInfo(
            h,
            SE_KERNEL_OBJECT,
            OWNER_SECURITY_INFORMATION,
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
            &mut sd,
        )
    };
    if kod != 0 || sd.is_null() {
        return false;
    }
    let mut metin: *mut u16 = null_mut();
    let ok = unsafe {
        ConvertSecurityDescriptorToStringSecurityDescriptorW(
            sd,
            1, // SDDL_REVISION_1
            OWNER_SECURITY_INFORMATION,
            &mut metin,
            null_mut(),
        )
    };
    let sddl = if ok != 0 && !metin.is_null() {
        let mut len = 0usize;
        unsafe {
            while *metin.add(len) != 0 {
                len += 1;
            }
            let slice = std::slice::from_raw_parts(metin, len);
            let s = std::ffi::OsString::from_wide(slice)
                .to_string_lossy()
                .into_owned();
            LocalFree(metin as HLOCAL);
            s
        }
    } else {
        String::new()
    };
    unsafe { LocalFree(sd as HLOCAL) };
    sddl == "O:BA" || sddl == "O:SY"
}

/// Adlı olay nesnesi (yükseltilmiş kipte `Global\KGate-tek-kopya` ve yönetici DACL'i;
/// geliştirme kipinde `Local\KGate-tek-kopya-dev`).
/// Zaten güvenilir bir kopya çalışıyorsa 'öne gel' sinyali verip `Ok(None)` döner;
/// `ACCESS_DENIED` veya güvenilmeyen sahip durumunda `Err(...)` döner.
pub fn tek_kopya(gelistirme: bool, yonetici: bool) -> Result<Option<TekKopyaOlay>, String> {
    let etkin_yonetici = yonetici && !gelistirme;
    let ad = if gelistirme {
        format!("Local\\{AD}-tek-kopya-dev")
    } else if etkin_yonetici {
        format!("Global\\{AD}-tek-kopya")
    } else {
        format!("Local\\{AD}-tek-kopya")
    };
    let w = wide_null(OsStr::new(&ad));

    let mut sd: PSECURITY_DESCRIPTOR = null_mut();
    let mut sa = SECURITY_ATTRIBUTES {
        nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: null_mut(),
        bInheritHandle: 0,
    };
    let sa_ptr = if etkin_yonetici {
        let sddl = wide_null(OsStr::new("O:BAD:P(A;;GA;;;SY)(A;;GA;;;BA)"));
        let ok = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                sddl.as_ptr(),
                1,
                &mut sd,
                null_mut(),
            )
        };
        if ok != 0 && !sd.is_null() {
            sa.lpSecurityDescriptor = sd;
            &sa as *const SECURITY_ATTRIBUTES
        } else {
            null()
        }
    } else {
        null()
    };

    let olay = unsafe { CreateEventW(sa_ptr, 0, 0, w.as_ptr()) };
    let son_hata = unsafe { GetLastError() };
    if !sd.is_null() {
        unsafe { LocalFree(sd as HLOCAL) };
    }

    if olay.is_null() {
        if son_hata == ERROR_ACCESS_DENIED {
            return Err(format!(
                "{BASLIK} başlatılamadı: tek kopya kilidine erişim reddedildi (başka bir süreç nesneyi tutuyor olabilir)."
            ));
        }
        return Err(format!(
            "{BASLIK} başlatılamadı: tek kopya olayı oluşturulamadı (hata {son_hata})."
        ));
    }

    if son_hata == ERROR_ALREADY_EXISTS {
        if etkin_yonetici && !kernel_sahip_guvenilir_mi(olay) {
            unsafe { CloseHandle(olay) };
            return Err(format!(
                "Güvenlik: {BASLIK} tek kopya kilidi güvenilmeyen bir kullanıcıya ait."
            ));
        }
        unsafe {
            SetEvent(olay);
            CloseHandle(olay);
        }
        return Ok(None);
    }

    Ok(Some(TekKopyaOlay(olay)))
}

fn reg_oku_sz(kok: HKEY, alt_yol: &str, ad: &str) -> Option<String> {
    let y = wide_null(OsStr::new(alt_yol));
    let a = wide_null(OsStr::new(ad));
    let mut hkey: HKEY = null_mut();
    if unsafe { RegOpenKeyExW(kok, y.as_ptr(), 0, KEY_READ, &mut hkey) } != 0 {
        return None;
    }
    let mut tur: u32 = 0;
    let mut boyut: u32 = 0;
    let r = unsafe {
        RegQueryValueExW(hkey, a.as_ptr(), null(), &mut tur, null_mut(), &mut boyut)
    };
    if r != 0 || tur != REG_SZ || boyut < 2 {
        unsafe { RegCloseKey(hkey) };
        return None;
    }
    let mut buf = vec![0u16; (boyut as usize).div_ceil(2)];
    let r2 = unsafe {
        RegQueryValueExW(
            hkey,
            a.as_ptr(),
            null(),
            &mut tur,
            buf.as_mut_ptr() as *mut u8,
            &mut boyut,
        )
    };
    unsafe { RegCloseKey(hkey) };
    if r2 != 0 {
        return None;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..len]))
}

pub fn webview2_var() -> bool {
    let yollar = [
        (
            HKEY_LOCAL_MACHINE,
            format!(r"SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{WEBVIEW2_CLSID}"),
        ),
        (
            HKEY_CURRENT_USER,
            format!(r"SOFTWARE\Microsoft\EdgeUpdate\Clients\{WEBVIEW2_CLSID}"),
        ),
    ];
    for (kok, yol) in &yollar {
        if let Some(pv) = reg_oku_sz(*kok, yol, "pv") {
            if !pv.is_empty() && pv != "0.0.0.0" {
                return true;
            }
        }
    }
    false
}

pub fn sistem_koyu() -> bool {
    let y = wide_null(OsStr::new(
        r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
    ));
    let a = wide_null(OsStr::new("AppsUseLightTheme"));
    let mut hkey: HKEY = null_mut();
    if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, y.as_ptr(), 0, KEY_READ, &mut hkey) } != 0 {
        return false;
    }
    let mut tur: u32 = 0;
    let mut deger: u32 = 1;
    let mut boyut: u32 = 4;
    let r = unsafe {
        RegQueryValueExW(
            hkey,
            a.as_ptr(),
            null(),
            &mut tur,
            &mut deger as *mut u32 as *mut u8,
            &mut boyut,
        )
    };
    unsafe { RegCloseKey(hkey) };
    r == 0 && tur == REG_DWORD && deger == 0
}

fn baslik_cubugu_ayarla(hwnd: HWND, koyu: bool) {
    if hwnd.is_null() {
        return;
    }
    let (zr, zg, zb) = if koyu { ZEMIN_KOYU } else { ZEMIN_ACIK };
    let (yr, yg, yb) = if koyu { YAZI_KOYU } else { YAZI_ACIK };
    let ozellikler: [(u32, u32); 3] = [
        (20, if koyu { 1 } else { 0 }), // DWMWA_USE_IMMERSIVE_DARK_MODE
        (35, colorref(zr, zg, zb)),     // DWMWA_CAPTION_COLOR
        (36, colorref(yr, yg, yb)),     // DWMWA_TEXT_COLOR
    ];
    for (ozellik, deger) in ozellikler {
        unsafe {
            let _ = DwmSetWindowAttribute(
                hwnd,
                ozellik,
                &deger as *const u32 as *const core::ffi::c_void,
                4,
            );
        }
    }
}

fn exe_sec_dialog(hwnd: HWND) -> Option<PathBuf> {
    let mut dosya = vec![0u16; 4096];
    let filtre: Vec<u16> = "Programlar (*.exe)\0*.exe\0\0".encode_utf16().collect();
    let mut ofn: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    ofn.hwndOwner = hwnd;
    ofn.lpstrFilter = filtre.as_ptr();
    ofn.lpstrFile = dosya.as_mut_ptr();
    ofn.nMaxFile = dosya.len() as u32;
    ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;

    let ok = unsafe { GetOpenFileNameW(&mut ofn) };
    if ok == 0 {
        return None;
    }
    let len = dosya.iter().position(|&c| c == 0).unwrap_or(dosya.len());
    if len == 0 {
        return None;
    }
    Some(PathBuf::from(std::ffi::OsString::from_wide(&dosya[..len])))
}

// ---------- Tepsi simgesi çizimi (4x süperörnekleme, saf Rust) ----------

pub fn simge_resmi_rgba(boyut: u32, acik: bool) -> Vec<u8> {
    let ss = 4u32;
    let n = (boyut * ss) as f32;
    let m = n * 0.5;
    let daire_r = m - 0.5;

    let (bg_r, bg_g, bg_b) = if acik {
        (249.0f32, 115.0, 22.0) // #F97316
    } else {
        (90.0f32, 96.0, 107.0) // #5A606B
    };
    let (fg_r, fg_g, fg_b) = if acik {
        (31.0f32, 35.0, 40.0) // #1F2328
    } else {
        (255.0f32, 255.0, 255.0) // #FFFFFF
    };

    // Güç simgesi geometrisi (arayuz.py guc_simge + simge_resmi ile aynı oranlar)
    let gs = n * 0.62;
    let r = gs * 0.34;
    let w = (gs * 0.085).max(1.0);
    let half_w = w * 0.5;
    let ust = m - r - w * 0.4;
    let alt = m - r * 0.1;

    let mut out = vec![0u8; (boyut * boyut * 4) as usize];
    for py in 0..boyut {
        for px in 0..boyut {
            let (mut sr, mut sg, mut sb, mut sa) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
            for sy in 0..ss {
                for sx in 0..ss {
                    let x = (px * ss + sx) as f32 + 0.5;
                    let y = (py * ss + sy) as f32 + 0.5;
                    let dx = x - m;
                    let dy = y - m;
                    let dist = (dx * dx + dy * dy).sqrt();
                    if dist > daire_r {
                        continue;
                    }
                    // Güç simgesi üstünde mi?
                    // 1) Yay: -55° .. 235° (Pillow koordinatı: 0° = sağ, +90° = aşağı, -90° = yukarı)
                    let deg = dy.atan2(dx).to_degrees(); // -180..180
                    let yay_icinde = deg >= -55.0 || deg <= -125.0; // -55..180 ve -180..-125 (= 180..235)
                    let yay_vur = yay_icinde && (dist - r).abs() <= half_w;

                    // Yay uç yuvarlatma
                    let u1x = m + r * (-55.0f32).to_radians().cos();
                    let u1y = m + r * (-55.0f32).to_radians().sin();
                    let u2x = m + r * (235.0f32).to_radians().cos();
                    let u2y = m + r * (235.0f32).to_radians().sin();
                    let uc_vur = ((x - u1x).hypot(y - u1y) <= half_w)
                        || ((x - u2x).hypot(y - u2y) <= half_w);

                    // 2) Dikey çizgi (x = m, y = ust..alt) + yuvarlak uçlar
                    let dikey_y = y.clamp(ust, alt);
                    let dikey_vur = (x - m).hypot(y - dikey_y) <= half_w;

                    if yay_vur || uc_vur || dikey_vur {
                        sr += fg_r;
                        sg += fg_g;
                        sb += fg_b;
                    } else {
                        sr += bg_r;
                        sg += bg_g;
                        sb += bg_b;
                    }
                    sa += 255.0;
                }
            }
            let div = (ss * ss) as f32;
            let idx = ((py * boyut + px) * 4) as usize;
            if sa > 0.0 {
                let count = sa / 255.0;
                out[idx] = (sr / count).round().clamp(0.0, 255.0) as u8;
                out[idx + 1] = (sg / count).round().clamp(0.0, 255.0) as u8;
                out[idx + 2] = (sb / count).round().clamp(0.0, 255.0) as u8;
                out[idx + 3] = (sa / div).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
}

fn tepsi_ikon(acik: bool) -> Image<'static> {
    Image::new_owned(simge_resmi_rgba(64, acik), 64, 64)
}

// ---------- Durum JSON modelleri (ui/uygulama.js ile birebir uyumlu) ----------

#[derive(Debug, Clone, Serialize)]
pub struct HataBilgi {
    pub metin: String,
    pub cikti: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct NotBilgi {
    pub metin: String,
    pub no: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct CalisanBilgi {
    pub metin: String,
    pub ok: Option<bool>,
    pub satir: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct KapsamBilgi {
    pub tamam: bool,
    pub tum: bool,
    pub metin: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct UygGorunum {
    pub id: String,
    pub ad: String,
    pub tur: String,
    pub acik: bool,
    pub ozel: bool,
    pub adres: usize,
    pub simge: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct EksikGorunum {
    pub id: String,
    pub ad: String,
    pub simge: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct OzelAlanGorunum {
    pub id: String,
    pub ad: String,
    pub alanlar: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DnsGorunum {
    pub id: String,
    pub ad: String,
    pub aciklama: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProfilGorunum {
    pub id: String,
    pub ad: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct TestDurum {
    pub suruyor: bool,
    pub tam: bool,
    pub metin: String,
    pub hostlar: Vec<(String, Option<bool>)>,
    pub sonuc: Option<String>,
    pub adim: usize,
    pub toplam: usize,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct GuncellemeDurum {
    pub mevcut_surum: Option<String>,
    pub indiriliyor: bool,
    pub hata: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Durum {
    pub sira: u64,
    pub durum: String,
    pub hata: Option<HataBilgi>,
    pub baska: bool,
    #[serde(rename = "not")]
    pub not_mesaj: Option<NotBilgi>,
    pub gorunur: bool,
    pub animasyon: bool,
    pub gorunum: String,
    pub otomatik: bool,
    pub guncelleme_denetle: bool,
    pub guncelleme: GuncellemeDurum,
    pub komut: String,
    pub calisan: CalisanBilgi,
    pub kapsam: KapsamBilgi,
    pub acik_sayisi: usize,
    pub uygulamalar: Vec<UygGorunum>,
    pub eksik: Vec<EksikGorunum>,
    pub ozel_alanlar: Vec<OzelAlanGorunum>,
    pub dns: Vec<DnsGorunum>,
    pub dns_secili: String,
    pub profiller: Vec<ProfilGorunum>,
    pub profil: String,
    pub test: TestDurum,
    pub surum: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExeSecSonuc {
    pub yol: String,
    pub ad: String,
    pub simge: Option<String>,
}

// ---------- İptal olayı (threading.Event eşdeğeri) ----------

#[derive(Default)]
pub struct IptalOlayi {
    bayrak: Mutex<bool>,
    cv: Condvar,
}

impl IptalOlayi {
    pub fn yeni() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn kur(&self) {
        if let Ok(mut b) = self.bayrak.lock() {
            *b = true;
            self.cv.notify_all();
        }
    }

    pub fn kurulu_mu(&self) -> bool {
        self.bayrak.lock().map(|b| *b).unwrap_or(true)
    }

    pub fn bekle(&self, sure: Duration) -> bool {
        if let Ok(guard) = self.bayrak.lock() {
            let (g, _) = self
                .cv
                .wait_timeout_while(guard, sure, |b| !*b)
                .unwrap_or_else(|e| e.into_inner());
            *g
        } else {
            true
        }
    }
}

// ---------- Uygulama durumu ----------

struct TepsiKontrol {
    tray: TrayIcon<Wry>,
    durum_item: MenuItem<Wry>,
    dns_items: Vec<(String, CheckMenuItem<Wry>)>,
}

struct IcDurum {
    katalog: Katalog,
    ayarlar: Ayarlar,
    calis: Calistirici,
    motor_kilidi: Option<MotorKilidi>,
    durum: String,
    baslatma_no: u64,
    sira: u64,
    hata: Option<HataBilgi>,
    not_mesaj: Option<NotBilgi>,
    calisan: Option<CalisanBilgi>,
    baska: bool,
    otomatik_acik: bool,
    gorunur: bool,
    simgeler: HashMap<String, Option<String>>,
    test: TestDurum,
    iptal: Arc<IptalOlayi>,
    guncelleme: GuncellemeDurum,
    /// "Sonra" denen sürüm: otomatik denetim bu oturumda onu yeniden sormaz.
    ertelenen_surum: Option<String>,
}

pub struct Uygulama {
    veri: PathBuf,
    ayar_dosyasi: PathBuf,
    blacklist_dosyasi: PathBuf,
    motor_klasoru: PathBuf,
    simgeler_klasoru: PathBuf,
    tepside: bool,
    etkin_yonetici: bool,
    ic: Mutex<IcDurum>,
    bekleyen_guncelleme: Mutex<Option<Update>>,
    tepsi: Mutex<Option<TepsiKontrol>>,
    itme: (Mutex<bool>, Condvar),
    kapandi: AtomicBool,
    bitti: AtomicBool,
    app: Mutex<Option<AppHandle<Wry>>>,
}

fn simdi_sn() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

fn simdi_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

impl Uygulama {
    pub fn yeni(veri: PathBuf, tepside: bool, etkin_yonetici: bool) -> Result<Arc<Self>, String> {
        let katalog = katalog_yukle()?;
        let ayar_dosyasi = veri.join("ayarlar.json");
        let blacklist_dosyasi = veri.join("blacklist.txt");
        let motor_klasoru = veri.join("motor");
        let calisan_dosyasi = veri.join("calisan.txt");
        let simgeler_klasoru = veri.join("simgeler");
        let ayarlar = ayar_yukle(&ayar_dosyasi, &katalog);

        Ok(Arc::new(Self {
            veri,
            ayar_dosyasi,
            blacklist_dosyasi,
            motor_klasoru,
            simgeler_klasoru,
            tepside,
            etkin_yonetici,
            ic: Mutex::new(IcDurum {
                katalog,
                ayarlar,
                calis: Calistirici::yeni(calisan_dosyasi),
                motor_kilidi: None,
                durum: "kapali".to_string(),
                baslatma_no: 0,
                sira: 0,
                hata: None,
                not_mesaj: None,
                calisan: None,
                baska: false,
                otomatik_acik: false,
                gorunur: !tepside,
                simgeler: HashMap::new(),
                test: TestDurum::default(),
                iptal: IptalOlayi::yeni(),
                guncelleme: GuncellemeDurum::default(),
                ertelenen_surum: None,
            }),
            bekleyen_guncelleme: Mutex::new(None),
            tepsi: Mutex::new(None),
            itme: (Mutex::new(false), Condvar::new()),
            kapandi: AtomicBool::new(false),
            bitti: AtomicBool::new(false),
            app: Mutex::new(None),
        }))
    }

    fn ic_kilitle(&self) -> std::sync::MutexGuard<'_, IcDurum> {
        self.ic.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn app_kilitle(&self) -> std::sync::MutexGuard<'_, Option<AppHandle<Wry>>> {
        self.app.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn baslangic_koyu(&self) -> bool {
        let ic = self.ic_kilitle();
        match ic.ayarlar.gorunum.as_str() {
            "koyu" => true,
            "acik" => false,
            _ => sistem_koyu(),
        }
    }

    pub fn app_bagla(&self, handle: AppHandle<Wry>) {
        *self.app_kilitle() = Some(handle);
    }

    fn tepsi_guncelle(&self, durum: &str, dns_secili: &str) {
        let Ok(guard) = self.tepsi.lock() else {
            return;
        };
        let Some(t) = guard.as_ref() else {
            return;
        };
        let _ = t.tray.set_icon(Some(tepsi_ikon(durum != "kapali")));
        let durum_yazi = match durum {
            "acik" => "Açık",
            "kapali" => "Kapalı",
            _ => "Başlatılıyor",
        };
        let _ = t.tray.set_tooltip(Some(format!("{BASLIK} — {durum_yazi}")));
        let _ = t
            .durum_item
            .set_text(if durum == "kapali" { "Başlat" } else { "Durdur" });
        for (id, item) in &t.dns_items {
            let _ = item.set_checked(id == dns_secili);
        }
    }

    pub fn it(&self) {
        let (lock, cv) = &self.itme;
        if let Ok(mut bekleyen) = lock.lock() {
            *bekleyen = true;
            cv.notify_one();
        }
    }

    pub fn itici_baslat(self: &Arc<Self>) {
        let u = Arc::clone(self);
        thread::spawn(move || loop {
            {
                let (lock, cv) = &u.itme;
                let Ok(mut bekleyen) = lock.lock() else {
                    return;
                };
                while !*bekleyen {
                    if u.kapandi.load(Ordering::SeqCst) {
                        return;
                    }
                    bekleyen = match cv.wait(bekleyen) {
                        Ok(g) => g,
                        Err(_) => return,
                    };
                }
                *bekleyen = false;
            }
            if u.kapandi.load(Ordering::SeqCst) {
                return;
            }
            let d = u.durum();
            if let Some(app) = u.app_kilitle().as_ref() {
                let _ = app.emit_to("main", "durum", &d);
            }
        });
    }

    pub fn ilk_isler_baslat(self: &Arc<Self>) {
        let u = Arc::clone(self);
        thread::spawn(move || {
            let (d, dns) = {
                let mut ic = u.ic_kilitle();
                if let Err(e) = motor_hazirla(&u.motor_klasoru, &u.veri) {
                    ic.hata = Some(HataBilgi {
                        metin: e.to_string(),
                        cikti: String::new(),
                    });
                }
                ic.baska = baska_calisiyor();
                if u.tepside && !ic.baska && ic.hata.is_none() {
                    let _ = u.baslat_kilitli(&mut ic);
                }
                (ic.durum.clone(), ic.ayarlar.dns.clone())
            };
            u.tepsi_guncelle(&d, &dns);
            let oto = otomatik_durum();
            {
                let mut ic = u.ic_kilitle();
                ic.otomatik_acik = oto;
            }
            u.it();
            u.simgeleri_yukle();
            u.baslangic_guncelleme_planla();
        });
    }

    /// Açılıştan birkaç saniye sonra, sonra saatte bir imzalı güncelleme denetimi yapar.
    /// Ayar kapalıyken ya da motor testi sürerken denetlemez; bekleyen iş parçacığı uyur.
    fn baslangic_guncelleme_planla(self: &Arc<Self>) {
        const ARALIK: Duration = Duration::from_secs(60 * 60);
        let u = Arc::clone(self);
        thread::spawn(move || {
            let mut bekle = Duration::from_secs(5);
            loop {
                let baslangic = Instant::now();
                while baslangic.elapsed() < bekle {
                    if u.bitti.load(Ordering::SeqCst) || u.kapandi.load(Ordering::SeqCst) {
                        return;
                    }
                    thread::sleep(Duration::from_millis(500));
                }
                let hazir = {
                    let ic = u.ic_kilitle();
                    ic.ayarlar.guncelleme_denetle && !ic.test.suruyor
                };
                if !hazir {
                    // Test bitince kısa süre sonra yeniden dene; ayar kapalıysa bir sonraki saate kal.
                    bekle = Duration::from_secs(30);
                    continue;
                }
                bekle = ARALIK;
                let app = u.app_kilitle().clone();
                if let Some(app) = app {
                    let u_async = Arc::clone(&u);
                    tauri::async_runtime::block_on(async move {
                        let _ = u_async.guncelleme_denetle_ic(&app, true).await;
                    });
                }
            }
        });
    }

    /// Test veya güncelleme indirmesi sürerken denetimi atlayıp tutulan kilit üzerinden
    /// (`durum_kilitli`) anında durum döner; kilit eldeyken `self.durum()` çağrılmaz.
    pub fn guncelleme_denetle_mesgul_durum(&self) -> Option<Durum> {
        let mut ic = self.ic_kilitle();
        if ic.test.suruyor || ic.guncelleme.indiriliyor {
            Some(self.durum_kilitli(&mut ic))
        } else {
            None
        }
    }

    pub async fn guncelleme_denetle_ic(
        self: &Arc<Self>,
        app: &AppHandle<Wry>,
        sessiz_hata: bool,
    ) -> Durum {
        if let Some(d) = self.guncelleme_denetle_mesgul_durum() {
            return d;
        }

        let updater = match app
            .updater_builder()
            .timeout(Duration::from_secs(15))
            .build()
        {
            Ok(u) => u,
            Err(e) => {
                if !sessiz_hata {
                    let mut ic = self.ic_kilitle();
                    ic.guncelleme.hata = Some(format!("Güncelleme denetlenemedi: {e}"));
                }
                self.it();
                return self.durum();
            }
        };

        match updater.check().await {
            Ok(Some(upd)) => {
                if upd.download_url.scheme() != "https" {
                    if !sessiz_hata {
                        let mut ic = self.ic_kilitle();
                        ic.guncelleme.hata =
                            Some("Güvenlik: güncelleme adresi HTTPS değil.".to_string());
                    }
                    self.it();
                    return self.durum();
                }
                let surum = upd.version.clone();
                if sessiz_hata
                    && self.ic_kilitle().ertelenen_surum.as_deref() == Some(surum.as_str())
                {
                    return self.durum();
                }
                *self
                    .bekleyen_guncelleme
                    .lock()
                    .unwrap_or_else(|e| e.into_inner()) = Some(upd);
                {
                    let mut ic = self.ic_kilitle();
                    ic.guncelleme.mevcut_surum = Some(surum);
                    ic.guncelleme.hata = None;
                }
            }
            Ok(None) => {
                *self
                    .bekleyen_guncelleme
                    .lock()
                    .unwrap_or_else(|e| e.into_inner()) = None;
                let mut ic = self.ic_kilitle();
                ic.guncelleme.mevcut_surum = None;
                ic.guncelleme.hata = None;
            }
            Err(e) => {
                if !sessiz_hata {
                    let mut ic = self.ic_kilitle();
                    ic.guncelleme.hata = Some(format!("Güncelleme denetlenemedi: {e}"));
                }
            }
        }
        self.it();
        self.durum()
    }

    pub async fn guncelleme_kur_ic(self: &Arc<Self>, app: &AppHandle<Wry>) -> Durum {
        {
            let mut ic = self.ic_kilitle();
            if self.test_engeli_kilitli(&mut ic) || ic.guncelleme.indiriliyor {
                return self.durum_kilitli(&mut ic);
            }
        }

        let upd = self
            .bekleyen_guncelleme
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        let Some(upd) = upd else {
            return self.durum();
        };

        if upd.download_url.scheme() != "https" {
            let mut ic = self.ic_kilitle();
            ic.guncelleme.hata = Some("Güvenlik: güncelleme adresi HTTPS değil.".to_string());
            self.it();
            return self.durum_kilitli(&mut ic);
        }

        {
            let mut ic = self.ic_kilitle();
            ic.guncelleme.indiriliyor = true;
            ic.guncelleme.hata = None;
        }
        self.it();

        // 1) İndir ve minisign imzasını bellekte doğrula (imza geçersizse diske hiçbir şey yazılmaz).
        let bytes = match upd.download(|_, _| {}, || {}).await {
            Ok(b) => b,
            Err(e) => {
                *self
                    .bekleyen_guncelleme
                    .lock()
                    .unwrap_or_else(|e| e.into_inner()) = Some(upd);
                let mut ic = self.ic_kilitle();
                ic.guncelleme.indiriliyor = false;
                ic.guncelleme.hata = Some(format!("Güncelleme indirilemedi veya doğrulanamadı: {e}"));
                drop(ic);
                self.it();
                return self.durum();
            }
        };

        // 2) İmza + PE başlığı ek doğrulaması.
        if let Err(e) = upd.verify(&bytes) {
            let mut ic = self.ic_kilitle();
            ic.guncelleme.indiriliyor = false;
            ic.guncelleme.hata = Some(format!("Güvenlik: güncelleme imzası geçersiz ({e})."));
            drop(ic);
            self.it();
            return self.durum();
        }
        if !bytes.starts_with(b"MZ") {
            let mut ic = self.ic_kilitle();
            ic.guncelleme.indiriliyor = false;
            ic.guncelleme.hata =
                Some("Güvenlik: indirilen güncelleme geçerli bir Windows kurulum dosyası değil.".to_string());
            drop(ic);
            self.it();
            return self.durum();
        }

        // 3) Korumalı kök içindeki yalnız yöneticilerin yazabildiği `guncelleme\` klasörüne yaz.
        let (guncelleme_klasor, kurulum_yolu) =
            match guncelleme_klasoru_hazirla(&self.veri, self.etkin_yonetici) {
                Ok(klasor) => {
                    let yol = klasor.join("KGate-Guncelleme.exe");
                    let yaz = OpenOptions::new()
                        .write(true)
                        .create_new(true)
                        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
                        .open(&yol)
                        .and_then(|mut f| f.write_all(&bytes));
                    match yaz {
                        Ok(()) => (klasor, yol),
                        Err(e) => {
                            let mut ic = self.ic_kilitle();
                            ic.guncelleme.indiriliyor = false;
                            ic.guncelleme.hata =
                                Some(format!("Güncelleme dosyası yazılamadı: {e}"));
                            drop(ic);
                            self.it();
                            return self.durum();
                        }
                    }
                }
                Err(e) => {
                    let mut ic = self.ic_kilitle();
                    ic.guncelleme.indiriliyor = false;
                    ic.guncelleme.hata = Some(e.to_string());
                    drop(ic);
                    self.it();
                    return self.durum();
                }
            };

        // 4) Çalışan motoru temizce durdur ve doğrulanmış NSIS kurulumunu pasif güncelleme kipinde başlat.
        {
            let mut ic = self.ic_kilitle();
            ic.iptal.kur();
            if ic.durum != "kapali" {
                ic.calis.durdur();
                self.durum_ayarla_kilitli(&mut ic, "kapali");
            }
        }

        // NSIS `$PLUGINSDIR` kullanıcı `%TMP%` altında açılmasın diye geçici dizini yalnız
        // yöneticilerin yazabildiği `guncelleme\` klasörüne sabitle.
        let baslat = Command::new(&kurulum_yolu)
            .args(["/P", "/UPDATE", "/R"])
            .current_dir(sistem32())
            .env("TEMP", &guncelleme_klasor)
            .env("TMP", &guncelleme_klasor)
            .spawn();
        if let Err(e) = baslat {
            let mut ic = self.ic_kilitle();
            ic.guncelleme.indiriliyor = false;
            ic.guncelleme.hata = Some(format!("Güncelleme kurulumu başlatılamadı: {e}"));
            drop(ic);
            self.it();
            return self.durum();
        }

        self.bitti.store(true, Ordering::SeqCst);
        self.kapandi.store(true, Ordering::SeqCst);
        app.exit(0);
        self.durum()
    }

    pub fn guncelleme_ertele(&self) -> Durum {
        *self
            .bekleyen_guncelleme
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = None;
        let mut ic = self.ic_kilitle();
        ic.ertelenen_surum = ic.guncelleme.mevcut_surum.take();
        ic.guncelleme.hata = None;
        self.durum_kilitli(&mut ic)
    }

    pub fn guncelleme_ayar(&self, ac: bool) -> Durum {
        let mut ic = self.ic_kilitle();
        ic.ayarlar.guncelleme_denetle = ac;
        let _ = ayar_kaydet(&self.ayar_dosyasi, &ic.ayarlar);
        self.durum_kilitli(&mut ic)
    }

    pub fn simgeleri_yukle(self: &Arc<Self>) {
        let adaylar: Vec<(String, Option<String>, Vec<String>)> = {
            let ic = self.ic_kilitle();
            let mut map: HashMap<String, (Option<String>, Vec<String>)> = ic
                .katalog
                .uygulamalar
                .iter()
                .map(|u| (u.id.clone(), (None, u.simge.clone())))
                .collect();
            for u in &ic.ayarlar.uygulamalar {
                if let Some(exe) = &u.exe {
                    map.insert(u.id.clone(), (Some(exe.clone()), Vec::new()));
                }
            }
            map.into_iter()
                .filter(|(k, _)| !ic.simgeler.contains_key(k))
                .map(|(k, (exe, simge))| (k, exe, simge))
                .collect()
        };

        let mut yeni = HashMap::new();
        for (kimlik, exe, simge) in adaylar {
            let bulunan = uygulama_exe(exe.as_deref(), &simge);
            let veri = simge_veri(bulunan.as_deref(), &self.simgeler_klasoru);
            yeni.insert(kimlik, veri);
        }

        if !yeni.is_empty() {
            let mut ic = self.ic_kilitle();
            ic.simgeler.extend(yeni);
        }
        self.it();
    }

    pub fn bekci_baslat(self: &Arc<Self>, olay: TekKopyaOlay) {
        let u = Arc::clone(self);
        thread::spawn(move || {
            while !u.bitti.load(Ordering::SeqCst) {
                if olay.bekle(1000) {
                    u.goster();
                }
                let mut degisti = false;
                let mut tepsi_g = None;
                {
                    let mut ic = u.ic_kilitle();
                    if ic.durum != "kapali" && !ic.calis.calisiyor() {
                        let cikti = ic.calis.son_cikti();
                        ic.calis.durdur();
                        u.durum_ayarla_kilitli(&mut ic, "kapali");
                        let ipucu = if yonetici_mi() {
                            ""
                        } else {
                            " Yönetici izni yok: uygulamayı kapatıp yeniden aç, 'Evet'e bas."
                        };
                        ic.hata = Some(HataBilgi {
                            metin: format!("Motor kendiliğinden kapandı.{ipucu}"),
                            cikti: if cikti.is_empty() {
                                "(çıktı yok)".to_string()
                            } else {
                                cikti
                            },
                        });
                        tepsi_g = Some((ic.durum.clone(), ic.ayarlar.dns.clone()));
                        degisti = true;
                    }
                }
                if let Some((d, dns)) = tepsi_g {
                    u.tepsi_guncelle(&d, &dns);
                }
                if degisti {
                    u.it();
                }
            }
        });
    }

    fn durum_kilitli(&self, ic: &mut IcDurum) -> Durum {
        ic.sira += 1;
        let liste = uygulamalar(&ic.ayarlar, &ic.katalog);
        let kapsam_bilgi = match kapsam(&ic.ayarlar, &ic.katalog) {
            Ok((tum, _)) => KapsamBilgi {
                tamam: true,
                tum,
                metin: if tum {
                    "Tüm sitelere uygulanıyor".to_string()
                } else {
                    "Yalnız açık uygulamalara uygulanıyor".to_string()
                },
            },
            Err(e) => KapsamBilgi {
                tamam: false,
                tum: false,
                metin: e,
            },
        };

        let var: HashSet<&str> = liste.iter().map(|u| u.id.as_str()).collect();
        let acik_sayisi = liste.iter().filter(|u| u.acik).count();

        let uyg_gorunum: Vec<UygGorunum> = liste
            .iter()
            .map(|u| UygGorunum {
                id: u.id.clone(),
                ad: u.ad.clone(),
                tur: u.tur.clone(),
                acik: u.acik,
                ozel: u.id.starts_with("ozel-"),
                adres: u.alanlar.len(),
                simge: ic.simgeler.get(&u.id).cloned().flatten(),
            })
            .collect();

        let eksik: Vec<EksikGorunum> = ic
            .katalog
            .uygulamalar
            .iter()
            .filter(|u| !var.contains(u.id.as_str()))
            .map(|u| EksikGorunum {
                id: u.id.clone(),
                ad: u.ad.clone(),
                simge: ic.simgeler.get(&u.id).cloned().flatten(),
            })
            .collect();

        let ozel_alanlar: Vec<OzelAlanGorunum> = ic
            .ayarlar
            .uygulamalar
            .iter()
            .filter(|u| u.id.starts_with("ozel-") && u.tur.as_deref() == Some("alan"))
            .map(|u| OzelAlanGorunum {
                id: u.id.clone(),
                ad: u.ad.clone().unwrap_or_else(|| u.id.clone()),
                alanlar: u.alanlar.clone().unwrap_or_default(),
            })
            .collect();

        let calisan = ic.calisan.clone().unwrap_or_else(|| CalisanBilgi {
            metin: if ic.durum == "kapali" {
                "Motor kapalı.".to_string()
            } else {
                "Okunuyor…".to_string()
            },
            ok: None,
            satir: String::new(),
        });

        Durum {
            sira: ic.sira,
            durum: ic.durum.clone(),
            hata: ic.hata.clone(),
            baska: ic.baska,
            not_mesaj: ic.not_mesaj.clone(),
            gorunur: ic.gorunur,
            animasyon: ic.ayarlar.animasyon,
            gorunum: ic.ayarlar.gorunum.clone(),
            otomatik: ic.otomatik_acik,
            guncelleme_denetle: ic.ayarlar.guncelleme_denetle,
            guncelleme: ic.guncelleme.clone(),
            komut: komut_metni(&ic.ayarlar, &ic.katalog, &self.blacklist_dosyasi),
            calisan,
            kapsam: kapsam_bilgi,
            acik_sayisi,
            uygulamalar: uyg_gorunum,
            eksik,
            ozel_alanlar,
            dns: ic
                .katalog
                .dns
                .iter()
                .map(|d| DnsGorunum {
                    id: d.id.clone(),
                    ad: d.ad.clone(),
                    aciklama: d.aciklama.clone(),
                })
                .collect(),
            dns_secili: ic.ayarlar.dns.clone(),
            profiller: ic
                .katalog
                .profiller
                .iter()
                .map(|p| ProfilGorunum {
                    id: p.id.clone(),
                    ad: p.ad.clone(),
                })
                .collect(),
            profil: ic.ayarlar.profil.clone(),
            test: ic.test.clone(),
            surum: SURUM.to_string(),
        }
    }

    pub fn durum(&self) -> Durum {
        let mut ic = self.ic_kilitle();
        self.durum_kilitli(&mut ic)
    }

    fn durum_ayarla_kilitli(&self, ic: &mut IcDurum, yeni: &str) {
        ic.durum = yeni.to_string();
        if yeni == "acik" || yeni == "kapali" {
            ic.motor_kilidi = None;
        }
        if yeni != "acik" {
            ic.calisan = None;
            if !ic.test.suruyor && !ic.test.tam {
                ic.test.sonuc = None;
            }
        }
    }

    fn test_engeli_kilitli(&self, ic: &mut IcDurum) -> bool {
        if !ic.test.suruyor {
            return false;
        }
        ic.not_mesaj = Some(NotBilgi {
            metin: if ic.test.tam {
                TEST_SURUYOR_TAM.to_string()
            } else {
                TEST_SURUYOR_KISA.to_string()
            },
            no: simdi_sn(),
        });
        true
    }

    fn baslat_kilitli(self: &Arc<Self>, ic: &mut IcDurum) -> bool {
        ic.hata = None;
        ic.motor_kilidi = None;
        if baska_calisiyor() {
            ic.baska = true;
            self.durum_ayarla_kilitli(ic, "kapali");
            let u = Arc::clone(self);
            thread::spawn(move || u.goster());
            return false;
        }

        let kilit = match motor_hazirla(&self.motor_klasoru, &self.veri) {
            Ok(k) => k,
            Err(e) => {
                ic.hata = Some(HataBilgi {
                    metin: e.to_string(),
                    cikti: String::new(),
                });
                self.durum_ayarla_kilitli(ic, "kapali");
                return false;
            }
        };

        let args = match komut_uret(&ic.ayarlar, &ic.katalog, &self.blacklist_dosyasi) {
            Ok(a) => a,
            Err(e) => {
                ic.hata = Some(HataBilgi {
                    metin: e,
                    cikti: String::new(),
                });
                self.durum_ayarla_kilitli(ic, "kapali");
                return false;
            }
        };

        if let Err(e) = blacklist_yaz(&ic.ayarlar, &ic.katalog, &self.blacklist_dosyasi) {
            ic.hata = Some(HataBilgi {
                metin: e,
                cikti: String::new(),
            });
            self.durum_ayarla_kilitli(ic, "kapali");
            return false;
        }

        let pid = match ic.calis.baslat(&kilit.exe, &args) {
            Ok(p) => p,
            Err(e) => {
                ic.hata = Some(HataBilgi {
                    metin:
                        "Motor açılamadı. Uygulamayı yönetici izniyle açtığından emin ol."
                            .to_string(),
                    cikti: e.to_string(),
                });
                self.durum_ayarla_kilitli(ic, "kapali");
                return false;
            }
        };

        // Üç motor dosyasının FILE_SHARE_READ tutamaçlarını durum "acik" olana (veya başarısız olana) kadar tut.
        ic.motor_kilidi = Some(kilit);
        ic.baslatma_no += 1;
        let no = ic.baslatma_no;
        self.durum_ayarla_kilitli(ic, "basliyor");

        // 1 sn sonra yaşıyorsa "acik" olarak onayla (ve motor kilidini bırak).
        let u1 = Arc::clone(self);
        thread::spawn(move || {
            thread::sleep(Duration::from_secs(1));
            let mut tepsi_g = None;
            {
                let mut ic = u1.ic_kilitle();
                if no == ic.baslatma_no && ic.durum == "basliyor" {
                    if ic.calis.calisiyor() {
                        u1.durum_ayarla_kilitli(&mut ic, "acik");
                        tepsi_g = Some((ic.durum.clone(), ic.ayarlar.dns.clone()));
                    } else {
                        ic.motor_kilidi = None;
                    }
                }
            }
            if let Some((d, dns)) = tepsi_g {
                u1.tepsi_guncelle(&d, &dns);
            }
            u1.it();
        });

        // ~1.5 sn sonra çalışan komut satırını sahip olunan süreç tutamacından (PowerShell olmadan) oku.
        let u2 = Arc::clone(self);
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(1500));
            let mut guncellendi = false;
            {
                let mut ic = u2.ic_kilitle();
                if no == ic.baslatma_no
                    && ic.calis.pid() == Some(pid)
                    && ic.calis.calisiyor()
                {
                    let satir = ic.calis.komut_oku();
                    let eslesti = komut_eslesiyor(&satir, &args);
                    calisan_kaydet(&u2.veri.join("calisan.txt"), pid, &satir, eslesti);
                    ic.calisan = Some(CalisanBilgi {
                        ok: Some(eslesti),
                        satir: if satir.is_empty() {
                            "(boş)".to_string()
                        } else {
                            satir
                        },
                        metin: if eslesti {
                            format!("✓ Üretilen komutla aynı (PID {pid})")
                        } else {
                            format!("✗ Üretilen komuttan farklı ya da okunamadı (PID {pid})")
                        },
                    });
                    guncellendi = true;
                }
            }
            if guncellendi {
                u2.it();
            }
        });

        true
    }

    fn ayar_degisti_kilitli(self: &Arc<Self>, ic: &mut IcDurum, yeniden_baslat: bool) {
        let _ = ayar_kaydet(&self.ayar_dosyasi, &ic.ayarlar);
        if yeniden_baslat && ic.durum != "kapali" {
            ic.calis.durdur();
            ic.durum = "kapali".to_string();
            if self.baslat_kilitli(ic) {
                ic.not_mesaj = Some(NotBilgi {
                    metin: NOT_DEGISTI.to_string(),
                    no: simdi_sn(),
                });
            }
        }
    }

    fn degistir<F>(self: &Arc<Self>, islem: F, yeniden_baslat: bool) -> Durum
    where
        F: FnOnce(&mut IcDurum) -> bool,
    {
        let (durum_sonuc, tepsi_g) = {
            let mut ic = self.ic_kilitle();
            let mut tg = None;
            if !self.test_engeli_kilitli(&mut ic) && islem(&mut ic) {
                self.ayar_degisti_kilitli(&mut ic, yeniden_baslat);
                tg = Some((ic.durum.clone(), ic.ayarlar.dns.clone()));
            }
            (self.durum_kilitli(&mut ic), tg)
        };
        if let Some((d, dns)) = tepsi_g {
            self.tepsi_guncelle(&d, &dns);
        }
        durum_sonuc
    }

    // ---------- Eylemler ----------

    pub fn ac_kapa(self: &Arc<Self>) -> Durum {
        let (durum_sonuc, tepsi_g) = {
            let mut ic = self.ic_kilitle();
            let mut tg = None;
            if !self.test_engeli_kilitli(&mut ic) {
                if ic.durum != "kapali" {
                    ic.calis.durdur();
                    self.durum_ayarla_kilitli(&mut ic, "kapali");
                } else {
                    self.baslat_kilitli(&mut ic);
                }
                tg = Some((ic.durum.clone(), ic.ayarlar.dns.clone()));
            }
            (self.durum_kilitli(&mut ic), tg)
        };
        if let Some((d, dns)) = tepsi_g {
            self.tepsi_guncelle(&d, &dns);
        }
        durum_sonuc
    }

    pub fn dns_sec(self: &Arc<Self>, kimlik: &str) -> Durum {
        self.degistir(
            |ic| {
                if ic.ayarlar.dns == kimlik || !ic.katalog.dns.iter().any(|d| d.id == kimlik) {
                    return false;
                }
                ic.ayarlar.dns = kimlik.to_string();
                true
            },
            true,
        )
    }

    pub fn profil_sec(self: &Arc<Self>, kimlik: &str) -> Durum {
        self.degistir(
            |ic| {
                if ic.ayarlar.profil == kimlik
                    || !ic.katalog.profiller.iter().any(|p| p.id == kimlik)
                {
                    return false;
                }
                ic.ayarlar.profil = kimlik.to_string();
                true
            },
            true,
        )
    }

    pub fn calisana_don(self: &Arc<Self>) -> Durum {
        self.degistir(
            |ic| {
                ic.ayarlar.profil = ic.katalog.profiller[0].id.clone();
                ic.ayarlar.dns = ic.katalog.dns[0].id.clone();
                true
            },
            true,
        )
    }

    pub fn uyg_degis(self: &Arc<Self>, kimlik: &str, acik: bool) -> Durum {
        self.degistir(
            |ic| {
                if let Some(u) = ic.ayarlar.uygulamalar.iter_mut().find(|u| u.id == kimlik) {
                    if u.acik == acik {
                        return false;
                    }
                    u.acik = acik;
                    true
                } else {
                    false
                }
            },
            true,
        )
    }

    pub fn uyg_kaldir(self: &Arc<Self>, kimlik: &str) -> Durum {
        self.degistir(
            |ic| {
                if kimlik == "hepsi" {
                    return false;
                }
                let once = ic.ayarlar.uygulamalar.len();
                ic.ayarlar.uygulamalar.retain(|u| u.id != kimlik);
                ic.ayarlar.uygulamalar.len() != once
            },
            true,
        )
    }

    pub fn uyg_ekle_katalog(self: &Arc<Self>, kimlik: &str) -> Durum {
        self.degistir(
            |ic| {
                if ic.ayarlar.uygulamalar.iter().any(|u| u.id == kimlik)
                    || !ic.katalog.uygulamalar.iter().any(|u| u.id == kimlik)
                {
                    return false;
                }
                ic.ayarlar.uygulamalar.push(AyarUygulama {
                    id: kimlik.to_string(),
                    acik: true,
                    ad: None,
                    tur: None,
                    alanlar: None,
                    exe: None,
                });
                true
            },
            true,
        )
    }

    pub fn uyg_ekle_ozel(
        self: &Arc<Self>,
        ad: &str,
        tarayici: bool,
        alanlar: &str,
        exe: Option<String>,
    ) -> Value {
        let ad: String = ad.trim().chars().take(60).collect();
        let liste = alan_temizle(alanlar);
        if ad.is_empty() {
            return json!({ "uyari": "Bir ad yaz." });
        }
        if !tarayici && liste.is_empty() {
            return json!({ "uyari": "En az bir adres yaz ya da tarayıcı olarak işaretle." });
        }
        let gecerli_exe = exe
            .and_then(|e| yerel_sabit_exe(&e))
            .map(|p| p.to_string_lossy().into_owned());
        let exe_var = gecerli_exe.is_some();
        let giris = AyarUygulama {
            id: format!("ozel-{}", simdi_ms()),
            acik: true,
            ad: Some(ad),
            tur: Some(if tarayici { "tarayici" } else { "alan" }.to_string()),
            alanlar: Some(liste),
            exe: gecerli_exe,
        };
        let sonuc = self.degistir(
            |ic| {
                ic.ayarlar.uygulamalar.push(giris);
                true
            },
            true,
        );
        if exe_var {
            let u = Arc::clone(self);
            thread::spawn(move || u.simgeleri_yukle());
        }
        serde_json::to_value(sonuc).unwrap_or(Value::Null)
    }

    pub fn alanlari_kaydet(self: &Arc<Self>, kimlik: &str, metin: &str) -> Durum {
        let temiz = alan_temizle(metin);
        self.degistir(
            |ic| {
                if let Some(u) = ic.ayarlar.uygulamalar.iter_mut().find(|u| u.id == kimlik) {
                    u.alanlar = Some(temiz);
                    true
                } else {
                    false
                }
            },
            true,
        )
    }

    pub fn animasyon_ayarla(&self, ac: bool) -> Durum {
        let mut ic = self.ic_kilitle();
        ic.ayarlar.animasyon = ac;
        let _ = ayar_kaydet(&self.ayar_dosyasi, &ic.ayarlar);
        self.durum_kilitli(&mut ic)
    }

    pub fn gorunum_ayarla(&self, deger: &str) -> Durum {
        let temiz = match deger {
            "koyu" | "acik" | "sistem" => deger,
            _ => "sistem",
        };
        let mut ic = self.ic_kilitle();
        ic.ayarlar.gorunum = temiz.to_string();
        let _ = ayar_kaydet(&self.ayar_dosyasi, &ic.ayarlar);
        self.durum_kilitli(&mut ic)
    }

    pub fn otomatik_degistir(&self, ac: bool) -> Durum {
        let mut metin =
            "Windows açılış ayarı değiştirilemedi. Uygulama yönetici izniyle mi açık?".to_string();
        let tamam = match otomatik_ayarla(ac) {
            Ok(ok) => ok,
            Err(e) => {
                metin = e.to_string();
                false
            }
        };
        let oto_yeni = otomatik_durum();
        let mut ic = self.ic_kilitle();
        if !tamam {
            ic.hata = Some(HataBilgi {
                metin,
                cikti: String::new(),
            });
        }
        ic.otomatik_acik = oto_yeni;
        self.durum_kilitli(&mut ic)
    }

    pub fn baskasini_durdur_cmd(&self) -> Durum {
        let mut ic = self.ic_kilitle();
        if !self.test_engeli_kilitli(&mut ic) {
            if crate::cekirdek::baskasini_durdur() {
                ic.baska = false;
            } else {
                ic.hata = Some(HataBilgi {
                    metin: "Çalışan motor durdurulamadı. Onu açtığın pencereyi kapat.".to_string(),
                    cikti: String::new(),
                });
            }
        }
        self.durum_kilitli(&mut ic)
    }

    pub fn hata_kapat(&self) -> Durum {
        let mut ic = self.ic_kilitle();
        ic.hata = None;
        self.durum_kilitli(&mut ic)
    }

    // ---------- Bağlantı testi ----------

    pub fn test_basla(self: &Arc<Self>, tam: bool, hiz_olc: bool) -> Durum {
        let baslatma = {
            let mut ic = self.ic_kilitle();
            if ic.test.suruyor {
                return self.durum_kilitli(&mut ic);
            }
            let hata = if tam && ic.baska {
                Some("Motor başka bir yerden çalışıyor. Önce onu durdur.".to_string())
            } else if tam {
                kapsam(&ic.ayarlar, &ic.katalog).err()
            } else {
                None
            };
            if let Some(h) = hata {
                ic.test = TestDurum {
                    suruyor: false,
                    tam,
                    metin: h,
                    hostlar: Vec::new(),
                    sonuc: Some("yok".to_string()),
                    adim: 0,
                    toplam: 0,
                };
                return self.durum_kilitli(&mut ic);
            }

            let iptal = IptalOlayi::yeni();
            ic.iptal = Arc::clone(&iptal);
            ic.test = TestDurum {
                suruyor: true,
                tam,
                metin: "Hazırlanıyor…".to_string(),
                hostlar: Vec::new(),
                sonuc: None,
                adim: 0,
                toplam: 0,
            };

            let hedefler = test_hedefleri(&ic.ayarlar, &ic.katalog);
            let secili = ic.ayarlar.profil.clone();
            let secili_dns = ic.ayarlar.dns.clone();
            let acikti = ic.durum != "kapali";
            let profiller: Vec<(String, String)> = ic
                .katalog
                .profiller
                .iter()
                .map(|p| {
                    let kisa = p.ad.split(" (").next().unwrap_or(&p.ad).to_string();
                    (p.id.clone(), kisa)
                })
                .collect();
            let dnsler: Vec<(String, String, bool)> = ic
                .katalog
                .dns
                .iter()
                .map(|d| (d.id.clone(), d.ad.clone(), d.otomatik_secilebilir))
                .collect();
            let durum = self.durum_kilitli(&mut ic);
            (
                durum,
                (hedefler, secili, secili_dns, acikti, profiller, dnsler, iptal),
            )
        };

        let (durum, (hedefler, secili, secili_dns, acikti, profiller, dnsler, iptal)) = baslatma;
        let u = Arc::clone(self);
        thread::spawn(move || {
            u.test_isci(
                tam, hedefler, secili, secili_dns, acikti, profiller, dnsler, hiz_olc, iptal,
            );
        });
        durum
    }

    pub fn test_iptal(&self) -> Durum {
        let mut ic = self.ic_kilitle();
        if ic.test.suruyor && !ic.iptal.kurulu_mu() {
            ic.iptal.kur();
            ic.test.metin = "İptal ediliyor…".to_string();
        }
        self.durum_kilitli(&mut ic)
    }

    fn test_bildir(&self, degisen: TestBildirim) {
        {
            let mut ic = self.ic_kilitle();
            if let Some(m) = degisen.metin {
                ic.test.metin = m;
            }
            if let Some(s) = degisen.satirlar {
                ic.test.hostlar = s;
            }
            if let Some(a) = degisen.adim {
                ic.test.adim = a;
            }
            if let Some(t) = degisen.toplam {
                ic.test.toplam = t;
            }
        }
        self.it();
    }

    #[allow(clippy::too_many_arguments)]
    fn test_isci(
        self: &Arc<Self>,
        tam: bool,
        hedefler: Vec<String>,
        secili: String,
        secili_dns: String,
        acikti: bool,
        profiller: Vec<(String, String)>,
        dnsler: Vec<(String, String, bool)>,
        hiz_olc: bool,
        iptal: Arc<IptalOlayi>,
    ) {
        struct TestSuruyorKoruyucu<'a>(&'a Uygulama);
        impl Drop for TestSuruyorKoruyucu<'_> {
            fn drop(&mut self) {
                let mut ic = self.0.ic.lock().unwrap_or_else(|e| e.into_inner());
                if ic.test.suruyor {
                    ic.test.suruyor = false;
                }
                drop(ic);
                self.0.it();
            }
        }
        let _koruyucu = TestSuruyorKoruyucu(self);

        let (sonuc, metin) = if tam {
            let baslangic = Instant::now();
            let r = ayar_ara(
                &profiller,
                &dnsler,
                &secili,
                &secili_dns,
                acikti,
                &hedefler,
                |h| baglanti_dene(h, Duration::from_secs(4)),
                |p, d, a| self.test_uygula(p, d, a, &iptal),
                || iptal.kurulu_mu(),
                |b| self.test_bildir(b),
                hiz_olc,
                || baslangic.elapsed().as_secs_f64(),
            );
            (r.sonuc, r.metin)
        } else {
            let s = sina(
                &hedefler,
                |h| baglanti_dene(h, Duration::from_secs(4)),
                || iptal.kurulu_mu(),
                |b| self.test_bildir(b),
            );
            let iyi = s.as_ref().is_some_and(|v| !v.is_empty() && v.iter().all(|(_, ok)| *ok));
            if iyi {
                ("iyi".to_string(), "Siteler açılıyor ✓".to_string())
            } else {
                (
                    "kotu".to_string(),
                    "Site açılmadı ✗ — Ayarlar'dan 'En iyi ayarı bul'u dene".to_string(),
                )
            }
        };

        {
            let mut ic = self.ic_kilitle();
            ic.test.suruyor = false;
            if sonuc == "bulundu" {
                ic.test.adim = ic.test.toplam;
            }
            ic.test.sonuc = Some(sonuc);
            ic.test.metin = metin;
        }
        self.it();
    }

    fn test_uygula(
        self: &Arc<Self>,
        profil: &str,
        dns: &str,
        acik: bool,
        iptal: &IptalOlayi,
    ) -> bool {
        let (basladi, tepsi_g) = {
            let mut ic = self.ic_kilitle();
            if self.bitti.load(Ordering::SeqCst) {
                return false;
            }
            if ic.ayarlar.profil != profil || ic.ayarlar.dns != dns {
                ic.ayarlar.profil = profil.to_string();
                ic.ayarlar.dns = dns.to_string();
                let _ = ayar_kaydet(&self.ayar_dosyasi, &ic.ayarlar);
            }
            if ic.durum != "kapali" || ic.calis.calisiyor() {
                ic.calis.durdur();
                self.durum_ayarla_kilitli(&mut ic, "kapali");
            }
            let b = if acik { self.baslat_kilitli(&mut ic) } else { true };
            (b, (ic.durum.clone(), ic.ayarlar.dns.clone()))
        };
        self.tepsi_guncelle(&tepsi_g.0, &tepsi_g.1);
        self.it();

        if !acik || !basladi {
            return basladi;
        }
        iptal.bekle(Duration::from_secs(2));
        dns_temizle();
        let mut ic = self.ic_kilitle();
        ic.calis.calisiyor()
    }

    // ---------- Pencere ----------

    pub fn gorunurluk(&self, gorunur: bool) {
        {
            let mut ic = self.ic_kilitle();
            if ic.gorunur == gorunur {
                return;
            }
            ic.gorunur = gorunur;
        }
        self.it();
    }

    pub fn gizle(&self) {
        if self.kapandi.load(Ordering::SeqCst) {
            return;
        }
        if let Some(app) = self.app_kilitle().as_ref() {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.hide();
            }
        }
        self.gorunurluk(false);
    }

    pub fn goster(&self) {
        if self.kapandi.load(Ordering::SeqCst) {
            return;
        }
        if let Some(app) = self.app_kilitle().as_ref() {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.show();
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }
        self.gorunurluk(true);
    }

    pub fn cikis(&self) {
        self.bitti.store(true, Ordering::SeqCst);
        {
            let mut ic = self.ic_kilitle();
            ic.iptal.kur();
            if ic.durum != "kapali" {
                ic.calis.durdur();
                self.durum_ayarla_kilitli(&mut ic, "kapali");
            }
        }
        self.kapandi.store(true, Ordering::SeqCst);
        self.it();
        if let Some(app) = self.app_kilitle().as_ref() {
            app.exit(0);
        }
    }

    pub fn tepsi_kur(self: &Arc<Self>, app: &AppHandle<Wry>) -> tauri::Result<()> {
        let (dns_liste, dns_secili) = {
            let ic = self.ic_kilitle();
            let l: Vec<(String, String)> = ic
                .katalog
                .dns
                .iter()
                .map(|d| (d.id.clone(), d.ad.clone()))
                .collect();
            (l, ic.ayarlar.dns.clone())
        };

        let ac_item = MenuItem::with_id(app, "ac", "Aç", true, None::<&str>)?;
        let durum_item = MenuItem::with_id(app, "ac_kapa", "Başlat", true, None::<&str>)?;
        let cikis_item = MenuItem::with_id(app, "cikis", "Çıkış", true, None::<&str>)?;

        let mut dns_items = Vec::with_capacity(dns_liste.len());
        let mut dns_refs: Vec<&dyn tauri::menu::IsMenuItem<Wry>> = Vec::with_capacity(dns_liste.len());
        for (id, ad) in &dns_liste {
            let item = CheckMenuItem::with_id(
                app,
                format!("dns:{id}"),
                ad,
                true,
                id == &dns_secili,
                None::<&str>,
            )?;
            dns_items.push((id.clone(), item));
        }
        for (_, item) in &dns_items {
            dns_refs.push(item);
        }
        let dns_alt = Submenu::with_id_and_items(app, "dns_menu", "DNS", true, &dns_refs)?;

        let menu = Menu::with_items(app, &[&ac_item, &durum_item, &dns_alt, &cikis_item])?;

        let u_menu = Arc::clone(self);
        let u_click = Arc::clone(self);

        let tray = TrayIconBuilder::with_id("kgate-tray")
            .icon(tepsi_ikon(false))
            .tooltip(format!("{BASLIK} — Kapalı"))
            .menu(&menu)
            .show_menu_on_left_click(false)
            .on_menu_event(move |_app, event| {
                let id = event.id().as_ref();
                if id == "ac" {
                    u_menu.goster();
                } else if id == "ac_kapa" {
                    let u = Arc::clone(&u_menu);
                    thread::spawn(move || {
                        u.ac_kapa();
                        u.it();
                    });
                } else if id == "cikis" {
                    u_menu.cikis();
                } else if let Some(dns_id) = id.strip_prefix("dns:") {
                    let u = Arc::clone(&u_menu);
                    let dns_id = dns_id.to_string();
                    thread::spawn(move || {
                        u.dns_sec(&dns_id);
                        u.it();
                    });
                }
            })
            .on_tray_icon_event(move |_tray, event| {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } = event
                {
                    u_click.goster();
                }
            })
            .build(app)?;

        *self.tepsi.lock().unwrap_or_else(|e| e.into_inner()) = Some(TepsiKontrol {
            tray,
            durum_item,
            dns_items,
        });
        Ok(())
    }

    pub fn pencere_kur(self: &Arc<Self>, app: &AppHandle<Wry>) -> tauri::Result<()> {
        let koyu = self.baslangic_koyu();
        let (r, g, b) = if koyu { ZEMIN_KOYU } else { ZEMIN_ACIK };

        let webview_dir = webview_veri_klasoru(&self.veri, self.etkin_yonetici)
            .map_err(tauri::Error::Io)?;

        let pencere = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
            .title(BASLIK)
            .inner_size(764.0, 461.0)
            .resizable(false)
            .visible(!self.tepside)
            .background_color(Color(r, g, b, 255))
            .data_directory(webview_dir)
            .on_navigation(|url| {
                gezinme_izinli_mi(url.scheme(), url.host_str(), url.port())
            })
            .on_new_window(|_, _| NewWindowResponse::Deny)
            .on_download(|_, _| false)
            .zoom_hotkeys_enabled(false)
            .build()?;

        if let Ok(hwnd) = pencere.hwnd() {
            baslik_cubugu_ayarla(hwnd.0 as HWND, koyu);
        }

        let u_evt = Arc::clone(self);
        let w_evt = pencere.clone();
        pencere.on_window_event(move |event| match event {
            WindowEvent::CloseRequested { api, .. } => {
                if !u_evt.kapandi.load(Ordering::SeqCst) {
                    api.prevent_close();
                    u_evt.gizle();
                }
            }
            WindowEvent::Resized(_) | WindowEvent::Focused(_) => {
                let gorunur = w_evt.is_visible().unwrap_or(false)
                    && !w_evt.is_minimized().unwrap_or(false);
                u_evt.gorunurluk(gorunur);
            }
            _ => {}
        });

        Ok(())
    }
}

// ---------- Tauri komutları (arayuz.py class Api ile 1-1 eşleşir) ----------

pub type AppState = Arc<Uygulama>;

#[tauri::command]
pub fn hazir(state: State<'_, AppState>) -> Durum {
    state.durum()
}

#[tauri::command]
pub fn ac_kapa(state: State<'_, AppState>) -> Durum {
    state.inner().ac_kapa()
}

#[tauri::command]
pub fn dns_sec(state: State<'_, AppState>, kimlik: String) -> Durum {
    state.inner().dns_sec(&kimlik)
}

#[tauri::command]
pub fn profil_sec(state: State<'_, AppState>, kimlik: String) -> Durum {
    state.inner().profil_sec(&kimlik)
}

#[tauri::command]
pub fn calisana_don(state: State<'_, AppState>) -> Durum {
    state.inner().calisana_don()
}

#[tauri::command]
pub fn uyg_degis(state: State<'_, AppState>, kimlik: String, acik: bool) -> Durum {
    state.inner().uyg_degis(&kimlik, acik)
}

#[tauri::command]
pub fn uyg_kaldir(state: State<'_, AppState>, kimlik: String) -> Durum {
    state.inner().uyg_kaldir(&kimlik)
}

#[tauri::command]
pub fn uyg_ekle_katalog(state: State<'_, AppState>, kimlik: String) -> Durum {
    state.inner().uyg_ekle_katalog(&kimlik)
}

#[tauri::command]
pub fn uyg_ekle_ozel(
    state: State<'_, AppState>,
    ad: String,
    tarayici: bool,
    alanlar: String,
    exe: Option<String>,
) -> Value {
    state.inner().uyg_ekle_ozel(&ad, tarayici, &alanlar, exe)
}

#[tauri::command]
pub async fn exe_sec(
    app: AppHandle<Wry>,
    state: State<'_, AppState>,
) -> Result<Option<ExeSecSonuc>, String> {
    let hwnd_val = app
        .get_webview_window("main")
        .and_then(|w| w.hwnd().ok())
        .map(|h| h.0 as isize)
        .unwrap_or(0);
    let simge_klasor = state.simgeler_klasoru.clone();

    tauri::async_runtime::spawn_blocking(move || {
        let secilen = exe_sec_dialog(hwnd_val as HWND)?;
        let yol = yerel_sabit_exe(&secilen.to_string_lossy())?;
        let ad = yol
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();
        let simge = simge_veri(Some(&yol), &simge_klasor);
        Some(ExeSecSonuc {
            yol: yol.to_string_lossy().into_owned(),
            ad,
            simge,
        })
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn alanlari_kaydet(state: State<'_, AppState>, kimlik: String, metin: String) -> Durum {
    state.inner().alanlari_kaydet(&kimlik, &metin)
}

#[tauri::command]
pub fn otomatik(state: State<'_, AppState>, ac: bool) -> Durum {
    state.otomatik_degistir(ac)
}

#[tauri::command]
pub fn animasyon(state: State<'_, AppState>, ac: bool) -> Durum {
    state.animasyon_ayarla(ac)
}

#[tauri::command]
pub fn gorunum(state: State<'_, AppState>, deger: String) -> Durum {
    state.gorunum_ayarla(&deger)
}

#[tauri::command]
pub fn tema(app: AppHandle<Wry>, koyu: bool) {
    if let Some(w) = app.get_webview_window("main") {
        if let Ok(hwnd) = w.hwnd() {
            baslik_cubugu_ayarla(hwnd.0 as HWND, koyu);
        }
    }
}

#[tauri::command]
pub fn baskasini_durdur(state: State<'_, AppState>) -> Durum {
    state.baskasini_durdur_cmd()
}

#[tauri::command]
pub fn hata_kapat(state: State<'_, AppState>) -> Durum {
    state.hata_kapat()
}

#[tauri::command]
pub fn lisanslar() -> Vec<(String, String)> {
    crate::cekirdek::lisanslar()
}

#[tauri::command(rename_all = "snake_case")]
pub fn test_bul(state: State<'_, AppState>, hiz_olc: Option<bool>) -> Durum {
    state.inner().test_basla(true, hiz_olc.unwrap_or(false))
}

#[tauri::command]
pub fn test_sina(state: State<'_, AppState>) -> Durum {
    state.inner().test_basla(false, false)
}

#[tauri::command]
pub fn test_iptal(state: State<'_, AppState>) -> Durum {
    state.test_iptal()
}

#[tauri::command]
pub fn guncelleme_ayar(state: State<'_, AppState>, ac: bool) -> Durum {
    state.guncelleme_ayar(ac)
}

#[tauri::command]
pub async fn guncelleme_denetle(app: AppHandle<Wry>, state: State<'_, AppState>) -> Result<Durum, String> {
    Ok(state.inner().guncelleme_denetle_ic(&app, false).await)
}

#[tauri::command]
pub async fn guncelleme_kur(app: AppHandle<Wry>, state: State<'_, AppState>) -> Result<Durum, String> {
    Ok(state.inner().guncelleme_kur_ic(&app).await)
}

#[tauri::command]
pub fn guncelleme_ertele(state: State<'_, AppState>) -> Durum {
    state.guncelleme_ertele()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::mpsc;

    #[test]
    fn guncelleme_denetle_test_suruyorken_kilitlenmez() {
        let gecici = std::env::temp_dir().join(format!(
            "kgate_deadlock_reg_{}_{}",
            std::process::id(),
            simdi_sn()
        ));
        let _ = fs::create_dir_all(&gecici);
        let u = Uygulama::yeni(gecici.clone(), true, false).expect("Uygulama::yeni");

        // Başlangıçta test de indirme de sürmüyor: meşgul erken dönüşü None olmalı.
        assert!(u.guncelleme_denetle_mesgul_durum().is_none());

        // Bağlantı testi sürerken çağrıldığında kendini kilitlemeden (deadlock olmadan) Durum dönmeli.
        {
            let mut ic = u.ic_kilitle();
            ic.test.suruyor = true;
        }
        let u_cl = Arc::clone(&u);
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let sonuc = u_cl.guncelleme_denetle_mesgul_durum();
            let _ = tx.send(sonuc);
        });
        let durum = rx
            .recv_timeout(Duration::from_secs(2))
            .expect("guncelleme_denetle test sürerken kilitlendi (deadlock)!")
            .expect("test sürerken erken Durum dönmeliydi");
        assert!(durum.test.suruyor);

        // Güncelleme indiriliyorken de kilitlenmeden erken Durum dönmeli.
        {
            let mut ic = u.ic_kilitle();
            ic.test.suruyor = false;
            ic.guncelleme.indiriliyor = true;
        }
        let u_cl2 = Arc::clone(&u);
        let (tx2, rx2) = mpsc::channel();
        thread::spawn(move || {
            let sonuc = u_cl2.guncelleme_denetle_mesgul_durum();
            let _ = tx2.send(sonuc);
        });
        let durum2 = rx2
            .recv_timeout(Duration::from_secs(2))
            .expect("guncelleme_denetle indirme sürerken kilitlendi (deadlock)!")
            .expect("indirme sürerken erken Durum dönmeliydi");
        assert!(durum2.guncelleme.indiriliyor);

        let _ = fs::remove_dir_all(&gecici);
    }
}
