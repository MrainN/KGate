"""Çekirdek testleri: python test_cekirdek.py"""
import os
import re
import shutil
import subprocess
import tempfile
import xml.etree.ElementTree as ET

import cekirdek as c

K = c.katalog_yukle()
HEPSI = {"discord", "roblox", "chrome", "edge"}
TEMEL = ["-5", "--set-ttl", "5", "--dns-addr", "77.88.8.8", "--dns-port", "1253",
         "--dnsv6-addr", "2a02:6b8::feed:0ff", "--dnsv6-port", "1253"]


def ayar(**degis):
    a = c.varsayilan_ayarlar(K, HEPSI)
    a.update(degis)
    return a


def ac(a, *kimlikler):
    for g in a["uygulamalar"]:
        g["acik"] = g["id"] in kimlikler
    return a


# 1. Varsayılan ayar = turkey_dnsredir.cmd:15 ile birebir aynı.
a = ayar()
assert c.komut_uret(a, K) == TEMEL, c.komut_uret(a, K)
assert c.komut_metni(a, K) == "goodbyedpi.exe " + " ".join(TEMEL)
assert [g["acik"] for g in a["uygulamalar"]] == [True, True, True, False]  # Edge kapalı gelir

# 2. Tarayıcı kapalı, Discord+Roblox açık: --blacklist var, dosyada beklenen alanlar, tekrar yok.
with tempfile.TemporaryDirectory() as d:
    yol = os.path.join(d, "blacklist.txt")
    a = ac(ayar(), "discord", "roblox")
    a["uygulamalar"].append({"id": "ozel-1", "ad": "Tekrar", "tur": "alan", "alanlar": ["DISCORD.com", "https://x.y/z"], "acik": True})
    args = c.komut_uret(a, K, yol)
    assert args[-2:] == ["--blacklist", yol], args
    c.blacklist_yaz(a, K, yol)
    with open(yol, "rb") as f:
        ham = f.read()
    satirlar = ham.decode("ascii").split("\r\n")[:-1]
    beklenen = [x for u in K["uygulamalar"] if u["id"] in ("discord", "roblox") for x in u["alanlar"]] + ["x.y"]
    assert satirlar == beklenen, satirlar
    assert len(satirlar) == len(set(satirlar))
    assert b"\r\n" in ham and b"\n\n" not in ham

# 3. Bir tarayıcı açıksa liste verilmez (Edge tek başına da).
assert "--blacklist" not in c.komut_uret(ac(ayar(), "edge", "discord"), K)

# 4. Hiçbir şey açık değil: başlatma reddedilir.
for a in (ac(ayar(), ), ayar(uygulamalar=[])):
    try:
        c.komut_uret(a, K)
        raise AssertionError("reddedilmeliydi")
    except ValueError as e:
        assert str(e) == c.EN_AZ_BIR
assert c.komut_metni(ac(ayar()), K).startswith("(başlatılamaz")

# 5. Her profil x DNS birleşimi beklenen bayrakları üretir.
DNS = {
    "yandex": ["--dns-addr", "77.88.8.8", "--dns-port", "1253", "--dnsv6-addr", "2a02:6b8::feed:0ff", "--dnsv6-port", "1253"],
    "yandex-guvenli": ["--dns-addr", "77.88.8.88", "--dns-port", "1253", "--dnsv6-addr", "2a02:6b8::feed:bad", "--dnsv6-port", "1253"],
    "adguard": ["--dns-addr", "94.140.14.14", "--dns-port", "5353", "--dnsv6-addr", "2a10:50c0::ad1:ff", "--dnsv6-port", "5353"],
    "quad9": ["--dns-addr", "9.9.9.9", "--dns-port", "9953", "--dnsv6-addr", "2620:fe::fe", "--dnsv6-port", "9953"],
    "cloudflare": ["--dns-addr", "1.1.1.1", "--dns-port", "53", "--dnsv6-addr", "2606:4700:4700::1111", "--dnsv6-port", "53"],
    "cloudflare-5353": ["--dns-addr", "1.1.1.1", "--dns-port", "5353"],
    "yok": [],
}
PROFIL = {"p1": ["-5", "--set-ttl", "5"], "p2": ["--set-ttl", "3"], "p3": ["-5"], "p4": ["-9"]}
assert {d["id"] for d in K["dns"]} == set(DNS) and {p["id"] for p in K["profiller"]} == set(PROFIL)
for p, pb in PROFIL.items():
    for d, db in DNS.items():
        assert c.komut_uret(ayar(profil=p, dns=d), K) == pb + db, (p, d)

# 6. "yok" DNS: hiçbir dns bayrağı yok.
assert not any(x.startswith("--dns") for x in c.komut_uret(ayar(dns="yok"), K))

# 7. Alan adı temizleme.
assert c.alan_temizle("*.Discord.com, https://roblox.com/oyun\n a\n çay.com discord.com") == ["discord.com", "roblox.com"]

