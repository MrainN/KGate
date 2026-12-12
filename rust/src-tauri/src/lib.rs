pub mod cekirdek;
pub mod uygulama;

use std::ffi::{OsStr, OsString};
use std::sync::Mutex;

use cekirdek::guvenlik::{veri_hazirla, veri_kokunu_sil};
use cekirdek::{
    dll_arama_sikilastir, gelistirme_mi, veri_klasoru, webview2_ortam_temizle, windows_64bit,
    yonetici_mi, BASLIK,
};
use uygulama::{
    ac_kapa, alanlari_kaydet, animasyon, baskasini_durdur, calisana_don, dns_sec, exe_sec,
    gorunum, guncelleme_ayar, guncelleme_denetle, guncelleme_ertele, guncelleme_kur, hata_kapat,
    hazir, lisanslar, mesaj, otomatik, profil_sec, tek_kopya, tema, test_bul, test_iptal,
    test_sina, uyg_degis, uyg_ekle_katalog, uyg_ekle_ozel, uyg_kaldir, webview2_var, yukselt,
    Uygulama,
};

pub fn run() {
    dll_arama_sikilastir();

    let yonetici = yonetici_mi();
    if yonetici {
        webview2_ortam_temizle();
    }

    if !windows_64bit() {
        mesaj(&format!("{BASLIK} yalnız 64 bit (x64) Windows'ta çalışır."));
        return;
    }

    let gelistirme = gelistirme_mi();
    if !gelistirme && !yonetici {
        yukselt();
        return;
    }

    let args: Vec<OsString> = std::env::args_os().collect();
    let gorev_tasi = args.iter().any(|a| a == OsStr::new("--gorev-tasi"));
    let tepside = args.iter().any(|a| a == OsStr::new("--tray"));
    let veri_sil = args.iter().any(|a| a == OsStr::new("--veri-sil"));

    let veri = veri_klasoru(gelistirme);

    // Kurulum sonrası --gorev-tasi kipinde veri_hazirla tek_kopya'dan önce çalışır
    // (olay nesnesi işgaliyle görev taşımasının atlanmasını engeller).
    if gorev_tasi {
        if let Err(e) = veri_hazirla(&veri, yonetici, gelistirme, true) {
            mesaj(&e.to_string());
        }
        return;
    }

    // Kaldırıcı (güncelleme değilken) çağırır: korumalı veri kökünü bağlantı izlemeden siler.
    if veri_sil {
        if yonetici && !gelistirme {
            if let Err(e) = veri_kokunu_sil(&veri) {
                mesaj(&format!(
                    "{BASLIK} ayar klasörü silinemedi: {}\n\n{e}",
                    veri.display()
                ));
            }
        }
        return;
    }

    if !webview2_var() {
        mesaj(&format!(
            "{BASLIK} penceresini çizmek için Windows'un “Microsoft Edge WebView2” bileşeni gerekiyor, \
             bu bilgisayarda bulunamadı.\n\nMicrosoft'un sitesinden “WebView2 Runtime” indirip kur, \
             sonra {BASLIK}'i yeniden aç."
        ));
        return;
    }

    let olay = match tek_kopya(gelistirme, yonetici) {
        Ok(Some(o)) => o,
        Ok(None) => return,
        Err(e) => {
            mesaj(&e);
            return;
        }
    };

    if let Err(e) = veri_hazirla(&veri, yonetici, gelistirme, true) {
        mesaj(&e.to_string());
        return;
    }

    let etkin_yonetici = yonetici && !gelistirme;
    let u = match Uygulama::yeni(veri, tepside, etkin_yonetici) {
        Ok(u) => u,
        Err(e) => {
            mesaj(&format!("{BASLIK} başlatılamadı.\n\n{e}"));
            return;
        }
    };

    let olay_slot = Mutex::new(Some(olay));
    let u_setup = std::sync::Arc::clone(&u);

    let sonuc = tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(u)
        .setup(move |app| {
            let handle = app.handle().clone();
            u_setup.app_bagla(handle.clone());
            u_setup.tepsi_kur(&handle)?;
            u_setup.pencere_kur(&handle)?;
            u_setup.itici_baslat();
            u_setup.ilk_isler_baslat();
            if let Some(olay) = olay_slot.lock().unwrap_or_else(|e| e.into_inner()).take() {
                u_setup.bekci_baslat(olay);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            hazir,
            ac_kapa,
            dns_sec,
            profil_sec,
            calisana_don,
            uyg_degis,
            uyg_kaldir,
            uyg_ekle_katalog,
            uyg_ekle_ozel,
            exe_sec,
            alanlari_kaydet,
            otomatik,
            animasyon,
            gorunum,
            tema,
            baskasini_durdur,
            hata_kapat,
            lisanslar,
            test_bul,
            test_sina,
            test_iptal,
            guncelleme_ayar,
            guncelleme_denetle,
            guncelleme_kur,
            guncelleme_ertele,
        ])
        .run(tauri::generate_context!());

    if let Err(e) = sonuc {
        mesaj(&format!("{BASLIK} penceresi açılamadı.\n\n{e}"));
    }
}
