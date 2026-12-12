; KGate NSIS kurulum kancaları (Tauri 2 bundler).
; Güvenlik ilkeleri:
; - Yükseltilmiş kurulum asla kullanıcıya yazılabilir bir konumdan ($PLUGINSDIR / %TEMP%)
;   ayar veya görev XML dosyası okumaz, kopyalamaz ya da çalıştırmaz.
; - Kurulum öncesi:
;   1) $INSTDIR yolunun $PROGRAMFILES64\KGate olduğunu doğrular.
;   2) Çalışan KGate.exe ve goodbyedpi.exe süreçlerini durdurur.
;   3) Eski 1.2.x Inno Setup kurulumu varsa (HKLM Uninstall anahtarı):
;      a) $WINDIR\KGate-Gecis klasörünü korumalı, yalnızca yöneticilere açık DACL
;         (O:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)) ile atomik oluşturur; önceden
;         reparse point veya beklenmeyen öğe varsa kapalı iptal eder.
;      b) C:\ProgramData\KGate ve ayarlar.json reparse point / hardlink değilse
;         içeriğini güvenli tutamaçla $WINDIR\KGate-Gecis\ayarlar.json içine taşır.
;      c) Mevcut "KGate" zamanlanmış görevi varsa yalnızca varlık bayrağını
;         ($WINDIR\KGate-Gecis\gorev.var) yazar (diske asla XML yazmaz, schtasks /Create
;         çalıştırmaz).
;      d) Inno Setup kaldırıcısını sessizce çalıştırır; HKLM Uninstall anahtarı silinip
;         hiç unins*.exe / _iu*.tmp süreci kalmayana kadar bekler (zaman aşımında
;         Türkçe hata mesajıyla kurulumu iptal eder).
; - Kurulum sonrası:
;   `KGate.exe --gorev-tasi` çalıştırır; korumalı kökü kurar, $WINDIR\KGate-Gecis\ayarlar.json
;   varsa ayar_dogrula üzerinden içeri aktarır, gorev.var varsa COM API ile zamanlanmış
;   görevi yeniden kurar, geçiş dosyalarını tutamaçla siler ve 1.0.0 görevini taşır.
; - Kaldırma öncesi (güncelleme değilse): çalışan süreçleri, KGate zamanlanmış görevini ve
;   `KGate.exe --veri-sil` ile C:\ProgramData\KGate'i temizler.

!define _KGATE_GECIS_DIR "$WINDIR\KGate-Gecis"
!define _KGATE_GECIS_SDDL "O:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)"

!macro _KGATE_HATA_VE_IPTAL MESAJ
  ${If} ${Silent}
    !insertmacro WriteErrorToConsole "${MESAJ}"
  ${Else}
    MessageBox MB_ICONSTOP "${MESAJ}"
  ${EndIf}
  Abort
!macroend

!macro _KGATE_INNO_BUL
  ; $0: bulunan UninstallString (boşsa yok)
  Push $1
  Push $2
  Push $3
  Push $4
  StrCpy $0 ""
  SetRegView 64

  ; 1) Bilinen KGate Inno Setup AppId anahtarı ({D2AD980B-EAA1-48C3-B0AA-A2675E4208DA}_is1)
  ReadRegStr $0 HKLM "SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\{D2AD980B-EAA1-48C3-B0AA-A2675E4208DA}_is1" "UninstallString"
  ${If} $0 == ""
    SetRegView 32
    ReadRegStr $0 HKLM "SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\{D2AD980B-EAA1-48C3-B0AA-A2675E4208DA}_is1" "UninstallString"
    SetRegView 64
  ${EndIf}

  ; 2) Yedek: HKLM Uninstall altında DisplayName == "KGate" ve Inno Setup anahtarı olan kayıt
  ${If} $0 == ""
    StrCpy $1 0
    ${Do}
      EnumRegKey $2 HKLM "SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall" $1
      ${If} $2 == ""
        ${ExitDo}
      ${EndIf}
      ReadRegStr $3 HKLM "SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\$2" "DisplayName"
      ${If} $3 == "KGate"
        ReadRegStr $4 HKLM "SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\$2" "Inno Setup: App Path"
        ${If} $4 != ""
          ReadRegStr $0 HKLM "SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\$2" "UninstallString"
          ${ExitDo}
        ${EndIf}
      ${EndIf}
      IntOp $1 $1 + 1
    ${Loop}
  ${EndIf}

  Pop $4
  Pop $3
  Pop $2
  Pop $1
