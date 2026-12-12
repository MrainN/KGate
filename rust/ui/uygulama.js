'use strict';
// KGate arayüzü. Durum Python'dan gelir (api çağrısının dönüşü ya da kg.durum ile itilen); burada yoklama yok.

const $ = (s, k = document) => k.querySelector(s);
const kok = document.documentElement;
const api = () => window.pywebview.api;
const sistemKoyu = matchMedia('(prefers-color-scheme: dark)');
const azHareket = matchMedia('(prefers-reduced-motion: reduce)');
const SURE = 360;                               // kutu büyüme süresi (ms)
const EGRI = 'cubic-bezier(.32,.72,0,1)';
let S = null;                                   // son durum
let gorunum = 'ana';                            // ana | ayarlar | hakkinda
let acikKutu = null;                            // null | 'uyg' | 'dns'

const hareket = () => !azHareket.matches && (S ? S.animasyon : true);

function h(etiket, ozellik = {}, ...cocuklar) {
  const e = document.createElement(etiket);
  for (const [k, v] of Object.entries(ozellik)) {
    if (v == null || v === false) continue;
    if (k === 'class') e.className = v;
    else if (k === 'text') e.textContent = v;
    else if (k.startsWith('on')) e.addEventListener(k.slice(2), v);
    else e.setAttribute(k, v === true ? '' : v);
  }
  for (const c of cocuklar) if (c != null) e.append(c);
  return e;
}
const svg = ad => { const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  const u = document.createElementNS('http://www.w3.org/2000/svg', 'use'); u.setAttribute('href', '#s-' + ad); s.append(u); return s; };

async function cagir(ad, ...arg) {
  try {
    const s = await api()[ad](...arg);
    if (s && s.sira) uygula(s);
    return s;
  } catch (e) { console.error(ad, e); }
}

// ---------- durum → ekran ----------

window.kg = { durum: s => uygula(s) };

function uygula(s) {
  if (S && s.sira < S.sira) return;   // sıra dışı gelen eski durum
  const once = S;
  S = s;
  kok.classList.toggle('hareketsiz', !hareket());
  kok.classList.toggle('durgun', !s.gorunur);
  kok.dataset.durum = s.durum;
  temaUygula();
  durumYaz(once);
  nabizAyarla();
  uygListe();
  dnsListe();
  ozetler();
  ayarlarCiz();
  hazirCiz();
  testCiz();
}

// ---------- bağlantı testi ----------
// Ana ekran: motor açıkken küçük "Bağlantıyı sına"; sonuç aynı yere yazılır (yer önceden ayrılı, yerleşim kaymaz).
// Ayarlar: "En iyi ayarı bul" + ilerleme çubuğu (yalnız transform) + adres başına ✓/✗.

const hostSatiri = ([ad, ok]) => h('li', { class: ok == null ? 'bekliyor' : ok ? 'iyi' : 'kotu' },
  h('span', { class: 'isaret', 'aria-hidden': 'true', text: ok == null ? '' : ok ? '✓' : '✗' }),
  h('span', { text: ad }), h('span', { class: 'gorunmez', text: ok == null ? 'deneniyor' : ok ? 'açılıyor' : 'açılmadı' }));

function belir(e) {
  if (hareket()) e.animate([{ opacity: 0, transform: 'translateY(3px)' }, { opacity: 1, transform: 'none' }], { duration: 220, easing: 'ease-out' });
}

