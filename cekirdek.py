"""KGate çekirdeği: arayüz içermeyen mantık (komut, ayar, motor, süreç, otomatik başlatma)."""
import base64
import ctypes
import ctypes.wintypes
import datetime
import glob
import hashlib
import io
import ipaddress
import json
import os
import re
import shutil
import socket
import ssl
import subprocess
import sys
import threading
import time
import xml.etree.ElementTree as ET
from collections import deque
from xml.sax.saxutils import escape

AD = "KGate"        # ASCII kimlik: exe adı, ProgramData klasörü, görev adı, olay adı
BASLIK = "KGate"    # ekranda görünen ad
SURUM = "1.2.3"    # tek sürüm kaynağı: Hakkında, ayarlar alt bilgisi, exe sürüm bilgisi (derle.bat)

def yonetici_mi():
    try:
        return bool(ctypes.windll.shell32.IsUserAnAdmin())
    except OSError:
        return False


YONETICI = yonetici_mi()
# Geliştirme: yönetici izni yok, ayrı veri klasörü, ayrı tek-kopya olayı.
# Yönetici izniyle açılmışsa bayrak yok sayılır: yükseltilmiş süreç her zaman korumalı gerçek klasörü kullanır.
GELISTIRME = "--yonetici-yok" in sys.argv and not YONETICI

# ASCII yol: motorun Türkçe harfli yolları açabildiği denenmedi, risk alınmıyor.
# Geliştirmede ayrı klasör: gerçek kurulumun ayarlarına ve çalışan motor dosyalarına dokunulmasın.
VERI = os.path.join(os.environ.get("ProgramData", r"C:\ProgramData"), AD + ("-dev" if GELISTIRME else ""))
AYAR_DOSYASI = os.path.join(VERI, "ayarlar.json")
BLACKLIST = os.path.join(VERI, "blacklist.txt")
MOTOR = os.path.join(VERI, "motor")
CALISAN = os.path.join(VERI, "calisan.txt")
SIMGELER = os.path.join(VERI, "simgeler")
MOTOR_DOSYALARI = ("goodbyedpi.exe", "WinDivert.dll", "WinDivert64.sys")
PENCERESIZ = getattr(subprocess, "CREATE_NO_WINDOW", 0)
DONMUS = getattr(sys, "frozen", False)
EN_AZ_BIR = "Listeden en az bir uygulama aç."


class MotorHatasi(Exception):
    pass


def uygulama_klasoru():
    return os.path.dirname(sys.executable if DONMUS else os.path.abspath(__file__))


def paket_klasoru():
    """Uygulamayla gelen dosyaların kökü: derlenmişte (onedir) exe'nin yanındaki _internal, değilse proje klasörü."""
    return sys._MEIPASS if DONMUS else uygulama_klasoru()


# Motora verilebilecek profil bayrakları. Liste dışındaki her şey reddedilir: katalog dosyası
# yükseltilmiş sürecin komut satırını belirler, oraya --blacklist, yol ya da başka bayrak giremez.
PROFIL_BAYRAKLARI = {"-1", "-2", "-3", "-4", "-5", "-6", "-7", "-8", "-9", "-a", "-b", "-e", "-f", "-k", "-m",
                     "-n", "-p", "-q", "-r", "-s", "-t", "-w", "--set-ttl", "--auto-ttl", "--min-ttl",
                     "--wrong-chksum", "--wrong-seq", "--native-frag", "--reverse-frag", "--max-payload"}
ALAN_DESENI = re.compile(r"^(?!-)[a-z0-9-]{1,63}(?:\.(?!-)[a-z0-9-]{1,63})+$")


def _metin(deger, uzunluk=80):
    if not isinstance(deger, str) or not deger.strip() or len(deger) > uzunluk:
        raise ValueError(f"geçersiz metin: {deger!r}")
    return deger


def _port(deger):
    if isinstance(deger, bool) or not isinstance(deger, int) or not 1 <= deger <= 65535:
        raise ValueError(f"geçersiz port: {deger!r}")
    return deger


def katalog_dogrula(k):
    """Katalogu doğrular (bayraklar listeden, IP'ler ipaddress ile, portlar 1-65535, alan adları desenle)."""
    if not isinstance(k, dict):
        raise ValueError("katalog bir nesne değil")
    for bolum in ("uygulamalar", "dns", "profiller"):
        if not isinstance(k.get(bolum), list) or not k[bolum]:
            raise ValueError(f"katalog: {bolum} eksik")
    for p in k["profiller"]:
        _metin(p["id"], 40)
        _metin(p["ad"])
        for b in p["bayraklar"]:
            # bayrak listeden, değer sayı (ör. --set-ttl 5)
            if b not in PROFIL_BAYRAKLARI and not (isinstance(b, str) and b.isdigit() and len(b) <= 5):
                raise ValueError(f"katalog: izin verilmeyen bayrak {b!r}")
    for d in k["dns"]:
        _metin(d["id"], 40)
        _metin(d["ad"])
        _metin(d["aciklama"], 200)
        if not isinstance(d.get("otomatik_secilebilir", False), bool):  # "En iyi ayarı bul" bu DNS'e kendisi geçebilir mi
            raise ValueError(f"katalog: otomatik_secilebilir true/false olmalı ({d['id']})")
        for anahtar, sinif in (("v4", ipaddress.IPv4Address), ("v6", ipaddress.IPv6Address)):
            if d.get(anahtar):
                sinif(_metin(d[anahtar], 45))
                _port(d[f"{anahtar}_port"])
    for u in k["uygulamalar"]:
        _metin(u["id"], 40)
        _metin(u["ad"])
        if u.get("tur") not in ("alan", "tarayici"):
            raise ValueError(f"katalog: geçersiz tür {u.get('tur')!r}")
        for a in u.get("alanlar", []):
            if not ALAN_DESENI.match(_metin(a, 253)):
                raise ValueError(f"katalog: geçersiz alan adı {a!r}")
    return k


def katalog_yukle():
    # Derlenmiş üretim sürümünde yalnız gömülü katalog okunur: exe'nin yanındaki dosya kullanıcının
    # yazabildiği bir klasörde olur ve yükseltilmiş sürecin komutunu belirlemesi gerekmez.
    kokler = (paket_klasoru(),) if DONMUS and not GELISTIRME else (uygulama_klasoru(), paket_klasoru())
    for kok in dict.fromkeys(kokler):
        yol = os.path.join(kok, "katalog.json")
        if os.path.exists(yol):
            with open(yol, encoding="utf-8") as f:
                ham = json.load(f)
            try:
                return katalog_dogrula(ham)
            except (KeyError, TypeError, ValueError) as e:
                raise ValueError(f"katalog.json geçersiz: {e}") from e
    raise FileNotFoundError("katalog.json bulunamadı")


def _sistem32():
    b = ctypes.create_unicode_buffer(260)
    ctypes.windll.kernel32.GetSystemDirectoryW(b, 260)  # ortam değişkenine güvenilmez; yolu Windows'tan al
    return b.value


def _calistir(*komut):
    # Tam yol şart: yalın adla çağrılınca Windows önce uygulamanın kendi klasörüne bakar;
    # oraya konan sahte icacls.exe / schtasks.exe yönetici haklarıyla çalışırdı.
    ad = r"WindowsPowerShell\v1.0\powershell.exe" if komut[0] == "powershell" else komut[0] + ".exe"
    return subprocess.run((os.path.join(_sistem32(), ad),) + komut[1:], capture_output=True, creationflags=PENCERESIZ)


