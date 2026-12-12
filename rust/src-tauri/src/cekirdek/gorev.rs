//! Windows açılınca başlat (Task Scheduler COM API: ITaskService/ITaskFolder/IRegisteredTask,
//! XML üretimi ve okunması, 1.0.0 görev taşıması). Diske hiç `gorev.xml` yazılmaz.

use std::ffi::{c_void, OsStr, OsString};
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};

use windows_sys::core::{GUID, HRESULT};
use windows_sys::Win32::Foundation::{
    CloseHandle, LocalFree, SysAllocString, SysFreeString, SysStringLen, HANDLE, HLOCAL,
    RPC_E_CHANGED_MODE, S_FALSE, S_OK,
};
use windows_sys::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows_sys::Win32::Security::{GetTokenInformation, TokenUser, TOKEN_QUERY, TOKEN_USER};
use windows_sys::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows_sys::Win32::System::Variant::VARIANT;

use super::guvenlik::{korumali_konum_mu, mutlak_yol, wide_null, KURULU_DEGIL};
use super::{oem_coz, MotorHatasi, AD};

const TASK_NS: &str = "http://schemas.microsoft.com/windows/2004/02/mit/task";
const TASK_CREATE_OR_UPDATE: i32 = 6; // TASK_CREATE (2) | TASK_UPDATE (4)
const TASK_LOGON_INTERACTIVE_TOKEN: i32 = 3;
const HRESULT_FILE_NOT_FOUND: HRESULT = 0x8007_0002u32 as i32;
const HRESULT_PATH_NOT_FOUND: HRESULT = 0x8007_0003u32 as i32;

// Windows SDK taskschd.h:
// CLSID_TaskScheduler = {0f87369f-a4e5-4cfc-bd3e-73e6154572dd}
const CLSID_TASK_SCHEDULER: GUID = GUID {
    data1: 0x0f87_369f,
    data2: 0xa4e5,
    data3: 0x4cfc,
    data4: [0xbd, 0x3e, 0x73, 0xe6, 0x15, 0x45, 0x72, 0xdd],
};

// IID_ITaskService = {2faba4c7-4da9-4013-9697-20cc3fd40f85}
const IID_ITASK_SERVICE: GUID = GUID {
    data1: 0x2fab_a4c7,
    data2: 0x4da9,
    data3: 0x4013,
    data4: [0x96, 0x97, 0x20, 0xcc, 0x3f, 0xd4, 0x0f, 0x85],
};

// ---------- Minimal Task Scheduler 2.0 COM vtable tanımları (taskschd.h) ----------

type BstrPtr = *const u16;

#[repr(C)]
struct IUnknownVtbl {
    query_interface: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
}

#[repr(C)]
struct IDispatchVtbl {
    base: IUnknownVtbl,
    get_type_info_count: *const c_void,
    get_type_info: *const c_void,
    get_ids_of_names: *const c_void,
    invoke: *const c_void,
}

#[repr(C)]
struct ITaskService {
    vtbl: *const ITaskServiceVtbl,
}

#[repr(C)]
struct ITaskServiceVtbl {
    dispatch: IDispatchVtbl,
    get_folder: unsafe extern "system" fn(*mut ITaskService, BstrPtr, *mut *mut ITaskFolder) -> HRESULT,
    get_running_tasks: *const c_void,
    new_task: *const c_void,
    connect: unsafe extern "system" fn(
        *mut ITaskService,
        VARIANT,
        VARIANT,
        VARIANT,
        VARIANT,
    ) -> HRESULT,
}

#[repr(C)]
struct ITaskFolder {
    vtbl: *const ITaskFolderVtbl,
}

#[repr(C)]
struct ITaskFolderVtbl {
    dispatch: IDispatchVtbl,
    get_name: *const c_void,
    get_path: *const c_void,
    get_folder: *const c_void,
    get_folders: *const c_void,
    create_folder: *const c_void,
    delete_folder: *const c_void,
    get_task: unsafe extern "system" fn(*mut ITaskFolder, BstrPtr, *mut *mut IRegisteredTask) -> HRESULT,
    get_tasks: *const c_void,
    delete_task: unsafe extern "system" fn(*mut ITaskFolder, BstrPtr, i32) -> HRESULT,
    register_task: unsafe extern "system" fn(
        *mut ITaskFolder,
        BstrPtr,
        BstrPtr,
        i32,
        VARIANT,
        VARIANT,
        i32,
        VARIANT,
        *mut *mut IRegisteredTask,
    ) -> HRESULT,
}

