"""KGate çekirdeği: arayüz içermeyen mantık (komut, ayar, motor, süreç, otomatik başlatma)."""
import base64
import ctypes
import ctypes.wintypes
import datetime
import glob
import hashlib
import io
import json
import os
import re
import shutil
import subprocess
import sys
import threading
from collections import deque
from xml.sax.saxutils import escape

AD = "KGate"        # ASCII kimlik: exe adı, ProgramData klasörü, görev adı, olay adı
BASLIK = "KGate"    # ekranda görünen ad

GELISTIRME = "--yonetici-yok" in sys.argv  # geliştirme: yönetici izni yok, ayrı veri klasörü, ayrı tek-kopya olayı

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
    """Uygulamayla gelen dosyaların kökü: derlenmişte geçici açılım klasörü, değilse proje klasörü."""
    return sys._MEIPASS if DONMUS else uygulama_klasoru()


def katalog_yukle():
    # Exe'nin yanındaki katalog.json önce gelir; kullanıcı derlemeden düzenleyebilsin.
    for kok in dict.fromkeys((uygulama_klasoru(), paket_klasoru())):
        yol = os.path.join(kok, "katalog.json")
        if os.path.exists(yol):
            with open(yol, encoding="utf-8") as f:
                return json.load(f)
    raise FileNotFoundError("katalog.json bulunamadı")


def _calistir(*komut):
    return subprocess.run(komut, capture_output=True, creationflags=PENCERESIZ)


def windows_64bit():
    mimari = os.environ.get("PROCESSOR_ARCHITEW6432") or os.environ.get("PROCESSOR_ARCHITECTURE", "")
    return mimari.upper() == "AMD64"


# ---------- motor (GoodbyeDPI + WinDivert) ----------

def _sha256(yol):
    with open(yol, "rb") as f:
        return hashlib.sha256(f.read()).hexdigest()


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
            raise MotorHatasi(f"Motor dosyası güncellenemedi ({ad} kullanımda). Çalışan engel aşma "
                              "programını durdurup uygulamayı yeniden aç; olmazsa bilgisayarı yeniden başlat.") from e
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
        if len(p) >= 2 and p.isascii() and p not in sonuc:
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
        args += ["--blacklist", blacklist_yolu]
    return args


def komut_metni(ayarlar, katalog):
    try:
        return "goodbyedpi.exe " + subprocess.list2cmdline(komut_uret(ayarlar, katalog))
    except ValueError as e:
        return f"(başlatılamaz: {e})"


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
    if "uygulamalar" not in ayarlar:
        ayarlar = {**varsayilan_ayarlar(katalog, bulunan_uygulamalar(katalog)), **ayarlar}
    for anahtar, deger in varsayilan_ayarlar(katalog, set()).items():
        ayarlar.setdefault(anahtar, deger)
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

def otomatik_komut():
    if DONMUS:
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


def otomatik_durum():
    return _calistir("schtasks", "/Query", "/TN", AD).returncode == 0


def otomatik_ayarla(ac):
    if not ac:
        return _calistir("schtasks", "/Delete", "/TN", AD, "/F").returncode == 0
    kullanici = f'{os.environ.get("USERDOMAIN", "")}\\{os.environ.get("USERNAME", "")}'
    os.makedirs(VERI, exist_ok=True)
    yol = os.path.join(VERI, "gorev.xml")
    with open(yol, "w", encoding="utf-16") as f:
        f.write(gorev_xml(*otomatik_komut(), kullanici))
    try:
        return _calistir("schtasks", "/Create", "/TN", AD, "/XML", yol, "/F").returncode == 0
    finally:
        os.remove(yol)