def windows_64bit():
    mimari = os.environ.get("PROCESSOR_ARCHITEW6432") or os.environ.get("PROCESSOR_ARCHITECTURE", "")
    return mimari.upper() == "AMD64"


# ---------- motor (GoodbyeDPI + WinDivert) ----------

def _sha256(yol):
    with open(yol, "rb") as f:
        return hashlib.sha256(f.read()).hexdigest()


# Yerleşik SID'ler (bu Windows Türkçe; grup adları yerelleştirilmiş olduğu için ad değil SID kullanılır).
KORUMALI_HAKLAR = ("*S-1-5-18:(OI)(CI)(F)",       # NT AUTHORITY\SYSTEM: tam
                   "*S-1-5-32-544:(OI)(CI)(F)",  # BUILTIN\Administrators: tam
                   "*S-1-5-32-545:(OI)(CI)(RX)")  # BUILTIN\Users: yalnız oku + çalıştır
YONETICILER = "*S-1-5-32-544"


def _baglanti_mi(yol):
    """Klasör/dosya bir junction ya da symlink mi (reparse point)."""
    nitelik = ctypes.windll.kernel32.GetFileAttributesW(yol)
    # Yol yoksa INVALID_FILE_ATTRIBUTES döner; ctypes bunu -1 olarak verir (işaretli int).
    return nitelik not in (-1, 0xFFFFFFFF) and bool(nitelik & 0x400)  # FILE_ATTRIBUTE_REPARSE_POINT


def _baglanti_denetle(yol):
    """Yol üzerindeki hiçbir parça reparse point olmasın; yoksa yazma başka bir yere yönlenebilir."""
    parcalar, kalan = [], yol
    while True:
        parcalar.append(kalan)
        ust = os.path.dirname(kalan)
        if ust == kalan:
            break
        kalan = ust
    for p in parcalar:
        if _baglanti_mi(p):  # exists() ile sorma: hedefi olmayan (kırık) bağlantıyı "yok" sayar
            raise MotorHatasi(f"Güvenlik: {p} bir bağlantı (junction/symlink). Klasörü silip uygulamayı yeniden aç.")


# Uygulamanın veri klasöründe kendisinin oluşturduğu şeyler; geri kalan her şey silinir.
# 1.0.0'ın görev için aldığı exe kopyası (KGate.exe) artık listede yok: görev kurulu exe'yi gösterir, kopya silinir.
KOK_DOSYALARI = {"ayarlar.json", "ayarlar.json.bozuk", "blacklist.txt", "calisan.txt"}
WEBVIEW = "webview"  # WebView2 verisi (arayuz.py storage_path)
# icacls ile kurulan korumalı kökün SDDL'i: sahibi BA/SY, devralma kapalı (P), tam olarak bu üç ACE.
KORUMALI_ACE = {"(A;OICI;FA;;;SY)", "(A;OICI;FA;;;BA)", "(A;OICI;0x1200a9;;;BU)"}


def _tur(yol):
    """'bag' (junction/symlink: içine asla girilmez), 'klasor' ya da 'dosya'. Bağlantı izlenmez (lstat)."""
    nitelik = os.lstat(yol).st_file_attributes
    return "bag" if nitelik & 0x400 else "klasor" if nitelik & 0x10 else "dosya"


def _sil(yol, tur):
    if tur == "klasor":
        shutil.rmtree(yol)  # Python 3.8+ Windows'ta junction içeriğine girmez; bağlantıların yalnız kendisi silinir
    elif tur == "bag" and os.lstat(yol).st_file_attributes & 0x10:
        os.rmdir(yol)  # klasör bağlantısı: hedefe dokunmadan yalnız bağlantı silinir
    else:
        os.remove(yol)  # dosya ya da dosya bağlantısı; hardlink'te yalnız bu ad silinir


def agac_temizle(kok, guvenilir=True, kilitle=None):
    """Kökü kendi elimizle, bağlantıları izlemeden gezer. Bağlantıları ve izin listesinde olmayan her şeyi siler.
    guvenilir=False (kök korumalı bulunmadı): webview verisi silinir, birden çok adı olan
    (hardlink) dosyalar silinir, kalan her klasör/dosya listelenmeden ya da tutulmadan önce kilitle() ile korunur.
    Kökün kendisini çağıran önceden kilitler. Silinenlerin göreli yollarını döner."""
    silinen = []

    def at(yol, tur):
        try:
            _sil(yol, tur)
        except OSError as e:
            raise MotorHatasi(f"Güvenlik: {yol} silinemedi ({e}). Bilgisayarı yeniden başlatıp tekrar dene.") from e
        silinen.append(os.path.relpath(yol, kok))

    def tut(yol):
        # Hardlink: ACL dosyaya değil içeriğe aittir; başka bir dosyanın adını kilitlemek o dosyanın iznini değiştirir.
        if guvenilir:
            return True
        if os.lstat(yol).st_nlink > 1:
            return False
        if kilitle:
            kilitle(yol)
        return True

    for ad in os.listdir(kok):
        yol = os.path.join(kok, ad)
        tur = _tur(yol)
        if tur == "klasor" and ad in ("motor", "simgeler"):
            if kilitle and not guvenilir:
                kilitle(yol)  # listelemeden önce: içine artık yeni şey konamasın
            for alt in os.listdir(yol):
                ay = os.path.join(yol, alt)
                at_tur = _tur(ay)
                uygun = alt in MOTOR_DOSYALARI if ad == "motor" else alt.lower().endswith(".png")
                if not (at_tur == "dosya" and uygun and tut(ay)):
                    at(ay, at_tur)
        elif tur == "klasor" and ad == WEBVIEW and guvenilir:
            continue  # açık uçlu yapı; yalnız kök zaten korumalıysa tutulur
        elif not (tur == "dosya" and ad in KOK_DOSYALARI and tut(yol)):
            at(yol, tur)
    return silinen


def _sddl(yol):
    """Sahip + DACL, SDDL metni olarak ('' okunamazsa)."""
    adv, k32 = ctypes.WinDLL("advapi32"), ctypes.WinDLL("kernel32")
    adv.GetNamedSecurityInfoW.argtypes = [ctypes.c_wchar_p, ctypes.c_int, ctypes.c_uint32] + \
        [ctypes.c_void_p] * 4 + [ctypes.POINTER(ctypes.c_void_p)]
    adv.ConvertSecurityDescriptorToStringSecurityDescriptorW.argtypes = [
        ctypes.c_void_p, ctypes.c_uint32, ctypes.c_uint32, ctypes.POINTER(ctypes.c_wchar_p), ctypes.c_void_p]
    k32.LocalFree.argtypes = [ctypes.c_void_p]
    sd, metin = ctypes.c_void_p(), ctypes.c_wchar_p()
    bilgi = 1 | 4  # OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION
    if adv.GetNamedSecurityInfoW(yol, 1, bilgi, None, None, None, None, ctypes.byref(sd)) != 0:  # SE_FILE_OBJECT
        return ""
    try:
        if not adv.ConvertSecurityDescriptorToStringSecurityDescriptorW(sd, 1, bilgi, ctypes.byref(metin), None):
            return ""
        sonuc = metin.value
        k32.LocalFree(metin)
        return sonuc
    finally:
        k32.LocalFree(sd)


