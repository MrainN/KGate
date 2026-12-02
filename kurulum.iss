; KGate kurulum betiği (Inno Setup 6). derle.bat çağırır:
;   ISCC /DAD=KGate /DSURUM=<sürüm> /DKAYNAK=<onedir klasörü> /DBELGE=<belge ve simge klasörü> kurulum.iss
; Kurulum yalnız standart düzeni kurar: Program Files'a dosyalar, Başlat menüsü kısayolu, kaldırıcı.
; "Windows açılınca başlat" görevini kurulum kurmaz; uygulamadaki anahtar kurar (yalnız 1.0.0 görevi taşınır).

; 6.6.0: silme junction/symlink izlemez (reparse denetimi); 6.7.0: RedirectionGuard. Eski derleyiciyle derlenmez.
#if Ver < EncodeVer(6,7,0)
  #error Inno Setup 6.7.0 ya da yenisi gerekli
#endif
#ifndef AD
  #define AD "KGate"
#endif
#ifndef SURUM
  #error SURUM tanımlı değil (derle.bat /DSURUM=... verir)
#endif
#ifndef KAYNAK
  #error KAYNAK tanımlı değil (PyInstaller onedir çıktısı)
#endif
#ifndef BELGE
  #error BELGE tanımlı değil (Oku beni.txt, LICENSE, THIRD-PARTY-NOTICES.md, simge.ico)
#endif

