//! Veri klasörü güvenliği: SID tabanlı ACL, reparse point denetimi, hardlink temizliği,
//! özyinelemesiz kilitleme, SDDL çözümleme, tutamaç tabanlı silme, yerel sabit yol
//! doğrulaması ve korumalı konum denetimi.

use std::collections::HashSet;
use std::ffi::{c_void, OsStr, OsString};
use std::fs;
use std::io;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::ptr::{addr_of, null, null_mut};
use std::time::{SystemTime, UNIX_EPOCH};

use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, LocalFree, ERROR_ACCESS_DENIED, ERROR_FILE_NOT_FOUND,
    ERROR_NO_MORE_FILES, HANDLE, HLOCAL, INVALID_HANDLE_VALUE, LUID,
};
use windows_sys::Win32::Security::Authorization::{
    ConvertSecurityDescriptorToStringSecurityDescriptorW,
    ConvertStringSecurityDescriptorToSecurityDescriptorW, GetSecurityInfo, SetSecurityInfo,
    SE_FILE_OBJECT,
};
use windows_sys::Win32::Security::{
    AdjustTokenPrivileges, GetSecurityDescriptorDacl, GetSecurityDescriptorOwner,
    LookupPrivilegeValueW, ACL, DACL_SECURITY_INFORMATION, LUID_AND_ATTRIBUTES,
    OWNER_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID,
    SECURITY_ATTRIBUTES, SE_PRIVILEGE_ENABLED, SE_RESTORE_NAME, SE_TAKE_OWNERSHIP_NAME,
    TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateDirectoryW, CreateFileW, FileBasicInfo, FileDispositionInfo, FileDispositionInfoEx,
    FileFullDirectoryInfo, FileRenameInfo, GetDriveTypeW, GetFileAttributesW,
    GetFileInformationByHandle, GetFileInformationByHandleEx, GetFullPathNameW,
    SetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION, DELETE, FILE_ATTRIBUTE_DIRECTORY,
    FILE_ATTRIBUTE_READONLY, FILE_ATTRIBUTE_REPARSE_POINT, FILE_BASIC_INFO,
    FILE_DISPOSITION_FLAG_DELETE, FILE_DISPOSITION_FLAG_IGNORE_READONLY_ATTRIBUTE,
    FILE_DISPOSITION_FLAG_POSIX_SEMANTICS, FILE_DISPOSITION_INFO, FILE_DISPOSITION_INFO_EX,
    FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_FULL_DIR_INFO,
    FILE_LIST_DIRECTORY, FILE_READ_ATTRIBUTES, FILE_READ_DATA, FILE_RENAME_INFO,
    FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_WRITE_ATTRIBUTES,
    INVALID_FILE_ATTRIBUTES, OPEN_EXISTING, READ_CONTROL, SYNCHRONIZE, WRITE_DAC, WRITE_OWNER,
};

#[link(name = "kernel32")]
extern "system" {
    fn ReadFile(
        hfile: HANDLE,
        lpbuffer: *mut u8,
        nnumberofbytestoread: u32,
        lpnumberofbytesread: *mut u32,
        lpoverlapped: *mut c_void,
    ) -> i32;
}
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows_sys::Win32::System::WindowsProgramming::DRIVE_FIXED;

use super::gorev::{eski_gorev_tasi, otomatik_ayarla};
use super::katalog::{ayar_dogrula, katalog_yukle};
use super::{calistir, gecis_klasoru, MotorHatasi, AD, BASLIK, MOTOR_DOSYALARI};

/// Yerleşik SID'ler (Türkçe Windows'ta grup adları yerelleştirilmiş olduğu için SID kullanılır).
pub const KORUMALI_HAKLAR: [&str; 3] = [
    "*S-1-5-18:(OI)(CI)(F)",       // NT AUTHORITY\SYSTEM: tam
    "*S-1-5-32-544:(OI)(CI)(F)",   // BUILTIN\Administrators: tam
    "*S-1-5-32-545:(OI)(CI)(RX)",  // BUILTIN\Users: yalnız oku + çalıştır
];
pub const YONETICILER: &str = "*S-1-5-32-544";

/// Kök klasöre atomik olarak uygulanan SDDL: sahip Yöneticiler, devralma kapalı, tam 3 ACE.
pub const KORUMALI_KOK_SDDL: &str =
    "O:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)";

/// 1.2.x yükseltme geçiş klasörüne uygulanan yalnız yönetici SDDL'i (`Users` erişimi yok).
pub const KORUMALI_GECIS_SDDL: &str = "O:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)";

pub const KOK_DOSYALARI: [&str; 4] = [
    "ayarlar.json",
    "ayarlar.json.bozuk",
    "blacklist.txt",
    "calisan.txt",
];
pub const WEBVIEW: &str = "webview";

pub const KORUMALI_ACE: [&str; 3] = [
    "(A;OICI;FA;;;SY)",
    "(A;OICI;FA;;;BA)",
    "(A;OICI;0x1200a9;;;BU)",
];

pub const KORUMALI_GECIS_ACE: [&str; 2] = [
    "(A;OICI;FA;;;SY)",
    "(A;OICI;FA;;;BA)",
];

/// Yöneticiler, SYSTEM, TrustedInstaller.
pub const GUVENILIR_SID: [&str; 3] = [
    "BA",
    "SY",
    "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464",
];

/// Üst klasörlerde tehlikeli haklar: silme/alt öğe silme, izin/sahip değiştirme, genel yazma.
pub const UST_YAZMA: u32 =
    0x10000 | 0x40 | 0x40000 | 0x80000 | 0x10000000 | 0x40000000 | 0x02000000;
/// Uygulama klasörü ve altındaki her şeyde ek olarak dosya/klasör ekleme (DLL bırakma).
pub const YAZMA: u32 = UST_YAZMA | 0x2 | 0x4;

pub const KURULU_DEGIL: &str = concat!(
    "“Windows açılınca başlat” yalnız kurulu sürümde çalışır. ",
    "KGate",
    "'i kurulum dosyasıyla (",
    "KGate",
    "-Kurulum) kur ve Başlat menüsünden aç. Bu kopya yönetici olmayan programların da değiştirebildiği bir klasörde."
);

// KURULU_DEGIL içindeki AD/BASLIK sabitlerinin eşleşmesini derleme zamanında doğrula.
const _: () = {
    assert!(AD.len() == 5);
    assert!(BASLIK.len() == 5);
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OgeTuru {
    Bag,
    Klasor,
    Dosya,
}

struct Tutamac(HANDLE);

impl Drop for Tutamac {
    fn drop(&mut self) {
        if !self.0.is_null() && self.0 != INVALID_HANDLE_VALUE {
            unsafe { CloseHandle(self.0) };
        }
    }
}

pub(crate) fn wide_null(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}

/// Klasör/dosya bir junction ya da symlink mi (reparse point). Kırık bağlantıda da true döner.
pub fn baglanti_mi(yol: &Path) -> bool {
    let w = wide_null(yol.as_os_str());
    let nitelik = unsafe { GetFileAttributesW(w.as_ptr()) };
    nitelik != INVALID_FILE_ATTRIBUTES && (nitelik & FILE_ATTRIBUTE_REPARSE_POINT) != 0
}

/// Yol üzerindeki hiçbir parça reparse point olmasın; yoksa yazma başka bir yere yönlenebilir.
pub fn baglanti_denetle(yol: &Path) -> Result<(), MotorHatasi> {
    let tam = mutlak_yol(yol);
    for p in tam.ancestors() {
        if p.as_os_str().is_empty() {
            continue;
        }
        if baglanti_mi(p) {
            return Err(MotorHatasi(format!(
                "Güvenlik: {} bir bağlantı (junction/symlink). Klasörü silip uygulamayı yeniden aç.",
                p.display()
            )));
        }
    }
    Ok(())
}

/// Yolun kendisini, tüm üst yollarını ve varsa alt ağacındaki her öğeyi reparse point'e karşı denetler.
pub fn agac_baglanti_denetle(yol: &Path) -> Result<(), MotorHatasi> {
    let tam = mutlak_yol(yol);
    baglanti_denetle(&tam)?;

    let mut yigin = match oge_turu(&tam) {
        Ok(OgeTuru::Bag) => {
            return Err(MotorHatasi(format!(
                "Güvenlik: {} bir bağlantı (junction/symlink). Klasörü silip uygulamayı yeniden aç.",
                tam.display()
            )));
        }
        Ok(OgeTuru::Klasor) => vec![tam],
        Ok(OgeTuru::Dosya) => return Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => {
            return Err(MotorHatasi(format!(
                "Güvenlik: {} okunamadı ({e}).",
                tam.display()
            )));
        }
    };

    while let Some(klasor) = yigin.pop() {
        let w = wide_null(klasor.as_os_str());
        let ham = unsafe {
            CreateFileW(
                w.as_ptr(),
                FILE_LIST_DIRECTORY | FILE_READ_ATTRIBUTES,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                null(),
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
                null_mut(),
            )
        };
        if ham == INVALID_HANDLE_VALUE {
            let e = io::Error::last_os_error();
            if e.kind() == io::ErrorKind::NotFound {
                continue;
            }
            return Err(MotorHatasi(format!(
                "Güvenlik: {} açılamadı ({e}).",
                klasor.display()
            )));
        }
        let h = Tutamac(ham);
        let mut bilgi: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
        if unsafe { GetFileInformationByHandle(h.0, &mut bilgi) } == 0 {
            let e = io::Error::last_os_error();
            return Err(MotorHatasi(format!(
                "Güvenlik: {} bilgisi okunamadı ({e}).",
                klasor.display()
            )));
        }
        if (bilgi.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
            return Err(MotorHatasi(format!(
                "Güvenlik: {} bir bağlantı (junction/symlink). Klasörü silip uygulamayı yeniden aç.",
                klasor.display()
            )));
        }
        if (bilgi.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) == 0 {
            continue;
        }
        let girdiler = klasor_girdileri_tutamactan(h.0).map_err(|e| {
            MotorHatasi(format!("Güvenlik: {} listelenemedi ({e}).", klasor.display()))
        })?;
        for (ad_os, attrs) in girdiler {
            let alt = klasor.join(ad_os);
            if (attrs & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
                return Err(MotorHatasi(format!(
                    "Güvenlik: {} bir bağlantı (junction/symlink). Klasörü silip uygulamayı yeniden aç.",
                    alt.display()
                )));
            }
            if (attrs & FILE_ATTRIBUTE_DIRECTORY) != 0 {
                yigin.push(alt);
            }
        }
    }
    Ok(())
}

/// Bağlantıyı izlemeden öğe türünü döner.
pub fn oge_turu(yol: &Path) -> io::Result<OgeTuru> {
    let w = wide_null(yol.as_os_str());
    let nitelik = unsafe { GetFileAttributesW(w.as_ptr()) };
    if nitelik == INVALID_FILE_ATTRIBUTES {
        return Err(io::Error::last_os_error());
    }
    if nitelik & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        Ok(OgeTuru::Bag)
    } else if nitelik & FILE_ATTRIBUTE_DIRECTORY != 0 {
        Ok(OgeTuru::Klasor)
    } else {
        Ok(OgeTuru::Dosya)
    }
}

/// Dosyanın sabit bağlantı (hardlink) sayısı (reparse point izlemez).
pub fn n_links(yol: &Path) -> io::Result<u32> {
    let w = wide_null(yol.as_os_str());
    let h = unsafe {
        CreateFileW(
            w.as_ptr(),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            null(),
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
            null_mut(),
        )
    };
    if h == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    let _tut = Tutamac(h);
    let mut bilgi: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    let ok = unsafe { GetFileInformationByHandle(h, &mut bilgi) };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(bilgi.nNumberOfLinks)
}

