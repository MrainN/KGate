# Imzali NSIS kurulumu derler. Sifre ekrana yazilmaz, diske kaydedilmez; is bitince ortamdan silinir.
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$sifre = Read-Host 'KGate anahtar sifresi' -AsSecureString
$bstr = [Runtime.InteropServices.Marshal]::SecureStringToBSTR($sifre)
try {
    $env:TAURI_SIGNING_PRIVATE_KEY = Join-Path $env:USERPROFILE '.tauri\kgate.key'
    $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = [Runtime.InteropServices.Marshal]::PtrToStringBSTR($bstr)
    # Kullanici adi exe'ye girmesin: derleme yollari (kaynak, ~/.cargo, ~/.rustup) panik/hata dizelerine yazilir.
    $env:RUSTFLAGS = "--remap-path-prefix=$env:USERPROFILE=C:\u --remap-path-prefix=$PSScriptRoot=C:\kgate"
    npx --yes @tauri-apps/cli build --bundles nsis
    if ($LASTEXITCODE -ne 0) { throw "Derleme basarisiz: $LASTEXITCODE" }
    $exe = Get-Item 'src-tauri\target\release\KGate.exe'
    $ad = Split-Path $env:USERPROFILE -Leaf
    $bayt = [IO.File]::ReadAllBytes($exe.FullName)
    $metin8 = [Text.Encoding]::UTF8.GetString($bayt); $metin16 = [Text.Encoding]::Unicode.GetString($bayt)
    if ($metin8.Contains($ad) -or $metin16.Contains($ad) -or $metin8.Contains($env:USERPROFILE)) { throw "KGate.exe kullanici adi iceriyor, yayinlama." }
    Get-ChildItem 'src-tauri\target\release\bundle\nsis' | Format-Table Name, Length
} finally {
    [Runtime.InteropServices.Marshal]::ZeroFreeBSTR($bstr)
    Remove-Item Env:TAURI_SIGNING_PRIVATE_KEY, Env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD, Env:RUSTFLAGS -ErrorAction SilentlyContinue
}