# 8. Otomatik başlatma görevi: geçerli XML, doğru alanlar (görev gerçekten kurulmaz).
x = ET.fromstring(c.gorev_xml(r"C:\Uygulama\a & b.exe", "--tray", "PC\\Ayşe").replace('encoding="UTF-16"', ""))
ns = {"t": "http://schemas.microsoft.com/windows/2004/02/mit/task"}
assert x.find(".//t:Command", ns).text == r"C:\Uygulama\a & b.exe"
assert x.find(".//t:RunLevel", ns).text == "HighestAvailable"
assert x.find(".//t:LogonTrigger/t:UserId", ns).text == "PC\\Ayşe"
assert x.find(".//t:ExecutionTimeLimit", ns).text == "PT0S"
komut, arg = c.otomatik_komut()
assert komut.lower().endswith("pythonw.exe") and arg.endswith("arayuz.py --tray"), (komut, arg)

# 9. Motor çıkarma: eksik/farklı dosya yazılır, aynısına dokunulmaz, kilitli ve farklıysa açık hata.
with tempfile.TemporaryDirectory() as d:
    kaynak, hedef = os.path.join(d, "k"), os.path.join(d, "h")
    os.makedirs(kaynak)
    for ad in c.MOTOR_DOSYALARI:
        with open(os.path.join(kaynak, ad), "wb") as f:
            f.write(ad.encode() * 100)
    exe = c.motor_hazirla(kaynak, hedef)
    assert exe == os.path.join(hedef, "goodbyedpi.exe") and sorted(os.listdir(hedef)) == sorted(c.MOTOR_DOSYALARI)
    gercek_replace = os.replace
    c.os.replace = lambda *a: (_ for _ in ()).throw(PermissionError("kilitli"))
    try:
        c.motor_hazirla(kaynak, hedef)  # hepsi aynı: hiç yazmaz, kilit sorun değil
        with open(os.path.join(hedef, "WinDivert.dll"), "wb") as f:
            f.write(b"eski")
        try:
            c.motor_hazirla(kaynak, hedef)
            raise AssertionError("kilitli + farklı hata vermeliydi")
        except c.MotorHatasi as e:
            assert "WinDivert.dll" in str(e)
        assert not os.path.exists(os.path.join(hedef, "WinDivert.dll.yeni"))
    finally:
        c.os.replace = gercek_replace
    c.motor_hazirla(kaynak, hedef)  # kilit yok: farklı dosya düzelir
    with open(os.path.join(hedef, "WinDivert.dll"), "rb") as f:
        assert f.read() == b"WinDivert.dll" * 100

# 10. Projedeki gerçek motor dosyaları ve lisanslar yerinde.
for ad in c.MOTOR_DOSYALARI:
    assert os.path.isfile(os.path.join(c.paket_klasoru(), "motor", ad)), ad
adlar = [a for a, _ in c.lisanslar()]
assert "LICENSE-goodbyedpi.txt" in adlar and "LICENSE-windivert.txt" in adlar, adlar

# 11. Windows'tan okunan komut satırı karşılaştırması.
args = c.komut_uret(ayar(), K)
satir = subprocess.list2cmdline([r"C:\ProgramData\KGate\motor\goodbyedpi.exe"] + args)
assert c.komut_eslesiyor(satir, args)
assert not c.komut_eslesiyor(satir.replace("1253", "53", 1), args)
assert not c.komut_eslesiyor("", args)

# 12. Simge yolu: ortam değişkeni + joker, birden çok sürümde en yenisi, eksik değişken ya da dosya yoksa None.
with tempfile.TemporaryDirectory() as d:
    kok = os.path.join(d, "a[b]")  # köşeli parantez joker sayılmamalı
    for i, surum in enumerate(("app-1.0", "app-2.0")):
        os.makedirs(os.path.join(kok, surum))
        yol = os.path.join(kok, surum, "X.exe")
        open(yol, "wb").close()
        os.utime(yol, (1000 + i, 1000 + i))
    os.environ["KGATE_TEST"] = kok
    assert c.simge_exe([r"%KGATE_TEST%\app-*\X.exe"]) == os.path.join(kok, "app-2.0", "X.exe")
    assert c.simge_exe([r"%KGATE_TEST%\yok\*.exe", r"%KGATE_TEST%\app-1.0\X.exe"]) == os.path.join(kok, "app-1.0", "X.exe")
    assert c.simge_exe([r"%KGATE_YOK_DEGISKEN%\app-*\X.exe"]) is None
    assert c.simge_exe([]) is None
    assert c.uygulama_exe({"exe": os.path.join(kok, "app-1.0", "X.exe")}) == os.path.join(kok, "app-1.0", "X.exe")
    assert c.uygulama_exe({"exe": os.path.join(kok, "silindi.exe")}) is None
    del os.environ["KGATE_TEST"]
    assert all("simge" in u for u in K["uygulamalar"])
assert K["uygulamalar"][-1]["id"] == "hepsi" and K["uygulamalar"][-1]["tur"] == "tarayici"

