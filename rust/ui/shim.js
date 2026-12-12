'use strict';
// Tauri 2 shim: adapts window.pywebview.api.* calls and state push events so ui/uygulama.js stays untouched.
(function () {
  const tauri = window.__TAURI__;
  const invoke = (cmd, args) => tauri.core.invoke(cmd, args);

  window.pywebview = {
    api: {
      hazir: () => invoke('hazir'),
      ac_kapa: () => invoke('ac_kapa'),
      dns_sec: (kimlik) => invoke('dns_sec', { kimlik }),
      profil_sec: (kimlik) => invoke('profil_sec', { kimlik }),
      calisana_don: () => invoke('calisana_don'),
      uyg_degis: (kimlik, acik) => invoke('uyg_degis', { kimlik, acik }),
      uyg_kaldir: (kimlik) => invoke('uyg_kaldir', { kimlik }),
      uyg_ekle_katalog: (kimlik) => invoke('uyg_ekle_katalog', { kimlik }),
      uyg_ekle_ozel: (ad, tarayici, alanlar, exe) => invoke('uyg_ekle_ozel', { ad, tarayici, alanlar, exe }),
      exe_sec: () => invoke('exe_sec'),
      alanlari_kaydet: (kimlik, metin) => invoke('alanlari_kaydet', { kimlik, metin }),
      otomatik: (ac) => invoke('otomatik', { ac }),
      animasyon: (ac) => invoke('animasyon', { ac }),
      gorunum: (deger) => invoke('gorunum', { deger }),
      tema: (koyu) => invoke('tema', { koyu }),
      baskasini_durdur: () => invoke('baskasini_durdur'),
      hata_kapat: () => invoke('hata_kapat'),
      lisanslar: () => invoke('lisanslar'),
      test_bul: (hiz_olc) => invoke('test_bul', { hiz_olc: !!hiz_olc }),
      test_sina: () => invoke('test_sina'),
      test_iptal: () => invoke('test_iptal'),
      guncelleme_ayar: (ac) => invoke('guncelleme_ayar', { ac }),
      guncelleme_denetle: () => invoke('guncelleme_denetle'),
      guncelleme_kur: () => invoke('guncelleme_kur'),
      guncelleme_ertele: () => invoke('guncelleme_ertele'),
    },
  };

  if (tauri && tauri.event && tauri.event.listen) {
    tauri.event.listen('durum', (e) => {
      if (window.kg && e && e.payload) window.kg.durum(e.payload);
    });
  }
})();