let sinaImza = '', testImza = '';
function testCiz() {
  const t = S.test;
  // ana ekran
  const sina = $('#sina'), dug = $('#sina-dugme');
  const hizli = !t.tam, gorunur = S.durum === 'acik';
  let metin = 'Bağlantıyı sına', sinif = '';
  if (hizli && t.suruyor) {
    const son = t.hostlar[t.hostlar.length - 1];
    metin = son ? `Sınanıyor… ${son[0]}` : 'Sınanıyor…'; sinif = 'suruyor';
  } else if (hizli && t.sonuc) { metin = t.metin; sinif = t.sonuc; }
  sina.classList.toggle('gizli', !gorunur);
  sina.inert = !gorunur;
  dug.className = 'sina-dugme ' + sinif;
  dug.disabled = t.suruyor;
  dug.title = sinif === 'iyi' || sinif === 'kotu' ? 'Yeniden sına' : 'Sitelerin açılıp açılmadığına bak';
  if (sinaImza !== sinif + '|' + metin) {
    const degisti = sinaImza.split('|')[0] !== sinif;
    sinaImza = sinif + '|' + metin;
    $('#sina-yazi').textContent = metin;
    if (degisti && gorunur) belir(dug);
  }

  // ayarlar
  const tam = t.tam && (t.suruyor || t.sonuc);
  $('#test-bul').disabled = t.suruyor;
  $('#test-bul-yazi').textContent = t.tam && t.suruyor ? 'Aranıyor…' : 'En iyi ayarı bul';
  $('#test-iptal').hidden = !(t.tam && t.suruyor);
  $('#test-iptal').disabled = t.metin === 'İptal ediliyor…';
  $('#calisana-don').disabled = t.suruyor;
  const p = $('#profiller');
  p.classList.toggle('kilitli', t.suruyor);
  for (const r of p.querySelectorAll('input')) r.disabled = t.suruyor;
  $('#test-hiz-satir').classList.toggle('kilitli', t.suruyor);
  $('#test-hiz').disabled = t.suruyor;
  const kutu = $('#test-kutu');
  const yeni = !!tam && kutu.hidden;
  kutu.hidden = !tam;
  if (!tam) return;
  kutu.className = 'test-kutu ' + (t.suruyor ? 'suruyor' : t.sonuc === 'bulundu' ? 'iyi' : t.sonuc === 'zaten' || t.sonuc === 'iptal' ? 'notr' : 'kotu');
  const oran = t.toplam ? Math.min(1, (t.adim + (t.suruyor ? 0.5 : 1)) / t.toplam) : 0;
  $('#test-cubuk').style.transform = `scaleX(${t.suruyor || t.sonuc === 'bulundu' ? oran : 0})`;
  $('#test-metin').textContent = t.metin;
  const imza = JSON.stringify(t.hostlar);
  if (imza !== testImza) {
    testImza = imza;
    $('#test-hostlar').replaceChildren(...t.hostlar.map(hostSatiri));
  }
  if (yeni) belir(kutu);
}

$('#sina-dugme').addEventListener('click', () => cagir('test_sina'));
$('#test-bul').addEventListener('click', () => cagir('test_bul', $('#test-hiz').checked));  // hız modu yalnız sayfada; her açılışta kapalı
$('#test-iptal').addEventListener('click', () => cagir('test_iptal'));

const YAZILAR = {
  kapali: ['Kapalı', 'Açmak için düğmeye bas', 'Aç'],
  basliyor: ['Başlatılıyor…', 'Bir saniye', 'Durdur'],
  acik: ['Açık — motor çalışıyor', 'Kapatmak için düğmeye bas', 'Kapat'],
};

let notZamani = 0;
function durumYaz(once) {
  const [ust, alt, ad] = YAZILAR[S.durum];
  $('#durum-yazi').textContent = ust;
  $('#durum-alt').textContent = alt;
  $('#guc-ad').textContent = ad;
  const n = $('#not');
  if (S.not && (!once || !once.not || once.not.no !== S.not.no)) {
    n.textContent = S.not.metin;
    n.hidden = false;
    n.classList.remove('sonuyor');
    clearTimeout(notZamani);
    notZamani = setTimeout(() => {
      n.classList.add('sonuyor');
      notZamani = setTimeout(() => { n.hidden = true; }, hareket() ? 650 : 0);
    }, 7000);
  }
  $('#baska').hidden = !S.baska;
  const gunc = $('#guncelleme');
  const g = S.guncelleme;
  const gosterGunc = !!(g && (g.mevcut_surum || g.hata));
  gunc.hidden = !gosterGunc;
  if (gosterGunc) {
    const yazi = g.indiriliyor
      ? 'Güncelleme indiriliyor ve doğrulanıyor…'
      : g.hata
        ? g.hata
        : `KGate ${g.mevcut_surum} çıktı. Şimdi güncellensin mi?`;
    $('#guncelleme-yazi').textContent = yazi;
    const kur = $('#guncelleme-kur');
    const sonra = $('#guncelleme-sonra');
    kur.hidden = !g.mevcut_surum;
    kur.disabled = !!(g.indiriliyor || (S.test && S.test.suruyor));
    sonra.disabled = !!g.indiriliyor;
  }
  const hata = $('#hata');
  hata.hidden = !S.hata;
  if (S.hata) {
    $('#hata-yazi').textContent = S.hata.metin;
    const c = $('#hata-cikti');
    c.hidden = !S.hata.cikti;
    c.textContent = S.hata.cikti || '';
  }
}

