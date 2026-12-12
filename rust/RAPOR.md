# KGate Rust (Tauri 2) Port Report

## Files Created (all inside `rust/`)

- `rust/ui/index.html`, `rust/ui/stil.css`, `rust/ui/uygulama.js` — exact copies of root `ui/*`; `index.html` adds a single `<script src="shim.js"></script>` line before `uygulama.js`.
- `rust/ui/shim.js` — thin adapter mapping `window.pywebview.api.*` to `window.__TAURI__.core.invoke(...)` and subscribing to backend `"durum"` events via `window.__TAURI__.event.listen`.
- `rust/src-tauri/Cargo.toml`, `Cargo.lock`, `.gitignore` — package config (`kgate_lib` + `KGate.exe`, LTO + strip in release).
- `rust/src-tauri/tauri.conf.json` — embedded assets (`../ui`), strict CSP (no external origins, no inline scripts), `withGlobalTauri: true`, no unused plugins.
- `rust/src-tauri/capabilities/default.json` — minimal capability for `main` window (`core:event:allow-listen`, `core:event:allow-unlisten` only; app commands explicitly registered in `invoke_handler`).
- `rust/src-tauri/build.rs` — embeds sorted `../../motor/licenses/*` via `include_str!` and runs `tauri_build::build()`.
- `rust/src-tauri/icons/icon.ico`, `icon.png` — KGate orange power icon generated for Windows exe/window resources.
- `rust/src-tauri/src/main.rs` — Windows GUI entry point (`windows_subsystem = "windows"` in release).
- `rust/src-tauri/src/lib.rs` — startup sequence (`windows_64bit`, UAC elevation, `--gorev-tasi`, `--tray`, `--yonetici-yok`, `webview2_var`, `tek_kopya`, `veri_hazirla`), Tauri builder and 21 registered commands.
- `rust/src-tauri/src/cekirdek/mod.rs` — constants, embedded motor bytes (`include_bytes!`), `motor_hazirla`, `komut_uret`, `komut_metni`, `list2cmdline`, `argv_ayir`, `calisan_komut_oku`, `komut_eslesiyor`, `calisan_kaydet`/`calisan_sil`, `Calistirici`, `dns_temizle`, `baska_calisiyor`/`baskasini_durdur`, `sistem32`/`calistir`/`oem_coz`.
- `rust/src-tauri/src/cekirdek/katalog.rs` — embedded `katalog.json`, `katalog_dogrula`, `katalog_yukle`, `alan_temizle`, `bulunan_uygulamalar`, `uygulamalar`, `kapsam`, `blacklist_yaz`, `varsayilan_ayarlar`, `ayar_dogrula`, `ayar_yukle`, `ayar_kaydet`.
- `rust/src-tauri/src/cekirdek/guvenlik.rs` — `baglanti_mi`, `baglanti_denetle`, `oge_turu`, `n_links`, `sil_guvenli`, `agac_temizle`, `sddl_oku`, `korumali_mi`/`korumali_mi_sddl`, `kilitle`, `veri_hazirla`, `yalniz_yonetici`, `korumali_konum_mu`/`korumali_konum_mu_sddl`.
- `rust/src-tauri/src/cekirdek/gorev.rs` — `otomatik_komut`, `gorev_xml`, `gorev_oku`, `gorev_hedefi`, `otomatik_durum`, `eski_gorev_tasi`, `otomatik_ayarla`.
- `rust/src-tauri/src/cekirdek/simge.rs` — `simge_exe`, `uygulama_exe`, `simge_cikar`, `simge_veri`.
- `rust/src-tauri/src/cekirdek/test_baglanti.rs` — `baglanti_dene`, `test_hedefleri`, `sina`, `ayar_ara`.
- `rust/src-tauri/src/uygulama.rs` — `Uygulama` state, 21 Tauri commands, tray icon renderer (`simge_resmi_rgba`) and menu, DWM titlebar colors, Win32 `GetOpenFileNameW` picker, `tek_kopya`, `webview2_var`, `sistem_koyu`, `yukselt`, `mesaj`, `bekci`/`itici`/`ilk_isler`/`simgeleri_yukle`, `test_basla`/`test_isci`/`test_uygula`.
- `rust/src-tauri/tests/cekirdek_test.rs` — 22 integration/unit tests ported from `test_cekirdek.py` (cases 1–25).

## Direct Crates (`Cargo.toml`)

- `tauri` (`2`, features: `tray-icon`) + build-dep `tauri-build` (`2`) — WebView2 window, embedded assets, native tray icon/menu, no external Tauri plugins (no shell/fs/http/dialog/opener plugins, no `devtools` feature).
- `serde`, `serde_json` — `katalog.json`, `ayarlar.json`, IPC state payloads.
- `sha2`, `sha1` — SHA-256 verification of the 3 engine files; SHA-1 cache key for `simge_veri` (matches Python cache filenames).
- `base64` — `data:image/png;base64,...` encoding for extracted app icons.
- `png` — PNG encoding of 64×64 RGBA extracted icons.
- `roxmltree` — read-only, namespace-aware XML parsing in `gorev_oku`.
- `native-tls` — Windows Schannel TLS with system certificate store and SNI verification for `baglanti_dene`.
- `windows-sys` (`0.59`) — Win32 APIs (ACL/SDDL, reparse/hardlink inspection, GDI icon extraction, DWM caption colors, Registry, named Event, `CommandLineToArgvW`, `ShellExecuteW`, `MessageBoxW`, `GetOpenFileNameW`, `GetSystemDirectoryW`, `MultiByteToWideChar`).