#[repr(C)]
struct IRegisteredTask {
    vtbl: *const IRegisteredTaskVtbl,
}

#[repr(C)]
struct IRegisteredTaskVtbl {
    dispatch: IDispatchVtbl,
    get_name: *const c_void,
    get_path: *const c_void,
    get_state: *const c_void,
    get_enabled: *const c_void,
    put_enabled: *const c_void,
    run: *const c_void,
    run_ex: *const c_void,
    get_instances: *const c_void,
    get_last_run_time: *const c_void,
    get_last_task_result: *const c_void,
    get_number_of_missed_runs: *const c_void,
    get_next_run_time: *const c_void,
    get_definition: *const c_void,
    get_xml: unsafe extern "system" fn(*mut IRegisteredTask, *mut BstrPtr) -> HRESULT,
}

struct ComOturum {
    kapat: bool,
}

impl ComOturum {
    fn baslat() -> Result<Self, MotorHatasi> {
        let hr = unsafe { CoInitializeEx(null(), COINIT_MULTITHREADED as u32) };
        if hr == S_OK || hr == S_FALSE {
            Ok(Self { kapat: true })
        } else if hr == RPC_E_CHANGED_MODE {
            Ok(Self { kapat: false })
        } else {
            Err(MotorHatasi(format!(
                "Görev Zamanlayıcı COM başlatılamadı (HRESULT 0x{:08X}).",
                hr as u32
            )))
        }
    }
}

impl Drop for ComOturum {
    fn drop(&mut self) {
        if self.kapat {
            unsafe { CoUninitialize() };
        }
    }
}

struct ComPtr<T>(*mut T);

impl<T> Drop for ComPtr<T> {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let vtbl = *(self.0 as *const *const IUnknownVtbl);
                ((*vtbl).release)(self.0 as *mut c_void);
            }
        }
    }
}

struct Bstr(BstrPtr);

impl Bstr {
    fn yeni(s: &str) -> Result<Self, MotorHatasi> {
        let w = wide_null(OsStr::new(s));
        let ptr = unsafe { SysAllocString(w.as_ptr()) };
        if ptr.is_null() {
            return Err(MotorHatasi("BSTR bellek ayrımı başarısız.".to_string()));
        }
        Ok(Self(ptr))
    }

    fn metne_cevir(ptr: BstrPtr) -> String {
        if ptr.is_null() {
            return String::new();
        }
        unsafe {
            let len = SysStringLen(ptr) as usize;
            let slice = std::slice::from_raw_parts(ptr, len);
            String::from_utf16_lossy(slice)
        }
    }
}

impl Drop for Bstr {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { SysFreeString(self.0) };
        }
    }
}

fn bos_variant() -> VARIANT {
    // VT_EMPTY = 0
    unsafe { std::mem::zeroed() }
}

/// Alan sırası bilerek seçilmiştir: Rust alanları bildirim sırasıyla düşürür (`folder`, sonra
/// `_svc`, en son `_com` içinde `CoUninitialize`), böylece COM nesneleri kapatılmadan önce serbest bırakılır.
struct ComKok {
    folder: ComPtr<ITaskFolder>,
    _svc: ComPtr<ITaskService>,
    _com: ComOturum,
}

fn com_kok_klasor_ac() -> Result<ComKok, MotorHatasi> {
    let com = ComOturum::baslat()?;
    let mut svc_raw: *mut c_void = null_mut();
    let hr = unsafe {
        CoCreateInstance(
            &CLSID_TASK_SCHEDULER,
            null_mut(),
            CLSCTX_INPROC_SERVER,
            &IID_ITASK_SERVICE,
            &mut svc_raw,
        )
    };
    if hr < 0 || svc_raw.is_null() {
        return Err(MotorHatasi(format!(
            "Görev Zamanlayıcı hizmetine erişilemedi (HRESULT 0x{:08X}).",
            hr as u32
        )));
    }
    let svc = ComPtr(svc_raw as *mut ITaskService);

    let hr_conn = unsafe {
        ((*(*svc.0).vtbl).connect)(
            svc.0,
            bos_variant(),
            bos_variant(),
            bos_variant(),
            bos_variant(),
        )
    };
    if hr_conn < 0 {
        return Err(MotorHatasi(format!(
            "Görev Zamanlayıcı bağlantısı kurulamadı (HRESULT 0x{:08X}).",
            hr_conn as u32
        )));
    }

    let kok_ad = Bstr::yeni("\\")?;
    let mut folder_raw: *mut ITaskFolder = null_mut();
    let hr_fld = unsafe { ((*(*svc.0).vtbl).get_folder)(svc.0, kok_ad.0, &mut folder_raw) };
    if hr_fld < 0 || folder_raw.is_null() {
        return Err(MotorHatasi(format!(
            "Görev Zamanlayıcı kök klasörü açılamadı (HRESULT 0x{:08X}).",
            hr_fld as u32
        )));
    }
    Ok(ComKok {
        folder: ComPtr(folder_raw),
        _svc: svc,
        _com: com,
    })
}

