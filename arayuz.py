"""KGate: pencere (pywebview + Edge WebView2) ve tepsi simgesi (pystray).

Mantık cekirdek.py'de, görünüm ui/ klasöründe (HTML/CSS/JS). Bu dosya ikisini bağlar:
- JS, window.pywebview.api.* ile Api sınıfını çağırır; her çağrı yeni durumu döner.
- Arka planda olan değişiklikleri (bekçi, tepsi, zamanlayıcı) Python, itici iş parçacığıyla evaluate_js üzerinden gönderir.
- Bütün durum değişiklikleri tek kilitten (self.kilit) geçer. JS tarafında yoklama yoktur.
"""
import ctypes
import json
import os
import subprocess
import sys
import threading
import time
import winreg

import pystray
import webview
from PIL import Image, ImageDraw

import cekirdek as c

OLAY_ADI = f"Local\\{c.AD}-tek-kopya" + ("-dev" if c.GELISTIRME else "")
TURUNCU, KOMUR = "#F97316", "#1F2328"
# ui/stil.css içindeki --zemin ve --yazi ile aynı: sayfa yüklenmeden beyaz parlama olmasın, başlık çubuğu zeminle birleşsin.
ZEMIN = {True: "#17191C", False: "#FBF6EE"}
YAZI = {True: "#ECEDEF", False: "#2A2D32"}
GEN, BOY = 780, 500  # pencerenin dış boyutu (mantıksal piksel; iç alan ≈ 764×461); ui/stil.css buna göre
WEBVIEW2 = "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"  # Microsoft'un belgelediği WebView2 Runtime kimliği
NOT_DEGISTI = "Değişiklik uygulandı. Açık tarayıcı ve uygulamaları kapatıp yeniden aç."
TEST_SURUYOR = {True: "Ayar testi sürüyor. Bitmesini bekle ya da Ayarlar'daki İptal'e bas.",
                False: "Bağlantı sınanıyor, birkaç saniye bekle."}

k32 = ctypes.WinDLL("kernel32", use_last_error=True)
k32.CreateEventW.restype = ctypes.c_void_p
k32.CreateEventW.argtypes = [ctypes.c_void_p, ctypes.c_bool, ctypes.c_bool, ctypes.c_wchar_p]
k32.SetEvent.argtypes = [ctypes.c_void_p]
k32.WaitForSingleObject.argtypes = [ctypes.c_void_p, ctypes.c_uint32]


# ---------- tepsi simgesi çizimi (Pillow, 4 kat büyük çizilip küçültülür) ----------

def guc_simge(boyut, renk):
    n = boyut * 4
    im = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    r, w, m = n * 0.34, int(n * 0.085), n / 2
    d.arc((m - r, m - r, m + r, m + r), start=-55, end=235, fill=renk, width=w)
    ust, alt = m - r - w * 0.4, m - r * 0.1
    d.line((m, ust, m, alt), fill=renk, width=w)
    for y in (ust, alt):
        d.ellipse((m - w / 2, y - w / 2, m + w / 2, y + w / 2), fill=renk)
    return im.resize((boyut, boyut), Image.LANCZOS)


