//! test_cekirdek.py'nin Rust birim testlerine birebir taşınmış hali.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, UNIX_EPOCH};

use serde_json::{json, Value};

use kgate_lib::cekirdek::gorev::{
    eski_gorev_tasi_ile, gorev_com_kok_erisim_test, gorev_hedefi_ile, gorev_oku, gorev_xml,
    otomatik_ayarla_ile, otomatik_durum_ile, otomatik_komut, oturum_kullanici_sid, GorevIslem,
    TasiSonuc,
};
use kgate_lib::cekirdek::guvenlik::{
    agac_baglanti_denetle, agac_temizle, baglanti_denetle, baglanti_mi, dacl_sddl_uygula_tutamac,
    gecis_geri_yukle_ile, gecis_korumali_mi_sddl, klasor_olustur_sd, korumali_konum_mu,
    korumali_konum_mu_sddl, korumali_mi, korumali_mi_sddl, n_links, sddl_oku, sil_guvenli, veri_kokunu_sil,
    ust_klasorler_guvenli_mi_sddl, veri_hazirla, veri_hazirla_sd, yalniz_devralinan_ace_mi,
    yalniz_devralinan_ace_mi_sddl, yerel_sabit_exe, yerel_sabit_yol, OgeTuru, KURULU_DEGIL,
};
use kgate_lib::cekirdek::katalog::{
    alan_temizle, ayar_dogrula, ayar_kaydet, ayar_mapten_birlestir, ayar_yukle, blacklist_yaz,
    bulunan_uygulamalar, katalog_dogrula, katalog_yukle, varsayilan_ayarlar,
    yerel_sabit_desen_yol, AyarUygulama, Ayarlar, Katalog, GOMULU_KATALOG,
};
use kgate_lib::cekirdek::simge::{simge_cikar, simge_exe, simge_veri, uygulama_exe};
use kgate_lib::cekirdek::test_baglanti::{
    ayar_ara, baglanti_dene, test_hedefleri, TestBildirim, HICBIRI, IPTAL, ZATEN,
};
use kgate_lib::cekirdek::{
    calisan_komut_oku, gelistirme_mi_args, komut_eslesiyor, komut_metni, komut_uret, lisanslar,
    list2cmdline, motor_hazirla_ile, oem_coz, satir_oku_sinirli, veri_klasoru,
    webview2_ortam_temizle, yerel_uygulama_verisi, MotorHatasi, MotorKaynagi, CREATE_NO_WINDOW,
    EN_AZ_BIR, GOMULU_MOTOR, MOTOR_DOSYALARI, PROFIL_BAYRAKLARI, SURUM,
};
use kgate_lib::uygulama::{gezinme_izinli_mi, tek_kopya, webview_veri_klasoru};

const TEMEL: &[&str] = &[
    "-5",
    "--set-ttl",
    "5",
    "--dns-addr",
    "77.88.8.8",
    "--dns-port",
    "1253",
    "--dnsv6-addr",
    "2a02:6b8::feed:0ff",
    "--dnsv6-port",
    "1253",
];

static SAYAC: AtomicU64 = AtomicU64::new(0);

struct GeciciKlasor(PathBuf);