# 13. Simge çıkarma: gerçek bir exe (python) PNG verir, önbelleğe bir kez yazılır; simgesiz dosya None.
with tempfile.TemporaryDirectory() as d:
    import sys
    png = c.simge_cikar(sys.executable)
    assert png and png[:8] == b"\x89PNG\r\n\x1a\n", png[:8]
    v1 = c.simge_veri(sys.executable, d)
    assert v1.startswith("data:image/png;base64,") and len(os.listdir(d)) == 1
    assert c.simge_veri(sys.executable, d) == v1 and len(os.listdir(d)) == 1
    bos = os.path.join(d, "bos.exe")
    open(bos, "wb").close()
    assert c.simge_veri(bos, d) is None and c.simge_veri(None, d) is None


# 14. Katalog doğrulama: izin verilmeyen bayrak, bozuk IP, geçersiz port ve alan adı reddedilir.
import copy


def bozuk(degis):
    k = copy.deepcopy(K)
    degis(k)
    try:
        c.katalog_dogrula(k)
    except (ValueError, KeyError, TypeError):
        return
    raise AssertionError("reddedilmeliydi")


assert c.katalog_dogrula(copy.deepcopy(K)) is not None
bozuk(lambda k: k["profiller"][0]["bayraklar"].append("--blacklist"))
bozuk(lambda k: k["profiller"][0]["bayraklar"].append(r"C:\Users\x\kotu.txt"))
bozuk(lambda k: k["profiller"][0].__setitem__("bayraklar", ["-5", "--set-ttl", "5 & calc"]))
bozuk(lambda k: k["dns"][0].__setitem__("v4", "77.88.8.8 --blacklist x"))
bozuk(lambda k: k["dns"][0].__setitem__("v4", "999.1.1.1"))
bozuk(lambda k: k["dns"][0].__setitem__("v6", "77.88.8.8"))
bozuk(lambda k: k["dns"][0].__setitem__("v4_port", 70000))
bozuk(lambda k: k["dns"][0].__setitem__("v4_port", "1253"))
bozuk(lambda k: k["uygulamalar"][0]["alanlar"].append("kotu .com"))
bozuk(lambda k: k["uygulamalar"][0]["alanlar"].append("localhost"))
bozuk(lambda k: k["uygulamalar"][0].__setitem__("tur", "exe"))
bozuk(lambda k: k.__setitem__("profiller", []))
bozuk(lambda k: k.__setitem__("dns", "yandex"))

# 15. Ayar doğrulama: tanınmayan profil/DNS, bozuk giriş ve kötü alan adı süzülür.
kirli = {"profil": "../../kotu", "dns": "yok yok", "gorunum": "x", "animasyon": "evet",
         "uygulamalar": [{"id": "discord", "acik": 1, "alanlar": ["discord.com", "kotu adres", 5]},
                         {"id": "../kacis", "acik": True},
                         {"id": "ozel-1", "acik": True, "tur": "motor", "exe": r"C:\yok\yok.exe",
                          "ad": "x" * 200, "alanlar": "discord.com"},
                         "metin", {"acik": True}]}
t = c.ayar_dogrula(kirli, K)
assert "profil" not in t and "dns" not in t and t["gorunum"] == "sistem" and t["animasyon"] is True
assert [g["id"] for g in t["uygulamalar"]] == ["discord", "ozel-1"], t["uygulamalar"]
assert t["uygulamalar"][0] == {"id": "discord", "acik": True, "alanlar": ["discord.com"]}
assert "tur" not in t["uygulamalar"][1] and "exe" not in t["uygulamalar"][1]
assert t["uygulamalar"][1]["alanlar"] == [] and len(t["uygulamalar"][1]["ad"]) == 60
# Süzülen ayarla üretilen komut yine varsayılan: tanınmayan profil/DNS komuta giremez.
tam = {**c.varsayilan_ayarlar(K, HEPSI), **c.ayar_dogrula({"profil": "kotu", "dns": "kotu"}, K)}
assert c.komut_uret(tam, K) == TEMEL

# 16. Alan adı deseni: boşluk, iki nokta, tırnak, bayrak gibi şeyler listeye girmez.
assert c.alan_temizle("--blacklist C:\\x.txt\nornek.com\n-kotu.com\nkotu_.com\na.b") == ["ornek.com", "a.b"]
assert c.alan_temizle('a"b.com\nüç.com\n1.2.3.4:53\nx.com') == ["x.com"]  # tırnak, Türkçe harf, port reddedilir

# 17. Veri ağacı temizliği: bağlantılar (her derinlikte) ve izin listesi dışındakiler silinir,
# bağlantı hedefine dokunulmaz (dosya yerinde, izni değişmedi); izinli dosyalar kalır.
def yaz(yol, veri=b"x"):
    os.makedirs(os.path.dirname(yol), exist_ok=True)
    with open(yol, "wb") as f:
        f.write(veri)


def junction(bag, hedef):
    return subprocess.run(["cmd", "/c", "mklink", "/J", bag, hedef], capture_output=True).returncode == 0