def simge_resmi(boyut, acik):
    """Tepsi simgesi ve .ico: açıkken turuncu, kapalıyken gri daire."""
    n = boyut * 4
    im = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    ImageDraw.Draw(im).ellipse((0, 0, n - 1, n - 1), fill=TURUNCU if acik else "#5A606B")
    g = guc_simge(int(n * 0.62), KOMUR if acik else "#FFFFFF")
    im.alpha_composite(g, ((n - g.width) // 2, (n - g.height) // 2))
    return im.resize((boyut, boyut), Image.LANCZOS)


# ---------- Windows yardımcıları ----------

yonetici_mi = c.yonetici_mi


def mesaj(metin):
    ctypes.windll.user32.MessageBoxW(None, metin, c.BASLIK, 0x40)


def yukselt():
    if c.DONMUS:
        exe, params = sys.executable, sys.argv[1:]
    else:
        pyw = os.path.join(os.path.dirname(sys.executable), "pythonw.exe")
        exe, params = (pyw if os.path.exists(pyw) else sys.executable), [os.path.abspath(__file__)] + sys.argv[1:]
    sonuc = ctypes.windll.shell32.ShellExecuteW(None, "runas", exe, subprocess.list2cmdline(params), None, 1)
    if sonuc <= 32:
        mesaj("Yönetici izni verilmedi. Uygulamayı yeniden açıp 'Evet'e bas.")


def tek_kopya():
    """Adlı olay nesnesi: zaten varsa çalışan kopyaya 'öne gel' sinyali verip None döner."""
    olay = k32.CreateEventW(None, False, False, OLAY_ADI)
    if ctypes.get_last_error() == 183:  # ERROR_ALREADY_EXISTS
        k32.SetEvent(olay)
        return None
    return olay


def webview2_var():
    for kok, yol in ((winreg.HKEY_LOCAL_MACHINE, rf"SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{WEBVIEW2}"),
                     (winreg.HKEY_CURRENT_USER, rf"SOFTWARE\Microsoft\EdgeUpdate\Clients\{WEBVIEW2}")):
        try:
            with winreg.OpenKey(kok, yol) as k:
                if winreg.QueryValueEx(k, "pv")[0] not in ("", "0.0.0.0"):
                    return True
        except OSError:
            pass
    return False


def sistem_koyu():
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize") as k:
            return winreg.QueryValueEx(k, "AppsUseLightTheme")[0] == 0
    except OSError:
        return False


def sayfa():
    """ui/index.html; CSS ve JS içine gömülür (yerel sunucu yok, ağ yok)."""
    kok = os.path.join(c.paket_klasoru(), "ui")

    def oku(ad):
        with open(os.path.join(kok, ad), encoding="utf-8") as f:
            return f.read()
    html = oku("index.html")
    for etiket, ad, kap in (('<link rel="stylesheet" href="stil.css">', "stil.css", "style"),
                            ('<script src="uygulama.js"></script>', "uygulama.js", "script")):
        if html.count(etiket) != 1:
            raise RuntimeError(f"ui/index.html içinde {etiket} bir kez olmalı")
        html = html.replace(etiket, f"<{kap}>{oku(ad)}</{kap}>")
    return html


def renk_ref(hex_renk):
    """#RRGGBB → Windows COLORREF (0x00BBGGRR)."""
    r, g, b = (int(hex_renk[i:i + 2], 16) for i in (1, 3, 5))
    return r | (g << 8) | (b << 16)


class Api:
    """JS'in çağırdığı yüzey (window.pywebview.api.*). Yalnız metot var: pywebview açık özellikleri de dışa açar."""

    def __init__(self, u):
        self._u = u

    def hazir(self):
        return self._u.durum()

    def ac_kapa(self):
        return self._u.ac_kapa()

    def dns_sec(self, kimlik):
        return self._u.dns_sec(kimlik)

    def profil_sec(self, kimlik):
        return self._u.profil_sec(kimlik)

    def calisana_don(self):
        return self._u.calisana_don()

    def uyg_degis(self, kimlik, acik):
        return self._u.uyg_degis(kimlik, acik)

    def uyg_kaldir(self, kimlik):
        return self._u.uyg_kaldir(kimlik)

    def uyg_ekle_katalog(self, kimlik):
        return self._u.uyg_ekle_katalog(kimlik)

    def uyg_ekle_ozel(self, ad, tarayici, alanlar, exe):
        return self._u.uyg_ekle_ozel(ad, tarayici, alanlar, exe)

    def exe_sec(self):
        return self._u.exe_sec()

    def alanlari_kaydet(self, kimlik, metin):
        return self._u.alanlari_kaydet(kimlik, metin)

    def otomatik(self, ac):
        return self._u.otomatik(ac)

    def animasyon(self, ac):
        return self._u.ayar_yaz("animasyon", bool(ac))

    def gorunum(self, deger):
        return self._u.ayar_yaz("gorunum", deger if deger in ("sistem", "koyu", "acik") else "sistem")

    def tema(self, koyu):
        self._u.baslik_cubugu(bool(koyu))

    def baskasini_durdur(self):
        return self._u.baskasini_durdur()

    def hata_kapat(self):
        return self._u.hata_kapat()

    def lisanslar(self):
        return c.lisanslar()

    def test_bul(self, hiz_olc=False):
        return self._u.test_basla(tam=True, hiz_olc=bool(hiz_olc))

    def test_sina(self):
        return self._u.test_basla(tam=False)

    def test_iptal(self):
        return self._u.test_iptal()


class Uygulama:
    def __init__(self, olay, tepside):
        self.olay, self.tepside = olay, tepside
        self.kilit = threading.RLock()          # bütün durum değişiklikleri bundan geçer
        self.pencere_kilidi = threading.Lock()  # pencere kapatılırken üstüne çağrı yapılmasın
        self.itme = threading.Event()           # "yeni durumu JS'e gönder" işareti
        self.katalog = c.katalog_yukle()
        self.ayarlar = c.ayar_yukle(self.katalog)
        self.calis = c.Calistirici()
        self.durum_ = "kapali"
        self.baslatma_no = self.sira = 0
        self.hata = self.not_ = self.calisan = None
        self.baska = self.otomatik_acik = self.bildirildi = self.kapandi = self.bitti = False
        self.gorunur = not tepside
        self.simgeler = {}  # uygulama kimliği → data: URL ya da None
        self.hwnd = None
        # Bağlantı testi: tam = "En iyi ayarı bul", değilse ana ekrandaki "Bağlantıyı sına". Sonuç yalnız bellekte.
        self.test = {"suruyor": False, "tam": False, "metin": "", "hostlar": [], "sonuc": None, "adim": 0, "toplam": 0}
        self.iptal = threading.Event()

    # ---------- başlangıç ----------

    def calistir(self):
        koyu = {"koyu": True, "acik": False}.get(self.ayarlar["gorunum"], sistem_koyu())
        self.pencere = webview.create_window(
            c.BASLIK, html=sayfa(), js_api=Api(self), width=GEN, height=BOY, resizable=False,
            hidden=self.tepside, background_color=ZEMIN[koyu], text_select=False, zoomable=False)
        self.pencere.events.closing += self.kapaniyor
        self.pencere.events.shown += self.gosterildi
        self.pencere.events.minimized += lambda: self.gorunurluk(False)
        self.pencere.events.restored += lambda: self.gorunurluk(True)
        self.tepsi = pystray.Icon(c.AD, simge_resmi(64, False), c.BASLIK, menu=self.tepsi_menu())
        self.tepsi.run_detached()
        threading.Thread(target=self.itici, daemon=True).start()
        threading.Thread(target=self.ilk_isler, daemon=True).start()
        threading.Thread(target=self.bekci, daemon=True).start()
        # Sayfa gömülü HTML; dosya ve ağ erişimine gerek yok. İndirme ve file:// kapalı,
        # geliştirici araçları ve uzak hata ayıklama zaten debug=False ile kapalı.
        webview.settings["ALLOW_FILE_URLS"] = False
        webview.settings["ALLOW_DOWNLOADS"] = False
        webview.settings["REMOTE_DEBUGGING_PORT"] = None
        # WebView2'nin korumalı alt süreçleri veri klasörüne yazmak zorunda; kilitli ProgramData'da pencere boş kalıyor.
        # Bu yüzden tarayıcı verisi kullanıcının kendi LOCALAPPDATA'sında durur (motor ve ayarlar orada değil).
        webview.start(storage_path=os.path.join(os.environ.get("LOCALAPPDATA", c.VERI), os.path.basename(c.VERI), "webview"))
        self.bitti = True

    def ilk_isler(self):
        """Yavaş açılış işleri pencereyi bekletmesin."""
        with self.kilit:
            try:
                c.motor_hazirla()
            except c.MotorHatasi as e:
                self.hata = {"metin": str(e), "cikti": ""}
            self.baska = c.baska_calisiyor()
            if self.tepside and not self.baska and not self.hata:
                self.baslat()
        self.otomatik_acik = c.otomatik_durum()
        self.it()
        self.simgeleri_yukle()

    def simgeleri_yukle(self):
        with self.kilit:
            adaylar = {u["id"]: u for u in self.katalog["uygulamalar"]}
            adaylar.update({u["id"]: u for u in self.ayarlar["uygulamalar"] if u.get("exe")})
        yeni = {}
        for kimlik, u in adaylar.items():
            if kimlik not in self.simgeler:
                try:
                    yeni[kimlik] = c.simge_veri(c.uygulama_exe(u))
                except OSError:
                    yeni[kimlik] = None
        with self.kilit:
            self.simgeler.update(yeni)
        self.it()

    # ---------- JS'e durum ----------

    def durum(self):
        with self.kilit:
            self.sira += 1
            liste = c.uygulamalar(self.ayarlar, self.katalog)
            try:
                tum, _ = c.kapsam(self.ayarlar, self.katalog)
                kapsam = {"tamam": True, "tum": tum,
                          "metin": "Tüm sitelere uygulanıyor" if tum else "Yalnız açık uygulamalara uygulanıyor"}
            except ValueError as e:
                kapsam = {"tamam": False, "tum": False, "metin": str(e)}
            var = {u["id"] for u in liste}
            return {
                "sira": self.sira, "durum": self.durum_, "hata": self.hata, "baska": self.baska, "not": self.not_,
                "gorunur": self.gorunur, "animasyon": self.ayarlar["animasyon"], "gorunum": self.ayarlar["gorunum"],
                "otomatik": self.otomatik_acik, "komut": c.komut_metni(self.ayarlar, self.katalog),
                "calisan": self.calisan or {"metin": "Motor kapalı." if self.durum_ == "kapali" else "Okunuyor…",
                                            "ok": None, "satir": ""},
                "kapsam": kapsam,
                "acik_sayisi": sum(1 for u in liste if u.get("acik")),
                "uygulamalar": [{"id": u["id"], "ad": u.get("ad", u["id"]), "tur": u.get("tur", "alan"),
                                 "acik": bool(u.get("acik")), "ozel": u["id"].startswith("ozel-"),
                                 "adres": len(u.get("alanlar", [])), "simge": self.simgeler.get(u["id"])}
                                for u in liste],
                "eksik": [{"id": u["id"], "ad": u["ad"], "simge": self.simgeler.get(u["id"])}
                          for u in self.katalog["uygulamalar"] if u["id"] not in var],
                "ozel_alanlar": [{"id": u["id"], "ad": u["ad"], "alanlar": u.get("alanlar", [])}
                                 for u in self.ayarlar["uygulamalar"]
                                 if u["id"].startswith("ozel-") and u.get("tur") == "alan"],
                "dns": [{"id": d["id"], "ad": d["ad"], "aciklama": d["aciklama"]} for d in self.katalog["dns"]],
                "dns_secili": self.ayarlar["dns"],
                "profiller": [{"id": p["id"], "ad": p["ad"]} for p in self.katalog["profiller"]],
                "profil": self.ayarlar["profil"],
                "test": {**self.test, "hostlar": [list(x) for x in self.test["hostlar"]]},
                "surum": c.SURUM,
            }

    def it(self):
        self.itme.set()

    def itici(self):
        """Tek gönderici: bekçi ve tepsi iş parçacıkları pencereyi beklemesin; arka arkaya gelenler birleşir."""
        while True:
            self.itme.wait()
            self.itme.clear()
            js = f"window.kg && kg.durum({json.dumps(self.durum(), ensure_ascii=False)})"
            with self.pencere_kilidi:
                if self.kapandi:
                    return
                try:
                    self.pencere.evaluate_js(js)
                except Exception:
                    pass  # sayfa yenileniyor ya da kapanıyor; bir sonraki gönderim düzeltir

    # ---------- durum ----------

    def durum_ayarla(self, durum):
        self.durum_ = durum
        if durum != "acik":
            self.calisan = None
            if not self.test["suruyor"] and not self.test["tam"]:
                self.test["sonuc"] = None  # "Bağlantıyı sına" sonucu yalnız o açık oturum için geçerli
        self.tepsi.icon = simge_resmi(64, durum != "kapali")
        self.tepsi.title = f"{c.BASLIK} — {'Açık' if durum == 'acik' else 'Kapalı' if durum == 'kapali' else 'Başlatılıyor'}"
        self.tepsi.update_menu()

    def ayar_degisti(self, yeniden_baslat=True):
        """Tek ayar kaynağı: her değişiklik kaydedilir; çalışıyorsa yeni komutla yeniden başlar."""
        c.ayar_kaydet(self.ayarlar)
        self.tepsi.update_menu()
        if yeniden_baslat and self.durum_ != "kapali":
            self.calis.durdur()
            self.durum_ = "kapali"
            if self.baslat():
                self.not_ = {"metin": NOT_DEGISTI, "no": time.time()}

    def degistir(self, islem, yeniden_baslat=True):
        """Ayarı değiştir (islem False dönerse değişiklik yok), kaydet, gerekiyorsa yeniden başlat; yeni durumu dön."""
        with self.kilit:
            if not self.test_engeli() and islem() is not False:
                self.ayar_degisti(yeniden_baslat)
            return self.durum()

    def baslat(self):
        """Kilit tutulurken çağrılır."""
        self.hata = None
        if c.baska_calisiyor():
            self.baska = True
            self.durum_ayarla("kapali")  # yeniden başlatma buradan dönerse ekran "Açık" kalmasın
            threading.Thread(target=self.goster, daemon=True).start()
            return False
        try:
            exe = c.motor_hazirla()
            args = c.komut_uret(self.ayarlar, self.katalog)
            c.blacklist_yaz(self.ayarlar, self.katalog)
            self.calis.baslat(exe, args)
        except (ValueError, c.MotorHatasi) as e:
            self.hata = {"metin": str(e), "cikti": ""}
            self.durum_ayarla("kapali")
            return False
        except OSError as e:
            self.hata = {"metin": "Motor açılamadı. Uygulamayı yönetici izniyle açtığından emin ol.", "cikti": str(e)}
            self.durum_ayarla("kapali")
            return False
        self.baslatma_no += 1
        no, proc = self.baslatma_no, self.calis.proc
        self.durum_ayarla("basliyor")
        threading.Timer(1.0, self.onayla, (no,)).start()
        # ~1,5 sn sonra gerçek komut satırını Windows'tan oku (PowerShell yavaş; arka planda).
        threading.Timer(1.5, self.calisan_oku, (no, proc, args)).start()
        return True

    def onayla(self, no):
        with self.kilit:
            if no == self.baslatma_no and self.durum_ == "basliyor" and self.calis.calisiyor():
                self.durum_ayarla("acik")
        self.it()

    def calisan_oku(self, no, proc, args):
        satir = c.calisan_komut_oku(proc.pid)
        with self.kilit:
            if no != self.baslatma_no or self.calis.proc is not proc or not self.calis.calisiyor():
                return
            eslesti = c.komut_eslesiyor(satir, args)
            c.calisan_kaydet(proc.pid, satir, eslesti)
            self.calisan = {"ok": eslesti, "satir": satir or "(boş)",
                            "metin": f"✓ Üretilen komutla aynı (PID {proc.pid})" if eslesti else
                                     f"✗ Üretilen komuttan farklı ya da okunamadı (PID {proc.pid})"}
        self.it()

    def bekci(self):
        """Saniyede bir: ikinci kopya 'öne gel' dedi mi, motor kendiliğinden kapandı mı. Pencere gizliyken de çalışır."""
        while not self.bitti:
            try:
                if k32.WaitForSingleObject(self.olay, 1000) == 0:
                    self.goster()
                degisti = False
                with self.kilit:
                    if self.durum_ != "kapali" and not self.calis.calisiyor():
                        cikti = self.calis.son_cikti()
                        self.calis.durdur()  # proc temizlenir, calisan.txt silinir
                        self.durum_ayarla("kapali")
                        ipucu = "" if yonetici_mi() else " Yönetici izni yok: uygulamayı kapatıp yeniden aç, 'Evet'e bas."
                        self.hata = {"metin": "Motor kendiliğinden kapandı." + ipucu, "cikti": cikti or "(çıktı yok)"}
                        degisti = True
                if degisti:
                    self.it()
            except Exception:
                time.sleep(1)  # bir hata döngüyü öldürmesin

    # ---------- eylemler (Api ve tepsiden) ----------

    def ac_kapa(self):
        with self.kilit:
            if self.test_engeli():
                pass
            elif self.durum_ != "kapali":
                self.calis.durdur()
                self.durum_ayarla("kapali")
            else:
                self.baslat()
            return self.durum()

    def dns_sec(self, kimlik):
        def islem():
            if self.ayarlar["dns"] == kimlik or not any(d["id"] == kimlik for d in self.katalog["dns"]):
                return False
            self.ayarlar["dns"] = kimlik
        return self.degistir(islem)

    def profil_sec(self, kimlik):
        def islem():
            if self.ayarlar["profil"] == kimlik or not any(p["id"] == kimlik for p in self.katalog["profiller"]):
                return False
            self.ayarlar["profil"] = kimlik
        return self.degistir(islem)

    def calisana_don(self):
        def islem():
            self.ayarlar["profil"] = self.katalog["profiller"][0]["id"]
            self.ayarlar["dns"] = self.katalog["dns"][0]["id"]
        return self.degistir(islem)

    def _giris(self, kimlik):
        return next((u for u in self.ayarlar["uygulamalar"] if u["id"] == kimlik), None)

    def uyg_degis(self, kimlik, acik):
        def islem():
            u = self._giris(kimlik)
            if u is None or bool(u.get("acik")) == bool(acik):
                return False
            u["acik"] = bool(acik)
        return self.degistir(islem)

    def uyg_kaldir(self, kimlik):
        def islem():
            u = self._giris(kimlik)
            if u is None or kimlik == "hepsi":  # "Her yerde" satırı sabit
                return False
            self.ayarlar["uygulamalar"].remove(u)
        return self.degistir(islem)

    def uyg_ekle_katalog(self, kimlik):
        def islem():
            if self._giris(kimlik) or not any(u["id"] == kimlik for u in self.katalog["uygulamalar"]):
                return False
            self.ayarlar["uygulamalar"].append({"id": kimlik, "acik": True})
        return self.degistir(islem)

    def uyg_ekle_ozel(self, ad, tarayici, alanlar, exe):
        ad, liste = str(ad or "").strip()[:60], c.alan_temizle(str(alanlar or ""))
        if not ad:
            return {"uyari": "Bir ad yaz."}
        if not tarayici and not liste:
            return {"uyari": "En az bir adres yaz ya da tarayıcı olarak işaretle."}
        exe = exe if isinstance(exe, str) and exe.lower().endswith(".exe") and os.path.isfile(exe) else None
        giris = {"id": f"ozel-{int(time.time() * 1000)}", "ad": ad, "tur": "tarayici" if tarayici else "alan",
                 "alanlar": liste, "acik": True}
        if exe:
            giris["exe"] = exe
        sonuc = self.degistir(lambda: self.ayarlar["uygulamalar"].append(giris))
        if exe:
            threading.Thread(target=self.simgeleri_yukle, daemon=True).start()
        return sonuc

    def exe_sec(self):
        secim = self.pencere.create_file_dialog(webview.FileDialog.OPEN, file_types=("Programlar (*.exe)",))
        if not secim:
            return None
        yol = secim[0] if isinstance(secim, (list, tuple)) else secim
        return {"yol": yol, "ad": os.path.basename(yol), "simge": c.simge_veri(yol)}

    def alanlari_kaydet(self, kimlik, metin):
        def islem():
            u = self._giris(kimlik)
            if u is None:
                return False
            u["alanlar"] = c.alan_temizle(str(metin or ""))
        return self.degistir(islem)

    def ayar_yaz(self, anahtar, deger):
        """Motoru etkilemeyen görünüm ayarları: yalnız kaydedilir."""
        with self.kilit:
            self.ayarlar[anahtar] = deger
            c.ayar_kaydet(self.ayarlar)
            return self.durum()

    def otomatik(self, ac):
        metin = "Windows açılış ayarı değiştirilemedi. Uygulama yönetici izniyle mi açık?"
        try:
            tamam = c.otomatik_ayarla(bool(ac))
        except c.MotorHatasi as e:  # kurulu olmayan (korumasız klasördeki) kopya: görev kurulmaz
            tamam, metin = False, str(e)
        except OSError:  # ör. görev dosyası yazılamadı; hata JS köprüsüne ulaşmasın
            tamam, metin = False, "Windows açılış ayarı değiştirilemedi: görev dosyası yazılamadı. Uygulamayı yeniden açıp tekrar dene."
        if not tamam:
            with self.kilit:
                self.hata = {"metin": metin, "cikti": ""}
        self.otomatik_acik = c.otomatik_durum()
        return self.durum()

    def baskasini_durdur(self):
        with self.kilit:
            if self.test_engeli():
                pass
            elif c.baskasini_durdur():
                self.baska = False
            else:
                self.hata = {"metin": "Çalışan motor durdurulamadı. Onu açtığın pencereyi kapat.", "cikti": ""}
            return self.durum()

    def hata_kapat(self):
        with self.kilit:
            self.hata = None
            return self.durum()

    # ---------- bağlantı testi ----------
    # Test sürerken motoru ya da ayarları değiştiren her istek (güç düğmesi, tepsi, ayarlar, uygulama listesi)
    # kısa bir notla reddedilir; test kendi işini bitirir ya da İptal ile önceki duruma döner.

    def test_engeli(self):
        """Kilit tutulurken: test sürüyorsa not bırakır ve True döner."""
        if not self.test["suruyor"]:
            return False
        self.not_ = {"metin": TEST_SURUYOR[self.test["tam"]], "no": time.time()}
        return True

    def test_basla(self, tam, hiz_olc=False):
        with self.kilit:
            if self.test["suruyor"]:
                return self.durum()  # ikinci tıklama bir şey yapmaz
            hata = None
            if tam and self.baska:
                hata = "Motor başka bir yerden çalışıyor. Önce onu durdur."
            elif tam:
                try:
                    c.kapsam(self.ayarlar, self.katalog)
                except ValueError as e:
                    hata = str(e)
            if hata:
                self.test = {"suruyor": False, "tam": tam, "metin": hata, "hostlar": [], "sonuc": "yok",
                             "adim": 0, "toplam": 0}
                return self.durum()
            self.iptal = threading.Event()
            self.test = {"suruyor": True, "tam": tam, "metin": "Hazırlanıyor…", "hostlar": [], "sonuc": None,
                         "adim": 0, "toplam": 0}
            hedefler = c.test_hedefleri(self.ayarlar, self.katalog)
            secili, secili_dns, acikti = self.ayarlar["profil"], self.ayarlar["dns"], self.durum_ != "kapali"
            profiller = [(p["id"], p["ad"].split(" (")[0]) for p in self.katalog["profiller"]]
            dnsler = [(d["id"], d["ad"], d.get("otomatik_secilebilir", False)) for d in self.katalog["dns"]]
        threading.Thread(target=self.test_isci, args=(tam, hedefler, secili, secili_dns, acikti, profiller, dnsler,
                                                      hiz_olc, self.iptal), daemon=True).start()
        return self.durum()

    def test_iptal(self):
        with self.kilit:
            if self.test["suruyor"] and not self.iptal.is_set():
                self.iptal.set()
                self.test["metin"] = "İptal ediliyor…"
            return self.durum()

    def test_bildir(self, **degisen):
        if "satirlar" in degisen:  # çekirdek "satirlar" der, ekrana giden durumda "hostlar"
            degisen["hostlar"] = degisen.pop("satirlar")
        with self.kilit:
            self.test.update(degisen)
        self.it()

    def test_isci(self, tam, hedefler, secili, secili_dns, acikti, profiller, dnsler, hiz_olc, iptal):
        try:
            if tam:
                s = c.ayar_ara(profiller, dnsler, secili, secili_dns, acikti, hedefler, c.baglanti_dene,
                               lambda p, d, a: self.test_uygula(p, d, a, iptal), iptal.is_set, self.test_bildir,
                               hiz_olc)
            else:
                s = c.sina(hedefler, c.baglanti_dene, iptal.is_set, self.test_bildir)
                iyi = bool(s) and all(ok for _, ok in s)
                s = {"sonuc": "iyi" if iyi else "kotu", "metin": "Siteler açılıyor ✓" if iyi else
                     "Site açılmadı ✗ — Ayarlar'dan 'En iyi ayarı bul'u dene"}
        except Exception as e:
            s = {"sonuc": "yok", "metin": f"Test yarıda kaldı: {e}"}
        with self.kilit:
            self.test.update(suruyor=False, sonuc=s["sonuc"], metin=s["metin"],
                             adim=self.test["toplam"] if s["sonuc"] == "bulundu" else self.test["adim"])
        self.it()

    def test_uygula(self, profil, dns, acik, iptal):
        """Arama adımı: profili ve DNS'i seçip kaydeder, motoru durdurur; acik ise mevcut başlatma yoluyla yeniden
        başlatır, ~2 sn bekler ve motor hâlâ çalışıyorsa True döner. Kilit yalnız kısa adımlarda tutulur."""
        with self.kilit:
            if self.bitti:
                return False  # çıkış başladı: motor yeniden açılmasın
            if (self.ayarlar["profil"], self.ayarlar["dns"]) != (profil, dns):
                self.ayarlar["profil"], self.ayarlar["dns"] = profil, dns
                c.ayar_kaydet(self.ayarlar)
                self.tepsi.update_menu()  # tepsideki DNS seçimi ayarlardan okunur; aramanın değiştirdiği DNS orada da görünsün
            if self.durum_ != "kapali" or self.calis.calisiyor():
                self.calis.durdur()  # DNS önbelleğini de temizler
                self.durum_ayarla("kapali")
            basladi = self.baslat() if acik else True
        self.it()
        if not acik or not basladi:
            return basladi
        iptal.wait(2)
        c.dns_temizle()  # motor otururken önbelleğe girmiş eski (engelli) DNS cevapları teste karışmasın
        with self.kilit:
            return self.calis.calisiyor()

    # ---------- pencere ----------

    def gosterildi(self):
        try:
            self.hwnd = int(self.pencere.native.Handle.ToInt64())
        except Exception:
            self.hwnd = None

    def baslik_cubugu(self, koyu):
        """Başlık çubuğu temayla aynı renkte (renk Windows 11'de; eski sürümde yalnız koyu/açık)."""
        if not self.hwnd:
            return
        dwm = ctypes.windll.dwmapi
        for ozellik, deger in ((20, int(koyu)), (35, renk_ref(ZEMIN[koyu])), (36, renk_ref(YAZI[koyu]))):
            v = ctypes.c_int(deger)
            dwm.DwmSetWindowAttribute(ctypes.c_void_p(self.hwnd), ozellik, ctypes.byref(v), 4)

    def gorunurluk(self, gorunur):
        self.gorunur = gorunur
        self.it()  # JS gizliyken nabız animasyonunu durdurur

    def kapaniyor(self):
        if self.kapandi:
            return True
        threading.Thread(target=self.gizle, daemon=True).start()
        return False  # kapatma iptal: tepsiye in

    def gizle(self):
        with self.pencere_kilidi:
            if self.kapandi:
                return
            self.pencere.hide()
        self.gorunurluk(False)
        if not self.bildirildi:
            self.bildirildi = True
            self.tepsi.notify("Uygulama arka planda çalışıyor. Simgeye tıklayarak açabilirsin.", c.BASLIK)

    def goster(self):
        with self.pencere_kilidi:
            if self.kapandi:
                return
            self.pencere.show()
            self.pencere.restore()
        self.gorunurluk(True)

    def cikis(self):
        self.iptal.set()  # süren test motoru yeniden açmasın (test_uygula bitti'ye de bakar)
        with self.kilit:
            if self.durum_ != "kapali":
                self.calis.durdur()
                self.durum_ayarla("kapali")
            self.bitti = True
        self.tepsi.stop()
        # Gönderim takılı kaldıysa (pencere hiç yüklenmediyse) çıkış bloklanmasın.
        alindi = self.pencere_kilidi.acquire(timeout=3)
        try:
            self.kapandi = True
            self.itme.set()
            self.pencere.destroy()
        finally:
            if alindi:
                self.pencere_kilidi.release()

    def tepsi_menu(self):
        def is_(fn):
            return lambda icon, item: (fn(), self.it())
        dns = [pystray.MenuItem(d["ad"], is_(lambda k=d["id"]: self.dns_sec(k)), radio=True,
                                checked=lambda item, k=d["id"]: self.ayarlar["dns"] == k) for d in self.katalog["dns"]]
        return pystray.Menu(
            pystray.MenuItem("Aç", is_(self.goster), default=True),
            pystray.MenuItem(lambda item: "Başlat" if self.durum_ == "kapali" else "Durdur", is_(self.ac_kapa)),
            pystray.MenuItem("DNS", pystray.Menu(*dns)),
            pystray.MenuItem("Çıkış", lambda icon, item: self.cikis()))


def main():
    if not c.windows_64bit():
        mesaj(f"{c.BASLIK} yalnız 64 bit (x64) Windows'ta çalışır.")
        return
    if not c.GELISTIRME and not yonetici_mi():
        yukselt()
        return
    # Kurulum programı (yönetici izniyle) dosyaları kopyaladıktan sonra çağırır: pencere açmadan yalnız veri klasörünü
    # hazırlar; 1.0.0'ın ProgramData'daki exe kopyasını gösteren görev varsa bu exe'ye taşınır, kopya silinir.
    gorev_tasi = "--gorev-tasi" in sys.argv
    if not gorev_tasi and not webview2_var():
        mesaj(f"{c.BASLIK} penceresini çizmek için Windows'un “Microsoft Edge WebView2” bileşeni gerekiyor, "
              "bu bilgisayarda bulunamadı.\n\nMicrosoft'un sitesinden “WebView2 Runtime” indirip kur, "
              f"sonra {c.BASLIK}'i yeniden aç.")
        return
    olay = tek_kopya()
    if olay is None:
        return
    try:
        # Veri klasörü (ayarlar, motor, simgeler, webview) her yükseltilmiş açılışta korunur ve temizlenir:
        # yönetici/SYSTEM tam, Users yalnız okuma. Tek kopya denetiminden sonra: çalışan kopyanın dosyaları silinmesin.
        c.veri_hazirla()
    except (c.MotorHatasi, OSError) as e:
        mesaj(str(e))
        return
    if gorev_tasi:
        return
    try:
        Uygulama(olay, tepside="--tray" in sys.argv).calistir()
    except Exception as e:
        mesaj(f"{c.BASLIK} penceresi açılamadı.\n\n{e}")


if __name__ == "__main__":
    main()
