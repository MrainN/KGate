# Imzali NSIS kurulumu derler. Sifre ekrana yazilmaz, diske kaydedilmez; is bitince ortamdan silinir.
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$sifre = Read-Host 'KGate anahtar sifresi' -AsSecureString
$bstr = [Runtime.InteropServices.Marshal]::SecureStringToBSTR($sifre)
try {
    $env:TAURI_SIGNING_PRIVATE_KEY = Join-Path $env:USERPROFILE '.tauri\kgate.key'
    $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = [Runtime.InteropServices.Marshal]::PtrToStringBSTR($bstr)
    npx --yes @tauri-apps/cli build --bundles nsis
    if ($LASTEXITCODE -ne 0) { throw "Derleme basarisiz: $LASTEXITCODE" }
    Get-ChildItem 'src-tauri\target\release\bundle\nsis' | Format-Table Name, Length
} finally {
    [Runtime.InteropServices.Marshal]::ZeroFreeBSTR($bstr)
    Remove-Item Env:TAURI_SIGNING_PRIVATE_KEY, Env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD -ErrorAction SilentlyContinue
}
