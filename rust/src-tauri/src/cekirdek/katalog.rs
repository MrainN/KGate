//! Katalog ve ayar doğrulama, alan adı temizleme, kapsam, blacklist.txt ve ayarlar.json.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::path::Path;
use std::str::FromStr;

use super::guvenlik::{baglanti_denetle, yerel_sabit_exe, yerel_sabit_yol};
use super::{bilinen_ortam_degeri, EN_AZ_BIR, PROFIL_BAYRAKLARI};

pub const GOMULU_KATALOG: &str = include_str!("../../../../katalog.json");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KatalogProfil {
    pub id: String,
    pub ad: String,
    pub bayraklar: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KatalogDns {
    pub id: String,
    pub ad: String,
    pub aciklama: String,
    #[serde(default)]
    pub otomatik_secilebilir: bool,
    pub v4: Option<String>,
    pub v4_port: Option<u16>,
    pub v6: Option<String>,
    pub v6_port: Option<u16>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KatalogUygulama {
    pub id: String,
    pub ad: String,
    pub tur: String,
    #[serde(default = "varsayilan_true")]
    pub varsayilan_acik: bool,
    #[serde(default)]
    pub bul: Vec<String>,
    #[serde(default)]
    pub simge: Vec<String>,
    #[serde(default)]
    pub alanlar: Vec<String>,
}

fn varsayilan_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Katalog {
    pub uygulamalar: Vec<KatalogUygulama>,
    pub dns: Vec<KatalogDns>,
    pub profiller: Vec<KatalogProfil>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AyarUygulama {
    pub id: String,
    pub acik: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ad: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tur: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alanlar: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exe: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ayarlar {
    pub profil: String,
    pub dns: String,
    pub gorunum: String,
    pub animasyon: bool,
    #[serde(default = "varsayilan_true")]
    pub guncelleme_denetle: bool,
    pub uygulamalar: Vec<AyarUygulama>,
}

#[derive(Debug, Clone)]
pub struct BirlesikUygulama {
    pub id: String,
    pub ad: String,
    pub tur: String,
    pub acik: bool,
    pub alanlar: Vec<String>,
    pub simge: Vec<String>,
    pub exe: Option<String>,
}

/// `^(?!-)[a-z0-9-]{1,63}(?:\.(?!-)[a-z0-9-]{1,63})+$` ile birebir eşleşir.
pub fn gecerli_alan(s: &str) -> bool {
    let mut parca_sayisi = 0usize;
    for parca in s.split('.') {
        parca_sayisi += 1;
        if parca.is_empty() || parca.len() > 63 || parca.starts_with('-') {
            return false;
        }
        if !parca
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        {
            return false;
        }
    }
    parca_sayisi >= 2
}

/// `^[A-Za-z0-9_-]{1,40}$` ile birebir eşleşir.
pub fn gecerli_kimlik(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 40
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn metin_dogrula(deger: Option<&Value>, uzunluk: usize) -> Result<&str, String> {
    match deger.and_then(Value::as_str) {
        Some(s) if !s.trim().is_empty() && s.chars().count() <= uzunluk => Ok(s),
        other => Err(format!("geçersiz metin: {other:?}")),
    }
}

fn port_dogrula(deger: Option<&Value>) -> Result<u16, String> {
    match deger {
        Some(Value::Number(n)) => {
            if let Some(p) = n.as_u64() {
                if (1..=65535).contains(&p) {
                    return Ok(p as u16);
                }
            }
            Err(format!("geçersiz port: {n:?}"))
        }
        other => Err(format!("geçersiz port: {other:?}")),
    }
}

/// Katalogu doğrular (bayraklar listeden, IP'ler IpAddr ile, portlar 1-65535, alan adları desenle).
pub fn katalog_dogrula(ham: &Value) -> Result<Katalog, String> {
    let obj = ham
        .as_object()
        .ok_or_else(|| "katalog bir nesne değil".to_string())?;

    for bolum in ["uygulamalar", "dns", "profiller"] {
        match obj.get(bolum).and_then(Value::as_array) {
            Some(arr) if !arr.is_empty() => {}
            _ => return Err(format!("katalog: {bolum} eksik")),
        }
    }

    let mut profiller = Vec::new();
    for p in obj["profiller"].as_array().unwrap() {
        let po = p
            .as_object()
            .ok_or_else(|| "katalog: profil nesne değil".to_string())?;
        let id = metin_dogrula(po.get("id"), 40)?.to_string();
        let ad = metin_dogrula(po.get("ad"), 80)?.to_string();
        let bayrak_arr = po
            .get("bayraklar")
            .and_then(Value::as_array)
            .ok_or_else(|| "katalog: bayraklar eksik".to_string())?;
        let mut bayraklar = Vec::with_capacity(bayrak_arr.len());
        for b in bayrak_arr {
            let bs = b
                .as_str()
                .ok_or_else(|| format!("katalog: izin verilmeyen bayrak {b:?}"))?;
            let izinli = PROFIL_BAYRAKLARI.contains(&bs)
                || (!bs.is_empty() && bs.len() <= 5 && bs.bytes().all(|c| c.is_ascii_digit()));
            if !izinli {
                return Err(format!("katalog: izin verilmeyen bayrak {bs:?}"));
            }
            bayraklar.push(bs.to_string());
        }
        profiller.push(KatalogProfil { id, ad, bayraklar });
    }

    let mut dns_list = Vec::new();
    for d in obj["dns"].as_array().unwrap() {
        let dobj = d
            .as_object()
            .ok_or_else(|| "katalog: dns nesne değil".to_string())?;
        let id = metin_dogrula(dobj.get("id"), 40)?.to_string();
        let ad = metin_dogrula(dobj.get("ad"), 80)?.to_string();
        let aciklama = metin_dogrula(dobj.get("aciklama"), 200)?.to_string();
        let otomatik_secilebilir = match dobj.get("otomatik_secilebilir") {
            None => false,
            Some(Value::Bool(b)) => *b,
            _ => {
                return Err(format!(
                    "katalog: otomatik_secilebilir true/false olmalı ({id})"
                ))
            }
        };

        let mut v4 = None;
        let mut v4_port = None;
        if let Some(val) = dobj.get("v4").filter(|v| !v.is_null() && v.as_str() != Some("")) {
            let s = metin_dogrula(Some(val), 45)?;
            Ipv4Addr::from_str(s).map_err(|e| format!("katalog: geçersiz IPv4 {s:?}: {e}"))?;
            let p = port_dogrula(dobj.get("v4_port"))?;
            v4 = Some(s.to_string());
            v4_port = Some(p);
        }

        let mut v6 = None;
        let mut v6_port = None;
        if let Some(val) = dobj.get("v6").filter(|v| !v.is_null() && v.as_str() != Some("")) {
            let s = metin_dogrula(Some(val), 45)?;
            Ipv6Addr::from_str(s).map_err(|e| format!("katalog: geçersiz IPv6 {s:?}: {e}"))?;
            let p = port_dogrula(dobj.get("v6_port"))?;
            v6 = Some(s.to_string());
            v6_port = Some(p);
        }

        dns_list.push(KatalogDns {
            id,
            ad,
            aciklama,
            otomatik_secilebilir,
            v4,
            v4_port,
            v6,
            v6_port,
        });
    }

    let mut uyg_list = Vec::new();
    for u in obj["uygulamalar"].as_array().unwrap() {
        let uobj = u
            .as_object()
            .ok_or_else(|| "katalog: uygulama nesne değil".to_string())?;
        let id = metin_dogrula(uobj.get("id"), 40)?.to_string();
        let ad = metin_dogrula(uobj.get("ad"), 80)?.to_string();
        let tur = match uobj.get("tur").and_then(Value::as_str) {
            Some("alan") => "alan".to_string(),
            Some("tarayici") => "tarayici".to_string(),
            other => return Err(format!("katalog: geçersiz tür {other:?}")),
        };
        let varsayilan_acik = uobj
            .get("varsayilan_acik")
            .and_then(Value::as_bool)
            .unwrap_or(true);

        let bul = uobj
            .get("bul")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();

        let simge = uobj
            .get("simge")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();

        let mut alanlar = Vec::new();
        if let Some(arr) = uobj.get("alanlar").and_then(Value::as_array) {
            for a in arr {
                let s = metin_dogrula(Some(a), 253)?;
                if !gecerli_alan(s) {
                    return Err(format!("katalog: geçersiz alan adı {s:?}"));
                }
                alanlar.push(s.to_string());
            }
        }

        uyg_list.push(KatalogUygulama {
            id,
            ad,
            tur,
            varsayilan_acik,
            bul,
            simge,
            alanlar,
        });
    }

    Ok(Katalog {
        uygulamalar: uyg_list,
        dns: dns_list,
        profiller,
    })
}

/// Gömülü katalog.json'u yükler ve doğrular. Üretim sürümünde harici dosya okunmaz.
pub fn katalog_yukle() -> Result<Katalog, String> {
    let ham: Value =
        serde_json::from_str(GOMULU_KATALOG).map_err(|e| format!("katalog.json geçersiz: {e}"))?;
    katalog_dogrula(&ham).map_err(|e| format!("katalog.json geçersiz: {e}"))
}

/// Ortam değişkenlerini (%VAR%) Windows biçiminde açar (bilinen klasörler KnownFolder API'den).
pub fn ortam_ac(desen: &str) -> String {
    let mut sonuc = String::with_capacity(desen.len());
    let mut kalan = desen;
    while let Some(bas) = kalan.find('%') {
        sonuc.push_str(&kalan[..bas]);
        let sonra = &kalan[bas + 1..];
        if let Some(bit) = sonra.find('%') {
            let ad = &sonra[..bit];
            if !ad.is_empty() {
                if let Some(deger) = bilinen_ortam_degeri(ad) {
                    sonuc.push_str(&deger);
                } else {
                    sonuc.push('%');
                    sonuc.push_str(ad);
                    sonuc.push('%');
                }
                kalan = &sonra[bit + 1..];
                continue;
            }
        }
        sonuc.push('%');
        kalan = sonra;
    }
    sonuc.push_str(kalan);
    sonuc
}

/// `%VAR%` desenini genişletip dosya sistemine değmeden önce ortak `yerel_sabit_yol` doğrulayıcısından geçirir.
pub fn yerel_sabit_desen_yol(desen: &str) -> Option<std::path::PathBuf> {
    let acik = ortam_ac(desen);
    if acik.contains('%') {
        return None;
    }
    yerel_sabit_yol(Path::new(&acik))
}

pub fn bulunan_uygulamalar(katalog: &Katalog) -> HashSet<String> {
    katalog
        .uygulamalar
        .iter()
        .filter(|u| {
            u.bul.iter().any(|y| {
                let Some(temiz) = yerel_sabit_desen_yol(y) else {
                    return false;
                };
                baglanti_denetle(&temiz).is_ok() && temiz.exists()
            })
        })
        .map(|u| u.id.clone())
        .collect()
}

pub fn uygulamalar(ayarlar: &Ayarlar, katalog: &Katalog) -> Vec<BirlesikUygulama> {
    let kat: HashMap<&str, &KatalogUygulama> = katalog
        .uygulamalar
        .iter()
        .map(|u| (u.id.as_str(), u))
        .collect();

    ayarlar
        .uygulamalar
        .iter()
        .map(|g| {
            let k = kat.get(g.id.as_str()).copied();
            BirlesikUygulama {
                id: g.id.clone(),
                ad: g
                    .ad
                    .clone()
                    .or_else(|| k.map(|x| x.ad.clone()))
                    .unwrap_or_else(|| g.id.clone()),
                tur: g
                    .tur
                    .clone()
                    .or_else(|| k.map(|x| x.tur.clone()))
                    .unwrap_or_else(|| "alan".to_string()),
                acik: g.acik,
                alanlar: g
                    .alanlar
                    .clone()
                    .or_else(|| k.map(|x| x.alanlar.clone()))
                    .unwrap_or_default(),
                simge: k.map(|x| x.simge.clone()).unwrap_or_default(),
                exe: g.exe.clone(),
            }
        })
        .collect()
}

/// Kullanıcı yazısını temiz alan adı listesine çevirir (satır/virgül/boşlukla ayrılmış).
pub fn alan_temizle(metin: &str) -> Vec<String> {
    let mut sonuc = Vec::new();
    let norm = metin.replace(',', "\n");
    for parca in norm.split_whitespace() {
        let kucuk = parca.trim().to_lowercase();
        let semasiz = kucuk.rsplit("://").next().unwrap_or("");
        let yolsuz = semasiz.split('/').next().unwrap_or("");
        let p = yolsuz.trim_start_matches(['*', '.']).trim_matches('.');
        if p.len() <= 253 && gecerli_alan(p) && !sonuc.iter().any(|x| x == p) {
            sonuc.push(p.to_string());
        }
    }
    sonuc
}

/// `(tum_siteler, alan_adlari)`. Açık uygulama yoksa hata döner.
pub fn kapsam(ayarlar: &Ayarlar, katalog: &Katalog) -> Result<(bool, Vec<String>), String> {
    let acik: Vec<BirlesikUygulama> = uygulamalar(ayarlar, katalog)
        .into_iter()
        .filter(|u| u.acik)
        .collect();
    if acik.is_empty() {
        return Err(EN_AZ_BIR.to_string());
    }
    if acik.iter().any(|u| u.tur == "tarayici") {
        return Ok((true, Vec::new()));
    }
    let birlesik = acik
        .iter()
        .flat_map(|u| u.alanlar.iter().map(String::as_str))
        .collect::<Vec<_>>()
        .join("\n");
    let alanlar = alan_temizle(&birlesik);
    if alanlar.is_empty() {
        return Err(
            "Açık uygulamaların hiç adresi yok. Ayarlar > Kendi eklediklerin bölümünden ekle."
                .to_string(),
        );
    }
    Ok((false, alanlar))
}

pub fn blacklist_yaz(ayarlar: &Ayarlar, katalog: &Katalog, yol: &Path) -> Result<(), String> {
    let (tum, alanlar) = kapsam(ayarlar, katalog)?;
    if tum {
        return Ok(());
    }
    if let Some(ust) = yol.parent() {
        fs::create_dir_all(ust).map_err(|e| e.to_string())?;
    }
    let mut icerik = alanlar.join("\r\n");
    icerik.push_str("\r\n");
    fs::write(yol, icerik.as_bytes()).map_err(|e| e.to_string())
}

pub fn varsayilan_ayarlar(katalog: &Katalog, bulunan: &HashSet<String>) -> Ayarlar {
    Ayarlar {
        profil: katalog.profiller[0].id.clone(),
        dns: katalog.dns[0].id.clone(),
        gorunum: "sistem".to_string(),
        animasyon: true,
        guncelleme_denetle: true,
        uygulamalar: katalog
            .uygulamalar
            .iter()
            .filter(|u| bulunan.contains(&u.id))
            .map(|u| AyarUygulama {
                id: u.id.clone(),
                acik: u.varsayilan_acik,
                ad: None,
                tur: None,
                alanlar: None,
                exe: None,
            })
            .collect(),
    }
}

fn py_bool(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().map(|x| x != 0.0).unwrap_or(true),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

/// Diskten gelen ayarları süzer: tanınmayan/bozuk değer varsayılana döner, listeler temizlenir.
/// Ayar dosyası yükseltilmiş sürecin davranışını belirler; içeriğine güvenilmez.
pub fn ayar_dogrula(ayarlar: &Value, katalog: &Katalog) -> Map<String, Value> {
    let mut temiz = ayarlar.as_object().cloned().unwrap_or_default();

    let profil_ok = temiz
        .get("profil")
        .and_then(Value::as_str)
        .map(|p| katalog.profiller.iter().any(|x| x.id == p))
        .unwrap_or(false);
    if !profil_ok {
        temiz.remove("profil");
    }

    let dns_ok = temiz
        .get("dns")
        .and_then(Value::as_str)
        .map(|d| katalog.dns.iter().any(|x| x.id == d))
        .unwrap_or(false);
    if !dns_ok {
        temiz.remove("dns");
    }

    let gorunum_ok = temiz
        .get("gorunum")
        .and_then(Value::as_str)
        .map(|g| matches!(g, "sistem" | "koyu" | "acik"))
        .unwrap_or(false);
    if !gorunum_ok {
        temiz.insert("gorunum".to_string(), Value::String("sistem".to_string()));
    }

    let animasyon = temiz.get("animasyon").map(py_bool).unwrap_or(true);
    temiz.insert("animasyon".to_string(), Value::Bool(animasyon));

    let guncelleme_denetle = temiz
        .get("guncelleme_denetle")
        .map(py_bool)
        .unwrap_or(true);
    temiz.insert(
        "guncelleme_denetle".to_string(),
        Value::Bool(guncelleme_denetle),
    );

    let girisler = match temiz.get("uygulamalar").and_then(Value::as_array) {
        Some(arr) => arr.clone(),
        None => {
            temiz.remove("uygulamalar");
            return temiz;
        }
    };

    let mut yeni = Vec::new();
    for g in girisler {
        let Some(gobj) = g.as_object() else {
            continue;
        };
        let Some(id) = gobj.get("id").and_then(Value::as_str) else {
            continue;
        };
        if !gecerli_kimlik(id) {
            continue;
        }

        let mut s = Map::new();
        s.insert("id".to_string(), Value::String(id.to_string()));
        let acik = gobj.get("acik").map(py_bool).unwrap_or(false);
        s.insert("acik".to_string(), Value::Bool(acik));

        if let Some(ad) = gobj.get("ad").and_then(Value::as_str) {
            let kirpilmis: String = ad.trim().chars().take(60).collect();
            s.insert("ad".to_string(), Value::String(kirpilmis));
        }

        if let Some(tur) = gobj.get("tur").and_then(Value::as_str) {
            if matches!(tur, "alan" | "tarayici") {
                s.insert("tur".to_string(), Value::String(tur.to_string()));
            }
        }

        if let Some(alan_val) = gobj.get("alanlar") {
            if !alan_val.is_null() {
                let temiz_alanlar = if let Some(arr) = alan_val.as_array() {
                    let metin = arr
                        .iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join("\n");
                    alan_temizle(&metin)
                } else {
                    Vec::new()
                };
                s.insert(
                    "alanlar".to_string(),
                    Value::Array(temiz_alanlar.into_iter().map(Value::String).collect()),
                );
            }
        }

        if let Some(exe) = gobj.get("exe").and_then(Value::as_str) {
            // Yalnız yerel sabit diskteki gerçek .exe kabul edilir (UNC, \/, /\, \??\, ağ sürücüsü reddedilir).
            if let Some(temiz_exe) = yerel_sabit_exe(exe) {
                s.insert(
                    "exe".to_string(),
                    Value::String(temiz_exe.to_string_lossy().into_owned()),
                );
            }
        }

        yeni.push(Value::Object(s));
    }

    temiz.insert("uygulamalar".to_string(), Value::Array(yeni));
    temiz
}

pub fn ayar_mapten_birlestir(
    mut temiz: Map<String, Value>,
    katalog: &Katalog,
    bulunan: &HashSet<String>,
) -> Ayarlar {
    let ilk = !temiz.contains_key("uygulamalar");
    let bos = HashSet::new();
    let vars = varsayilan_ayarlar(katalog, if ilk { bulunan } else { &bos });

    let profil = temiz
        .remove("profil")
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or(vars.profil);
    let dns = temiz
        .remove("dns")
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or(vars.dns);
    let gorunum = temiz
        .remove("gorunum")
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or(vars.gorunum);
    let animasyon = temiz
        .remove("animasyon")
        .and_then(|v| v.as_bool())
        .unwrap_or(vars.animasyon);
    let guncelleme_denetle = temiz
        .remove("guncelleme_denetle")
        .and_then(|v| v.as_bool())
        .unwrap_or(vars.guncelleme_denetle);

    let uyg_list: Vec<AyarUygulama> = if ilk {
        vars.uygulamalar
    } else {
        temiz
            .remove("uygulamalar")
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_default()
    };

    let mut ayarlar = Ayarlar {
        profil,
        dns,
        gorunum,
        animasyon,
        guncelleme_denetle,
        uygulamalar: uyg_list,
    };

    if !ayarlar.uygulamalar.iter().any(|g| g.id == "hepsi") {
        let tarayici_acik = uygulamalar(&ayarlar, katalog)
            .iter()
            .any(|u| u.acik && u.tur == "tarayici");
        ayarlar.uygulamalar.insert(
            0,
            AyarUygulama {
                id: "hepsi".to_string(),
                acik: ilk || tarayici_acik,
                ad: None,
                tur: None,
                alanlar: None,
                exe: None,
            },
        );
    }

    ayarlar
}

pub fn ayar_yukle(ayar_dosyasi: &Path, katalog: &Katalog) -> Ayarlar {
    let ham = match fs::read_to_string(ayar_dosyasi) {
        Ok(metin) => match serde_json::from_str::<Value>(&metin) {
            Ok(v) => v,
            Err(_) => {
                let mut bozuk = ayar_dosyasi.as_os_str().to_os_string();
                bozuk.push(".bozuk");
                let _ = fs::rename(ayar_dosyasi, bozuk);
                Value::Object(Map::new())
            }
        },
        Err(e) if e.kind() == io::ErrorKind::NotFound => Value::Object(Map::new()),
        Err(_) => {
            let mut bozuk = ayar_dosyasi.as_os_str().to_os_string();
            bozuk.push(".bozuk");
            let _ = fs::rename(ayar_dosyasi, bozuk);
            Value::Object(Map::new())
        }
    };

    let temiz = ayar_dogrula(&ham, katalog);
    let bulunan = if !temiz.contains_key("uygulamalar") {
        bulunan_uygulamalar(katalog)
    } else {
        HashSet::new()
    };
    ayar_mapten_birlestir(temiz, katalog, &bulunan)
}

pub fn ayar_kaydet(ayar_dosyasi: &Path, ayarlar: &Ayarlar) -> io::Result<()> {
    if let Some(ust) = ayar_dosyasi.parent() {
        fs::create_dir_all(ust)?;
    }
    let mut gecici = ayar_dosyasi.as_os_str().to_os_string();
    gecici.push(".yeni");
    let gecici_yol = Path::new(&gecici);
    let metin = serde_json::to_string_pretty(ayarlar)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    fs::write(gecici_yol, metin.as_bytes())?;
    fs::rename(gecici_yol, ayar_dosyasi)
}