// Sürekli döngü yerine aralıklı tek dalga: sürekli animasyon yüksek yenileme hızlı ekranda her kareyi çizdirir.
let nabizZaman = 0;
function nabizAyarla() {
  const calismali = S.durum === 'acik' && S.gorunur && hareket();
  if (calismali && !nabizZaman) nabizAt();
  if (!calismali && nabizZaman) {
    clearTimeout(nabizZaman);
    nabizZaman = 0;
    document.querySelectorAll('.halka').forEach(h => h.getAnimations().forEach(a => a.cancel()));
  }
}
function nabizAt() {
  document.querySelectorAll('.halka').forEach((h, i) => h.animate(
    [{ transform: 'scale(1)', opacity: 0.5 }, { transform: 'scale(1.3)', opacity: 0 }],
    { duration: 2400, delay: i * 600, easing: 'cubic-bezier(.2,.6,.35,1)' }));
  nabizZaman = setTimeout(nabizAt, 9000);
}

function rozet(u) {
  if (u.id === 'hepsi') return h('span', { class: 'rozet harf', 'aria-hidden': 'true' }, svg('dunya'));  // "Her yerde": dünya simgesi
  return u.simge ? h('img', { class: 'rozet', src: u.simge, alt: '' })
    : h('span', { class: 'rozet harf', 'aria-hidden': 'true', text: (u.ad || '?').slice(0, 1).toLocaleUpperCase('tr') });
}

// Liste yalnız giriş kümesi değişince yeniden kurulur; yoksa yerinde güncellenir (odak ve anahtar animasyonu kaybolmasın).
function uygListe() {
  const ul = $('#uyg-liste');
  const imza = S.uygulamalar.map(u => u.id + (u.simge ? '+' : '') + u.ad).join('|');
  if (ul.dataset.imza !== imza) {
    ul.dataset.imza = imza;
    ul.replaceChildren(...S.uygulamalar.map(u => {
      const sw = h('input', { type: 'checkbox', role: 'switch', class: 'anahtar', 'aria-label': u.ad });
      sw.addEventListener('change', () => cagir('uyg_degis', u.id, sw.checked));
      return h('li', { class: 'satir', 'data-id': u.id }, rozet(u),
        h('div', { class: 'satir-ad' }, h('b', { text: u.ad, title: u.ad }),
          h('small', { text: u.id === 'hepsi' ? 'Tüm siteler ve uygulamalar' : u.tur === 'tarayici' ? 'Tarayıcı · tüm siteler' : `${u.adres} adres` })),
        sw,
        u.id === 'hepsi' ? h('span', { class: 'ikon-dugme kucuk' })  // sabit satır: kaldırma düğmesi yok, hizayı korur
          : h('button', { class: 'ikon-dugme kucuk sil', 'aria-label': `${u.ad}: listeden kaldır`, title: 'Listeden kaldır',
            onclick: () => cagir('uyg_kaldir', u.id) }, svg('x')));
    }));
    if (!S.uygulamalar.length) ul.append(h('li', { class: 'bos', text: 'Liste boş. “Ekle” ile uygulama ekle.' }));
  }
  for (const li of ul.querySelectorAll('.satir')) {
    const u = S.uygulamalar.find(x => x.id === li.dataset.id);
    li.classList.toggle('acik', u.acik);
    li.querySelector('input').checked = u.acik;
    // "Her yerde" açıkken diğer satırların etkisi yok: soluk ve tıklanamaz (kayıtlı durumları korunur).
    const pasif = u.id !== 'hepsi' && S.uygulamalar.some(x => x.id === 'hepsi' && x.acik);
    li.classList.toggle('pasif', pasif);
    li.querySelector('input').disabled = pasif;
  }
  const k = $('#kapsam');
  k.textContent = S.kapsam.metin;
  k.classList.toggle('kotu', !S.kapsam.tamam);
}

