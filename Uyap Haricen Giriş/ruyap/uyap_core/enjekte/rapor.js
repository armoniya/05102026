// ═══════════════════════════════════════════════════════════════════════════════════════
// ÇOKLU UYAP — GÜNLÜK İŞ RAPORU SAYFASI (09.12.2026)
// ═══════════════════════════════════════════════════════════════════════════════════════
// Kullanıcı isteği: "günlük yaptığım çalışmaları, gönderdiğim talepleri; sonuçlarını (ret ya da kabul olarak, talep
// içeriği ve sonuç metni içeriği ile), iş listesinde ertelediğim, olumlu ya da olumsuz tamamladığım (gerekçesi ile
// birlikte) işleri Günlük iş raporu olarak pdf hazırlayacak bir modül … patronum cokluuyap.com üzerinden menü olarak da
// görebilsin. Dosyaları UYAP'tan ve bizim dosya penceremizi açabileceği şekilde."
//
// Veri ofis bilgisayarındaki büro veritabanından gelir (src/gunluk_rapor.rs, uçlar /__cu__/veri/gunluk_rapor…);
// rapor UYAP'a istek atmaz. Yönetici bütün personeli görür, üye yalnız kendini (sunucu zorlar).
// • Sol menüde "Günlük İş Raporu"; sayfa İş Listesi gibi pencere davranır (görev çubuğu, küçült / öne getir).
// • Satırlarda "Dosya penceresi" (programın dosya penceresi) ve "UYAP'ta aç" (UYAP dosya kartı).
// • "PDF indir": PDF'teki dosya numaraları bağlantıdır; bağlantı bu adrese `#cu-dosya=<id>` ile döner ve sayfa
//   açılınca dosya penceresi açılır (aşağıda `bagliDosyayiAc`).
// • Metni bu bilgisayarda olmayan talep / karar belgeleri: istek sayısı önce gösterilir, onaydan sonra sırayla
//   UYAP'tan indirilir (dosya başına arama + evrak listesi + hazırlık, belge başına 1 istek). İndirilen belge bir
//   daha istenmez (evrak_belge).
// • Gün sonu arşivi: ofis bilgisayarı her gün ayarlanan saatte (varsayılan 18:30) o günün raporunu saklar.
(function() {
    'use strict';
    const anaCerceve = window.__uyapAnaCerceve ? window.__uyapAnaCerceve() : window.top === window;
    if (!anaCerceve || window.__cuRapor) return;
    window.__cuRapor = true;

    const UC = '/__cu__/veri/';
    const GT_UC = '/__uyap_agent__/icra_guncelle';
    const GT_SON = ['bitti', 'hata', 'iptal'];
    const ACIK_ANAHTAR = 'cuRaporAcik';
    const BAG_ANAHTAR = 'cuRaporDosya';
    // Talep sonucu ve iş durumu renkleri (İş Listesi ile aynı tonlar).
    const SONUC_RENK = { kabul: '#4f8a57', ret: '#b84444', kismen: '#b8901f', resen: '#7a5fb0', elle: '#8a877e', dekont: '#3f7fa3', tensip: '#3f7fa3' };
    const IS_RENK = { tamamlandi: '#4f8a57', onayda: '#7a5fb0', iptal: '#8a877e', olumlu: '#4f8a57', olumsuz: '#b84444' };
    // Belge indirme tahmini: istek başına saniye (UYAP'ı yormamak için istekler aralıklı gider).
    const ISTEK_SN = 3.5;

    // ── Yardımcılar ──
    function e(tag, oz, cocuklar) {
        const x = document.createElement(tag);
        if (oz) Object.keys(oz).forEach(function(k) {
            const v = oz[k];
            if (v === undefined || v === null || v === false) return;
            if (k === 'sinif') x.className = v;
            else if (k === 'metin') x.textContent = v;
            else if (k === 'stil') x.setAttribute('style', v);
            else if (k.indexOf('on') === 0) x.addEventListener(k.slice(2), v);
            else x.setAttribute(k, v === true ? '' : v);
        });
        (cocuklar || []).forEach(function(c) {
            if (c === null || c === undefined || c === false) return;
            x.appendChild(typeof c === 'string' ? document.createTextNode(c) : c);
        });
        return x;
    }
    function bos(x) { while (x && x.firstChild) x.removeChild(x.firstChild); return x; }
    function bildir(m, tur) { if (window.__uyapBildirim) window.__uyapBildirim(m, tur); }
    function isoGun(t) { return t.getFullYear() + '-' + String(t.getMonth() + 1).padStart(2, '0') + '-' + String(t.getDate()).padStart(2, '0'); }
    function gunAl(iso) { const p = iso.split('-').map(Number); return new Date(p[0], p[1] - 1, p[2]); }
    function gunEkle(iso, n) { const t = gunAl(iso); t.setDate(t.getDate() + n); return isoGun(t); }
    function trKucuk(s) { return String(s || '').toLocaleLowerCase('tr'); }
    function karsilastir(a, b) { return String(a).localeCompare(String(b), 'tr', { numeric: true, sensitivity: 'base' }); }
    const dar = function() { return !!(window.__cuDar && window.__cuDar()); };
    function bekle(ms) { return new Promise(function(r) { setTimeout(r, ms); }); }

    async function cuFetch(url, opt) {
        const r = await fetch(url, opt);
        if ((r.status === 502 || r.status === 503) && !(opt && opt.method && opt.method !== 'GET')) {
            const t = await r.clone().text().catch(function() { return ''; });
            if (/^Tünel/.test(t)) { await bekle(2000); return fetch(url, opt); }
        }
        return r;
    }
    async function jsonAl(r) {
        const t = await r.text().catch(function() { return ''; });
        try { const j = JSON.parse(t); if (j) return j; } catch (x) {}
        if (/^Tünel/.test(t) || r.status === 502 || r.status === 503) throw new Error('Ofis bilgisayarıyla bağlantı kurulamadı ya da yanıt gecikti (' + r.status + ').');
        throw new Error('Ofis bilgisayarından beklenmeyen yanıt (' + r.status + '). Program güncel olmayabilir.');
    }
    async function istek(uc, govde) {
        let r;
        try {
            r = await cuFetch(UC + uc, govde === undefined
                ? { cache: 'no-store', credentials: 'same-origin' }
                : { method: 'POST', cache: 'no-store', credentials: 'same-origin', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(govde) });
        } catch (x) { throw new Error('Ofis bilgisayarına ulaşılamadı.'); }
        const j = await jsonAl(r);
        if (!j.ok) throw new Error(j.kod === 'E-402' ? 'Büro veritabanı hazır değil (E-402). Ofis bilgisayarında program açık ve paylaşım başlamış olmalı.' : (j.error || 'İşlem yapılamadı.'));
        return j.veri;
    }
    async function gtIstek(yol, govde) {
        let r;
        try {
            r = await cuFetch(GT_UC + yol, govde === undefined
                ? { cache: 'no-store', credentials: 'same-origin' }
                : { method: 'POST', cache: 'no-store', credentials: 'same-origin', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(govde) });
        } catch (x) { throw new Error('Ofis bilgisayarına ulaşılamadı.'); }
        const j = await jsonAl(r);
        if (j.error || j.ok === false) throw new Error(j.error || 'İşlem yapılamadı.');
        return j.tarama || null;
    }

    // ── Durum ──
    const bugun = function() { return isoGun(new Date()); };
    const d = {
        bas: bugun(), son: bugun(), personel: '', arsivGun: '',
        veri: null, yukleniyor: false, hata: '', arsiv: null,
        suz: { talep: {}, is: {}, ert: {} },        // sütun → { degerler: Set | null } (null: süzgeç yok)
        sira: { talep: null, is: null, ert: null },  // { k, yon }
        acikMetin: new Set(),                        // açılmış uzun metin hücreleri
        indir: null,                                 // eksik metin indirme: { asama: 'onay' | 'is' | 'bitti', ... }
        suzAcik: null,                               // açık süzgeç kutusu { tablo, k, el }
    };
    let kok = null, govde = null, gorunum = 'kapali';
    const buradanAcilan = new Set();

    function durumSakla() { try { sessionStorage.setItem(ACIK_ANAHTAR, gorunum === 'acik' ? '1' : gorunum === 'kucuk' ? 'k' : ''); } catch (x) {} }

    // ── Stil ──
    function stilKur() {
        if (document.getElementById('cu-rapor-stil')) return;
        const css = [
            '#cu-rapor{--i-zemin:var(--cu-t-zemin,#f3f4f7);--i-yuzey:var(--cu-t-yuzey,#fff);--i-serit:var(--cu-t-serit,#f5f6fa);',
            '--i-kenar:var(--cu-t-kenar,#dee2e6);--i-yazi:var(--cu-t-yazi,#212529);--i-vurgu:var(--cu-vurgu,#2d4596);',
            '--i-vurgu-koyu:var(--cu-vurgu-koyu,#1f3277);--i-vurgu-zemin:var(--cu-vurgu-zemin,#e8ecf8);',
            '--i-soluk:color-mix(in srgb,var(--i-yazi) 74%,var(--i-yuzey));--i-silik:color-mix(in srgb,var(--i-yazi) 64%,var(--i-yuzey));',
            'position:fixed;z-index:1400;top:var(--cu-nav-yuk,60px);right:0;bottom:var(--cu-cubuk-yuk,44px);left:0;',
            'background:var(--i-zemin);color:var(--i-yazi);font:14px/1.45 "Segoe UI",system-ui,sans-serif;display:flex;flex-direction:column;overflow:hidden}',
            'html[data-cu-tema="gunes"] #cu-rapor{--i-vurgu-koyu:var(--cu-vurgu-yazi,#6b4a00)}',
            'html[data-cu-tema="koyu"] #cu-rapor{--i-zemin:#1d2130;--i-yuzey:#2a2f40;--i-serit:#262b3b;--i-kenar:#3a4055;--i-yazi:#dedede;',
            '--i-vurgu:#3a55b5;--i-vurgu-koyu:#8ea2e6;--i-vurgu-zemin:#2c3554}',
            '#cu-rapor *{box-sizing:border-box}',
            '#cu-rapor button,#cu-rapor input,#cu-rapor select{font:inherit;color:inherit}',
            '#cu-rapor .r-bas{display:flex;align-items:center;gap:12px;padding:12px 22px 0;flex-wrap:wrap}',
            '#cu-rapor .r-bas h1{font-size:19px;margin:0;font-weight:600}',
            '#cu-rapor .r-durum{color:var(--i-soluk);font-size:12.5px}',
            '#cu-rapor .r-bosluk{flex:1}',
            '#cu-rapor .r-arac{display:flex;gap:8px;align-items:center;flex-wrap:wrap;padding:10px 22px 10px;border-bottom:1px solid var(--i-kenar)}',
            '#cu-rapor .r-arac label{color:var(--i-soluk);font-size:12.5px;display:inline-flex;gap:6px;align-items:center}',
            '#cu-rapor input[type=date],#cu-rapor input[type=time],#cu-rapor input[type=search],#cu-rapor select{background:var(--i-yuzey);border:1px solid var(--i-kenar);border-radius:9px;padding:6px 9px;min-width:0}',
            '#cu-rapor .i-d{border:1px solid var(--i-kenar);background:var(--i-yuzey);border-radius:9px;padding:6px 12px;cursor:pointer;white-space:nowrap;transition:transform 120ms var(--cu-ease-out,ease-out)}',
            '#cu-rapor .i-d:not([disabled]):active{transform:scale(.97)}',
            '@media (hover:hover) and (pointer:fine){#cu-rapor .i-d:hover{border-color:var(--i-vurgu)}#cu-rapor .i-d.ana:not([disabled]):hover{filter:brightness(1.08)}}',
            '#cu-rapor .i-d.ana{background:var(--i-vurgu);border-color:var(--i-vurgu);color:var(--cu-vurgu-uzeri,#fff)}',
            '#cu-rapor .i-d.kucuk{padding:3px 8px;font-size:12px;border-radius:8px}',
            '#cu-rapor .i-d.sec{border-color:var(--i-vurgu);background:var(--i-vurgu-zemin);font-weight:600}',
            '#cu-rapor .i-d[disabled]{opacity:.55;cursor:default}',
            '@media (prefers-reduced-motion:reduce){#cu-rapor .i-d{transition:none}}',
            '#cu-rapor .r-ana{flex:1;overflow:auto;padding:14px 22px 22px;min-width:0}',
            '#cu-rapor .r-kartlar{display:flex;gap:8px;flex-wrap:wrap;margin-bottom:12px}',
            '#cu-rapor .r-kart{background:var(--i-yuzey);border:1px solid var(--i-kenar);border-radius:12px;padding:7px 13px;min-width:112px}',
            '#cu-rapor .r-kart b{display:block;font-size:20px;font-weight:600;line-height:1.2}',
            '#cu-rapor .r-kart span{font-size:12px;color:var(--i-soluk)}',
            '#cu-rapor .r-not{background:var(--i-yuzey);border:1px solid var(--i-kenar);border-radius:12px;padding:9px 13px;margin-bottom:12px;display:flex;gap:10px;align-items:center;flex-wrap:wrap;font-size:13px}',
            '#cu-rapor .r-not.vurgu{border-color:var(--i-vurgu);background:var(--i-vurgu-zemin)}',
            '#cu-rapor .r-bilgi{background:var(--i-yuzey);border:1px dashed var(--i-kenar);border-radius:12px;padding:22px;color:var(--i-soluk);text-align:center}',
            '#cu-rapor .r-hata{background:color-mix(in srgb,#b84444 12%,var(--i-yuzey));color:color-mix(in srgb,#b84444 80%,var(--i-yazi));border-radius:10px;padding:9px 13px;margin-bottom:12px}',
            '#cu-rapor .r-kisi{margin:18px 0 6px;display:flex;gap:10px;align-items:baseline;flex-wrap:wrap}',
            '#cu-rapor .r-kisi h2{font-size:16px;margin:0;font-weight:600}',
            '#cu-rapor .r-kisi span{color:var(--i-soluk);font-size:12.5px}',
            '#cu-rapor .r-bolum{font-size:11.5px;letter-spacing:.04em;color:var(--i-silik);text-transform:uppercase;margin:12px 0 6px;font-weight:600}',
            '#cu-rapor table{width:100%;border-collapse:separate;border-spacing:0;background:var(--i-yuzey);border:1px solid var(--i-kenar);border-radius:12px;overflow:hidden;font-size:13px}',
            '#cu-rapor th{text-align:left;font-weight:600;font-size:12px;color:var(--i-soluk);background:var(--i-serit);padding:0;white-space:nowrap}',
            '#cu-rapor th button{all:unset;display:flex;gap:4px;align-items:center;padding:7px 10px;cursor:pointer;width:100%;box-sizing:border-box}',
            '#cu-rapor th button:focus-visible{outline:2px solid var(--i-vurgu);outline-offset:-2px}',
            '#cu-rapor th.suzulu button{color:var(--i-vurgu-koyu)}',
            '#cu-rapor th .ok{font-size:10px;opacity:.7}',
            '#cu-rapor td{padding:7px 10px;border-top:1px solid var(--i-kenar);vertical-align:top}',
            '#cu-rapor td .iki{display:-webkit-box;-webkit-line-clamp:2;-webkit-box-orient:vertical;overflow:hidden}',
            '#cu-rapor td .alt{color:var(--i-soluk);font-size:12px}',
            '#cu-rapor td.metin{min-width:220px;max-width:420px}',
            '#cu-rapor td.metin .m{white-space:pre-wrap;word-break:break-word;display:-webkit-box;-webkit-line-clamp:4;-webkit-box-orient:vertical;overflow:hidden;cursor:pointer}',
            '#cu-rapor td.metin .m.acik{display:block;-webkit-line-clamp:unset}',
            '#cu-rapor td.metin .yok{color:var(--i-silik);font-style:italic}',
            '#cu-rapor td.dosya{min-width:205px}',
            '#cu-rapor td.dosya .no{font-weight:600;white-space:nowrap}',
            '#cu-rapor td.dosya .eylem{display:flex;gap:4px;flex-wrap:wrap;margin-top:4px}',
            '#cu-rapor .chip{display:inline-block;padding:1px 8px;border-radius:999px;font-size:12px;font-weight:500;white-space:nowrap;margin:2px 4px 0 0;',
            'background:color-mix(in srgb,var(--r,#8a877e) 16%,var(--i-yuzey));color:color-mix(in srgb,var(--r,#8a877e) 80%,var(--i-yazi))}',
            '#cu-rapor .r-etiketler{display:flex;gap:6px;flex-wrap:wrap;align-items:center;margin:0 0 10px}',
            '#cu-rapor .r-etiket{border:1px solid var(--i-vurgu);background:var(--i-vurgu-zemin);border-radius:999px;padding:2px 6px 2px 10px;font-size:12.5px;display:inline-flex;gap:6px;align-items:center}',
            '#cu-rapor .r-etiket button{all:unset;cursor:pointer;padding:0 4px;font-weight:700}',
            '#cu-rapor .r-suz{position:fixed;z-index:1500;background:var(--i-yuzey);border:1px solid var(--i-kenar);border-radius:12px;box-shadow:0 10px 28px rgba(0,0,0,.16);',
            // Süzgeç sık kullanılır: animasyonsuz açılır (DESIGN.md).
            'padding:10px;width:280px;max-height:380px;display:flex;flex-direction:column;gap:6px}',
            '#cu-rapor .r-suz .liste{overflow:auto;flex:1;min-height:40px;border-top:1px solid var(--i-kenar);padding-top:4px}',
            '#cu-rapor .r-suz label{display:flex;gap:6px;align-items:flex-start;padding:2px 2px;font-size:13px;cursor:pointer}',
            '#cu-rapor .r-suz .sat{display:flex;gap:6px;flex-wrap:wrap}',
            '#cu-menu-rapor .SidebarLabel{font-weight:600}',
            '#cu-menu-rapor.on > li > a{background:var(--cu-vurgu-zemin,#e8ecf8)}',
            'html.cu-dar #cu-rapor .r-bas,html.cu-dar #cu-rapor .r-arac{padding-left:12px;padding-right:12px}',
            'html.cu-dar #cu-rapor .r-ana{padding:12px}',
            'html.cu-dar #cu-rapor td.metin{min-width:160px}',
        ].join('\n');
        document.head.appendChild(e('style', { id: 'cu-rapor-stil', metin: css }));
    }

    // ── Menü girişi (İş Listesi'nin altında) ──
    function menuGirisi() {
        const yan = document.getElementById('av-sidebar-wrapper');
        if (!yan || document.getElementById('cu-menu-rapor')) return;
        const ust = yan.querySelector('.sidebar-top-part') || yan.firstElementChild || yan;
        const ul = e('ul', { id: 'cu-menu-rapor', sinif: 'menu-list' + (gorunum === 'acik' ? ' on' : '') }, [
            e('li', { sinif: 'SidebarLink' }, [
                e('a', { href: '#', title: 'Gönderilen ve sonuçlanan talepler, tamamlanan ve ertelenen işler; PDF olarak da indirilir',
                         onclick: function(ev) { ev.preventDefault(); ac(true); } },
                  [e('span', { sinif: 'SidebarLabel', metin: 'Günlük İş Raporu' })])
            ])
        ]);
        const isler = document.getElementById('cu-menu-isler');
        if (isler && isler.parentNode === ust) ust.insertBefore(ul, isler.nextSibling);
        else ust.insertBefore(ul, ust.firstChild);
    }

    // ── Pencere ──
    function yerlestir() {
        if (!kok) return;
        const ic = document.getElementById('page-content-wrapper');
        let sol = 0;
        if (ic && !dar()) sol = Math.max(0, Math.round(ic.getBoundingClientRect().left));
        if (kok.style.left !== sol + 'px') kok.style.left = sol + 'px';
    }
    function kartAcikMi() {
        return !!Array.from(document.querySelectorAll('.dosya-sorgula-popup .dx-popup-title'))
            .find(function(x) { return x.getClientRects().length > 0; });
    }
    function ac(one) {
        stilKur();
        gorunum = 'acik';
        durumSakla();
        if (!kok) {
            kok = e('div', { id: 'cu-rapor', role: 'region', 'aria-label': 'Günlük İş Raporu' });
            document.body.appendChild(kok);
            ciz();
            yukle();
        }
        digerSayfalariIndir();
        kok.style.display = '';
        if (one && kartAcikMi() && window.__cuGorunurKartiKucult) window.__cuGorunurKartiKucult();
        const m = document.getElementById('cu-menu-rapor');
        if (m) m.classList.add('on');
        yerlestir();
        gorevGuncelle(true);
    }
    const sayfalar = window.__cuSayfalar = window.__cuSayfalar || {};
    sayfalar['rapor'] = function() { if (gorunum === 'acik') kucult(); };
    function digerSayfalariIndir() {
        Object.keys(sayfalar).forEach(function(k) { if (k !== 'rapor') try { sayfalar[k](); } catch (x) {} });
    }
    function kucult() {
        if (gorunum === 'kapali') return;
        gorunum = 'kucuk';
        durumSakla();
        suzKapat();
        if (kok) kok.style.display = 'none';
        const m = document.getElementById('cu-menu-rapor');
        if (m) m.classList.remove('on');
        gorevGuncelle(true);
    }
    function kapat() {
        if (d.indir && d.indir.asama === 'is') d.indir.iptal = true;
        gorunum = 'kapali';
        durumSakla();
        suzKapat();
        buradanAcilan.clear();
        if (kok) kok.remove();
        kok = null; govde = null;
        const m = document.getElementById('cu-menu-rapor');
        if (m) m.classList.remove('on');
        gorevGuncelle(true);
    }
    let gorevImza = null;
    function onde() { return gorunum === 'acik' && !kartAcikMi(); }
    function gorevTikla() { if (onde()) kucult(); else ac(true); }
    function gorevGuncelle(zorla) {
        if (!window.CU || !window.CU.gorev) return;
        const on = onde();
        const imza = gorunum + '|' + on;
        if (!zorla && imza === gorevImza) return;
        gorevImza = imza;
        if (gorunum === 'kapali') { window.CU.gorev.ayarla([], 'rapor'); return; }
        window.CU.gorev.ayarla([{
            kimlik: 'rapor', ad: 'Günlük İş Raporu', ikon: '📋', on: on, kucuk: !on, rozet: '',
            tikla: gorevTikla, kapat: kapat,
            menu: function() { return [[[onde() ? 'Küçült' : 'Öne getir', gorevTikla]]]; },
        }], 'rapor');
    }

    // ── Çizim ──
    function ciz() {
        if (!kok) return;
        bos(kok);
        kok.appendChild(e('div', { sinif: 'r-bas' }, [
            e('h1', { metin: 'Günlük İş Raporu' }), e('div', { sinif: 'r-durum', id: 'cu-rapor-durum' }), e('div', { sinif: 'r-bosluk' }),
            e('button', { sinif: 'i-d ana', id: 'cu-rapor-pdf', metin: 'PDF indir', title: 'Ekrandaki raporu PDF olarak indirir. PDF\'teki dosya numaralarına tıklayınca dosya penceresi açılır.', onclick: pdfIndir }),
            e('button', { sinif: 'i-d', metin: '–', title: 'Görev çubuğuna küçült', 'aria-label': 'Küçült', stil: 'min-width:38px;font-weight:700', onclick: kucult }),
            e('button', { sinif: 'i-d', metin: 'Kapat', title: 'Sayfayı kapat (görev çubuğundan da çıkar)', onclick: kapat })
        ]));
        kok.appendChild(e('div', { sinif: 'r-arac', id: 'cu-rapor-arac' }));
        govde = e('div', { sinif: 'r-ana' });
        kok.appendChild(govde);
        govde.addEventListener('scroll', suzKapat, { passive: true });
        aracCiz();
        govdeCiz();
    }
    function hizliAralik() {
        const b = bugun(), t = new Date(), hg = (t.getDay() + 6) % 7;
        return [['Bugün', b, b], ['Dün', gunEkle(b, -1), gunEkle(b, -1)], ['Bu hafta', gunEkle(b, -hg), b]];
    }
    function aracCiz() {
        const yer = document.getElementById('cu-rapor-arac');
        if (!yer) return;
        bos(yer);
        const y = d.veri && d.veri.yetki || (d.arsiv && d.arsiv.yetki) || null;
        const arsivde = !!d.arsivGun;
        hizliAralik().forEach(function(h) {
            yer.appendChild(e('button', { sinif: 'i-d kucuk' + (!arsivde && d.bas === h[1] && d.son === h[2] ? ' sec' : ''), type: 'button', metin: h[0],
                onclick: function() { d.arsivGun = ''; d.bas = h[1]; d.son = h[2]; yukle(); } }));
        });
        const bas = e('input', { type: 'date', value: d.bas, max: bugun(), 'aria-label': 'Başlangıç günü', disabled: arsivde });
        const son = e('input', { type: 'date', value: d.son, max: bugun(), 'aria-label': 'Bitiş günü', disabled: arsivde });
        const degis = function() {
            if (!bas.value || !son.value) return;
            d.bas = bas.value; d.son = son.value;
            if (d.son < d.bas) { const x = d.bas; d.bas = d.son; d.son = x; }
            yukle();
        };
        bas.addEventListener('change', degis); son.addEventListener('change', degis);
        yer.appendChild(e('label', { title: 'En çok 31 gün' }, ['Aralık', bas, '–', son]));
        if (y && y.yonetici) {
            const s = e('select', { 'aria-label': 'Personel' }, [e('option', { value: '', metin: 'Bütün personel' })].concat((y.personeller || []).map(function(p) {
                const o = e('option', { value: p.hesap, metin: p.ad || p.hesap }); if (p.hesap === d.personel) o.selected = true; return o;
            })));
            s.addEventListener('change', function() { d.personel = s.value; yukle(); });
            yer.appendChild(e('label', null, ['Personel', s]));
        }
        // Gün sonu arşivi: o günün saklanmış raporu (ayarlanan saatte alınır; sonradan değişen kayıt onu bozmaz).
        const gunler = (d.arsiv && d.arsiv.gunler) || [];
        const as = e('select', { 'aria-label': 'Gün sonu arşivi', title: 'Ofis bilgisayarı her gün ' + ((d.arsiv && d.arsiv.arsiv_saati) || '18:30') + '\'da o günün raporunu saklar.' },
            [e('option', { value: '', metin: gunler.length ? 'Canlı rapor' : 'Arşiv henüz yok' })].concat(gunler.map(function(g) {
                const o = e('option', { value: g.gun, metin: g.gun_metin + ' arşivi' }); if (g.gun === d.arsivGun) o.selected = true; return o;
            })));
        as.disabled = !gunler.length;
        as.addEventListener('change', function() { d.arsivGun = as.value; yukle(); });
        yer.appendChild(e('label', null, ['Gün sonu arşivi', as]));
        if (y && y.yonetici && d.arsiv) {
            const saat = e('input', { type: 'time', value: d.arsiv.arsiv_saati || '18:30', 'aria-label': 'Arşiv saati', stil: 'width:96px' });
            saat.addEventListener('change', async function() {
                try { const r = await istek('gunluk_rapor_ayar', { arsiv_saati: saat.value }); d.arsiv.arsiv_saati = r.arsiv_saati; bildir('Gün sonu arşivi her gün ' + r.arsiv_saati + '\'da alınacak.', 'tamam'); }
                catch (x) { bildir(x.message, 'hata'); saat.value = d.arsiv.arsiv_saati || '18:30'; }
            });
            yer.appendChild(e('label', { title: 'Yalnız yönetici değiştirir. Program o saatte kapalıysa açılınca eksik günler tamamlanır.' }, ['Arşiv saati', saat]));
        }
    }
    function durumYaz() {
        const el = document.getElementById('cu-rapor-durum');
        if (!el) return;
        const v = d.veri;
        el.textContent = d.yukleniyor ? 'Okunuyor…' : !v ? '' :
            (v.bas === v.son ? v.bas_metin : v.bas_metin + ' – ' + v.son_metin) + (v.personel_ad ? ' · ' + v.personel_ad : '') +
            (v.arsiv ? ' · Gün sonu arşivi (' + v.olusturma + ')' : ' · Hazırlanma ' + (v.olusturma || '').slice(-5));
        const p = document.getElementById('cu-rapor-pdf');
        if (p) p.disabled = !v || d.yukleniyor;
    }

    async function yukle() {
        d.yukleniyor = true; d.hata = ''; suzKapat();
        durumYaz(); govdeCiz();
        try {
            const q = d.arsivGun ? 'gunluk_rapor_arsiv?gun=' + d.arsivGun + (d.personel ? '&personel=' + encodeURIComponent(d.personel) : '')
                : 'gunluk_rapor?bas=' + d.bas + '&son=' + d.son + (d.personel ? '&personel=' + encodeURIComponent(d.personel) : '');
            const r = await Promise.all([istek(q), istek('gunluk_rapor_arsiv').catch(function() { return null; })]);
            d.veri = r[0];
            if (r[1]) d.arsiv = r[1];
            if (d.veri && !d.veri.yetki && d.arsiv) d.veri.yetki = d.arsiv.yetki;
        } catch (x) { d.hata = x.message; d.veri = null; }
        d.yukleniyor = false;
        aracCiz(); durumYaz(); govdeCiz();
    }

    // ── Gövde ──
    function govdeCiz() {
        if (!govde) return;
        const yer = govde.scrollTop;
        bos(govde);
        if (d.hata) govde.appendChild(e('div', { sinif: 'r-hata', metin: d.hata }));
        const v = d.veri;
        if (!v) { if (!d.hata) govde.appendChild(e('div', { sinif: 'r-bilgi', metin: 'Okunuyor…' })); return; }
        const o = v.ozet || {};
        const kart = function(n, ad, ipucu) { return e('div', { sinif: 'r-kart', title: ipucu || '' }, [e('b', { metin: String(n || 0) }), e('span', { metin: ad })]); };
        govde.appendChild(e('div', { sinif: 'r-kartlar' }, [
            kart(o.gonderilen, 'Gönderilen talep', 'Aralıkta UYAP\'a gönderilen talepler'),
            kart(o.sonuclanan, 'Sonuçlanan talep', 'Kabul ' + (o.kabul || 0) + ', ret ' + (o.ret || 0) + ', kısmen kabul ' + (o.kismen || 0) + ', elle tamamlanan ' + (o.elle || 0)),
            kart(o.kabul, 'Kabul'), kart(o.ret, 'Ret'),
            kart(o.tamamlanan, 'Tamamlanan iş', 'Olumlu ' + (o.olumlu || 0) + ', olumsuz ' + (o.olumsuz || 0)),
            kart(o.ertelenen, 'Ertelenen iş'),
            o.onaya ? kart(o.onaya, 'Onaya gönderilen') : null,
            o.iptal ? kart(o.iptal, 'İptal edilen iş') : null,
        ]));
        indirNotu(v);
        etiketlerCiz();
        const kisiler = v.kisiler || [];
        if (!kisiler.length) { govde.appendChild(e('div', { sinif: 'r-bilgi', metin: 'Bu aralıkta rapora girecek iş yok.' })); return; }
        kisiler.forEach(function(k) {
            const ko = k.ozet || {};
            govde.appendChild(e('div', { sinif: 'r-kisi' }, [e('h2', { metin: k.ad }),
                e('span', { metin: (ko.gonderilen || 0) + ' talep gönderildi · ' + (ko.sonuclanan || 0) + ' sonuçlandı · ' + (ko.tamamlanan || 0) + ' iş tamamlandı · ' + (ko.ertelenen || 0) + ' ertelendi' })]));
            if ((k.talepler || []).length) { govde.appendChild(e('div', { sinif: 'r-bolum', metin: 'Talepler' })); govde.appendChild(tablo('talep', TALEP_SUTUN, k.talepler, k.hesap)); }
            if ((k.isler || []).length) { govde.appendChild(e('div', { sinif: 'r-bolum', metin: 'İş Listesi: tamamlanan, onaya gönderilen, iptal edilen' })); govde.appendChild(tablo('is', IS_SUTUN, k.isler, k.hesap)); }
            if ((k.ertelemeler || []).length) { govde.appendChild(e('div', { sinif: 'r-bolum', metin: 'İş Listesi: ertelenen işler' })); govde.appendChild(tablo('ert', ERT_SUTUN, k.ertelemeler, k.hesap)); }
        });
        govde.scrollTop = yer;
    }

    // ── Hücreler ──
    function dosyaBilgi(id) { return (d.veri && d.veri.dosyalar && id) ? d.veri.dosyalar[String(id)] || null : null; }
    function dosyaHucresi(x) {
        const b = dosyaBilgi(x.dosya);
        const no = (b && b.dosya_no) || x.dosya_no || '', birim = (b && b.birim) || x.birim || '';
        if (!no && !birim) return e('td', { sinif: 'dosya' }, [e('span', { sinif: 'alt', metin: 'Dosyaya bağlı değil' })]);
        return e('td', { sinif: 'dosya' }, [
            e('div', { sinif: 'no', metin: no }), e('div', { sinif: 'alt iki', title: birim, metin: birim }),
            e('div', { sinif: 'eylem' }, [
                x.dosya ? e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Dosya penceresi', title: 'Programın dosya penceresi (UYAP\'a gitmez)',
                    onclick: function() { dosyaPenceresi(x.dosya); } }) : null,
                b && b.uyap ? e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'UYAP\'ta aç', title: 'UYAP dosya kartı bu sayfanın üstünde açılır',
                    onclick: function() { uyaptaAc(b.uyap); } }) : null])]);
    }
    function metinHucresi(anahtar, metin, yokMetni) {
        if (!metin) return e('td', { sinif: 'metin' }, [e('span', { sinif: 'yok', metin: yokMetni || '' })]);
        const m = e('div', { sinif: 'm' + (d.acikMetin.has(anahtar) ? ' acik' : ''), metin: metin, title: d.acikMetin.has(anahtar) ? 'Kısaltmak için tıklayın' : 'Tamamını görmek için tıklayın', tabindex: '0' });
        const cevir = function() { if (d.acikMetin.has(anahtar)) d.acikMetin.delete(anahtar); else d.acikMetin.add(anahtar); m.classList.toggle('acik'); };
        m.addEventListener('click', cevir);
        m.addEventListener('keydown', function(ev) { if (ev.key === 'Enter' || ev.key === ' ') { ev.preventDefault(); cevir(); } });
        return e('td', { sinif: 'metin' }, [m]);
    }
    function chip(metin, renk) { return e('span', { sinif: 'chip', stil: '--r:' + (renk || '#8a877e'), metin: metin }); }
    function talepIsi(t) { return t.gonderildi && t.sonuclandi ? 'Gönderildi, sonuçlandı' : t.gonderildi ? 'Gönderildi' : 'Sonuçlandı'; }
    function sonucEtiket(t) { return t.sonuc ? t.sonuc.etiket : 'Bekleniyor'; }
    function dosyaNo(x) { const b = dosyaBilgi(x.dosya); return (b && b.dosya_no) || x.dosya_no || ''; }
    function borclu(x) { const b = dosyaBilgi(x.dosya); return (b && b.borclu) || x.taraf || ''; }

    // Sütunlar: ad, d (süzgeç / sıra değeri), h (hücre). Karar verdiren sütunlar solda, Borçlu sonda (DESIGN.md).
    const TALEP_SUTUN = [
        { k: 'dosya', ad: 'Dosya', d: dosyaNo, h: dosyaHucresi },
        { k: 'tur', ad: 'Talep', d: function(t) { return t.tur || ''; }, h: function(t) {
            return e('td', null, [e('div', { metin: t.tur || '' }), chip(talepIsi(t), t.gonderildi ? '#3f7fa3' : '#8a877e'), t.kaynak ? e('div', { sinif: 'alt', metin: t.kaynak }) : null]); } },
        { k: 'gun', ad: 'Talep günü', d: function(t) { return t.gun || ''; }, s: function(t) { return (t.gun || '').split('.').reverse().join(''); },
          h: function(t) { return e('td', { stil: 'white-space:nowrap', metin: t.gun || '' }); } },
        { k: 'sonuc', ad: 'Sonuç', d: sonucEtiket, h: function(t) {
            return e('td', null, [chip(sonucEtiket(t), t.sonuc ? SONUC_RENK[t.sonuc.kod] : '#3f7fa3'), t.sonuc && t.sonuc.gun ? e('div', { sinif: 'alt', metin: t.sonuc.gun }) : null]); } },
        { k: 'metin', ad: 'Talebin içeriği', d: null, h: function(t, i) {
            return metinHucresi('t' + i + 'm', t.metin, t.konu ? t.konu + ' (metni bu bilgisayarda yok)' : 'Metni bu bilgisayarda yok'); } },
        { k: 'smetin', ad: 'Sonuç metni', d: null, h: function(t, i) {
            return metinHucresi('t' + i + 's', t.sonuc && t.sonuc.metin, t.sonuc ? (t.sonuc.kod === 'elle' ? 'Elle tamamlandı' : 'Karar metni bu bilgisayarda yok') : ''); } },
        { k: 'borclu', ad: 'Borçlu', d: borclu, h: function(t) { const b = borclu(t); return e('td', null, [e('div', { sinif: 'iki', title: b, metin: b })]); } },
    ];
    const IS_SUTUN = [
        { k: 'dosya', ad: 'Dosya', d: dosyaNo, h: dosyaHucresi },
        { k: 'baslik', ad: 'İş', d: function(x) { return x.baslik || ''; }, h: function(x) { return e('td', null, [e('div', { sinif: 'iki', title: x.baslik, metin: x.baslik || '' })]); } },
        { k: 'durum', ad: 'Durum', d: function(x) { return x.durum_etiket || ''; }, h: function(x) {
            return e('td', null, [chip(x.durum_etiket || '', IS_RENK[x.durum]), x.sonuc_etiketi ? chip(x.sonuc_etiketi, IS_RENK[x.sonuc]) : null]); } },
        { k: 'not', ad: 'Gerekçe / not', d: null, h: function(x, i) { return metinHucresi('i' + i + x.gorev + x.zaman, x.not, 'Not yazılmamış'); } },
        { k: 'zaman', ad: 'Zaman', d: function(x) { return (x.zaman || '').slice(0, 10); }, s: function(x) { const z = x.zaman || ''; return z.slice(6, 10) + z.slice(3, 5) + z.slice(0, 2) + z.slice(11); },
          h: function(x) { return e('td', { stil: 'white-space:nowrap', metin: x.zaman || '' }); } },
        { k: 'borclu', ad: 'Borçlu', d: borclu, h: function(x) { const b = borclu(x); return e('td', null, [e('div', { sinif: 'iki', title: b, metin: b })]); } },
    ];
    const ERT_SUTUN = [
        { k: 'dosya', ad: 'Dosya', d: dosyaNo, h: dosyaHucresi },
        { k: 'baslik', ad: 'İş', d: function(x) { return x.baslik || ''; }, h: function(x) { return e('td', null, [e('div', { sinif: 'iki', title: x.baslik, metin: x.baslik || '' })]); } },
        { k: 'durum', ad: 'Karar', d: function(x) { return x.durum_etiket || ''; }, h: function(x) {
            const r = x.durum === 'kabul' ? '#4f8a57' : x.durum === 'ret' ? '#b84444' : '#b8901f';
            return e('td', null, [chip(x.durum_etiket || '', r), x.karar_veren ? e('div', { sinif: 'alt', metin: x.karar_veren }) : null,
                x.karar_notu ? e('div', { sinif: 'alt', metin: x.karar_notu }) : null]); } },
        { k: 'tarih', ad: 'Son gün', d: null, h: function(x) { return e('td', { stil: 'white-space:nowrap', metin: (x.eski || '') + ' → ' + (x.yeni || '') }); } },
        { k: 'gerekce', ad: 'Gerekçe', d: null, h: function(x, i) { return metinHucresi('e' + i + x.gorev + x.zaman, x.gerekce, 'Gerekçe yazılmamış'); } },
        { k: 'zaman', ad: 'İstenme', d: function(x) { return (x.zaman || '').slice(0, 10); }, s: function(x) { const z = x.zaman || ''; return z.slice(6, 10) + z.slice(3, 5) + z.slice(0, 2) + z.slice(11); },
          h: function(x) { return e('td', { stil: 'white-space:nowrap', metin: x.zaman || '' }); } },
    ];
    const SUTUNLAR = { talep: TALEP_SUTUN, is: IS_SUTUN, ert: ERT_SUTUN };
    const TABLO_ADI = { talep: 'Talepler', is: 'İşler', ert: 'Ertelemeler' };

    // ── Tablo, sütun başlığı süzgeci ve sıralama ──
    function suzgectenGecer(ad, satir) {
        const s = d.suz[ad];
        return SUTUNLAR[ad].every(function(c) { const z = s[c.k]; return !z || !c.d || z.has(c.d(satir)); });
    }
    function tablo(ad, sutunlar, satirlar, hesap) {
        let l = satirlar.map(function(x, i) { return { x: x, i: hesap + ':' + i }; }).filter(function(o) { return suzgectenGecer(ad, o.x); });
        const sr = d.sira[ad];
        if (sr) {
            const c = sutunlar.find(function(c) { return c.k === sr.k; });
            if (c) { const f = c.s || c.d; l = l.slice().sort(function(a, b) { return karsilastir(f(a.x), f(b.x)) * sr.yon; }); }
        }
        const bas = e('tr', null, sutunlar.map(function(c) {
            const suzulu = !!d.suz[ad][c.k], sirali = sr && sr.k === c.k;
            if (!c.d) return e('th', null, [e('button', { type: 'button', stil: 'cursor:default', tabindex: '-1' }, [c.ad])]);
            return e('th', { sinif: suzulu ? 'suzulu' : '' }, [e('button', { type: 'button', title: 'Süz ve sırala', 'aria-haspopup': 'true',
                onclick: function(ev) { suzAc(ad, c, satirlar, ev.currentTarget); } },
                [c.ad, suzulu ? e('span', { sinif: 'ok', metin: '⏷' }) : null, sirali ? e('span', { sinif: 'ok', metin: sr.yon > 0 ? '▲' : '▼' }) : null])]);
        }));
        const govdeSatir = l.length ? l.map(function(o) { return e('tr', null, sutunlar.map(function(c) { return c.h(o.x, o.i); })); })
            : [e('tr', null, [e('td', { colspan: String(sutunlar.length), sinif: 'alt', metin: 'Süzgece uyan satır yok.' })])];
        return e('table', null, [e('thead', null, [bas]), e('tbody', null, govdeSatir)]);
    }
    function tumDegerler(ad, c) {
        const set = new Set();
        ((d.veri && d.veri.kisiler) || []).forEach(function(k) {
            ({ talep: k.talepler, is: k.isler, ert: k.ertelemeler })[ad].forEach(function(x) { set.add(c.d(x)); });
        });
        return Array.from(set).sort(karsilastir);
    }
    function suzKapat() {
        if (d.suzAcik && d.suzAcik.el) d.suzAcik.el.remove();
        d.suzAcik = null;
    }
    function suzAc(ad, c, _satirlar, dugme) {
        if (d.suzAcik && d.suzAcik.tablo === ad && d.suzAcik.k === c.k) { suzKapat(); return; }
        suzKapat();
        const degerler = tumDegerler(ad, c);
        const secili = d.suz[ad][c.k] ? new Set(d.suz[ad][c.k]) : new Set(degerler);
        const kutu = e('div', { sinif: 'r-suz', role: 'dialog', 'aria-label': c.ad + ' süzgeci' });
        const ara = e('input', { type: 'search', placeholder: 'Ara', 'aria-label': 'Değer ara' });
        const liste = e('div', { sinif: 'liste' });
        const uygula = function() {
            if (secili.size === degerler.length) delete d.suz[ad][c.k];
            else d.suz[ad][c.k] = new Set(secili);
            govdeCiz();
        };
        const listeCiz = function() {
            bos(liste);
            const y = trKucuk(ara.value.trim());
            const gorunen = degerler.filter(function(v) { return !y || trKucuk(v).indexOf(y) >= 0; });
            const tum = e('input', { type: 'checkbox' });
            tum.checked = gorunen.every(function(v) { return secili.has(v); });
            tum.indeterminate = !tum.checked && gorunen.some(function(v) { return secili.has(v); });
            tum.addEventListener('change', function() { gorunen.forEach(function(v) { if (tum.checked) secili.add(v); else secili.delete(v); }); uygula(); listeCiz(); });
            liste.appendChild(e('label', null, [tum, e('span', { metin: y ? 'Görünenleri seç' : 'Tümünü seç' })]));
            gorunen.forEach(function(v) {
                const k = e('input', { type: 'checkbox' });
                k.checked = secili.has(v);
                k.addEventListener('change', function() { if (k.checked) secili.add(v); else secili.delete(v); uygula(); listeCiz(); });
                liste.appendChild(e('label', null, [k, e('span', { metin: v || '(boş)' })]));
            });
        };
        ara.addEventListener('input', listeCiz);
        const sirala = function(yon) { d.sira[ad] = { k: c.k, yon: yon }; suzKapat(); govdeCiz(); };
        kutu.appendChild(e('div', { sinif: 'sat' }, [
            e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'A → Z', onclick: function() { sirala(1); } }),
            e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Z → A', onclick: function() { sirala(-1); } }),
            e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Kapat', onclick: suzKapat })]));
        kutu.appendChild(ara);
        kutu.appendChild(liste);
        listeCiz();
        kok.appendChild(kutu);
        const r = dugme.getBoundingClientRect();
        kutu.style.top = Math.min(r.bottom + 4, window.innerHeight - 390) + 'px';
        kutu.style.left = Math.max(8, Math.min(r.left, window.innerWidth - 292)) + 'px';
        d.suzAcik = { tablo: ad, k: c.k, el: kutu };
        ara.focus();
    }
    function etiketlerCiz() {
        const l = [];
        Object.keys(d.suz).forEach(function(ad) {
            Object.keys(d.suz[ad]).forEach(function(k) {
                const c = SUTUNLAR[ad].find(function(x) { return x.k === k; });
                const v = Array.from(d.suz[ad][k]);
                const metin = TABLO_ADI[ad] + ' · ' + c.ad + ': ' + (v.length ? v.slice(0, 3).map(function(x) { return x || '(boş)'; }).join(', ') + (v.length > 3 ? ' +' + (v.length - 3) : '') : 'hiçbiri');
                l.push(e('span', { sinif: 'r-etiket' }, [metin, e('button', { type: 'button', 'aria-label': 'Süzgeci kaldır', title: 'Süzgeci kaldır', metin: '✕',
                    onclick: function() { delete d.suz[ad][k]; govdeCiz(); } })]));
            });
        });
        if (!l.length) return;
        if (l.length > 1) l.push(e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Tümünü temizle', onclick: function() { d.suz = { talep: {}, is: {}, ert: {} }; govdeCiz(); } }));
        govde.appendChild(e('div', { sinif: 'r-etiketler' }, l));
    }

    // ── Eksik metinler: tahmin, onay, sırayla indirme ──
    function eksikListesi(v) {
        const gor = new Set(), l = [];
        (v.eksik || []).forEach(function(x) { const k = x.dosya + ':' + x.evrak; if (!gor.has(k) && x.dosya && x.evrak) { gor.add(k); l.push(x); } });
        // Aynı dosyanın belgeleri art arda: evrak listesi hafızadan kullanılır (dosya başına bir arama).
        return l.sort(function(a, b) { return a.dosya - b.dosya || a.evrak - b.evrak; });
    }
    function tahmin(l) {
        const dosya = new Set(l.map(function(x) { return x.dosya; })).size;
        const istekSayi = dosya * 3 + l.length;
        return { dosya: dosya, istek: istekSayi, dk: Math.max(1, Math.round(istekSayi * ISTEK_SN / 60)) };
    }
    function indirNotu(v) {
        const s = d.indir;
        if (s && s.asama === 'is') {
            govde.appendChild(e('div', { sinif: 'r-not vurgu', role: 'status' }, [
                e('span', { metin: 'Metinler UYAP\'tan alınıyor: ' + s.bitti + ' / ' + s.liste.length + ' belge' + (s.mesaj ? ' · ' + s.mesaj : '') }),
                e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Durdur', onclick: function() { s.iptal = true; s.mesaj = 'Sıradaki belgeden önce duracak…'; govdeCiz(); } })]));
            return;
        }
        if (s && s.asama === 'bitti') {
            govde.appendChild(e('div', { sinif: 'r-not' }, [e('span', { metin: s.ozet }),
                e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Tamam', onclick: function() { d.indir = null; govdeCiz(); } })]));
            return;
        }
        if (v.arsiv) return;
        const l = eksikListesi(v);
        if (!l.length) return;
        const t = tahmin(l);
        if (s && s.asama === 'onay') {
            govde.appendChild(e('div', { sinif: 'r-not vurgu', role: 'alertdialog' }, [
                e('span', { metin: l.length + ' belge, ' + t.dosya + ' dosya: UYAP\'a yaklaşık ' + t.istek + ' istek gider (dosya başına arama, evrak listesi ve hazırlık; belge başına 1). Süre yaklaşık ' + t.dk + ' dakika. İndirilen belge bir daha istenmez.' }),
                e('button', { sinif: 'i-d kucuk ana', type: 'button', metin: 'Başlat', onclick: function() { indirBaslat(l); } }),
                e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Vazgeç', onclick: function() { d.indir = null; govdeCiz(); } })]));
            return;
        }
        govde.appendChild(e('div', { sinif: 'r-not' }, [
            e('span', { metin: l.length + ' talebin ya da kararın metni bu bilgisayarda yok; raporda yalnız adı ve sonucu görünür.' }),
            e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Metinleri UYAP\'tan al', title: 'Önce istek sayısı gösterilir',
                onclick: function() { d.indir = { asama: 'onay' }; govdeCiz(); } })]));
    }
    async function indirBaslat(l) {
        const s = d.indir = { asama: 'is', liste: l, bitti: 0, alinan: 0, hata: 0, mesaj: '', iptal: false };
        govdeCiz();
        for (let i = 0; i < l.length && !s.iptal; i++) {
            const x = l[i];
            const b = dosyaBilgi(x.dosya);
            s.mesaj = (b ? b.dosya_no + ' ' : '') + (x.ne === 'tensip' ? 'karar' : 'talep') + ' belgesi';
            if (d.indir === s) govdeCiz();
            try {
                let t = await gtIstek('/dosya', { dosya: x.dosya, taraf: false, tebligat: false, belge: { evrak_no: x.evrak } });
                if (!t || !t.id) throw new Error('İş başlatılamadı.');
                const id = t.id;
                while (GT_SON.indexOf(t.durum) < 0) {
                    await bekle(1500);
                    if (!kok) { s.iptal = true; break; }
                    t = await gtIstek('/dosya/' + id).catch(function() { return t; });
                    const m = t.captcha ? 'UYAP güvenlik kodu istiyor; İcra sayfasındaki kutudan girin' : '';
                    if (m !== (s.ek || '')) { s.ek = m; s.mesaj = m || s.mesaj; if (d.indir === s) govdeCiz(); }
                }
                const r = t.belge_sonuc;
                if (r && r.durum === 'var') s.alinan++; else s.hata++;
            } catch (x2) {
                s.hata++;
                s.mesaj = x2.message;
            }
            s.bitti = i + 1;
            if (d.indir === s) govdeCiz();
        }
        s.asama = 'bitti';
        s.ozet = s.alinan + ' belge UYAP\'tan alındı' + (s.hata ? ', ' + s.hata + ' belge alınamadı' : '') + (s.iptal && s.bitti < l.length ? ' (durduruldu)' : '') + '.';
        bildir(s.ozet, s.hata ? 'hata' : 'tamam');
        if (kok) yukle();
    }

    // ── PDF ──
    async function pdfIndir() {
        const v = d.veri;
        if (!v) return;
        const dugme = document.getElementById('cu-rapor-pdf');
        if (dugme) dugme.disabled = true;
        try {
            const q = (v.arsiv ? 'gun=' + v.bas : 'bas=' + d.bas + '&son=' + d.son) + (d.personel ? '&personel=' + encodeURIComponent(d.personel) : '') +
                '&kok=' + encodeURIComponent(location.origin);
            const r = await cuFetch(UC + 'gunluk_rapor_pdf?' + q, { cache: 'no-store', credentials: 'same-origin' });
            if (!r.ok) { let m = 'PDF hazırlanamadı (' + r.status + ').'; try { m = (await r.json()).error || m; } catch (x) {} throw new Error(m); }
            const ad = (/filename="([^"]+)"/.exec(r.headers.get('Content-Disposition') || '') || [])[1] || 'Gunluk_Is_Raporu.pdf';
            const url = URL.createObjectURL(await r.blob());
            const a = e('a', { href: url, download: ad, 'data-uyap-internal': '1', stil: 'display:none' });
            document.body.appendChild(a); a.click(); a.remove();
            setTimeout(function() { URL.revokeObjectURL(url); }, 30000);
            bildir('PDF indirildi: ' + ad, 'tamam');
        } catch (x) { bildir(x.message, 'hata'); }
        if (dugme) dugme.disabled = false;
    }

    // ── Dosya penceresi ve UYAP kartı ──
    function dosyaPenceresi(id) {
        if (!window.__cuDosyaPenceresi) { bildir('Dosya penceresi bu sayfadan açılamıyor.', 'hata'); return; }
        window.__cuDosyaPenceresi(id);
    }
    async function uyaptaAc(kart) {
        if (!window.__uyapTazeKart || !window.__uyapKartiAcDogrudan) { bildir('Dosya kartı bu sayfadan açılamıyor.'); return; }
        if (!document.getElementById('searchId')) {
            history.pushState({}, '', '/');
            window.dispatchEvent(new PopStateEvent('popstate', { state: {} }));
            const bas = Date.now();
            while (!document.getElementById('searchId') && Date.now() - bas < 8000) await bekle(150);
            if (!document.getElementById('searchId')) { bildir('UYAP ana sayfası açılamadı.'); return; }
        }
        bildir('Dosya UYAP\'ta aranıyor…');
        const t = await window.__uyapTazeKart(kart).catch(function() { return null; });
        if (!t || !t.dosyaId) { bildir('Dosya UYAP\'ta bulunamadı: ' + (kart.birimAdi || '') + ' ' + (kart.dosyaNo || '')); return; }
        if (window.__uyapDosyaAnahtari) buradanAcilan.add(window.__uyapDosyaAnahtari(t));
        if (!window.__uyapKartiAcDogrudan(t)) bildir('Dosya kartı açılamadı (UYAP sayfası değişmiş olabilir).');
    }

    // PDF'teki bağlantı: adres `#cu-dosya=<id>` ile açılır. Giriş ekranından geçerken kaybolmasın diye önce saklanır;
    // dosya penceresi hazır olunca açılır ve adres temizlenir.
    // Bağlantı önce bu tarayıcıda açık başka bir Çoklu UYAP sekmesine sorulur (aşağıda `dosyaKanali`): oradaysa dosya
    // orada açılır, bu sekme açmaz. (cokluuyap.com'da bu soruyu üst sayfa, webapp/index.html sorar; orada UYAP
    // iframe'dedir ve adresteki işaret buraya hiç gelmez.)
    async function bagliDosyayiAl() {
        const m = /^#cu-dosya=(\d{1,15})$/.exec(location.hash || '');
        if (!m) return;
        try { history.replaceState(history.state, '', location.pathname + location.search); } catch (x) {}
        if (await acikSekmeyeGonder(Number(m[1]))) {
            bildir('Dosya, bu tarayıcıda açık olan Çoklu UYAP sekmesinde açıldı; o sekmeye geçebilirsiniz.', 'tamam');
            return;
        }
        try { sessionStorage.setItem(BAG_ANAHTAR, m[1]); } catch (x) {}
        bagliDosyayiAc(600);
    }
    function uyapHazir() { return !!(window.__cuDosyaPenceresi && document.getElementById('av-sidebar-wrapper')); }
    function bagliDosyayiAc(n) {
        let id = null;
        try { id = sessionStorage.getItem(BAG_ANAHTAR); } catch (x) {}
        if (!id) return;
        if (uyapHazir()) {
            try { sessionStorage.removeItem(BAG_ANAHTAR); } catch (x) {}
            window.__cuDosyaPenceresi(Number(id));
            return;
        }
        if (n > 0) setTimeout(function() { bagliDosyayiAc(n - 1); }, 500);
    }

    // ── Sekmeler arası dosya açma (BroadcastChannel "cokluuyap-dosya-ac", aynı origin) ──
    // İstek: {tur: 'rapor-dosya', dosya: <büro dosya kimliği>, id, kaynak} → hazır sekme {tur: 'alindi', id} der ve dosya
    // penceresini açar. Eski İş Takip sayfasının (webapp/is_listesi/zs.js) {tur: 'ac', dosya: <UYAP kartı>} isteği de
    // karşılanır (UYAP dosya kartı açılır). Birden çok sekme açıksa yalnız biri açar: localStorage'a ilk yazan değil
    // son yazan kazanır, kısa beklemeden sonra kayıt kendisininse açar.
    const SEKME = Math.random().toString(36).slice(2);
    const KANAL = 'cokluuyap-dosya-ac', KILIT = 'cuDosyaAcKilit';
    function acikSekmeyeGonder(dosya) {
        return new Promise(function(sonuc) {
            let k;
            try { k = new BroadcastChannel(KANAL); } catch (x) { sonuc(false); return; }
            const id = Math.random().toString(36).slice(2);
            const bitir = function(v) { clearTimeout(zaman); try { k.close(); } catch (x) {} sonuc(v); };
            const zaman = setTimeout(function() { bitir(false); }, 1200);
            k.onmessage = function(ev) { if (ev.data && ev.data.tur === 'alindi' && ev.data.id === id) bitir(true); };
            k.postMessage({ tur: 'rapor-dosya', dosya: dosya, id: id, kaynak: SEKME });
        });
    }
    function sahiplen(id, fn) {
        const benim = id + ':' + SEKME;
        try {
            const var0 = localStorage.getItem(KILIT) || '';
            if (var0.indexOf(id + ':') === 0) return;
            localStorage.setItem(KILIT, benim);
        } catch (x) { fn(); return; }
        setTimeout(function() {
            let v = null;
            try { v = localStorage.getItem(KILIT); } catch (x) {}
            if (v === benim) fn();
        }, 80 + Math.random() * 80);
    }
    // Dosyanın açıldığı sekme kendini belli eder: sekme başlığı birkaç saniye "Dosya açıldı" olur (tarayıcı bir sekmenin
    // kendini öne getirmesine izin vermez; kullanıcı sekmeye kendisi geçer).
    function sekmeyiIsaretle() {
        let ust = document;
        try { ust = window.top.document; } catch (x) {}
        const eski = ust.title;
        if (/^📂 /.test(eski)) return;
        ust.title = '📂 Dosya açıldı · ' + eski;
        const geri = function() { if (ust.title.indexOf('📂 ') === 0) ust.title = eski; };
        setTimeout(geri, 15000);
        try { (ust.defaultView || window).addEventListener('focus', function() { setTimeout(geri, 1500); }, { once: true }); } catch (x) {}
    }
    (function dosyaKanali() {
        let k;
        try { k = new BroadcastChannel(KANAL); } catch (x) { return; }
        k.onmessage = function(ev) {
            const m = ev.data || {};
            if (!m.id || m.kaynak === SEKME) return;
            if (m.tur === 'rapor-dosya' && Number(m.dosya) > 0) {
                if (!uyapHazir()) return;
                sahiplen(m.id, function() {
                    k.postMessage({ tur: 'alindi', id: m.id });
                    window.__cuDosyaPenceresi(Number(m.dosya));
                    sekmeyiIsaretle();
                });
            } else if (m.tur === 'ac' && m.dosya && typeof m.dosya === 'object') {
                if (!window.__uyapTazeKart || !document.getElementById('av-sidebar-wrapper')) return;
                sahiplen(m.id, function() {
                    k.postMessage({ tur: 'alindi', id: m.id });
                    uyaptaAc(m.dosya);
                    sekmeyiIsaretle();
                });
            }
        };
    })();

    // ── Bağlantılar ──
    document.addEventListener('click', function(ev) {
        if (d.suzAcik && !ev.target.closest('.r-suz') && !ev.target.closest('#cu-rapor th')) suzKapat();
        if (gorunum !== 'acik') return;
        const a = ev.target.closest && ev.target.closest('#av-sidebar-wrapper a, #av-sidebar-wrapper button.sideLink');
        if (a && !a.closest('#cu-menu-rapor') && !a.closest('.fav-menu-icon')) kucult();
    }, true);
    document.addEventListener('keydown', function(ev) { if (ev.key === 'Escape' && d.suzAcik) suzKapat(); });
    function kartDinle() {
        if (!window.__cuKartKapaninca) return false;
        window.__cuKartKapaninca(function(anahtar) {
            if (!buradanAcilan.has(anahtar)) return;
            buradanAcilan.delete(anahtar);
            if (gorunum === 'kucuk') ac(false);
        });
        return true;
    }
    if (!kartDinle()) setTimeout(kartDinle, 1000);
    window.addEventListener('resize', function() { yerlestir(); suzKapat(); });
    window.addEventListener('hashchange', function() { bagliDosyayiAl(); });
    setInterval(function() { menuGirisi(); yerlestir(); gorevGuncelle(false); }, 700);
    menuGirisi();
    bagliDosyayiAl();
    setTimeout(function() { bagliDosyayiAc(600); }, 800);
    try {
        const v = sessionStorage.getItem(ACIK_ANAHTAR);
        if (v === '1') setTimeout(function() { ac(false); }, 300);
        else if (v === 'k') { gorunum = 'kucuk'; setTimeout(function() { gorevGuncelle(true); }, 300); }
    } catch (x) {}
    window.__cuRaporAc = function() { ac(true); };
})();