/// Açık klasör tutamacından (yolu yeniden çözümlemeden) alt öğeleri okur.
fn klasor_girdileri_tutamactan(h: HANDLE) -> io::Result<Vec<(OsString, u32)>> {
    let mut sonuc = Vec::new();
    let mut tampon = vec![0u64; 2048]; // 16 KiB, 8-bayt hizalı
    let buf_len = tampon.len() * std::mem::size_of::<u64>();
    let base_ptr = tampon.as_mut_ptr() as *mut u8;

    loop {
        let ok = unsafe {
            GetFileInformationByHandleEx(
                h,
                FileFullDirectoryInfo,
                base_ptr as *mut core::ffi::c_void,
                buf_len as u32,
            )
        };
        if ok == 0 {
            let kod = unsafe { GetLastError() };
            if kod == ERROR_NO_MORE_FILES || kod == ERROR_FILE_NOT_FOUND {
                break;
            }
            return Err(io::Error::from_raw_os_error(kod as i32));
        }

        let mut offset = 0usize;
        let min_hdr = std::mem::offset_of!(FILE_FULL_DIR_INFO, FileName);
        loop {
            if offset + min_hdr > buf_len {
                break;
            }
            let entry_ptr = unsafe { base_ptr.add(offset) as *const FILE_FULL_DIR_INFO };
            let next_offset = unsafe { (*entry_ptr).NextEntryOffset } as usize;
            let attrs = unsafe { (*entry_ptr).FileAttributes };
            let name_bytes = unsafe { (*entry_ptr).FileNameLength } as usize;
            if !name_bytes.is_multiple_of(2) || offset + min_hdr + name_bytes > buf_len {
                break;
            }
            let name_ptr = unsafe { addr_of!((*entry_ptr).FileName) as *const u16 };
            let slice = unsafe { std::slice::from_raw_parts(name_ptr, name_bytes / 2) };
            let ad = OsString::from_wide(slice);
            if ad != "." && ad != ".." {
                sonuc.push((ad, attrs));
            }
            if next_offset == 0 {
                break;
            }
            match offset.checked_add(next_offset) {
                Some(yeni) if yeni < buf_len => offset = yeni,
                _ => break,
            }
        }
    }

    Ok(sonuc)
}