def agac(kok, hedef):
    for ad in ("ayarlar.json", "blacklist.txt", "calisan.txt", "KGate.exe", "gorev.xml", "ayarlar.json.yeni", "x.dll"):
        yaz(os.path.join(kok, ad))
    for ad in c.MOTOR_DOSYALARI + ("version.dll", "goodbyedpi.exe.yeni"):
        yaz(os.path.join(kok, "motor", ad))
    yaz(os.path.join(kok, "motor", "alt", "derin", "z.dll"))
    yaz(os.path.join(kok, "simgeler", "a.png"))
    yaz(os.path.join(kok, "simgeler", "b.txt"))
    yaz(os.path.join(kok, "webview", "EBWebView", "Default", "f"))
    yaz(os.path.join(kok, "yabanci", "daha", "derin", "y.txt"))
    bagli = [junction(os.path.join(kok, "j"), hedef),
             junction(os.path.join(kok, "motor", "j"), hedef),
             junction(os.path.join(kok, "simgeler", "j.png"), hedef),  # izinli adlı ama bağlantı
             junction(os.path.join(kok, "webview", "EBWebView", "j"), hedef),
             junction(os.path.join(kok, "yabanci", "daha", "j"), hedef)]
    return all(bagli)


with tempfile.TemporaryDirectory() as d:
    hedef, kok = os.path.join(d, "hedef"), os.path.join(d, "veri")
    yaz(os.path.join(hedef, "h.txt"), b"dokunma")
    once = (c._sddl(hedef), c._sddl(os.path.join(hedef, "h.txt")))
    assert once[0] and once[1]

    # Kök korumalı bulundu (guvenilir): webview kalır, içine bakılmaz; 1.0.0'ın exe kopyası artık silinir.
    assert agac(kok, hedef)
    silinen = c.agac_temizle(kok, guvenilir=True)
    assert sorted(os.listdir(kok)) == ["ayarlar.json", "blacklist.txt", "calisan.txt",
                                       "motor", "simgeler", "webview"], os.listdir(kok)
    assert sorted(os.listdir(os.path.join(kok, "motor"))) == sorted(c.MOTOR_DOSYALARI)
    assert os.listdir(os.path.join(kok, "simgeler")) == ["a.png"]
    for beklenen in ("j", "gorev.xml", "x.dll", "yabanci", "KGate.exe", os.path.join("motor", "version.dll"),
                     os.path.join("motor", "alt"), os.path.join("motor", "j"), os.path.join("simgeler", "j.png")):
        assert beklenen in silinen, (beklenen, silinen)
    assert os.path.isfile(os.path.join(hedef, "h.txt"))
    assert (c._sddl(hedef), c._sddl(os.path.join(hedef, "h.txt"))) == once
    shutil.rmtree(kok)  # webview içindeki bağlantının hedefine de girmemeli
    assert os.path.isfile(os.path.join(hedef, "h.txt"))

    # Kök korumasız bulundu: webview ve exe kopyası da gider; hardlink'li izinli dosya silinir;
    # kilitle() yalnız tutulan klasör/dosyalarda, hiçbir bağlantıda çağrılmaz.
    assert agac(kok, hedef)
    dis = os.path.join(d, "sistem-dosyasi.txt")
    yaz(dis, b"baska dosya")
    os.remove(os.path.join(kok, "blacklist.txt"))
    os.link(dis, os.path.join(kok, "blacklist.txt"))
    assert os.lstat(os.path.join(kok, "blacklist.txt")).st_nlink == 2
    kilitlenen = []
    silinen = c.agac_temizle(kok, guvenilir=False, kilitle=kilitlenen.append)
    assert sorted(os.listdir(kok)) == ["ayarlar.json", "calisan.txt", "motor", "simgeler"], os.listdir(kok)
    assert "webview" in silinen and "KGate.exe" in silinen and "blacklist.txt" in silinen
    assert open(dis, "rb").read() == b"baska dosya" and os.lstat(dis).st_nlink == 1
    goreli = sorted(os.path.relpath(k, kok) for k in kilitlenen)
    assert goreli == sorted(["motor", "simgeler", "ayarlar.json", "calisan.txt", os.path.join("simgeler", "a.png")]
                            + [os.path.join("motor", a) for a in c.MOTOR_DOSYALARI]), goreli
    assert os.path.isfile(os.path.join(hedef, "h.txt"))
    assert (c._sddl(hedef), c._sddl(os.path.join(hedef, "h.txt"))) == once

    # Geçici klasör bizim kurduğumuz korumalı durumda değil.
    assert not c.korumali_mi(d)

# Korumalı durum tanıma: yalnız tam bizim kurduğumuz SDDL kabul edilir (icacls çıktısından alındı).
gercek_sddl = c._sddl
IYI = "O:BAD:PAI(A;OICI;0x1200a9;;;BU)(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)"
try:
    for sddl, beklenen in ((IYI, True), (IYI.replace("O:BA", "O:SY"), True),
                           (IYI + "(A;CIID;DCLCRPCR;;;BU)", False),           # Users yeni dosya açabilir
                           (IYI.replace("D:PAI", "D:AI"), False),             # devralma açık
                           (IYI.replace("O:BA", "O:S-1-5-21-1-2-3-1000"), False),  # sahibi sıradan kullanıcı
                           (IYI.replace("0x1200a9;;;BU", "FA;;;BU"), False),
                           # bugünkü gerçek C:\ProgramData\KGate (ProgramData'dan devralınmış)
                           ("O:BAD:AI(A;OICIID;FA;;;SY)(A;OICIID;FA;;;BA)(A;OICIIOID;GA;;;CO)"
                            "(A;OICIID;0x1200a9;;;BU)(A;CIID;DCLCRPCR;;;BU)", False), ("", False)):
        c._sddl = lambda yol, s=sddl: s
        assert c.korumali_mi("x") is beklenen, sddl
