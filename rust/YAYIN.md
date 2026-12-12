# KGate yayınlama

**2026-12-13'ten beri yayın GitHub Actions ile (`.github/workflows/release.yml`).** Sürümü `Cargo.toml` + `tauri.conf.json` + `CHANGELOG.md` (`## <sürüm>` başlığı) + `Oku beni.txt` içinde artır, commit + push, sonra `git tag v<sürüm>` ve `git push origin v<sürüm>`. Actions test eder, imzalı derler, `latest.json` yazar, release çıkarır. Anahtar ve şifresi depo gizli değerlerinde (`TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`). Aşağıdaki elle yol yedek olarak duruyor (`derle-imzali.ps1`).

# KGate 2.0.0 Yayınlama Adımları

Bu belge, KGate Rust (Tauri 2) sürümünün imzalı NSIS kurulum dosyası ve uygulama içi güncelleyici (`latest.json`) ile GitHub Releases üzerinde nasıl yayınlanacağını özetler.

## 1. Tek seferlik anahtar üretimi (yalnız proje sahibi yapar)

Güvenlik gereği gizli anahtar hiçbir zaman depoya konmaz. Kendi bilgisayarında parola korumalı minisign anahtar çifti üret:

```powershell
npx @tauri-apps/cli signer generate -w "$env:USERPROFILE\.tauri\kgate.key"
```

- Gizli anahtar (`kgate.key`) ve parolası yalnız sende kalır.
- Çıktıdaki açık anahtarı (`kgate.key.pub` içeriği) `rust/src-tauri/tauri.conf.json` içindeki `plugins.updater.pubkey` alanına (`KGATE_UPDATER_PUBKEY_PLACEHOLDER` yerine) yapıştır.

## 2. Sürüm numarasını güncelle

Yayın öncesinde sürüm numarasını tüm yerlerde eşitle (ör. `2.0.0`):

- `rust/src-tauri/Cargo.toml` (`version`)
- `rust/src-tauri/tauri.conf.json` (`version`)
- `rust/src-tauri/src/cekirdek/mod.rs` (`SURUM`)
- `Oku beni.txt` ve `CHANGELOG.md`

## 3. İmzalı NSIS kurulumunu derle

Visual Studio x64 geliştirici ortamında (veya `vcvars64.bat` çağrılmış kabukta) ortam değişkenlerini tanımlayıp Tauri derlemesini çalıştır:

```powershell
$env:TAURI_SIGNING_PRIVATE_KEY_PATH = "$env:USERPROFILE\.tauri\kgate.key"
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = "<anahtar-parolan>"

cd rust
npx @tauri-apps/cli build --bundles nsis
```

Üretilen çıktılar `rust/src-tauri/target/release/bundle/nsis/` altındadır:
- `KGate_<SURUM>_x64-setup.exe`
- `KGate_<SURUM>_x64-setup.exe.sig`

## 4. `latest.json` dosyasını hazırla ve GitHub Release'e yükle

`.sig` dosyasının içeriğini tek satır olarak `signature` alanına koyup `latest.json` oluştur:

```json
{
  "version": "2.0.0",
  "notes": "KGate 2.0.0 (Rust / Tauri 2)",
  "pub_date": "2026-12-12T12:00:00Z",
  "platforms": {
    "windows-x86_64": {
      "signature": "<KGate_2.0.0_x64-setup.exe.sig dosyasinin icerigi>",
      "url": "https://github.com/MrainN/KGate/releases/download/v2.0.0/KGate_2.0.0_x64-setup.exe"
    }
  }
}
```

GitHub'da `MrainN/KGate` altında yeni Release (etiket `v2.0.0`) açıp şu üç dosyayı yükle:
1. `KGate_2.0.0_x64-setup.exe`
2. `KGate_2.0.0_x64-setup.exe.sig`
3. `latest.json`

Uygulama içi güncelleyici `https://github.com/MrainN/KGate/releases/latest/download/latest.json` adresini okur, minisign imzasını doğrulamadan hiçbir kurulumu çalıştırmaz.