## Python → Rust Function Mapping

| Python (`cekirdek.py` / `arayuz.py`) | Rust (`rust/src-tauri/src/...`) |
|---|---|
| `yonetici_mi`, `GELISTIRME`, `VERI`, `windows_64bit` | `cekirdek::{yonetici_mi, gelistirme_mi, gelistirme_mi_args, veri_klasoru, windows_64bit}` |
| `_sistem32`, `_calistir` | `cekirdek::{sistem32, calistir}` |
| `katalog_dogrula`, `katalog_yukle` | `cekirdek::katalog::{katalog_dogrula, katalog_yukle}` |
| `alan_temizle`, `bulunan_uygulamalar`, `uygulamalar`, `kapsam`, `blacklist_yaz` | `cekirdek::katalog::{alan_temizle, bulunan_uygulamalar, uygulamalar, kapsam, blacklist_yaz}` |
| `varsayilan_ayarlar`, `ayar_dogrula`, `ayar_yukle`, `ayar_kaydet` | `cekirdek::katalog::{varsayilan_ayarlar, ayar_dogrula, ayar_yukle, ayar_kaydet}` |
| `komut_uret`, `komut_metni`, `argv_ayir`, `calisan_komut_oku`, `komut_eslesiyor`, `calisan_kaydet`, `calisan_sil` | `cekirdek::{komut_uret, komut_metni, list2cmdline, argv_ayir, calisan_komut_oku, komut_eslesiyor, calisan_kaydet, calisan_sil}` |
| `motor_hazirla`, `lisanslar`, `Calistirici`, `dns_temizle`, `baska_calisiyor`, `baskasini_durdur` | `cekirdek::{motor_hazirla, motor_hazirla_ile, lisanslar, Calistirici, dns_temizle, baska_calisiyor, baskasini_durdur}` |
| `_baglanti_mi`, `_baglanti_denetle`, `_tur`, `_sil`, `agac_temizle` | `cekirdek::guvenlik::{baglanti_mi, baglanti_denetle, oge_turu, n_links, sil_guvenli, agac_temizle}` |
| `_sddl`, `korumali_mi`, `_icacls`, `_kilitle`, `veri_hazirla` | `cekirdek::guvenlik::{sddl_oku, korumali_mi, korumali_mi_sddl, kilitle, veri_hazirla}` |
| `_yalniz_yonetici`, `korumali_konum_mu` | `cekirdek::guvenlik::{yalniz_yonetici, korumali_konum_mu, korumali_konum_mu_sddl}` |
| `otomatik_komut`, `gorev_xml`, `gorev_oku`, `gorev_hedefi`, `otomatik_durum`, `eski_gorev_tasi`, `otomatik_ayarla` | `cekirdek::gorev::{otomatik_komut, gorev_xml, gorev_oku, gorev_hedefi, otomatik_durum, eski_gorev_tasi, otomatik_ayarla}` |
| `simge_exe`, `uygulama_exe`, `simge_cikar`, `simge_veri` | `cekirdek::simge::{simge_exe, uygulama_exe, simge_cikar, simge_veri}` |
| `baglanti_dene`, `test_hedefleri`, `sina`, `ayar_ara` | `cekirdek::test_baglanti::{baglanti_dene, test_hedefleri, sina, ayar_ara}` |
| `Api.*` (21 methods) | `uygulama::{hazir, ac_kapa, dns_sec, profil_sec, calisana_don, uyg_degis, uyg_kaldir, uyg_ekle_katalog, uyg_ekle_ozel, exe_sec, alanlari_kaydet, otomatik, animasyon, gorunum, tema, baskasini_durdur, hata_kapat, lisanslar, test_bul, test_sina, test_iptal}` |
| `Uygulama` + `tepsi_menu`, `simge_resmi`, `baslik_cubugu`, `tek_kopya`, `webview2_var`, `sistem_koyu`, `yukselt`, `mesaj` | `uygulama::{Uygulama, simge_resmi_rgba, baslik_cubugu_ayarla, tek_kopya, webview2_var, sistem_koyu, yukselt, mesaj}` |

## Differences / Not Ported

