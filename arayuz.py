"""KGate: pencere + tepsi simgesi. Mantık cekirdek.py'de."""
import ctypes
import os
import queue
import subprocess
import sys
import threading
import time
from functools import partial

import customtkinter as ctk
import pystray
from PIL import Image, ImageDraw

import cekirdek as c

GELISTIRME = "--yonetici-yok" in sys.argv
OLAY_ADI = f"Local\\{c.AD}-tek-kopya" + ("-dev" if GELISTIRME else "")
GEN = 420           # pencere genişliği (mantıksal piksel)
KUTU = 184          # kare kutu kenarı
IC_BOSLUK = 8       # açılan kartta içerik ile yuvarlak kenar arası
TURUNCU, KOMUR = "#F97316", "#1F2328"
# (açık tema, koyu tema). Kontrastlar: koyu yazı/turuncu 5.6, vurgu_yazi/zemin ≥4.8, vurgu/zemin ≥3.3 (çizgi/anahtar).
R = dict(
    zemin=("#FBF6EE", "#17191C"), kart=("#FFFDF9", "#212429"), kart_ust=("#FFF4E8", "#272A30"),
    satir=("#F5EEE4", "#2A2E34"), kenar=("#E8DED0", "#33373E"), yazi=("#2A2D32", "#ECEDEF"),
    soluk=("#6B6259", "#9BA1AA"), vurgu=("#EA580C", "#F97316"), vurgu_yazi=("#C2410C", "#FB923C"),
    dugme=(TURUNCU, TURUNCU), dugme_ust=("#FB8A3C", "#FB8A3C"), dugme_yazi=(KOMUR, KOMUR),
    secili=("#FDE1CB", "#4A3122"), hata=("#B91C1C", "#F87171"), hata_zemin=("#FDF0EE", "#2A1B1E"),
    hata_kenar=("#F2C4BE", "#5B2328"), uyari_kenar=("#D97706", "#B45309"))
k32 = ctypes.WinDLL("kernel32", use_last_error=True)
k32.CreateEventW.restype = ctypes.c_void_p
k32.CreateEventW.argtypes = [ctypes.c_void_p, ctypes.c_bool, ctypes.c_bool, ctypes.c_wchar_p]
k32.SetEvent.argtypes = [ctypes.c_void_p]
k32.WaitForSingleObject.argtypes = [ctypes.c_void_p, ctypes.c_uint32]


def F(boyut, kalin=False):
    return ctk.CTkFont(family="Segoe UI", size=boyut, weight="bold" if kalin else "normal")


def karis(a, b, t):
    """İki hex rengi (ya da (açık, koyu) çiftini) t oranında karıştırır."""
    if isinstance(a, tuple):
        return tuple(karis(x, y, t) for x, y in zip(a, b))
    x, y = (int(a[i:i + 2], 16) for i in (1, 3, 5)), (int(b[i:i + 2], 16) for i in (1, 3, 5))
    return "#%02x%02x%02x" % tuple(round(p + (q - p) * t) for p, q in zip(x, y))


def koyu_mu():
    return ctk.get_appearance_mode() == "Dark"


# ---------- Pillow çizimleri (hepsi 4 kat büyük çizilip küçültülür) ----------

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