def korumali_mi(yol):
    """Kök tam olarak bizim kurduğumuz durumda mı: sahibi Yöneticiler/SYSTEM, devralma kapalı, yalnız üç ACE."""
    m = re.fullmatch(r"O:(BA|SY)D:(P[A-Z]*)((?:\([^)]*\))*)", _sddl(yol))
    return bool(m) and set(re.findall(r"\([^)]*\)", m.group(3))) == KORUMALI_ACE


def _icacls(*argumanlar):
    s = _calistir("icacls", *argumanlar)
    if s.returncode != 0:
        raise MotorHatasi("Veri klasörünün izinleri ayarlanamadı: " + s.stdout.decode("mbcs", "replace").strip())


def _kilitle(yol):
    """Tek öğe, özyinelemesiz: sahibi Yöneticiler, kendi ACE'leri silinir, korumalı kökten devralır.
    /T bilerek yok: icacls /T junction'ın içine girip hedefteki dosyaların iznini değiştirir (denendi)."""
    # /L: öğe bir bağlantıya çevrilmişse hedefe değil bağlantının kendisine uygulanır.
    _icacls(yol, "/setowner", YONETICILER, "/L", "/C", "/Q")
    _icacls(yol, "/reset", "/L", "/C", "/Q")


def veri_hazirla(kok=None):
    """Veri klasörünü kurar ve korur: yönetici/SYSTEM tam, Users yalnız okuma; devralma kapalı.
    Yükseltilmiş her açılışta yeniden uygulanır. Geliştirmede (yönetici yok) ACL adımları atlanır,
    temizlik yine yapılır. Önce kök özyinelemesiz kilitlenir (tepeye yeni bir şey konamasın), sonra
    ağaç bağlantılar izlenmeden elle gezilir; özyinelemeli hiçbir araç saldırganın etkileyebildiği
    içerik üzerinde çalışmaz."""
    kok = kok or VERI
    _baglanti_denetle(kok)
    os.makedirs(kok, exist_ok=True)
    _baglanti_denetle(kok)
    yonetici = YONETICI and not GELISTIRME
    guvenilir = korumali_mi(kok) if yonetici else True
    if yonetici:
        _icacls(kok, "/setowner", YONETICILER, "/C", "/Q")
        _icacls(kok, "/inheritance:r", "/grant:r", *KORUMALI_HAKLAR)
    if yonetici and DONMUS and kok == VERI:
        eski_gorev_tasi(os.path.join(kok, AD + ".exe"))  # kopya aşağıda silinmeden önce görev ondan ayrılır
    silinen = agac_temizle(kok, guvenilir, _kilitle if yonetici else None)
    for alt in ("motor", "simgeler"):
        os.makedirs(os.path.join(kok, alt), exist_ok=True)  # korumalı kökten devralır
    return silinen


def motor_hazirla(kaynak=None, hedef=MOTOR):
    """Gömülü motor dosyalarını hedefe çıkarır (eksik ya da farklıysa). goodbyedpi.exe yolunu döner."""
    kaynak = kaynak or os.path.join(paket_klasoru(), "motor")
    os.makedirs(hedef, exist_ok=True)
    for ad in MOTOR_DOSYALARI:
        k, h = os.path.join(kaynak, ad), os.path.join(hedef, ad)
        if os.path.exists(h) and _sha256(h) == _sha256(k):
            continue  # aynıysa hiç yazılmaz; sürücü dosyayı kilitlemiş olsa da sorun olmaz
        gecici = h + ".yeni"
        try:
            shutil.copyfile(k, gecici)
            os.replace(gecici, h)
        except OSError as e:
            if os.path.exists(gecici):
                os.remove(gecici)
            raise MotorHatasi(f"Motor dosyası güncellenemedi ({ad} kullanımda). Çalışan GoodbyeDPI "
                              "ya da benzeri programı durdurup uygulamayı yeniden aç; olmazsa bilgisayarı yeniden başlat.") from e
    # Başlatmadan hemen önce son denetim: diskteki dosyalar gömülü olanlarla birebir aynı olmalı.
    for ad in MOTOR_DOSYALARI:
        if _sha256(os.path.join(hedef, ad)) != _sha256(os.path.join(kaynak, ad)):
            raise MotorHatasi(f"Motor dosyası doğrulanamadı ({ad}). {VERI} klasörünü silip uygulamayı yeniden aç.")
    return os.path.join(hedef, MOTOR_DOSYALARI[0])


def lisanslar():
    """(dosya adı, metin) listesi; Hakkında penceresi için."""
    klasor = os.path.join(paket_klasoru(), "motor", "licenses")
    sonuc = []
    for ad in sorted(os.listdir(klasor)):
        with open(os.path.join(klasor, ad), encoding="utf-8", errors="replace") as f:
            sonuc.append((ad, f.read()))
    return sonuc


# ---------- uygulamalar ve alan adları ----------

def bulunan_uygulamalar(katalog):
    return {u["id"] for u in katalog["uygulamalar"]
            if any(os.path.exists(os.path.expandvars(y)) for y in u.get("bul", []))}


def uygulamalar(ayarlar, katalog):
    """Ayardaki giriş + katalogdaki bilgi (ad, tür, alan adları) birleşik liste."""
    kat = {u["id"]: u for u in katalog["uygulamalar"]}
    return [{**kat.get(g["id"], {}), **g} for g in ayarlar["uygulamalar"]]


# ---------- uygulama simgeleri (kullanıcının kendi kurulumundan çıkarılır; exe'ye logo gömülmez) ----------

def simge_exe(desenler):
    """Ortam değişkenli, * jokerli desenlerden ilk eşleşen exe; bir desende birden çok sürüm varsa en yenisi."""
    for desen in desenler:
        eksik = []

        def degisken(m):
            deger = os.environ.get(m.group(1))
            if deger is None:
                eksik.append(m.group(1))
            return glob.escape(deger or "")  # değerdeki [ ] gibi karakterler joker sayılmasın
        yol = re.sub(r"%([^%]+)%", degisken, desen)
        adaylar = [] if eksik else [a for a in glob.glob(yol) if os.path.isfile(a)]
        if adaylar:
            return max(adaylar, key=os.path.getmtime)
    return None


def uygulama_exe(u):
    """Simgesi alınacak exe: kendi eklenen girişte seçilen program, katalogda "simge" desenleri."""
    if u.get("exe"):
        return u["exe"] if os.path.isfile(u["exe"]) else None
    return simge_exe(u.get("simge", []))