/// Salt okunur COM bağlantı doğrulaması (hiç görev oluşturmaz/değiştirmez; testler için).
pub fn gorev_com_kok_erisim_test() -> Result<(), MotorHatasi> {
    let _kok = com_kok_klasor_ac()?;
    Ok(())
}

/// Görevi doğrudan bellek içi XML metniyle Task Scheduler COM API üzerinden kaydeder (dosya yok).
fn gorev_com_kaydet(gorev_adi: &str, xml_metin: &str) -> Result<bool, MotorHatasi> {
    let kok = com_kok_klasor_ac()?;
    let ad = Bstr::yeni(gorev_adi)?;
    let xml = Bstr::yeni(xml_metin)?;
    let mut reg_raw: *mut IRegisteredTask = null_mut();
    let hr = unsafe {
        ((*(*kok.folder.0).vtbl).register_task)(
            kok.folder.0,
            ad.0,
            xml.0,
            TASK_CREATE_OR_UPDATE,
            bos_variant(),
            bos_variant(),
            TASK_LOGON_INTERACTIVE_TOKEN,
            bos_variant(),
            &mut reg_raw,
        )
    };
    if !reg_raw.is_null() {
        let _reg = ComPtr(reg_raw);
    }
    if hr < 0 {
        return Err(MotorHatasi(format!(
            "Windows açılış görevi kaydedilemedi (HRESULT 0x{:08X}).",
            hr as u32
        )));
    }
    Ok(true)
}

/// Görevi Task Scheduler COM API üzerinden siler.
fn gorev_com_sil(gorev_adi: &str) -> Result<bool, MotorHatasi> {
    let kok = com_kok_klasor_ac()?;
    let ad = Bstr::yeni(gorev_adi)?;
    let hr = unsafe { ((*(*kok.folder.0).vtbl).delete_task)(kok.folder.0, ad.0, 0) };
    if hr >= 0 || hr == HRESULT_FILE_NOT_FOUND || hr == HRESULT_PATH_NOT_FOUND {
        return Ok(true);
    }
    Err(MotorHatasi(format!(
        "Windows açılış görevi silinemedi (HRESULT 0x{:08X}).",
        hr as u32
    )))
}

/// Görevin XML metnini Task Scheduler COM API üzerinden okur (görev yoksa `None`).
fn gorev_com_xml_oku(gorev_adi: &str) -> Option<String> {
    let kok = com_kok_klasor_ac().ok()?;
    let ad = Bstr::yeni(gorev_adi).ok()?;
    let mut task_raw: *mut IRegisteredTask = null_mut();
    let hr = unsafe { ((*(*kok.folder.0).vtbl).get_task)(kok.folder.0, ad.0, &mut task_raw) };
    if hr < 0 || task_raw.is_null() {
        return None;
    }
    let task = ComPtr(task_raw);
    let mut xml_raw: BstrPtr = null_mut();
    let hr_xml = unsafe { ((*(*task.0).vtbl).get_xml)(task.0, &mut xml_raw) };
    if hr_xml < 0 || xml_raw.is_null() {
        return Some(String::new());
    }
    let xml_guard = Bstr(xml_raw);
    Some(Bstr::metne_cevir(xml_guard.0))
}

pub fn otomatik_komut() -> (PathBuf, &'static str) {
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from(format!("{AD}.exe")));
    (exe, "--tray")
}