/// Açık tutamacı silinmek üzere işaretler (önce FileDispositionInfoEx, desteklenmezse FileDispositionInfo).
fn tutamaci_sil_isaretle(h: HANDLE, readonly_temizle: bool) -> io::Result<()> {
    let info_ex = FILE_DISPOSITION_INFO_EX {
        Flags: FILE_DISPOSITION_FLAG_DELETE
            | FILE_DISPOSITION_FLAG_POSIX_SEMANTICS
            | FILE_DISPOSITION_FLAG_IGNORE_READONLY_ATTRIBUTE,
    };
    let ok = unsafe {
        SetFileInformationByHandle(
            h,
            FileDispositionInfoEx,
            &info_ex as *const FILE_DISPOSITION_INFO_EX as *const core::ffi::c_void,
            std::mem::size_of::<FILE_DISPOSITION_INFO_EX>() as u32,
        )
    };
    if ok != 0 {
        return Ok(());
    }

    if readonly_temizle {
        let mut bilgi: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
        if unsafe { GetFileInformationByHandle(h, &mut bilgi) } != 0
            && (bilgi.dwFileAttributes & FILE_ATTRIBUTE_READONLY) != 0
        {
            let yeni_nitelik = (bilgi.dwFileAttributes & !FILE_ATTRIBUTE_READONLY).max(0x80);
            let basic = FILE_BASIC_INFO {
                CreationTime: 0,
                LastAccessTime: 0,
                LastWriteTime: 0,
                ChangeTime: 0,
                FileAttributes: yeni_nitelik,
            };
            unsafe {
                SetFileInformationByHandle(
                    h,
                    FileBasicInfo,
                    &basic as *const FILE_BASIC_INFO as *const core::ffi::c_void,
                    std::mem::size_of::<FILE_BASIC_INFO>() as u32,
                );
            }
        }
    }

    let info = FILE_DISPOSITION_INFO { DeleteFile: 1 };
    let ok2 = unsafe {
        SetFileInformationByHandle(
            h,
            FileDispositionInfo,
            &info as *const FILE_DISPOSITION_INFO as *const core::ffi::c_void,
            std::mem::size_of::<FILE_DISPOSITION_INFO>() as u32,
        )
    };
    if ok2 == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Dosyayı, reparse point'i (junction/symlink) ya da boş klasörü tutamaçla siler; asla bağlantı izlemez.
fn tutamacla_sil_tek(yol: &Path) -> io::Result<()> {
    let w = wide_null(yol.as_os_str());
    let mut readonly_izni = true;
    let mut ham = unsafe {
        CreateFileW(
            w.as_ptr(),
            DELETE | FILE_READ_ATTRIBUTES | FILE_WRITE_ATTRIBUTES,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            null(),
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
            null_mut(),
        )
    };
    if ham == INVALID_HANDLE_VALUE {
        readonly_izni = false;
        ham = unsafe {
            CreateFileW(
                w.as_ptr(),
                DELETE | FILE_READ_ATTRIBUTES,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                null(),
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
                null_mut(),
            )
        };
    }
    if ham == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    let h = Tutamac(ham);
    tutamaci_sil_isaretle(h.0, readonly_izni)
}

/// Kaldırıcının `--veri-sil` adımı: veri kökünü bağlantı izlemeden siler; kök bir
/// junction/symlink ise yalnız bağlantı kalkar. Kök yoksa başarı sayılır.
pub fn veri_kokunu_sil(kok: &Path) -> io::Result<()> {
    match oge_turu(kok) {
        Ok(tur) => sil_guvenli(kok, tur),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

/// Junction/symlink içine asla girmeden, tutamaç tabanlı güvenli silme.
pub fn sil_guvenli(yol: &Path, tur: OgeTuru) -> io::Result<()> {
    sil_guvenli_ile::<fn(&Path) -> Result<(), MotorHatasi>>(yol, tur, &mut None)
}

fn sil_guvenli_ile<F>(
    yol: &Path,
    tur: OgeTuru,
    kilitle: &mut Option<&mut F>,
) -> io::Result<()>
where
    F: FnMut(&Path) -> Result<(), MotorHatasi>,
{
    match tur {
        OgeTuru::Klasor => sil_klasor_guvenli_ile(yol, kilitle),
        OgeTuru::Bag | OgeTuru::Dosya => tutamacla_sil_tek(yol),
    }
}

/// Klasörü girmeden önce (verildiyse) kilitler, `FILE_FLAG_OPEN_REPARSE_POINT` ve
/// `FILE_SHARE_DELETE` olmadan tutamaçla sabitler, reparse point olmadığını tutamaçta doğrular,
/// alt öğeleri doğrudan tutamaçtan listeler ve her şeyi tutamaçla siler.
fn sil_klasor_guvenli_ile<F>(yol: &Path, kilitle: &mut Option<&mut F>) -> io::Result<()>
where
    F: FnMut(&Path) -> Result<(), MotorHatasi>,
{
    match oge_turu(yol)? {
        OgeTuru::Bag | OgeTuru::Dosya => return tutamacla_sil_tek(yol),
        OgeTuru::Klasor => {}
    }

    if let Some(k) = kilitle.as_deref_mut() {
        k(yol).map_err(|e| io::Error::new(io::ErrorKind::PermissionDenied, e.0))?;
    }

    let w = wide_null(yol.as_os_str());
    // Paylaşmasız (dwShareMode = 0) açılış: başka süreç bu klasöre yazamaz, silemez
    // veya yeniden adlandırıp yerine junction koyamaz.
    let ham = unsafe {
        CreateFileW(
            w.as_ptr(),
            FILE_LIST_DIRECTORY | FILE_READ_ATTRIBUTES | DELETE,
            0,
            null(),
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
            null_mut(),
        )
    };
    if ham == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    let h = Tutamac(ham);

    let mut bilgi: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    if unsafe { GetFileInformationByHandle(h.0, &mut bilgi) } == 0 {
        return Err(io::Error::last_os_error());
    }

    // Denetim ile açma arasında junction ya da dosyayla değiştirildiyse içine girme; yalnız kendisini sil.
    if (bilgi.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) != 0
        || (bilgi.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) == 0
    {
        return tutamaci_sil_isaretle(h.0, false);
    }

    let girdiler = klasor_girdileri_tutamactan(h.0)?;
    for (ad_os, attrs) in girdiler {
        let alt = yol.join(ad_os);
        if (attrs & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
            tutamacla_sil_tek(&alt)?;
        } else if (attrs & FILE_ATTRIBUTE_DIRECTORY) != 0 {
            sil_klasor_guvenli_ile(&alt, kilitle)?;
        } else {
            tutamacla_sil_tek(&alt)?;
        }
    }

    tutamaci_sil_isaretle(h.0, false)
}

/// Kökü bağlantıları izlemeden tutamaç üzerinden gezer; bağlantıları ve izin listesi dışındaki her şeyi siler.
/// `guvenilir == false` ise webview silinir, hardlink dosyalar silinir, kalan her klasör/dosya
/// listelenmeden/tutulmadan (ve silinecek klasörler içine girilmeden) önce `kilitle` ile korunur.
pub fn agac_temizle<F>(
    kok: &Path,
    guvenilir: bool,
    mut kilitle: Option<&mut F>,
) -> Result<Vec<PathBuf>, MotorHatasi>
where
    F: FnMut(&Path) -> Result<(), MotorHatasi>,
{
    let mut silinen = Vec::new();

    let at = |yol: &Path,
                  tur: OgeTuru,
                  kilitle: &mut Option<&mut F>,
                  silinen: &mut Vec<PathBuf>|
     -> Result<(), MotorHatasi> {
        let sonuc = if guvenilir {
            sil_guvenli(yol, tur)
        } else {
            sil_guvenli_ile(yol, tur, kilitle)
        };
        sonuc.map_err(|e| {
            MotorHatasi(format!(
                "Güvenlik: {} silinemedi ({e}). Bilgisayarı yeniden başlatıp tekrar dene.",
                yol.display()
            ))
        })?;
        let goreli = yol.strip_prefix(kok).unwrap_or(yol).to_path_buf();
        silinen.push(goreli);
        Ok(())
    };

    let tut = |yol: &Path, kilitle: &mut Option<&mut F>| -> Result<bool, MotorHatasi> {
        if guvenilir {
            return Ok(true);
        }
        let bag_sayisi = n_links(yol).map_err(|e| {
            MotorHatasi(format!(
                "Güvenlik: {} bilgisi okunamadı ({e}).",
                yol.display()
            ))
        })?;
        if bag_sayisi > 1 {
            return Ok(false);
        }
        if let Some(k) = kilitle.as_deref_mut() {
            k(yol)?;
        }
        Ok(true)
    };

    let kok_girdiler = {
        let w = wide_null(kok.as_os_str());
        let ham = unsafe {
            CreateFileW(
                w.as_ptr(),
                FILE_LIST_DIRECTORY | FILE_READ_ATTRIBUTES,
                FILE_SHARE_READ,
                null(),
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
                null_mut(),
            )
        };
        if ham == INVALID_HANDLE_VALUE {
            let e = io::Error::last_os_error();
            return Err(MotorHatasi(format!(
                "Güvenlik: {} okunamadı ({e}).",
                kok.display()
            )));
        }
        let h = Tutamac(ham);
        let mut bilgi: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
        if unsafe { GetFileInformationByHandle(h.0, &mut bilgi) } == 0
            || (bilgi.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) != 0
            || (bilgi.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) == 0
        {
            return Err(MotorHatasi(format!(
                "Güvenlik: {} geçerli bir klasör değil veya bağlantı.",
                kok.display()
            )));
        }
        klasor_girdileri_tutamactan(h.0)
            .map_err(|e| MotorHatasi(format!("Güvenlik: {} okunamadı ({e}).", kok.display())))?
    };

    for (ad_os, attrs) in kok_girdiler {
        let ad = ad_os.to_string_lossy();
        let yol = kok.join(&ad_os);
        let tur = if (attrs & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
            OgeTuru::Bag
        } else if (attrs & FILE_ATTRIBUTE_DIRECTORY) != 0 {
            OgeTuru::Klasor
        } else {
            OgeTuru::Dosya
        };

        if tur == OgeTuru::Klasor && (ad == "motor" || ad == "simgeler") {
            if !guvenilir {
                if let Some(k) = kilitle.as_deref_mut() {
                    k(&yol)?; // listelemeden önce: içine artık yeni şey konamasın
                }
            }
            let alt_girdiler = {
                let w = wide_null(yol.as_os_str());
                let ham = unsafe {
                    CreateFileW(
                        w.as_ptr(),
                        FILE_LIST_DIRECTORY | FILE_READ_ATTRIBUTES,
                        FILE_SHARE_READ,
                        null(),
                        OPEN_EXISTING,
                        FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
                        null_mut(),
                    )
                };
                if ham == INVALID_HANDLE_VALUE {
                    let e = io::Error::last_os_error();
                    return Err(MotorHatasi(format!(
                        "Güvenlik: {} okunamadı ({e}).",
                        yol.display()
                    )));
                }
                let h = Tutamac(ham);
                let mut bilgi: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
                if unsafe { GetFileInformationByHandle(h.0, &mut bilgi) } == 0 {
                    let e = io::Error::last_os_error();
                    return Err(MotorHatasi(format!(
                        "Güvenlik: {} okunamadı ({e}).",
                        yol.display()
                    )));
                }
                if (bilgi.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
                    drop(h);
                    at(&yol, OgeTuru::Bag, &mut kilitle, &mut silinen)?;
                    continue;
                }
                klasor_girdileri_tutamactan(h.0).map_err(|e| {
                    MotorHatasi(format!("Güvenlik: {} okunamadı ({e}).", yol.display()))
                })?
            };

            for (alt_os, alt_attrs) in alt_girdiler {
                let alt = alt_os.to_string_lossy();
                let ay = yol.join(&alt_os);
                let at_tur = if (alt_attrs & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
                    OgeTuru::Bag
                } else if (alt_attrs & FILE_ATTRIBUTE_DIRECTORY) != 0 {
                    OgeTuru::Klasor
                } else {
                    OgeTuru::Dosya
                };
                let uygun = if ad == "motor" {
                    MOTOR_DOSYALARI.contains(&alt.as_ref())
                } else {
                    alt.to_ascii_lowercase().ends_with(".png")
                };
                if !(at_tur == OgeTuru::Dosya && uygun && tut(&ay, &mut kilitle)?) {
                    at(&ay, at_tur, &mut kilitle, &mut silinen)?;
                }
            }
        } else if tur == OgeTuru::Klasor && ad == WEBVIEW && guvenilir {
            continue;
        } else if tur == OgeTuru::Klasor && ad == "guncelleme" && guvenilir {
            // Güncelleme kurulumu bu klasörden çalışırken kurulum sonu `--gorev-tasi` buraya gelir;
            // kilitli dosya hata sayılmaz, sonraki açılış ya da güncelleme yeniden dener.
            let _ = sil_guvenli(&yol, tur);
            continue;
        } else if !(tur == OgeTuru::Dosya
            && KOK_DOSYALARI.contains(&ad.as_ref())
            && tut(&yol, &mut kilitle)?)
        {
            at(&yol, tur, &mut kilitle, &mut silinen)?;
        }
    }

    Ok(silinen)
}

/// Açık dosya/klasör tutamacından sahip + DACL SDDL metni okur.
fn sddl_oku_handle(h: HANDLE) -> String {
    let bilgi = OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION;
    let mut sd: PSECURITY_DESCRIPTOR = null_mut();
    let kod = unsafe {
        GetSecurityInfo(
            h,
            SE_FILE_OBJECT,
            bilgi,
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
            &mut sd,
        )
    };
    if kod != 0 || sd.is_null() {
        return String::new();
    }

    let mut metin: *mut u16 = null_mut();
    let ok = unsafe {
        ConvertSecurityDescriptorToStringSecurityDescriptorW(
            sd,
            1, // SDDL_REVISION_1
            bilgi,
            &mut metin,
            null_mut(),
        )
    };
    let sonuc = if ok != 0 && !metin.is_null() {
        let mut len = 0usize;
        unsafe {
            while *metin.add(len) != 0 {
                len += 1;
            }
            let slice = std::slice::from_raw_parts(metin, len);
            let s = OsString::from_wide(slice).to_string_lossy().into_owned();
            LocalFree(metin as HLOCAL);
            s
        }
    } else {
        String::new()
    };
    unsafe { LocalFree(sd as HLOCAL) };
    sonuc
}

/// Sahip + DACL, SDDL metni olarak (`""` okunamazsa). Reparse point'leri izlemez.
pub fn sddl_oku(yol: &Path) -> String {
    let w = wide_null(yol.as_os_str());
    let ham = unsafe {
        CreateFileW(
            w.as_ptr(),
            READ_CONTROL,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            null(),
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
            null_mut(),
        )
    };
    if ham == INVALID_HANDLE_VALUE {
        return String::new();
    }
    let h = Tutamac(ham);
    sddl_oku_handle(h.0)
}

/// `(A;...)(A;...)` biçimindeki ACE listesini tam ayrıştırır; iç içe parantez ya da artık metinde `None`.
fn ace_listesi_ayir(mut kalan: &str) -> Option<Vec<&str>> {
    let mut sonuc = Vec::new();
    while !kalan.is_empty() {
        if !kalan.starts_with('(') {
            return None;
        }
        let bit = kalan[1..].find(')')? + 1;
        let ic = &kalan[1..bit];
        if ic.contains('(') {
            return None;
        }
        sonuc.push(&kalan[..=bit]);
        kalan = &kalan[bit + 1..];
    }
    Some(sonuc)
}

/// SDDL metni tam olarak bizim kurduğumuz korumalı durumda mı.
pub fn korumali_mi_sddl(sddl: &str) -> bool {
    let kalan = if let Some(r) = sddl.strip_prefix("O:BAD:P") {
        r
    } else if let Some(r) = sddl.strip_prefix("O:SYD:P") {
        r
    } else {
        return false;
    };

    let bayrak_son = kalan
        .bytes()
        .position(|b| !b.is_ascii_uppercase())
        .unwrap_or(kalan.len());
    let ace_bolumu = &kalan[bayrak_son..];
    let Some(aceler) = ace_listesi_ayir(ace_bolumu) else {
        return false;
    };

    let kume: HashSet<&str> = aceler.into_iter().collect();
    let beklenen: HashSet<&str> = KORUMALI_ACE.into_iter().collect();
    kume == beklenen
}

pub fn korumali_mi(yol: &Path) -> bool {
    korumali_mi_sddl(&sddl_oku(yol))
}

/// 1.2.x yükseltme geçiş klasörünün SDDL'i yalnız `SY` + `BA` tam erişimli korumalı (`D:P`) durumda mı.
pub fn gecis_korumali_mi_sddl(sddl: &str) -> bool {
    let kalan = if let Some(r) = sddl.strip_prefix("O:BAD:P") {
        r
    } else if let Some(r) = sddl.strip_prefix("O:SYD:P") {
        r
    } else {
        return false;
    };

    let bayrak_son = kalan
        .bytes()
        .position(|b| !b.is_ascii_uppercase())
        .unwrap_or(kalan.len());
    let ace_bolumu = &kalan[bayrak_son..];
    let Some(aceler) = ace_listesi_ayir(ace_bolumu) else {
        return false;
    };

    let kume: HashSet<&str> = aceler.into_iter().collect();
    let beklenen: HashSet<&str> = KORUMALI_GECIS_ACE.into_iter().collect();
    kume == beklenen
}

pub fn gecis_korumali_mi(yol: &Path) -> bool {
    gecis_korumali_mi_sddl(&sddl_oku(yol))
}

/// SDDL'de korumalı (`P`) bayrak olmadan yalnızca üstten devralınan (`ID`) ACE'lerin bulunduğunu
/// ve açık (explicit) hiçbir ACE olmadığını doğrular.
pub fn yalniz_devralinan_ace_mi_sddl(sddl: &str, sahip_denetle: bool) -> bool {
    let Some(sonra_o) = sddl.strip_prefix("O:") else {
        return false;
    };
    let Some(d_pos) = sonra_o.find("D:") else {
        return false;
    };
    let sahip = &sonra_o[..d_pos];
    if sahip_denetle && sahip != "BA" && sahip != "SY" {
        return false;
    }

    let sonra_d = &sonra_o[d_pos + 2..];
    let bayrak_son = sonra_d
        .bytes()
        .position(|b| !b.is_ascii_uppercase())
        .unwrap_or(sonra_d.len());
    let dacl_bayrak = &sonra_d[..bayrak_son];
    if dacl_bayrak.contains('P') {
        return false;
    }

    let ace_bolumu = &sonra_d[bayrak_son..];
    let Some(aceler) = ace_listesi_ayir(ace_bolumu) else {
        return false;
    };
    if aceler.is_empty() {
        return false;
    }

    for ace_tam in aceler {
        let ace = &ace_tam[1..ace_tam.len() - 1];
        let parca: Vec<&str> = ace.split(';').collect();
        if parca.len() < 6 {
            return false;
        }
        let bayrak = parca[1];
        if !bayrak.len().is_multiple_of(2) || !bayrak.as_bytes().as_chunks::<2>().0.contains(b"ID") {
            return false;
        }
    }
    true
}

pub fn yalniz_devralinan_ace_mi(yol: &Path, sahip_denetle: bool) -> bool {
    yalniz_devralinan_ace_mi_sddl(&sddl_oku(yol), sahip_denetle)
}

struct SdTemizle(PSECURITY_DESCRIPTOR);

impl Drop for SdTemizle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { LocalFree(self.0 as HLOCAL) };
        }
    }
}