- **First-hide tray balloon notification** (`self.tepsi.notify(...)` in `arayuz.py:686`): Tauri 2's built-in `TrayIcon` does not expose Win32 `Shell_NotifyIcon` `NIF_INFO` toast notifications directly; hiding to tray works identically without the one-time balloon toast.
- **Embedded resources**: `katalog.json`, the 3 engine files (`motor/*`), and `motor/licenses/*` are compiled directly into `KGate.exe` via `include_str!`/`include_bytes!` rather than shipped beside the executable in `_internal/`.
- **Autostart ACL check**: `korumali_konum_mu` is always enforced in `otomatik_ayarla` (since the Rust binary is always a compiled executable, unlike Python's unfrozen dev mode).
- **TLS backend**: `baglanti_dene` uses Windows Schannel (`native-tls`) instead of Python's OpenSSL, so it uses the Windows certificate store natively (including Windows automatic root cert fetch).
- **UI About text**: `rust/ui/index.html` is kept verbatim from `ui/index.html` per task instructions, so its third-party library bullet list still mentions Python/pywebview/pystray rather than Tauri/Rust crates.
- **State push channel**: Backend state updates use Tauri event emission (`emit_to("main", "durum", ...)`) instead of `evaluate_js("kg.durum(...)")`.
- **Inno Setup / build script**: `kurulum.iss` and `derle.bat` were not modified (outside `rust/`).

## Build & Verification Status

- `cargo build --release --offline`: **clean** (`rust/src-tauri/target/release/KGate.exe`; PE verified: `DllCharacteristics = 0xC160` with Control Flow Guard `CF instrumented`, `Dependent Load Flag = 0x0800`).
- `cargo clippy --all-targets -- -D warnings`: **clean (0 warnings)**.
- `cargo test --offline` (normal Windows shell): **22 passed, 0 failed, 2 ignored** (`rust/src-tauri/tests/cekirdek_test.rs`, including mandatory NTFS junction & hardlink assertions in `t17`, `t18`, `t23` and security regression suite `t26`).
- `cargo test --offline -- --ignored` (with live network): **2 passed, 0 failed** (`t22_gercek_ag_tls_pozitif`, `t22_gercek_ag_tls_negatif`).
- `cargo audit --file rust/src-tauri/Cargo.lock`: **0 vulnerabilities** across 442 crate dependencies (1627 advisories loaded from RustSec DB). 1 informational warning: `RUSTSEC-2026-0543` (`chrono 0.4.45` — `unmaintained`, no fixed upgrade available). `chrono` is only listed in `Cargo.lock` as an unused optional dependency of `serde_with 3.25.0` (a transitive build/helper dep of `tauri-utils`); `cargo tree -i chrono` confirms `chrono` is not compiled into `KGate.exe`.

### Remaining Unverified (per constraints)

- **Interactive GUI, tray menu, DWM titlebar, `--tray`, `--yonetici-yok` manual launch**: Not launched interactively.
- **Elevated/admin live flows**: Live `veri_hazirla` execution on `C:\ProgramData\KGate`, live `goodbyedpi.exe` start/stop/WinDivert, and live `schtasks` creation/deletion/`--gorev-tasi` were not executed per constraints (atomic DACL replacement, reparse-point refusal, parent ACL check, handle pinning, token SID resolution, and `NtQueryInformationProcess` command-line reading were verified via non-elevated unit/integration tests).

## Security fixes

Mapped to the merged findings from `INCELEME-opus.md` and `INCELEME-carbon.md` (and `AG_FIX.md`):

1. **Data folder & LocalAppData from env vars + parent ACL/reparse checks**:
   - Replaced `ProgramData` / `LOCALAPPDATA` env var lookups with `SHGetKnownFolderPath` (`FOLDERID_ProgramData`, `FOLDERID_LocalAppData`, `KF_FLAG_DEFAULT_PATH` + `CoTaskMemFree`) in `rust/src-tauri/src/cekirdek/mod.rs:156-192` and `rust/src-tauri/src/uygulama.rs:1805-1812`.
   - Normalized paths via `mutlak_yol` in `baglanti_denetle` (`rust/src-tauri/src/cekirdek/guvenlik.rs:129-143`) and added `ust_klasorler_guvenli_mi_sddl` / `ust_klasorler_guvenli_mi` (`rust/src-tauri/src/cekirdek/guvenlik.rs:1045-1077`), enforced before and after directory creation in `veri_hazirla` (`rust/src-tauri/src/cekirdek/guvenlik.rs:1117-1139`).
2. **Atomic root ACL in `veri_hazirla` + fail-closed `korumali_mi(kok)` verification**:
   - Added `KORUMALI_KOK_SDDL`, `dacl_sddl_uygula_tutamac`, and `kok_dacl_uygula` (`rust/src-tauri/src/cekirdek/guvenlik.rs:58-60, 824-1041`) opening the directory with `FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT`, verifying on-handle it is a non-reparse directory, enabling `SeTakeOwnershipPrivilege`/`SeRestorePrivilege` if ownership must be taken first, and writing owner `BA` + `PROTECTED_DACL_SECURITY_INFORMATION` with the exact 3 ACEs atomically via `SetSecurityInfo` (stripping all foreign explicit/inherited ACEs), followed by a fail-closed `korumali_mi(kok)` check (`rust/src-tauri/src/cekirdek/guvenlik.rs:1032-1040, 1147-1174`).
   - Updated `sddl_oku` (`rust/src-tauri/src/cekirdek/guvenlik.rs:677-736`) to read via `GetSecurityInfo` on a `FILE_FLAG_OPEN_REPARSE_POINT` handle.
3. **Removed elevated `powershell.exe` in `calisan_komut_oku`**:
   - Removed the `powershell` branch from `calistir` (`rust/src-tauri/src/cekirdek/mod.rs:202-209`).
   - Replaced `calisan_komut_oku` with `OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION)` + `NtQueryInformationProcess(ProcessCommandLineInformation = 60)` via `komut_oku_handle` (`rust/src-tauri/src/cekirdek/mod.rs:554-635`), and added `Calistirici::komut_oku` (`rust/src-tauri/src/cekirdek/mod.rs:841-846`) reading directly from the owned child process handle in `baslat_kilitli` (`rust/src-tauri/src/uygulama.rs:1145-1155`).
4. **Startup hardening (`WEBVIEW2_*`, DLL search order, `/DEPENDENTLOADFLAG:0x800`, `yukselt` `lpDirectory`)**:
   - Added `dll_arama_sikilastir()` (`SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32)` + `SetDllDirectoryW(L"")`) and `webview2_ortam_temizle()` (case-insensitive removal of all `WEBVIEW2_*` env vars) in `rust/src-tauri/src/cekirdek/mod.rs:120-138`, invoked first thing in `main()` (`rust/src-tauri/src/main.rs:4`) and at the top of `run()` when elevated before Tauri initializes (`rust/src-tauri/src/lib.rs:20-25`).
   - Added `cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800` in `rust/src-tauri/build.rs:38`.
   - Passed `sistem32()` as `lpDirectory` in `yukselt()` (`rust/src-tauri/src/uygulama.rs:110-124`).
5. **`motor_hazirla` TOCTOU handle pinning (`FILE_SHARE_READ`)**:
   - Added `MotorKilidi` (`rust/src-tauri/src/cekirdek/mod.rs:289-293`) opened with `share_mode(FILE_SHARE_READ)` and `FILE_FLAG_OPEN_REPARSE_POINT`, verified on-handle for file attributes and SHA-256 in `motor_hazirla_ile` (`rust/src-tauri/src/cekirdek/mod.rs:356-399`).
   - Stored `motor_kilidi` in `IcDurum` (`rust/src-tauri/src/uygulama.rs:647`) and kept all 3 handles open from verification through `CreateProcess` until state transitions to `"acik"` or fails/stops (`rust/src-tauri/src/uygulama.rs:1030-1138`).
6. **Handle-based delete & lock-before-descend (`sil_klasor_guvenli_ile` / `agac_temizle`)**:
   - Replaced path-based `read_dir`/delete with `klasor_girdileri_tutamactan` (`GetFileInformationByHandleEx(FileFullDirectoryInfo)`), `tutamaci_sil_isaretle` (`FileDispositionInfoEx` with `FileDispositionInfo` fallback), `tutamacla_sil_tek`, and `sil_klasor_guvenli_ile` (`rust/src-tauri/src/cekirdek/guvenlik.rs:274-498`): locks folders before descending when `!guvenilir`, opens without `FILE_SHARE_DELETE` using `FILE_FLAG_OPEN_REPARSE_POINT`, re-verifies attributes on handle, and deletes by handle without ever following a swapped junction.
   - Updated `agac_temizle` (`rust/src-tauri/src/cekirdek/guvenlik.rs:504-674`) to enumerate from pinned handles and pass the lock callback into folder deletion when `!guvenilir`.
7. **WebView2 hardening**:
   - Removed `.disable_drag_drop_handler()` so OS drops cannot navigate the elevated WebView2; added `.on_navigation` (`gezinme_izinli_mi`: only `http://tauri.localhost` with no port), `.on_new_window(|_, _| NewWindowResponse::Deny)`, and `.on_download(|_, _| false)` (`rust/src-tauri/src/uygulama.rs:82-84, 1827-1844`).
   - Added `agac_baglanti_denetle(&webview_dir)` before constructing the WebView (`rust/src-tauri/src/cekirdek/guvenlik.rs:146-226`, `rust/src-tauri/src/uygulama.rs:1819-1825`).
8. **Shared network-path validator**:
   - Added `yerel_sabit_yol` and `yerel_sabit_exe` (`rust/src-tauri/src/cekirdek/guvenlik.rs:1290-1329`) rejecting leading `\`/`/` (`\\`, `//`, `\/`, `/\`, `\??\`, `\\?\UNC`, `\\.\`), resolving via `mutlak_yol`, requiring `X:\` with no extra `:`, and checking `GetDriveTypeW == DRIVE_FIXED`.
   - Enforced across `ayar_dogrula` (`rust/src-tauri/src/cekirdek/katalog.rs:561`), `uyg_ekle_ozel` (`rust/src-tauri/src/uygulama.rs:1346`), `exe_sec` (`rust/src-tauri/src/uygulama.rs:1937`), `simge_veri` / `uygulama_exe` (`rust/src-tauri/src/cekirdek/simge.rs:175-177, 309`), and `korumali_konum_mu_sddl` (`rust/src-tauri/src/cekirdek/guvenlik.rs:1336`).
9. **Mandatory link tests & TLS tests**:
   - Converted junction and hardlink creation in `t17`, `t18`, `t23` to unconditional `assert!`/`expect` (`rust/src-tauri/tests/cekirdek_test.rs:709, 756, 760, 845, 853, 1326`).
   - Replaced silent `t22` with `#[ignore]` positive (`t22_gercek_ag_tls_pozitif`) and negative (`t22_gercek_ag_tls_negatif`: wrong host, expired, self-signed) TLS assertion tests (`rust/src-tauri/tests/cekirdek_test.rs:1490-1513`), plus added `t26_guvenlik_sertlestirmeleri` (`rust/src-tauri/tests/cekirdek_test.rs:1517-1595`).
10. **Supply chain**:
    - Narrowed `[lib] crate-type` to `["rlib"]` (keeping `[[bin]]`) in `rust/src-tauri/Cargo.toml:10`.
    - Installed `cargo-audit v0.23.0` and audited `rust/src-tauri/Cargo.lock` (result recorded above).
11. **LOW findings**:
    - **Single-instance squatting**: moved `veri_hazirla` ahead of `tek_kopya` in `--gorev-tasi` (`rust/src-tauri/src/lib.rs:44-51`); hardened `tek_kopya` (`rust/src-tauri/src/uygulama.rs:202-286`) to use `Global\KGate-tek-kopya` with an admin-only `SECURITY_ATTRIBUTES` when elevated, verify owner `BA`/`SY` via `GetSecurityInfo` on `ERROR_ALREADY_EXISTS`, and return an error displayed via `mesaj()` on `ERROR_ACCESS_DENIED` or untrusted owner (`rust/src-tauri/src/lib.rs:62-69`).
    - **Task `UserId` from token SID**: replaced `USERDOMAIN`/`USERNAME` with `oturum_kullanici_sid()` (`OpenProcessToken` + `GetTokenInformation(TokenUser)` + `ConvertSidToStringSidW`) in `rust/src-tauri/src/cekirdek/gorev.rs:26-95, 281`.
    - **`oem_coz` length check**: `i32::try_from(baytlar.len())` in `rust/src-tauri/src/cekirdek/mod.rs:227`.
    - **`args_os` instead of `args`**: updated `lib.rs:38`, `cekirdek/mod.rs:145-152`, and `uygulama.rs:102-105`.
    - **Bounded child line reads**: `satir_oku_sinirli` capped at `MAKS_SATIR_BAYT = 8192` in `rust/src-tauri/src/cekirdek/mod.rs:51, 708-733, 756-771`.
    - **Reader-thread join with deadline**: `Condvar` wait bounded to `OKUYUCU_BEKLEME = 1s` + `is_finished()` check in `Calistirici::son_cikti` (`rust/src-tauri/src/cekirdek/mod.rs:52, 856-879`).
    - **`test.suruyor` `Drop` guard & safe DNS lookup**: `TestSuruyorKoruyucu` in `test_isci` (`rust/src-tauri/src/uygulama.rs:1564-1575`) and non-panicking `ad_dns.get(k)` in `ayar_ara` (`rust/src-tauri/src/cekirdek/test_baglanti.rs:340`).
    - **Control Flow Guard**: added `rustflags = ["-C", "control-flow-guard"]` for `x86_64-pc-windows-msvc` in `rust/src-tauri/.cargo/config.toml:1-2`.

## Round 3

Implemented all Round-3 security fixes (`INCELEME2-opus.md` / `AG_FIX2.md`), signed in-app updater, and NSIS per-machine installer with 1.2.x Inno Setup upgrade path:

### A. Security fixes

1. **HIGH — Atomic root creation (`CreateDirectoryW` + protected SD), untrusted root rename-aside, validated migration, and subfolder explicit-ACE check**:
   - Added `klasor_olustur_sd` (`rust/src-tauri/src/cekirdek/guvenlik.rs:859-885`) creating the root directory in a single `CreateDirectoryW` call with `SECURITY_ATTRIBUTES` built from `KORUMALI_KOK_SDDL` (zero create-then-lock window).
   - Added `tutamacla_yeniden_adlandir` (`rust/src-tauri/src/cekirdek/guvenlik.rs:889-965`) opening an existing untrusted root with `FILE_FLAG_OPEN_REPARSE_POINT`, `DELETE | FILE_READ_ATTRIBUTES`, and `dwShareMode = 0` (no share), verifying non-reparse on-handle, and renaming via `SetFileInformationByHandle(FileRenameInfo)` to `KGate.eski-<timestamp>` owned by Administrators before deleting by handle.
   - Added `eski_kok_icerigini_tasi` (`rust/src-tauri/src/cekirdek/guvenlik.rs:999-1065`) migrating only validated content from an untrusted old root (`ayarlar.json` parsed and sanitized through `ayar_dogrula`, `simgeler\*.png` verified non-reparse/non-hardlink with PNG magic header; `motor\`, `webview\`, and other files are recreated fresh and never adopted).
   - Added `yalniz_devralinan_ace_mi_sddl` / `yalniz_devralinan_ace_mi` (`rust/src-tauri/src/cekirdek/guvenlik.rs:799-845`) and `alt_klasorleri_dogrula_ve_kur` (`rust/src-tauri/src/cekirdek/guvenlik.rs:1407-1462`) requiring `motor\` and `simgeler\` on every start to carry only inherited (`ID`) ACEs with no `P` flag and trusted owner; otherwise deleting by handle and recreating fresh.
   - Rebuilt `veri_hazirla` on top of testable `veri_hazirla_sd` (`rust/src-tauri/src/cekirdek/guvenlik.rs:1466-1655`), failing closed with a Turkish message if the name is taken again on recreate (`ErrorKind::AlreadyExists`).
   - Replaced disk-based `gorev.xml` + `schtasks.exe` with Windows Task Scheduler 2.0 COM API (`ITaskService` / `ITaskFolder` / `IRegisteredTask`) in `rust/src-tauri/src/cekirdek/gorev.rs:48-350, 533-628`: `Connect`, `GetFolder("\\")`, `RegisterTask` (in-memory XML BSTR, zero files on disk), `DeleteTask`, `GetTask` + `get_Xml`, with explicit `ComKok` drop ordering releasing COM interfaces before `CoUninitialize`. Added read-only `gorev_com_kok_erisim_test` (`rust/src-tauri/src/cekirdek/gorev.rs:281-284`).
2. **MEDIUM — WebView2 data folder inside protected root**:
   - Added `webview_veri_klasoru` (`rust/src-tauri/src/uygulama.rs:96-112`) returning `<veri>\webview` (`C:\ProgramData\KGate\webview`) when elevated (`etkin_yonetici`) and `%LOCALAPPDATA%\KGate-dev\webview` (KnownFolder API) in dev mode.
   - Updated `pencere_kur` (`rust/src-tauri/src/uygulama.rs:2127-2136`) to use `webview_veri_klasoru` and removed the startup full-tree `agac_baglanti_denetle` scan.
3. **LOWs**:
   - Hardened `yerel_sabit_exe` (`rust/src-tauri/src/cekirdek/guvenlik.rs:1805-1837`) to call `baglanti_denetle(&tam)` and open the target with `FILE_FLAG_OPEN_REPARSE_POINT`, rejecting reparse points and directories on-handle.
   - Added `bilinen_ortam_degeri` (`rust/src-tauri/src/cekirdek/mod.rs:199-221`, resolving standard Windows folders via `SHGetKnownFolderPath`), updated `ortam_ac` / `yerel_sabit_desen_yol` / `bulunan_uygulamalar` (`rust/src-tauri/src/cekirdek/katalog.rs:309-358`) and `desen_parcalari` / `adaylari_bul` (`rust/src-tauri/src/cekirdek/simge.rs:57-189`) to validate expanded `%VAR%` paths through `yerel_sabit_yol` before touching the filesystem.
   - Replaced all `.lock().unwrap()` call sites in `rust/src-tauri/src/uygulama.rs` (via `ic_kilitle` / `app_kilitle` at lines 780-786 and `unwrap_or_else(|e| e.into_inner())`) and `rust/src-tauri/src/lib.rs:99` with poison-tolerant locking. Remaining LOWs documented in `rust/GUVENLIK.md` ("Kalan risk").

### B. Signed in-app updater

- Added `tauri-plugin-updater = "2"` (`rust/src-tauri/Cargo.toml:21`) registered in `rust/src-tauri/src/lib.rs:90`.
- Configured `plugins.updater` in `rust/src-tauri/tauri.conf.json:33-41` with GitHub Releases endpoint `https://github.com/MrainN/KGate/releases/latest/download/latest.json`, `"pubkey": "KGATE_UPDATER_PUBKEY_PLACEHOLDER"`, and `"installMode": "passive"`. No `updater:*` permissions added to `rust/src-tauri/capabilities/default.json` (all updater calls happen in Rust).
- Added `guncelleme_denetle: bool` (default `true`) to `Ayarlar`, `varsayilan_ayarlar`, `ayar_dogrula`, and `ayar_mapten_birlestir` (`rust/src-tauri/src/cekirdek/katalog.rs:84, 459, 521-528, 623-626`).
- Added `GuncellemeDurum`, startup one-shot check (`baslangic_guncelleme_planla`: ~5 s after launch, at most once per launch, never while `test.suruyor`), `guncelleme_denetle_ic`, `guncelleme_kur_ic`, `guncelleme_ertele`, `guncelleme_ayar`, and Rust Tauri commands (`rust/src-tauri/src/uygulama.rs:584-590, 891-1147, 2310-2328`, `rust/src-tauri/src/lib.rs:126-129`).
- `guncelleme_kur_ic` enforces HTTPS on `download_url`, downloads and verifies the minisign signature in memory via `Update::download` + `Update::verify` + PE `MZ` check, writes the verified installer into the admin-only protected subfolder `C:\ProgramData\KGate\guncelleme\KGate-Guncelleme.exe` prepared by `guncelleme_klasoru_hazirla` (`rust/src-tauri/src/cekirdek/guvenlik.rs:1580-1628`), stops the engine cleanly, and launches the installer with `/P /UPDATE /R` and `current_dir(sistem32())`.
- Added Turkish update prompt (`"KGate X.Y.Z çıktı. Şimdi güncellensin mi?"` with `Güncelle` / `Sonra`, `textContent` only) and `"Güncellemeleri denetle"` settings switch in `rust/ui/index.html:66-74, 150-151`, `rust/ui/stil.css:132-135`, `rust/ui/shim.js:30-33`, and `rust/ui/uygulama.js:153-169, 267, 487, 514-515`.

### C. NSIS installer & 1.2.x upgrade

- Enabled Tauri NSIS bundler in `rust/src-tauri/tauri.conf.json:17-32`: `active: true`, `targets: ["nsis"]`, `createUpdaterArtifacts: true`, `installMode: "perMachine"` (`C:\Program Files\KGate`, admin required), `languages: ["Turkish", "English"]`, `installerHooks: "./windows/installer-hooks.nsh"`.
- Added `rust/src-tauri/windows/installer-hooks.nsh:1-125`: stops `KGate.exe` and `goodbyedpi.exe`, detects 1.2.x Inno Setup install (`{D2AD980B-EAA1-48C3-B0AA-A2675E4208DA}_is1` or `DisplayName == "KGate"` with Inno keys), checks reparse attributes before backing up `C:\ProgramData\KGate\ayarlar.json` and exporting any existing `KGate` scheduled task XML, runs Inno uninstaller with `/VERYSILENT /SUPPRESSMSGBOXES /NORESTART`, restores `ayarlar.json` and task XML, runs `KGate.exe --gorev-tasi` post-install, and removes the `KGate` task on real uninstall (`$UpdateMode <> 1`).
- Documented release/signing steps in `rust/YAYIN.md`.

### Round 3 Build & Verification Status

- `cargo build --release --offline`: **clean** (`rust/src-tauri/target/release/KGate.exe`, 10.1 MB).
- `cargo clippy --all-targets --offline -- -D warnings`: **clean (0 warnings)**.
- `cargo test --offline` (normal Windows shell): **24 passed, 0 failed, 2 ignored** (added `t27_tur3_kok_sd_ve_yeniden_olusturma`, `t28_tur3_guncelleyici_ayar_ve_baglanti_reddi`, and COM + no-`gorev.xml` assertions in `t24_gorev_oku_ve_tasi` at `rust/src-tauri/tests/cekirdek_test.rs:1450-1491, 1634-1827`).
- `cargo test --offline -- --ignored` (live network): **2 passed, 0 failed**.
- `cargo audit --file rust/src-tauri/Cargo.lock`: **0 vulnerabilities, 0 yanked** across 479 dependencies (1641 advisories loaded; updated `serde` 1.0.229 → 1.0.230; 1 unreachable optional-dep warning `RUSTSEC-2026-0543` `chrono`, `cargo tree -i chrono` empty).
- `npx @tauri-apps/cli@2 build --bundles nsis`: produced unsigned NSIS installer `rust/src-tauri/target/release/bundle/nsis/KGate_1.2.3_x64-setup.exe` (2.79 MiB). Updater `.sig` signing was skipped by Tauri CLI because `TAURI_SIGNING_PRIVATE_KEY` / owner key pair does not exist yet (expected; placeholder `KGATE_UPDATER_PUBKEY_PLACEHOLDER` is in place).

## Round 4

Fixed all HIGH, MEDIUM, and LOW findings from `INCELEME3-carbon.md` (`AG_FIX3.md`):

1. **HIGH — Removed `$PLUGINSDIR\kgate_gorev.xml` + `schtasks /Create /XML` and pinned updater `TEMP`/`TMP` (`installer-hooks.nsh:119`)**:
   - Removed the `$PLUGINSDIR\kgate_gorev.xml` export and `schtasks /Create /XML` path entirely from `rust/src-tauri/windows/installer-hooks.nsh:363-466`.
   - During a 1.2.x Inno upgrade, `NSIS_HOOK_PREINSTALL` queries `"$SYSDIR\schtasks.exe" /Query /TN KGate` solely for its exit code and writes an empty marker file `$WINDIR\KGate-Gecis\gorev.var` inside the admin-only staging folder (`rust/src-tauri/windows/installer-hooks.nsh:403-412`).
   - `NSIS_HOOK_POSTINSTALL` runs `"$INSTDIR\KGate.exe" --gorev-tasi` (`rust/src-tauri/windows/installer-hooks.nsh:457-466`), which calls `gecis_geri_yukle` (`rust/src-tauri/src/cekirdek/guvenlik.rs:1995-2002, 2017-2142`) to recreate the scheduled task via the existing Task Scheduler 2.0 COM API (`otomatik_ayarla(true)`) and deletes `gorev.var` by handle.
   - Pinned `TEMP` and `TMP` to the admin-only `C:\ProgramData\KGate\guncelleme` folder when spawning the verified updater installer in `rust/src-tauri/src/uygulama.rs:1122-1129`.

2. **HIGH — Removed `$PLUGINSDIR\kgate_ayarlar.json` / `CopyFiles` and added real Inno uninstall polling (`installer-hooks.nsh:95`)**:
   - Removed `$PLUGINSDIR\kgate_ayarlar.json` backup/restore and `CreateDirectory` / `CopyFiles` on `$COMMONAPPDATA\KGate` completely (`rust/src-tauri/windows/installer-hooks.nsh:167-455`).
   - Added `_KGATE_GECIS_KLASORU_HAZIRLA` (`rust/src-tauri/windows/installer-hooks.nsh:167-252`) creating `$WINDIR\KGate-Gecis` in a single `CreateDirectoryW` call with protected admin-only SDDL `O:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)`, failing closed with a Turkish message and `Abort` if it already exists as a reparse point or cannot be cleanly created.
   - Added `_KGATE_AYAR_TASI` (`rust/src-tauri/windows/installer-hooks.nsh:254-361`) pinning `$COMMONAPPDATA\KGate` with `FILE_SHARE_READ` + `FILE_FLAG_OPEN_REPARSE_POINT`, verifying both root and `ayarlar.json` are non-reparse (`nNumberOfLinks <= 1`, `<= 1 MiB`), writing a fresh admin-only file into `$WINDIR\KGate-Gecis\ayarlar.json`, and marking the source for deletion by handle.
   - Added `_KGATE_INNO_SUREC_VAR` (`rust/src-tauri/windows/installer-hooks.nsh:81-143`, `CreateToolhelp32Snapshot` + `Process32FirstW`/`Process32NextW`) and a 60-second polling loop (`rust/src-tauri/windows/installer-hooks.nsh:414-447`) waiting until the Inno Uninstall registry key is gone and no `unins*.exe` or `_iu*.tmp` process remains; on timeout, aborts installation with a Turkish error message.
   - Added `gecis_klasoru()` (`rust/src-tauri/src/cekirdek/mod.rs:195-199`, `SHGetKnownFolderPath(FOLDERID_Windows)`) and `gecis_geri_yukle_ile` / `gecis_geri_yukle` (`rust/src-tauri/src/cekirdek/guvenlik.rs:75, 816-843, 2017-2142`) verifying non-reparse path, parent ACLs, and admin-only protected DACL on-handle, migrating `ayarlar.json` through `ayar_dogrula`, recreating the task via COM if `gorev.var` exists, and deleting all staging files and the staging directory by handle.

3. **MEDIUM — Held `DELETE` handle across untrusted-root rename-aside, relative `ayarlar.json`-only migration, handle-based tree deletion (`guvenlik.rs:900`)**:
   - Updated `tutamacla_yeniden_adlandir` (`rust/src-tauri/src/cekirdek/guvenlik.rs:1122-1202`) to open the untrusted root with `FILE_LIST_DIRECTORY | FILE_READ_ATTRIBUTES | DELETE`, `dwShareMode = 0`, `FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT`, and return the open `Tutamac` kept held throughout migration and deletion (`rust/src-tauri/src/cekirdek/guvenlik.rs:1947-1993`).
   - Added relative `NtCreateFile` opener `nt_ac_goreli` (`rust/src-tauri/src/cekirdek/guvenlik.rs:980-1074`) and `handle_oku_sinirli` (`rust/src-tauri/src/cekirdek/guvenlik.rs:1076-1120`) and replaced `eski_kok_icerigini_tasi` with `eski_kok_ayar_tasi_tutamac` (`rust/src-tauri/src/cekirdek/guvenlik.rs:1221-1234`), reading ONLY `ayarlar.json` relative to the held `KGate.eski-*` handle (no reparse points, no hardlinks, sanitized via `ayar_dogrula`) and never copying any other files or icons.
   - Replaced path-based cleanup of `KGate.eski-*` with `sil_tutamac_agaci` / `goreli_silme_tutamaci_ac` (`rust/src-tauri/src/cekirdek/guvenlik.rs:1240-1340`), deleting the entire old tree via relative `dwShareMode = 0` + `FILE_OPEN_REPARSE_POINT` handles and applying protected DACL directly on-handle (`SetSecurityInfo`, zero `icacls /reset`), leaving and continuing with defaults if cleanup fails.
   - Removed `FILE_SHARE_WRITE` from directory opens in `sil_klasor_guvenli_ile` (`dwShareMode = 0`, `rust/src-tauri/src/cekirdek/guvenlik.rs:475-486`) and `agac_temizle` (`FILE_SHARE_READ`, `rust/src-tauri/src/cekirdek/guvenlik.rs:574-583, 626-635`), and switched elevated folder locking in `veri_hazirla` and `guncelleme_klasoru_hazirla` from `kilitle` (`icacls`) to handle-based `dacl_sddl_uygula_tutamac` (`rust/src-tauri/src/cekirdek/guvenlik.rs:2161, 2205`).

4. **LOW — Self-deadlock in `guncelleme_denetle_ic` (`uygulama.rs:940`)**:
   - Extracted `guncelleme_denetle_mesgul_durum` (`rust/src-tauri/src/uygulama.rs:934-941`) taking `let mut ic = self.ic_kilitle()` and returning `self.durum_kilitli(&mut ic)` instead of calling `self.durum()` while holding the mutex, called at the top of `guncelleme_denetle_ic` (`rust/src-tauri/src/uygulama.rs:943-950`).
   - Added deadlock regression unit test `guncelleme_denetle_test_suruyorken_kilitlenmez` (`rust/src-tauri/src/uygulama.rs:2350-2398`) verifying non-blocking completion under a 2-second timeout while `test.suruyor` or `guncelleme.indiriliyor` is true.

5. **LOW — Explicit-ACE check on `webview` (`guvenlik.rs:1416`)**:
   - Included `WEBVIEW` (`"webview"`) in `alt_klasorleri_dogrula_ve_kur` (`rust/src-tauri/src/cekirdek/guvenlik.rs:1837-1891`), verifying `yalniz_devralinan_ace_mi` on every startup and deleting/recreating `webview` if it carries explicit ACEs, a protected DACL, an untrusted owner, or is a link/file.
   - Added explicit-ACE regression coverage for `webview` in `t27_tur3_kok_sd_ve_yeniden_olusturma` (`rust/src-tauri/tests/cekirdek_test.rs:1750-1790`).

6. **LOW — Force `$INSTDIR` to `$PROGRAMFILES64\KGate` and disable downgrades (`tauri.conf.json:26`)**:
   - Added `"allowDowngrades": false` and `"template": "./windows/installer.nsi"` in `rust/src-tauri/tauri.conf.json:26-34`.
   - Created custom NSIS template `rust/src-tauri/windows/installer.nsi` removing `MUI_PAGE_DIRECTORY` (`:244`), forcing `$INSTDIR` to `"$PROGRAMFILES64\${PRODUCTNAME}"` while clearing `/D=` in `.onInit` (`:330-333`) and `RestorePreviousInstallLocation` (`:665-669`), and aborting downgrades in all modes when `ALLOWDOWNGRADES == "false"` (`:341-359`), with defense-in-depth `$INSTDIR` verification in `NSIS_HOOK_PREINSTALL` (`rust/src-tauri/windows/installer-hooks.nsh:372-380`).

### Round 4 Build & Verification Status

- `cargo build --release --offline`: **clean** (`rust/src-tauri/target/release/KGate.exe`).
- `cargo clippy --all-targets --offline -- -D warnings`: **clean (0 warnings)**.
- `cargo test --offline`: **26 passed, 0 failed, 2 ignored** (1 unit test in `kgate_lib`: `uygulama::tests::guncelleme_denetle_test_suruyorken_kilitlenmez`; 25 integration tests in `tests/cekirdek_test.rs`, including updated `t27` and new `t29_tur4_gecis_geri_yukle_ve_reparse_reddi`).
- `cargo test --offline -- --ignored` (live network): **2 passed, 0 failed** (`t22_gercek_ag_tls_pozitif`, `t22_gercek_ag_tls_negatif`).
- `cargo audit --file rust/src-tauri/Cargo.lock`: **0 vulnerabilities, 0 yanked** across 479 dependencies (1641 advisories loaded; same 1 unreachable optional-dep warning `RUSTSEC-2026-0543` `chrono`).
- `npx.cmd @tauri-apps/cli@2 build --bundles nsis`: produced unsigned NSIS installer `rust/src-tauri/target/release/bundle/nsis/KGate_1.2.3_x64-setup.exe` (2.80 MiB); verified generated `target/release/nsis/x64/installer.nsi` contains `!define ALLOWDOWNGRADES "false"`, no `MUI_PAGE_DIRECTORY`, forced `$PROGRAMFILES64\${PRODUCTNAME}`, and zero `$PLUGINSDIR` / `schtasks /Create` / `CopyFiles` hooks. (Updater `.sig` signing skipped without `TAURI_SIGNING_PRIVATE_KEY`, as expected with placeholder pubkey.)