finally:
    c._sddl = gercek_sddl

# 18. Bağlantı (junction/symlink) denetimi: normal klasör geçer, junction reddedilir.
with tempfile.TemporaryDirectory() as d:
    gercek, bag = os.path.join(d, "gercek"), os.path.join(d, "bag")
    os.makedirs(gercek)
    c._baglanti_denetle(gercek)  # normal klasör: hata yok
    assert not c._baglanti_mi(gercek)
    if subprocess.run(["cmd", "/c", "mklink", "/J", bag, gercek], capture_output=True).returncode == 0:
        assert c._baglanti_mi(bag)
        try:
            c._baglanti_denetle(os.path.join(bag, "motor"))
            raise AssertionError("bağlantı reddedilmeliydi")
        except c.MotorHatasi as e:
            assert "bağlantı" in str(e)
        os.rmdir(bag)
    # Geliştirmede/yönetici yokken veri_hazirla klasörleri kurar, ACL adımını atlar.
    kok = os.path.join(d, "veri")
    assert c.veri_hazirla(kok) == []
    assert os.path.isdir(os.path.join(kok, "motor")) and os.path.isdir(os.path.join(kok, "simgeler"))

# 19. Motor çıkarma sonunda özetler doğrulanır (çıkarmadan sonra değişen dosya yakalanır).
with tempfile.TemporaryDirectory() as d:
    kaynak, hedef = os.path.join(d, "k"), os.path.join(d, "h")
    os.makedirs(kaynak)
    for ad in c.MOTOR_DOSYALARI:
        with open(os.path.join(kaynak, ad), "wb") as f:
            f.write(ad.encode())
    c.motor_hazirla(kaynak, hedef)
    gercek_replace = c.os.replace
    c.os.replace = lambda *a: None  # kopya hedefe hiç taşınmıyormuş gibi davran
    try:
        with open(os.path.join(hedef, "goodbyedpi.exe"), "wb") as f:
            f.write(b"degistirildi")
        try:
            c.motor_hazirla(kaynak, hedef)
            raise AssertionError("doğrulama hata vermeliydi")
        except c.MotorHatasi as e:
            assert "doğrulanamadı" in str(e), str(e)
    finally:
        c.os.replace = gercek_replace

# 20. Bağlantı testi hedefleri: alan adlı uygulamaların ilk adresi; tüm siteler kapsamında ya da hedef yoksa yedek; en çok 3.
YEDEK = ["discord.com", "www.roblox.com"]
assert c.test_hedefleri(ac(ayar(), "discord", "roblox"), K) == ["discord.com", "roblox.com"]
assert c.test_hedefleri(ac(ayar(), "roblox"), K) == ["roblox.com"]
assert c.test_hedefleri(ac(ayar(), "discord", "chrome"), K) == YEDEK          # tarayıcı açık: tüm siteler
a = c.ayar_dogrula({"uygulamalar": [{"id": "hepsi", "acik": True}, {"id": "discord", "acik": True}]}, K)
assert c.test_hedefleri(a, K) == YEDEK                                         # Her yerde
assert c.test_hedefleri(ac(ayar()), K) == YEDEK                                # hiçbiri açık değil
a = ac(ayar(), "discord", "roblox")
a["uygulamalar"] += [{"id": f"ozel-{i}", "ad": str(i), "tur": "alan", "alanlar": [f"site{i}.com", "x.com"], "acik": True}
                     for i in range(3)] + [{"id": "ozel-bos", "ad": "Boş", "tur": "alan", "alanlar": [], "acik": True}]
assert c.test_hedefleri(a, K) == ["discord.com", "roblox.com", "site0.com"]   # en çok 3
assert c.baglanti_dene("kotu host\r\nX: y") is False and c.baglanti_dene("") is False  # istek satırına giremez


# 21. "En iyi ayarı bul" durum makinesi: sahte dene + sahte motor (yönetici izni ve ağ yok).
PROF = [("p1", "Ayar 1"), ("p2", "Ayar 2"), ("p3", "Ayar 3"), ("p4", "Ayar 4")]
HEDEF = ["discord.com", "roblox.com"]


class SahteMotor:
    def __init__(self, profil, acik, acilan=None, baslamaz=False):
        self.profil, self.acik, self.acilan, self.baslamaz = profil, acik, acilan or set(), baslamaz
        self.gecmis, self.bildirim = [], []

    def uygula(self, p, acik):
        self.gecmis.append((p, acik))
        self.profil, self.acik = p, acik and not self.baslamaz
        return self.acik if acik else True

    def dene(self, host):  # motor kapalıyken "motorsuz" kümesine bakar
        return (self.profil if self.acik else None) in self.acilan

    def bildir(self, **k):
        self.bildirim.append(k)


