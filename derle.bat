@echo off
rem Derleme: dist\GoodbyeDPI-Arayuz.exe ve dagitim\GoodbyeDPI-Arayuz.zip
rem Exe icine derleyen bilgisayarin yolu/kullanici adi girmesin diye notr ASCII klasorde derlenir.
rem Kullanim: derle.bat [GoodbyeDPI klasoru]  (varsayilan: Masaustundeki goodbyedpi-0.2.3rc3-turkey)
setlocal
set "PROJE=%~dp0"
set "B=C:\gdpi-build"
set "GDPI=%~1"
if "%GDPI%"=="" set "GDPI=%USERPROFILE%\Desktop\goodbyedpi-0.2.3rc3-turkey"

if not exist "%B%\venv\Scripts\python.exe" (
  python -m venv "%B%\venv" || exit /b 1
  "%B%\venv\Scripts\python" -m pip install -q customtkinter pystray pillow pyinstaller || exit /b 1
)
if exist "%B%\src" rmdir /s /q "%B%\src"
mkdir "%B%\src"
copy /y "%PROJE%arayuz.py" "%B%\src\" >nul
copy /y "%PROJE%cekirdek.py" "%B%\src\" >nul
copy /y "%PROJE%katalog.json" "%B%\src\" >nul

pushd "%B%\src"
"%B%\venv\Scripts\python" -c "import arayuz as a; a.guc_resmi(256, 'white', a.R['vurgu']).save('simge.ico', sizes=[(16,16),(32,32),(48,48),(256,256)])" || exit /b 1
"%B%\venv\Scripts\python" -m PyInstaller --noconfirm --clean --onefile --windowed --uac-admin --name GoodbyeDPI-Arayuz ^
  --icon "%B%\src\simge.ico" --add-data "%B%\src\katalog.json;." --collect-all customtkinter ^
  --workpath "%B%\work" --distpath "%B%\dist" --specpath "%B%" arayuz.py || exit /b 1
popd

if not exist "%PROJE%dist" mkdir "%PROJE%dist"
copy /y "%B%\dist\GoodbyeDPI-Arayuz.exe" "%PROJE%dist\" >nul

rem Paylasim paketi: exe + GoodbyeDPI kopyasi (yalniz x86_64, x86, licenses; .cmd yok) + OKU.txt
set "P=%B%\paket\GoodbyeDPI-Arayuz"
if exist "%B%\paket" rmdir /s /q "%B%\paket"
mkdir "%P%"
copy /y "%B%\dist\GoodbyeDPI-Arayuz.exe" "%P%\" >nul
copy /y "%PROJE%OKU.txt" "%P%\" >nul
for %%k in (x86_64 x86 licenses) do xcopy /e /i /q /y "%GDPI%\%%k" "%P%\goodbyedpi-0.2.3rc3\%%k" >nul || exit /b 1
if not exist "%PROJE%dagitim" mkdir "%PROJE%dagitim"
powershell -NoProfile -Command "Compress-Archive -Path '%P%' -DestinationPath '%PROJE%dagitim\GoodbyeDPI-Arayuz.zip' -Force" || exit /b 1
echo Tamam: dist\GoodbyeDPI-Arayuz.exe ve dagitim\GoodbyeDPI-Arayuz.zip