def simge_cikar(exe, boyut=64):
    """Exe'nin kendi simgesini boyut×boyut PNG baytı olarak döner; olmazsa None."""
    from PIL import Image
    w = ctypes.wintypes
    u32, g32 = ctypes.WinDLL("user32"), ctypes.WinDLL("gdi32")
    u32.PrivateExtractIconsW.argtypes = [w.LPCWSTR, ctypes.c_int, ctypes.c_int, ctypes.c_int,
                                         ctypes.POINTER(w.HICON), ctypes.POINTER(w.UINT), w.UINT, w.UINT]
    u32.PrivateExtractIconsW.restype = w.UINT
    u32.DrawIconEx.argtypes = [w.HDC, ctypes.c_int, ctypes.c_int, w.HICON, ctypes.c_int, ctypes.c_int,
                               w.UINT, w.HBRUSH, w.UINT]
    u32.DestroyIcon.argtypes = [w.HICON]
    g32.CreateCompatibleDC.argtypes = [w.HDC]
    g32.CreateCompatibleDC.restype = w.HDC
    g32.CreateDIBSection.argtypes = [w.HDC, ctypes.c_void_p, w.UINT, ctypes.POINTER(ctypes.c_void_p), w.HANDLE, w.DWORD]
    g32.CreateDIBSection.restype = w.HBITMAP
    g32.SelectObject.argtypes = [w.HDC, w.HGDIOBJ]
    g32.SelectObject.restype = w.HGDIOBJ
    g32.DeleteObject.argtypes = [w.HGDIOBJ]
    g32.DeleteDC.argtypes = [w.HDC]

    hicon, kimlik = w.HICON(), w.UINT()
    if u32.PrivateExtractIconsW(exe, 0, boyut, boyut, ctypes.byref(hicon), ctypes.byref(kimlik), 1, 0) != 1 or not hicon:
        return None
    # BITMAPINFOHEADER: 40 bayt, 32 bit, negatif yükseklik = satırlar yukarıdan aşağı
    bmi = (ctypes.c_int32 * 10)(40, boyut, -boyut, 1 | (32 << 16), 0, 0, 0, 0, 0, 0)
    bitler = ctypes.c_void_p()
    hdc = g32.CreateCompatibleDC(None)
    hbm = g32.CreateDIBSection(hdc, bmi, 0, ctypes.byref(bitler), None, 0)
    try:
        if not hbm:
            return None
        eski = g32.SelectObject(hdc, hbm)
        u32.DrawIconEx(hdc, 0, 0, hicon, boyut, boyut, 0, None, 3)  # DI_NORMAL
        ham = ctypes.string_at(bitler, boyut * boyut * 4)
        g32.SelectObject(hdc, eski)
    finally:
        if hbm:
            g32.DeleteObject(hbm)
        g32.DeleteDC(hdc)
        u32.DestroyIcon(hicon)
    im = Image.frombuffer("RGBA", (boyut, boyut), ham, "raw", "BGRA", 0, 1)
    if im.getextrema()[3][1] == 0:  # alfa kanalı olmayan eski simge: hepsi saydam çıktı, opak kabul et
        im.putalpha(255)
    tampon = io.BytesIO()
    im.save(tampon, "PNG")
    return tampon.getvalue()


def simge_veri(exe, klasor=SIMGELER):
    """Arayüz için data: URL ya da None. Önbellek anahtarı yol + boyut + değişme zamanı; program güncellenince yenilenir."""
    try:
        st = os.stat(exe)
    except (OSError, TypeError, ValueError):
        return None
    ad = hashlib.sha1(f"{exe.lower()}|{st.st_size}|{int(st.st_mtime)}".encode()).hexdigest()[:16] + ".png"
    yol = os.path.join(klasor, ad)
    if not os.path.exists(yol):
        png = simge_cikar(exe)
        if not png:
            return None
        os.makedirs(klasor, exist_ok=True)
        with open(yol + ".yeni", "wb") as f:
            f.write(png)
        os.replace(yol + ".yeni", yol)
    with open(yol, "rb") as f:
        return "data:image/png;base64," + base64.b64encode(f.read()).decode("ascii")


def alan_temizle(metin):
    """Kullanıcı yazısını temiz alan adı listesine çevirir (satır/virgül/boşlukla ayrılmış)."""
    sonuc = []
    for parca in metin.replace(",", "\n").split():
        p = parca.strip().lower().split("://")[-1].split("/")[0].lstrip("*.").strip(".")
        # shortcut: Türkçe harfli (IDN) alan adları atlanır; gerekirse punycode'a çevir.
        if len(p) <= 253 and ALAN_DESENI.match(p) and p not in sonuc:
            sonuc.append(p)
    return sonuc


def kapsam(ayarlar, katalog):
    """(tum_siteler, alan_adlari). Açık uygulama yoksa ValueError."""
    acik = [u for u in uygulamalar(ayarlar, katalog) if u.get("acik")]
    if not acik:
        raise ValueError(EN_AZ_BIR)
    if any(u.get("tur") == "tarayici" for u in acik):
        return True, []
    alanlar = alan_temizle("\n".join(a for u in acik for a in u.get("alanlar", [])))
    if not alanlar:
        raise ValueError("Açık uygulamaların hiç adresi yok. Ayarlar > Kendi eklediklerin bölümünden ekle.")
    return False, alanlar


def blacklist_yaz(ayarlar, katalog, yol=BLACKLIST):
    tum, alanlar = kapsam(ayarlar, katalog)
    if tum:
        return
    os.makedirs(os.path.dirname(yol), exist_ok=True)
    with open(yol, "w", encoding="ascii", newline="\r\n") as f:
        f.write("\n".join(alanlar) + "\n")


def _bul(liste, kimlik):
    return next((x for x in liste if x["id"] == kimlik), liste[0])


def komut_uret(ayarlar, katalog, blacklist_yolu=BLACKLIST):
    """Motor argümanları (exe hariç). Ekranda gösterilen ve çalıştırılan komut buradan çıkar."""
    args = list(_bul(katalog["profiller"], ayarlar["profil"])["bayraklar"])
    dns = _bul(katalog["dns"], ayarlar["dns"])
    if dns.get("v4"):
        args += ["--dns-addr", dns["v4"], "--dns-port", str(dns["v4_port"])]
    if dns.get("v6"):
        args += ["--dnsv6-addr", dns["v6"], "--dnsv6-port", str(dns["v6_port"])]
    tum, _ = kapsam(ayarlar, katalog)
    if not tum:
        # Büyük ClientHello (Chromium/Electron tabanlı uygulamalar) iki TCP parçasına bölünür; site adı
        # (SNI) ikinci parçada kalırsa motor adı okuyamaz ve --allow-no-sni yoksa pakete hiç dokunmaz.
        # Bayrak buradan, sabit olarak eklenir; katalogdan gelemez (PROFIL_BAYRAKLARI'nda yok).
        args += ["--allow-no-sni", "--blacklist", blacklist_yolu]
    return args


def komut_metni(ayarlar, katalog):
    try:
        return "goodbyedpi.exe " + subprocess.list2cmdline(komut_uret(ayarlar, katalog))
    except ValueError as e:
        return f"(başlatılamaz: {e})"


# ---------- bağlantı testi ("En iyi ayarı bul", "Bağlantıyı sına") ----------
# Gizlilik: yalnız test_hedefleri()'nin verdiği adreslere düz bir "GET /" gider; sonuç yalnız bellekte geçti/kaldı.

TEST_YEDEK = ("discord.com", "www.roblox.com")  # tüm siteler kapsamında ya da başka hedef yoksa
TEST_UA = "Mozilla/5.0 (Windows NT 10.0; Win64; x64)"  # genel tarayıcı kimliği; KGate'e özgü bir şey gönderilmez
ZATEN = "Bu internette siteler zaten açılıyor; ayar testi anlamlı değil."
HICBIRI = "Hiçbir ayar ve DNS işe yaramadı. İnternet bağlantını kontrol et. Önceki ayara dönüldü."
IPTAL = "Test iptal edildi; önceki ayara dönüldü."
MOTOR_ACILMADI = "Motor açılamadı, ayar denenemedi. Önceki ayara dönüldü."