[Setup]
AppId={{D2AD980B-EAA1-48C3-B0AA-A2675E4208DA}
AppName={#AD}
AppVersion={#SURUM}
AppVerName={#AD} {#SURUM}
DefaultDirName={autopf}\{#AD}
; Klasör seçilmez: görev yükseltilmiş çalıştığı için exe'nin yalnız yöneticilerin yazabildiği yerde olması gerekir.
DisableDirPage=yes
DisableProgramGroupPage=yes
PrivilegesRequired=admin
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
OutputBaseFilename={#AD}-Kurulum-{#SURUM}
SetupIconFile={#BELGE}\simge.ico
UninstallDisplayIcon={app}\{#AD}.exe
UninstallDisplayName={#AD}
VersionInfoVersion={#SURUM}
VersionInfoProductName={#AD}
VersionInfoProductVersion={#SURUM}
VersionInfoDescription={#AD} kurulumu
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
; Kurulum klasöründeki dosyaları kullanan süreçler Restart Manager ile kapatılır; KGate açıksa aşağıdaki
; PrepareToInstall kurulumu dosyalara dokunmadan önce durdurur (yarım değişmiş dosya kalmaz).
CloseApplications=yes
RestartApplications=no
SetupLogging=yes
; Yönetici olmayanın açtığı junction/symlink'ler kurulum ve kaldırıcı sürecinde izlenmez (varsayılan zaten yes;
; açıkça yazıldı). /NOREDIRECTIONGUARD ile kapatılabildiği için kaldırıcı ayrıca kök bağlantısına bakar.
RedirectionGuard=yes

[Languages]
Name: "tr"; MessagesFile: "compiler:Languages\Turkish.isl"

[Tasks]
Name: "masaustu"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[InstallDelete]
; Yükseltmede eski sürümün artık kullanılmayan kütüphaneleri kalmasın.
Type: filesandordirs; Name: "{app}\_internal"

[Files]
Source: "{#KAYNAK}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "{#BELGE}\Oku beni.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#BELGE}\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "{#BELGE}\THIRD-PARTY-NOTICES.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#AD}"; Filename: "{app}\{#AD}.exe"
Name: "{autodesktop}\{#AD}"; Filename: "{app}\{#AD}.exe"; Tasks: masaustu

[Run]
; Pencere açmadan veri klasörünü hazırlar; 1.0.0'ın ProgramData kopyasını gösteren görev varsa bu exe'ye taşır.
Filename: "{app}\{#AD}.exe"; Parameters: "--gorev-tasi"; StatusMsg: "Ayarlar hazırlanıyor..."
Filename: "{app}\{#AD}.exe"; Description: "{cm:LaunchProgram,{#AD}}"; Flags: postinstall nowait skipifsilent shellexec

[UninstallDelete]
; {commonappdata}\KGate burada değil: aşağıda VeriSil (kökü bağlantıysa içine girmez).
Type: filesandordirs; Name: "{app}"

[Code]
const
  SYNCHRONIZE = $00100000;
  ERROR_ACCESS_DENIED = 5;
  INVALID_FILE_ATTRIBUTES = $FFFFFFFF;

function OpenEvent(dwDesiredAccess: DWORD; bInheritHandle: BOOL; lpName: String): THandle;
  external 'OpenEventW@kernel32.dll stdcall';
function CloseHandle(hObject: THandle): BOOL;
  external 'CloseHandle@kernel32.dll stdcall';
function GetFileAttributes(lpFileName: String): DWORD;
  external 'GetFileAttributesW@kernel32.dll stdcall';

function Surecler(Sorgu: String): Variant;
var
  Konum, Wmi: Variant;
begin
  Konum := CreateOleObject('WbemScripting.SWbemLocator');
  Wmi := Konum.ConnectServer('.', 'root\CIMV2');
  Result := Wmi.ExecQuery(Sorgu);
end;

function KGateAcik: Boolean;
var
  Olay: THandle;
begin
  // Asıl denetim: 1.0.0 ve 1.1.0 aynı tek-kopya olayını tutar (arayuz.py OLAY_ADI); exe yolu ve adından bağımsız.
  Olay := OpenEvent(SYNCHRONIZE, False, 'Local\{#AD}-tek-kopya');
  if Olay <> 0 then
  begin
    CloseHandle(Olay);
    Result := True;
    Exit;
  end;
  if DLLGetLastError = ERROR_ACCESS_DENIED then
  begin
    Result := True;  // olay var ama açılamadı: yine de açık say
    Exit;
  end;
  // Yedek: ada göre (yanlışlıkla aynı adlı başka program varsa yalnız gereksiz bir uyarı çıkar).
  try
    Result := Surecler('SELECT ProcessId FROM Win32_Process WHERE Name = ''{#AD}.exe''').Count > 0;
  except
    Log('KGate sureci denetlenemedi: ' + GetExceptionMessage);
    Result := False;
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Hedef: String;
begin
  Result := '';
  // /DIR= komut satırı DisableDirPage'i aşar; görev yükseltilmiş çalıştığı için yalnız bu klasöre kurulur.
  Hedef := ExpandConstant('{autopf}\{#AD}');
  if CompareText(RemoveBackslashUnlessRoot(ExpandConstant('{app}')), Hedef) <> 0 then
  begin
    Result := '{#AD} yalnız ' + Hedef + ' klasörüne kurulabilir. Kurulumu /DIR= olmadan yeniden başlat.';
    Exit;
  end;
  // Hangi yoldan açılmış olursa olsun (eski tek dosya sürüm dahil): açıkken kurulursa eski kopya tek-kopya
  // olayını tutar, yeni sürüm açılmaz; motor dosyaları da kullanımda olur.
  if KGateAcik then
    Result := '{#AD} şu anda açık. Saatin yanındaki {#AD} simgesine sağ tıklayıp "Çıkış" de, ' +
              'sonra kurulumu yeniden başlat.';
end;

procedure KlasordekileriDurdur(Ad, Klasor: String);
var
  Liste, S: Variant;
  I: Integer;
  Yol: String;
begin
  // Yalnız exe yolu verilen klasörün altında olan süreçler; aynı adlı başka programlara dokunulmaz.
  Klasor := Lowercase(AddBackslash(Klasor));
  Liste := Surecler('SELECT * FROM Win32_Process WHERE Name = ''' + Ad + '''');
  for I := 0 to Liste.Count - 1 do
  begin
    S := Liste.ItemIndex(I);
    if not VarIsNull(S.ExecutablePath) then
    begin
      Yol := S.ExecutablePath;
      if Pos(Klasor, Lowercase(Yol)) = 1 then
        S.Terminate();
    end;
  end;
end;

procedure SurecleriDurdur;
begin
  try
    // Önce arayüz (motoru yeniden açmasın), sonra KGate'in motor klasöründen çalışan motor.
    KlasordekileriDurdur('{#AD}.exe', ExpandConstant('{app}'));
    KlasordekileriDurdur('goodbyedpi.exe', ExpandConstant('{commonappdata}\{#AD}\motor'));
    Sleep(1000);  // dosya kilitleri kalksın
  except
    Log('Surecler durdurulamadi: ' + GetExceptionMessage);
  end;
end;

procedure VeriSil;
var
  Yol: String;
  Nitelik: DWORD;
begin
  Yol := ExpandConstant('{commonappdata}\{#AD}');
  Nitelik := GetFileAttributes(Yol);
  if Nitelik = INVALID_FILE_ATTRIBUTES then
    Exit;
  if (Nitelik and FILE_ATTRIBUTE_REPARSE_POINT) <> 0 then
  begin
    // Kök bir bağlantı (junction/symlink): hedefine girilmez, yalnız bağlantının kendisi kaldırılır.
    if not RemoveDir(Yol) then
      DeleteFile(Yol);
    Log('Veri klasoru bir baglantiydi; yalniz baglanti kaldirildi: ' + Yol);
  end
  else if not DelTree(Yol, True, True, True) then
    Log('Veri klasoru tamamen silinemedi: ' + Yol);
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Kod: Integer;
begin
  if CurUninstallStep = usUninstall then
  begin
    SurecleriDurdur;
    // Görev yükseltilmiş çalışır; silinen bir exe'yi gösteren görev bırakılmaz.
    Exec(ExpandConstant('{sys}\schtasks.exe'), '/Delete /TN {#AD} /F', '', SW_HIDE, ewWaitUntilTerminated, Kod);
    if Exec(ExpandConstant('{sys}\schtasks.exe'), '/Query /TN {#AD}', '', SW_HIDE, ewWaitUntilTerminated, Kod) and (Kod = 0) then
      SuppressibleMsgBox('"{#AD}" adlı zamanlanmış görev silinemedi. Görev Zamanlayıcı''yı açıp "{#AD}" görevini elle sil.',
                         mbError, MB_OK, IDOK);
    VeriSil;
  end;
end;