def ara(m, iptal=lambda: False, dene=None):
    return c.ayar_ara(PROF, m.profil, m.acik, HEDEF,
                      dene or m.dene, m.uygula, iptal, m.bildir)


# İlk profil (seçili) işe yaramaz, üçüncüsü yarar: Ayar 3 seçili, motor açık kalır; dördüncü hiç denenmez.
m = SahteMotor("p1", False, acilan={"p3"})
s = ara(m)
assert s["sonuc"] == "bulundu" and s["profil"] == "p3" and (m.profil, m.acik) == ("p3", True), s
assert m.gecmis == [("p1", False), ("p1", True), ("p2", True), ("p3", True)], m.gecmis
assert any(b.get("metin") == "Ayar 3 deneniyor…" for b in m.bildirim)
assert [b["satirlar"] for b in m.bildirim if "satirlar" in b][-1] == [["discord.com", True], ["roblox.com", True]]

# Seçili profilden başlar, kalanlar katalog sırasıyla.
m = SahteMotor("p3", True, acilan={"p2"})
assert ara(m)["profil"] == "p2" and m.gecmis == [("p3", False), ("p3", True), ("p1", True), ("p2", True)], m.gecmis

# Hiçbiri işe yaramaz: önceki profil ve açık/kapalı durumu geri gelir.
for bas_acik in (True, False):
    m = SahteMotor("p2", bas_acik)
    s = ara(m)
    assert s["sonuc"] == "yok" and s["metin"] == c.HICBIRI, s
    assert (m.profil, m.acik) == ("p2", bas_acik) and m.gecmis[-1] == ("p2", bas_acik), m.gecmis
    assert len([g for g in m.gecmis if g[1]]) == 4 + bas_acik

# Motorsuz da her şey açılıyor: hiçbir profil denenmez, durum geri gelir.
m = SahteMotor("p1", True, acilan={None})
s = ara(m)
assert s["sonuc"] == "zaten" and s["metin"] == c.ZATEN and m.gecmis == [("p1", False), ("p1", True)], (s, m.gecmis)

# Hedeflerden yalnız biri açılıyorsa başarı sayılmaz.
m = SahteMotor("p1", False)
assert ara(m, dene=lambda h: m.acik and h == "discord.com")["sonuc"] == "yok"

# Motor açılamıyor (geliştirme kipi / yönetici izni yok): bir kez denenir, açık bir hatayla geri dönülür.
m = SahteMotor("p1", False, baslamaz=True)
s = ara(m)
assert s["sonuc"] == "motor" and (m.profil, m.acik) == ("p1", False) and m.gecmis == [("p1", False), ("p1", True), ("p1", False)], m.gecmis

# İptal: Ayar 2 denenirken iptal edilir; Ayar 3 hiç denenmez, durum geri gelir.
m = SahteMotor("p1", True)
s = ara(m, iptal=lambda: ("p2", True) in m.gecmis)
assert s["sonuc"] == "iptal" and s["metin"] == c.IPTAL and ("p3", True) not in m.gecmis, m.gecmis
assert (m.profil, m.acik) == ("p1", True) and m.gecmis[-1] == ("p1", True)

# İptal motorsuz testin ortasında: hiçbir profil başlatılmaz.
m = SahteMotor("p4", False)
dene_sayisi = []
s = ara(m, iptal=lambda: len(dene_sayisi) >= 1, dene=lambda h: dene_sayisi.append(h) or False)
assert s["sonuc"] == "iptal" and dene_sayisi == ["discord.com"] and m.gecmis == [("p4", False), ("p4", False)], m.gecmis

# Beklenmeyen hata: önceki duruma dönülür, hata yukarı iletilir.
m = SahteMotor("p1", True)
try:
    ara(m, dene=lambda h: (_ for _ in ()).throw(RuntimeError("bozuk")))
    raise AssertionError("hata iletilmeliydi")
except RuntimeError:
    assert (m.profil, m.acik) == ("p1", True)

# 22. Gerçek ağ: normalde açık bir adrese bağlantı (çevrimdışıysa atlanır).
# example.com değil: kök sertifikası bu PC'nin Windows deposunda yok (Windows kökleri ihtiyaç oldukça indirir,
# OpenSSL yalnız depoda olanı görür) ve doğrulama bilerek açık. Bu sınır OKUBENI'de "Hata nerede çıkabilir"de.
try:
    socket_ok = bool(__import__("socket").getaddrinfo("www.microsoft.com", 443))
except OSError:
    socket_ok = False
if socket_ok:
    assert c.baglanti_dene("www.microsoft.com"), "www.microsoft.com açılmalıydı"
else:
    print("ağ yok: gerçek bağlantı testi atlandı")

