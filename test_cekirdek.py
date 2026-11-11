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

print("tüm testler geçti")