/// Klasörü tek `CreateDirectoryW` çağrısında verilen SDDL güvenlik tanımlayıcısıyla oluşturur.
/// Yaratma ile izin uygulama arasında pencere (TOCTOU) bırakmaz.
pub fn klasor_olustur_sd(yol: &Path, sddl: &str) -> io::Result<()> {
    let sddl_w = wide_null(OsStr::new(sddl));
    let mut sd: PSECURITY_DESCRIPTOR = null_mut();
    let ok = unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl_w.as_ptr(),
            1, // SDDL_REVISION_1
            &mut sd,
            null_mut(),
        )
    };
    if ok == 0 || sd.is_null() {
        return Err(io::Error::last_os_error());
    }
    let _sd_guard = SdTemizle(sd);

    let sa = SECURITY_ATTRIBUTES {
        nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: sd,
        bInheritHandle: 0,
    };
    let w = wide_null(yol.as_os_str());
    if unsafe { CreateDirectoryW(w.as_ptr(), &sa) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[repr(C)]
struct NtUnicodeString {
    length: u16,
    maximum_length: u16,
    buffer: *const u16,
}

#[repr(C)]
struct NtObjectAttributes {
    length: u32,
    root_directory: HANDLE,
    object_name: *const NtUnicodeString,
    attributes: u32,
    security_descriptor: *const c_void,
    security_quality_of_service: *const c_void,
}

#[repr(C)]
struct NtIoStatusBlock {
    status_or_pointer: usize,
    information: usize,
}

type NtCreateFileFn = unsafe extern "system" fn(
    file_handle: *mut HANDLE,
    desired_access: u32,
    object_attributes: *const NtObjectAttributes,
    io_status_block: *mut NtIoStatusBlock,
    allocation_size: *const i64,
    file_attributes: u32,
    share_access: u32,
    create_disposition: u32,
    create_options: u32,
    ea_buffer: *const c_void,
    ea_length: u32,
) -> i32;

type RtlNtStatusToDosErrorFn = unsafe extern "system" fn(status: i32) -> u32;

const OBJ_CASE_INSENSITIVE: u32 = 0x0000_0040;
const NT_FILE_OPEN: u32 = 1;
const NT_FILE_SYNCHRONOUS_IO_NONALERT: u32 = 0x0000_0020;
const NT_FILE_OPEN_FOR_BACKUP_INTENT: u32 = 0x0000_4000;
const NT_FILE_OPEN_REPARSE_POINT: u32 = 0x0020_0000;

/// Açık klasör tutamacına (`kok_h`) göreli tek bir alt öğeyi `NtCreateFile` + `FILE_OPEN_REPARSE_POINT`
/// ile açar; üst yolu asla adından yeniden çözümlemez.
fn nt_ac_goreli(
    kok_h: HANDLE,
    ad: &OsStr,
    erisim: u32,
    paylasim: u32,
    secenek: u32,
) -> io::Result<Tutamac> {
    if kok_h.is_null() || kok_h == INVALID_HANDLE_VALUE {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "geçersiz üst tutamaç"));
    }
    let ad_w: Vec<u16> = ad.encode_wide().collect();
    if ad_w.is_empty()
        || ad == OsStr::new(".")
        || ad == OsStr::new("..")
        || ad_w
            .iter()
            .any(|&c| c == 0 || c == b'\\' as u16 || c == b'/' as u16)
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "geçersiz göreli öğe adı",
        ));
    }
    let bayt_len = ad_w.len() * std::mem::size_of::<u16>();
    let Ok(len_u16) = u16::try_from(bayt_len) else {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "öğe adı çok uzun"));
    };

    let ntdll_w = wide_null(OsStr::new("ntdll.dll"));
    let modul = unsafe { GetModuleHandleW(ntdll_w.as_ptr()) };
    if modul.is_null() {
        return Err(io::Error::last_os_error());
    }
    let Some(proc_create) =
        (unsafe { GetProcAddress(modul, c"NtCreateFile".as_ptr() as *const u8) })
    else {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "NtCreateFile bulunamadı",
        ));
    };
    let nt_create_file: NtCreateFileFn = unsafe { std::mem::transmute(proc_create) };

    let us = NtUnicodeString {
        length: len_u16,
        maximum_length: len_u16,
        buffer: ad_w.as_ptr(),
    };
    let oa = NtObjectAttributes {
        length: std::mem::size_of::<NtObjectAttributes>() as u32,
        root_directory: kok_h,
        object_name: &us,
        attributes: OBJ_CASE_INSENSITIVE,
        security_descriptor: null(),
        security_quality_of_service: null(),
    };
    let mut iosb = NtIoStatusBlock {
        status_or_pointer: 0,
        information: 0,
    };
    let mut ham: HANDLE = null_mut();
    let status = unsafe {
        nt_create_file(
            &mut ham,
            erisim,
            &oa,
            &mut iosb,
            null(),
            0,
            paylasim,
            NT_FILE_OPEN,
            secenek | NT_FILE_OPEN_REPARSE_POINT,
            null(),
            0,
        )
    };
    if status < 0 || ham.is_null() || ham == INVALID_HANDLE_VALUE {
        if let Some(proc_err) =
            unsafe { GetProcAddress(modul, c"RtlNtStatusToDosError".as_ptr() as *const u8) }
        {
            let rtl_to_dos: RtlNtStatusToDosErrorFn = unsafe { std::mem::transmute(proc_err) };
            let dos = unsafe { rtl_to_dos(status) };
            if dos != 0 {
                return Err(io::Error::from_raw_os_error(dos as i32));
            }
        }
        return Err(io::Error::other(format!(
            "NtCreateFile başarısız (NTSTATUS 0x{:08X})",
            status as u32
        )));
    }
    Ok(Tutamac(ham))
}

/// Açık dosya tutamacından reparse/klasör/hardlink/boyut denetimiyle içerik okur;
/// tutamacı tüketmez (çağıran aynı tutamaç üzerinden silebilir).
fn handle_oku_sinirli(h: HANDLE, maks_boyut: u64) -> Option<Vec<u8>> {
    let mut bilgi: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    if unsafe { GetFileInformationByHandle(h, &mut bilgi) } == 0 {
        return None;
    }
    if (bilgi.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) != 0
        || (bilgi.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) != 0
        || bilgi.nNumberOfLinks > 1
    {
        return None;
    }
    let boyut = ((bilgi.nFileSizeHigh as u64) << 32) | (bilgi.nFileSizeLow as u64);
    if boyut > maks_boyut {
        return None;
    }
    let mut veri = Vec::with_capacity(boyut as usize);
    let mut parca = [0u8; 8192];
    loop {
        let mut okunan: u32 = 0;
        let ok = unsafe {
            ReadFile(
                h,
                parca.as_mut_ptr(),
                parca.len() as u32,
                &mut okunan,
                null_mut(),
            )
        };
        if ok == 0 {
            return None;
        }
        if okunan == 0 {
            break;
        }
        let yeni_len = veri.len().checked_add(okunan as usize)?;
        if yeni_len as u64 > maks_boyut {
            return None;
        }
        veri.extend_from_slice(&parca[..okunan as usize]);
    }
    Some(veri)
}

/// Öğeyi bağlantıları izlemeden (`FILE_FLAG_OPEN_REPARSE_POINT`) paylaşmasız tutamaçla açıp
/// `SetFileInformationByHandle(FileRenameInfo)` ile yeni ada taşır ve `DELETE` tutamacını
/// taşıma + silme tamamlanana kadar açık döndürür.
fn tutamacla_yeniden_adlandir(
    eski: &Path,
    yeni: &Path,
    sahip_al: bool,
) -> Result<Tutamac, MotorHatasi> {
    if sahip_al {
        // Önce sahipliği BA ve DACL'i bize çevir (yalnız kenara çekip silmek için; benimsenmez).
        let _ = dacl_sddl_uygula_tutamac(eski, KORUMALI_KOK_SDDL, true);
    }

    let w = wide_null(eski.as_os_str());
    let ham = unsafe {
        CreateFileW(
            w.as_ptr(),
            FILE_LIST_DIRECTORY | FILE_READ_ATTRIBUTES | DELETE,
            0, // paylaşım yok: aktif veri/silme tutamacı varsa güvenli reddet ve açık kaldığı sürece yeniden adlandırma/silmeyi engelle
            null(),
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
            null_mut(),
        )
    };
    if ham == INVALID_HANDLE_VALUE {
        let e = io::Error::last_os_error();
        return Err(MotorHatasi(format!(
            "Güvenlik: korunmasız {} kenara taşınamadı ({e}). Kullanımda olabilir; klasörü silip uygulamayı yeniden aç.",
            eski.display()
        )));
    }
    let h = Tutamac(ham);

    let mut bilgi: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    if unsafe { GetFileInformationByHandle(h.0, &mut bilgi) } == 0 {
        let e = io::Error::last_os_error();
        return Err(MotorHatasi(format!(
            "Güvenlik: {} bilgisi okunamadı ({e}).",
            eski.display()
        )));
    }
    if (bilgi.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
        return Err(MotorHatasi(format!(
            "Güvenlik: {} bir bağlantı (junction/symlink). Klasörü silip uygulamayı yeniden aç.",
            eski.display()
        )));
    }

    let yeni_u16: Vec<u16> = yeni.as_os_str().encode_wide().collect();
    let ad_bayt = yeni_u16.len() * std::mem::size_of::<u16>();
    let hdr_offset = std::mem::offset_of!(FILE_RENAME_INFO, FileName);
    let toplam_bayt = hdr_offset + ad_bayt + std::mem::size_of::<u16>();
    let mut buf = vec![0u64; toplam_bayt.div_ceil(std::mem::size_of::<u64>())];
    let ptr = buf.as_mut_ptr() as *mut FILE_RENAME_INFO;
    unsafe {
        (*ptr).Anonymous.ReplaceIfExists = 0;
        (*ptr).RootDirectory = null_mut();
        (*ptr).FileNameLength = ad_bayt as u32;
        let dst = (buf.as_mut_ptr() as *mut u8).add(hdr_offset) as *mut u16;
        std::ptr::copy_nonoverlapping(yeni_u16.as_ptr(), dst, yeni_u16.len());
    }

    let ok = unsafe {
        SetFileInformationByHandle(
            h.0,
            FileRenameInfo,
            buf.as_ptr() as *const core::ffi::c_void,
            toplam_bayt as u32,
        )
    };
    if ok == 0 {
        let e = io::Error::last_os_error();
        return Err(MotorHatasi(format!(
            "Güvenlik: korunmasız {} yeniden adlandırılamadı ({e}). Klasörü silip uygulamayı yeniden aç.",
            eski.display()
        )));
    }
    Ok(h)
}

/// JSON baytlarını `ayar_dogrula` üzerinden süzüp hedef korumalı kökteki `ayarlar.json` dosyasına yazar.
fn ayar_aktar_ve_yaz(ham_bayt: &[u8], yeni_kok: &Path) -> bool {
    let Ok(metin) = std::str::from_utf8(ham_bayt) else {
        return false;
    };
    let Ok(ham_val) = serde_json::from_str::<serde_json::Value>(metin) else {
        return false;
    };
    let Ok(katalog) = katalog_yukle() else {
        return false;
    };
    let temiz = ayar_dogrula(&ham_val, &katalog);
    let Ok(temiz_metin) = serde_json::to_string_pretty(&temiz) else {
        return false;
    };
    fs::write(yeni_kok.join("ayarlar.json"), temiz_metin.as_bytes()).is_ok()
}

/// Güvenilmeyen eski kök tutamacından (`eski_h`) göreli tutamaçla YALNIZCA `ayarlar.json`
/// dosyasını okuyup `ayar_dogrula`'dan geçirerek yeni korumalı köke yazar; başka hiçbir içerik
/// (simgeler, motor, webview vb.) kopyalanmaz. Hata durumunda varsayılanlarla devam edilir.
fn eski_kok_ayar_tasi_tutamac(eski_h: HANDLE, yeni_kok: &Path) {
    let Ok(ayar_h) = nt_ac_goreli(
        eski_h,
        OsStr::new("ayarlar.json"),
        FILE_READ_DATA | FILE_READ_ATTRIBUTES | SYNCHRONIZE,
        FILE_SHARE_READ,
        NT_FILE_SYNCHRONOUS_IO_NONALERT,
    ) else {
        return;
    };
    if let Some(ham_bayt) = handle_oku_sinirli(ayar_h.0, 1024 * 1024) {
        let _ = ayar_aktar_ve_yaz(&ham_bayt, yeni_kok);
    }
}

