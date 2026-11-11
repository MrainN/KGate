# KGate

GoodbyeDPI motorunu (v0.2.3rc3, ValdikSS) tek pencereden açıp kapatan, tepside duran Windows uygulaması. Motor exe'nin içine gömülüdür ve değiştirilmez; yalnız doğru bayraklarla çalıştırılır. Ad iki sabitten gelir: `cekirdek.py` içindeki `AD` (ASCII kimlik: exe, ProgramData klasörü, görev ve olay adı) ve `BASLIK` (ekranda görünen ad). `derle.bat` adı oradan okur.

## Dosyalar
| Dosya | Ne yapar |
|---|---|
| `cekirdek.py` | Arayüzsüz mantık. `komut_uret()` komutu üreten tek fonksiyon; hem ekrandaki komut satırı hem çalıştırılan komut buradan çıkar. Ayarlar, uygulama bulma, alan adı listesi, motoru çıkarma (`motor_hazirla`), başlat/durdur, çalışan komutu Windows'tan okuma, "Windows açılınca başlat" görevi. |
| `arayuz.py` | customtkinter pencere + pystray tepsi simgesi. Yönetici izni, tek kopya, açık/koyu tema, kareler, animasyonlar (tek `tween` yardımcısı), Hakkında ve lisanslar. |
| `katalog.json` | Hazır uygulamalar (alan adları + kaynak adresi), DNS ön ayarları (açıklama, doğrulama notu, kaynak), 4 profil. Exe'nin yanına konan `katalog.json` gömülü olanın önüne geçer. |
| `motor\` | `goodbyedpi.exe`, `WinDivert.dll`, `WinDivert64.sys` (GoodbyeDPI 0.2.3rc3 x86_64, değiştirilmeden) ve `licenses\` (GoodbyeDPI, WinDivert, uthash, getline + arayüz kütüphaneleri CustomTkinter, pystray, Pillow). |
| `test_cekirdek.py` | `python test_cekirdek.py`. Varsayılan komut = bugünkü çalışan komut; liste kipi; reddetme; her profil × DNS; motor çıkarma (geçici klasörde, kilit taklidiyle); komut satırı karşılaştırma. |
| `derle.bat` | `C:\gdpi-build` içinde derler (exe'ye kişisel yol girmesin diye); `dist\KGate.exe` ve `dagitim\KGate.zip` (exe + OKU.txt) üretir. Git Bash'ten: `cmd //c "C:\\Users\\<kısa ad>\\Documents\\GoodbyeDPI-Arayuz\\derle.bat"` (8.3 kısa yol; Türkçe harfli çalışma klasöründen `cmd //c derle.bat` dosyayı bulamıyor). |
| `OKU.txt` | Paylaşım paketine giren kısa kullanım ve lisans notu. |

Çalışma verisi `C:\ProgramData\KGate\`: `ayarlar.json`, `blacklist.txt`, `simge.ico`, `motor\` (açılışta ve her başlatmada gömülü kopyayla SHA-256 karşılaştırılıp eksik/farklıysa yazılır), `calisan.txt` (motor çalışırken Windows'tan okunan gerçek komut, PID ve zaman; durdurunca silinir). Yol bilerek ASCII.

## Ayar → komut
`goodbyedpi.exe <profil bayrakları> <DNS bayrakları> [--blacklist C:\ProgramData\KGate\blacklist.txt]`

- **Profil:** Ayar 1 `-5 --set-ttl 5` (çalışan), Ayar 2 `--set-ttl 3`, Ayar 3 `-5`, Ayar 4 `-9`. 2-4 alternatif scriptlerden, denenmedi.
- **DNS:** `--dns-addr/--dns-port` (+ varsa `--dnsv6-addr/--dnsv6-port`). "Yönlendirme yok" hiç bayrak vermez. Windows ağ ayarına dokunulmaz; durdurunca `ipconfig /flushdns`.
- **Uygulamalar:** Açık olanlardan biri tarayıcıysa `--blacklist` yok = tüm sitelere uygulanır. Yalnız alan adlı uygulamalar açıksa alan adlarının birleşimi `blacklist.txt`'ye yazılır (alt alan adları da eşleşir). Hiçbiri açık değilse başlatmaz.
- Varsayılan (Chrome açık, Ayar 1, Yandex) = `-5 --set-ttl 5 --dns-addr 77.88.8.8 --dns-port 1253 --dnsv6-addr 2a02:6b8::feed:0ff --dnsv6-port 1253`.

Çalışırken uygulama/DNS/profil değişirse motor durdurulup yeni komutla yeniden başlatılır ve "Değişiklik uygulandı. Açık tarayıcı ve uygulamaları kapatıp yeniden aç." notu çıkar (tarayıcı açıkken değişikliğin ancak tarayıcı yeniden açılınca etki ettiği gözlendi; sebebi doğrulanmadı).

## Sınırlar
- Motor **programa göre süzemez**; liste yalnız alan adı listesidir. Tarayıcı açıkken her şeye uygulanır.
- DNS seçimi listeye bakmaz, bütün programları etkiler.
- Discord sesi ve Roblox oyun trafiği UDP; alan adı listesi bunlara dokunmaz.
- Discord listesi topluluk kaynaklı, Roblox listesi eski bir resmî makaleden; eksik olabilir.
- IPv6 DNS adresleri geliştirme bilgisayarında denenemedi (IPv6 bağlantısı yok).
- `-5` zaten `--auto-ttl` içerir; üstüne `--set-ttl 5` 0.2.2'de bilinen bir hataydı, rc3'te düzeldi mi bilinmiyor. Çalıştığı için dokunulmadı.
- Yalnız 64 bit Windows. Antivirüs exe'yi ya da WinDivert'i işaretleyebilir.

## Lisanslar
GoodbyeDPI (ValdikSS) Apache-2.0, WinDivert (basil00) LGPLv3, uthash ve getline BSD, pystray LGPLv3, CustomTkinter MIT, Pillow MIT-CMU. Metinler `motor\licenses\` içinde ve uygulamada Gelişmiş > Hakkında ve lisanslar. Motor bu projenin eseri değildir.

## Hata nerede çıkabilir
1. **Durum geçişi:** Tıklama → "Başlatılıyor…" → 1 sn sonra süreç yaşıyorsa "Açık". Motor geç çökerse 1 sn'lik `dongu` kontrolü yakalar, çıktıyı gösterir. `baslatma_no` eski zamanlayıcıların yeni başlatmayı bozmasını önler.
2. **Motor çıkarma:** Eski bir motor süreci dosyayı tutarken gömülü sürüm farklıysa başlatma "kullanımda" hatasıyla durur (bilerek).
3. **Pencere boyu:** `pencere_uydur` içerik boyunu ölçer; CTk'nin iç `_scrollbar` alanına ve konum ölçeğine dayanır. %100 dışı ekran ölçeğinde denenmedi.
4. **Tepsi iş parçacığı:** menü olayları kuyrukla Tk'ye geçer; `checked`/yazı lambda'ları tepsi iş parçacığından ayarı okur.
5. **Otomatik başlatma:** `schtasks /Create /XML`; kullanıcı `USERDOMAIN\USERNAME`. Gerçekte kurulup denenmedi.