function dnsListe() {
  const k = $('#dns-liste');
  if (!k.childElementCount) {
    k.replaceChildren(...S.dns.map(d => {
      const r = h('input', { type: 'radio', name: 'dns', value: d.id });
      r.addEventListener('change', () => r.checked && cagir('dns_sec', d.id));
      return h('label', { class: 'secenek' }, r, h('span', { class: 'secenek-yazi' }, h('b', { text: d.ad }), h('small', { text: d.aciklama, title: d.aciklama })));
    }));
  }
  for (const r of k.querySelectorAll('input')) r.checked = r.value === S.dns_secili;
}

function ozetler() {
  const o = $('#o-uyg');
  o.textContent = S.kapsam.tamam ? `${S.acik_sayisi} açık · ${S.kapsam.tum ? 'tüm siteler' : 'yalnız bunlar'}` : 'Hiçbiri açık değil';
  o.classList.toggle('kotu', !S.kapsam.tamam);
  $('#o-dns').textContent = (S.dns.find(d => d.id === S.dns_secili) || {}).ad || '';
}

function ayarlarCiz() {
  const p = $('#profiller');
  if (!p.childElementCount) {
    p.replaceChildren(...S.profiller.map(x => {
      const m = x.ad.match(/^(.*?)\s*\((.*)\)$/) || [0, x.ad, ''];
      const r = h('input', { type: 'radio', name: 'profil', value: x.id, 'aria-label': x.ad });
      r.addEventListener('change', () => r.checked && cagir('profil_sec', x.id));
      return h('label', { class: 'profil' }, r, h('b', { text: m[1] }), h('small', { text: m[2] }));
    }));
  }
  for (const r of p.querySelectorAll('input')) r.checked = r.value === S.profil;
  $('#otomatik').checked = S.otomatik;
  $('#guncelleme-denetle').checked = S.guncelleme_denetle !== false;
  $('#animasyon').checked = S.animasyon;
  $('#surum-alt').textContent = `KGate ${S.surum}`;
  $('#surum-hak').textContent = `Sürüm ${S.surum}`;
  $('#komut').textContent = S.komut;
  const c = $('#calisan-durum');
  c.textContent = S.calisan.metin;
  c.className = 'calisan' + (S.calisan.ok === true ? ' iyi' : S.calisan.ok === false ? ' kotu' : '');
  const satir = $('#calisan-satir');
  satir.hidden = !S.calisan.satir;
  satir.textContent = S.calisan.satir;

  const liste = $('#ozel-liste');
  const imza = S.ozel_alanlar.map(u => u.id + ':' + u.alanlar.join(',')).join('|');
  if (liste.dataset.imza === imza) return;
  liste.dataset.imza = imza;
  if (!S.ozel_alanlar.length) {
    liste.replaceChildren(h('p', { class: 'soluk', text: 'Kendi eklediğin uygulama yok. Uygulamalar kutusundaki “Ekle” ile ekleyebilirsin.' }));
    return;
  }
  liste.replaceChildren(...S.ozel_alanlar.map(u => {
    const t = h('textarea', { class: 'girdi', 'aria-label': `${u.ad} adresleri`, spellcheck: 'false' });
    t.value = u.alanlar.join('\n');
    return h('div', { class: 'ozel' }, h('b', { text: u.ad }), t,
      h('button', { class: 'dugme ikincil kucuk', onclick: () => cagir('alanlari_kaydet', u.id, t.value) }, 'Kaydet'));
  }));
}

function hazirCiz() {
  const k = $('#hazir');
  const imza = S.eksik.map(u => u.id + (u.simge ? '+' : '')).join('|');
  if (k.dataset.imza === imza) return;
  k.dataset.imza = imza;
  k.replaceChildren(...S.eksik.map(u => h('button', { class: 'dugme ikincil', type: 'button',
    onclick: async () => { await cagir('uyg_ekle_katalog', u.id); ekleKapat(); } }, rozet(u), u.ad)));
  if (!S.eksik.length) k.append(h('p', { class: 'bos', text: 'Hazır listedekilerin hepsi zaten ekli.' }));
}

// ---------- tema ----------