/// Açık klasör tutamacına (`h`) bağlı alt ağacı yalnızca göreli `NtCreateFile` (`dwShareMode = 0`,
/// `FILE_OPEN_REPARSE_POINT`) tutamaçlarıyla siler; asla bağlantı izlemez, `FILE_SHARE_WRITE`
/// veya `icacls /reset` kullanmaz. `sahip_al == true` ise alt klasörlere silmeden önce doğrudan
/// açık tutamaç üzerinden korumalı DACL uygular.
fn sil_tutamac_agaci(h: Tutamac, sahip_al: bool) -> io::Result<()> {
    let mut bilgi: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    if unsafe { GetFileInformationByHandle(h.0, &mut bilgi) } == 0 {
        return Err(io::Error::last_os_error());
    }
    if (bilgi.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) != 0
        || (bilgi.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) == 0
    {
        return tutamaci_sil_isaretle(h.0, true);
    }

    let girdiler = klasor_girdileri_tutamactan(h.0)?;
    for (ad_os, _) in girdiler {
        let alt_h = goreli_silme_tutamaci_ac(h.0, &ad_os, sahip_al)?;
        let mut alt_bilgi: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
        if unsafe { GetFileInformationByHandle(alt_h.0, &mut alt_bilgi) } == 0 {
            return Err(io::Error::last_os_error());
        }
        if (alt_bilgi.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) != 0
            || (alt_bilgi.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) == 0
        {
            tutamaci_sil_isaretle(alt_h.0, true)?;
        } else {
            if sahip_al {
                let _ = dacl_sddl_uygula_acik_tutamac(alt_h.0, KORUMALI_KOK_SDDL, true);
            }
            sil_tutamac_agaci(alt_h, sahip_al)?;
        }
    }

    tutamaci_sil_isaretle(h.0, false)
}

/// Üst klasör tutamacından (`ust_h`) bir alt öğeyi silme için `dwShareMode = 0` +
/// `FILE_OPEN_REPARSE_POINT` ile açar; `sahip_al == true` ve erişim reddedildiyse doğrudan göreli
/// tutamaç üzerinde sahiplik + korumalı DACL alıp yeniden dener.
fn goreli_silme_tutamaci_ac(ust_h: HANDLE, ad: &OsStr, sahip_al: bool) -> io::Result<Tutamac> {
    let tam_erisim = if sahip_al {
        FILE_LIST_DIRECTORY
            | FILE_READ_ATTRIBUTES
            | FILE_WRITE_ATTRIBUTES
            | DELETE
            | READ_CONTROL
            | WRITE_DAC
            | WRITE_OWNER
    } else {
        FILE_LIST_DIRECTORY | FILE_READ_ATTRIBUTES | FILE_WRITE_ATTRIBUTES | DELETE
    };
    if let Ok(h) = nt_ac_goreli(ust_h, ad, tam_erisim, 0, NT_FILE_OPEN_FOR_BACKUP_INTENT) {
        return Ok(h);
    }

    if sahip_al {
        ayricalik_etkinlestir(SE_TAKE_OWNERSHIP_NAME);
        ayricalik_etkinlestir(SE_RESTORE_NAME);
        if let Ok(h_own) = nt_ac_goreli(
            ust_h,
            ad,
            WRITE_OWNER | FILE_READ_ATTRIBUTES,
            0,
            NT_FILE_OPEN_FOR_BACKUP_INTENT,
        ) {
            let mut b: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
            if unsafe { GetFileInformationByHandle(h_own.0, &mut b) } != 0
                && (b.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) == 0
            {
                let _ = sahip_ata_acik_tutamac(h_own.0, KORUMALI_KOK_SDDL);
            }
            drop(h_own);
        }
        if let Ok(h_dacl) = nt_ac_goreli(
            ust_h,
            ad,
            READ_CONTROL | WRITE_DAC | WRITE_OWNER | FILE_READ_ATTRIBUTES,
            0,
            NT_FILE_OPEN_FOR_BACKUP_INTENT,
        ) {
            let mut b: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
            if unsafe { GetFileInformationByHandle(h_dacl.0, &mut b) } != 0
                && (b.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) == 0
            {
                let _ = dacl_sddl_uygula_acik_tutamac_herhangi(h_dacl.0, KORUMALI_KOK_SDDL, true);
            }
            drop(h_dacl);
        }
        if let Ok(h) = nt_ac_goreli(ust_h, ad, tam_erisim, 0, NT_FILE_OPEN_FOR_BACKUP_INTENT) {
            return Ok(h);
        }
    }

    nt_ac_goreli(
        ust_h,
        ad,
        FILE_LIST_DIRECTORY | FILE_READ_ATTRIBUTES | DELETE,
        0,
        NT_FILE_OPEN_FOR_BACKUP_INTENT,
    )
}

fn benzersiz_eski_yol(kok: &Path) -> PathBuf {
    let ust = kok.parent().unwrap_or_else(|| Path::new("."));
    let ad = kok
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(AD);
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    for deneme in 0u32..32 {
        let aday = if deneme == 0 {
            ust.join(format!("{ad}.eski-{ts}"))
        } else {
            ust.join(format!("{ad}.eski-{ts}-{deneme}"))
        };
        if oge_turu(&aday).is_err() {
            return aday;
        }
    }
    ust.join(format!("{ad}.eski-{ts}-{}", std::process::id()))
}

fn ayricalik_etkinlestir(ad: *const u16) {
    let mut token: HANDLE = null_mut();
    if unsafe {
        OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
            &mut token,
        )
    } == 0
    {
        return;
    }
    let _t = Tutamac(token);
    let mut luid: LUID = unsafe { std::mem::zeroed() };
    if unsafe { LookupPrivilegeValueW(null(), ad, &mut luid) } == 0 {
        return;
    }
    let tp = TOKEN_PRIVILEGES {
        PrivilegeCount: 1,
        Privileges: [LUID_AND_ATTRIBUTES {
            Luid: luid,
            Attributes: SE_PRIVILEGE_ENABLED,
        }],
    };
    unsafe {
        AdjustTokenPrivileges(token, 0, &tp, 0, null_mut(), null_mut());
    }
}

/// Açık tutamaç üzerinde yalnız sahip SID'ini SDDL'den atar (reparse olmayan öğelerde).
fn sahip_ata_acik_tutamac(h: HANDLE, sddl: &str) -> Result<(), MotorHatasi> {
    let sddl_w = wide_null(OsStr::new(sddl));
    let mut sd: PSECURITY_DESCRIPTOR = null_mut();
    let ok = unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl_w.as_ptr(),
            1, // SDDL_REVISION_1
            &mut sd,
            null_mut(),
        )
    };
    if ok == 0 || sd.is_null() {
        return Err(MotorHatasi(format!(
            "Güvenlik tanımlayıcısı oluşturulamadı ({}).",
            io::Error::last_os_error()
        )));
    }
    let _sd_guard = SdTemizle(sd);
    let mut owner: PSID = null_mut();
    let mut owner_defaulted = 0i32;
    if unsafe { GetSecurityDescriptorOwner(sd, &mut owner, &mut owner_defaulted) } == 0
        || owner.is_null()
    {
        return Err(MotorHatasi("Sahip SID'i çözümlenemedi.".to_string()));
    }
    let kod = unsafe {
        SetSecurityInfo(
            h,
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION,
            owner,
            null_mut(),
            null_mut(),
            null_mut(),
        )
    };
    if kod != 0 {
        return Err(MotorHatasi(format!("Sahip atanamadı (Win32 hata {kod}).")));
    }
    Ok(())
}

/// Açık tutamaç üzerinde (dosya veya klasör, reparse point değil) korumalı DACL (+ isteğe bağlı sahip) uygular.
fn dacl_sddl_uygula_acik_tutamac_herhangi(
    h: HANDLE,
    sddl: &str,
    sahip_ayarla: bool,
) -> Result<(), MotorHatasi> {
    let sddl_w = wide_null(OsStr::new(sddl));
    let mut sd: PSECURITY_DESCRIPTOR = null_mut();
    let ok = unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl_w.as_ptr(),
            1, // SDDL_REVISION_1
            &mut sd,
            null_mut(),
        )
    };
    if ok == 0 || sd.is_null() {
        return Err(MotorHatasi(format!(
            "Veri klasörünün güvenlik tanımlayıcısı oluşturulamadı ({}).",
            io::Error::last_os_error()
        )));
    }
    let _sd_guard = SdTemizle(sd);

    let mut owner: PSID = null_mut();
    let mut owner_defaulted = 0i32;
    if sahip_ayarla
        && (unsafe { GetSecurityDescriptorOwner(sd, &mut owner, &mut owner_defaulted) } == 0
            || owner.is_null())
    {
        return Err(MotorHatasi(
            "Veri klasörünün sahip SID'i çözümlenemedi.".to_string(),
        ));
    }

    let mut dacl_present = 0i32;
    let mut dacl: *mut ACL = null_mut();
    let mut dacl_defaulted = 0i32;
    if unsafe { GetSecurityDescriptorDacl(sd, &mut dacl_present, &mut dacl, &mut dacl_defaulted) }
        == 0
        || dacl_present == 0
        || dacl.is_null()
    {
        return Err(MotorHatasi(
            "Veri klasörünün DACL'i çözümlenemedi.".to_string(),
        ));
    }

    let sec_info = if sahip_ayarla {
        OWNER_SECURITY_INFORMATION
            | DACL_SECURITY_INFORMATION
            | PROTECTED_DACL_SECURITY_INFORMATION
    } else {
        DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION
    };

    let mut kod = unsafe {
        SetSecurityInfo(
            h,
            SE_FILE_OBJECT,
            sec_info,
            if sahip_ayarla { owner } else { null_mut() },
            null_mut(),
            dacl,
            null_mut(),
        )
    };
    if kod != 0 && sahip_ayarla {
        ayricalik_etkinlestir(SE_TAKE_OWNERSHIP_NAME);
        ayricalik_etkinlestir(SE_RESTORE_NAME);
        kod = unsafe {
            SetSecurityInfo(
                h,
                SE_FILE_OBJECT,
                sec_info,
                owner,
                null_mut(),
                dacl,
                null_mut(),
            )
        };
    }
    if kod != 0 {
        return Err(MotorHatasi(format!(
            "Veri klasörünün izinleri ayarlanamadı (Win32 hata {kod})."
        )));
    }
    Ok(())
}

/// Açık klasör tutamacında reparse olmadığını doğrulayıp korumalı DACL uygular.
fn dacl_sddl_uygula_acik_tutamac(
    h: HANDLE,
    sddl: &str,
    sahip_ayarla: bool,
) -> Result<(), MotorHatasi> {
    let mut bilgi: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    if unsafe { GetFileInformationByHandle(h, &mut bilgi) } == 0 {
        return Err(MotorHatasi(format!(
            "Veri klasörünün dosya bilgisi okunamadı: {}",
            io::Error::last_os_error()
        )));
    }
    if (bilgi.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
        return Err(MotorHatasi(
            "Güvenlik: hedef bir bağlantı (junction/symlink).".to_string(),
        ));
    }
    if (bilgi.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) == 0 {
        return Err(MotorHatasi("Güvenlik: hedef bir klasör değil.".to_string()));
    }
    dacl_sddl_uygula_acik_tutamac_herhangi(h, sddl, sahip_ayarla)
}