/// Mevcut süreç belirtecinden kullanıcı SID metnini (`S-1-5-...`) okur;
/// kullanıcıca değiştirilebilen `USERDOMAIN`/`USERNAME` ortam değişkenlerine güvenmez.
pub fn oturum_kullanici_sid() -> Result<String, MotorHatasi> {
    let mut token: HANDLE = null_mut();
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0
        || token.is_null()
    {
        return Err(MotorHatasi(
            "Windows açılış ayarı değiştirilemedi: süreç belirteci açılamadı.".to_string(),
        ));
    }

    struct TokenKapat(HANDLE);
    impl Drop for TokenKapat {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { CloseHandle(self.0) };
            }
        }
    }
    let _tk = TokenKapat(token);

    let mut gereken: u32 = 0;
    unsafe {
        GetTokenInformation(token, TokenUser, null_mut(), 0, &mut gereken);
    }
    if gereken == 0 {
        return Err(MotorHatasi(
            "Windows açılış ayarı değiştirilemedi: kullanıcı SID boyutu alınamadı.".to_string(),
        ));
    }

    let mut buf = vec![0u64; (gereken as usize).div_ceil(8)];
    let mut yazilan: u32 = 0;
    let ok = unsafe {
        GetTokenInformation(
            token,
            TokenUser,
            buf.as_mut_ptr() as *mut core::ffi::c_void,
            (buf.len() * 8) as u32,
            &mut yazilan,
        )
    };
    if ok == 0 {
        return Err(MotorHatasi(
            "Windows açılış ayarı değiştirilemedi: kullanıcı SID bilgisi okunamadı.".to_string(),
        ));
    }

    let tu = unsafe { &*(buf.as_ptr() as *const TOKEN_USER) };
    let mut sid_ptr: *mut u16 = null_mut();
    if unsafe { ConvertSidToStringSidW(tu.User.Sid, &mut sid_ptr) } == 0 || sid_ptr.is_null() {
        return Err(MotorHatasi(
            "Windows açılış ayarı değiştirilemedi: kullanıcı SID metne çevrilemedi.".to_string(),
        ));
    }
    let sid = unsafe {
        let mut len = 0usize;
        while *sid_ptr.add(len) != 0 {
            len += 1;
        }
        let slice = std::slice::from_raw_parts(sid_ptr, len);
        let s = OsString::from_wide(slice).to_string_lossy().into_owned();
        LocalFree(sid_ptr as HLOCAL);
        s
    };
    if sid.is_empty() {
        return Err(MotorHatasi(
            "Windows açılış ayarı değiştirilemedi: boş kullanıcı SID'i.".to_string(),
        ));
    }
    Ok(sid)
}

fn xml_kacir(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
    out
}

pub fn gorev_xml(komut: &str, argumanlar: &str, kullanici: &str) -> String {
    let k = xml_kacir(komut);
    let a = xml_kacir(argumanlar);
    let u = xml_kacir(kullanici);
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-16\"?>\n\
<Task version=\"1.2\" xmlns=\"{TASK_NS}\">\n\
  <Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{u}</UserId></LogonTrigger></Triggers>\n\
  <Principals><Principal id=\"Author\"><UserId>{u}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>HighestAvailable</RunLevel></Principal></Principals>\n\
  <Settings>\n\
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>\n\
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>\n\
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>\n\
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>\n\
    <Enabled>true</Enabled>\n\
  </Settings>\n\
  <Actions Context=\"Author\"><Exec><Command>{k}</Command><Arguments>{a}</Arguments></Exec></Actions>\n\
</Task>\n"
    )
}

/// `schtasks /Query /XML` çıktısından `(komut, argümanlar)`; tek bir `Exec` yoksa `None`.
pub fn gorev_oku(metin: &str) -> Option<(String, String)> {
    // Bildirim "UTF-16" der ama çıktı OEM kod sayfasından çözülmüş UTF-8 metindir.
    let temiz = strip_xml_decl(metin);
    let doc = roxmltree::Document::parse(temiz).ok()?;
    let kok = doc.root_element();

    let mut eylemler = Vec::new();
    for actions in kok
        .children()
        .filter(|n| n.is_element() && n.has_tag_name((TASK_NS, "Actions")))
    {
        for child in actions.children().filter(|n| n.is_element()) {
            eylemler.push(child);
        }
    }

    if eylemler.len() != 1 || !eylemler[0].has_tag_name((TASK_NS, "Exec")) {
        return None;
    }

    let exec = eylemler[0];
    let komut = exec
        .children()
        .find(|n| n.is_element() && n.has_tag_name((TASK_NS, "Command")))
        .and_then(|n| n.text())
        .unwrap_or("")
        .trim()
        .trim_matches('"')
        .to_string();
    let arg = exec
        .children()
        .find(|n| n.is_element() && n.has_tag_name((TASK_NS, "Arguments")))
        .and_then(|n| n.text())
        .unwrap_or("")
        .trim()
        .to_string();

    Some((komut, arg))
}

