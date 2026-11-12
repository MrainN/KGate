# KGate

GoodbyeDPI motorunu (v0.2.3rc3, ValdikSS) tek pencereden açıp kapatan, tepside duran Windows uygulaması. Motor exe'nin içine gömülüdür ve değiştirilmez; yalnız doğru bayraklarla çalıştırılır. Ad iki sabitten gelir: `cekirdek.py` içindeki `AD` (ASCII kimlik: exe, ProgramData klasörü, görev ve olay adı) ve `BASLIK` (ekranda görünen ad). Sürüm tek sabitte: `SURUM` (Hakkında, ayarlar alt bilgisi, exe sürüm bilgisi). `derle.bat` ad ve sürümü oradan okur.

Arayüz HTML/CSS/JS ile çizilir ve Windows'un kendi **Edge WebView2** bileşeninde, **pywebview** üzerinden açılır (Windows 10/11'de hazır gelir; yoksa uygulama Türkçe bir mesajla söyler). Ağ, CDN, npm, derleme adımı yok: üç dosya exe'ye gömülür, açılışta tek sayfaya birleştirilir. Tepsi simgesi **pystray**.

## Dosyalar
| Dosya | Ne yapar |
|---|---|
| `cekirdek.py` | Arayüzsüz mantık. `komut_uret()` komutu üreten tek fonksiyon; hem ekrandaki komut satırı hem çalıştırılan komut buradan çıkar. Ayarlar, uygulama bulma, alan adı listesi, motoru çıkarma (`motor_hazirla`), başlat/durdur, çalışan komutu Windows'tan okuma, "Windows açılınca başlat" görevi, uygulama simgeleri (`simge_exe`, `simge_cikar`, `simge_veri`), bağlantı testi (`baglanti_dene`, `test_hedefleri`, `sina`, `ayar_ara`). |
| `arayuz.py` | Python tarafı: yönetici izni, tek kopya, pencere (pywebview), tepsi (pystray), JS'in çağırdığı `Api` sınıfı, durum kilidi, bekçi (1 sn), JS'e durum gönderen itici iş parçacığı, başlık çubuğu rengi, bağlantı testi iş parçacığı (`test_basla`, `test_isci`, `test_uygula`). |
| `ui/index.html` | Ekranın iskeleti: üst şerit (tema ve ayarlar düğmesi), güç düğmesi, iki kutu, ayarlar ve hakkında görünümleri, "Uygulama ekle" penceresi. |
| `ui/stil.css` | Renkler (açık/koyu), yerleşim, güç düğmesi, anahtarlar. Animasyon kapalıysa ya da Windows'ta "animasyonları azalt" açıksa her şey anında değişir. |
| `ui/uygulama.js` | Durumu ekrana yazar, düğmeleri Python'a bağlar, kutu büyüme animasyonu, görünüm geçişleri, nabız. |
| `katalog.json` | Hazır uygulamalar (alan adları, `bul` = kurulu mu, `simge` = simgesi alınacak exe desenleri), DNS ön ayarları, 4 profil. Yüklenirken `katalog_dogrula` ile denetlenir (bayraklar listeden, IP'ler `ipaddress`, portlar 1-65535, alan adları desenle). Derlenmiş sürümde yalnız gömülü katalog okunur; exe'nin yanındaki dosya üretimde yok sayılır (geliştirmede hâlâ önce gelir). |
| `motor\` | `goodbyedpi.exe`, `WinDivert.dll`, `WinDivert64.sys` (değiştirilmeden) ve `licenses\` (motor + arayüz kütüphanelerinin lisans metinleri; uygulamada Hakkında ekranında gösterilir). |
| `test_cekirdek.py` | `.venv\Scripts\python test_cekirdek.py`. Varsayılan komut, liste kipi, reddetme, her profil × DNS, motor çıkarma, komut satırı karşılaştırma, simge yolu (geçici klasörde), simge çıkarma ve önbellek, test hedefleri, "En iyi ayarı bul" durum makinesi (sahte `dene` ve sahte motorla), bir gerçek HTTPS bağlantısı (çevrimdışıysa atlanır), sürümün `Oku beni.txt` ve `CHANGELOG.md` ile aynı olması. |
| `derle.bat` | `C:\gdpi-build` içinde derler (exe'ye kişisel yol girmesin diye). Exe'ye `SURUM`'dan Windows sürüm bilgisi yazar (FileVersion/ProductVersion; ürün ve açıklama "KGate"; şirket ve telif alanı boş). Yayın paketi `dist\KGate-<SURUM>.zip` Masaüstü adımından önce yazılır (Masaüstündeki exe çalışırken kilitliyse yalnız son adım hata verir). Çıktı: `dist\KGate.exe`, `dist\KGate-<SURUM>.zip`, Masaüstünde `KGate\` (yalnız `KGate.exe` + `Oku beni.txt`) ve `KGate.zip`. Git Bash'ten: `cd /c/ && cmd //c "C:\\Users\\<kısa ad>\\Documents\\GoodbyeDPI-Arayuz\\derle.bat"`. |
| `Oku beni.txt` | Paylaşım paketine giren, teknik olmayan kullanım notu (ilk satırda sürüm). |
| `README.md`, `LICENSE`, `THIRD-PARTY-NOTICES.md`, `CHANGELOG.md` | Depo sayfası (Türkçe + kısa İngilizce), KGate kaynak kodunun MIT lisansı, gömülü ve paketlenen bileşenler ve lisansları, sürüm notları. |
| `docs\` | README ekran görüntüleri (yalnız pencerenin iç alanı, kişisel bilgi yok). `ekran\` git dışında kalır. |

Çalışma verisi `C:\ProgramData\KGate\`: `ayarlar.json`, `blacklist.txt`, `motor\`, `calisan.txt` (motor çalışırken Windows'tan okunan gerçek komut), `simgeler\` (uygulama simgesi önbelleği, PNG), `webview\` (WebView2 verisi). Yol bilerek ASCII.

**Geliştirme:** `.venv\Scripts\python arayuz.py --yonetici-yok` yönetici izni istemez, ayrı tek-kopya olayı (`-dev`) ve ayrı veri klasörü `C:\ProgramData\KGate-dev\` kullanır; gerçek kurulumun ayarlarına ve çalışan motoruna dokunmaz.

## Ayar → komut
`goodbyedpi.exe <profil bayrakları> <DNS bayrakları> [--blacklist C:\ProgramData\KGate\blacklist.txt]`

- **Profil:** Ayar 1 `-5 --set-ttl 5` (çalışan), Ayar 2 `--set-ttl 3`, Ayar 3 `-5`, Ayar 4 `-9`. 2-4 alternatif betiklerden, denenmedi.
- **DNS:** `--dns-addr/--dns-port` (+ varsa `--dnsv6-addr/--dnsv6-port`). "Yönlendirme yok" hiç bayrak vermez. Windows ağ ayarına dokunulmaz; durdurunca `ipconfig /flushdns`.
- **Uygulamalar:** Açık olanlardan biri tarayıcıysa `--blacklist` yok = tüm sitelere uygulanır. Yalnız alan adlı uygulamalar açıksa alan adlarının birleşimi `blacklist.txt`'ye yazılır. Hiçbiri açık değilse başlatmaz.
- Varsayılan (Chrome açık, Ayar 1, Yandex) = `-5 --set-ttl 5 --dns-addr 77.88.8.8 --dns-port 1253 --dnsv6-addr 2a02:6b8::feed:0ff --dnsv6-port 1253`.

Çalışırken uygulama/DNS/profil değişirse motor durdurulup yeni komutla yeniden başlatılır ve "Değişiklik uygulandı. Açık tarayıcı ve uygulamaları kapatıp yeniden aç." notu çıkar.

## Bağlantı testi
İki yerden çalışır; ikisi de `test_basla()` ile ayrı bir iş parçacığında. Kilit yalnız kısa adımlarda tutulur, ilerleme `it()` ile sayfaya gider.

- **Hedefler (`test_hedefleri`):** açık her alan adlı uygulamanın listedeki ilk adresi (en çok 3). "Her yerde" ya da bir tarayıcı açıksa, ya da başka hedef yoksa `discord.com` ve `www.roblox.com`.
- **Deneme (`baglanti_dene`, 4 sn):** `host:443`'e TLS (sertifika doğrulaması açık, SNI = host) ve `GET /`; bir HTTP durum satırı gelirse (kod fark etmez) açılıyor sayılır. Sıfırlama, zaman aşımı, TLS/sertifika ya da DNS hatası = açılmıyor. Yalnız stdlib (`socket`, `ssl`).
- **Bağlantıyı sına (ana ekran, motor "Açık"ken):** mevcut ayarlarla yalnız hedefleri dener: "Siteler açılıyor ✓" ya da "Site açılmadı ✗ — Ayarlar'dan 'En iyi ayarı bul'u dene". Motor kapanınca sonuç silinir.
- **En iyi ayarı bul (`ayar_ara`, Ayarlar > Engel aşma ayarı):** önceki profil ve motorun açık/kapalı durumu hatırlanır. Önce motor kapalıyken bir kez denenir; her şey açılıyorsa "Bu internette siteler zaten açılıyor; ayar testi anlamlı değil." denir ve durum geri yüklenir. Sonra seçili profil, ardından kalanlar katalog sırasıyla: profil seçilip kaydedilir, motor mevcut başlatma yoluyla (`baslat`) açılır, ~2 sn beklenir, DNS önbelleği temizlenir, bütün hedefler denenir. Hepsi açılırsa o profil seçili, kayıtlı ve motor açık kalır. Hiçbiri olmazsa, motor açılamazsa (ör. yönetici izni yok), iptal edilirse ya da beklenmeyen bir hata olursa önceki profil ve açık/kapalı durumu geri gelir.
- **Test sürerken:** ikinci tıklama bir şey yapmaz. Güç düğmesi, tepsi menüsü, ayar ve uygulama listesi değişiklikleri kısa bir notla reddedilir (`test_engeli`); ayarlar ekranında profil düğmeleri kilitlenir. "İptal" testi bir sonraki adımda durdurur ve önceki duruma döndürür. Çıkış testi iptal eder ve motorun yeniden açılmasını engeller.
- **Gizlilik:** yalnız yukarıdaki hedeflere, genel bir tarayıcı kimliğiyle (`User-Agent: Mozilla/5.0 (Windows NT 10.0; Win64; x64)`) düz bir `GET /` gider. Sonuç yalnız bellekte (geçti/kaldı); diske ya da günlüğe yazılmaz.
- Durum makinesi `cekirdek.ayar_ara` içinde, ağdan ve motordan bağımsızdır (`dene` ve `uygula` dışarıdan verilir); testler sahte fonksiyonlarla sınar.

## Simgeler
Uygulama listesindeki simgeler exe'ye gömülü değildir. Açılışta kullanıcının kendi kurulumundan çıkarılır: katalogdaki `simge` desenleri (`%LOCALAPPDATA%\Discord\app-*\Discord.exe` gibi; birden çok sürüm klasörü varsa en yenisi) ya da kendi eklenen girişte "Programı seç (simge için)" ile seçilen exe (`ayarlar.json` girişinde `exe` alanı, isteğe bağlı; eski ayar dosyaları değişmeden çalışır). `PrivateExtractIconsW` ile 64 px alınır, PNG olarak `simgeler\` klasörüne yazılır (ad = yol + boyut + değişme zamanının özeti; program güncellenince yenisi alınır). Simge bulunamazsa baş harf rozeti çıkar.

## Nasıl çalışır (iş parçacıkları)
- **Ana iş parçacığı** pywebview'un (WinForms + WebView2). Tepsi `run_detached` ile kendi iş parçacığında.
- **JS → Python:** `window.pywebview.api.*` her çağrısı ayrı iş parçacığında gelir; hepsi `Uygulama.kilit` (RLock) altında durumu değiştirir ve yeni durumu döner.
- **Python → JS:** bekçi, tepsi ve zamanlayıcılar yalnız `it()` ile bayrak kaldırır; tek "itici" iş parçacığı en son durumu `evaluate_js("kg.durum(...)")` ile gönderir. Her durumda artan `sira` vardır; JS eskisini yok sayar. JS'te yoklama yok.
- **Bekçi:** saniyede bir ikinci kopyanın "öne gel" sinyaline ve motorun kendiliğinden kapanmasına bakar; pencere gizliyken de çalışır.
- **Kapatma:** pencerenin × düğmesi tepsiye indirir. "Çıkış" önce `kapandi` bayrağını `pencere_kilidi` altında kaldırır, sonra pencereyi yok eder; bundan sonra pencereye çağrı yapılmaz.

## Animasyon
Kutular alanın tamamını kaplayan katmanlardır; görünen dikdörtgeni `clip-path: inset(... round r)` çizer, içindeki simge/başlık/özet yalnız `transform` ve `opacity` ile taşınır. Genişlik/yükseklik canlandırılmaz. İki kutu aynı Web Animations grubunda, aynı süre (360 ms) ve eğriyle hareket eder; içerik şekil oturduktan sonra (%80'de) solarak gelir. Yarıda tıklanırsa o anki değerden geri döner. Güç düğmesi açıkken 9 sn'de bir tek nabız dalgası oynar; arada animasyon çalışmaz. Pencere gizliyken ya da küçültülmüşken CSS animasyonları durur, nabız hiç başlamaz.

## Güvenlik
KGate yönetici izniyle çalışır, bu yüzden dokunduğu dosyaların başka bir kullanıcı ya da zararlı bir program tarafından değiştirilememesi gerekir. Yapılanlar:

- **Korumalı veri klasörü.** `veri_hazirla()` her yönetici açılışında `C:\ProgramData\KGate` ve alt klasörlerini kurar ve izinlerini yeniden yazar: sahibi Yöneticiler, devralma kapalı, `SYSTEM` ve `Administrators` tam, `Users` yalnız okuma + çalıştırma. Komutlar yerelleştirilmiş grup adı değil SID kullanır (`*S-1-5-18`, `*S-1-5-32-544`, `*S-1-5-32-545`). Varsayılan `ProgramData` izinlerinde `Users`'ın "yeni dosya oluşturma" hakkı vardır; devralma kapatılınca o hak kalkar, yani yönetici olmayan bir program artık motorun yanına dosya (ör. DLL) koyamaz.
- **Bağlantı denetimi.** Klasör ya da üstündeki yollardan biri junction/symlink ise uygulama açılmaz; yazma işleri başka bir yere yönlendirilemez. Beklenmeyen bir klasör bağlantısı silinirken içine girilmez.
- **Özyinelemeli izin komutu yok.** `icacls /T` bir junction'ın içine girip hedefteki dosyaların iznini değiştirir (`/L` bunu engellemez; denendi). Bu yüzden önce yalnız kök kilitlenir (tepeye yeni bir şey konamasın), sonra `agac_temizle()` ağacı bağlantıları izlemeden kendisi gezer: her klasörü listelemeden önce, her dosyayı tutmadan önce tek tek (`/T` olmadan) kilitler. Bağlantılar (yalnız bağlantının kendisi) ve izin listesinde olmayan her şey silinir. İzin listesi: kökte `ayarlar.json`, `ayarlar.json.bozuk`, `blacklist.txt`, `calisan.txt`, `KGate.exe` (görev kopyası), `motor\`, `simgeler\`, `webview\`; `motor\` içinde yalnız üç motor dosyası; `simgeler\` içinde yalnız `.png`.
- **Kök korumalı değilse hiçbir şeye güvenilmez.** Sahip + DACL (`korumali_mi`, SDDL) tam olarak bizim kurduğumuz durumda değilse: `webview\` tamamen silinir, görev exe kopyası silinip (görev varsa) çalışan exe'den yeniden alınır, birden çok adı olan (hardlink) dosyalar silinir; çünkü izin içeriğe aittir, başka bir dosyaya bağlı bir adı kilitlemek o dosyanın iznini değiştirirdi. `motor_hazirla()` kopyalamadan sonra, başlatmadan hemen önce üç dosyanın SHA-256 özetini gömülü olanlarla yeniden karşılaştırır.
- **Komut dosyadan gelen metinle kurulmaz.** Profil bayrakları sabit bir listeden gelir, DNS adresleri `ipaddress` ile, portlar tam sayı olarak denetlenir, alan adları katı bir desenden geçer. Ayar dosyası (`ayar_dogrula`) da aynı şekilde süzülür: tanınmayan profil/DNS varsayılana döner, bozuk giriş atılır. Hiçbir komut kabuk (shell) üzerinden çalıştırılmaz, hepsi argüman listesiyle verilir.
- **"Windows açılınca başlat" korumalı kopyayı çalıştırır.** Görev yönetici haklarıyla çalıştığı için exe'yi masaüstü gibi kullanıcının yazabildiği bir yerden çalıştırmak doğru olmaz; anahtar açılırken exe `C:\ProgramData\KGate\KGate.exe` olarak kopyalanır (özet farklıysa yenilenir) ve görev o kopyayı gösterir. Kullanıcı açısından davranış aynıdır. Masaüstündeki exe güncellenirse anahtarı kapatıp yeniden açmak kopyayı yeniler.
- **Pencere.** Sayfa exe'nin içinden gelir, ağdan bir şey yüklenmez. Geliştirici araçları, uzak hata ayıklama ve indirme kapalı; `file://` erişimi kapatıldı. Arayüzdeki bütün kullanıcı metinleri `textContent` ile yazılır, HTML olarak yorumlanmaz. WebView2 verisi de korumalı klasörün içinde.
- **Geliştirme kipi güvenliği zayıflatmaz.** `--yonetici-yok` yalnız yönetici izni olmayan süreçte geçerlidir; yönetici izniyle açılmış bir süreç bayrağı yok sayar, gerçek korumalı klasörü kullanır. Yönetici olmayan geliştirme kipinde izin adımları sessizce atlanır ve ayrı `KGate-dev` klasörü kullanılır.

- **Bağlantı testi** yalnız test edilen adreslere bağlanır, sertifika doğrulamasını kapatmaz, cevaptan yalnız ilk satırı okur; sonuç (geçti/kaldı) hiçbir komutun parçası olmaz.

**Korunmayanlar:** Bilgisayarda zararlı yazılım hâlihazırda yönetici haklarıyla çalışıyorsa hiçbir uygulama kendini koruyamaz. Seçilen DNS sağlayıcısı ziyaret edilen alan adlarını görür (KGate telemetri göndermez, hiçbir şey toplamaz; bağlantı testi yalnız denenen adreslere bağlanır). Motor bir ağ sürücüsü kullandığı için antivirüs programları exe'yi ya da WinDivert'i işaretleyebilir. Gömülü motor dosyaları resmî `goodbyedpi-0.2.3rc3` sürümünün `x86_64` dosyalarıyla özet olarak birebir aynıdır (2026-11-11'de doğrulandı); `goodbyedpi.exe` ve `WinDivert.dll` imzasızdır, `WinDivert64.sys` geçerli imzalıdır (Cloudveil Technology Inc.).

## Sınırlar
- Motor **programa göre süzemez**; liste yalnız alan adı listesidir. Tarayıcı açıkken her şeye uygulanır.
- DNS seçimi listeye bakmaz, bütün programları etkiler.
- Discord sesi ve Roblox oyun trafiği UDP; alan adı listesi bunlara dokunmaz.
- IPv6 DNS adresleri geliştirme bilgisayarında denenemedi.
- Yalnız 64 bit Windows. Antivirüs exe'yi ya da WinDivert'i işaretleyebilir.
- Tema düğmesi açık/koyu arasında geçer. Varsayılan "sistemi izle"dir, ama bir kez basınca seçim kaydedilir ve sisteme geri dönen bir düğme yoktur (`ayarlar.json` içinde `gorunum: "sistem"`).

## Lisanslar
KGate kaynak kodu MIT (`LICENSE`). GoodbyeDPI (ValdikSS) Apache-2.0, WinDivert 2.2 (basil00) LGPLv3, uthash ve getline BSD; arayüz: pywebview BSD-3, Microsoft WebView2 SDK (BSD-3 biçimli), Python.NET ve clr-loader MIT, Bottle MIT, proxy_tools MIT, typing_extensions PSF, pystray LGPLv3, Pillow MIT-CMU; paketlemede exe'ye girenler: six MIT, cffi MIT-0, pycparser BSD-3, packaging Apache-2.0/BSD-2, setuptools MIT, Python PSF. OpenSSL, libffi, PyInstaller önyükleyicisi ve VC++ çalışma zamanının metinleri henüz `motor\licenses\` içinde yok. Ayrıntı ve LGPL kaynak adresleri: `THIRD-PARTY-NOTICES.md`. Metinler `motor\licenses\` içinde ve uygulamada Ayarlar > Teknik ayrıntılar > Hakkında ve lisanslar. Motor bu projenin eseri değildir.

## Hata nerede çıkabilir
1. **İtici ve pencere kapanışı (`arayuz.py` `itici`/`cikis`):** `evaluate_js` sayfa yüklenene kadar bekler. Sayfa hiç yüklenmezse itici `pencere_kilidi`'ni tutar; `cikis` 3 sn bekleyip yine de pencereyi kapatır. `--tray` ile gizli başlangıç denenmedi.
2. **Durum geçişi:** Tıklama → "Başlatılıyor…" → 1 sn sonra süreç yaşıyorsa "Açık" (`threading.Timer`). `baslatma_no` eski zamanlayıcıların yeni başlatmayı bozmasını önler. Gerçek (yönetici izinli) başlatma bu sürümde henüz denenmedi.
3. **Kutu animasyonu (`ui/uygulama.js` `yerlestir`):** konumlar alan ölçüsünden (`ResizeObserver`) hesaplanır; içerik yalnız açıkken görünür ve odaklanabilir (`inert` + `visibility`).
4. **Simge çıkarma (`cekirdek.simge_cikar`):** ctypes ile GDI; alfa kanalı olmayan eski simgeler kare çıkar. `simge` deseni ilk eşleşende durur.
5. **Başlık çubuğu rengi:** `DwmSetWindowAttribute` (20, 35, 36); Windows 10'da renk kısmı yok sayılır. pywebview sistem teması değişince kendi rengini koyar; JS ardından yeniden gönderir.
6. **Otomatik başlatma:** `schtasks /Create /XML`; kullanıcı `USERDOMAIN\USERNAME`. Gerçekte kurulup denenmedi.
7. **Bağlantı testi ve kök sertifikalar (`cekirdek.baglanti_dene`):** Python'un OpenSSL'i yalnız Windows sertifika deposunda o an bulunan kökleri görür; Windows bazı kökleri ancak gerektiğinde indirir. Geliştirme bilgisayarında depoda 45 kök vardı ve `example.com` bu yüzden "açılmadı" çıktı (discord.com, www.roblox.com, www.microsoft.com açıldı). Sonuç: nadiren yanlış "açılmadı". Doğrulama bilerek kapatılmadı.
8. **Arama ve motor durumu (`arayuz.test_uygula`):** motor `baslat()` ile açılır; 1 sn'lik "Açık" zamanlayıcısı ve bekçi aynı anda çalışır. 2 sn bekleme sonunda motor ölmüşse adım "motor açılamadı" sayılır. Gerçek (yönetici izinli) arama bu sürümde elle denenmedi.
9. **DNS önbelleği:** motorsuz deneme engelli DNS cevaplarını önbelleğe alabilir; her motor başlatmasında önce durdurma (`durdur` → `ipconfig /flushdns`), 2 sn sonra bir temizlik daha yapılır. Tarayıcının kendi DNS önbelleği bundan etkilenmez (bu yüzden "tarayıcıyı yeniden aç" notu).