!macroend

!macro _KGATE_INNO_SUREC_VAR
  ; $0: 1 = unins*.exe veya _iu*.tmp süreci çalışıyor (veya anlık görüntü alınamadı), 0 = yok
  Push $1
  Push $2
  Push $3
  Push $4
  Push $5
  Push $6
  Push $7

  StrCpy $0 0
  ; TH32CS_SNAPPROCESS = 2
  System::Call 'kernel32::CreateToolhelp32Snapshot(i 2, i 0) p .r1'
  ${If} $1 == 0
  ${OrIf} $1 == -1
    StrCpy $0 1
  ${Else}
    ; PROCESSENTRY32W (x86-unicode): 9 * 4 + 260 * 2 = 556 bayt
    System::Call '*(i 556, i 0, i 0, p 0, i 0, i 0, i 0, i 0, i 0, &w260 "") p .r2'
    ${If} $2 == 0
      StrCpy $0 1
    ${Else}
      System::Call 'kernel32::Process32FirstW(p r1, p r2) i .r3'
      ${DoWhile} $3 != 0
        System::Call '*$2(i, i, i, p, i, i, i, i, i, &w260 .r4)'
        ${StrCase} $4 "$4" "L"
        StrLen $5 $4

        ${If} $5 >= 9
          StrCpy $6 $4 5
          StrCpy $7 $4 4 -4
          ${If} $6 == "unins"
          ${AndIf} $7 == ".exe"
            StrCpy $0 1
            ${ExitDo}
          ${EndIf}
        ${EndIf}

        ${If} $5 >= 7
          StrCpy $6 $4 3
          StrCpy $7 $4 4 -4
          ${If} $6 == "_iu"
          ${AndIf} $7 == ".tmp"
            StrCpy $0 1
            ${ExitDo}
          ${EndIf}
        ${EndIf}

        System::Call 'kernel32::Process32NextW(p r1, p r2) i .r3'
      ${Loop}
      System::Free $2
    ${EndIf}
    System::Call 'kernel32::CloseHandle(p r1)'
  ${EndIf}

  Pop $7
  Pop $6
  Pop $5
  Pop $4
  Pop $3
  Pop $2
  Pop $1
!macroend

!macro _KGATE_GECIS_DOSYA_SIL_GUVENLI DOSYA_YOL
  Push $1
  Push $2
  System::Call 'kernel32::GetFileAttributesW(w "${DOSYA_YOL}") i .r1'
  ${If} $1 != -1
    IntOp $2 $1 & 0x410 ; FILE_ATTRIBUTE_REPARSE_POINT (0x400) | FILE_ATTRIBUTE_DIRECTORY (0x10)
    ${If} $2 != 0
      Pop $2
      Pop $1
      !insertmacro _KGATE_HATA_VE_IPTAL "Güvenlik: geçiş klasöründe geçersiz öğe veya bağlantı tespit edildi. Kurulum iptal edildi."
    ${EndIf}
    System::Call 'kernel32::DeleteFileW(w "${DOSYA_YOL}") i .r2'
    ${If} $2 == 0
      Pop $2
      Pop $1
      !insertmacro _KGATE_HATA_VE_IPTAL "Güvenlik: eski geçiş dosyası temizlenemedi. Kurulum iptal edildi."
    ${EndIf}
  ${EndIf}
  Pop $2
  Pop $1
!macroend

