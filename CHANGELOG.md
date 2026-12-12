# Değişiklik günlüğü

## 2.0.3

- KGate açık kaldığı sürece saatte bir güncelleme denetler (önceden yalnız açılışta). "Sonra" denen sürüm aynı oturumda yeniden sorulmaz.
- Ayarlar > Başlangıç: "Şimdi denetle" düğmesi.

## 2.0.2

- Uygulama içi güncelleme sonunda çıkan "guncelleme silinemedi (os error 32)" uyarısı giderildi. Güncelleme yine de tamamlanıyordu; uyarı, kurulum dosyası çalışırken klasörün silinmeye çalışılmasındandı.

## 2.0.1

- Kaldırıcı artık `C:\ProgramData\KGate` klasörünü (ayarlar, motor) de siler; 1.2.x gibi. Uygulama içi güncellemede klasöre dokunulmaz, ayarlar korunur. Silme bağlantıları (junction/symlink) izlemez.

## 2.0.0

- Program Rust ve Tauri 2 ile yeniden yazıldı. Arayüz, özellikler, ayar dosyası ve veri klasörü (`C:\ProgramData\KGate`) aynı; 1.2.x kurulumunun üstüne kurulunca ayarlar ve "Windows açılınca başlat" korunur.
- Kurulum artık NSIS ile: her zaman `C:\Program Files\KGate`, eski sürüme düşürme kapalı.
- Uygulama içi güncelleme: yeni sürüm çıkınca KGate sorar; yalnız "Güncelle" denirse ve imza doğrulanırsa kurar.
- Güvenlik sertleştirmeleri: veri klasörü korumalı izinlerle kurulur, otomatik başlatma görevi diske dosya yazmadan kaydedilir, WebView2 verisi korumalı klasöre taşındı. Ayrıntı: `rust/GUVENLIK.md`.

## 1.2.3

- Belge ve yorumlar güncellendi; OpenSSL, libffi ve PyInstaller lisans metinleri eklendi. Programın çalışması değişmedi.

## 1.2.2

- Arayüz ve belge metinleri güncellendi. Programın çalışması değişmedi.
- README: VPN açıklaması düzeltildi (DNS yönlendirmesi seçiliyse alan adı sorguları DNS sağlayıcısına gider), yasal uyarı sadeleştirildi.

## 1.2.1

- Düzeltme: yalnız alan adlı uygulamalar açıkken bazı masaüstü uygulamaları bağlanamıyordu. Liste kipinde motor artık `--allow-no-sni` ile çalışır: site adı (SNI) ilk TCP parçasında okunamayan bağlantılara da motor uygulanır. "Her yerde" ve tarayıcı açıkken komut değişmedi.
- Açıklama eklendi: bir uygulamayı kapatmak onu engellemez; KGate yalnız onun için motoru uygulamayı bırakır.

## 1.2.0

- "En iyi ayarı bul" artık DNS'i de dener: seçili DNS hiçbir ayarla çalışmazsa Yandex, Quad9 ve Cloudflare sırayla, her biri Ayar 1-4 ile denenir; ilk çalışan çift seçilir.
- İsteğe bağlı hız turu (Ayarlar'da "Hızı da ölç" anahtarı; her açılışta kapalı, kaydedilmez; kapalıyken arama 1.1.0 kadar hızlı, adres başına tek deneme): çalışan ayar bulununca bu üç DNS aynı ayarla ölçülür (adres başına iki deneme, kısası; toplam). Başka bir DNS'e yalnız en az %20 ve 30 ms daha hızlıysa geçilir; bir adres bile açılmayan DNS seçilmez. Sonuç yazısı seçilen ayarı, DNS'i ve ölçülen süreleri söyler.
- Kullanıcının seçtiği AdGuard, Yandex Güvenli, Cloudflare (deneysel) ya da "Yönlendirme yok" çalışıyorsa korunur; hız modunda da hız turu yapılmaz. Katalogda yeni alan: `otomatik_secilebilir`.
- İptal, hata, motor açılamadı ve "hiçbiri" sonuçlarında profil, DNS ve açık/kapalı durumu birlikte geri gelir. Aramanın değiştirdiği DNS tepsi menüsünde ve ayarlarda görünür.

## 1.1.0

- Tek exe yerine kurulum dosyası (`KGate-Kurulum-1.1.0.exe`): `C:\Program Files\KGate` klasörüne kurulur, Başlat menüsü kısayolu, isteğe bağlı masaüstü kısayolu ve Windows'un "Yüklü uygulamalar" listesinden kaldırma.
- Program artık açılışta geçici klasöre açılmaz (PyInstaller onedir, UPX kapalı).
- "Windows açılınca başlat" görevi kurulu exe'yi gösterir; exe kendini `C:\ProgramData\KGate` içine kopyalamaz. Kurulu olmayan (yönetici olmayanın değiştirebildiği bir klasördeki) kopyada bu seçenek açık bir mesajla reddedilir.
- 1.0.0'dan yükseltme: eski kopyayı gösteren görev yeni exe'ye taşınır, kopya silinir.
- Düzeltme: görev başka bir exe'yi gösteriyorsa ya da exe yoksa "Windows açılınca başlat" artık açık görünmez.
- Kaldırıcı açık KGate'i ve motoru kapatır, görevi ve `C:\ProgramData\KGate` klasörünü siler.

## 1.0.0

İlk yayın.

- Tek pencereden açılıp kapanan, tepside duran GoodbyeDPI arayüzü (motor v0.2.3rc3, değiştirilmeden gömülü).
- Uygulama listesi ("Her yerde", tarayıcılar, hazır uygulamalar, kendi eklediklerin) ve DNS seçimi.
- Dört hazır motor ayarı (Ayar 1–4) ve bunları kendisi deneyen "En iyi ayarı bul".
- Ana ekranda "Bağlantıyı sına": motor açıkken sitelerin gerçekten açılıp açılmadığına bakar.
- Açık ve koyu tema, "Windows açılınca başlat".
- Korumalı veri klasörü (`C:\ProgramData\KGate`), katalog ve ayar doğrulama.