# 23. Korumalı konum (otomatik başlatma görevi yalnız yöneticilerin değiştirebildiği exe'yi gösterir).
# Gerçek ACL: kullanıcının geçici klasörü korumalı değil.
with tempfile.TemporaryDirectory() as d:
    uyg = os.path.join(d, "KGate")
    exe = os.path.join(uyg, "KGate.exe")
    yaz(exe)
    yaz(os.path.join(uyg, "_internal", "python313.dll"))
    assert c.korumali_konum_mu(exe) is False
    assert c.korumali_konum_mu(os.path.join(uyg, "yok.exe")) is False
    assert c.korumali_konum_mu(r"\\sunucu\pay\KGate.exe") is False

    # Sahte ACL: kök (C:\) gerçek SDDL'i, diğer her şey Program Files altındaki gibi (bu PC'den alındı).
    TI = "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464"
    KOK_SDDL = (f"O:{TI}D:PAI(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)(A;OICI;0x1200a9;;;BU)(A;OICIIO;SDGXGWGR;;;AU)"
                "(A;;LC;;;AU)(A;;0x1000a1;;;S-1-15-3-65536-1)")
    PF_SDDL = (f"O:BAD:AI(A;ID;FA;;;{TI})(A;CIIOID;GA;;;{TI})(A;ID;FA;;;SY)(A;OICIIOID;GA;;;SY)(A;ID;FA;;;BA)"
               "(A;OICIIOID;GA;;;BA)(A;ID;0x1200a9;;;BU)(A;OICIIOID;GXGR;;;BU)(A;OICIIOID;GA;;;CO)(A;ID;0x1200a9;;;AC)")
    MASAUSTU = "O:S-1-5-21-1-2-3-1000D:AI(A;OICI;0x1301bf;;;BU)(A;OICIID;FA;;;SY)(A;OICIID;FA;;;BA)"
    gercek_sddl = c._sddl

    def sahte(ozel=None):
        def f(yol):
            for parca, sddl in (ozel or {}).items():
                if os.path.normcase(yol).endswith(os.path.normcase(parca)):
                    return sddl
            return KOK_SDDL if os.path.dirname(yol) == yol else PF_SDDL
        return f
    try:
        c._sddl = sahte()
        assert c.korumali_konum_mu(exe) is True  # C:\'deki "yeni klasör açma" (LC) ve IO satırları sayılmaz
        for parca, sddl, neden in (
                ("python313.dll", MASAUSTU, "_internal içindeki DLL'i Users değiştirebilir"),
                ("_internal", PF_SDDL + "(A;;0x2;;;AU)", "_internal'a dosya eklenebilir"),
                ("KGate.exe", PF_SDDL.replace("O:BA", "O:S-1-5-21-1-2-3-1000"), "sahibi sıradan kullanıcı"),
                (os.path.basename(d), PF_SDDL + "(A;;DT;;;BU)", "üst klasörde alt öğe silinebilir (yeniden adlandırma)"),
                (os.path.basename(d), PF_SDDL + "(A;;0x10000;;;S-1-5-21-1-2-3-1000)", "üst klasör silinebilir"),
                (os.path.basename(d), PF_SDDL + "(A;;WD;;;BU)", "üst klasörün izni değiştirilebilir"),
                ("KGate.exe", "O:BAD:NO_ACCESS_CONTROL", "DACL yok: herkese tam"),
                ("KGate.exe", PF_SDDL + "(XA;;FA;;;WD;(x))", "koşullu izin satırı"),
                ("KGate.exe", PF_SDDL + "(A;;ZZ;;;BU)", "tanınmayan hak kodu"),
                ("KGate.exe", "", "izin okunamadı")):
            c._sddl = sahte({parca: sddl})
            assert c.korumali_konum_mu(exe) is False, neden
        c._sddl = sahte({"KGate.exe": PF_SDDL + "(D;;FA;;;BU)(A;;FR;;;BU)"})
        assert c.korumali_konum_mu(exe) is True  # yalnız okuma ve deny satırı sorun değil
        c._sddl = sahte({"KGate.exe": PF_SDDL + "(A;;FRFR;;;BU)"})
        assert c.korumali_konum_mu(exe) is True  # haklar OR ile birleşir; toplansaydı yazma biti (0x2) oluşurdu
        c._sddl = sahte()
        if junction(os.path.join(uyg, "_internal", "j"), d):
            assert c.korumali_konum_mu(exe) is False  # uygulama ağacında bağlantı
    finally:
        c._sddl = gercek_sddl

# 24. Görev okuma, otomatik_durum ve 1.0.0 yükseltmesi (görev gerçekten kurulmaz/silinmez).
pyw, arg = c.otomatik_komut()
assert c.gorev_oku(c.gorev_xml(r"C:\Program Files\KGate\KGate.exe", "--tray", "PC\\Ayşe")) == \
    (r"C:\Program Files\KGate\KGate.exe", "--tray")