const koyuMu = () => S ? S.gorunum === 'koyu' || (S.gorunum !== 'acik' && sistemKoyu.matches) : sistemKoyu.matches;
function temaUygula() {
  const t = koyuMu() ? 'koyu' : 'acik';
  if (kok.dataset.tema === t) return;
  kok.dataset.tema = t;
  const etiket = t === 'koyu' ? 'Açık temaya geç' : 'Koyu temaya geç';
  $('#tema').setAttribute('aria-label', etiket);
  $('#tema').title = etiket;
  if (window.pywebview && window.pywebview.api) api().tema(t === 'koyu');
}
sistemKoyu.addEventListener('change', temaUygula);
$('#tema').addEventListener('click', () => {
  const yeni = koyuMu() ? 'acik' : 'koyu';
  const degis = () => { S.gorunum = yeni; temaUygula(); };
  // Renk geçişi tek bir çapraz solma (GPU'da); öğeler tek tek renk değiştirmez.
  if (hareket() && document.startViewTransition) document.startViewTransition(degis); else degis();
  cagir('gorunum', yeni);
});

// ---------- kutular ----------
// Her kutu alanın tamamını kaplayan bir katman. Görünen dikdörtgeni clip-path: inset(... round r) çizer;
// içindeki simge/başlık/özet yalnız transform ve opacity ile taşınır. Boyut (width/height) hiç canlandırılmaz.

const alan = $('#alan');
const kutular = {};
for (const el of document.querySelectorAll('.kutu')) {
  kutular[el.dataset.k] = {
    el, ic: $('.kutu-ic', el), yuz: $('.yuz', el), icerik: $('.icerik', el),
    p: { ikon: $('.ikon', el), baslik: $('.baslik', el), ozet: $('.ozet', el), ipucu: $('.ipucu', el), ok: $('.ok', el) },
  };
}
let olcu = { W: 0, H: 0 };
let canli = [];   // süren kutu animasyonları

function dikdortgenler(d) {
  const { W, H } = olcu, ara = 16, kucuk = 64, bosluk = 12;
  const s = Math.floor(Math.min((W - ara) / 2, H)), y = Math.round((H - s) / 2), buyuk = W - kucuk - bosluk;
  if (!d) return { uyg: { x: 0, y, w: s, h: s, r: 22 }, dns: { x: W - s, y, w: s, h: s, r: 22 } };
  return d === 'uyg'
    ? { uyg: { x: 0, y: 0, w: buyuk, h: H, r: 22 }, dns: { x: W - kucuk, y: 0, w: kucuk, h: kucuk, r: 18 } }
    : { uyg: { x: 0, y: 0, w: kucuk, h: kucuk, r: 18 }, dns: { x: kucuk + bosluk, y: 0, w: buyuk, h: H, r: 22 } };
}
const kirp = (r, pay = 0) => `inset(${r.y + pay}px ${olcu.W - r.x - r.w + pay}px ${olcu.H - r.y - r.h + pay}px ${r.x + pay}px round ${r.r - pay}px)`;
const tr = (x, y, s = 1) => `translate(${x}px, ${y}px) scale(${s})`;

function parcalar(r, kip) {
  if (kip === 'kare') return {
    ikon: [tr(r.x + 18, r.y + 18), 1], baslik: [tr(r.x + 20, r.y + r.h - 66), 1],
    ozet: [tr(r.x + 20, r.y + r.h - 42), 1], ipucu: [tr(r.x + 20, r.y + r.h - 42), 0], ok: [tr(r.x + r.w - 40, r.y + 20), 1] };
  if (kip === 'buyuk') return {
    ikon: [tr(r.x + 14, r.y + 12, 40 / 52), 1], baslik: [tr(r.x + 64, r.y + 11), 1],
    ozet: [tr(r.x + 64, r.y + 33), 0], ipucu: [tr(r.x + 64, r.y + 33), 1], ok: [tr(r.x + r.w - 40, r.y + 20), 0] };
  return {  // küçük kare: yalnız simge
    ikon: [tr(r.x + 6, r.y + 6), 1], baslik: [tr(r.x + 10, r.y + r.h - 4), 0],
    ozet: [tr(r.x + 10, r.y + r.h + 10), 0], ipucu: [tr(r.x + 10, r.y + r.h + 10), 0], ok: [tr(r.x + r.w - 26, r.y + 20), 0] };
}

