@echo off
rem Derleme: once PyInstaller onedir (C:\gdpi-build\dist\<AD>\: <AD>.exe + _internal\), sonra Inno Setup ile
rem dist\<AD>-Kurulum-<SURUM>.exe (teslim edilen tek dosya). AD ve SURUM, cekirdek.py icindeki kimlik ve surum.
rem Exe icine derleyen bilgisayarin yolu/kullanici adi girmesin diye notr ASCII klasorde derlenir.
rem Onedir: program acilista %TEMP% icine acilmaz; UPX kapali (--noupx), paketleyici/gizleme yok.
setlocal
set "PROJE=%~dp0"
set "B=C:\gdpi-build"

rem Inno Setup 6 (ISCC.exe): kullanici kurulumu (winget varsayilani) ya da Program Files.
set "ISCC="
for %%p in ("%LOCALAPPDATA%\Programs\Inno Setup 6\ISCC.exe" "%ProgramFiles(x86)%\Inno Setup 6\ISCC.exe" "%ProgramFiles%\Inno Setup 6\ISCC.exe") do (
  if not defined ISCC if exist "%%~p" set "ISCC=%%~p"
)
if not defined ISCC (
  echo Inno Setup 6 bulunamadi. Kur: winget install JRSoftware.InnoSetup
  exit /b 1
)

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
copy /y "%PROJE%kurulum.iss" "%B%\src\" >nul || exit /b 1
copy /y "%PROJE%Oku beni.txt" "%B%\src\" >nul || exit /b 1
copy /y "%PROJE%LICENSE" "%B%\src\" >nul || exit /b 1
copy /y "%PROJE%THIRD-PARTY-NOTICES.md" "%B%\src\" >nul || exit /b 1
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
"%B%\venv\Scripts\python" -m PyInstaller --noconfirm --clean --onedir --noupx --windowed --uac-admin --name %AD% ^
  --icon "%B%\src\simge.ico" --version-file "%B%\src\surum.txt" --add-data "%B%\src\katalog.json;." --add-data "%B%\src\motor;motor" --add-data "%B%\src\ui;ui" ^
  --exclude-module tkinter --exclude-module customtkinter ^
  --workpath "%B%\work" --distpath "%B%\dist" --specpath "%B%" arayuz.py || exit /b 1
popd

rem Eski (1.0.0, onefile) ciktilari derleme klasorunde kalip karismasin.
if exist "%B%\dist\%AD%.exe" del /q "%B%\dist\%AD%.exe"
if exist "%B%\paket" rmdir /s /q "%B%\paket"

"%ISCC%" /Q /DAD=%AD% /DSURUM=%SURUM% "/DKAYNAK=%B%\dist\%AD%" "/DBELGE=%B%\src" "/O%B%\dist" "%B%\src\kurulum.iss" || exit /b 1

if not exist "%PROJE%dist" mkdir "%PROJE%dist"
copy /y "%B%\dist\%AD%-Kurulum-%SURUM%.exe" "%PROJE%dist\" >nul || exit /b 1
echo Tamam: dist\%AD%-Kurulum-%SURUM%.exe (onedir: %B%\dist\%AD%\)
