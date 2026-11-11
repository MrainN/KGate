"""GoodbyeDPI Arayüz çekirdeği: arayüz içermeyen mantık (komut, ayar, süreç, otomatik başlatma)."""
import glob
import json
import os
import subprocess
import sys
import threading
from collections import deque
from xml.sax.saxutils import escape

AD = "GoodbyeDPI-Arayuz"
# ASCII yol: goodbyedpi'ın Türkçe harfli yolları açabildiği denenmedi, risk alınmıyor.
VERI = os.path.join(os.environ.get("ProgramData", r"C:\ProgramData"), AD)
AYAR_DOSYASI = os.path.join(VERI, "ayarlar.json")
BLACKLIST = os.path.join(VERI, "blacklist.txt")
PENCERESIZ = getattr(subprocess, "CREATE_NO_WINDOW", 0)
DONMUS = getattr(sys, "frozen", False)
EN_AZ_BIR = "Listeden en az bir uygulama aç."


def uygulama_klasoru():
    return os.path.dirname(sys.executable if DONMUS else os.path.abspath(__file__))


def katalog_yukle():
    # Exe'nin yanındaki katalog.json önce gelir; kullanıcı derlemeden düzenleyebilsin.
    adaylar = [os.path.join(uygulama_klasoru(), "katalog.json")]
    if DONMUS:
        adaylar.append(os.path.join(sys._MEIPASS, "katalog.json"))
    for yol in adaylar:
        if os.path.exists(yol):
            with open(yol, encoding="utf-8") as f:
                return json.load(f)
    raise FileNotFoundError("katalog.json bulunamadı")


def _calistir(*komut):
    return subprocess.run(komut, capture_output=True, creationflags=PENCERESIZ)


# ---------- uygulamalar ve alan adları ----------

def bulunan_uygulamalar(katalog):
    return {u["id"] for u in katalog["uygulamalar"]
            if any(os.path.exists(os.path.expandvars(y)) for y in u.get("bul", []))}


def uygulamalar(ayarlar, katalog):
    """Ayardaki giriş + katalogdaki bilgi (ad, tür, alan adları) birleşik liste."""
    kat = {u["id"]: u for u in katalog["uygulamalar"]}
    return [{**kat.get(g["id"], {}), **g} for g in ayarlar["uygulamalar"]]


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
        raise ValueError("Açık uygulamaların hiç alan adı yok. Gelişmiş bölümünden ekle.")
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
    """GoodbyeDPI argümanları (exe hariç). Ekranda gösterilen ve çalıştırılan komut buradan çıkar."""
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


# ---------- ayarlar ----------

def varsayilan_ayarlar(katalog, bulunan, exe=None):
    return {
        "exe": exe,
        "profil": katalog["profiller"][0]["id"],
        "dns": katalog["dns"][0]["id"],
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
    ayarlar.setdefault("profil", katalog["profiller"][0]["id"])
    ayarlar.setdefault("dns", katalog["dns"][0]["id"])
    if not (ayarlar.get("exe") and os.path.exists(ayarlar["exe"])):
        ayarlar["exe"] = goodbyedpi_bul()
    return ayarlar


def ayar_kaydet(ayarlar):
    os.makedirs(VERI, exist_ok=True)
    gecici = AYAR_DOSYASI + ".yeni"
    with open(gecici, "w", encoding="utf-8") as f:
        json.dump(ayarlar, f, ensure_ascii=False, indent=2)
    os.replace(gecici, AYAR_DOSYASI)


# ---------- goodbyedpi.exe bulma ----------

def klasorden_exe(klasor):
    for yol in (os.path.join(klasor, "x86_64", "goodbyedpi.exe"), os.path.join(klasor, "goodbyedpi.exe")):
        if os.path.isfile(yol):
            return yol
    return None


def goodbyedpi_bul():
    ev = os.environ.get("USERPROFILE", os.path.expanduser("~"))
    # Önce exe'nin yanı: paylaşım paketindeki kopya kullanılsın.
    # shortcut: OneDrive'a yönlendirilmiş Masaüstü aranmaz, şikâyet gelirse SHGetKnownFolderPath kullan.
    for kok in [uygulama_klasoru()] + [os.path.join(ev, d) for d in ("Desktop", "Downloads", "Documents")]:
        bulunan = sorted(glob.glob(os.path.join(glob.escape(kok), "*goodbyedpi*", "x86_64", "goodbyedpi.exe")),
                         reverse=True) or [klasorden_exe(kok)]
        if bulunan[0]:
            return bulunan[0]
    return None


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