/// Verilen SDDL'deki korumalı DACL'i (ve istenirse sahibi) `FILE_FLAG_OPEN_REPARSE_POINT` tutamacı
/// üzerinden atomik olarak yazar; önceden var olan yabancı açık/devralınan tüm ACE'ler temizlenir.
/// Yol bir reparse point ise işlemi reddeder.
pub fn dacl_sddl_uygula_tutamac(
    yol: &Path,
    sddl: &str,
    sahip_ayarla: bool,
) -> Result<(), MotorHatasi> {
    let sddl_w = wide_null(OsStr::new(sddl));
    let mut sd: PSECURITY_DESCRIPTOR = null_mut();
    let ok = unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl_w.as_ptr(),
            1, // SDDL_REVISION_1
            &mut sd,
            null_mut(),
        )
    };
    if ok == 0 || sd.is_null() {
        return Err(MotorHatasi(format!(
            "Veri klasörünün güvenlik tanımlayıcısı oluşturulamadı ({}).",
            io::Error::last_os_error()
        )));
    }
    let _sd_guard = SdTemizle(sd);

    let mut owner: PSID = null_mut();
    let mut owner_defaulted = 0i32;
    if sahip_ayarla
        && (unsafe { GetSecurityDescriptorOwner(sd, &mut owner, &mut owner_defaulted) } == 0
            || owner.is_null())
    {
        return Err(MotorHatasi(
            "Veri klasörünün sahip SID'i çözümlenemedi.".to_string(),
        ));
    }

    let mut dacl_present = 0i32;
    let mut dacl: *mut ACL = null_mut();
    let mut dacl_defaulted = 0i32;
    if unsafe { GetSecurityDescriptorDacl(sd, &mut dacl_present, &mut dacl, &mut dacl_defaulted) }
        == 0
        || dacl_present == 0
        || dacl.is_null()
    {
        return Err(MotorHatasi(
            "Veri klasörünün DACL'i çözümlenemedi.".to_string(),
        ));
    }

    let w = wide_null(yol.as_os_str());
    let erisim = if sahip_ayarla {
        READ_CONTROL | WRITE_DAC | WRITE_OWNER | FILE_READ_ATTRIBUTES
    } else {
        READ_CONTROL | WRITE_DAC | FILE_READ_ATTRIBUTES
    };

    let mut ham = unsafe {
        CreateFileW(
            w.as_ptr(),
            erisim,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            null(),
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
            null_mut(),
        )
    };

    // Klasörün mevcut DACL'i yöneticilere WRITE_DAC izni vermiyorsa önce sahipliği al.
    if ham == INVALID_HANDLE_VALUE && sahip_ayarla {
        let kod = unsafe { GetLastError() };
        if kod == ERROR_ACCESS_DENIED {
            ayricalik_etkinlestir(SE_TAKE_OWNERSHIP_NAME);
            ayricalik_etkinlestir(SE_RESTORE_NAME);
            let h_own_raw = unsafe {
                CreateFileW(
                    w.as_ptr(),
                    WRITE_OWNER | FILE_READ_ATTRIBUTES,
                    FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                    null(),
                    OPEN_EXISTING,
                    FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
                    null_mut(),
                )
            };
            if h_own_raw != INVALID_HANDLE_VALUE {
                let h_own = Tutamac(h_own_raw);
                let mut bilgi: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
                if unsafe { GetFileInformationByHandle(h_own.0, &mut bilgi) } == 0
                    || (bilgi.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) != 0
                    || (bilgi.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) == 0
                {
                    return Err(MotorHatasi(format!(
                        "Güvenlik: {} bir bağlantı veya klasör değil.",
                        yol.display()
                    )));
                }
                let r = unsafe {
                    SetSecurityInfo(
                        h_own.0,
                        SE_FILE_OBJECT,
                        OWNER_SECURITY_INFORMATION,
                        owner,
                        null_mut(),
                        null_mut(),
                        null_mut(),
                    )
                };
                drop(h_own);
                if r != 0 {
                    return Err(MotorHatasi(format!(
                        "Veri klasörünün sahibi değiştirilemedi (hata {r})."
                    )));
                }
                ham = unsafe {
                    CreateFileW(
                        w.as_ptr(),
                        erisim,
                        FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                        null(),
                        OPEN_EXISTING,
                        FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
                        null_mut(),
                    )
                };
            }
        }
    }

    if ham == INVALID_HANDLE_VALUE {
        return Err(MotorHatasi(format!(
            "Veri klasörü güvenlik işlemi için açılamadı: {}",
            io::Error::last_os_error()
        )));
    }
    let h = Tutamac(ham);

    let mut bilgi: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    if unsafe { GetFileInformationByHandle(h.0, &mut bilgi) } == 0 {
        return Err(MotorHatasi(format!(
            "Veri klasörünün dosya bilgisi okunamadı: {}",
            io::Error::last_os_error()
        )));
    }
    if (bilgi.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
        return Err(MotorHatasi(format!(
            "Güvenlik: {} bir bağlantı (junction/symlink). Klasörü silip uygulamayı yeniden aç.",
            yol.display()
        )));
    }
    if (bilgi.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) == 0 {
        return Err(MotorHatasi(format!(
            "Güvenlik: {} bir klasör değil.",
            yol.display()
        )));
    }

    let sec_info = if sahip_ayarla {
        OWNER_SECURITY_INFORMATION
            | DACL_SECURITY_INFORMATION
            | PROTECTED_DACL_SECURITY_INFORMATION
    } else {
        DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION
    };

    let mut kod = unsafe {
        SetSecurityInfo(
            h.0,
            SE_FILE_OBJECT,
            sec_info,
            if sahip_ayarla { owner } else { null_mut() },
            null_mut(),
            dacl,
            null_mut(),
        )
    };
    if kod != 0 && sahip_ayarla {
        // Sahip değiştirme için ayrıcalık etkinleştirip bir kez daha dene.
        ayricalik_etkinlestir(SE_TAKE_OWNERSHIP_NAME);
        ayricalik_etkinlestir(SE_RESTORE_NAME);
        kod = unsafe {
            SetSecurityInfo(
                h.0,
                SE_FILE_OBJECT,
                sec_info,
                owner,
                null_mut(),
                dacl,
                null_mut(),
            )
        };
    }
    if kod != 0 {
        return Err(MotorHatasi(format!(
            "Veri klasörünün izinleri ayarlanamadı (Win32 hata {kod})."
        )));
    }

    Ok(())
}

/// Kök klasörün sahibini BA yapıp korumalı 3-ACE DACL'ini atomik olarak yazar ve doğrular.
pub fn kok_dacl_uygula(kok: &Path) -> Result<(), MotorHatasi> {
    dacl_sddl_uygula_tutamac(kok, KORUMALI_KOK_SDDL, true)?;
    if !korumali_mi(kok) {
        return Err(MotorHatasi(format!(
            "Güvenlik: {} korumalı izin durumuna getirilemedi. Klasörü silip uygulamayı yeniden aç.",
            kok.display()
        )));
    }
    Ok(())
}

/// Veri klasörünün tüm üst klasörlerinin reparse point olmadığını ve `UST_YAZMA` açısından yalnız
/// güvenilir yöneticilerce değiştirilebildiğini doğrular.
pub fn ust_klasorler_guvenli_mi_sddl<F>(kok: &Path, mut sddl_fn: F) -> Result<(), MotorHatasi>
where
    F: FnMut(&Path) -> String,
{
    let tam = mutlak_yol(kok);
    let mut ust_var = false;
    let mut mevcut = tam.parent();
    while let Some(ust) = mevcut {
        ust_var = true;
        if baglanti_mi(ust) {
            return Err(MotorHatasi(format!(
                "Güvenlik: üst klasör {} bir bağlantı (junction/symlink).",
                ust.display()
            )));
        }
        let sddl = sddl_fn(ust);
        if !yalniz_yonetici(&sddl, UST_YAZMA) {
            return Err(MotorHatasi(format!(
                "Güvenlik: üst klasör {} yönetici olmayan kullanıcılarca değiştirilebilir. Uygulama başlatılamaz.",
                ust.display()
            )));
        }
        mevcut = ust.parent();
    }
    if !ust_var {
        return Err(MotorHatasi(format!(
            "Güvenlik: {} geçerli bir veri klasörü yolu değil.",
            kok.display()
        )));
    }
    Ok(())
}

pub fn ust_klasorler_guvenli_mi(kok: &Path) -> Result<(), MotorHatasi> {
    ust_klasorler_guvenli_mi_sddl(kok, sddl_oku)
}

fn icacls(argumanlar: &[&OsStr]) -> Result<(), MotorHatasi> {
    let s = calistir("icacls", argumanlar)
        .map_err(|e| MotorHatasi(format!("Veri klasörünün izinleri ayarlanamadı: {e}")))?;
    if !s.status.success() {
        let cikti = super::oem_coz(&s.stdout);
        return Err(MotorHatasi(format!(
            "Veri klasörünün izinleri ayarlanamadı: {}",
            cikti.trim()
        )));
    }
    Ok(())
}

/// Tek öğe, özyinelemesiz: sahibi Yöneticiler, kendi ACE'leri silinir, korumalı kökten devralır.
/// `/T` bilerek yok: `icacls /T` junction içine girip hedefin iznini değiştirir.
pub fn kilitle(yol: &Path) -> Result<(), MotorHatasi> {
    let y = yol.as_os_str();
    icacls(&[
        y,
        OsStr::new("/setowner"),
        OsStr::new(YONETICILER),
        OsStr::new("/L"),
        OsStr::new("/C"),
        OsStr::new("/Q"),
    ])?;
    icacls(&[
        y,
        OsStr::new("/reset"),
        OsStr::new("/L"),
        OsStr::new("/C"),
        OsStr::new("/Q"),
    ])
}

/// `motor\`, `simgeler\` ve `webview\` alt klasörlerinin yalnızca üstten devralınan ACE taşımasını zorlar;
/// açık (explicit) ACE, korumalı DACL veya bağlantı tespit edilirse silip sıfırdan oluşturur.
pub fn alt_klasorleri_dogrula_ve_kur<F>(
    kok: &Path,
    sahip_denetle: bool,
    mut kilitle_fn: Option<&mut F>,
) -> Result<Vec<PathBuf>, MotorHatasi>
where
    F: FnMut(&Path) -> Result<(), MotorHatasi>,
{
    let mut yeniden_kurulan = Vec::new();
    for alt in ["motor", "simgeler", WEBVIEW] {
        let yol = kok.join(alt);
        match oge_turu(&yol) {
            Ok(OgeTuru::Klasor) => {
                if !yalniz_devralinan_ace_mi(&yol, sahip_denetle) {
                    sil_klasor_guvenli_ile(&yol, &mut kilitle_fn).map_err(|e| {
                        MotorHatasi(format!(
                            "Güvenlik: {alt} alt klasörünün izinleri bozuktu ve silinemedi ({e})."
                        ))
                    })?;
                    fs::create_dir(&yol).map_err(|e| {
                        MotorHatasi(format!("Alt klasör oluşturulamadı ({alt}): {e}"))
                    })?;
                    yeniden_kurulan.push(PathBuf::from(alt));
                }
            }
            Ok(OgeTuru::Bag | OgeTuru::Dosya) => {
                tutamacla_sil_tek(&yol).map_err(|e| {
                    MotorHatasi(format!(
                        "Güvenlik: {alt} geçersiz öğesi silinemedi ({e})."
                    ))
                })?;
                fs::create_dir(&yol).map_err(|e| {
                    MotorHatasi(format!("Alt klasör oluşturulamadı ({alt}): {e}"))
                })?;
                yeniden_kurulan.push(PathBuf::from(alt));
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                fs::create_dir(&yol).map_err(|e| {
                    MotorHatasi(format!("Alt klasör oluşturulamadı ({alt}): {e}"))
                })?;
            }
            Err(e) => {
                return Err(MotorHatasi(format!(
                    "Güvenlik: {alt} alt klasörü denetlenemedi ({e})."
                )));
            }
        }
        if !yalniz_devralinan_ace_mi(&yol, sahip_denetle) {
            return Err(MotorHatasi(format!(
                "Güvenlik: {} açık (explicit) izin içeriyor veya korumalı izin devralamadı.",
                yol.display()
            )));
        }
    }
    Ok(yeniden_kurulan)
}