impl GeciciKlasor {
    fn yeni(onek: &str) -> Self {
        let id = SAYAC.fetch_add(1, Ordering::SeqCst);
        let pid = std::process::id();
        let yol = std::env::temp_dir().join(format!("kgate_rust_test_{onek}_{pid}_{id}"));
        let _ = sil_guvenli(&yol, OgeTuru::Klasor);
        fs::create_dir_all(&yol).unwrap();
        Self(yol)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for GeciciKlasor {
    fn drop(&mut self) {
        let _ = sil_guvenli(&self.0, OgeTuru::Klasor);
    }
}

fn hepsi_set() -> HashSet<String> {
    ["discord", "roblox", "chrome", "edge"]
        .into_iter()
        .map(String::from)
        .collect()
}

fn varsayilan(k: &Katalog) -> Ayarlar {
    varsayilan_ayarlar(k, &hepsi_set())
}

fn ac(mut a: Ayarlar, kimlikler: &[&str]) -> Ayarlar {
    for g in &mut a.uygulamalar {
        g.acik = kimlikler.contains(&g.id.as_str());
    }
    a
}

fn yaz(yol: &Path, veri: &[u8]) {
    if let Some(u) = yol.parent() {
        fs::create_dir_all(u).unwrap();
    }
    fs::write(yol, veri).unwrap();
}

fn junction_olustur(bag: &Path, hedef: &Path) -> bool {
    Command::new("cmd")
        .args([
            "/c",
            "mklink",
            "/J",
            &bag.to_string_lossy(),
            &hedef.to_string_lossy(),
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// SDDL yerleşik Administrator hesabını (RID 500, ör. GitHub Actions) `LA` diye yazar.
fn kullanici_ace_var(sddl: &str, sid: &str) -> bool {
    sddl.contains(&format!("(A;OICI;FA;;;{sid})"))
        || (sid.ends_with("-500") && sddl.contains("(A;OICI;FA;;;LA)"))
}

fn str_vec(s: &[&str]) -> Vec<String> {
    s.iter().map(|x| (*x).to_string()).collect()
}

// 1. Varsayılan ayar = beklenen TEMEL bayraklarıyla birebir aynı.
#[test]
fn t01_varsayilan_komut() {
    let k = katalog_yukle().unwrap();
    let a = varsayilan(&k);
    let bl = Path::new(r"C:\ProgramData\KGate\blacklist.txt");
    assert_eq!(komut_uret(&a, &k, bl).unwrap(), str_vec(TEMEL));
    assert_eq!(
        komut_metni(&a, &k, bl),
        format!("goodbyedpi.exe {}", TEMEL.join(" "))
    );
    let aciklar: Vec<bool> = a.uygulamalar.iter().map(|g| g.acik).collect();
    assert_eq!(aciklar, vec![true, true, true, false]); // Edge kapalı gelir
}

// 2. Tarayıcı kapalı, Discord+Roblox açık: --allow-no-sni + --blacklist, tekrar yok, CRLF.
#[test]
fn t02_liste_kipi_ve_blacklist() {
    let k = katalog_yukle().unwrap();
    let d = GeciciKlasor::yeni("bl");
    let yol = d.path().join("blacklist.txt");
    let mut a = ac(varsayilan(&k), &["discord", "roblox"]);
    a.uygulamalar.push(AyarUygulama {
        id: "ozel-1".to_string(),
        acik: true,
        ad: Some("Tekrar".to_string()),
        tur: Some("alan".to_string()),
        alanlar: Some(vec![
            "DISCORD.com".to_string(),
            "https://x.y/z".to_string(),
        ]),
        exe: None,
    });

    let args = komut_uret(&a, &k, &yol).unwrap();
    let mut beklenen_args = str_vec(TEMEL);
    beklenen_args.push("--allow-no-sni".to_string());
    beklenen_args.push("--blacklist".to_string());
    beklenen_args.push(yol.to_string_lossy().into_owned());
    assert_eq!(args, beklenen_args);

    blacklist_yaz(&a, &k, &yol).unwrap();
    let ham = fs::read(&yol).unwrap();
    let metin = std::str::from_utf8(&ham).unwrap();
    assert!(metin.contains("\r\n") && !metin.contains("\n\n"));
    let mut satirlar: Vec<&str> = metin.split("\r\n").collect();
    assert_eq!(satirlar.pop(), Some(""));

    let mut beklenen: Vec<String> = k
        .uygulamalar
        .iter()
        .filter(|u| u.id == "discord" || u.id == "roblox")
        .flat_map(|u| u.alanlar.iter().cloned())
        .collect();
    beklenen.push("x.y".to_string());
    assert_eq!(satirlar, beklenen);
    let benzersiz: HashSet<&str> = satirlar.iter().copied().collect();
    assert_eq!(satirlar.len(), benzersiz.len());
}

// 3. Bir tarayıcı açıksa liste verilmez (Edge tek başına da).
#[test]
fn t03_tarayici_acik_liste_yok() {
    let k = katalog_yukle().unwrap();
    let bl = Path::new(r"C:\ProgramData\KGate\blacklist.txt");
    let args = komut_uret(&ac(varsayilan(&k), &["edge", "discord"]), &k, bl).unwrap();
    assert!(!args.iter().any(|x| x == "--blacklist"));
    assert!(!args.iter().any(|x| x == "--allow-no-sni"));
    assert!(!TEMEL.contains(&"--allow-no-sni"));
    assert!(!PROFIL_BAYRAKLARI.contains(&"--allow-no-sni"));
}

// 4. Hiçbir şey açık değil: başlatma reddedilir.
#[test]
fn t04_hicbiri_acik_degil_red() {
    let k = katalog_yukle().unwrap();
    let bl = Path::new(r"C:\ProgramData\KGate\blacklist.txt");
    let mut bos = varsayilan(&k);
    bos.uygulamalar.clear();
    for a in [ac(varsayilan(&k), &[]), bos] {
        let err = komut_uret(&a, &k, bl).unwrap_err();
        assert_eq!(err, EN_AZ_BIR);
    }
    assert!(komut_metni(&ac(varsayilan(&k), &[]), &k, bl).starts_with("(başlatılamaz"));
}

// 5 & 6. Her profil x DNS birleşimi + "yok" DNS.
#[test]
fn t05_t06_profil_x_dns() {
    let k = katalog_yukle().unwrap();
    let bl = Path::new(r"C:\ProgramData\KGate\blacklist.txt");

    let dns_beklenen: HashMap<&str, &[&str]> = HashMap::from([
        (
            "yandex",
            &[
                "--dns-addr",
                "77.88.8.8",
                "--dns-port",
                "1253",
                "--dnsv6-addr",
                "2a02:6b8::feed:0ff",
                "--dnsv6-port",
                "1253",
            ][..],
        ),
        (
            "yandex-guvenli",
            &[
                "--dns-addr",
                "77.88.8.88",
                "--dns-port",
                "1253",
                "--dnsv6-addr",
                "2a02:6b8::feed:bad",
                "--dnsv6-port",
                "1253",
            ][..],
        ),
        (
            "adguard",
            &[
                "--dns-addr",
                "94.140.14.14",
                "--dns-port",
                "5353",
                "--dnsv6-addr",
                "2a10:50c0::ad1:ff",
                "--dnsv6-port",
                "5353",
            ][..],
        ),
        (
            "quad9",
            &[
                "--dns-addr",
                "9.9.9.9",
                "--dns-port",
                "9953",
                "--dnsv6-addr",
                "2620:fe::fe",
                "--dnsv6-port",
                "9953",
            ][..],
        ),
        (
            "cloudflare",
            &[
                "--dns-addr",
                "1.1.1.1",
                "--dns-port",
                "53",
                "--dnsv6-addr",
                "2606:4700:4700::1111",
                "--dnsv6-port",
                "53",
            ][..],
        ),
        ("cloudflare-5353", &["--dns-addr", "1.1.1.1", "--dns-port", "5353"][..]),
        ("yok", &[][..]),
    ]);
    let profil_beklenen: HashMap<&str, &[&str]> = HashMap::from([
        ("p1", &["-5", "--set-ttl", "5"][..]),
        ("p2", &["--set-ttl", "3"][..]),
        ("p3", &["-5"][..]),
        ("p4", &["-9"][..]),
    ]);

    let k_dns: HashSet<&str> = k.dns.iter().map(|d| d.id.as_str()).collect();
    let k_prof: HashSet<&str> = k.profiller.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(k_dns, dns_beklenen.keys().copied().collect());
    assert_eq!(k_prof, profil_beklenen.keys().copied().collect());

    for (p, pb) in &profil_beklenen {
        for (d, db) in &dns_beklenen {
            let mut a = varsayilan(&k);
            a.profil = (*p).to_string();
            a.dns = (*d).to_string();
            let mut bek = str_vec(pb);
            bek.extend(str_vec(db));
            assert_eq!(komut_uret(&a, &k, bl).unwrap(), bek, "({p}, {d})");
        }
    }

    let mut a = varsayilan(&k);
    a.dns = "yok".to_string();
    assert!(!komut_uret(&a, &k, bl)
        .unwrap()
        .iter()
        .any(|x| x.starts_with("--dns")));
}

// 7 & 16. Alan adı temizleme ve enjeksiyon desenleri.
#[test]
fn t07_t16_alan_temizle() {
    assert_eq!(
        alan_temizle("*.Discord.com, https://roblox.com/oyun\n a\n çay.com discord.com"),
        str_vec(&["discord.com", "roblox.com"])
    );
    assert_eq!(
        alan_temizle("--blacklist C:\\x.txt\nornek.com\n-kotu.com\nkotu_.com\na.b"),
        str_vec(&["ornek.com", "a.b"])
    );
    assert_eq!(
        alan_temizle("a\"b.com\nüç.com\n1.2.3.4:53\nx.com"),
        str_vec(&["x.com"])
    );
}

// 8. Otomatik başlatma görevi XML üretimi ve okunması.
#[test]
fn t08_gorev_xml() {
    let xml = gorev_xml(r"C:\Uygulama\a & b.exe", "--tray", r"PC\Ayşe");
    let temiz = xml.replace("encoding=\"UTF-16\"", "");
    let doc = roxmltree::Document::parse(&temiz).unwrap();
    let ns = "http://schemas.microsoft.com/windows/2004/02/mit/task";
    let bul = |ad: &str| {
        doc.descendants()
            .find(|n| n.has_tag_name((ns, ad)))
            .and_then(|n| n.text())
            .unwrap()
            .to_string()
    };
    assert_eq!(bul("Command"), r"C:\Uygulama\a & b.exe");
    assert_eq!(bul("RunLevel"), "HighestAvailable");
    assert_eq!(bul("UserId"), r"PC\Ayşe");
    assert_eq!(bul("ExecutionTimeLimit"), "PT0S");

    let (komut, arg) = otomatik_komut();
    assert!(komut.to_string_lossy().to_lowercase().ends_with(".exe"));
    assert_eq!(arg, "--tray");
}

// 9 & 19. Motor çıkarma, kilitli dosya hatası ve son SHA-256 doğrulaması.
#[test]
fn t09_t19_motor_hazirla() {
    let d = GeciciKlasor::yeni("motor");
    let kaynak = d.path().join("k");
    let hedef = d.path().join("h");
    fs::create_dir_all(&kaynak).unwrap();
    for ad in MOTOR_DOSYALARI {
        yaz(&kaynak.join(ad), &ad.as_bytes().repeat(100));
    }

    let kilit = motor_hazirla_ile(MotorKaynagi::Klasor(&kaynak), &hedef, d.path(), |a, b| {
        fs::rename(a, b)
    })
    .unwrap();
    assert_eq!(kilit.exe, hedef.join("goodbyedpi.exe"));

    // Tutamaçlar açıkken 3 motor dosyasına yazma reddedilmeli (TOCTOU engeli).
    for ad in MOTOR_DOSYALARI {
        let p = hedef.join(ad);
        assert!(
            fs::OpenOptions::new().write(true).open(&p).is_err(),
            "{ad} kilitliyken yazmaya açılmamalıydı"
        );
        // Salt okuma paylaşımı serbest olmalı.
        assert!(fs::read(&p).is_ok(), "{ad} okunabilmeliydi");
    }
    drop(kilit);

    // Önceden yazma tutamacı açık olan dosya varken motor_hazirla başarısız olmalı.
    {
        let _yazan = fs::OpenOptions::new()
            .write(true)
            .open(hedef.join("WinDivert.dll"))
            .unwrap();
        let err_kilit = motor_hazirla_ile(MotorKaynagi::Klasor(&kaynak), &hedef, d.path(), |a, b| {
            fs::rename(a, b)
        });
        assert!(err_kilit.is_err(), "açık yazma tutamacı reddedilmeliydi");
    }

    // Hepsi aynı: replace başarısız olsa da hiç dokunmaz.
    motor_hazirla_ile(MotorKaynagi::Klasor(&kaynak), &hedef, d.path(), |_, _| {
        Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "kilitli",
        ))
    })
    .unwrap();

    // Farklı ve kilitli: açık hata + .yeni temizlenir.
    yaz(&hedef.join("WinDivert.dll"), b"eski");
    let err = motor_hazirla_ile(MotorKaynagi::Klasor(&kaynak), &hedef, d.path(), |_, _| {
        Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "kilitli",
        ))
    })
    .unwrap_err();
    assert!(err.0.contains("WinDivert.dll"), "{}", err.0);
    assert!(!hedef.join("WinDivert.dll.yeni").exists());

    // Kilit yok: farklı dosya düzelir.
    motor_hazirla_ile(MotorKaynagi::Klasor(&kaynak), &hedef, d.path(), |a, b| {
        fs::rename(a, b)
    })
    .unwrap();
    assert_eq!(
        fs::read(hedef.join("WinDivert.dll")).unwrap(),
        b"WinDivert.dll".repeat(100)
    );

    // 19. Son SHA-256 doğrulaması: replace hiç taşımamış gibi davranırsa yakalanır.
    yaz(&hedef.join("goodbyedpi.exe"), b"degistirildi");
    let err2 = motor_hazirla_ile(MotorKaynagi::Klasor(&kaynak), &hedef, d.path(), |_, _| {
        Ok(())
    })
    .unwrap_err();
    assert!(err2.0.contains("doğrulanamadı"), "{}", err2.0);
}

// 10. Gömülü motor dosyaları ve lisanslar yerinde.
#[test]
fn t10_gomulu_motor_ve_lisanslar() {
    assert_eq!(GOMULU_MOTOR.len(), 3);
    for (ad, veri) in GOMULU_MOTOR {
        assert!(!veri.is_empty(), "{ad} boş");
    }
    let adlar: Vec<String> = lisanslar().into_iter().map(|(a, _)| a).collect();
    assert!(adlar.iter().any(|a| a == "LICENSE-goodbyedpi.txt"));
    assert!(adlar.iter().any(|a| a == "LICENSE-windivert.txt"));
}

// 11. Windows'tan okunan komut satırı karşılaştırması.
#[test]
fn t11_komut_eslesiyor() {
    let k = katalog_yukle().unwrap();
    let bl = Path::new(r"C:\ProgramData\KGate\blacklist.txt");
    let args = komut_uret(&varsayilan(&k), &k, bl).unwrap();
    let mut tum = vec![r"C:\ProgramData\KGate\motor\goodbyedpi.exe".to_string()];
    tum.extend(args.clone());
    let satir = list2cmdline(&tum);
    assert!(komut_eslesiyor(&satir, &args));
    assert!(!komut_eslesiyor(&satir.replacen("1253", "53", 1), &args));
    assert!(!komut_eslesiyor("", &args));
}

// 12. Simge yolu: ortam değişkeni + joker, [b] kaçışı, en yeni sürüm.
#[test]
fn t12_simge_exe() {
    let k = katalog_yukle().unwrap();
    let d = GeciciKlasor::yeni("simge_yol");
    let kok = d.path().join("a[b]");
    for (i, surum) in ["app-1.0", "app-2.0"].iter().enumerate() {
        let yol = kok.join(surum).join("X.exe");
        yaz(&yol, b"");
        let zaman = UNIX_EPOCH + Duration::from_secs(1_700_000_000 + i as u64 * 10);
        let f = fs::File::options().write(true).open(&yol).unwrap();
        f.set_modified(zaman).unwrap();
    }
    std::env::set_var("KGATE_TEST_RS", &kok);
    assert_eq!(
        simge_exe(&[r"%KGATE_TEST_RS%\app-*\X.exe".to_string()]),
        Some(kok.join("app-2.0").join("X.exe"))
    );
    assert_eq!(
        simge_exe(&[
            r"%KGATE_TEST_RS%\yok\*.exe".to_string(),
            r"%KGATE_TEST_RS%\app-1.0\X.exe".to_string(),
        ]),
        Some(kok.join("app-1.0").join("X.exe"))
    );
    assert_eq!(
        simge_exe(&[r"%KGATE_YOK_DEGISKEN_RS%\app-*\X.exe".to_string()]),
        None
    );
    assert_eq!(simge_exe(&[]), None);
    let mevcut = kok.join("app-1.0").join("X.exe");
    assert_eq!(uygulama_exe(mevcut.to_str(), &[]), Some(mevcut));
    assert_eq!(
        uygulama_exe(kok.join("silindi.exe").to_str(), &[]),
        None
    );
    std::env::remove_var("KGATE_TEST_RS");

    let son = k.uygulamalar.last().unwrap();
    assert_eq!(son.id, "hepsi");
    assert_eq!(son.tur, "tarayici");
}

// 13. Simge çıkarma ve önbellek.
#[test]
fn t13_simge_cikar_ve_onbellek() {
    let d = GeciciKlasor::yeni("simge_png");
    let notepad = Path::new(r"C:\Windows\System32\notepad.exe");
    assert!(notepad.is_file());
    let png = simge_cikar(notepad, 64).expect("notepad simgesi çıkmalıydı");
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");

    let v1 = simge_veri(Some(notepad), d.path()).unwrap();
    assert!(v1.starts_with("data:image/png;base64,"));
    assert_eq!(fs::read_dir(d.path()).unwrap().count(), 1);
    assert_eq!(simge_veri(Some(notepad), d.path()).unwrap(), v1);
    assert_eq!(fs::read_dir(d.path()).unwrap().count(), 1);

    let bos = d.path().join("bos.exe");
    yaz(&bos, b"");
    assert!(simge_veri(Some(&bos), d.path()).is_none());
    assert!(simge_veri(None, d.path()).is_none());
}

// 14. Katalog doğrulama: izin verilmeyen bayrak, bozuk IP, geçersiz port ve alan adı reddedilir.
#[test]
fn t14_katalog_dogrula() {
    let temel: Value = serde_json::from_str(GOMULU_KATALOG).unwrap();
    assert!(katalog_dogrula(&temel).is_ok());

    let bozuk = |degis: fn(&mut Value)| {
        let mut k = temel.clone();
        degis(&mut k);
        assert!(katalog_dogrula(&k).is_err(), "reddedilmeliydi");
    };

    bozuk(|k| {
        k["profiller"][0]["bayraklar"]
            .as_array_mut()
            .unwrap()
            .push(json!("--blacklist"))
    });
    bozuk(|k| {
        k["profiller"][0]["bayraklar"]
            .as_array_mut()
            .unwrap()
            .push(json!(r"C:\Users\x\kotu.txt"))
    });
    bozuk(|k| k["profiller"][0]["bayraklar"] = json!(["-5", "--set-ttl", "5 & calc"]));
    bozuk(|k| k["dns"][0]["v4"] = json!("77.88.8.8 --blacklist x"));
    bozuk(|k| k["dns"][0]["v4"] = json!("999.1.1.1"));
    bozuk(|k| k["dns"][0]["v6"] = json!("77.88.8.8"));
    bozuk(|k| k["dns"][0]["v4_port"] = json!(70000));
    bozuk(|k| k["dns"][0]["v4_port"] = json!("1253"));
    bozuk(|k| k["dns"][0]["v4_port"] = json!(true));
    bozuk(|k| k["dns"][0]["otomatik_secilebilir"] = json!("evet"));
    bozuk(|k| {
        k["uygulamalar"][0]["alanlar"]
            .as_array_mut()
            .unwrap()
            .push(json!("kotu .com"))
    });
    bozuk(|k| {
        k["uygulamalar"][0]["alanlar"]
            .as_array_mut()
            .unwrap()
            .push(json!("localhost"))
    });
    bozuk(|k| k["uygulamalar"][0]["tur"] = json!("exe"));
    bozuk(|k| k["profiller"] = json!([]));
    bozuk(|k| k["dns"] = json!("yandex"));
}

// 15. Ayar doğrulama: tanınmayan profil/DNS, bozuk giriş, UNC exe ve kötü alan adı süzülür.
#[test]
fn t15_ayar_dogrula() {
    let k = katalog_yukle().unwrap();
    let uzun_ad = "x".repeat(200);
    let kirli = json!({
        "profil": "../../kotu",
        "dns": "yok yok",
        "gorunum": "x",
        "animasyon": "evet",
        "uygulamalar": [
            {"id": "discord", "acik": 1, "alanlar": ["discord.com", "kotu adres", 5]},
            {"id": "../kacis", "acik": true},
            {"id": "ozel-1", "acik": true, "tur": "motor", "exe": r"C:\yok\yok.exe",
             "ad": uzun_ad, "alanlar": "discord.com"},
            {"id": "ozel-unc", "acik": true, "exe": r"\\sunucu\pay\kotu.exe"},
            {"id": "ozel-karma1", "acik": true, "exe": r"\/sunucu\pay\kotu.exe"},
            {"id": "ozel-karma2", "acik": true, "exe": r"/\sunucu\pay\kotu.exe"},
            {"id": "ozel-nt", "acik": true, "exe": r"\??\UNC\sunucu\pay\kotu.exe"},
            {"id": "ozel-unc2", "acik": true, "exe": r"\\?\UNC\sunucu\pay\kotu.exe"},
            "metin",
            {"acik": true}
        ]
    });

    let t = ayar_dogrula(&kirli, &k);
    assert!(!t.contains_key("profil"));
    assert!(!t.contains_key("dns"));
    assert_eq!(t["gorunum"], json!("sistem"));
    assert_eq!(t["animasyon"], json!(true));

    let uyg = t["uygulamalar"].as_array().unwrap();
    let idler: Vec<&str> = uyg.iter().map(|g| g["id"].as_str().unwrap()).collect();
    assert_eq!(
        idler,
        vec![
            "discord",
            "ozel-1",
            "ozel-unc",
            "ozel-karma1",
            "ozel-karma2",
            "ozel-nt",
            "ozel-unc2"
        ]
    );
    assert_eq!(
        uyg[0],
        json!({"id": "discord", "acik": true, "alanlar": ["discord.com"]})
    );
    assert!(uyg[1].get("tur").is_none());
    assert!(uyg[1].get("exe").is_none());
    assert_eq!(uyg[1]["alanlar"], json!([]));
    assert_eq!(uyg[1]["ad"].as_str().unwrap().len(), 60);
    for (idx, item) in uyg.iter().enumerate().skip(2) {
        assert!(item.get("exe").is_none(), "ağ yolu elenmeliydi: {idx}");
    }

    // Ortak yerel sabit yol doğrulayıcı: kötü önekleri reddeder, yerel sabit .exe'yi kabul eder.
    for kotu in [
        r"\\sunucu\pay\kotu.exe",
        "//sunucu/pay/kotu.exe",
        r"\/sunucu\pay\kotu.exe",
        r"/\sunucu\pay\kotu.exe",
        r"\??\UNC\sunucu\pay\kotu.exe",
        r"\\?\UNC\sunucu\pay\kotu.exe",
        r"\\?\C:\Windows\System32\notepad.exe",
        r"C:\Windows\System32\notepad.exe:ads.exe",
    ] {
        assert!(yerel_sabit_exe(kotu).is_none(), "reddedilmeliydi: {kotu}");
        assert!(yerel_sabit_yol(Path::new(kotu)).is_none(), "yol reddedilmeliydi: {kotu}");
    }
    assert!(yerel_sabit_exe(r"C:\Windows\System32\notepad.exe").is_some());
    let d_simge = GeciciKlasor::yeni("simge_unc");
    assert!(simge_veri(Some(Path::new(r"\/sunucu\pay\kotu.exe")), d_simge.path()).is_none());
    assert!(simge_veri(Some(Path::new(r"/\sunucu\pay\kotu.exe")), d_simge.path()).is_none());
    assert!(simge_veri(Some(Path::new(r"\??\UNC\sunucu\pay\kotu.exe")), d_simge.path()).is_none());

    // Süzülen ayarla üretilen komut yine varsayılan.
    let temiz2 = ayar_dogrula(&json!({"profil": "kotu", "dns": "kotu"}), &k);
    let tam = ayar_mapten_birlestir(temiz2, &k, &hepsi_set());
    let bl = Path::new(r"C:\ProgramData\KGate\blacklist.txt");
    assert_eq!(komut_uret(&tam, &k, bl).unwrap(), str_vec(TEMEL));
}

// 17. Veri ağacı temizliği + hardlink + korumali_mi_sddl.
#[test]
fn t17_agac_temizle_ve_korumali_mi() {
    let d = GeciciKlasor::yeni("agac");
    let hedef = d.path().join("hedef");
    let kok = d.path().join("veri");
    yaz(&hedef.join("h.txt"), b"dokunma");
    let once = (sddl_oku(&hedef), sddl_oku(&hedef.join("h.txt")));
    assert!(!once.0.is_empty() && !once.1.is_empty());

    let kur_agac = |kok: &Path, hedef: &Path| -> bool {
        for ad in [
            "ayarlar.json",
            "blacklist.txt",
            "calisan.txt",
            "KGate.exe",
            "gorev.xml",
            "ayarlar.json.yeni",
            "x.dll",
        ] {
            yaz(&kok.join(ad), b"x");
        }
        for ad in MOTOR_DOSYALARI
            .iter()
            .copied()
            .chain(["version.dll", "goodbyedpi.exe.yeni"])
        {
            yaz(&kok.join("motor").join(ad), b"x");
        }
        yaz(&kok.join("motor").join("alt").join("derin").join("z.dll"), b"x");
        yaz(&kok.join("simgeler").join("a.png"), b"x");
        yaz(&kok.join("simgeler").join("b.txt"), b"x");
        yaz(
            &kok.join("webview").join("EBWebView").join("Default").join("f"),
            b"x",
        );
        yaz(
            &kok.join("yabanci").join("daha").join("derin").join("y.txt"),
            b"x",
        );
        let j1 = junction_olustur(&kok.join("j"), hedef);
        let j2 = junction_olustur(&kok.join("motor").join("j"), hedef);
        let j3 = junction_olustur(&kok.join("simgeler").join("j.png"), hedef);
        let j4 = junction_olustur(&kok.join("webview").join("EBWebView").join("j"), hedef);
        let j5 = junction_olustur(&kok.join("yabanci").join("daha").join("j"), hedef);
        j1 && j2 && j3 && j4 && j5
    };

    // Kök korumalı (guvenilir=true): webview kalır, KGate.exe silinir, hedeflere dokunulmaz.
    assert!(kur_agac(&kok, &hedef), "junction oluşturulamadı");
    let silinen = agac_temizle(&kok, true, None::<&mut fn(&Path) -> Result<(), MotorHatasi>>).unwrap();
    let mut kok_adlar: Vec<String> = fs::read_dir(&kok)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    kok_adlar.sort();
    assert_eq!(
        kok_adlar,
        str_vec(&[
            "ayarlar.json",
            "blacklist.txt",
            "calisan.txt",
            "motor",
            "simgeler",
            "webview"
        ])
    );
    let mut motor_adlar: Vec<String> = fs::read_dir(kok.join("motor"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    motor_adlar.sort();
    let mut bek_motor = str_vec(&MOTOR_DOSYALARI);
    bek_motor.sort();
    assert_eq!(motor_adlar, bek_motor);
    let simge_adlar: Vec<String> = fs::read_dir(kok.join("simgeler"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(simge_adlar, str_vec(&["a.png"]));
    let beklenen_silinen = vec![
        PathBuf::from("gorev.xml"),
        PathBuf::from("x.dll"),
        PathBuf::from("yabanci"),
        PathBuf::from("KGate.exe"),
        PathBuf::from("motor").join("version.dll"),
        PathBuf::from("motor").join("alt"),
        PathBuf::from("j"),
        PathBuf::from("motor").join("j"),
        PathBuf::from("simgeler").join("j.png"),
    ];
    for bek in beklenen_silinen {
        assert!(silinen.contains(&bek), "{bek:?} eksik: {silinen:?}");
    }
    assert!(hedef.join("h.txt").is_file());
    assert_eq!((sddl_oku(&hedef), sddl_oku(&hedef.join("h.txt"))), once);
    sil_guvenli(&kok, OgeTuru::Klasor).unwrap();
    assert!(hedef.join("h.txt").is_file());

    // Kök korumasız (guvenilir=false): webview ve hardlink silinir; kilitle tutulanlarda ve
    // içine girilen silinecek klasörlerde çağrılır, bağlantılarda/hardlinkte asla çağrılmaz.
    assert!(kur_agac(&kok, &hedef), "ikinci kur_agac junction oluşturulamadı");
    let dis = d.path().join("sistem-dosyasi.txt");
    yaz(&dis, b"baska dosya");
    fs::remove_file(kok.join("blacklist.txt")).unwrap();
    fs::hard_link(&dis, kok.join("blacklist.txt")).expect("hardlink oluşturulamadı");
    assert_eq!(n_links(&kok.join("blacklist.txt")).unwrap(), 2);

    let mut kilitlenen: Vec<PathBuf> = Vec::new();
    let mut kilit_kaydet = |p: &Path| {
        kilitlenen.push(p.strip_prefix(&kok).unwrap().to_path_buf());
        Ok(())
    };
    let silinen2 = agac_temizle(&kok, false, Some(&mut kilit_kaydet)).unwrap();
    let mut kok_adlar2: Vec<String> = fs::read_dir(&kok)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    kok_adlar2.sort();
    assert_eq!(
        kok_adlar2,
        str_vec(&["ayarlar.json", "calisan.txt", "motor", "simgeler"])
    );
    assert!(silinen2.contains(&PathBuf::from("webview")));
    assert!(silinen2.contains(&PathBuf::from("KGate.exe")));
    assert!(silinen2.contains(&PathBuf::from("blacklist.txt")));
    assert_eq!(fs::read(&dis).unwrap(), b"baska dosya");
    assert_eq!(n_links(&dis).unwrap(), 1);

    kilitlenen.sort();
    let mut bek_kilit = vec![
        PathBuf::from("motor"),
        PathBuf::from("simgeler"),
        PathBuf::from("ayarlar.json"),
        PathBuf::from("calisan.txt"),
        PathBuf::from("simgeler").join("a.png"),
        PathBuf::from("motor").join("goodbyedpi.exe"),
        PathBuf::from("motor").join("WinDivert.dll"),
        PathBuf::from("motor").join("WinDivert64.sys"),
        // Silinmeden önce içine girilen gerçek klasörler kilitlenir (yarış engeli); junction'lar asla!
        PathBuf::from("motor").join("alt"),
        PathBuf::from("motor").join("alt").join("derin"),
        PathBuf::from("webview"),
        PathBuf::from("webview").join("EBWebView"),
        PathBuf::from("webview").join("EBWebView").join("Default"),
        PathBuf::from("yabanci"),
        PathBuf::from("yabanci").join("daha"),
        PathBuf::from("yabanci").join("daha").join("derin"),
    ];
    bek_kilit.sort();
    assert_eq!(kilitlenen, bek_kilit);
    assert!(hedef.join("h.txt").is_file());
    assert_eq!((sddl_oku(&hedef), sddl_oku(&hedef.join("h.txt"))), once);

    assert!(!korumali_mi(d.path()));

    // SDDL korumalı durum tanıma.
    let iyi = "O:BAD:PAI(A;OICI;0x1200a9;;;BU)(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)";
    for (sddl, beklenen) in [
        (iyi.to_string(), true),
        (iyi.replace("O:BA", "O:SY"), true),
        (format!("{iyi}(A;CIID;DCLCRPCR;;;BU)"), false),
        (iyi.replace("D:PAI", "D:AI"), false),
        (iyi.replace("O:BA", "O:S-1-5-21-1-2-3-1000"), false),
        (iyi.replace("0x1200a9;;;BU", "FA;;;BU"), false),
        (
            "O:BAD:AI(A;OICIID;FA;;;SY)(A;OICIID;FA;;;BA)(A;OICIIOID;GA;;;CO)(A;OICIID;0x1200a9;;;BU)(A;CIID;DCLCRPCR;;;BU)".to_string(),
            false,
        ),
        (String::new(), false),
    ] {
        assert_eq!(korumali_mi_sddl(&sddl), beklenen, "{sddl}");
    }
}

// 18. Bağlantı denetimi + yönetici yokken veri_hazirla.
#[test]
fn t18_baglanti_ve_veri_hazirla() {
    let d = GeciciKlasor::yeni("baglanti");
    let gercek = d.path().join("gercek");
    let bag = d.path().join("bag");
    fs::create_dir_all(&gercek).unwrap();
    baglanti_denetle(&gercek).unwrap();
    assert!(!baglanti_mi(&gercek));

    assert!(junction_olustur(&bag, &gercek), "junction oluşturulamadı");
    assert!(baglanti_mi(&bag));
    let err = baglanti_denetle(&bag.join("motor")).unwrap_err();
    assert!(err.0.contains("bağlantı"), "{}", err.0);

    // Alt ağaçtaki bağlantı da agac_baglanti_denetle ile yakalanmalı (WebView2 veri klasörü koruması).
    let wv = d.path().join("wv");
    fs::create_dir_all(wv.join("EBWebView")).unwrap();
    assert!(
        junction_olustur(&wv.join("EBWebView").join("j"), &gercek),
        "webview alt junction oluşturulamadı"
    );
    assert!(agac_baglanti_denetle(&wv).is_err());

    // Atomik DACL yazımı: junction'da reddedilmeli ve hedefe dokunmamalı.
    let hedef_sddl_once = sddl_oku(&gercek);
    let sid = oturum_kullanici_sid().unwrap();
    let test_sddl = format!("D:P(A;OICI;FA;;;{sid})(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)");
    assert!(dacl_sddl_uygula_tutamac(&bag, &test_sddl, false).is_err());
    assert_eq!(sddl_oku(&gercek), hedef_sddl_once);

    // Önceden yabancı açık ACE (WD = Everyone) olan klasörde atomik DACL yabancı ACE'yi silmeli.
    let acl_dir = d.path().join("acl_temiz");
    fs::create_dir_all(&acl_dir).unwrap();
    let yabanci_sddl = format!("D:P(A;OICI;FA;;;{sid})(A;OICI;FA;;;WD)");
    dacl_sddl_uygula_tutamac(&acl_dir, &yabanci_sddl, false).unwrap();
    assert!(sddl_oku(&acl_dir).contains(";;;WD)"));
    dacl_sddl_uygula_tutamac(&acl_dir, &test_sddl, false).unwrap();
    let yeni_sddl = sddl_oku(&acl_dir);
    assert!(!yeni_sddl.contains(";;;WD)"), "yabancı ACE silinmeliydi: {yeni_sddl}");
    assert!(yeni_sddl.contains("D:P"), "korumalı DACL olmalıydı: {yeni_sddl}");

    // Üst klasör ACL denetimi: güvenilir üst yolları kabul eder, kullanıcıya yazılabilir üst yolu reddeder.
    let pd_sddl = "O:SYD:PAI(A;OICIIO;GA;;;CO)(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)(A;CI;DCLCRPCR;;;BU)";
    assert!(ust_klasorler_guvenli_mi_sddl(&d.path().join("veri"), |_| pd_sddl.to_string()).is_ok());
    let kotu_ust = "O:S-1-5-21-1-2-3-1000D:AI(A;OICI;FA;;;BU)";
    assert!(ust_klasorler_guvenli_mi_sddl(&d.path().join("veri"), |_| kotu_ust.to_string()).is_err());
    assert!(ust_klasorler_guvenli_mi_sddl(&bag.join("veri"), |_| pd_sddl.to_string()).is_err());

    fs::remove_dir(&bag).unwrap();

    let kok = d.path().join("veri");
    let silinen = veri_hazirla(&kok, false, true, false).unwrap();
    assert!(silinen.is_empty());
    assert!(kok.join("motor").is_dir());
    assert!(kok.join("simgeler").is_dir());
}

// 20. Bağlantı testi hedefleri + baglanti_dene alan adı reddi.
#[test]
fn t20_test_hedefleri() {
    let k = katalog_yukle().unwrap();
    let yedek = str_vec(&["discord.com", "www.roblox.com"]);
    assert_eq!(
        test_hedefleri(&ac(varsayilan(&k), &["discord", "roblox"]), &k),
        str_vec(&["discord.com", "roblox.com"])
    );
    assert_eq!(
        test_hedefleri(&ac(varsayilan(&k), &["roblox"]), &k),
        str_vec(&["roblox.com"])
    );
    assert_eq!(
        test_hedefleri(&ac(varsayilan(&k), &["discord", "chrome"]), &k),
        yedek
    );
    let temiz = ayar_dogrula(
        &json!({"uygulamalar": [{"id": "hepsi", "acik": true}, {"id": "discord", "acik": true}]}),
        &k,
    );
    let a_hepsi = ayar_mapten_birlestir(temiz, &k, &HashSet::new());
    assert_eq!(test_hedefleri(&a_hepsi, &k), yedek);
    assert_eq!(test_hedefleri(&ac(varsayilan(&k), &[]), &k), yedek);

    let mut a3 = ac(varsayilan(&k), &["discord", "roblox"]);
    for i in 0..3 {
        a3.uygulamalar.push(AyarUygulama {
            id: format!("ozel-{i}"),
            acik: true,
            ad: Some(i.to_string()),
            tur: Some("alan".to_string()),
            alanlar: Some(vec![format!("site{i}.com"), "x.com".to_string()]),
            exe: None,
        });
    }
    a3.uygulamalar.push(AyarUygulama {
        id: "ozel-bos".to_string(),
        acik: true,
        ad: Some("Boş".to_string()),
        tur: Some("alan".to_string()),
        alanlar: Some(vec![]),
        exe: None,
    });
    assert_eq!(
        test_hedefleri(&a3, &k),
        str_vec(&["discord.com", "roblox.com", "site0.com"])
    );
    assert!(!baglanti_dene("kotu host\r\nX: y", Duration::from_secs(1)));
    assert!(!baglanti_dene("", Duration::from_secs(1)));
}

// 21. "En iyi ayarı bul" durum makinesi (SahteMotor + sahte saat).
struct SahteMotor {
    profil: String,
    dns: String,
    acik: bool,
    acilan_profil: HashSet<String>,
    acilan_cift: HashSet<(String, String)>,
    motorsuz_acik: bool,
    baslamaz: bool,
    hiz: HashMap<String, f64>,
    bozuk: HashMap<String, String>,
    t: f64,
    soguk: HashSet<String>,
    gecmis: Vec<(String, String, bool)>,
    bildirim: Vec<TestBildirim>,
}

impl SahteMotor {
    fn yeni(profil: &str, acik: bool, dns: &str) -> Self {
        Self {
            profil: profil.to_string(),
            dns: dns.to_string(),
            acik,
            acilan_profil: HashSet::new(),
            acilan_cift: HashSet::new(),
            motorsuz_acik: false,
            baslamaz: false,
            hiz: HashMap::new(),
            bozuk: HashMap::new(),
            t: 0.0,
            soguk: HashSet::new(),
            gecmis: Vec::new(),
            bildirim: Vec::new(),
        }
    }

    fn uygula(&mut self, p: &str, d: &str, acik: bool) -> bool {
        self.gecmis.push((p.to_string(), d.to_string(), acik));
        self.profil = p.to_string();
        self.dns = d.to_string();
        self.acik = acik && !self.baslamaz;
        self.soguk = ["discord.com", "roblox.com"]
            .into_iter()
            .map(String::from)
            .collect();
        if acik { self.acik } else { true }
    }

    fn dene(&mut self, host: &str) -> bool {
        let baz_ms = self.hiz.get(&self.dns).copied().unwrap_or(100.0);
        let ek = if self.soguk.remove(host) { 500.0 } else { 0.0 };
        self.t += (baz_ms + ek) / 1000.0;
        if !self.acik {
            return self.motorsuz_acik;
        }
        let profil_ok = self.acilan_profil.contains(&self.profil)
            || self
                .acilan_cift
                .contains(&(self.profil.clone(), self.dns.clone()));
        profil_ok && self.bozuk.get(&self.dns).map(String::as_str) != Some(host)
    }
}

#[test]
fn t21_ayar_ara_durum_makinesi() {
    let k = katalog_yukle().unwrap();
    let prof: Vec<(String, String)> = vec![
        ("p1".into(), "Ayar 1".into()),
        ("p2".into(), "Ayar 2".into()),
        ("p3".into(), "Ayar 3".into()),
        ("p4".into(), "Ayar 4".into()),
    ];
    let dnsler: Vec<(String, String, bool)> = k
        .dns
        .iter()
        .map(|d| (d.id.clone(), d.ad.clone(), d.otomatik_secilebilir))
        .collect();
    let oto_set: HashSet<&str> = dnsler
        .iter()
        .filter(|(_, _, o)| *o)
        .map(|(id, _, _)| id.as_str())
        .collect();
    assert_eq!(oto_set, HashSet::from(["yandex", "quad9", "cloudflare"]));
    let hedef = str_vec(&["discord.com", "roblox.com"]);

    let calistir_ara = |m: &RefCell<SahteMotor>, hiz_olc: bool| {
        let (p0, d0, a0) = {
            let b = m.borrow();
            (b.profil.clone(), b.dns.clone(), b.acik)
        };
        ayar_ara(
            &prof,
            &dnsler,
            &p0,
            &d0,
            a0,
            &hedef,
            |h| m.borrow_mut().dene(h),
            |p, d, a| m.borrow_mut().uygula(p, d, a),
            || false,
            |b| m.borrow_mut().bildirim.push(b),
            hiz_olc,
            || m.borrow().t,
        )
    };

    // 1) Yalnız erişim (varsayılan): hız turu yok, tek deneme.
    {
        let mut sm = SahteMotor::yeni("p1", false, "yandex");
        sm.acilan_profil.insert("p1".into());
        sm.hiz = HashMap::from([
            ("yandex".into(), 100.0),
            ("quad9".into(), 1.0),
            ("cloudflare".into(), 1.0),
        ]);
        let m = RefCell::new(sm);
        let denenen = RefCell::new(Vec::new());
        let s = ayar_ara(
            &prof,
            &dnsler,
            "p1",
            "yandex",
            false,
            &hedef,
            |h| {
                denenen.borrow_mut().push(h.to_string());
                m.borrow_mut().dene(h)
            },
            |p, d, a| m.borrow_mut().uygula(p, d, a),
            || false,
            |b| m.borrow_mut().bildirim.push(b),
            false,
            || m.borrow().t,
        );
        assert_eq!((s.sonuc.as_str(), s.profil.as_str(), s.dns.as_str()), ("bulundu", "p1", "yandex"));
        assert_eq!(m.borrow().gecmis, vec![("p1".into(), "yandex".into(), false), ("p1".into(), "yandex".into(), true)]);
        assert_eq!(denenen.borrow().len(), 4);
        assert!(s.metin.contains("DNS değişmedi: Yandex.") && !s.metin.contains(" ms"));
        assert_eq!(m.borrow().bildirim[0].toplam, Some(5));
    }

    // 2) Yalnız erişimde DNS yedeği: AdGuard -> Yandex p2.
    {
        let mut sm = SahteMotor::yeni("p1", false, "adguard");
        sm.acilan_cift.insert(("p2".into(), "yandex".into()));
        let m = RefCell::new(sm);
        let s = calistir_ara(&m, false);
        assert_eq!((s.profil.as_str(), s.dns.as_str()), ("p2", "yandex"));
        assert!(s.metin.contains("DNS değiştirildi: AdGuard yerine Yandex (seçili DNS bu internette çalışmadı)."));
        assert!(!s.metin.contains(" ms"));
    }

    // 3) Otomatik seçilemeyen DNS (AdGuard) çalışıyor: korunur, hız turu yapılmaz.
    {
        let mut sm = SahteMotor::yeni("p1", false, "adguard");
        sm.acilan_profil.insert("p3".into());
        let m = RefCell::new(sm);
        let s = calistir_ara(&m, true);
        assert_eq!((s.sonuc.as_str(), s.profil.as_str(), s.dns.as_str()), ("bulundu", "p3", "adguard"));
        assert!(s.metin.contains("DNS değişmedi: AdGuard") && s.metin.contains("hız turu yapılmadı"));
    }

    // 4) Seçili profilden başlar, kalanlar katalog sırasıyla.
    {
        let mut sm = SahteMotor::yeni("p3", true, "yok");
        sm.acilan_profil.insert("p2".into());
        let m = RefCell::new(sm);
        let s = calistir_ara(&m, true);
        assert_eq!(s.profil, "p2");
        assert_eq!(
            m.borrow().gecmis,
            vec![
                ("p3".into(), "yok".into(), false),
                ("p3".into(), "yok".into(), true),
                ("p1".into(), "yok".into(), true),
                ("p2".into(), "yok".into(), true),
            ]
        );
    }

    // 5) Hız turu: Yandex en hızlı, geri dönülür.
    {
        let mut sm = SahteMotor::yeni("p1", false, "yandex");
        sm.acilan_profil.insert("p1".into());
        sm.hiz = HashMap::from([
            ("yandex".into(), 50.0),
            ("quad9".into(), 80.0),
            ("cloudflare".into(), 90.0),
        ]);
        let m = RefCell::new(sm);
        let s = calistir_ara(&m, true);
        assert_eq!((s.dns.as_str(), m.borrow().dns.as_str(), m.borrow().acik), ("yandex", "yandex", true));
        assert!(s.metin.contains("Yandex 100 ms, Quad9 160 ms, Cloudflare 180 ms"));
        assert_eq!(m.borrow().bildirim[0].toplam, Some(1 + 4 + 2));
    }

    // 6) Başka DNS belirgin biçimde hızlı: Cloudflare'a geçilir.
    {
        let mut sm = SahteMotor::yeni("p1", true, "yandex");
        sm.acilan_profil.insert("p1".into());
        sm.hiz = HashMap::from([
            ("yandex".into(), 100.0),
            ("quad9".into(), 90.0),
            ("cloudflare".into(), 40.0),
        ]);
        let m = RefCell::new(sm);
        let s = calistir_ara(&m, true);
        assert_eq!((s.dns.as_str(), m.borrow().dns.as_str()), ("cloudflare", "cloudflare"));
        assert!(s.metin.contains("DNS değiştirildi: Yandex yerine Cloudflare (daha hızlı)"));
        assert!(s.metin.contains("Cloudflare 80 ms"));
    }

    // 7) Eşiğin altında hızlı: Yandex kalır.
    for hiz in [
        HashMap::from([("yandex".into(), 100.0), ("quad9".into(), 200.0), ("cloudflare".into(), 85.0)]),
        HashMap::from([("yandex".into(), 20.0), ("quad9".into(), 200.0), ("cloudflare".into(), 10.0)]),
    ] {
        let mut sm = SahteMotor::yeni("p1", true, "yandex");
        sm.acilan_profil.insert("p1".into());
        sm.hiz = hiz;
        let m = RefCell::new(sm);
        let s = calistir_ara(&m, true);
        assert_eq!(s.dns, "yandex");
        assert!(s.metin.contains("belirgin biçimde daha hızlısı yok"));
    }

    // 8) Bir adresin açılmadığı DNS seçilmez.
    {
        let mut sm = SahteMotor::yeni("p1", true, "yandex");
        sm.acilan_profil.insert("p1".into());
        sm.hiz = HashMap::from([("yandex".into(), 100.0), ("quad9".into(), 100.0), ("cloudflare".into(), 1.0)]);
        sm.bozuk.insert("cloudflare".into(), "roblox.com".into());
        let m = RefCell::new(sm);
        let s = calistir_ara(&m, true);
        assert_eq!(s.dns, "yandex");
        assert!(s.metin.contains("Cloudflare açılmadı"));
    }

    // 9) Hiçbiri işe yaramaz: 12 / 16 deneme + geri yükleme.
    for (bas_acik, dns, sayi, hiz) in [
        (true, "yandex", 12usize, true),
        (false, "yandex", 12, true),
        (true, "adguard", 16, true),
        (false, "adguard", 16, false),
    ] {
        let m = RefCell::new(SahteMotor::yeni("p2", bas_acik, dns));
        let s = calistir_ara(&m, hiz);
        assert_eq!(s.sonuc, "yok");
        assert_eq!(s.metin, HICBIRI);
        let b = m.borrow();
        assert_eq!((b.profil.as_str(), b.dns.as_str(), b.acik), ("p2", dns, bas_acik));
        let acik_say = b.gecmis.iter().filter(|g| g.2).count();
        assert_eq!(acik_say, sayi + usize::from(bas_acik));
    }

    // 10) Motorsuz zaten açılıyor.
    {
        let mut sm = SahteMotor::yeni("p1", true, "yandex");
        sm.motorsuz_acik = true;
        let m = RefCell::new(sm);
        let s = calistir_ara(&m, true);
        assert_eq!(s.sonuc, "zaten");
        assert_eq!(s.metin, ZATEN);
    }

    // 11) Motor açılamıyor.
    {
        let mut sm = SahteMotor::yeni("p1", false, "yandex");
        sm.baslamaz = true;
        let m = RefCell::new(sm);
        let s = calistir_ara(&m, true);
        assert_eq!(s.sonuc, "motor");
        assert_eq!(m.borrow().gecmis.len(), 3);
    }

    // 12) İptal (hız turunun ortasında).
    {
        let mut sm = SahteMotor::yeni("p2", false, "yandex");
        sm.acilan_profil.insert("p1".into());
        let m = RefCell::new(sm);
        let s = ayar_ara(
            &prof,
            &dnsler,
            "p2",
            "yandex",
            false,
            &hedef,
            |h| m.borrow_mut().dene(h),
            |p, d, a| m.borrow_mut().uygula(p, d, a),
            || m.borrow().gecmis.contains(&("p1".into(), "quad9".into(), true)),
            |b| m.borrow_mut().bildirim.push(b),
            true,
            || m.borrow().t,
        );
        assert_eq!(s.sonuc, "iptal");
        assert_eq!(s.metin, IPTAL);
        assert_eq!((m.borrow().profil.as_str(), m.borrow().dns.as_str(), m.borrow().acik), ("p2", "yandex", false));
    }
}

// 23. Korumalı konum denetimi (gerçek geçici klasör + sahte SDDL'ler).
#[test]
fn t23_korumali_konum_mu() {
    let d = GeciciKlasor::yeni("konum");
    let uyg = d.path().join("KGate");
    let exe = uyg.join("KGate.exe");
    yaz(&exe, b"x");
    yaz(&uyg.join("_internal").join("python313.dll"), b"x");

    assert!(!korumali_konum_mu(&exe));
    assert!(!korumali_konum_mu(&uyg.join("yok.exe")));
    assert!(!korumali_konum_mu(Path::new(r"\\sunucu\pay\KGate.exe")));
    assert!(!korumali_konum_mu(Path::new(r"\/sunucu\pay\KGate.exe")));
    assert!(!korumali_konum_mu(Path::new(r"/\sunucu\pay\KGate.exe")));
    assert!(!korumali_konum_mu(Path::new(r"\??\UNC\sunucu\pay\KGate.exe")));

    let ti = "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464";
    let kok_sddl = format!(
        "O:{ti}D:PAI(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)(A;OICI;0x1200a9;;;BU)(A;OICIIO;SDGXGWGR;;;AU)(A;;LC;;;AU)(A;;0x1000a1;;;S-1-15-3-65536-1)"
    );
    let pf_sddl = format!(
        "O:BAD:AI(A;ID;FA;;;{ti})(A;CIIOID;GA;;;{ti})(A;ID;FA;;;SY)(A;OICIIOID;GA;;;SY)(A;ID;FA;;;BA)(A;OICIIOID;GA;;;BA)(A;ID;0x1200a9;;;BU)(A;OICIIOID;GXGR;;;BU)(A;OICIIOID;GA;;;CO)(A;ID;0x1200a9;;;AC)"
    );
    let masaustu =
        "O:S-1-5-21-1-2-3-1000D:AI(A;OICI;0x1301bf;;;BU)(A;OICIID;FA;;;SY)(A;OICIID;FA;;;BA)";

    let sahte_test = |ozel: Option<(&str, &str)>| -> bool {
        korumali_konum_mu_sddl(&exe, |yol| {
            if let Some((parca, sddl)) = ozel {
                if yol
                    .to_string_lossy()
                    .to_lowercase()
                    .ends_with(&parca.to_lowercase())
                {
                    return sddl.to_string();
                }
            }
            if yol.parent().is_none() {
                kok_sddl.clone()
            } else {
                pf_sddl.clone()
            }
        })
    };

    assert!(sahte_test(None));

    let ust_ad = d.path().file_name().unwrap().to_str().unwrap();
    let senaryolar: Vec<(&str, String, &str)> = vec![
        ("python313.dll", masaustu.to_string(), "_internal DLL yazılabilir"),
        ("_internal", format!("{pf_sddl}(A;;0x2;;;AU)"), "_internal dosya ekleme"),
        (
            "KGate.exe",
            pf_sddl.replace("O:BA", "O:S-1-5-21-1-2-3-1000"),
            "sahibi sıradan kullanıcı",
        ),
        (ust_ad, format!("{pf_sddl}(A;;DT;;;BU)"), "üst klasörde DT"),
        (
            ust_ad,
            format!("{pf_sddl}(A;;0x10000;;;S-1-5-21-1-2-3-1000)"),
            "üst klasör silme",
        ),
        (ust_ad, format!("{pf_sddl}(A;;WD;;;BU)"), "üst klasör WD"),
        ("KGate.exe", "O:BAD:NO_ACCESS_CONTROL".to_string(), "boş DACL"),
        ("KGate.exe", format!("{pf_sddl}(XA;;FA;;;WD;(x))"), "koşullu ACE"),
        ("KGate.exe", format!("{pf_sddl}(A;;ZZ;;;BU)"), "tanınmayan hak kodu"),
        ("KGate.exe", String::new(), "izin okunamadı"),
    ];
    for (parca, sddl, neden) in &senaryolar {
        assert!(!sahte_test(Some((parca, sddl))), "{neden}");
    }

    assert!(sahte_test(Some((
        "KGate.exe",
        &format!("{pf_sddl}(D;;FA;;;BU)(A;;FR;;;BU)")
    ))));
    assert!(sahte_test(Some((
        "KGate.exe",
        &format!("{pf_sddl}(A;;FRFR;;;BU)")
    ))));

    assert!(
        junction_olustur(&uyg.join("_internal").join("j"), d.path()),
        "t23 junction oluşturulamadı"
    );
    assert!(!sahte_test(None));
}

// 24. Görev okuma, otomatik_durum, 1.0.0 taşıması ve korumasız konum reddi.
#[test]
fn t24_gorev_oku_ve_tasi() {
    assert_eq!(
        gorev_oku(&gorev_xml(r"C:\Program Files\KGate\KGate.exe", "--tray", r"PC\Ayşe")),
        Some((r"C:\Program Files\KGate\KGate.exe".to_string(), "--tray".to_string()))
    );
    assert_eq!(
        gorev_oku(&gorev_xml(r#""C:\a & b\K.exe""#, "--tray", "x")),
        Some((r"C:\a & b\K.exe".to_string(), "--tray".to_string()))
    );
    let iki = gorev_xml("a.exe", "", "x")
        .replace("</Exec>", "</Exec><Exec><Command>b.exe</Command></Exec>");
    assert_eq!(gorev_oku(&iki), None);
    assert_eq!(gorev_oku("bozuk <xml"), None);
    assert_eq!(gorev_oku(""), None);

    let gercek_xml = [
        r#"<?xml version="1.0" encoding="UTF-16"?>"#,
        r#"<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">"#,
        r#"  <Actions Context="Author"><Exec><Command>C:\ProgramData\KGate\KGate.exe</Command><Arguments>--tray</Arguments></Exec></Actions>"#,
        r#"</Task>"#,
    ]
    .join("\r\r\n");

    assert_eq!(
        gorev_hedefi_ile(|_| Some((false, Vec::new()))),
        None
    );
    assert_eq!(
        gorev_hedefi_ile(|_| Some((true, gercek_xml.as_bytes().to_vec()))),
        Some((r"C:\ProgramData\KGate\KGate.exe".to_string(), "--tray".to_string()))
    );
    assert_eq!(
        gorev_hedefi_ile(|_| Some((true, b"ERROR: bozuk".to_vec()))),
        Some((String::new(), String::new()))
    );

    let d = GeciciKlasor::yeni("gorev_durum");
    let sahte_exe = d.path().join("KGate.exe");
    yaz(&sahte_exe, b"");
    let sahte_str = sahte_exe.to_string_lossy().into_owned();
    assert!(otomatik_durum_ile(
        Some((sahte_str.clone(), "--tray".to_string())),
        &sahte_exe,
        "--tray"
    ));
    assert!(otomatik_durum_ile(
        Some((sahte_str.to_uppercase(), "--tray".to_string())),
        &sahte_exe,
        "--tray"
    ));
    assert!(!otomatik_durum_ile(
        Some((sahte_str.clone(), String::new())),
        &sahte_exe,
        "--tray"
    ));
    assert!(!otomatik_durum_ile(
        Some((format!("{sahte_str}.yok"), "--tray".to_string())),
        &sahte_exe,
        "--tray"
    ));
    assert!(!otomatik_durum_ile(
        Some((String::new(), String::new())),
        &sahte_exe,
        "--tray"
    ));
    assert!(!otomatik_durum_ile(None, &sahte_exe, "--tray"));

    let eski = Path::new(r"C:\ProgramData\KGate\KGate.exe");
    let eski_str = eski.to_string_lossy().into_owned();

    // Taşındı
    let mut cagrilar = Vec::new();
    let r = eski_gorev_tasi_ile(
        eski,
        || Some((eski_str.to_lowercase(), "--tray".into())),
        |ac| {
            cagrilar.push(ac);
            Ok(true)
        },
    );
    assert_eq!(r, Some(TasiSonuc::Tasindi));
    assert_eq!(cagrilar, vec![true]);

    // Kurulamadı -> silindi
    cagrilar.clear();
    let r = eski_gorev_tasi_ile(
        eski,
        || Some((eski_str.clone(), "--tray".into())),
        |ac| {
            cagrilar.push(ac);
            if ac {
                Err(MotorHatasi(KURULU_DEGIL.into()))
            } else {
                Ok(true)
            }
        },
    );
    assert_eq!(r, Some(TasiSonuc::Silindi));
    assert_eq!(cagrilar, vec![true, false]);

    // Çözümlenemiyor -> silindi
    cagrilar.clear();
    let r = eski_gorev_tasi_ile(
        eski,
        || Some((String::new(), String::new())),
        |ac| {
            cagrilar.push(ac);
            Ok(true)
        },
    );
    assert_eq!(r, Some(TasiSonuc::Silindi));
    assert_eq!(cagrilar, vec![false]);

    // Korumasız konumda COM kayıt çağrısı hiç yapılmaz.
    let mut cagrildi = false;
    let err = otomatik_ayarla_ile(
        true,
        &sahte_exe,
        "--tray",
        |_| false,
        |_| {
            cagrildi = true;
            Ok(true)
        },
    )
    .unwrap_err();
    assert_eq!(err.0, KURULU_DEGIL);
    assert!(!cagrildi);

    // Korumalı konumda XML bellekten doğrudan COM'a geçer; diske gorev.xml yazılmaz.
    let mut alinan = None;
    let ok = otomatik_ayarla_ile(
        true,
        &sahte_exe,
        "--tray",
        |_| true,
        |islem| {
            alinan = Some(islem);
            Ok(true)
        },
    )
    .unwrap();
    assert!(ok);
    match alinan {
        Some(GorevIslem::Kaydet { ad, xml }) => {
            assert_eq!(ad, "KGate");
            assert!(xml.contains("<Command>") && xml.contains("--tray"));
        }
        other => panic!("beklenen GorevIslem::Kaydet, gelen: {other:?}"),
    }
    assert!(!d.path().join("gorev.xml").exists());

    // Canlı Windows Task Scheduler COM arayüzüne salt okunur bağlantı doğrulaması (görev oluşturmaz).
    gorev_com_kok_erisim_test().expect("Task Scheduler COM kök klasörü okunabilmeli");
}

// 25. Sürüm + --yonetici-yok güvenlik kuralı.
#[test]
fn t25_surum_ve_gelistirme_bayragi() {
    let parcalar: Vec<&str> = SURUM.split('.').collect();
    assert_eq!(parcalar.len(), 3);
    assert!(parcalar
        .iter()
        .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())));

    let kok = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for dosya in ["Oku beni.txt", "CHANGELOG.md"] {
        let metin = fs::read_to_string(kok.join(dosya)).unwrap();
        assert!(metin.contains(SURUM), "{dosya}");
    }

    // GUVENLIK.md: --yonetici-yok yönetici süreçte kesinlikle yok sayılır.
    let args = str_vec(&["KGate.exe", "--yonetici-yok"]);
    assert!(gelistirme_mi_args(&args, false));
    assert!(!gelistirme_mi_args(&args, true));
}

// 22. Gerçek ağ ve TLS doğrulama testleri (çevrimdışı ortamda #[ignore]; ağ varken --ignored ile çalıştırın).
#[test]
#[ignore = "gerçek internet bağlantısı gerektirir"]
fn t22_gercek_ag_tls_pozitif() {
    assert!(
        baglanti_dene("www.microsoft.com", Duration::from_secs(5)),
        "geçerli HTTPS bağlantısı başarılı olmalıydı"
    );
}

#[test]
#[ignore = "gerçek internet bağlantısı gerektirir"]
fn t22_gercek_ag_tls_negatif() {
    assert!(
        !baglanti_dene("wrong.host.badssl.com", Duration::from_secs(5)),
        "yanlış alan adlı sertifika reddedilmeliydi"
    );
    assert!(
        !baglanti_dene("expired.badssl.com", Duration::from_secs(5)),
        "süresi dolmuş sertifika reddedilmeliydi"
    );
    assert!(
        !baglanti_dene("self-signed.badssl.com", Duration::from_secs(5)),
        "kendi imzalı sertifika reddedilmeliydi"
    );
}

// 26. Güvenlik sertleştirme gerileme testleri (KnownFolders, NtQueryInformationProcess,
// WEBVIEW2_* temizliği, WebView gezinme filtresi, token SID, sınırlı satır okuma, tek_kopya).
#[test]
fn t26_guvenlik_sertlestirmeleri() {
    // KnownFolders: ProgramData ve LOCALAPPDATA ortam değişkeni değiştirilse bile gerçek sistem yolunu döner.
    let once_pd = std::env::var_os("ProgramData");
    let once_la = std::env::var_os("LOCALAPPDATA");
    std::env::set_var("ProgramData", r"C:\SahteProgramDataTest");
    std::env::set_var("LOCALAPPDATA", r"C:\SahteLocalAppDataTest");
    let veri = veri_klasoru(false);
    let local_app = yerel_uygulama_verisi().expect("FOLDERID_LocalAppData çözülebilmeli");
    match once_pd {
        Some(v) => std::env::set_var("ProgramData", v),
        None => std::env::remove_var("ProgramData"),
    }
    match once_la {
        Some(v) => std::env::set_var("LOCALAPPDATA", v),
        None => std::env::remove_var("LOCALAPPDATA"),
    }
    assert!(
        !veri.to_string_lossy().contains("SahteProgramDataTest"),
        "ProgramData env var kullanılmamalı: {}",
        veri.display()
    );
    assert!(
        !local_app.to_string_lossy().contains("SahteLocalAppDataTest"),
        "LOCALAPPDATA env var kullanılmamalı: {}",
        local_app.display()
    );

    // NtQueryInformationProcess(ProcessCommandLineInformation=60): PowerShell olmadan komut satırı okur.
    let kendi_komut = calisan_komut_oku(std::process::id());
    assert!(
        !kendi_komut.is_empty() && kendi_komut.to_ascii_lowercase().contains(".exe"),
        "kendi komut satırı okunabilmeliydi: {kendi_komut:?}"
    );

    // WEBVIEW2_* ortam değişkeni temizliği (büyük/küçük harf duyarsız).
    std::env::set_var("WEBVIEW2_BROWSER_EXECUTABLE_FOLDER", r"C:\evil");
    std::env::set_var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", "--remote-debugging-port=9222");
    std::env::set_var("webview2_user_data_folder", r"C:\evil2");
    std::env::set_var("KGATE_TEST_KORUNAN", "1");
    webview2_ortam_temizle();
    assert!(std::env::var_os("WEBVIEW2_BROWSER_EXECUTABLE_FOLDER").is_none());
    assert!(std::env::var_os("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").is_none());
    assert!(std::env::var_os("webview2_user_data_folder").is_none());
    assert_eq!(std::env::var("KGATE_TEST_KORUNAN").ok().as_deref(), Some("1"));
    std::env::remove_var("KGATE_TEST_KORUNAN");

    // WebView gezinme kısıtlayıcısı: yalnız http://tauri.localhost (portsuz).
    assert!(gezinme_izinli_mi("http", Some("tauri.localhost"), None));
    assert!(!gezinme_izinli_mi("https", Some("tauri.localhost"), None));
    assert!(!gezinme_izinli_mi("http", Some("tauri.localhost"), Some(8080)));
    assert!(!gezinme_izinli_mi("file", None, None));
    assert!(!gezinme_izinli_mi("https", Some("example.com"), None));
    assert!(!gezinme_izinli_mi("javascript", None, None));

    // Görev UserId token SID'inden gelir (S-1-5-...).
    let sid = oturum_kullanici_sid().expect("token user SID okunabilmeli");
    assert!(sid.starts_with("S-1-5-"), "geçersiz SID: {sid}");

    // Sınırlı satır okuma: aşırı uzun satırda bellek sınırlı kalır ve sonraki satır kaybolmaz.
    let mut ham_girdi = vec![b'A'; 200];
    ham_girdi.push(b'\n');
    ham_girdi.extend_from_slice(b"ikinci\n");
    let mut okuyucu = std::io::Cursor::new(ham_girdi);
    let mut satir = Vec::new();
    assert!(satir_oku_sinirli(&mut okuyucu, &mut satir, 32).unwrap());
    assert_eq!(satir.len(), 32);
    assert!(satir_oku_sinirli(&mut okuyucu, &mut satir, 32).unwrap());
    assert_eq!(satir, b"ikinci\n");
    assert!(!satir_oku_sinirli(&mut okuyucu, &mut satir, 32).unwrap());

    // oem_coz sınır denetimi.
    assert_eq!(oem_coz(b""), "");
    assert_eq!(oem_coz(b"merhaba"), "merhaba");

    // tek_kopya geliştirme kipinde ikinci açılışı yakalayıp ilkini uyarır.
    if let Ok(Some(olay)) = tek_kopya(true, false) {
        assert!(tek_kopya(true, false).unwrap().is_none());
        assert!(olay.bekle(100));
    }
}

// 27. Tur 3 güvenlik ve güncelleyici testleri:
// - CreateDirectoryW ile korumalı SD kök oluşturma (yükseltilmemiş varyant)
// - Güvenilmeyen kök -> kenara yeniden adlandırma -> taze kök + doğrulanmış içerik aktarımı
// - Alt klasörlerde açık (explicit) ACE tespiti ve yeniden oluşturma
// - ayar_dogrula'da guncelleme_denetle anahtarı
// - yerel_sabit_exe junction/symlink reddi
// - WebView2 veri klasörü konumu ve %VAR% doğrulayıcısı
#[test]
fn t27_tur3_kok_sd_ve_yeniden_olusturma() {
    let sid = oturum_kullanici_sid().expect("kullanıcı SID okunabilmeli");
    // Yükseltilmemiş test için mevcut kullanıcıya tam hak veren korumalı (P) SDDL.
    let test_sddl = format!("D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;FA;;;{sid})");
    let test_korumali = |p: &Path| {
        let s = sddl_oku(p);
        s.contains("D:P")
            && s.contains("(A;OICI;FA;;;SY)")
            && s.contains("(A;OICI;FA;;;BA)")
            && kullanici_ace_var(&s, &sid)
            && !s.contains(";;;BU)")
    };

    // 1) Tek CreateDirectoryW çağrısıyla korumalı kök oluşturma.
    let d1 = GeciciKlasor::yeni("sd_yeni_kok");
    let kok1 = d1.path().join("KGate");
    klasor_olustur_sd(&kok1, &test_sddl).expect("korumalı SD ile klasör oluşturulabilmeli");
    assert!(test_korumali(&kok1), "SDDL: {}", sddl_oku(&kok1));
    // Aynı ad zaten varken tekrar çağırma AlreadyExists döner.
    let err = klasor_olustur_sd(&kok1, &test_sddl).unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::AlreadyExists);

    // 2) Güvenilmeyen kök -> kenara adlandırma -> taze kök + yalnız doğrulanmış içerik aktarımı.
    let d2 = GeciciKlasor::yeni("sd_guvenilmeyen");
    let kok2 = d2.path().join("KGate");
    fs::create_dir_all(kok2.join("motor")).unwrap();
    fs::create_dir_all(kok2.join("simgeler")).unwrap();
    assert!(!test_korumali(&kok2), "başlangıçta kök korunmasız olmalı");

    // Güvenilmeyen köke karışık (geçerli + zararlı) ayarlar.json, geçerli/sahte simgeler ve sahte motor koy.
    let karisik_ayar = json!({
        "profil": "sahte-profil",
        "gorunum": "koyu",
        "guncelleme_denetle": false,
        "uygulamalar": [
            {"id": "ozel-1", "acik": true, "ad": "Deneme", "tur": "alan", "alanlar": ["ornek.com"], "exe": r"\\saldirgan\paylasim\x.exe"}
        ]
    });
    yaz(&kok2.join("ayarlar.json"), karisik_ayar.to_string().as_bytes());
    yaz(&kok2.join("simgeler").join("iyi.png"), b"\x89PNG\r\n\x1a\nfake-png-body");
    yaz(&kok2.join("simgeler").join("sahte.png"), b"not-a-png");
    yaz(&kok2.join("simgeler").join("zararli.txt"), b"metin");
    yaz(&kok2.join("motor").join("goodbyedpi.exe"), b"saldirgan-motor");
    yaz(&kok2.join("yabanci.txt"), b"cop");

    veri_hazirla_sd(
        &kok2,
        &test_sddl,
        test_korumali,
        false,
        false,
        None::<&mut fn(&Path) -> Result<(), MotorHatasi>>,
        false,
    )
    .expect("güvenilmeyen kök yenilenebilmeli");

    assert!(test_korumali(&kok2), "yeni kök korumalı SD taşımalı: {}", sddl_oku(&kok2));
    assert!(yalniz_devralinan_ace_mi(&kok2.join("motor"), false));
    assert!(yalniz_devralinan_ace_mi(&kok2.join("simgeler"), false));
    assert!(yalniz_devralinan_ace_mi(&kok2.join("webview"), false));
    // Eski kenara taşınan klasör silinmiş olmalı.
    let kalan_eski: Vec<_> = fs::read_dir(d2.path())
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("KGate.eski-"))
        .collect();
    assert!(kalan_eski.is_empty(), "eski klasör temizlenmeliydi: {kalan_eski:?}");

    // Güvenilmeyen kökten YALNIZ ayarlar.json aktarılır; motor, yabancı dosya ve simgeler kopyalanmaz.
    assert!(!kok2.join("motor").join("goodbyedpi.exe").exists());
    assert!(!kok2.join("yabanci.txt").exists());
    assert!(!kok2.join("simgeler").join("sahte.png").exists());
    assert!(!kok2.join("simgeler").join("zararli.txt").exists());
    assert!(!kok2.join("simgeler").join("iyi.png").exists());

    // ayarlar.json ayar_dogrula'dan geçirilmiş olarak aktarılmış olmalı.
    let aktarilan: Value =
        serde_json::from_str(&fs::read_to_string(kok2.join("ayarlar.json")).unwrap()).unwrap();
    assert_eq!(aktarilan["gorunum"], "koyu");
    assert_eq!(aktarilan["guncelleme_denetle"], false);
    assert!(aktarilan.get("profil").is_none());
    assert!(aktarilan["uygulamalar"][0].get("exe").is_none());

    // 3) Alt klasörlerde (motor\, simgeler\, webview\) açık (explicit) ACE tespiti ve yeniden oluşturma.
    assert!(yalniz_devralinan_ace_mi_sddl(
        "O:BAD:AI(A;OICIID;FA;;;SY)(A;OICIID;FA;;;BA)(A;OICIID;0x1200a9;;;BU)",
        true
    ));
    assert!(!yalniz_devralinan_ace_mi_sddl(
        "O:BAD:AI(A;OICI;FA;;;BU)(A;OICIID;FA;;;SY)(A;OICIID;FA;;;BA)",
        true
    ));
    assert!(!yalniz_devralinan_ace_mi_sddl(
        "O:BAD:PAI(A;OICIID;FA;;;SY)(A;OICIID;FA;;;BA)",
        true
    ));
    assert!(!yalniz_devralinan_ace_mi_sddl(
        "O:S-1-5-21-1-2-3D:AI(A;OICIID;FA;;;SY)",
        true
    ));

    // Canlı dosya sisteminde motor\ klasörüne açık ACE ekle ve veri_hazirla_sd'nin yeniden kurduğunu doğrula.
    let motor_dir = kok2.join("motor");
    yaz(&motor_dir.join("goodbyedpi.exe"), b"eski-iz");
    dacl_sddl_uygula_tutamac(&motor_dir, &test_sddl, false).unwrap();
    assert!(
        !yalniz_devralinan_ace_mi(&motor_dir, false),
        "açık ACE tespit edilmeliydi: {}",
        sddl_oku(&motor_dir)
    );
    // webview\ yalnızca devralınan ACE taşırken içeriği korunmalı.
    let webview_dir = kok2.join("webview");
    yaz(&webview_dir.join("korunan.dat"), b"onbellek");
    assert!(yalniz_devralinan_ace_mi(&webview_dir, false));

    veri_hazirla_sd(
        &kok2,
        &test_sddl,
        test_korumali,
        false,
        false,
        None::<&mut fn(&Path) -> Result<(), MotorHatasi>>,
        false,
    )
    .expect("açık ACE'li alt klasör yeniden kurulabilmeli");
    assert!(yalniz_devralinan_ace_mi(&motor_dir, false));
    assert!(
        !motor_dir.join("goodbyedpi.exe").exists(),
        "açık ACE'li motor\\ silinip sıfırdan kurulmalıydı"
    );
    assert!(
        webview_dir.join("korunan.dat").exists(),
        "temiz webview\\ korunmalıydı"
    );

    // Şimdi webview\ üzerine açık ACE ekle ve veri_hazirla_sd'nin webview\'i de sıfırdan kurduğunu doğrula.
    dacl_sddl_uygula_tutamac(&webview_dir, &test_sddl, false).unwrap();
    assert!(
        !yalniz_devralinan_ace_mi(&webview_dir, false),
        "webview açık ACE tespit edilmeliydi: {}",
        sddl_oku(&webview_dir)
    );
    veri_hazirla_sd(
        &kok2,
        &test_sddl,
        test_korumali,
        false,
        false,
        None::<&mut fn(&Path) -> Result<(), MotorHatasi>>,
        false,
    )
    .expect("açık ACE'li webview yeniden kurulabilmeli");
    assert!(yalniz_devralinan_ace_mi(&webview_dir, false));
    assert!(
        !webview_dir.join("korunan.dat").exists(),
        "açık ACE'li webview\\ silinip sıfırdan kurulmalıydı"
    );
}

#[test]
fn t28_tur3_guncelleyici_ayar_ve_baglanti_reddi() {
    let k = katalog_yukle().unwrap();

    // 1) ayar_dogrula: guncelleme_denetle varsayılan true, false korunur, bozuk tipler düzeltilir.
    let vars = ayar_dogrula(&json!({}), &k);
    assert_eq!(vars["guncelleme_denetle"], Value::Bool(true));

    let kapali = ayar_dogrula(&json!({"guncelleme_denetle": false}), &k);
    assert_eq!(kapali["guncelleme_denetle"], Value::Bool(false));

    let sifir = ayar_dogrula(&json!({"guncelleme_denetle": 0}), &k);
    assert_eq!(sifir["guncelleme_denetle"], Value::Bool(false));

    let d_ayar = GeciciKlasor::yeni("gunc_ayar");
    let ayar_yol = d_ayar.path().join("ayarlar.json");
    let mut a = varsayilan_ayarlar(&k, &HashSet::new());
    assert!(a.guncelleme_denetle);
    a.guncelleme_denetle = false;
    ayar_kaydet(&ayar_yol, &a).unwrap();
    let okunan = ayar_yukle(&ayar_yol, &k);
    assert!(!okunan.guncelleme_denetle);

    // 2) yerel_sabit_exe junction ve symlink'i reddeder.
    let d_link = GeciciKlasor::yeni("sabit_exe_link");
    let hedef_dir = d_link.path().join("hedef");
    fs::create_dir_all(&hedef_dir).unwrap();
    let gercek_exe = hedef_dir.join("ornek.exe");
    yaz(&gercek_exe, b"MZ");
    assert!(yerel_sabit_exe(&gercek_exe.to_string_lossy()).is_some());

    let junc = d_link.path().join("bag");
    assert!(junction_olustur(&junc, &hedef_dir), "junction oluşturulabilmeli");
    let junc_exe = junc.join("ornek.exe");
    assert!(
        yerel_sabit_exe(&junc_exe.to_string_lossy()).is_none(),
        "junction altındaki exe reddedilmeliydi"
    );

    // Dosya symlink'i oluşturma ayrıcalığı varsa onu da doğrula.
    let sym_exe = d_link.path().join("sym.exe");
    if std::os::windows::fs::symlink_file(&gercek_exe, &sym_exe).is_ok() {
        assert!(
            yerel_sabit_exe(&sym_exe.to_string_lossy()).is_none(),
            "dosya symlink'i reddedilmeliydi"
        );
    }

    // 3) %VAR% genişletmesi dosya sistemine değmeden önce ortak doğrulayıcıdan geçer.
    std::env::set_var("KGATE_TEST_UNC", r"\\127.0.0.1\paylasim");
    assert!(yerel_sabit_desen_yol(r"%KGATE_TEST_UNC%\app.exe").is_none());
    assert!(simge_exe(&[r"%KGATE_TEST_UNC%\*\app.exe".to_string()]).is_none());
    std::env::remove_var("KGATE_TEST_UNC");

    // LOCALAPPDATA bozulsa bile bulunan_uygulamalar KnownFolder'ı kullanır.
    let once_la = std::env::var_os("LOCALAPPDATA");
    std::env::set_var("LOCALAPPDATA", r"\\saldirgan\paylasim");
    let _ = bulunan_uygulamalar(&k);
    match once_la {
        Some(v) => std::env::set_var("LOCALAPPDATA", v),
        None => std::env::remove_var("LOCALAPPDATA"),
    }

    // 4) WebView2 veri klasörü: yükseltilmiş kipte korumalı kökün içinde, geliştirme kipinde LocalAppData'da.
    let kok = Path::new(r"C:\ProgramData\KGate");
    let wv = webview_veri_klasoru(kok, true).unwrap();
    assert!(
        wv.ends_with(Path::new("KGate").join("webview")) && !wv.starts_with(kok),
        "webview yolu: {}",
        wv.display()
    );
    let dev_kok = Path::new(r"C:\ProgramData\KGate-dev");
    let dev_wv = webview_veri_klasoru(dev_kok, false).unwrap();
    assert!(
        dev_wv.ends_with(Path::new("KGate-dev").join("webview")),
        "dev webview yolu: {}",
        dev_wv.display()
    );
}

// 29. Tur 4 güvenlik testleri:
// - gecis_korumali_mi_sddl (yalnız SY+BA korumalı DACL; BU veya eksik P reddedilir)
// - gecis_geri_yukle_ile: ayarlar.json ayar_dogrula üzerinden aktarılır, gorev.var COM geri çağrısını
//   tetikler ve tüm geçiş dosyaları + geçiş klasörü tutamaçla silinir
// - gecis_geri_yukle_ile reparse point / korumasız DACL / hardlink reddi
// - güvenilmeyen kök kenara adlandırılıp silinirken içindeki junction hedefi asla izlenmez
#[test]
fn t29_tur4_gecis_geri_yukle_ve_reparse_reddi() {
    // 1) Geçiş klasörü SDDL doğrulaması.
    assert!(gecis_korumali_mi_sddl(
        "O:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)"
    ));
    assert!(gecis_korumali_mi_sddl(
        "O:SYD:PAI(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)"
    ));
    assert!(!gecis_korumali_mi_sddl(
        "O:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)"
    ));
    assert!(!gecis_korumali_mi_sddl(
        "O:BAD:AI(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)"
    ));
    assert!(!gecis_korumali_mi_sddl(
        "O:S-1-5-21-1-2-3D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)"
    ));

    let sid = oturum_kullanici_sid().expect("kullanıcı SID okunabilmeli");
    let test_sddl = format!("D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;FA;;;{sid})");
    let test_gecis_korumali = |s: &str| {
        s.contains("D:P")
            && s.contains("(A;OICI;FA;;;SY)")
            && s.contains("(A;OICI;FA;;;BA)")
            && kullanici_ace_var(s, &sid)
            && !s.contains(";;;BU)")
    };

    // 2) Başarılı geçiş aktarımı: ayarlar.json -> ayar_dogrula, gorev.var -> görev kurulumu, tümü silinir.
    let d1 = GeciciKlasor::yeni("gecis_ok");
    let gecis1 = d1.path().join("KGate-Gecis");
    let hedef1 = d1.path().join("KGate");
    klasor_olustur_sd(&gecis1, &test_sddl).unwrap();
    fs::create_dir_all(&hedef1).unwrap();

    let karisik = json!({
        "profil": "gecersiz-profil",
        "gorunum": "acik",
        "guncelleme_denetle": false,
        "uygulamalar": [
            {"id": "ozel-1", "acik": true, "ad": "Test", "tur": "alan", "alanlar": ["example.com"], "exe": r"\\saldirgan\x\a.exe"}
        ]
    });
    yaz(&gecis1.join("ayarlar.json"), karisik.to_string().as_bytes());
    yaz(&gecis1.join("gorev.var"), b"");

    let mut gorev_cagri = 0u32;
    gecis_geri_yukle_ile(&gecis1, &hedef1, test_gecis_korumali, false, || {
        gorev_cagri += 1;
        Ok(true)
    })
    .expect("geçiş geri yüklemesi başarılı olmalı");

    assert_eq!(gorev_cagri, 1, "gorev.var için görev kurulumu 1 kez çağrılmalıydı");
    assert!(!gecis1.exists(), "geçiş klasörü silinmiş olmalıydı");
    let aktarilan: Value =
        serde_json::from_str(&fs::read_to_string(hedef1.join("ayarlar.json")).unwrap()).unwrap();
    assert_eq!(aktarilan["gorunum"], "acik");
    assert_eq!(aktarilan["guncelleme_denetle"], false);
    assert!(aktarilan.get("profil").is_none());
    assert!(aktarilan["uygulamalar"][0].get("exe").is_none());

    // 2b) Hedefe yazılamazsa (hedef klasör yok) geçiş ayarlar.json'ı silinmez (2.0.0 ayar kaybı).
    let d1b = GeciciKlasor::yeni("gecis_yazamaz");
    let gecis1b = d1b.path().join("KGate-Gecis");
    klasor_olustur_sd(&gecis1b, &test_sddl).unwrap();
    yaz(&gecis1b.join("ayarlar.json"), br#"{"gorunum":"koyu"}"#);
    gecis_geri_yukle_ile(&gecis1b, &d1b.path().join("yok"), test_gecis_korumali, false, || Ok(true))
        .expect("geçiş geri yüklemesi hata döndürmemeli");
    assert!(gecis1b.join("ayarlar.json").exists(), "yazılamayan ayar silinmemeliydi");

    // 3) Reparse point (junction) olan geçiş klasörü kapalı reddedilir.
    let d2 = GeciciKlasor::yeni("gecis_junc");
    let gercek = d2.path().join("gercek");
    let junc = d2.path().join("KGate-Gecis");
    let hedef2 = d2.path().join("KGate");
    fs::create_dir_all(&gercek).unwrap();
    fs::create_dir_all(&hedef2).unwrap();
    yaz(&gercek.join("ayarlar.json"), br#"{"gorunum":"koyu"}"#);
    yaz(&gercek.join("gorev.var"), b"");
    assert!(junction_olustur(&junc, &gercek), "junction oluşturulabilmeli");

    let mut gorev_cagri2 = 0u32;
    assert!(gecis_geri_yukle_ile(&junc, &hedef2, |_| true, false, || {
        gorev_cagri2 += 1;
        Ok(true)
    })
    .is_err());
    assert_eq!(gorev_cagri2, 0);
    assert!(!hedef2.join("ayarlar.json").exists());
    assert!(gercek.join("ayarlar.json").exists());

    // 4) Korumasız DACL'li geçiş klasörü kapalı reddedilir.
    let d3 = GeciciKlasor::yeni("gecis_dacl");
    let gecis3 = d3.path().join("KGate-Gecis");
    let hedef3 = d3.path().join("KGate");
    fs::create_dir_all(&gecis3).unwrap();
    fs::create_dir_all(&hedef3).unwrap();
    yaz(&gecis3.join("ayarlar.json"), br#"{"gorunum":"koyu"}"#);
    yaz(&gecis3.join("gorev.var"), b"");
    let mut gorev_cagri3 = 0u32;
    assert!(gecis_geri_yukle_ile(&gecis3, &hedef3, test_gecis_korumali, false, || {
        gorev_cagri3 += 1;
        Ok(true)
    })
    .is_err());
    assert_eq!(gorev_cagri3, 0);
    assert!(!hedef3.join("ayarlar.json").exists());

    // 5) Güvenilmeyen kök içindeki alt junction hedefi kenara adlandırma + tutamaçla silmede izlenmez.
    let d4 = GeciciKlasor::yeni("eski_junc_guvenli");
    let dis_hedef = d4.path().join("dis_hedef");
    let kok4 = d4.path().join("KGate");
    fs::create_dir_all(&dis_hedef).unwrap();
    yaz(&dis_hedef.join("dokunma.txt"), b"korunan");
    fs::create_dir_all(kok4.join("alt")).unwrap();
    yaz(&kok4.join("ayarlar.json"), br#"{"gorunum":"koyu"}"#);
    assert!(
        junction_olustur(&kok4.join("alt").join("bag"), &dis_hedef),
        "alt junction oluşturulabilmeli"
    );

    let test_korumali = |p: &Path| test_gecis_korumali(&sddl_oku(p));
    veri_hazirla_sd(
        &kok4,
        &test_sddl,
        test_korumali,
        false,
        false,
        None::<&mut fn(&Path) -> Result<(), MotorHatasi>>,
        false,
    )
    .expect("junction içeren güvenilmeyen kök güvenle yenilenebilmeli");
    assert_eq!(
        fs::read(dis_hedef.join("dokunma.txt")).unwrap(),
        b"korunan",
        "eski kök silinirken junction hedefine dokunulmamalıydı"
    );
    let kalan: Vec<_> = fs::read_dir(d4.path())
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("KGate.eski-"))
        .collect();
    assert!(kalan.is_empty(), "KGate.eski-* tamamen silinmeliydi: {kalan:?}");
}

#[test]
fn t30_kaldirici_veri_kokunu_sil() {
    let d = GeciciKlasor::yeni("kgate-t30");
    let hedef = d.path().join("hedef");
    yaz(&hedef.join("h.txt"), b"dokunma");

    // Kök yok: başarı.
    veri_kokunu_sil(&d.path().join("yok")).unwrap();

    // Kök bir junction: yalnız bağlantı kalkar, hedef durur.
    let bag = d.path().join("KGate-bag");
    assert!(junction_olustur(&bag, &hedef), "junction oluşturulamadı");
    veri_kokunu_sil(&bag).unwrap();
    assert!(!bag.exists() && fs::symlink_metadata(&bag).is_err());
    assert!(hedef.join("h.txt").is_file());

    // Gerçek kök, içinde junction: ağaç silinir, junction hedefi durur.
    let kok = d.path().join("KGate");
    yaz(&kok.join("ayarlar.json"), b"{}");
    yaz(&kok.join("motor").join("goodbyedpi.exe"), b"x");
    assert!(junction_olustur(&kok.join("motor").join("j"), &hedef));
    veri_kokunu_sil(&kok).unwrap();
    assert!(fs::symlink_metadata(&kok).is_err());
    assert!(hedef.join("h.txt").is_file());
}

#[test]
fn t31_guncelleme_klasoru_kilitliyken_temizlik_hata_vermez() {
    use std::os::windows::fs::OpenOptionsExt;
    let d = GeciciKlasor::yeni("kgate-t31");
    let kok = d.path().join("KGate");
    yaz(&kok.join("ayarlar.json"), b"{}");
    let kurulum = kok.join("guncelleme").join("KGate-Guncelleme.exe");
    yaz(&kurulum, b"MZ");

    // Kurulum çalışırken olduğu gibi: dosya paylaşımsız açık.
    let kilit = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&kurulum)
        .unwrap();
    agac_temizle(&kok, true, None::<&mut fn(&Path) -> Result<(), MotorHatasi>>).unwrap();
    assert!(kurulum.is_file());
    drop(kilit);

    // Kilit kalkınca sonraki temizlik klasörü siler.
    agac_temizle(&kok, true, None::<&mut fn(&Path) -> Result<(), MotorHatasi>>).unwrap();
    assert!(fs::symlink_metadata(kok.join("guncelleme")).is_err());
    assert!(kok.join("ayarlar.json").is_file());
}