// Hedef stilleri yazar; canlıysa her öğe o anki (yarıda kesilmiş olabilir) değerinden hedefe birlikte kayar.
function yerlestir(d, canlandir, gecikme = 0) {
  const R = dikdortgenler(d), isler = [];
  for (const [k, t] of Object.entries(kutular)) {
    const kip = !d ? 'kare' : d === k ? 'buyuk' : 'kucuk';
    t.el.classList.toggle('buyuk', kip === 'buyuk');
    t.el.classList.toggle('kucuk', kip === 'kucuk');
    const hedef = [[t.el, { clipPath: kirp(R[k]) }], [t.ic, { clipPath: kirp(R[k], 1) }]];
    for (const [ad, [donusum, op]] of Object.entries(parcalar(R[k], kip))) hedef.push([t.p[ad], { transform: donusum, opacity: String(op) }]);
    for (const [e, stil] of hedef) {
      if (canlandir) {
        const cs = getComputedStyle(e), bas = {};
        for (const a in stil) bas[a] = cs[a];
        isler.push([e, bas, stil]);
      }
      Object.assign(e.style, stil);
    }
    const ic = R[k];
    Object.assign(t.icerik.style, { left: ic.x + 'px', top: ic.y + 'px', width: ic.w + 'px', height: ic.h + 'px' });
  }
  canli.forEach(a => a.cancel());
  const z = { duration: SURE, delay: gecikme, easing: EGRI, fill: 'backwards' };
  canli = [];
  for (const [e, bas, son] of isler) {
    if (!('opacity' in son)) { canli.push(e.animate([bas, son], z)); continue; }
    canli.push(e.animate([{ transform: bas.transform }, { transform: son.transform }], z));
    // Yazılar üst üste binmesin: giden ilk %35'te söner, gelen ondan sonra belirir.
    const a = +bas.opacity, b = +son.opacity;
    if (a === b) continue;
    const kf = b < a ? [{ opacity: a }, { opacity: b, offset: 0.35 }, { opacity: b }] : [{ opacity: a }, { opacity: a, offset: 0.35 }, { opacity: b }];
    canli.push(e.animate(kf, { ...z, easing: 'linear' }));
  }
}

function icerikGoster(k, ac) {
  const t = kutular[k], i = t.icerik;
  i.inert = !ac;
  i.getAnimations().forEach(a => a.cancel());
  if (ac) {
    i.classList.add('gorunur');
    if (hareket()) i.animate([{ opacity: 0, transform: 'translateY(6px)' }, { opacity: 1, transform: 'none' }],
      { duration: 200, delay: SURE * 0.8, easing: 'ease-out', fill: 'backwards' });
  } else if (hareket() && i.classList.contains('gorunur')) {
    i.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 110, easing: 'ease-in' }).onfinish = () => i.classList.remove('gorunur');
  } else i.classList.remove('gorunur');
}

function kutuAc(d, klavye = false) {
  if (d === acikKutu) return;
  const eski = acikKutu;
  acikKutu = d;
  if (eski) icerikGoster(eski, false);
  yerlestir(d, hareket() && olcu.W > 0, eski && hareket() ? 70 : 0);
  if (d) icerikGoster(d, true);
  for (const [k, t] of Object.entries(kutular)) {
    t.yuz.setAttribute('aria-expanded', String(k === d));
    t.yuz.querySelector('.gorunmez').textContent =
      (k === 'uyg' ? 'Uygulamalar' : 'DNS') + (k === d ? ' (kapatmak için bas)' : d ? ' (geri dönmek için bas)' : '');
  }
  // Odak yalnız klavyeyle açılınca içeri taşınır (fareyle açınca odak halkası görünmesin).
  if (d && klavye) setTimeout(() => acikKutu === d && $('.kapat', kutular[d].el).focus({ preventScroll: true }), hareket() ? SURE : 0);
  else if (eski && kutular[eski].el.contains(document.activeElement)) kutular[eski].yuz.focus({ preventScroll: true });
}

for (const [k, t] of Object.entries(kutular)) {
  t.yuz.addEventListener('click', e => kutuAc(acikKutu ? null : k, e.detail === 0));  // detail 0: Enter/Boşluk
  $('.kapat', t.el).addEventListener('click', () => kutuAc(null));
}
new ResizeObserver(() => {
  const r = alan.getBoundingClientRect();
  olcu = { W: Math.round(r.width), H: Math.round(r.height) };
  yerlestir(acikKutu, false);
}).observe(alan);

// ---------- görünümler (ana / ayarlar / hakkında) ----------