def baglanti_dene(host, sure=4):
    """host:443'e sertifikası doğrulanmış TLS (SNI = host) ve "GET /". Bir HTTP durum satırı gelirse True
    (hangi kod olursa olsun site açılıyor demektir). Sıfırlama, zaman aşımı, TLS/sertifika ya da DNS hatası: False."""
    if not isinstance(host, str) or len(host) > 253 or not ALAN_DESENI.match(host):
        return False  # istek satırına yalnız temiz alan adı girer
    son = time.monotonic() + sure

    def kalan():
        return max(0.05, son - time.monotonic())
    try:
        # shortcut: getaddrinfo (DNS) zaman aşımına uymaz, Windows'un kendi süresi geçerli; takılırsa iptal bir sonraki adreste işler.
        with socket.create_connection((host, 443), timeout=sure) as ham:
            ham.settimeout(kalan())
            with ssl.create_default_context().wrap_socket(ham, server_hostname=host) as s:  # doğrulama açık, kapatılmaz
                s.settimeout(kalan())
                s.sendall(f"GET / HTTP/1.1\r\nHost: {host}\r\nUser-Agent: {TEST_UA}\r\nAccept: */*\r\n"
                          "Connection: close\r\n\r\n".encode("ascii"))
                ilk = b""
                while len(ilk) < 12 and b"\n" not in ilk:
                    s.settimeout(kalan())
                    parca = s.recv(64)
                    if not parca:
                        break
                    ilk += parca
        return re.match(rb"HTTP/\d(?:\.\d)? \d{3}", ilk) is not None
    except (OSError, ValueError):  # ssl.SSLError ve socket.timeout da OSError
        return False


def test_hedefleri(ayarlar, katalog):
    """Denenecek adresler (en çok 3): açık her alan adlı uygulamanın ilk adresi; tüm siteler kapsamında
    (Her yerde ya da tarayıcı açık) ya da başka hedef yoksa TEST_YEDEK (hazır listelerden birer adres)."""
    acik = [u for u in uygulamalar(ayarlar, katalog) if u.get("acik")]
    hedefler = []
    if not any(u.get("tur") == "tarayici" for u in acik):
        for u in acik:
            for a in alan_temizle("\n".join(u.get("alanlar", [])))[:1]:
                if a not in hedefler:
                    hedefler.append(a)
    return (hedefler or list(TEST_YEDEK))[:3]


def sina(hedefler, dene, iptal, bildir):
    """Hedefleri sırayla dener; [[adres, True/False], ...] ya da iptal edildiyse None.
    Her adımda bildir(satirlar=...) çağrılır (sürmekte olan adresin sonucu None)."""
    satirlar = []
    for h in hedefler:
        if iptal():
            return None
        satirlar.append([h, None])
        bildir(satirlar=[list(x) for x in satirlar])
        satirlar[-1][1] = bool(dene(h))
        bildir(satirlar=[list(x) for x in satirlar])
    return satirlar


HIZ_ORANI = 0.8  # başka DNS'e geçmek için toplam süre en çok seçilinin %80'i olmalı (en az %20 hızlı)
HIZ_FARKI = 0.03  # ve en az 30 ms kısa: birkaç ms'lik fark ölçüm gürültüsüdür


