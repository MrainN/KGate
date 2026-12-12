//! Bağlantı testi ("Bağlantıyı sına" ve "En iyi ayarı bul" durum makinesi).

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

use super::katalog::{alan_temizle, gecerli_alan, uygulamalar, Ayarlar, Katalog};

pub const TEST_YEDEK: [&str; 2] = ["discord.com", "www.roblox.com"];
pub const TEST_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64)";
pub const ZATEN: &str = "Bu internette siteler zaten açılıyor; ayar testi anlamlı değil.";
pub const HICBIRI: &str =
    "Hiçbir ayar ve DNS işe yaramadı. İnternet bağlantını kontrol et. Önceki ayara dönüldü.";
pub const IPTAL: &str = "Test iptal edildi; önceki ayara dönüldü.";
pub const MOTOR_ACILMADI: &str = "Motor açılamadı, ayar denenemedi. Önceki ayara dönüldü.";

pub const HIZ_ORANI: f64 = 0.8;
pub const HIZ_FARKI: f64 = 0.03;

fn http_durum_satiri_mi(ilk: &[u8]) -> bool {
    // HTTP/\d(?:\.\d)? \d{3}
    if !ilk.starts_with(b"HTTP/") {
        return false;
    }
    let mut i = 5;
    if i >= ilk.len() || !ilk[i].is_ascii_digit() {
        return false;
    }
    i += 1;
    if i + 1 < ilk.len() && ilk[i] == b'.' && ilk[i + 1].is_ascii_digit() {
        i += 2;
    }
    if i + 4 > ilk.len() || ilk[i] != b' ' {
        return false;
    }
    ilk[i + 1..i + 4].iter().all(|b| b.is_ascii_digit())
}

/// `host:443`'e sertifikası doğrulanmış TLS (SNI = host) ve `GET /`.
/// Bir HTTP durum satırı gelirse `true`, aksi halde `false`.
pub fn baglanti_dene(host: &str, sure: Duration) -> bool {
    if host.len() > 253 || !gecerli_alan(host) {
        return false;
    }
    let son = Instant::now() + sure;
    let kalan = || {
        son.saturating_duration_since(Instant::now())
            .max(Duration::from_millis(50))
    };

    let Ok(mut adresler) = (host, 443u16).to_socket_addrs() else {
        return false;
    };
    let mut akis = None;
    for addr in &mut adresler {
        if let Ok(s) = TcpStream::connect_timeout(&addr, kalan()) {
            akis = Some(s);
            break;
        }
    }
    let Some(ham) = akis else {
        return false;
    };
    let _ = ham.set_read_timeout(Some(kalan()));
    let _ = ham.set_write_timeout(Some(kalan()));

    let Ok(connector) = native_tls::TlsConnector::new() else {
        return false;
    };
    let Ok(mut tls) = connector.connect(host, ham) else {
        return false;
    };

    let istek = format!(
        "GET / HTTP/1.1\r\nHost: {host}\r\nUser-Agent: {TEST_UA}\r\nAccept: */*\r\nConnection: close\r\n\r\n"
    );
    let _ = tls.get_ref().set_write_timeout(Some(kalan()));
    if tls.write_all(istek.as_bytes()).is_err() {
        return false;
    }

    let mut ilk = Vec::with_capacity(64);
    let mut parca = [0u8; 64];
    while ilk.len() < 12 && !ilk.contains(&b'\n') {
        let _ = tls.get_ref().set_read_timeout(Some(kalan()));
        match tls.read(&mut parca) {
            Ok(0) => break,
            Ok(n) => ilk.extend_from_slice(&parca[..n]),
            Err(_) => return false,
        }
    }

    http_durum_satiri_mi(&ilk)
}

pub fn test_hedefleri(ayarlar: &Ayarlar, katalog: &Katalog) -> Vec<String> {
    let acik = uygulamalar(ayarlar, katalog)
        .into_iter()
        .filter(|u| u.acik)
        .collect::<Vec<_>>();
    let mut hedefler = Vec::new();
    if !acik.iter().any(|u| u.tur == "tarayici") {
        for u in &acik {
            let metin = u.alanlar.join("\n");
            for a in alan_temizle(&metin).into_iter().take(1) {
                if !hedefler.contains(&a) {
                    hedefler.push(a);
                }
            }
        }
    }
    if hedefler.is_empty() {
        TEST_YEDEK.iter().map(|s| (*s).to_string()).collect()
    } else {
        hedefler.truncate(3);
        hedefler
    }
}