def dugme_resmi(t, ust, faz, mod):
    """Aç/kapat düğmesi. t: 0 kapalı → 1 açık, ust: fare üstünde (0-1), faz: nabız halkası (0-1) ya da None."""
    n = 400
    im = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    m, r0 = n / 2, n * 0.375
    dolgu = karis(("#EFE6DA", "#262A30")[mod], TURUNCU, t)
    halka = karis(("#E3D7C7", "#353A41")[mod], ("#FBC59C", "#9A3F0E")[mod], t)
    dolgu = karis(dolgu, "#FFFFFF", 0.08 * ust)
    if faz is not None:
        katman = Image.new("RGBA", (n, n), (0, 0, 0, 0))
        r = r0 + n * 0.11 * faz
        ImageDraw.Draw(katman).ellipse((m - r, m - r, m + r, m + r), outline=(249, 115, 22, int(120 * (1 - faz) ** 1.6)),
                                       width=int(n * 0.014))
        im.alpha_composite(katman)
    d.ellipse((m - r0, m - r0, m + r0, m + r0), fill=halka)
    r1 = r0 - n * 0.035
    d.ellipse((m - r1, m - r1, m + r1, m + r1), fill=dolgu)
    g = guc_simge(int(n * 0.3), karis(R["soluk"][mod], KOMUR, t))
    im.alpha_composite(g, ((n - g.width) // 2, (n - g.height) // 2))
    return im


def kutu_simgesi(tur, mod):
    n = 192
    im = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    d.rounded_rectangle((0, 0, n - 1, n - 1), radius=n * 0.28, fill=("#FDE7D6", "#3A281C")[mod])
    renk, w, m = R["vurgu_yazi"][mod], int(n * 0.05), n / 2
    if tur == "uyg":
        a, b = n * 0.17, n * 0.035
        for x in (m - a - b, m + b):
            for y in (m - a - b, m + b):
                d.rounded_rectangle((x, y, x + a, y + a), radius=a * 0.3, fill=renk)
    else:
        r = n * 0.25
        d.ellipse((m - r, m - r, m + r, m + r), outline=renk, width=w)
        d.ellipse((m - r * 0.45, m - r, m + r * 0.45, m + r), outline=renk, width=w)
        d.line((m - r, m, m + r, m), fill=renk, width=w)
    return im.resize((96, 96), Image.LANCZOS)


# ---------- Windows yardımcıları ----------

def yonetici_mi():
    try:
        return bool(ctypes.windll.shell32.IsUserAnAdmin())
    except OSError:
        return False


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


class Uygulama(ctk.CTk):
    def __init__(self, olay, tepside):
        super().__init__(fg_color=R["zemin"])
        self.olay, self.q, self.tik, self.bildirildi = olay, queue.Queue(), 0, False
        self.durum, self.t_acik, self.t_ust, self.faz, self.nabiz_id = "kapali", 0.0, 0.0, None, None
        self.baslatma_no, self.tweenler, self.boylar, self.resimler = 0, {}, {}, {}
        self.acik_kutu = None
        self.katalog = c.katalog_yukle()
        self.ayarlar = c.ayar_yukle(self.katalog)
        ctk.set_appearance_mode({"koyu": "dark", "acik": "light"}.get(self.ayarlar["gorunum"], "system"))
        self.calis = c.Calistirici()
        self.title(c.BASLIK)
        self.resizable(False, True)
        self.protocol("WM_DELETE_WINDOW", self.gizle)
        os.makedirs(c.VERI, exist_ok=True)
        self.ico = os.path.join(c.VERI, "simge.ico")
        simge_resmi(256, True).save(self.ico, sizes=[(16, 16), (32, 32), (48, 48), (256, 256)])
        self.after(300, lambda: self.iconbitmap(self.ico))  # CTk kendi simgesini 200 ms sonra koyuyor; üstüne yazılır
        self.kur()
        self.tepsi = pystray.Icon(c.AD, simge_resmi(64, False), c.BASLIK, menu=self.tepsi_menu())
        self.tepsi.run_detached()
        self.ayar_degisti(yeniden_baslat=False)
        self.durum_ayarla("kapali")
        self.after(10, self.pencere_uydur)
        self.after(100, self.dongu)
        try:
            c.motor_hazirla()
        except c.MotorHatasi as e:
            self.hata_goster(str(e))
        if c.baska_calisiyor():
            self.baska_uyari.grid()
        elif tepside:
            self.withdraw()
            self.baslat()

    # ---------- hareket ----------

    def tween(self, sure, adim, bitti=None, anahtar=None):
        """ease-out tween; aynı anahtarla yenisi gelirse eskisi durur. Tk döngüsünü bloklamaz."""
        jeton = object()
        if anahtar is not None:
            self.tweenler[anahtar] = jeton
        if not self.ayarlar["animasyon"] or not self.winfo_viewable():
            adim(1.0)
            return bitti and bitti()
        bas = time.perf_counter()

        def kare():
            if anahtar is not None and self.tweenler.get(anahtar) is not jeton:
                return
            x = min(1.0, (time.perf_counter() - bas) * 1000 / sure)
            adim(1 - (1 - x) ** 3)
            if x < 1:
                self.after(15, kare)
            elif bitti:
                bitti()
        kare()

    def olcek(self):
        return ctk.ScalingTracker.get_widget_scaling(self)

    def pencere_uydur(self, ekstra=0):
        """Pencere boyu içeriğe uyar; ekrana sığmazsa kaydırma çubuğu görünür."""
        self.update_idletasks()
        s = ctk.ScalingTracker.get_window_scaling(self)
        gerek = self.govde.winfo_reqheight() / s + ekstra + 2
        azami = self.winfo_screenheight() / s - 120
        boy = int(min(gerek, azami))
        # Alt kenar görev çubuğunun altına taşmasın: gerekirse pencere yukarı kayar.
        konum = ""
        if self.winfo_ismapped():
            y = max(0, min(self.winfo_y(), int(self.winfo_screenheight() - (boy + 90) * s)))
            konum = f"+{self.winfo_x()}+{y}"
        self.geometry(f"{GEN}x{boy}{konum}")
        # shortcut: CTk'nin iç _scrollbar alanı kullanılıyor; CTk sürümü değişirse kontrol et.
        (self.govde._scrollbar.grid if gerek > azami else self.govde._scrollbar.grid_remove)()

    def boy_tween(self, kap, hedef, bitti=None):
        bas = self.boylar.get(kap, 1)

        def adim(t):
            self.boylar[kap] = bas + (hedef - bas) * t
            kap.configure(height=max(1, int(self.boylar[kap])))
        self.tween(220, adim, bitti, anahtar=("boy", id(kap)))

    def katla(self, kap, ic, ac):
        """Kartı açar/kapatır: yükseklik 1'den içeriğin boyuna kayar."""
        if not ac:
            return self.boy_tween(kap, 1, lambda: (kap.grid_remove(), self.pencere_uydur()))
        if not kap.winfo_ismapped():
            self.boylar[kap] = 1
            kap.configure(height=1)
            kap.grid()
        self.update_idletasks()
        hedef = ic.winfo_reqheight() / self.olcek() + 2 * IC_BOSLUK + 2
        self.pencere_uydur(ekstra=max(0, hedef - self.boylar[kap]))
        self.boy_tween(kap, hedef, self.pencere_uydur)

    # ---------- arayüz kurulumu ----------

    def kart(self, satir, ic_kenar=None):
        kap = ctk.CTkFrame(self.govde, fg_color=R["kart"], corner_radius=18, border_width=1, border_color=ic_kenar or R["kenar"])
        kap.grid(row=satir, column=0, sticky="ew", padx=20, pady=(0, 14))
        kap.grid_columnconfigure(0, weight=1)
        return kap

    def kur(self):
        self.govde = ctk.CTkScrollableFrame(self, fg_color=R["zemin"], scrollbar_button_color=R["kenar"], corner_radius=0)
        self.govde.pack(fill="both", expand=True)
        self.govde.grid_columnconfigure(0, weight=1)

        bas = ctk.CTkFrame(self.govde, fg_color="transparent")
        bas.grid(row=0, column=0, sticky="ew", padx=22, pady=(18, 0))
        ctk.CTkLabel(bas, text=c.BASLIK, font=F(24, True), text_color=R["yazi"], height=30).pack(anchor="w")
        ctk.CTkLabel(bas, text="Engellenen sitelere ve uygulamalara erişim", font=F(13), text_color=R["soluk"], height=18).pack(anchor="w")

        guc = ctk.CTkFrame(self.govde, fg_color="transparent")
        guc.grid(row=1, column=0, pady=(6, 14))
        self.guc = ctk.CTkLabel(guc, text="", cursor="hand2", width=200, height=200)
        self.guc.pack()
        self.guc.bind("<Button-1>", lambda e: self.ac_kapa())
        self.guc.bind("<Enter>", lambda e: self.ust_tween(1))
        self.guc.bind("<Leave>", lambda e: self.ust_tween(0))
        self.bind("<Control-Return>", lambda e: self.ac_kapa())  # klavyeyle aç/kapat
        self.durum_yazi = ctk.CTkLabel(guc, text="", font=F(19, True), height=26)
        self.durum_yazi.pack(pady=(0, 0))
        self.durum_alt = ctk.CTkLabel(guc, text="", font=F(12), text_color=R["soluk"], height=18)
        self.durum_alt.pack()
        self.not_yazi = ctk.CTkLabel(guc, text="", font=F(12), text_color=R["vurgu_yazi"], height=18, wraplength=360)

        self.baska_uyari = ctk.CTkFrame(self.govde, fg_color=R["kart"], corner_radius=14, border_width=1, border_color=R["uyari_kenar"])
        self.baska_uyari.grid(row=2, column=0, sticky="ew", padx=20, pady=(0, 14))
        self.baska_uyari.grid_columnconfigure(0, weight=1)
        ctk.CTkLabel(self.baska_uyari, text="Motor zaten başka bir yerden çalışıyor. Buradan yönetmek için önce onu durdur.",
                     font=F(12), text_color=R["yazi"], justify="left", wraplength=250, anchor="w").grid(row=0, column=0, sticky="w", padx=14, pady=10)
        ctk.CTkButton(self.baska_uyari, text="Durdur", width=74, height=30, corner_radius=10, font=F(13, True), fg_color=R["dugme"],
                      hover_color=R["dugme_ust"], text_color=R["dugme_yazi"], command=self.baskasini_durdur).grid(row=0, column=1, padx=12)
        self.baska_uyari.grid_remove()

        self.hata = ctk.CTkFrame(self.govde, fg_color=R["hata_zemin"], corner_radius=14, border_width=1, border_color=R["hata_kenar"])
        self.hata.grid(row=3, column=0, sticky="ew", padx=20, pady=(0, 14))
        self.hata.grid_columnconfigure(0, weight=1)
        self.hata_yazi = ctk.CTkLabel(self.hata, text="", font=F(12), text_color=R["hata"], justify="left", wraplength=320)
        self.hata_yazi.grid(row=0, column=0, sticky="w", padx=14, pady=10)
        ctk.CTkButton(self.hata, text="✕", width=28, height=28, fg_color="transparent", hover_color=R["hata_kenar"],
                      text_color=R["hata"], command=self.hata_gizle).grid(row=0, column=1, padx=6, sticky="n", pady=6)
        self.hata_cikti = ctk.CTkTextbox(self.hata, height=80, font=ctk.CTkFont(family="Consolas", size=11),
                                         fg_color=R["kart"], text_color=R["yazi"], wrap="word")
        self.hata.grid_remove()

        # İki kare kutu + altlarında açılan ortak panel.
        kutular = ctk.CTkFrame(self.govde, fg_color="transparent")
        kutular.grid(row=4, column=0, pady=(0, 14))
        self.kutu = {}
        for i, (kimlik, baslik) in enumerate((("uyg", "Uygulamalar"), ("dns", "DNS"))):
            self.kutu[kimlik] = self.kutu_kur(kutular, kimlik, baslik)
            self.kutu[kimlik]["cer"].grid(row=0, column=i, padx=(0, 12) if i == 0 else 0)

        self.govde.bind("<Configure>", self.kutulari_olcekle, add="+")
        self.panel = self.kart(5)
        self.panel.pack_propagate(False)
        self.panel_ic = {"uyg": ctk.CTkFrame(self.panel, fg_color="transparent"), "dns": ctk.CTkFrame(self.panel, fg_color="transparent")}
        self.uyg_panel_kur(self.panel_ic["uyg"])
        self.dns_panel_kur(self.panel_ic["dns"])
        self.panel.grid_remove()

        self.gelismis_dugme = ctk.CTkButton(self.govde, text="Gelişmiş  ▸", fg_color="transparent", hover_color=R["satir"],
                                            text_color=R["soluk"], font=F(13, True), anchor="w", width=110, height=30,
                                            corner_radius=10, command=self.gelismis_ac_kapa)
        self.gelismis_dugme.grid(row=6, column=0, sticky="w", padx=14, pady=(0, 8))
        self.gelismis = self.kart(7)
        self.gelismis.pack_propagate(False)
        self.gelismis_ic = ctk.CTkFrame(self.gelismis, fg_color="transparent")
        self.gelismis_ic.pack(fill="x", padx=4, pady=IC_BOSLUK)
        self.gelismis_ic.grid_columnconfigure(0, weight=1)
        self.gelismis_kur(self.gelismis_ic)
        self.gelismis.grid_remove()
        ctk.CTkFrame(self.govde, fg_color="transparent", height=6).grid(row=8, column=0)

    def kutu_kur(self, ust, kimlik, baslik):
        cer = ctk.CTkFrame(ust, width=KUTU, height=KUTU, corner_radius=20, fg_color=R["kart"], border_width=1,
                           border_color=R["kenar"], cursor="hand2")
        cer.grid_propagate(False)
        resim = ctk.CTkImage(kutu_simgesi(kimlik, 0), kutu_simgesi(kimlik, 1), size=(48, 48))
        parcalar = [
            ctk.CTkLabel(cer, text="", image=resim, fg_color="transparent"),
            ctk.CTkLabel(cer, text="▾", font=F(17), text_color=R["soluk"], fg_color="transparent", width=20),
            ctk.CTkLabel(cer, text=baslik, font=F(16, True), text_color=R["yazi"], fg_color="transparent", height=22),
            ctk.CTkLabel(cer, text="", font=F(12), text_color=R["soluk"], fg_color="transparent", height=18, anchor="w"),
        ]
        parcalar[0].place(x=18, y=18)
        parcalar[1].place(relx=1, x=-38, y=20)
        parcalar[2].place(x=20, rely=1, y=-68)
        parcalar[3].place(x=20, rely=1, y=-42)
        k = {"cer": cer, "ok": parcalar[1], "ozet": parcalar[3], "t": 0.0}
        for w in [cer] + parcalar:
            w.bind("<Button-1>", lambda e, i=kimlik: self.kutu_tikla(i))
            w.bind("<Enter>", lambda e, i=kimlik: self.kutu_ust(i, True))
            w.bind("<Leave>", lambda e, i=kimlik: self.after(20, lambda: self.kutu_ust(i, None)))
        return k

    def kutulari_olcekle(self, e):
        """Kareler kartlarla aynı genişlikte kalsın (kaydırma çubuğu çıkınca alan daralır)."""
        kenar = int((e.width / self.olcek() - 40 - 12) / 2)
        if kenar > 100 and kenar != self.kutu["uyg"]["cer"].cget("width"):
            for k in self.kutu.values():
                k["cer"].configure(width=kenar, height=kenar)
            if not self.govde._scrollbar.winfo_ismapped():  # çubuk kalkınca kareler büyüdü: boyu yeniden uydur
                self.after_idle(self.pencere_uydur)

    def kutu_ust(self, kimlik, ustte):
        k = self.kutu[kimlik]
        if ustte is None:  # Leave: alt parçaya geçişte titremesin diye fare gerçekten çıktı mı bak
            x, y = self.winfo_pointerxy()
            cer = k["cer"]
            ustte = cer.winfo_rootx() <= x < cer.winfo_rootx() + cer.winfo_width() and cer.winfo_rooty() <= y < cer.winfo_rooty() + cer.winfo_height()
        bas, hedef = k["t"], 1.0 if ustte else 0.0
        if bas == hedef:
            return

        def adim(t):
            k["t"] = bas + (hedef - bas) * t
            self.kutu_boya(kimlik)
        self.tween(160, adim, anahtar=("kutu", kimlik))

    def kutu_boya(self, kimlik):
        k = self.kutu[kimlik]
        secili = self.acik_kutu == kimlik
        k["cer"].configure(fg_color=karis(R["kart"], R["kart_ust"], k["t"]),
                           border_color=R["vurgu"] if secili else karis(R["kenar"], R["vurgu"], k["t"] * 0.5))
        k["ok"].configure(text="▴" if secili else "▾", text_color=R["vurgu_yazi"] if secili else R["soluk"])

    def kutu_tikla(self, kimlik):
        eski, self.acik_kutu = self.acik_kutu, (None if self.acik_kutu == kimlik else kimlik)
        for i in self.kutu:
            self.kutu_boya(i)
        if self.acik_kutu is None:
            return self.katla(self.panel, self.panel_ic[kimlik], False)
        if eski:
            self.panel_ic[eski].pack_forget()
        self.panel_ic[kimlik].pack(fill="x", padx=4, pady=IC_BOSLUK)
        self.katla(self.panel, self.panel_ic[kimlik], True)

    def panel_uydur(self):
        if self.acik_kutu and self.panel.winfo_ismapped():
            self.katla(self.panel, self.panel_ic[self.acik_kutu], True)

    def uyg_panel_kur(self, ic):
        ic.grid_columnconfigure(0, weight=1)
        ust = ctk.CTkFrame(ic, fg_color="transparent")
        ust.grid(row=0, column=0, sticky="ew", padx=16, pady=(8, 4))
        ust.grid_columnconfigure(0, weight=1)
        ctk.CTkLabel(ust, text="Açık olanlarda engeller aşılır", font=F(12), text_color=R["soluk"]).grid(row=0, column=0, sticky="w")
        ctk.CTkButton(ust, text="+  Ekle", width=76, height=30, corner_radius=10, font=F(13, True), fg_color=R["dugme"],
                      hover_color=R["dugme_ust"], text_color=R["dugme_yazi"], command=self.ekle_penceresi).grid(row=0, column=1)
        self.uyg_liste = ctk.CTkFrame(ic, fg_color="transparent")
        self.uyg_liste.grid(row=1, column=0, sticky="ew", padx=10, pady=(4, 0))
        self.uyg_liste.grid_columnconfigure(0, weight=1)
        self.kapsam_yazi = ctk.CTkLabel(ic, text="", font=F(12, True), anchor="w", height=20)
        self.kapsam_yazi.grid(row=2, column=0, sticky="ew", padx=16, pady=(8, 8))

    def dns_panel_kur(self, ic):
        ctk.CTkLabel(ic, text="Site adreslerini kim bulsun", font=F(12), text_color=R["soluk"]).grid(row=0, column=0, sticky="w", padx=16, pady=(8, 2))
        self.dns_var = ctk.StringVar(value=self.ayarlar["dns"])
        for i, d in enumerate(self.katalog["dns"]):
            ctk.CTkRadioButton(ic, text=d["ad"], value=d["id"], variable=self.dns_var, font=F(14), text_color=R["yazi"],
                               fg_color=R["vurgu"], hover_color=R["vurgu_yazi"], border_color=R["soluk"],
                               radiobutton_width=20, radiobutton_height=20, border_width_unchecked=2,
                               command=lambda: self.dns_sec(self.dns_var.get())).grid(row=2 * i + 1, column=0, sticky="w", padx=16, pady=(8, 0))
            ctk.CTkLabel(ic, text=d["aciklama"], font=F(12), text_color=R["soluk"], height=16).grid(row=2 * i + 2, column=0, sticky="w", padx=(45, 16))
        ctk.CTkFrame(ic, fg_color="transparent", height=6).grid(row=99, column=0)

    def etiket(self, ust, metin, satir, ilk=False):
        ctk.CTkLabel(ust, text=metin, font=F(13, True), text_color=R["yazi"]).grid(
            row=satir, column=0, columnspan=2, sticky="w", padx=18, pady=(10 if ilk else 18, 4))

    def ikincil(self, ust, metin, komut, gen=84):
        return ctk.CTkButton(ust, text=metin, width=gen, command=komut, fg_color=R["satir"], hover_color=R["kenar"],
                             text_color=R["yazi"], font=F(13), corner_radius=10, height=32)

    def anahtar(self, ust, metin, komut):
        return ctk.CTkSwitch(ust, text=metin, font=F(13), text_color=R["yazi"], progress_color=R["vurgu"],
                             fg_color=("#BFB3A2", "#454A53"), button_color=("#FFFFFF", "#ECEDEF"), button_hover_color=("#FFFFFF", "#FFFFFF"),
                             command=komut)

    def gelismis_kur(self, g):
        self.etiket(g, "Engel aşma ayarı", 1, ilk=True)
        self.profil_adlari = {p["ad"]: p["id"] for p in self.katalog["profiller"]}
        self.profil_menu = ctk.CTkOptionMenu(g, values=list(self.profil_adlari), font=F(13), dropdown_font=F(13), width=220, height=32,
                                             fg_color=R["satir"], button_color=R["kenar"], button_hover_color=R["secili"],
                                             text_color=R["yazi"], dropdown_fg_color=R["kart"], dropdown_text_color=R["yazi"],
                                             dropdown_hover_color=R["secili"], corner_radius=10, command=self.profil_sec)
        self.profil_menu.grid(row=2, column=0, sticky="w", padx=18)
        ctk.CTkLabel(g, text="Çalışmıyorsa sıradakini dene.", font=F(12), text_color=R["soluk"]).grid(row=3, column=0, sticky="w", padx=18, pady=(4, 0))
        self.ikincil(g, "Çalışan ayara dön", self.calisana_don, 160).grid(row=4, column=0, sticky="w", padx=18, pady=(8, 0))

        self.oto = self.anahtar(g, "Windows açılınca başlat", self.otomatik_degis)
        self.oto.grid(row=5, column=0, sticky="w", padx=18, pady=(20, 0))
        if c.otomatik_durum():
            self.oto.select()
        self.anim = self.anahtar(g, "Animasyonlar", self.animasyon_degis)
        self.anim.grid(row=6, column=0, sticky="w", padx=18, pady=(12, 0))
        if self.ayarlar["animasyon"]:
            self.anim.select()

        self.etiket(g, "Görünüm", 7)
        self.gorunum = ctk.CTkSegmentedButton(g, values=["Sistem", "Koyu", "Açık"], font=F(13), height=32, corner_radius=10,
                                              fg_color=R["satir"], selected_color=R["secili"], selected_hover_color=R["secili"],
                                              unselected_color=R["satir"], unselected_hover_color=R["kenar"], text_color=R["yazi"],
                                              command=self.gorunum_degis)
        self.gorunum.grid(row=8, column=0, sticky="w", padx=18)
        self.gorunum.set({"koyu": "Koyu", "acik": "Açık"}.get(self.ayarlar["gorunum"], "Sistem"))

        self.etiket(g, "Kendi eklediklerin", 9)
        self.ozel_liste = ctk.CTkFrame(g, fg_color="transparent")
        self.ozel_liste.grid(row=10, column=0, sticky="ew", padx=18)
        self.ozel_liste.grid_columnconfigure(0, weight=1)

        self.etiket(g, "Komut satırı", 11)
        self.komut = self.salt_okunur(g, 76)
        self.komut.grid(row=12, column=0, sticky="ew", padx=18)
        self.ikincil(g, "Kopyala", lambda: (self.clipboard_clear(), self.clipboard_append(self.komut.get("1.0", "end").strip()))
                     ).grid(row=13, column=0, sticky="w", padx=18, pady=(8, 0))

        self.etiket(g, "Çalışan komut (Windows'tan okundu)", 14)
        self.calisan_durum = ctk.CTkLabel(g, text="Motor kapalı.", font=F(12, True), text_color=R["soluk"], anchor="w")
        self.calisan_durum.grid(row=15, column=0, sticky="w", padx=18)
        self.calisan = self.salt_okunur(g, 76)

        self.etiket(g, "Bilinmesi gerekenler", 17)
        ctk.CTkLabel(g, font=F(12), text_color=R["soluk"], justify="left", wraplength=300, anchor="w",
                     text="• DNS seçimi listeye bakmaz, bütün programları etkiler.\n"
                          "• Discord sesli sohbeti ve Roblox oyun içi bağlantısı bu listeye girmez.\n"
                          "• Discord ve Roblox adres listeleri eksik olabilir.\n"
                          "• Program bazında süzme yoktur; tarayıcı açıkken tüm sitelere uygulanır.\n"
                          "• Değişiklikten sonra açık tarayıcıyı kapatıp yeniden açman gerekebilir."
                     ).grid(row=18, column=0, sticky="ew", padx=18)
        self.ikincil(g, "Hakkında ve lisanslar", self.hakkinda, 180).grid(row=19, column=0, sticky="w", padx=18, pady=(16, 10))

    def salt_okunur(self, ust, boy):
        kutu = ctk.CTkTextbox(ust, height=boy, font=ctk.CTkFont(family="Consolas", size=12), fg_color=R["satir"],
                              text_color=R["yazi"], border_width=1, border_color=R["kenar"], wrap="word")
        kutu.bind("<Key>", lambda e: None if (e.state & 4 and e.keysym.lower() in ("c", "a")) else "break")  # seçilip kopyalanabilir
        return kutu

    def metin_koy(self, kutu, metin):
        kutu.delete("1.0", "end")
        kutu.insert("1.0", metin)

    def uygulamalari_ciz(self):
        for w in (*self.uyg_liste.winfo_children(), *self.ozel_liste.winfo_children()):
            w.destroy()
        liste = c.uygulamalar(self.ayarlar, self.katalog)
        for i, u in enumerate(liste):
            s = ctk.CTkFrame(self.uyg_liste, fg_color=R["satir"], corner_radius=12)
            s.grid(row=i, column=0, sticky="ew", pady=3)
            s.grid_columnconfigure(1, weight=1)
            ctk.CTkLabel(s, text=(u.get("ad") or "?")[:1].upper(), width=30, height=30, corner_radius=8,
                         fg_color=R["dugme"] if u.get("acik") else R["kenar"], text_color=R["dugme_yazi"] if u.get("acik") else R["soluk"],
                         font=F(14, True)).grid(row=0, column=0, padx=(10, 10), pady=8)
            ad = ctk.CTkFrame(s, fg_color="transparent")
            ad.grid(row=0, column=1, sticky="w")
            ctk.CTkLabel(ad, text=u.get("ad", u["id"]), font=F(14), text_color=R["yazi"], height=18).pack(anchor="w")
            if u.get("tur") == "tarayici":
                ctk.CTkLabel(ad, text="tarayıcı · tüm siteler", font=F(11), text_color=R["soluk"], height=14).pack(anchor="w")
            sw = self.anahtar(s, "", partial(self.uyg_degis, i))
            sw.configure(width=46)
            sw.grid(row=0, column=2, padx=(0, 2))
            if u.get("acik"):
                sw.select()
            ctk.CTkButton(s, text="✕", width=28, height=28, corner_radius=8, fg_color="transparent", hover_color=R["kenar"],
                          text_color=R["soluk"], font=F(13), command=partial(self.uyg_kaldir, i)).grid(row=0, column=3, padx=(0, 8))
        if not liste:
            ctk.CTkLabel(self.uyg_liste, text="Liste boş. “Ekle” ile uygulama ekle.", font=F(13), text_color=R["soluk"]).grid(row=0, column=0, sticky="w", padx=8, pady=6)

        ozel = [(i, u) for i, u in enumerate(self.ayarlar["uygulamalar"]) if u["id"].startswith("ozel-") and u.get("tur") == "alan"]
        for j, (i, u) in enumerate(ozel):
            ctk.CTkLabel(self.ozel_liste, text=u["ad"], font=F(12, True), text_color=R["soluk"]).grid(row=2 * j, column=0, sticky="w", pady=(4, 2))
            kutu = ctk.CTkTextbox(self.ozel_liste, height=60, font=F(12), fg_color=R["satir"], text_color=R["yazi"], border_width=1, border_color=R["kenar"])
            kutu.insert("1.0", "\n".join(u.get("alanlar", [])))
            kutu.grid(row=2 * j + 1, column=0, sticky="ew")
            self.ikincil(self.ozel_liste, "Kaydet", partial(self.alanlari_kaydet, i, kutu), 70).grid(row=2 * j + 1, column=1, padx=(8, 0), sticky="n")
        if not ozel:
            ctk.CTkLabel(self.ozel_liste, text="Kendi eklediğin uygulama yok.", font=F(12), text_color=R["soluk"]).grid(row=0, column=0, sticky="w")

    def tepsi_menu(self):
        def is_(fn):
            return lambda icon, item: self.q.put(fn)  # pystray kendi iş parçacığında; Tk'ye kuyrukla geçilir
        dns = [pystray.MenuItem(d["ad"], is_(partial(self.dns_sec, d["id"])), radio=True,
                                checked=lambda item, k=d["id"]: self.ayarlar["dns"] == k) for d in self.katalog["dns"]]
        return pystray.Menu(
            pystray.MenuItem("Aç", is_(self.goster), default=True),
            pystray.MenuItem(lambda item: "Başlat" if self.durum == "kapali" else "Durdur", is_(self.ac_kapa)),
            pystray.MenuItem("DNS", pystray.Menu(*dns)),
            pystray.MenuItem("Çıkış", is_(self.cikis)))

    # ---------- durum ve çizim ----------

    def dugme_ciz(self):
        mod = int(koyu_mu())
        anahtar = (mod, round(self.t_acik * 12), round(self.t_ust * 4), self.faz)
        if anahtar not in self.resimler:
            if len(self.resimler) > 400:
                self.resimler.clear()
            im = dugme_resmi(anahtar[1] / 12, anahtar[2] / 4, None if self.faz is None else self.faz / 30, mod)
            self.resimler[anahtar] = ctk.CTkImage(im, im, size=(200, 200))
        self.guc.configure(image=self.resimler[anahtar])

    def ust_tween(self, hedef):
        bas = self.t_ust

        def adim(t):
            self.t_ust = bas + (hedef - bas) * t
            self.dugme_ciz()
        self.tween(160, adim, anahtar="ust")

    def durum_ayarla(self, durum):
        self.durum = durum
        bas, hedef = self.t_acik, 0.0 if durum == "kapali" else 1.0

        def adim(t):
            self.t_acik = bas + (hedef - bas) * t
            self.dugme_ciz()
        self.tween(260, adim, anahtar="acik")
        yazi = {"kapali": ("Kapalı", "Açmak için düğmeye bas", R["yazi"]),
                "basliyor": ("Başlatılıyor…", "Bir saniye", R["yazi"]),
                "acik": ("Açık — engeller aşılıyor", "Kapatmak için düğmeye bas", R["vurgu_yazi"])}[durum]
        self.durum_yazi.configure(text=yazi[0], text_color=yazi[2])
        self.durum_alt.configure(text=yazi[1])
        self.tepsi.icon = simge_resmi(64, durum != "kapali")
        self.tepsi.title = f"{c.BASLIK} — {'Açık' if durum == 'acik' else 'Kapalı' if durum == 'kapali' else 'Başlatılıyor'}"
        self.tepsi.update_menu()
        if durum != "acik":
            self.metin_koy(self.calisan, "")
            self.calisan.grid_remove()
            self.calisan_durum.configure(text="Motor kapalı." if durum == "kapali" else "Okunuyor…", text_color=R["soluk"])
        self.nabiz()

    def nabiz(self):
        """Açıkken yavaş nabız halkası; pencere gizliyken ya da animasyon kapalıyken durur (CPU boşta kalsın)."""
        calismali = self.durum == "acik" and self.ayarlar["animasyon"] and self.winfo_viewable()
        if not calismali:
            if self.nabiz_id:
                self.after_cancel(self.nabiz_id)
                self.nabiz_id = None
            if self.faz is not None:
                self.faz = None
                self.dugme_ciz()
            return
        if self.nabiz_id is None:
            self.faz = -1
            self.nabiz_adim()

    def nabiz_adim(self):
        self.nabiz_id = None
        if not (self.durum == "acik" and self.ayarlar["animasyon"] and self.winfo_viewable()):
            return self.nabiz()
        self.faz = (self.faz + 1) % 30
        self.dugme_ciz()
        self.nabiz_id = self.after(90, self.nabiz_adim)

    def not_goster(self, metin):
        """Geçici bilgi notu: birkaç saniye sonra solarak kaybolur."""
        self.not_yazi.configure(text=metin, text_color=R["vurgu_yazi"])
        self.not_yazi.pack(pady=(6, 0))
        self.pencere_uydur()
        no = self.not_no = getattr(self, "not_no", 0) + 1

        def sol():
            if self.not_no == no:
                self.tween(500, lambda t: self.not_yazi.configure(text_color=karis(R["vurgu_yazi"], R["zemin"], t)),
                           lambda: self.not_no == no and (self.not_yazi.pack_forget(), self.pencere_uydur()), anahtar="not")
        self.after(7000, sol)

    def hata_goster(self, metin, cikti=""):
        self.hata_yazi.configure(text=metin)
        if cikti:
            self.metin_koy(self.hata_cikti, cikti)
            self.hata_cikti.grid(row=1, column=0, columnspan=2, sticky="ew", padx=10, pady=(0, 10))
        else:
            self.hata_cikti.grid_remove()
        self.hata.grid()
        self.pencere_uydur()
        self.govde._parent_canvas.yview_moveto(0)

    def hata_gizle(self):
        if self.hata.winfo_ismapped():
            self.hata.grid_remove()
            self.pencere_uydur()

    def ozet_guncelle(self):
        try:
            tum, _ = c.kapsam(self.ayarlar, self.katalog)
            n = sum(1 for u in self.ayarlar["uygulamalar"] if u.get("acik"))
            self.kutu["uyg"]["ozet"].configure(text=f"{n} açık · {'tüm siteler' if tum else 'yalnız bunlar'}", text_color=R["soluk"])
            self.kapsam_yazi.configure(text="●  Tüm sitelere uygulanıyor" if tum else "●  Yalnız açık uygulamalara uygulanıyor",
                                       text_color=R["vurgu_yazi"])
        except ValueError as e:
            self.kutu["uyg"]["ozet"].configure(text="Hiçbiri açık değil", text_color=R["hata"])
            self.kapsam_yazi.configure(text=str(e), text_color=R["hata"])
        self.kutu["dns"]["ozet"].configure(text=next(d["ad"] for d in self.katalog["dns"] if d["id"] == self.ayarlar["dns"]))

    def ayar_degisti(self, yeniden_baslat=True):
        """Tek ayar kaynağı: her değişiklik kaydedilir, ekran ve tepsi yenilenir, çalışıyorsa yeni komutla yeniden başlar."""
        c.ayar_kaydet(self.ayarlar)
        self.uygulamalari_ciz()
        self.dns_var.set(self.ayarlar["dns"])
        self.profil_menu.set(next(p["ad"] for p in self.katalog["profiller"] if p["id"] == self.ayarlar["profil"]))
        self.metin_koy(self.komut, c.komut_metni(self.ayarlar, self.katalog))
        self.ozet_guncelle()
        self.tepsi.update_menu()
        self.panel_uydur()
        if yeniden_baslat and self.durum != "kapali":
            self.calis.durdur()
            self.durum = "kapali"
            if self.baslat():
                self.not_goster("Değişiklik uygulandı. Açık tarayıcı ve uygulamaları kapatıp yeniden aç.")

    # ---------- eylemler ----------

    def baslat(self):
        self.hata_gizle()
        if c.baska_calisiyor():
            self.goster()
            self.baska_uyari.grid()
            self.durum_ayarla("kapali")  # yeniden başlatma buradan dönerse ekran "Açık" kalmasın
            self.pencere_uydur()
            return False
        try:
            exe = c.motor_hazirla()
            args = c.komut_uret(self.ayarlar, self.katalog)
            c.blacklist_yaz(self.ayarlar, self.katalog)
            self.calis.baslat(exe, args)
        except (ValueError, c.MotorHatasi) as e:
            self.hata_goster(str(e))
            self.durum_ayarla("kapali")
            return False
        except OSError as e:
            self.hata_goster("Motor açılamadı. Uygulamayı yönetici izniyle açtığından emin ol.", str(e))
            self.durum_ayarla("kapali")
            return False
        self.baslatma_no += 1
        no, proc = self.baslatma_no, self.calis.proc
        self.durum_ayarla("basliyor")
        self.after(1000, lambda: self.onayla(no))
        # ~1,5 sn sonra gerçek komut satırını Windows'tan oku (PowerShell yavaş; arka planda).
        self.after(1500, lambda: threading.Thread(target=self.calisan_oku, args=(no, proc, args), daemon=True).start())
        return True

    def onayla(self, no):
        if no == self.baslatma_no and self.durum == "basliyor" and self.calis.calisiyor():
            self.durum_ayarla("acik")

    def calisan_oku(self, no, proc, args):
        satir = c.calisan_komut_oku(proc.pid)
        self.q.put(lambda: self.calisan_goster(no, proc, satir, args))

    def calisan_goster(self, no, proc, satir, args):
        if no != self.baslatma_no or self.calis.proc is not proc or not self.calis.calisiyor():
            return
        eslesti = c.komut_eslesiyor(satir, args)
        c.calisan_kaydet(proc.pid, satir, eslesti)
        self.calisan_durum.configure(text=f"✓ Üretilen komutla aynı (PID {proc.pid})" if eslesti else
                                     f"✗ Üretilen komuttan farklı ya da okunamadı (PID {proc.pid})",
                                     text_color=R["vurgu_yazi"] if eslesti else R["hata"])
        self.metin_koy(self.calisan, satir or "(boş)")
        self.calisan.grid(row=16, column=0, sticky="ew", padx=18, pady=(4, 0))
        if self.gelismis.winfo_ismapped():
            self.katla(self.gelismis, self.gelismis_ic, True)

    def durdur(self):
        self.calis.durdur()
        self.durum_ayarla("kapali")

    def ac_kapa(self):
        self.durdur() if self.durum != "kapali" else self.baslat()

    def dns_sec(self, kimlik):
        if self.ayarlar["dns"] != kimlik:
            self.ayarlar["dns"] = kimlik
            self.ayar_degisti()

    def profil_sec(self, ad):
        self.ayarlar["profil"] = self.profil_adlari[ad]
        self.ayar_degisti()

    def calisana_don(self):
        self.ayarlar["profil"] = self.katalog["profiller"][0]["id"]
        self.ayarlar["dns"] = self.katalog["dns"][0]["id"]
        self.ayar_degisti()

    def uyg_degis(self, i):
        self.ayarlar["uygulamalar"][i]["acik"] = not self.ayarlar["uygulamalar"][i].get("acik")
        self.ayar_degisti()

    def uyg_kaldir(self, i):
        del self.ayarlar["uygulamalar"][i]
        self.ayar_degisti()

    def alanlari_kaydet(self, i, kutu):
        self.ayarlar["uygulamalar"][i]["alanlar"] = c.alan_temizle(kutu.get("1.0", "end"))
        self.ayar_degisti()

    def otomatik_degis(self):
        if not c.otomatik_ayarla(bool(self.oto.get())):
            self.hata_goster("Windows açılış ayarı değiştirilemedi. Uygulama yönetici izniyle mi açık?")
        (self.oto.select if c.otomatik_durum() else self.oto.deselect)()

    def animasyon_degis(self):
        self.ayarlar["animasyon"] = bool(self.anim.get())
        c.ayar_kaydet(self.ayarlar)
        self.nabiz()

    def gorunum_degis(self, deger):
        self.ayarlar["gorunum"] = {"Koyu": "koyu", "Açık": "acik"}.get(deger, "sistem")
        c.ayar_kaydet(self.ayarlar)
        ctk.set_appearance_mode({"koyu": "dark", "acik": "light"}.get(self.ayarlar["gorunum"], "system"))
        self.after(30, self.dugme_ciz)  # düğme resmi temaya göre yeniden çizilir (önbellek anahtarında tema var)

    def baskasini_durdur(self):
        if c.baskasini_durdur():
            self.baska_uyari.grid_remove()
            self.pencere_uydur()
        else:
            self.hata_goster("Çalışan motor durdurulamadı. Onu açtığın pencereyi kapat.")

    def gelismis_ac_kapa(self):
        ac = not self.gelismis.winfo_ismapped()
        self.gelismis_dugme.configure(text="Gelişmiş  ▾" if ac else "Gelişmiş  ▸")
        self.katla(self.gelismis, self.gelismis_ic, ac)

    def pencere(self, baslik, boyut):
        p = ctk.CTkToplevel(self, fg_color=R["zemin"])
        p.title(baslik)
        p.geometry(boyut)
        p.transient(self)
        p.grid_columnconfigure(0, weight=1)
        p.after(150, lambda: (p.lift(), p.focus_force()))
        p.after(300, lambda: p.iconbitmap(self.ico))
        return p

    def ekle_penceresi(self):
        p = self.pencere("Uygulama ekle", "400x500")
        ctk.CTkLabel(p, text="Hazır listeden", font=F(15, True), text_color=R["yazi"]).grid(row=0, column=0, sticky="w", padx=20, pady=(18, 6))
        hazir = ctk.CTkFrame(p, fg_color="transparent")
        hazir.grid(row=1, column=0, sticky="ew", padx=20)
        var = {g["id"] for g in self.ayarlar["uygulamalar"]}
        eksik = [u for u in self.katalog["uygulamalar"] if u["id"] not in var]

        def katalogdan(u):
            self.ayarlar["uygulamalar"].append({"id": u["id"], "acik": True})
            self.ayar_degisti()
            p.destroy()
        for i, u in enumerate(eksik):
            self.ikincil(hazir, "+  " + u["ad"], partial(katalogdan, u), 150).grid(row=i // 2, column=i % 2, padx=(0, 8), pady=4, sticky="w")
        if not eksik:
            ctk.CTkLabel(hazir, text="Hazır listedekilerin hepsi zaten ekli.", font=F(12), text_color=R["soluk"]).grid(row=0, column=0, sticky="w")

        ctk.CTkLabel(p, text="Kendin ekle", font=F(15, True), text_color=R["yazi"]).grid(row=2, column=0, sticky="w", padx=20, pady=(22, 6))
        ad = ctk.CTkEntry(p, placeholder_text="Uygulamanın adı", height=34, font=F(13), fg_color=R["kart"], border_color=R["kenar"], text_color=R["yazi"])
        ad.grid(row=3, column=0, sticky="ew", padx=20)
        tarayici = ctk.CTkCheckBox(p, text="Bu bir tarayıcı (tüm sitelere uygulanır)", font=F(13), text_color=R["yazi"],
                                   fg_color=R["vurgu"], hover_color=R["vurgu_yazi"], border_color=R["soluk"], checkmark_color=KOMUR)
        tarayici.grid(row=4, column=0, sticky="w", padx=20, pady=(12, 8))
        ctk.CTkLabel(p, text="Adresleri (her satıra bir tane, ör. ornek.com):", font=F(12), text_color=R["soluk"]).grid(row=5, column=0, sticky="w", padx=20)
        alanlar = ctk.CTkTextbox(p, height=110, font=F(13), fg_color=R["kart"], text_color=R["yazi"], border_width=1, border_color=R["kenar"])
        alanlar.grid(row=6, column=0, sticky="ew", padx=20, pady=(4, 0))
        uyari = ctk.CTkLabel(p, text="", font=F(12), text_color=R["hata"])
        uyari.grid(row=7, column=0, sticky="w", padx=20)

        def ekle():
            liste = c.alan_temizle(alanlar.get("1.0", "end"))
            if not ad.get().strip():
                uyari.configure(text="Bir ad yaz.")
            elif not tarayici.get() and not liste:
                uyari.configure(text="En az bir adres yaz ya da tarayıcı olarak işaretle.")
            else:
                self.ayarlar["uygulamalar"].append({"id": f"ozel-{int(time.time() * 1000)}", "ad": ad.get().strip(),
                                                    "tur": "tarayici" if tarayici.get() else "alan", "alanlar": liste, "acik": True})
                self.ayar_degisti()
                p.destroy()
        ctk.CTkButton(p, text="Ekle", height=38, corner_radius=12, font=F(14, True), fg_color=R["dugme"], hover_color=R["dugme_ust"],
                      text_color=R["dugme_yazi"], command=ekle).grid(row=8, column=0, sticky="ew", padx=20, pady=(8, 20))

    def hakkinda(self):
        p = self.pencere("Hakkında ve lisanslar", "560x640")
        p.grid_rowconfigure(3, weight=1)
        ctk.CTkLabel(p, text=c.BASLIK, font=F(20, True), text_color=R["yazi"]).grid(row=0, column=0, sticky="w", padx=20, pady=(18, 0))
        ctk.CTkLabel(p, font=F(12), text_color=R["yazi"], justify="left", wraplength=510, anchor="w", text=(
            f"{c.BASLIK}, aşağıdaki açık kaynak projeleri kullanan bir arayüzdür. Engel aşma motoru {c.BASLIK}'in "
            "yazarına ait değildir; değiştirilmeden gömülüdür.\n\n"
            "• GoodbyeDPI v0.2.3rc3 — ValdikSS — github.com/ValdikSS/GoodbyeDPI — Apache License 2.0\n"
            "• WinDivert — basil00 — github.com/basil00/WinDivert — GNU LGPL v3 (kaynak kodu bu adreste)\n"
            "• GoodbyeDPI içindekiler: uthash (Troy D. Hanson, BSD), getline (The NetBSD Foundation, BSD)\n"
            "• Arayüz: CustomTkinter (Tom Schimansky, MIT), pystray (Moses Palmér, LGPL v3), Pillow (MIT-CMU), Python (PSF)\n"
            "• Türkiye için ayar önerileri goodbyedpi-0.2.3rc3-turkey paketindeki betiklerden alınmıştır.")
                     ).grid(row=1, column=0, sticky="ew", padx=20, pady=(8, 10))
        metinler = dict(c.lisanslar())
        kutu = self.salt_okunur(p, 300)
        kutu.configure(font=ctk.CTkFont(family="Consolas", size=11))
        secim = ctk.CTkOptionMenu(p, values=list(metinler), font=F(13), dropdown_font=F(13), width=260, height=32, corner_radius=10,
                                  fg_color=R["satir"], button_color=R["kenar"], button_hover_color=R["secili"], text_color=R["yazi"],
                                  dropdown_fg_color=R["kart"], dropdown_text_color=R["yazi"], dropdown_hover_color=R["secili"],
                                  command=lambda ad: self.metin_koy(kutu, metinler[ad]))
        secim.grid(row=2, column=0, sticky="w", padx=20)
        kutu.grid(row=3, column=0, sticky="nsew", padx=20, pady=(8, 18))
        secim.set("LICENSE-goodbyedpi.txt")
        self.metin_koy(kutu, metinler["LICENSE-goodbyedpi.txt"])

    def goster(self):
        self.deiconify()
        self.lift()
        self.focus_force()
        self.after(50, self.nabiz)

    def gizle(self):
        self.withdraw()
        self.nabiz()
        if not self.bildirildi:
            self.bildirildi = True
            self.tepsi.notify("Uygulama arka planda çalışıyor. Simgeye tıklayarak açabilirsin.", c.BASLIK)

    def cikis(self):
        if self.durum != "kapali":
            self.durdur()
        self.tepsi.stop()
        self.destroy()

    def dongu(self):
        self.after(100, self.dongu)  # önce yeniden kur: aşağıda bir hata çıksa bile döngü ölmesin
        while not self.q.empty():
            self.q.get()()
        self.tik += 1
        if self.tik % 10 == 0:
            if k32.WaitForSingleObject(self.olay, 0) == 0:  # ikinci kopya "öne gel" dedi
                self.goster()
            if self.durum != "kapali" and not self.calis.calisiyor():
                cikti = self.calis.son_cikti()
                self.calis.durdur()  # proc temizlenir, calisan.txt silinir
                self.durum_ayarla("kapali")
                ipucu = "" if yonetici_mi() else " Yönetici izni yok: uygulamayı kapatıp yeniden aç, 'Evet'e bas."
                self.hata_goster("Motor kendiliğinden kapandı." + ipucu, cikti or "(çıktı yok)")


def main():
    if not c.windows_64bit():
        mesaj(f"{c.BASLIK} yalnız 64 bit (x64) Windows'ta çalışır.")
        return
    if not GELISTIRME and not yonetici_mi():
        yukselt()
        return
    olay = tek_kopya()
    if olay is None:
        return
    Uygulama(olay, tepside="--tray" in sys.argv).mainloop()


if __name__ == "__main__":
    main()