def ayar_ara(profiller, dnsler, secili, secili_dns, acikti, hedefler, dene, uygula, iptal, bildir, hiz_olc=False,
             saat=time.monotonic):
    """En iyi ayar araması; arka plan iş parçacığında çağrılır, yönetici izni ya da ağ gerektirmeden sınanabilir.
    profiller: [(kimlik, ad)], dnsler: [(kimlik, ad, otomatik_secilebilir)] katalog sırasıyla.
    secili/secili_dns/acikti: aramadan önceki profil, DNS ve motor açık mıydı. hiz_olc: B de yapılsın mı (varsayılan
    hayır: yalnız A, adres başına tek deneme). saat: süre ölçümü (testte sahte).
    uygula(profil, dns, acik) -> bool: profili ve DNS'i seçer ve kaydeder; acik ise motoru (yeniden) başlatıp
    ~2 sn bekler, çalışıyorsa True; acik değilse motoru durdurur.
    A (çalışanı bul): önce motor kapalıyken; sonra seçili DNS ile seçili profil, ardından kalan profiller katalog
    sırasıyla. Hiçbiri olmazsa otomatik seçilebilir öbür DNS'ler, her biri aynı profil sırasıyla. İlk çalışan
    (DNS, profil) çiftinde durulur. Başarı = bütün hedefler açılıyor.
    B (hız turu, yalnız hiz_olc): bulunan DNS otomatik seçilebilirse, aynı profille A'da denenmemiş otomatik seçilebilir DNS'ler
    ölçülür (adres başına 2 deneme, kısası; toplam). En hızlısına yalnız açıkça hızlıysa geçilir (HIZ_ORANI,
    HIZ_FARKI); bir adres bile açılmayan DNS seçilmez. Kullanıcının seçtiği otomatik seçilemeyen DNS çalışıyorsa
    korunur, B yapılmaz. Bulunan çift seçili ve motor açık kalır. Diğer her sonuçta (zaten açık, hiçbiri, motor
    açılamadı, iptal, hata) önceki profil, DNS ve açık/kapalı durumu geri yüklenir.
    Dönüş: {"sonuc": bulundu|zaten|yok|motor|iptal, "metin", "profil", "dns"}."""
    ad_dns = {k: a for k, a, _ in dnsler}
    uygun = [k for k, _, oto in dnsler if oto]
    sira = [p for p in profiller if p[0] == secili] + [p for p in profiller if p[0] != secili]
    dns_sira = [secili_dns] + [k for k in uygun if k != secili_dns]

    def hiz_adimi(j):  # dns_sira[j] çalışırsa hız turunda ölçülecek DNS sayısı
        return len([d for d in uygun if d not in dns_sira[:j + 1]]) if hiz_olc and dns_sira[j] in uygun else 0
    durum = {"adim": 0, "toplam": 1 + len(sira) + hiz_adimi(0)}

    def geri(sonuc, metin):
        uygula(secili, secili_dns, acikti)
        return {"sonuc": sonuc, "metin": metin, "profil": secili, "dns": secili_dns}

    def hepsi_acik(s):
        return bool(s) and all(ok for _, ok in s)

    def adim(metin):
        durum["adim"] += 1
        durum["toplam"] = max(durum["toplam"], durum["adim"])
        bildir(metin=metin, satirlar=[], adim=durum["adim"], toplam=durum["toplam"])

    def dene_olc(profil, dns, metin):
        """Motoru bu çiftle açıp hedefleri dener. (satirlar, toplam süre sn) ya da hata sonucu (dict).
        Hız turunda açılan adres bir kez daha denenir, kısa olan sayılır: ilk denemede DNS önbelleği boş, tek ölçüm
        gürültülü. Yalnız erişim aranırken adres başına tek deneme."""
        if iptal():
            return geri("iptal", IPTAL)
        adim(metin)
        calisti = uygula(profil, dns, True)
        if iptal():
            return geri("iptal", IPTAL)
        if not calisti:
            return geri("motor", MOTOR_ACILMADI)
        sureler = []

        def olcen(h):
            bas = saat()
            ok = dene(h)
            sure = saat() - bas
            if ok and hiz_olc and not iptal():
                bas = saat()
                if dene(h):
                    sure = min(sure, saat() - bas)
            sureler.append(sure)
            return ok
        s = sina(hedefler, olcen, iptal, bildir)
        if s is None:
            return geri("iptal", IPTAL)
        return s, sum(sureler)
    try:
        bildir(metin="Önce motor kapalıyken deneniyor…", satirlar=[], adim=0, toplam=durum["toplam"])
        uygula(secili, secili_dns, False)
        s = sina(hedefler, dene, iptal, bildir)
        if s is None:
            return geri("iptal", IPTAL)
        if hepsi_acik(s):
            return geri("zaten", ZATEN)
        bulunan = None
        for j, dns in enumerate(dns_sira):
            if j:  # seçili DNS hiçbir profille olmadı: sıradaki DNS'in profilleri de adım sayısına eklenir
                durum["toplam"] = durum["adim"] + len(sira) * (len(dns_sira) - j) + hiz_adimi(j)
            for kimlik, ad in sira:
                r = dene_olc(kimlik, dns, f"{ad} · DNS {ad_dns[dns]} deneniyor…")
                if isinstance(r, dict):
                    return r
                if hepsi_acik(r[0]):
                    bulunan = (kimlik, ad, dns, r[1])
                    break
            if bulunan:
                break
        if not bulunan:
            return geri("yok", HICBIRI)
        kimlik, ad, baz, baz_sure = bulunan
        sonek = " Seçildi ve açık bırakıldı. Açık tarayıcıyı kapatıp yeniden aç."
        if not hiz_olc or baz not in uygun:  # yalnız erişim ya da kullanıcının seçtiği (otomatik seçilemeyen) DNS çalışıyor
            if baz != secili_dns:
                dns_notu = f" DNS değiştirildi: {ad_dns[secili_dns]} yerine {ad_dns[baz]} (seçili DNS bu internette çalışmadı)."
            else:
                dns_notu = f" DNS değişmedi: {ad_dns[baz]}" + (" (senin seçimin; hız turu yapılmadı)." if hiz_olc else ".")
            return {"sonuc": "bulundu", "profil": kimlik, "dns": baz, "metin": f"{ad} işe yaradı ✓{dns_notu}{sonek}"}
        # A'da bu profille denenip olmayanlar (dns_sira'da bulunandan öncekiler) yeniden ölçülmez.
        olculecek = [d for d in uygun if d not in dns_sira[:dns_sira.index(baz) + 1]]
        durum["toplam"] = durum["adim"] + len(olculecek)
        olcum = {baz: baz_sure}
        calisan = baz  # motor şu an hangi DNS ile açık
        for d in olculecek:
            r = dene_olc(kimlik, d, f"Hız ölçülüyor · DNS {ad_dns[d]}…")
            if isinstance(r, dict):
                return r
            calisan = d
            olcum[d] = r[1] if hepsi_acik(r[0]) else None  # bir adres bile açılmazsa aday değil
        en_hizli = min((d for d in olcum if olcum[d] is not None), key=olcum.get)
        secilen = baz
        if en_hizli != baz and olcum[en_hizli] <= baz_sure * HIZ_ORANI and baz_sure - olcum[en_hizli] >= HIZ_FARKI:
            secilen = en_hizli
        if secilen != calisan:
            if iptal():
                return geri("iptal", IPTAL)
            bildir(metin=f"DNS {ad_dns[secilen]} ile açılıyor…", satirlar=[])
            calisti = uygula(kimlik, secilen, True)
            if iptal():
                return geri("iptal", IPTAL)
            if not calisti:
                return geri("motor", MOTOR_ACILMADI)
        sureler = ", ".join(f"{ad_dns[d]} {round(olcum[d] * 1000)} ms" if olcum[d] is not None
                            else f"{ad_dns[d]} açılmadı" for d in [baz] + olculecek)
        if secilen == secili_dns:
            dns_notu = f" DNS değişmedi: {ad_dns[secilen]}" + (" (belirgin biçimde daha hızlısı yok)." if olculecek else ".")
        else:
            neden = "daha hızlı" if baz == secili_dns else "seçili DNS bu internette çalışmadı"
            dns_notu = f" DNS değiştirildi: {ad_dns[secili_dns]} yerine {ad_dns[secilen]} ({neden})."
        olcu = f" Ölçülen süre (adres başına en iyisi, toplam): {sureler}." if olculecek else ""
        return {"sonuc": "bulundu", "profil": kimlik, "dns": secilen,
                "metin": f"{ad} işe yaradı ✓{dns_notu}{olcu}{sonek}"}
    except Exception:
        uygula(secili, secili_dns, acikti)  # beklenmeyen hata da önceki duruma döndürür
        raise


# ---------- çalışan komut (Windows'tan okunur) ----------

def argv_ayir(satir):
    """Windows'un kendi kuralıyla komut satırını parçalar (CommandLineToArgvW)."""
    sayi = ctypes.c_int()
    f = ctypes.windll.shell32.CommandLineToArgvW
    f.restype = ctypes.POINTER(ctypes.c_wchar_p)
    p = f(ctypes.c_wchar_p(satir), ctypes.byref(sayi))
    try:
        return [p[i] for i in range(sayi.value)]
    finally:
        ctypes.windll.kernel32.LocalFree(p)


def calisan_komut_oku(pid):
    betik = ("[Console]::OutputEncoding=[Text.Encoding]::UTF8;"
             f"(Get-CimInstance Win32_Process -Filter 'ProcessId={int(pid)}').CommandLine")
    s = _calistir("powershell", "-NoProfile", "-NonInteractive", "-Command", betik)
    return s.stdout.decode("utf-8", "replace").strip()


def komut_eslesiyor(satir, args):
    return bool(satir) and argv_ayir(satir)[1:] == args


def calisan_kaydet(pid, satir, eslesti):
    os.makedirs(VERI, exist_ok=True)
    with open(CALISAN, "w", encoding="utf-8") as f:
        f.write(f"zaman: {datetime.datetime.now().isoformat(timespec='seconds')}\npid: {pid}\n"
                f"eslesiyor: {'evet' if eslesti else 'hayir'}\nkomut: {satir}\n")


def calisan_sil():
    try:
        os.remove(CALISAN)
    except FileNotFoundError:
        pass


# ---------- ayarlar ----------

def varsayilan_ayarlar(katalog, bulunan):
    return {
        "profil": katalog["profiller"][0]["id"],
        "dns": katalog["dns"][0]["id"],
        "gorunum": "sistem",
        "animasyon": True,
        "uygulamalar": [{"id": u["id"], "acik": u.get("varsayilan_acik", True)}
                        for u in katalog["uygulamalar"] if u["id"] in bulunan],
    }


KIMLIK_DESENI = re.compile(r"^[A-Za-z0-9_-]{1,40}$")