assert c.gorev_oku(c.gorev_xml(r'"C:\a & b\K.exe"', "--tray", "x")) == (r"C:\a & b\K.exe", "--tray")
iki = c.gorev_xml("a.exe", "", "x").replace("</Exec>", "</Exec><Exec><Command>b.exe</Command></Exec>")
assert c.gorev_oku(iki) is None and c.gorev_oku("bozuk <xml") is None and c.gorev_oku("") is None
# Gerçek "schtasks /Query /TN KGate /XML" çıktısının biçimi (bu PC'den, kişisel SID/ad değiştirildi): bildirim UTF-16
# der ama baytlar OEM kod sayfasında (Türkçe Windows'ta cp857), satır sonları \r\r\n, UserId Türkçe harfli.
GERCEK_XML = "\r\r\n".join((
    '<?xml version="1.0" encoding="UTF-16"?>',
    '<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">',
    '  <RegistrationInfo>', '    <URI>\\KGate</URI>', '  </RegistrationInfo>',
    '  <Principals>', '    <Principal id="Author">', '      <UserId>S-1-5-21-1-2-3-1000</UserId>',
    '      <LogonType>InteractiveToken</LogonType>', '      <RunLevel>HighestAvailable</RunLevel>',
    '    </Principal>', '  </Principals>',
    '  <Settings>', '    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>', '  </Settings>',
    '  <Triggers>', '    <LogonTrigger>', '      <UserId>PC\\Kullanıcı</UserId>', '    </LogonTrigger>', '  </Triggers>',
    '  <Actions Context="Author">', '    <Exec>', '      <Command>C:\\ProgramData\\KGate\\KGate.exe</Command>',
    '      <Arguments>--tray</Arguments>', '    </Exec>', '  </Actions>', '</Task>'))
assert c.gorev_oku(GERCEK_XML.encode("cp857").decode("cp857")) == (r"C:\ProgramData\KGate\KGate.exe", "--tray")
gercek = (c.gorev_hedefi, c.otomatik_ayarla, c._calistir, c.DONMUS, c.korumali_konum_mu)
ESKI = os.path.join(c.VERI, "KGate.exe")
try:
    # gorev_hedefi: görev yok = None; var ve okunuyor = (komut, arg); var ama çözümlenemiyor = ("", "").
    from types import SimpleNamespace as NS
    for kod, cikti, beklenen in ((1, b"", None),
                                 (0, GERCEK_XML.encode("oem", "replace"), (ESKI, "--tray")),
                                 (0, b"ERROR: bozuk", ("", ""))):
        c._calistir = lambda *a, k=kod, o=cikti: NS(returncode=k, stdout=o)
        assert c.gorev_hedefi() == beklenen, (kod, cikti[:20])
    c._calistir = gercek[2]

    for hedef, beklenen in (((pyw, arg), True), ((pyw[0].swapcase() + pyw[1:], arg), True), (('"%s"' % pyw, arg), True),
                            ((ESKI, "--tray"), False),                       # 1.0.0 kopyası
                            ((pyw, ""), False), ((pyw + ".yok", arg), False), (None, False)):
        c.gorev_hedefi = lambda h=hedef: c.gorev_oku(c.gorev_xml(*h, "x")) if h else None
        assert c.otomatik_durum() is beklenen, (hedef, beklenen)
    c.gorev_hedefi = lambda: ("", "")  # görev var ama çözümlenemiyor
    assert c.otomatik_durum() is False

    cagri = []
    for hedef, sonuc, beklenen, beklenen_cagri in (
            ((ESKI.lower(), "--tray"), True, "tasindi", [True]),
            ((ESKI, "--tray"), False, "silindi", [True, False]),            # schtasks başarısız
            ((ESKI, "--tray"), c.MotorHatasi(c.KURULU_DEGIL), "silindi", [True, False]),  # kurulu değil
            (("", ""), True, "silindi", [False]),  # görev var ama çözümlenemiyor: silinir, yeniden kurulmaz
            ((pyw, arg), True, None, []), (None, True, None, [])):
        cagri.clear()

        def ayarla(ac, s=sonuc):
            cagri.append(ac)
            if ac and isinstance(s, Exception):
                raise s
            return s if ac else True
        c.gorev_hedefi, c.otomatik_ayarla = (lambda h=hedef: h), ayarla
        assert c.eski_gorev_tasi(ESKI) == beklenen and cagri == beklenen_cagri, (hedef, cagri)

    # Derlenmiş sürüm korumasız yerdeyse görev kurulmaz, schtasks hiç çağrılmaz, açık Türkçe mesaj.
    c.otomatik_ayarla = gercek[1]
    c.DONMUS, c.korumali_konum_mu = True, lambda e: False
    c._calistir = lambda *a: cagri.append(a)
    cagri.clear()
    try:
        c.otomatik_ayarla(True)
        raise AssertionError("reddedilmeliydi")
    except c.MotorHatasi as e:
        assert str(e) == c.KURULU_DEGIL and "kurulu sürümde" in str(e) and cagri == []
finally:
    c.gorev_hedefi, c.otomatik_ayarla, c._calistir, c.DONMUS, c.korumali_konum_mu = gercek

# 25. Sürüm tek yerde; paylaşım notunda ve değişiklik günlüğünde aynı.
assert re.fullmatch(r"\d+\.\d+\.\d+", c.SURUM)
for dosya in ("Oku beni.txt", "CHANGELOG.md"):
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), dosya), encoding="utf-8") as f:
        assert c.SURUM in f.read(), dosya

print("tüm testler geçti")
