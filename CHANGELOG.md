# Değişiklik günlüğü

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
- Uygulama listesi ("Her yerde", tarayıcılar, Discord, Roblox, kendi eklediklerin) ve DNS seçimi.
- Dört hazır engel aşma ayarı (Ayar 1–4) ve bunları kendisi deneyen "En iyi ayarı bul".
- Ana ekranda "Bağlantıyı sına": motor açıkken sitelerin gerçekten açılıp açılmadığına bakar.
- Açık ve koyu tema, "Windows açılınca başlat".
- Korumalı veri klasörü (`C:\ProgramData\KGate`), katalog ve ayar doğrulama.