def ayar_dogrula(ayarlar, katalog):
    """Diskten gelen ayarları süzer: tanınmayan/bozuk değer varsayılana döner, listeler temizlenir.
    Ayar dosyası yükseltilmiş sürecin davranışını belirler; içeriğine güvenilmez."""
    temiz = dict(ayarlar) if isinstance(ayarlar, dict) else {}
    if temiz.get("profil") not in {p["id"] for p in katalog["profiller"]}:
        temiz.pop("profil", None)
    if temiz.get("dns") not in {d["id"] for d in katalog["dns"]}:
        temiz.pop("dns", None)
    if temiz.get("gorunum") not in ("sistem", "koyu", "acik"):
        temiz["gorunum"] = "sistem"
    temiz["animasyon"] = bool(temiz.get("animasyon", True))
    girisler = temiz.get("uygulamalar")
    if not isinstance(girisler, list):
        temiz.pop("uygulamalar", None)
        return temiz
    yeni = []
    for g in girisler:
        if not isinstance(g, dict) or not isinstance(g.get("id"), str) or not KIMLIK_DESENI.match(g["id"]):
            continue
        s = {"id": g["id"], "acik": bool(g.get("acik"))}
        if isinstance(g.get("ad"), str):
            s["ad"] = g["ad"].strip()[:60]
        if g.get("tur") in ("alan", "tarayici"):
            s["tur"] = g["tur"]
        if g.get("alanlar") is not None:
            s["alanlar"] = alan_temizle("\n".join(a for a in g["alanlar"] if isinstance(a, str))
                                        if isinstance(g["alanlar"], list) else "")
        exe = g.get("exe")
        # Ağ yolu (\\sunucu\...) kabul edilmez: yönetici süreç simge okurken o sunucuya kimlik bilgisi gönderirdi.
        if isinstance(exe, str) and not exe.startswith(("\\\\", "//")) and exe.lower().endswith(".exe") and os.path.isfile(exe):
            s["exe"] = exe
        yeni.append(s)
    temiz["uygulamalar"] = yeni
    return temiz


def ayar_yukle(katalog):
    try:
        with open(AYAR_DOSYASI, encoding="utf-8") as f:
            ayarlar = json.load(f)
    except FileNotFoundError:
        ayarlar = {}
    except (OSError, ValueError):
        # Bozuk dosyanın üstüne yazmadan önce sakla; kullanıcının eklediği girişler kaybolmasın.
        os.replace(AYAR_DOSYASI, AYAR_DOSYASI + ".bozuk")
        ayarlar = {}
    ayarlar = ayar_dogrula(ayarlar, katalog)
    ilk = "uygulamalar" not in ayarlar
    if ilk:
        ayarlar = {**varsayilan_ayarlar(katalog, bulunan_uygulamalar(katalog)), **ayarlar}
    for anahtar, deger in varsayilan_ayarlar(katalog, set()).items():
        ayarlar.setdefault(anahtar, deger)
    if not any(g["id"] == "hepsi" for g in ayarlar["uygulamalar"]):
        # Eski ayar dosyası: "Her yerde" satırı en üste eklenir; ilk kurulumda açık; eski ayarda kapsam değişmesin diye yalnız bir tarayıcı açıksa açık.
        ayarlar["uygulamalar"].insert(0, {"id": "hepsi", "acik": ilk or any(u.get("acik") and u.get("tur") == "tarayici"
                                                                 for u in uygulamalar(ayarlar, katalog))})
    return ayarlar


def ayar_kaydet(ayarlar):
    os.makedirs(VERI, exist_ok=True)
    gecici = AYAR_DOSYASI + ".yeni"
    with open(gecici, "w", encoding="utf-8") as f:
        json.dump(ayarlar, f, ensure_ascii=False, indent=2)
    os.replace(gecici, AYAR_DOSYASI)


# ---------- süreç ----------

class Calistirici:
    def __init__(self):
        self.proc = None
        self.cikti = deque(maxlen=60)
        self._okuyucu = None

    def baslat(self, exe, args):
        self.cikti.clear()
        # cwd: WinDivert.dll/.sys exe'nin yanında; stdin kapalı ki bir "tuşa bas" beklemesi takılmasın.
        self.proc = subprocess.Popen([exe] + args, cwd=os.path.dirname(exe), stdin=subprocess.DEVNULL,
                                     stdout=subprocess.PIPE, stderr=subprocess.STDOUT, creationflags=PENCERESIZ)
        self._okuyucu = threading.Thread(target=self._oku, args=(self.proc,), daemon=True)
        self._okuyucu.start()

    def _oku(self, proc):
        for satir in proc.stdout:
            self.cikti.append(satir.decode("utf-8", "replace").rstrip())

    def calisiyor(self):
        return self.proc is not None and self.proc.poll() is None

    def son_cikti(self):
        if self._okuyucu:
            self._okuyucu.join(1)
        return "\n".join(self.cikti)

    def durdur(self):
        if self.calisiyor():
            self.proc.terminate()
            try:
                self.proc.wait(5)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                self.proc.wait()
        self.proc = None
        calisan_sil()
        dns_temizle()


def dns_temizle():
    _calistir("ipconfig", "/flushdns")


def baska_calisiyor():
    # CSV çıktısında süreç adı tırnak içinde gelir; yerelleştirilmiş "bulunamadı" yazısına bakılmaz.
    cikti = _calistir("tasklist", "/FI", "IMAGENAME eq goodbyedpi.exe", "/FO", "CSV", "/NH").stdout
    return b'"goodbyedpi.exe"' in cikti.lower()


def baskasini_durdur():
    ok = _calistir("taskkill", "/IM", "goodbyedpi.exe", "/F").returncode == 0
    dns_temizle()
    return ok


# ---------- Windows açılınca başlat ----------

# Görev yükseltilmiş çalışır: gösterdiği exe ve yanındaki dosyalar (onedir: _internal) yalnız bu SID'lerce
# değiştirilebilmeli. Yol önekine (ör. "C:\Program Files") değil, her öğenin gerçek sahibine ve DACL'ine bakılır.
GUVENILIR_SID = {"BA", "SY", "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464"}  # Yöneticiler, SYSTEM, TrustedInstaller
SDDL_HAK = {"GA": 0x10000000, "GX": 0x20000000, "GW": 0x40000000, "GR": 0x80000000, "SD": 0x10000, "RC": 0x20000,
            "WD": 0x40000, "WO": 0x80000, "FA": 0x1F01FF, "FR": 0x120089, "FW": 0x120116, "FX": 0x1200A0,
            "CC": 0x1, "DC": 0x2, "LC": 0x4, "SW": 0x8, "RP": 0x10, "WP": 0x20, "DT": 0x40, "LO": 0x80, "CR": 0x100}
# Üst klasörlerde: silme/yeniden adlandırma (DELETE, alt öğeyi silme), izin ya da sahip değiştirme, genel yazma.
# Yeni klasör açma (C:\'de Authenticated Users'ta var) tek başına exe'yi değiştirtmez, sayılmaz.
UST_YAZMA = 0x10000 | 0x40 | 0x40000 | 0x80000 | 0x10000000 | 0x40000000 | 0x02000000
# Uygulama klasörü ve altındaki her şeyde ayrıca: dosyaya yazma / yeni dosya ya da klasör ekleme (DLL bırakma).
YAZMA = UST_YAZMA | 0x2 | 0x4
KURULU_DEGIL = (f"“Windows açılınca başlat” yalnız kurulu sürümde çalışır. {BASLIK}'i kurulum dosyasıyla "
                f"({AD}-Kurulum) kur ve Başlat menüsünden aç. Bu kopya yönetici olmayan programların da "
                "değiştirebildiği bir klasörde.")