!macro _KGATE_GECIS_KLASORU_HAZIRLA
  Push $1
  Push $2
  Push $3
  Push $4

  ; Önceden varsa reparse point ya da dosya olmamasını doğrula; yalnız boş/artık geçiş klasörünü silip yeniden kur.
  System::Call 'kernel32::GetFileAttributesW(w "${_KGATE_GECIS_DIR}") i .r1'
  ${If} $1 != -1
    IntOp $2 $1 & 0x400 ; FILE_ATTRIBUTE_REPARSE_POINT
    IntOp $3 $1 & 0x10  ; FILE_ATTRIBUTE_DIRECTORY
    ${If} $2 != 0
    ${OrIf} $3 == 0
      Pop $4
      Pop $3
      Pop $2
      Pop $1
      !insertmacro _KGATE_HATA_VE_IPTAL "Güvenlik: geçiş klasörü bir bağlantı (reparse point) veya geçersiz. Kurulum iptal edildi."
    ${EndIf}

    !insertmacro _KGATE_GECIS_DOSYA_SIL_GUVENLI "${_KGATE_GECIS_DIR}\ayarlar.json"
    !insertmacro _KGATE_GECIS_DOSYA_SIL_GUVENLI "${_KGATE_GECIS_DIR}\gorev.var"

    System::Call 'kernel32::RemoveDirectoryW(w "${_KGATE_GECIS_DIR}") i .r2'
    ${If} $2 == 0
      Pop $4
      Pop $3
      Pop $2
      Pop $1
      !insertmacro _KGATE_HATA_VE_IPTAL "Güvenlik: mevcut geçiş klasörü temizlenemedi. Kurulum iptal edildi."
    ${EndIf}
  ${EndIf}

  ; Korumalı, yalnızca SYSTEM + Administrators tam erişimli SD ile tek CreateDirectoryW çağrısında oluştur.
  System::Call 'advapi32::ConvertStringSecurityDescriptorToSecurityDescriptorW(w "${_KGATE_GECIS_SDDL}", i 1, *p .r2, p 0) i .r1'
  ${If} $1 == 0
  ${OrIf} $2 == 0
    Pop $4
    Pop $3
    Pop $2
    Pop $1
    !insertmacro _KGATE_HATA_VE_IPTAL "Güvenlik: geçiş klasörü güvenlik tanımlayıcısı oluşturulamadı. Kurulum iptal edildi."
  ${EndIf}

  ; SECURITY_ATTRIBUTES (x86-unicode): nLength=12, lpSecurityDescriptor=$2, bInheritHandle=0
  System::Call '*(i 12, p r2, i 0) p .r3'
  ${If} $3 == 0
    System::Call 'kernel32::LocalFree(p r2)'
    Pop $4
    Pop $3
    Pop $2
    Pop $1
    !insertmacro _KGATE_HATA_VE_IPTAL "Güvenlik: geçiş klasörü için bellek ayrılamadı. Kurulum iptal edildi."
  ${EndIf}

  System::Call 'kernel32::CreateDirectoryW(w "${_KGATE_GECIS_DIR}", p r3) i .r4'
  System::Free $3
  System::Call 'kernel32::LocalFree(p r2)'

  ${If} $4 == 0
    Pop $4
    Pop $3
    Pop $2
    Pop $1
    !insertmacro _KGATE_HATA_VE_IPTAL "Güvenlik: yalnızca yöneticilere açık geçiş klasörü oluşturulamadı. Kurulum iptal edildi."
  ${EndIf}

  ; Oluşturulan klasörün reparse point olmadığını son kez doğrula.
  System::Call 'kernel32::GetFileAttributesW(w "${_KGATE_GECIS_DIR}") i .r1'
  IntOp $2 $1 & 0x400
  IntOp $3 $1 & 0x10
  ${If} $1 == -1
  ${OrIf} $2 != 0
  ${OrIf} $3 == 0
    Pop $4
    Pop $3
    Pop $2
    Pop $1
    !insertmacro _KGATE_HATA_VE_IPTAL "Güvenlik: geçiş klasörü doğrulanamadı. Kurulum iptal edildi."
  ${EndIf}

  Pop $4
  Pop $3
  Pop $2
  Pop $1
