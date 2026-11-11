# GoodbyeDPI Arayüz

GoodbyeDPI'ı (v0.2.3rc3) tek pencereden açıp kapatan, tepside duran Windows uygulaması. GoodbyeDPI'ın kendisi değiştirilmez; yalnız `x86_64\goodbyedpi.exe` doğru bayraklarla çalıştırılır.

## Dosyalar
| Dosya | Ne yapar |
|---|---|
| `cekirdek.py` | Arayüzsüz mantık. `komut_uret()` komutu üreten tek fonksiyon; hem ekrandaki komut satırı hem çalıştırılan komut buradan çıkar. Ayar okuma/yazma, uygulama bulma, alan adı listesi yazma, GoodbyeDPI klasörünü arama, başlat/durdur, başka çalışan GoodbyeDPI'ı bulma, "Windows açılınca başlat" görevi. |
| `arayuz.py` | customtkinter pencere + pystray tepsi simgesi. Yönetici izni, tek kopya, 1 sn'lik süreç kontrolü. |
| `katalog.json` | Hazır uygulamalar (alan adları + kaynak adresi), DNS ön ayarları (açıklama, doğrulama notu, kaynak), 4 profil. Elle düzenlenebilir; exe'nin yanına konan `katalog.json` gömülü olanın önüne geçer. |
| `test_cekirdek.py` | `python test_cekirdek.py`. Varsayılan komutun bugünkü çalışan komutla birebir aynı olduğunu, liste kipini, reddetmeyi, her profil × DNS birleşimini sınar. |
| `derle.bat` | `C:\gdpi-build` içinde derler (exe'ye kişisel yol girmesin diye), `dist\GoodbyeDPI-Arayuz.exe` ve paylaşım paketi `dagitim\GoodbyeDPI-Arayuz.zip` üretir. İlk argüman GoodbyeDPI klasörü (varsayılan Masaüstündeki `goodbyedpi-0.2.3rc3-turkey`). |
| `OKU.txt` | Paylaşım paketine giren, arkadaşlar için kısa kullanım notu. |

Çalışma verisi: `C:\ProgramData\GoodbyeDPI-Arayuz\` (`ayarlar.json`, `blacklist.txt`, `simge.ico`). Yol bilerek ASCII.

## Ayar → komut
`goodbyedpi.exe <profil bayrakları> <DNS bayrakları> [--blacklist C:\ProgramData\GoodbyeDPI-Arayuz\blacklist.txt]`

- **Profil:** Ayar 1 `-5 --set-ttl 5` (çalışan), Ayar 2 `--set-ttl 3`, Ayar 3 `-5`, Ayar 4 `-9`. 2-4 klasördeki alternatif scriptlerden, denenmedi.
- **DNS:** `--dns-addr/--dns-port` (+ varsa `--dnsv6-addr/--dnsv6-port`). "Yönlendirme yok" hiç bayrak vermez. Windows ağ ayarına dokunulmaz; durdurunca `ipconfig /flushdns`.
- **Uygulamalar:** Açık olanlardan biri tarayıcıysa `--blacklist` yok = tüm sitelere uygulanır. Yalnız alan adlı uygulamalar açıksa alan adlarının birleşimi `blacklist.txt`'ye yazılır (alt alan adları da eşleşir). Hiçbiri açık değilse başlatmaz.
- Varsayılan (Chrome açık, Ayar 1, Yandex) = `turkey_dnsredir.cmd` satır 15 ile birebir aynı.

Çalışırken herhangi bir ayar değişirse GoodbyeDPI durdurulup yeni komutla yeniden başlatılır (1-2 sn kesinti).

## Sınırlar
- GoodbyeDPI **programa göre süzemez**; liste yalnız alan adı listesidir. Tarayıcı açıkken her şeye uygulanır.
- DNS seçimi listeye bakmaz, bütün programları etkiler.
- Discord sesi ve Roblox oyun trafiği UDP; alan adı listesi bunlara dokunmaz.
- Discord listesi topluluk kaynaklı, Roblox listesi eski bir resmî makaleden; eksik olabilir (kaynaklar `katalog.json`'da).
- IPv6 DNS adresleri bu bilgisayarda denenemedi (IPv6 bağlantısı yok). Cloudflare 53 numaralı kapıda, sağlayıcı onu yakalıyorsa etkisiz.
- `-5` zaten `--auto-ttl` içerir; üstüne `--set-ttl 5` 0.2.2'de bilinen bir hataydı, rc3'te düzeldi mi bilinmiyor. Çalıştığı için dokunulmadı.
- Antivirüs PyInstaller exe'sini ya da WinDivert'i işaretleyebilir.

## Hata nerede çıkabilir
1. **Süreç durumu:** GoodbyeDPI hemen değil de birkaç saniye sonra kapanırsa arayüz o arada "Açık" gösterir; 1 sn'lik kontrol yakalayınca "Kapalı"ya döner ve çıktıyı gösterir (`arayuz.py` `dongu`).
2. **Yeniden başlatma:** `ayar_degisti` → `durdur` → `baslat`. Yeni ayarda hiçbir uygulama açık değilse GoodbyeDPI kapalı kalır ve uyarı çıkar; bu bilerek.
3. **Tepsi iş parçacığı:** pystray menü olayları kuyrukla Tk'ye geçer; menüdeki işaretler (`checked`) tepsi iş parçacığından ayarı okur.
4. **Otomatik başlatma:** `schtasks /Create /XML` ile kurulur (pilde de başlasın, 72 saat sınırı olmasın diye). Kullanıcı `USERDOMAIN\USERNAME`; etki alanı/Microsoft hesabı farklılıklarında görev kurulamayabilir; hata ekranda görünür.
5. **Klasör arama:** Önce exe'nin yanı, sonra Masaüstü/İndirilenler/Belgeler (`USERPROFILE` altında). OneDrive'a taşınmış Masaüstü aranmaz; bulunamazsa "Klasörü göster" penceresi açılır.

Gizlilik: Kodda, katalogda ve exe'de kişisel yol/ad yok; konumlar ortam değişkenlerinden (`%LOCALAPPDATA%`, `%USERPROFILE%`, `%ProgramFiles%`, `%ProgramFiles(x86)%`, `%ProgramData%`) gelir.