const SIRA = { ana: 0, ayarlar: 1, hakkinda: 2 };
const BASLIK = { ayarlar: 'Ayarlar', hakkinda: 'Hakkında ve lisanslar' };
function gorunumAc(ad) {
  if (ad === gorunum) return;
  const eski = $('#' + gorunum), yeni = $('#' + ad), ileri = SIRA[ad] > SIRA[gorunum];
  gorunum = ad;
  eski.inert = true;
  yeni.inert = false;
  yeni.hidden = false;
  eski.getAnimations().forEach(a => a.cancel());
  yeni.getAnimations().forEach(a => a.cancel());
  $('#ust-ana').hidden = ad !== 'ana';
  $('#ust-alt').hidden = ad === 'ana';
  $('#ayarlar-ac').hidden = ad !== 'ana';
  $('#ust-baslik').textContent = BASLIK[ad] || '';
  if (ad === 'hakkinda') lisanslariYukle();
  if (hareket()) {
    const y = ileri ? 1 : -1;
    yeni.animate([{ transform: `translateX(${y * 36}px)`, opacity: 0 }, { transform: 'none', opacity: 1 }], { duration: 300, easing: EGRI });
    eski.animate([{ transform: 'none', opacity: 1 }, { transform: `translateX(${-y * 36}px)`, opacity: 0 }],
      { duration: 180, easing: 'ease-in', fill: 'forwards' }).onfinish = e => { if (gorunum !== eski.id) { eski.hidden = true; e.target.cancel(); } };
  } else eski.hidden = true;
  (ad === 'ana' ? $('#ayarlar-ac') : $('#geri')).focus({ preventScroll: true });
}
$('#ayarlar-ac').addEventListener('click', () => gorunumAc('ayarlar'));
$('#hakkinda-ac').addEventListener('click', () => gorunumAc('hakkinda'));
$('#geri').addEventListener('click', geri);
function geri() { gorunumAc(gorunum === 'hakkinda' ? 'ayarlar' : 'ana'); }

let lisanslar = null;
async function lisanslariYukle() {
  if (lisanslar) return;
  lisanslar = await api().lisanslar();
  const sec = $('#lisans-sec');
  const goster = ad => {
    for (const b of sec.children) b.setAttribute('aria-selected', String(b.dataset.ad === ad));
    $('#lisans-metin').textContent = lisanslar.find(x => x[0] === ad)[1];
    $('#lisans-metin').scrollTop = 0;
  };
  sec.replaceChildren(...lisanslar.map(([ad]) => h('button', { role: 'tab', 'data-ad': ad, onclick: () => goster(ad),
    text: ad.replace(/^LICENSE-/, '').replace(/\.txt$/, '') })));
  goster(lisanslar.some(x => x[0] === 'LICENSE-goodbyedpi.txt') ? 'LICENSE-goodbyedpi.txt' : lisanslar[0][0]);
}

// ---------- ayarlar ----------

$('#otomatik').addEventListener('change', e => cagir('otomatik', e.target.checked));
$('#guncelleme-denetle').addEventListener('change', e => cagir('guncelleme_ayar', e.target.checked));
$('#animasyon').addEventListener('change', e => cagir('animasyon', e.target.checked));
$('#calisana-don').addEventListener('click', () => cagir('calisana_don'));
$('#teknik-ac').addEventListener('click', e => {
  const ac = e.currentTarget.getAttribute('aria-expanded') !== 'true';
  e.currentTarget.setAttribute('aria-expanded', String(ac));
  const g = $('#teknik-govde');
  g.hidden = !ac;
  if (ac) {
    if (hareket()) g.animate([{ opacity: 0, transform: 'translateY(-4px)' }, { opacity: 1, transform: 'none' }], { duration: 220, easing: 'ease-out' });
    $('#teknik').scrollIntoView({ behavior: hareket() ? 'smooth' : 'auto', block: 'start' });
  }
});
$('#kopyala').addEventListener('click', async e => {
  const b = e.currentTarget;
  let ok = false;
  try { await navigator.clipboard.writeText(S.komut); ok = true; } catch {
    const t = h('textarea'); t.value = S.komut; document.body.append(t); t.select(); ok = document.execCommand('copy'); t.remove();
  }
  b.textContent = ok ? 'Kopyalandı' : 'Kopyalanamadı';
  setTimeout(() => { b.textContent = 'Kopyala'; }, 1500);
});