!macroend

!macro _KGATE_AYAR_TASI
  ; C:\ProgramData\KGate ve ayarlar.json reparse point / hardlink değilse ayarlar.json içeriğini
  ; yeni bir dosya olarak yalnız yöneticilere açık ${_KGATE_GECIS_DIR}\ayarlar.json içine taşır
  ; (aynı ciltte MoveFileExW kaynak DACL'ini koruyacağından taze dosya oluşturulup kaynak tutamaçla silinir).
  Push $1
  Push $2
  Push $3
  Push $4
  Push $5
  Push $6
  Push $7
  Push $8
  Push $9
  Push $R0
  Push $R1
  Push $R2

  ; $APPDATA yalnız "all" bağlamında C:\ProgramData olur (CSIDL_COMMON_APPDATA; ortam değişkeni okunmaz).
  ; NSIS'te $COMMONAPPDATA sabiti yoktur: düz metin kalır ve ayarlar.json hiç taşınmaz.
  SetShellVarContext all

  ; 1) Kök klasörü FILE_SHARE_WRITE ve FILE_SHARE_DELETE olmadan, FILE_FLAG_OPEN_REPARSE_POINT ile sabitle.
  ;    FILE_READ_ATTRIBUTES (0x80), FILE_SHARE_READ (1), OPEN_EXISTING (3),
  ;    FILE_FLAG_BACKUP_SEMANTICS|FILE_FLAG_OPEN_REPARSE_POINT (0x02200000)
  System::Call 'kernel32::CreateFileW(w "$APPDATA\KGate", i 0x80, i 1, p 0, i 3, i 0x02200000, p 0) p .r1'
  ${If} $1 != -1
  ${AndIf} $1 != 0
    System::Alloc 52
    Pop $R0
    ${If} $R0 != 0
      System::Call 'kernel32::GetFileInformationByHandle(p r1, p R0) i .r2'
      ${If} $2 != 0
        System::Call '*$R0(i .r3)'
        IntOp $4 $3 & 0x400 ; FILE_ATTRIBUTE_REPARSE_POINT
        IntOp $5 $3 & 0x10  ; FILE_ATTRIBUTE_DIRECTORY
        ${If} $4 == 0
        ${AndIf} $5 != 0
          ; 2) ayarlar.json'ı bağlantıyı izlemeden aç (önce GENERIC_READ|DELETE, olmazsa GENERIC_READ).
          StrCpy $R2 1
          System::Call 'kernel32::CreateFileW(w "$APPDATA\KGate\ayarlar.json", i 0x80010000, i 1, p 0, i 3, i 0x00200000, p 0) p .r2'
          ${If} $2 == -1
          ${OrIf} $2 == 0
            StrCpy $R2 0
            System::Call 'kernel32::CreateFileW(w "$APPDATA\KGate\ayarlar.json", i 0x80000000, i 1, p 0, i 3, i 0x00200000, p 0) p .r2'
          ${EndIf}

          ${If} $2 != -1
          ${AndIf} $2 != 0
            System::Call 'kernel32::GetFileInformationByHandle(p r2, p R0) i .r8'
            ${If} $8 != 0
              ; BY_HANDLE_FILE_INFORMATION: dwFileAttributes, ftC(2), ftA(2), ftW(2), vol, sizeHi, sizeLo, nLinks
              System::Call '*$R0(i .r3, i, i, i, i, i, i, i, i .r4, i .r5, i .r6)'
              IntOp $7 $3 & 0x410 ; FILE_ATTRIBUTE_REPARSE_POINT | FILE_ATTRIBUTE_DIRECTORY
              ${If} $7 == 0
              ${AndIf} $6 <= 1
              ${AndIf} $4 == 0
              ${AndIf} $5 > 0
              ${AndIf} $5 <= 1048576
                System::Alloc $5
                Pop $R1
                ${If} $R1 != 0
                  System::Call 'kernel32::ReadFile(p r2, p R1, i r5, *i .r7, p 0) i .r8'
                  ${If} $8 != 0
                  ${AndIf} $7 == $5
                    ; GENERIC_WRITE (0x40000000), share=0, CREATE_NEW (1),
                    ; FILE_ATTRIBUTE_NORMAL|FILE_FLAG_OPEN_REPARSE_POINT (0x00200080)
                    System::Call 'kernel32::CreateFileW(w "${_KGATE_GECIS_DIR}\ayarlar.json", i 0x40000000, i 0, p 0, i 1, i 0x00200080, p 0) p .r9'
                    ${If} $9 != -1
                    ${AndIf} $9 != 0
                      System::Call 'kernel32::WriteFile(p r9, p R1, i r7, *i .r6, p 0) i .r8'
                      System::Call 'kernel32::CloseHandle(p r9)'
                      ${If} $8 != 0
                      ${AndIf} $6 == $7
                        ; Kopyalama başarılı: kaynak ayarlar.json'ı açık tutamaç üzerinden sil (FileDispositionInfo = 4).
                        ${If} $R2 == 1
                          System::Call '*(i 1) p .r8'
                          ${If} $8 != 0
                            System::Call 'kernel32::SetFileInformationByHandle(p r2, i 4, p r8, i 1)'
                            System::Free $8
                          ${EndIf}
                        ${EndIf}
                      ${Else}
                        System::Call 'kernel32::DeleteFileW(w "${_KGATE_GECIS_DIR}\ayarlar.json")'
                      ${EndIf}
                    ${EndIf}
                  ${EndIf}
                  System::Free $R1
                ${EndIf}
              ${EndIf}
            ${EndIf}
            System::Call 'kernel32::CloseHandle(p r2)'
          ${EndIf}
        ${EndIf}
      ${EndIf}
      System::Free $R0
    ${EndIf}
    System::Call 'kernel32::CloseHandle(p r1)'
  ${EndIf}

  Pop $R2
  Pop $R1
  Pop $R0
  Pop $9
  Pop $8
  Pop $7
  Pop $6
  Pop $5
  Pop $4
  Pop $3
  Pop $2
  Pop $1
