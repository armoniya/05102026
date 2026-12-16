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
// • 12.12.2026: açılan takipler (o kişinin oturumuyla harcı ödenenler), görüşmeler (iletişim notları), onaya
//   sunulanlar (işler, belgeler, onay isteyen ertelemeler), İş Listesi'nde tamamlananlar, programdaki UYAP işleri ve elle
//   yazılan iş kayıtları ("İş kaydı ekle"); her dosya satırında taraflar. Bölümler katlanır. "PDF indir…" önce hangi
//   bölümlerin yazılacağını sorar (seçim bu tarayıcıda hatırlanır). PDF bağlantıları cokluuyap.com'a gider.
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
    const ONAY_RENK = { onaylandi: '#4f8a57', bekliyor: '#b8901f', geri: '#b84444', reddedildi: '#b84444', geri_cekildi: '#8a877e', iptal: '#8a877e' };
    const UYAP_RENK = { bitti: '#4f8a57', iptal: '#8a877e', hata: '#b84444', calisiyor: '#3f7fa3' };
    // Ekrandaki tablolar (sırası ekrandaki sıradır) ve adları.
    const TABLOLAR = ['takip', 'talep', 'gor', 'onay', 'tamam', 'uyap', 'elle', 'ert', 'iptal'];
    const TABLO_ADI = { takip: 'Açılan takipler', talep: 'Talepler', gor: 'Görüşmeler', onay: 'Onaya sunulanlar', tamam: 'Tamamlanan işler',
                        uyap: 'Programdaki UYAP işleri', elle: 'Elle yazılan iş kayıtları', ert: 'Ertelenen işler', iptal: 'İptal edilen işler',
                        sgor: 'Aranan dosyalar', sver: 'Verilen işler', ssor: 'Sorularım' };
    // Sade rapor (15.12.2026): üç tablo. Patronun isteği: "1) Kaç dosya aradın 2) Benim taleplerim, yapıldı yapılmadı
    // 3) Senin taleplerin (sorular), yapıldı yapılmadı … Dosya alacaklısı borçlusu yazman gerekiyor."
    const SADE_TABLOLAR = ['sgor', 'sver', 'ssor'];
    const SADE_ANAHTAR = 'cuRaporSade';
    const ISTEYEN_ANAHTAR = 'cuRaporIsteyen';
    // PDF'te seçilebilen bölümler (src/gunluk_rapor.rs BOLUMLER ile aynı anahtarlar).
    const PDF_BOLUM = [['ozet', 'Özet'], ['takip', 'Açılan takipler'], ['talep', 'Talepler'], ['talep_metin', 'Talep ve karar metinleri', 'talep'],
                       ['gorusme', 'Görüşmeler'], ['onay', 'Onaya sunulanlar'], ['tamam', 'Tamamlanan işler'], ['uyap', 'Programdaki UYAP işleri'],
                       ['elle', 'Elle yazılan iş kayıtları'], ['ertele', 'Ertelenen işler'], ['iptal', 'İptal edilen işler']];
    const PDF_ANAHTAR = 'cuRaporPdfBolumleri';
    function bosSuz() { const o = {}; TABLOLAR.concat(SADE_TABLOLAR).forEach(function(t) { o[t] = {}; }); return o; }
    function bosSira() { const o = {}; TABLOLAR.concat(SADE_TABLOLAR).forEach(function(t) { o[t] = null; }); return o; }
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
        suz: bosSuz(),                               // tablo → sütun → Set (yoksa süzgeç yok)
        sira: bosSira(),                             // tablo → { k, yon }
        acikMetin: new Set(),                        // açılmış uzun metin hücreleri
        indir: null,                                 // eksik metin indirme: { asama: 'onay' | 'is' | 'bitti', ... }
        suzAcik: null,                               // açık süzgeç ya da PDF kutusu { tablo, k, el }
        kapali: new Set(),                           // katlanmış bölümler (tablo adı)
        elle: null,                                  // "İş kaydı ekle" formu: { gun, saat, dosya, metin, ara, sonuclar, kaydediliyor }
        sade: (function() { try { return localStorage.getItem(SADE_ANAHTAR) !== '0'; } catch (x) { return true; } })(), // sade / ayrıntılı görünüm
        verilen: null,                               // "Verilen iş ekle" formu: { baslik, isteyen, son, dosya, ara, sonuclar, kaydediliyor }
        kisiListesi: null,                           // İş Listesi kişileri (verilen iş formu için; ilk açılışta okunur)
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
            // PDF öncesi düzenleme ekranı (12.12.2026)
            '#cu-rapor .r-duzen-ust{position:sticky;top:0;z-index:2;background:var(--i-yuzey);border:1px solid var(--i-vurgu);border-radius:12px;padding:10px 13px;margin-bottom:12px;display:grid;gap:8px;font-size:13px}',
            '#cu-rapor .r-duzen-ust .sat{display:flex;gap:8px 14px;align-items:center;flex-wrap:wrap}',
            '#cu-rapor .r-duzen-ust label{display:inline-flex;gap:5px;align-items:center;white-space:nowrap}',
            '#cu-rapor .r-duzen-ust label.alt{color:var(--i-soluk)}',
            '#cu-rapor .r-duzen-ust .say{color:var(--i-soluk)}',
            '#cu-rapor .r-duzen td textarea{width:100%;min-height:44px;resize:vertical;font:inherit;font-size:12.5px;padding:5px 7px;border:1px solid var(--i-kenar);border-radius:8px;background:var(--i-zemin,transparent);color:inherit;box-sizing:border-box}',
            '#cu-rapor .r-duzen td textarea.degisti{border-color:var(--i-vurgu)}',
            '#cu-rapor .r-duzen td .etk{font-size:11.5px;color:var(--i-soluk);margin:4px 0 2px}',
            '#cu-rapor .r-duzen tr.cikti td{opacity:.45}',
            '#cu-rapor .r-duzen tr.cikti td.islem{opacity:1}',
            '#cu-rapor .r-duzen tr.cikti td .ne{text-decoration:line-through}',
            '#cu-rapor .r-duzen td.islem{width:1%;white-space:nowrap}',
            '#cu-rapor .r-duzen{table-layout:fixed}',
            '#cu-rapor .r-duzen th.dosya{width:150px}',
            '#cu-rapor .r-duzen th.ne{width:30%}',
            '#cu-rapor .r-duzen th.ne.genis{width:auto}',
            '#cu-rapor .r-duzen th.islem{width:92px}',
            '#cu-rapor div.r-bolum .say{margin-left:6px}',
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
            // Katlanır bölüm başlığı (animasyonsuz; sık kullanılır).
            '#cu-rapor button.r-bolum{all:unset;display:flex;gap:6px;align-items:center;cursor:pointer;font-size:11.5px;letter-spacing:.04em;color:var(--i-silik);text-transform:uppercase;margin:12px 0 6px;font-weight:600}',
            '#cu-rapor button.r-bolum:focus-visible{outline:2px solid var(--i-vurgu);outline-offset:2px;border-radius:4px}',
            '#cu-rapor button.r-bolum .say{font-weight:500;letter-spacing:0;text-transform:none}',
            '#cu-rapor td .satir{display:-webkit-box;-webkit-line-clamp:2;-webkit-box-orient:vertical;overflow:hidden}',
            '#cu-rapor td.taraf{min-width:170px;max-width:280px}',
            // "İş kaydı ekle" formu: sayfanın içinde, tablonun üstünde (ayrı pencere yok).
            '#cu-rapor .r-form{background:var(--i-yuzey);border:1px solid var(--i-vurgu);border-radius:12px;padding:10px 13px;margin-bottom:12px;display:flex;flex-direction:column;gap:8px}',
            '#cu-rapor .r-form .sat{display:flex;gap:8px;flex-wrap:wrap;align-items:center}',
            '#cu-rapor .r-form label{color:var(--i-soluk);font-size:12.5px;display:inline-flex;gap:6px;align-items:center}',
            '#cu-rapor .r-form textarea{background:var(--i-yuzey);border:1px solid var(--i-kenar);border-radius:9px;padding:7px 9px;min-height:58px;resize:vertical;width:100%;font:inherit;color:inherit}',
            '#cu-rapor .r-form .ara{position:relative;flex:1;min-width:240px}',
            '#cu-rapor .r-form .ara input{width:100%}',
            '#cu-rapor .r-form .sonuc{position:absolute;left:0;right:0;top:calc(100% + 4px);z-index:5;background:var(--i-yuzey);border:1px solid var(--i-kenar);border-radius:10px;box-shadow:0 10px 28px rgba(0,0,0,.16);max-height:240px;overflow:auto}',
            '#cu-rapor .r-form .sonuc button{all:unset;display:block;box-sizing:border-box;width:100%;padding:6px 10px;cursor:pointer;font-size:13px;border-top:1px solid var(--i-kenar)}',
            '#cu-rapor .r-form .sonuc button:first-child{border-top:0}',
            // Sade rapor (15.12.2026)
            '#cu-rapor .r-gorunum{display:inline-flex;gap:4px}',
            '#cu-rapor .r-kart.uyari{border-color:color-mix(in srgb,#b84444 45%,var(--i-kenar))}',
            '#cu-rapor .r-kart.uyari b{color:color-mix(in srgb,#b84444 85%,var(--i-yazi))}',
            '#cu-rapor button.r-bolum.sade{font-size:13.5px;letter-spacing:0;text-transform:none;color:var(--i-yazi);margin:14px 0 6px}',
            '#cu-rapor .r-bos{color:var(--i-soluk);font-size:13px;padding:2px 2px 6px}',
            '#cu-rapor td.sdosya{min-width:210px;max-width:320px}',
            '#cu-rapor td.sdosya b{font-weight:600}',
            '#cu-rapor td.sdosya .eylem{display:flex;gap:4px;flex-wrap:wrap;margin-top:4px}',
            '#cu-rapor .r-form .sonuc button:focus-visible{outline:2px solid var(--i-vurgu);outline-offset:-2px}',
            '@media (hover:hover) and (pointer:fine){#cu-rapor .r-form .sonuc button:hover{background:var(--i-vurgu-zemin)}}',
            '#cu-rapor .r-pdf label.alt{padding-left:22px}',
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
                e('a', { href: '#', title: 'Açılan takipler, talepler, görüşmeler, onaya sunulanlar ve yapılan işler; PDF olarak da indirilir',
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
            e('h1', { metin: d.sade ? 'Günlük Rapor' : 'Günlük İş Raporu' }), e('div', { sinif: 'r-durum', id: 'cu-rapor-durum' }), e('div', { sinif: 'r-bosluk' }),
            e('div', { sinif: 'r-gorunum', role: 'group', 'aria-label': 'Rapor görünümü' }, [
                e('button', { sinif: 'i-d kucuk' + (d.sade ? ' sec' : ''), type: 'button', metin: 'Sade', 'aria-pressed': d.sade ? 'true' : 'false',
                    title: 'Aranan dosyalar, verilen işler (yapıldı / yapılmadı) ve sorular; her satırda alacaklı ve borçlu', onclick: function() { gorunumSec(true); } }),
                e('button', { sinif: 'i-d kucuk' + (d.sade ? '' : ' sec'), type: 'button', metin: 'Ayrıntılı', 'aria-pressed': d.sade ? 'false' : 'true',
                    title: 'Talepler, takipler, UYAP işleri ve bütün bölümler', onclick: function() { gorunumSec(false); } })]),
            d.sade ? e('button', { sinif: 'i-d', id: 'cu-rapor-verilen', metin: 'Verilen iş ekle', title: 'Size sözlü ya da notla verilen bir işi yazın; yapılana kadar her gün raporda görünür', onclick: verilenAc })
                : e('button', { sinif: 'i-d', id: 'cu-rapor-elle', metin: 'İş kaydı ekle', title: 'Programın kendiliğinden yazmadığı bir işi rapora ekleyin (en çok 7 gün geriye)', onclick: elleAc }),
            d.sade ? e('button', { sinif: 'i-d ana', id: 'cu-rapor-pdf', metin: 'PDF indir', title: 'Sade raporun PDF\'i (aranan dosyalar, verilen işler, sorular)', onclick: sadePdfIndir })
                : e('button', { sinif: 'i-d ana', id: 'cu-rapor-pdf', metin: 'PDF indir…', title: 'Önce PDF\'i düzenlersiniz: bölümleri seçer, satır çıkarır, metinleri düzeltirsiniz. PDF\'teki dosya numaraları cokluuyap.com\'da dosya penceresini açar.', onclick: pdfDuzenAc }),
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
        // İş kaydı canlı rapora yazılır; arşiv o günün saklanmış hâlidir.
        const ed = document.getElementById('cu-rapor-elle');
        if (ed) { ed.disabled = !!d.arsivGun || !v; ed.title = d.arsivGun ? 'Arşivdeki rapora kayıt eklenmez; canlı rapora geçin.' : 'Programın kendiliğinden yazmadığı bir işi rapora ekleyin (en çok 7 gün geriye)'; }
        const vd = document.getElementById('cu-rapor-verilen');
        if (vd) { vd.disabled = !!d.arsivGun; if (d.arsivGun) vd.title = 'Arşivdeki rapora iş eklenmez; canlı rapora geçin.'; }
    }

    async function yukle() {
        d.yukleniyor = true; d.hata = ''; d.duzen = null; suzKapat();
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
        if (d.duzen) { duzenCiz(); govde.scrollTop = yer; return; }
        if (d.sade) { sadeCiz(v); govde.scrollTop = yer; return; }
        const o = v.ozet || {};
        const kart = function(n, ad, ipucu, hep) {
            if (!n && !hep) return null;
            return e('div', { sinif: 'r-kart', title: ipucu || '' }, [e('b', { metin: String(n || 0) }), e('span', { metin: ad })]);
        };
        // Sıfır olan kart gösterilmez (talep ve tamamlanan iş her zaman: günün ana sayıları).
        govde.appendChild(e('div', { sinif: 'r-kartlar' }, [
            kart(o.takip, 'Açılan takip', 'Harcı bu kişinin oturumuyla ödenen takipler; kimin açtığı bilinmeyenler UYAP açılış tarihinden'),
            kart(o.gonderilen, 'Gönderilen talep', 'Aralıkta UYAP\'a gönderilen talepler', true),
            kart(o.sonuclanan, 'Sonuçlanan talep', 'Kabul ' + (o.kabul || 0) + ', ret ' + (o.ret || 0) + ', kısmen kabul ' + (o.kismen || 0) + ', elle tamamlanan ' + (o.elle || 0), true),
            kart(o.gorusme, 'Görüşme', 'Telefon, yüz yüze, e-posta ve WhatsApp görüşmeleri (iletişim notları)'),
            kart(o.onaya, 'Onaya sunulan', 'Onaylanan ' + (o.onaylanan || 0) + ', bekleyen ' + (o.onay_bekleyen || 0)),
            kart(o.tamamlanan, 'Tamamlanan iş', 'Olumlu ' + (o.olumlu || 0) + ', olumsuz ' + (o.olumsuz || 0), true),
            kart(o.uyap_is, 'UYAP işi', 'Programda başlatılan UYAP işleri (UYAP\'tan alma, sorgu, gönderim)'),
            kart(o.elle_kayit, 'İş kaydı', 'Elle yazılan iş kayıtları'),
            kart(o.ertelenen, 'Ertelenen iş'),
            kart(o.iptal, 'İptal edilen iş'),
        ]));
        if (d.elle) elleFormu();
        indirNotu(v);
        etiketlerCiz();
        const kisiler = v.kisiler || [];
        if (!kisiler.length) { govde.appendChild(e('div', { sinif: 'r-bilgi', metin: 'Bu aralıkta rapora girecek iş yok.' })); return; }
        kisiler.forEach(function(k) {
            const ko = k.ozet || {};
            const parca = [[ko.takip, ' takip açıldı'], [ko.gonderilen, ' talep gönderildi'], [ko.sonuclanan, ' sonuçlandı'], [ko.gorusme, ' görüşme'],
                [ko.onaya, ' onaya sunuldu'], [ko.tamamlanan, ' iş tamamlandı'], [ko.uyap_is, ' UYAP işi'], [ko.elle_kayit, ' iş kaydı'], [ko.ertelenen, ' ertelendi']]
                .filter(function(p) { return p[0]; }).map(function(p) { return p[0] + p[1]; });
            govde.appendChild(e('div', { sinif: 'r-kisi' }, [e('h2', { metin: k.ad }), e('span', { metin: parca.join(' · ') })]));
            const b = bolumVerisi(k);
            TABLOLAR.forEach(function(ad) {
                if (!b[ad].length) return;
                const kapali = d.kapali.has(ad);
                govde.appendChild(e('button', { sinif: 'r-bolum', type: 'button', 'aria-expanded': kapali ? 'false' : 'true',
                    title: kapali ? 'Bölümü aç (bütün kişilerde)' : 'Bölümü kapat (bütün kişilerde)',
                    onclick: function() { if (d.kapali.has(ad)) d.kapali.delete(ad); else d.kapali.add(ad); suzKapat(); govdeCiz(); } },
                    [e('span', { metin: kapali ? '▸' : '▾' }), TABLO_ADI[ad], e('span', { sinif: 'say', metin: '(' + b[ad].length + ')' })]));
                if (!kapali) govde.appendChild(tablo(ad, SUTUNLAR[ad], b[ad], k.hesap));
            });
        });
        govde.scrollTop = yer;
    }
    // Kişinin bölümleri. Eski arşivlerde onaya gönderilen işler `isler`in içindedir (durum "onayda").
    function bolumVerisi(k) {
        const isler = k.isler || [];
        return {
            takip: k.takipler || [], talep: k.talepler || [], gor: k.gorusmeler || [],
            onay: k.onaylar || isler.filter(function(i) { return i.durum === 'onayda'; }).map(function(i) {
                return Object.assign({}, i, { tur_etiket: 'İş', sonuc: '', sonuc_etiket: 'Onaya gönderildi' }); }),
            tamam: isler.filter(function(i) { return i.durum === 'tamamlandi'; }),
            uyap: k.uyap_isleri || [], elle: k.elle || [], ert: k.ertelemeler || [],
            iptal: isler.filter(function(i) { return i.durum === 'iptal'; }),
            sgor: sadeAramalar(k), sver: k.verilen_isler || [], ssor: sadeSorular(k),
        };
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
    // Dosya tarafları (12.12.2026, kullanıcı: "dosya tarafları da raporda görüntülensin"): alacaklı ve borçlu; dosya büroda
    // değilse satırın kendi taraf metni (açılan takipte UYAP listesindeki taraflar).
    function taraflar(x) {
        const b = dosyaBilgi(x.dosya);
        const l = [];
        if (b && b.alacakli) l.push(['Alacaklı', b.alacakli]);
        if (b && b.borclu) l.push(['Borçlu', b.borclu]);
        if (!l.length && (x.taraflar || x.taraf)) l.push(['', x.taraflar || x.taraf]);
        return l;
    }
    function tarafMetni(x) { return taraflar(x).map(function(t) { return (t[0] ? t[0] + ': ' : '') + t[1]; }).join(' · '); }
    function tarafHucresi(x) {
        const l = taraflar(x);
        if (!l.length) return e('td', { sinif: 'taraf' }, [e('span', { sinif: 'alt', metin: '' })]);
        return e('td', { sinif: 'taraf' }, l.map(function(t) {
            const m = (t[0] ? t[0] + ': ' : '') + t[1];
            return e('div', { sinif: 'satir', title: m }, [t[0] ? e('span', { sinif: 'alt', metin: t[0] + ': ' }) : null, t[1]]);
        }));
    }
    function zamanSirasi(x) { const z = x.zaman || ''; return z.slice(6, 10) + z.slice(3, 5) + z.slice(0, 2) + z.slice(11); }
    function tl(t) { return t == null ? '' : Number(t).toLocaleString('tr-TR', { minimumFractionDigits: 2, maximumFractionDigits: 2 }) + ' TL'; }
    const ZAMAN = { k: 'zaman', ad: 'Zaman', d: function(x) { return (x.zaman || '').slice(0, 10); }, s: zamanSirasi,
                    h: function(x) { return e('td', { stil: 'white-space:nowrap', metin: x.zaman || '' }); } };
    const TARAF = { k: 'taraf', ad: 'Taraflar', d: tarafMetni, h: tarafHucresi };
    const DOSYA = { k: 'dosya', ad: 'Dosya', d: dosyaNo, h: dosyaHucresi };
    // Dosyanın vekil avukatlarımız (çok avukatlı oturum, 14.12.2026): sunucu `dosyalar`a yazar (yalnız birden çok avukat
    // varken `avukat` adları dolu; sütun da yalnız o zaman görünür). Yetkisiz avukatların dosyaları rapora hiç girmez.
    function avukatMetni(x) { const b = dosyaBilgi(x.dosya); return (b && b.avukat) || ''; }
    const AVUKAT = { k: 'avukat', ad: 'Avukat', avukat: true, d: function(x) { return avukatMetni(x) || '(avukatı bilinmiyor)'; },
        h: function(x) {
            const b = dosyaBilgi(x.dosya);
            const l = (b && b.avukatlar) || [];
            if (!l.length) return e('td', { sinif: 'alt', metin: '—' });
            return e('td', { stil: 'white-space:nowrap', title: avukatMetni(x) }, l.map(function(a) {
                const r = window.CU && window.CU.avukat ? window.CU.avukat.rozet(a) : e('span', { metin: a.kisa || '' });
                r.style.marginRight = '3px';
                return r;
            }));
        } };
    function raporCoklu() {
        const ds = (d.veri && d.veri.dosyalar) || {};
        return Object.keys(ds).some(function(k) { return !!(ds[k] && ds[k].avukat); });
    }

    // Sütunlar: ad, d (süzgeç / sıra değeri), h (hücre). Karar verdiren sütunlar solda, Taraflar sonda (DESIGN.md).
    const TAKIP_SUTUN = [
        DOSYA, AVUKAT,
        Object.assign({}, ZAMAN, { ad: 'Harç ödendi' }),
        { k: 'harc', ad: 'Ödenen harç', d: null, h: function(x) { return e('td', { stil: 'white-space:nowrap', metin: x.harc == null && x.kaynak === 'uyap_acilis' ? 'Bilinmiyor' : tl(x.harc) }); } },
        { k: 'buro', ad: 'Büroda', d: function(x) { return x.dosya ? 'Büroda' : 'Büroya alınmadı'; }, h: function(x) {
            return e('td', null, [chip(x.dosya ? 'Büroda' : 'Büroya alınmadı', x.dosya ? '#4f8a57' : '#8a877e')]); } },
        TARAF,
    ];
    const TALEP_SUTUN = [
        DOSYA, AVUKAT,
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
        TARAF,
    ];
    function gorusmeMetni(x) {
        let m = x.metin || '';
        if (x.odeme) m += '\nÖdeme sözü: ' + (x.odeme.tarih || '') + (x.odeme.tutar != null ? ' · ' + tl(x.odeme.tutar) : '');
        if (x.is) m += '\nAçılan iş: ' + x.is;
        return m;
    }
    const GOR_SUTUN = [
        DOSYA, AVUKAT,
        { k: 'sekil', ad: 'Görüşme', d: function(x) { return x.sekil_etiket || ''; }, h: function(x) {
            return e('td', null, [chip(x.sekil_etiket || '', '#3f7fa3'), x.gorusulen ? e('div', { sinif: 'iki', title: x.gorusulen, metin: x.gorusulen }) : null,
                x.telefon ? e('div', { sinif: 'alt', stil: 'white-space:nowrap', metin: x.telefon }) : null]); } },
        { k: 'not', ad: 'Görüşme notu', d: null, h: function(x, i) { return metinHucresi('g' + i, gorusmeMetni(x), ''); } },
        ZAMAN,
        TARAF,
    ];
    function onayNe(x) { return x.belgeler ? x.belgeler : (x.baslik || ''); }
    // Soru sorarak onaya sunulan iş (12.12.2026; is_soru.rs): not + sorular ve yanıtlar tek metinde.
    function onayMetni(x) {
        let m = x.not || '';
        (x.sorular || []).forEach(function(q, i) {
            m += (m ? '\n\n' : '') + (i + 1) + '. ' + q.soru + '\nYanıt: ' + (q.cevap ? q.cevap + ' (' + [q.cevaplayan, q.zaman].filter(Boolean).join(', ') + ')' : '(bekliyor)');
        });
        return m;
    }
    const ONAY_SUTUN = [
        DOSYA, AVUKAT,
        { k: 'ne', ad: 'Onaya sunulan', d: function(x) { return x.tur_etiket || ''; }, h: function(x) {
            const sorular = x.sorular || [];
            const yanitli = sorular.filter(function(q) { return q.cevap; }).length;
            return e('td', null, [chip(x.tur_etiket || 'İş', '#7a5fb0'), x.devreden ? chip('Önceki günden', '#8a6d1f') : null,
                e('div', { sinif: 'iki', title: onayNe(x), metin: onayNe(x) }),
                x.onaylayici ? e('div', { sinif: 'alt', metin: 'Onaylayıcı: ' + x.onaylayici }) : null,
                sorular.length ? e('div', { sinif: 'alt', metin: yanitli + '/' + sorular.length + ' soru yanıtlandı' }) : null,
                sorular.length && x.gorev && window.__cuIsGoster ? e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'İşi aç', title: 'İş Listesi\'nde aç (yanıtlar orada yazılır)',
                    onclick: function() { window.__cuIsGoster(x.gorev); } }) : null]); } },
        { k: 'sonuc', ad: 'Sonuç', d: function(x) { return x.sonuc_etiket || ''; }, h: function(x) {
            return e('td', null, [chip(x.sonuc_etiket || '', ONAY_RENK[x.sonuc] || '#7a5fb0'),
                x.karar_veren ? e('div', { sinif: 'alt', metin: x.karar_veren + (x.karar_zamani ? ' · ' + x.karar_zamani : '') }) : null,
                x.karar_notu ? e('div', { sinif: 'alt iki', title: x.karar_notu, metin: x.karar_notu }) : null]); } },
        { k: 'not', ad: 'Not / sorular', d: null, h: function(x, i) { return metinHucresi('o' + i + x.gorev + x.zaman, onayMetni(x), 'Not yazılmamış'); } },
        ZAMAN,
        TARAF,
    ];
    const IS_SUTUN = [
        DOSYA, AVUKAT,
        { k: 'baslik', ad: 'İş', d: function(x) { return x.baslik || ''; }, h: function(x) { return e('td', null, [e('div', { sinif: 'iki', title: x.baslik, metin: x.baslik || '' })]); } },
        { k: 'durum', ad: 'Sonuç', d: function(x) { return x.sonuc_etiketi || x.durum_etiket || ''; }, h: function(x) {
            return e('td', null, [chip(x.durum_etiket || '', IS_RENK[x.durum]), x.sonuc_etiketi ? chip(x.sonuc_etiketi, IS_RENK[x.sonuc]) : null]); } },
        { k: 'not', ad: 'Gerekçe / not', d: null, h: function(x, i) { return metinHucresi('i' + i + x.gorev + x.zaman, x.not, 'Not yazılmamış'); } },
        ZAMAN,
        TARAF,
    ];
    function uyapKapsam(x) { return (x.kapsam || '') + (x.dosya_sayisi > 1 && (x.kapsam || '').indexOf(String(x.dosya_sayisi)) < 0 ? (x.kapsam ? ' · ' : '') + x.dosya_sayisi + ' dosya' : ''); }
    const UYAP_SUTUN = [
        ZAMAN,
        { k: 'ad', ad: 'İş', d: function(x) { return x.ad || ''; }, h: function(x) { return e('td', null, [e('div', { sinif: 'iki', title: x.ad, metin: x.ad || '' })]); } },
        { k: 'kapsam', ad: 'Kapsam', d: function(x) { return x.dosya ? dosyaNo(x) : uyapKapsam(x); }, h: function(x) {
            return x.dosya ? dosyaHucresi(x) : e('td', null, [e('div', { sinif: 'iki', title: uyapKapsam(x), metin: uyapKapsam(x) })]); } },
        { k: 'durum', ad: 'Durum', d: function(x) { return x.durum_etiket || ''; }, h: function(x) {
            return e('td', null, [chip(x.durum_etiket || '', UYAP_RENK[x.durum]), x.sure_dk ? e('div', { sinif: 'alt', metin: x.sure_dk + ' dk' }) : null]); } },
        { k: 'mesaj', ad: 'Sonuç', d: null, h: function(x, i) { return metinHucresi('u' + i + x.zaman, x.mesaj, ''); } },
    ];
    const ELLE_SUTUN = [
        ZAMAN,
        { k: 'dosya', ad: 'Dosya', d: function(x) { return x.dosya ? dosyaNo(x) : 'Dosyasız'; }, h: function(x) {
            return x.dosya ? dosyaHucresi(x) : e('td', { sinif: 'alt', metin: 'Dosyasız' }); } },
        { k: 'metin', ad: 'Yapılan iş', d: null, h: function(x, i) { return metinHucresi('l' + i + x.id, x.metin, ''); } },
        { k: 'sil', ad: '', d: null, h: function(x, _i, hesap) {
            const ben = d.veri && d.veri.yetki && d.veri.yetki.ben;
            if (d.veri && d.veri.arsiv || !x.id || hesap !== ben) return e('td');
            return e('td', null, [e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Sil', title: 'Bu iş kaydını siler',
                onclick: function(ev) { elleSil(x, ev.currentTarget); } })]); } },
    ];
    const ERT_SUTUN = [
        DOSYA, AVUKAT,
        { k: 'baslik', ad: 'İş', d: function(x) { return x.baslik || ''; }, h: function(x) { return e('td', null, [e('div', { sinif: 'iki', title: x.baslik, metin: x.baslik || '' })]); } },
        { k: 'durum', ad: 'Karar', d: function(x) { return x.durum_etiket || ''; }, h: function(x) {
            const r = x.durum === 'kabul' ? '#4f8a57' : x.durum === 'ret' ? '#b84444' : '#b8901f';
            return e('td', null, [chip(x.durum_etiket || '', r), x.karar_veren ? e('div', { sinif: 'alt', metin: x.karar_veren }) : null,
                x.karar_notu ? e('div', { sinif: 'alt', metin: x.karar_notu }) : null]); } },
        { k: 'tarih', ad: 'Son gün', d: null, h: function(x) { return e('td', { stil: 'white-space:nowrap', metin: (x.eski || '') + ' → ' + (x.yeni || '') }); } },
        { k: 'gerekce', ad: 'Gerekçe', d: null, h: function(x, i) { return metinHucresi('e' + i + x.gorev + x.zaman, x.gerekce, 'Gerekçe yazılmamış'); } },
        Object.assign({}, ZAMAN, { ad: 'İstenme' }),
        TARAF,
    ];
    // ── Sade rapor sütunları (15.12.2026) ──
    // Dosya hücresi: önce alacaklı ve borçlu (patronun dosyayı tanıdığı adlar), altında daire ve esas no.
    function sadeTarafMetni(x) { const b = dosyaBilgi(x.dosya); return (b && b.borclu) || x.taraf || dosyaNo(x) || 'Dosyasız'; }
    function sadeDosyaHucresi(x) {
        const b = dosyaBilgi(x.dosya);
        const no = (b && b.dosya_no) || x.dosya_no || '', birim = (b && b.birim) || x.birim || '';
        const a = b && b.alacakli, br = b && b.borclu;
        const satir = function(etk, ad) { return e('div', { sinif: 'satir', title: etk + ': ' + ad }, [e('span', { sinif: 'alt', metin: etk + ': ' }), e('b', { metin: ad })]); };
        if (!no && !birim && !x.taraf) return e('td', { sinif: 'sdosya' }, [e('span', { sinif: 'alt', metin: 'Dosyaya bağlı değil' })]);
        return e('td', { sinif: 'sdosya' }, [
            a ? satir('Alacaklı', a) : null, br ? satir('Borçlu', br) : null,
            !a && !br && x.taraf ? e('div', { sinif: 'satir', metin: x.taraf }) : null,
            e('div', { sinif: 'alt', metin: [birim, no].filter(Boolean).join(' · ') }),
            x.dosya ? e('div', { sinif: 'eylem' }, [e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Dosya penceresi', title: 'Programın dosya penceresi (UYAP\'a gitmez)',
                onclick: function() { dosyaPenceresi(x.dosya); } })]) : null]);
    }
    const SADE_DOSYA = { k: 'sdosya', ad: 'Dosya (alacaklı / borçlu)', d: sadeTarafMetni, h: sadeDosyaHucresi };
    // Görüşmeler dosyaya göre gruplanır: bir satır = bir aranan dosya.
    function sadeAramalar(k) {
        const l = [], yer = {};
        (k.gorusmeler || []).forEach(function(g) {
            const a = g.dosya == null ? 'x' + l.length : String(g.dosya);
            if (!yer[a]) { yer[a] = { dosya: g.dosya, gorusmeler: [], zaman: g.zaman }; l.push(yer[a]); }
            yer[a].gorusmeler.push(g);
        });
        return l;
    }
    // Sorularım: onaya sunulanlar; verilen işler arasındaki onay işi orada görünür, burada tekrar yazılmaz.
    function sadeSorular(k) {
        const isler = new Set((k.verilen_isler || []).map(function(x) { return x.gorev; }));
        return (k.onaylar || []).filter(function(o) { return !isler.has(o.gorev); });
    }
    function gorusmeCumlesi(g) {
        let s = [g.sekil_etiket, g.gorusulen].filter(Boolean).join(' · ');
        if (g.metin) s += (s ? ': ' : '') + g.metin;
        if (g.odeme) s += '\nÖdeme sözü: ' + (g.odeme.tarih || '') + (g.odeme.tutar != null ? ', ' + tl(g.odeme.tutar) : '');
        return s;
    }
    const VERILEN_RENK = { evet: '#4f8a57', onayda: '#7a5fb0', iptal: '#8a877e', hayir: '#b84444' };
    function gorusenler(x) { return Array.from(new Set(x.gorusmeler.map(function(g) { return g.gorusen || ''; }))).join(', '); }
    const SGOR_SUTUN = [
        SADE_DOSYA,
        { k: 'sayi', ad: 'Görüşme', d: function(x) { return x.gorusmeler.length + ' görüşme'; }, h: function(x) {
            const telefon = x.gorusmeler.map(function(g) { return g.telefon; }).filter(Boolean);
            return e('td', { stil: 'white-space:nowrap' }, [chip(x.gorusmeler.length + ' görüşme', '#3f7fa3'),
                telefon.length ? e('div', { sinif: 'alt', metin: Array.from(new Set(telefon)).join(', ') }) : null]); } },
        { k: 'ne', ad: 'Ne konuşuldu', d: null, h: function(x, i) {
            return metinHucresi('sg' + i, x.gorusmeler.map(function(g) { return (g.zaman || '').slice(11) + ' ' + gorusmeCumlesi(g); }).join('\n'), ''); } },
        { k: 'gorusen', ad: 'Görüşen', d: gorusenler, h: function(x) { return e('td', { metin: gorusenler(x) }); } },
    ];
    const SVER_SUTUN = [
        SADE_DOSYA,
        { k: 'baslik', ad: 'İş', d: function(x) { return x.baslik || ''; }, h: function(x) {
            return e('td', null, [e('div', { sinif: 'iki', title: x.baslik, metin: x.baslik || '' }),
                e('div', { sinif: 'alt', metin: (x.elle ? 'Elle yazıldı · ' : 'Verildi: ') + (x.verilis || '').slice(0, 10) })]); } },
        { k: 'durum', ad: 'Yapıldı mı', d: function(x) { return x.etiket || ''; }, h: function(x, _i, hesap) {
            const ben = d.veri && d.veri.yetki && d.veri.yetki.ben;
            const acik = x.yapildi === 'hayir' && !(d.veri && d.veri.arsiv) && hesap === ben;
            return e('td', null, [chip(x.etiket || '', VERILEN_RENK[x.yapildi]),
                x.gecikme_gun > 0 ? e('div', { sinif: 'alt', stil: 'color:#b84444', metin: x.gecikme_gun + ' gün gecikti' }) : null,
                x.kapanis ? e('div', { sinif: 'alt', metin: x.kapanis }) : null,
                acik ? e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Yapıldı', title: 'İşi tamamlandı olarak işaretler (onay isteyen iş onaya gider)',
                    onclick: function(ev) { verilenYapildi(x, ev.currentTarget); } }) : null]); } },
        { k: 'isteyen', ad: 'İsteyen', d: function(x) { return x.isteyen || ''; }, h: function(x) { return e('td', { metin: x.isteyen || '' }); } },
        { k: 'son', ad: 'Son gün', d: function(x) { return x.son_tarih || ''; }, s: function(x) { const z = x.son_tarih || ''; return z.slice(6, 10) + z.slice(3, 5) + z.slice(0, 2); },
          h: function(x) { return e('td', { stil: 'white-space:nowrap', metin: (x.son_tarih || '') + (x.son_saat ? ' ' + x.son_saat : '') }); } },
        { k: 'not', ad: 'Not', d: null, h: function(x, i) { return metinHucresi('sv' + i + x.gorev, x.not, ''); } },
    ];
    const SSOR_SUTUN = [
        SADE_DOSYA,
        { k: 'soru', ad: 'Soru', d: null, h: function(x, i) {
            const sorular = x.sorular || [];
            const m = [onayNe(x)].concat(sorular.map(function(q, j) { return (j + 1) + '. ' + q.soru; })).filter(Boolean).join('\n');
            return metinHucresi('ss' + i + x.gorev, m, ''); } },
        { k: 'durum', ad: 'Yanıt', d: function(x) { return x.sonuc === 'bekliyor' ? 'Yanıt bekliyor' : (x.sonuc_etiket || ''); }, h: function(x) {
            return e('td', null, [chip(x.sonuc === 'bekliyor' ? 'Yanıt bekliyor' : (x.sonuc_etiket || ''), ONAY_RENK[x.sonuc] || '#7a5fb0'),
                x.devreden ? e('div', { sinif: 'alt', metin: 'Soruldu: ' + (x.zaman || '').slice(0, 10) }) : null,
                x.karar_veren ? e('div', { sinif: 'alt', metin: x.karar_veren }) : null]); } },
        { k: 'yanit', ad: 'Yanıt metni', d: null, h: function(x, i) {
            const l = (x.sorular || []).filter(function(q) { return q.cevap; }).map(function(q) { return '• ' + q.cevap; });
            if (x.karar_notu) l.push(x.karar_notu);
            return metinHucresi('sy' + i + x.gorev, l.join('\n'), x.sonuc === 'bekliyor' ? 'Henüz yanıt yok' : ''); } },
    ];
    const SUTUNLAR = { takip: TAKIP_SUTUN, talep: TALEP_SUTUN, gor: GOR_SUTUN, onay: ONAY_SUTUN, tamam: IS_SUTUN, uyap: UYAP_SUTUN,
                       elle: ELLE_SUTUN, ert: ERT_SUTUN, iptal: IS_SUTUN, sgor: SGOR_SUTUN, sver: SVER_SUTUN, ssor: SSOR_SUTUN };

    // ── Tablo, sütun başlığı süzgeci ve sıralama ──
    function suzgectenGecer(ad, satir) {
        const s = d.suz[ad];
        return SUTUNLAR[ad].every(function(c) { const z = s[c.k]; return !z || !c.d || z.has(c.d(satir)); });
    }
    function tablo(ad, sutunlar, satirlar, hesap) {
        const coklu = raporCoklu();
        sutunlar = sutunlar.filter(function(c) { return !c.avukat || coklu; });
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
        const govdeSatir = l.length ? l.map(function(o) { return e('tr', null, sutunlar.map(function(c) { return c.h(o.x, o.i, hesap); })); })
            : [e('tr', null, [e('td', { colspan: String(sutunlar.length), sinif: 'alt', metin: 'Süzgece uyan satır yok.' })])];
        return e('table', null, [e('thead', null, [bas]), e('tbody', null, govdeSatir)]);
    }
    function tumDegerler(ad, c) {
        const set = new Set();
        ((d.veri && d.veri.kisiler) || []).forEach(function(k) {
            bolumVerisi(k)[ad].forEach(function(x) { set.add(c.d(x)); });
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
        if (l.length > 1) l.push(e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Tümünü temizle', onclick: function() { d.suz = bosSuz(); govdeCiz(); } }));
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

    // ── Sade rapor (15.12.2026) ──
    function gorunumSec(sade) {
        if (d.sade === sade) return;
        d.sade = sade; d.duzen = null; d.elle = null; d.verilen = null; suzKapat();
        try { localStorage.setItem(SADE_ANAHTAR, sade ? '1' : '0'); } catch (x) {}
        ciz(); durumYaz();
    }
    function sadeCiz(v) {
        if (d.verilen) verilenFormu();
        etiketlerCiz();
        const kisiler = (v.kisiler || []).filter(function(k) { const b = bolumVerisi(k); return b.sgor.length || b.sver.length || b.ssor.length; });
        if (!kisiler.length) { govde.appendChild(e('div', { sinif: 'r-bilgi', metin: 'Bu aralıkta görüşme, verilen iş ya da soru yok.' })); return; }
        kisiler.forEach(function(k) {
            const b = bolumVerisi(k);
            const gorusme = b.sgor.reduce(function(t, x) { return t + x.gorusmeler.length; }, 0);
            const yapildi = b.sver.filter(function(x) { return x.yapildi === 'evet' || x.yapildi === 'onayda'; }).length;
            const yapilmadi = b.sver.filter(function(x) { return x.yapildi === 'hayir'; }).length;
            const bekleyen = b.ssor.filter(function(x) { return x.sonuc === 'bekliyor'; }).length;
            if (kisiler.length > 1 || (v.yetki && v.yetki.yonetici)) govde.appendChild(e('div', { sinif: 'r-kisi' }, [e('h2', { metin: k.ad })]));
            govde.appendChild(e('div', { sinif: 'r-kartlar' }, [
                e('div', { sinif: 'r-kart' }, [e('b', { metin: String(b.sgor.length) }), e('span', { metin: 'Aranan dosya' })]),
                e('div', { sinif: 'r-kart' }, [e('b', { metin: String(yapildi) }), e('span', { metin: 'Yapılan iş' })]),
                e('div', { sinif: 'r-kart' + (yapilmadi ? ' uyari' : '') }, [e('b', { metin: String(yapilmadi) }), e('span', { metin: 'Yapılmayan iş' })]),
                e('div', { sinif: 'r-kart' }, [e('b', { metin: String(bekleyen) }), e('span', { metin: 'Yanıt bekleyen' })]),
            ]));
            const baslik = { sgor: '1) Aranan dosyalar: ' + b.sgor.length + ' dosya, ' + gorusme + ' görüşme',
                             sver: '2) Verilen işler: ' + yapildi + ' yapıldı, ' + yapilmadi + ' yapılmadı',
                             ssor: '3) Sorularım: ' + (b.ssor.length - bekleyen) + ' yanıtlandı, ' + bekleyen + ' bekliyor' };
            const bosMetin = { sgor: 'Görüşme yok.', sver: 'Verilen iş yok. Sözlü verilen işi "Verilen iş ekle" ile yazabilirsiniz.', ssor: 'Soru yok.' };
            SADE_TABLOLAR.forEach(function(ad) {
                const kapali = d.kapali.has(ad);
                govde.appendChild(e('button', { sinif: 'r-bolum sade', type: 'button', 'aria-expanded': kapali ? 'false' : 'true',
                    title: kapali ? 'Bölümü aç' : 'Bölümü kapat',
                    onclick: function() { if (d.kapali.has(ad)) d.kapali.delete(ad); else d.kapali.add(ad); suzKapat(); govdeCiz(); } },
                    [e('span', { metin: kapali ? '▸' : '▾' }), baslik[ad]]));
                if (kapali) return;
                if (!b[ad].length) govde.appendChild(e('div', { sinif: 'r-bos', metin: bosMetin[ad] }));
                else govde.appendChild(tablo(ad, SUTUNLAR[ad], b[ad], k.hesap));
            });
        });
    }
    async function verilenYapildi(x, dugme) {
        dugme.disabled = true;
        try {
            const r = await istek('is/durum', { id: x.gorev, durum: 'tamamlandi' });
            bildir(r && r.durum === 'onayda' ? 'İş onaya gönderildi.' : 'İş yapıldı olarak işaretlendi.', 'tamam');
            yukle();
        } catch (y) { dugme.disabled = false; bildir(y.message, 'hata'); }
    }
    async function verilenAc() {
        if (d.arsivGun) return;
        // Verildiği gün: raporun günü (bugün değilse o gün; en çok 7 gün geriye). Kullanıcı 15.12.2026: "manuel iş eklemede
        // işin gününü de eklemeyi koda işleyelim."
        const rgun = d.son && d.son < bugun() && d.son >= gunEkle(bugun(), -7) ? d.son : bugun();
        if (!d.verilen) d.verilen = { baslik: '', isteyen: '', gun: rgun, son: rgun, yapildi: false, not: '', dosya: null, ara: '', sonuclar: null, kaydediliyor: false };
        if (!d.kisiListesi) {
            try { const r = await istek('is/ben'); d.kisiListesi = { ben: r.ben, kisiler: r.kisiler || [] }; }
            catch (x) { bildir(x.message, 'hata'); d.verilen = null; return; }
        }
        // İsteyen: son seçilen kişi (bu tarayıcıda hatırlanır; kullanıcı 15.12.2026), yoksa ilk yönetici.
        if (!d.verilen.isteyen) {
            let son = '';
            try { son = localStorage.getItem(ISTEYEN_ANAHTAR) || ''; } catch (x) {}
            const kisiler = d.kisiListesi.kisiler.filter(function(k) { return k.id !== d.kisiListesi.ben.id; });
            const yon = kisiler.find(function(k) { return String(k.id) === son; }) || kisiler.find(function(k) { return k.rol === 'yonetici'; });
            if (yon) d.verilen.isteyen = String(yon.id);
        }
        govdeCiz();
        const m = document.getElementById('cu-rapor-verilen-is');
        if (m) m.focus();
        if (govde) govde.scrollTop = 0;
    }
    let vAraZaman = null, vAraSira = 0;
    function verilenFormu() {
        const f = d.verilen, kl = d.kisiListesi || { ben: {}, kisiler: [] };
        const is = e('input', { id: 'cu-rapor-verilen-is', type: 'text', value: f.baslik, maxlength: '300', placeholder: 'Verilen iş (ör. Borçluyu ara, ödeme planı sor)', 'aria-label': 'Verilen iş', stil: 'flex:1;min-width:260px' });
        is.addEventListener('input', function() { f.baslik = is.value; });
        is.addEventListener('keydown', function(ev) { if (ev.key === 'Enter') verilenKaydet(); });
        const isteyen = e('select', { 'aria-label': 'İsteyen' }, [e('option', { value: '', metin: 'Seçin' })].concat(kl.kisiler.filter(function(k) { return k.id !== kl.ben.id; }).map(function(k) {
            const o = e('option', { value: String(k.id), metin: k.ad || k.hesap }); if (String(k.id) === f.isteyen) o.selected = true; return o; })));
        isteyen.addEventListener('change', function() { f.isteyen = isteyen.value; try { if (f.isteyen) localStorage.setItem(ISTEYEN_ANAHTAR, f.isteyen); } catch (x) {} });
        const son = e('input', { type: 'date', value: f.son, 'aria-label': 'Son gün' });
        son.addEventListener('change', function() { f.son = son.value; });
        const gun = e('input', { type: 'date', value: f.gun, min: gunEkle(bugun(), -7), max: bugun(), 'aria-label': 'Verildiği gün' });
        // Son gün verildiği günden önce kalmasın.
        gun.addEventListener('change', function() { f.gun = gun.value; if (f.son && f.gun && f.son < f.gun) { f.son = f.gun; son.value = f.gun; } });
        const yapildi = e('input', { type: 'checkbox', 'aria-label': 'O gün yapıldı' });
        yapildi.checked = !!f.yapildi;
        yapildi.addEventListener('change', function() { f.yapildi = yapildi.checked; govdeCiz(); });
        const not = f.yapildi ? e('input', { type: 'text', value: f.not, maxlength: '2000', placeholder: 'Ne yapıldı (isteğe bağlı)', 'aria-label': 'Ne yapıldı', stil: 'flex:1;min-width:220px' }) : null;
        if (not) not.addEventListener('input', function() { f.not = not.value; });
        let dosyaYeri;
        if (f.dosya) {
            dosyaYeri = e('span', { sinif: 'r-etiket' }, [f.dosya.ad, e('button', { type: 'button', 'aria-label': 'Dosyayı kaldır', title: 'Dosyayı kaldır', metin: '✕',
                onclick: function() { f.dosya = null; govdeCiz(); } })]);
        } else {
            const ara = e('input', { type: 'search', value: f.ara, placeholder: 'Dosya (isteğe bağlı): dosya no ya da taraf adı', 'aria-label': 'Dosya ara' });
            const liste = e('div', { sinif: 'sonuc', role: 'listbox' });
            const listeCiz = function() {
                bos(liste);
                const l = f.sonuclar;
                liste.style.display = l && f.ara.trim().length >= 3 ? '' : 'none';
                if (!l) return;
                if (!l.length) { liste.appendChild(e('div', { sinif: 'alt', stil: 'padding:6px 10px', metin: 'Büroda böyle bir dosya yok.' })); return; }
                l.slice(0, 8).forEach(function(s) {
                    const tr = (s.taraflar || []).slice(0, 2).map(function(t) { return t.ad; }).join(' / ');
                    const ad = (s.dosya_no || '') + ' · ' + (s.mahkeme || '');
                    liste.appendChild(e('button', { type: 'button', role: 'option', onclick: function() { f.dosya = { id: s.id, ad: ad + (tr ? ' · ' + tr : '') }; f.sonuclar = null; f.ara = ''; govdeCiz(); } },
                        [e('div', { metin: ad }), tr ? e('div', { sinif: 'alt', metin: tr }) : null]));
                });
            };
            ara.addEventListener('input', function() {
                f.ara = ara.value;
                clearTimeout(vAraZaman);
                if (f.ara.trim().length < 3) { f.sonuclar = null; listeCiz(); return; }
                const sira = ++vAraSira;
                vAraZaman = setTimeout(async function() {
                    try {
                        const r = await istek('dosya_ara?q=' + encodeURIComponent(f.ara.trim()));
                        if (sira !== vAraSira || d.verilen !== f) return;
                        f.sonuclar = r.sonuclar || [];
                    } catch (x) { if (sira === vAraSira) f.sonuclar = []; }
                    listeCiz();
                }, 300);
            });
            ara.addEventListener('keydown', function(ev) { if (ev.key === 'Escape') { f.sonuclar = null; listeCiz(); } });
            listeCiz();
            dosyaYeri = e('div', { sinif: 'ara' }, [ara, liste]);
        }
        govde.appendChild(e('div', { sinif: 'r-form', role: 'group', 'aria-label': 'Verilen iş ekle' }, [
            e('div', { sinif: 'sat' }, [e('b', { metin: 'Verilen iş ekle' }), is]),
            e('div', { sinif: 'sat' }, [e('label', null, ['İsteyen', isteyen]), e('label', { title: 'İş o günün raporunda görünür (en çok 7 gün geriye)' }, ['Verildiği gün', gun]),
                e('label', null, ['Son gün', son]), dosyaYeri]),
            e('div', { sinif: 'sat' }, [e('label', { title: 'İş verildiği gün yapılmış olarak kaydedilir' }, [yapildi, 'O gün yapıldı']), not]),
            e('div', { sinif: 'sat' }, [e('button', { sinif: 'i-d ana kucuk', type: 'button', metin: f.kaydediliyor ? 'Kaydediliyor…' : 'Kaydet', disabled: f.kaydediliyor, onclick: verilenKaydet }),
                e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Vazgeç', onclick: function() { d.verilen = null; govdeCiz(); } }),
                e('span', { sinif: 'alt', stil: 'font-size:12px;color:var(--i-soluk)', metin: 'İş sizin İş Listenize de yazılır; yapılınca "Yapıldı" deyin.' })]),
        ]));
    }
    async function verilenKaydet() {
        const f = d.verilen;
        if (!f || f.kaydediliyor) return;
        if (!f.baslik.trim()) { bildir('Verilen işi yazın.', 'hata'); return; }
        if (!f.isteyen) { bildir('İşi kimin istediğini seçin.', 'hata'); return; }
        f.kaydediliyor = true; govdeCiz();
        try {
            await istek('is/ac', { baslik: f.baslik.trim(), son_tarih: f.son || f.gun || bugun(), dosya_id: f.dosya ? f.dosya.id : null, talep_eden_id: Number(f.isteyen),
                verilis_gunu: f.gun || '', yapildi: !!f.yapildi, not: f.yapildi ? f.not.trim() : '' });
            const g = f.gun && f.gun !== bugun() ? f.gun.split('-').reverse().join('.') : '';
            d.verilen = null;
            bildir('Verilen iş eklendi' + (g ? '; ' + g + ' raporunda görünür' : '') + '.', 'tamam');
            yukle();
        } catch (x) { f.kaydediliyor = false; bildir(x.message, 'hata'); govdeCiz(); }
    }
    async function sadePdfIndir() {
        const v = d.veri, p = document.getElementById('cu-rapor-pdf');
        if (!v || (p && p.disabled)) return;
        if (p) p.disabled = true;
        try {
            const r = await cuFetch(UC + 'gunluk_rapor_pdf', { method: 'POST', cache: 'no-store', credentials: 'same-origin', headers: { 'Content-Type': 'application/json' },
                body: JSON.stringify({ rapor: v, sade: true }) });
            if (!r.ok) { let m = 'PDF hazırlanamadı (' + r.status + ').'; try { m = (await r.json()).error || m; } catch (x) {} throw new Error(m); }
            const ad = (/filename="([^"]+)"/.exec(r.headers.get('Content-Disposition') || '') || [])[1] || 'Gunluk_Rapor_Sade.pdf';
            const url = URL.createObjectURL(await r.blob());
            const a = e('a', { href: url, download: ad, 'data-uyap-internal': '1', stil: 'display:none' });
            document.body.appendChild(a); a.click(); a.remove();
            setTimeout(function() { URL.revokeObjectURL(url); }, 30000);
            bildir('PDF indirildi: ' + ad, 'tamam');
        } catch (x) { bildir(x.message, 'hata'); }
        if (p) p.disabled = false;
    }

    // ── Elle yazılan iş kaydı ("İş kaydı ekle"): sayfanın içinde form; kişi oturumdan, en çok 7 gün geriye ──
    function saatSimdi() { const t = new Date(); return String(t.getHours()).padStart(2, '0') + ':' + String(t.getMinutes()).padStart(2, '0'); }
    function elleAc() {
        if (d.arsivGun) return;
        if (!d.elle) d.elle = { gun: d.son > bugun() ? bugun() : d.son, saat: saatSimdi(), dosya: null, metin: '', ara: '', sonuclar: null, kaydediliyor: false };
        govdeCiz();
        const m = document.getElementById('cu-rapor-elle-metin');
        if (m) m.focus();
        if (govde) govde.scrollTop = 0;
    }
    let araZaman = null, araSira = 0;
    function elleFormu() {
        const f = d.elle;
        const gun = e('input', { type: 'date', value: f.gun, min: gunEkle(bugun(), -7), max: bugun(), 'aria-label': 'Gün' });
        gun.addEventListener('change', function() { f.gun = gun.value; });
        const saat = e('input', { type: 'time', value: f.saat || '', 'aria-label': 'Saat', stil: 'width:96px' });
        saat.addEventListener('change', function() { f.saat = saat.value; });
        const metin = e('textarea', { id: 'cu-rapor-elle-metin', placeholder: 'Yapılan iş (ör. Adliyede dosya incelendi, müvekkile bilgi verildi)', maxlength: '4000', 'aria-label': 'Yapılan iş' });
        metin.value = f.metin;
        metin.addEventListener('input', function() { f.metin = metin.value; });
        // Dosya (isteğe bağlı): büro dosyalarında arama (ofis bilgisayarına; UYAP'a gitmez).
        let dosyaYeri;
        if (f.dosya) {
            dosyaYeri = e('span', { sinif: 'r-etiket' }, [f.dosya.ad, e('button', { type: 'button', 'aria-label': 'Dosyayı kaldır', title: 'Dosyayı kaldır', metin: '✕',
                onclick: function() { f.dosya = null; govdeCiz(); } })]);
        } else {
            const ara = e('input', { type: 'search', value: f.ara, placeholder: 'Dosya (isteğe bağlı): dosya no ya da taraf adı', 'aria-label': 'Dosya ara' });
            const liste = e('div', { sinif: 'sonuc', role: 'listbox' });
            const listeCiz = function() {
                bos(liste);
                const l = f.sonuclar;
                liste.style.display = l && f.ara.trim().length >= 3 ? '' : 'none';
                if (!l) return;
                if (!l.length) { liste.appendChild(e('div', { sinif: 'alt', stil: 'padding:6px 10px', metin: 'Büroda böyle bir dosya yok.' })); return; }
                l.slice(0, 8).forEach(function(s) {
                    const tr = (s.taraflar || []).slice(0, 2).map(function(t) { return t.ad; }).join(' / ');
                    const ad = (s.dosya_no || '') + ' · ' + (s.mahkeme || '');
                    liste.appendChild(e('button', { type: 'button', role: 'option', onclick: function() { f.dosya = { id: s.id, ad: ad }; f.sonuclar = null; f.ara = ''; govdeCiz(); } },
                        [e('div', { metin: ad }), tr ? e('div', { sinif: 'alt', metin: tr }) : null]));
                });
            };
            ara.addEventListener('input', function() {
                f.ara = ara.value;
                clearTimeout(araZaman);
                if (f.ara.trim().length < 3) { f.sonuclar = null; listeCiz(); return; }
                const sira = ++araSira;
                araZaman = setTimeout(async function() {
                    try {
                        const r = await istek('dosya_ara?q=' + encodeURIComponent(f.ara.trim()));
                        if (sira !== araSira || d.elle !== f) return;
                        f.sonuclar = r.sonuclar || [];
                    } catch (x) { if (sira === araSira) f.sonuclar = []; }
                    listeCiz();
                }, 300);
            });
            ara.addEventListener('keydown', function(ev) { if (ev.key === 'Escape') { f.sonuclar = null; listeCiz(); } });
            listeCiz();
            dosyaYeri = e('div', { sinif: 'ara' }, [ara, liste]);
        }
        const kaydet = e('button', { sinif: 'i-d ana kucuk', type: 'button', metin: f.kaydediliyor ? 'Kaydediliyor…' : 'Kaydet', disabled: f.kaydediliyor, onclick: elleKaydet });
        govde.appendChild(e('div', { sinif: 'r-form', role: 'group', 'aria-label': 'İş kaydı ekle' }, [
            e('div', { sinif: 'sat' }, [e('b', { metin: 'İş kaydı ekle' }), e('label', null, ['Gün', gun]), e('label', null, ['Saat', saat]), dosyaYeri]),
            metin,
            e('div', { sinif: 'sat' }, [kaydet, e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Vazgeç', onclick: function() { d.elle = null; govdeCiz(); } }),
                e('span', { sinif: 'alt', stil: 'font-size:12px;color:var(--i-soluk)', metin: 'Kayıt sizin adınıza yazılır; yalnız siz silebilirsiniz.' })]),
        ]));
    }
    async function elleKaydet() {
        const f = d.elle;
        if (!f || f.kaydediliyor) return;
        if (!f.metin.trim()) { bildir('Yapılan işi yazın.', 'hata'); return; }
        f.kaydediliyor = true; govdeCiz();
        try {
            await istek('gunluk_is_kaydi', { gun: f.gun, saat: f.saat || '', dosya: f.dosya ? f.dosya.id : null, metin: f.metin.trim() });
            d.elle = null;
            bildir('İş kaydı rapora eklendi.', 'tamam');
            yukle();
        } catch (x) { f.kaydediliyor = false; bildir(x.message, 'hata'); govdeCiz(); }
    }
    async function elleSil(x, dugme) {
        // Onay penceresi yerine düğmenin kendisi: ilk tık "Silinsin mi?", ikinci tık siler (3 sn içinde).
        if (dugme.dataset.onay !== '1') {
            dugme.dataset.onay = '1'; dugme.textContent = 'Silinsin mi?';
            setTimeout(function() { if (dugme.isConnected) { dugme.dataset.onay = ''; dugme.textContent = 'Sil'; } }, 3000);
            return;
        }
        dugme.disabled = true;
        try { await istek('gunluk_is_kaydi_sil', { id: x.id }); bildir('İş kaydı silindi.', 'tamam'); yukle(); }
        catch (y) { dugme.disabled = false; bildir(y.message, 'hata'); }
    }

    // ── PDF: önce bölüm seçimi (bu tarayıcıda hatırlanır), sonra indirme ──
    function pdfSecimi() {
        let s = null;
        try { s = JSON.parse(localStorage.getItem(PDF_ANAHTAR) || 'null'); } catch (x) {}
        const tum = PDF_BOLUM.map(function(b) { return b[0]; });
        return new Set(Array.isArray(s) ? s.filter(function(k) { return tum.indexOf(k) >= 0; }) : tum);
    }
    // PDF öncesi düzenleme ekranı (12.12.2026, kullanıcı: "editleyecek, işlerden bir kısmını silebilecek bir ara arayüz"):
    // raporun kopyası üzerinde satır çıkarılır, metin düzeltilir; değişiklik yalnız bu PDF'e girer (veritabanı ve arşiv
    // değişmez). PDF sonunda "hazırlayan tarafından düzenlendi" notu çıkar (kullanıcı kararı). Sunucu: POST gunluk_rapor_pdf.
    // Bölüm anahtarı → kişideki dizi ve düzeltilebilen metin alanları ([yol, ad, gereken bölüm]).
    const DUZEN_BOLUM = {
        takip: { dizi: 'takipler', ne: function(x) { return x.harc == null ? (x.kaynak === 'uyap_acilis' ? 'Harç bilinmiyor' : 'Harç yok') : 'Harç ' + tl(x.harc); }, alan: [] },
        talep: { dizi: 'talepler', ne: function(t) { return (t.tur || 'Talep') + ' · ' + talepIsi(t) + ' · ' + sonucEtiket(t); },
                 alan: [['metin', 'Talebin içeriği', 'talep_metin'], ['sonuc.metin', 'Sonuç metni', 'talep_metin']] },
        gorusme: { dizi: 'gorusmeler', ne: function(x) { return [x.sekil_etiket || x.sekil, x.gorusulen, x.telefon].filter(Boolean).join(' · ') || 'Görüşme'; }, alan: [['metin', 'Görüşme']] },
        onay: { dizi: 'onaylar', ne: function(x) { return onayNe(x) + (x.sonuc_etiket ? ' · ' + x.sonuc_etiket : ''); }, alan: [['not', 'Not']] },
        tamam: { durum: 'tamamlandi', ne: function(x) { return (x.baslik || '') + (x.sonuc_etiketi ? ' · ' + x.sonuc_etiketi : ''); }, alan: [['not', 'Gerekçe / not']] },
        uyap: { dizi: 'uyap_isleri', ne: function(x) { return (x.ad || '') + (x.durum_etiket ? ' · ' + x.durum_etiket : ''); }, alan: [['mesaj', 'Sonuç']] },
        elle: { dizi: 'elle', ne: function() { return 'Elle yazılan iş'; }, alan: [['metin', 'Yapılan iş']] },
        ertele: { dizi: 'ertelemeler', ne: function(x) { return (x.baslik || '') + ' · ' + (x.eski || '') + ' → ' + (x.yeni || ''); }, alan: [['gerekce', 'Gerekçe']] },
        iptal: { durum: 'iptal', ne: function(x) { return x.baslik || ''; }, alan: [['not', 'Gerekçe / not']] },
    };
    function duzenSatirlari(k, b) {
        const t = DUZEN_BOLUM[b];
        if (!t) return [];
        if (b === 'onay' && !Array.isArray(k.onaylar)) return (k.isler || []).filter(function(i) { return i.durum === 'onayda'; });
        if (t.durum) return (k.isler || []).filter(function(i) { return i.durum === t.durum; });
        return k[t.dizi] || [];
    }
    function alanAl(x, yol) { return yol.split('.').reduce(function(o, p) { return o && o[p]; }, x); }
    function alanYaz(x, yol, deger) {
        const p = yol.split('.');
        let o = x;
        for (let i = 0; i < p.length - 1; i++) { if (!o[p[i]] || typeof o[p[i]] !== 'object') return; o = o[p[i]]; }
        o[p[p.length - 1]] = deger;
    }
    function pdfDuzenAc() {
        if (!d.veri) return;
        suzKapat();
        d.duzen = { v: JSON.parse(JSON.stringify(d.veri)), secili: pdfSecimi(), cikti: new Set(), asil: new Map(), gonderiliyor: false };
        govdeCiz();
        if (govde) govde.scrollTop = 0;
    }
    // Satır kimliği: kişi + bölüm + sıra (kopyadaki nesneye bağlı; "isler" iki bölümde aynı nesneleri paylaşmaz).
    function duzenSayilari() {
        const z = d.duzen;
        let degisen = 0;
        z.asil.forEach(function(a, anahtar) { if (!z.cikti.has(anahtar.split('|')[0]) && (!a.gereken || z.secili.has(a.gereken)) && z.secili.has(a.bolum) && (alanAl(a.x, a.yol) || '') !== a.ilk) degisen++; });
        return { cikan: z.cikti.size, degisen: degisen };
    }
    function duzenCiz() {
        const z = d.duzen;
        const sayYeri = e('span', { sinif: 'say', role: 'status' });
        const sayYaz = function() {
            const n = duzenSayilari();
            sayYeri.textContent = !n.cikan && !n.degisen ? 'Değişiklik yok.' : [n.cikan ? n.cikan + ' satır çıkarıldı' : '', n.degisen ? n.degisen + ' metin değiştirildi' : ''].filter(Boolean).join(', ') + ' · PDF\'in sonunda not olarak yazar.';
            geri.disabled = !n.cikan && !n.degisen;
        };
        const bolumVar = PDF_BOLUM.some(function(b) { return b[0] !== 'talep_metin' && z.secili.has(b[0]); });
        const indir = e('button', { sinif: 'i-d kucuk ana', type: 'button', metin: z.gonderiliyor ? 'Hazırlanıyor…' : 'PDF indir', disabled: z.gonderiliyor || !bolumVar,
            title: bolumVar ? '' : 'En az bir bölüm seçin', onclick: duzenliPdfIndir });
        const geri = e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Değişiklikleri geri al', title: 'Çıkarılan satırlar geri gelir, metinler ilk hâline döner',
            onclick: function() { pdfDuzenAc(); } });
        const kutular = PDF_BOLUM.map(function(b) {
            const ust = b[2];
            const k = e('input', { type: 'checkbox' });
            k.checked = z.secili.has(b[0]);
            k.disabled = !!ust && !z.secili.has(ust);
            k.addEventListener('change', function() {
                if (k.checked) z.secili.add(b[0]); else z.secili.delete(b[0]);
                try { localStorage.setItem(PDF_ANAHTAR, JSON.stringify(PDF_BOLUM.map(function(x) { return x[0]; }).filter(function(x) { return z.secili.has(x); }))); } catch (x) {}
                govdeCiz();
            });
            return e('label', { sinif: ust ? 'alt' : '' }, [k, b[1]]);
        });
        govde.appendChild(e('div', { sinif: 'r-duzen-ust', role: 'group', 'aria-label': 'PDF\'i düzenle' }, [
            e('div', { sinif: 'sat' }, [e('b', { metin: 'PDF\'i düzenle' }),
                e('span', { sinif: 'say', metin: 'Değişiklik yalnız bu PDF\'e girer; rapor ve gün sonu arşivi değişmez.' })]),
            e('div', { sinif: 'sat' }, kutular),
            e('div', { sinif: 'sat' }, [indir, geri, e('button', { sinif: 'i-d kucuk', type: 'button', metin: 'Vazgeç', onclick: function() { d.duzen = null; govdeCiz(); } }), sayYeri]),
        ]));
        sayYaz();
        const kisiler = z.v.kisiler || [];
        let bosMu = true;
        kisiler.forEach(function(k, ki) {
            const bolumler = PDF_BOLUM.filter(function(b) { return DUZEN_BOLUM[b[0]] && z.secili.has(b[0]) && duzenSatirlari(k, b[0]).length; });
            if (!bolumler.length) return;
            bosMu = false;
            govde.appendChild(e('div', { sinif: 'r-kisi' }, [e('h2', { metin: k.ad })]));
            bolumler.forEach(function(b) {
                const t = DUZEN_BOLUM[b[0]];
                const satirlar = duzenSatirlari(k, b[0]);
                const alanlar = t.alan.filter(function(a) { return !a[2] || z.secili.has(a[2]); });
                const kalan = satirlar.filter(function(_x, i) { return !z.cikti.has(ki + ':' + b[0] + ':' + i); }).length;
                govde.appendChild(e('div', { sinif: 'r-bolum', role: 'heading', 'aria-level': '3', stil: 'cursor:default' },
                    [b[1], e('span', { sinif: 'say', metin: '(' + kalan + (kalan < satirlar.length ? ' / ' + satirlar.length : '') + ')' })]));
                const bas = e('tr', null, [['dosya', 'Dosya'], ['ne' + (alanlar.length ? '' : ' genis'), 'İş'], alanlar.length ? ['', 'Metin'] : null, ['islem', '']].filter(Boolean).map(function(a) {
                    return e('th', { sinif: a[0] }, [e('button', { type: 'button', stil: 'cursor:default', tabindex: '-1' }, [a[1]])]); }));
                const gov = satirlar.map(function(x, i) {
                    const anahtar = ki + ':' + b[0] + ':' + i;
                    const cikti = z.cikti.has(anahtar);
                    const metinler = alanlar.filter(function(a) { return a[0] !== 'sonuc.metin' || x.sonuc; }).map(function(a) {
                        const ak = anahtar + '|' + a[0];
                        if (!z.asil.has(ak)) z.asil.set(ak, { x: x, yol: a[0], ilk: alanAl(x, a[0]) || '', gereken: a[2] || '', bolum: b[0] });
                        const ilk = z.asil.get(ak).ilk;
                        const ta = e('textarea', { 'aria-label': a[1], maxlength: '20000', disabled: cikti });
                        ta.value = alanAl(x, a[0]) || '';
                        if (ta.value !== ilk) ta.classList.add('degisti');
                        ta.addEventListener('input', function() { alanYaz(x, a[0], ta.value); ta.classList.toggle('degisti', ta.value !== ilk); sayYaz(); });
                        return [alanlar.length > 1 ? e('div', { sinif: 'etk', metin: a[1] }) : null, ta];
                    });
                    const tr = e('tr', { sinif: cikti ? 'cikti' : '' }, [
                        e('td', { stil: 'white-space:nowrap' }, [e('div', { sinif: 'ne', metin: dosyaNo(x) || (x.dosya ? '' : 'Dosyasız') }),
                            x.zaman || x.gun ? e('div', { sinif: 'alt', metin: x.zaman || x.gun }) : null]),
                        e('td', null, [e('div', { sinif: 'ne iki', metin: t.ne(x) })]),
                        alanlar.length ? e('td', null, [].concat.apply([], metinler)) : null,
                        e('td', { sinif: 'islem' }, [e('button', { sinif: 'i-d kucuk', type: 'button', metin: cikti ? 'Geri al' : 'Çıkar',
                            title: cikti ? 'Satır PDF\'e yeniden girer' : 'Bu satır PDF\'e girmez',
                            onclick: function() { if (z.cikti.has(anahtar)) z.cikti.delete(anahtar); else z.cikti.add(anahtar); govdeCiz(); } })]),
                    ].filter(Boolean));
                    return tr;
                });
                govde.appendChild(e('table', { sinif: 'r-duzen' }, [e('thead', null, [bas]), e('tbody', null, gov)]));
            });
        });
        if (bosMu) govde.appendChild(e('div', { sinif: 'r-bilgi', metin: z.secili.has('ozet') && bolumVar ? 'Seçilen bölümlerde satır yok; PDF\'te yalnız özet çıkar.' : 'Seçilen bölümlerde satır yok.' }));
    }
    // Düzenlenmiş kopyadan PDF'e gidecek rapor: çıkarılan satırlar dizilerden atılır.
    function duzenliRapor() {
        const z = d.duzen;
        const v = JSON.parse(JSON.stringify(z.v));
        (v.kisiler || []).forEach(function(k, ki) {
            const atilacak = new Set();
            Object.keys(DUZEN_BOLUM).forEach(function(b) {
                duzenSatirlari(z.v.kisiler[ki], b).forEach(function(x, i) { if (z.cikti.has(ki + ':' + b + ':' + i)) atilacak.add(x); });
            });
            const orj = z.v.kisiler[ki];
            ['takipler', 'talepler', 'gorusmeler', 'onaylar', 'isler', 'uyap_isleri', 'elle', 'ertelemeler'].forEach(function(ad) {
                if (Array.isArray(orj[ad])) k[ad] = k[ad].filter(function(_x, i) { return !atilacak.has(orj[ad][i]); });
            });
        });
        return v;
    }
    async function duzenliPdfIndir() {
        const z = d.duzen;
        if (!z || z.gonderiliyor) return;
        const bolumler = PDF_BOLUM.map(function(b) { return b[0]; }).filter(function(k) { return z.secili.has(k); });
        try { localStorage.setItem(PDF_ANAHTAR, JSON.stringify(bolumler)); } catch (x) {}
        z.gonderiliyor = true; govdeCiz();
        try {
            const r = await cuFetch(UC + 'gunluk_rapor_pdf', { method: 'POST', cache: 'no-store', credentials: 'same-origin', headers: { 'Content-Type': 'application/json' },
                body: JSON.stringify({ rapor: duzenliRapor(), bolumler: bolumler.join(','), duzen: duzenSayilari() }) });
            if (!r.ok) { let m = 'PDF hazırlanamadı (' + r.status + ').'; try { m = (await r.json()).error || m; } catch (x) {} throw new Error(m); }
            const ad = (/filename="([^"]+)"/.exec(r.headers.get('Content-Disposition') || '') || [])[1] || 'Gunluk_Is_Raporu.pdf';
            const url = URL.createObjectURL(await r.blob());
            const a = e('a', { href: url, download: ad, 'data-uyap-internal': '1', stil: 'display:none' });
            document.body.appendChild(a); a.click(); a.remove();
            setTimeout(function() { URL.revokeObjectURL(url); }, 30000);
            bildir('PDF indirildi: ' + ad, 'tamam');
            d.duzen = null;
        } catch (x) { bildir(x.message, 'hata'); if (d.duzen === z) z.gonderiliyor = false; }
        govdeCiz();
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
    // 12.12.2026: `#cu-is=<id>` de (soru sorulan onay işi; İş Listesi'nde iş açılır). Saklanan değer "is:<id>" olur.
    async function bagliDosyayiAl() {
        const m = /^#cu-(dosya|is)=(\d{1,15})$/.exec(location.hash || '');
        if (!m) return;
        const hedef = m[1] === 'is' ? 'is:' + m[2] : m[2];
        try { history.replaceState(history.state, '', location.pathname + location.search); } catch (x) {}
        if (await acikSekmeyeGonder(hedef)) {
            bildir((m[1] === 'is' ? 'İş' : 'Dosya') + ', bu tarayıcıda açık olan Çoklu UYAP sekmesinde açıldı; o sekmeye geçebilirsiniz.', 'tamam');
            return;
        }
        try { sessionStorage.setItem(BAG_ANAHTAR, hedef); } catch (x) {}
        bagliDosyayiAc(600);
    }
    function uyapHazir() { return !!(window.__cuDosyaPenceresi && document.getElementById('av-sidebar-wrapper')); }
    function bagliHedefiAc(hedef) {
        const is = /^is:(\d+)$/.exec(String(hedef));
        if (is) { if (window.__cuIsGoster) window.__cuIsGoster(Number(is[1])); else bildir('İş Listesi bu sayfada yok.'); }
        else window.__cuDosyaPenceresi(Number(hedef));
    }
    function bagliDosyayiAc(n) {
        let id = null;
        try { id = sessionStorage.getItem(BAG_ANAHTAR); } catch (x) {}
        if (!id) return;
        if (uyapHazir() && (!/^is:/.test(id) || window.__cuIsGoster)) {
            try { sessionStorage.removeItem(BAG_ANAHTAR); } catch (x) {}
            bagliHedefiAc(id);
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
            const is = /^is:(\d+)$/.exec(String(dosya));
            k.postMessage(is ? { tur: 'rapor-is', is: Number(is[1]), id: id, kaynak: SEKME } : { tur: 'rapor-dosya', dosya: Number(dosya), id: id, kaynak: SEKME });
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
            } else if (m.tur === 'rapor-is' && Number(m.is) > 0) {
                if (!uyapHazir() || !window.__cuIsGoster) return;
                sahiplen(m.id, function() {
                    k.postMessage({ tur: 'alindi', id: m.id });
                    window.__cuIsGoster(Number(m.is));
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
        if (d.suzAcik && !ev.target.closest('.r-suz') && !ev.target.closest('#cu-rapor th') && !ev.target.closest('#cu-rapor-pdf')) suzKapat();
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