def _yalniz_yonetici(sddl, tehlikeli):
    """SDDL'de sahibi güvenilir mi ve güvenilir olmayan hiçbir SID'e 'tehlikeli' haklardan biri verilmemiş mi.
    Deny satırları yok sayılır (şüphede reddeder), devralınmayan-yalnız (IO) satırlar öğenin kendisine uygulanmaz."""
    m = re.fullmatch(r"O:(.+?)D:[A-Z]*((?:\([^)]*\))*)", sddl)  # NO_ACCESS_CONTROL (boş DACL) eşleşmez
    if not m or m.group(1) not in GUVENILIR_SID:
        return False
    for ace in re.findall(r"\(([^)]*)\)", m.group(2)):
        parca = ace.split(";")
        if len(parca) < 6:
            return False
        tur, bayrak, hak, sid = parca[0], parca[1], parca[2], parca[5]
        if tur == "D" or "IO" in re.findall("..", bayrak) or sid in GUVENILIR_SID:
            continue
        if hak.lower().startswith("0x"):
            maske = int(hak, 16)
        else:
            kodlar = re.findall("..", hak)
            if any(k not in SDDL_HAK for k in kodlar):
                return False  # tanınmayan hak kodu: yazma hakkı olabilir
            maske = 0
            for k in kodlar:
                maske |= SDDL_HAK[k]  # bit birleşimi (toplam değil): aynı kod iki kez yazılsa da başka bit oluşmaz
        if maske & tehlikeli:
            return False
    return True


def korumali_konum_mu(exe):
    """exe, klasörü ve altındaki her şey ile bütün üst klasörler yalnız Yöneticiler/SYSTEM/TrustedInstaller
    tarafından değiştirilebiliyor mu. Bağlantı (junction/symlink), ağ yolu ya da okunamayan izin: False."""
    exe = os.path.abspath(exe)
    if exe.startswith("\\\\") or not os.path.isfile(exe):
        return False
    kok = os.path.dirname(exe)
    if _baglanti_mi(kok):
        return False
    try:
        for klasor, altlar, dosyalar in os.walk(kok, onerror=lambda e: (_ for _ in ()).throw(e)):
            for ad in altlar + dosyalar:
                if _tur(os.path.join(klasor, ad)) == "bag":
                    return False  # içine girilmeden önce: hedefi yazılabilir bir yer olabilir
            if not all(_yalniz_yonetici(_sddl(y), YAZMA) for y in [klasor] + [os.path.join(klasor, d) for d in dosyalar]):
                return False
    except OSError:
        return False  # okunamayan öğe: şüphede korumasız
    ust = os.path.dirname(kok)
    while True:
        if _baglanti_mi(ust) or not _yalniz_yonetici(_sddl(ust), UST_YAZMA):
            return False
        if os.path.dirname(ust) == ust:
            return True
        ust = os.path.dirname(ust)


def otomatik_komut():
    if DONMUS:
        # Görev kurulu exe'yi gösterir (1.0.0'daki ProgramData kopyası yok). Korumalı yerde olduğu otomatik_ayarla'da denetlenir.
        return sys.executable, "--tray"
    pyw = os.path.join(os.path.dirname(sys.executable), "pythonw.exe")
    betik = os.path.join(uygulama_klasoru(), "arayuz.py")
    return (pyw if os.path.exists(pyw) else sys.executable), subprocess.list2cmdline([betik, "--tray"])


def gorev_xml(komut, argumanlar, kullanici):
    # XML: düz "schtasks /SC ONLOGON" görevi pilde başlamaz ve 72 saatte durdurulur; burada ikisi de kapalı.
    k, a, u = escape(komut), escape(argumanlar), escape(kullanici)
    return f"""<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{u}</UserId></LogonTrigger></Triggers>
  <Principals><Principal id="Author"><UserId>{u}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>HighestAvailable</RunLevel></Principal></Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Enabled>true</Enabled>
  </Settings>
  <Actions Context="Author"><Exec><Command>{k}</Command><Arguments>{a}</Arguments></Exec></Actions>
</Task>
"""


def gorev_oku(metin):
    """schtasks /Query /XML çıktısından (komut, argümanlar); tek bir Exec yoksa None."""
    metin = re.sub(r"^\s*<\?xml[^>]*\?>", "", metin)  # bildirim "UTF-16" der ama çıktı OEM kod sayfasında gelir
    try:
        kok = ET.fromstring(metin)
    except ET.ParseError:
        return None
    ns = {"t": "http://schemas.microsoft.com/windows/2004/02/mit/task"}
    eylemler = kok.findall("t:Actions/*", ns)
    if len(eylemler) != 1 or eylemler[0].tag != "{%s}Exec" % ns["t"]:
        return None
    return ((eylemler[0].findtext("t:Command", "", ns) or "").strip().strip('"'),
            (eylemler[0].findtext("t:Arguments", "", ns) or "").strip())


def gorev_hedefi():
    """Kurulu KGate görevinin (komut, argümanlar); görev yoksa None, var ama çözümlenemiyorsa ("", "")."""
    s = _calistir("schtasks", "/Query", "/TN", AD, "/XML")
    if s.returncode != 0:
        return None
    return gorev_oku(s.stdout.decode("oem", "replace")) or ("", "")


def _ayni_yol(a, b):
    return os.path.normcase(os.path.abspath(a)) == os.path.normcase(os.path.abspath(b))


def otomatik_durum():
    """Görev var ve tam olarak bu exe'yi (--tray ile) gösteriyor ve exe yerinde mi. Yalnız görevin varlığı yetmez:
    1.0.0'dan kalan ya da başka bir yolu gösteren görev "kapalı" sayılır; anahtar açılınca görev bu exe'ye kurulur."""
    hedef = gorev_hedefi()
    if not hedef or not hedef[0]:
        return False
    komut, argumanlar = otomatik_komut()
    return _ayni_yol(hedef[0], komut) and hedef[1] == argumanlar and os.path.isfile(hedef[0])


def eski_gorev_tasi(eski):
    """1.0.0'dan yükseltme: görev ProgramData'daki eski exe kopyasını gösteriyorsa çalışan (kurulu) exe'ye yeniden
    kurulur; çalışan exe korumalı yerde değilse ya da kurulamazsa görev silinir. Kopyayı sonra agac_temizle siler.
    Görev var ama çözümlenemiyorsa da silinir: eski kopyayı gösteriyor olabilir ve kopya birazdan silinir.
    Dönüş: None (görev yok ya da eski kopyayı göstermiyor), "tasindi" ya da "silindi"."""
    hedef = gorev_hedefi()
    if not hedef:
        return None
    if not hedef[0]:
        otomatik_ayarla(False)
        return "silindi"
    if not _ayni_yol(hedef[0], eski):
        return None
    try:
        if otomatik_ayarla(True):
            return "tasindi"
    except (MotorHatasi, OSError):
        pass
    otomatik_ayarla(False)  # silinecek bir dosyayı gösteren yükseltilmiş görev bırakılmaz
    return "silindi"


def otomatik_ayarla(ac):
    if not ac:
        return _calistir("schtasks", "/Delete", "/TN", AD, "/F").returncode == 0
    komut, argumanlar = otomatik_komut()
    if DONMUS and not korumali_konum_mu(komut):
        raise MotorHatasi(KURULU_DEGIL)  # yükseltilmiş görev, yönetici olmayanın değiştirebildiği exe'yi göstermez
    kullanici = f'{os.environ.get("USERDOMAIN", "")}\\{os.environ.get("USERNAME", "")}'
    os.makedirs(VERI, exist_ok=True)
    yol = os.path.join(VERI, "gorev.xml")
    metin = gorev_xml(komut, argumanlar, kullanici)
    with open(yol, "w", encoding="utf-16") as f:
        f.write(metin)
    try:
        return _calistir("schtasks", "/Create", "/TN", AD, "/XML", yol, "/F").returncode == 0
    finally:
        os.remove(yol)
