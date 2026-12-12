; KGate NSIS kurulum kancaları (Tauri 2 bundler).
; - Kurulum öncesi: çalışan KGate.exe ve goodbyedpi.exe süreçlerini durdurur;
;   1.2.x Inno Setup kurulumu varsa (HKLM Uninstall anahtarı "KGate") ayarlar.json'ı
;   ve varsa mevcut KGate zamanlanmış görevini yedekleyip Inno kaldırıcısını sessizce
;   (/VERYSILENT /SUPPRESSMSGBOXES /NORESTART) çalıştırır, ardından ayarlar.json'ı geri koyar.
; - Kurulum sonrası: yedeklenen görev varsa geri yükler ve korumalı veri klasörünü / eski
;   görev taşımasını hazırlamak için `KGate.exe --gorev-tasi` çalıştırır.
; - Kaldırma öncesi (güncelleme değilse): çalışan süreçleri ve KGate zamanlanmış görevini temizler.

!macro _KGATE_INNO_BUL
  ; $0: bulunan UninstallString (boşsa yok)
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
!macroend

!macro NSIS_HOOK_PREINSTALL
  Push $0
  Push $1
  Push $2
  Push $3
  Push $4
  Push $5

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

    ; 2a) C:\ProgramData\KGate ve ayarlar.json reparse point değilse yedekle
    ;     (Inno kaldırıcısı VeriSil ile C:\ProgramData\KGate klasörünü siler).
    System::Call 'kernel32::GetFileAttributesW(w "$COMMONAPPDATA\KGate") i .r1'
    ${If} $1 != -1
      IntOp $2 $1 & 0x400 ; FILE_ATTRIBUTE_REPARSE_POINT
      ${If} $2 == 0
        System::Call 'kernel32::GetFileAttributesW(w "$COMMONAPPDATA\KGate\ayarlar.json") i .r3'
        ${If} $3 != -1
          IntOp $4 $3 & 0x400
          ${If} $4 == 0
            CopyFiles /SILENT "$COMMONAPPDATA\KGate\ayarlar.json" "$PLUGINSDIR\kgate_ayarlar.json"
          ${EndIf}
        ${EndIf}
      ${EndIf}
    ${EndIf}

    ; 2b) Mevcut "KGate" zamanlanmış görevi varsa XML'ini yedekle (Inno kaldırıcısı görevi siler).
    nsExec::ExecToStack '"$SYSDIR\schtasks.exe" /Query /TN KGate /XML'
    Pop $1
    Pop $2
    ${If} $1 == 0
      FileOpen $3 "$PLUGINSDIR\kgate_gorev.xml" w
      ${If} $3 != ""
        FileWrite $3 $2
        FileClose $3
      ${EndIf}
    ${EndIf}

    ; 2c) Inno Setup kaldırıcısını sessizce çalıştır.
    ExecWait '$0 /VERYSILENT /SUPPRESSMSGBOXES /NORESTART' $5
    Sleep 1000

    ; 2d) Yedeklenen ayarlar.json'ı geri koy (KGate.exe --gorev-tasi korumalı kök + ayar_dogrula uygular).
    ${If} ${FileExists} "$PLUGINSDIR\kgate_ayarlar.json"
      CreateDirectory "$COMMONAPPDATA\KGate"
      CopyFiles /SILENT "$PLUGINSDIR\kgate_ayarlar.json" "$COMMONAPPDATA\KGate\ayarlar.json"
      Delete "$PLUGINSDIR\kgate_ayarlar.json"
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
  Push $1

  ; Eski Inno kurulumundan yedeklenen KGate görevi varsa geri yükle.
  ${If} ${FileExists} "$PLUGINSDIR\kgate_gorev.xml"
    nsExec::ExecToStack '"$SYSDIR\schtasks.exe" /Create /TN KGate /XML "$PLUGINSDIR\kgate_gorev.xml" /F'
    Pop $0
    Pop $1
    Delete "$PLUGINSDIR\kgate_gorev.xml"
  ${EndIf}

  ; Korumalı veri klasörünü hazırla, taşınan ayarlar.json'ı doğrula ve varsa 1.0.0 görevini taşı.
  ExecWait '"$INSTDIR\KGate.exe" --gorev-tasi' $0

  Pop $1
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
  ${EndIf}

  Pop $1
  Pop $0
!macroend