!macroend

!macro NSIS_HOOK_PREINSTALL
  Push $0
  Push $1
  Push $2
  Push $3
  Push $4
  Push $5

  ; 0) Savunma derinliği: kurulum klasörü yalnız $PROGRAMFILES64\KGate olabilir.
  ${If} $INSTDIR != "$PROGRAMFILES64\${PRODUCTNAME}"
    Pop $5
    Pop $4
    Pop $3
    Pop $2
    Pop $1
    Pop $0
    !insertmacro _KGATE_HATA_VE_IPTAL "KGate yalnızca $PROGRAMFILES64\${PRODUCTNAME} klasörüne kurulabilir."
  ${EndIf}

  ; 1) Çalışan KGate ve goodbyedpi süreçlerini durdur (dosya kilitleri kalksın).
  nsExec::ExecToStack '"$SYSDIR\taskkill.exe" /IM KGate.exe /F'
  Pop $1
  Pop $2
  nsExec::ExecToStack '"$SYSDIR\taskkill.exe" /IM goodbyedpi.exe /F'
  Pop $1
  Pop $2
  Sleep 1000

  ; 2) Eski 1.2.x Inno Setup kurulumunu denetle.
  !insertmacro _KGATE_INNO_BUL
  ${If} $0 != ""
    SetShellVarContext all
    StrCpy $3 $0 ; Inno UninstallString'i sakla

    ; 2a) Yalnız yöneticilerin yazabildiği geçiş klasörünü ($WINDIR\KGate-Gecis) korumalı DACL ile kur.
    !insertmacro _KGATE_GECIS_KLASORU_HAZIRLA

    ; 2b) C:\ProgramData\KGate ve ayarlar.json reparse point değilse ayarlar.json'ı geçiş klasörüne taşı.
    !insertmacro _KGATE_AYAR_TASI

    ; 2c) Mevcut "KGate" zamanlanmış görevi varsa yalnızca bayrak dosyası yaz (XML yok, schtasks /Create yok).
    nsExec::ExecToStack '"$SYSDIR\schtasks.exe" /Query /TN KGate'
    Pop $1
    Pop $2
    ${If} $1 == 0
      System::Call 'kernel32::CreateFileW(w "${_KGATE_GECIS_DIR}\gorev.var", i 0x40000000, i 0, p 0, i 1, i 0x00200080, p 0) p .r4'
      ${If} $4 != -1
      ${AndIf} $4 != 0
        System::Call 'kernel32::CloseHandle(p r4)'
      ${EndIf}
    ${EndIf}

    ; 2d) Inno Setup kaldırıcısını sessizce başlat ve gerçek kaldırmanın bitmesini bekle.
    ExecWait '$3 /VERYSILENT /SUPPRESSMSGBOXES /NORESTART' $5

    ; Inno unins000.exe kendini _iu*.tmp olarak kopyalayıp hemen çıktığından,
    ; HKLM Uninstall anahtarı silinip hiç unins*.exe / _iu*.tmp süreci kalmayana kadar bekle.
    StrCpy $4 0 ; 1 = tamamlandı
    StrCpy $5 0 ; sayaç (maks 120 * 500ms = 60 sn)
    ${Do}
      !insertmacro _KGATE_INNO_BUL
      ${If} $0 == ""
        !insertmacro _KGATE_INNO_SUREC_VAR
        ${If} $0 == 0
          StrCpy $4 1
          ${ExitDo}
        ${EndIf}
      ${EndIf}
      IntOp $5 $5 + 1
      ${If} $5 >= 120
        ${ExitDo}
      ${EndIf}
      Sleep 500
    ${Loop}

    ${If} $4 == 0
      Pop $5
      Pop $4
      Pop $3
      Pop $2
      Pop $1
      Pop $0
      !insertmacro _KGATE_HATA_VE_IPTAL "Eski KGate kurulumunun kaldırılması zaman aşımına uğradı. Bilgisayarı yeniden başlatıp kurulumu tekrar deneyin."
    ${EndIf}
  ${EndIf}

  Pop $5
  Pop $4
  Pop $3
  Pop $2
  Pop $1
  Pop $0