fn strip_xml_decl(metin: &str) -> &str {
    let trimmed = metin.trim_start();
    if let Some(rest) = trimmed.strip_prefix("<?xml") {
        if let Some(end) = rest.find("?>") {
            return &rest[end + 2..];
        }
    }
    metin
}

/// Kurulu KGate görevinin `(komut, argümanlar)`:
/// görev yoksa `None`, var ama çözümlenemiyorsa `Some(("", ""))`.
pub fn gorev_hedefi_ile<F>(calistir_fn: F) -> Option<(String, String)>
where
    F: FnOnce(&[&OsStr]) -> Option<(bool, Vec<u8>)>,
{
    let (basarili, cikti) = calistir_fn(&[
        OsStr::new("/Query"),
        OsStr::new("/TN"),
        OsStr::new(AD),
        OsStr::new("/XML"),
    ])?;
    if !basarili {
        return None;
    }
    let metin = oem_coz(&cikti);
    Some(gorev_oku(&metin).unwrap_or_default())
}

pub fn gorev_hedefi() -> Option<(String, String)> {
    let xml = gorev_com_xml_oku(AD)?;
    Some(gorev_oku(&xml).unwrap_or_default())
}

pub fn ayni_yol(a: &Path, b: &Path) -> bool {
    mutlak_yol(a).to_string_lossy().to_lowercase()
        == mutlak_yol(b).to_string_lossy().to_lowercase()
}

pub fn otomatik_durum_ile(hedef: Option<(String, String)>, komut: &Path, arg: &str) -> bool {
    let Some((hk, ha)) = hedef else {
        return false;
    };
    if hk.is_empty() {
        return false;
    }
    let hp = Path::new(&hk);
    ayni_yol(hp, komut) && ha == arg && hp.is_file()
}

pub fn otomatik_durum() -> bool {
    let (komut, arg) = otomatik_komut();
    otomatik_durum_ile(gorev_hedefi(), &komut, arg)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TasiSonuc {
    Tasindi,
    Silindi,
}

pub fn eski_gorev_tasi_ile<H, A>(eski: &Path, hedef_fn: H, mut ayarla_fn: A) -> Option<TasiSonuc>
where
    H: FnOnce() -> Option<(String, String)>,
    A: FnMut(bool) -> Result<bool, MotorHatasi>,
{
    let hedef = hedef_fn()?;
    if hedef.0.is_empty() {
        let _ = ayarla_fn(false);
        return Some(TasiSonuc::Silindi);
    }
    if !ayni_yol(Path::new(&hedef.0), eski) {
        return None;
    }
    if let Ok(true) = ayarla_fn(true) {
        return Some(TasiSonuc::Tasindi);
    }
    let _ = ayarla_fn(false);
    Some(TasiSonuc::Silindi)
}

pub fn eski_gorev_tasi(eski: &Path) -> Option<TasiSonuc> {
    eski_gorev_tasi_ile(eski, gorev_hedefi, otomatik_ayarla)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GorevIslem {
    Sil { ad: String },
    Kaydet { ad: String, xml: String },
}

pub fn otomatik_ayarla_ile<K, C>(
    ac: bool,
    komut: &Path,
    arg: &str,
    korumali_fn: K,
    mut com_fn: C,
) -> Result<bool, MotorHatasi>
where
    K: FnOnce(&Path) -> bool,
    C: FnMut(GorevIslem) -> Result<bool, MotorHatasi>,
{
    if !ac {
        return com_fn(GorevIslem::Sil { ad: AD.to_string() });
    }
    if !korumali_fn(komut) {
        return Err(MotorHatasi(KURULU_DEGIL.to_string()));
    }
    let kullanici = oturum_kullanici_sid()?;
    let xml = gorev_xml(&komut.to_string_lossy(), arg, &kullanici);
    com_fn(GorevIslem::Kaydet {
        ad: AD.to_string(),
        xml,
    })
}

pub fn otomatik_ayarla(ac: bool) -> Result<bool, MotorHatasi> {
    let (komut, arg) = otomatik_komut();
    otomatik_ayarla_ile(ac, &komut, arg, korumali_konum_mu, |islem| match islem {
        GorevIslem::Sil { ad } => gorev_com_sil(&ad),
        GorevIslem::Kaydet { ad, xml } => gorev_com_kaydet(&ad, &xml),
    })
}
