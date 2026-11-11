"""Çekirdek testleri: python test_cekirdek.py"""
import os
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

# 17. Motor klasörü temizliği: beklenmeyen dosya ve klasör silinir, motor dosyaları kalır.
with tempfile.TemporaryDirectory() as d:
    for ad in c.MOTOR_DOSYALARI:
        open(os.path.join(d, ad), "wb").close()
    open(os.path.join(d, "version.dll"), "wb").close()  # exe'nin yanına konan DLL
    os.makedirs(os.path.join(d, "altklasor"))
    open(os.path.join(d, "altklasor", "x.txt"), "wb").close()
    silinen = c.motor_temizle(d)
    assert sorted(silinen) == ["altklasor", "version.dll"], silinen
    assert sorted(os.listdir(d)) == sorted(c.MOTOR_DOSYALARI)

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

print("tüm testler geçti")