// ---------- durum kartları ----------

$('#guc').addEventListener('click', () => cagir('ac_kapa'));
$('#baska-durdur').addEventListener('click', () => cagir('baskasini_durdur'));
$('#hata-kapat').addEventListener('click', () => cagir('hata_kapat'));
$('#guncelleme-kur').addEventListener('click', () => cagir('guncelleme_kur'));
$('#guncelleme-sonra').addEventListener('click', () => cagir('guncelleme_ertele'));
$('#simdi-denetle').addEventListener('click', async e => {
  const d = e.currentTarget, sonuc = $('#denetle-sonuc');
  d.disabled = true;
  sonuc.textContent = 'Denetleniyor…';
  const s = await cagir('guncelleme_denetle');
  const g = s && s.guncelleme;
  sonuc.textContent = !g ? 'Denetlenemedi.' : g.hata ? '' : g.mevcut_surum ? `KGate ${g.mevcut_surum} var.` : 'KGate güncel.';
  d.disabled = false;
});

// ---------- uygulama ekle ----------

let secilenExe = null;
function ekleAc() {
  const p = $('#ekle');
  p.hidden = false;
  $('#ana').inert = true;
  $('.ust').inert = true;
  $('#ozel-uyari').textContent = '';
  if (hareket()) {
    p.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 180 });
    $('.sayfa', p).animate([{ opacity: 0, transform: 'translateY(10px) scale(.98)' }, { opacity: 1, transform: 'none' }], { duration: 260, easing: EGRI });
  }
  ($('#hazir .dugme') || $('#ozel-ad')).focus();
}
function ekleKapat() {
  const p = $('#ekle');
  if (p.hidden) return;
  $('#ana').inert = false;
  $('.ust').inert = false;
  const bitir = () => { p.hidden = true; $('#ekle-ac').focus({ preventScroll: true }); };
  if (hareket()) p.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 140, easing: 'ease-in' }).onfinish = bitir; else bitir();
}
$('#ekle-ac').addEventListener('click', ekleAc);
$('#ekle-kapat').addEventListener('click', ekleKapat);
$('#ekle').addEventListener('mousedown', e => { if (e.target.id === 'ekle') ekleKapat(); });
$('#exe-sec').addEventListener('click', async () => {
  const r = await api().exe_sec();
  if (!r) return;
  secilenExe = r.yol;
  const yer = $('#exe-ad');
  yer.replaceChildren(...(r.simge ? [h('img', { src: r.simge, alt: '' })] : []), r.ad);
  yer.title = r.ad;
});
$('#ozel-form').addEventListener('submit', async e => {
  e.preventDefault();
  const s = await api().uyg_ekle_ozel($('#ozel-ad').value, $('#ozel-tarayici').checked, $('#ozel-alanlar').value, secilenExe);
  if (s && s.uyari) { $('#ozel-uyari').textContent = s.uyari; return; }
  if (s && s.sira) uygula(s);
  e.target.reset();
  secilenExe = null;
  $('#exe-ad').replaceChildren();
  ekleKapat();
});

// ---------- klavye ----------

document.addEventListener('keydown', e => {
  if (e.key === 'Enter' && e.ctrlKey) { e.preventDefault(); cagir('ac_kapa'); return; }
  if (e.key !== 'Escape') return;
  if (!$('#ekle').hidden) ekleKapat();
  else if (gorunum !== 'ana') geri();
  else if (acikKutu) kutuAc(null, true);
});

// Açık karenin dışına tıklanınca kare kapanır. Karelerin kendi içi ve "Ekle" penceresi hariç;
// tıklanan düğme (güç, tema, ayarlar) kendi işini de yapar.
document.addEventListener('click', e => {
  if (!acikKutu || gorunum !== 'ana' || !$('#ekle').hidden) return;
  if (e.target.closest('.kutu, #ekle')) return;
  kutuAc(null);
});

// ---------- başlangıç ----------

temaUygula();
async function basla() { uygula(await api().hazir()); temaUygula(); api().tema(koyuMu()); }
if (window.pywebview && window.pywebview.api && window.pywebview.api.hazir) basla();
else window.addEventListener('pywebviewready', basla, { once: true });
