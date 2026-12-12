# KGate

Açık kaynak [GoodbyeDPI](https://github.com/ValdikSS/GoodbyeDPI) için tek pencerelik bir Windows arayüzü. GoodbyeDPI, bazı internet servis sağlayıcılarının kullandığı Derin Paket İnceleme (DPI) sistemlerini atlatmak için tasarlanmış bir araçtır. KGate, motoru komut satırıyla uğraşmadan doğru ayarlarla açıp kapatmayı sağlar. KGate bir VPN değildir; veri trafiğini uzak bir sunucu üzerinden tünellemez (DNS yönlendirmesi seçiliyse yalnız alan adı sorguları seçilen DNS sağlayıcısına gider). Sıradan bir program gibi kurulum dosyasıyla kurulur.

*English summary below.*

![KGate ana ekran (koyu tema)](docs/ana-koyu.png)

| Uygulamalar | DNS |
|---|---|
| ![Uygulamalar kutusu](docs/uygulamalar.png) | ![DNS kutusu](docs/dns.png) |

| Ayarlar | Açık tema |
|---|---|
| ![Ayarlar ve "En iyi ayarı bul"](docs/ayarlar.png) | ![Ana ekran (açık tema)](docs/ana-acik.png) |

## Ne yapar

- Büyük yuvarlak düğmeyle DPI atlatmayı (GoodbyeDPI motorunu) açar ve kapatır. Pencereyi kapatınca saatin yanındaki simgede çalışmaya devam eder.
- **Uygulamalar:** "Her yerde" ya da bir tarayıcı açıksa bütün sitelere uygulanır. Seçili alan adı listesi etkinse işlem yalnız tanımlanan alan adlarına uygulanır. Kendi uygulamanı ya da siteni ekleyebilirsin.
- **DNS:** Site adreslerini kimin bulacağını seçersin (önerilen: Yandex). Windows'un ağ ayarlarına dokunulmaz.
- **En iyi ayarı bul:** Dört hazır motor ayarını (Ayar 1–4) sırayla dener, işe yarayanı seçip açık bırakır. Seçili DNS hiçbir ayarla çalışmazsa Yandex, Quad9 ve Cloudflare'i de dener. İsteğe bağlı "Hızı da ölç" ile daha hızlı DNS'i de seçebilir.
- **Bağlantıyı sına:** Motor açıkken sitelerin gerçekten açılıp açılmadığına bakar.
- **Güncelleme:** Yeni sürüm çıkınca sorar; yalnız "Güncelle" dersen ve dosyanın imzası doğrulanırsa kurar. Ayarlar'dan kapatılabilir.

## İndir

Kurulum dosyasını bu deponun **Releases** bölümünden indir: `KGate_<sürüm>_x64-setup.exe`. Yanındaki `.sig` ve `latest.json` uygulama içi güncelleyici içindir, indirmen gerekmez.

## Kullanım

1. KGate açıksa tepsiden Çıkış de. `KGate_<sürüm>_x64-setup.exe`'ye çift tıkla, Windows izin isterse **Evet**'e bas ve kur (`C:\Program Files\KGate`). 1.2.x kuruluysa üstüne kur; ayarların ve "Windows açılınca başlat" korunur.
2. Başlat menüsünden **KGate**'i aç. Windows izin isterse **Evet**'e bas.
3. Soldaki büyük düğmeye bas. Turuncu olup "Açık — motor çalışıyor" yazınca çalışıyor demektir.
4. Açık olan tarayıcıyı ve uygulamaları kapatıp yeniden aç.

- **Her yerde** (Uygulamalar kutusunda) açıksa her siteye uygulanır; kapatıp yalnız bir uygulamayı açarsan yalnız onun adreslerine uygulanır.
- **DNS** kutusundan sağlayıcı seçebilirsin. Bir şey bozulursa Yandex'e dön.
- Siteler açılmıyorsa **Ayarlar > Motor ayarı > En iyi ayarı bul**'a bas. Bulamazsa DNS kutusundan başka bir sağlayıcı seçip yeniden dene. Ayar 1–4'ü elle de seçebilirsin; "Çalışan ayara dön" varsayılana döndürür.
- Her ayar değişikliğinden sonra açık tarayıcıyı kapatıp yeniden aç.

## Sık sorulanlar

**Antivirüs ya da SmartScreen uyarı veriyor.** Exe dijital olarak imzalı değil ve içindeki motor, internet trafiğine müdahale etmek için bir ağ sürücüsü (WinDivert) kullanıyor. GoodbyeDPI böyle çalışır; bu iki şey birlikte antivirüslerin ve SmartScreen'in dikkatini çeker. SmartScreen'de "Ek bilgi" > "Yine de çalıştır" ile açılır. Dosyayı yalnız güvendiğin bir kaynaktan (bu deponun Releases bölümü) indir; istersen kaynaktan kendin derle. WinDivert de açık kaynaklıdır ve incelenebilir: [github.com/basil00/WinDivert](https://github.com/basil00/WinDivert). Dosyaların açıklamasında görebileceğin Bitcoin adresi, WinDivert'in geliştiricisinin bağış adresidir.

**Neden yönetici izni istiyor?** Motorun ağ sürücüsünü yükleyebilmesi için yönetici izni şart. KGate ayrıca çalışma dosyalarını yalnız yöneticinin yazabildiği korumalı bir klasörde tutar (aşağıda Güvenlik).

**Ayarı değiştirdim, bir şey olmadı.** Açık tarayıcıyı ve uygulamaları tamamen kapatıp yeniden aç. Eski bağlantılar ancak öyle yenilenir.

**Hangi Windows?** Yalnız 64 bit Windows 10 ve Windows 11.

**"WebView2 bulunamadı" diyor.** Pencere, Windows'un kendi Microsoft Edge WebView2 bileşeniyle çizilir; Windows 10/11'de genelde hazır gelir. Yoksa Microsoft'un sitesinden "WebView2 Runtime" kurup KGate'i yeniden aç.

**Nasıl kaldırırım?** Windows Ayarlar > Uygulamalar > Yüklü uygulamalar > KGate > Kaldır. Kaldırıcı KGate'i ve motoru kapatır, "Windows açılınca başlat" görevini, `C:\Program Files\KGate` ve `C:\ProgramData\KGate` (ayarlar, motor) klasörlerini siler. Uygulama içi güncellemede ayarlar korunur. Pencere verisi `%LOCALAPPDATA%\KGate` kullanıcı klasöründe kalır; hiç iz kalmasın istiyorsan onu elle sil.

## Gizlilik

- KGate'te telemetri yok; hiçbir yere kullanım verisi göndermez, hiçbir şey toplamaz.
- **Bağlantı testi** ("En iyi ayarı bul" ve "Bağlantıyı sına") yalnız şu adreslere bağlanır: açık olan alan adlı uygulamaların (hazır listeler ve kendi eklediklerin) her birinin listedeki ilk adresi, en çok 3 adres; "Her yerde" ya da bir tarayıcı açıksa veya başka adres yoksa hazır listelerden birer adres (en çok 2). Her adrese sertifikası doğrulanan bir HTTPS bağlantısı üzerinden sıradan bir `GET /` isteği gider (genel bir tarayıcı kimliğiyle; KGate'e özgü bir bilgi yok). Sonuç (açıldı/açılmadı) yalnız bellekte tutulur, diske yazılmaz.
- Seçtiğin **DNS sağlayıcısı** (ör. Yandex) ziyaret ettiğin sitelerin adlarını görür. İstemiyorsan DNS kutusunda "Yönlendirme yok"u seç.
- **Güncelleme denetimi:** açılışta en çok bir kez GitHub'dan `latest.json` dosyasını ister (GitHub istek adresini görür). Ayarlar'dan kapatılabilir.

## Güvenlik

KGate yönetici izniyle çalıştığı için dokunduğu dosyaların başka bir program tarafından değiştirilememesi gerekir. Özet:

- Çalışma dosyaları (ayarlar, motor) `C:\ProgramData\KGate` içindedir. Klasörün izinleri her açılışta yeniden kurulur: Yöneticiler ve SYSTEM tam, Users yalnız okuma. Yönetici olmayan bir program motorun yanına dosya koyamaz.
- Klasör yolunda junction/symlink varsa uygulama açılmaz; klasörde beklenmeyen her şey silinir.
- Motor dosyaları başlatmadan hemen önce exe'ye gömülü olanlarla özet (SHA-256) karşılaştırmasından geçer.
- Motorun komut satırı yalnız sabit bir bayrak listesinden, doğrulanmış IP/port değerlerinden ve katı bir desenden geçen alan adlarından kurulur. Hiçbir komut kabuk (shell) üzerinden çalıştırılmaz; sistem araçları tam yollarıyla çağrılır.
- Pencere exe'nin içindeki sayfayı gösterir, ağdan bir şey yüklemez; geliştirici araçları ve indirme kapalı.
- "Windows açılınca başlat", kurulu exe'yi (`C:\Program Files\KGate`) doğrudan çalıştırır; exe korumalı bir klasörde değilse bu anahtar açılmaz.
- Bağlantı testinde sertifika doğrulaması hiçbir zaman kapatılmaz.
- Güncellemeler imzalıdır: uygulama, exe'ye gömülü açık anahtarla doğrulanmayan hiçbir kurulumu çalıştırmaz.

**Korunmayanlar (dürüst sınırlar):**
- Bilgisayarda zararlı bir program zaten yönetici haklarıyla çalışıyorsa hiçbir uygulama kendini ona karşı koruyamaz.
- Pencerenin tarayıcı bileşeni (WebView2) yönetici izni olmadan çalışır ve verisini kullanıcı klasöründe (`%LOCALAPPDATA%\KGate\webview`) tutar; aynı kullanıcı hesabındaki bir program bu veriyi değiştirebilir.
- `KGate.exe` ve `WinDivert.dll`, `goodbyedpi.exe` imzasızdır; `WinDivert64.sys` sürücüsü imzalıdır. İndirdiğin exe'nin bu depodan derlendiğini imzadan anlayamazsın; emin olmak istiyorsan kaynaktan derle.
- Seçilen DNS sağlayıcısı ziyaret edilen alan adlarını görür.
- Motor programa göre süzemez: tarayıcı ya da "Her yerde" açıkken bütün trafiğe uygulanır. Sesli sohbet ve oyun içi trafik (UDP) adres listesine girmez.
- Bağlantı testi Windows'un sertifika deposuna güvenir. Windows bazı kök sertifikaları ancak gerektiğinde indirir; nadiren, açılan bir site "açılmadı" görünebilir.

Ayrıntılı tasarım ve kalan riskler: [rust/GUVENLIK.md](rust/GUVENLIK.md) (2.0.0), [OKUBENI.md](OKUBENI.md) (1.2.x).

## Kaynaktan derleme

2.0.0'dan beri KGate Rust ve [Tauri 2](https://tauri.app) ile yazılıyor; kaynak `rust/` klasöründe. Kökteki Python dosyaları (`cekirdek.py`, `arayuz.py`, `derle.bat`) 1.2.x sürümüne aittir ve artık derlenmez.

Gerekenler: 64 bit Windows, Rust (stable, MSVC araç zinciri ve Visual Studio C++ derleme araçları), Node.js (`npx` için).

```bat
cd rust
npx @tauri-apps/cli build --bundles nsis --config "{\"bundle\":{\"createUpdaterArtifacts\":false}}"
```

Çıktı: `rust\src-tauri\target\release\bundle\nsis\KGate_<sürüm>_x64-setup.exe`. `createUpdaterArtifacts` kapatılmazsa derleme güncelleme imzası için gizli anahtar ister (yalnız yayın için; `rust/YAYIN.md`).

Testler: `cd rust\src-tauri` ve `cargo test` (yönetici izni gerekmez). Sürüm üç yerde: `rust/src-tauri/Cargo.toml`, `rust/src-tauri/tauri.conf.json`, `rust/src-tauri/src/cekirdek/mod.rs` (`SURUM`). Değişiklikler: [CHANGELOG.md](CHANGELOG.md).

## Emeği geçenler ve lisanslar

- KGate kaynak kodu: MIT ([LICENSE](LICENSE)).
- DPI atlatma motoru KGate'in eseri değildir; değiştirilmeden gömülüdür: **GoodbyeDPI** v0.2.3rc3 (ValdikSS, Apache-2.0) ve **WinDivert** 2.2 (basil00, LGPLv3).
- Arayüz (2.0.0): Tauri 2 ve Rust kütüphaneleri (`rust/src-tauri/Cargo.lock`); Microsoft Edge WebView2. 1.2.x: pywebview, pystray, Pillow, Python.NET ve diğerleri.
- Hazır parametre profilleri topluluk tarafından paylaşılan açık kaynak GoodbyeDPI yapılandırmalarından uyarlanmıştır.

Tam liste, kaynak adresleri ve LGPL bileşenlerinin kaynak kodunun nereden alınacağı: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md). Lisans metinleri `motor\licenses\` içinde ve uygulamada: Ayarlar > Teknik ayrıntılar > Hakkında ve lisanslar.

## Yasal uyarı

KGate olduğu gibi, hiçbir garanti olmadan sunulur. Yazılımı kullanma kararı ve bulunduğun yerde yürürlükteki yasalara uyma sorumluluğu tamamen kullanıcıya aittir.

---

## English

KGate is a small Windows front end for [GoodbyeDPI](https://github.com/ValdikSS/GoodbyeDPI), a tool designed to circumvent Deep Packet Inspection (DPI) systems used by some internet service providers. It is not a VPN: it does not tunnel your traffic through a remote server (if DNS redirection is selected, domain name lookups go to the chosen DNS provider). It bundles the open-source [GoodbyeDPI](https://github.com/ValdikSS/GoodbyeDPI) engine unmodified and starts/stops it with the right flags from a single window and a tray icon. Installed with a regular setup program. The interface is in Turkish.

**Download:** get `KGate_<version>_x64-setup.exe` from this repository's **Releases** page, run it (it installs to `C:\Program Files\KGate`; installing over 1.2.x keeps your settings), open KGate from the Start menu, answer **Yes** to the administrator prompt and press the big button. Uninstall from Windows Settings > Apps (removes `C:\Program Files\KGate` and `C:\ProgramData\KGate`; in-app updates keep your settings; delete `%LOCALAPPDATA%\KGate` by hand for a fully clean removal). KGate asks before installing a new version and only installs signed updates.

**Features:** app list ("Her yerde" = everywhere, browsers, or only the domains of selected apps), DNS provider choice, four engine presets (Ayar 1–4), **"En iyi ayarı bul"** (tries the presets one by one and keeps the first that works) and **"Bağlantıyı sına"** (checks whether sites open with the current settings).

**FAQ:** Antivirus/SmartScreen may warn because the exe is unsigned and the engine uses a network driver (WinDivert). Administrator rights are required to load that driver. Reopen your browser after changing settings. 64-bit Windows 10/11 only; needs Microsoft Edge WebView2 (normally preinstalled).

**Privacy:** no telemetry. The connection test contacts only the hosts it tests (the first domain of each enabled domain-list app, at most 3; otherwise one domain from each built-in list, 2 in total), sending a plain `GET /` with a generic User-Agent over a certificate-verified HTTPS connection; results are kept in memory only. At most once per start KGate fetches `latest.json` from GitHub to check for updates (can be turned off in Settings). The DNS provider you choose sees the domain names you visit.

**Security:** working files live in `C:\ProgramData\KGate`, re-locked on every start (Administrators/SYSTEM full, Users read-only); junctions/symlinks are refused; engine files are hash-checked before each start; the engine command line is built only from a fixed flag list and validated values; no shell is used. Not protected against malware that already has administrator rights. The exe, `goodbyedpi.exe` and `WinDivert.dll` are unsigned (the WinDivert driver is signed). Details: [rust/GUVENLIK.md](rust/GUVENLIK.md) (Turkish).

**Build from source:** since 2.0.0 KGate is Rust + Tauri 2 (`rust/`); the Python files in the root belong to 1.2.x. Needs Rust (stable, MSVC) and Node.js: `cd rust` then `npx @tauri-apps/cli build --bundles nsis` with `createUpdaterArtifacts` set to false (see above). Tests: `cargo test` in `rust/src-tauri`.

**Licences:** KGate source code is MIT ([LICENSE](LICENSE)). GoodbyeDPI (Apache-2.0) and WinDivert (LGPLv3) are third-party and bundled unmodified; see [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

**Legal notice:** provided as-is, without warranty. The decision to use it and the responsibility for complying with the laws that apply to you lie entirely with the user.
