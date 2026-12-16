// ═══════════════════════════════════════════════════════════════════════════════════════
// ÇOKLU UYAP — DAVA TAKİP SÜREÇLERİ SAYFASI (13.12.2026; plan docs/claude-notlar/planlar/dava-takip.md)
// ═══════════════════════════════════════════════════════════════════════════════════════
// Hukuk, idari yargı ve ceza dosyaları (kullanıcı kararı: üçü birden, ayrı sayfa). Veri ofis bilgisayarındaki büro
// veritabanından (/__cu__/veri/is/dava_…; src/dava_api.rs, src/dava_veri.rs). UYAP'a istek atılmaz.
//
// Sekmeler: Dosya Listesi · Duruşmalar · Süreler · Kararlar ve Kanun Yolu · Süre Kuralları (adli tatil dahil).
// Dosyaya tıklayınca sağda dosya paneli: künye, taraflar, sorumlu, duruşmalar, süreler, kararlar; hepsi elle eklenir
// ve düzenlenir. Duruşma ya da süre girilince dosyanın sorumlusuna onay isteyen işler önerilir (İş Listesi →
// "Önerilen işler"). UYAP'tan dava dosyası alma keşiften sonra; o zamana dek "Elle dava dosyası" ile eklenir.
//
// İş Listesi / Büro Belgeleri gibi pencere davranır: sol menüde "Dava Takip Süreçleri", görev çubuğunda kendi düğmesi
// (kaynak 'dava'), küçült / öne getir; öbür sayfalardan biri açılınca bu küçülür. Başka ekranlardan:
// window.__cuDavaAc(dosyaId?).
//
// 15.12.2026 Duruşma listesi UYAP'tan (src/dava_durusma.rs): UYAP oturumu açılınca öğleden önce bir, öğleden sonra bir
// kez sağ altta sorulur ("UYAP'tan alayım mı?"); o yarım günde büroda biri aldıysa sorulmaz. Duruşmalar sekmesinde son
// alım ve "Şimdi UYAP'tan al", altında büroda dosyası olmayan duruşmalar (UYAP'ta aç / Büroya ekle…).
(function() {
    'use strict';
    const anaCerceve = window.__uyapAnaCerceve ? window.__uyapAnaCerceve() : window.top === window;
    if (!anaCerceve || window.__cuDava) return;
    window.__cuDava = true;

    const UC = '/__cu__/veri/is/dava_';
    const ACIK_ANAHTAR = 'cuDavaAcik';
    const SEKME_ANAHTAR = 'cuDavaSekme';

    // ── Yardımcılar ──
    function e(tag, oz, cocuklar) {
        const x = document.createElement(tag);
        if (oz) Object.keys(oz).forEach(function(k) {
            const v = oz[k];
            if (v === undefined || v === null || v === false) return;
            if (k === 'sinif') x.className = v;
            else if (k === 'metin') x.textContent = v;
            else if (k === 'stil') x.setAttribute('style', v);
            else if (k === 'value') x.value = v;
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
    const dar = function() { return !!(window.__cuDar && window.__cuDar()); };
    function gun(iso) { const m = /^(\d{4})-(\d{2})-(\d{2})/.exec(iso || ''); return m ? m[3] + '.' + m[2] + '.' + m[1] : ''; }
    function trKucuk(s) { return String(s || '').toLocaleLowerCase('tr'); }
    function karsilastir(a, b) { return String(a).localeCompare(String(b), 'tr', { numeric: true, sensitivity: 'base' }); }
    function secenek(deger, ad, secili) { const o = e('option', { value: String(deger), metin: ad }); if (String(secili) === String(deger)) o.selected = true; return o; }
    function kalanGun(iso) {
        if (!iso || !d.bugun) return null;
        return Math.round((new Date(iso + 'T00:00:00') - new Date(d.bugun + 'T00:00:00')) / 86400000);
    }

    async function istek(uc, govde) {
        let r;
        try {
            r = await fetch(UC + uc, govde === undefined
                ? { cache: 'no-store', credentials: 'same-origin' }
                : { method: 'POST', cache: 'no-store', credentials: 'same-origin', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(govde) });
        } catch (x) { throw new Error('Ofis bilgisayarına ulaşılamadı.'); }
        let j = null;
        try { j = await r.json(); } catch (x) {}
        if (!j) throw new Error('Ofis bilgisayarından beklenmeyen yanıt (' + r.status + '). Program güncel olmayabilir.');
        if (!j.ok) throw new Error(j.kod === 'E-402' ? 'Büro veritabanı hazır değil (E-402). Ofis bilgisayarında program açık olmalı.' : (j.error || 'İşlem yapılamadı.'));
        return j.veri;
    }

    // ── Stil (Büro Belgeleri ile aynı tema değişkenleri) ──
    function stilKur() {
        if (document.getElementById('cu-dava-stil')) return;
        const css = [
            '#cu-dava{--b-zemin:var(--cu-t-zemin,#f3f4f7);--b-yuzey:var(--cu-t-yuzey,#fff);--b-serit:var(--cu-t-serit,#f5f6fa);',
            '--b-kenar:var(--cu-t-kenar,#dee2e6);--b-yazi:var(--cu-t-yazi,#212529);--b-vurgu:var(--cu-vurgu,#2d4596);',
            '--b-vurgu-koyu:var(--cu-vurgu-koyu,#1f3277);--b-vurgu-zemin:var(--cu-vurgu-zemin,#e8ecf8);',
            '--b-soluk:color-mix(in srgb,var(--b-yazi) 74%,var(--b-yuzey));--b-silik:color-mix(in srgb,var(--b-yazi) 64%,var(--b-yuzey));',
            'position:fixed;z-index:1400;top:var(--cu-nav-yuk,60px);right:0;bottom:var(--cu-cubuk-yuk,44px);left:0;',
            'background:var(--b-zemin);color:var(--b-yazi);font:14px/1.45 "Segoe UI",system-ui,sans-serif;display:flex;flex-direction:column;overflow:hidden}',
            'html[data-cu-tema="gunes"] #cu-dava{--b-vurgu-koyu:var(--cu-vurgu-yazi,#6b4a00)}',
            'html[data-cu-tema="koyu"] #cu-dava{--b-zemin:#1d2130;--b-yuzey:#2a2f40;--b-serit:#262b3b;--b-kenar:#3a4055;--b-yazi:#dedede;',
            '--b-vurgu:#3a55b5;--b-vurgu-koyu:#8ea2e6;--b-vurgu-zemin:#2c3554}',
            '#cu-dava *{box-sizing:border-box}',
            '#cu-dava button,#cu-dava input,#cu-dava select,#cu-dava textarea{font:inherit;color:inherit}',
            '#cu-dava .v-bas{display:flex;align-items:center;gap:14px;padding:14px 22px 10px;flex-wrap:wrap}',
            '#cu-dava .v-bas h1{font-size:19px;margin:0;font-weight:600}',
            '#cu-dava .v-durum{color:var(--b-soluk);font-size:12.5px}',
            '#cu-dava .v-bosluk{flex:1}',
            '#cu-dava .v-d{border:1px solid var(--b-kenar);background:var(--b-yuzey);border-radius:9px;padding:7px 13px;cursor:pointer;white-space:nowrap}',
            '#cu-dava .v-d.ana{background:var(--b-vurgu);border-color:var(--b-vurgu);color:var(--cu-vurgu-uzeri,#fff)}',
            '#cu-dava .v-d.kucuk{padding:4px 9px;font-size:12.5px;border-radius:8px}',
            '#cu-dava .v-d.tehlike{color:#b84444}',
            '#cu-dava .v-d[disabled]{opacity:.55;cursor:default}',
            '#cu-dava .v-d:active,#cu-dava .v-sekmeler button:active{transform:scale(.97);transition:transform 120ms var(--cu-ease-out,ease-out)}',
            '@media (hover:hover) and (pointer:fine){#cu-dava .v-d:hover{border-color:var(--b-vurgu)}#cu-dava tbody tr.v-satir:hover td{background:var(--b-serit)}}',
            '#cu-dava .v-sekmeler{display:flex;gap:2px;padding:0 22px;border-bottom:1px solid var(--b-kenar);overflow-x:auto}',
            '#cu-dava .v-sekmeler button{background:none;border:0;border-bottom:2px solid transparent;padding:8px 12px;color:var(--b-soluk);cursor:pointer;margin-bottom:-1px;white-space:nowrap}',
            '#cu-dava .v-sekmeler button.on{color:var(--b-vurgu-koyu);border-color:var(--b-vurgu);font-weight:600}',
            '#cu-dava .rozet{display:inline-block;min-width:18px;margin-left:6px;padding:0 6px;border-radius:999px;font-size:11px;line-height:18px;text-align:center;background:var(--b-vurgu-zemin);color:var(--b-vurgu-koyu)}',
            '#cu-dava .v-govde{flex:1;display:flex;min-height:0}',
            '#cu-dava .v-ana{flex:1;overflow:auto;padding:12px 22px 22px;min-width:0}',
            '#cu-dava .v-panel{width:440px;flex:none;overflow:auto;border-left:1px solid var(--b-kenar);background:var(--b-yuzey);padding:14px 16px 22px}',
            '#cu-dava .v-arac{display:flex;gap:10px;align-items:center;margin-bottom:10px;flex-wrap:wrap}',
            '#cu-dava input[type=search],#cu-dava input[type=text],#cu-dava input[type=date],#cu-dava input[type=time],#cu-dava input[type=number],#cu-dava select,#cu-dava textarea{',
            'background:var(--b-yuzey);border:1px solid var(--b-kenar);border-radius:9px;padding:6px 9px;min-width:0}',
            '#cu-dava textarea{width:100%;min-height:64px;resize:vertical}',
            '#cu-dava .v-secim{display:inline-flex;border:1px solid var(--b-kenar);border-radius:9px;overflow:hidden}',
            '#cu-dava .v-secim button{border:0;background:var(--b-yuzey);padding:6px 12px;cursor:pointer}',
            '#cu-dava .v-secim button.on{background:var(--b-vurgu);color:var(--cu-vurgu-uzeri,#fff)}',
            '#cu-dava table{width:100%;border-collapse:separate;border-spacing:0;background:var(--b-yuzey);border:1px solid var(--b-kenar);border-radius:12px;overflow:hidden}',
            '#cu-dava th{text-align:left;font-weight:600;font-size:12px;color:var(--b-soluk);background:var(--b-serit);padding:0;white-space:nowrap}',
            '#cu-dava th button{all:unset;display:block;padding:8px 12px;cursor:pointer}',
            '#cu-dava th.suzulu button{color:var(--b-vurgu-koyu)}',
            '#cu-dava td{padding:8px 12px;border-top:1px solid var(--b-kenar);vertical-align:top}',
            '#cu-dava tr.v-satir{cursor:pointer}',
            '#cu-dava tr.v-satir.sec td{background:var(--b-vurgu-zemin)}',
            '#cu-dava .iki{display:-webkit-box;-webkit-line-clamp:2;-webkit-box-orient:vertical;overflow:hidden}',
            '#cu-dava .alt{color:var(--b-soluk);font-size:12.5px}',
            '#cu-dava .nw{white-space:nowrap}',
            '#cu-dava .chip{display:inline-block;padding:1px 8px;border-radius:999px;font-size:12px;font-weight:500;white-space:nowrap;margin:2px 4px 0 0;',
            'background:color-mix(in srgb,var(--r,#8a877e) 16%,var(--b-yuzey));color:color-mix(in srgb,var(--r,#8a877e) 80%,var(--b-yazi))}',
            '#cu-dava .v-bilgi{background:var(--b-yuzey);border:1px dashed var(--b-kenar);border-radius:12px;padding:22px;color:var(--b-soluk);text-align:center}',
            '#cu-dava .v-is{margin:0 18px 10px;padding:10px 14px;border:1px solid var(--b-vurgu);border-radius:12px;background:var(--b-yuzey);display:flex;flex-direction:column;gap:6px}',
            '#cu-dava .v-is:empty{display:none}',
            '#cu-dava .v-is .v-is-eylem{display:flex;gap:8px;flex-wrap:wrap}',
            '#cu-dava .v-is ul{margin:0;padding-left:18px;font-size:12.5px;color:var(--b-soluk)}',
            '#cu-dava .v-cb{display:flex;gap:8px;align-items:center;padding:3px 0;cursor:pointer}',
            '#cu-dava .v-hata{background:color-mix(in srgb,#b84444 12%,var(--b-yuzey));color:color-mix(in srgb,#b84444 80%,var(--b-yazi));border-radius:10px;padding:9px 13px;margin-bottom:12px}',
            '#cu-dava .v-uyap{display:flex;gap:10px;align-items:center;flex-wrap:wrap;margin:0 0 10px;font-size:12.5px;color:var(--b-soluk)}',
            '#cu-dava .v-grup{font-size:14px;font-weight:600;margin:18px 0 6px}',
            '#cu-dava td .v-d{margin:0 4px 2px 0}',
            '#cu-dava .v-etiketler{display:flex;gap:6px;flex-wrap:wrap;margin-bottom:8px}',
            '#cu-dava .v-etiket{display:inline-flex;align-items:center;gap:6px;padding:2px 4px 2px 10px;border-radius:999px;background:var(--b-vurgu-zemin);color:var(--b-vurgu-koyu);font-size:12.5px}',
            '#cu-dava .v-etiket button{all:unset;cursor:pointer;padding:0 6px}',
            '#cu-dava .v-suz{position:fixed;z-index:1500;width:280px;max-height:380px;display:flex;flex-direction:column;gap:6px;padding:8px;border-radius:10px;background:var(--b-yuzey);border:1px solid var(--b-kenar);box-shadow:0 10px 28px rgba(0,0,0,.18)}',
            '#cu-dava .v-suz .sat{display:flex;gap:6px}',
            '#cu-dava .v-suz .liste{overflow:auto;display:flex;flex-direction:column}',
            '#cu-dava .v-suz label{display:flex;gap:6px;align-items:center;padding:3px 4px;cursor:pointer}',
            '#cu-dava .v-panel h2{font-size:16px;margin:0 0 2px}',
            '#cu-dava .v-panel h3{font-size:13.5px;margin:16px 0 6px;display:flex;align-items:center;gap:8px}',
            '#cu-dava .v-panel h3 .v-bosluk{flex:1}',
            '#cu-dava .v-kart{border:1px solid var(--b-kenar);border-radius:10px;padding:8px 10px;margin-bottom:6px}',
            '#cu-dava .v-kart .ust{display:flex;gap:8px;align-items:baseline;flex-wrap:wrap}',
            '#cu-dava .v-kart .ust b{flex:1;min-width:0}',
            '#cu-dava .v-form{display:grid;grid-template-columns:120px 1fr;gap:6px 10px;align-items:center;border:1px solid var(--b-vurgu);background:var(--b-vurgu-zemin);border-radius:10px;padding:10px;margin-bottom:8px}',
            '#cu-dava .v-form .tam{grid-column:1 / -1}',
            '#cu-dava .v-form .eylem{grid-column:1 / -1;display:flex;gap:6px;justify-content:flex-end}',
            '#cu-dava .v-katman{position:absolute;inset:0;z-index:5;display:flex;align-items:flex-start;justify-content:center;padding:50px 16px;background:rgba(0,0,0,.28)}',
            '#cu-dava .v-kutu{width:560px;max-width:100%;max-height:calc(100% - 30px);overflow:auto;background:var(--b-yuzey);border:1px solid var(--b-kenar);border-radius:14px;padding:16px 18px;box-shadow:0 18px 40px rgba(0,0,0,.25)}',
            '#cu-dava .v-kutu h2{font-size:16px;margin:0 0 10px}',
            '#cu-dava .v-kutu .v-form{border:0;background:none;padding:0}',
            '#cu-menu-dava .SidebarLabel{font-weight:600}',
            '#cu-menu-dava.on > li > a{background:var(--cu-vurgu-zemin,#e8ecf8)}',
            // Dar ekran: panel listenin yerine geçer, tablo kartlara döner
            'html.cu-dar #cu-dava .v-bas{padding:10px 12px}',
            'html.cu-dar #cu-dava .v-sekmeler{padding:0 8px}',
            'html.cu-dar #cu-dava .v-ana{padding:10px 12px}',
            'html.cu-dar #cu-dava.panel-acik .v-ana{display:none}',
            'html.cu-dar #cu-dava .v-panel{width:100%;border-left:0}',
            'html.cu-dar #cu-dava table,html.cu-dar #cu-dava tbody,html.cu-dar #cu-dava tr,html.cu-dar #cu-dava td{display:block;width:100%}',
            'html.cu-dar #cu-dava thead{display:none}',
            'html.cu-dar #cu-dava tr.v-satir{border-top:1px solid var(--b-kenar);padding:6px 0}',
            'html.cu-dar #cu-dava td{border-top:0;padding:2px 12px}',
            'html.cu-dar #cu-dava td[data-b]::before{content:attr(data-b) ": ";color:var(--b-soluk);font-size:12px}',
            'html.cu-dar #cu-dava .iki{-webkit-line-clamp:unset;display:block}',
            'html.cu-dar #cu-dava .v-form{grid-template-columns:1fr}',
            '@media (prefers-reduced-motion:reduce){#cu-dava *{transition:none!important}}',
        ].join('\n');
        // Dosya penceresinden açılan form (window.__cuDavaFormu) bu sayfanın kökü dışında, kendi kökünde (#cu-dava-form)
        // durur: aynı kurallar o kök için de üretilir; kök saydam, yalnız katmanı tıklanır (15.12.2026).
        const formCss = css.replace(/#cu-dava(?![-\w])/g, '#cu-dava-form')
            + '\n#cu-dava-form{z-index:1500;background:transparent;pointer-events:none}\n#cu-dava-form .v-katman{pointer-events:auto}';
        document.head.appendChild(e('style', { id: 'cu-dava-stil', metin: css + '\n' + formCss }));
    }

    // ── Durum ──
    const d = {
        sekme: (function() { try { return sessionStorage.getItem(SEKME_ANAHTAR) || 'dosya'; } catch (x) { return 'dosya'; } })(),
        sabit: null, kisiler: [], ben: null, bugun: '', veri: {}, yargi: '', ara: '', suz: {}, sira: {}, hata: '',
        dosya: null, panel: null, form: null, suzAcik: null, kurallar: [], tatil: []
    };
    let kok = null, anaEl = null, panelEl = null, gorunum = 'kapali';

    function durumSakla() {
        try {
            if (gorunum === 'kapali') sessionStorage.removeItem(ACIK_ANAHTAR);
            else sessionStorage.setItem(ACIK_ANAHTAR, gorunum === 'acik' ? '1' : 'k');
        } catch (x) {}
    }

    // ── Menü girişi (İcra Takip Süreçleri'nin altında) ──
    function menuGirisi() {
        const yan = document.getElementById('av-sidebar-wrapper');
        if (!yan || document.getElementById('cu-menu-dava')) return;
        const ust = yan.querySelector('.sidebar-top-part') || yan.firstElementChild || yan;
        const ul = e('ul', { id: 'cu-menu-dava', sinif: 'menu-list' + (gorunum === 'acik' ? ' on' : '') }, [
            e('li', { sinif: 'SidebarLink' }, [
                e('a', { href: '#', title: 'Hukuk, idari yargı ve ceza dosyaları: duruşmalar, süreler, kararlar',
                         onclick: function(ev) { ev.preventDefault(); ac(); } },
                  [e('span', { sinif: 'SidebarLabel', metin: 'Dava Takip Süreçleri' })])
            ])
        ]);
        const icra = document.getElementById('cu-menu-icra');
        if (icra && icra.parentNode === ust) ust.insertBefore(ul, icra.nextSibling); else ust.insertBefore(ul, ust.firstChild);
    }

    // ── Pencere ──
    function yerlestir() {
        if (!kok) return;
        const ic = document.getElementById('page-content-wrapper');
        let sol = 0;
        if (ic && !dar()) sol = Math.max(0, Math.round(ic.getBoundingClientRect().left));
        if (kok.style.left !== sol + 'px') kok.style.left = sol + 'px';
    }
    const sayfalar = window.__cuSayfalar = window.__cuSayfalar || {};
    sayfalar['dava'] = function() { if (gorunum === 'acik') kucult(); };
    function digerSayfalariIndir() {
        Object.keys(sayfalar).forEach(function(k) { if (k !== 'dava') try { sayfalar[k](); } catch (x) {} });
    }
    function ac() {
        stilKur();
        gorunum = 'acik';
        durumSakla();
        if (!kok) {
            kok = e('div', { id: 'cu-dava', role: 'region', 'aria-label': 'Dava Takip Süreçleri' });
            document.body.appendChild(kok);
            ciz();
            ilkYukle();
            kurallariAl();
            isYokla();
        }
        digerSayfalariIndir();
        kok.style.display = '';
        const m = document.getElementById('cu-menu-dava');
        if (m) m.classList.add('on');
        yerlestir();
        gorevGuncelle(true);
    }
    function kucult() {
        if (gorunum === 'kapali') return;
        gorunum = 'kucuk';
        durumSakla();
        suzKapat();
        if (kok) kok.style.display = 'none';
        const m = document.getElementById('cu-menu-dava');
        if (m) m.classList.remove('on');
        gorevGuncelle(true);
    }
    function kapat() {
        gorunum = 'kapali';
        durumSakla();
        suzKapat();
        if (kok) kok.remove();
        kok = null; anaEl = null; panelEl = null; d.dosya = null; d.panel = null; d.form = null;
        const m = document.getElementById('cu-menu-dava');
        if (m) m.classList.remove('on');
        gorevGuncelle(true);
    }
    let gorevImza = null;
    function gorevTikla() { if (gorunum === 'acik') kucult(); else ac(); }
    function gorevGuncelle(zorla) {
        if (!window.CU || !window.CU.gorev) return;
        if (!zorla && gorunum === gorevImza) return;
        gorevImza = gorunum;
        if (gorunum === 'kapali') { window.CU.gorev.ayarla([], 'dava'); return; }
        window.CU.gorev.ayarla([{
            kimlik: 'dava', ad: 'Dava Takip', ikon: '⚖', on: gorunum === 'acik', kucuk: gorunum !== 'acik',
            tikla: gorevTikla, kapat: kapat,
            menu: function() { return [[[gorunum === 'acik' ? 'Küçült' : 'Öne getir', gorevTikla]]]; },
        }], 'dava');
    }

    // ── Yükleme ──
    async function ilkYukle() {
        try {
            const ben = await fetch('/__cu__/veri/is/ben', { cache: 'no-store', credentials: 'same-origin' }).then(function(r) { return r.json(); });
            if (ben && ben.ok) { d.ben = ben.veri.ben; d.kisiler = ben.veri.kisiler || []; }
            d.sabit = await istek('sabitler');
            d.bugun = d.sabit.bugun;
        } catch (x) { d.hata = x.message; }
        yukle();
    }
    async function yukle() {
        if (!kok) return;
        d.hata = '';
        try {
            if (d.sekme === 'dosya') {
                d.veri.dosya = await istek('dosyalar' + (d.yargi !== '' ? '?yargi=' + d.yargi : ''));
                // Çok avukatlı oturum: "Avukat" sütunu yalnız büroda birden çok avukat varken (görev çubuğundaki liste).
                const av = window.CU && window.CU.avukat ? await window.CU.avukat.liste().catch(function() { return null; }) : null;
                d.avukatCoklu = !!(av && av.avukatlar && av.avukatlar.length > 1);
            }
            else if (d.sekme === 'durusma') {
                d.veri.durusma = await istek('durusmalar' + (d.durusmaGecmis ? '' : '?ilk=' + (d.bugun || '')));
                try { const j = await dsIstek(''); dsT = j.tarama; dsDurum = j.durum; } catch (x) {}
                try { d.veri.uyapDisi = (await dsIstek('/buroda_olmayan')).liste || []; } catch (x) { d.veri.uyapDisi = []; }
            }
            else if (d.sekme === 'sure') d.veri.sure = await istek('sureler' + (d.sureHepsi ? '?hepsi=1' : ''));
            else if (d.sekme === 'karar') d.veri.karar = await istek('kararlar');
            else if (d.sekme === 'kural') { d.kurallar = await istek('kurallar'); d.tatil = await istek('adli_tatil'); }
        } catch (x) { d.hata = x.message; }
        anaCiz();
        durumYaz();
    }
    function durumYaz() {
        const el = document.getElementById('cu-dava-durum');
        if (!el) return;
        const l = d.veri.dosya;
        el.textContent = l ? l.length + ' dava dosyası' : '';
    }

    // ── Çizim ──
    function ciz() {
        if (!kok) return;
        bos(kok);
        kok.appendChild(e('div', { sinif: 'v-bas' }, [
            e('h1', { metin: 'Dava Takip Süreçleri' }), e('div', { sinif: 'v-durum', id: 'cu-dava-durum' }), e('div', { sinif: 'v-bosluk' }),
            e('button', { sinif: 'v-d ana', metin: 'Dosya listesini UYAP\'tan al…', title: 'UYAP\'taki mahkeme, CBS ve arabuluculuk dosyalarınızı büroya alır. Önce yargı türlerini seçersiniz.', onclick: listeKutusu }),
            e('button', { sinif: 'v-d', metin: '+ Elle dava dosyası', title: 'UYAP\'tan almadan dava dosyası ekle (mahkeme, esas no, taraflar)', onclick: elleDosyaKutusu }),
            e('button', { sinif: 'v-d', metin: '–', title: 'Görev çubuğuna küçült', 'aria-label': 'Küçült', stil: 'min-width:38px;font-weight:700', onclick: kucult }),
            e('button', { sinif: 'v-d', metin: 'Kapat', title: 'Sayfayı kapat (görev çubuğundan da çıkar)', onclick: kapat })
        ]));
        kok.appendChild(e('div', { sinif: 'v-is', id: 'cu-dava-is', role: 'status' }));
        isCiz();
        const sekmeler = [['dosya', 'Dosya Listesi'], ['durusma', 'Duruşmalar'], ['sure', 'Süreler'], ['karar', 'Kararlar ve Kanun Yolu'], ['kural', 'Süre Kuralları']];
        kok.appendChild(e('div', { sinif: 'v-sekmeler', role: 'tablist' }, sekmeler.map(function(s) {
            return e('button', { sinif: d.sekme === s[0] ? 'on' : '', role: 'tab', 'aria-selected': d.sekme === s[0] ? 'true' : 'false', metin: s[1],
                onclick: function() { d.sekme = s[0]; try { sessionStorage.setItem(SEKME_ANAHTAR, s[0]); } catch (x) {} suzKapat(); ciz(); yukle(); } });
        })));
        anaEl = e('div', { sinif: 'v-ana' });
        panelEl = e('aside', { sinif: 'v-panel', 'aria-label': 'Dosya' });
        kok.appendChild(e('div', { sinif: 'v-govde' }, [anaEl, panelEl]));
        anaCiz();
        panelCiz();
    }

    // ── Süzgeçli tablo (her listede sütun başlığı süzgeci ve sıralama; DESIGN.md) ──
    function hucreDegeri(c, x) { return String(c.d(x) == null ? '' : c.d(x)); }
    function suzgectenGecer(ad, x, sutunlar) {
        const s = d.suz[ad] || {};
        return Object.keys(s).every(function(k) { const c = sutunlar.find(function(y) { return y.k === k; }); return !c || s[k].has(hucreDegeri(c, x)); });
    }
    function tablo(ad, sutunlar, satirlar, tikla, seciliId) {
        d.suz[ad] = d.suz[ad] || {};
        const ara = trKucuk(d.ara);
        let l = satirlar.filter(function(x) {
            return suzgectenGecer(ad, x, sutunlar) && (!ara || sutunlar.some(function(c) { return c.d && trKucuk(hucreDegeri(c, x)).indexOf(ara) >= 0; }));
        });
        const sr = d.sira[ad];
        if (sr) {
            const c = sutunlar.find(function(y) { return y.k === sr.k; });
            if (c) { const f = c.s || c.d; l = l.slice().sort(function(a, b) { return karsilastir(f(a) == null ? '' : f(a), f(b) == null ? '' : f(b)) * sr.yon; }); }
        }
        const kap = e('div');
        etiketler(kap, ad, sutunlar);
        const bas = e('tr', null, sutunlar.map(function(c) {
            const suzulu = !!d.suz[ad][c.k], sirali = sr && sr.k === c.k;
            if (!c.d) return e('th', null, [e('button', { type: 'button', tabindex: '-1', stil: 'cursor:default' }, [c.ad])]);
            return e('th', { sinif: suzulu ? 'suzulu' : '' }, [e('button', { type: 'button', title: 'Süz ve sırala', 'aria-haspopup': 'true',
                onclick: function(ev) { suzAc(ad, c, satirlar, ev.currentTarget); } },
                [c.ad, suzulu ? ' ⏷' : '', sirali ? (sr.yon > 0 ? ' ▲' : ' ▼') : ''])]);
        }));
        const govde = l.length ? l.map(function(x) {
            return e('tr', { sinif: 'v-satir' + (seciliId != null && (x.dosya != null ? x.dosya : x.id) === seciliId ? ' sec' : ''), onclick: function() { if (tikla) tikla(x); } },
                sutunlar.map(function(c) { const h = c.h(x); if (c.d && !h.hasAttribute('data-b')) h.setAttribute('data-b', c.ad); return h; }));
        }) : [e('tr', null, [e('td', { colspan: String(sutunlar.length), sinif: 'alt', metin: satirlar.length ? 'Süzgece uyan satır yok.' : 'Kayıt yok.' })])];
        kap.appendChild(e('table', null, [e('thead', null, [bas]), e('tbody', null, govde)]));
        return kap;
    }
    function etiketler(kap, ad, sutunlar) {
        const s = d.suz[ad] || {};
        const l = Object.keys(s).map(function(k) {
            const c = sutunlar.find(function(y) { return y.k === k; });
            const v = Array.from(s[k]);
            return e('span', { sinif: 'v-etiket' }, [(c ? c.ad : k) + ': ' + (v.length ? v.slice(0, 3).map(function(x) { return x || '(boş)'; }).join(', ') + (v.length > 3 ? ' +' + (v.length - 3) : '') : 'hiçbiri'),
                e('button', { type: 'button', title: 'Süzgeci kaldır', 'aria-label': 'Süzgeci kaldır', metin: '✕', onclick: function() { delete s[k]; anaCiz(); } })]);
        });
        if (l.length) kap.appendChild(e('div', { sinif: 'v-etiketler' }, l));
    }
    function suzKapat() { if (d.suzAcik) d.suzAcik.el.remove(); d.suzAcik = null; }
    function suzAc(ad, c, satirlar, dugme) {
        if (d.suzAcik && d.suzAcik.ad === ad && d.suzAcik.k === c.k) { suzKapat(); return; }
        suzKapat();
        const degerler = Array.from(new Set(satirlar.map(function(x) { return hucreDegeri(c, x); }))).sort(karsilastir);
        const secili = d.suz[ad][c.k] ? new Set(d.suz[ad][c.k]) : new Set(degerler);
        const kutu = e('div', { sinif: 'v-suz', role: 'dialog', 'aria-label': c.ad + ' süzgeci' });
        const ara = e('input', { type: 'search', placeholder: 'Ara', 'aria-label': 'Değer ara' });
        const liste = e('div', { sinif: 'liste' });
        const uygula = function() { if (secili.size === degerler.length) delete d.suz[ad][c.k]; else d.suz[ad][c.k] = new Set(secili); anaCiz(true); };
        const listeCiz = function() {
            bos(liste);
            const y = trKucuk(ara.value.trim());
            const gorunen = degerler.filter(function(v) { return !y || trKucuk(v).indexOf(y) >= 0; });
            const tum = e('input', { type: 'checkbox' });
            tum.checked = gorunen.every(function(v) { return secili.has(v); });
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
        const sirala = function(yon) { d.sira[ad] = { k: c.k, yon: yon }; suzKapat(); anaCiz(); };
        kutu.appendChild(e('div', { sinif: 'sat' }, [
            e('button', { sinif: 'v-d kucuk', type: 'button', metin: 'A → Z', onclick: function() { sirala(1); } }),
            e('button', { sinif: 'v-d kucuk', type: 'button', metin: 'Z → A', onclick: function() { sirala(-1); } }),
            e('button', { sinif: 'v-d kucuk', type: 'button', metin: 'Kapat', onclick: suzKapat })]));
        kutu.appendChild(ara);
        kutu.appendChild(liste);
        listeCiz();
        kok.appendChild(kutu);
        const r = dugme.getBoundingClientRect();
        kutu.style.top = Math.min(r.bottom + 4, window.innerHeight - 390) + 'px';
        kutu.style.left = Math.max(8, Math.min(r.left, window.innerWidth - 292)) + 'px';
        d.suzAcik = { ad: ad, k: c.k, el: kutu };
        ara.focus();
    }

    // Ortak sütunlar
    function kunyeOf(x) { return x.kunye || x; }
    function dosyaHucre(x) {
        const k = kunyeOf(x);
        return e('td', { 'data-b': 'Dosya' }, [e('div', { sinif: 'iki', title: k.mahkeme || '', metin: k.mahkeme || '' }), e('div', { sinif: 'nw', metin: (k.dosya_no || '') + (k.elle ? ' · elle' : '') })]);
    }
    function tarafMetni(x) { return (kunyeOf(x).taraflar || []).map(function(t) { return t.rol + ': ' + t.ad; }).join(' · '); }
    function tarafHucre(x) { const m = tarafMetni(x); return e('td', { 'data-b': 'Taraflar' }, [e('div', { sinif: 'iki', title: m, metin: m })]); }
    // Dosyada vekil avukatlarımız (çok avukatlı oturum, 14.12.2026): sunucu satıra çiplerini koyar (`avukatlar`); süzgeç
    // ve sıralama adlarla. Yetkisiz avukatların dosyaları sunucudan hiç gelmez.
    function avukatAdlari(x) { return (x.avukatlar || []).map(function(a) { return a.etiket; }).join(', '); }
    const S_AVUKAT = { k: 'avukat', ad: 'Avukat', d: function(x) { return avukatAdlari(x) || '(avukatı bilinmiyor)'; },
        h: function(x) {
            const l = x.avukatlar || [];
            if (!l.length) return e('td', { sinif: 'nw alt', metin: '—', title: 'Dosyanın avukatı henüz bilinmiyor' });
            return e('td', { sinif: 'nw', title: avukatAdlari(x) }, l.map(function(a) {
                const r = window.CU && window.CU.avukat ? window.CU.avukat.rozet(a) : e('span', { metin: a.kisa });
                r.style.marginRight = '3px';
                return r;
            }));
        } };
    const S_DOSYA = { k: 'dosya', ad: 'Dosya', d: function(x) { const k = kunyeOf(x); return (k.mahkeme || '') + ' ' + (k.dosya_no || ''); }, h: dosyaHucre };
    const S_YARGI = { k: 'yargi', ad: 'Yargı', d: function(x) { return kunyeOf(x).yargi || ''; }, h: function(x) { return e('td', { sinif: 'nw', metin: kunyeOf(x).yargi || '' }); } };
    const S_TARAF = { k: 'taraf', ad: 'Taraflar', d: tarafMetni, h: tarafHucre };
    function kalanChip(iso, gecmisRenk) {
        const n = kalanGun(iso);
        if (n === null) return null;
        const r = n < 0 ? (gecmisRenk || '#8a877e') : n <= 3 ? '#b84444' : n <= 7 ? '#b8901f' : '#3f8f5a';
        return e('span', { sinif: 'chip', stil: '--r:' + r, metin: n < 0 ? (-n) + ' gün geçti' : n === 0 ? 'bugün' : n + ' gün' });
    }
    // Satıra tıklayınca dosya penceresi (icra.js dava kipi; 15.12.2026). Pencere kapanınca bu sayfaya dönülür.
    // Pencere yoksa (eski kurulum) sağdaki panel.
    function dosyaTikla(x) { pencereAc(x.dosya != null ? x.dosya : x.id); }
    function pencereAc(id) {
        if (window.__cuDosyaPenceresi) { window.__cuDosyaPenceresi(id, function() { ac(); yukle(); }); return; }
        dosyaAc(id);
    }

    function anaCiz(yalnizListe) {
        if (!anaEl) return;
        if (!yalnizListe) suzKapat();
        bos(anaEl);
        if (d.hata) anaEl.appendChild(e('div', { sinif: 'v-hata', metin: d.hata }));
        const arama = e('input', { type: 'search', placeholder: 'Listede ara', value: d.ara, 'aria-label': 'Listede ara', stil: 'flex:1;max-width:360px' });
        arama.addEventListener('input', function() { d.ara = arama.value; const s = arama.selectionStart; anaCiz(true); const y = anaEl.querySelector('input[type=search]'); if (y) { y.focus(); try { y.setSelectionRange(s, s); } catch (x) {} } });
        if (d.sekme === 'dosya') dosyaListesi(arama);
        else if (d.sekme === 'durusma') durusmaListesi(arama);
        else if (d.sekme === 'sure') sureListesi(arama);
        else if (d.sekme === 'karar') kararListesi(arama);
        else kuralSekmesi();
    }

    function dosyaListesi(arama) {
        const yargiSec = e('div', { sinif: 'v-secim', role: 'group', 'aria-label': 'Yargı türü' }, [['', 'Hepsi']].concat(((d.sabit && d.sabit.yargi) || []).map(function(y) { return [String(y.kod), y.ad]; })).map(function(y) {
            return e('button', { type: 'button', sinif: d.yargi === y[0] ? 'on' : '', metin: y[1], onclick: function() { d.yargi = y[0]; yukle(); } });
        }));
        anaEl.appendChild(e('div', { sinif: 'v-arac' }, [yargiSec, arama]));
        const l = d.veri.dosya;
        if (!l) { anaEl.appendChild(e('div', { sinif: 'alt', metin: 'Yükleniyor…' })); return; }
        if (!l.length && !d.hata) {
            anaEl.appendChild(e('div', { sinif: 'v-bilgi' }, [e('div', { metin: 'Büroda henüz dava dosyası yok.' }),
                e('div', { sinif: 'alt', stil: 'margin:6px 0 10px', metin: 'UYAP\'taki dosyalarınızı "Dosya listesini UYAP\'tan al" ile büroya alabilir ya da elle ekleyebilirsiniz.' }),
                e('div', { stil: 'display:flex;gap:8px;justify-content:center;flex-wrap:wrap' }, [
                    e('button', { sinif: 'v-d ana', type: 'button', metin: 'Dosya listesini UYAP\'tan al…', onclick: listeKutusu }),
                    e('button', { sinif: 'v-d', type: 'button', metin: '+ Elle dava dosyası', onclick: elleDosyaKutusu })])]));
            return;
        }
        anaEl.appendChild(tablo('dosya', [
            S_DOSYA,
            { k: 'durusma', ad: 'Sıradaki duruşma', d: function(x) { return gun(x.sonraki_durusma); }, s: function(x) { return x.sonraki_durusma || '9999'; },
              h: function(x) { return e('td', { sinif: 'nw' }, [gun(x.sonraki_durusma) || '—', ' ', x.sonraki_durusma ? kalanChip(x.sonraki_durusma) : null]); } },
            { k: 'sure', ad: 'En yakın süre', d: function(x) { return gun(x.en_yakin_sure); }, s: function(x) { return x.en_yakin_sure || '9999'; },
              h: function(x) { return e('td', { sinif: 'nw' }, [gun(x.en_yakin_sure) || '—', ' ', x.en_yakin_sure ? kalanChip(x.en_yakin_sure, '#b84444') : null]); } },
            { k: 'oneri', ad: 'Öneri', d: function(x) { return x.oneri ? 'Onay bekliyor' : ''; }, h: function(x) { return e('td', null, [x.oneri ? e('span', { sinif: 'chip', stil: '--r:#3f7fa3', metin: x.oneri + ' öneri' }) : null]); } },
            { k: 'konu', ad: 'Dava / suç', d: function(x) { return x.konu || ''; }, h: function(x) { return e('td', null, [e('div', { sinif: 'iki', title: x.konu || '', metin: x.konu || '' })]); } },
            { k: 'sorumlu', ad: 'Sorumlu', d: function(x) { return x.sorumlu || ''; }, h: function(x) { return e('td', { sinif: 'nw', metin: x.sorumlu || '—' }); } },
            d.avukatCoklu ? S_AVUKAT : null,
            S_YARGI, S_TARAF,
        ].filter(Boolean), l, function(x) { pencereAc(x.id); }, d.dosya));
    }
    function durusmaListesi(arama) {
        anaEl.appendChild(e('div', { sinif: 'v-arac' }, [e('div', { sinif: 'v-secim', role: 'group' }, [[false, 'Bugünden sonra'], [true, 'Geçmiş dahil']].map(function(y) {
            return e('button', { type: 'button', sinif: !!d.durusmaGecmis === y[0] ? 'on' : '', metin: y[1], onclick: function() { d.durusmaGecmis = y[0]; yukle(); } });
        })), arama]));
        anaEl.appendChild(e('div', { sinif: 'v-uyap', id: 'cu-dava-ds' }));
        seritCiz();
        const l = d.veri.durusma;
        if (!l) { anaEl.appendChild(e('div', { sinif: 'alt', metin: 'Yükleniyor…' })); return; }
        anaEl.appendChild(tablo('durusma', [
            { k: 'tarih', ad: 'Tarih', d: function(x) { return gun(x.tarih); }, s: function(x) { return x.tarih + (x.saat || ''); },
              h: function(x) { return e('td', { sinif: 'nw' }, [gun(x.tarih) + (x.saat ? ' ' + x.saat : ''), ' ', x.durum === 'bekliyor' ? kalanChip(x.tarih) : null]); } },
            S_DOSYA,
            { k: 'tur', ad: 'Tür', d: function(x) { return x.tur_etiket; }, h: function(x) { return e('td', { sinif: 'nw', metin: x.tur_etiket }); } },
            { k: 'durum', ad: 'Durum', d: function(x) { return x.durum_etiket + (x.uyap_gorunmuyor ? ' · UYAP listesinde yok' : ''); }, h: function(x) { return e('td', null, [
                e('span', { sinif: 'chip', stil: '--r:' + ({ bekliyor: '#3f7fa3', yapildi: '#3f8f5a', ertelendi: '#b8901f' }[x.durum] || '#8a877e'), metin: x.durum_etiket,
                    title: x.uyap_sonuc ? 'UYAP: ' + x.uyap_sonuc : null }),
                x.uyap_gorunmuyor ? e('span', { sinif: 'chip', stil: '--r:#b8901f', metin: 'UYAP listesinde yok',
                    title: 'Son alımda UYAP\'ın duruşma listesinde görünmedi: ertelenmiş ya da düşmüş olabilir. Dosyayı denetleyin.' }) : null]); } },
            { k: 'yer', ad: 'Yer', d: function(x) { return x.yer; }, h: function(x) { return e('td', { metin: x.yer || '' }); } },
            S_YARGI, S_TARAF,
        ], l, dosyaTikla, d.dosya));
        const dis = d.veri.uyapDisi || [];
        if (!dis.length) return;
        anaEl.appendChild(e('div', { sinif: 'v-grup', metin: 'Büroda dosyası olmayan duruşmalar (' + dis.length + ')' }));
        anaEl.appendChild(e('div', { sinif: 'alt', stil: 'margin-bottom:6px', metin: 'UYAP\'ın duruşma listesinde var, büroda dava dosyası yok. "Büroya ekle…" künyeyi bu satırdan yazar; UYAP\'a istek gitmez. Aynı mahkeme ve esas numaralı elle kayıt varsa onunla birleşir.' }));
        const ad = function(x) { return (x.taraflar || []).map(function(t) { return t.isim; }).filter(Boolean).join(', '); };
        anaEl.appendChild(tablo('uyapdisi', [
            { k: 'tarih', ad: 'Tarih', d: function(x) { return gun(x.tarih); }, s: function(x) { return x.tarih + x.saat; },
              h: function(x) { return e('td', { sinif: 'nw' }, [gun(x.tarih) + ' ' + x.saat, ' ', kalanChip(x.tarih)]); } },
            { k: 'mahkeme', ad: 'Mahkeme', d: function(x) { return x.mahkeme; }, h: function(x) { return e('td', null, [e('div', { metin: x.mahkeme }), e('div', { sinif: 'alt', metin: x.dosya_no + (x.dosya_tur ? ' · ' + x.dosya_tur : '') })]); } },
            { k: 'tur', ad: 'Tür', d: function(x) { return x.tur; }, h: function(x) { return e('td', { sinif: 'nw' }, [x.tur || '', x.gorunmuyor ? e('div', null, [e('span', { sinif: 'chip', stil: '--r:#b8901f', metin: 'UYAP listesinde yok' })]) : null]); } },
            { k: 'taraf', ad: 'Taraflar', d: ad, h: function(x) { return e('td', null, [e('div', { sinif: 'iki', metin: ad(x) })]); } },
            { k: 'eylem', ad: '', h: function(x) { return e('td', { sinif: 'nw' }, [
                e('button', { sinif: 'v-d kucuk', type: 'button', metin: 'UYAP\'ta aç', onclick: function(ev) { ev.stopPropagation(); uyaptaAc(x.kart); } }),
                x.buroda_dava_disi ? e('span', { sinif: 'alt', title: 'Bu numarayla büroda dava dışı (ör. icra) bir dosya var.', metin: 'büroda başka türde' })
                    : e('button', { sinif: 'v-d kucuk', type: 'button', metin: 'Büroya ekle…', onclick: function(ev) { ev.stopPropagation(); buroyaEkleKutusu(x); } })]); } },
        ], dis, null, null));
    }
    function sureListesi(arama) {
        anaEl.appendChild(e('div', { sinif: 'v-arac' }, [e('div', { sinif: 'v-secim', role: 'group' }, [[false, 'Açık süreler'], [true, 'Hepsi']].map(function(y) {
            return e('button', { type: 'button', sinif: !!d.sureHepsi === y[0] ? 'on' : '', metin: y[1], onclick: function() { d.sureHepsi = y[0]; yukle(); } });
        })), arama]));
        const l = d.veri.sure;
        if (!l) { anaEl.appendChild(e('div', { sinif: 'alt', metin: 'Yükleniyor…' })); return; }
        anaEl.appendChild(tablo('sure', [
            { k: 'son', ad: 'Son gün', d: function(x) { return gun(x.son_gun); }, s: function(x) { return x.son_gun; },
              h: function(x) { return e('td', { sinif: 'nw' }, [gun(x.son_gun), ' ', x.durum === 'acik' ? kalanChip(x.son_gun, '#b84444') : null]); } },
            { k: 'ad', ad: 'Süre', d: function(x) { return x.ad; }, h: function(x) { return e('td', null, [x.ad, x.kural_dogrulanmadi ? e('span', { sinif: 'chip', stil: '--r:#b8901f', title: 'Bu sürenin kuralı henüz kontrol edilmedi (Süre Kuralları)', metin: 'kural kontrol edilmedi' }) : null]); } },
            S_DOSYA,
            { k: 'durum', ad: 'Durum', d: function(x) { return x.durum_etiket; }, h: function(x) { return e('td', null, [e('span', { sinif: 'chip', stil: '--r:' + ({ acik: '#3f7fa3', yapildi: '#3f8f5a', gecti: '#b84444' }[x.durum] || '#8a877e'), metin: x.durum_etiket })]); } },
            { k: 'bas', ad: 'Başlangıç', d: function(x) { return gun(x.baslangic); }, s: function(x) { return x.baslangic; }, h: function(x) { return e('td', { sinif: 'nw', metin: gun(x.baslangic) }); } },
            S_YARGI, S_TARAF,
        ], l, dosyaTikla, d.dosya));
    }
    const KANUN_YOLU = { '': '—', istinaf: 'İstinaf', temyiz: 'Temyiz', itiraz: 'İtiraz', yok: 'Kanun yolu yok' };
    const KARAR_TURU = { nihai: 'Nihai karar', ara: 'Ara karar', istinaf: 'İstinaf kararı', temyiz: 'Temyiz kararı' };
    function kararDurumu(x) {
        if (x.kesinlesme_tarihi) return 'Kesinleşti';
        if (x.kanun_yolu_basvuru) return KANUN_YOLU[x.kanun_yolu] + ' aşamasında';
        if (x.teblig_tarihi) return 'Tebliğ edildi';
        return x.karar_tarihi ? 'Karar verildi' : '';
    }
    function kararListesi(arama) {
        anaEl.appendChild(e('div', { sinif: 'v-arac' }, [arama]));
        const l = d.veri.karar;
        if (!l) { anaEl.appendChild(e('div', { sinif: 'alt', metin: 'Yükleniyor…' })); return; }
        anaEl.appendChild(tablo('karar', [
            { k: 'tarih', ad: 'Karar tarihi', d: function(x) { return gun(x.karar_tarihi); }, s: function(x) { return x.karar_tarihi || ''; }, h: function(x) { return e('td', { sinif: 'nw', metin: gun(x.karar_tarihi) || '—' }); } },
            S_DOSYA,
            { k: 'durum', ad: 'Aşama', d: kararDurumu, h: function(x) { return e('td', null, [e('span', { sinif: 'chip', stil: '--r:' + (x.kesinlesme_tarihi ? '#3f8f5a' : '#3f7fa3'), metin: kararDurumu(x) || '—' })]); } },
            { k: 'tur', ad: 'Tür', d: function(x) { return KARAR_TURU[x.tur] || x.tur; }, h: function(x) { return e('td', { sinif: 'nw', metin: KARAR_TURU[x.tur] || x.tur }); } },
            { k: 'ozet', ad: 'Özet', d: function(x) { return x.ozet; }, h: function(x) { return e('td', null, [e('div', { sinif: 'iki', title: x.ozet, metin: x.ozet })]); } },
            S_YARGI, S_TARAF,
        ], l, dosyaTikla, d.dosya));
    }

    // ── Süre kuralları ve adli tatil ──
    function kuralSekmesi() {
        const yon = d.ben && d.ben.yonetici;
        anaEl.appendChild(e('div', { sinif: 'alt', stil: 'margin-bottom:8px', metin: 'Son gün = başlangıç (tebliğ) + süre; hafta sonu ya da resmî tatile denk gelirse sonraki iş günü. Adli tatile denk gelen süre tatil bitiminden itibaren yazılan gün kadar uzar.' + (yon ? '' : ' Kuralları yalnız yönetici değiştirebilir.') }));
        const adlar = {}; ((d.sabit && d.sabit.yargi) || []).forEach(function(y) { adlar[y.kod] = y.ad; });
        const BIRIM = { gun: 'gün', hafta: 'hafta', ay: 'ay' };
        const satir = function(k) {
            const miktar = e('input', { type: 'number', min: '1', max: '3650', value: String(k.miktar), stil: 'width:70px', disabled: !yon });
            const birim = e('select', { disabled: !yon }, Object.keys(BIRIM).map(function(b) { return secenek(b, BIRIM[b], k.birim); }));
            const uzama = e('input', { type: 'number', min: '0', max: '60', value: k.adli_tatil_uzama_gun == null ? '' : String(k.adli_tatil_uzama_gun), placeholder: 'etkilenmez', stil: 'width:90px', disabled: !yon });
            const aciklama = e('input', { type: 'text', value: k.aciklama, stil: 'width:100%', disabled: !yon });
            return e('tr', null, [
                e('td', { sinif: 'nw', 'data-b': 'Yargı', metin: adlar[k.yargi_turu] || '' }),
                e('td', { 'data-b': 'Süre' }, [k.ad, k.dogrulandi ? null : e('span', { sinif: 'chip', stil: '--r:#b8901f', metin: 'kontrol edilmedi' })]),
                e('td', { sinif: 'nw', 'data-b': 'Uzunluk' }, [miktar, ' ', birim]),
                e('td', { 'data-b': 'Adli tatilde uzama (gün)' }, [uzama]),
                e('td', { 'data-b': 'Dayanak' }, [aciklama]),
                e('td', null, [yon ? e('button', { sinif: 'v-d kucuk' + (k.dogrulandi ? '' : ' ana'), type: 'button', metin: k.dogrulandi ? 'Kaydet' : 'Kontrol ettim, kaydet', onclick: async function() {
                    try {
                        await istek('kural', { id: k.id, ad: k.ad, miktar: Number(miktar.value), birim: birim.value, adli_tatil_uzama_gun: uzama.value === '' ? null : Number(uzama.value), aktif: k.aktif, aciklama: aciklama.value });
                        bildir('Kural kaydedildi.', 'tamam'); yukle();
                    } catch (x) { bildir(x.message, 'hata'); }
                } }) : null])
            ]);
        };
        anaEl.appendChild(e('table', null, [e('thead', null, [e('tr', null, ['Yargı', 'Süre', 'Uzunluk', 'Adli tatilde uzama (gün)', 'Dayanak', ''].map(function(b) { return e('th', null, [e('button', { type: 'button', tabindex: '-1', stil: 'cursor:default' }, [b])]); }))]),
            e('tbody', null, d.kurallar.map(satir))]));
        anaEl.appendChild(e('h3', { stil: 'font-size:14px;margin:18px 0 8px', metin: 'Adli tatil' }));
        anaEl.appendChild(e('table', null, [e('tbody', null, d.tatil.map(function(t) {
            const b = e('input', { type: 'date', value: t.baslangic, disabled: !yon }), s = e('input', { type: 'date', value: t.bitis, disabled: !yon });
            return e('tr', null, [e('td', { sinif: 'nw', metin: String(t.yil) }), e('td', { sinif: 'nw' }, [b, ' – ', s, t.kayitli ? null : e('span', { sinif: 'alt', metin: ' (varsayılan)' })]),
                e('td', null, [yon ? e('button', { sinif: 'v-d kucuk', type: 'button', metin: 'Kaydet', onclick: async function() {
                    try { await istek('adli_tatil', { yil: t.yil, baslangic: b.value, bitis: s.value }); bildir('Adli tatil kaydedildi.', 'tamam'); yukle(); } catch (x) { bildir(x.message, 'hata'); }
                } }) : null])]);
        }))]));
    }

    // ── Dosya paneli ──
    async function dosyaAc(id) {
        d.dosya = id; d.form = null;
        if (kok) kok.classList.add('panel-acik');
        try { d.panel = await istek('dosya?id=' + id); } catch (x) { d.panel = { hata: x.message }; }
        panelCiz();
        anaCiz(true);
    }
    function paneliKapat() { d.dosya = null; d.panel = null; d.form = null; if (kok) kok.classList.remove('panel-acik'); panelCiz(); anaCiz(true); }
    async function paneliTazele() { if (d.dosya != null) { await dosyaAc(d.dosya); } yukle(); if (window.__cuIsOzetTazele) try { window.__cuIsOzetTazele(); } catch (x) {} }
    function panelCiz() {
        if (!panelEl) return;
        bos(panelEl);
        panelEl.style.display = d.dosya == null ? 'none' : '';
        if (d.dosya == null) return;
        const p = d.panel;
        const kapat = e('button', { sinif: 'v-d kucuk', type: 'button', metin: dar() ? '‹ Liste' : 'Kapat', onclick: paneliKapat });
        if (!p) { panelEl.appendChild(e('div', { sinif: 'alt', metin: 'Yükleniyor…' })); return; }
        if (p.hata) { panelEl.appendChild(e('div', { sinif: 'v-hata', metin: p.hata })); panelEl.appendChild(kapat); return; }
        const k = p.kunye || {};
        panelEl.appendChild(e('div', { stil: 'display:flex;gap:8px;align-items:flex-start' }, [e('div', { stil: 'flex:1;min-width:0' }, [
            e('h2', { metin: k.dosya_no || '' }), e('div', { metin: k.mahkeme || '' }),
            e('div', { sinif: 'alt', metin: [k.yargi, k.tur, k.durum, k.konu].filter(Boolean).join(' · ') + (k.elle ? ' · elle eklendi' : '') })]), kapat]));
        // Sorumlu (öneriler ona düşer)
        const sorumlu = e('select', { 'aria-label': 'Sorumlu' }, [secenek('', '— Sorumlu yok —', k.sorumlu_id == null ? '' : k.sorumlu_id)].concat(d.kisiler.map(function(x) { return secenek(x.id, x.ad, k.sorumlu_id); })));
        sorumlu.addEventListener('change', async function() {
            try { await istek('sorumlu', { dosya: d.dosya, sorumlu_id: sorumlu.value ? Number(sorumlu.value) : null }); bildir('Sorumlu değişti; yeni öneriler ona düşer.', 'tamam'); yukle(); } catch (x) { bildir(x.message, 'hata'); }
        });
        panelEl.appendChild(e('div', { stil: 'display:flex;gap:8px;align-items:center;margin-top:8px' }, [e('span', { sinif: 'alt', metin: 'Sorumlu' }), sorumlu]));
        if ((k.taraflar || []).length) {
            panelEl.appendChild(e('h3', { metin: 'Taraflar' }));
            k.taraflar.forEach(function(t) { panelEl.appendChild(e('div', null, [e('span', { sinif: 'alt', metin: t.rol + ': ' }), t.ad])); });
        }
        bolum('Duruşmalar', 'durusma', p.durusmalar, durusmaKarti, durusmaFormu);
        bolum('Süreler', 'sure', p.sureler, sureKarti, sureFormu);
        bolum('Kararlar ve kanun yolu', 'karar', p.kararlar, kararKarti, kararFormu);
    }
    function bolum(baslik, tur, liste, kart, form) {
        panelEl.appendChild(e('h3', null, [baslik, e('span', { sinif: 'v-bosluk' }),
            e('button', { sinif: 'v-d kucuk', type: 'button', metin: '+ Ekle', onclick: function() { d.form = { tur: tur, kayit: null }; panelCiz(); } })]));
        if (d.form && d.form.tur === tur && !d.form.kayit) panelEl.appendChild(form(null));
        if (!liste.length && !(d.form && d.form.tur === tur)) panelEl.appendChild(e('div', { sinif: 'alt', metin: 'Kayıt yok.' }));
        liste.forEach(function(x) {
            if (d.form && d.form.tur === tur && d.form.kayit && d.form.kayit.id === x.id) panelEl.appendChild(form(x));
            else panelEl.appendChild(kart(x));
        });
    }
    function duzenle(tur, x) { return e('button', { sinif: 'v-d kucuk', type: 'button', metin: 'Düzenle', onclick: function() { d.form = { tur: tur, kayit: x }; panelCiz(); } }); }
    function durusmaKarti(x) {
        return e('div', { sinif: 'v-kart' }, [e('div', { sinif: 'ust' }, [e('b', { metin: gun(x.tarih) + (x.saat ? ' ' + x.saat : '') + ' · ' + x.tur_etiket }),
            e('span', { sinif: 'chip', stil: '--r:' + ({ bekliyor: '#3f7fa3', yapildi: '#3f8f5a', ertelendi: '#b8901f' }[x.durum] || '#8a877e'), metin: x.durum_etiket }), duzenle('durusma', x)]),
            x.yer ? e('div', { sinif: 'alt', metin: x.yer }) : null, x.sonuc ? e('div', { metin: x.sonuc }) : null,
            x.ara_karar ? e('div', { sinif: 'alt', metin: 'Ara karar: ' + x.ara_karar }) : null]);
    }
    function sureKarti(x) {
        return e('div', { sinif: 'v-kart' }, [e('div', { sinif: 'ust' }, [e('b', { metin: x.ad }), e('span', { sinif: 'nw', metin: 'Son gün ' + gun(x.son_gun) }),
            x.durum === 'acik' ? kalanChip(x.son_gun, '#b84444') : e('span', { sinif: 'chip', metin: x.durum_etiket }), duzenle('sure', x)]),
            e('div', { sinif: 'alt', metin: 'Başlangıç ' + gun(x.baslangic) + (x.elle_son_gun ? ' · son gün elle (hesaplanan ' + gun(x.hesaplanan_son_gun) + ')' : '') }),
            x.aciklama ? e('div', { sinif: 'alt', metin: x.aciklama }) : null]);
    }
    function kararKarti(x) {
        return e('div', { sinif: 'v-kart' }, [e('div', { sinif: 'ust' }, [e('b', { metin: (KARAR_TURU[x.tur] || x.tur) + (x.karar_tarihi ? ' · ' + gun(x.karar_tarihi) : '') + (x.karar_no ? ' · ' + x.karar_no : '') }),
            e('span', { sinif: 'chip', stil: '--r:' + (x.kesinlesme_tarihi ? '#3f8f5a' : '#3f7fa3'), metin: kararDurumu(x) || '—' }), duzenle('karar', x)]),
            x.ozet ? e('div', { metin: x.ozet }) : null,
            e('div', { sinif: 'alt', metin: [x.teblig_tarihi ? 'Tebliğ ' + gun(x.teblig_tarihi) : '', x.kanun_yolu ? KANUN_YOLU[x.kanun_yolu] + (x.kanun_yolu_basvuru ? ' başvurusu ' + gun(x.kanun_yolu_basvuru) : '') : '',
                x.ust_mahkeme ? x.ust_mahkeme + (x.ust_esas_no ? ' ' + x.ust_esas_no : '') : '', x.kesinlesme_tarihi ? 'Kesinleşme ' + gun(x.kesinlesme_tarihi) : ''].filter(Boolean).join(' · ') })]);
    }
    function alan(etiket, girdi, tam) { return [e('label', { sinif: tam ? 'tam alt' : 'alt', metin: etiket }), tam ? e('div', { sinif: 'tam' }, [girdi]) : girdi]; }
    // Form bağlamı: hangi dosya, yargı türü (süre kuralları), vazgeçince / kaydedince ne olur. Varsayılan bu sayfanın
    // paneli; dosya penceresi kendi bağlamıyla açar (`window.__cuDavaFormu`).
    function panelBaglami() {
        return { dosya: d.dosya, yargi: d.panel && d.panel.yargi_turu,
                 vazgec: function() { d.form = null; panelCiz(); }, bitti: async function() { d.form = null; await paneliTazele(); } };
    }
    function formKutusu(alanlar, kaydet, sil, b) {
        b = b || panelBaglami();
        const vazgec = e('button', { sinif: 'v-d kucuk', type: 'button', metin: 'Vazgeç', onclick: function() { b.vazgec(); } });
        const k = e('button', { sinif: 'v-d kucuk ana', type: 'button', metin: 'Kaydet', onclick: async function() {
            k.disabled = true;
            try { await kaydet(); await b.bitti(); } catch (x) { bildir(x.message, 'hata'); k.disabled = false; }
        } });
        const s = sil ? e('button', { sinif: 'v-d kucuk tehlike', type: 'button', metin: 'Sil', onclick: async function() {
            if (s.dataset.emin !== '1') { s.dataset.emin = '1'; s.textContent = 'Silinsin mi? Yeniden bas'; return; }
            try { await sil(); await b.bitti(); bildir('Silindi.'); } catch (x) { bildir(x.message, 'hata'); }
        } }) : null;
        return e('div', { sinif: 'v-form' }, [].concat.apply([], alanlar).concat([e('div', { sinif: 'eylem' }, [s, e('span', { sinif: 'v-bosluk', stil: 'flex:1' }), vazgec, k])]));
    }
    function durusmaFormu(x, b) {
        x = x || {}; b = b || panelBaglami();
        const tarih = e('input', { type: 'date', value: x.tarih || '' }), saat = e('input', { type: 'time', value: x.saat || '' });
        const tur = e('select', null, ((d.sabit && d.sabit.durusma_turleri) || []).map(function(t) { return secenek(t.kod, t.ad, x.tur || 'durusma'); }));
        const durum = e('select', null, ((d.sabit && d.sabit.durusma_durumlari) || []).map(function(t) { return secenek(t.kod, t.ad, x.durum || 'bekliyor'); }));
        const yer = e('input', { type: 'text', value: x.yer || '', placeholder: 'Salon, adliye' });
        const sonuc = e('textarea', { placeholder: 'Duruşmada ne oldu' }); sonuc.value = x.sonuc || '';
        const ara = e('textarea', { placeholder: 'Ara karar metni' }); ara.value = x.ara_karar || '';
        return formKutusu([alan('Tarih', tarih), alan('Saat', saat), alan('Tür', tur), alan('Durum', durum), alan('Yer', yer), alan('Sonuç', sonuc, true), alan('Ara karar', ara, true),
            [e('div', { sinif: 'tam alt', metin: x.id ? 'Tarih değişirse önerilen ve açılmış işler de kayar.' : 'Kaydedince sorumluya hazırlık, duruşma ve "sonucu yaz" işleri önerilir.' })]],
            async function() {
                await istek('durusma', { id: x.id, dosya: b.dosya, tarih: tarih.value, saat: saat.value, tur: tur.value, durum: durum.value, yer: yer.value, sonuc: sonuc.value, ara_karar: ara.value });
                bildir('Duruşma kaydedildi.', 'tamam');
            }, x.id ? function() { return istek('durusma_sil', { id: x.id }); } : null, b);
    }
    function sureFormu(x, b) {
        x = x || {}; b = b || panelBaglami();
        const yargi = b.yargi;
        const kurallar = (d.kurallarHepsi || []).filter(function(k) { return k.yargi_turu === yargi && k.aktif; });
        const kural = e('select', null, [secenek('', 'Kuralsız (mahkemenin verdiği kesin süre vb.)', x.kural == null ? '' : x.kural)].concat(kurallar.map(function(k) {
            return secenek(k.id, k.ad + ' (' + k.miktar + ' ' + ({ gun: 'gün', hafta: 'hafta', ay: 'ay' }[k.birim]) + ')' + (k.dogrulandi ? '' : ' — kontrol edilmedi'), x.kural);
        })));
        const ad = e('input', { type: 'text', value: x.ad || '', placeholder: 'Kuralsızda zorunlu; kurallıda boş bırakılabilir' });
        const bas = e('input', { type: 'date', value: x.baslangic || '' });
        const elle = e('input', { type: 'date', value: x.elle_son_gun || '' });
        const durum = e('select', null, ((d.sabit && d.sabit.sure_durumlari) || []).map(function(t) { return secenek(t.kod, t.ad, x.durum || 'acik'); }));
        const aciklama = e('textarea', { placeholder: 'Not' }); aciklama.value = x.aciklama || '';
        return formKutusu([alan('Kural', kural), alan('Adı', ad), alan('Başlangıç (tebliğ)', bas), alan('Son gün (elle)', elle), alan('Durum', durum), alan('Not', aciklama, true),
            [e('div', { sinif: 'tam alt', metin: 'Kural seçilirse son gün hesaplanır (tatiller ve adli tatil dahil); elle son gün girilirse o geçerli olur. Son günden 2 iş günü önceye iş önerilir.' })]],
            async function() {
                const v = await istek('sure', { id: x.id, dosya: b.dosya, kural: kural.value ? Number(kural.value) : null, ad: ad.value, baslangic: bas.value, elle_son_gun: elle.value, durum: durum.value, aciklama: aciklama.value });
                bildir('Süre kaydedildi.', 'tamam');
                return v;
            }, x.id ? function() { return istek('sure_sil', { id: x.id }); } : null, b);
    }
    function kararFormu(x, b) {
        x = x || {}; b = b || panelBaglami();
        const tur = e('select', null, Object.keys(KARAR_TURU).map(function(k) { return secenek(k, KARAR_TURU[k], x.tur || 'nihai'); }));
        const kt = e('input', { type: 'date', value: x.karar_tarihi || '' }), no = e('input', { type: 'text', value: x.karar_no || '', placeholder: '2026/123' });
        const ozet = e('textarea', { placeholder: 'Hüküm özeti' }); ozet.value = x.ozet || '';
        const tt = e('input', { type: 'date', value: x.teblig_tarihi || '' });
        const yol = e('select', null, Object.keys(KANUN_YOLU).map(function(k) { return secenek(k, KANUN_YOLU[k], x.kanun_yolu || ''); }));
        const yb = e('input', { type: 'date', value: x.kanun_yolu_basvuru || '' });
        const ust = e('input', { type: 'text', value: x.ust_mahkeme || '', placeholder: 'Bölge adliye / Yargıtay / Danıştay dairesi' });
        const ustNo = e('input', { type: 'text', value: x.ust_esas_no || '' });
        const ks = e('input', { type: 'date', value: x.kesinlesme_tarihi || '' });
        return formKutusu([alan('Tür', tur), alan('Karar tarihi', kt), alan('Karar no', no), alan('Özet', ozet, true), alan('Tebliğ tarihi', tt), alan('Kanun yolu', yol),
            alan('Başvuru tarihi', yb), alan('Üst mahkeme', ust), alan('Üst esas no', ustNo), alan('Kesinleşme', ks),
            [e('div', { sinif: 'tam alt', metin: 'Kanun yolu süresini "Süreler"e tebliğ tarihiyle ekleyin; son gün kuraldan hesaplanır.' })]],
            async function() {
                await istek('karar', { id: x.id, dosya: b.dosya, tur: tur.value, karar_tarihi: kt.value, karar_no: no.value, ozet: ozet.value, teblig_tarihi: tt.value,
                    kanun_yolu: yol.value, kanun_yolu_basvuru: yb.value, ust_mahkeme: ust.value, ust_esas_no: ustNo.value, kesinlesme_tarihi: ks.value });
                bildir('Karar kaydedildi.', 'tamam');
            }, x.id ? function() { return istek('karar_sil', { id: x.id }); } : null, b);
    }

    // ── Elle dava dosyası ──
    // ── Dosya listesini UYAP'tan al (13.12.2026; src/dava_liste.rs) ──
    // UYAP isteği yalnız kullanıcı başlatınca gider; ilerleme, durdurma ve doğrulama bu kutuda. Bitince liste yenilenir.
    const IS_UC = '/__uyap_agent__/dava_liste';
    let isT = null, isZaman = null, tsYukleniyor = null;
    async function isIstek(yol, govde) {
        let r;
        try {
            r = await fetch(IS_UC + yol, govde === undefined ? { cache: 'no-store', credentials: 'same-origin' }
                : { method: 'POST', cache: 'no-store', credentials: 'same-origin', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(govde) });
        } catch (x) { throw new Error('Ofis bilgisayarına ulaşılamadı.'); }
        let j = null;
        try { j = await r.json(); } catch (x) {}
        if (!j) throw new Error('Ofis bilgisayarından beklenmeyen yanıt (' + r.status + '). Program güncel olmayabilir.');
        if (j.error || j.ok === false) throw new Error(j.error || 'İşlem yapılamadı.');
        return j.tarama || null;
    }
    const IS_SUREN = ['sirada', 'calisiyor', 'captcha'];
    async function isYokla() {
        clearTimeout(isZaman);
        const once = isT;
        try { isT = await isIstek(''); } catch (x) { return; }
        isCiz();
        if (isT && IS_SUREN.indexOf(isT.durum) >= 0) { isZaman = setTimeout(isYokla, 1500); return; }
        // Biten iş: liste yenilensin (yalnız bu açılışta biten).
        if (once && IS_SUREN.indexOf(once.durum) >= 0 && kok) { if (d.sekme === 'dosya') yukle(); }
    }
    function tsYukle() {
        if (window.turnstile) return Promise.resolve(window.turnstile);
        if (tsYukleniyor) return tsYukleniyor;
        tsYukleniyor = new Promise(function(res, rej) {
            const sc = document.createElement('script');
            sc.src = 'https://challenges.cloudflare.com/turnstile/v0/api.js?render=explicit';
            sc.async = true;
            sc.onload = function() { res(window.turnstile); };
            sc.onerror = function() { tsYukleniyor = null; rej(new Error('internet bağlantısını denetleyin')); };
            document.head.appendChild(sc);
        });
        return tsYukleniyor;
    }
    function isCiz() {
        const kutu = document.getElementById('cu-dava-is');
        if (!kutu) return;
        const t = isT;
        if (!t || (['bitti', 'iptal', 'hata'].indexOf(t.durum) >= 0 && t.gizle)) { bos(kutu); return; }
        // Doğrulama kutusu açıkken yeniden çizilmez (çözülen kutu kaybolmasın).
        if (t.captcha && kutu.getAttribute('data-captcha') === String(t.captcha.n)) return;
        bos(kutu);
        kutu.removeAttribute('data-captcha');
        const suruyor = IS_SUREN.indexOf(t.durum) >= 0;
        kutu.appendChild(e('div', { stil: 'font-weight:600', metin: suruyor ? 'Dosya listesi UYAP\'tan alınıyor…' : 'Dosya listesi' }));
        kutu.appendChild(e('div', { metin: t.mesaj || '' }));
        if (t.mola_kalan_sn) kutu.appendChild(e('div', { sinif: 'alt', metin: 'UYAP\'ı yormamak için mola: ' + t.mola_kalan_sn + ' sn' }));
        if (t.asama === 'taraf' && t.toplam) kutu.appendChild(e('div', { sinif: 'alt', metin: 'Taraflar: ' + t.i + ' / ' + t.toplam }));
        if ((t.sayilar || []).length) kutu.appendChild(e('div', { sinif: 'alt', metin: t.sayilar.map(function(x) { return x.yargi + ': ' + x.adet; }).join(' · ') }));
        if (t.captcha) {
            kutu.setAttribute('data-captcha', String(t.captcha.n));
            const yer = e('div', { stil: 'min-height:65px' });
            const cevap = async function(jeton) {
                try { isT = await isIstek('/' + t.id + '/captcha', { token: jeton }); } catch (x) { bildir(x.message, 'hata'); }
                kutu.removeAttribute('data-captcha');
                isYokla();
            };
            kutu.appendChild(e('div', { sinif: 'v-hata', metin: t.captcha.mesaj || 'UYAP güvenlik doğrulaması istiyor.' }));
            kutu.appendChild(yer);
            kutu.appendChild(e('div', { sinif: 'v-is-eylem' }, [e('button', { sinif: 'v-d kucuk', type: 'button', metin: 'Yeniden dene', onclick: function() { cevap(null); } })]));
            tsYukle().then(function(ts) { ts.render(yer, { sitekey: t.captcha.site_key, callback: cevap }); })
                .catch(function(x) { yer.appendChild(e('div', { sinif: 'v-hata', metin: 'Güvenlik doğrulaması açılamadı (' + x.message + ').' })); });
        }
        const eylem = [];
        if (suruyor) eylem.push(e('button', { sinif: 'v-d kucuk tehlike', type: 'button', metin: 'Durdur', onclick: async function() {
            try { isT = await isIstek('/' + t.id + '/iptal', {}); } catch (x) { bildir(x.message, 'hata'); } isYokla(); } }));
        if (t.durum === 'onay') {
            if ((t.turler || []).length) kutu.appendChild(e('div', { sinif: 'alt', metin: 'Mahkeme türleri: ' + t.turler.map(function(x) { return x.yargi + ' ' + x.adet; }).join(' · ') }));
            eylem.push(e('button', { sinif: 'v-d kucuk ana', type: 'button', metin: 'Dosya listesini UYAP\'tan al (' + t.tahmin_istek + ' istek, ≈ ' + Math.max(1, Math.ceil((t.tahmin_sn || 0) / 60)) + ' dk)',
                onclick: async function() { try { isT = await isIstek('/' + t.id + '/devam', {}); } catch (x) { bildir(x.message, 'hata'); } isYokla(); } }));
            eylem.push(e('button', { sinif: 'v-d kucuk', type: 'button', metin: 'Vazgeç', onclick: async function() {
                try { isT = await isIstek('/' + t.id + '/iptal', {}); } catch (x) {} if (isT) isT.gizle = true; isCiz(); } }));
        }
        if (t.durum === 'secim') {
            const dk = Math.max(1, Math.round((t.taraf_sure_sn || 0) / 60));
            eylem.push(e('button', { sinif: 'v-d kucuk ana', type: 'button', metin: 'Tarafları al (' + t.taraf_aday + ' dosya, ≈ ' + dk + ' dk)',
                title: 'Tarafı olmayan dosyaların tarafları UYAP\'tan alınır: dosya başına 1 istek.', onclick: async function() {
                    try { isT = await isIstek('/' + t.id + '/taraflar', {}); } catch (x) { bildir(x.message, 'hata'); } isYokla(); } }));
            eylem.push(e('button', { sinif: 'v-d kucuk', type: 'button', metin: 'Şimdi değil', onclick: async function() {
                try { isT = await isIstek('/' + t.id + '/iptal', {}); } catch (x) {} if (isT) isT.gizle = true; isCiz(); } }));
        }
        if (!suruyor && t.durum !== 'secim' && t.durum !== 'onay') eylem.push(e('button', { sinif: 'v-d kucuk', type: 'button', metin: 'Kapat', onclick: function() { t.gizle = true; isCiz(); } }));
        kutu.appendChild(e('div', { sinif: 'v-is-eylem' }, eylem));
        if ((t.uyarilar || []).length) kutu.appendChild(e('details', {}, [e('summary', { metin: t.uyarilar.length + ' uyarı / not' }),
            e('ul', {}, t.uyarilar.map(function(u) { return e('li', { metin: u }); }))]));
    }
    function listeKutusu() {
        if (!kok) return;
        if (isT && IS_SUREN.indexOf(isT.durum) >= 0) { bildir('Dosya listesi zaten alınıyor.'); return; }
        const katman = e('div', { sinif: 'v-katman', onclick: function(ev) { if (ev.target === katman) katman.remove(); } });
        const yargilar = ((d.sabit && d.sabit.yargi) || []).map(function(y) {
            const k = e('input', { type: 'checkbox' }); k.checked = true; k.value = String(y.kod);
            return e('label', { sinif: 'v-cb' }, [k, e('span', { metin: y.ad })]);
        });
        const acik = e('input', { type: 'checkbox' }); acik.checked = true;
        const kapali = e('input', { type: 'checkbox' });
        const basla = e('button', { sinif: 'v-d ana', type: 'button', metin: 'Mahkeme türlerini UYAP\'tan al', onclick: async function() {
            const ys = yargilar.map(function(l) { return l.querySelector('input'); }).filter(function(k) { return k.checked; }).map(function(k) { return Number(k.value); });
            const ds = [acik.checked ? 0 : null, kapali.checked ? 1 : null].filter(function(x) { return x !== null; });
            if (!ys.length) { bildir('En az bir yargı türü seçin.'); return; }
            if (!ds.length) { bildir('Açık ya da kapalı dosyalardan en az birini seçin.'); return; }
            basla.disabled = true;
            try { isT = await isIstek('', { yargilar: ys, durumlar: ds }); katman.remove(); isCiz(); isYokla(); }
            catch (x) { bildir(x.message, 'hata'); basla.disabled = false; }
        } });
        katman.appendChild(e('div', { sinif: 'v-kutu', role: 'dialog', 'aria-modal': 'true', 'aria-label': 'Dosya listesini UYAP\'tan al' }, [
            e('h2', { metin: 'Dosya listesini UYAP\'tan al' }),
            e('div', { sinif: 'alt', stil: 'margin-bottom:8px', metin: 'Vekili olduğunuz dosyalar UYAP\'ta mahkeme türü mahkeme türü aranır ve büroya yazılır. Önce yalnız mahkeme türleri alınır (seçilen yargı türü başına 1 istek); sonra istek sayısı ve süre tahmini gösterilir, onaylarsanız dosyalar alınır. Elle eklediğiniz aynı mahkeme ve esas numaralı dosya UYAP kaydıyla birleşir; duruşma, süre ve işleri korunur.' }),
            e('div', { stil: 'font-weight:600;margin-top:4px', metin: 'Yargı türleri' })].concat(yargilar).concat([
            e('div', { stil: 'font-weight:600;margin-top:8px', metin: 'Dosya durumu' }),
            e('label', { sinif: 'v-cb' }, [acik, e('span', { metin: 'Açık dosyalar (karara çıkmış, istinaf / temyizdekiler dahil)' })]),
            e('label', { sinif: 'v-cb' }, [kapali, e('span', { metin: 'Kapalı dosyalar' })]),
            e('div', { sinif: 'alt', stil: 'margin-top:6px', metin: 'Taraflar bu adımda alınmaz; liste bitince tarafı olmayan dosyalar için ayrıca sorulur (dosya başına 1 istek). CBS, ceza, idari ve arabuluculukta UYAP\'ın yanıtı ilk kez denenecek: sorun olursa uyarılarda yazar.' }),
            e('div', { stil: 'display:flex;gap:8px;justify-content:flex-end;margin-top:12px' }, [
                e('button', { sinif: 'v-d', type: 'button', metin: 'Vazgeç', onclick: function() { katman.remove(); } }), basla])
        ])));
        kok.appendChild(katman);
    }

    function elleDosyaKutusu() {
        if (!kok) return;
        const katman = e('div', { sinif: 'v-katman', onclick: function(ev) { if (ev.target === katman) katman.remove(); } });
        const yargi = e('select', null, ((d.sabit && d.sabit.yargi) || []).map(function(y) { return secenek(y.kod, y.ad, 1); }));
        const mahkeme = e('input', { type: 'text', placeholder: 'ör. İzmir 3. Asliye Hukuk Mahkemesi' });
        const no = e('input', { type: 'text', placeholder: '2026/123' });
        const konu = e('input', { type: 'text', placeholder: 'Dava türü, suç ya da dava konusu' });
        const taraflarEl = e('div', { sinif: 'tam', stil: 'display:flex;flex-direction:column;gap:6px' });
        const tarafSatiri = function(rol) {
            const r = e('select', { 'aria-label': 'Rol' }, ((d.sabit && d.sabit.roller) || []).map(function(x) { return secenek(x.kod, x.ad, rol); }));
            const a = e('input', { type: 'text', placeholder: 'Adı soyadı / unvanı', stil: 'flex:1' });
            const k = e('input', { type: 'checkbox', title: 'Tüzel kişi (şirket, kurum)' });
            const s = e('div', { stil: 'display:flex;gap:6px;align-items:center' }, [r, a, e('label', { sinif: 'alt', stil: 'display:flex;gap:4px;align-items:center' }, [k, 'Kurum']),
                e('button', { sinif: 'v-d kucuk', type: 'button', 'aria-label': 'Satırı kaldır', metin: '✕', onclick: function() { s.remove(); } })]);
            s.deger = function() { return { rol: r.value, ad: a.value, kurum: k.checked }; };
            taraflarEl.appendChild(s);
        };
        const rolleriKur = function() {
            bos(taraflarEl);
            const y = Number(yargi.value);
            if (y === 0) { tarafSatiri('musteki'); tarafSatiri('sanik'); }
            else if (y === 3) { tarafSatiri('musteki'); tarafSatiri('supheli'); }
            else if (y === 25) { tarafSatiri('basvurucu'); tarafSatiri('diger taraf'); }
            else { tarafSatiri('davaci'); tarafSatiri('davali'); }
        };
        yargi.addEventListener('change', rolleriKur);
        rolleriKur();
        const kaydet = e('button', { sinif: 'v-d ana', type: 'button', metin: 'Ekle', onclick: async function() {
            kaydet.disabled = true;
            try {
                const taraflar = Array.from(taraflarEl.children).map(function(s) { return s.deger(); });
                const v = await istek('elle_dosya', { yargi_turu: Number(yargi.value), mahkeme: mahkeme.value, dosya_no: no.value, dava_turu: konu.value, taraflar: taraflar });
                katman.remove();
                bildir('Dava dosyası eklendi; sorumlusu sizsiniz.', 'tamam');
                d.sekme = 'dosya'; ciz(); await yukle(); pencereAc(v.id);
            } catch (x) { bildir(x.message, 'hata'); kaydet.disabled = false; }
        } });
        katman.appendChild(e('div', { sinif: 'v-kutu', role: 'dialog', 'aria-label': 'Elle dava dosyası' }, [
            e('h2', { metin: 'Elle dava dosyası' }),
            e('div', { sinif: 'v-form' }, [].concat(alan('Yargı türü', yargi), alan('Mahkeme', mahkeme), alan('Esas no', no), alan('Dava / suç', konu),
                [e('div', { sinif: 'tam alt', metin: 'Taraflar' }), taraflarEl,
                 e('div', { sinif: 'tam' }, [e('button', { sinif: 'v-d kucuk', type: 'button', metin: '+ Taraf', onclick: function() { tarafSatiri('diger taraf'); } })]),
                 e('div', { sinif: 'tam alt', metin: 'UYAP\'tan büroya alma geldiğinde aynı mahkeme ve esas numaralı dosya bu kayda bağlanır.' })])),
            e('div', { stil: 'display:flex;gap:8px;justify-content:flex-end;margin-top:12px' }, [e('button', { sinif: 'v-d', type: 'button', metin: 'Vazgeç', onclick: function() { katman.remove(); } }), kaydet])]));
        kok.appendChild(katman);
        mahkeme.focus();
    }

    // ── UYAP duruşma listesi (15.12.2026; src/dava_durusma.rs) ──
    // Kullanıcı kararı: kendiliğinden istek yok; UYAP oturumu açılınca öğleden önce bir, öğleden sonra bir kez sorulur.
    // O yarım günde büroda biri listeyi aldıysa hiç sorulmaz. Soru kartı ekranı kapatmaz (giriş zorlaşmasın).
    const DS_UC = '/__uyap_agent__/dava_durusma';
    const DS_SORU = 'cuDurusmaSoru';
    let dsT = null, dsDurum = null, dsZaman = null, dsBakilan = '', dsGoruldu = 0, dsSoru = false, dsKart = false;
    async function dsIstek(yol, govde) {
        let r;
        try {
            r = await fetch(DS_UC + yol, govde === undefined ? { cache: 'no-store', credentials: 'same-origin' }
                : { method: 'POST', cache: 'no-store', credentials: 'same-origin', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(govde) });
        } catch (x) { throw new Error('Ofis bilgisayarına ulaşılamadı.'); }
        let j = null;
        try { j = await r.json(); } catch (x) {}
        if (!j) throw new Error('Ofis bilgisayarından beklenmeyen yanıt (' + r.status + '). Program güncel olmayabilir.');
        if (j.error || j.ok === false) throw new Error(j.error || 'İşlem yapılamadı.');
        return j;
    }
    function yarimAnahtar() {
        const t = new Date();
        return t.getFullYear() + '-' + (t.getMonth() + 1) + '-' + t.getDate() + (t.getHours() >= 12 ? '-os' : '-oo');
    }
    function dsIstekSayisi() { return (dsDurum && dsDurum.istek) || 2; }
    function soruDenetle() {
        if (!document.getElementById('av-sidebar-wrapper')) { dsGoruldu = 0; return; }
        const a = yarimAnahtar();
        if (dsBakilan === a) return;
        if (!dsGoruldu) { dsGoruldu = Date.now(); return; }
        if (Date.now() - dsGoruldu < 4000) return;          // UYAP'ın kendi açılış istekleri bitsin
        dsBakilan = a;
        let sorulan = '';
        try { sorulan = localStorage.getItem(DS_SORU) || ''; } catch (x) {}
        if (sorulan === a) return;
        dsIstek('').then(function(j) {
            dsT = j.tarama; dsDurum = j.durum;
            if (!dsDurum || dsDurum.hata || dsDurum.bu_yarim_alindi) return;
            if (dsT && IS_SUREN.indexOf(dsT.durum) >= 0) return;
            try { localStorage.setItem(DS_SORU, a); } catch (x) {}
            dsSoru = true;
            soruCiz();
        }).catch(function() {});
    }
    async function dsBaslat() {
        dsSoru = false;
        try { dsT = (await dsIstek('', {})).tarama; } catch (x) { bildir(x.message, 'hata'); soruCiz(); return; }
        dsKart = true;
        soruCiz(); seritCiz(); dsYokla();
    }
    async function dsYokla() {
        clearTimeout(dsZaman);
        const once = dsT;
        try { const j = await dsIstek(''); dsT = j.tarama; dsDurum = j.durum; } catch (x) { return; }
        soruCiz(); seritCiz();
        if (dsT && IS_SUREN.indexOf(dsT.durum) >= 0) { dsZaman = setTimeout(dsYokla, 1500); return; }
        if (once && IS_SUREN.indexOf(once.durum) >= 0 && dsT) {
            bildir(dsT.mesaj, dsT.durum === 'bitti' ? 'tamam' : 'hata');
            if (kok && d.sekme === 'durusma') yukle();
        }
    }
    function soruStil() {
        if (document.getElementById('cu-ds-stil')) return;
        const st = document.createElement('style');
        st.id = 'cu-ds-stil';
        st.textContent = [
            '#cu-ds-soru{position:fixed;z-index:1600;right:16px;bottom:calc(var(--cu-cubuk-yuk,44px) + 12px);width:340px;max-width:calc(100vw - 32px);',
            'background:var(--cu-t-yuzey,#fff);color:var(--cu-t-yazi,#212529);border:1px solid var(--cu-t-kenar,#dee2e6);border-radius:12px;padding:12px 14px;',
            'box-shadow:0 12px 30px rgba(0,0,0,.22);font:13.5px/1.45 "Segoe UI",system-ui,sans-serif;animation:cu-ds-gir 200ms var(--cu-ease-out,ease-out)}',
            '@keyframes cu-ds-gir{from{opacity:0;transform:translateY(6px)}}',
            '#cu-ds-soru.cik{opacity:0;transition:opacity 140ms var(--cu-ease-out,ease-out)}',
            '#cu-ds-soru .bas{font-weight:600;margin-bottom:4px}',
            '#cu-ds-soru .alt{font-size:12px;color:color-mix(in srgb,var(--cu-t-yazi,#212529) 72%,var(--cu-t-yuzey,#fff));margin-top:4px}',
            '#cu-ds-soru .hata{color:color-mix(in srgb,#b84444 80%,var(--cu-t-yazi,#212529));margin-top:4px}',
            '#cu-ds-soru .eylem{display:flex;gap:6px;justify-content:flex-end;margin-top:10px;flex-wrap:wrap}',
            '#cu-ds-soru button{font:inherit;border:1px solid var(--cu-t-kenar,#dee2e6);background:var(--cu-t-yuzey,#fff);color:inherit;border-radius:8px;padding:5px 11px;cursor:pointer}',
            '#cu-ds-soru button.ana{background:var(--cu-vurgu,#2d4596);border-color:var(--cu-vurgu,#2d4596);color:var(--cu-vurgu-uzeri,#fff)}',
            '#cu-ds-soru button:active{transform:scale(.97);transition:transform 120ms var(--cu-ease-out,ease-out)}',
            '@media (hover:hover) and (pointer:fine){#cu-ds-soru button:hover{border-color:var(--cu-vurgu,#2d4596)}}',
            'html[data-cu-tema="koyu"] #cu-ds-soru{--cu-t-yuzey:#2a2f40;--cu-t-kenar:#3a4055;--cu-t-yazi:#dedede;--cu-vurgu:#3a55b5}',
            '@media (prefers-reduced-motion:reduce){#cu-ds-soru{animation:none}}'
        ].join('\n');
        document.head.appendChild(st);
    }
    function soruKapat() {
        const k = document.getElementById('cu-ds-soru');
        if (!k || k.classList.contains('cik')) return;
        k.classList.add('cik');
        setTimeout(function() { k.remove(); }, 150);
    }
    function soruCiz() {
        const t = dsT;
        const suruyor = !!(t && IS_SUREN.indexOf(t.durum) >= 0);
        if (!dsSoru && !dsKart) { soruKapat(); return; }
        soruStil();
        let kutu = document.getElementById('cu-ds-soru');
        if (kutu && kutu.classList.contains('cik')) { kutu.remove(); kutu = null; }
        if (!kutu) { kutu = e('div', { id: 'cu-ds-soru', role: 'dialog', 'aria-label': 'Duruşma listesi' }); document.body.appendChild(kutu); }
        if (t && t.captcha && kutu.getAttribute('data-captcha') === String(t.captcha.n)) return;
        bos(kutu);
        kutu.removeAttribute('data-captcha');
        kutu.appendChild(e('div', { sinif: 'bas', metin: suruyor ? 'Duruşma listesi UYAP\'tan alınıyor…' : 'Duruşma listesi' }));
        const eylem = [];
        if (dsSoru) {
            const n = dsIstekSayisi(), gun60 = (dsDurum && dsDurum.gun) || 60;
            kutu.appendChild(e('div', { metin: 'Önümüzdeki ' + gun60 + ' günün duruşmalarını UYAP\'tan alayım mı?' }));
            kutu.appendChild(e('div', { sinif: 'alt', metin: (dsDurum && dsDurum.son_alim ? 'Son alım: ' + dsDurum.son_alim + '. ' : 'Liste daha önce alınmadı. ')
                + n + ' istek, ≈ ' + Math.max(5, n * 4) + ' sn. Bu yarım günde bir daha sorulmaz.' }));
            eylem.push(e('button', { type: 'button', metin: 'Şimdi değil', onclick: function() { dsSoru = false; soruCiz(); } }));
            eylem.push(e('button', { sinif: 'ana', type: 'button', metin: 'UYAP\'tan al (' + n + ' istek)', onclick: dsBaslat }));
        } else if (t) {
            kutu.appendChild(e('div', { metin: t.mesaj || '' }));
            if (t.captcha) {
                kutu.setAttribute('data-captcha', String(t.captcha.n));
                const yer = e('div', { stil: 'min-height:65px;margin-top:6px' });
                const cevap = async function(jeton) {
                    try { dsT = (await dsIstek('/' + t.id + '/captcha', { token: jeton })).tarama; } catch (x) { bildir(x.message, 'hata'); }
                    kutu.removeAttribute('data-captcha');
                    dsYokla();
                };
                kutu.appendChild(e('div', { sinif: 'hata', metin: t.captcha.mesaj || 'UYAP güvenlik doğrulaması istiyor.' }));
                kutu.appendChild(yer);
                eylem.push(e('button', { type: 'button', metin: 'Yeniden dene', onclick: function() { cevap(null); } }));
                tsYukle().then(function(ts) { ts.render(yer, { sitekey: t.captcha.site_key, callback: cevap }); })
                    .catch(function(x) { yer.appendChild(e('div', { sinif: 'hata', metin: 'Güvenlik doğrulaması açılamadı (' + x.message + ').' })); });
            }
            (t.uyarilar || []).slice(-3).forEach(function(u) { kutu.appendChild(e('div', { sinif: 'alt', metin: u })); });
            if (suruyor) eylem.push(e('button', { type: 'button', metin: 'Durdur', onclick: async function() {
                try { dsT = (await dsIstek('/' + t.id + '/iptal', {})).tarama; } catch (x) { bildir(x.message, 'hata'); } dsYokla(); } }));
            else {
                eylem.push(e('button', { type: 'button', metin: 'Kapat', onclick: function() { dsKart = false; soruCiz(); } }));
                eylem.push(e('button', { sinif: 'ana', type: 'button', metin: 'Duruşmaları göster', onclick: function() {
                    dsKart = false; soruCiz();
                    d.sekme = 'durusma';
                    try { sessionStorage.setItem(SEKME_ANAHTAR, 'durusma'); } catch (x) {}
                    ac(); ciz(); yukle();
                } }));
            }
        }
        kutu.appendChild(e('div', { sinif: 'eylem' }, eylem));
    }
    function seritCiz() {
        const el = document.getElementById('cu-dava-ds');
        if (!el) return;
        bos(el);
        const t = dsT, suruyor = !!(t && IS_SUREN.indexOf(t.durum) >= 0);
        if (suruyor) { el.appendChild(e('span', { metin: t.mesaj || 'Duruşma listesi UYAP\'tan alınıyor…' })); return; }
        el.appendChild(e('span', { metin: 'UYAP duruşma listesi: ' + (dsDurum && dsDurum.son_alim ? 'son alım ' + dsDurum.son_alim : 'henüz alınmadı') }));
        const n = dsIstekSayisi();
        el.appendChild(e('button', { sinif: 'v-d kucuk', type: 'button', metin: 'Şimdi UYAP\'tan al (' + n + ' istek)',
            title: 'Önümüzdeki ' + ((dsDurum && dsDurum.gun) || 60) + ' günün duruşmaları alınır; büroda dosyası olanlar Duruşmalar\'a yazılır.', onclick: dsBaslat }));
    }
    function buroyaEkleKutusu(x) {
        if (!kok) return;
        const katman = e('div', { sinif: 'v-katman', onclick: function(ev) { if (ev.target === katman) katman.remove(); } });
        const yargi = e('select', null, [x.yargi_tahmin == null ? secenek('', 'Seçin…', '') : null].concat(((d.sabit && d.sabit.yargi) || []).map(function(y) {
            return secenek(y.kod, y.ad, x.yargi_tahmin == null ? '' : x.yargi_tahmin); })).filter(Boolean));
        const ekle = e('button', { sinif: 'v-d ana', type: 'button', metin: 'Büroya ekle', onclick: async function() {
            if (yargi.value === '') { bildir('Yargı türünü seçin.'); return; }
            ekle.disabled = true;
            try {
                const v = await dsIstek('/buroya_ekle', { kayit_id: x.kayit_id, yargi_turu: Number(yargi.value) });
                katman.remove();
                bildir('Dosya büroya eklendi; duruşma bağlandı.', 'tamam');
                await yukle();
                pencereAc(v.id);
            } catch (y) { bildir(y.message, 'hata'); ekle.disabled = false; }
        } });
        katman.appendChild(e('div', { sinif: 'v-kutu', role: 'dialog', 'aria-modal': 'true', 'aria-label': 'Büroya ekle' }, [
            e('h2', { metin: 'Büroya ekle' }),
            e('div', { metin: x.mahkeme + ' ' + x.dosya_no }),
            e('div', { sinif: 'alt', stil: 'margin:6px 0 10px', metin: 'Künye bu duruşma satırından yazılır; UYAP\'a istek gitmez. Taraflar sonra Dosya Listesi\'nden UYAP\'tan alınabilir. Aynı mahkeme ve esas numaralı elle kayıt varsa onunla birleşir; duruşma, süre ve işleri korunur.' }),
            e('div', { sinif: 'v-form' }, alan('Yargı türü', yargi)),
            e('div', { stil: 'display:flex;gap:8px;justify-content:flex-end;margin-top:12px' }, [
                e('button', { sinif: 'v-d', type: 'button', metin: 'Vazgeç', onclick: function() { katman.remove(); } }), ekle])]));
        kok.appendChild(katman);
    }
    function bekle(ms) { return new Promise(function(r) { setTimeout(r, ms); }); }
    async function uyaptaAc(kart) {
        if (!window.__uyapTazeKart || !window.__uyapKartiAcDogrudan) { bildir('Dosya kartı bu sayfadan açılamıyor.'); return; }
        kucult();
        if (!document.getElementById('searchId')) {
            history.pushState({}, '', '/');
            window.dispatchEvent(new PopStateEvent('popstate', { state: {} }));
            const bas = Date.now();
            while (!document.getElementById('searchId') && Date.now() - bas < 8000) await bekle(150);
            if (!document.getElementById('searchId')) { bildir('UYAP ana sayfası açılamadı.'); return; }
        }
        bildir('Dosya UYAP\'ta aranıyor…');
        const t = await window.__uyapTazeKart(kart).catch(function() { return null; });
        if (!t || !t.dosyaId) { bildir('Dosya UYAP\'ta bulunamadı: ' + (kart.birimAdi || '') + ' ' + (kart.dosyaNo || ''), 'hata'); return; }
        if (!window.__uyapKartiAcDogrudan(t)) bildir('Dosya kartı açılamadı (UYAP sayfası değişmiş olabilir).', 'hata');
    }

    // Süre formu kuralları bilir: sayfa açılınca bir kez alınır.
    async function kurallariAl() { try { d.kurallarHepsi = await istek('kurallar'); } catch (x) { d.kurallarHepsi = []; } }

    // ── Bağlantılar ──
    document.addEventListener('click', function(ev) {
        if (gorunum !== 'acik') return;
        const a = ev.target.closest && ev.target.closest('#av-sidebar-wrapper a, #av-sidebar-wrapper button.sideLink');
        if (a && !a.closest('#cu-menu-dava') && !a.closest('.fav-menu-icon')) kucult();
        if (d.suzAcik && !ev.target.closest('.v-suz') && !ev.target.closest('th')) suzKapat();
    }, true);
    document.addEventListener('keydown', function(ev) {
        if (ev.key !== 'Escape' || gorunum !== 'acik') return;
        if (d.suzAcik) { suzKapat(); return; }
        const k = kok && kok.querySelector('.v-katman');
        if (k) k.remove();
    });
    window.addEventListener('resize', function() { yerlestir(); suzKapat(); });
    setInterval(function() { menuGirisi(); yerlestir(); gorevGuncelle(false); soruDenetle(); }, 700);
    menuGirisi();
    try {
        const v = sessionStorage.getItem(ACIK_ANAHTAR);
        if (v === '1') setTimeout(ac, 300);
        else if (v === 'k') { gorunum = 'kucuk'; setTimeout(function() { gorevGuncelle(true); }, 300); }
    } catch (x) {}
    // Dosya penceresinden (icra.js dava kipi) duruşma / süre / karar formu: bu sayfanın formu, kendi katmanında.
    // tur: durusma | sure | karar; kayit: düzenlenecek satır (yoksa yeni); bitince: kaydedip / silince çağrılır.
    window.__cuDavaFormu = async function(dosya, tur, kayit, bitince) {
        stilKur();
        try {
            if (!d.sabit) { d.sabit = await istek('sabitler'); d.bugun = d.sabit.bugun; }
            if (tur === 'sure' && !d.kurallarHepsi) await kurallariAl();
        } catch (x) { bildir(x.message, 'hata'); return; }
        let yargi = null;
        if (tur === 'sure') { try { yargi = (await istek('dosya?id=' + dosya)).yargi_turu; } catch (x) { bildir(x.message, 'hata'); return; } }
        const eski = document.getElementById('cu-dava-form');
        if (eski) eski.remove();
        const kok2 = e('div', { id: 'cu-dava-form' });
        // Esc yalnız formu kapatır, alttaki dosya penceresini değil (pencere yakalaması document'ta; window önce çalışır).
        const kapat = function() { kok2.remove(); window.removeEventListener('keydown', esc, true); };
        const esc = function(ev) { if (ev.key === 'Escape') { ev.stopImmediatePropagation(); ev.preventDefault(); kapat(); } };
        const b = { dosya: dosya, yargi: yargi, vazgec: kapat, bitti: async function() { kapat(); if (typeof bitince === 'function') bitince(); } };
        const ad = { durusma: 'Duruşma', sure: 'Süre', karar: 'Karar' }[tur] || 'Kayıt';
        const form = tur === 'sure' ? sureFormu(kayit, b) : tur === 'karar' ? kararFormu(kayit, b) : durusmaFormu(kayit, b);
        const katman = e('div', { sinif: 'v-katman', onclick: function(ev) { if (ev.target === katman) kapat(); } }, [
            e('div', { sinif: 'v-kutu', role: 'dialog', 'aria-modal': 'true', 'aria-label': ad + (kayit ? ' düzenle' : ' ekle') }, [e('h2', { metin: ad + (kayit ? ' düzenle' : ' ekle') }), form])]);
        kok2.appendChild(katman);
        document.body.appendChild(kok2);
        window.addEventListener('keydown', esc, true);
        const ilk = form.querySelector('input,select,textarea');
        if (ilk) ilk.focus();
    };
    // Başka ekranlardan: window.__cuDavaAc(dosyaId?)
    window.__cuDavaAc = function(dosya) {
        ac();
        if (dosya != null) pencereAc(dosya);
    };
})();