/// Kökü tek `CreateDirectoryW` + korumalı SD çağrısıyla oluşturan, korunmasız mevcut kökü
/// benimsemek yerine kenara adlandırıp sıfırdan kuran ve alt klasörlerde açık ACE'yi reddeden çekirdek.
pub fn veri_hazirla_sd<K, F>(
    kok: &Path,
    kok_sddl: &str,
    korumali_fn: K,
    sahip_denetle: bool,
    ust_denetle: bool,
    kilitle_fn: Option<&mut F>,
    eski_tasi: bool,
) -> Result<Vec<PathBuf>, MotorHatasi>
where
    K: Fn(&Path) -> bool,
    F: FnMut(&Path) -> Result<(), MotorHatasi>,
{
    let tam = mutlak_yol(kok);

    baglanti_denetle(&tam)?;
    if ust_denetle {
        ust_klasorler_guvenli_mi(&tam)?;
    }

    let mut silinen = Vec::new();
    let mut kenara_tasinan: Option<(Tutamac, OgeTuru)> = None;

    match oge_turu(&tam) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            klasor_olustur_sd(&tam, kok_sddl).map_err(|e| {
                if e.kind() == io::ErrorKind::AlreadyExists {
                    MotorHatasi(format!(
                        "Güvenlik: {} oluşturulurken başka bir süreç aynı adı aldı. Uygulama başlatılamaz.",
                        tam.display()
                    ))
                } else {
                    MotorHatasi(format!("Veri klasörü oluşturulamadı: {e}"))
                }
            })?;
        }
        Ok(OgeTuru::Bag) => {
            return Err(MotorHatasi(format!(
                "Güvenlik: {} bir bağlantı (junction/symlink). Klasörü silip uygulamayı yeniden aç.",
                tam.display()
            )));
        }
        Ok(OgeTuru::Klasor) if korumali_fn(&tam) => {
            // Kök zaten tam korumalı SD'ye sahip: içeriği temizle.
            silinen = agac_temizle(&tam, true, None::<&mut fn(&Path) -> Result<(), MotorHatasi>>)?;
        }
        Ok(tur) => {
            // Kök var ama tam korumalı değil (önceden açılmış WRITE_DAC tutamacı riski):
            // benimseme, paylaşmasız DELETE tutamacı açık kalacak biçimde kenara taşı ve
            // aynı adda sıfırdan korumalı kök oluştur.
            let eski_yol = benzersiz_eski_yol(&tam);
            let eski_h = tutamacla_yeniden_adlandir(&tam, &eski_yol, sahip_denetle)?;
            if let Err(e) = klasor_olustur_sd(&tam, kok_sddl) {
                let msg = if e.kind() == io::ErrorKind::AlreadyExists {
                    format!(
                        "Güvenlik: {} yeniden oluşturulurken başka bir süreç aynı adı aldı. Uygulama başlatılamaz.",
                        tam.display()
                    )
                } else {
                    format!("Veri klasörü yeniden oluşturulamadı: {e}")
                };
                return Err(MotorHatasi(msg));
            }
            kenara_tasinan = Some((eski_h, tur));
        }
        Err(e) => {
            return Err(MotorHatasi(format!(
                "Güvenlik: {} okunamadı ({e}).",
                tam.display()
            )));
        }
    }

    baglanti_denetle(&tam)?;
    if ust_denetle {
        ust_klasorler_guvenli_mi(&tam)?;
    }
    if !korumali_fn(&tam) {
        return Err(MotorHatasi(format!(
            "Güvenlik: {} izin doğrulaması başarısız oldu. Klasörü silip uygulamayı yeniden aç.",
            tam.display()
        )));
    }

    // Alt klasörleri oluştur / açık ACE varsa yeniden kur.
    let yeniden_alt = alt_klasorleri_dogrula_ve_kur(&tam, sahip_denetle, kilitle_fn)?;
    silinen.extend(yeniden_alt);

    // Kök güvenilmeyip yeniden kurulduysa tutamaç açıkken yalnız ayarlar.json'ı göreli tutamaçla
    // okuyup doğrula, ardından eski ağacın tamamını tutamaçla sil. Hata varsa varsayılanlarla devam et.
    if let Some((eski_h, tur)) = kenara_tasinan {
        if tur == OgeTuru::Klasor {
            eski_kok_ayar_tasi_tutamac(eski_h.0, &tam);
            let _ = sil_tutamac_agaci(eski_h, sahip_denetle);
        } else {
            let _ = tutamaci_sil_isaretle(eski_h.0, true);
        }
    }

    if sahip_denetle && eski_tasi {
        if let Some(gecis) = gecis_klasoru() {
            let _ = gecis_geri_yukle(&gecis, &tam);
        }
        let eski_kopya = tam.join(format!("{AD}.exe"));
        let _ = eski_gorev_tasi(&eski_kopya);
    }

    if !korumali_fn(&tam) {
        return Err(MotorHatasi(format!(
            "Güvenlik: {} izin doğrulaması başarısız oldu.",
            tam.display()
        )));
    }

    Ok(silinen)
}

/// 1.2.x Inno yükseltmesi sırasında NSIS kurulum kancasının yalnızca yöneticilere açık oluşturduğu
/// geçiş klasöründen (`$WINDIR\KGate-Gecis`) `ayarlar.json`'ı `ayar_dogrula` üzerinden korumalı
/// köke aktarır, `gorev.var` bayrağı varsa görevi COM API ile yeniden kurar ve geçiş kopyalarını
/// açık tutamaçlarıyla siler. Reparse point veya yetkisiz DACL durumunda kapalı başarısız olur.
pub fn gecis_geri_yukle_ile<K, G>(
    gecis_kok: &Path,
    hedef_kok: &Path,
    korumali_fn: K,
    ust_denetle: bool,
    mut gorev_kur_fn: G,
) -> Result<(), MotorHatasi>
where
    K: Fn(&str) -> bool,
    G: FnMut() -> Result<bool, MotorHatasi>,
{
    let tam_gecis = mutlak_yol(gecis_kok);
    match oge_turu(&tam_gecis) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Ok(OgeTuru::Bag) => {
            return Err(MotorHatasi(format!(
                "Güvenlik: geçiş klasörü {} bir bağlantı (junction/symlink).",
                tam_gecis.display()
            )));
        }
        Ok(OgeTuru::Dosya) => {
            return Err(MotorHatasi(format!(
                "Güvenlik: geçiş yolu {} bir klasör değil.",
                tam_gecis.display()
            )));
        }
        Ok(OgeTuru::Klasor) => {}
        Err(e) => {
            return Err(MotorHatasi(format!(
                "Güvenlik: geçiş klasörü {} okunamadı ({e}).",
                tam_gecis.display()
            )));
        }
    }

    baglanti_denetle(&tam_gecis)?;
    if ust_denetle {
        ust_klasorler_guvenli_mi(&tam_gecis)?;
    }

    let w = wide_null(tam_gecis.as_os_str());
    let ham = unsafe {
        CreateFileW(
            w.as_ptr(),
            FILE_LIST_DIRECTORY | FILE_READ_ATTRIBUTES | READ_CONTROL | DELETE,
            0,
            null(),
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
            null_mut(),
        )
    };
    if ham == INVALID_HANDLE_VALUE {
        let e = io::Error::last_os_error();
        return Err(MotorHatasi(format!(
            "Güvenlik: geçiş klasörü {} açılamadı ({e}).",
            tam_gecis.display()
        )));
    }
    let gecis_h = Tutamac(ham);

    let mut bilgi: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    if unsafe { GetFileInformationByHandle(gecis_h.0, &mut bilgi) } == 0
        || (bilgi.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) != 0
        || (bilgi.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) == 0
    {
        return Err(MotorHatasi(format!(
            "Güvenlik: geçiş klasörü {} geçerli değil veya bağlantı.",
            tam_gecis.display()
        )));
    }

    let sddl = sddl_oku_handle(gecis_h.0);
    if !korumali_fn(&sddl) {
        return Err(MotorHatasi(format!(
            "Güvenlik: geçiş klasörü {} yalnız yöneticilere özel korumalı izne sahip değil.",
            tam_gecis.display()
        )));
    }

    // 1) ayarlar.json: göreli paylaşmasız tutamaçla aç, ayar_dogrula'dan geçirip hedefe yaz,
    //    ardından aynı tutamaç üzerinden sil.
    if let Ok(ayar_h) = nt_ac_goreli(
        gecis_h.0,
        OsStr::new("ayarlar.json"),
        FILE_READ_DATA | FILE_READ_ATTRIBUTES | DELETE | SYNCHRONIZE,
        0,
        NT_FILE_SYNCHRONOUS_IO_NONALERT,
    ) {
        // Yalnız yeni kopya yazıldıysa sil; yazılamazsa geçiş kopyası (ve klasör) kurtarma için kalır.
        if let Some(ham_bayt) = handle_oku_sinirli(ayar_h.0, 1024 * 1024) {
            if ayar_aktar_ve_yaz(&ham_bayt, hedef_kok) {
                let _ = tutamaci_sil_isaretle(ayar_h.0, true);
            }
        }
    }

    // 2) gorev.var bayrağı: normal (bağlantı/hardlink olmayan) dosya ise COM API ile görevi yeniden kur,
    //    ardından bayrağı aynı tutamaç üzerinden sil.
    if let Ok(gorev_h) = nt_ac_goreli(
        gecis_h.0,
        OsStr::new("gorev.var"),
        FILE_READ_ATTRIBUTES | DELETE,
        0,
        0,
    ) {
        let mut gb: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
        if unsafe { GetFileInformationByHandle(gorev_h.0, &mut gb) } != 0
            && (gb.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) == 0
            && (gb.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) == 0
            && gb.nNumberOfLinks <= 1
        {
            let _ = gorev_kur_fn();
            let _ = tutamaci_sil_isaretle(gorev_h.0, true);
        }
    }

    // 3) Boşalan geçiş klasörünü de kendi tutamacı üzerinden sil.
    let _ = tutamaci_sil_isaretle(gecis_h.0, false);
    Ok(())
}

pub fn gecis_geri_yukle(gecis_kok: &Path, hedef_kok: &Path) -> Result<(), MotorHatasi> {
    gecis_geri_yukle_ile(gecis_kok, hedef_kok, gecis_korumali_mi_sddl, true, || {
        otomatik_ayarla(true)
    })
}

