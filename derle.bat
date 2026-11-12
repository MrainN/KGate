@echo off
rem Derleme: dist\<AD>.exe, dist\<AD>-<SURUM>.zip (yayin paketi), Masaustu\<AD>\ (yalniz exe + "Oku beni.txt") ve Masaustu\<AD>.zip
rem AD ve SURUM, cekirdek.py icindeki uygulama kimligi ve surum.
rem Exe icine derleyen bilgisayarin yolu/kullanici adi girmesin diye notr ASCII klasorde derlenir.
setlocal
set "PROJE=%~dp0"
set "B=C:\gdpi-build"

if not exist "%B%\venv\Scripts\python.exe" (
  python -m venv "%B%\venv" || exit /b 1
)
"%B%\venv\Scripts\python" -c "import webview, pystray, PIL, PyInstaller" 2>nul || (
  "%B%\venv\Scripts\python" -m pip install -q pywebview pystray pillow pyinstaller || exit /b 1
)
if exist "%B%\src" rmdir /s /q "%B%\src"
mkdir "%B%\src"
copy /y "%PROJE%arayuz.py" "%B%\src\" >nul
copy /y "%PROJE%cekirdek.py" "%B%\src\" >nul
copy /y "%PROJE%katalog.json" "%B%\src\" >nul
xcopy /e /i /q /y "%PROJE%motor" "%B%\src\motor" >nul || exit /b 1
xcopy /e /i /q /y "%PROJE%ui" "%B%\src\ui" >nul || exit /b 1

pushd "%B%\src"
for /f %%a in ('%B%\venv\Scripts\python -c "import cekirdek; print(cekirdek.AD)"') do set "AD=%%a"
if "%AD%"=="" exit /b 1
for /f %%a in ('%B%\venv\Scripts\python -c "import cekirdek; print(cekirdek.SURUM)"') do set "SURUM=%%a"
if "%SURUM%"=="" exit /b 1
rem Exe surum bilgisi (Ozellikler > Ayrintilar). Sirket ve telif alani bilerek bos: kisisel ad girmez.
"%B%\venv\Scripts\python" -c "import cekirdek as c; v=tuple(int(x) for x in c.SURUM.split('.'))+(0,); a,s=c.AD,c.SURUM; t=lambda k,d: 'StringStruct(%%r, %%r)' %% (k,d); alan=[t('CompanyName',''),t('FileDescription',a),t('FileVersion',s),t('InternalName',a),t('LegalCopyright',''),t('OriginalFilename',a+'.exe'),t('ProductName',a),t('ProductVersion',s)]; open('surum.txt','w',encoding='utf-8').write('VSVersionInfo(ffi=FixedFileInfo(filevers=%%r, prodvers=%%r), kids=[StringFileInfo([StringTable(%%r, [%%s])]), VarFileInfo([VarStruct(%%r, [1033, 1200])])])' %% (v, v, '040904B0', ', '.join(alan), 'Translation'))" || exit /b 1
"%B%\venv\Scripts\python" -c "import arayuz as a; a.simge_resmi(256, True).save('simge.ico', sizes=[(16,16),(32,32),(48,48),(256,256)])" || exit /b 1
"%B%\venv\Scripts\python" -m PyInstaller --noconfirm --clean --onefile --windowed --uac-admin --name %AD% ^
  --icon "%B%\src\simge.ico" --version-file "%B%\src\surum.txt" --add-data "%B%\src\katalog.json;." --add-data "%B%\src\motor;motor" --add-data "%B%\src\ui;ui" ^
  --exclude-module tkinter --exclude-module customtkinter ^
  --workpath "%B%\work" --distpath "%B%\dist" --specpath "%B%" arayuz.py || exit /b 1
popd

if not exist "%PROJE%dist" mkdir "%PROJE%dist"
copy /y "%B%\dist\%AD%.exe" "%PROJE%dist\" >nul

rem Yayin paketi: dist\<AD>-<SURUM>.zip, icinde <AD>\<AD>.exe + <AD>\Oku beni.txt (Masaustu kopyasiyla ayni icerik).
rem Masaustu adimindan once: oradaki exe calisirken kilitliyse yayin paketi yine de cikar.
powershell -NoProfile -Command "$ErrorActionPreference='Stop'; $k = Join-Path $env:B 'paket'; if (Test-Path $k) { Remove-Item $k -Recurse -Force }; $p = Join-Path $k $env:AD; New-Item -ItemType Directory $p | Out-Null; Copy-Item (Join-Path $env:B ('dist\' + $env:AD + '.exe')) $p; Copy-Item (Join-Path $env:PROJE 'Oku beni.txt') $p; Compress-Archive -Path $p -DestinationPath (Join-Path $env:PROJE ('dist\' + $env:AD + '-' + $env:SURUM + '.zip')) -Force" || exit /b 1

rem Paylasim: Masaustu\<AD>\ yalniz exe + "Oku beni.txt"; yanina zip. Masaustundeki baska hicbir seye dokunulmaz.
rem Masaustu yolu Turkce harf icerebilir; cmd kod sayfasina takilmasin diye bu adim tamamen PowerShell'de.
powershell -NoProfile -Command "$ErrorActionPreference='Stop'; $p = Join-Path ([Environment]::GetFolderPath('Desktop')) $env:AD; if (Test-Path $p) { Remove-Item $p -Recurse -Force }; New-Item -ItemType Directory $p | Out-Null; Copy-Item (Join-Path $env:B ('dist\' + $env:AD + '.exe')) $p; Copy-Item (Join-Path $env:PROJE 'Oku beni.txt') $p; Compress-Archive -Path $p -DestinationPath ($p + '.zip') -Force" || exit /b 1
echo Tamam: dist\%AD%.exe, dist\%AD%-%SURUM%.zip, Masaustu\%AD%\ ve Masaustu\%AD%.zip