!macroend

!macro NSIS_HOOK_POSTINSTALL
  Push $0

  ; Korumalı veri klasörünü hazırla, varsa $WINDIR\KGate-Gecis içindeki ayarlar.json'ı
  ; ayar_dogrula ile aktar, gorev.var bayrağı varsa COM API ile zamanlanmış görevi yeniden kur,
  ; geçiş kopyalarını tutamaçla sil ve varsa 1.0.0 görevini taşı.
  ExecWait '"$INSTDIR\KGate.exe" --gorev-tasi' $0

  Pop $0
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  Push $0
  Push $1

  nsExec::ExecToStack '"$SYSDIR\taskkill.exe" /IM KGate.exe /F'
  Pop $0
  Pop $1
  nsExec::ExecToStack '"$SYSDIR\taskkill.exe" /IM goodbyedpi.exe /F'
  Pop $0
  Pop $1
  Sleep 1000

  ; Gerçek kaldırmada (güncelleme değilken) yükseltilmiş zamanlanmış görevi temizle.
  ${If} $UpdateMode <> 1
    nsExec::ExecToStack '"$SYSDIR\schtasks.exe" /Delete /TN KGate /F'
    Pop $0
    Pop $1
    ; C:\ProgramData\KGate'i uygulamanın tutamaç tabanlı silmesiyle kaldır (junction izlemez).
    ExecWait '"$INSTDIR\KGate.exe" --veri-sil' $0
  ${EndIf}

  Pop $1
  Pop $0
!macroend