/// Güncelleme kurulum dosyasının yazılacağı alt klasörü korumalı kök içinde temiz ve
/// bağlantısız biçimde hazırlar; yükseltilmiş kipte yalnızca devralınan ACE taşımasını zorlar.
pub fn guncelleme_klasoru_hazirla(kok: &Path, etkin_yonetici: bool) -> Result<PathBuf, MotorHatasi> {
    let tam_kok = mutlak_yol(kok);
    baglanti_denetle(&tam_kok)?;
    if etkin_yonetici {
        ust_klasorler_guvenli_mi(&tam_kok)?;
        if !korumali_mi(&tam_kok) {
            return Err(MotorHatasi(
                "Güvenlik: veri klasörü korumalı durumda değil; güncelleme indirilemez.".to_string(),
            ));
        }
    }

    let hedef = tam_kok.join("guncelleme");
    match oge_turu(&hedef) {
        Ok(tur) => {
            let mut kilitle_fn = |p: &Path| dacl_sddl_uygula_tutamac(p, KORUMALI_KOK_SDDL, true);
            sil_guvenli_ile(
                &hedef,
                tur,
                &mut if etkin_yonetici {
                    Some(&mut kilitle_fn)
                } else {
                    None
                },
            )
            .map_err(|e| {
                MotorHatasi(format!("Eski güncelleme klasörü temizlenemedi ({e})."))
            })?;
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => {
            return Err(MotorHatasi(format!(
                "Güncelleme klasörü denetlenemedi ({e})."
            )));
        }
    }

    fs::create_dir(&hedef)
        .map_err(|e| MotorHatasi(format!("Güncelleme klasörü oluşturulamadı ({e}).")))?;
    baglanti_denetle(&hedef)?;
    if etkin_yonetici && !yalniz_devralinan_ace_mi(&hedef, true) {
        return Err(MotorHatasi(
            "Güvenlik: güncelleme klasörü yalnızca devralınan yönetici izinlerine sahip değil."
                .to_string(),
        ));
    }
    Ok(hedef)
}

/// Veri klasörünü kurar ve korur. Yönetici olmayan geliştirme kipinde ACL adımları atlanır.
pub fn veri_hazirla(
    kok: &Path,
    yonetici: bool,
    gelistirme: bool,
    eski_tasi: bool,
) -> Result<Vec<PathBuf>, MotorHatasi> {
    let tam = mutlak_yol(kok);
    let etkin_yonetici = yonetici && !gelistirme;

    if etkin_yonetici {
        let mut kilitle_fn = |p: &Path| dacl_sddl_uygula_tutamac(p, KORUMALI_KOK_SDDL, true);
        return veri_hazirla_sd(
            &tam,
            KORUMALI_KOK_SDDL,
            korumali_mi,
            true,
            true,
            Some(&mut kilitle_fn),
            eski_tasi,
        );
    }

    baglanti_denetle(&tam)?;
    fs::create_dir_all(&tam)
        .map_err(|e| MotorHatasi(format!("Veri klasörü oluşturulamadı: {e}")))?;
    baglanti_denetle(&tam)?;

    let silinen = agac_temizle(&tam, true, None::<&mut fn(&Path) -> Result<(), MotorHatasi>>)?;
    for alt in ["motor", "simgeler"] {
        fs::create_dir_all(tam.join(alt))
            .map_err(|e| MotorHatasi(format!("Alt klasör oluşturulamadı ({alt}): {e}")))?;
    }
    Ok(silinen)
}

fn sddl_hak_bit(kod: &str) -> Option<u32> {
    match kod {
        "GA" => Some(0x10000000),
        "GX" => Some(0x20000000),
        "GW" => Some(0x40000000),
        "GR" => Some(0x80000000),
        "SD" => Some(0x10000),
        "RC" => Some(0x20000),
        "WD" => Some(0x40000),
        "WO" => Some(0x80000),
        "FA" => Some(0x1F01FF),
        "FR" => Some(0x120089),
        "FW" => Some(0x120116),
        "FX" => Some(0x1200A0),
        "CC" => Some(0x1),
        "DC" => Some(0x2),
        "LC" => Some(0x4),
        "SW" => Some(0x8),
        "RP" => Some(0x10),
        "WP" => Some(0x20),
        "DT" => Some(0x40),
        "LO" => Some(0x80),
        "CR" => Some(0x100),
        _ => None,
    }
}

/// SDDL'de sahibi güvenilir mi ve güvenilir olmayan hiçbir SID'e `tehlikeli` haklardan biri verilmemiş mi.
pub fn yalniz_yonetici(sddl: &str, tehlikeli: u32) -> bool {
    let Some(sonra_o) = sddl.strip_prefix("O:") else {
        return false;
    };
    let Some(d_pos) = sonra_o.find("D:") else {
        return false;
    };
    let sahip = &sonra_o[..d_pos];
    if sahip.is_empty() || !GUVENILIR_SID.contains(&sahip) {
        return false;
    }

    let sonra_d = &sonra_o[d_pos + 2..];
    let bayrak_son = sonra_d
        .bytes()
        .position(|b| !b.is_ascii_uppercase())
        .unwrap_or(sonra_d.len());
    let ace_bolumu = &sonra_d[bayrak_son..];
    let Some(aceler) = ace_listesi_ayir(ace_bolumu) else {
        return false;
    };

    for ace_tam in aceler {
        let ace = &ace_tam[1..ace_tam.len() - 1];
        let parca: Vec<&str> = ace.split(';').collect();
        if parca.len() < 6 {
            return false;
        }
        let (tur, bayrak, hak, sid) = (parca[0], parca[1], parca[2], parca[5]);
        let io_var = bayrak.as_bytes().as_chunks::<2>().0.contains(b"IO");
        if tur == "D" || io_var || GUVENILIR_SID.contains(&sid) {
            continue;
        }

        let maske = if let Some(hex) = hak.strip_prefix("0x").or_else(|| hak.strip_prefix("0X")) {
            match u32::from_str_radix(hex, 16) {
                Ok(v) => v,
                Err(_) => return false,
            }
        } else {
            if hak.len() % 2 != 0 {
                return false;
            }
            let mut m = 0u32;
            for chunk in hak.as_bytes().as_chunks::<2>().0 {
                let Ok(kod) = std::str::from_utf8(chunk) else {
                    return false;
                };
                match sddl_hak_bit(kod) {
                    Some(bit) => m |= bit,
                    None => return false,
                }
            }
            m
        };

        if (maske & tehlikeli) != 0 {
            return false;
        }
    }

    true
}

/// Windows `GetFullPathNameW` ile bağlantıları çözmeden tam yol (Python `os.path.abspath` eşdeğeri).
pub fn mutlak_yol(yol: &Path) -> PathBuf {
    let w = wide_null(yol.as_os_str());
    let boyut = unsafe { GetFullPathNameW(w.as_ptr(), 0, null_mut(), null_mut()) };
    if boyut == 0 {
        return yol.to_path_buf();
    }
    let mut tampon = vec![0u16; boyut as usize];
    let yazilan =
        unsafe { GetFullPathNameW(w.as_ptr(), boyut, tampon.as_mut_ptr(), null_mut()) };
    if yazilan == 0 {
        return yol.to_path_buf();
    }
    PathBuf::from(OsString::from_wide(&tampon[..yazilan as usize]))
}

/// Ağ/UNC/cihaz yollarını ve ağ sürücülerini reddeden ortak yol doğrulayıcısı.
/// Yalnız yerel sabit diskte (`GetDriveTypeW == DRIVE_FIXED`) `X:\...` biçimindeki mutlak yolu döner.
pub fn yerel_sabit_yol(yol: &Path) -> Option<PathBuf> {
    let ham = yol.to_str()?;
    if ham.is_empty() || ham.contains('\0') {
        return None;
    }
    // \, /, \\, //, \/, /\, \??\, \\?\UNC, \\.\ vb. öneklerin tamamını GetFullPathNameW öncesi reddet.
    if ham.starts_with('\\') || ham.starts_with('/') {
        return None;
    }
    let tam = mutlak_yol(yol);
    let tam_str = tam.to_str()?;
    let b = tam_str.as_bytes();
    if b.len() < 3 || !b[0].is_ascii_alphabetic() || b[1] != b':' || b[2] != b'\\' {
        return None;
    }
    // İkinci karakterden sonra ':' olmamalı (ADS / aygıt sözdizimi engeli).
    if b[2..].contains(&b':') {
        return None;
    }

    let surucu_kok = [b[0] as u16, b':' as u16, b'\\' as u16, 0u16];
    let tur = unsafe { GetDriveTypeW(surucu_kok.as_ptr()) };
    if tur != DRIVE_FIXED {
        return None;
    }

    Some(tam)
}

/// Yerel sabit diskte bulunan, bağlantı (symlink/junction) olmayan gerçek bir `.exe` dosyası mı?
pub fn yerel_sabit_exe(yol: &str) -> Option<PathBuf> {
    let tam = yerel_sabit_yol(Path::new(yol))?;
    let exe_mi = tam
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("exe"));
    if !exe_mi || baglanti_denetle(&tam).is_err() {
        return None;
    }
    let w = wide_null(tam.as_os_str());
    let ham = unsafe {
        CreateFileW(
            w.as_ptr(),
            FILE_READ_ATTRIBUTES,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            null(),
            OPEN_EXISTING,
            FILE_FLAG_OPEN_REPARSE_POINT,
            null_mut(),
        )
    };
    if ham == INVALID_HANDLE_VALUE {
        return None;
    }
    let h = Tutamac(ham);
    let mut bilgi: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    if unsafe { GetFileInformationByHandle(h.0, &mut bilgi) } == 0 {
        return None;
    }
    if (bilgi.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) != 0
        || (bilgi.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) != 0
    {
        return None;
    }
    Some(tam)
}

/// `exe`, klasörü, altındaki her öğe ve bütün üst klasörler yalnız güvenilir SID'lerce değiştirilebiliyor mu.
pub fn korumali_konum_mu_sddl<F>(exe: &Path, mut sddl_fn: F) -> bool
where
    F: FnMut(&Path) -> String,
{
    let Some(exe) = yerel_sabit_yol(exe) else {
        return false;
    };
    if !exe.is_file() {
        return false;
    }
    let Some(kok) = exe.parent() else {
        return false;
    };
    if baglanti_mi(kok) {
        return false;
    }

    let mut yigin = vec![kok.to_path_buf()];
    while let Some(klasor) = yigin.pop() {
        let Ok(girdiler) = fs::read_dir(&klasor) else {
            return false;
        };
        let mut dosyalar = Vec::new();
        for girdi in girdiler {
            let Ok(girdi) = girdi else {
                return false;
            };
            let alt = girdi.path();
            match oge_turu(&alt) {
                Ok(OgeTuru::Bag) | Err(_) => return false,
                Ok(OgeTuru::Klasor) => yigin.push(alt),
                Ok(OgeTuru::Dosya) => dosyalar.push(alt),
            }
        }
        if !yalniz_yonetici(&sddl_fn(&klasor), YAZMA) {
            return false;
        }
        for d in dosyalar {
            if !yalniz_yonetici(&sddl_fn(&d), YAZMA) {
                return false;
            }
        }
    }

    let mut mevcut = kok.parent();
    while let Some(ust) = mevcut {
        if baglanti_mi(ust) || !yalniz_yonetici(&sddl_fn(ust), UST_YAZMA) {
            return false;
        }
        mevcut = ust.parent();
    }
    true
}

pub fn korumali_konum_mu(exe: &Path) -> bool {
    korumali_konum_mu_sddl(exe, sddl_oku)
}
