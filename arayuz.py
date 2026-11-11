"""GoodbyeDPI Arayüz: pencere + tepsi simgesi. Mantık cekirdek.py'de."""
import ctypes
import os
import queue
import subprocess
import sys
import time
from functools import partial
from tkinter import filedialog

import customtkinter as ctk
import pystray
from PIL import Image, ImageDraw

import cekirdek as c

BASLIK = "GoodbyeDPI Arayüz"
OLAY_ADI = "Local\\GoodbyeDPI-Arayuz-tek-kopya"
R = dict(zemin="#0f1115", kart="#171a21", kenar="#262b35", satir="#1d2129", yazi="#e9ebef", soluk="#8a919d",
         vurgu="#22c55e", vurgu_koyu="#16a34a", kapali="#262b35", kapali_kenar="#363c48", hata="#f87171")
k32 = ctypes.WinDLL("kernel32", use_last_error=True)
k32.CreateEventW.restype = ctypes.c_void_p
k32.CreateEventW.argtypes = [ctypes.c_void_p, ctypes.c_bool, ctypes.c_bool, ctypes.c_wchar_p]
k32.SetEvent.argtypes = [ctypes.c_void_p]
k32.WaitForSingleObject.argtypes = [ctypes.c_void_p, ctypes.c_uint32]


def F(boyut, kalin=False):
    return ctk.CTkFont(family="Segoe UI", size=boyut, weight="bold" if kalin else "normal")


def guc_resmi(boyut, renk, zemin=None):
    """Güç simgesi; 4 kat büyük çizilip küçültülür ki kenarlar yumuşak olsun."""
    n = boyut * 4
    im = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    if zemin:
        d.ellipse((0, 0, n - 1, n - 1), fill=zemin)
    r, w, m = n * (0.26 if zemin else 0.34), int(n * (0.085 if zemin else 0.075)), n / 2
    d.arc((m - r, m - r, m + r, m + r), start=-55, end=235, fill=renk, width=w)
    ust, alt = m - r - w * 0.4, m - r * 0.1
    d.line((m, ust, m, alt), fill=renk, width=w)
    for y in (ust, alt):
        d.ellipse((m - w / 2, y - w / 2, m + w / 2, y + w / 2), fill=renk)
    return im.resize((boyut, boyut), Image.LANCZOS)