#[derive(Debug, Clone, Default)]
pub struct TestBildirim {
    pub metin: Option<String>,
    pub satirlar: Option<Vec<(String, Option<bool>)>>,
    pub adim: Option<usize>,
    pub toplam: Option<usize>,
}

/// Hedefleri sırayla dener; iptal edildiyse `None`.
pub fn sina<D, I, B>(
    hedefler: &[String],
    mut dene: D,
    mut iptal: I,
    mut bildir: B,
) -> Option<Vec<(String, bool)>>
where
    D: FnMut(&str) -> bool,
    I: FnMut() -> bool,
    B: FnMut(TestBildirim),
{
    let mut satirlar: Vec<(String, Option<bool>)> = Vec::with_capacity(hedefler.len());
    for h in hedefler {
        if iptal() {
            return None;
        }
        satirlar.push((h.clone(), None));
        bildir(TestBildirim {
            satirlar: Some(satirlar.clone()),
            ..Default::default()
        });
        let ok = dene(h);
        if let Some(son) = satirlar.last_mut() {
            son.1 = Some(ok);
        }
        bildir(TestBildirim {
            satirlar: Some(satirlar.clone()),
            ..Default::default()
        });
    }
    Some(
        satirlar
            .into_iter()
            .map(|(h, ok)| (h, ok.unwrap_or(false)))
            .collect(),
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AramaSonuc {
    pub sonuc: String, // "bulundu" | "zaten" | "yok" | "motor" | "iptal"
    pub metin: String,
    pub profil: String,
    pub dns: String,
}

fn hepsi_acik(s: &[(String, bool)]) -> bool {
    !s.is_empty() && s.iter().all(|(_, ok)| *ok)
}

#[allow(clippy::too_many_arguments)]
pub fn ayar_ara<D, U, I, B, S>(
    profiller: &[(String, String)],
    dnsler: &[(String, String, bool)],
    secili: &str,
    secili_dns: &str,
    acikti: bool,
    hedefler: &[String],
    mut dene: D,
    mut uygula: U,
    mut iptal: I,
    mut bildir: B,
    hiz_olc: bool,
    mut saat: S,
) -> AramaSonuc
where
    D: FnMut(&str) -> bool,
    U: FnMut(&str, &str, bool) -> bool,
    I: FnMut() -> bool,
    B: FnMut(TestBildirim),
    S: FnMut() -> f64,
{
    let ad_dns: HashMap<&str, &str> = dnsler
        .iter()
        .map(|(k, a, _)| (k.as_str(), a.as_str()))
        .collect();
    let uygun: Vec<&str> = dnsler
        .iter()
        .filter(|(_, _, oto)| *oto)
        .map(|(k, _, _)| k.as_str())
        .collect();

    let mut sira: Vec<(&str, &str)> = profiller
        .iter()
        .filter(|(k, _)| k == secili)
        .map(|(k, a)| (k.as_str(), a.as_str()))
        .collect();
    sira.extend(
        profiller
            .iter()
            .filter(|(k, _)| k != secili)
            .map(|(k, a)| (k.as_str(), a.as_str())),
    );

    let mut dns_sira: Vec<&str> = vec![secili_dns];
    for &k in &uygun {
        if k != secili_dns {
            dns_sira.push(k);
        }
    }

    let hiz_adimi = |j: usize| -> usize {
        if hiz_olc && uygun.contains(&dns_sira[j]) {
            uygun
                .iter()
                .filter(|d| !dns_sira[..=j].contains(d))
                .count()
        } else {
            0
        }
    };

    let mut adim_say = 0usize;
    let mut toplam = 1 + sira.len() + hiz_adimi(0);

    let geri = |sonuc: &str, metin: &str, uygula: &mut U| -> AramaSonuc {
        uygula(secili, secili_dns, acikti);
        AramaSonuc {
            sonuc: sonuc.to_string(),
            metin: metin.to_string(),
            profil: secili.to_string(),
            dns: secili_dns.to_string(),
        }
    };

    enum OlcSonuc {
        Tamam(Vec<(String, bool)>, f64),
        Son(AramaSonuc),
    }

    let dene_olc = |profil: &str,
                    dns: &str,
                    metin: String,
                    adim_say: &mut usize,
                    toplam: &mut usize,
                    dene: &mut D,
                    uygula: &mut U,
                    iptal: &mut I,
                    bildir: &mut B,
                    saat: &mut S|
     -> OlcSonuc {
        if iptal() {
            return OlcSonuc::Son(geri("iptal", IPTAL, uygula));
        }
        *adim_say += 1;
        *toplam = (*toplam).max(*adim_say);
        bildir(TestBildirim {
            metin: Some(metin),
            satirlar: Some(Vec::new()),
            adim: Some(*adim_say),
            toplam: Some(*toplam),
        });
        let calisti = uygula(profil, dns, true);
        if iptal() {
            return OlcSonuc::Son(geri("iptal", IPTAL, uygula));
        }
        if !calisti {
            return OlcSonuc::Son(geri("motor", MOTOR_ACILMADI, uygula));
        }

        let mut sureler = Vec::new();
        let mut satirlar: Vec<(String, Option<bool>)> = Vec::with_capacity(hedefler.len());
        for h in hedefler {
            if iptal() {
                return OlcSonuc::Son(geri("iptal", IPTAL, uygula));
            }
            satirlar.push((h.clone(), None));
            bildir(TestBildirim {
                satirlar: Some(satirlar.clone()),
                ..Default::default()
            });
            let bas = saat();
            let ok = dene(h);
            let mut sure = saat() - bas;
            if ok && hiz_olc && !iptal() {
                let bas2 = saat();
                if dene(h) {
                    sure = sure.min(saat() - bas2);
                }
            }
            sureler.push(sure);
            if let Some(son) = satirlar.last_mut() {
                son.1 = Some(ok);
            }
            bildir(TestBildirim {
                satirlar: Some(satirlar.clone()),
                ..Default::default()
            });
        }
        let sonuc_satirlar: Vec<(String, bool)> = satirlar
            .into_iter()
            .map(|(h, ok)| (h, ok.unwrap_or(false)))
            .collect();
        OlcSonuc::Tamam(sonuc_satirlar, sureler.into_iter().sum())
    };

    bildir(TestBildirim {
        metin: Some("Önce motor kapalıyken deneniyor…".to_string()),
        satirlar: Some(Vec::new()),
        adim: Some(0),
        toplam: Some(toplam),
    });
    uygula(secili, secili_dns, false);
    let Some(s) = sina(hedefler, &mut dene, &mut iptal, &mut bildir) else {
        return geri("iptal", IPTAL, &mut uygula);
    };
    if hepsi_acik(&s) {
        return geri("zaten", ZATEN, &mut uygula);
    }

    let dns_adi = |k: &str| -> String { ad_dns.get(k).copied().unwrap_or(k).to_string() };

    let mut bulunan: Option<(&str, &str, &str, f64)> = None;
    'dis: for (j, &dns) in dns_sira.iter().enumerate() {
        if j > 0 {
            toplam = adim_say + sira.len() * (dns_sira.len() - j) + hiz_adimi(j);
        }
        for &(kimlik, ad) in &sira {
            let metin = format!("{ad} · DNS {} deneniyor…", dns_adi(dns));
            match dene_olc(
                kimlik,
                dns,
                metin,
                &mut adim_say,
                &mut toplam,
                &mut dene,
                &mut uygula,
                &mut iptal,
                &mut bildir,
                &mut saat,
            ) {
                OlcSonuc::Son(r) => return r,
                OlcSonuc::Tamam(satirlar, sure) => {
                    if hepsi_acik(&satirlar) {
                        bulunan = Some((kimlik, ad, dns, sure));
                        break 'dis;
                    }
                }
            }
        }
    }

    let Some((kimlik, ad, temel_dns, baz_sure)) = bulunan else {
        return geri("yok", HICBIRI, &mut uygula);
    };

    let sonek = " Seçildi ve açık bırakıldı. Açık tarayıcıyı kapatıp yeniden aç.";
    if !hiz_olc || !uygun.contains(&temel_dns) {
        let dns_notu = if temel_dns != secili_dns {
            format!(
                " DNS değiştirildi: {} yerine {} (seçili DNS bu internette çalışmadı).",
                dns_adi(secili_dns), dns_adi(temel_dns)
            )
        } else {
            format!(
                " DNS değişmedi: {}{}",
                dns_adi(temel_dns),
                if hiz_olc {
                    " (senin seçimin; hız turu yapılmadı)."
                } else {
                    "."
                }
            )
        };
        return AramaSonuc {
            sonuc: "bulundu".to_string(),
            profil: kimlik.to_string(),
            dns: temel_dns.to_string(),
            metin: format!("{ad} işe yaradı ✓{dns_notu}{sonek}"),
        };
    }

    let baz_idx = dns_sira.iter().position(|&d| d == temel_dns).unwrap_or(0);
    let olculecek: Vec<&str> = uygun
        .iter()
        .copied()
        .filter(|d| !dns_sira[..=baz_idx].contains(d))
        .collect();
    toplam = adim_say + olculecek.len();

    let mut olcum: HashMap<&str, Option<f64>> = HashMap::new();
    olcum.insert(temel_dns, Some(baz_sure));
    let mut calisan = temel_dns;

    for &d in &olculecek {
        let metin = format!("Hız ölçülüyor · DNS {}…", dns_adi(d));
        match dene_olc(
            kimlik,
            d,
            metin,
            &mut adim_say,
            &mut toplam,
            &mut dene,
            &mut uygula,
            &mut iptal,
            &mut bildir,
            &mut saat,
        ) {
            OlcSonuc::Son(r) => return r,
            OlcSonuc::Tamam(satirlar, sure) => {
                calisan = d;
                olcum.insert(d, if hepsi_acik(&satirlar) { Some(sure) } else { None });
            }
        }
    }

    let mut en_hizli = temel_dns;
    let mut en_hizli_sure = baz_sure;
    for &d in std::iter::once(&temel_dns).chain(olculecek.iter()) {
        if let Some(Some(t)) = olcum.get(d) {
            if *t < en_hizli_sure {
                en_hizli = d;
                en_hizli_sure = *t;
            }
        }
    }

    let mut secilen = temel_dns;
    if en_hizli != temel_dns
        && en_hizli_sure <= baz_sure * HIZ_ORANI
        && baz_sure - en_hizli_sure >= HIZ_FARKI
    {
        secilen = en_hizli;
    }

    if secilen != calisan {
        if iptal() {
            return geri("iptal", IPTAL, &mut uygula);
        }
        bildir(TestBildirim {
            metin: Some(format!("DNS {} ile açılıyor…", dns_adi(secilen))),
            satirlar: Some(Vec::new()),
            ..Default::default()
        });
        let calisti = uygula(kimlik, secilen, true);
        if iptal() {
            return geri("iptal", IPTAL, &mut uygula);
        }
        if !calisti {
            return geri("motor", MOTOR_ACILMADI, &mut uygula);
        }
    }

    let sureler = std::iter::once(&temel_dns)
        .chain(olculecek.iter())
        .map(|&d| match olcum.get(d).copied().flatten() {
            Some(t) => format!("{} {} ms", dns_adi(d), (t * 1000.0).round() as i64),
            None => format!("{} açılmadı", dns_adi(d)),
        })
        .collect::<Vec<_>>()
        .join(", ");

    let dns_notu = if secilen == secili_dns {
        format!(
            " DNS değişmedi: {}{}",
            dns_adi(secilen),
            if !olculecek.is_empty() {
                " (belirgin biçimde daha hızlısı yok)."
            } else {
                "."
            }
        )
    } else {
        let neden = if temel_dns == secili_dns {
            "daha hızlı"
        } else {
            "seçili DNS bu internette çalışmadı"
        };
        format!(
            " DNS değiştirildi: {} yerine {} ({neden}).",
            dns_adi(secili_dns), dns_adi(secilen)
        )
    };

    let olcu = if !olculecek.is_empty() {
        format!(" Ölçülen süre (adres başına en iyisi, toplam): {sureler}.")
    } else {
        String::new()
    };

    AramaSonuc {
        sonuc: "bulundu".to_string(),
        profil: kimlik.to_string(),
        dns: secilen.to_string(),
        metin: format!("{ad} işe yaradı ✓{dns_notu}{olcu}{sonek}"),
    }
}
