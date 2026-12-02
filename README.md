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

## İndir

Kurulum dosyasını bu deponun **Releases** bölümünden indir: `KGate-Kurulum-<sürüm>.exe`.

## Kullanım

1. KGate açıksa tepsiden Çıkış de. `KGate-Kurulum-<sürüm>.exe`'ye çift tıkla, Windows izin isterse **Evet**'e bas ve kur (`C:\Program Files\KGate`).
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

**Nasıl kaldırırım?** Windows Ayarlar > Uygulamalar > Yüklü uygulamalar > KGate > Kaldır. Kaldırıcı KGate'i ve motoru kapatır, "Windows açılınca başlat" görevini, `C:\Program Files\KGate` ve `C:\ProgramData\KGate` klasörlerini siler.

## Gizlilik

- KGate'te telemetri yok; hiçbir yere kullanım verisi göndermez, hiçbir şey toplamaz.
- **Bağlantı testi** ("En iyi ayarı bul" ve "Bağlantıyı sına") yalnız şu adreslere bağlanır: açık olan alan adlı uygulamaların (hazır listeler ve kendi eklediklerin) her birinin listedeki ilk adresi, en çok 3 adres; "Her yerde" ya da bir tarayıcı açıksa veya başka adres yoksa hazır listelerden birer adres (en çok 2). Her adrese sertifikası doğrulanan bir HTTPS bağlantısı üzerinden sıradan bir `GET /` isteği gider (genel bir tarayıcı kimliğiyle; KGate'e özgü bir bilgi yok). Sonuç (açıldı/açılmadı) yalnız bellekte tutulur, diske yazılmaz.
- Seçtiğin **DNS sağlayıcısı** (ör. Yandex) ziyaret ettiğin sitelerin adlarını görür. İstemiyorsan DNS kutusunda "Yönlendirme yok"u seç.

## Güvenlik

KGate yönetici izniyle çalıştığı için dokunduğu dosyaların başka bir program tarafından değiştirilememesi gerekir. Özet:

- Çalışma dosyaları (ayarlar, motor) `C:\ProgramData\KGate` içindedir. Klasörün izinleri her açılışta yeniden kurulur: Yöneticiler ve SYSTEM tam, Users yalnız okuma. Yönetici olmayan bir program motorun yanına dosya koyamaz.
- Klasör yolunda junction/symlink varsa uygulama açılmaz; klasörde beklenmeyen her şey silinir.
- Motor dosyaları başlatmadan hemen önce exe'ye gömülü olanlarla özet (SHA-256) karşılaştırmasından geçer.
- Motorun komut satırı yalnız sabit bir bayrak listesinden, doğrulanmış IP/port değerlerinden ve katı bir desenden geçen alan adlarından kurulur. Hiçbir komut kabuk (shell) üzerinden çalıştırılmaz; sistem araçları tam yollarıyla çağrılır.
- Pencere exe'nin içindeki sayfayı gösterir, ağdan bir şey yüklemez; geliştirici araçları ve indirme kapalı.
- "Windows açılınca başlat", kurulu exe'yi (`C:\Program Files\KGate`) doğrudan çalıştırır; exe korumalı bir klasörde değilse bu anahtar açılmaz.
- Bağlantı testinde sertifika doğrulaması hiçbir zaman kapatılmaz.

**Korunmayanlar (dürüst sınırlar):**
- Bilgisayarda zararlı bir program zaten yönetici haklarıyla çalışıyorsa hiçbir uygulama kendini ona karşı koruyamaz.
- `KGate.exe` ve `WinDivert.dll`, `goodbyedpi.exe` imzasızdır; `WinDivert64.sys` sürücüsü imzalıdır. İndirdiğin exe'nin bu depodan derlendiğini imzadan anlayamazsın; emin olmak istiyorsan kaynaktan derle.
- Seçilen DNS sağlayıcısı ziyaret edilen alan adlarını görür.
- Motor programa göre süzemez: tarayıcı ya da "Her yerde" açıkken bütün trafiğe uygulanır. Sesli sohbet ve oyun içi trafik (UDP) adres listesine girmez.
- Bağlantı testi Windows'un sertifika deposuna güvenir. Windows bazı kök sertifikaları ancak gerektiğinde indirir; nadiren, açılan bir site "açılmadı" görünebilir.

Ayrıntılı tasarım: [OKUBENI.md](OKUBENI.md) ("Güvenlik" bölümü).

## Kaynaktan derleme

Gerekenler: 64 bit Windows, Python 3.13 (3.13.16 ile denendi), PowerShell.

```bat
derle.bat
```

`derle.bat`, kişisel yolların exe'ye girmemesi için her şeyi `C:\gdpi-build` içinde derler (kendi sanal ortamını kurar; pywebview, pystray, Pillow, PyInstaller). Kurulum dosyası için [Inno Setup 6](https://jrsoftware.org/isinfo.php) gerekir (`winget install JRSoftware.InnoSetup`). Çıktı: `dist\KGate-Kurulum-<sürüm>.exe` (PyInstaller onedir + Inno Setup).

Testler (`derle.bat` bir kez çalıştıktan sonra): `C:\gdpi-build\venv\Scripts\python test_cekirdek.py` (yönetici izni gerekmez; bir test internet varsa gerçek bir HTTPS bağlantısı dener, yoksa atlar). Geliştirme kipi: `C:\gdpi-build\venv\Scripts\python arayuz.py --yonetici-yok` (yönetici izni istemez, ayrı veri klasörü kullanır; motor bu kipte başlayamaz).

Sürüm tek yerde: `cekirdek.py` içindeki `SURUM`. Değişiklikler: [CHANGELOG.md](CHANGELOG.md).

## Emeği geçenler ve lisanslar

- KGate kaynak kodu: MIT ([LICENSE](LICENSE)).
- DPI atlatma motoru KGate'in eseri değildir; değiştirilmeden gömülüdür: **GoodbyeDPI** v0.2.3rc3 (ValdikSS, Apache-2.0) ve **WinDivert** 2.2 (basil00, LGPLv3).
- Arayüz kütüphaneleri: pywebview, pystray, Pillow, Python.NET, clr-loader, Bottle, proxy_tools, typing_extensions ve diğerleri; Microsoft Edge WebView2.
- Hazır parametre profilleri topluluk tarafından paylaşılan açık kaynak GoodbyeDPI yapılandırmalarından uyarlanmıştır.

Tam liste, kaynak adresleri ve LGPL bileşenlerinin kaynak kodunun nereden alınacağı: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md). Lisans metinleri `motor\licenses\` içinde ve uygulamada: Ayarlar > Teknik ayrıntılar > Hakkında ve lisanslar.

## Yasal uyarı

KGate olduğu gibi, hiçbir garanti olmadan sunulur. Yazılımı kullanma kararı ve bulunduğun yerde yürürlükteki yasalara uyma sorumluluğu tamamen kullanıcıya aittir.

---

## English

KGate is a small Windows front end for [GoodbyeDPI](https://github.com/ValdikSS/GoodbyeDPI), a tool designed to circumvent Deep Packet Inspection (DPI) systems used by some internet service providers. It is not a VPN: it does not tunnel your traffic through a remote server (if DNS redirection is selected, domain name lookups go to the chosen DNS provider). It bundles the open-source [GoodbyeDPI](https://github.com/ValdikSS/GoodbyeDPI) engine unmodified and starts/stops it with the right flags from a single window and a tray icon. Installed with a regular setup program. The interface is in Turkish.

**Download:** get `KGate-Kurulum-<version>.exe` from this repository's **Releases** page, run it (it installs to `C:\Program Files\KGate`), open KGate from the Start menu, answer **Yes** to the administrator prompt and press the big button. Uninstall from Windows Settings > Apps.

**Features:** app list ("Her yerde" = everywhere, browsers, or only the domains of selected apps), DNS provider choice, four engine presets (Ayar 1–4), **"En iyi ayarı bul"** (tries the presets one by one and keeps the first that works) and **"Bağlantıyı sına"** (checks whether sites open with the current settings).

**FAQ:** Antivirus/SmartScreen may warn because the exe is unsigned and the engine uses a network driver (WinDivert). Administrator rights are required to load that driver. Reopen your browser after changing settings. 64-bit Windows 10/11 only; needs Microsoft Edge WebView2 (normally preinstalled).

**Privacy:** no telemetry. The connection test contacts only the hosts it tests (the first domain of each enabled domain-list app, at most 3; otherwise one domain from each built-in list, 2 in total), sending a plain `GET /` with a generic User-Agent over a certificate-verified HTTPS connection; results are kept in memory only. The DNS provider you choose sees the domain names you visit.

**Security:** working files live in `C:\ProgramData\KGate`, re-locked on every start (Administrators/SYSTEM full, Users read-only); junctions/symlinks are refused; engine files are hash-checked before each start; the engine command line is built only from a fixed flag list and validated values; no shell is used. Not protected against malware that already has administrator rights. The exe, `goodbyedpi.exe` and `WinDivert.dll` are unsigned (the WinDivert driver is signed). Details: [OKUBENI.md](OKUBENI.md) (Turkish).

**Build from source:** Python 3.13 on 64-bit Windows, plus Inno Setup 6, run `derle.bat`; it builds in `C:\gdpi-build` so no personal paths end up in the exe. Tests (after one `derle.bat` run): `C:\gdpi-build\venv\Scripts\python test_cekirdek.py`.

**Licences:** KGate source code is MIT ([LICENSE](LICENSE)). GoodbyeDPI (Apache-2.0) and WinDivert (LGPLv3) are third-party and bundled unmodified; see [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

**Legal notice:** provided as-is, without warranty. The decision to use it and the responsibility for complying with the laws that apply to you lie entirely with the user.