def dugme_resmi(boyut, acik, uzerinde):
    """Büyük yuvarlak aç/kapat düğmesi: dış halka + iç daire + güç simgesi."""
    n = boyut * 2
    im = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    halka = ("#1f6b3c" if acik else "#2f3540") if not uzerinde else ("#2b8a4f" if acik else "#3d4452")
    ic = (R["vurgu"] if acik else "#20242c") if not uzerinde else ("#2fd36a" if acik else "#262b34")
    d.ellipse((0, 0, n - 1, n - 1), fill=halka)
    p = int(n * 0.06)
    d.ellipse((p, p, n - 1 - p, n - 1 - p), fill=ic)
    simge = guc_resmi(int(n * 0.42), "white" if acik else R["soluk"])
    im.alpha_composite(simge, ((n - simge.width) // 2, (n - simge.height) // 2))
    return im.resize((boyut, boyut), Image.LANCZOS)


def yonetici_mi():
    try:
        return bool(ctypes.windll.shell32.IsUserAnAdmin())
    except OSError:
        return False


def mesaj(metin):
    ctypes.windll.user32.MessageBoxW(None, metin, BASLIK, 0x40)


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
        self.olay, self.q, self.tik, self.acik, self.bildirildi = olay, queue.Queue(), 0, False, False
        self.katalog = c.katalog_yukle()
        self.ayarlar = c.ayar_yukle(self.katalog)
        self.calis = c.Calistirici()
        self.title(BASLIK)
        self.geometry("500x860")
        self.minsize(460, 560)
        self.protocol("WM_DELETE_WINDOW", self.gizle)
        os.makedirs(c.VERI, exist_ok=True)
        ico = os.path.join(c.VERI, "simge.ico")
        guc_resmi(256, "white", R["vurgu"]).save(ico, sizes=[(16, 16), (32, 32), (48, 48), (256, 256)])
        self.after(300, lambda: self.iconbitmap(ico))  # CTk kendi simgesini 200 ms sonra koyuyor; üstüne yazılır
        self.kur()
        self.tepsi = pystray.Icon(c.AD, guc_resmi(64, "white", R["kapali_kenar"]), BASLIK, menu=self.tepsi_menu())
        self.tepsi.run_detached()
        self.ayar_degisti(yeniden_baslat=False)
        self.durum_guncelle()
        self.after(100, self.dongu)
        if not self.ayarlar.get("exe"):
            self.after(200, self.klasor_sor)
        elif c.baska_calisiyor():
            self.baska_uyari.grid()
        elif tepside:
            self.withdraw()
            self.baslat()

    # ---------- arayüz kurulumu ----------

    def kart(self, satir, baslik, alt=None):
        k = ctk.CTkFrame(self.govde, fg_color=R["kart"], corner_radius=16, border_width=1, border_color=R["kenar"])
        k.grid(row=satir, column=0, sticky="ew", padx=20, pady=(0, 14))
        k.grid_columnconfigure(0, weight=1)
        if baslik:
            ctk.CTkLabel(k, text=baslik, font=F(16, True), text_color=R["yazi"]).grid(row=0, column=0, sticky="w", padx=18, pady=(14, 0))
        if alt:
            ctk.CTkLabel(k, text=alt, font=F(12), text_color=R["soluk"]).grid(row=1, column=0, sticky="w", padx=18)
        return k

    def kur(self):
        self.govde = ctk.CTkScrollableFrame(self, fg_color=R["zemin"], scrollbar_button_color=R["kenar"])
        self.govde.pack(fill="both", expand=True)
        self.govde.grid_columnconfigure(0, weight=1)

        bas = ctk.CTkFrame(self.govde, fg_color="transparent")
        bas.grid(row=0, column=0, sticky="ew", padx=22, pady=(18, 0))
        ctk.CTkLabel(bas, text="GoodbyeDPI", font=F(22, True), text_color=R["yazi"]).pack(anchor="w")
        ctk.CTkLabel(bas, text="Engellenen sitelere ve uygulamalara erişim", font=F(13), text_color=R["soluk"]).pack(anchor="w")

        guc = ctk.CTkFrame(self.govde, fg_color="transparent")
        guc.grid(row=1, column=0, pady=(18, 18))
        # Düğme resim olarak çizilir: CTkButton bu sürümde yuvarlak yerine yatay hap şekli veriyordu.
        self.img = {(a, h): ctk.CTkImage(dugme_resmi(320, a, h), size=(160, 160)) for a in (True, False) for h in (True, False)}
        self.guc = ctk.CTkLabel(guc, text="", cursor="hand2")
        self.guc.pack()
        self.guc.bind("<Button-1>", lambda e: self.ac_kapa())
        self.guc.bind("<Enter>", lambda e: self.guc.configure(image=self.img[(self.acik, True)]))
        self.guc.bind("<Leave>", lambda e: self.guc.configure(image=self.img[(self.acik, False)]))
        self.bind("<Control-Return>", lambda e: self.ac_kapa())  # klavyeyle aç/kapat
        self.durum = ctk.CTkLabel(guc, text="", font=F(19, True))
        self.durum.pack(pady=(14, 0))
        self.durum_alt = ctk.CTkLabel(guc, text="", font=F(12), text_color=R["soluk"])
        self.durum_alt.pack()

        # Uyarı ve hata kartları: grid_remove ile saklanır, yerleri korunur.
        self.baska_uyari = ctk.CTkFrame(self.govde, fg_color=R["kart"], corner_radius=14, border_width=1, border_color="#a16207")
        self.baska_uyari.grid(row=2, column=0, sticky="ew", padx=20, pady=(0, 14))
        self.baska_uyari.grid_columnconfigure(0, weight=1)
        ctk.CTkLabel(self.baska_uyari, text="GoodbyeDPI zaten başka bir yerden çalışıyor.\nBuradan yönetmek için önce onu durdur.",
                     font=F(13), text_color=R["yazi"], justify="left").grid(row=0, column=0, sticky="w", padx=16, pady=12)
        ctk.CTkButton(self.baska_uyari, text="Durdur", width=84, font=F(13, True), fg_color="#a16207", hover_color="#854d0e",
                      command=self.baskasini_durdur).grid(row=0, column=1, padx=14)
        self.baska_uyari.grid_remove()

        self.hata = ctk.CTkFrame(self.govde, fg_color="#241619", corner_radius=14, border_width=1, border_color="#7f1d1d")
        self.hata.grid(row=3, column=0, sticky="ew", padx=20, pady=(0, 14))
        self.hata.grid_columnconfigure(0, weight=1)
        self.hata_yazi = ctk.CTkLabel(self.hata, text="", font=F(13), text_color=R["hata"], justify="left", wraplength=360)
        self.hata_yazi.grid(row=0, column=0, sticky="w", padx=16, pady=12)
        ctk.CTkButton(self.hata, text="✕", width=30, height=30, fg_color="transparent", hover_color="#3a1d22",
                      text_color=R["hata"], command=self.hata.grid_remove).grid(row=0, column=1, padx=8, sticky="n", pady=8)
        self.hata_cikti = ctk.CTkTextbox(self.hata, height=80, font=ctk.CTkFont(family="Consolas", size=11),
                                         fg_color="#1a1013", text_color="#e5b4b4", wrap="word")
        self.hata.grid_remove()

        uk = self.kart(4, "Uygulamalar", "Açık olanlarda engeller aşılır")
        ctk.CTkButton(uk, text="+  Ekle", width=86, height=32, corner_radius=10, font=F(13, True), fg_color=R["satir"],
                      hover_color=R["kenar"], text_color=R["yazi"], command=self.ekle_penceresi).grid(row=0, column=1, rowspan=2, padx=16, pady=(14, 0))
        self.uyg_liste = ctk.CTkFrame(uk, fg_color="transparent")
        self.uyg_liste.grid(row=2, column=0, columnspan=2, sticky="ew", padx=10, pady=(10, 0))
        self.uyg_liste.grid_columnconfigure(0, weight=1)
        self.kapsam_yazi = ctk.CTkLabel(uk, text="", font=F(12, True), anchor="w")
        self.kapsam_yazi.grid(row=3, column=0, columnspan=2, sticky="ew", padx=18, pady=(6, 14))

        dk = self.kart(5, "DNS", "Site adreslerini kim bulsun")
        self.dns_var = ctk.StringVar(value=self.ayarlar["dns"])
        liste = ctk.CTkFrame(dk, fg_color="transparent")
        liste.grid(row=2, column=0, sticky="ew", padx=18, pady=(10, 12))
        for i, d in enumerate(self.katalog["dns"]):
            ctk.CTkRadioButton(liste, text=d["ad"], value=d["id"], variable=self.dns_var, font=F(14), text_color=R["yazi"],
                               fg_color=R["vurgu"], hover_color=R["vurgu_koyu"], border_color=R["kapali_kenar"],
                               radiobutton_width=20, radiobutton_height=20,
                               command=lambda: self.dns_sec(self.dns_var.get())).grid(row=2 * i, column=0, sticky="w", pady=(6, 0))
            ctk.CTkLabel(liste, text=d["aciklama"], font=F(12), text_color=R["soluk"], height=16).grid(row=2 * i + 1, column=0, sticky="w", padx=(29, 0), pady=(0, 4))

        self.gelismis_dugme = ctk.CTkButton(self.govde, text="", fg_color="transparent", hover_color=R["kart"],
                                            text_color=R["soluk"], font=F(13, True), anchor="w", command=self.gelismis_ac_kapa)
        self.gelismis_dugme.grid(row=6, column=0, sticky="w", padx=14, pady=(0, 8))
        self.gelismis = self.kart(7, None)
        self.gelismis_kur(self.gelismis)
        self.gelismis.grid_remove()
        self.gelismis_dugme.configure(text="Gelişmiş  ▸")
        ctk.CTkFrame(self.govde, fg_color="transparent", height=8).grid(row=8, column=0)

    def etiket(self, ust, metin, satir, ilk=False):
        ctk.CTkLabel(ust, text=metin, font=F(13, True), text_color=R["yazi"]).grid(row=satir, column=0, columnspan=2, sticky="w", padx=18, pady=(16 if ilk else 18, 4))

    def gelismis_kur(self, g):
        g.grid_columnconfigure(1, weight=0)
        ikincil = dict(fg_color=R["satir"], hover_color=R["kenar"], text_color=R["yazi"], font=F(13), corner_radius=10, height=32)

        self.etiket(g, "Engel aşma ayarı", 1, ilk=True)
        self.profil_adlari = {p["ad"]: p["id"] for p in self.katalog["profiller"]}
        self.profil_menu = ctk.CTkOptionMenu(g, values=list(self.profil_adlari), font=F(13), dropdown_font=F(13), width=220, height=32,
                                             fg_color=R["satir"], button_color=R["kenar"], button_hover_color=R["kapali_kenar"],
                                             dropdown_fg_color=R["satir"], command=self.profil_sec)
        self.profil_menu.grid(row=2, column=0, sticky="w", padx=18)
        ctk.CTkLabel(g, text="Çalışmıyorsa sıradakini dene.", font=F(12), text_color=R["soluk"]).grid(row=3, column=0, sticky="w", padx=18, pady=(4, 0))
        ctk.CTkButton(g, text="Çalışan ayara dön", width=170, command=self.calisana_don, **ikincil).grid(row=4, column=0, sticky="w", padx=18, pady=(10, 0))

        self.oto = ctk.CTkSwitch(g, text="Windows açılınca başlat", font=F(13), text_color=R["yazi"], progress_color=R["vurgu"],
                                 command=self.otomatik_degis)
        self.oto.grid(row=5, column=0, columnspan=2, sticky="w", padx=18, pady=(20, 0))
        if c.otomatik_durum():
            self.oto.select()

        self.etiket(g, "GoodbyeDPI klasörü", 6)
        satir = ctk.CTkFrame(g, fg_color="transparent")
        satir.grid(row=7, column=0, columnspan=2, sticky="ew", padx=18)
        satir.grid_columnconfigure(0, weight=1)
        self.yol = ctk.CTkEntry(satir, font=F(12), height=32, fg_color=R["satir"], border_color=R["kenar"])
        self.yol.grid(row=0, column=0, sticky="ew")
        ctk.CTkButton(satir, text="Değiştir", width=84, command=self.klasor_sec, **ikincil).grid(row=0, column=1, padx=(8, 0))

        self.etiket(g, "Kendi eklediklerin", 8)
        self.ozel_liste = ctk.CTkFrame(g, fg_color="transparent")
        self.ozel_liste.grid(row=9, column=0, columnspan=2, sticky="ew", padx=18)
        self.ozel_liste.grid_columnconfigure(0, weight=1)

        self.etiket(g, "Komut satırı", 10)
        self.komut = ctk.CTkTextbox(g, height=96, font=ctk.CTkFont(family="Consolas", size=12), fg_color=R["satir"],
                                    border_width=1, border_color=R["kenar"], wrap="word")
        self.komut.grid(row=11, column=0, columnspan=2, sticky="ew", padx=18)
        self.komut.bind("<Key>", lambda e: None if (e.state & 4 and e.keysym.lower() in ("c", "a")) else "break")  # salt okunur, kopyalanabilir
        ctk.CTkButton(g, text="Kopyala", width=84, command=lambda: (self.clipboard_clear(), self.clipboard_append(self.komut.get("1.0", "end").strip())),
                      **ikincil).grid(row=12, column=0, sticky="w", padx=18, pady=(8, 0))

        self.etiket(g, "Bilinmesi gerekenler", 13)
        ctk.CTkLabel(g, font=F(12), text_color=R["soluk"], justify="left", wraplength=400, anchor="w",
                     text="• DNS seçimi listeye bakmaz, bütün programları etkiler.\n"
                          "• Discord sesli sohbeti ve Roblox oyun içi bağlantısı bu listeye girmez.\n"
                          "• Discord ve Roblox adres listeleri eksik olabilir; kaynakları katalog.json içinde.\n"
                          "• Program bazında süzme yoktur; tarayıcı açıkken tüm sitelere uygulanır."
                     ).grid(row=14, column=0, columnspan=2, sticky="ew", padx=18, pady=(0, 16))

    def uygulamalari_ciz(self):
        for w in (*self.uyg_liste.winfo_children(), *self.ozel_liste.winfo_children()):
            w.destroy()
        liste = c.uygulamalar(self.ayarlar, self.katalog)
        for i, u in enumerate(liste):
            s = ctk.CTkFrame(self.uyg_liste, fg_color=R["satir"], corner_radius=12, height=48)
            s.grid(row=i, column=0, sticky="ew", pady=3)
            s.grid_columnconfigure(1, weight=1)
            renk = R["vurgu"] if u.get("acik") else R["kapali_kenar"]
            ctk.CTkLabel(s, text=(u.get("ad") or "?")[:1].upper(), width=30, height=30, corner_radius=8, fg_color=renk,
                         text_color="white", font=F(14, True)).grid(row=0, column=0, padx=(10, 10), pady=9)
            ad = ctk.CTkFrame(s, fg_color="transparent")
            ad.grid(row=0, column=1, sticky="w")
            ctk.CTkLabel(ad, text=u.get("ad", u["id"]), font=F(14), text_color=R["yazi"], height=18).pack(anchor="w")
            if u.get("tur") == "tarayici":
                ctk.CTkLabel(ad, text="tarayıcı · tüm siteler", font=F(11), text_color=R["soluk"], height=14).pack(anchor="w")
            sw = ctk.CTkSwitch(s, text="", width=46, progress_color=R["vurgu"], command=partial(self.uyg_degis, i))
            sw.grid(row=0, column=2, padx=(0, 4))
            if u.get("acik"):
                sw.select()
            ctk.CTkButton(s, text="✕", width=30, height=30, corner_radius=8, fg_color="transparent", hover_color=R["kenar"],
                          text_color=R["soluk"], font=F(13), command=partial(self.uyg_kaldir, i)).grid(row=0, column=3, padx=(0, 8))
        if not liste:
            ctk.CTkLabel(self.uyg_liste, text="Liste boş. “Ekle” ile uygulama ekle.", font=F(13), text_color=R["soluk"]).grid(row=0, column=0, sticky="w", padx=8, pady=6)

        ozel = [(i, u) for i, u in enumerate(self.ayarlar["uygulamalar"]) if u["id"].startswith("ozel-") and u.get("tur") == "alan"]
        for j, (i, u) in enumerate(ozel):
            ctk.CTkLabel(self.ozel_liste, text=u["ad"], font=F(12, True), text_color=R["soluk"]).grid(row=2 * j, column=0, sticky="w", pady=(4, 2))
            kutu = ctk.CTkTextbox(self.ozel_liste, height=60, font=F(12), fg_color=R["satir"], border_width=1, border_color=R["kenar"])
            kutu.insert("1.0", "\n".join(u.get("alanlar", [])))
            kutu.grid(row=2 * j + 1, column=0, sticky="ew")
            ctk.CTkButton(self.ozel_liste, text="Kaydet", width=72, height=30, fg_color=R["satir"], hover_color=R["kenar"],
                          font=F(12), command=partial(self.alanlari_kaydet, i, kutu)).grid(row=2 * j + 1, column=1, padx=(8, 0), sticky="n")
        if not ozel:
            ctk.CTkLabel(self.ozel_liste, text="Kendi eklediğin uygulama yok.", font=F(12), text_color=R["soluk"]).grid(row=0, column=0, sticky="w")

    def tepsi_menu(self):
        def is_(fn):
            return lambda icon, item: self.q.put(fn)  # pystray kendi iş parçacığında; Tk'ye kuyrukla geçilir
        dns = [pystray.MenuItem(d["ad"], is_(partial(self.dns_sec, d["id"])), radio=True,
                                checked=lambda item, k=d["id"]: self.ayarlar["dns"] == k) for d in self.katalog["dns"]]
        return pystray.Menu(
            pystray.MenuItem("Aç", is_(self.goster), default=True),
            pystray.MenuItem(lambda item: "Durdur" if self.acik else "Başlat", is_(self.ac_kapa)),
            pystray.MenuItem("DNS", pystray.Menu(*dns)),
            pystray.MenuItem("Çıkış", is_(self.cikis)))

    # ---------- durum ----------

    def durum_guncelle(self):
        a = self.acik
        self.guc.configure(image=self.img[(a, False)])
        self.durum.configure(text="Açık — engeller aşılıyor" if a else "Kapalı", text_color=R["vurgu"] if a else R["yazi"])
        self.durum_alt.configure(text="Kapatmak için düğmeye bas" if a else "Açmak için düğmeye bas")
        self.tepsi.icon = guc_resmi(64, "white", R["vurgu"] if a else R["kapali_kenar"])
        self.tepsi.title = f"{BASLIK} — {'Açık' if a else 'Kapalı'}"
        self.tepsi.update_menu()

    def hata_goster(self, metin, cikti=""):
        self.hata_yazi.configure(text=metin)
        if cikti:
            self.hata_cikti.configure(state="normal")
            self.hata_cikti.delete("1.0", "end")
            self.hata_cikti.insert("1.0", cikti)
            self.hata_cikti.configure(state="disabled")
            self.hata_cikti.grid(row=1, column=0, columnspan=2, sticky="ew", padx=12, pady=(0, 12))
        else:
            self.hata_cikti.grid_remove()
        self.hata.grid()
        self.govde._parent_canvas.yview_moveto(0)

    def ayar_degisti(self, yeniden_baslat=True):
        """Tek ayar kaynağı: her değişiklik kaydedilir, ekran ve tepsi yenilenir, çalışıyorsa yeni komutla yeniden başlar."""
        c.ayar_kaydet(self.ayarlar)
        self.uygulamalari_ciz()
        self.dns_var.set(self.ayarlar["dns"])
        self.profil_menu.set(next(p["ad"] for p in self.katalog["profiller"] if p["id"] == self.ayarlar["profil"]))
        self.yol.configure(state="normal")
        self.yol.delete(0, "end")
        self.yol.insert(0, self.ayarlar.get("exe") or "bulunamadı")
        self.yol.configure(state="readonly")
        self.komut.delete("1.0", "end")
        self.komut.insert("1.0", c.komut_metni(self.ayarlar, self.katalog))
        try:
            tum, _ = c.kapsam(self.ayarlar, self.katalog)
            self.kapsam_yazi.configure(text="●  Tüm sitelere uygulanıyor" if tum else "●  Yalnız açık uygulamalara uygulanıyor",
                                       text_color=R["vurgu"])
        except ValueError as e:
            self.kapsam_yazi.configure(text=str(e), text_color=R["hata"])
        self.tepsi.update_menu()
        if yeniden_baslat and self.acik:
            self.calis.durdur()
            self.acik = False
            self.baslat()

    # ---------- eylemler ----------

    def baslat(self):
        self.hata.grid_remove()
        exe = self.ayarlar.get("exe")
        if not exe or not os.path.isfile(exe):
            self.goster()
            self.klasor_sor()
            return
        if c.baska_calisiyor():
            self.goster()
            self.baska_uyari.grid()
            return
        try:
            args = c.komut_uret(self.ayarlar, self.katalog)
            c.blacklist_yaz(self.ayarlar, self.katalog)
            self.calis.baslat(exe, args)
        except ValueError as e:
            self.hata_goster(str(e))
        except OSError as e:
            self.hata_goster("GoodbyeDPI açılamadı. Yönetici izniyle açtığından emin ol.", str(e))
        else:
            self.acik = True
        self.durum_guncelle()

    def durdur(self):
        self.acik = False
        self.calis.durdur()
        self.durum_guncelle()

    def ac_kapa(self):
        self.durdur() if self.acik else self.baslat()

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
        istenen = bool(self.oto.get())
        if not c.otomatik_ayarla(istenen):
            self.hata_goster("Windows açılış ayarı değiştirilemedi. Uygulama yönetici izniyle mi açık?")
        (self.oto.select if c.otomatik_durum() else self.oto.deselect)()

    def baskasini_durdur(self):
        if c.baskasini_durdur():
            self.baska_uyari.grid_remove()
        else:
            self.hata_goster("Çalışan GoodbyeDPI durdurulamadı. Onu açtığın pencereyi kapat.")

    def exe_ayarla(self, klasor):
        exe = c.klasorden_exe(klasor) if klasor else None
        if exe:
            self.ayarlar["exe"] = exe
            self.ayar_degisti()
        return exe

    def klasor_sec(self):
        k = filedialog.askdirectory(parent=self, title="GoodbyeDPI klasörünü seç")
        if k and not self.exe_ayarla(k):
            self.hata_goster("Bu klasörde goodbyedpi.exe yok. İndirdiğin GoodbyeDPI klasörünü seç.")

    def klasor_sor(self):
        p = ctk.CTkToplevel(self, fg_color=R["zemin"])
        p.title("GoodbyeDPI bulunamadı")
        p.geometry("380x190")
        p.resizable(False, False)
        p.transient(self)
        ctk.CTkLabel(p, text="GoodbyeDPI bulunamadı", font=F(16, True), text_color=R["yazi"]).pack(pady=(22, 4))
        yazi = ctk.CTkLabel(p, text="İndirdiğin GoodbyeDPI klasörünü göster.", font=F(13), text_color=R["soluk"])
        yazi.pack()

        def sec():
            k = filedialog.askdirectory(parent=p, title="GoodbyeDPI klasörünü seç")
            if self.exe_ayarla(k):
                p.destroy()
            elif k:
                yazi.configure(text="Bu klasörde goodbyedpi.exe yok. Başka klasör dene.", text_color=R["hata"])
        ctk.CTkButton(p, text="Klasörü göster", width=170, height=38, corner_radius=12, font=F(14, True), fg_color=R["vurgu"],
                      hover_color=R["vurgu_koyu"], command=sec).pack(pady=20)
        p.after(150, lambda: (p.lift(), p.focus_force()))

    def ekle_penceresi(self):
        p = ctk.CTkToplevel(self, fg_color=R["zemin"])
        p.title("Uygulama ekle")
        p.geometry("420x540")
        p.transient(self)
        p.grid_columnconfigure(0, weight=1)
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
            ctk.CTkButton(hazir, text="+  " + u["ad"], height=32, corner_radius=10, fg_color=R["satir"], hover_color=R["kenar"],
                          font=F(13), command=partial(katalogdan, u)).grid(row=i // 2, column=i % 2, padx=(0, 8), pady=4, sticky="w")
        if not eksik:
            ctk.CTkLabel(hazir, text="Hazır listedekilerin hepsi zaten ekli.", font=F(12), text_color=R["soluk"]).grid(row=0, column=0, sticky="w")

        ctk.CTkLabel(p, text="Kendin ekle", font=F(15, True), text_color=R["yazi"]).grid(row=2, column=0, sticky="w", padx=20, pady=(22, 6))
        ad = ctk.CTkEntry(p, placeholder_text="Uygulamanın adı", height=34, font=F(13), fg_color=R["satir"], border_color=R["kenar"])
        ad.grid(row=3, column=0, sticky="ew", padx=20)
        tarayici = ctk.CTkCheckBox(p, text="Bu bir tarayıcı (tüm sitelere uygulanır)", font=F(13), fg_color=R["vurgu"],
                                   hover_color=R["vurgu_koyu"], border_color=R["kapali_kenar"])
        tarayici.grid(row=4, column=0, sticky="w", padx=20, pady=(12, 8))
        ctk.CTkLabel(p, text="Adresleri (her satıra bir tane, ör. ornek.com):", font=F(12), text_color=R["soluk"]).grid(row=5, column=0, sticky="w", padx=20)
        alanlar = ctk.CTkTextbox(p, height=120, font=F(13), fg_color=R["satir"], border_width=1, border_color=R["kenar"])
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
        ctk.CTkButton(p, text="Ekle", height=38, corner_radius=12, font=F(14, True), fg_color=R["vurgu"], hover_color=R["vurgu_koyu"],
                      command=ekle).grid(row=8, column=0, sticky="ew", padx=20, pady=(8, 20))
        p.after(150, lambda: (p.lift(), p.focus_force()))

    def gelismis_ac_kapa(self):
        if self.gelismis.winfo_ismapped():
            self.gelismis.grid_remove()
            self.gelismis_dugme.configure(text="Gelişmiş  ▸")
        else:
            self.gelismis.grid()
            self.gelismis_dugme.configure(text="Gelişmiş  ▾")

    def goster(self):
        self.deiconify()
        self.lift()
        self.focus_force()

    def gizle(self):
        self.withdraw()
        if not self.bildirildi:
            self.bildirildi = True
            self.tepsi.notify("Uygulama arka planda çalışıyor. Simgeye tıklayarak açabilirsin.", BASLIK)

    def cikis(self):
        if self.acik:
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
            if self.acik and not self.calis.calisiyor():
                self.acik = False
                cikti = self.calis.son_cikti()
                self.calis.proc = None
                self.durum_guncelle()
                ipucu = "" if yonetici_mi() else " Yönetici izni yok: uygulamayı kapatıp yeniden aç, 'Evet'e bas."
                self.hata_goster("GoodbyeDPI kendiliğinden kapandı." + ipucu, cikti or "(çıktı yok)")


def main():
    if "--yonetici-yok" not in sys.argv and not yonetici_mi():
        yukselt()
        return
    olay = tek_kopya()
    if olay is None:
        return
    ctk.set_appearance_mode("dark")
    Uygulama(olay, tepside="--tray" in sys.argv).mainloop()


if __name__ == "__main__":
    main()
