@echo off
rem Derleme: dist\<AD>.exe ve dagitim\<AD>.zip (AD, cekirdek.py icindeki uygulama kimligi)
rem Exe icine derleyen bilgisayarin yolu/kullanici adi girmesin diye notr ASCII klasorde derlenir.
setlocal
set "PROJE=%~dp0"
set "B=C:\gdpi-build"

if not exist "%B%\venv\Scripts\python.exe" (
  python -m venv "%B%\venv" || exit /b 1
  "%B%\venv\Scripts\python" -m pip install -q customtkinter pystray pillow pyinstaller || exit /b 1
)
if exist "%B%\src" rmdir /s /q "%B%\src"
mkdir "%B%\src"
copy /y "%PROJE%arayuz.py" "%B%\src\" >nul
copy /y "%PROJE%cekirdek.py" "%B%\src\" >nul
copy /y "%PROJE%katalog.json" "%B%\src\" >nul
xcopy /e /i /q /y "%PROJE%motor" "%B%\src\motor" >nul || exit /b 1

pushd "%B%\src"
for /f %%a in ('%B%\venv\Scripts\python -c "import cekirdek; print(cekirdek.AD)"') do set "AD=%%a"
if "%AD%"=="" exit /b 1
"%B%\venv\Scripts\python" -c "import arayuz as a; a.simge_resmi(256, True).save('simge.ico', sizes=[(16,16),(32,32),(48,48),(256,256)])" || exit /b 1
"%B%\venv\Scripts\python" -m PyInstaller --noconfirm --clean --onefile --windowed --uac-admin --name %AD% ^
  --icon "%B%\src\simge.ico" --add-data "%B%\src\katalog.json;." --add-data "%B%\src\motor;motor" --collect-all customtkinter ^
  --workpath "%B%\work" --distpath "%B%\dist" --specpath "%B%" arayuz.py || exit /b 1
popd

if not exist "%PROJE%dist" mkdir "%PROJE%dist"
copy /y "%B%\dist\%AD%.exe" "%PROJE%dist\" >nul

rem Paylasim paketi: tek exe (motor icinde) + OKU.txt
set "P=%B%\paket\%AD%"
if exist "%B%\paket" rmdir /s /q "%B%\paket"
mkdir "%P%"
copy /y "%B%\dist\%AD%.exe" "%P%\" >nul
copy /y "%PROJE%OKU.txt" "%P%\" >nul
if not exist "%PROJE%dagitim" mkdir "%PROJE%dagitim"
powershell -NoProfile -Command "Compress-Archive -Path '%P%' -DestinationPath '%PROJE%dagitim\%AD%.zip' -Force" || exit /b 1
echo Tamam: dist\%AD%.exe ve dagitim\%AD%.zip
